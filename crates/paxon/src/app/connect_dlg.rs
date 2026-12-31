//! The connect dialog: its ports (frame ports and the radio ports of link devices), its
//! history, and the connect it asks the core for.

use crate::setup;
use paxcore::{ChannelNo, Command, NODE_RADIO_ID};
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::lists::{self, Row};
use widgets::widget::{DialogResult, Kind};
use widgets::window::{Context, Flow};

use crate::Forms;
use crate::forms::connect::id as connect;
use crate::forms::main::id as main_win;

use super::dialogs::Dialog;
use super::heard::HeardTarget;
use super::{App, HISTORY_LENGTH, PendingConnect, RadioChannel, actions, main_window, ui};

/// The connect dialog.
pub(super) struct ConnectDialog {
    /// The channel it connects, kept reserved for it; None: opened on the monitor, the
    /// connect takes the next free channel.
    pub(super) channel: Option<ChannelNo>,
    /// Opened for the monitor: it sets the destination of the UI frames.
    monitor: bool,
    /// The ports of its list, row by row, as they were when it opened.
    radio: Vec<RadioChannel>,
    /// The connect asked of the core, until it answers (`CoreEvent::ConnectResult`).
    pub(super) pending: Option<PendingConnect>,
    /// A connect that failed: its message, shown on the dialog.
    pub(super) error: Option<String>,
}

impl Dialog for ConnectDialog {
    fn event(&mut self, app: &mut App, forms: &Forms, cx: &mut Context, event: &Event) -> Flow {
        match event {
            Event::Change(name) => {
                if name == connect::CALL {
                    app.call_combo_change(self, cx.root());
                }
                check_connect_ok(cx.root());
                Flow::Continue
            }
            Event::Click(name) if name == connect::OK => app.connect_ok(forms, cx, self),
            _ => Flow::Continue,
        }
    }

    /// F1..F12 pick the port; a key without a port beeps.
    fn key(
        &mut self,
        app: &mut App,
        _: &Forms,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let Key::F(n @ 1..=12) = key else { return None };
        if mods != Mods::default() {
            return None;
        }
        let i = n as usize - 1;
        let picked = match cx.root().find_list_mut(connect::PORTS) {
            Some(lv) if i < lv.rows.len() => {
                lists::select_row(lv, Some(i));
                true
            }
            _ => false,
        };
        if !picked {
            app.ui.host.beep();
        }
        Some(Flow::UsedUp)
    }

    /// Its size is kept for the next time; the channel reserved for it is free again.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        _: DialogResult,
        root: &mut Control,
    ) {
        app.config.run.windows.connect = main_window::position_of(root).size_only();
        if let Some(channel) = self.channel {
            app.core.send(Command::Reserve { channel, reserved: false });
        }
    }
}

impl App {
    /// The radio channels in the order of the connect dialog: the frame ports that have been
    /// opened, and the radio ports of the link devices that have started, by device.
    pub(super) fn radio_channels(&self) -> Vec<RadioChannel> {
        self.model.ports.radio_channels(|port, reported| self.radio_name_now(port, reported))
    }

    /// The radio channels frames are heard and sent on: all but that of the node, which runs
    /// inside the core.
    pub(super) fn air_channels(&self) -> Vec<RadioChannel> {
        let mut channels = self.radio_channels();
        channels.retain(|c| c.id != NODE_RADIO_ID);
        channels
    }

    /// Whether `port` is for PaxNet alone, as its settings say.
    fn is_node_only(&self, port: paxcore::PortId) -> bool {
        let Some(info) = self
            .model
            .ports
            .device_index(port)
            .and_then(|i| crate::specs::device_spec(&self.config.devices.get(i)?.kind))
            .map(|s| s.info())
        else {
            return false;
        };
        self.config.running_paxnet().is_some_and(|n| info.is_node_only(n))
    }

    /// Whether `port` is lent to another Paxon.
    pub(super) fn is_lent(&self, port: paxcore::PortId) -> bool {
        let device = self.model.ports.device_index(port).and_then(|i| self.config.devices.get(i));
        device.is_some_and(config::Device::is_lent)
    }

