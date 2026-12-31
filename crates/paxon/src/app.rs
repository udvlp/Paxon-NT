//! The running program: the main window wired to the core, the channels and the connect
//! dialog. The core is `paxon-core`, a process of its own reached over TCP, whose link wakes
//! the event loop; its events go to the consoles, the channel buttons and the status bar.

use portable::time::Instant;
use std::path::PathBuf;

use config::Config;
use paxcore::{ChannelNo, Command, ConnStatus, Console, CoreLink};
use services::sounds::SoundEvent;
use widgets::input::{Event, Key, Mods};
use widgets::widget::{self, DialogResult};
use widgets::window::{AppEvent, Context, Flow};

use crate::Forms;
use crate::forms::main::id as main_win;
use crate::forms::send_file::id as send;

use main_action::MainAction;
use main_window::focused_console;

#[cfg(test)]
mod action_tests;
mod actions;
mod boxlist;
mod calibration;
mod channel;
mod channels;
mod ports;
mod program_servers;
#[cfg(any(test, feature = "scenes"))]
#[cfg_attr(not(test), allow(dead_code, unused_imports))]
mod testing;

use ports::PortState;
#[cfg(not(target_family = "wasm"))]
mod backup_dlg;
mod beacon;
mod connect_dlg;
mod core_dlg;
mod core_events;
mod core_favorites_dlg;
mod core_files;
mod core_service;
mod core_settings;
mod core_state;
mod core_switch;
mod core_switcher;
pub(crate) mod core_update;
mod correction;
mod dialogs;
mod dragdrop;
mod exit_ask;
#[cfg(any(test, feature = "scenes"))]
#[cfg_attr(not(test), allow(dead_code))]
mod fake_core;
mod follow;
mod heard;
mod images;
mod info_command;
mod inspect;
mod language;
mod link_band;
mod main_action;
mod main_window;
mod menu_marks;
mod model;
mod modem_view;
mod node_dlg;
mod node_view;
mod notes;
#[cfg(target_family = "wasm")]
mod page;
mod ping_dlg;
mod port_check_dlg;
mod radio_view;
mod recording;
mod remote_cut;
mod remote_dlg;
#[cfg(any(test, feature = "scenes"))]
pub mod scenes;
mod sendfile_dlg;
mod serial_ports;
mod settings_dlg;
mod signal;
#[cfg_attr(target_family = "wasm", path = "app/splash_none.rs")]
mod splash;
mod splitters;
mod start;
mod station_pages;
mod stations;
#[cfg(test)]
mod tests;
mod textbuffers;
mod ui;
pub(crate) mod updates;
mod waterfall;

pub use dialogs::restore_columns;
#[cfg(target_family = "wasm")]
pub use main_window::restore_panels;
#[cfg(not(target_family = "wasm"))]
pub use main_window::restore_placement;
pub use main_window::{build_main_window, editor_gutter};
#[cfg(target_family = "wasm")]
pub use page::{page_items, page_writes};
pub use start::Deps;

/// Entries kept in the history lists of the connect dialog.
const HISTORY_LENGTH: usize = 50;

/// Name of the console in the output panel that shows the monitor while channel 0 is active.
const MONITOR_VIEW: &str = main_win::MONITOR_VIEW;

fn console_name(no: usize) -> String {
    main_win::console(no)
}

fn input_name(no: usize) -> String {
    main_win::input_line(no)
}

fn button_name(no: usize) -> String {
    main_win::channel_button(no)
}

/// A port of the connect dialog: a frame port, or one radio port of a link device.
#[derive(Clone, Debug)]
struct RadioChannel {
    port: paxcore::PortId,
    /// The radio port of a link device ([`RadioPort::handle`]).
    radio: Option<paxcore::RadioId>,
    name: String,
    /// Stored in the history and as UI port.
    id: String,
}

/// A connect asked for in the connect dialog, waiting for the core's answer.
struct PendingConnect {
    /// The id of the connect command; the answer carries it.
    request: paxcore::RequestId,
    my_call: String,
    path: String,
    port_id: String,
}

