//! View › Transceiver: a window beside the main window that shows what a transceiver of the
//! settings is on (PR430, UV-K5), tunes it while its port runs, and keeps memories of what it is
//! tuned to, each with a station to connect to if wanted.
//!
//! The memories are settings of the core, the same for all windows. It is asked how the
//! transceiver stands while the window is open ([`paxcore::Command::RadioState`]).

use portable::time::{Duration, Instant};

use config::{DeviceKind, MAX_RADIO_MEMORIES, Pr430Settings, RadioMemory, RadioSetting};
use devices::pr430::Mode;
use paxcore::{ChannelNo, Command, ConnectError, PortId, PortRadio, RequestId};
use widgets::input::{Event, Key, Mods};
use widgets::lists::{self, Row};
use widgets::widget::{self, DialogResult, Kind};
use widgets::window::{Context, Flow, FormId};
use widgets::{Control, Rgb, color};

use i18n::form::{pr430_device as tp, radio_view as t};

use super::dialogs::Dialog;
use super::ui::Button;
use super::{App, PendingConnect, main_window, ui};
use crate::Forms;
use crate::controls::{
    checked, selected, set_caption, set_checked, set_enabled, set_items, set_text, text,
};
use crate::device_page::{mhz_text, parse_mhz, shift_text, shift_values};
use crate::forms::main::id as main_win;
use crate::forms::radio_memory::id as memory;
use crate::forms::radio_view::{LAMP_OFF, MIN_WIDTH, SIGNAL_COLOR, TX_COLOR, id as radio};
use crate::status_text::StatusText;
use portable::Every as Ticker;

/// How often the event loop looks whether to ask, and how often it asks.
const TICK: Duration = Duration::from_millis(250);
const PAUSE: Duration = Duration::from_millis(450);
/// A question without an answer is asked again.
const ANSWER: Duration = Duration::from_secs(5);
/// So long the transceiver has to confirm what it is tuned to before a connect.
const CONFIRM: Duration = Duration::from_secs(5);
/// The steps of the arrow keys, Hz.
const STEP: i64 = 12_500;
const BIG_STEP: i64 = 1_000_000;

/// A connect that waits for the transceiver.
struct Connecting {
    station: String,
    target: RadioSetting,
    /// When it is given up; None: its links are still ending.
    until: Option<Instant>,
}

/// The window while it is open.
pub(super) struct RadioView {
    form: FormId,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    /// The transceivers of the list and the one shown.
    ports: Vec<PortId>,
    port: Option<PortId>,
    /// The question that waits for its answer, and the next one.
    asked: Option<(RequestId, Instant)>,
    next: Instant,
    /// What the core told last; None: nothing yet.
    told: Option<PortRadio>,
    /// What the fields show; None: they are to be filled again.
    fields: Option<RadioSetting>,
    /// A frequency is being typed.
    typing: bool,
    connect: Option<Connecting>,
}

impl RadioView {
    /// The transceiver answers.
    fn is_here(&self) -> bool {
        self.told.as_ref().and_then(|r| r.state).is_some_and(|s| s.here)
    }

    /// What it is set to, and where the settings leave it alone what it reports.
    fn setting(&self) -> RadioSetting {
        let Some(told) = &self.told else { return RadioSetting::default() };
        merged(&told.setting, &told.state.map(|s| s.reported).unwrap_or_default())
    }

    /// Another transceiver, or another core.
    fn clear(&mut self) {
        (self.told, self.fields, self.connect) = (None, None, None);
        (self.asked, self.next, self.typing) = (None, Instant::now(), false);
    }
}

/// `radio`, with what it leaves unchanged as in `now`.
fn merged(radio: &RadioSetting, now: &RadioSetting) -> RadioSetting {
    let or = |a: u32, b: u32| if a == 0 { b } else { a };
    RadioSetting {
        frequency: or(radio.frequency, now.frequency),
        shift: if radio.frequency == 0 { now.shift } else { radio.shift },
        mode: or(radio.mode, now.mode),
        power: or(radio.power, now.power),
    }
}

/// As the settings of a device keep it.
fn normalized(radio: RadioSetting) -> RadioSetting {
    let mut device = DeviceKind::Pr430(Pr430Settings::default());
    device.set_radio(&radio);
    device.radio().unwrap_or_default()
}

/// Another frequency or mode: nobody hears the other side any more.
fn is_tuned(from: &RadioSetting, to: &RadioSetting) -> bool {
    (from.frequency, from.shift, from.mode) != (to.frequency, to.shift, to.mode)
}

