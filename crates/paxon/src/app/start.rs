//! Starting and ending the program: the window on its core (`paxon-core`, a process of its
//! own, on this computer or another), the end with the links the core keeps itself, and
//! writing what changed (`persist`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::setup;
use crate::specs;
use crate::state;
use config::Config;
use paxcore::{Command, CoreLink};
use services::sounds::{SoundEvent, Sounds};
use widgets::window::Context;

use crate::forms::main::id as main_win;

#[cfg(not(target_family = "wasm"))]
use super::main_window::store_placement;
use super::main_window::{apply_colors, fit_channel_controls, fit_console_rows};
use super::{App, Splash, actions, channel, images, model, ports, splash, stations, textbuffers};

/// What the program runs on besides its settings: the core and the sound output, whether the
/// questions of a first start (language, looking for new versions) are asked and whether it
/// reaches outside (the hourly look for new versions on GitHub, the machine's gpg). `main`
/// takes [`Deps::system`]; the tests a fake core, no sound, no questions, nothing outside.
pub struct Deps {
    pub core: Box<dyn CoreLink>,
    pub sounds: Sounds,
    pub questions: bool,
    pub outside: bool,
}

#[cfg(not(target_family = "wasm"))]
impl Deps {
    /// `core` (`paxon-core`, connected through [`crate::link`]), the system's sound output.
    pub fn system(core: Box<dyn CoreLink>) -> Deps {
        Deps { core, sounds: Sounds::new(), questions: true, outside: true }
    }
}

#[cfg(target_family = "wasm")]
impl Deps {
    /// A page: no core yet, the browser's sound, and no questions (it takes the browser's
    /// language and is always the newest version).
    pub fn page() -> Deps {
        let core = Box::new(super::page::NoCore);
        Deps { core, sounds: Sounds::new(), questions: false, outside: false }
    }
}

impl App {
    /// The start is done: the splash screen shown during it closes later.
    pub fn started(&mut self, cx: &mut Context, mut splash: Splash, wake: paxcore::Waker) {
        self.images.shown = images::shown(cx.fonts());
        self.fit_main_window(cx);
        let hints = actions::ConsoleHints(self.stations.clone());
        cx.set_console_hints(cx.form(), std::rc::Rc::new(hints));
        // (the consoles get their text from the core)
        self.load_inputs(cx, true);
        // the channel active at the last end, quietly
        let channel = self.config.run.windows.main.channel.map_or(1, |n| n as usize);
        if channel != self.model.active && channel <= self.model.channel_count() {
            self.switch_channel(cx, channel, false);
        }
        splash.ready(cx, true, wake);
        self.splash = splash;
    }

    /// The main window was built before the core was reached, with the settings of this
    /// computer: it gets the channels and the console rows of the core (on another computer
    /// they may be others; OE9MKV: ten channels there, eight here).
    fn fit_main_window(&mut self, cx: &mut Context) {
        let Some(id) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let Some(root) = cx.get(id) else { return };
        let channels = self.model.channel_count();
        fit_channel_controls(root, &self.config, channels, self.model.active, self.images.shown);
        fit_console_rows(root, &self.config, channels);
        apply_colors(root, &self.config);
        root.layout(fonts);
    }

    /// A message of the start that is not about the station database (a settings file that
    /// could not be read): shown in a message box once the main window runs.
    pub fn report_at_start(&mut self, text: String) {
        self.ui.add_report(text);
        (self.wake)();
    }