pub struct App {
    core: Box<dyn CoreLink>,
    /// Wakes the UI thread (`AppEvent::Wake`) from another thread.
    wake: paxcore::Waker,
    /// The sound output: the program plays the sounds of its events and those the core asks
    /// for (`Event::Sound`) by its settings and its copy of the station database.
    sounds: services::sounds::Sounds,
    /// The copy of the station database (stations.rs).
    stations: stations::StationCopy,
    /// The changes of stations this window has sent and not yet heard back, by call: the
    /// revisions of the stations sent, oldest first (CC-20).
    own_station_changes: std::collections::HashMap<String, Vec<u64>>,
    /// Sounds waiting for the call of their channel.
    sounds_later: Vec<(SoundEvent, usize)>,
    /// Settings told by a core of its own, taken over with the next wake (core_settings.rs).
    core_settings_told: Option<core_settings::Told>,
    /// What this window last changed of the devices, should the core refuse it.
    devices_changed: Option<core_settings::DevicesChanged>,
    /// The settings given to the core without an answer yet, the oldest first.
    given: Vec<core_settings::Given>,
    /// The ports of the devices were told to the core, whose settings are the same as before:
    /// they go to it all the same.
    numbers_sent: bool,
    /// The folders on the core's computer that empty ones in its settings mean, as the core
    /// has told them.
    core_folders: Option<paxcore::DefaultFolders>,
    /// The journals still to be fetched from the core (textbuffers.rs).
    journals: textbuffers::Fetch,
    /// The revision of the core's settings as the core last told them (of its text, not of
    /// the window's reading of it), the base of a change given back; None: not told yet,
    /// nothing goes to the core (CC-3).
    core_base: Option<u64>,
    /// The folder of the program's data (next to the settings file).
    data: Option<PathBuf>,
    /// The folder of the input lines of the core the window runs on
    /// ([`textbuffers::input_folder`]);
    /// none: they are not kept.
    inputs: Option<PathBuf>,
    /// The change to another core under way (the core switcher).
    switching: Option<core_switch::Switch>,
    /// The console whose context menu was opened last (its Copy copies the console's text).
    popup_console: Option<String>,
    /// A bar between the panels of the main window held with the mouse.
    splitter: Option<splitters::Drag>,
    pub config: Config,
    pub config_path: Option<PathBuf>,
    /// The settings as last written (`persist`).
    saved: Option<Config>,
    /// The channels, the active one and the ports.
    model: model::Model,
    /// The other actions of the main window and their dialogs (actions.rs).
    ui: actions::Ui,
    /// The channel symbols and the device picture (images.rs).
    images: images::State,
    /// The splash screen while the program starts (splash.rs).
    splash: splash::Splash,
    /// The channel button something is dragged over, since when, and whether it has
    /// switched to its channel (dragdrop.rs).
    drag_hover: Option<(usize, portable::time::Instant, bool)>,
    /// The id of the last command the program waits for an answer to (`new_request`).
    last_request: u32,
    /// The connection to a core in another process as last shown (`link_state`).
    link: Option<paxcore::LinkState>,
    /// The core of its own has ended (Running without a window, Stop core, here or in another
    /// window): the program ends.
    core_ended: bool,
    /// The question at closing the window with connections up is answered: it closes now
    /// ([`App::ask_at_exit`]).
    exit_answered: bool,
    /// The dialogs that are objects of their own (dialogs.rs).
    dialogs: dialogs::Dialogs,
    /// Files on their way to and from a core on another computer (core_files.rs).
    files: core_files::Transfers,
}

pub use images::image_list_init;
pub use notes::notifies;
pub use splash::Splash;

/// The appearance of the settings as the window layer takes it.
pub fn appearance(a: config::Appearance) -> widgets::window::Appearance {
    use widgets::window::Appearance as W;
    match a {
        config::Appearance::System => W::System,
        config::Appearance::Light => W::Light,
        config::Appearance::Dark => W::Dark,
    }
}