/// "438.3000".
fn display_mhz(hz: u32) -> String {
    format!("{}.{:04}", hz / 1_000_000, hz % 1_000_000 / 100)
}

fn mode_name(mode: u32) -> &'static str {
    Mode::from_number(mode).map_or("", |m| m.name())
}

fn power_name(power: u32) -> &'static str {
    match power {
        1 => tp::POWER_LOW.text(),
        2 => tp::POWER_MEDIUM.text(),
        3 => tp::POWER_HIGH.text(),
        _ => "",
    }
}

fn memory_row(m: &RadioMemory) -> Row {
    let r = &m.radio;
    Row::new([
        m.name.clone(),
        display_mhz(r.frequency),
        if r.shift == 0 { String::new() } else { shift_text(r.shift) },
        mode_name(r.mode).to_string(),
        m.station.clone(),
    ])
}

/// The window's dialog; what it shows is in `RadioView`, which the core's answers reach.
struct RadioDialog;

impl Dialog for RadioDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == radio::DEVICE => {
                let i = selected(cx.root(), radio::DEVICE);
                if let Some(v) = &mut app.ui.radio_view {
                    v.port = i.and_then(|i| v.ports.get(i)).copied();
                    v.clear();
                }
                app.show_radio_view(cx);
                app.radio_view_wake(cx);
            }
            Event::Change(n) if n == radio::FREQUENCY => {
                if let Some(v) = &mut app.ui.radio_view {
                    v.typing = true;
                }
            }
            Event::Exit(n) if n == radio::FREQUENCY => app.radio_fields_again(cx),
            Event::Change(n) if n == radio::SHIFT || n == radio::MODE || n == radio::POWER => {
                app.radio_field_chosen(forms, cx, n.as_str())
            }
            Event::Change(n) if n == radio::MEMORIES => app.radio_view_buttons(cx),
            Event::DoubleClick(n) if n == radio::MEMORIES => app.radio_to_memory(forms, cx, None),
            Event::ContextPopup(n) if n == radio::MEMORIES => memories_popup(cx),
            Event::Click(n) => match n.as_str() {
                radio::SET => app.radio_to_memory(forms, cx, None),
                radio::CONNECT => app.radio_connect(forms, cx),
                radio::STORE => app.open_radio_memory(forms, cx, false),
                radio::EDIT => app.open_radio_memory(forms, cx, true),
                radio::DELETE => app.ask_delete_memory(forms, cx),
                MOVE_UP => app.move_memory(cx, false),
                MOVE_DOWN => app.move_memory(cx, true),
                radio::ON_TOP => {
                    let on = checked(cx.root(), radio::ON_TOP) == Some(true);
                    app.config.run.windows.radio_view_on_top = on;
                    let form = cx.form();
                    cx.set_on_top(form, on);
                }
                _ => {}
            },
            _ => {}
        }
        Flow::Continue
    }

    /// The arrows in the frequency turn it (while one is typed left and right move the caret),
    /// Enter tunes, Alt+1 to 9 are the first memories, Alt with an arrow moves one in the list.
    fn key(
        &mut self,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let alt = mods == Mods { alt: true, ..Mods::default() };
        let focused = cx.focused();
        let on = |name: &str| focused.as_deref() == Some(name);
        match key {
            Key::Char(c @ '1'..='9') if alt => {
                app.radio_to_memory(forms, cx, Some(c as usize - '1' as usize));
            }
            Key::Up | Key::Down if alt && on(radio::MEMORIES) => {
                app.move_memory(cx, key == Key::Down)
            }
            _ if mods != Mods::default() => return None,
            Key::Enter if on(radio::MEMORIES) => app.radio_to_memory(forms, cx, None),
            Key::Delete if on(radio::MEMORIES) => app.ask_delete_memory(forms, cx),
            _ if !on(radio::FREQUENCY) => return None,
            Key::Enter => app.radio_frequency_typed(forms, cx),
            Key::Escape => app.radio_fields_again(cx),
            Key::Up => app.radio_step(forms, cx, STEP),
            Key::Down => app.radio_step(forms, cx, -STEP),
            Key::Left | Key::Right if !app.ui.radio_view.as_ref().is_some_and(|v| v.typing) => {
                app.radio_step(forms, cx, if key == Key::Right { BIG_STEP } else { -BIG_STEP })
            }
            _ => return None,
        }
        Some(Flow::UsedUp)
    }

    /// Its place and size are kept for the next time.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.ui.radio_view = None;
        app.config.run.windows.radio_view = main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::RADIO_VIEW, false);
        }
    }
}

