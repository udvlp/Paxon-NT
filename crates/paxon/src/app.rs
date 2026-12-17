//! The running program: the main window wired to the core, the channels and the connect
//! dialog. The core runs in its own thread and wakes the event loop; its events go to the
//! consoles, the channel buttons and the status bar.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use config::Config;
use paxcore::{
    ChannelInfo, Command, ConnStatus, CoreHandle, DeviceStatus, LinkStatus, PortInfo, RadioPort,
};
use paxon::ext;
use paxon::settings_form::{Loader, SettingsDialog};
use services::sounds::SoundEvent;
use widgets::input::{Event, Key, Mods};
use widgets::lists;
use widgets::widget::{self, DialogResult};
use widgets::window::{AppEvent, Context, Flow, FormId};

use crate::Forms;
use paxon::forms::command::id as command;
use paxon::forms::connect::id as connect;
use paxon::forms::devices::id as dev;
use paxon::forms::info::id as info;
use paxon::forms::main::id as main_win;
use paxon::forms::settings::id as settings;

use connect_dlg::check_connect_ok;
use main_action::MainAction;
use main_window::focused_console;

#[cfg(test)]
mod action_tests;
mod actions;
mod boxlist;
mod channels;
mod connect_dlg;
mod core_events;
mod dialogs;
mod dragdrop;
mod images;
mod inspect;
mod language;
mod main_action;
mod main_window;
mod sendfile_dlg;
mod settings_dlg;
mod splash;
mod splitters;
mod start;
mod station_pages;
mod stations;
#[cfg(test)]
mod tests;
mod textbuffers;
mod ui;
mod updates;

pub use main_window::{build_main_window, editor_gutter, restore_placement};
pub use start::{CheckWindow, OpenedDatabase};

pub use textbuffers::{input_lines_to_caret, legacy_text_buffers, load_text_buffers};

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

/// What the program knows about a port.
#[derive(Clone, Debug)]
struct PortState {
    status: DeviceStatus,
    text: String,
    info: Option<PortInfo>,
}

/// A port of the connect dialog: a frame port, or one radio port of a link device.
#[derive(Clone, Debug)]
struct RadioChannel {
    port: u32,
    /// The radio port of a link device ([`RadioPort::handle`]).
    radio: Option<i32>,
    name: String,
    /// Stored in the history and as UI port.
    id: String,
}

/// A connect asked for in the connect dialog, waiting for the core's answer.
struct PendingConnect {
    my_call: String,
    path: String,
    port_id: String,
}

/// The connect dialog while it is open.
struct ConnectDialog {
    form: FormId,
    /// The channel it connects, kept reserved for it.
    channel: usize,
    /// Opened for the monitor: it sets the destination of the UI frames.
    monitor: bool,
    /// The ports of its list, row by row, as they were when it opened.
    radio: Vec<RadioChannel>,
    pending: Option<PendingConnect>,
    /// A connect that failed: its message, shown on the dialog.
    error: Option<String>,
}