    /// Starts the program on the fake core of the tests.
    #[cfg(any(test, feature = "scenes"))]
    pub fn start(
        config: Config,
        config_path: Option<PathBuf>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> App {
        Self::start_with(
            config,
            config_path,
            std::sync::Arc::new(wake),
            super::fake_core::deps(),
            &mut |_| {},
        )
    }

    /// The start on the core: the window's part of the settings, the sounds, the channels and
    /// the ports of the configured devices (the core has started them itself).
    pub fn start_with(
        mut config: Config,
        config_path: Option<PathBuf>,
        wake: paxcore::Waker,
        deps: Deps,
        step: &mut dyn FnMut(&str),
    ) -> App {
        let Deps { core, sounds, questions, outside } = deps;
        // the data of the program next to the settings file
        let data = config_path.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        // on macOS an unset locale takes the formats of the program's language
        locale::set_fallback(|| match i18n::language() {
            i18n::Language::German => "de_DE",
            i18n::Language::English => "en_US",
            i18n::Language::French => "fr_FR",
            i18n::Language::Spanish => "es_ES",
            i18n::Language::Italian => "it_IT",
            i18n::Language::Portuguese => "pt_PT",
            i18n::Language::Dutch => "nl_NL",
        });
        edit_menu_captions();
        let ask_language = config.general.language.is_empty() && questions;
        // no answer yet whether to look for new versions: a band in the main window asks
        let ask_updates = config.general.update_check.is_none() && questions;
        // (the hourly check starts on the first Wake)
        let check_updates = config.general.update_check == Some(true);
        if ask_language || ask_updates || check_updates {
            // shown once the main window runs
            wake();
        }
        let folders = state::Folders::new(&config.files, data.as_deref());
        if data.is_some()
            && let Err(e) = services::sounds::install_default_wavs(&folders.sounds)
        {
            crate::log::error(format_args!("{}: {e}", folders.sounds.display()));
        }
        if data.is_some()
            && let Some(dir) = folders.sounds.parent()
            && let Err(e) = services::sounds::install_default_schemes(dir)
        {
            crate::log::error(format_args!("{}: {e}", dir.display()));
        }
        {
            let none = stationdb::Repository::default();
            let src =
                state::SoundSource { db: &none, sounds: &config.sounds, folder: &folders.sounds };
            sounds.play_event(SoundEvent::ProgramStart, None, &src);
        }
        // the copy of the station database, filled by the core's first events; the hints over
        // the console text look it up (`started`)
        let stations = stations::StationCopy::default();
        step(i18n::tr!(i18n::main::INIT_CHANNELS));
        let channels = setup::core_settings(&config).channels;
        // the core has started its devices with their links, and keeps them; those with links
        // in the device are known by their kind (a disabled one keeps its number and does not
        // start)
        let link_ports: BTreeSet<paxcore::PortId> = (config.devices.iter().enumerate())
            .filter(|(_, d)| !d.disabled && specs::is_link(&d.kind))
            .map(|(no, _)| paxcore::PortId(no as u32))
            .collect();
        let splash = splash::Splash::Off;
        let count = config.devices.len() as u32;
        let core_choice = config_path.as_deref().map(crate::link::CoreChoice::load);
        // the input lines and the last connects of a core on another computer are its own
        let link = core.link_state();
        let remote = link.as_ref().is_some_and(|l| !l.local);
        let place = core_choice.as_ref().filter(|_| remote).map(crate::link::CoreChoice::place);
        let inputs = data.as_deref().map(|d| textbuffers::input_folder(d, place.as_deref()));
        // (a page has no core yet)
        if link.is_some() {
            config.run.history.go_to_core(place.as_deref().unwrap_or_default());
        }
        let dialogs = super::dialogs::Dialogs {
            columns: config.run.windows.columns.clone(),
            ..Default::default()
        };
        let mut app = App {
            core,
            wake,
            sounds,
            stations,
            own_station_changes: Default::default(),
            config,
            config_path,
            saved: None,
            model: model::Model {
                channels: (0..=channels).map(channel::Channel::new).collect(),
                active: 1.min(channels),
                ports: ports::Ports::new(link_ports, count),
            },
            sounds_later: Vec::new(),
            core_settings_told: None,
            devices_changed: None,
            given: Vec::new(),
            numbers_sent: false,
            core_folders: None,
            journals: Default::default(),
            core_base: None,
            data,
            inputs,
            switching: None,
            popup_console: None,
            splitter: None,
            ui: actions::Ui::new()
                .with_ask_language(ask_language)
                .with_updates(ask_updates, outside)
                .with_gpg(outside)
                .with_core_choice(core_choice),
            images: Default::default(),
            splash,
            drag_hover: None,
            last_request: 0,
            link: None,
            files: Default::default(),
            core_ended: false,
            exit_answered: false,
            dialogs,
        };
        // the state of the core and the text of the consoles
        app.request_state();
        app
    }

    /// Leaves the core (it keeps the links in information transfer itself, and ends if no other
    /// window is on it and its settings do not keep it running), saves the window's settings
    /// with the place of the main window (`main`: its form after it has closed). A page does not
    /// end in an orderly way: what it keeps it writes as it changes.
    #[cfg(not(target_family = "wasm"))]
    pub fn finish(mut self, main: Option<&widgets::Control>) {
        if let Some(m) = main {
            store_placement(m, &mut self.config.run.windows.main);
            self.save_input_lines_of(m);
        }
        self.config.run.windows.main.channel = Some(self.model.active as u32);
        let begun = portable::time::Instant::now();
        devices::trace::step("Ende: Kern wird beendet");
        let events = self.core.shutdown(true);
        let ms = begun.elapsed().as_millis();
        devices::trace::step(&format!("Ende: Kern beendet nach {ms} ms"));
        // the setup replaces the core of this computer too, which may go on running (it is
        // not this window's, or is to run without one)
        if cfg!(windows)
            && self.ui.updates.installing
            && let Some(p) = &self.config_path
            && let Err(e) = paxon_link::aside::step_aside(p)
        {
            crate::log::error(format_args!("the core for the update: {e}"));
        }
        // the core goes on in the version before the packages just installed: the new one in
        // its place
        if self.ui.updates.packages_installed
            && let Some(p) = &self.config_path
        {
            crate::packages::renew_core(p);
        }
        for e in events {
            // the core has written the station database at its end
            if let paxcore::Event::StationsNotSaved { error: e } = e {
                crate::log::error(format_args!("{e}"));
            }
        }
        {
            // (the core is gone: `play_sound` cannot be called)
            let db = self.stations.borrow();
            let folder = state::Folders::new(&self.config.files, self.data.as_deref()).sounds;
            let src = state::SoundSource { db: &db, sounds: &self.config.sounds, folder: &folder };
            self.sounds.play_event(SoundEvent::ProgramEnd, None, &src);
        }
        self.config.run.state.dirty = false;
        // the window writes its own files only (the core's settings went to it as they
        // changed, `persist`)
        if let Some(p) = &self.config_path
            && let Err(e) = self.config.save_client(p)
        {
            crate::log::error(format_args!("{}: {e}", p.display()));
        }
        // the sounds still queued, the program-end sound last, for at most a few seconds
        let begun = portable::time::Instant::now();
        self.sounds.shutdown(services::sounds::SHUTDOWN_WAIT);
        let ms = begun.elapsed().as_millis();
        devices::trace::step(&format!("Ende: Klänge beendet nach {ms} ms"));
    }

    /// Writes what changed at once, so that a crash loses nothing: the settings files when the
    /// settings differ from those last written (the core writes the station database). The
    /// window writes its own files; the core's settings, if they have changed, go to the core,
    /// which writes them ([`Command::PutCoreSettings`]).
    pub fn persist(&mut self) {
        let mut given = false;
        // (the core keeps the ports of the devices with the settings that come after them)
        let numbers_sent = std::mem::take(&mut self.numbers_sent) && self.core_base.is_some();
        if let Some(p) = &self.config_path
            && (self.saved.as_ref() != Some(&self.config) || numbers_sent)
        {
            let core = self.config.settings_toml().ok();
            // before the first write there is nothing to compare with: the settings of the
            // start are no change (a core on another computer tells its own a while later)
            if let Some(saved) = &self.saved
                && (saved.settings_toml().ok() != core || numbers_sent)
                && let Some(settings) = core
            {
                // made from the settings last told by the core; never without them (the
                // window's own file would replace the core's)
                match self.core_base {
                    Some(base) => {
                        self.core_base = Some(config::revision(&settings));
                        let put = Command::PutCoreSettings { settings, base: Some(base) };
                        if !self.core.send(put) {
                            // (CC-16)
                            let text = i18n::main::CORE_CHANGE_LOST.text().to_string();
                            self.ui.add_report(text);
                            (self.wake)();
                        } else {
                            given = true;
                        }
                    }
                    None => {
                        crate::log::error("core settings changed before the core told them");
                        let text = i18n::tr!(i18n::main::CORE_SETTINGS_UNKNOWN).to_string();
                        if self.ui.warn_once("core settings", text) {
                            (self.wake)();
                        }
                    }
                }
            }
            match self.config.save_client(p) {
                Ok(()) => self.saved = Some(self.config.clone()),
                Err(e) => {
                    let what = format!("{}: {e}", p.display());
                    crate::log::error(&what);
                    let text = i18n::tr!(i18n::main::SETTINGS_NOT_SAVED, &what);
                    if self.ui.warn_once("settings", text) {
                        (self.wake)();
                    }
                    // not again for every event; the next change tries again
                    self.saved = Some(self.config.clone());
                }
            }
        }
        if given {
            self.settings_given();
        }
    }

    /// The core could not write the station database: told once, logged each time.
    pub(super) fn stations_not_saved(&mut self, e: &str) {
        crate::log::error(e);
        let text = i18n::tr!(i18n::main::DATABASE_NOT_SAVED, e);
        if self.ui.warn_once("database", text) {
            (self.wake)();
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
    port: paxcore::PortId,
    saved: &[config::SavedConnection],
) -> bool {
    let Some(d) = config.devices.get(index) else {
        return false;
    };
    let saved = saved.iter().map(|s| setup::saved_link(port, s)).collect();
    core.send(Command::AddPort { port, device: d.kind.clone(), saved });
    specs::is_link(&d.kind)
}