/// Items of the memories' menu without a button.
const MOVE_UP: &str = "move_up";
const MOVE_DOWN: &str = "move_down";

fn memories_popup(cx: &mut Context) {
    let row = cx.root().find_list(radio::MEMORIES).and_then(lists::selected_row);
    let last = cx.root().find_list(radio::MEMORIES).map_or(0, |l| l.rows.len()).checked_sub(1);
    let mut items = Vec::new();
    for (name, caption) in [
        (radio::SET, t::SET),
        (radio::CONNECT, t::CONNECT),
        (radio::EDIT, t::EDIT),
        (radio::DELETE, t::DELETE),
        (MOVE_UP, t::UP),
        (MOVE_DOWN, t::DOWN),
    ] {
        let enabled = match name {
            MOVE_UP => row.is_some_and(|i| i > 0),
            MOVE_DOWN => row.is_some() && row != last,
            _ => cx.root().find(name).is_some_and(|b| b.enabled),
        };
        items.push(widget::MenuItem {
            name: name.into(),
            caption: caption.text().into(),
            enabled,
            ..widget::MenuItem::default()
        });
    }
    let menu = widget::PopupMenu { name: main_win::CHANNEL_POPUP.into(), images: None, items };
    let (x, y) = cx.context_point();
    cx.popup_menu(menu, x, y);
}

/// A memory as it is entered.
struct MemoryDialog {
    /// The one that is changed, and its place among the memories; None: a new one.
    old: Option<(usize, RadioMemory)>,
    /// The shifts of its list.
    shifts: Vec<i32>,
}

impl MemoryDialog {
    /// None while something is missing or wrong.
    fn read(&self, root: &Control) -> Option<RadioMemory> {
        let entry = |name| text(root, name).unwrap_or_default().trim().to_string();
        let frequency = parse_mhz(&entry(memory::FREQUENCY)).filter(|&hz| hz != 0)?;
        let station = entry(memory::STATION).to_uppercase();
        if !station.is_empty() {
            ax25::parse_path(&station)?;
        }
        let place = |name| selected(root, name).unwrap_or_default();
        let shift = self.shifts.get(place(memory::SHIFT)).copied().unwrap_or_default();
        let (mode, power) = (place(memory::MODE) as u32, place(memory::POWER) as u32);
        let radio = normalized(RadioSetting { frequency, shift, mode, power });
        let name = match entry(memory::NAME) {
            name if !name.is_empty() => name,
            _ if !station.is_empty() => station.clone(),
            _ => display_mhz(radio.frequency),
        };
        Some(RadioMemory { name, radio, station })
    }
}

impl Dialog for MemoryDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Click(n) if n == memory::OK => {
                let Some(m) = self.read(cx.root()) else { return Flow::Continue };
                app.put_memory(cx, self.old.take(), m);
                return Flow::Close(DialogResult::Ok);
            }
            Event::Change(_) => {
                let ok = self.read(cx.root()).is_some();
                set_enabled(cx.root(), memory::OK, ok);
            }
            _ => {}
        }
        Flow::Continue
    }
}

impl App {
    /// The transceivers of the settings that are switched on: port and name.
    fn radios(&self) -> Vec<(PortId, String)> {
        let of = |(d, port): (&config::Device, &PortId)| {
            d.kind.radio().filter(|_| !d.disabled)?;
            let name = crate::specs::device_spec(&d.kind).map(|s| s.info().name);
            Some((*port, name.unwrap_or_default()))
        };
        self.config.devices.iter().zip(&self.model.ports.devices).filter_map(of).collect()
    }

    /// There is one, and the core tunes it.
    pub(super) fn offers_radio_view(&self) -> bool {
        self.core.tunes_radios() && !self.radios().is_empty()
    }

