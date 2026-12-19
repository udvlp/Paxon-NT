//! Paxon: the main window wired to the core, the devices of the settings as ports.
//!
//! ```text
//! paxon [--config <paxon.toml>] [--lang EN|FR] [--import-registry | --import-reg <file.reg>]
//! paxon --version
//! ```
//!
//! The developer modes (rendering and checking the forms, the AXUDP self test) are the
//! separate program `paxon-dev` (crates/paxon-dev), which the packages do not ship.

// a GUI program without a console window of its own (instance::attach_console)
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod args;
use paxon::{crash, instance, session, version};
// (`crate::Forms`, `crate::action_of` and `crate::resources` for the modules of `app`)
use paxon::form_set::{Forms, action_of};
use paxon::resources;

use args::{Args, Mode};
use i18n::Language;
use paxon::forms::main::id as main_win;
use paxon::forms::unhandled_exception::id as error_dlg;
use std::path::{Path, PathBuf};
use widgets::Fonts;
use widgets::widget::DialogResult;
use widgets::window::{AppEvent, Context, Flow};

/// The settings, where they are saved (none: they are not) and the station database opened
/// with them.
type Opened = (config::Config, Option<PathBuf>, app::OpenedDatabase);

/// How far the start before the main window has come (`AppEvent::Preparing`).
enum Start {
    /// Not begun: the settings, their file (the data of the program is in its folder) and
    /// where they are saved (none: they are not).
    Settings(config::Config, Option<PathBuf>, Option<PathBuf>),
    /// The station database is opened and to be checked; its window is being opened.
    Checking(Opened, app::CheckWindow),
    /// The check is done and its window is closing.
    Checked(Opened),
    Done,
}

