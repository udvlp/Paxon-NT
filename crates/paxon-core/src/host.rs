//! The core as a program of its own (`paxon-core`): from the settings file to the parts of the
//! core and its ports, and at the end the links kept back into the settings.

use std::path::{Path, PathBuf};

use config::Config;
use i18n::Language;
use paxcore::journal::JournalFolder;
use paxcore::{Command, CoreLink, Event};

use crate::core_link::CoreParts;
use crate::{ext, log, setup};

/// The folder of the journals and the input lines in the program's data folder.
pub fn text_buffers(data: &Path) -> PathBuf {
    data.join("Text Buffers")
}

/// Where the core keeps the journals of the consoles: in the data folder `data`; `legacy`:
/// the buffers of the earlier Paxon, taken over at the first start.
pub fn journal_folder(data: &Path, legacy: Option<PathBuf>) -> JournalFolder {
    JournalFolder { dir: text_buffers(data), legacy }
}

/// Where the earlier Paxon keeps its console buffers: `Ulf Haueisen\Paxon\Text Buffers` in
/// the roaming application data. Windows only.
pub fn legacy_text_buffers() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    dirs::config_dir().map(|d| d.join("Ulf Haueisen").join("Paxon").join("Text Buffers"))
}

/// The parts of the core for the settings `config` read from `config_path`: the station
/// database next to it, the folders, the journals. The language of the texts sent to stations
/// is that of the settings. Err: why the core cannot start (the station database).
pub fn prepare(config: &Config, config_path: &Path) -> Result<CoreParts, String> {
    let lang = Language::from_code(&config.general.language)
        .or_else(|| setup::system_language().and_then(Language::from_code))
        .unwrap_or_default();
    i18n::set_language(lang);
    let data = config_path.parent().unwrap_or(Path::new("."));
    // the data of the earlier Paxon (Delphi) only for the settings in their usual place
    let usual = Config::default_path().as_deref() == Some(config_path);
    let delphi = usual.then(ext::delphi_database_path).flatten();
    let (db, note, report) =
        ext::open_station_database(Some(data), delphi.as_deref()).map_err(|e| e.message())?;
    for n in [note, report].into_iter().flatten() {
        log::info(n);
    }
    let folders = ext::Folders::new(&config.files, Some(data));
    // partial files of receptions untouched for 30 days go (beside the start)
    let dir = folders.incomplete.clone();
    std::thread::spawn(move || transfer::tidy_incomplete(&dir, std::time::SystemTime::now()));
    let settings = setup::core_settings(config);
    let ext = ext::ExtSettings::new(config, folders);
    let legacy = usual.then(legacy_text_buffers).flatten();
    Ok(CoreParts { settings, db, ext, journals: Some(journal_folder(data, legacy)) })
}

/// Starts the devices of the settings as ports numbered as they are there, with the links
/// kept at the last end; a disabled one keeps its number and its links and does not start.
pub fn add_ports(core: &dyn CoreLink, config: &mut Config) {
    for (no, d) in config.devices.iter_mut().enumerate() {
        if d.disabled {
            continue;
        }
        let port = no as u32;
        let saved = std::mem::take(&mut d.saved_connections);
        let saved = saved.iter().map(|s| setup::saved_link(port, s)).collect();
        core.send(Command::AddPort { port, device: d.kind.clone(), saved });
    }
}

/// The links the core kept at its end ([`Event::LinksSaved`] among `events`) into the
/// settings, for the next start. `numbers`: the port of each device of the settings (None:
/// the device's place, as [`add_ports`] numbered them).
pub fn keep_links(config: &mut Config, events: &[Event], numbers: Option<&[Option<u32>]>) {
    for d in config.devices.iter_mut().filter(|d| !d.disabled) {
        d.saved_connections.clear();
    }
    let index = |port: u32| match numbers {
        Some(n) => n.iter().position(|p| *p == Some(port)),
        None => Some(port as usize),
    };
    for e in events {
        match e {
            Event::LinksSaved { links } => {
                for l in links {
                    if let Some(d) = index(l.port).and_then(|i| config.devices.get_mut(i)) {
                        d.saved_connections.push(setup::saved_connection(l));
                    }
                }
            }
            Event::StationsNotSaved { error } => log::error(error),
            _ => {}
        }
    }
}