    /// View › Transceiver: opens or closes the window.
    pub(super) fn toggle_radio_view(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(v) = &self.ui.radio_view {
            return cx.close(v.form, DialogResult::Cancel);
        }
        if !self.offers_radio_view() {
            return;
        }
        let Ok(mut form) = forms.load(radio::FORM, cx.fonts()) else { return };
        let windows = &self.config.run.windows;
        let on_top = windows.radio_view_on_top;
        main_window::restore_position(&mut form, windows.radio_view, MIN_WIDTH, cx.fonts());
        form.layout(cx.fonts());
        if let Some(w) = form.window_mut() {
            w.stay_on_top = on_top;
        }
        set_checked(&mut form, radio::ON_TOP, on_top);
        let wake = self.wake.clone();
        self.ui.radio_view = Some(RadioView {
            form: self.dialogs.show(cx, form, RadioDialog),
            _ticker: Ticker::start("radio", TICK, move || wake()),
            ports: Vec::new(),
            port: None,
            asked: None,
            next: Instant::now(),
            told: None,
            fields: None,
            typing: false,
            connect: None,
        });
        self.show_radio_view(cx);
        self.radio_view_wake(cx);
    }

    /// At each wake of the event loop: asks the core when it is time; without a transceiver the
    /// window closes.
    pub(super) fn radio_view_wake(&mut self, cx: &mut Context) {
        let Some(v) = &self.ui.radio_view else { return };
        let (form, before) = (v.form, v.ports.clone());
        if !self.offers_radio_view() {
            return cx.close(form, DialogResult::Cancel);
        }
        if self.radios().iter().map(|r| r.0).ne(before) {
            self.show_radio_view(cx);
        }
        let Some(v) = &self.ui.radio_view else { return };
        let now = Instant::now();
        if v.asked.map_or(now >= v.next, |(_, at)| now >= at + ANSWER) {
            self.ask_radio();
        }
    }

    /// Asks now; an answer still to come is of before.
    pub(super) fn ask_radio(&mut self) {
        let request = self.new_request();
        if let Some(v) = &mut self.ui.radio_view
            && let Some(port) = v.port
        {
            v.asked = Some((request, Instant::now()));
            self.core.send(Command::RadioState { request, port });
        }
    }

    /// The connection to the core is new: no answer comes to what was asked before, and a
    /// connect that waited is not made.
    pub(super) fn radio_view_lost(&mut self) {
        self.ui.radio_connect = None;
        if let Some(v) = &mut self.ui.radio_view {
            v.clear();
        }
    }

    /// Another core with other transceivers.
    pub(super) fn radio_view_clear(&mut self, cx: &mut Context) {
        self.radio_view_lost();
        self.show_radio_view(cx);
    }

    /// The language has changed: the names in the lists.
    pub(super) fn radio_view_language(&mut self, cx: &mut Context) {
        self.radio_fields_again(cx);
    }