    /// Those of `channels` that are for the program, too: not for PaxNet alone, not lent.
    pub(super) fn own_channels(&self, mut channels: Vec<RadioChannel>) -> Vec<RadioChannel> {
        channels.retain(|c| !self.is_node_only(c.port) && !self.is_lent(c.port));
        channels
    }

    /// The filter of the monitor for the status bar, its callsigns and its radio channel; empty:
    /// it shows all.
    pub(super) fn monitor_filter(&self) -> String {
        let m = &self.config.monitor;
        let channel = self.radio_channels().into_iter().find(|c| c.id == m.filter_port);
        let name = channel.map(|c| c.name).filter(|_| !m.filter_port.is_empty());
        let parts: Vec<String> =
            [Some(m.filter_calls.clone()), name].into_iter().flatten().collect();
        let parts: Vec<&str> = parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
        if parts.is_empty() || !self.core.filters_monitor() {
            return String::new();
        }
        i18n::tr!(i18n::channel::MONITOR_FILTER, parts.join(", "))
    }

    /// The name of the radio channel of `port` that it `reported`, with the name of the device
    /// as set now (a new one does not restart the device): in place of the address or the serial
    /// port, for a hostmode TNC and FlexNet after the names of their own channels.
    fn radio_name_now(&self, port: paxcore::PortId, reported: &str) -> String {
        let device = self.model.ports.device_index(port).and_then(|i| self.config.devices.get(i));
        let Some(kind) = device.map(|d| &d.kind) else { return reported.to_string() };
        match (crate::specs::device_spec(kind), kind.name()) {
            (Some(spec), _) => spec.info().name,
            (None, None | Some("")) => reported.to_string(),
            (None, Some(name)) => format!("{reported} {name}"),
        }
    }

    /// The own calls to choose from: the history first, then the others, then history entries
    /// no longer own.
    pub(super) fn own_calls(&self) -> Vec<String> {
        let own: Vec<String> = self.config.my_calls.iter().map(|m| m.call.to_uppercase()).collect();
        let hist = &self.config.run.history.own_callsigns;
        let mut calls: Vec<String> = hist.iter().filter(|h| own.contains(h)).cloned().collect();
        calls.extend(own.iter().filter(|c| !calls.contains(c)).cloned().collect::<Vec<_>>());
        calls.extend(hist.iter().filter(|h| !own.contains(h) && !h.is_empty()).cloned());
        calls
    }

    /// Opens the connect dialog.
    pub(super) fn open_connect(&mut self, forms: &Forms, cx: &mut Context) {
        self.open_connect_to(forms, cx, None);
    }

