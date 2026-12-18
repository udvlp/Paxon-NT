//! Starting and ending the program: the core started with the settings and the ports of the
//! devices, the end with the links kept for the next start, and writing what changed
//! (`persist`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use config::Config;
use paxcore::{Command, CoreHandle, CoreLink, Event as CoreEvent, Extensions, Settings};
use paxon::ext::{self, AppExtensions};
use paxon::ports::DevicePort;
use paxon::setup;
use services::sounds::{SoundEvent, Sounds};
use widgets::Control;
use widgets::widget::DialogResult;
use widgets::window::{Context, FormId};

use super::main_window::store_placement;
use super::{App, Splash, actions, channel, images, model, ports, splash};
use crate::Forms;

/// Starts the core with its settings, the program's extensions and the waker of the window
/// thread.
pub type CoreStart =
    Box<dyn FnOnce(Settings, Arc<dyn Extensions>, paxcore::Waker) -> Box<dyn CoreLink>>;

/// What the program runs on besides its settings: the core and the sound output, and whether
/// the questions of a first start (language, looking for new versions) are asked. `main`
/// takes [`Deps::system`]; the tests a fake core, no sound and no questions.
pub struct Deps {
    pub core: CoreStart,
    pub sounds: Sounds,
    pub questions: bool,
}

impl Deps {
    /// The core in a thread of this process, the system's sound output.
    pub fn system() -> Deps {
        Deps {
            core: Box::new(|settings, ext, wake| {
                Box::new(CoreHandle::spawn(settings, ext, Some(wake)))
            }),
            sounds: Sounds::new(),
            questions: true,
        }
    }
}

/// The station database opened by [`App::open_database`], with what the start reports about
/// it, and whether it is still to be checked.
pub struct OpenedDatabase {
    data: Option<PathBuf>,
    db: stationdb::StationDatabase,
    note: Option<String>,
    report: Option<String>,
    fatal: Option<String>,
    check: bool,
}

impl OpenedDatabase {
    /// A check was asked for ("Stationsdatenbank reparieren") and the file can be checked.
    pub fn needs_check(&self) -> bool {
        self.check
    }

    /// The check, if [needed](Self::needs_check) (`DoCheck`): the stations are copied one by
    /// one, `progress` gets the number copied and the number of all after each. A failed check
    /// does not prevent the start, the file is used as it is (SCheckIncomplete).
    pub fn check(&mut self, progress: &mut dyn FnMut(usize, usize)) {
        if !std::mem::take(&mut self.check) {
            return;
        }
        if let Err(e) = self.db.check_with(progress) {
            let file = self.db.path().map(|p| p.display().to_string()).unwrap_or_default();
            self.report =
                Some(format!("{}\r\r{e}", i18n::tr!(i18n::station_db::CHECK_INCOMPLETE, file)));
        }
    }
}

/// The window "Überprüfe Datenbank..." (StationDatabaseProgressU) shown while the station
/// database is checked during the start, over the place of the main window, which is not shown
/// yet (`poOwnerFormCenter`, `fsStayOnTop`).
pub struct CheckWindow(Option<FormId>);

/// The pauses before and after the copying, in which the window is drawn (`DoCheck`: five
/// times `Sleep (50)` and `ProcessMessages`).
const CHECK_PAUSES: u32 = 5;
const CHECK_PAUSE: Duration = Duration::from_millis(50);
/// The window is drawn anew at most this often while the stations are copied.
const CHECK_REDRAW: Duration = Duration::from_millis(50);

impl CheckWindow {
    /// Opens the window; it gets its own when the handler returns (`Context::prepare_again`).
    pub fn open(forms: &Forms, cx: &mut Context) -> CheckWindow {
        let main = cx.form();
        let id = forms
            .live_form(paxon::forms::station_progress::id::FORM, None, cx.fonts())
            .ok()
            .map(|d| cx.show_owned(main, d));
        cx.prepare_again();
        CheckWindow(id)
    }

    /// Checks the database while the window is shown, then closes it; the start goes on when
    /// it has gone (`Context::prepare_again`).
    pub fn run(self, cx: &mut Context, database: &mut OpenedDatabase) {
        let pause = |cx: &mut Context| {
            for _ in 0..CHECK_PAUSES {
                std::thread::sleep(CHECK_PAUSE);
                if let Some(id) = self.0 {
                    cx.update(id);
                }
            }
        };
        pause(cx);
        let mut drawn = Instant::now();
        database.check(&mut |_, _| {
            if let Some(id) = self.0
                && drawn.elapsed() >= CHECK_REDRAW
            {
                cx.update(id);
                drawn = Instant::now();
            }
        });
        pause(cx);
        if let Some(id) = self.0 {
            cx.close(id, DialogResult::Cancel);
        }
        cx.prepare_again();
    }
}

