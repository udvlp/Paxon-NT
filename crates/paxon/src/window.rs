//! The program `paxon`: the main window wired to the core, the devices of the settings as
//! ports ([`main`]; in the Windows and macOS packages run from the shared library,
//! `paxon_base::shared`).
//!
//! ```text
//! paxon [--config <paxon.toml>] [--lang DE|EN|FR|ES|IT|PT|NL]
//!       [--import-registry | --import-reg <file.reg>]
//! paxon --version
//! ```
//!
//! The developer modes (rendering and checking the forms, the AXUDP self test) are the
//! separate program `paxon-dev` (crates/paxon-dev), which the packages do not ship.

use crate::args::{self, Args, Mode};
use crate::{Forms, app};

use crate::resources;
use crate::{crash, instance, session, version};

use crate::forms::main::id as main_win;
use crate::forms::unhandled_exception::id as error_dlg;
use i18n::Language;
use std::path::{Path, PathBuf};
use std::time::Duration;
use widgets::Fonts;
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};

/// The program: settings loaded (or imported from the registry at the first start), the core
/// started, the main window shown; the settings are saved when it closes.
fn run_program(
    lang: Option<Language>,
    fonts: &Fonts,
    file: Option<PathBuf>,
    import: Option<crate::setup::Import>,
) -> Result<(), Box<dyn std::error::Error>> {
    // one program per settings file; a second start brings the first to the front, or opens
    // another window on its core if the settings allow it (`general.more_windows`)
    let settings = file.clone().or_else(config::Config::default_path);
    // (a backup to be put back: the windows before are ending, `App::starts_again`)
    let restoring = settings.as_deref().is_some_and(paxon_backup::backup::staged);
    let claimed =
        claim_after(settings.as_deref(), if restoring { RESTORE_WAIT } else { Duration::ZERO });
    let second = claimed.is_none() && more_windows(settings.as_deref());
    let Some(lock) = claimed.or_else(|| second.then_some(None)) else {
        if !instance::activate_running(settings.as_deref()) {
            // (the language of the settings is not known here: that of --lang or the system)
            if lang.is_none()
                && let Some(l) = crate::setup::system_language().and_then(Language::from_code)
            {
                i18n::set_language(l);
            }
            instance::tell_running();
        }
        std::process::exit(2);
    };
    // held until the program has ended (its settings saved); the main window is written
    // into it once it is there
    let lock = std::rc::Rc::new(lock);
    let window_lock = lock.clone();
    // a second start asks for the window (instance::listen, other systems than Windows)
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // ... on a port named in a file that goes at the end (instance::stop_listening)
    #[cfg(not(windows))]
    let listening = settings.clone().filter(|_| !second);
    // the App Paths entry (HKEY_CURRENT_USER); not for a start with
    // --config (another settings file: a portable or test start leaves the registry alone)
    if file.is_none()
        && let Ok(exe) = std::env::current_exe()
    {
        let _ = crate::os::register_app_path(&exe);
    }
    // a backup put back before anything of what it replaces is read
    let restored = settings.as_deref().filter(|_| restoring && !second).and_then(|s| {
        if let Some(d) = s.parent() {
            crate::log::init(d);
        }
        paxon_backup::backup::apply_staged(s, RESTORE_WAIT)
    });
    let named = file.clone();
    let mut loaded = crate::setup::load_config(file, import);
    // the defaults in place of settings that could not be read do not tell how many channels
    // there were: those that have a text buffer are there again
    loaded.keep_buffered_channels();
    // what could not be read goes from the file: told once, not at every start. The file is the
    // core's, but this window may work on one elsewhere. A core of another version that runs
    // with it may know what this program does not.
    let own = |s: &Path| {
        paxon_link::lock::running(s).is_none_or(|c| c.program == crate::version::RELEASE)
    };
    let unsaved = match &loaded.path {
        Some(p) if loaded.incomplete.is_some() && own(p) => loaded.save_what_was_read().err(),
        _ => None,
    };
    // `file`: the settings file, in whose folder the data of the program is; `path`: where
    // the settings are saved, none for a file that must stay as it is
    let crate::setup::Loaded { mut config, file, path, note, damaged, incomplete } = loaded;
    // the error log next to the settings, from the first thing there is to tell
    if let Some(d) = file.as_deref().and_then(Path::parent) {
        crate::log::init(d);
    }
    // the steps of closing the devices too: where a driver hangs, the log tells
    devices::trace::set_writer(|t| crate::log::error(t));
    if let Some(n) = note {
        crate::log::error(format_args!("{n}"));
    }
    if let Some(e) = unsaved {
        crate::log::error(format_args!("the settings are not written anew: {e}"));
    }
    config.run.state.dirty = true;
    // the version of this start; another one checks the database
    config.run.state.started(crate::version::PRODUCT);
    // the first start: the language of the system (German or English); any other is asked
    // for once the main window runs
    if config.general.language.is_empty()
        && let Some(code) = crate::setup::system_language()
    {
        config.general.language = code.to_string();
    }
    // the language chosen (Extras / Sprache) for forms and messages, unless --lang says
    // otherwise
    let lang = lang.or_else(|| Language::from_code(config.window_language())).unwrap_or_default();
    i18n::set_language(lang);
    // numbers with the separators of the regional settings, as Delphi in every language (the
    // tests keep those of the language)
    i18n::set_separator_source(|| locale::current().number_separators());
    let forms = &Forms::default();
    // a settings file that could not be read, or in parts only: told in a message box once
    // the main window runs
    let settings_report = damaged.map(|d| d.message()).or_else(|| incomplete.map(|i| i.message()));
    // how putting back a backup went
    let restored = restored.map(|r| match r {
        Ok(kept) => i18n::tr!(i18n::backup::RESTORED, kept.display().to_string()),
        Err(e) => i18n::tr!(i18n::backup::NOT_RESTORED, e),
    });
    let settings_report = match (restored, settings_report) {
        (Some(a), Some(b)) => Some(format!("{a}\r\r{b}")),
        (a, b) => a.or(b),
    };
    // unhandled errors are reported in the error dialog, with its texts
    if let Ok(dlg) = forms.load(error_dlg::FORM, fonts) {
        let caption = dlg.caption();
        let caption = if caption.is_empty() { "Paxon" } else { caption }.to_string();
        let intro = dlg.find(error_dlg::INTRO).map(|l| l.caption().to_string()).unwrap_or_default();
        crash::install(caption, intro);
    }
    // an AppImage writes its menu entry and icon, so that the desktop shows its icon
    #[cfg(target_os = "linux")]
    crate::desktop::integrate();
    // the windows' own icon on Linux and the BSDs (Windows: the executable's icon resource)
    #[cfg(all(unix, not(target_os = "macos")))]
    widgets::window::set_icon(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/icons/paxon-128.png"
    )));
    // the forms show images from here on
    app::image_list_init(fonts);
    let mut form = forms.load(main_win::FORM, fonts)?;
    app::restore_placement(&mut form, &config.run.windows.main, fonts);
    app::restore_columns(&mut form, &config.run.windows.columns);
    app::editor_gutter(&mut form, fonts);
    // "Paxon NT 4.0.4005"
    form.set_caption(&instance::window_caption());
    app::build_main_window(&mut form, fonts, &config);
    let splash_enabled = config.general.splash_screen;
    // the start not begun (`AppEvent::Preparing`): the settings, their file (the data of the
    // program is in its folder) and where they are saved (none: they are not)
    let start = Some((config, file, path));
    // the handler owns the program; it comes back here when the loop has ended
    let shared = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = shared.clone();
    #[cfg(target_os = "macos")]
    let listening_at_end = listening.clone();
    let result = widgets::window::run_app_with_waker(form, fonts, move |waker| {
        #[cfg(not(windows))]
        if let Some(s) = settings.as_ref().filter(|_| !second) {
            let w = waker.clone();
            instance::listen(s, asked.clone(), move || {
                w.wake();
            });
        }
        #[cfg(windows)]
        let _ = &settings;
        let wake: paxcore::Waker = {
            let w = waker.clone();
            std::sync::Arc::new(move || {
                w.wake();
            })
        };
        let w = waker.clone();
        crash::set_waker(move || w.wake());
        session::watch(move || waker.wake());
        // ⌘Q and the end of the session end the program through the event loop (`quit`)
        #[cfg(target_os = "macos")]
        crate::quit::take_over();
        let mut program = Program {
            forms,
            start,
            splash_enabled,
            splash: app::Splash::Off,
            errors: crash::Reporter::default(),
            settings_report,
            core_report: std::cell::Cell::new(None),
            second,
            window_lock,
            window_tries: 0,
            failed: None,
            updating: None,
            no_way: false,
            unreached: None,
            asked,
            wake,
            app: slot,
            #[cfg(target_os = "macos")]
            listening: listening_at_end,
        };
        move |cx: &mut Context, event: AppEvent| program.event(cx, event)
    });
    let main = result.as_ref().ok().map(|(_, root)| root);
    let mut again = false;
    if let Some(app) = shared.borrow_mut().take() {
        again = app.starts_again();
        app.finish(main);
    }
    devices::trace::step("Ende: Programm endet");
    #[cfg(not(windows))]
    if let Some(s) = &listening {
        instance::stop_listening(s);
    }
    session::done();
    // the settings are saved: another start may have them
    drop(lock);
    if again {
        start_again(named.as_deref(), &std::env::args().collect::<Vec<_>>());
    }
    result?;
    Ok(())
}

