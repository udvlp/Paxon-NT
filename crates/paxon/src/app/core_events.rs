//! What the core reports: output, channel and port states, connects and disconnects, and the
//! sounds that go with them.

use paxcore::{ConnStatus, DisconnectReason, Event as CoreEvent, OutputKind};
use services::sounds::SoundEvent;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use paxon::ext;
use paxon::forms::main::id as main_win;

use super::connect_dlg::{ConnectDialog, lock_connect_dialog};
use super::{App, PortState};

impl App {
    /// The state of the core as a whole ([`paxcore::Snapshot`]): ports and channels as the
    /// events would have made them, without the sounds of their changes.
    fn apply_snapshot(&mut self, cx: &mut Context, main: FormId, s: paxcore::Snapshot) {
        if s.channels.len() != self.model.channels.len() {
            self.channels_changed(cx, s.channels.len().saturating_sub(1));
        }
        for p in s.ports {
            // the devices removed or disabled meanwhile are not shown
            let index = self.model.ports.device_index(p.port);
            if index.and_then(|i| self.config.devices.get(i)).is_none_or(|d| d.disabled) {
                continue;
            }
            if let Some(r) = p.radio {
                self.model.ports.radio.insert(p.port, r.ports);
                self.model.ports.versions.insert(p.port, r.version);
            }
            let state = PortState { status: p.status, text: p.text, info: p.info };
            self.model.ports.states.insert(p.port, state);
        }
        for c in s.channels {
            let no = c.info.channel;
            if let Some(ch) = self.model.channels.get_mut(no) {
                ch.link = c.link;
            }
            if let Some(u) = self.model.channel_ui_mut(no) {
                u.progress = c.transfer;
                u.busy = c.can_cancel;
                u.queue = c.send_queue;
                u.waiting = c.waiting;
            }
            let name = self.station_name(&c.info.call);
            if let Some(root) = cx.get(main) {
                Self::update_button(root, &c.info, name.as_deref(), self.images.shown);
            }
            if let Some(slot) = self.model.info_mut(no) {
                *slot = c.info;
            }
        }
        if let Some(root) = cx.get(main) {
            self.status_update(root);
        }
    }

    /// Plays `event` with the station of a channel; later if its call is not known yet.
    pub(super) fn play(&mut self, event: SoundEvent, channel: usize) {
        match self.model.info(channel).map(|i| i.call.as_str()) {
            Some(call) if !call.is_empty() => {
                let call = call.to_string();
                self.play_sound(event, Some(&call));
            }
            _ => self.sounds_later.push((event, channel)),
        }
    }

    /// A new id for a command the program waits for an answer to.
    pub(super) fn new_request(&mut self) -> paxcore::RequestId {
        self.last_request = self.last_request.wrapping_add(1);
        paxcore::RequestId(self.last_request)
    }

    /// Plays the sound of `event` for a connection with `call` (None: none): the station's
    /// own setting from the copy of the station database, else the global one.
    pub(super) fn play_sound(&self, event: SoundEvent, call: Option<&str>) {
        let db = self.stations.borrow();
        let folder = self.folders().sounds;
        let src = ext::SoundSource { db: &db, sounds: &self.config.sounds, folder: &folder };
        self.sounds.play_event(event, call, &src);
    }

