//! The connect dialog: its ports (frame ports and the radio ports of link devices), its
//! history, and the connect it asks the core for.

use std::collections::BTreeSet;

use paxcore::Command;
use paxon::setup;
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::lists::{self, Row};
use widgets::widget::{DialogResult, Kind};
use widgets::window::{Context, Flow};

use crate::Forms;
use paxon::forms::connect::id as connect;
use paxon::forms::main::id as main_win;

use super::dialogs::Dialog;
use super::{App, HISTORY_LENGTH, PendingConnect, RadioChannel, actions, images, ui};

/// The connect dialog.
pub(super) struct ConnectDialog {
    /// The channel it connects, kept reserved for it.
    pub(super) channel: usize,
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
        let picked = match cx.root().find_mut(connect::PORTS) {
            Some(lv) if i < lv.list.rows.len() => {
                lists::select_row(&mut lv.list, Some(i));
                true
            }
            _ => false,
        };
        if !picked {
            app.ui.host.beep();
        }
        Some(Flow::UsedUp)
    }

    /// The channel reserved for the dialog is free again.
    fn closed(
        self: Box<Self>,
        app: &mut App,
        _: &Forms,
        _: &mut Context,
        _: DialogResult,
        _: &mut Control,
    ) {
        app.core.send(Command::Reserve { channel: self.channel, reserved: false });
    }
}

impl App {
    /// The radio channels in the order of the connect dialog: the frame ports that have been
    /// opened, and the radio ports of the link devices that have started, by device.
    fn radio_channels(&self) -> Vec<RadioChannel> {
        let mut out = Vec::new();
        let numbers: BTreeSet<u32> =
            self.ports.keys().chain(self.radio_ports.keys()).copied().collect();
        for no in numbers {
            if self.link_ports.contains(&no) {
                for r in self.radio_ports.get(&no).into_iter().flatten() {
                    out.push(RadioChannel {
                        port: no,
                        radio: Some(r.handle),
                        name: r.name.clone(),
                        id: r.id.clone(),
                    });
                }
            } else if let Some(i) = self.ports.get(&no).and_then(|s| s.info.as_ref()) {
                out.push(RadioChannel {
                    port: no,
                    radio: None,
                    name: self.axudp_name(no).unwrap_or_else(|| i.name.clone()),
                    id: i.id.clone(),
                });
            }
        }
        out
    }

    /// The radio channel's name of the AXUDP device on `port` with its name as set now (a
    /// new name does not restart the device); `None` for another device.
    fn axudp_name(&self, port: u32) -> Option<String> {
        let i = self.device_ports.iter().position(|&p| p == port)?;
        let config::DeviceKind::Axudp(a) = &self.config.devices.get(i)?.kind else { return None };
        let params = devices::axudp::AxudpParams {
            host: a.host.clone(),
            name: a.name.clone(),
            remote_port: a.remote_port.clamp(1, 65535) as u16,
            ..Default::default()
        };
        Some(params.radio_name())
    }

