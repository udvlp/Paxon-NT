//! Tools › Ping: TEST frames to a station, one after the other, and how long each took to come
//! back ([`paxcore::Command::Ping`]). A window beside the main window; opened while a station
//! of the stations heard is selected, it is for that one.

use paxcore::{Command, ConnectError, PortId, RequestId};
use widgets::Control;
use widgets::input::Event;
use widgets::lists::{self, Row};
use widgets::window::{Context, Flow, FormId};

use i18n::form::ping as t;

use super::connect_dlg::parse_call;
use super::dialogs::Dialog;
use super::heard::HeardTarget;
use super::{App, RadioChannel, ui};
use crate::Forms;
use crate::controls::{selected, set_caption, set_items, set_selected, set_text, text};
use crate::forms::ping::id as ping;
use crate::status_text::StatusText;

/// The frames of a series.
const COUNT: usize = 5;

/// The frame that waits for its answer.
struct Waiting {
    request: RequestId,
    port: PortId,
    my_call: String,
    path: String,
}

/// The window.
pub(super) struct PingDialog {
    /// The radio channels of its list, row by row.
    channels: Vec<RadioChannel>,
    /// The ms of each frame so far; None: no answer.
    results: Vec<Option<u32>>,
    waiting: Option<Waiting>,
    /// Why the series has ended early.
    error: Option<String>,
}

impl Dialog for PingDialog {
    fn event(&mut self, app: &mut App, _: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(n) => {
                if n == ping::CALL {
                    app.ping_station(self, cx.root());
                }
                self.show(cx.root());
            }
            Event::Click(n) if n == ping::START => {
                match self.waiting.take() {
                    Some(_) => {}
                    None => app.ping_start(self, cx.root()),
                }
                self.show(cx.root());
            }
            _ => {}
        }
        Flow::Continue
    }
}

impl PingDialog {
    fn sent(&mut self, next: Result<Waiting, String>) {
        match next {
            Ok(w) => self.waiting = Some(w),
            Err(e) => self.error = Some(e),
        }
    }

    /// The results and the button as things are.
    fn show(&self, root: &mut Control) {
        let row = |(i, ms): (usize, &Option<u32>)| {
            let ms = ms.map_or(t::SILENT.text().to_string(), |ms| format!("{ms} ms"));
            Row::new([(i + 1).to_string(), ms])
        };
        let mut rows: Vec<Row> = self.results.iter().enumerate().map(row).collect();
        if self.waiting.is_some() {
            rows.push(Row::new([(rows.len() + 1).to_string(), t::WAITING.text().to_string()]));
        }
        if let Some(lv) = root.find_list_mut(ping::RESULTS) {
            lv.rows = rows;
        }
        set_caption(root, ping::SUMMARY, &self.summary());
        let start = if self.waiting.is_some() { t::STOP } else { t::START };
        set_caption(root, ping::START, start.text());
        let filled = |n: &str| text(root, n).is_some_and(|s| !s.trim().is_empty());
        let ready = filled(ping::CALL)
            && filled(ping::MY_CALL)
            && selected(root, ping::CHANNEL).is_some_and(|i| i < self.channels.len());
        ui::set_enabled(root, ping::START, self.waiting.is_some() || ready);
    }

    fn summary(&self) -> String {
        if let Some(e) = &self.error {
            return e.clone();
        }
        if self.waiting.is_some() || self.results.is_empty() {
            return String::new();
        }
        let mut times: Vec<u32> = self.results.iter().flatten().copied().collect();
        times.sort_unstable();
        let (Some(least), Some(most)) = (times.first(), times.last()) else {
            return t::NONE.text().to_string();
        };
        let mean = times.iter().map(|&t| u64::from(t)).sum::<u64>() / times.len() as u64;
        i18n::tr!(t::SUMMARY, self.results.len(), times.len(), least, mean, most)
    }
}

