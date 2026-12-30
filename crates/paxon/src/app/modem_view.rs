//! View › Modem: a window beside the main window that shows how a modem that is an extension
//! stands. The core is asked while the window is open ([`paxcore::Command::ModemView`]).

use portable::time::{Duration, Instant};

use paxcore::{Command, ModemStage, ModemView, PortId, RequestId};
use widgets::Control;
use widgets::input::Event;
use widgets::widget::{DialogResult, Kind, PlotShape};
use widgets::window::{Context, Flow, FormId};

use i18n::form::modem_view as t;

use super::dialogs::Dialog;
use super::radio_view::lamp;
use super::{App, main_window, ui};
use crate::Forms;
use crate::controls::{checked, selected, set_caption, set_checked, set_items};
use crate::forms::main::id as main_win;
use crate::forms::modem_view::{MIN_WIDTH, id as modem};
use crate::forms::radio_view::{SIGNAL_COLOR, TX_COLOR};
use portable::Every as Ticker;

/// How often the event loop looks whether to ask, and the pause after an answer.
const TICK: Duration = Duration::from_millis(125);
const PAUSE: Duration = Duration::from_millis(200);
/// A question without an answer is asked again.
const ANSWER: Duration = Duration::from_secs(5);
/// The spectrum shows so many dB below the end of the sound card's range.
const DEPTH: f32 = 90.0;

/// The window while it is open.
pub(super) struct ModemWindow {
    form: FormId,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    /// The modems of the list and the one shown.
    ports: Vec<PortId>,
    port: Option<PortId>,
    /// The question that waits for its answer, and the next one.
    asked: Option<(RequestId, Instant)>,
    next: Instant,
    /// What the core told last; None: nothing yet, or the modem does not run.
    told: Option<ModemView>,
}

impl ModemWindow {
    /// Another modem, or another core.
    fn clear(&mut self) {
        (self.asked, self.next, self.told) = (None, Instant::now(), None);
    }
}

struct ModemDialog;

impl Dialog for ModemDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == modem::DEVICE => {
                let i = selected(cx.root(), modem::DEVICE);
                if let Some(v) = &mut app.ui.modem_view {
                    v.port = i.and_then(|i| v.ports.get(i)).copied();
                    v.clear();
                }
                app.show_modem_view(cx);
                app.modem_view_wake(cx);
            }
            Event::Click(n) if n == modem::ON_TOP => {
                let on = checked(cx.root(), modem::ON_TOP) == Some(true);
                app.config.run.windows.modem_view_on_top = on;
                let form = cx.form();
                cx.set_on_top(form, on);
            }
            _ => {}
        }
        Flow::Continue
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
        app.ui.modem_view = None;
        app.config.run.windows.modem_view = main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::MODEM_VIEW, false);
        }
    }
}

/// How far the link is.
fn stage_text(v: &ModemView) -> String {
    let (own, other) = (&v.my_call, &v.path);
    match v.stage {
        ModemStage::Closed => t::CLOSED.text().into(),
        ModemStage::Free => t::FREE.text().into(),
        ModemStage::Waiting => i18n::tr!(t::WAITING, own),
        ModemStage::Calling => i18n::tr!(t::CALLING, own, other),
        ModemStage::Linked => i18n::tr!(t::LINKED, own, other),
        ModemStage::Ending => i18n::tr!(t::ENDING, own, other),
    }
}