    /// Opens the connect dialog.
    pub(super) fn open_connect(&mut self, forms: &Forms, cx: &mut Context) {
        let mut dialog = match forms.live_form(connect::FORM, Some(0), cx.fonts()) {
            Ok(d) => d,
            Err(e) => {
                paxon::log::error(format_args!("connect: {e}"));
                return;
            }
        };
        // the picture on the left
        images::load_picture(cx.fonts(), &mut dialog, connect::IMAGE, "Connect.jpg");
        let monitor = self.active == 0;
        if monitor {
            dialog.set_caption(i18n::connect::UI_DESTINATION_TITLE.text());
            if let Some(l) = dialog.find_mut(connect::CALL_LABEL) {
                l.set_caption(i18n::connect::UI_DESTINATION.text());
            }
        }
        // own calls: the history first, then the others, then history entries no longer own
        let own: Vec<String> = self.config.my_calls.iter().map(|m| m.call.to_uppercase()).collect();
        let hist = &self.config.history.own_callsigns;
        let mut calls: Vec<String> = hist.iter().filter(|h| own.contains(h)).cloned().collect();
        calls.extend(own.iter().filter(|c| !calls.contains(c)).cloned().collect::<Vec<_>>());
        calls.extend(hist.iter().filter(|h| !own.contains(h) && !h.is_empty()).cloned());
        if let Some(c) = dialog.find_mut(connect::MY_CALL) {
            c.set_items(&calls, (!calls.is_empty()).then_some(0));
        }
        let stations = if monitor {
            &self.config.history.ui_destinations
        } else {
            &self.config.history.stations
        };
        if let Some(c) = dialog.find_mut(connect::CALL) {
            let calls: Vec<&str> = stations.iter().map(|s| s.call.as_str()).collect();
            c.set_items(&calls, (!calls.is_empty()).then_some(0));
        }
        let radio = self.radio_channels();
        if let Some(lv) = dialog.find_mut(connect::PORTS) {
            lv.list.rows = radio.iter().map(|r| Row::new([r.name.clone()])).collect();
            let first = stations.first().and_then(|s| radio.iter().position(|r| r.id == s.port));
            lists::select_row(
                &mut lv.list,
                if radio.is_empty() { None } else { Some(first.unwrap_or(0)) },
            );
        }
        // a path or call goes to the device in one command
        for name in [connect::CALL, connect::MY_CALL] {
            if let Some(Kind::ComboBox(c)) = dialog.find_mut(name).map(|c| &mut c.kind) {
                c.max_length = 250;
            }
        }
        check_connect_ok(&mut dialog);
        // the ports stay those of the list: a device that gets ready meanwhile does not
        // move them
        let channel = self.active;
        let d = ConnectDialog { channel, monitor, radio, pending: None, error: None };
        self.dialogs.show_modal(cx, dialog, d);
        // the channel is reserved; an incoming connect takes another channel
        self.core.send(Command::Reserve { channel, reserved: true });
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
        self.ask_on(forms, cx, dialog, caption, &text, &[ui::Button::Ok], actions::Pending::Info);
    }

    /// A station of the history selects its port.
    fn call_combo_change(&self, d: &ConnectDialog, dialog: &mut Control) {
        let text = dialog.find(connect::CALL).map(|c| c.text().to_string()).unwrap_or_default();
        let stations = if d.monitor {
            &self.config.history.ui_destinations
        } else {
            &self.config.history.stations
        };
        let Some(s) = stations.iter().find(|s| s.call.eq_ignore_ascii_case(&text)) else {
            return;
        };
        if let Some(i) = d.radio.iter().position(|r| r.id == s.port)
            && let Some(lv) = dialog.find_mut(connect::PORTS)
        {
            lists::select_row(&mut lv.list, Some(i));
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
            .find(connect::PORTS)
            .and_then(|lv| lists::selected_row(&lv.list))
            .and_then(|i| d.radio.get(i))
            .cloned()
        else {
            let caption = i18n::connect::MESSAGEBOX_CAPTION.text();
            let text = i18n::connect::NO_CHANNEL_SELECTED.text();
            self.ask(forms, cx, caption, text, &[ui::Button::Ok], actions::Pending::Info);
            return Flow::Continue;
        };
        let port = info.port;
        let path = if digis.is_empty() { call } else { format!("{call} {digis}") };
        if monitor {
            let m = &mut self.config.monitor;
            m.ui_destination = path.clone();
            m.ui_my_call = my_call.clone();
            m.ui_port = info.id.clone();
            self.core.send(Command::Settings(setup::core_settings_for_ports(
                &self.config,
                &self.device_ports,
            )));
            self.remember(&my_call, &path, &info.id, true);
            if let Some(id) = cx.find(main_win::FORM)
                && let Some(root) = cx.get(id)
            {
                self.status_update(root);
            }
            return Flow::Close(DialogResult::Ok);
        }
        self.core.send(match info.radio {
            Some(radio) => Command::ConnectRadio {
                channel: Some(channel),
                port,
                radio,
                my_call: my_call.clone(),
                path: path.clone(),
            },
            None => Command::Connect {
                channel: Some(channel),
                port,
                my_call: my_call.clone(),
                path: path.clone(),
            },
        });
        d.pending = Some(PendingConnect { my_call, path, port_id: info.id });
        // the dialog takes no input until the device has answered
        lock_connect_dialog(cx.root(), true);
        Flow::Continue
    }

    /// The history lists of the connect dialog.
    pub(super) fn remember(&mut self, my_call: &str, path: &str, port_id: &str, monitor: bool) {
        let own = &mut self.config.history.own_callsigns;
        own.retain(|c| c != my_call);
        own.insert(0, my_call.to_string());
        own.truncate(HISTORY_LENGTH);
        let list = if monitor {
            &mut self.config.history.ui_destinations
        } else {
            &mut self.config.history.stations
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
    let ports = dialog.find(connect::PORTS).is_some_and(|lv| !lv.list.rows.is_empty());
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
