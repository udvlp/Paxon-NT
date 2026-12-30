//! Settings › Devices › Check: what the core finds out about the port of a device
//! ([`paxcore::Command::CheckPort`]), asked for again and again while the dialog is open, and a
//! ping to a station named there.

use std::time::Duration;

use paxcore::{Command, ConnectError, PortId, PortPoint, RequestId, Verdict};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{self, Row};
use widgets::window::{Context, Flow};

use i18n::form::port_check as t;

use super::App;
use super::connect_dlg::parse_call;
use super::dialogs::Dialog;
use super::ui;
use crate::Forms;
use crate::controls::{set_caption, set_items, text};
use crate::forms::port_check::id as check;
use crate::port_words;
use crate::status_text::StatusText;
use portable::Every as Ticker;

/// How often the core is asked.
const AGAIN: Duration = Duration::from_secs(2);

/// What has become of the ping.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ping {
    None,
    Waiting(RequestId),
    Answered(Option<u32>),
    Failed(ConnectError),
}

/// The dialog.
pub(super) struct PortCheckDialog {
    port: PortId,
    points: Vec<PortPoint>,
    ping: Ping,
    /// The core could send a ping on this port.
    pings: bool,
    /// Wakes the event loop to ask again.
    _ticker: Option<Ticker>,
    asked: portable::time::Instant,
}

impl Dialog for PortCheckDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) if n == check::POINTS => self.show_advice(cx.root()),
            Event::Change(_) => self.show_ping(cx.root()),
            Event::Click(n) if n == check::PING => {
                app.check_ping(self, cx.root());
                self.show_ping(cx.root());
            }
            _ => {}
        }
        Flow::Continue
    }
}

impl PortCheckDialog {
    /// The points as the core has told them. The point selected stays so; at first it is the
    /// first one that is wrong.
    fn show_points(&mut self, root: &mut Control, points: Vec<PortPoint>) {
        let Some(lv) = root.find_list_mut(check::POINTS) else { return };
        let name = |p: &PortPoint| port_words::point(&p.finding);
        let selected = lists::selected_row(lv).and_then(|i| self.points.get(i)).map(name);
        let row = |p: &PortPoint| {
            let cells = [name(p), port_words::verdict(p.verdict)].map(str::to_string).into_iter();
            Row::new(cells.chain([port_words::finding(&p.finding)]))
        };
        lv.rows = points.iter().map(row).collect();
        let place = selected
            .and_then(|s| points.iter().position(|p| name(p) == s))
            .or_else(|| points.iter().position(|p| p.verdict == Verdict::Bad))
            .or((!points.is_empty()).then_some(0));
        lists::select_row(lv, place);
        lv.focus = place;
        self.points = points;
        self.show_advice(root);
    }

    /// What to do about the point selected.
    fn show_advice(&self, root: &mut Control) {
        let row = root.find_list(check::POINTS).and_then(lists::selected_row);
        let point = row.and_then(|i| self.points.get(i));
        let advice = |p| port_words::advice(p).unwrap_or(i18n::tr!(t::NO_ADVICE));
        set_caption(root, check::ADVICE, point.map_or("", advice));
    }

    fn show_ping(&self, root: &mut Control) {
        let state = match self.ping {
            Ping::None => t::PING_HINT.text().to_string(),
            Ping::Waiting(_) => t::PING_WAITING.text().to_string(),
            Ping::Answered(Some(ms)) => i18n::tr!(t::PING_ANSWER, ms),
            Ping::Answered(None) => i18n::form::ping::NONE.text().to_string(),
            Ping::Failed(e) => e.text().to_string(),
        };
        set_caption(root, check::PING_STATE, &state);
        let filled = text(root, check::CALL).is_some_and(|s| !s.trim().is_empty());
        let waits = matches!(self.ping, Ping::Waiting(_));
        ui::set_enabled(root, check::CALL, self.pings);
        ui::set_enabled(root, check::PING, self.pings && filled && !waits);
    }
}

impl App {
    /// The button of the device page: `name` is the device as the list has it.
    pub(super) fn open_port_check(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        port: PortId,
        name: &str,
    ) {
        let Ok(mut form) = forms.live_form(check::FORM, None, cx.fonts()) else { return };
        set_caption(&mut form, check::DEVICE, name);
        let stations = &self.config.run.history.stations;
        let calls: Vec<&str> = stations.iter().map(|s| s.call.as_str()).collect();
        set_items(&mut form, check::CALL, &calls, None);
        let wake = self.wake.clone();
        let d = PortCheckDialog {
            port,
            points: Vec::new(),
            ping: Ping::None,
            // (layer 2 is in the device there: no frames of one's own)
            pings: self.core.pings() && !self.model.ports.link.contains(&port),
            _ticker: Ticker::start("port check", AGAIN, move || wake()),
            asked: portable::time::Instant::now(),
        };
        d.show_ping(&mut form);
        self.dialogs.show_modal(cx, form, d);
        self.ask_port_check(port);
    }

    fn ask_port_check(&mut self, port: PortId) {
        let request = self.new_request();
        self.core.send(Command::CheckPort { request, port });
    }

    /// At each wake of the event loop: asks again when it is time.
    pub(super) fn port_check_wake(&mut self) {
        let Some((_, d)) = self.dialogs.find_mut::<PortCheckDialog>() else { return };
        // (the thread's ticks come a little early or late)
        if d.asked.elapsed() < AGAIN * 3 / 4 {
            return;
        }
        d.asked = portable::time::Instant::now();
        let port = d.port;
        self.ask_port_check(port);
    }

    /// The core's answer.
    pub(super) fn port_check_told(
        &mut self,
        cx: &mut Context,
        port: PortId,
        points: Vec<PortPoint>,
    ) {
        let Some((form, d)) = self.dialogs.find_mut::<PortCheckDialog>() else { return };
        if d.port == port
            && d.points != points
            && let Some(root) = cx.get(form)
        {
            d.show_points(root, points);
        }
    }

    /// Sends a ping to the station named. An invalid call beeps, as in the connect dialog.
    fn check_ping(&mut self, d: &mut PortCheckDialog, root: &Control) {
        let path = text(root, check::CALL).unwrap_or_default().trim().to_uppercase();
        let own = self.own_calls().into_iter().find_map(|c| parse_call(&c, true));
        let (Some(my_call), Some(_)) = (own, ax25::parse_path(&path)) else {
            return self.ui.host.beep();
        };
        let request = self.new_request();
        if self.core.send(Command::Ping { request, port: d.port, my_call, path }) {
            d.ping = Ping::Waiting(request);
        }
    }

    /// The core's answer to a ping of the dialog.
    pub(super) fn check_ping_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        ms: Option<u32>,
        error: Option<ConnectError>,
    ) {
        let Some((form, d)) = self.dialogs.find_mut::<PortCheckDialog>() else { return };
        if d.ping != Ping::Waiting(request) {
            return;
        }
        d.ping = error.map_or(Ping::Answered(ms), Ping::Failed);
        if let Some(root) = cx.get(form) {
            d.show_ping(root);
        }
    }

    /// The connection to the core is new, or it is another core: it no longer knows the ping,
    /// and the check is asked for again.
    pub(super) fn port_check_lost(&mut self, cx: &mut Context) {
        let Some((form, d)) = self.dialogs.find_mut::<PortCheckDialog>() else { return };
        if matches!(d.ping, Ping::Waiting(_)) {
            d.ping = Ping::None;
        }
        if let Some(root) = cx.get(form) {
            d.show_ping(root);
        }
    }
}
