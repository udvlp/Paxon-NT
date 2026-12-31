//! View › Waterfall: a window beside the main window that shows the spectrum of what a
//! soundmodem records, line by line, to tune the transceiver by. The core is asked for the new
//! lines while the window is open ([`paxcore::Command::Waterfall`]).

use portable::Every as Ticker;
use portable::time::{Duration, Instant};

use paxcore::{Command, PortId, RequestId, Waterfall};
use widgets::Control;
use widgets::input::Event;
use widgets::widget::{DialogResult, Kind, PlotShape};
use widgets::window::{Context, Flow, FormId};

use i18n::form::waterfall as t;

use super::dialogs::Dialog;
use super::{App, main_window, ui};
use crate::Forms;
use crate::controls::{checked, selected, set_checked, set_items};
use crate::forms::main::id as main_win;
use crate::forms::waterfall::{MIN_WIDTH, id as fall};

/// How often the event loop looks whether to ask, and the pause after an answer (the soundmodem
/// tells its lines four times a second).
const TICK: Duration = Duration::from_millis(125);
const PAUSE: Duration = Duration::from_millis(200);
/// A question without an answer is asked again.
const ANSWER: Duration = Duration::from_secs(5);
/// The lines kept: more than the height of a screen.
const KEPT: usize = 2400;
/// Colours go from so much below the noise up to so much above it, in half dB.
const BELOW: i32 = 6;
const ABOVE: i32 = 64;

/// The window while it is open.
pub(super) struct WaterfallWindow {
    form: FormId,
    /// Wakes the event loop.
    _ticker: Option<Ticker>,
    /// The soundmodems of the list and the one shown.
    ports: Vec<PortId>,
    port: Option<PortId>,
    /// The question that waits for its answer, and the next one.
    asked: Option<(RequestId, Instant)>,
    next: Instant,
    /// What the core has told; its last answer was that the soundmodem does not run.
    told: Waterfall,
    closed: bool,
}

impl WaterfallWindow {
    /// The connection to the core is new: no answer comes to what was asked before.
    fn ask_again(&mut self) {
        (self.asked, self.next) = (None, Instant::now());
    }

    /// Another soundmodem, or another core.
    fn clear(&mut self) {
        self.ask_again();
        (self.told, self.closed) = (Waterfall::default(), false);
    }
}

struct WaterfallDialog;

impl Dialog for WaterfallDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == fall::DEVICE => {
                let i = selected(cx.root(), fall::DEVICE);
                if let Some(w) = &mut app.ui.waterfall {
                    w.port = i.and_then(|i| w.ports.get(i)).copied();
                    w.clear();
                }
                app.show_waterfall(cx);
                app.waterfall_wake(cx);
            }
            Event::Click(n) if n == fall::ON_TOP => {
                let on = checked(cx.root(), fall::ON_TOP) == Some(true);
                app.config.run.windows.waterfall_on_top = on;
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
        app.ui.waterfall = None;
        app.config.run.windows.waterfall = main_window::position_of(root);
        if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            ui::set_action_checked(m, main_win::WATERFALL, false);
        }
    }
}

/// The noise of `lines`: the value half of them are below.
fn noise(lines: &[u8]) -> i32 {
    let mut count = [0usize; 256];
    lines.iter().for_each(|&v| count[usize::from(v)] += 1);
    let mut left = lines.len() / 2;
    let half = count.iter().position(|&n| {
        let here = n > left;
        left = left.saturating_sub(n);
        here
    });
    half.unwrap_or(0) as i32
}

/// The picture of `w`.
fn show_picture(root: &mut Control, w: &Waterfall, closed: bool) {
    let Some(Kind::Plot(p)) = root.find_mut(fall::PICTURE).map(|c| &mut c.kind) else { return };
    p.caption = if closed { t::CLOSED } else { t::PICTURE }.text().into();
    let dark = noise(&w.lines) - BELOW;
    let color = |&v: &u8| ((i32::from(v) - dark) * 255 / (BELOW + ABOVE)).clamp(0, 255) as u8;
    let place = |hz: u16| f32::from(hz) / f32::from(w.top.max(1));
    p.shape = PlotShape::Rows {
        width: w.width.max(1).into(),
        values: w.lines.iter().map(color).collect(),
        marks: w.marks.iter().map(|&hz| place(hz)).collect(),
    };
    let step = if w.top > 4000 { 2000 } else { 500 };
    let ticks = (step..w.top).step_by(step.into());
    p.ticks = ticks.map(|hz| (place(hz), format!("{hz} Hz"))).collect();
}

