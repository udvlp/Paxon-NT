//! The actions of the main window and its channels beyond connecting: send, save, cancel,
//! clear the console, local echo, Pactor, the device status, the toolbar's text, the
//! language, help; the progress of a transfer in the status bar; the keys of a channel (text
//! blocks, scrolling, Ctrl+H).

use portable::fs::File;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;

use paxcore::{
    ChannelNo, Command, ConnStatus, Console, Event as CoreEvent, SendFile, TransferProgress,
};
use paxtypes::TextKind;
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::widget::DialogResult;
use widgets::window::{Context, Flow, FormId};

use i18n::tr;

use super::dialogs::Dialog;
use super::main_action::{self, ChannelFacts, FocusTarget, MainAction};
use super::ui::{self, Button, Host};
use super::{App, button_name, input_name};
use crate::Forms;
use crate::forms::main::id as main_win;
use crate::forms::overwrite_append::id as overwrite;

mod hints;
mod log;
mod status_texts;

use log::log_bytes;

pub(super) use hints::ConsoleHints;
pub use status_texts::{percent_text, transfer_text};

/// What the actions keep per channel.
#[derive(Default)]
pub(super) struct ChannelUi {
    /// The file the channel's text goes to.
    pub(super) log: Option<(PathBuf, File)>,
    /// The transfer running, as last reported.
    pub(super) progress: Option<TransferProgress>,
    /// The bits per second of the last transfer on this connection; 0: none yet.
    pub(super) rate: u32,
    /// A protocol runs on the connection (it can be cancelled).
    pub(super) busy: bool,
    /// The connection's send queue as the core last reported it: the file being sent (until
    /// it is done), then those waiting; `//read` files included.
    pub(super) queue: Vec<String>,
    /// How many files of `queue` are not being sent yet.
    pub(super) waiting: usize,
    /// The lines of mailbox lists marked in the console, until they are sent.
    pub(super) box_list: Option<super::boxlist::BoxList>,
}

/// What the answer to a message box or dialog of an action does; the program, its forms, the
/// context of the form that asked and the answer.
pub(super) trait Answer:
    FnOnce(&mut App, &Forms, &mut Context, DialogResult) + 'static
{
}

impl<F: FnOnce(&mut App, &Forms, &mut Context, DialogResult) + 'static> Answer for F {}

/// The answer to a message that only needs OK.
pub(super) fn no_answer(_: &mut App, _: &Forms, _: &mut Context, _: DialogResult) {}

/// A message box or dialog opened by an action, with what its answer does.
struct Question(Box<dyn Answer>);

impl Dialog for Question {
    fn closed(
        self: Box<Self>,
        app: &mut App,
        forms: &Forms,
        cx: &mut Context,
        result: DialogResult,
        _: &mut Control,
    ) {
        (self.0)(app, forms, cx, result);
        // a question of the updates, or about a correction file, waited for this one
        let waiting = app.ui.updates.waiting() || !app.ui.corrections.is_empty();
        if waiting && !app.questions_open() {
            (app.wake)();
        }
    }
}