    /// Opens the connect dialog, with the station `target` of the stations heard also on the
    /// monitor for a connect.
    pub(super) fn open_connect_to(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        target: Option<&HeardTarget>,
    ) {
        let mut dialog = match forms.live_form(connect::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => {
                crate::log::error(format_args!("connect: {e}"));
                return;
            }
        };
        let monitor = self.model.active == 0 && target.is_none();
        if monitor {
            dialog.set_caption(i18n::connect::UI_DESTINATION_TITLE.text());
            if let Some(l) = dialog.find_mut(connect::CALL_LABEL) {
                l.set_caption(i18n::connect::UI_DESTINATION.text());
            }
        }
        let calls = self.own_calls();
        if let Some(c) = dialog.find_mut(connect::MY_CALL) {
            c.set_items(&calls, (!calls.is_empty()).then_some(0));
        }
        let stations = if monitor {
            &self.config.run.history.ui_destinations
        } else {
            &self.config.run.history.stations
        };
        if let Some(c) = dialog.find_mut(connect::CALL) {
            let calls: Vec<&str> = stations.iter().map(|s| s.call.as_str()).collect();
            c.set_items(&calls, (!calls.is_empty()).then_some(0));
            if let Some(t) = target {
                c.set_text(&t.path);
            }
        }
        let radio = self.own_channels(self.radio_channels());
        let node_only = target.is_some_and(|t| self.is_node_only(t.port));
        if let Some(lv) = dialog.find_list_mut(connect::PORTS) {
            lv.rows = radio.iter().map(|r| Row::new([r.name.clone()])).collect();
            let first = match target {
                // (one that PaxNet alone has heard is reached through it)
                Some(t) => t
                    .channel(&radio)
                    .or_else(|| radio.iter().position(|r| node_only && r.id == NODE_RADIO_ID)),
                None => stations.first().and_then(|s| radio.iter().position(|r| r.id == s.port)),
            };
            lists::select_row(lv, if radio.is_empty() { None } else { Some(first.unwrap_or(0)) });
        }
        // a path or call goes to the device in one command
        for name in [connect::CALL, connect::MY_CALL] {
            if let Some(Kind::ComboBox(c)) = dialog.find_mut(name).map(|c| &mut c.kind) {
                c.max_length = 250;
            }
        }
        check_connect_ok(&mut dialog);
        let size = self.config.run.windows.connect.size_only();
        let least = dialog.window().map_or(0, |w| w.min_width);
        main_window::restore_position(&mut dialog, size, least, cx.fonts());
        // the ports stay those of the list: a device that gets ready meanwhile does not
        // move them
        let channel = ChannelNo::new(self.model.active);
        let d = ConnectDialog { channel, monitor, radio, pending: None, error: None };
        let form = self.dialogs.show_modal(cx, dialog, d);
        // the station of the last connect is selected: typing replaces it
        cx.set_focus(form, connect::CALL);
        // the channel is reserved; an incoming connect takes another channel
        if let Some(channel) = channel {
            self.core.send(Command::Reserve { channel, reserved: true });
        }
    }

    /// The connect of the dialog failed (a message box); the dialog stays open.
    pub(super) fn connect_failed(&mut self, forms: &Forms, cx: &mut Context) {
        let Some((dialog, text)) = self
            .dialogs
            .find_mut::<ConnectDialog>()
            .and_then(|(form, d)| d.error.take().map(|e| (form, e)))
        else {
            return;
        };
        if cx.get(dialog).is_none() {
            return;
        }
        let caption = i18n::connect::MESSAGEBOX_CAPTION.text();
        self.ask_on(forms, cx, dialog, caption, &text, &[ui::Button::Ok], actions::no_answer);
    }

    /// A station of the history selects its port.
    fn call_combo_change(&self, d: &ConnectDialog, dialog: &mut Control) {
        let text = dialog.find(connect::CALL).map(|c| c.text().to_string()).unwrap_or_default();
        let stations = if d.monitor {
            &self.config.run.history.ui_destinations
        } else {
            &self.config.run.history.stations
        };
        let Some(s) = stations.iter().find(|s| s.call.eq_ignore_ascii_case(&text)) else {
            return;
        };
        if let Some(i) = d.radio.iter().position(|r| r.id == s.port)
            && let Some(lv) = dialog.find_list_mut(connect::PORTS)
        {
            lists::select_row(lv, Some(i));
        }
    }