/// How long the start with a backup to be put back waits for the windows and the core before
/// to end.
const RESTORE_WAIT: Duration = Duration::from_secs(15);

/// [`instance::claim`], tried for `wait` while another program holds the settings.
fn claim_after(settings: Option<&Path>, wait: Duration) -> Option<Option<instance::Lock>> {
    let until = portable::time::Instant::now() + wait;
    loop {
        let claimed = instance::claim(settings);
        if claimed.is_some() || portable::time::Instant::now() >= until {
            return claimed;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The arguments of the program started again: the settings file `named`, the language of
/// `args`, this program's own; an import (`--import-registry`) is not made again.
fn arguments_again(named: Option<&Path>, args: &[String]) -> Vec<std::ffi::OsString> {
    let mut again = Vec::new();
    if let Some(file) = named {
        // (the program may have been started in another folder)
        again.push("--config".into());
        again.push(std::path::absolute(file).unwrap_or_else(|_| file.into()).into());
    }
    if let Some(i) = args.iter().position(|a| a == "--lang") {
        again.extend(args[i..].iter().take(2).map(Into::into));
    }
    again
}

/// Starts the program again ([`arguments_again`]); it goes on by itself.
fn start_again(named: Option<&Path>, args: &[String]) {
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            crate::log::error(format_args!("the program does not start again: {e}"));
            return;
        }
    };
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
    let mut program = match (bundle, update::install()) {
        (Some(app), _) if cfg!(target_os = "macos") => {
            let mut open = std::process::Command::new("/usr/bin/open");
            open.arg("-n").arg(app).arg("--args");
            open
        }
        (_, Some(update::Install::AppImage(file))) => std::process::Command::new(file),
        _ => std::process::Command::new(&exe),
    };
    program.args(arguments_again(named, args));
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut program, 0);
    if let Err(e) = program.spawn() {
        crate::log::error(format_args!("the program does not start again: {e}"));
    }
}

/// The program while its event loop runs: the splash screen, the start with the core and the
/// `App`, then the running `App`; unhandled errors are reported in the error dialog.
struct Program<'a> {
    forms: &'a Forms,
    /// The start not begun (`AppEvent::Preparing`): the settings, their file (the data of the
    /// program is in its folder) and where they are saved (none: they are not).
    start: Option<(config::Config, Option<PathBuf>, Option<PathBuf>)>,
    splash_enabled: bool,
    splash: app::Splash,
    errors: crash::Reporter,
    /// A settings file that could not be read, or in parts only: told in a message box once
    /// the main window runs.
    settings_report: Option<String>,
    /// The core on another computer not reached where its question could not be shown: told
    /// once the main window runs.
    core_report: std::cell::Cell<Option<String>>,
    /// Another window on the core of the first start (`general.more_windows`).
    second: bool,
    /// The lock of the settings file; the main window is written into it once it is there.
    window_lock: std::rc::Rc<Option<instance::Lock>>,
    window_tries: u32,
    /// The help offered for a failed start, open ([`Program::fail`]).
    failed: Option<Failed>,
    /// This program updated at the start to the version of the newer core of this computer
    /// ([`Program::update_at_start`]).
    updating: Option<StartUpdate>,
    /// The system could not ask for the rights to install the Linux packages: not offered
    /// again.
    no_way: bool,
    /// The question what to do without the core on another computer ([`Program::ask_unreached`]).
    unreached: Option<Unreached>,
    /// A second start asks for the window (`instance::listen`, other systems than Windows).
    asked: std::sync::Arc<std::sync::atomic::AtomicBool>,
    wake: paxcore::Waker,
    /// The program once started; `run_program` takes it back when the loop has ended.
    app: std::rc::Rc<std::cell::RefCell<Option<app::App>>>,
    /// The settings whose second starts this program answers (`instance::listen`): forgotten
    /// at the end of the session, which `run_program` does not reach (`quit`).
    #[cfg(target_os = "macos")]
    listening: Option<PathBuf>,
}