pub struct App {
    core: CoreHandle,
    /// Wakes the UI thread (`AppEvent::Wake`) from another thread.
    wake: paxcore::Waker,
    /// The start failed: the program ends after the message, without writing
    /// the settings, the station database or the kept links.
    startup_error: bool,
    /// What the hooks of the core share with the program (station database, sounds).
    shared: Arc<ext::Shared>,
    /// Sounds waiting for the call of their channel.
    sounds_later: Vec<(SoundEvent, usize)>,
    /// The folder of the program's data (next to the settings file).
    data: Option<PathBuf>,
    /// The buffer files of the consoles, by channel (textbuffers).
    buffer_files: Vec<Option<textbuffers::BufferFile>>,
    /// The text of each channel's input line and its colours as last written (textbuffers).
    inputs_written: Vec<Option<(String, Vec<widgets::Rgb>)>>,
    /// When a buffer file could not be made last (textbuffers).
    buffer_failed: Option<std::time::Instant>,
    /// The settings dialog while it is open.
    settings_dialog: Option<SettingsDialog>,
    /// The console whose context menu was opened last (its Copy copies the console's text).
    popup_console: Option<String>,
    /// The info window is being moved (pressed in its top strip).
    info_moving: bool,
    /// A bar between the panels of the main window held with the mouse.
    splitter: Option<splitters::Drag>,
    pub config: Config,
    pub config_path: Option<PathBuf>,
    /// The settings as last written (`persist`).
    saved: Option<Config>,
    /// Channels with a console (0 = monitor).
    channels: usize,
    active: usize,
    infos: Vec<ChannelInfo>,
    links: Vec<Option<LinkStatus>>,
    ports: BTreeMap<u32, PortState>,
    /// Ports of link devices (hostmode, FlexNet).
    link_ports: BTreeSet<u32>,
    /// The radio ports of the link devices that have started (Event::RadioPorts).
    radio_ports: BTreeMap<u32, Vec<RadioPort>>,
    /// What those devices say about themselves (Event::RadioPorts).
    link_versions: BTreeMap<u32, String>,
    /// The connect dialog while it is open (connect_dlg.rs).
    connect: Option<ConnectDialog>,
    /// The core's port of each device of the settings, in their order.
    device_ports: Vec<u32>,
    /// The next port number not used yet (a removed device's number is not used again).
    next_port: u32,
    /// The other actions of the main window and their dialogs (actions.rs).
    ui: actions::Ui,
    /// The channel symbols and the device picture (images.rs).
    images: images::State,
    /// The splash screen while the program starts (splash.rs).
    splash: splash::Splash,
    /// The channel button something is dragged over, since when, and whether it has
    /// switched to its channel (dragdrop.rs).
    drag_hover: Option<(usize, std::time::Instant, bool)>,
    /// The dialogs that are objects of their own (dialogs.rs).
    dialogs: dialogs::Dialogs,
}

