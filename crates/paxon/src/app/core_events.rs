//! What the core reports: output, channel and port states, connects and disconnects, and the
//! sounds that go with them.

use paxcore::{ChannelNo, ConnStatus, DisconnectReason, Event as CoreEvent, OutputKind};
use services::sounds::SoundEvent;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use crate::forms::main::id as main_win;
use crate::state;
use crate::status_text::StatusText;

use super::connect_dlg::{ConnectDialog, lock_connect_dialog};
use super::{App, PortState};

impl App {
    /// The state of the core as a whole ([`paxcore::Snapshot`]): ports and channels as the
    /// events would have made them, without the sounds of their changes.
    fn apply_snapshot(&mut self, cx: &mut Context, main: FormId, s: paxcore::Snapshot) {
        // (a core of its own tells them with its state, also to a window that came later)
        if let Some(stations) = s.stations {
            self.stations_told(stations);
        }
        match s.beacons {
            Some(beacons) => self.beacons_told(cx, beacons),
            None => self.beacon_told(cx, s.beacon),
        }
        if s.channels.len() != self.model.channel_count() {
            self.channels_changed(cx, s.channels.len());
        }
        for p in s.ports {
            // also those of devices the window does not know yet: the core's settings come
            // after its state, and `take_core_settings` drops what is not in them
            if let Some(r) = p.radio {
                self.model.ports.radio_told(p.port, r);
            }
            let state = PortState { status: p.status, detail: p.detail, info: p.info };
            self.model.ports.states.insert(p.port, state);
        }
        for c in s.channels {
            let no = c.info.channel.get();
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

    /// Plays `event` with the station of a channel, and shows its notification; later if its
    /// call is not known yet.
    pub(super) fn play(&mut self, cx: &Context, event: SoundEvent, channel: usize) {
        match self.model.info(channel).map(|i| i.call.as_str()) {
            Some(call) if !call.is_empty() => {
                let call = call.to_string();
                self.play_sound(event, Some(&call));
                self.note(cx, event, Some(&call));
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
        let src = state::SoundSource { db: &db, sounds: &self.config.sounds, folder: &folder };
        self.sounds.play_event(event, call, &src);
    }

    /// The connection to a core in another process: shown in the status bar; connected again
    /// without what came meanwhile (the link resumes where it can), the client asks for the
    /// state of the core again.
    fn link_changed(&mut self, cx: &mut Context, main: FormId) {
        let state = self.core.link_state();
        if state == self.link {
            return;
        }
        let again = match (&self.link, &state) {
            (Some(old), Some(new)) => new.connected && new.generation != old.generation,
            _ => false,
        };
        let old = std::mem::replace(&mut self.link, state);
        self.core_state_link(old.as_ref());
        if again {
            self.requests_lost(cx);
            self.request_state();
        } else if self.link.as_ref().is_some_and(|l| l.connected) {
            // resumed: what could not be asked for meanwhile
            self.next_journals();
        }
        if let Some(root) = cx.get(main) {
            Self::show_link(root, self.link.as_ref());
            super::ui::set_action_enabled(root, main_win::CORE_STOP, self.link.is_some());
            let remote = self.link.as_ref().is_some_and(|l| !l.local);
            super::ui::set_action_enabled(root, main_win::CORE_FILES, remote);
        }
        let older = self.older_core().is_some();
        if let Some(root) = cx.get(main) {
            super::ui::set_action_enabled(root, main_win::CORE_UPDATE, older);
            self.show_core_switcher(root);
        }
        self.ui.core_updates.installing = None;
        self.show_update(cx);
        self.link_band_changed(cx);
    }

    /// The link asks for the state anew (a new generation): what this window asked before has
    /// no answer coming. The connect dialog takes input again, the transfers of files end with
    /// a message (CC-17).
    pub(super) fn requests_lost(&mut self, cx: &mut Context) {
        let text = i18n::main::CORE_REQUEST_LOST.text().to_string();
        if let Some((dialog, d)) = self.dialogs.find_mut::<ConnectDialog>()
            && d.pending.take().is_some()
        {
            d.error = Some(text.clone());
            if let Some(root) = cx.get(dialog) {
                lock_connect_dialog(root, false);
            }
        }
        self.files_lost(cx, &text);
        self.node_view_lost();
        self.radio_view_lost();
        self.modem_view_lost();
        self.waterfall_lost();
        self.ping_lost(cx);
        self.port_check_lost(cx);
        self.program_servers_lost();
        self.clients_lost(cx, &text);
        self.devices_changed = None;
        self.given.clear();
        if let Some(request) = self.ui.other_ports {
            self.other_ports_told(cx, request, &[], &text);
        }
    }

    /// A change for the core that did not go (no connection): the window says so; once the
    /// connection is back it shows the core's state again (CC-16).
    pub(super) fn change_sent(&mut self, sent: bool) {
        if !sent {
            self.ui.add_report(i18n::main::CORE_CHANGE_LOST.text().to_string());
            (self.wake)();
        }
    }

    /// The core connected, lost or refusing the key: the core switcher at the right end of the
    /// menu bar shows it (the status bar no longer does).
    pub(super) fn show_link(root: &mut widgets::Control, link: Option<&paxcore::LinkState>) {
        super::menu_marks::show_core(root, link);
    }

    pub(super) fn core_events(&mut self, cx: &mut Context) {
        // without the main window (not there yet, or gone) the events wait for it
        let Some(main) = cx.find(main_win::FORM) else {
            return;
        };
        self.link_changed(cx, main);
        let events = self.core.take_events();
        if events.is_empty() {
            return;
        }
        // what only another window shows (pictures of a modem, several a second) leaves the
        // main window as it is
        let elsewhere = |e: &CoreEvent| {
            matches!(
                e,
                CoreEvent::ModemView { .. }
                    | CoreEvent::Waterfall { .. }
                    | CoreEvent::NodeState { .. }
                    | CoreEvent::Frames { .. }
                    | CoreEvent::LinkStats { .. }
            )
        };
        let main_changes = !events.iter().all(elsewhere);
        let mut activate = None;
        for e in events {
            self.ui_core_event(cx, &e);
            match e {
                CoreEvent::Output { channel, kind, text } => {
                    let channel = channel.index();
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
                            self.play(cx, event, channel);
                            self.note_text(cx, event, channel, &text);
                        }
                    }
                }
                CoreEvent::Channel { info } => {
                    let no = info.channel.get();
                    let old = self.model.info(no).map(|i| i.status);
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
                    if matches!(info.status, ConnStatus::Disconnected | ConnStatus::Connecting) {
                        self.files.link_ended(no);
                    }
                    if info.status == ConnStatus::Disconnected
                        && let Some(c) = self.model.channels.get_mut(no)
                    {
                        c.link = None;
                    }
                    if info.status == ConnStatus::Disconnected
                        && let Some(c) = self.model.channel_ui_mut(no)
                    {
                        c.rate = 0;
                    }
                    if let Some(slot) = self.model.info_mut(no) {
                        *slot = info;
                    }
                }
                // the radio ports of a hostmode TNC or FlexNet for the connect dialog
                CoreEvent::RadioPorts { port, device_name, version, ports, pings, views } => {
                    let told = paxcore::RadioPorts { device_name, version, ports, pings, views };
                    self.model.ports.radio_told(port, told);
                    self.node_devices_changed(cx);
                }
                CoreEvent::LinkStatus { channel, status } => {
                    if let Some(c) = self.model.channels.get_mut(channel.get()) {
                        c.link = Some(status);
                    }
                }
                // the link inspector's (`ui_core_event`)
                CoreEvent::LinkStats { .. } => {}
                CoreEvent::SignalStats { port, stats, .. } => self.signal_told(cx, port, stats),
                CoreEvent::Heard { revision, stations, .. } => {
                    self.heard_told(cx, revision, stations)
                }
                CoreEvent::Beacons { beacons } => self.beacons_told(cx, beacons),
                // (for a window of before; with the list it is told already)
                CoreEvent::Beacon { state } => {
                    if !self.core.keeps_beacons() {
                        self.beacon_told(cx, state);
                    }
                }
                CoreEvent::NodeState { request, state } => self.node_told(cx, request, *state),
                CoreEvent::RadioState { request, port, radio } => {
                    self.radio_told(cx, request, port, radio)
                }
                CoreEvent::ModemView { request, port, view } => {
                    self.modem_told(cx, request, port, view.map(|v| *v))
                }
                CoreEvent::Waterfall { request, port, lines } => {
                    self.waterfall_told(cx, request, port, lines)
                }
                CoreEvent::PortCheck { port, points, .. } => {
                    self.port_check_told(cx, port, points)
                }
                CoreEvent::PingResult { request, ms, error } => {
                    self.check_ping_told(cx, request, ms, error);
                    self.ping_told(cx, request, ms, error)
                }
                CoreEvent::ProgramServers { request, kiss, agwpe } => {
                    self.program_servers_told(cx, request, kiss, agwpe)
                }
                CoreEvent::Frames { request, last, frames } => {
                    self.follow_told(cx, request, last, &frames);
                    self.frames_told(cx, request, last, frames)
                }
                CoreEvent::PortStatus { port, status, detail, info } => {
                    // a removed or disabled device's last word; another state of a device
                    // not known is that of one another window has just added or enabled, whose
                    // settings come next
                    let index = self.model.ports.device_index(port);
                    if status == paxcore::DeviceStatus::Inactive
                        && index
                            .and_then(|i| self.config.devices.get(i))
                            .is_none_or(|d| d.disabled)
                    {
                        self.model.ports.states.remove(&port);
                        continue;
                    }
                    let old = self.model.ports.states.get(&port).and_then(|s| s.info.clone());
                    self.model
                        .ports
                        .states
                        .insert(port, PortState { status, detail, info: info.or(old) });
                    // the device page shows the new state
                    self.device_page_state(cx, port);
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
                                activate = channel.map(ChannelNo::get);
                            }
                            Err(err) => {
                                // the message on the dialog, which stays open
                                if let Some(d) = cx.get(dialog) {
                                    lock_connect_dialog(d, false);
                                }
                                if let Some((_, d)) = self.dialogs.find_mut::<ConnectDialog>() {
                                    d.error = Some(StatusText::text(err).to_string());
                                }
                            }
                        }
                    } else if self.radio_connect_told(request, result) {
                        activate = channel.map(ChannelNo::get);
                    }
                }
                CoreEvent::Channels { count: n } => self.channels_changed(cx, n),
                CoreEvent::DisconnectAgain { channel } => {
                    self.play(cx, SoundEvent::Disconnecting, channel.get());
                }
                CoreEvent::Message { text } => self.ui.add_report(text),
                CoreEvent::Sound { event, call } => {
                    self.play_sound(event, call.as_deref());
                    self.note(cx, event, call.as_deref());
                }
                CoreEvent::Stations { stations: all } => self.stations_told(all),
                CoreEvent::Hardware { hardware, .. } => self.hardware_told(cx, hardware),
                CoreEvent::OtherPorts { request, ports, error } => {
                    self.other_ports_told(cx, request, &ports, &error)
                }
                // (for a core that borrows a port)
                CoreEvent::LentPorts { .. }
                | CoreEvent::PortBorrowed { .. }
                | CoreEvent::Loan { .. } => {}
                CoreEvent::SerialPorts { ports, .. } => self.serial_ports_told(cx, ports),
                CoreEvent::Uploaded { request, path, error } => {
                    self.uploaded(cx, request, path, error)
                }
                CoreEvent::Folder { request, path, entries, error } => {
                    self.folder_told(cx, request, path, entries, error)
                }
                CoreEvent::Downloaded { request, offset, size, data, error, .. } => {
                    self.downloaded(cx, request, offset, size, data, error)
                }
                CoreEvent::Clients { request, clients, key, error, relay, reach } => {
                    self.clients_told(cx, request, clients, key, error, relay, reach)
                }
                CoreEvent::StationsNotSaved { error: e } => self.stations_not_saved(&e),
                CoreEvent::Report { text } => self.ui.report_of_core(text),
                CoreEvent::Station { call, station } => self.station_told(&call, station),
                // (the echo of the change, Event::Station, tells it)
                CoreEvent::StationChanged { .. } => {}
                // (the text another window sent is in the console)
                CoreEvent::SentBy { .. } => {}
                CoreEvent::UpdateProgram { version, by } => self.update_program(version, by),
                CoreEvent::CorrectionFile { channel, name, lines, file } => {
                    self.correction_told(channel, name, lines, file)
                }
                CoreEvent::CoreState { run, up, clients, reach, relay } => {
                    let at = portable::time::Instant::now();
                    let state =
                        super::core_state::CoreState { at, run, up, clients, reach, relay };
                    self.core_state_told(cx, state);
                }
                CoreEvent::StationRefused { call, station, .. } => {
                    self.station_refused(&call, station);
                }
                CoreEvent::Connected { channel, outgoing } => {
                    let channel = channel.get();
                    self.model.mark_received(channel);
                    let event =
                        if outgoing { SoundEvent::ConnectedOut } else { SoundEvent::ConnectedIn };
                    self.play(cx, event, channel);
                    // the taskbar button flashes while the main window is not visible; for a
                    // station calling in also while another program is in front
                    if outgoing {
                        cx.flash_if_minimized(main);
                    } else {
                        cx.flash_if_inactive(main);
                    }
                }
                CoreEvent::Disconnected { channel, reason } => {
                    let channel = channel.get();
                    self.files.link_ended(channel);
                    self.model.mark_received(channel);
                    let event = if reason == DisconnectReason::Normal {
                        SoundEvent::Disconnected
                    } else {
                        SoundEvent::LinkFailure
                    };
                    self.play(cx, event, channel);
                }
                CoreEvent::PathChanged { channel, reconnect } => {
                    let event =
                        if reconnect { SoundEvent::Disconnected } else { SoundEvent::ConnectedOut };
                    self.play(cx, event, channel.get());
                }
                CoreEvent::LineMark { channel, mark } => {
                    let console = self.console_of(channel.index());
                    if let Some(buf) = cx
                        .get(main)
                        .and_then(|root| root.find_mut(&console))
                        .and_then(|c| c.console_mut())
                    {
                        buf.set_gutter_image(buf.cursor_y(), crate::resources::gutter_image(mark));
                    }
                }
                // the actions mark it (ui_core_event)
                CoreEvent::BoxListLine { .. }
                | CoreEvent::Transfer { .. }
                | CoreEvent::CanCancel { .. }
                | CoreEvent::SendQueue { .. }
                | CoreEvent::LinksSaved { links: _ }
                // (the link to a core of its own takes these)
                | CoreEvent::Session { .. }
                | CoreEvent::Resumed { .. }
                // (for Paxon Remote: the window makes its text blocks itself)
                | CoreEvent::TextKeys { .. }
                | CoreEvent::Unknown => {}
                // (asked only to know that the core has taken the settings before it)
                CoreEvent::CoreSettings { request, .. } if self.given_answered(request) => {}
                CoreEvent::CoreSettings { settings, device_numbers, folders, .. } => {
                    self.core_folders = folders;
                    self.core_settings_told = Some(super::core_settings::Told {
                        settings,
                        device_numbers,
                        ..Default::default()
                    });
                }
                CoreEvent::CoreSettingsChanged { settings, device_numbers } => {
                    // (a change of this window refused before it in the same go stays refused)
                    let before = self.core_settings_told.take().unwrap_or_default();
                    self.core_settings_told =
                        Some(super::core_settings::Told { settings, device_numbers, ..before });
                }
                // the change of this window came too late: the core's settings apply
                CoreEvent::CoreSettingsRefused { by, settings, device_numbers } => {
                    let Some(take_back) = self.given_refused() else { continue };
                    // (if the change that was first has been told in the same go: its numbers,
                    // a core up to 4.0.4065 has those this window has sent with its own)
                    let first = self.core_settings_told.take();
                    let device_numbers = first
                        .filter(|t| t.settings == settings)
                        .map_or(device_numbers, |t| t.device_numbers);
                    self.core_settings_told = Some(super::core_settings::Told {
                        settings,
                        device_numbers,
                        refused: true,
                        take_back,
                    });
                    self.ui.add_report(i18n::tr!(i18n::main::CORE_SETTINGS_REFUSED, by));
                }
                // a core that comes back (updated, its service restarted): the link
                // connects again
                CoreEvent::Stopped { restart } => self.core_ended |= !restart,
                CoreEvent::JournalPage { request, lines, .. } => {
                    self.journal_came(cx.get(main), request, &lines)
                }
                CoreEvent::LogError { text } => crate::log::error(format_args!("{text}")),
                CoreEvent::Snapshot { snapshot, .. } => self.apply_snapshot(cx, main, *snapshot),
            }
        }
        // sounds of channels whose call came after the event (incoming connects)
        for (event, channel) in std::mem::take(&mut self.sounds_later) {
            let call = self.model.info(channel).map(|i| i.call.clone());
            let call = call.as_deref().filter(|c| !c.is_empty());
            self.play_sound(event, call);
            self.note(cx, event, call);
        }
        if let Some(no) = activate {
            self.activate(cx, no);
        }
        self.ui_after_events(cx);
        if main_changes && let Some(root) = cx.get(main) {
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