impl App {
    /// The soundmodems that are switched on, with their names; none with a core that does not
    /// tell the spectrum.
    pub(super) fn waterfall_modems(&self) -> Vec<(PortId, String)> {
        if !self.core.tells_waterfall() {
            return Vec::new();
        }
        let of = |(d, port): (&config::Device, &PortId)| {
            let config::DeviceKind::Soundmodem(s) = &d.kind else { return None };
            if d.disabled {
                return None;
            }
            let told = self.model.ports.radio.get(port).and_then(|r| r.first());
            let own = Some(s.name.as_str()).filter(|n| !n.is_empty());
            let name = own.or(told.map(|r| r.name.as_str())).unwrap_or("Soundmodem");
            let input = if s.input.is_empty() { "default" } else { &s.input };
            Some((*port, format!("{name} - {input}")))
        };
        self.config.devices.iter().zip(&self.model.ports.devices).filter_map(of).collect()
    }

    /// View › Waterfall: opens or closes the window.
    pub(super) fn toggle_waterfall(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(w) = &self.ui.waterfall {
            return cx.close(w.form, DialogResult::Cancel);
        }
        if self.waterfall_modems().is_empty() {
            return;
        }
        let Ok(mut form) = forms.load(fall::FORM, cx.fonts()) else { return };
        let windows = &self.config.run.windows;
        let on_top = windows.waterfall_on_top;
        main_window::restore_position(&mut form, windows.waterfall, MIN_WIDTH, cx.fonts());
        form.layout(cx.fonts());
        if let Some(w) = form.window_mut() {
            w.stay_on_top = on_top;
        }
        set_checked(&mut form, fall::ON_TOP, on_top);
        let wake = self.wake.clone();
        self.ui.waterfall = Some(WaterfallWindow {
            form: self.dialogs.show(cx, form, WaterfallDialog),
            _ticker: Ticker::start("waterfall", TICK, move || wake()),
            ports: Vec::new(),
            port: None,
            asked: None,
            next: Instant::now(),
            told: Waterfall::default(),
            closed: false,
        });
        self.show_waterfall(cx);
        self.waterfall_wake(cx);
    }

    /// At each wake of the event loop: asks the core when it is time; without a soundmodem the
    /// window closes.
    pub(super) fn waterfall_wake(&mut self, cx: &mut Context) {
        let Some(w) = &self.ui.waterfall else { return };
        let (form, before) = (w.form, w.ports.clone());
        let modems = self.waterfall_modems();
        if modems.is_empty() {
            // (a core not reached for the moment comes back)
            if self.core.tells_waterfall() {
                cx.close(form, DialogResult::Cancel);
            }
            return;
        }
        if modems.iter().map(|m| m.0).ne(before) {
            self.show_waterfall(cx);
        }
        let request = self.new_request();
        let Some(w) = &mut self.ui.waterfall else { return };
        let Some(port) = w.port else { return };
        let now = Instant::now();
        if w.asked.map_or(now >= w.next, |(_, at)| now >= at + ANSWER) {
            w.asked = Some((request, now));
            self.core.send(Command::Waterfall { request, port, from: w.told.next });
        }
    }

    /// The connection to the core is new.
    pub(super) fn waterfall_lost(&mut self) {
        if let Some(w) = &mut self.ui.waterfall {
            w.ask_again();
        }
    }

    /// Another core with other soundmodems; the window closes if it does not tell the spectrum.
    pub(super) fn waterfall_clear(&mut self, cx: &mut Context) {
        let Some(w) = &mut self.ui.waterfall else { return };
        w.clear();
        if self.core.tells_waterfall() {
            self.show_waterfall(cx);
        }
    }

    /// The core's answer.
    pub(super) fn waterfall_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        port: PortId,
        lines: Option<Waterfall>,
    ) {
        let Some(w) = &mut self.ui.waterfall else { return };
        if w.port != Some(port) || w.asked.is_none_or(|(r, _)| r != request) {
            return;
        }
        (w.asked, w.next) = (None, Instant::now() + PAUSE);
        let closed = lines.is_none();
        let news = closed != w.closed || lines.as_ref().is_some_and(|l| !l.is_empty());
        w.closed = closed;
        if let Some(lines) = lines {
            w.told.add(lines, KEPT);
        }
        if news {
            self.show_waterfall(cx);
        }
    }

    /// The window as things are.
    pub(super) fn show_waterfall(&mut self, cx: &mut Context) {
        let modems = self.waterfall_modems();
        let ports: Vec<PortId> = modems.iter().map(|m| m.0).collect();
        let Some(w) = &mut self.ui.waterfall else { return };
        let Some(root) = cx.get(w.form) else { return };
        let names: Vec<&str> = modems.iter().map(|m| m.1.as_str()).collect();
        if w.port.is_none_or(|p| !ports.contains(&p)) {
            w.port = ports.first().copied();
            w.clear();
        }
        if ports != w.ports || crate::controls::items(root, fall::DEVICE) != names {
            let place = ports.iter().position(|p| Some(*p) == w.port);
            set_items(root, fall::DEVICE, &names, place);
            w.ports = ports;
        }
        show_picture(root, &w.told, w.closed);
    }
}