/// "1:02:03", "2:03".
fn duration_text(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// The figures of `v` by the names of their controls.
fn values(v: &ModemView) -> [(&'static str, String); 10] {
    let level = |l: Option<paxcore::ModemLevel>| {
        l.map(|l| i18n::tr!(t::LEVEL_VALUE, l.level, l.rate)).unwrap_or_default()
    };
    let is_open = v.stage != ModemStage::Closed;
    // (a link of before is over: what it brought stays)
    let had_link = v.seconds > 0 || v.bytes_sent > 0 || v.bytes_heard > 0;
    let bytes = |bytes: u64| {
        let rate = bytes * 8 / u64::from(v.seconds.max(1));
        if had_link { i18n::tr!(t::BYTES_VALUE, bytes, rate) } else { String::new() }
    };
    let input = match v.clipped {
        _ if !is_open => String::new(),
        true => i18n::tr!(t::CLIPPED, v.input),
        false => format!("{} dB", v.input),
    };
    let frames = match v.damaged {
        _ if !is_open => String::new(),
        0 => v.frames.to_string(),
        damaged => i18n::tr!(t::FRAMES_VALUE, v.frames, damaged),
    };
    [
        (modem::LEVEL_SENT, level(v.sent)),
        (modem::LEVEL_HEARD, level(v.heard)),
        (modem::SNR, v.snr.map(|r| format!("{r} dB")).unwrap_or_default()),
        (modem::OFFSET, v.offset.map(|hz| format!("{hz:+} Hz")).unwrap_or_default()),
        (modem::INPUT, input),
        (modem::BYTES_SENT, bytes(v.bytes_sent)),
        (modem::BYTES_HEARD, bytes(v.bytes_heard)),
        (modem::WAITING, if had_link { v.waiting.to_string() } else { String::new() }),
        (modem::DURATION, if had_link { duration_text(v.seconds) } else { String::new() }),
        (modem::FRAMES, frames),
    ]
}

/// The two pictures.
fn show_pictures(root: &mut Control, v: &ModemView) {
    if let Some(Kind::Plot(p)) = root.find_mut(modem::SPECTRUM).map(|c| &mut c.kind) {
        // (255 is 0 dB, a step half a dB)
        let part = |&s: &u8| ((f32::from(s) - 255.0) / 2.0 / DEPTH + 1.0).clamp(0.0, 1.0);
        p.shape = PlotShape::Curve(v.spectrum.iter().map(part).collect());
        let step = if v.top > 4000 { 2000 } else { 1000 };
        let ticks = (step..v.top).step_by(step.into());
        let tick = |hz: u16| (f32::from(hz) / f32::from(v.top), format!("{hz} Hz"));
        p.ticks = ticks.map(tick).collect();
    }
    if let Some(Kind::Plot(p)) = root.find_mut(modem::POINTS).map(|c| &mut c.kind) {
        let points = v.points.iter().map(|p| p.map(|x| f32::from(x) / 127.0));
        p.shape = PlotShape::Points(points.collect());
    }
}

impl App {
    /// The modems that tell how they stand and are switched on, with their names.
    pub(super) fn view_modems(&self) -> Vec<(PortId, String)> {
        let ports = &self.model.ports;
        let of = |(d, port): (&config::Device, &PortId)| {
            let config::DeviceKind::Addon(v) = &d.kind else { return None };
            if d.disabled || !ports.views.contains(port) {
                return None;
            }
            let told = ports.radio.get(port).and_then(|r| r.first()).map(|r| r.name.as_str());
            let name = d.kind.name().filter(|n| !n.is_empty()).or(told).unwrap_or(&v.extension);
            let input = if v.input.is_empty() { "default" } else { &v.input };
            Some((*port, format!("{name} - {input}")))
        };
        self.config.devices.iter().zip(&ports.devices).filter_map(of).collect()
    }

    /// View › Modem: opens or closes the window.
    pub(super) fn toggle_modem_view(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(v) = &self.ui.modem_view {
            return cx.close(v.form, DialogResult::Cancel);
        }
        if self.view_modems().is_empty() {
            return;
        }
        let Ok(mut form) = forms.load(modem::FORM, cx.fonts()) else { return };
        let windows = &self.config.run.windows;
        let on_top = windows.modem_view_on_top;
        main_window::restore_position(&mut form, windows.modem_view, MIN_WIDTH, cx.fonts());
        form.layout(cx.fonts());
        if let Some(w) = form.window_mut() {
            w.stay_on_top = on_top;
        }
        set_checked(&mut form, modem::ON_TOP, on_top);
        let wake = self.wake.clone();
        self.ui.modem_view = Some(ModemWindow {
            form: self.dialogs.show(cx, form, ModemDialog),
            _ticker: Ticker::start("modem", TICK, move || wake()),
            ports: Vec::new(),
            port: None,
            asked: None,
            next: Instant::now(),
            told: None,
        });
        self.show_modem_view(cx);
        self.modem_view_wake(cx);
    }

    /// At each wake of the event loop: asks the core when it is time; without a modem the window
    /// closes.
    pub(super) fn modem_view_wake(&mut self, cx: &mut Context) {
        let Some(v) = &self.ui.modem_view else { return };
        let (form, before) = (v.form, v.ports.clone());
        let modems = self.view_modems();
        if modems.is_empty() {
            return cx.close(form, DialogResult::Cancel);
        }
        if modems.iter().map(|m| m.0).ne(before) {
            self.show_modem_view(cx);
        }
        let request = self.new_request();
        let Some(v) = &mut self.ui.modem_view else { return };
        let Some(port) = v.port else { return };
        let now = Instant::now();
        if v.asked.map_or(now >= v.next, |(_, at)| now >= at + ANSWER) {
            v.asked = Some((request, now));
            self.core.send(Command::ModemView { request, port });
        }
    }

    /// The connection to the core is new: no answer comes to what was asked before.
    pub(super) fn modem_view_lost(&mut self) {
        if let Some(v) = &mut self.ui.modem_view {
            v.clear();
        }
    }

    /// Another core with other modems.
    pub(super) fn modem_view_clear(&mut self, cx: &mut Context) {
        self.modem_view_lost();
        self.show_modem_view(cx);
    }

    /// The core's answer.
    pub(super) fn modem_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        port: PortId,
        told: Option<ModemView>,
    ) {
        let Some(v) = &mut self.ui.modem_view else { return };
        if v.port != Some(port) || v.asked.is_none_or(|(r, _)| r != request) {
            return;
        }
        (v.asked, v.next, v.told) = (None, Instant::now() + PAUSE, told);
        self.show_modem_view(cx);
    }

    /// The window as things are.
    pub(super) fn show_modem_view(&mut self, cx: &mut Context) {
        let modems = self.view_modems();
        let ports: Vec<PortId> = modems.iter().map(|m| m.0).collect();
        let Some(v) = &mut self.ui.modem_view else { return };
        let Some(root) = cx.get(v.form) else { return };
        let names: Vec<&str> = modems.iter().map(|m| m.1.as_str()).collect();
        if v.port.is_none_or(|p| !ports.contains(&p)) {
            v.port = ports.first().copied();
            v.clear();
        }
        if ports != v.ports || crate::controls::items(root, modem::DEVICE) != names {
            let place = ports.iter().position(|p| Some(*p) == v.port);
            set_items(root, modem::DEVICE, &names, place);
            v.ports = ports;
        }
        let nothing = ModemView { stage: ModemStage::Closed, ..ModemView::default() };
        let view = v.told.as_ref().unwrap_or(&nothing);
        set_caption(root, modem::STATE, &stage_text(view));
        lamp(root, modem::BUSY, view.hears.then_some(SIGNAL_COLOR));
        lamp(root, modem::TX, view.sends.then_some(TX_COLOR));
        for (name, text) in values(view) {
            set_caption(root, name, &text);
        }
        show_pictures(root, view);
    }
}