/// The program: settings loaded (or imported from the registry at the first start), the core
/// started, the main window shown; the settings are saved when it closes.
fn run_program(
    lang: Option<Language>,
    fonts: &Fonts,
    file: Option<PathBuf>,
    import: Option<paxon::setup::Import>,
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
                && let Some(l) = paxon::setup::system_language().and_then(Language::from_code)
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
        let _ = config::Config::register_app_path(&exe);
    }
    let mut loaded = paxon::setup::load_config(file, import);
    // the defaults in place of settings that could not be read do not tell how many channels
    // there were: those that have a text buffer are there again
    loaded.keep_buffered_channels();
    // `file`: the settings file, in whose folder the data of the program is; `path`: where
    // the settings are saved, none for a file that must stay as it is
    let paxon::setup::Loaded { mut config, file, path, note, damaged, incomplete } = loaded;
    // the error log next to the settings, from the first thing there is to tell
    if let Some(d) = file.as_deref().and_then(Path::parent) {
        paxon::log::init(d);
    }
    // the steps of closing the devices too: where a driver hangs, the log tells
    devices::trace::set_writer(|t| paxon::log::error(t));
    if let Some(n) = note {
        paxon::log::error(format_args!("{n}"));
    }
    config.run.state.dirty = true;
    // the version of this start; another one checks the database
    config.run.state.started(paxon::version::PRODUCT);
    // the first start: the language of the system (German or English); any other is asked
    // for once the main window runs
    if config.general.language.is_empty()
        && let Some(code) = paxon::setup::system_language()
    {
        config.general.language = code.to_string();
    }
    // the language chosen (Extras / Sprache) for forms and messages, unless --lang says
    // otherwise
    let lang = lang.or_else(|| Language::from_code(config.window_language())).unwrap_or_default();
    i18n::set_language(lang);
    // numbers with the separators of the regional settings, as Delphi in every language (the
    // tests keep those of the language)
    i18n::set_separator_source(|| services::locale::current().number_separators());
    let forms = &Forms::default();
    // a settings file that could not be read, or in parts only: told in a message box once
    // the main window runs
    let mut settings_report =
        damaged.map(|d| d.message()).or_else(|| incomplete.map(|i| i.message()));
    // the core on another computer not reached: told once the main window runs; an older
    // one (its version) is offered an update then
    let core_report = std::cell::Cell::new(None::<String>);
    let core_older = std::cell::Cell::new(None::<String>);
    // why the start ends (a newer core of this computer)
    let core_fatal = std::cell::Cell::new(None::<String>);
    // unhandled errors are reported in the error dialog, with its texts
    if let Ok(dlg) = forms.load(error_dlg::FORM, fonts) {
        let caption = dlg.caption();
        let caption = if caption.is_empty() { "Paxon" } else { caption }.to_string();
        let intro = dlg.find(error_dlg::INTRO).map(|l| l.caption().to_string()).unwrap_or_default();
        crash::install(caption, intro);
    }
    // an AppImage writes its menu entry and icon, so that the desktop shows its icon
    #[cfg(target_os = "linux")]
    paxon::desktop::integrate();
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
    let data = file.as_deref().and_then(std::path::Path::parent);
    let channels = config.general.channels as usize;
    // (the consoles get their text from the core once it runs)
    app::load_input_lines(&mut form, data, channels);
    // the text kept in the input lines with the caret at its end in view
    app::input_lines_to_caret(&mut form, fonts, channels);
    let splash_enabled = config.general.splash_screen;
    let mut start = Start::Settings(config, file, path);
    let mut splash = app::Splash::Off;
    let mut errors = crash::Reporter::default();
    let mut window_tries = 0u32;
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
        move |cx: &mut Context, event: AppEvent| {
            if let Some(flow) = errors.event(cx, &event) {
                return flow;
            }
            let mut slot = slot.borrow_mut();
            let woken = matches!(event, AppEvent::Wake);
            let flow = match (slot.as_mut(), event) {
                // the splash screen first, then the start with its
                // steps shown on it, then the main window
                (None, AppEvent::Starting) => {
                    // light or dark before the first window
                    if let Start::Settings(config, ..) = &start {
                        cx.set_appearance(app::appearance(config.display.appearance));
                    }
                    splash = app::Splash::open(splash_enabled, forms, cx);
                    Flow::Continue
                }
                // the station database first; a check asked for shows its own window and
                // runs in the next Preparing, the rest of the start once that window has gone
                (None, AppEvent::Preparing) => {
                    let mut finish =
                        |cx: &mut Context,
                         splash: &mut app::Splash,
                         (config, path, db): Opened,
                         core: Option<Box<dyn paxcore::CoreLink>>| {
                            let deps = match core {
                                Some(c) => app::Deps::with_core(c),
                                None => app::Deps::system(),
                            };
                            let mut a = app::App::start_with(
                                config,
                                path,
                                db,
                                wake.clone(),
                                deps,
                                &mut |t| splash.status(cx, t),
                            );
                            if let Some(text) = settings_report.take() {
                                a.report_at_start(text);
                            }
                            if let Some(text) = core_report.take() {
                                a.report_at_start(text);
                            }
                            if let Some(core) = core_older.take() {
                                a.offer_core_update_at_start(core);
                            }
                            a.started(cx, std::mem::take(splash), wake.clone());
                            a
                        };
                    start = match std::mem::replace(&mut start, Start::Done) {
                        Start::Settings(mut config, file, path)
                            if let Some((core, core_settings)) = separate_core(
                                file.as_deref(),
                                path.as_deref(),
                                &config,
                                &wake,
                                (&core_report, &core_older, &core_fatal),
                            ) =>
                        {
                            // the core checks its station database itself (host::needs_check)
                            config.run.state.force_database_check = false;
                            if let Some(text) = core_settings {
                                match config.with_core_settings(&text) {
                                    Ok(l) => {
                                        for w in &l.warnings {
                                            paxon::log::error(format_args!("core settings: {w}"));
                                        }
                                        config = l.value;
                                    }
                                    Err(e) => {
                                        paxon::log::error(format_args!("core settings: {e}"));
                                    }
                                }
                            }
                            let db = app::App::without_database(file.as_deref());
                            *slot = Some(finish(cx, &mut splash, (config, path, db), Some(core)));
                            Start::Done
                        }
                        // another window without the core of the first: not one of its own
                        Start::Settings(..) if second => {
                            paxon::log::error("another window: the core is not reached");
                            std::process::exit(2);
                        }
                        Start::Settings(mut config, file, path) => {
                            splash.status(cx, i18n::tr!(i18n::main::INIT_STATIONS));
                            // (the database is next to the settings file, saved or not)
                            let db = match core_fatal.take() {
                                Some(text) => app::App::failed_start(file.as_deref(), text),
                                None => app::App::open_database(&mut config, file.as_deref()),
                            };
                            if db.needs_check() {
                                let window = app::CheckWindow::open(forms, cx);
                                Start::Checking((config, path, db), window)
                            } else {
                                *slot = Some(finish(cx, &mut splash, (config, path, db), None));
                                Start::Done
                            }
                        }
                        Start::Checking((config, path, mut db), window) => {
                            window.run(cx, &mut db);
                            Start::Checked((config, path, db))
                        }
                        Start::Checked(opened) => {
                            *slot = Some(finish(cx, &mut splash, opened, None));
                            Start::Done
                        }
                        Start::Done => Start::Done,
                    };
                    Flow::Continue
                }
                (None, _) => Flow::Continue,
                // the session ends: the program ends as if its window were closed
                (Some(_), AppEvent::Wake) if session::take_asked() => {
                    Flow::Close(DialogResult::Cancel)
                }
                (Some(app), event) => {
                    // the main window for a second start (Windows): once it is found, and
                    // not searched for ever if it is not
                    if let Some(lock) = window_lock.as_ref().as_ref()
                        && window_tries < 100
                    {
                        window_tries =
                            if lock.record_window() { u32::MAX } else { window_tries + 1 };
                    }
                    if woken && asked.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        let main = cx.form();
                        cx.restore(main);
                    }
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
                            errors.report(forms, cx, &text);
                            Flow::Continue
                        }
                    }
                }
            };
            if woken {
                errors.report_pending(forms, cx);
            }
            flow
        }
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
            println!(
                "Paxon {} (Build {})\n{}",
                version::VERSION,
                version::BUILD,
                version::COPYRIGHT
            );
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