/// The question of [`Program::ask_unreached`], open.
struct Unreached {
    /// Its message box.
    form: Option<widgets::window::FormId>,
    /// Why the core on another computer is not worked with.
    why: Unreach,
    /// Its name in the core switcher.
    name: String,
    /// The core switcher's choice (its update request).
    choice: Option<crate::link::CoreChoice>,
    /// The answer to the update request sent to it, until it comes.
    update: Option<std::sync::mpsc::Receiver<UpdateAnswer>>,
    /// The core on another computer, once [`try_again`] has reached it.
    found: std::sync::Arc<std::sync::Mutex<Option<crate::link::RemoteLink>>>,
    /// Set when the question is answered: [`try_again`] ends.
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// The answer of the core on another computer asked to update itself.
type UpdateAnswer = Result<(proto::upgrade::Answer, String), paxon_link::link::UpdateRequestError>;

/// Why the core on another computer chosen in the core switcher is not worked with at the
/// start.
#[derive(Clone, Debug, PartialEq)]
enum Unreach {
    /// Not reached (why).
    Gone(String),
    /// It does not know this computer's key: no tries then.
    Refused,
    /// An older version (its version, or its protocol's), which can be updated there.
    Older(String),
    /// A newer version: this program can be updated (to `program`; empty: not told).
    Newer { program: String, protocol: u16 },
}

impl Unreach {
    fn of(e: &crate::link::ConnectError) -> Unreach {
        use crate::link::ConnectError;
        match e {
            ConnectError::UnknownKey { .. } => Unreach::Refused,
            ConnectError::Version { newer: false, program, protocol, .. } => {
                Unreach::Older(theirs(program, *protocol))
            }
            ConnectError::Version { newer: true, program, protocol, .. } => {
                Unreach::Newer { program: program.clone(), protocol: *protocol }
            }
            e => Unreach::Gone(e.to_string()),
        }
    }
}

/// A core's version as told: its program's, else its protocol's.
fn theirs(program: &str, protocol: u16) -> String {
    if program.is_empty() {
        i18n::tr!(i18n::main::CORE_PROTOCOL, protocol)
    } else {
        program.to_string()
    }
}

/// The question when the core on another computer, named `name`, is not worked with at the
/// start (`why`), and its buttons, the last (Exit) the one Esc chooses; `can_install`: this
/// program can update itself; `asked`: the other one was asked to update itself already.
fn unreached_question(
    why: &Unreach,
    name: &str,
    can_install: bool,
    asked: bool,
) -> (String, Vec<(String, DialogResult)>) {
    use i18n::main as t;
    let mine = crate::version::RELEASE;
    let here = (t::CORE_UNREACHED_HERE.text().to_string(), DialogResult::Ignore);
    let quit = (t::CORE_UNREACHED_QUIT.text().to_string(), DialogResult::Abort);
    match why {
        Unreach::Gone(e) => (i18n::tr!(t::CORE_UNREACHED_ASK, name, e), vec![here, quit]),
        Unreach::Refused => (i18n::tr!(t::CORE_REFUSED_ASK, name), vec![here, quit]),
        Unreach::Older(version) if !asked => {
            let text = i18n::tr!(t::CORE_OLDER_START, name, version, mine);
            let update = (i18n::tr!(t::CORE_UNREACHED_UPDATE, name), DialogResult::Yes);
            (text, vec![update, here, quit])
        }
        Unreach::Older(_) => (i18n::tr!(t::CORE_UNREACHED_MEANWHILE, name), vec![here, quit]),
        Unreach::Newer { program, protocol } => {
            let text = i18n::tr!(t::CORE_NEWER_START, name, &theirs(program, *protocol), mine);
            if can_install {
                let text = format!("{text}\r\r{}", t::CORE_NEWER_INSTALL.text());
                let update = (t::CORE_HELP_UPDATE.text().to_string(), DialogResult::Retry);
                (text, vec![update, here, quit])
            } else {
                (format!("{text}\r\r{}", t::CORE_NEWER_PAGE.text()), vec![here, quit])
            }
        }
    }
}

/// The pause between two tries of [`try_again`].
const TRY_AGAIN: std::time::Duration = std::time::Duration::from_secs(5);

/// Tries the core `choice` names every [`TRY_AGAIN`] until it is reached (put into `found`,
/// with a `wake`) or `stop` is set.
fn try_again(
    choice: crate::link::CoreChoice,
    found: std::sync::Arc<std::sync::Mutex<Option<crate::link::RemoteLink>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    wake: &paxcore::Waker,
) {
    use std::sync::atomic::Ordering;
    let wake = wake.clone();
    let tries = move || {
        let step = std::time::Duration::from_millis(250);
        loop {
            let paused = portable::time::Instant::now();
            while paused.elapsed() < TRY_AGAIN {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                std::thread::sleep(step);
            }
            if let Ok(link) = choice.connect(wake.clone()) {
                if !stop.load(Ordering::SeqCst)
                    && let Ok(mut f) = found.lock()
                {
                    *f = Some(link);
                    wake();
                }
                return;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("core again".into()).spawn(tries) {
        crate::log::error(format_args!("core again: {e}"));
    }
}

impl Program<'_> {
    fn event(&mut self, cx: &mut Context, event: AppEvent) -> Flow {
        if let Some(flow) = self.errors.event(cx, &event) {
            return flow;
        }
        // the other computer not reached at the start: its question is open
        if self.unreached.is_some() {
            return self.unreached_event(cx, event);
        }
        // a failed start: its help is open, or the update it offered runs
        if self.failed.is_some() || self.updating.is_some() {
            return self.failed_event(cx, event);
        }
        let shared = self.app.clone();
        let mut slot = shared.borrow_mut();
        let woken = matches!(event, AppEvent::Wake);
        // macOS: the session ends and waits (`quit`): the program finishes here, since the
        // process ends before the event loop returns
        #[cfg(target_os = "macos")]
        if woken
            && crate::quit::session_waits()
            && slot.is_some()
            && session::take_asked()
            && let Some(app) = slot.take()
        {
            self.end_session(cx, app);
            return Flow::Close(DialogResult::Cancel);
        }
        let flow = match (slot.as_mut(), event) {
            // the splash screen first, then the start with its steps shown on it, then the
            // main window
            (None, AppEvent::Starting) => {
                // light or dark before the first window
                if let Some((config, ..)) = &self.start {
                    cx.set_appearance(app::appearance(config.display.appearance));
                }
                self.splash = app::Splash::open(self.splash_enabled, self.forms, cx);
                Flow::Continue
            }
            (None, AppEvent::Preparing) => {
                if let Some(a) = self.prepare(cx) {
                    *slot = Some(a);
                }
                Flow::Continue
            }
            (None, _) => Flow::Continue,
            // the session ends: the program ends as if its window were closed
            (Some(_), AppEvent::Wake) if session::take_asked() => Flow::Close(DialogResult::Cancel),
            (Some(app), event) => self.running(app, cx, event, woken),
        };
        if woken {
            self.errors.report_pending(self.forms, cx);
        }
        flow
    }

    /// macOS: the end of the session (`quit`). The window finishes as after its event loop
    /// (`run_program`): its place, the core left, its files written; then the session may end.
    #[cfg(target_os = "macos")]
    fn end_session(&self, cx: &mut Context, app: app::App) {
        let main = cx.form();
        cx.store_placement(main);
        app.finish(Some(&*cx.root()));
        devices::trace::step("Ende: Programm endet mit der Sitzung");
        if let Some(s) = &self.listening {
            instance::stop_listening(s);
        }
        crate::quit::let_session_end();
    }

    /// The core on another computer chosen in the core switcher, then the rest of the start
    /// ([`Program::begin`]); `None` if it has been made already, or while the question what to
    /// do without the other computer is open ([`Program::ask_unreached`]).
    fn prepare(&mut self, cx: &mut Context) -> Option<app::App> {
        let settings = self.start.as_ref()?.1.clone();
        let begun = portable::time::Instant::now();
        let reached = settings.as_deref().map(|s| reach_remote(s, &self.wake));
        let remote = match reached {
            None => None,
            Some(Ok(link)) => link,
            Some(Err((e, name))) => return self.ask_unreached(cx, settings.as_deref(), e, &name),
        };
        self.begin(cx, remote, begun)
    }

    /// The core on another computer chosen in the core switcher, named `name` there, is not
    /// reached at the start, or speaks another protocol version: the program asks whether to
    /// work on this computer or to end, rather than to take the local core (other devices,
    /// another station) without asking, in every window; an older one is offered an update
    /// there, a newer one an update of this program. While the question is open a thread
    /// tries the other computer again; reached, the start goes on with it
    /// ([`Program::unreached_event`]).
    fn ask_unreached(
        &mut self,
        cx: &mut Context,
        settings: Option<&Path>,
        e: crate::link::ConnectError,
        name: &str,
    ) -> Option<app::App> {
        crate::log::error(format_args!("paxon-core: {e}"));
        let why = Unreach::of(&e);
        let choice = settings.map(crate::link::CoreChoice::load);
        let found = std::sync::Arc::new(std::sync::Mutex::new(None));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        // a key the other computer refuses stays refused: no tries then
        if why != Unreach::Refused
            && let Some(c) = &choice
        {
            try_again(c.clone(), found.clone(), stop.clone(), &self.wake);
        }
        self.splash.ready(cx, false, self.wake.clone());
        let u = Unreached { form: None, why, name: name.into(), choice, update: None, found, stop };
        self.show_unreached(cx, u, None, Some(&e))
    }

    /// Shows the question of `u`, with `text` (None: the one for why it is asked); `e`, the
    /// error of the start, told later where the message box cannot be shown.
    fn show_unreached(
        &mut self,
        cx: &mut Context,
        mut u: Unreached,
        text: Option<String>,
        e: Option<&crate::link::ConnectError>,
    ) -> Option<app::App> {
        use crate::dialogs::{Choice, choice_box};
        let asked = text.is_some();
        let (question, buttons) = unreached_question(&u.why, &u.name, can_install(), asked);
        let text = text.map_or(question, |t| {
            format!("{t}\r\r{}", i18n::tr!(i18n::main::CORE_UNREACHED_MEANWHILE, &u.name))
        });
        let Ok(form) = self.forms.load(crate::forms::message_box::id::FORM, cx.fonts()) else {
            u.stop.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(e) = e {
                self.core_report.set(Some(not_reached(e, &u.name)));
            }
            return self.begin(cx, None, portable::time::Instant::now());
        };
        let choices: Vec<Choice> =
            buttons.iter().map(|(caption, result)| Choice { caption, result: *result }).collect();
        let message = choice_box(form, instance::WINDOW_CAPTION, &text, &choices, cx.fonts());
        u.form = Some(cx.show_modal(message));
        self.unreached = Some(u);
        None
    }

    /// An event while the question of [`Program::ask_unreached`] is open: its answer, the
    /// other computer reached meanwhile (the question closes and the start goes on with it),
    /// or the answer of the other computer asked to update itself (the question again, with it).
    fn unreached_event(&mut self, cx: &mut Context, event: AppEvent) -> Flow {
        use std::sync::atomic::Ordering;
        let Some(u) = &self.unreached else { return Flow::Continue };
        let found = || u.found.lock().is_ok_and(|f| f.is_some());
        let answer = match event {
            AppEvent::Closed { form, result, .. } if Some(form) == u.form => result,
            // the session ends: nothing has started yet
            AppEvent::Wake if session::take_asked() => std::process::exit(0),
            AppEvent::Wake if found() => {
                if let Some(f) = u.form {
                    cx.close(f, DialogResult::Ok);
                }
                return Flow::Continue;
            }
            AppEvent::Wake => {
                let answered = u.update.as_ref().and_then(|rx| rx.try_recv().ok());
                if let Some(answer) = answered
                    && let Some(mut u) = self.unreached.take()
                {
                    u.update = None;
                    // the box closed from here is not an answer (another one is shown)
                    if let Some(f) = u.form.take() {
                        cx.close(f, DialogResult::None);
                    }
                    let version = update::current_version();
                    let text = app::core_update::answer_text(&u.name, &version, &answer);
                    let a = self.show_unreached(cx, u, Some(text), None);
                    self.keep(a);
                }
                return Flow::Continue;
            }
            _ => return Flow::Continue,
        };
        let Some(mut u) = self.unreached.take() else { return Flow::Continue };
        let link = u.found.lock().ok().and_then(|mut f| f.take());
        let now = portable::time::Instant::now();
        let a = match (link, answer) {
            (Some(link), _) => {
                u.stop.store(true, Ordering::SeqCst);
                self.begin(cx, Some(link), now)
            }
            (None, DialogResult::Ignore) => {
                u.stop.store(true, Ordering::SeqCst);
                self.begin(cx, None, now)
            }
            // the older one asked to update itself; the tries go on
            (None, DialogResult::Yes) => {
                let (tx, rx) = std::sync::mpsc::channel();
                let (choice, wake) = (u.choice.clone(), self.wake.clone());
                let version = update::current_version();
                let asked = i18n::tr!(i18n::update::CORE_UPDATE_ASKING, &u.name, &version);
                let request = move || {
                    let answer = match choice {
                        Some(c) => c.request_update(&version),
                        None => Err(paxon_link::link::UpdateRequestError::Failed(
                            "no core on another computer".into(),
                        )),
                    };
                    let _ = tx.send(answer);
                    wake();
                };
                if let Err(e) =
                    std::thread::Builder::new().name("core update".into()).spawn(request)
                {
                    crate::log::error(format_args!("core update: {e}"));
                }
                u.update = Some(rx);
                u.form = None;
                self.show_unreached(cx, u, Some(asked), None)
            }
            // this program updated to the newer one's version
            (None, DialogResult::Retry) => {
                u.stop.store(true, Ordering::SeqCst);
                if let Unreach::Newer { program, protocol } = u.why {
                    self.update_at_start(cx, NoCore::Newer { program, protocol, on: Some(u.name) });
                }
                None
            }
            // Exit, or the box closed
            (None, _) => std::process::exit(0),
        };
        self.keep(a);
        Flow::Continue
    }

    /// The program once started.
    fn keep(&self, a: Option<app::App>) {
        if let Some(a) = a {
            *self.app.borrow_mut() = Some(a);
        }
    }

    /// The core (paxon-core, a process of its own): `remote`, the one on another computer
    /// reached, else the local one; then the rest of the start. `None` if it has been made
    /// already. Ends the program if there is no core to run on.
    fn begin(
        &mut self,
        cx: &mut Context,
        remote: Option<crate::link::RemoteLink>,
        begun: portable::time::Instant,
    ) -> Option<app::App> {
        let (mut config, file, path) = self.start.take()?;
        let (core, core_settings) =
            match separate_core(file.as_deref(), path.as_deref(), &config, &self.wake, remote) {
                Ok(found) => found,
                // another window without the core of the first: it has nothing to show
                Err(why) if self.second => {
                    crate::log::error(format_args!("another window: {why}"));
                    std::process::exit(2);
                }
                Err(why) => {
                    crate::log::error(format_args!("paxon-core: {why}"));
                    // kept for another try
                    self.start = Some((config, file, path));
                    return self.fail(cx, why);
                }
            };
        // the local core ended for the update that started this window: again as before, unless
        // the window is on it now
        if let Some(settings) = file.as_deref().filter(|_| !self.second)
            && paxon_link::aside::take_note(settings)
            && core.link_state().is_some_and(|l| !l.local)
            && let Some(program) = crate::link::core_program()
        {
            let settings = settings.to_path_buf();
            std::thread::spawn(move || {
                if let Err(e) = paxon_link::aside::come_back(&program, &settings) {
                    crate::log::error(format_args!("the core of this computer: {e}"));
                }
            });
        }
        // the core checks its station database itself (host::needs_check)
        config.run.state.force_database_check = false;
        if let Some(text) = core_settings {
            match config.with_core_settings(&text) {
                Ok(l) => {
                    for w in &l.warnings {
                        crate::log::error(format_args!("core settings: {w}"));
                    }
                    config = l.value;
                }
                Err(e) => crate::log::error(format_args!("core settings: {e}")),
            }
        }
        let reached = begun.elapsed();
        let wake = self.wake.clone();
        let splash = &mut self.splash;
        let mut a =
            app::App::start_with(config, path, wake.clone(), app::Deps::system(core), &mut |t| {
                splash.status(cx, t)
            });
        if let Some(text) = self.settings_report.take() {
            a.report_at_start(text);
        }
        if let Some(text) = self.core_report.take() {
            a.report_at_start(text);
        }
        let made = begun.elapsed();
        a.started(cx, std::mem::take(&mut self.splash), wake);
        crate::log::info(format_args!(
            "start: {} ms with the core, {} ms the window's start, {} ms in all",
            reached.as_millis(),
            (made - reached).as_millis(),
            begun.elapsed().as_millis()
        ));
        if let Some(s) = widgets::window::last_display_scale() {
            crate::log::info(format_args!("display scale: {s}"));
        }
        Some(a)
    }

    /// The start failed (`why`, there is no core): told in the program's own message box over
    /// the main window, which has nothing to show, with the help for its kind ([`help`]): try
    /// again, open the log, the download page or the handbook, update this program; or end (exit code 1).
    /// Not in the system's message box: on Linux that needs zenity, without which the program
    /// ended with nothing shown.
    fn fail(&mut self, cx: &mut Context, why: NoCore) -> Option<app::App> {
        self.fail_with(cx, why, None)
    }

    /// [`Program::fail`], with `before` (what went wrong with the help) above the text.
    fn fail_with(
        &mut self,
        cx: &mut Context,
        why: NoCore,
        before: Option<String>,
    ) -> Option<app::App> {
        use crate::dialogs::{Choice, choice_box};
        self.splash.ready(cx, false, self.wake.clone());
        let (text, buttons) = help(&why, can_install() && !self.no_way);
        let text = before.map_or(text.clone(), |b| format!("{b}\r\r{text}"));
        let choices: Vec<Choice> =
            buttons.iter().map(|b| Choice { caption: b.caption(), result: b.result() }).collect();
        let Ok(form) = self.forms.load(crate::forms::message_box::id::FORM, cx.fonts()) else {
            instance::tell_error(&text);
            std::process::exit(1);
        };
        let message = choice_box(form, instance::WINDOW_CAPTION, &text, &choices, cx.fonts());
        self.failed = Some(Failed { form: cx.show_modal(message), why });
        None
    }

    /// An event while the help of a failed start is open, or the update it offered runs.
    fn failed_event(&mut self, cx: &mut Context, event: AppEvent) -> Flow {
        if matches!(event, AppEvent::Wake) && session::take_asked() {
            std::process::exit(1);
        }
        if self.updating.is_some() {
            self.update_event(cx, event);
            return Flow::Continue;
        }
        let answer = match (&self.failed, event) {
            (Some(f), AppEvent::Closed { form, result, .. }) if form == f.form => result,
            _ => return Flow::Continue,
        };
        let Some(Failed { why, .. }) = self.failed.take() else { return Flow::Continue };
        match HelpButton::of(answer) {
            HelpButton::Retry => {
                if let Some(a) = self.prepare(cx) {
                    *self.app.borrow_mut() = Some(a);
                }
            }
            HelpButton::Log => {
                let settings = self.start.as_ref().and_then(|s| s.1.clone());
                let log = settings
                    .as_deref()
                    .and_then(Path::parent)
                    .map(|d| d.join(crate::log::CORE_FILE));
                if let Some(log) = log
                    && let Err(e) = crate::os::open_file(&log)
                {
                    crate::log::error(format_args!("{}: {e}", log.display()));
                }
                self.fail(cx, why);
            }
            HelpButton::Page => {
                let url = update::release_url(why.version());
                if let Err(e) = crate::os::open_url(&url) {
                    crate::log::error(format_args!("{url}: {e}"));
                }
                std::process::exit(1);
            }
            HelpButton::Update => self.update_at_start(cx, why),
            HelpButton::Handbook => {
                let url = crate::handbook::address(why.handbook());
                if let Err(e) = crate::os::open_url(&url) {
                    crate::log::error(format_args!("{url}: {e}"));
                }
                self.fail(cx, why);
            }
            HelpButton::Here => {
                let a = self.begin(cx, None, portable::time::Instant::now());
                self.keep(a);
            }
            HelpButton::Quit => std::process::exit(1),
        }
        Flow::Continue
    }

    /// The core of this computer is newer (`why`): this program downloads its version (the
    /// newest if it is not known) under a progress window and installs it; the installer
    /// starts the new version once this program has ended. The Linux packages are downloaded
    /// and installed by their core program, once the system has asked for the password.
    fn update_at_start(&mut self, cx: &mut Context, why: NoCore) {
        use crate::forms::station_progress::id as progress;
        let install = update::install();
        let packages = if install.is_none() { crate::packages::here() } else { None };
        if install.is_none() && packages.is_none() {
            self.fail(cx, why);
            return;
        }
        let version = why.version().to_string();
        let shown = if version.is_empty() { "…" } else { version.as_str() };
        let form = self.forms.live_form(progress::FORM, None, cx.fonts()).ok().map(|mut d| {
            let text = i18n::tr!(i18n::update::DOWNLOADING, shown, "0 %");
            crate::controls::set_caption(&mut d, progress::MESSAGE, &text);
            cx.show_modal(d)
        });
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        let download = move || {
            let version = if version.is_empty() {
                let newest = update::fetch_latest().and_then(|tag| {
                    update::newer(&tag, update::current_version().as_str())
                        .ok_or_else(|| format!("the newest release is {tag}"))
                });
                match newest {
                    Ok(v) => v,
                    Err(e) => {
                        let _ = tx.send(Downloading::Done(String::new(), Err(e)));
                        wake();
                        return;
                    }
                }
            } else {
                version
            };
            if let Some(p) = packages {
                let _ = tx.send(Downloading::Installing(version.clone()));
                wake();
                let result = p.install(&version).map(|()| p);
                let _ = tx.send(Downloading::Installed(version, result));
                wake();
                return;
            }
            let Some(install) = install else { return };
            let mut shown = 0;
            let result = update::download(install, &version, |done, total| {
                let Some(total) = total.filter(|&t| t > 0) else { return };
                let percent = (done.min(total) * 100 / total) as u32;
                if percent != shown {
                    shown = percent;
                    let _ = tx.send(Downloading::Progress(version.clone(), percent));
                    wake();
                }
            });
            let _ = tx.send(Downloading::Done(version, result));
            wake();
        };
        if let Err(e) = std::thread::Builder::new().name("update download".into()).spawn(download) {
            if let Some(f) = form {
                cx.close(f, DialogResult::Cancel);
            }
            self.fail_with(cx, why, Some(e.to_string()));
            return;
        }
        self.updating = Some(StartUpdate { form, rx, why });
    }

    /// An event while the update of [`Program::update_at_start`] runs.
    fn update_event(&mut self, cx: &mut Context, event: AppEvent) {
        use crate::packages::Failure;
        let Some(u) = &self.updating else { return };
        let form = u.form;
        let progress = |cx: &mut Context, text: String| {
            use crate::forms::station_progress::id;
            if let Some(root) = form.and_then(|f| cx.get(f)) {
                crate::controls::set_caption(root, id::MESSAGE, &text);
            }
        };
        match event {
            // closed by the user: the help again (the download goes on unheard)
            AppEvent::Closed { form, .. } if Some(form) == u.form => {
                if let Some(u) = self.updating.take() {
                    self.fail(cx, u.why);
                }
            }
            AppEvent::Wake => {
                while let Some(msg) = self.updating.as_ref().and_then(|u| u.rx.try_recv().ok()) {
                    match msg {
                        Downloading::Progress(version, percent) => progress(
                            cx,
                            i18n::tr!(
                                i18n::update::DOWNLOADING,
                                version.as_str(),
                                format!("{percent} %")
                            ),
                        ),
                        Downloading::Installing(version) => {
                            progress(cx, i18n::tr!(i18n::update::INSTALLING, version.as_str()))
                        }
                        Downloading::Installed(version, result) => {
                            let Some(u) = self.updating.take() else { return };
                            if let Some(f) = u.form {
                                cx.close(f, DialogResult::Cancel);
                            }
                            let restarted = result
                                .map_err(|failure| {
                                    self.no_way = matches!(failure, Failure::NoWay(_));
                                    app::updates::not_installed(&version, &failure)
                                })
                                .and_then(|p| {
                                    let args: Vec<String> = std::env::args().skip(1).collect();
                                    update::relaunch(&p.window, &args::again(&args))
                                        .map_err(|e| i18n::tr!(i18n::update::INSTALL_FAILED, e))
                                });
                            match restarted {
                                // the shell waits for this program to end
                                Ok(()) => {
                                    if let Some(p) = self.start.as_ref().and_then(|s| s.1.as_ref())
                                    {
                                        crate::packages::renew_core(p);
                                    }
                                    std::process::exit(0)
                                }
                                Err(e) => {
                                    crate::log::error(format_args!("update: {e}"));
                                    self.fail_with(cx, u.why, Some(e));
                                }
                            }
                            return;
                        }
                        Downloading::Done(version, result) => {
                            let Some(u) = self.updating.take() else { return };
                            if let Some(f) = u.form {
                                cx.close(f, DialogResult::Cancel);
                            }
                            let installed = result
                                .map_err(|e| {
                                    i18n::tr!(i18n::update::DOWNLOAD_FAILED, version.as_str(), e)
                                })
                                .and_then(|d| {
                                    let install = update::install().ok_or_else(String::new)?;
                                    update::apply(install, &d)
                                        .map_err(|e| i18n::tr!(i18n::update::INSTALL_FAILED, e))
                                });
                            match installed {
                                // the installer waits for this program to end
                                Ok(()) => std::process::exit(0),
                                Err(e) => {
                                    crate::log::error(format_args!("update: {e}"));
                                    self.fail_with(cx, u.why, Some(e));
                                }
                            }
                            return;
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// An event of the running program; what it changed is written at once.
    fn running(
        &mut self,
        app: &mut app::App,
        cx: &mut Context,
        event: AppEvent,
        woken: bool,
    ) -> Flow {
        // the main window for a second start (Windows): once it is found, and not searched
        // for ever if it is not
        if let Some(lock) = self.window_lock.as_ref().as_ref()
            && self.window_tries < 100
        {
            self.window_tries = if lock.record_window() { u32::MAX } else { self.window_tries + 1 };
        }
        if woken && self.asked.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let main = cx.form();
            cx.restore(main);
        }
        let forms = self.forms;
        let handled = crash::guard(|| {
            let flow = app.on_event(forms, cx, event);
            // what the event changed is written at once (a crash loses nothing)
            app.persist();
            app.save_input_lines(cx);
            flow
        });
        match handled {
            Ok(flow) => flow,
            Err(text) => {
                self.errors.report(self.forms, cx, &text);
                Flow::Continue
            }
        }
    }
}

/// The program on its command line.
pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    instance::attach_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // nothing runs on a command line that is not understood
    let Args { mode, lang } = match args::parse(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("paxon: {e}\n{}", args::USAGE);
            std::process::exit(2);
        }
    };
    match mode {
        Mode::Version => {
            version::print_version();
        }
        Mode::Run { config, import } => {
            // the texts in the language of --lang (the program's own setting comes in
            // run_program)
            i18n::set_language(lang.unwrap_or_default());
            // text smoothed as the system smooths it (ClearType on Windows)
            widgets::smoothing::set(widgets::smoothing::Smoothing::system());
            let fonts = resources::fonts();
            // the forms' buttons show their glyphs
            resources::register_glyphs(&fonts);
            run_program(lang, &fonts, config, import)?;
        }
    }
    Ok(())
}

/// Another window may start beside the one running: its settings allow it and there is a core
/// to share.
fn more_windows(settings: Option<&Path>) -> bool {
    let allowed =
        |s: &Path| config::Config::load_tolerant(s).is_ok_and(|l| l.value.general.more_windows);
    settings.is_some_and(allowed) && crate::link::core_program().is_some()
}

/// What the user is told when the core on another computer, named `name` in the core
/// switcher, is not reached: with another protocol version, which side is to be updated.
fn not_reached(e: &crate::link::ConnectError, name: &str) -> String {
    use i18n::main as t;
    match e {
        crate::link::ConnectError::Version { newer, protocol, program, .. } => {
            let theirs = if program.is_empty() {
                i18n::tr!(t::CORE_PROTOCOL, protocol)
            } else {
                program.clone()
            };
            let mine = crate::version::RELEASE;
            if *newer {
                i18n::tr!(t::CORE_NEWER, name, &theirs, mine)
            } else {
                i18n::tr!(t::CORE_OLDER, name, &theirs, mine)
            }
        }
        e => i18n::tr!(t::CORE_NOT_REACHED, name, &e.to_string()),
    }
}

/// Why the window has no core, each kind with its help ([`help`]).
#[derive(Debug)]
enum NoCore {
    /// `paxon-core` is not next to this program: the installation is incomplete.
    Missing(PathBuf),
    /// The core of this computer, or of the other computer `on` chosen in the core switcher,
    /// is newer than this window and speaks another protocol (CC-15): this program is to be
    /// updated, to the core's version `program` (empty: not told, the newest), or to
    /// `protocol`'s.
    Newer { program: String, protocol: u16, on: Option<String> },
    /// It could not be started or reached.
    Failed(crate::link::ConnectError),
}

impl NoCore {
    /// The version this program is to be updated to (empty: the newest).
    fn version(&self) -> &str {
        match self {
            NoCore::Newer { program, .. } => program,
            // the page of this version: the package to install again
            NoCore::Missing(_) => crate::version::RELEASE,
            NoCore::Failed(_) => "",
        }
    }

    /// The page of the handbook about it.
    fn handbook(&self) -> &'static str {
        use crate::link::ConnectError;
        match self {
            NoCore::Newer { .. } => crate::handbook::START_VERSION,
            NoCore::Failed(ConnectError::ServiceHidden { .. }) => crate::handbook::START_SERVICE,
            NoCore::Missing(_) | NoCore::Failed(_) => crate::handbook::START,
        }
    }
}

impl std::fmt::Display for NoCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoCore::Missing(p) => write!(f, "{} is missing", p.display()),
            NoCore::Newer { program, protocol, on: None } => {
                write!(f, "a newer core of this computer, {program} (protocol {protocol})")
            }
            NoCore::Newer { program, protocol, on: Some(name) } => {
                write!(f, "a newer core on {name}, {program} (protocol {protocol})")
            }
            NoCore::Failed(e) => write!(f, "{e}"),
        }
    }
}

/// The help of a failed start, open.
struct Failed {
    form: widgets::window::FormId,
    why: NoCore,
}

/// The update of [`Program::update_at_start`], running.
struct StartUpdate {
    /// Its progress window.
    form: Option<widgets::window::FormId>,
    /// What the download reports.
    rx: std::sync::mpsc::Receiver<Downloading>,
    /// Why it runs: shown again if it fails.
    why: NoCore,
}

/// What the download of [`Program::update_at_start`] reports.
enum Downloading {
    /// The version and how far, in percent.
    Progress(String, u32),
    /// The version and the package, or why there is none.
    Done(String, Result<update::Download, String>),
    /// The Linux packages of the version are being installed.
    Installing(String),
    /// The version and the way its Linux packages were installed, or why they were not.
    Installed(String, Result<crate::packages::Packages, crate::packages::Failure>),
}

/// Whether this program can install a new version itself.
fn can_install() -> bool {
    update::install().is_some() || crate::packages::here().is_some()
}

/// A button of the help of a failed start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HelpButton {
    Retry,
    /// Opens the core's log `paxon-core.log`.
    Log,
    /// Opens the release page (to install Paxon again, or the newer version).
    Page,
    /// Downloads and installs the newer core's version.
    Update,
    /// Works on this computer (the newer core was another computer's).
    Here,
    /// Opens the page of the handbook about it.
    Handbook,
    Quit,
}

impl HelpButton {
    const ALL: [HelpButton; 7] = [
        HelpButton::Retry,
        HelpButton::Log,
        HelpButton::Page,
        HelpButton::Update,
        HelpButton::Here,
        HelpButton::Handbook,
        HelpButton::Quit,
    ];