    pub(super) fn core_events(&mut self, cx: &mut Context) {
        // without the main window (not there yet, or gone) the events wait for it
        let Some(main) = cx.find(main_win::FORM) else {
            return;
        };
        let events = self.core.take_events();
        if events.is_empty() {
            return;
        }
        let mut activate = None;
        for e in events {
            self.ui_core_event(cx, &e);
            match e {
                CoreEvent::Output { channel, kind, text } => {
                    if let Some(root) = cx.get(main) {
                        self.write(root, channel, kind, &text);
                    }
                    if kind == OutputKind::Received && channel > 0 {
                        self.model.mark_received(channel);
                        if sounds_for_received(&text) {
                            let event = if channel == self.model.active {
                                SoundEvent::RxActive
                            } else {
                                SoundEvent::RxInactive
                            };
                            self.play(event, channel);
                        }
                    }
                }
                CoreEvent::Channel(info) => {
                    let old = self.model.info(info.channel).map(|i| i.status);
                    if old != Some(info.status) {
                        match info.status {
                            ConnStatus::Connecting if info.outgoing => {
                                self.play_sound(SoundEvent::Connecting, Some(&info.call));
                            }
                            ConnStatus::Disconnecting => {
                                self.play_sound(SoundEvent::Disconnecting, Some(&info.call));
                            }
                            _ => {}
                        }
                    }
                    let name = self.station_name(&info.call);
                    if let Some(root) = cx.get(main) {
                        Self::update_button(root, &info, name.as_deref(), self.images.shown);
                    }
                    if info.status == ConnStatus::Disconnected
                        && let Some(c) = self.model.channels.get_mut(info.channel)
                    {
                        c.link = None;
                    }
                    if let Some(slot) = self.model.info_mut(info.channel) {
                        *slot = info;
                    }
                }
                // the radio ports of a hostmode TNC or FlexNet for the connect dialog
                CoreEvent::RadioPorts { port, ports, version, .. } => {
                    self.model.ports.radio.insert(port, ports);
                    self.model.ports.versions.insert(port, version);
                }
                CoreEvent::LinkStatus { channel, status } => {
                    if let Some(c) = self.model.channels.get_mut(channel) {
                        c.link = Some(status);
                    }
                }
                // the link inspector's (`ui_core_event`)
                CoreEvent::LinkStats { .. } => {}
                CoreEvent::PortStatus { port, status, text, info } => {
                    // a removed or disabled device's last word
                    let index = self.model.ports.device_index(port);
                    if index.and_then(|i| self.config.devices.get(i)).is_none_or(|d| d.disabled) {
                        self.model.ports.states.remove(&port);
                        continue;
                    }
                    let old = self.model.ports.states.get(&port).and_then(|s| s.info.clone());
                    self.model
                        .ports
                        .states
                        .insert(port, PortState { status, text, info: info.or(old) });
                    // the device page shows the new state
                    let view = self.model.ports.view(port);
                    if let Some((id, s)) =
                        self.dialogs.find_mut::<super::settings_dlg::SettingsWindow>()
                        && let Some(root) = cx.get(id)
                    {
                        s.d.port_status(root, port, view);
                    }
                }
                CoreEvent::ConnectResult { request, channel, result } => {
                    // the answer to the dialog's connect, not to another one
                    let asked = self.dialogs.find_mut::<ConnectDialog>().and_then(|(form, d)| {
                        d.pending.take_if(|p| p.request == request).map(|p| (form, p))
                    });
                    if let Some((dialog, p)) = asked {
                        match result {
                            Ok(()) => {
                                self.remember(&p.my_call, &p.path, &p.port_id, false);
                                cx.close(dialog, DialogResult::Ok);
                                activate = Some(channel);
                            }
                            Err(err) => {
                                // the message on the dialog, which stays open
                                if let Some(d) = cx.get(dialog) {
                                    lock_connect_dialog(d, false);
                                }
                                if let Some((_, d)) = self.dialogs.find_mut::<ConnectDialog>() {
                                    d.error = Some(err.to_string());
                                }
                            }
                        }
                    }
                }
                CoreEvent::Channels { count: n } => self.channels_changed(cx, n),
                CoreEvent::DisconnectAgain { channel } => {
                    self.play(SoundEvent::Disconnecting, channel);
                }
                CoreEvent::Message { text } => self.ui.add_report(text),
                CoreEvent::Sound { event, call } => self.play_sound(event, call.as_deref()),
                CoreEvent::Stations { stations: all } => self.stations_told(all),
                CoreEvent::Hardware { hardware, .. } => self.hardware_told(hardware),
                CoreEvent::StationsNotSaved { error: e } => self.stations_not_saved(&e),
                CoreEvent::Station { call, station } => self.station_told(&call, station),
                CoreEvent::Connected { channel, outgoing } => {
                    self.model.mark_received(channel);
                    let event =
                        if outgoing { SoundEvent::ConnectedOut } else { SoundEvent::ConnectedIn };
                    self.play(event, channel);
                    // the taskbar button flashes while the main window is not visible; for a
                    // station calling in also while another program is in front
                    if outgoing {
                        cx.flash_if_minimized(main);
                    } else {
                        cx.flash_if_inactive(main);
                    }
                }
                CoreEvent::Disconnected { channel, reason } => {
                    self.model.mark_received(channel);
                    let event = if reason == DisconnectReason::Normal {
                        SoundEvent::Disconnected
                    } else {
                        SoundEvent::LinkFailure
                    };
                    self.play(event, channel);
                }
                CoreEvent::PathChanged { channel, reconnect } => {
                    let event =
                        if reconnect { SoundEvent::Disconnected } else { SoundEvent::ConnectedOut };
                    self.play(event, channel);
                }
                CoreEvent::LineMark { channel, mark } => {
                    let console = self.console_of(channel);
                    if let Some(buf) = cx
                        .get(main)
                        .and_then(|root| root.find_mut(&console))
                        .and_then(|c| c.console.as_mut())
                    {
                        buf.set_gutter_image(buf.cursor_y(), paxon::resources::gutter_image(mark));
                    }
                }
                // the actions mark it (ui_core_event)
                CoreEvent::BoxListLine { .. }
                | CoreEvent::Transfer { .. }
                | CoreEvent::CanCancel { .. }
                | CoreEvent::SendQueue { .. }
                | CoreEvent::LinksSaved { links: _ }
                | CoreEvent::Stopped
                | CoreEvent::Unknown => {}
                CoreEvent::JournalPage { channel, lines, .. } => {
                    let console = self.console_of(channel);
                    if let Some(buf) = cx
                        .get(main)
                        .and_then(|root| root.find_mut(&console))
                        .and_then(|c| c.console.as_mut())
                    {
                        super::textbuffers::fill_console(buf, &lines);
                    }
                }
                CoreEvent::LogError { text } => paxon::log::error(format_args!("{text}")),
                CoreEvent::Snapshot { snapshot, .. } => self.apply_snapshot(cx, main, *snapshot),
            }
        }
        // sounds of channels whose call came after the event (incoming connects)
        for (event, channel) in std::mem::take(&mut self.sounds_later) {
            let call = self.model.info(channel).map(|i| i.call.clone());
            self.play_sound(event, call.as_deref().filter(|c| !c.is_empty()));
        }
        if let Some(no) = activate {
            self.activate(cx, no);
        }
        self.ui_after_events(cx);
        if let Some(root) = cx.get(main) {
            self.status_update(root);
            self.update_images(root);
        }
    }
}

/// Whether received text sounds: not for text that holds only line ends (each a CR on the air,
/// a line without text).
pub(super) fn sounds_for_received(text: &str) -> bool {
    text.chars().any(|c| c != '\n')
}