pub(super) struct Ui {
    pub(super) host: Box<dyn Host>,
    /// The notifications of the system.
    pub(super) notes: super::notes::Notes,
    /// The program starts again after its end: a backup is put back (backup_dlg.rs).
    #[cfg(not(target_family = "wasm"))]
    pub(super) start_again: bool,
    /// The files or the text of a send wizard being signed with PGP.
    pub(super) signing: Option<super::sendfile_dlg::Signing>,
    /// Asks gpg for its version and the secret keys (another thread of a send wizard runs it).
    pub(super) ask_gpg: fn() -> super::sendfile_dlg::PgpKeys,
    /// A message for the user, shown once the main window runs ([`Ui::add_report`]).
    report: Option<String>,
    /// The warnings shown already ([`Ui::warn_once`]).
    warned: BTreeSet<&'static str>,
    /// The messages of the core shown already ([`Ui::report_of_core`]).
    core_reports: BTreeSet<String>,
    /// No language in the settings: the language dialog opens once the main window runs.
    ask_language: bool,
    pub(super) updates: super::updates::Updates,
    /// The update of a core on another computer.
    pub(super) core_updates: super::core_update::CoreUpdates,
    /// The correction files not asked about yet.
    pub(super) corrections: Vec<super::correction::Correction>,
    /// Running without a window, As a service while it is under way.
    pub(super) core_service: super::core_service::CoreService,
    /// Edit › Find: what was looked for and the dialog.
    pub(super) find: super::inspect::Find,
    /// The open windows of View › Link inspector, one a channel, in the order they opened.
    pub(super) inspectors: Vec<super::inspect::Inspector>,
    /// Asks how the soundmodems receive while a window shows it.
    pub(super) signal: super::signal::Asking,
    /// Wakes the event loop while a TNC calibrates.
    pub(super) calibration: Option<portable::Every>,
    /// Asks for the serial ports while a dialog lists them.
    pub(super) serial_ports: super::serial_ports::Asking,
    /// The ports another Paxon lends are asked for, for the dialog of such a port.
    pub(super) other_ports: Option<paxcore::RequestId>,
    pub(super) heard: super::heard::Heard,
    pub(super) recording: Option<super::recording::Recording>,
    /// View › Follow connection while it is open.
    pub(super) follow: Option<super::follow::Follow>,
    /// View › PaxNet Status while it is open.
    pub(super) node_view: Option<super::node_view::NodeView>,
    /// The window of the transceivers, and a connect from it that the core has not answered.
    pub(super) radio_view: Option<super::radio_view::RadioView>,
    pub(super) modem_view: Option<super::modem_view::ModemWindow>,
    pub(super) waterfall: Option<super::waterfall::WaterfallWindow>,
    pub(super) radio_connect: Option<super::PendingConnect>,
    /// The core's beacons.
    pub(super) beacons: Vec<super::beacon::Shown>,
    /// The band over the consoles while the core on another computer is not reached.
    pub(super) link_band: super::link_band::LinkBand,
    /// How the core the window works with runs, as it told it.
    pub(super) core_state: super::core_state::Told,
}

impl Ui {
    /// A message for the user, shown in a message box after the events, before the one that
    /// waits already (none is lost when several come in one batch).
    pub(super) fn add_report(&mut self, text: String) {
        self.report = Some(match self.report.take() {
            Some(r) => format!("{text}\r\r{r}"),
            None => text,
        });
    }

    /// A warning for the user about something that may go wrong with every event (a file
    /// that cannot be written): shown as [`Ui::add_report`] the first time `key` warns, not
    /// again while the program runs. True if it will be shown.
    pub(super) fn warn_once(&mut self, key: &'static str, text: String) -> bool {
        let new = self.warned.insert(key);
        if new {
            self.add_report(text);
        }
        new
    }

    /// A message of the core ([`paxcore::Event::Report`]): the core tells it to each window
    /// that connects, also again after a broken connection; shown (and written to the log)
    /// once while the program runs.
    pub(super) fn report_of_core(&mut self, text: String) {
        if self.core_reports.insert(text.clone()) {
            crate::log::error(text.replace("\r\r", " "));
            self.add_report(text);
        }
    }

    pub(super) fn with_ask_language(mut self, ask: bool) -> Ui {
        self.ask_language = ask;
        self
    }

    /// Whether to ask if Paxon may look for new versions while the settings do not say it, and
    /// whether the hourly check may run.
    pub(super) fn with_updates(mut self, ask: bool, hourly: bool) -> Ui {
        self.updates = super::updates::Updates::new(ask, hourly);
        self
    }

    /// The core on another computer that the core switcher names now (CC-39).
    pub(super) fn with_core_choice(mut self, choice: Option<crate::link::CoreChoice>) -> Ui {
        self.core_updates.choice = choice.filter(|c| c.remote);
        self
    }

    /// The PGP keys of the machine's gpg; without, none (the tests).
    pub(super) fn with_gpg(mut self, gpg: bool) -> Ui {
        if gpg {
            self.ask_gpg = super::sendfile_dlg::PgpKeys::ask;
        }
        self
    }