    fn caption(self) -> &'static str {
        use i18n::main as t;
        match self {
            HelpButton::Retry => t::CORE_HELP_RETRY.text(),
            HelpButton::Log => t::CORE_HELP_LOG.text(),
            HelpButton::Page => t::CORE_HELP_PAGE.text(),
            HelpButton::Update => t::CORE_HELP_UPDATE.text(),
            HelpButton::Here => t::CORE_UNREACHED_HERE.text(),
            HelpButton::Handbook => t::CORE_HELP_HANDBOOK.text(),
            HelpButton::Quit => t::CORE_UNREACHED_QUIT.text(),
        }
    }

    /// Its result in the message box.
    fn result(self) -> DialogResult {
        match self {
            HelpButton::Retry => DialogResult::Retry,
            HelpButton::Log => DialogResult::Ignore,
            HelpButton::Page => DialogResult::Ok,
            HelpButton::Update => DialogResult::Yes,
            HelpButton::Here => DialogResult::No,
            HelpButton::Handbook => DialogResult::All,
            HelpButton::Quit => DialogResult::Abort,
        }
    }

    /// The button of the box's `result`; the box closed otherwise: Quit.
    fn of(result: DialogResult) -> HelpButton {
        HelpButton::ALL.into_iter().find(|b| b.result() == result).unwrap_or(HelpButton::Quit)
    }
}

