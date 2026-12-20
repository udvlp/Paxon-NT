//! The program `paxon`: the main window wired to the core, the devices of the settings as
//! ports ([`main`]; in the Windows and macOS packages run from the shared library,
//! `paxon_core::shared`).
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
    let claimed = instance::claim(settings.as_deref());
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
    let mut loaded = crate::setup::load_config(file, import);
    // the defaults in place of settings that could not be read do not tell how many channels
    // there were: those that have a text buffer are there again
    loaded.keep_buffered_channels();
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
        let mut program = Program {
            forms,
            start,
            splash_enabled,
            splash: app::Splash::Off,
            errors: crash::Reporter::default(),
            settings_report,
            core_report: std::cell::Cell::new(None),
            core_older: std::cell::Cell::new(None),
            second,
            window_lock,
            window_tries: 0,
            failed: None,
            updating: None,
            unreached: None,
            asked,
            wake,
            app: slot,
        };
        move |cx: &mut Context, event: AppEvent| program.event(cx, event)
    });
    let main = result.as_ref().ok().map(|(_, root)| root);
    if let Some(app) = shared.borrow_mut().take() {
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
    result?;
    Ok(())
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
    /// The core on another computer not reached: told once the main window runs; an older
    /// one (its version) is offered an update then.
    core_report: std::cell::Cell<Option<String>>,
    core_older: std::cell::Cell<Option<String>>,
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
    /// The question what to do without the core on another computer ([`Program::ask_unreached`]).
    unreached: Option<Unreached>,
    /// A second start asks for the window (`instance::listen`, other systems than Windows).
    asked: std::sync::Arc<std::sync::atomic::AtomicBool>,
    wake: paxcore::Waker,
    /// The program once started; `run_program` takes it back when the loop has ended.
    app: std::rc::Rc<std::cell::RefCell<Option<app::App>>>,
}

/// The question of [`Program::ask_unreached`], open.
struct Unreached {
    /// Its message box.
    form: widgets::window::FormId,
    /// The core on another computer, once [`try_again`] has reached it.
    found: std::sync::Arc<std::sync::Mutex<Option<crate::link::RemoteLink>>>,
    /// Set when the question is answered: [`try_again`] ends.
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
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
            let paused = std::time::Instant::now();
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

    /// The core on another computer chosen in the core switcher, then the rest of the start
    /// ([`Program::begin`]); `None` if it has been made already, or while the question what to
    /// do without the other computer is open ([`Program::ask_unreached`]).
    fn prepare(&mut self, cx: &mut Context) -> Option<app::App> {
        let settings = self.start.as_ref()?.1.clone();
        let begun = std::time::Instant::now();
        let reached = settings
            .as_deref()
            .map(|s| reach_remote(s, &self.wake, (&self.core_report, &self.core_older)));
        let remote = match reached {
            None => None,
            Some(Ok(link)) => link,
            // another window takes the local core as before, and says so
            Some(Err((e, name))) if self.second => {
                crate::log::error(format_args!("paxon-core: {e}"));
                self.core_report.set(Some(not_reached(&e, &name)));
                None
            }
            Some(Err((e, name))) => return self.ask_unreached(cx, settings.as_deref(), e, &name),
        };
        self.begin(cx, remote, begun)
    }