    /// The core's answer.
    pub(super) fn radio_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        port: PortId,
        told: Option<PortRadio>,
    ) {
        let Some(v) = &mut self.ui.radio_view else { return };
        if v.port != Some(port) || v.asked.is_none_or(|(r, _)| r != request) {
            return;
        }
        (v.asked, v.next, v.told) = (None, Instant::now() + PAUSE, told);
        self.radio_connect_wake();
        self.show_radio_view(cx);
    }

    /// The window as things are.
    pub(super) fn show_radio_view(&mut self, cx: &mut Context) {
        let radios = self.radios();
        let ports: Vec<PortId> = radios.iter().map(|r| r.0).collect();
        let Some(v) = &mut self.ui.radio_view else { return };
        let Some(root) = cx.get(v.form) else { return };
        let names: Vec<&str> = radios.iter().map(|r| r.1.as_str()).collect();
        if v.port.is_none_or(|p| !ports.contains(&p)) {
            v.port = ports.first().copied();
            v.clear();
        }
        if ports != v.ports || crate::controls::items(root, radio::DEVICE) != names {
            let place = ports.iter().position(|p| Some(*p) == v.port);
            set_items(root, radio::DEVICE, &names, place);
            v.ports = ports;
        }
        let here = v.is_here();
        let state = v.told.as_ref().and_then(|r| r.state);
        let setting = v.setting();
        // the display: what is wanted, unless the transceiver does not take it
        let refused = state.is_some_and(|s| s.refused);
        let shown = match state {
            Some(s) if refused => merged(&s.reported, &setting),
            _ => setting,
        };
        let frequency = match shown.frequency {
            0 => String::new(),
            hz => format!("{} MHz", display_mhz(hz)),
        };
        set_caption(root, radio::SHOWN_FREQUENCY, &frequency);
        let steady = here && state.is_some_and(|s| s.settled || s.refused);
        if let Some(l) = root.find_mut(radio::SHOWN_FREQUENCY) {
            l.font.color = if steady { color::WINDOW_TEXT } else { color::GRAY_TEXT };
        }
        let shift = match shown.shift {
            _ if shown.frequency == 0 => String::new(),
            0 => String::new(),
            shift => format!("{} MHz", shift_text(shift)),
        };
        set_caption(root, radio::SHOWN_SHIFT, &shift);
        set_caption(root, radio::SHOWN_MODE, mode_name(shown.mode));
        set_caption(root, radio::SHOWN_POWER, power_name(shown.power));
        let state = state.filter(|s| s.here).unwrap_or_default();
        if let Some(Kind::Gauge(g)) = root.find_mut(radio::S_METER).map(|c| &mut c.kind) {
            g.progress = state.s_meter.into();
        }
        lamp(root, radio::DCD, state.dcd.then_some(SIGNAL_COLOR));
        lamp(root, radio::TX, state.sending.then_some(TX_COLOR));
        // the fields, unless one is being typed in
        if v.fields != Some(setting) && !v.typing {
            v.fields = Some(setting);
            set_text(root, radio::FREQUENCY, &mhz_text(setting.frequency));
            let shifts = shift_values(setting.shift);
            let names: Vec<String> = shifts.iter().map(|&s| shift_text(s)).collect();
            set_items(root, radio::SHIFT, &names, shifts.iter().position(|&s| s == setting.shift));
            let mode = (setting.mode as usize).checked_sub(1).filter(|&m| m < 2);
            set_items(root, radio::MODE, &[mode_name(1), mode_name(2)], mode);
            let power = (setting.power as usize).checked_sub(1).filter(|&p| p < 3);
            set_items(root, radio::POWER, &[1, 2, 3].map(power_name), power);
        }
        for name in [radio::FREQUENCY, radio::SHIFT, radio::MODE, radio::POWER] {
            set_enabled(root, name, here);
        }
        // the memories; the one selected stays it by its place
        if let Some(l) = root.find_list_mut(radio::MEMORIES) {
            let rows: Vec<Row> = self.config.radio_memories.iter().map(memory_row).collect();
            let same = rows.len() == l.rows.len()
                && rows.iter().zip(&l.rows).all(|(a, b)| a.cells == b.cells);
            if !same {
                let row = lists::selected_row(l).or(Some(0)).filter(|_| !rows.is_empty());
                let last = rows.len().saturating_sub(1);
                l.rows = rows;
                lists::select_row(l, row.map(|i| i.min(last)));
            }
        }
        self.radio_state_text(cx);
        self.radio_view_buttons(cx);
    }

    /// The line about what is under way.
    fn radio_state_text(&self, cx: &mut Context) {
        let Some(v) = &self.ui.radio_view else { return };
        let port = v.port.and_then(|p| self.model.ports.states.get(&p));
        let line = match (&v.told, v.told.as_ref().and_then(|r| r.state)) {
            (None, _) => String::new(),
            (Some(r), _) if r.ending => t::ENDING.text().into(),
            (_, None) => match port {
                Some(p) if p.status != paxcore::DeviceStatus::Ready => p.text(),
                _ => t::NO_ANSWER.text().into(),
            },
            (_, Some(s)) if !s.here => t::NO_ANSWER.text().into(),
            (_, Some(s)) if s.refused => t::REFUSED.text().into(),
            _ if v.connect.is_some() => {
                let station = v.connect.as_ref().map_or("", |c| &c.station);
                i18n::tr!(t::CONNECTING, station)
            }
            (_, Some(s)) if !s.settled => t::SETTING.text().into(),
            _ => String::new(),
        };
        if let Some(root) = cx.get(v.form) {
            set_caption(root, radio::STATE, &line);
        }
    }

    /// The buttons work on the memory selected.
    fn radio_view_buttons(&self, cx: &mut Context) {
        let Some(v) = &self.ui.radio_view else { return };
        let one = self.memory_selected(cx).and_then(|i| self.config.radio_memories.get(i));
        let connects = one.is_some_and(|m| !m.station.is_empty())
            && self.radio_channel().is_some()
            && !self.own_calls().is_empty();
        let here = v.is_here();
        let some = one.is_some();
        let Some(root) = cx.get(v.form) else { return };
        set_enabled(root, radio::SET, some && here);
        set_enabled(root, radio::CONNECT, connects && here);
        set_enabled(root, radio::EDIT, some);
        set_enabled(root, radio::DELETE, some);
        let room = self.config.radio_memories.len() < MAX_RADIO_MEMORIES;
        set_enabled(root, radio::STORE, room);
    }

    fn memory_selected(&self, cx: &mut Context) -> Option<usize> {
        let v = self.ui.radio_view.as_ref()?;
        lists::selected_row(cx.get(v.form)?.find_list(radio::MEMORIES)?)
    }

    /// The channel to connect on: none for a transceiver that is PaxNet's alone or lent.
    fn radio_channel(&self) -> Option<super::RadioChannel> {
        let port = self.ui.radio_view.as_ref()?.port?;
        self.own_channels(self.radio_channels()).into_iter().find(|c| c.port == port)
    }

    /// The fields show again what is set.
    fn radio_fields_again(&mut self, cx: &mut Context) {
        if let Some(v) = &mut self.ui.radio_view {
            (v.typing, v.fields) = (false, None);
        }
        self.show_radio_view(cx);
    }

    fn radio_frequency_typed(&mut self, forms: &Forms, cx: &mut Context) {
        let typed = parse_mhz(&text(cx.root(), radio::FREQUENCY).unwrap_or_default());
        let Some(v) = &self.ui.radio_view else { return };
        match typed.filter(|&hz| hz != 0) {
            Some(frequency) => {
                let radio = RadioSetting { frequency, ..v.setting() };
                self.tune_radio(forms, cx, radio, None);
            }
            None => self.ui.host.beep(),
        }
    }

    fn radio_step(&mut self, forms: &Forms, cx: &mut Context, step: i64) {
        let Some(v) = &self.ui.radio_view else { return };
        let now = v.setting();
        let frequency = u32::try_from(i64::from(now.frequency) + step).unwrap_or_default();
        if now.frequency == 0 || !config::pr430_takes(frequency) {
            return self.ui.host.beep();
        }
        self.tune_radio(forms, cx, RadioSetting { frequency, ..now }, None);
    }

    /// Another shift, mode or power has been chosen.
    fn radio_field_chosen(&mut self, forms: &Forms, cx: &mut Context, field: &str) {
        let Some(v) = &self.ui.radio_view else { return };
        let mut radio = v.setting();
        let Some(i) = selected(cx.root(), field) else { return };
        match field {
            radio::SHIFT => {
                let Some(&shift) = shift_values(radio.shift).get(i) else { return };
                radio.shift = shift;
            }
            radio::MODE => radio.mode = i as u32 + 1,
            _ => radio.power = i as u32 + 1,
        }
        self.tune_radio(forms, cx, radio, None);
    }

    /// Tunes to the memory at `place`, None: the one selected.
    fn radio_to_memory(&mut self, forms: &Forms, cx: &mut Context, place: Option<usize>) {
        let place = place.or_else(|| self.memory_selected(cx));
        let Some(m) = place.and_then(|i| self.config.radio_memories.get(i)) else {
            return self.ui.host.beep();
        };
        let radio = m.radio;
        if let Some(l) = cx.root().find_list_mut(radio::MEMORIES) {
            lists::select_row(l, place);
        }
        self.radio_view_buttons(cx);
        self.tune_radio(forms, cx, radio, None);
    }

    /// Tunes to the memory selected and connects to its station.
    fn radio_connect(&mut self, forms: &Forms, cx: &mut Context) {
        let place = self.memory_selected(cx);
        let Some(m) = place.and_then(|i| self.config.radio_memories.get(i)) else { return };
        let (radio, station) = (m.radio, m.station.clone());
        if !station.is_empty() {
            self.tune_radio(forms, cx, radio, Some(station));
        }
    }

    /// Tunes the transceiver shown to `radio` (what is 0 there stays), then connects to
    /// `station`; asks first if that ends links.
    fn tune_radio(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        radio: RadioSetting,
        station: Option<String>,
    ) {
        let Some(v) = &self.ui.radio_view else { return };
        let (Some(port), Some(told), true) = (v.port, &v.told, v.is_here()) else {
            return self.ui.host.beep();
        };
        let (now, form) = (v.setting(), v.form);
        let radio = normalized(merged(&radio, &now));
        let mut links = told.links.clone();
        links.sort();
        if told.ending || links.is_empty() || !is_tuned(&now, &radio) {
            return self.send_radio(cx, port, radio, station);
        }
        let question = match &links[..] {
            [one] => i18n::tr!(t::ASK_LINK, one),
            _ => i18n::tr!(t::ASK_LINKS, links.len(), links.join(", ")),
        };
        let title = t::TITLE.text();
        let buttons = [Button::Yes, Button::No];
        let answer = move |app: &mut App, _: &Forms, cx: &mut Context, r| {
            let same = app.ui.radio_view.as_ref().is_some_and(|v| v.port == Some(port));
            if r == DialogResult::Yes && same {
                app.send_radio(cx, port, radio, station);
            } else {
                app.radio_fields_again(cx);
            }
        };
        self.ask_on(forms, cx, form, title, &question, &buttons, answer);
    }

    fn send_radio(
        &mut self,
        cx: &mut Context,
        port: PortId,
        radio: RadioSetting,
        station: Option<String>,
    ) {
        let sent = self.core.send(Command::SetRadio { port, radio, disconnect: true });
        self.change_sent(sent);
        if let Some(v) = &mut self.ui.radio_view {
            (v.typing, v.fields) = (false, None);
            v.connect = station.filter(|_| sent).map(|station| Connecting {
                station,
                target: radio,
                until: None,
            });
            if let Some(told) = v.told.as_mut().filter(|_| sent) {
                told.setting = radio;
                if let Some(s) = &mut told.state {
                    // (until the next answer)
                    (s.settled, s.refused) = (s.settled && s.wanted == radio, false);
                }
            }
        }
        self.ask_radio();
        self.show_radio_view(cx);
    }

    /// Connects once the transceiver has confirmed what it is tuned to; it gives up when that
    /// takes too long.
    fn radio_connect_wake(&mut self) {
        let Some(v) = &mut self.ui.radio_view else { return };
        let Some(c) = &mut v.connect else { return };
        let told = v.told.as_ref();
        if told.is_some_and(|r| r.ending) {
            return;
        }
        let now = Instant::now();
        let until = *c.until.get_or_insert(now + CONFIRM);
        let state = told.and_then(|r| r.state).filter(|s| s.here && s.wanted == c.target);
        if !state.is_some_and(|s| s.settled) {
            if state.is_some_and(|s| s.refused) || now >= until {
                let text = i18n::tr!(t::NOT_CONNECTED, &c.station);
                v.connect = None;
                self.ui.add_report(text);
                (self.wake)();
            }
            return;
        }
        let station = std::mem::take(&mut c.station);
        v.connect = None;
        let (Some(info), Some(my_call)) = (self.radio_channel(), self.own_calls().first().cloned())
        else {
            return;
        };
        let request = self.new_request();
        // (with a connection there already it takes the next free one)
        let active = self.model.active;
        let channel = ChannelNo::new(active).filter(|_| !self.has_connection(active));
        self.core.send(Command::Connect {
            request,
            channel,
            port: info.port,
            radio: info.radio,
            my_call: my_call.clone(),
            path: station.clone(),
        });
        self.ui.radio_connect =
            Some(PendingConnect { request, my_call, path: station, port_id: info.id });
    }

    /// The answer to that connect: the channel it is on. False: it is of another one.
    pub(super) fn radio_connect_told(
        &mut self,
        request: RequestId,
        result: Result<(), ConnectError>,
    ) -> bool {
        let Some(p) = self.ui.radio_connect.take_if(|p| p.request == request) else {
            return false;
        };
        match result {
            Ok(()) => {
                self.remember(&p.my_call, &p.path, &p.port_id, false);
                true
            }
            Err(e) => {
                self.ui.add_report(format!("{}: {}", p.path, StatusText::text(e)));
                (self.wake)();
                false
            }
        }
    }

    /// The dialog of a memory: the one selected (`edit`), else a new one with what is set.
    fn open_radio_memory(&mut self, forms: &Forms, cx: &mut Context, edit: bool) {
        let place = self.memory_selected(cx).filter(|_| edit);
        let Some(v) = &self.ui.radio_view else { return };
        let m = match place {
            Some(i) => self.config.radio_memories.get(i).cloned().unwrap_or_default(),
            None if edit => return,
            None => RadioMemory { radio: v.setting(), ..RadioMemory::default() },
        };
        let Ok(mut form) = forms.live_form(memory::FORM, Some(0), cx.fonts()) else { return };
        let shifts = shift_values(m.radio.shift);
        set_text(&mut form, memory::NAME, &m.name);
        set_text(&mut form, memory::FREQUENCY, &mhz_text(m.radio.frequency));
        let names: Vec<String> = shifts.iter().map(|&s| shift_text(s)).collect();
        let shift = shifts.iter().position(|&s| s == m.radio.shift);
        set_items(&mut form, memory::SHIFT, &names, shift);
        let modes = [tp::UNCHANGED.text(), mode_name(1), mode_name(2)];
        // (one that is on FM keeps that)
        let mode = Some(m.radio.mode).filter(|&m| m < 3).unwrap_or_default();
        set_items(&mut form, memory::MODE, &modes, Some(mode as usize));
        let powers = [tp::UNCHANGED.text(), power_name(1), power_name(2), power_name(3)];
        set_items(&mut form, memory::POWER, &powers, Some(m.radio.power.min(3) as usize));
        set_text(&mut form, memory::STATION, &m.station);
        let dialog = MemoryDialog { old: place.map(|i| (i, m)), shifts };
        let ok = dialog.read(&form).is_some();
        set_enabled(&mut form, memory::OK, ok);
        self.dialogs.show_modal(cx, form, dialog);
    }

    /// The memory entered in the place of `old`, or behind the others.
    fn put_memory(&mut self, cx: &mut Context, old: Option<(usize, RadioMemory)>, m: RadioMemory) {
        let all = &mut self.config.radio_memories;
        // (another window may have moved or deleted it meanwhile)
        let place = old.and_then(|(i, old)| match all.get(i) {
            Some(now) if *now == old => Some(i),
            _ => all.iter().position(|now| *now == old),
        });
        let place = match place {
            Some(i) => {
                all[i] = m;
                i
            }
            None if all.len() < MAX_RADIO_MEMORIES => {
                all.push(m);
                all.len() - 1
            }
            None => return,
        };
        self.show_memories(cx, place);
    }

    /// The memories have changed; the one at `place` is selected.
    fn show_memories(&mut self, cx: &mut Context, place: usize) {
        self.show_radio_view(cx);
        let Some(v) = &self.ui.radio_view else { return };
        if let Some(l) = cx.get(v.form).and_then(|r| r.find_list_mut(radio::MEMORIES)) {
            lists::select_row(l, (place < l.rows.len()).then_some(place));
        }
        self.radio_view_buttons(cx);
    }

    fn ask_delete_memory(&mut self, forms: &Forms, cx: &mut Context) {
        let Some(place) = self.memory_selected(cx) else { return };
        let Some(m) = self.config.radio_memories.get(place).cloned() else { return };
        let question = i18n::tr!(t::REMOVE, &m.name);
        let buttons = [Button::Yes, Button::No];
        let answer = move |app: &mut App, _: &Forms, cx: &mut Context, r| {
            // (another window may have changed them meanwhile)
            if r == DialogResult::Yes && app.config.radio_memories.get(place) == Some(&m) {
                app.config.radio_memories.remove(place);
                let last = app.config.radio_memories.len().saturating_sub(1);
                app.show_memories(cx, place.min(last));
            }
        };
        self.ask(forms, cx, t::TITLE.text(), &question, &buttons, answer);
    }

    /// The memory selected one place up or down.
    fn move_memory(&mut self, cx: &mut Context, down: bool) {
        let Some(from) = self.memory_selected(cx) else { return };
        let to = if down { Some(from + 1) } else { from.checked_sub(1) };
        let len = self.config.radio_memories.len();
        if let Some(to) = to.filter(|&to| to < len && from < len) {
            self.config.radio_memories.swap(from, to);
            self.show_memories(cx, to);
        }
    }
}

/// A lamp in its colour; None: off.
pub(super) fn lamp(root: &mut Control, name: &str, on: Option<Rgb>) {
    if let Some(Kind::Shape(s)) = root.find_mut(name).map(|c| &mut c.kind) {
        s.fill = Some(on.unwrap_or(LAMP_OFF));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a memory leaves unchanged stays as it is; the shift belongs to the frequency.
    #[test]
    fn what_is_unchanged_stays() {
        let now = RadioSetting { frequency: 438_300_000, shift: -7_600_000, mode: 2, power: 1 };
        let only = RadioSetting { frequency: 144_875_000, ..Default::default() };
        assert_eq!(merged(&only, &now), RadioSetting { shift: 0, frequency: 144_875_000, ..now });
        assert_eq!(merged(&RadioSetting { power: 3, ..Default::default() }, &now).power, 3);
        assert_eq!(merged(&RadioSetting::default(), &now), now);
        assert!(!is_tuned(&now, &RadioSetting { power: 3, ..now }));
        assert!(is_tuned(&now, &RadioSetting { mode: 1, ..now }));
        assert_eq!(display_mhz(430_012_500), "430.0125");
    }
}