impl App {
    /// The start is done: the splash screen shown during it closes later,
    /// at once after a failed start.
    pub fn started(&mut self, cx: &mut Context, mut splash: Splash, wake: paxcore::Waker) {
        self.images.shown = images::shown(cx.fonts());
        splash.ready(cx, !self.startup_error, wake);
        self.splash = splash;
    }

    /// A message of the start that is not about the station database (a settings file that
    /// could not be read): shown in a message box once the main window runs.
    pub fn report_at_start(&mut self, text: String) {
        self.ui.add_report(text);
        (self.wake)();
    }

    /// Starts the core with the settings and adds the ports of the configured devices.
    #[cfg(test)]
    pub fn start(
        config: Config,
        config_path: Option<PathBuf>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> App {
        Self::start_shown(config, config_path, Arc::new(wake), &mut |_| {})
    }

    /// [`App::start`]; `step` shows each step of the start as it begins. The database check
    /// runs without a window.
    #[cfg(test)]
    pub fn start_shown(
        mut config: Config,
        config_path: Option<PathBuf>,
        wake: paxcore::Waker,
        step: &mut dyn FnMut(&str),
    ) -> App {
        step(i18n::tr!(i18n::main::INIT_STATIONS));
        let mut database = Self::open_database(&mut config, config_path.as_deref());
        database.check(&mut |_, _| {});
        Self::start_with(config, config_path, database, wake, super::fake_core::deps(), step)
    }

    /// The first part of the start (`TStationDatabase.create`): opens the station database
    /// next to the settings file. A check asked for once ("Stationsdatenbank reparieren") is
    /// left to [`OpenedDatabase::check`]; the flag is cleared.
    pub fn open_database(config: &mut Config, config_path: Option<&Path>) -> OpenedDatabase {
        // numbers with the separators of the regional settings, as Delphi in every language
        // (the tests keep those of the language)
        #[cfg(not(test))]
        i18n::set_separator_source(|| services::locale::current().number_separators());
        // on macOS an unset locale takes the formats of the program's language
        services::locale::set_fallback(|| match i18n::language() {
            i18n::Language::German => "de_DE",
            i18n::Language::English => "en_US",
            i18n::Language::French => "fr_FR",
            i18n::Language::Spanish => "es_ES",
            i18n::Language::Italian => "it_IT",
            i18n::Language::Portuguese => "pt_PT",
            i18n::Language::Dutch => "nl_NL",
        });
        // the data of the program next to the settings file; the station database of the
        // earlier Paxon (Delphi) is taken over only for the settings in their usual place,
        // not for a settings file given on the command line
        let data = config_path.and_then(|p| p.parent()).map(Path::to_path_buf);
        let delphi = (config_path.is_some() && config_path == Config::default_path().as_deref())
            .then(ext::delphi_database_path)
            .flatten();
        let check = std::mem::take(&mut config.run.state.force_database_check);
        let (db, note, report, fatal) =
            match ext::open_station_database(data.as_deref(), delphi.as_deref()) {
                Ok((db, note, report)) => (db, note, report, None),
                // a fatal error, then the program ends (`startup_error`)
                Err(e) => (stationdb::StationDatabase::new(), None, None, Some(e.message())),
            };
        // checked only a file read as it was: an imported or a damaged one (both with a note)
        // has just been written anew
        let check = check && fatal.is_none() && note.is_none() && db.has_file();
        OpenedDatabase { data, db, note, report, fatal, check }
    }

    /// The rest of the start, after the station database: the core with the settings and the
    /// ports of the configured devices.
    pub fn start_with(
        config: Config,
        config_path: Option<PathBuf>,
        database: OpenedDatabase,
        wake: paxcore::Waker,
        deps: Deps,
        step: &mut dyn FnMut(&str),
    ) -> App {
        let Deps { core: start_core, sounds, questions } = deps;
        let OpenedDatabase { data, db, note, report, fatal, check: _ } = database;
        let mut config = config;
        let startup_error = fatal.is_some();
        edit_menu_captions();
        if let Some(n) = note {
            paxon::log::error(format_args!("{n}"));
        }
        let ask_language = config.general.language.is_empty() && !startup_error && questions;
        // no answer yet whether to look for new versions: asked after the language
        let ask_updates = config.general.update_check.is_none() && !startup_error && questions;
        // (the hourly check starts on the first Wake)
        let check_updates = config.general.update_check == Some(true);
        if report.is_some() || startup_error || ask_language || ask_updates || check_updates {
            // shown once the main window runs
            wake();
        }
        let folders = ext::Folders::new(&config.files, data.as_deref());
        if data.is_some()
            && let Err(e) = services::sounds::install_default_wavs(&folders.sounds)
        {
            paxon::log::error(format_args!("{}: {e}", folders.sounds.display()));
        }
        if data.is_some()
            && let Some(dir) = folders.sounds.parent()
            && let Err(e) = services::sounds::install_default_schemes(dir)
        {
            paxon::log::error(format_args!("{}: {e}", dir.display()));
        }
        // partial files of receptions untouched for 30 days go (beside the start)
        if data.is_some() {
            let dir = folders.incomplete.clone();
            std::thread::spawn(move || {
                transfer::tidy_incomplete(&dir, std::time::SystemTime::now())
            });
        }
        let shared =
            Arc::new(ext::Shared::new(db, ext::ExtSettings::new(&config, folders), sounds));
        if !startup_error {
            shared.play(SoundEvent::ProgramStart, None);
        }
        // the hints over the console text look up the station database
        actions::set_hint_db(shared.clone());
        let ext = Arc::new(AppExtensions::new(shared.clone()));
        step(i18n::tr!(i18n::main::INIT_CHANNELS));
        let settings = setup::core_settings(&config);
        let channels = settings.channels;
        let core = start_core(settings, ext.clone(), wake.clone());
        // shown from here on by `started`
        let splash = splash::Splash::Off;
        step(i18n::tr!(i18n::main::INIT_DEVICES));
        // the devices run as ports numbered as they are in the settings; a disabled one keeps
        // its number and its saved connections, and does not start
        let mut link_ports = BTreeSet::new();
        for no in 0..config.devices.len() {
            if startup_error {
                break;
            }
            if config.devices[no].disabled {
                continue;
            }
            let saved = std::mem::take(&mut config.devices[no].saved_connections);
            if start_device(&*core, &config, no, no as u32, &saved) {
                link_ports.insert(no as u32);
            }
        }
        let count = config.devices.len() as u32;
        App {
            core,
            wake,
            shared,
            config,
            config_path,
            saved: None,
            model: model::Model {
                channels: (0..=channels).map(channel::Channel::new).collect(),
                active: 1.min(channels),
                ports: ports::Ports::new(link_ports, count),
            },
            sounds_later: Vec::new(),
            data,
            buffer_failed: None,
            popup_console: None,
            splitter: None,
            ui: actions::Ui::new()
                .with_report(report)
                .with_fatal(fatal)
                .with_ask_language(ask_language)
                .with_ask_updates(ask_updates),
            startup_error,
            images: Default::default(),
            splash,
            drag_hover: None,
            dialogs: Default::default(),
        }
    }

    /// Ends the core, keeps the links in information transfer for the next start, saves the
    /// settings with the place of the main window (`main`: its form after it has closed).
    pub fn finish(mut self, main: Option<&Control>) {
        if self.startup_error {
            self.core.shutdown(false);
            return;
        }
        if let Some(m) = main {
            store_placement(m, &mut self.config.run.windows.main);
            self.save_text_buffers_of(m);
        }
        // (a disabled device keeps those it has: it did not run)
        for d in self.config.devices.iter_mut().filter(|d| !d.disabled) {
            d.saved_connections.clear();
        }
        let begun = std::time::Instant::now();
        devices::trace::step("Ende: Kern wird beendet");
        let events = self.core.shutdown(true);
        let ms = begun.elapsed().as_millis();
        devices::trace::step(&format!("Ende: Kern beendet nach {ms} ms"));
        for e in events {
            if let CoreEvent::LinksSaved(links) = e {
                for l in links {
                    let index = self.model.ports.device_index(l.port);
                    if let Some(d) = index.and_then(|i| self.config.devices.get_mut(i)) {
                        d.saved_connections.push(setup::saved_connection(&l));
                    }
                }
            }
        }
        self.shared.play(SoundEvent::ProgramEnd, None);
        // as in `persist`, written without the lock; a database only in memory cannot be saved
        let in_memory = {
            let db = self.shared.db();
            db.is_dirty() && db.path().is_none()
        };
        let saved = match in_memory {
            true => Err(std::io::Error::other("no file")),
            false => save_database(&self.shared),
        };
        if let Err(e) = saved {
            paxon::log::error(format_args!("{e}"));
        }
        self.config.run.state.dirty = false;
        if let Some(p) = &self.config_path
            && let Err(e) = self.config.save(p)
        {
            paxon::log::error(format_args!("{}: {e}", p.display()));
        }
        // the sounds still queued, the program-end sound last, for at most a few seconds
        let begun = std::time::Instant::now();
        self.shared.sounds.shutdown(services::sounds::SHUTDOWN_WAIT);
        let ms = begun.elapsed().as_millis();
        devices::trace::step(&format!("Ende: Klänge beendet nach {ms} ms"));
    }

    /// Writes what changed at once, so that a crash loses nothing: the settings file when the
    /// settings differ from those last written, the station database when it has changed.
    pub fn persist(&mut self) {
        if self.startup_error {
            return;
        }
        if let Some(p) = &self.config_path
            && self.saved.as_ref() != Some(&self.config)
        {
            match self.config.save(p) {
                Ok(()) => self.saved = Some(self.config.clone()),
                Err(e) => {
                    let what = format!("{}: {e}", p.display());
                    paxon::log::error(&what);
                    let text = i18n::tr!(i18n::main::SETTINGS_NOT_SAVED, &what);
                    if self.ui.warn_once("settings", text) {
                        (self.wake)();
                    }
                    // not again for every event; the next change tries again
                    self.saved = Some(self.config.clone());
                }
            }
        }
        // (a database only in memory, because its file could not be read, is not written)
        if let Err(e) = save_database(&self.shared) {
            paxon::log::error(&e);
            let text = i18n::tr!(i18n::main::DATABASE_NOT_SAVED, e.to_string());
            if self.ui.warn_once("database", text) {
                (self.wake)();
            }
        }
    }
}

/// Writes the station database if it has changed and has a file. The core thread uses the
/// database too: it is locked only while its contents are taken, not while the file is
/// written.
fn save_database(shared: &ext::Shared) -> std::io::Result<()> {
    let snapshot = shared.db().snapshot();
    let Some(s) = snapshot else { return Ok(()) };
    match s.write() {
        Ok(()) => {
            shared.db().saved(&s);
            Ok(())
        }
        Err(e) => {
            shared.db().original_kept(&s);
            Err(e)
        }
    }
}

/// The context menu of the edit controls in the language of the program (the widgets have
/// only that of a German Windows). Called in the thread of the windows.
pub(super) fn edit_menu_captions() {
    use i18n::edit_menu as t;
    use widgets::edit::MenuCommand as M;
    widgets::edit::set_menu_captions(&[
        (M::Undo, t::UNDO.text()),
        (M::Cut, t::CUT.text()),
        (M::Copy, t::COPY.text()),
        (M::Paste, t::PASTE.text()),
        (M::Delete, t::DELETE.text()),
        (M::SelectAll, t::SELECT_ALL.text()),
    ]);
}

/// Starts the device `index` of the settings as `port` of the core, with the
/// links kept at the last end of the program. Hostmode TNCs and FlexNet keep the links in the
/// device, the core only their channels. Returns whether it is such a link device.
pub(super) fn start_device(
    core: &dyn CoreLink,
    config: &Config,
    index: usize,
    port: u32,
    saved: &[config::SavedConnection],
) -> bool {
    let Some(d) = config.devices.get(index) else {
        return false;
    };
    let saved = saved.iter().map(|s| setup::saved_link(port, s)).collect();
    if let Some(spec) = setup::device_spec(&d.kind) {
        let params =
            setup::ax25_params(&d.kind).unwrap_or_else(|| ax25::Params::parse(spec.ax25_text()));
        core.send(Command::AddPort {
            port,
            transport: Box::new(DevicePort::new(spec)),
            params,
            saved,
        });
        false
    } else if let Some(spec) = setup::link_spec(&d.kind) {
        core.send(Command::AddLinkPort { port, params: spec.params(), open: spec.opener(), saved });
        true
    } else {
        false
    }
}