impl App {
    /// The radio channels a ping can go out on: layer 2 is in the core there, or the device is
    /// an extension that has pings of its own.
    fn ping_channels(&self) -> Vec<RadioChannel> {
        let mut channels = self.own_channels(self.air_channels());
        let pings = &self.model.ports.pings;
        channels.retain(|c| c.radio.is_none() || pings.contains(&c.port));
        channels
    }

    /// Tools › Ping and the menu of the stations heard: the window, for the station selected
    /// there while they show.
    pub(super) fn open_ping(&mut self, forms: &Forms, cx: &mut Context) {
        if !self.core.pings() {
            return;
        }
        let target = self.heard_selected(cx);
        if let Some((form, d)) = self.dialogs.find_mut::<PingDialog>() {
            if let (Some(target), Some(root)) = (target, cx.get(form)) {
                (d.waiting, d.error) = (None, None);
                d.results.clear();
                take_target(root, &d.channels, &target);
                d.show(root);
            }
            cx.bring_to_front(form);
            cx.set_focus(form, ping::CALL);
            return;
        }
        let Ok(mut form) = forms.live_form(ping::FORM, None, cx.fonts()) else { return };
        let calls = self.own_calls();
        set_items(&mut form, ping::MY_CALL, &calls, (!calls.is_empty()).then_some(0));
        let stations = &self.config.run.history.stations;
        let calls: Vec<&str> = stations.iter().map(|s| s.call.as_str()).collect();
        set_items(&mut form, ping::CALL, &calls, (!calls.is_empty()).then_some(0));
        let channels = self.ping_channels();
        let names: Vec<&str> = channels.iter().map(|c| c.name.as_str()).collect();
        set_items(&mut form, ping::CHANNEL, &names, (!channels.is_empty()).then_some(0));
        let d = PingDialog { channels, results: Vec::new(), waiting: None, error: None };
        match &target {
            Some(target) => take_target(&mut form, &d.channels, target),
            None => self.ping_station(&d, &mut form),
        }
        d.show(&mut form);
        let form = self.dialogs.show(cx, form, d);
        cx.set_focus(form, ping::CALL);
    }

    /// A station of the history selects its channel.
    fn ping_station(&self, d: &PingDialog, root: &mut Control) {
        let call = text(root, ping::CALL).unwrap_or_default();
        let known = self.config.run.history.stations.iter();
        let port = known.clone().find(|s| s.call.eq_ignore_ascii_case(&call)).map(|s| &s.port);
        if let Some(i) = port.and_then(|p| d.channels.iter().position(|c| c.id == *p)) {
            set_selected(root, ping::CHANNEL, Some(i));
        }
    }

    /// Start: the first frame of a new series. An invalid call beeps, as in the connect dialog.
    fn ping_start(&mut self, d: &mut PingDialog, root: &Control) {
        let word = |n: &str| text(root, n).unwrap_or_default().trim().to_uppercase();
        let (my_call, path) = (word(ping::MY_CALL), word(ping::CALL));
        let my_call = parse_call(&my_call, true).filter(|c| ax25::Callsign::parse(c).is_some());
        let (Some(my_call), Some(_)) = (my_call, ax25::parse_path(&path)) else {
            return self.ui.host.beep();
        };
        let channel = selected(root, ping::CHANNEL).and_then(|i| d.channels.get(i));
        let Some(port) = channel.map(|c| c.port) else { return };
        d.results.clear();
        d.error = None;
        d.sent(self.ping_next(port, my_call, path));
    }

    /// Sends a frame of a series; Err: there is no connection to the core.
    fn ping_next(
        &mut self,
        port: PortId,
        my_call: String,
        path: String,
    ) -> Result<Waiting, String> {
        let request = self.new_request();
        let command = Command::Ping { request, port, my_call: my_call.clone(), path: path.clone() };
        if self.core.send(command) {
            Ok(Waiting { request, port, my_call, path })
        } else {
            Err(i18n::main::CORE_REQUEST_LOST.text().to_string())
        }
    }