    pub(super) fn new() -> Ui {
        Ui {
            host: Box::<ui::System>::default(),
            notes: Default::default(),
            #[cfg(not(target_family = "wasm"))]
            start_again: false,
            signing: None,
            ask_gpg: || super::sendfile_dlg::PgpKeys { info: None, keys: None },
            report: None,
            warned: BTreeSet::new(),
            core_reports: BTreeSet::new(),
            ask_language: false,
            updates: super::updates::Updates::new(false, false),
            core_updates: Default::default(),
            corrections: Vec::new(),
            core_service: Default::default(),
            find: super::inspect::Find { up: true, ..Default::default() },
            inspectors: Vec::new(),
            signal: super::signal::Asking::default(),
            calibration: None,
            serial_ports: super::serial_ports::Asking::default(),
            other_ports: None,
            heard: super::heard::Heard::default(),
            recording: None,
            follow: None,
            node_view: None,
            radio_view: None,
            modem_view: None,
            waterfall: None,
            radio_connect: None,
            beacons: Vec::new(),
            link_band: Default::default(),
            core_state: Default::default(),
        }
    }
}

/// Info › Website.
const WEBSITE_URL: &str = "https://paxon.app";

/// The items of the command toolbar that get Alt+letter from their caption.
const TOOLBAR: &str = main_win::TOOLBAR;

/// After the channels are made: Alt+letter for the buttons of the command toolbar with the
/// shortcut in their hint; the progress bar hidden; the toolbar's text as set.
pub(super) fn prepare(form: &mut Control, config: &config::Config) {
    if let Some(bar) = form.bar_mut(TOOLBAR) {
        for item in &mut bar.items {
            let Some(n) = item.caption.find('&') else { continue };
            let Some(c) = item.caption[n + 1..].chars().next() else { continue };
            let c = c.to_ascii_uppercase();
            if !c.is_ascii_alphanumeric() {
                continue;
            }
            let alt = widgets::input::Mods { alt: true, ..Default::default() };
            item.shortcut = Some(widgets::widget::Shortcut::new(c as u16, alt));
            item.hint = format!("{} (Alt+{c})", item.hint);
        }
    }
    for name in [main_win::PROGRESS, main_win::PROGRESS_TEXT] {
        if let Some(c) = form.find_mut(name) {
            c.visible = false;
        }
    }
    toolbar_text_checked(form, config.display.toolbar_text);
}

/// The command bar's display mode and the check marks of its actions.
fn toolbar_text_checked(root: &mut Control, t: config::ToolbarText) {
    use config::ToolbarText as T;
    for (action, v) in [
        (main_win::TOOLBAR_NO_TEXT, T::None),
        (main_win::TOOLBAR_TEXT_RIGHT, T::Right),
        (main_win::TOOLBAR_TEXT_BOTTOM, T::Bottom),
    ] {
        ui::set_action_checked(root, action, t == v);
    }
    super::images::toolbar_text(root, t);
}

/// The language codes offered and their names, in the order of the names (as in the setup).
pub const LANGUAGES: [(&str, &str); 7] = [
    ("DE", "Deutsch"),
    ("EN", "English"),
    ("ES", "Español"),
    ("FR", "Français"),
    ("IT", "Italiano"),
    ("NL", "Nederlands"),
    ("PT", "Português"),
];

impl App {
    pub(super) fn has_connection(&self, channel: usize) -> bool {
        channel > 0
            && self.model.info(channel).is_some_and(|i| i.status != ConnStatus::Disconnected)
    }

    /// Opens a message box owned by the event's form; `answer` is what its answer does.
    pub(super) fn ask(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        caption: &str,
        text: &str,
        buttons: &[Button],
        answer: impl Answer,
    ) {
        let owner = cx.form();
        self.ask_on(forms, cx, owner, caption, text, buttons, answer);
    }