/// What the user is told when the start failed (`why`), and the buttons of its help, the
/// first the default, the last (Quit) the one Esc chooses; `can_install`: this program can
/// update itself ([`can_install`]).
fn help(why: &NoCore, can_install: bool) -> (String, Vec<HelpButton>) {
    use crate::link::ConnectError;
    use HelpButton::{Handbook, Here, Log, Page, Quit, Retry, Update};
    use i18n::main as t;
    let shown = |p: &Path| p.display().to_string();
    match why {
        NoCore::Missing(p) => (i18n::tr!(t::CORE_MISSING, &shown(p)), vec![Page, Handbook, Quit]),
        // the newer core on another computer: or work on this one
        NoCore::Newer { program, protocol, on: Some(name) } => {
            let theirs = theirs(program, *protocol);
            let text = i18n::tr!(t::CORE_NEWER_START, name, &theirs, crate::version::RELEASE);
            if can_install {
                (
                    format!("{text}\r\r{}", t::CORE_NEWER_INSTALL.text()),
                    vec![Update, Here, Handbook, Quit],
                )
            } else {
                (format!("{text}\r\r{}", t::CORE_NEWER_PAGE.text()), vec![Here, Handbook, Quit])
            }
        }
        NoCore::Newer { program, protocol, on: None } => {
            let theirs = theirs(program, *protocol);
            let text = i18n::tr!(t::CORE_LOCAL_NEWER, &theirs, crate::version::RELEASE);
            if can_install {
                (
                    format!("{text}\r\r{}", t::CORE_NEWER_INSTALL.text()),
                    vec![Update, Handbook, Quit],
                )
            } else {
                (format!("{text}\r\r{}", t::CORE_NEWER_PAGE.text()), vec![Page, Handbook, Quit])
            }
        }
        NoCore::Failed(ConnectError::Start(paxon_link::failed::StartFailure::FolderTaken {
            folder,
            settings,
            pid,
        })) => {
            let text = match (settings, pid) {
                (Some(s), Some(pid)) => {
                    i18n::tr!(t::FOLDER_TAKEN_BY, &shown(folder), &shown(s), *pid)
                }
                _ => i18n::tr!(t::FOLDER_TAKEN, &shown(folder)),
            };
            (text, vec![Retry, Handbook, Quit])
        }
        NoCore::Failed(ConnectError::ServiceHidden { .. }) => {
            let mut text = t::CORE_SERVICE_HIDDEN.text().to_string();
            if let Some((group, join)) = service_group() {
                text = format!("{text} {}", i18n::tr!(t::CORE_SERVICE_GROUP, group, &join));
            }
            (text, vec![Retry, Handbook, Quit])
        }
        NoCore::Failed(e) => {
            (i18n::tr!(t::NO_CORE, &e.to_string()), vec![Retry, Log, Handbook, Quit])
        }
    }
}