    /// The core on another computer chosen in the core switcher, named `name` there, is not
    /// reached at the start: the program asks whether to work on this computer or to end,
    /// rather than to take the local core (other devices, another station) without asking.
    /// While the question is open a thread tries the other computer again; reached, the start
    /// goes on with it ([`Program::unreached_event`]).
    fn ask_unreached(
        &mut self,
        cx: &mut Context,
        settings: Option<&Path>,
        e: crate::link::ConnectError,
        name: &str,
    ) -> Option<app::App> {
        use crate::dialogs::{Choice, choice_box};
        use i18n::main as t;
        crate::log::error(format_args!("paxon-core: {e}"));
        let refused = matches!(e, crate::link::ConnectError::UnknownKey { .. });
        let text = if refused {
            i18n::tr!(t::CORE_REFUSED_ASK, name)
        } else {
            i18n::tr!(t::CORE_UNREACHED_ASK, name, &e.to_string())
        };
        let choices = [
            Choice { caption: t::CORE_UNREACHED_HERE.text(), result: DialogResult::Ignore },
            Choice { caption: t::CORE_UNREACHED_QUIT.text(), result: DialogResult::Abort },
        ];
        let Ok(form) = self.forms.load(crate::forms::message_box::id::FORM, cx.fonts()) else {
            self.core_report.set(Some(not_reached(&e, name)));
            return self.begin(cx, None, std::time::Instant::now());
        };
        self.splash.ready(cx, false, self.wake.clone());
        let message = choice_box(form, instance::WINDOW_CAPTION, &text, &choices, cx.fonts());
        let found = std::sync::Arc::new(std::sync::Mutex::new(None));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        // a key the other computer refuses stays refused: no tries then
        if !refused && let Some(s) = settings {
            try_again(crate::link::CoreChoice::load(s), found.clone(), stop.clone(), &self.wake);
        }
        let form = cx.show_modal(message);
        self.unreached = Some(Unreached { form, found, stop });
        None
    }

    /// An event while the question of [`Program::ask_unreached`] is open: its answer, or the
    /// other computer reached meanwhile (the question closes and the start goes on with it).
    fn unreached_event(&mut self, cx: &mut Context, event: AppEvent) -> Flow {
        let Some(u) = &self.unreached else { return Flow::Continue };
        let found = || u.found.lock().is_ok_and(|f| f.is_some());
        let answer = match event {
            AppEvent::Closed { form, result, .. } if form == u.form => result,
            // the session ends: nothing has started yet
            AppEvent::Wake if session::take_asked() => std::process::exit(0),
            AppEvent::Wake if found() => {
                cx.close(u.form, DialogResult::Ok);
                return Flow::Continue;
            }
            _ => return Flow::Continue,
        };
        let Some(u) = self.unreached.take() else { return Flow::Continue };
        u.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        let link = u.found.lock().ok().and_then(|mut f| f.take());
        let a = match (link, answer) {
            (Some(link), _) => self.begin(cx, Some(link), std::time::Instant::now()),
            (None, DialogResult::Ignore) => self.begin(cx, None, std::time::Instant::now()),
            // Exit, or the box closed
            (None, _) => std::process::exit(0),
        };
        if let Some(a) = a {
            *self.app.borrow_mut() = Some(a);
        }
        Flow::Continue
    }

    /// The core (paxon-core, a process of its own): `remote`, the one on another computer
    /// reached, else the local one; then the rest of the start. `None` if it has been made
    /// already. Ends the program if there is no core to run on.
    fn begin(
        &mut self,
        cx: &mut Context,
        remote: Option<crate::link::RemoteLink>,
        begun: std::time::Instant,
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
        if let Some(core) = self.core_older.take() {
            a.offer_core_update_at_start(core);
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
    /// again, open the log or the download page, update this program; or end (exit code 1).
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
        let (text, buttons) = help(&why, update::install().is_some());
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
            HelpButton::Quit => std::process::exit(1),
        }
        Flow::Continue
    }

