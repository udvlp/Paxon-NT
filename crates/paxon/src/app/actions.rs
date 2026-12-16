//! The actions of the main window and its channels beyond connecting: send, save, cancel,
//! print, clear the console, local echo, Pactor, the device status, the toolbar's text, the
//! language, help; the progress of a transfer in the status bar; the keys of a channel (text
//! blocks, scrolling, Ctrl+H).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

use paxcore::{Command, ConnStatus, Event as CoreEvent, GUTTER_CONNECTED, TransferProgress};
use transfer::SendJob;
use widgets::Control;
use widgets::input::{Event, Key, Mods};
use widgets::widget::{DialogResult, Kind};
use widgets::window::{Context, Flow, FormId};

use i18n::tr;

use super::main_action::{self, ChannelFacts, FocusTarget, MainAction};
use super::ui::{self, Button, Host};
use super::{App, button_name, input_name};
use crate::Forms;
use paxon::forms::device_status::id as dev_status;
use paxon::forms::devices::id as devices;
use paxon::forms::languages::id as languages;
use paxon::forms::main::id as main_win;
use paxon::forms::overwrite_append::id as overwrite;
use paxon::forms::send_file::id as send;
use paxon::forms::send_file_parts::id as parts;
use paxon::forms::send_file_templates::id as templates;
use paxon::forms::settings::id as settings;

/// What the actions keep per channel.
#[derive(Default)]
pub(super) struct ChannelUi {
    /// The file the channel's text goes to.
    log: Option<(PathBuf, File)>,
    /// The transfer running, as last reported.
    progress: Option<TransferProgress>,
    /// A protocol runs on the connection (it can be cancelled).
    busy: bool,
    /// The connection's send queue as the core last reported it: the file being sent (until
    /// it is done), then those waiting; `//read` files included.
    queue: Vec<String>,
    /// How many files of `queue` are not being sent yet.
    waiting: usize,
    /// The lines of mailbox lists marked in the console, until they are sent.
    pub(super) box_list: Option<super::boxlist::BoxList>,
}

/// What a message box or dialog opened by an action was for.
pub(super) enum Pending {
    ClearConsole(usize),
    /// Overwrite or append, asked for the log of a channel.
    Overwrite(usize, PathBuf),
    RepairDatabase,
    /// "Texteingabe wirklich abbrechen?" of a send dialog.
    CloseSend(FormId),
    /// A message about a file of a send dialog's Fertigstellen: the next file follows.
    SendNext(FormId),
    /// "Datei konnte nicht geöffnet werden. Noch einmal versuchen?" of a send dialog: Ja
    /// tries the file again, Nein leaves it out.
    SendRetry(FormId),
    Languages,
    /// "Station wirklich entfernen?" of the station database.
    RemoveStation(String),
    /// The question about new console rows; then OK (true) or Apply (false) goes on.
    ConsoleRows(bool),
    /// "Ungültiges Rufzeichen": the dialog for a new station opens again with this input.
    NewStation(String),
    /// A message that only needs OK.
    Info,
    /// The message of a failed start; the program ends after it.
    Fatal,
    /// Whether to look for new versions (asked once).
    UpdateConsent,
    /// A new version Paxon can install: download it?
    UpdateDownload(String),
    /// A new version Paxon cannot install: open its page?
    UpdatePage(String),
    /// The new version is downloaded: quit and install it?
    UpdateInstall(update::Download),
}

pub(super) struct Ui {
    pub(super) host: Box<dyn Host>,
    pub(super) channels: Vec<ChannelUi>,
    pub(super) pending: BTreeMap<FormId, Pending>,
    /// The device status window while it is open.
    device_status: Option<FormId>,
    /// The send dialogs (one per channel at most).
    pub(super) send: BTreeMap<FormId, super::sendfile_dlg::SendDialog>,
    /// The templates dialog of the send wizard while it is open.
    pub(super) templates: Option<super::sendfile_dlg::TemplatesDialog>,
    /// The files or the text of a send wizard being signed with PGP.
    pub(super) signing: Option<super::sendfile_dlg::Signing>,
    /// Asks gpg for its version and the secret keys (another thread of a send wizard runs it).
    pub(super) ask_gpg: fn() -> super::sendfile_dlg::PgpKeys,
    pub(super) stations: Option<super::stations::StationsDialog>,
    /// A message of the start for the user (from the station database), shown once the main
    /// window runs.
    report: Option<String>,
    /// The warnings shown already ([`Ui::warn_once`]).
    warned: BTreeSet<&'static str>,
    /// The message of a failed start.
    fatal: Option<String>,
    /// No language in the settings: the language dialog opens once the main window runs.
    ask_language: bool,
    pub(super) updates: super::updates::Updates,
    /// Edit › Find: what was looked for and the dialog.
    pub(super) find: super::inspect::Find,
    /// View › Link inspector while it is open.
    pub(super) inspector: Option<super::inspect::Inspector>,
}

impl Ui {
    pub(super) fn with_report(mut self, report: Option<String>) -> Ui {
        self.report = report;
        self
    }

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

    pub(super) fn with_ask_language(mut self, ask: bool) -> Ui {
        self.ask_language = ask;
        self
    }

    /// Whether to ask once if Paxon may look for new versions.
    pub(super) fn with_ask_updates(mut self, ask: bool) -> Ui {
        self.updates = super::updates::Updates::new(ask);
        self
    }

    pub(super) fn with_fatal(mut self, fatal: Option<String>) -> Ui {
        self.fatal = fatal;
        self
    }