impl App {
    pub fn on_event(&mut self, forms: &Forms, cx: &mut Context, event: AppEvent) -> Flow {
        if let Some(flow) = self.while_signing(cx, &event) {
            return flow;
        }
        let form = cx.view().name.clone();
        match event {
            // before the program runs (see `start_shown`)
            AppEvent::Starting | AppEvent::Preparing => Flow::Continue,
            AppEvent::Wake => {
                self.splash.wake(cx);
                self.core_switch_wake(cx);
                let before = self.active_connection();
                self.core_events(cx);
                if self.core_ended {
                    return Flow::Close(DialogResult::None);
                }
                self.take_core_settings(forms, cx);
                self.connection_changed_edit_actions(cx, before);
                self.signed(forms, cx);
                self.send_pgp_answered(cx);
                self.picture_answered(cx);
                self.connect_failed(forms, cx);
                self.updates_wake(forms, cx);
                self.core_updates_wake(forms, cx);
                self.core_service_wake(forms, cx);
                self.ui_report(forms, cx);
                self.updates_ask(forms, cx);
                self.corrections_ask(forms, cx);
                self.inspectors_wake();
                self.signal_wake(cx);
                self.calibration_wake(cx, Instant::now());
                self.serial_ports_wake();
                self.heard_wake(cx);
                self.recording_wake();
                self.follow_wake(cx);
                self.node_view_wake(cx);
                self.radio_view_wake(cx);
                self.modem_view_wake(cx);
                self.waterfall_wake(cx);
                self.ping_wake(cx);
                self.port_check_wake();
                self.program_servers_wake();
                self.core_state_wake(cx);
                self.core_dialog_wake(cx);
                self.notes_wake(cx);
                // the time since the connection was lost
                if self.ui.link_band.lost.is_some() {
                    self.show_link_band(cx);
                }
                Flow::Continue
            }
            AppEvent::Closed { form: closed, result, mut root } => {
                self.dialog_closed(forms, cx, closed, result, &mut root);
                Flow::Continue
            }
            AppEvent::KeyDown(key, mods) => self.key(forms, cx, &form, key, mods),
            AppEvent::ZoomWheel(notches) if form == main_win::FORM => {
                self.zoom(cx, notches);
                Flow::UsedUp
            }
            AppEvent::ZoomWheel(_) => Flow::Continue,
            AppEvent::Control(Event::ColumnsMoved(list)) => {
                self.columns_moved(cx, &list);
                Flow::Continue
            }
            AppEvent::Control(event) => self.control(forms, cx, &form, event),
            AppEvent::MouseDown(..) | AppEvent::MouseUp(..) => {
                self.dialog_mouse(forms, cx, &event).unwrap_or(Flow::Continue)
            }
            AppEvent::DroppedFiles { files, target } if form == main_win::FORM => {
                self.dropped(forms, cx, dragdrop::Dropped::Files(&files), target.as_deref());
                Flow::Continue
            }
            AppEvent::DroppedText { text, target } if form == main_win::FORM => {
                self.dropped(forms, cx, dragdrop::Dropped::Text(&text), target.as_deref());
                Flow::Continue
            }
            AppEvent::DragOver { target } if form == main_win::FORM => {
                self.drag_over(cx, target.as_deref())
            }
            // the send wizard takes drops anywhere
            AppEvent::DroppedFiles { files, .. } if form == send::FORM => {
                self.dropped_on_wizard(forms, cx, dragdrop::Dropped::Files(&files));
                Flow::Continue
            }
            AppEvent::DroppedText { text, .. } if form == send::FORM => {
                self.dropped_on_wizard(forms, cx, dragdrop::Dropped::Text(&text));
                Flow::Continue
            }
            AppEvent::DragOver { .. } if form == send::FORM => Flow::TakeDrop,
            AppEvent::DragLeave => {
                self.drag_hover = None;
                Flow::Continue
            }
            AppEvent::DroppedFiles { .. }
            | AppEvent::DroppedText { .. }
            | AppEvent::DragOver { .. } => Flow::Continue,
            // the program activated: the current channel is activated again
            AppEvent::Activated if form == main_win::FORM => {
                self.focus_input(cx, false);
                self.notes_seen();
                Flow::Continue
            }
            AppEvent::Activated => {
                self.notes_seen();
                Flow::Continue
            }
        }
    }