    /// The core's answer: the next frame goes out. One to a series that was stopped does not
    /// count.
    pub(super) fn ping_told(
        &mut self,
        cx: &mut Context,
        request: RequestId,
        ms: Option<u32>,
        error: Option<ConnectError>,
    ) {
        let Some((form, d)) = self.dialogs.find_mut::<PingDialog>() else { return };
        let Some(w) = d.waiting.take_if(|w| w.request == request) else { return };
        match error {
            Some(e) => d.error = Some(e.text().to_string()),
            None => d.results.push(ms),
        }
        if error.is_none() && d.results.len() < COUNT {
            let next = self.ping_next(w.port, w.my_call, w.path);
            let Some((_, d)) = self.dialogs.find_mut::<PingDialog>() else { return };
            d.sent(next);
        }
        self.show_ping(cx, form);
    }

    /// The connection to the core is new, or it is another core: no answer comes any more.
    pub(super) fn ping_lost(&mut self, cx: &mut Context) {
        let Some((form, d)) = self.dialogs.find_mut::<PingDialog>() else { return };
        if d.waiting.take().is_some() {
            d.error = Some(i18n::main::CORE_REQUEST_LOST.text().to_string());
        }
        self.show_ping(cx, form);
    }

    /// At each wake of the event loop: the radio channels there are; with a core that does not
    /// know pings the window closes.
    pub(super) fn ping_wake(&mut self, cx: &mut Context) {
        let Some((form, _)) = self.dialogs.find_mut::<PingDialog>() else { return };
        if self.core.link_state().is_none_or(|l| l.connected) && !self.core.pings() {
            return cx.close(form, widgets::widget::DialogResult::Cancel);
        }
        let channels = self.ping_channels();
        let Some((_, d)) = self.dialogs.find_mut::<PingDialog>() else { return };
        let same = |(a, b): (&RadioChannel, &RadioChannel)| a.port == b.port && a.name == b.name;
        if channels.len() == d.channels.len() && channels.iter().zip(&d.channels).all(same) {
            return;
        }
        let Some(root) = cx.get(form) else { return };
        let port = selected(root, ping::CHANNEL).and_then(|i| d.channels.get(i)).map(|c| c.port);
        let names: Vec<&str> = channels.iter().map(|c| c.name.as_str()).collect();
        let place = match port {
            Some(port) => channels.iter().position(|c| c.port == port),
            None => (!channels.is_empty()).then_some(0),
        };
        set_items(root, ping::CHANNEL, &names, place);
        d.channels = channels;
        d.show(root);
    }

    /// The window in the language set now.
    pub(super) fn ping_language(&mut self, cx: &mut Context) {
        if let Some((form, _)) = self.dialogs.find_mut::<PingDialog>() {
            self.show_ping(cx, form);
        }
    }

    fn show_ping(&mut self, cx: &mut Context, form: FormId) {
        if let (Some((_, d)), Some(root)) = (self.dialogs.find_mut::<PingDialog>(), cx.get(form)) {
            d.show(root);
        }
    }

    /// The station selected in the list of the stations heard, while it shows.
    pub(super) fn heard_selected(&self, cx: &mut Context) -> Option<HeardTarget> {
        use crate::forms::main::id as main_win;
        if self.model.active != 0 {
            return None;
        }
        let root = cx.find(main_win::FORM).and_then(|id| cx.get(id))?;
        let row = root.find_list(main_win::HEARD).and_then(lists::selected_row)?;
        self.heard_target(row)
    }
}

/// The station and its channel in the fields; without that channel none is selected.
fn take_target(root: &mut Control, channels: &[RadioChannel], target: &HeardTarget) {
    set_text(root, ping::CALL, &target.path);
    set_selected(root, ping::CHANNEL, channels.iter().position(|c| c.port == target.port));
}