    pub(super) fn new(channels: usize) -> Ui {
        Ui {
            host: Box::new(ui::System),
            channels: (0..=channels).map(|_| ChannelUi::default()).collect(),
            pending: BTreeMap::new(),
            device_status: None,
            send: BTreeMap::new(),
            templates: None,
            signing: None,
            // tests do not start the gpg of the machine
            #[cfg(not(test))]
            ask_gpg: super::sendfile_dlg::PgpKeys::ask,
            #[cfg(test)]
            ask_gpg: || super::sendfile_dlg::PgpKeys { info: None, keys: None },
            stations: None,
            report: None,
            warned: BTreeSet::new(),
            fatal: None,
            ask_language: false,
            updates: super::updates::Updates::new(false),
            find: super::inspect::Find { up: true, ..Default::default() },
            inspector: None,
        }
    }
}

const HELP_URL: &str = "https://www.paxon.app/help.html?ver=";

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

/// `%1.1f%%` of the progress label.
pub fn percent_text(p: f32) -> String {
    // halves round away from zero
    format!("{:.1}%", (f64::from(p) * 10.0).round() / 10.0)
}

/// Status bar field 2: the effective baud rate; empty when not known.
pub fn baud_text(baud: u32) -> String {
    if baud == 0 {
        return String::new();
    }
    let (r, unit) = if baud >= 1_000_000 {
        (baud as f64 / 1e6, "M")
    } else if baud >= 1000 {
        (baud as f64 / 1e3, "k")
    } else {
        (baud as f64, "")
    };
    if r >= 100.0 {
        format!("{r:3.0}{unit}bit/s")
    } else if r >= 10.0 {
        format!("{r:2.1}{unit}bit/s")
    } else {
        format!("{r:1.2}{unit}bit/s")
    }
}

/// Status bar field 1 during a transfer: "Warte..." while the file is prepared,
/// else the file with its size.
pub fn transfer_text(p: &TransferProgress) -> String {
    if p.preparing {
        return tr!(i18n::channel::WAITING).to_string();
    }
    let name =
        if p.file_name.is_empty() { tr!(i18n::channel::FILENAME_UNKNOWN) } else { &p.file_name };
    if p.total > 0 {
        format!("{name} ({}k)", (p.total as f64 / 1024.0).round() as u64)
    } else {
        name.to_string()
    }
}

/// The text of a log: CR LF line ends, code page 1252.
fn log_bytes(text: &str) -> Vec<u8> {
    let mut s = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => s.push_str("\r\n"),
            c => s.push(c),
        }
    }
    transfer::to_ansi(&s)
}

thread_local! {
    /// The station database for the hints over the console text. The consoles take a plain
    /// function for the hint (`Buffer::text_hint`), which cannot carry the database; they ask
    /// in the thread of the windows, where the program has put it ([`set_hint_db`]). One per
    /// thread and not per process: every program (every test) has its own.
    static HINT_DB: std::cell::RefCell<Option<std::sync::Arc<paxon::ext::Shared>>> =
        const { std::cell::RefCell::new(None) };
}

/// From now on the hints over the console text in this thread look up `shared` (the program
/// started last).
pub(super) fn set_hint_db(shared: std::sync::Arc<paxon::ext::Shared>) {
    HINT_DB.with(|db| *db.borrow_mut() = Some(shared));
}

/// The hint over console text: callsign and name of the station the word under the mouse
/// names, if it is in the database.
pub(super) fn text_hint(word: &str) -> Option<String> {
    let shared = HINT_DB.with(|db| db.borrow().clone())?;
    let db = shared.db();
    db.lookup(word, true).map(|e| format!("{}\r{}", e.call, e.name))
}

/// The hint over the gutter: when the line under the mouse was written and how long
/// ago (`Buffer::gutter_hint` of the consoles).
pub(super) fn gutter_hint(time: i64) -> String {
    gutter_hint_at(time, &jiff::ZonedDateTime::now(), &services::locale::current())
}