    fn key(&mut self, forms: &Forms, cx: &mut Context, form: &str, key: Key, mods: Mods) -> Flow {
        if let Some(flow) = self.dialog_key(forms, cx, key, mods) {
            return flow;
        }
        if let Some(flow) = self.ui_key(cx, form, key, mods) {
            return flow;
        }
        let plain = mods == Mods::default();
        if key == Key::F(1) && plain && form != main_win::FORM {
            let settings = self.dialogs.find_mut::<settings_dlg::SettingsWindow>();
            let device = settings.and_then(|(_, s)| s.d.device_open(form));
            if let Some(page) = crate::handbook::page_for(cx.root(), device) {
                self.open_handbook(page);
            }
            return Flow::UsedUp;
        }
        match (form, key) {
            (main_win::FORM, Key::F(n @ 1..=10)) if !mods.alt => {
                let no =
                    n as usize + if mods.shift { 10 } else { 0 } + if mods.ctrl { 20 } else { 0 };
                if no <= self.model.channel_count() {
                    self.activate(cx, no);
                }
                Flow::UsedUp
            }
            (main_win::FORM, Key::F(12)) if plain => {
                self.activate(cx, 0);
                Flow::UsedUp
            }
            (main_win::FORM, Key::Enter)
                if plain && cx.root().find(main_win::HEARD).is_some_and(|c| c.ui.focused) =>
            {
                self.connect_heard(forms, cx);
                Flow::UsedUp
            }
            (main_win::FORM, Key::Escape) if plain => {
                self.open_command(forms, cx);
                Flow::UsedUp
            }
            _ => Flow::Continue,
        }
    }

    fn control(&mut self, forms: &Forms, cx: &mut Context, form: &str, event: Event) -> Flow {
        if let Some(flow) = self.dialog_control(forms, cx, &event) {
            return flow;
        }
        if let Some(flow) = self.ui_control(forms, cx, form, &event) {
            return flow;
        }
        match event {
            // the frame's close button, Alt+F4: with connections up, the question first
            Event::Close(_) if form == main_win::FORM && self.ask_at_exit(forms, cx) => {
                Flow::StayOpen
            }
            // the bars between output, input and monitor
            Event::MouseDown(name, _, y) if form == main_win::FORM => {
                self.splitter = splitters::Drag::start(cx.root(), &name, y);
                Flow::Continue
            }
            Event::MouseMove(_, _, y) if form == main_win::FORM => {
                if let Some(d) = &self.splitter {
                    let fonts = cx.fonts();
                    d.move_to(cx.root(), fonts, y);
                }
                Flow::Continue
            }
            Event::MouseUp(..) if form == main_win::FORM => {
                if let Some(d) = self.splitter.take() {
                    d.end(cx.root());
                }
                Flow::Continue
            }
            Event::SendText(name, text) if form == main_win::FORM => {
                let no =
                    name.strip_prefix(main_win::INPUT_LINE_PREFIX).and_then(|n| n.parse().ok());
                if let Some((no, channel)) = no.and_then(|no| Some((no, Console::new(no)?))) {
                    let sent = self.core.send(Command::SendText { channel, text });
                    if !sent
                        && let Some(il) = cx.root().find_mut(&name).and_then(|c| c.input_line_mut())
                    {
                        // it stays to be sent again
                        il.not_sent();
                    }
                    self.link_band_sent(cx, sent);
                    // the send sound only on a connection, for a line that went
                    if sent
                        && self.model.info(no).is_some_and(|i| i.status != ConnStatus::Disconnected)
                    {
                        self.play(cx, SoundEvent::Tx, no);
                    }
                }
                Flow::Continue
            }
            Event::DoubleClick(name) if form == main_win::FORM && name == main_win::HEARD => {
                self.connect_heard(forms, cx);
                Flow::Continue
            }
            Event::ContextPopup(name) if form == main_win::FORM => {
                self.context_popup(cx, &name);
                Flow::Continue
            }
            Event::Click(name) => {
                // the console menu's choice, if this click is one; it counts only once
                let popup_console = self.popup_console.take();
                if form == main_win::FORM
                    && let Some(no) = name
                        .strip_prefix(main_win::CHANNEL_BUTTON_PREFIX)
                        .and_then(|n| n.parse::<usize>().ok())
                {
                    self.activate(cx, no);
                    return Flow::Continue;
                }
                if form == main_win::FORM {
                    match MainAction::of(cx.root(), &name) {
                        Some(MainAction::Settings) => self.open_settings(forms, cx),
                        Some(MainAction::Connect) => self.open_connect(forms, cx),
                        Some(MainAction::Disconnect) => self.disconnect(),
                        Some(MainAction::Info) => self.open_info(forms, cx),
                        Some(MainAction::Exit) if self.ask_at_exit(forms, cx) => {}
                        Some(MainAction::Exit) => return Flow::Close(DialogResult::None),
                        // the edit commands: on the input line of the channel, Copy from
                        // the console whose menu it came from
                        Some(a) => {
                            if let Some(command) = a.edit_command() {
                                let console = popup_console.or_else(|| focused_console(cx.root()));
                                let target = match console {
                                    Some(c) if a == MainAction::Copy => c,
                                    _ => input_name(self.model.active),
                                };
                                cx.input_command(&target, command);
                            }
                        }
                        None => {}
                    }
                    return Flow::Continue;
                }
                Flow::Continue
            }
            _ => Flow::Continue,
        }
    }