pub use images::image_list_init;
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
        let form = cx.root().name.clone();
        match event {
            // before the program runs (see `start_shown`)
            AppEvent::Starting | AppEvent::Preparing => Flow::Continue,
            AppEvent::Wake => {
                self.splash.wake(cx);
                let before = self.active_connection();
                self.core_events(cx);
                self.connection_changed_edit_actions(cx, before);
                self.signed(forms, cx);
                self.send_pgp_answered(cx);
                self.connect_failed(forms, cx);
                self.updates_wake(forms, cx);
                self.ui_report(forms, cx);
                self.updates_ask(forms, cx);
                self.inspector_wake(cx);
                Flow::Continue
            }
            AppEvent::Closed { form: closed, result, mut root } => {
                if self.dialog_closed(forms, cx, closed, result, &mut root) {
                    return Flow::Continue;
                }
                if self.ui_closed(forms, cx, closed, result, &root) {
                    return Flow::Continue;
                }
                if root.name == command::FORM && result == DialogResult::Ok {
                    self.open_connect(forms, cx);
                }
                if root.name == connect::FORM
                    && let Some(d) = self.connect.take_if(|d| d.form == closed)
                {
                    // the channel reserved for the dialog is free again
                    self.core.send(Command::Reserve { channel: d.channel, reserved: false });
                }
                // OK: the pages applied; closed otherwise, the changes are dropped
                if root.name == settings::FORM
                    && let Some(mut d) = self.settings_dialog.take()
                    && result == DialogResult::Ok
                {
                    let old = self.config.clone();
                    let ops = d.apply(&mut root, &mut self.config);
                    self.devices_applied(&d, ops);
                    self.settings_changed(cx);
                    self.display_changed(cx, &old);
                }
                // a dialog opened from the settings (a device's and the others)
                // (the dialog stays where it is: an error in it must not lose it, PX-7)
                if let Some(d) = self.settings_dialog.as_mut()
                    && d.owns_modal(&root.name)
                    && cx.root().name == settings::FORM
                {
                    let fonts = cx.fonts();
                    let load = |unit: &str| forms.load(unit, fonts).ok();
                    let loader = Loader { fonts, load: &load };
                    let reply = d.modal_closed(cx.root(), &root, result, &loader);
                    self.config.display.custom_colors = d.custom_colors.clone();
                    self.settings_reply(cx, reply);
                }
                Flow::Continue
            }
            AppEvent::KeyDown(key, mods) => self.key(forms, cx, &form, key, mods),
            AppEvent::ZoomWheel(notches) if form == main_win::FORM => {
                self.zoom(cx, notches);
                Flow::UsedUp
            }
            AppEvent::ZoomWheel(_) => Flow::Continue,
            AppEvent::Control(event) => self.control(forms, cx, &form, event),
            AppEvent::MouseDown(..) | AppEvent::MouseUp(..) if form == info::FORM => {
                info_mouse(cx, &event, &mut self.info_moving)
            }
            AppEvent::MouseDown(..) | AppEvent::MouseUp(..) => Flow::Continue,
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
                Flow::Continue
            }
            AppEvent::Activated => Flow::Continue,
        }
    }

    fn key(&mut self, forms: &Forms, cx: &mut Context, form: &str, key: Key, mods: Mods) -> Flow {
        if let Some(flow) = self.dialog_key(forms, cx, key, mods) {
            return flow;
        }
        if let Some(flow) = self.ui_key(cx, form, key, mods) {
            return flow;
        }
        if let Some(flow) = self.stations_key(forms, cx, key, mods) {
            return flow;
        }
        if let Some(flow) = self.parts_key(cx, form, key) {
            return flow;
        }
        let plain = mods == Mods::default();
        match (form, key) {
            (main_win::FORM, Key::F(n @ 1..=10)) if !mods.alt => {
                let no =
                    n as usize + if mods.shift { 10 } else { 0 } + if mods.ctrl { 20 } else { 0 };
                if no <= self.channels {
                    self.activate(cx, no);
                }
                Flow::UsedUp
            }
            (main_win::FORM, Key::F(12)) if plain => {
                self.activate(cx, 0);
                Flow::UsedUp
            }
            (main_win::FORM, Key::Escape) if plain => {
                open(forms, cx, command::FORM);
                Flow::UsedUp
            }
            (command::FORM, _) if command_key(key, mods).is_some() => {
                if command_key(key, mods) == Some(true) {
                    Flow::Close(DialogResult::Ok)
                } else {
                    self.disconnect();
                    Flow::Close(DialogResult::Cancel)
                }
            }
            // the device list: Ctrl+Up/Down move the device
            (settings::FORM, Key::Up | Key::Down)
                if mods.ctrl
                    && !mods.alt
                    && !mods.shift
                    && cx.focused().as_deref() == Some(paxon::device_page::LIST) =>
            {
                let button = if key == Key::Up { dev::UP } else { dev::DOWN };
                self.control(forms, cx, form, Event::Click(button.into()));
                Flow::UsedUp
            }
            // the connect dialog: F1..F12 pick the port; a key without a port beeps
            (connect::FORM, Key::F(n @ 1..=12)) if plain => {
                let i = n as usize - 1;
                let picked = match cx.root().find_mut(connect::PORTS) {
                    Some(lv) if i < lv.list.rows.len() => {
                        lists::select_row(&mut lv.list, Some(i));
                        true
                    }
                    _ => false,
                };
                if !picked {
                    self.ui.host.beep();
                }
                Flow::UsedUp
            }
            (info::FORM, Key::Escape | Key::Enter | Key::Space) if plain => {
                Flow::Close(DialogResult::Cancel)
            }
            _ => Flow::Continue,
        }
    }

    fn control(&mut self, forms: &Forms, cx: &mut Context, form: &str, event: Event) -> Flow {
        // the dialogs the settings opened
        if let Some(d) = self.settings_dialog.as_mut()
            && d.owns_modal(form)
        {
            return match d.modal_event(cx.root(), &event) {
                Some(r) => Flow::Close(r),
                None => Flow::Continue,
            };
        }
        if let Some(flow) = self.dialog_control(forms, cx, &event) {
            return flow;
        }
        if let Some(flow) = self.ui_control(forms, cx, form, &event) {
            return flow;
        }
        match event {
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
            Event::DoubleClick(name) if form == settings::FORM => {
                if let Some(d) = self.settings_dialog.as_mut() {
                    let fonts = cx.fonts();
                    let load = |unit: &str| forms.load(unit, fonts).ok();
                    let loader = Loader { fonts, load: &load };
                    let reply = d.double_click(cx.root(), &name, &loader);
                    self.settings_reply(cx, reply);
                }
                Flow::Continue
            }
            Event::SendText(name, text) if form == main_win::FORM => {
                if let Some(no) =
                    name.strip_prefix(main_win::INPUT_LINE_PREFIX).and_then(|n| n.parse().ok())
                {
                    self.core.send(Command::SendText { channel: no, text });
                    // the send sound only on a connection
                    if self.infos.get(no).is_some_and(|i| i.status != ConnStatus::Disconnected) {
                        self.play(SoundEvent::Tx, no);
                    }
                }
                Flow::Continue
            }
            Event::ContextPopup(name) if form == main_win::FORM => {
                self.context_popup(cx, &name);
                Flow::Continue
            }
            Event::Change(name) if form == connect::FORM => {
                if name == connect::CALL {
                    self.call_combo_change(cx.root());
                }
                check_connect_ok(cx.root());
                Flow::Continue
            }
            Event::Change(name) if form == settings::FORM => {
                if let Some(d) = self.settings_dialog.as_mut() {
                    d.change(cx.root(), &name);
                }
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
                        Some(MainAction::Info) => open(forms, cx, info::FORM),
                        Some(MainAction::Exit) => return Flow::Close(DialogResult::None),
                        // the edit commands: on the input line of the channel, Copy from
                        // the console whose menu it came from
                        Some(a) => {
                            if let Some(command) = a.edit_command() {
                                let console = popup_console.or_else(|| focused_console(cx.root()));
                                let target = match console {
                                    Some(c) if a == MainAction::Copy => c,
                                    _ => input_name(self.active),
                                };
                                cx.input_command(&target, command);
                            }
                        }
                        None => {}
                    }
                    return Flow::Continue;
                }
                // the buttons of the dialogs
                match (form, name.as_str()) {
                    (settings::FORM, settings::OK) => {
                        if !self.ask_rows(forms, cx, true) {
                            return Flow::Close(DialogResult::Ok);
                        }
                    }
                    (settings::FORM, settings::CANCEL) => return Flow::Close(DialogResult::Cancel),
                    (settings::FORM, settings::APPLY) => {
                        if !self.ask_rows(forms, cx, false) {
                            self.settings_apply(cx);
                        }
                    }
                    (settings::FORM, _) => {
                        if let Some(d) = self.settings_dialog.as_mut() {
                            let fonts = cx.fonts();
                            let load = |unit: &str| forms.load(unit, fonts).ok();
                            let loader = Loader { fonts, load: &load };
                            let reply = d.click(cx.root(), &name, &loader);
                            self.settings_reply(cx, reply);
                        }
                    }
                    (connect::FORM, connect::OK) => return self.connect_ok(forms, cx),
                    (command::FORM, command::DISCONNECT) => {
                        self.disconnect();
                        return Flow::Close(DialogResult::Cancel);
                    }
                    _ => {}
                }
                Flow::Continue
            }
            _ => Flow::Continue,
        }
    }

    /// The context menu: Cut, Copy, Paste, Delete for the input line, Copy for a console,
    /// before it the box commands when the caret is on a line of a mailbox list.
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
        } else if name.starts_with(main_win::INPUT_LINE_PREFIX) {
            &[main_win::CUT, main_win::COPY, main_win::PASTE, main_win::DELETE]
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
        if self.active > 0 {
            self.core.send(Command::Disconnect { channel: self.active });
        }
    }
}