/// The core of the settings file `settings` as a process of its own: the core on another
/// computer chosen in File › Core connection, else the local one (`paxon-core` next to the
/// program), running or started now. None: no such program, or it could not be reached; then
/// the core runs in this process. A core on another computer not reached is told (`report`)
/// and the local one taken. Settings not written yet (a first start, an import) are written
/// first (to `save`), so that the local core reads the same.
/// Another window may start beside the one running: its settings allow it and there is a core
/// in a process of its own to share.
fn more_windows(settings: Option<&Path>) -> bool {
    let allowed =
        |s: &Path| config::Config::load_tolerant(s).is_ok_and(|l| l.value.general.more_windows);
    settings.is_some_and(allowed) && paxon::link::core_program().is_some()
}

/// What the user is told when the core on another computer is not reached: with another
/// protocol version, which side is to be updated.
fn not_reached(e: &paxon::link::ConnectError) -> String {
    use i18n::main as t;
    match e {
        paxon::link::ConnectError::Version { newer, protocol, program, .. } => {
            let theirs = if program.is_empty() {
                i18n::tr!(t::CORE_PROTOCOL, protocol)
            } else {
                format!("Paxon NT {program}")
            };
            let mine = format!("Paxon NT {}", paxon::version::RELEASE);
            i18n::tr!(if *newer { t::CORE_NEWER } else { t::CORE_OLDER }, &theirs, &mine)
        }
        e => i18n::tr!(t::CORE_NOT_REACHED, &e.to_string()),
    }
}

/// A text for the user the start leaves for later.
type Said = std::cell::Cell<Option<String>>;

/// What the user is told when the core of this computer is newer than the window and speaks
/// another protocol.
fn local_newer(e: &paxon::link::ConnectError) -> String {
    let theirs = match e {
        paxon::link::ConnectError::Version { program, .. } if !program.is_empty() => {
            format!("Paxon NT {program}")
        }
        paxon::link::ConnectError::Version { protocol, .. } => {
            i18n::tr!(i18n::main::CORE_PROTOCOL, protocol)
        }
        e => e.to_string(),
    };
    let mine = format!("Paxon NT {}", paxon::version::RELEASE);
    i18n::tr!(i18n::main::CORE_LOCAL_NEWER, &theirs, &mine)
}

fn separate_core(
    settings: Option<&std::path::Path>,
    save: Option<&std::path::Path>,
    config: &config::Config,
    wake: &paxcore::Waker,
    (report, older, fatal): (&Said, &Said, &Said),
) -> Option<(Box<dyn paxcore::CoreLink>, Option<String>)> {
    let settings = settings?;
    // the core's settings are the core's: the window takes them from it
    let with_settings = |link: paxon::link::RemoteLink| {
        let text = link.core_settings();
        if text.is_none() {
            paxon::log::error("paxon-core: no settings from the core");
        }
        Some((Box::new(link) as Box<dyn paxcore::CoreLink>, text))
    };
    let choice = paxon::link::CoreChoice::load(settings);
    if choice.remote {
        match choice.connect(wake.clone()) {
            Ok(link) => return with_settings(link),
            // an older core is offered an update (which says it all)
            Err(paxon::link::ConnectError::Version { newer: false, program, .. }) => {
                paxon::log::error(format_args!("paxon-core: an older core, {program}"));
                older.set(Some(program));
            }
            Err(e) => {
                paxon::log::error(format_args!("paxon-core: {e}"));
                report.set(Some(not_reached(&e)));
            }
        }
    }
    let program = paxon::link::core_program()?;
    if let Some(p) = save.filter(|p| !p.exists())
        && let Err(e) = config.save(p)
    {
        paxon::log::error(format_args!("{}: {e}", p.display()));
    }
    match paxon::link::connect_local(&program, settings, wake.clone()) {
        Ok(link) => with_settings(link),
        // a newer core of this computer: this program is to be updated, the core stays
        // (CC-15)
        Err(e @ paxon::link::ConnectError::Version { newer: true, .. }) => {
            paxon::log::error(format_args!("paxon-core: {e}"));
            fatal.set(Some(local_newer(&e)));
            None
        }
        Err(e) => {
            paxon::log::error(format_args!("paxon-core: {e}"));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxon::link::ConnectError;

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
        let m = not_reached(&version(true, "4.1.5000"));
        assert!(m.contains("newer (Paxon NT 4.1.5000)") && m.contains("on this computer"), "{m}");
        let m = not_reached(&version(false, ""));
        assert!(m.contains("older (protocol 9)") && m.contains("on the other computer"), "{m}");
        let m = not_reached(&ConnectError::Other("pi:9453: refused".into()));
        assert!(m.contains("cannot be reached (pi:9453: refused)"), "{m}");
    }
}