    /// The context menu: Cut, Copy, Paste, Delete for the input line, Copy for a console,
    /// before it the box commands when the caret is on a line of a mailbox list, or in the
    /// monitor the connection of the frame there to read along; for a station heard a connect
    /// and a ping.
    fn context_popup(&mut self, cx: &mut Context, name: &str) {
        self.update_edit_actions(cx.root(), name);
        let console = name.starts_with(main_win::CONSOLE_PREFIX) || name == MONITOR_VIEW;
        let boxes = console && self.box_popup(cx, name);
        let actions: &[&str] = if boxes {
            &[
                main_win::BOX_READ,
                main_win::BOX_ERASE,
                main_win::BOX_UNCHECK,
                main_win::BOX_RUN,
                "-",
                main_win::COPY,
            ]
        } else if name == main_win::HEARD {
            match self.heard_selected(cx) {
                Some(_) if self.core.pings() => &[main_win::HEARD_CONNECT, main_win::PING],
                Some(_) => &[main_win::HEARD_CONNECT],
                None => return,
            }
        } else if name.starts_with(main_win::INPUT_LINE_PREFIX) {
            &[main_win::CUT, main_win::COPY, main_win::PASTE, main_win::DELETE]
        } else if console && self.monitor_stations(cx, name).is_some() {
            &[main_win::FOLLOW_THIS, "-", main_win::COPY]
        } else if console {
            &[main_win::COPY]
        } else {
            return;
        };
        // Copy takes the console's selection when asked for from the console
        self.popup_console = console.then(|| name.to_string());
        let items = actions
            .iter()
            .map(|&action| {
                if action == "-" {
                    return widget::MenuItem {
                        name: main_win::BOX_SEPARATOR.into(),
                        separator: true,
                        ..widget::MenuItem::default()
                    };
                }
                action_item(cx.root(), action)
            })
            .collect();
        let menu = widget::PopupMenu {
            name: main_win::CHANNEL_POPUP.into(),
            images: Some(main_win::TOOLBAR_IMAGES.into()),
            items,
        };
        let (x, y) = cx.context_point();
        cx.popup_menu(menu, x, y);
    }

    /// Disconnects the active channel.
    fn disconnect(&self) {
        if let Some(channel) = ChannelNo::new(self.model.active) {
            self.core.send(Command::Disconnect { channel });
        }
    }
}

/// An entry of the context menu that runs `action` of the main window: its caption, image
/// and shortcut (`TToolbarElement.ActionChange`).
fn action_item(root: &widgets::Control, action: &str) -> widget::MenuItem {
    let a = root.action(action);
    widget::MenuItem {
        name: action.to_string(),
        action: Some(action.to_string()),
        caption: a.map_or(action.to_string(), |a| a.caption.clone()),
        image_index: a.and_then(|a| a.image_index),
        shortcut: a.and_then(|a| a.shortcut),
        ..widget::MenuItem::default()
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn context_menu_entries_show_the_shortcut_of_their_action() {
        let fonts = widgets::Fonts::new(None, &[]);
        let root = crate::forms::main::build(i18n::Language::German, &fonts);
        let label = |a: &str| {
            action_item(&root, a).shortcut.map(widgets::toolbar::shortcut_text).unwrap_or_default()
        };
        assert_eq!(label(main_win::CUT), "Ctrl+X");
        assert_eq!(label(main_win::COPY), "Ctrl+C");
        assert_eq!(label(main_win::PASTE), "Ctrl+V");
        assert_eq!(label(main_win::DELETE), "Del");
        assert_eq!(label(main_win::BOX_READ), "");
    }
}