    /// `ask` as a message of the open form `owner`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ask_on(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        owner: FormId,
        caption: &str,
        text: &str,
        buttons: &[Button],
        answer: impl Answer,
    ) {
        if let Some(f) = ui::message_box(forms, cx.fonts(), caption, text, buttons) {
            self.ask_with(cx, owner, f, answer);
        }
    }

    /// Opens the message box `form`, made by the caller, as a message of the form `owner`.
    pub(super) fn ask_with(
        &mut self,
        cx: &mut Context,
        owner: FormId,
        form: Control,
        answer: impl Answer,
    ) {
        let id = cx.show_modal_owned(owner, form);
        self.dialogs.add(id, Question(Box::new(answer)));
    }

    /// Whether a message box of `ask` (or another question of the actions) is open.
    pub(super) fn questions_open(&self) -> bool {
        self.dialogs.all::<Question>().next().is_some()
    }

    /// The edit actions when the control `focused` of the active channel gets the focus: Cut,
    /// Paste and Delete on its input line, Copy there and on its console. For other controls
    /// the actions stay as they are.
    pub(super) fn update_edit_actions(&self, root: &mut Control, focused: &str) {
        if let Some(s) = main_action::edit_states(self.focus_target(focused), false) {
            main_action::apply_edit_states(root, &s);
        }
    }

    /// What the control `focused` of the main window is to the edit actions.
    fn focus_target(&self, focused: &str) -> FocusTarget {
        let no = self.model.active;
        let console =
            if no == 0 { super::MONITOR_VIEW.to_string() } else { super::console_name(no) };
        if focused == input_name(no) {
            FocusTarget::Input
        } else if focused == console {
            FocusTarget::Console
        } else {
            FocusTarget::Other
        }
    }

    /// What the actions of the active channel depend on.
    fn channel_facts(&self) -> ChannelFacts {
        let no = self.model.active;
        let info = self.model.info(no);
        ChannelFacts {
            channel: no,
            connection: self.has_connection(no),
            connection_echo: info.is_some_and(|i| i.local_echo),
            charset: info.map(|i| i.charset).unwrap_or_default(),
            pactor: info.is_some_and(|i| i.pactor),
            default_echo: self.config.general.local_echo,
            logging: self.model.channel_ui(no).is_some_and(|c| c.log.is_some()),
            link_inspector: self.inspector_of(no).is_some(),
            follow: self.ui.follow.is_some(),
            node_known: self.knows_node(),
            node: self.offers_node_view(),
            node_view: self.ui.node_view.is_some(),
            radio: self.offers_radio_view(),
            radio_view: self.ui.radio_view.is_some(),
            modem: !self.view_modems().is_empty(),
            modem_view: self.ui.modem_view.is_some(),
            soundmodem: !self.waterfall_modems().is_empty(),
            waterfall: self.ui.waterfall.is_some(),
            pings: self.core.pings(),
        }
    }

    // ---------------------------------------------------------------------------------------
    // Hooks of app.rs and its submodules

    /// The message of the start, if any: once, over the main window.
    pub(super) fn ui_report(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(text) = self.ui.report.take() {
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], no_answer);
        }
        // the first start in a language other than German or English: the language dialog
        if std::mem::take(&mut self.ui.ask_language) {
            self.open_languages(forms, cx);
        }
    }

    /// Opens a web address in the browser.
    fn open_address(&mut self, url: &str) {
        if let Err(e) = self.ui.host.open_url(url) {
            crate::log::error(format_args!("{url}: {e}"));
        }
    }

    /// Opens a page of the handbook in the browser.
    pub(super) fn open_handbook(&mut self, page: &str) {
        self.open_address(&crate::handbook::address(page));
    }

    /// Events of the controls that belong to the actions and their dialogs; None for the rest.
    pub(super) fn ui_control(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        form: &str,
        event: &Event,
    ) -> Option<Flow> {
        // a web address clicked in a console opens in the browser
        if let Event::OpenLink(_, url) = event {
            self.open_address(url);
            return Some(Flow::Continue);
        }
        if form != main_win::FORM {
            return None;
        }
        if let Event::GutterClick(console, line) = event {
            self.box_gutter_click(cx, console, *line);
            return Some(Flow::Continue);
        }
        if let Event::Enter(name) = event {
            self.update_edit_actions(cx.root(), name);
            return Some(Flow::Continue);
        }
        let Event::Click(name) = event else { return None };
        if self.core_switcher_click(cx, name)
            || self.link_band_click(forms, cx, name)
            || self.update_band_click(cx, name)
            || self.update_click(forms, cx, name)
        {
            return Some(Flow::Continue);
        }
        use MainAction as A;
        let action = MainAction::of(cx.root(), name)?;
        let no = self.model.active;
        match action {
            A::Send => self.open_send(forms, cx, no),
            A::Save => self.save(forms, cx, no),
            A::Stop => {
                // cancels the file running; the others stay queued
                if let Some(channel) = ChannelNo::new(no)
                    && self.model.channel_ui(no).is_some_and(|c| c.busy)
                {
                    self.core.send(Command::CancelTransfer { channel });
                }
            }
            A::ClearConsole => self.ask(
                forms,
                cx,
                tr!(i18n::main::CLEAR_CONSOLE_TITLE),
                tr!(i18n::main::CLEAR_CONSOLE),
                &[Button::Yes, Button::No],
                move |app: &mut App, _: &Forms, cx: &mut Context, r| {
                    if r == DialogResult::Yes {
                        app.clear_console(cx, no)
                    }
                },
            ),
            A::LocalEcho => {
                if let Some(info) = self.model.info(no).filter(|_| self.has_connection(no)) {
                    let on = !info.local_echo;
                    self.core.send(Command::SetLocalEcho { channel: info.channel, on });
                }
            }
            A::CharsetAuto | A::CharsetLatin1 | A::CharsetUtf8 => {
                let charset = super::main_action::CHARSETS
                    .into_iter()
                    .find(|&(a, _)| a == action)
                    .map(|(_, c)| c)
                    .unwrap_or_default();
                if let Some(channel) = ChannelNo::new(no).filter(|_| self.has_connection(no)) {
                    self.core.send(Command::SetCharset { channel, charset });
                }
            }
            A::Changeover | A::Breakin => {
                if let Some(channel) = ChannelNo::new(no)
                    && self.model.info(no).is_some_and(|i| i.pactor)
                    && self.has_connection(no)
                {
                    self.core.send(if action == A::Changeover {
                        Command::PactorChangeOver { channel }
                    } else {
                        Command::PactorBreakIn { channel }
                    });
                }
            }
            A::Beacon => self.open_beacon(forms, cx),
            A::DeviceSettings => self.open_device_settings(forms, cx),
            A::LinkInspector => self.toggle_link_inspector(forms, cx),
            A::FollowConnection => self.toggle_follow(forms, cx),
            A::NodeView => self.toggle_node_view(forms, cx),
            A::RadioView => self.toggle_radio_view(forms, cx),
            A::ModemView => self.toggle_modem_view(forms, cx),
            A::Waterfall => self.toggle_waterfall(forms, cx),
            A::NodeSettings => self.open_node_settings(forms, cx),
            A::Ping => self.open_ping(forms, cx),
            A::HeardConnect => self.connect_heard(forms, cx),
            A::FollowThis => {
                if let Some(console) = self.popup_console.take() {
                    self.follow_at_caret(forms, cx, &console);
                }
            }
            A::RecordMonitor => self.toggle_recording(cx),
            #[cfg(not(target_family = "wasm"))]
            A::Backup => self.open_backup(forms, cx),
            // (not in the menu of a page)
            #[cfg(target_family = "wasm")]
            A::Backup => {}
            A::CoreConnection => self.open_core_connection(forms, cx),
            A::RemoteAccess => self.open_remote_access(forms, cx),
            A::CoreFavorites => self.open_core_favorites(forms, cx),
            A::CoreFiles => self.open_core_files(forms, cx, None),
            A::CoreUpdate => self.ask_core_update(forms, cx),
            // the windows close when the core has ended (`core_ended`)
            A::CoreStop => drop(self.core.send(Command::Shutdown { keep_links: true })),
            A::Find => self.open_find(forms, cx),
            A::FindNext => self.find_next(forms, cx),
            A::ToolbarNoText | A::ToolbarTextRight | A::ToolbarTextBottom => {
                use config::ToolbarText as T;
                let t = match action {
                    A::ToolbarNoText => T::None,
                    A::ToolbarTextRight => T::Right,
                    _ => T::Bottom,
                };
                self.config.display.toolbar_text = t;
                toolbar_text_checked(cx.root(), t);
                // the dock as high as the bar now is
                let fonts = cx.fonts();
                cx.root().layout(fonts);
            }
            A::Language => self.open_languages(forms, cx),
            A::Stations => self.open_stations(forms, cx),
            A::Handbook => self.open_handbook(crate::handbook::INDEX),
            A::Website => self.open_address(WEBSITE_URL),
            A::CheckUpdates => self.check_updates(),
            A::Hint => self.show_channel_hint(cx),
            // the console's menu on a line of a mailbox list: no toggle, no next line
            A::BoxRead => self.box_read(cx, false, false),
            A::BoxErase => self.box_erase(cx, false, false),
            A::BoxUncheck => self.box_uncheck(cx, false),
            A::BoxRun => self.box_run(cx),
            // those of app.rs
            A::Settings
            | A::Connect
            | A::Disconnect
            | A::Cut
            | A::Copy
            | A::Paste
            | A::Delete
            | A::SelectAll
            | A::Info
            | A::Exit => return None,
        }
        self.popup_console = None;
        if let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
            self.status_update(root);
        }
        Some(Flow::Continue)
    }

    /// The send wizard's F keys: they go to the main window. F1..F10 and F12 switch the
    /// channel, F11 finds the channel's last mailbox list.
    pub(super) fn send_key(&mut self, cx: &mut Context, key: Key, mods: Mods) -> Option<Flow> {
        let no = match key {
            Key::F(n @ 1..=10) => n as usize,
            Key::F(12) => 0,
            Key::F(11) if mods == Mods::default() => {
                self.channel_f11(cx);
                return Some(Flow::UsedUp);
            }
            _ => return None,
        };
        if mods == Mods::default() {
            if no <= self.model.channel_count() {
                self.activate(cx, no);
            }
            return Some(Flow::UsedUp);
        }
        None
    }

    /// Keys of the main window: Ctrl+H, the text blocks, scrolling, the focus between console
    /// and input line.
    pub(super) fn ui_key(
        &mut self,
        cx: &mut Context,
        form: &str,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        if form != main_win::FORM {
            return None;
        }
        let ctrl = mods.ctrl && !mods.alt && !mods.shift;
        if ctrl && key == Key::Char('h') {
            self.show_channel_hint(cx);
            return Some(Flow::UsedUp);
        }
        // Ctrl+Plus/Minus (with or without Shift: "+" is Shift+"=" on US keyboards): the
        // console font larger or smaller
        if mods.ctrl && !mods.alt {
            let steps = match key {
                Key::Char('+' | '=') => 1,
                Key::Char('-') => -1,
                _ => 0,
            };
            if steps != 0 {
                self.zoom(cx, steps);
                return Some(Flow::UsedUp);
            }
        }
        // Ctrl+0: back to 100 % (the text block of 0 only with Shift, into the input line)
        if ctrl && key == Key::Char('0') {
            self.zoom_to(cx, 100);
            return Some(Flow::UsedUp);
        }
        // Ctrl with the key left of 1 (^ on German, ` on US keyboards): the core switcher's
        // list, as F10 and the arrow keys open it
        if key == Key::LeftOfOne {
            cx.open_bar_menu(main_win::CORE_MENU);
            return Some(Flow::UsedUp);
        }
        let no = self.model.active;
        let console = self.console_of(no);
        let console_focused = cx.root().find(&console).is_some_and(|c| c.ui.focused);
        if console_focused {
            return match key {
                Key::F(11) if mods == Mods::default() => {
                    self.scroll(cx, &console, Scroll::Bottom);
                    let id = cx.form();
                    cx.set_focus(id, &input_name(no));
                    Some(Flow::UsedUp)
                }
                Key::Tab if mods == Mods::default() => {
                    let id = cx.form();
                    cx.set_focus(id, &input_name(no));
                    Some(Flow::UsedUp)
                }
                _ => self.box_console_key(cx, key, mods),
            };
        }
        if key == Key::F(11) && mods == Mods::default() {
            // to the last mailbox list in the console
            self.box_find_last(cx);
            return Some(Flow::UsedUp);
        }
        if mods.ctrl && !mods.alt {
            let scroll = match key {
                Key::PageUp => Some(Scroll::Lines(-1)),
                Key::PageDown => Some(Scroll::Lines(1)),
                Key::Home => Some(Scroll::Top),
                Key::End => Some(Scroll::Bottom),
                _ => None,
            };
            if let Some(s) = scroll {
                self.scroll(cx, &console, s);
                // Ctrl+End: the caret of the input line to the end as well
                if key == Key::End {
                    cx.input_caret_to_end(&input_name(no));
                }
                return Some(Flow::UsedUp);
            }
            if let Key::Char(c @ '0'..='9') = key {
                if mods.shift {
                    // Ctrl+Shift+digit: into the input line
                    let text = self.text_block(no, c);
                    if !text.is_empty() {
                        cx.input_insert(&input_name(no), &text);
                    }
                } else {
                    self.send_text_block(cx, no, c);
                }
                return Some(Flow::UsedUp);
            }
        }
        if mods.shift && !mods.ctrl && !mods.alt && key == Key::Tab {
            let id = cx.form();
            cx.set_focus(id, &console);
            return Some(Flow::UsedUp);
        }
        if mods == Mods::default() && matches!(key, Key::PageUp | Key::PageDown) {
            self.scroll(cx, &console, Scroll::Page(key == Key::PageDown));
            return Some(Flow::UsedUp);
        }
        None
    }

    /// Events of the core the actions follow: the log, the progress, the queue of files.
    pub(super) fn ui_core_event(&mut self, cx: &mut Context, e: &CoreEvent) {
        match e {
            // the log: what the channel's console shows, but not the messages of the program
            CoreEvent::Output { channel, text, kind } if *kind != paxcore::OutputKind::Info => {
                if let Some(c) = self.model.channel_ui_mut(channel.index())
                    && let Some((path, f)) = c.log.as_mut()
                    && let Err(e) = f.write_all(&log_bytes(text))
                {
                    // (a full disk:) the file is closed and the user told, once
                    let file = path.display().to_string();
                    crate::log::error(format_args!("{file}: {e}"));
                    let text = tr!(i18n::channel::SAVE_WRITE_ERROR, file, e.to_string());
                    c.log = None;
                    self.ui.add_report(text);
                }
            }
            CoreEvent::Transfer { channel, progress } => {
                if let Some(c) = self.model.channel_ui_mut(channel.get()) {
                    c.progress = progress.clone();
                    // (the first bytes say little about the rate)
                    if let Some(p) = progress.as_ref().filter(|p| p.baud > 0 && p.bytes >= 1024) {
                        c.rate = p.baud;
                    }
                }
            }
            CoreEvent::LinkStats { channel, stats, .. } => {
                self.inspector_stats(cx, channel.get(), *stats)
            }
            CoreEvent::CanCancel { channel, can } => {
                let channel = channel.get();
                if let Some(c) = self.model.channel_ui_mut(channel) {
                    c.busy = *can;
                    if !can {
                        c.progress = None;
                    }
                }
                self.update_send_dialogs(cx, channel);
            }
            CoreEvent::SendQueue { channel, files, waiting } => {
                let channel = channel.get();
                if let Some(c) = self.model.channel_ui_mut(channel) {
                    c.queue = files.clone();
                    c.waiting = *waiting;
                }
                self.update_send_dialogs(cx, channel);
            }
            CoreEvent::Channel { info } => {
                let channel = info.channel.get();
                if info.status == ConnStatus::Disconnected
                    && let Some(c) = self.model.channel_ui_mut(channel)
                {
                    c.queue.clear();
                    c.waiting = 0;
                    c.busy = false;
                    c.progress = None;
                }
                self.update_send_dialogs(cx, channel);
            }
            CoreEvent::BoxListLine { channel } => self.box_list_line(cx, channel.index()),
            _ => {}
        }
    }

    /// After the core's events: the send dialogs show the state of their connections.
    pub(super) fn ui_after_events(&self, cx: &mut Context) {
        self.update_all_send_dialogs(cx);
    }

    /// The status and progress of the active channel, and the state of the actions.
    pub(super) fn ui_status(&self, root: &mut Control) {
        self.model.show_transfer(root);
        let states = main_action::action_states(&self.channel_facts());
        main_action::apply_action_states(root, &states);
    }

    // ---------------------------------------------------------------------------------------
    // Sending

    /// Puts `file` into the send queue of the channel's connection; the core makes the jobs
    /// and starts them one after the other. False: the channel is not connected (any more),
    /// nothing is queued.
    #[must_use]
    pub(super) fn send_file(&mut self, cx: &mut Context, channel: usize, file: SendFile) -> bool {
        let Some(no) = ChannelNo::new(channel).filter(|_| self.model.connected(channel)) else {
            return false;
        };
        // a file of this computer to a core on another: uploaded first
        if !self.upload_to_send(cx, channel, &file) {
            self.core.send(Command::SendFile { channel: no, file });
        }
        true
    }

    /// The send queue of a channel's connection as the send wizard lists it: the file being
    /// sent until it is done (also while its checksum is computed), then those waiting,
    /// `//read` files included; never a file being received.
    pub(super) fn queue_names(&self, channel: usize) -> Vec<String> {
        self.model.channel_ui(channel).map(|c| c.queue.clone()).unwrap_or_default()
    }

    /// How many files of the channel's send queue wait: all but the one being sent.
    pub(super) fn queue_waiting(&self, channel: usize) -> usize {
        self.model.channel_ui(channel).map_or(0, |c| c.waiting)
    }

    /// "Alle löschen" of the send queue: the files waiting leave it, the one being sent stays.
    pub(super) fn remove_waiting_files(&mut self, channel: usize) {
        if let Some(channel) = ChannelNo::new(channel).filter(|_| self.queue_waiting(channel) > 0) {
            self.core.send(Command::RemoveWaitingFiles { channel });
        }
    }

    // ---------------------------------------------------------------------------------------
    // The console

    /// Clears the console of channel `no`.
    fn clear_console(&mut self, cx: &mut Context, no: usize) {
        let name = self.console_of(no);
        if let Some(buf) = cx
            .find(main_win::FORM)
            .and_then(|id| cx.get(id))
            .and_then(|r| r.find_mut(&name))
            .and_then(|c| c.console_mut())
        {
            super::textbuffers::fill_console(buf, &[], false);
        }
        if let Some(channel) = Console::new(no) {
            self.core.send(Command::ClearJournal { channel });
        }
        self.journal_cleared(no);
    }

    pub(super) fn scroll(&self, cx: &mut Context, console: &str, s: Scroll) {
        let fonts = cx.fonts();
        let Some(c) = cx.root().find_mut(console) else { return };
        let view = c.console_view(fonts);
        let Some(buf) = c.console_mut() else { return };
        match s {
            Scroll::Lines(n) => buf.scroll_by(&view, n),
            Scroll::Page(down) => buf.scroll_page(&view, down),
            Scroll::Top => buf.scroll_top(&view),
            Scroll::Bottom => buf.scroll_bottom(&view),
        };
    }

    /// The text block of the digit `key` (`te_1`..`te_0`) for the connection of channel `no`
    /// (the station's own text, else the general one).
    fn text_block(&self, no: usize, key: char) -> String {
        let digit = key.to_digit(10).unwrap_or(0) as u8;
        let kind =
            TextKind::ALL.into_iter().find(|k| k.key() == Some(digit)).unwrap_or(TextKind::Key0);
        let call = self.model.info(no).filter(|_| self.has_connection(no)).map(|i| i.call.clone());
        let db = self.stations.borrow();
        crate::state::station_text(&db, &self.config.texts, kind, call.as_deref())
    }

    /// Ctrl+1..9: the text block of the key, sent on the connection (Ctrl+0 is the font's
    /// 100 %).
    fn send_text_block(&mut self, cx: &Context, no: usize, key: char) {
        let Some(channel) = ChannelNo::new(no).filter(|_| self.has_connection(no)) else {
            return;
        };
        let mut s = self.text_block(no, key);
        if s.is_empty() {
            return;
        }
        if !s.ends_with('\r') {
            s.push('\r');
        }
        self.core.send(Command::SendTextBlock { channel, text: s });
        self.play(cx, services::sounds::SoundEvent::Tx, no);
    }

    /// Ctrl+H: the hint of the channel's button below it.
    fn show_channel_hint(&self, cx: &mut Context) {
        let Some(main) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let button = button_name(self.model.active);
        let Some(root) = cx.get(main) else { return };
        let Some(r) = root.toolbar_item_rect(fonts, &button) else { return };
        let hint = root.find_item(&button).map(|b| b.hint.clone()).unwrap_or_default();
        if cx.form() == main {
            cx.show_key_hint(&hint, r.x, r.bottom() + 3);
        }
    }

    // ---------------------------------------------------------------------------------------
    // Windows of the View and Extras menus

    /// F11 in the send wizard, as the channel takes it while its console does not have the
    /// focus (the wizard has it): to the last mailbox list in the console; the main window
    /// comes to the front with the focus on the console.
    fn channel_f11(&mut self, cx: &mut Context) {
        self.box_find_last(cx);
        let Some(main) = cx.find(main_win::FORM) else { return };
        let console = self.console_of(self.model.active);
        cx.set_focus(main, &console);
        cx.bring_to_front(main);
    }
}

/// How the console is to scroll.
#[derive(Clone, Copy)]
pub(super) enum Scroll {
    Lines(i32),
    Page(bool),
    Top,
    Bottom,
}
