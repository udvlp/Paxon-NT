//! What the core reports: output, channel and port states, connects and disconnects, and the
//! sounds that go with them.

use paxcore::{ChannelNo, ConnStatus, DisconnectReason, Event as CoreEvent, OutputKind};
use services::sounds::SoundEvent;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use crate::ext;
use crate::forms::main::id as main_win;
use crate::status_text::StatusText;

use super::connect_dlg::{ConnectDialog, lock_connect_dialog};
use super::{App, PortState};

/// The status bar's pane of another window that sent in the channel (`show_sent_by`).
const SENT_BY_PANE: usize = 10;
/// The status bar's pane of the core (`show_link`).
const CORE_PANE: usize = 11;

impl App {
    /// The state of the core as a whole ([`paxcore::Snapshot`]): ports and channels as the
    /// events would have made them, without the sounds of their changes.
    fn apply_snapshot(&mut self, cx: &mut Context, main: FormId, s: paxcore::Snapshot) {
        // (a core of its own tells them with its state, also to a window that came later)
        if let Some(stations) = s.stations {
            self.stations_told(stations);
        }
        if s.channels.len() != self.model.channel_count() {
            self.channels_changed(cx, s.channels.len());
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
        }
        let face = cx.fonts().dialog(false);
        if let Some(root) = cx.get(main) {
            Self::show_link(root, self.link.as_ref(), &face);
            super::ui::set_action_enabled(root, main_win::CORE_STOP, self.link.is_some());
            let remote = self.link.as_ref().is_some_and(|l| !l.local);
            super::ui::set_action_enabled(root, main_win::CORE_FILES, remote);
            let local = self.link.as_ref().is_some_and(|l| l.local);
            super::ui::set_action_enabled(root, main_win::CORE_SERVICE, local);
        }
        let older = self.core_update_link();
        if let Some(root) = cx.get(main) {
            super::ui::set_action_enabled(root, main_win::CORE_UPDATE, older);
            self.show_core_switcher(root);
        }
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
    }

    /// A change for the core that did not go (no connection): the window says so; once the
    /// connection is back it shows the core's state again (CC-16).
    pub(super) fn change_sent(&mut self, sent: bool) {
        if !sent {
            self.ui.add_report(i18n::main::CORE_CHANGE_LOST.text().to_string());
            (self.wake)();
        }
    }

    /// The pane of the core in the status bar: the address of a core on another computer,
    /// "Core disconnected" while the connection is being made again; nothing for the local
    /// core connected or a core in this process.
    pub(super) fn show_link(
        root: &mut widgets::Control,
        link: Option<&paxcore::LinkState>,
        face: &widgets::font::Face,
    ) {
        use i18n::main as t;
        let (caption, hint) = match link {
            Some(l) if l.refused => (
                t::CORE_PANE_REFUSED.text().to_string(),
                i18n::tr!(t::CORE_PANE_REFUSED_HINT, &l.address),
            ),
            Some(l) if !l.connected => (
                t::CORE_PANE_LOST.text().to_string(),
                i18n::tr!(t::CORE_PANE_LOST_HINT, &l.address),
            ),
            Some(l) if !l.local => (l.address.clone(), i18n::tr!(t::CORE_PANE_HINT, &l.address)),
            _ => (String::new(), String::new()),
        };
        Self::core_pane(root, caption, hint, face);
        super::menu_marks::show_core(root, link);
    }

    /// The pane of the core shows `text` (how far a file to or from the core is).
    pub(super) fn show_core_pane(
        root: &mut widgets::Control,
        text: String,
        face: &widgets::font::Face,
    ) {
        Self::core_pane(root, text, String::new(), face);
    }

    /// The pane of another window that sent the last text in the active channel: its
    /// computer; no room when this window sent last or no other did (K-14).
    pub(super) fn show_sent_by(&self, root: &mut widgets::Control, face: &widgets::font::Face) {
        use i18n::main as t;
        let (caption, hint) = match self.sent_by.get(&self.model.active) {
            Some(by) => (i18n::tr!(t::SENT_BY, by), i18n::tr!(t::SENT_BY_HINT, by)),
            None => (String::new(), String::new()),
        };
        let size =
            if caption.is_empty() { 0 } else { widgets::theme::caption_width(&caption, face) + 8 };
        Self::set_pane(root, SENT_BY_PANE, |p| {
            p.framed = size > 0;
            p.size = size;
            p.caption = caption;
            p.hint = hint;
        });
    }

    /// This window sent text in channel `no`: the mark of another window goes.
    pub(super) fn sent_here(&mut self, cx: &mut Context, no: usize) {
        let face = cx.fonts().dialog(false);
        if self.sent_by.remove(&no).is_some()
            && let Some(main) = cx.find(main_win::FORM)
            && let Some(root) = cx.get(main)
        {
            self.show_sent_by(root, &face);
        }
    }