/// The group of the system service's core whose members may work with it, and the command
/// that makes this user one (K-11); none on Windows.
fn service_group() -> Option<(&'static str, String)> {
    let user = std::env::var("USER").unwrap_or_else(|_| "NAME".into());
    if cfg!(target_os = "macos") {
        let group = paxon_base::paths::MAC_ACCOUNT;
        Some((group, format!("sudo dseditgroup -o edit -a {user} -t user {group}")))
    } else if cfg!(unix) {
        let group = paxon_base::paths::LINUX_ACCOUNT;
        Some((group, format!("sudo usermod -aG {group} {user}")))
    } else {
        None
    }
}

/// The core on another computer chosen in the core switcher for the settings file `settings`:
/// Ok(None) where none is chosen (the window then takes the local core). Err: it was not
/// reached, or speaks another protocol version, with its name in the core switcher.
fn reach_remote(
    settings: &Path,
    wake: &paxcore::Waker,
) -> Result<Option<crate::link::RemoteLink>, (crate::link::ConnectError, String)> {
    let choice = crate::link::CoreChoice::load(settings);
    if !choice.remote {
        return Ok(None);
    }
    let name = || crate::link::Favorites::load(settings).label_of(&choice);
    choice.connect(wake.clone()).map(Some).map_err(|e| (e, name()))
}