/// Height of the strip at the top of the info window that moves it (the caption height less
/// 2 pixels).
const INFO_MOVE_STRIP: i32 = 21;

/// Pressed in the top strip the info window moves with the mouse; released elsewhere inside
/// it, it closes. `moving` says the window is being moved.
pub fn info_mouse(cx: &mut Context, event: &AppEvent, moving: &mut bool) -> Flow {
    match *event {
        AppEvent::MouseDown(widgets::input::MouseButton::Left, _, y) => {
            *moving = y < INFO_MOVE_STRIP;
            if *moving {
                cx.drag_window();
            }
            Flow::Continue
        }
        AppEvent::MouseUp(widgets::input::MouseButton::Left, x, y) => {
            let (w, h) = (cx.root().rect.w, cx.root().rect.h);
            let close = !std::mem::take(moving) && x >= 0 && y >= 0 && x < w && y < h;
            if close { Flow::Close(DialogResult::Cancel) } else { Flow::Continue }
        }
        _ => Flow::Continue,
    }
}

/// A key of the command dialog (Esc), in either case (`Upcase(Key)`): C or V connects
/// (`true`), T or D disconnects (`false`).
fn command_key(key: Key, mods: Mods) -> Option<bool> {
    let Key::Char(c) = key else { return None };
    if mods.ctrl || mods.alt {
        return None;
    }
    match c.to_ascii_uppercase() {
        'C' | 'V' => Some(true),
        'T' | 'D' => Some(false),
        _ => None,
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

/// Runs `f` with `part`, a piece of the program's state taken out of `app` so that `f` can
/// have both, and gives the piece back to `put` whatever happens: also when `f` panics. The
/// panic guard of the event loop (`crash::guard`) lets the program go on after an error; a
/// dialog whose state was lost on the way would stay open without anything behind it (PX-7).
fn with_taken<T, R>(
    app: &mut App,
    mut part: T,
    put: impl FnOnce(&mut App, T),
    f: impl FnOnce(&mut App, &mut T) -> R,
) -> R {
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    let result = catch_unwind(AssertUnwindSafe(|| f(app, &mut part)));
    put(app, part);
    result.unwrap_or_else(|panic| resume_unwind(panic))
}

fn open(forms: &Forms, cx: &mut Context, unit: &str) {
    match forms.live_form(unit, Some(0), cx.fonts()) {
        Ok(mut d) => {
            // the version with the architecture in bold and the logo
            if unit == info::FORM {
                use paxon::version::{ARCH, RELEASE};
                ui::set_caption(&mut d, info::VERSION, &format!("Version {RELEASE} ({ARCH})"));
                if let Some(c) = d.find_mut(info::VERSION) {
                    c.font.bold = true;
                }
                images::load_picture(cx.fonts(), &mut d, info::LOGO, "Logo.jpg");
            }
            cx.show_modal(d);
        }
        Err(e) => paxon::log::error(format_args!("{unit}: {e}")),
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn command_dialog_keys_in_either_case() {
        let none = Mods::default();
        let shift = Mods { shift: true, ..Mods::default() };
        for c in ['c', 'C', 'v', 'V'] {
            assert_eq!(command_key(Key::Char(c), none), Some(true), "{c}");
            assert_eq!(command_key(Key::Char(c), shift), Some(true), "{c}");
        }
        for c in ['t', 'T', 'd', 'D'] {
            assert_eq!(command_key(Key::Char(c), none), Some(false), "{c}");
        }
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        assert_eq!(command_key(Key::Char('c'), ctrl), None);
        assert_eq!(command_key(Key::Char('x'), none), None);
        assert_eq!(command_key(Key::Enter, none), None);
    }

    #[test]
    fn context_menu_entries_show_the_shortcut_of_their_action() {
        let fonts = widgets::Fonts::new(None, &[]);
        let root = paxon::forms::main::build(i18n::Language::German, &fonts);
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