/// `time` in the time zone of `now`, the date and time in the regional format of `locale`.
fn gutter_hint_at(
    time: i64,
    now: &jiff::ZonedDateTime,
    locale: &services::locale::Locale,
) -> String {
    let Ok(dt) = jiff::Timestamp::from_second(time) else { return String::new() };
    let dt = dt.to_zoned_datetime(now.time_zone().clone());
    let today = match now.date().since(dt.date()).map(|span| span.get_days()) {
        Ok(0) => format!("{}, ", tr!(i18n::channel::TODAY)),
        Ok(1) => format!("{}, ", tr!(i18n::channel::YESTERDAY)),
        _ => String::new(),
    };
    let secs = (now.timestamp().as_second() - time).max(0);
    let (days, hours, minutes, seconds) =
        (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    let unit = |n: i64, one: i18n::Id, more: i18n::Id| {
        format!("{n} {}", if n == 1 { one.text() } else { more.text() })
    };
    let mut ago = String::new();
    if days > 0 {
        ago += &unit(days, i18n::channel::DAY, i18n::channel::DAYS);
        ago += ", ";
    }
    if days > 0 || hours > 0 {
        ago += &unit(hours, i18n::channel::HOUR, i18n::channel::HOURS);
        ago += ", ";
    }
    if days > 0 || hours > 0 || minutes > 0 {
        ago += &unit(minutes, i18n::channel::MINUTE, i18n::channel::MINUTES);
        ago += ", ";
    }
    ago += &unit(seconds, i18n::channel::SECOND, i18n::channel::SECONDS);
    // short date and long time of the regional settings (Paxon: 'ddddd, tt' in every language)
    let when = locale.format("ddddd, tt", dt.datetime());
    tr!(i18n::channel::DATE_TIME_HINT_FORMAT, today.as_str(), when.as_str(), ago.as_str())
}

/// The language codes offered and their names.
pub const LANGUAGES: [(&str, &str); 7] = [
    ("DE", "Deutsch"),
    ("EN", "English"),
    ("FR", "Français"),
    ("ES", "Español"),
    ("IT", "Italiano"),
    ("PT", "Português"),
    ("NL", "Nederlands"),
];

impl App {
    /// Whether the channel has an established connection.
    fn connected(&self, channel: usize) -> bool {
        self.infos.get(channel).is_some_and(|i| i.status == ConnStatus::Connected)
    }

    pub(super) fn has_connection(&self, channel: usize) -> bool {
        channel > 0 && self.infos.get(channel).is_some_and(|i| i.status != ConnStatus::Disconnected)
    }

    /// Opens a message box owned by the event's form; `pending` says what its answer is for.
    pub(super) fn ask(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        caption: &str,
        text: &str,
        buttons: &[Button],
        pending: Pending,
    ) {
        let owner = cx.form();
        self.ask_on(forms, cx, owner, caption, text, buttons, pending);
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
        pending: Pending,
    ) {
        if let Some(f) = ui::message_box(forms, cx.fonts(), caption, text, buttons) {
            let id = cx.show_modal_owned(owner, f);
            self.ui.pending.insert(id, pending);
        }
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
        let no = self.active;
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
        let no = self.active;
        let info = self.infos.get(no);
        ChannelFacts {
            channel: no,
            connection: self.has_connection(no),
            connection_echo: info.is_some_and(|i| i.local_echo),
            charset: info.map(|i| i.charset).unwrap_or_default(),
            pactor: info.is_some_and(|i| i.pactor),
            default_echo: self.config.general.local_echo,
            logging: self.ui.channels.get(no).is_some_and(|c| c.log.is_some()),
            device_status: self.ui.device_status.is_some(),
            link_inspector: self.ui.inspector.is_some(),
        }
    }

    // ---------------------------------------------------------------------------------------
    // Hooks of app.rs and its submodules

    /// The message of the start, if any: once, over the main window.
    pub(super) fn ui_report(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(text) = self.ui.fatal.take() {
            // (no splash screen after a failed start)
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], Pending::Fatal);
            return;
        }
        if let Some(text) = self.ui.report.take() {
            self.ask(forms, cx, "Paxon", &text, &[Button::Ok], Pending::Info);
        }
        // the first start in a language other than German or English: the language dialog
        if std::mem::take(&mut self.ui.ask_language) {
            self.open_languages(forms, cx);
        }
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
            if let Err(e) = self.ui.host.open_url(url) {
                paxon::log::error(format_args!("{url}: {e}"));
            }
            return Some(Flow::Continue);
        }
        if form != main_win::FORM {
            return self.dialog_event(forms, cx, form, event);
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
        if name == main_win::DEVICE_IMAGE {
            self.toggle_device_status(forms, cx);
            return Some(Flow::Continue);
        }
        use MainAction as A;
        let action = MainAction::of(cx.root(), name)?;
        let no = self.active;
        match action {
            A::Send => self.open_send(forms, cx, no),
            A::Save => self.save(forms, cx, no),
            A::Stop => {
                // cancels the file running; the others stay queued
                if no > 0 && self.ui.channels.get(no).is_some_and(|c| c.busy) {
                    self.core.send(Command::CancelTransfer { channel: no });
                }
            }
            A::Print => self.print(forms, cx, no),
            A::ClearConsole => self.ask(
                forms,
                cx,
                tr!(i18n::main::CLEAR_CONSOLE_TITLE),
                tr!(i18n::main::CLEAR_CONSOLE),
                &[Button::Yes, Button::No],
                Pending::ClearConsole(no),
            ),
            A::LocalEcho => {
                if let Some(info) = self.infos.get(no).filter(|_| self.has_connection(no)) {
                    self.core.send(Command::SetLocalEcho { channel: no, on: !info.local_echo });
                }
            }
            A::CharsetAuto | A::CharsetLatin1 | A::CharsetUtf8 => {
                let charset = super::main_action::CHARSETS
                    .into_iter()
                    .find(|&(a, _)| a == action)
                    .map(|(_, c)| c)
                    .unwrap_or_default();
                if self.has_connection(no) {
                    self.core.send(Command::SetCharset { channel: no, charset });
                }
            }
            A::Changeover | A::Breakin => {
                if self.infos.get(no).is_some_and(|i| i.pactor) && self.has_connection(no) {
                    self.core.send(if action == A::Changeover {
                        Command::PactorChangeOver { channel: no }
                    } else {
                        Command::PactorBreakIn { channel: no }
                    });
                }
            }
            A::DeviceStatus => self.toggle_device_status(forms, cx),
            A::LinkInspector => self.toggle_link_inspector(forms, cx),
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
            A::RepairDatabase => self.ask(
                forms,
                cx,
                "Paxon",
                tr!(i18n::main::DATABASE_REPAIR),
                &[Button::Ok, Button::Cancel],
                Pending::RepairDatabase,
            ),
            A::Help => {
                // the version as major.minor.release
                let url = format!("{HELP_URL}{}", paxon::version::PRODUCT);
                if let Err(e) = self.ui.host.open_url(&url) {
                    paxon::log::error(format_args!("{url}: {e}"));
                }
            }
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

    /// A form opened by the actions has closed. Returns whether it was one of them.
    pub(super) fn ui_closed(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        closed: FormId,
        result: DialogResult,
        root: &Control,
    ) -> bool {
        if let Some(p) = self.ui.pending.remove(&closed) {
            match p {
                Pending::ClearConsole(no) if result == DialogResult::Yes => {
                    self.clear_console(cx, no)
                }
                Pending::Overwrite(no, path)
                    if result == DialogResult::Yes || result == DialogResult::No =>
                {
                    self.start_log(forms, cx, no, path, result == DialogResult::No)
                }
                Pending::RepairDatabase if result == DialogResult::Ok => {
                    self.config.state.force_database_check = true
                }
                Pending::CloseSend(id) if result == DialogResult::Yes => {
                    if let Some(d) = self.ui.send.get_mut(&id) {
                        d.ask_close = false;
                    }
                    cx.close(id, DialogResult::Cancel);
                }
                Pending::SendNext(id) => self.send_resume(forms, cx, id, None),
                Pending::SendRetry(id) => {
                    self.send_resume(forms, cx, id, Some(result == DialogResult::Yes))
                }
                Pending::Languages if result == DialogResult::Ok => {
                    self.language_chosen(forms, cx, root)
                }
                Pending::RemoveStation(call) if result == DialogResult::Yes => {
                    self.remove_station(cx, &call)
                }
                Pending::NewStation(input) => self.open_new_station(forms, cx, &input),
                Pending::ConsoleRows(ok) => self.rows_answered(cx, result == DialogResult::Yes, ok),
                // the program ends
                Pending::Fatal => {
                    if let Some(main) = cx.find(main_win::FORM) {
                        cx.close(main, DialogResult::Cancel);
                    }
                }
                p @ (Pending::UpdateConsent
                | Pending::UpdateDownload(_)
                | Pending::UpdatePage(_)
                | Pending::UpdateInstall(_)) => self.update_answered(forms, cx, p, result),
                _ => {}
            }
            // a question of the updates waited for this one
            if self.ui.pending.is_empty() && self.ui.updates.waiting() {
                (self.wake)();
            }
            return true;
        }
        if self.find_closed(cx, closed) || self.inspector_closed(cx, closed, root) {
            return true;
        }
        if self.ui.device_status == Some(closed) {
            self.ui.device_status = None;
            let placement = root.window().map(|w| w.placement);
            let saved = placement.and_then(|p| p.saved());
            self.config.windows.device_status = config::Position {
                x: saved.map(|(x, _)| x),
                y: saved.map(|(_, y)| y),
                dpi: placement.and_then(|p| p.saved_scale()).map(widgets::Scale::dpi),
            };
            if let Some(m) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) {
                ui::set_action_checked(m, main_win::DEVICE_STATUS, false);
            }
            return true;
        }
        if self.ui.send.remove(&closed).is_some() {
            return true;
        }
        if self.ui.templates.as_ref().is_some_and(|t| t.form == closed) {
            if let Some(t) = self.ui.templates.take()
                && result == DialogResult::Ok
            {
                self.templates_done(t);
            }
            return true;
        }
        if self.parts_closed(cx, closed, result, root) {
            return true;
        }
        self.stations_closed(forms, cx, closed, result, root)
    }

    /// Keys of the main window: Ctrl+H, the text blocks, scrolling, the focus between console
    /// and input line; the send dialog's F keys.
    pub(super) fn ui_key(
        &mut self,
        cx: &mut Context,
        form: &str,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        if form == send::FORM {
            // F1..F12 go to the main window: F1..F10 and F12 switch the channel, F11 finds
            // the channel's last mailbox list
            let no = match key {
                Key::F(n @ 1..=10) => n as usize,
                Key::F(12) => 0,
                Key::F(11) if mods == Mods::default() => {
                    self.channel_f11(cx);
                    return Some(Flow::Handled);
                }
                _ => return None,
            };
            if mods == Mods::default() {
                if no <= self.channels {
                    self.activate(cx, no);
                }
                return Some(Flow::Handled);
            }
            return None;
        }
        if form != main_win::FORM {
            return None;
        }
        let ctrl = mods.ctrl && !mods.alt && !mods.shift;
        if ctrl && key == Key::Char('h') {
            self.show_channel_hint(cx);
            return Some(Flow::Handled);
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
                return Some(Flow::Handled);
            }
        }
        let no = self.active;
        let console = self.console_of(no);
        let console_focused = cx.root().find(&console).is_some_and(|c| c.ui.focused);
        if console_focused {
            return match key {
                Key::F(11) if mods == Mods::default() => {
                    self.scroll(cx, &console, Scroll::Bottom);
                    let id = cx.form();
                    cx.set_focus(id, &input_name(no));
                    Some(Flow::Handled)
                }
                Key::Tab if mods == Mods::default() => {
                    let id = cx.form();
                    cx.set_focus(id, &input_name(no));
                    Some(Flow::Handled)
                }
                _ => self.box_console_key(cx, key, mods),
            };
        }
        if key == Key::F(11) && mods == Mods::default() {
            // to the last mailbox list in the console
            self.box_find_last(cx);
            return Some(Flow::Handled);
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
                return Some(Flow::Handled);
            }
            if let Key::Char(c @ '0'..='9') = key {
                if mods.shift {
                    // Ctrl+Shift+digit: into the input line
                    let text = self.text_block(no, c);
                    if !text.is_empty() {
                        cx.input_insert(&input_name(no), &text);
                    }
                } else {
                    self.send_text_block(no, c);
                }
                return Some(Flow::Handled);
            }
        }
        if mods.shift && !mods.ctrl && !mods.alt && key == Key::Tab {
            let id = cx.form();
            cx.set_focus(id, &console);
            return Some(Flow::Handled);
        }
        if mods == Mods::default() && matches!(key, Key::PageUp | Key::PageDown) {
            self.scroll(cx, &console, Scroll::Page(key == Key::PageDown));
            return Some(Flow::Handled);
        }
        None
    }

    /// Events of the core the actions follow: the log, the progress, the queue of files.
    pub(super) fn ui_core_event(&mut self, cx: &mut Context, e: &CoreEvent) {
        match e {
            // the log: what the channel's console shows, but not the messages of the program
            CoreEvent::Output { channel, text, kind } if *kind != paxcore::OutputKind::Info => {
                if let Some(c) = self.ui.channels.get_mut(*channel)
                    && let Some((path, f)) = c.log.as_mut()
                    && let Err(e) = f.write_all(&log_bytes(text))
                {
                    // (a full disk:) the file is closed and the user told, once
                    let file = path.display().to_string();
                    paxon::log::error(format_args!("{file}: {e}"));
                    let text = tr!(i18n::channel::SAVE_WRITE_ERROR, file, e.to_string());
                    c.log = None;
                    self.ui.add_report(text);
                }
            }
            CoreEvent::Transfer { channel, progress } => {
                if let Some(c) = self.ui.channels.get_mut(*channel) {
                    c.progress = progress.clone();
                }
            }
            CoreEvent::LinkStats { channel, stats } => self.inspector_stats(cx, *channel, *stats),
            CoreEvent::CanCancel { channel, can } => {
                let channel = *channel;
                if let Some(c) = self.ui.channels.get_mut(channel) {
                    c.busy = *can;
                    if !can {
                        c.progress = None;
                    }
                }
                self.update_send_dialogs(cx, channel);
            }
            CoreEvent::SendQueue { channel, files, waiting } => {
                if let Some(c) = self.ui.channels.get_mut(*channel) {
                    c.queue = files.clone();
                    c.waiting = *waiting;
                }
                self.update_send_dialogs(cx, *channel);
            }
            CoreEvent::Channel(info) => {
                let channel = info.channel;
                if info.status == ConnStatus::Disconnected
                    && let Some(c) = self.ui.channels.get_mut(channel)
                {
                    c.queue.clear();
                    c.waiting = 0;
                    c.busy = false;
                    c.progress = None;
                }
                self.update_send_dialogs(cx, channel);
            }
            CoreEvent::PortStatus { .. } => self.fill_device_status(cx),
            CoreEvent::BoxListLine { channel } => self.box_list_line(cx, *channel),
            _ => {}
        }
    }

    /// After the core's events: the send dialogs show the state of their connections.
    pub(super) fn ui_after_events(&self, cx: &mut Context) {
        let channels: std::collections::BTreeSet<usize> =
            self.ui.send.values().map(|d| d.channel).collect();
        for c in channels {
            self.update_send_dialogs(cx, c);
        }
    }

    /// The status and progress of the active channel, and the state of the actions.
    pub(super) fn ui_status(&self, root: &mut Control) {
        let no = self.active;
        let c = self.ui.channels.get(no);
        let connected = no > 0 && self.connected(no);
        // a transfer with a file: GoText has none, the status stays as it is
        let progress = c.and_then(|c| c.progress.as_ref()).filter(|_| connected);
        // the Stop button: while the transfer can be cancelled
        let busy = connected && c.is_some_and(|c| c.busy);
        if no > 0 {
            let field1 = if let Some(p) = progress {
                transfer_text(p)
            } else {
                c.and_then(|c| c.log.as_ref())
                    .and_then(|(p, _)| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default()
            };
            Self::set_pane(root, 1, |p| p.caption = field1);
        }
        let baud = progress.map(|p| p.baud).unwrap_or(0);
        Self::set_pane(root, 2, |p| p.caption = baud_text(baud));
        let show = progress.is_some();
        let percent = progress.map(|p| p.percent).unwrap_or(0.0);
        if let Some(g) = root.find_mut(main_win::PROGRESS) {
            g.visible = show;
            if let Kind::Gauge(g) = &mut g.kind {
                g.progress = percent.round() as i64;
            }
        }
        if let Some(l) = root.find_mut(main_win::PROGRESS_TEXT) {
            l.visible = show;
            l.set_caption(&percent_text(percent));
        }
        // the actions of the channel
        super::images::stop_image(root, busy);
        let states = main_action::action_states(&self.channel_facts());
        main_action::apply_action_states(root, &states);
    }

    // ---------------------------------------------------------------------------------------
    // Sending

    /// Puts `jobs` into the send queue of the channel's connection; the core starts them one
    /// after the other. False: the channel is not connected (any more), nothing is queued.
    #[must_use]
    pub(super) fn send_jobs(&mut self, channel: usize, jobs: Vec<SendJob>) -> bool {
        if !self.connected(channel) {
            return false;
        }
        let Some(info) = self.infos.get(channel).cloned() else { return false };
        let info = paxon::sendfile::connection_info(&info);
        for job in jobs {
            let protocol = paxon::sendfile::protocol(self.shared.clone(), job, &info);
            self.core.send(Command::StartProtocol { channel, protocol });
        }
        true
    }

    /// The send queue of a channel's connection as the send wizard lists it: the file being
    /// sent until it is done (also while its checksum is computed), then those waiting,
    /// `//read` files included; never a file being received.
    pub(super) fn queue_names(&self, channel: usize) -> Vec<String> {
        self.ui.channels.get(channel).map(|c| c.queue.clone()).unwrap_or_default()
    }

    /// How many files of the channel's send queue wait: all but the one being sent.
    pub(super) fn queue_waiting(&self, channel: usize) -> usize {
        self.ui.channels.get(channel).map_or(0, |c| c.waiting)
    }

    /// "Alle löschen" of the send queue: the files waiting leave it, the one being sent stays.
    pub(super) fn remove_waiting_files(&mut self, channel: usize) {
        if self.queue_waiting(channel) > 0 {
            self.core.send(Command::RemoveWaitingFiles { channel });
        }
    }

    // ---------------------------------------------------------------------------------------
    // Saving

    /// Ends the log, or asks for a file and starts one with the selected text.
    fn save(&mut self, forms: &Forms, cx: &mut Context, no: usize) {
        let Some(c) = self.ui.channels.get_mut(no) else { return };
        if c.log.take().is_some() {
            return;
        }
        let name = match self.infos.get(no).filter(|_| self.has_connection(no)) {
            Some(i) => format!("{}.txt", i.call),
            None => format!("{}.txt", tr!(i18n::channel::CHANNEL, no)),
        };
        let dir = self.shared.settings().folders.reception.clone();
        let Some(mut path) = self.ui.host.pick_save(
            tr!(i18n::channel::SAVE_DIALOG_TITLE),
            &dir,
            &name,
            tr!(i18n::channel::SAVE_DIALOG_FILTER),
        ) else {
            return;
        };
        // `txt` without an extension
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        if path.exists() {
            let Ok(mut form) = forms.load(overwrite::FORM, cx.fonts()) else {
                return;
            };
            let file =
                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Some(l) = form.find_mut(overwrite::MESSAGE) {
                l.set_caption(&tr!(i18n::channel::OVERWRITE_OR_APPEND, file));
            }
            let id = cx.show_modal(form);
            self.ui.pending.insert(id, Pending::Overwrite(no, path));
        } else {
            self.start_log(forms, cx, no, path, false);
        }
    }

    /// Opens the log (appending or not) and writes the selected text; a selection that does
    /// not reach the end closes the file again.
    fn start_log(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        no: usize,
        path: PathBuf,
        append: bool,
    ) {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(append)
            .truncate(!append)
            .open(&path);
        let mut file = match file {
            Ok(f) => f,
            Err(_) => {
                self.ask(
                    forms,
                    cx,
                    tr!(i18n::channel::SAVE_DIALOG_TITLE),
                    tr!(i18n::channel::FILE_ERROR),
                    &[Button::Ok],
                    Pending::Info,
                );
                return;
            }
        };
        let console = self.console_of(no);
        let Some(main) = cx.find(main_win::FORM) else { return };
        let (text, continued) = match cx
            .get(main)
            .and_then(|r| r.find_mut(&console))
            .and_then(|c| c.console.as_mut())
        {
            Some(buf) => {
                let s = buf.selection();
                let text = buf.selected_text();
                buf.unselect();
                (text, s.is_some_and(|s| s.bottom >= buf.rows as i32))
            }
            None => (String::new(), false),
        };
        let _ = file.write_all(&transfer::to_ansi(&text));
        if (text.is_empty() || continued)
            && let Some(c) = self.ui.channels.get_mut(no)
        {
            c.log = Some((path, file));
        }
        if let Some(root) = cx.get(main) {
            self.status_update(root);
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
            .and_then(|c| c.console.as_mut())
        {
            let mut fresh = widgets::console::Buffer::new(buf.cols, buf.rows);
            fresh.palette = buf.palette;
            fresh.text_color = buf.text_color;
            fresh.gutter_hint = buf.gutter_hint;
            fresh.text_hint = buf.text_hint;
            *buf = fresh;
        }
    }

    /// Prints the selected lines, else the text written, to the printer.
    fn print(&mut self, forms: &Forms, cx: &mut Context, no: usize) {
        let name = self.console_of(no);
        let Some(buf) = cx.root().find(&name).and_then(|c| c.console.as_ref()) else { return };
        let last = buf.rows.saturating_sub(1);
        let (from, to) = match buf.selection() {
            Some(s) => (s.top.max(0) as usize, (s.bottom.max(0) as usize).min(last)),
            // from the last "Connected to" line, without one from the first written line
            None => match (0..=last)
                .rev()
                .find(|&y| buf.header(y as i32).is_some_and(|h| h.image == GUTTER_CONNECTED))
                .or_else(|| (0..=last).find(|&y| !buf.line(y).trim().is_empty()))
            {
                Some(first) => (first, last),
                None => return,
            },
        };
        // the runs of one colour, without the blanks at the end of the line
        let lines: Vec<paxon::print::Line> = (from..=to)
            .map(|y| {
                let mut runs = buf.runs(y);
                while let Some((_, t)) = runs.last_mut() {
                    let n = t.trim_end().len();
                    if n > 0 {
                        t.truncate(n);
                        break;
                    }
                    runs.pop();
                }
                runs
            })
            .collect();
        if let Err(e) = self.ui.host.print("Paxon", &lines) {
            let title = tr!(i18n::main::PRINT_TITLE);
            self.ask(forms, cx, title, &e.to_string(), &[Button::Ok], Pending::Info);
        }
    }

    pub(super) fn scroll(&self, cx: &mut Context, console: &str, s: Scroll) {
        let fonts = cx.fonts();
        let Some(c) = cx.root().find_mut(console) else { return };
        let face = c.face(fonts);
        let view = widgets::console::View::new(widgets::Rect::new(0, 0, c.rect.w, c.rect.h), &face);
        let Some(buf) = c.console.as_mut() else { return };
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
        let kind = 4 + (digit + 9) % 10;
        let call = self.infos.get(no).filter(|_| self.has_connection(no)).map(|i| i.call.clone());
        let db = self.shared.db();
        let settings = self.shared.settings();
        paxon::ext::station_text(&db, &settings.texts, kind, call.as_deref())
    }

    /// Ctrl+1..9, 0: the text block of the key, sent on the connection.
    fn send_text_block(&mut self, no: usize, key: char) {
        if !self.has_connection(no) {
            return;
        }
        let mut s = self.text_block(no, key);
        if s.is_empty() {
            return;
        }
        if !s.ends_with('\r') {
            s.push('\r');
        }
        self.core.send(Command::SendTextBlock { channel: no, text: s });
        self.play(services::sounds::SoundEvent::Tx, no);
    }

    /// Ctrl+H: the hint of the channel's button below it.
    fn show_channel_hint(&self, cx: &mut Context) {
        let Some(main) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let button = button_name(self.active);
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
        let console = self.console_of(self.active);
        cx.set_focus(main, &console);
        cx.bring_to_front(main);
    }

    /// Shows or closes the device status.
    fn toggle_device_status(&mut self, forms: &Forms, cx: &mut Context) {
        if let Some(id) = self.ui.device_status {
            cx.close(id, DialogResult::Cancel);
            return;
        }
        let Ok(mut form) = forms.load(dev_status::FORM, cx.fonts()) else { return };
        let p = self.config.windows.device_status;
        let width = form.rect.w;
        let Some(win) = form.window_mut() else { return };
        // where it was (kept on a monitor), else as the form says
        if let (Some(x), Some(y)) = (p.x, p.y) {
            win.placement = super::main_window::saved_placement(x, y, p.dpi);
        }
        // only the height can change
        let w = win.outer_size.map_or(width + 16, |(w, _)| w);
        (win.min_width, win.max_width) = (w, w);
        let id = cx.show(form);
        self.ui.device_status = Some(id);
        self.fill_device_status(cx);
    }

    /// The device status: a line per device with its parameters and state.
    pub(super) fn fill_device_status(&self, cx: &mut Context) {
        let Some(id) = self.ui.device_status else { return };
        let rows = paxon::device_page::status_rows(&self.config.devices, self.device_context());
        if let Some(lv) = cx.get(id).and_then(|r| r.find_mut(dev_status::DEVICE_LIST)) {
            lv.list.rows = rows;
        }
        if let Some(root) = cx.get(id) {
            self.update_device_menu(root);
        }
    }

    /// The core's port of the device selected in the device status if it can calibrate (6PACK,
    /// PR430) and is not disabled.
    fn selected_calibrating(&self, root: &Control) -> Option<u32> {
        let lv = root.find(dev_status::DEVICE_LIST)?;
        let i = widgets::lists::selected_row(&lv.list)?;
        let d = self.config.devices.get(i)?;
        let calibrates = !d.disabled
            && matches!(d.kind, config::DeviceKind::Sixpack(_) | config::DeviceKind::Pr430(_));
        if calibrates { self.device_ports.get(i).copied() } else { None }
    }

    /// The context menu of the device status calibrates a 6PACK TNC or a PR430: its items are
    /// there for those devices only (without items it does not open).
    fn update_device_menu(&self, root: &mut Control) {
        let on = self.selected_calibrating(root).is_some();
        if let Some(lv) = root.find_mut(dev_status::DEVICE_LIST) {
            for item in lv.menus.iter_mut().flat_map(|m| m.items.iter_mut()) {
                item.visible = on;
            }
        }
    }

    /// Opens the language list.
    fn open_languages(&mut self, forms: &Forms, cx: &mut Context) {
        let Ok(mut f) = forms.load(languages::FORM, cx.fonts()) else { return };
        let current = self.config.general.language.to_ascii_uppercase();
        if let Some(lv) = f.find_mut(languages::LANGUAGE_LIST) {
            lv.list.rows = LANGUAGES.iter().map(|(_, n)| widgets::lists::Row::new([*n])).collect();
            let i = LANGUAGES.iter().position(|(c, _)| *c == current).unwrap_or(0);
            widgets::lists::select_row(&mut lv.list, Some(i));
        }
        // a language is selected: OK takes it (also the current one) without a change first
        ui::set_enabled(&mut f, languages::OK, true);
        let id = cx.show_modal(f);
        self.ui.pending.insert(id, Pending::Languages);
    }

    /// OK in the language list: the choice is stored and the program shows it at once (Paxon
    /// asked for a restart).
    fn language_chosen(&mut self, forms: &Forms, cx: &mut Context, root: &Control) {
        let Some(i) = root
            .find(languages::LANGUAGE_LIST)
            .and_then(|lv| widgets::lists::selected_row(&lv.list))
        else {
            return;
        };
        let Some((code, _)) = LANGUAGES.get(i) else { return };
        self.config.general.language = code.to_string();
        if let Some(lang) = i18n::Language::from_code(code) {
            self.switch_language(forms, cx, lang);
        }
    }

    /// Events of the dialogs of the actions (not of the main window).
    fn dialog_event(
        &mut self,
        forms: &Forms,
        cx: &mut Context,
        form: &str,
        event: &Event,
    ) -> Option<Flow> {
        match (form, event) {
            // a double click only on a language
            (languages::FORM, Event::DoubleClick(n)) if n == languages::LANGUAGE_LIST => {
                let selected = cx
                    .root()
                    .find(languages::LANGUAGE_LIST)
                    .is_some_and(|lv| widgets::lists::selected_row(&lv.list).is_some());
                Some(if selected { Flow::Close(DialogResult::Ok) } else { Flow::Continue })
            }
            // closes only once a language is selected
            (languages::FORM, Event::Close(_)) => {
                let selected = cx
                    .root()
                    .find(languages::LANGUAGE_LIST)
                    .is_some_and(|lv| widgets::lists::selected_row(&lv.list).is_some());
                Some(if selected { Flow::Continue } else { Flow::Handled })
            }
            (languages::FORM, Event::Change(n)) if n == languages::LANGUAGE_LIST => {
                let selected = cx
                    .root()
                    .find(languages::LANGUAGE_LIST)
                    .is_some_and(|lv| widgets::lists::selected_row(&lv.list).is_some());
                ui::set_enabled(cx.root(), languages::OK, selected);
                Some(Flow::Continue)
            }
            (dev_status::FORM, Event::Change(n)) if n == dev_status::DEVICE_LIST => {
                self.update_device_menu(cx.root());
                Some(Flow::Continue)
            }
            (dev_status::FORM, Event::Click(n))
                if n == dev_status::CALIBRATE || n == dev_status::CALIBRATE_STOP =>
            {
                if let Some(port) = self.selected_calibrating(cx.root()) {
                    let minutes = u32::from(n == dev_status::CALIBRATE);
                    self.core.send(Command::Calibrate { port, minutes });
                }
                Some(Flow::Continue)
            }
            (paxon::forms::find::id::FORM, _) => Some(self.find_event(forms, cx, event)),
            (send::FORM, _) => self.send_dialog_event(forms, cx, event),
            (templates::FORM, _) => self.templates_event(cx, event),
            (parts::FORM, _) => self.parts_event(cx, event),
            // the link to the station database on the texts, remote and sounds pages
            (settings::FORM, Event::Click(n))
                if paxon::settings_form::DATABASE_LINKS.contains(&n.as_str()) =>
            {
                self.open_stations(forms, cx);
                Some(Flow::Continue)
            }
            // a page shown for the first time: its first control gets the focus
            (settings::FORM, Event::Change(n)) if n == settings::PAGES => {
                let first = self.settings_dialog.as_mut().and_then(|d| d.page_change(cx.root()));
                if let Some(name) = first {
                    let id = cx.form();
                    cx.set_focus(id, &name);
                }
                Some(Flow::Continue)
            }
            // the buttons of the device page leave the focus on the device list (also once
            // the dialog they open has closed); the click itself is the settings dialog's
            (settings::FORM, Event::Click(n))
                if matches!(
                    n.as_str(),
                    devices::ADD
                        | devices::REMOVE
                        | devices::PROPERTIES
                        | devices::UP
                        | devices::DOWN
                ) =>
            {
                let id = cx.form();
                cx.set_focus(id, paxon::device_page::LIST);
                None
            }
            _ => self.stations_event(forms, cx, form, event),
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baud_rate_as_delphi_shows_it() {
        assert_eq!(baud_text(0), "");
        assert_eq!(baud_text(300), "300bit/s");
        assert_eq!(baud_text(45), "45.0bit/s");
        assert_eq!(baud_text(9), "9.00bit/s");
        assert_eq!(baud_text(1200), "1.20kbit/s");
        assert_eq!(baud_text(19200), "19.2kbit/s");
        assert_eq!(baud_text(2_500_000), "2.50Mbit/s");
    }

    #[test]
    fn transfer_field() {
        let p = TransferProgress {
            file_name: "bild.jpg".into(),
            preparing: true,
            ..Default::default()
        };
        assert_eq!(transfer_text(&p), "Warte...");
        let p =
            TransferProgress { file_name: "bild.jpg".into(), total: 9000, ..Default::default() };
        assert_eq!(transfer_text(&p), "bild.jpg (9k)");
        let p = TransferProgress::default();
        assert_eq!(transfer_text(&p), "(unbekannt)");
        assert_eq!(percent_text(12.34), "12.3%");
    }

    #[test]
    fn gutter_hint_says_when_and_how_long_ago() {
        use jiff::civil::date;
        let local = |d: jiff::civil::Date, h, m, s| {
            d.at(h, m, s, 0).to_zoned_datetime(jiff::tz::TimeZone::system()).unwrap()
        };
        let de = services::locale::Locale::fixed();
        let now = local(date(2026, 12, 8), 14, 30, 0);
        let t = local(date(2026, 12, 8), 14, 29, 59).timestamp().as_second();
        assert_eq!(gutter_hint_at(t, &now, &de), "Heute, 08.12.2026, 14:29:59\r\n(vor 1 Sekunde)");
        let t = local(date(2026, 12, 7), 13, 28, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &de),
            "Gestern, 07.12.2026, 13:28:00\r\n(vor 1 Tag, 1 Stunde, 2 Minuten, 0 Sekunden)"
        );
        let t = local(date(2026, 12, 1), 14, 30, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &de),
            "01.12.2026, 14:30:00\r\n(vor 7 Tagen, 0 Stunden, 0 Minuten, 0 Sekunden)"
        );
        // the regional settings decide the format of date and time
        let mut us = de;
        us.short_date_format = "M/d/yyyy".into();
        us.long_time_format = "h:mm:ss AMPM".into();
        us.date_separator = '/';
        us.time_pm = "PM".into();
        let t = local(date(2026, 12, 7), 13, 28, 0).timestamp().as_second();
        assert_eq!(
            gutter_hint_at(t, &now, &us),
            "Gestern, 12/7/2026, 1:28:00 PM\r\n(vor 1 Tag, 1 Stunde, 2 Minuten, 0 Sekunden)"
        );
    }

    #[test]
    fn log_lines_end_with_cr_lf() {
        assert_eq!(log_bytes("a\nb\r\nä"), b"a\r\nb\r\n\xe4");
    }
}