    /// OK in the connect dialog.
    fn connect_ok(&mut self, forms: &Forms, cx: &mut Context, d: &mut ConnectDialog) -> Flow {
        if d.pending.is_some() {
            return Flow::Continue;
        }
        let (channel, monitor) = (d.channel, d.monitor);
        let dialog = cx.root();
        let text =
            |name: &str| dialog.find(name).map(|c| c.text()).unwrap_or("").trim().to_uppercase();
        // an invalid SSID is not dropped silently: a beep, no connect
        let Some(my_call) = parse_call(&text(connect::MY_CALL), true) else {
            self.ui.host.beep();
            return Flow::Continue;
        };
        let station = text(connect::CALL);
        let (call, digis) = match station.split_once(' ') {
            Some((c, d)) => (c.to_string(), d.trim().to_string()),
            None => (station.clone(), String::new()),
        };
        let Some(call) = parse_call(&call, false) else {
            self.ui.host.beep();
            return Flow::Continue;
        };
        if my_call.is_empty() || call.is_empty() {
            return Flow::Continue;
        }
        let Some(info) = dialog
            .find_list(connect::PORTS)
            .and_then(lists::selected_row)
            .and_then(|i| d.radio.get(i))
            .cloned()
        else {
            let caption = i18n::connect::MESSAGEBOX_CAPTION.text();
            let text = i18n::connect::NO_CHANNEL_SELECTED.text();
            self.ask(forms, cx, caption, text, &[ui::Button::Ok], actions::no_answer);
            return Flow::Continue;
        };
        let port = info.port;
        let path = if digis.is_empty() { call } else { format!("{call} {digis}") };
        if monitor {
            let m = &mut self.config.monitor;
            m.ui_destination = path.clone();
            m.ui_my_call = my_call.clone();
            m.ui_port = info.id.clone();
            self.core.send(Command::Settings {
                settings: setup::core_settings_for_ports(&self.config, &self.model.ports.devices),
            });
            self.remember(&my_call, &path, &info.id, true);
            if let Some(id) = cx.find(main_win::FORM)
                && let Some(root) = cx.get(id)
            {
                self.status_update(root);
            }
            return Flow::Close(DialogResult::Ok);
        }
        let request = self.new_request();
        let sent = self.core.send(Command::Connect {
            request,
            channel,
            port,
            radio: info.radio,
            my_call: my_call.clone(),
            path: path.clone(),
        });
        if !sent {
            // (no answer would come: the dialog stays as it is)
            d.error = Some(i18n::main::CORE_REQUEST_LOST.text().to_string());
            (self.wake)();
            return Flow::Continue;
        }
        d.pending = Some(PendingConnect { request, my_call, path, port_id: info.id });
        // the dialog takes no input until the device has answered
        lock_connect_dialog(cx.root(), true);
        Flow::Continue
    }

    /// The history lists of the connect dialog, those of the core the window runs on.
    pub(super) fn remember(&mut self, my_call: &str, path: &str, port_id: &str, monitor: bool) {
        let own = &mut self.config.run.history.own_callsigns;
        own.retain(|c| c != my_call);
        own.insert(0, my_call.to_string());
        own.truncate(HISTORY_LENGTH);
        let list = if monitor {
            &mut self.config.run.history.ui_destinations
        } else {
            &mut self.config.run.history.stations
        };
        list.retain(|s| s.call != path);
        list.insert(0, config::MruStation { call: path.to_string(), port: port_id.to_string() });
        list.truncate(HISTORY_LENGTH);
    }
}

/// A call as the connect dialog takes it: an SSID 0..15 ("-0" dropped for the station, kept
/// as typed for the own call); None for an invalid SSID.
pub(super) fn parse_call(s: &str, own: bool) -> Option<String> {
    match s.split_once('-') {
        None => Some(s.to_string()),
        Some((c, n)) => match n.parse::<u8>() {
            Ok(n) if n <= 15 => {
                Some(if n == 0 && !own { c.to_string() } else { format!("{c}-{n}") })
            }
            _ => None,
        },
    }
}

/// OK of the connect dialog needs a port, a station and an own call.
pub(super) fn check_connect_ok(dialog: &mut Control) {
    let filled = |d: &Control, n: &str| d.find(n).is_some_and(|c| !c.text().is_empty());
    let ports = dialog.find_list(connect::PORTS).is_some_and(|lv| !lv.rows.is_empty());
    let ok = ports && filled(dialog, connect::CALL) && filled(dialog, connect::MY_CALL);
    ui::set_enabled(dialog, connect::OK, ok);
}

/// The controls of the connect dialog off while the connect is made, on again (OK by
/// [`check_connect_ok`]) when it failed.
pub(super) fn lock_connect_dialog(dialog: &mut Control, lock: bool) {
    for n in [connect::CANCEL, connect::CALL, connect::MY_CALL, connect::PORTS] {
        ui::set_enabled(dialog, n, !lock);
    }
    if lock {
        ui::set_enabled(dialog, connect::OK, false);
    } else {
        check_connect_ok(dialog);
    }
}