    fn core_pane(
        root: &mut widgets::Control,
        caption: String,
        hint: String,
        face: &widgets::font::Face,
    ) {
        let size =
            if caption.is_empty() { 0 } else { widgets::theme::caption_width(&caption, face) + 8 };
        Self::set_pane(root, CORE_PANE, |p| {
            p.framed = size > 0;
            p.size = size;
            p.caption = caption;
            p.hint = hint;
        });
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
                            self.play(event, channel);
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
                    if info.status == ConnStatus::Disconnected
                        && let Some(c) = self.model.channels.get_mut(no)
                    {
                        c.link = None;
                    }
                    if let Some(slot) = self.model.info_mut(no) {
                        *slot = info;
                    }
                }
                // the radio ports of a hostmode TNC or FlexNet for the connect dialog
                CoreEvent::RadioPorts { port, ports, version, .. } => {
                    self.model.ports.radio.insert(port, ports);
                    self.model.ports.versions.insert(port, version);
                }
                CoreEvent::LinkStatus { channel, status } => {
                    if let Some(c) = self.model.channels.get_mut(channel.get()) {
                        c.link = Some(status);
                    }
                }
                // the link inspector's (`ui_core_event`)
                CoreEvent::LinkStats { .. } => {}
                CoreEvent::PortStatus { port, status, detail, info } => {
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
                        .insert(port, PortState { status, detail, info: info.or(old) });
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
                    }
                }
                CoreEvent::Channels { count: n } => self.channels_changed(cx, n),
                CoreEvent::DisconnectAgain { channel } => {
                    self.play(SoundEvent::Disconnecting, channel.get());
                }
                CoreEvent::Message { text } => self.ui.add_report(text),
                CoreEvent::Sound { event, call } => self.play_sound(event, call.as_deref()),
                CoreEvent::Stations { stations: all } => self.stations_told(all),
                CoreEvent::Hardware { hardware, .. } => self.hardware_told(hardware),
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
                CoreEvent::UpdateProgram { version, by } => self.update_program(version, by),
                CoreEvent::CoreState { run, up, clients, reach, relay } => {
                    let at = std::time::Instant::now();
                    let state =
                        super::core_state::CoreState { at, run, up, clients, reach, relay };
                    self.core_state_told(cx, state);
                }
                CoreEvent::SentBy { channel, by } => {
                    let channel = channel.index();
                    self.sent_by.insert(channel, by);
                    let face = cx.fonts().dialog(false);
                    if channel == self.model.active
                        && let Some(root) = cx.get(main)
                    {
                        self.show_sent_by(root, &face);
                    }
                }
                CoreEvent::StationRefused { call, station, .. } => {
                    self.station_refused(&call, station);
                }
                CoreEvent::Connected { channel, outgoing } => {
                    let channel = channel.get();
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
                    let channel = channel.get();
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
                    self.play(event, channel.get());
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
                | CoreEvent::Unknown => {}
                CoreEvent::CoreSettings { settings, device_numbers, .. }
                | CoreEvent::CoreSettingsChanged { settings, device_numbers } => {
                    self.core_settings_told =
                        Some(super::core_settings::Told { settings, device_numbers });
                }
                // the change of this window came too late: the core's settings apply
                CoreEvent::CoreSettingsRefused { by, settings, device_numbers } => {
                    self.core_settings_told =
                        Some(super::core_settings::Told { settings, device_numbers });
                    self.ui.add_report(i18n::tr!(i18n::main::CORE_SETTINGS_REFUSED, by));
                }
                // a core that comes back (updated, its service restarted): the link
                // connects again
                CoreEvent::Stopped { restart } => self.core_ended |= !restart,
                CoreEvent::JournalPage { channel, lines, .. } => {
                    let console = self.console_of(channel.index());
                    if let Some(buf) = cx
                        .get(main)
                        .and_then(|root| root.find_mut(&console))
                        .and_then(|c| c.console_mut())
                    {
                        super::textbuffers::fill_console(buf, &lines);
                    }
                }
                CoreEvent::LogError { text } => crate::log::error(format_args!("{text}")),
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

#[cfg(test)]
mod tests {
    use widgets::font::Fonts;
    use widgets::widget::Kind;

    use super::*;

    fn pane(root: &widgets::Control) -> widgets::widget::Pane {
        let Some(Kind::StatusBar(panes)) = root.find(main_win::STATUS_BAR).map(|b| &b.kind) else {
            panic!("no status bar")
        };
        panes[CORE_PANE].clone()
    }

    /// The core's pane: nothing for a local core connected, the address of a core on another
    /// computer, "Core disconnected" while connecting again.
    #[test]
    fn the_status_bar_shows_the_core() {
        let fonts = Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let mut root = crate::forms::main::build(i18n::Language::German, &fonts);
        assert_eq!(pane(&root).size, 0);
        let mut s = paxcore::LinkState {
            address: "127.0.0.1:9453".into(),
            local: true,
            connected: true,
            generation: 0,
            program: String::new(),
            refused: false,
        };
        App::show_link(&mut root, Some(&s), &face);
        assert_eq!((pane(&root).size, pane(&root).framed), (0, false));
        s.connected = false;
        App::show_link(&mut root, Some(&s), &face);
        let p = pane(&root);
        assert_eq!(p.caption, "Getrennt");
        assert!(p.framed && p.size > widgets::theme::caption_width(&p.caption, &face));
        assert!(p.hint.contains("127.0.0.1:9453"), "{}", p.hint);
        // the core refused the key: said so, with where to enter another (K-18)
        s.refused = true;
        App::show_link(&mut root, Some(&s), &face);
        let p = pane(&root);
        assert_eq!(p.caption, "Schlüssel abgewiesen");
        assert!(p.hint.contains("Anderen Rechner hinzufügen"), "{}", p.hint);
        s.refused = false;
        s = paxcore::LinkState { address: "pi:9453".into(), local: false, connected: true, ..s };
        App::show_link(&mut root, Some(&s), &face);
        assert_eq!(pane(&root).caption, "pi:9453");
        App::show_link(&mut root, None, &face);
        assert_eq!(pane(&root).size, 0);
    }
}