/// The core of the settings file `settings`, a process of its own: `remote`, the core on
/// another computer reached, else the local one (`paxon-core` next to the program), running
/// or started now; with the core's settings as it told them. Settings not written yet (a
/// first start, an import) are written first (to `save`), so that the local core reads the
/// same. Err: why there is no core (no settings file, no `paxon-core`, or it could not be
/// started or reached); the window does not run without one.
fn separate_core(
    settings: Option<&std::path::Path>,
    save: Option<&std::path::Path>,
    config: &config::Config,
    wake: &paxcore::Waker,
    remote: Option<crate::link::RemoteLink>,
) -> Result<(Box<dyn paxcore::CoreLink>, Option<String>), NoCore> {
    let settings = settings.ok_or_else(|| {
        NoCore::Failed(crate::link::ConnectError::Other("no folder for the settings".into()))
    })?;
    let begun = portable::time::Instant::now();
    // the core's settings are the core's: the window takes them from it
    let with_settings = |link: crate::link::RemoteLink| {
        let reached = begun.elapsed();
        let text = link.core_settings();
        if text.is_none() {
            crate::log::error("paxon-core: no settings from the core");
        }
        let (address, program) = paxcore::CoreLink::link_state(&link)
            .map(|s| (s.address, s.program))
            .unwrap_or_default();
        crate::log::info(format_args!(
            "start: core {address} ({program}) reached after {} ms, its settings after {} ms",
            reached.as_millis(),
            begun.elapsed().as_millis()
        ));
        Ok((Box::new(link) as Box<dyn paxcore::CoreLink>, text))
    };
    if let Some(link) = remote {
        return with_settings(link);
    }
    let program = crate::link::core_program().ok_or_else(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        let name = if cfg!(windows) { "paxon-core.exe" } else { "paxon-core" };
        NoCore::Missing(exe.with_file_name(name))
    })?;
    if let Some(p) = save.filter(|p| !p.exists())
        && let Err(e) = config.save(p)
    {
        crate::log::error(format_args!("{}: {e}", p.display()));
    }
    let service = crate::link::service_settings(settings);
    match crate::link::connect_local(&program, settings, service.as_deref(), wake.clone()) {
        Ok(link) => with_settings(link),
        // a newer core of this computer: this program is to be updated, the core stays
        // (CC-15)
        Err(crate::link::ConnectError::Version { newer: true, program, protocol, .. }) => {
            Err(NoCore::Newer { program, protocol, on: None })
        }
        Err(e) => Err(NoCore::Failed(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::ConnectError;

    #[test]
    fn started_again_on_the_same_settings_without_the_import() {
        let args = ["paxon", "--import-registry", "--lang", "EN", "--config", "x.toml"];
        let args = args.map(String::from);
        let again = arguments_again(Some(Path::new("x.toml")), &args);
        assert_eq!(again.len(), 4);
        assert!(again[0] == "--config" && Path::new(&again[1]).is_absolute());
        assert!(again[1].to_string_lossy().ends_with("x.toml"));
        assert_eq!(again[2..], ["--lang", "EN"]);
        assert!(arguments_again(None, &args[..2]).is_empty());
    }

    #[test]
    fn the_message_says_which_side_to_update() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let version = |newer, program: &str| ConnectError::Version {
            at: "pi:9453".into(),
            newer,
            protocol: 9,
            program: program.into(),
        };
        let m = not_reached(&version(true, "4.1.5000"), "pi");
        assert!(m.starts_with("Paxon on pi is newer (4.1.5000)"), "{m}");
        assert!(m.contains("update Paxon here"), "{m}");
        let m = not_reached(&version(false, ""), "pi");
        assert!(m.starts_with("Paxon on pi is older (protocol 9)"), "{m}");
        assert!(m.contains("update Paxon there"), "{m}");
        let m = not_reached(&ConnectError::Other("pi:9453: refused".into()), "pi");
        assert!(m.starts_with("pi cannot be reached (pi:9453: refused)"), "{m}");
    }

    /// The core on another computer chosen in the core switcher and not reached comes back as
    /// an error with its name there (the start then asks); none chosen, the local core.
    #[test]
    fn a_remote_core_not_reached_is_an_error_with_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let wake: paxcore::Waker = std::sync::Arc::new(|| {});
        assert!(matches!(reach_remote(&settings, &wake), Ok(None)));
        // a port nobody listens at, as a favourite with a name of its own
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let choice = crate::link::CoreChoice {
            remote: true,
            address: format!("127.0.0.1:{port}"),
            name: "laptop".into(),
            key: "AAAAA-AAAAA-AAAAA-AAAAA-AAAAA".into(),
            ..Default::default()
        };
        choice.save(&settings).unwrap();
        let Err((_, name)) = reach_remote(&settings, &wake) else { panic!("reached") };
        assert_eq!(name, "127.0.0.1");
        let favorites =
            crate::link::Favorites { cores: vec![crate::link::Favorite::of(&choice, "Shack")] };
        favorites.save(&settings).unwrap();
        let Err((_, name)) = reach_remote(&settings, &wake) else { panic!("reached") };
        assert_eq!(name, "Shack");
    }

    /// Each reason of a failed start has its help: the text and buttons that do something
    /// about it, Quit always last (Esc), and the box's answer read back as its button.
    #[test]
    fn a_failed_start_offers_help_by_its_kind() {
        use HelpButton::{Handbook, Log, Page, Quit, Retry, Update};
        use paxon_link::failed::StartFailure;
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let (text, buttons) = help(&NoCore::Missing("/opt/paxon/paxon-core".into()), true);
        assert!(text.contains("incomplete") && text.contains("paxon-core is missing"), "{text}");
        assert_eq!(buttons, [Page, Handbook, Quit]);
        let newer = NoCore::Newer { program: "4.1.5000".into(), protocol: 12, on: None };
        let (text, buttons) = help(&newer, true);
        assert!(text.contains("newer version (4.1.5000)") && text.contains("Update now"), "{text}");
        assert_eq!(buttons, [Update, Handbook, Quit]);
        let (text, buttons) = help(&newer, false);
        assert!(text.contains("package manager"), "{text}");
        assert_eq!(buttons, [Page, Handbook, Quit]);
        assert_eq!(newer.version(), "4.1.5000");
        assert_eq!(NoCore::Newer { program: String::new(), protocol: 12, on: None }.version(), "");
        let taken = NoCore::Failed(ConnectError::Start(StartFailure::FolderTaken {
            folder: "/data".into(),
            settings: Some("/data/other.toml".into()),
            pid: Some(42),
        }));
        let (text, buttons) = help(&taken, true);
        assert!(text.contains("other.toml (process 42)") && text.contains("try again"), "{text}");
        assert_eq!(buttons, [Retry, Handbook, Quit]);
        let hidden = NoCore::Failed(ConnectError::ServiceHidden { settings: "/var".into() });
        let (text, buttons) = help(&hidden, true);
        assert!(text.contains("as a service"), "{text}");
        assert_eq!(text.contains("usermod"), cfg!(all(unix, not(target_os = "macos"))), "{text}");
        assert_eq!(buttons, [Retry, Handbook, Quit]);
        let other = NoCore::Failed(ConnectError::Other("port 7040: denied".into()));
        let (text, buttons) = help(&other, true);
        assert!(text.contains("(port 7040: denied)") && text.contains("paxon-core.log"), "{text}");
        assert_eq!(buttons, [Retry, Log, Handbook, Quit]);
        for b in HelpButton::ALL {
            assert_eq!(HelpButton::of(b.result()), b);
        }
        assert_eq!(HelpButton::of(DialogResult::Cancel), Quit);
        // the newer core of another computer: or work on this one
        let on = NoCore::Newer { program: "4.1.5000".into(), protocol: 12, on: Some("pi".into()) };
        let (text, buttons) = help(&on, true);
        assert!(text.starts_with("Paxon on pi is newer (4.1.5000)"), "{text}");
        assert_eq!(buttons, [Update, HelpButton::Here, Handbook, Quit]);
        assert_eq!(help(&on, false).1, [HelpButton::Here, Handbook, Quit]);
    }

    /// The core on another computer not worked with at the start is asked about, never left
    /// silently: by why, with an update there (older) or here (newer), and always the choice
    /// to work on this computer or to end (last, Esc).
    #[test]
    fn a_remote_core_not_worked_with_is_asked_about_by_why() {
        use crate::link::ConnectError;
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let version = |newer, program: &str| ConnectError::Version {
            at: "192.0.2.1:7040".into(),
            newer,
            protocol: 9,
            program: program.into(),
        };
        let results = |b: &[(String, DialogResult)]| b.iter().map(|b| b.1).collect::<Vec<_>>();
        let (here, quit) = (DialogResult::Ignore, DialogResult::Abort);
        let gone = Unreach::of(&ConnectError::Other("timed out".into()));
        let (text, buttons) = unreached_question(&gone, "pi", true, false);
        assert!(text.contains("pi cannot be reached (timed out)"), "{text}");
        assert_eq!(results(&buttons), [here, quit]);
        let refused = Unreach::of(&ConnectError::UnknownKey { at: "192.0.2.1:7040".into() });
        assert_eq!(refused, Unreach::Refused);
        let older = Unreach::of(&version(false, "4.0.4030"));
        let (text, buttons) = unreached_question(&older, "pi", true, false);
        assert!(text.starts_with("Paxon on pi is older (4.0.4030)"), "{text}");
        assert_eq!(buttons[0].0, "&Update pi");
        assert_eq!(results(&buttons), [DialogResult::Yes, here, quit]);
        // asked to update: no second request from the question
        assert_eq!(results(&unreached_question(&older, "pi", true, true).1), [here, quit]);
        let unnamed = Unreach::of(&version(false, ""));
        assert!(unreached_question(&unnamed, "pi", true, false).0.contains("(protocol 9)"));
        let newer = Unreach::of(&version(true, "4.1.5000"));
        let (text, buttons) = unreached_question(&newer, "pi", true, false);
        assert!(text.contains("newer (4.1.5000)") && text.contains("Update now"), "{text}");
        assert_eq!(results(&buttons), [DialogResult::Retry, here, quit]);
        let (text, buttons) = unreached_question(&newer, "pi", false, false);
        assert!(text.contains("package manager"), "{text}");
        assert_eq!(results(&buttons), [here, quit]);
    }
}
