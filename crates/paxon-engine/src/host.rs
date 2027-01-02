//! The core as a program of its own (`paxon-core`): from the settings file to the parts of the
//! core and its ports, and at the end the links kept back into the settings.

use std::path::{Path, PathBuf};

use config::Config;
use i18n::Language;
use paxcore::journal::JournalFolder;
use paxcore::{Command, CoreLink, Event, PortId};

use crate::core_link::CoreParts;
use crate::state::{ExtSettings, Folders};
use crate::{ext, setup};
use paxon_base::log;
use paxon_base::paths::{node_state_path, text_buffers};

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
///
/// The station database is checked (copied station by station) when the settings ask for it
/// or were last used by another version ([`needs_check`]); its file as it was read only. A
/// check that failed comes back as a message for the user.
pub fn prepare(config: &Config, config_path: &Path) -> Result<(CoreParts, Option<String>), String> {
    let lang = Language::from_code(&config.general.language)
        .or_else(|| setup::system_language().and_then(Language::from_code))
        .unwrap_or_default();
    i18n::set_language(lang);
    let data = config_path.parent().unwrap_or(Path::new("."));
    // the data of the earlier Paxon (Delphi) only for the settings in their usual place
    let usual = Config::default_path().as_deref() == Some(config_path);
    let delphi = usual.then(ext::delphi_database_path).flatten();
    let (mut db, note, report) =
        ext::open_station_database(Some(data), delphi.as_deref()).map_err(|e| e.message())?;
    // an imported or a damaged file (both with a note) has just been written anew
    let mut failed = None;
    if needs_check(config) && note.is_none() && db.has_file() {
        log::info("checking the station database");
        if let Err(e) = db.check_with(&mut |_, _| {}) {
            let file = db.path().map(|p| p.display().to_string()).unwrap_or_default();
            let text = format!("{}\r\r{e}", i18n::tr!(i18n::station_db::CHECK_INCOMPLETE, file));
            log::error(text.replace("\r\r", " "));
            failed = Some(text);
        }
    }
    for n in [note, report].into_iter().flatten() {
        log::info(n);
    }
    let folders = Folders::new(&config.files, Some(data));
    // partial files of receptions untouched for 30 days go (beside the start)
    let dir = folders.incomplete.clone();
    std::thread::spawn(move || transfer::tidy_incomplete(&dir, portable::time::SystemTime::now()));
    let settings = setup::core_settings(config);
    let ext = ExtSettings::new(config, folders);
    let legacy = usual.then(legacy_text_buffers).flatten();
    let journals = Some(journal_folder(data, legacy));
    let node_state = Some(node_state_path(config_path));
    let settings_file = Some(config_path.to_path_buf());
    let beacons = config.beacons.clone();
    let borrow = None;
    let parts =
        CoreParts { settings, db, ext, journals, beacons, node_state, settings_file, borrow };
    Ok((parts, failed))
}

/// Whether the station database is to be checked at the start: asked for, or the settings
/// were last used by another version (a window of this version that has not written them yet,
/// or a core alone).
pub fn needs_check(config: &Config) -> bool {
    let state = &config.run.state;
    state.force_database_check || state.last_version != paxon_base::version::PRODUCT
}

/// The check is done: noted in the settings written at the end.
pub fn checked(config: &mut Config) {
    config.run.state.force_database_check = false;
    config.run.state.last_version = paxon_base::version::PRODUCT.to_string();
}

/// Starts the devices of the settings as ports numbered as they are there, with the links
/// kept at the last end; a disabled one keeps its number and its links and does not start.
/// PaxNet comes last: it finds the ports it had among the others.
pub fn add_ports(core: &dyn CoreLink, config: &mut Config) {
    let mut devices: Vec<_> = config.devices.iter_mut().enumerate().collect();
    devices.sort_by_key(|(_, d)| matches!(d.kind, config::DeviceKind::Node(_)));
    for (no, d) in devices {
        if d.disabled {
            continue;
        }
        let port = PortId(no as u32);
        let saved = std::mem::take(&mut d.saved_connections);
        let saved = saved.iter().map(|s| setup::saved_link(port, s)).collect();
        core.send(Command::AddPort { port, device: d.kind.clone(), saved });
    }
}

/// The ports of the settings lent to another Paxon, numbered as [`add_ports`] does.
pub fn lent_ports(config: &Config) -> Vec<PortId> {
    let devices = config.devices.iter().enumerate().filter(|(_, d)| d.is_lent());
    devices.map(|(no, _)| PortId(no as u32)).collect()
}

/// The devices of the settings that are switched off, with their places.
pub fn disabled_devices(config: &Config) -> Vec<(u32, config::DeviceKind)> {
    let devices = config.devices.iter().enumerate().filter(|(_, d)| d.disabled);
    devices.map(|(no, d)| (no as u32, d.kind.clone())).collect()
}

/// The links the core kept at its end ([`Event::LinksSaved`] among `events`) into the
/// settings, for the next start. `numbers`: the port of each device of the settings (None:
/// the device's place, as [`add_ports`] numbered them).
pub fn keep_links(config: &mut Config, events: &[Event], numbers: Option<&[Option<PortId>]>) {
    for d in config.devices.iter_mut().filter(|d| !d.disabled) {
        d.saved_connections.clear();
    }
    let index = |port: PortId| match numbers {
        Some(n) => n.iter().position(|p| *p == Some(port)),
        None => Some(port.0 as usize),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The core checks its station database after another version or when asked, then notes
    /// that it has.
    #[test]
    fn the_station_database_is_checked_after_another_version() {
        let mut c = Config::default();
        c.run.state.last_version = "4.0.4033.0".into();
        assert!(needs_check(&c));
        checked(&mut c);
        assert!(!needs_check(&c));
        c.run.state.force_database_check = true;
        assert!(needs_check(&c));
        checked(&mut c);
        assert!(!needs_check(&c));
    }

    /// A station database file of the settings' folder is checked at the start of a core of
    /// another version than the settings last saw.
    #[test]
    fn the_core_checks_the_station_database_it_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("paxon.toml");
        let folder = dir.path().join("Database");
        portable::fs::create_dir_all(&folder).unwrap();
        let native = folder.join(stationdb::NATIVE_FILE);
        // as the program does not write it: the check writes it anew
        let written = "{ \"format\": \"paxon-stations\", \"version\": 1,\n  \"stations\": [ { \"call\": \"DL1ABC\" } ] }";
        portable::fs::write(&native, written).unwrap();
        let mut c = Config::default();
        // (the language the other tests of this program take: German)
        c.general.language = "de".into();
        checked(&mut c);
        let (parts, failed) = prepare(&c, &path).unwrap();
        assert!(parts.db.get("DL1ABC").is_some() && failed.is_none());
        assert_eq!(portable::fs::read_to_string(&native).unwrap(), written, "not checked");
        drop(parts);
        c.run.state.last_version = "4.0.4033.0".into();
        let (parts, failed) = prepare(&c, &path).unwrap();
        assert!(parts.db.get("DL1ABC").is_some() && failed.is_none());
        assert_eq!(portable::fs::read_to_string(&native).unwrap(), parts.db.to_json(), "checked");
    }
}