    /// The core of this computer is newer (`why`): this program downloads its version (the
    /// newest if it is not known) under a progress window and installs it; the installer
    /// starts the new version once this program has ended.
    fn update_at_start(&mut self, cx: &mut Context, why: NoCore) {
        use crate::forms::station_progress::id as progress;
        let Some(install) = update::install() else {
            self.fail(cx, why);
            return;
        };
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
        use crate::forms::station_progress::id as progress;
        let Some(u) = &self.updating else { return };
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
                        Downloading::Progress(version, percent) => {
                            if let Some(root) =
                                self.updating.as_ref().and_then(|u| u.form).and_then(|f| cx.get(f))
                            {
                                let text = i18n::tr!(
                                    i18n::update::DOWNLOADING,
                                    version.as_str(),
                                    format!("{percent} %")
                                );
                                crate::controls::set_caption(root, progress::MESSAGE, &text);
                            }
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
            println!("{}", version::version_text());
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
    /// The core of this computer is newer than this window and speaks another protocol
    /// (CC-15): this program is to be updated, to the core's version `program` (empty: not
    /// told, the newest), or to `protocol`'s.
    Newer { program: String, protocol: u16 },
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
}

impl std::fmt::Display for NoCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoCore::Missing(p) => write!(f, "{} is missing", p.display()),
            NoCore::Newer { program, protocol } => {
                write!(f, "a newer core of this computer, {program} (protocol {protocol})")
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
    Quit,
}

impl HelpButton {
    const ALL: [HelpButton; 5] = [
        HelpButton::Retry,
        HelpButton::Log,
        HelpButton::Page,
        HelpButton::Update,
        HelpButton::Quit,
    ];

    fn caption(self) -> &'static str {
        use i18n::main as t;
        match self {
            HelpButton::Retry => t::CORE_HELP_RETRY.text(),
            HelpButton::Log => t::CORE_HELP_LOG.text(),
            HelpButton::Page => t::CORE_HELP_PAGE.text(),
            HelpButton::Update => t::CORE_HELP_UPDATE.text(),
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
/// update itself (`update::install`).
fn help(why: &NoCore, can_install: bool) -> (String, Vec<HelpButton>) {
    use crate::link::ConnectError;
    use HelpButton::{Log, Page, Quit, Retry, Update};
    use i18n::main as t;
    let shown = |p: &Path| p.display().to_string();
    match why {
        NoCore::Missing(p) => (i18n::tr!(t::CORE_MISSING, &shown(p)), vec![Page, Quit]),
        NoCore::Newer { program, protocol } => {
            let theirs = if program.is_empty() {
                i18n::tr!(t::CORE_PROTOCOL, protocol)
            } else {
                program.clone()
            };
            let text = i18n::tr!(t::CORE_LOCAL_NEWER, &theirs, crate::version::RELEASE);
            if can_install {
                (format!("{text}\r\r{}", t::CORE_NEWER_INSTALL.text()), vec![Update, Quit])
            } else {
                (format!("{text}\r\r{}", t::CORE_NEWER_PAGE.text()), vec![Page, Quit])
            }
        }
        NoCore::Failed(ConnectError::Start(paxon_core::failed::StartFailure::FolderTaken {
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
            (text, vec![Retry, Quit])
        }
        NoCore::Failed(ConnectError::ServiceHidden { .. }) => {
            let mut text = t::CORE_SERVICE_HIDDEN.text().to_string();
            if let Some((group, join)) = service_group() {
                text = format!("{text} {}", i18n::tr!(t::CORE_SERVICE_GROUP, group, &join));
            }
            (text, vec![Retry, Quit])
        }
        NoCore::Failed(e) => (i18n::tr!(t::NO_CORE, &e.to_string()), vec![Retry, Log, Quit]),
    }
}

/// The group of the system service's core whose members may work with it, and the command
/// that makes this user one (K-11); none on Windows.
fn service_group() -> Option<(&'static str, String)> {
    let user = std::env::var("USER").unwrap_or_else(|_| "NAME".into());
    if cfg!(target_os = "macos") {
        let group = paxon_core::service::MAC_ACCOUNT;
        Some((group, format!("sudo dseditgroup -o edit -a {user} -t user {group}")))
    } else if cfg!(unix) {
        let group = paxon_core::service::LINUX_ACCOUNT;
        Some((group, format!("sudo usermod -aG {group} {user}")))
    } else {
        None
    }
}

/// The core on another computer chosen in the core switcher for the settings file `settings`:
/// Ok(None) where none is chosen or it speaks another protocol version (a newer one is told,
/// `report`; an older one offered an update, `older`): the window then takes the local core.
/// Err: it was not reached, with its name in the core switcher.
fn reach_remote(
    settings: &Path,
    wake: &paxcore::Waker,
    (report, older): (&std::cell::Cell<Option<String>>, &std::cell::Cell<Option<String>>),
) -> Result<Option<crate::link::RemoteLink>, (crate::link::ConnectError, String)> {
    let choice = crate::link::CoreChoice::load(settings);
    if !choice.remote {
        return Ok(None);
    }
    let name = || crate::link::Favorites::load(settings).label_of(&choice);
    match choice.connect(wake.clone()) {
        Ok(link) => Ok(Some(link)),
        // an older core is offered an update (which says it all)
        Err(crate::link::ConnectError::Version { newer: false, program, .. }) => {
            crate::log::error(format_args!("paxon-core: an older core, {program}"));
            older.set(Some(program));
            Ok(None)
        }
        Err(e @ crate::link::ConnectError::Version { .. }) => {
            crate::log::error(format_args!("paxon-core: {e}"));
            report.set(Some(not_reached(&e, &name())));
            Ok(None)
        }
        Err(e) => Err((e, name())),
    }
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
    let begun = std::time::Instant::now();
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
            Err(NoCore::Newer { program, protocol })
        }
        Err(e) => Err(NoCore::Failed(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::ConnectError;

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
        let cells = (&std::cell::Cell::new(None), &std::cell::Cell::new(None));
        assert!(matches!(reach_remote(&settings, &wake, cells), Ok(None)));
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
        let Err((_, name)) = reach_remote(&settings, &wake, cells) else { panic!("reached") };
        assert_eq!(name, "127.0.0.1");
        let favorites =
            crate::link::Favorites { cores: vec![crate::link::Favorite::of(&choice, "Shack")] };
        favorites.save(&settings).unwrap();
        let Err((_, name)) = reach_remote(&settings, &wake, cells) else { panic!("reached") };
        assert_eq!(name, "Shack");
        assert!(cells.0.take().is_none() && cells.1.take().is_none());
    }

    /// Each reason of a failed start has its help: the text and buttons that do something
    /// about it, Quit always last (Esc), and the box's answer read back as its button.
    #[test]
    fn a_failed_start_offers_help_by_its_kind() {
        use HelpButton::{Log, Page, Quit, Retry, Update};
        use paxon_core::failed::StartFailure;
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let (text, buttons) = help(&NoCore::Missing("/opt/paxon/paxon-core".into()), true);
        assert!(text.contains("incomplete") && text.contains("paxon-core is missing"), "{text}");
        assert_eq!(buttons, [Page, Quit]);
        let newer = NoCore::Newer { program: "4.1.5000".into(), protocol: 12 };
        let (text, buttons) = help(&newer, true);
        assert!(text.contains("newer version (4.1.5000)") && text.contains("Update now"), "{text}");
        assert_eq!(buttons, [Update, Quit]);
        let (text, buttons) = help(&newer, false);
        assert!(text.contains("package manager"), "{text}");
        assert_eq!(buttons, [Page, Quit]);
        assert_eq!(newer.version(), "4.1.5000");
        assert_eq!(NoCore::Newer { program: String::new(), protocol: 12 }.version(), "");
        let taken = NoCore::Failed(ConnectError::Start(StartFailure::FolderTaken {
            folder: "/data".into(),
            settings: Some("/data/other.toml".into()),
            pid: Some(42),
        }));
        let (text, buttons) = help(&taken, true);
        assert!(text.contains("other.toml (process 42)") && text.contains("try again"), "{text}");
        assert_eq!(buttons, [Retry, Quit]);
        let hidden = NoCore::Failed(ConnectError::ServiceHidden { settings: "/var".into() });
        let (text, buttons) = help(&hidden, true);
        assert!(text.contains("as a service"), "{text}");
        assert_eq!(text.contains("usermod"), cfg!(all(unix, not(target_os = "macos"))), "{text}");
        assert_eq!(buttons, [Retry, Quit]);
        let other = NoCore::Failed(ConnectError::Other("port 7040: denied".into()));
        let (text, buttons) = help(&other, true);
        assert!(text.contains("(port 7040: denied)") && text.contains("paxon-core.log"), "{text}");
        assert_eq!(buttons, [Retry, Log, Quit]);
        for b in HelpButton::ALL {
            assert_eq!(HelpButton::of(b.result()), b);
        }
        assert_eq!(HelpButton::of(DialogResult::Cancel), Quit);
    }
}
