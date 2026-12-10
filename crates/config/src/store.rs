//! The two files of the settings: `paxon.toml` with the settings, stable and readable by hand,
//! and `state.toml` next to it with what the program keeps for itself while it runs (window
//! placements, the lists of last used entries, the dirty flag and the version of the last
//! start, the connections kept over a restart). The program changes the state often (every
//! window move, every entry of a list); the settings only when the user changes them.
//!
//! In memory both are one [`Config`]; the run state is its `windows`, `history` and `state`
//! and the `saved_connections` of its devices ([`STATE_SECTIONS`]). Files of format 1 before
//! the split have the state in `paxon.toml`: it is read from there as long as there is no
//! `state.toml`, and the next save moves it there.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use toml::{Table, Value};

use crate::migrate::CURRENT_VERSION;
use crate::settings::*;
use crate::{Error, sync_dir};

/// Name of the file of the run state, next to the settings file.
pub const STATE_FILE_NAME: &str = "state.toml";

/// The sections of the run state, besides the `saved_connections` of every device.
pub const STATE_SECTIONS: [&str; 3] = ["windows", "history", "state"];

/// The file of the run state that belongs to the settings file `settings`: `state.toml` in
/// its folder.
pub fn state_path(settings: &Path) -> PathBuf {
    settings.with_file_name(STATE_FILE_NAME)
}

/// The settings without the run state, in the order of [`Config`].
#[derive(Serialize)]
struct SettingsFile<'a> {
    version: u32,
    general: &'a General,
    display: &'a Display,
    monitor: &'a Monitor,
    files: &'a Files,
    extended: &'a Extended,
    my_calls: &'a [MyCall],
    texts: &'a Texts,
    remote_commands: &'a std::collections::BTreeMap<String, bool>,
    sounds: &'a std::collections::BTreeMap<String, Sound>,
    /// The devices without their saved connections.
    devices: Vec<&'a DeviceKind>,
    templates: &'a Templates,
}

/// The run state.
#[derive(Serialize)]
struct StateFile<'a> {
    version: u32,
    windows: &'a Windows,
    history: &'a History,
    state: &'a State,
    /// The saved connections of the devices, an entry for every device of the settings in
    /// their order; none when no device has any.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    devices: Vec<DeviceState<'a>>,
}

/// The saved connections of a device, with its type: they are taken only for a device of the
/// same type at the same place.
#[derive(Serialize)]
struct DeviceState<'a> {
    #[serde(rename = "type")]
    kind: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    saved_connections: &'a [SavedConnection],
}

/// The `type` of a device as the files name it (`kiss`, `axudp`, ...).
fn type_name(kind: &DeviceKind) -> String {
    Value::try_from(kind)
        .ok()
        .and_then(|v| v.get("type").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default()
}

impl Config {
    /// The text of `paxon.toml`: the settings without the run state.
    pub fn settings_toml(&self) -> Result<String, Error> {
        let file = SettingsFile {
            version: CURRENT_VERSION,
            general: &self.general,
            display: &self.display,
            monitor: &self.monitor,
            files: &self.files,
            extended: &self.extended,
            my_calls: &self.my_calls,
            texts: &self.texts,
            remote_commands: &self.remote_commands,
            sounds: &self.sounds,
            devices: self.devices.iter().map(|d| &d.kind).collect(),
            templates: &self.templates,
        };
        let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
        Ok(format!("# Paxon settings\n\n{body}"))
    }

    /// The text of `state.toml`: the run state.
    pub fn state_toml(&self) -> Result<String, Error> {
        let mut devices: Vec<DeviceState> = self
            .devices
            .iter()
            .map(|d| DeviceState {
                kind: type_name(&d.kind),
                saved_connections: &d.saved_connections,
            })
            .collect();
        if devices.iter().all(|d| d.saved_connections.is_empty()) {
            devices.clear();
        }
        let file = StateFile {
            version: CURRENT_VERSION,
            windows: &self.windows,
            history: &self.history,
            state: &self.state,
            devices,
        };
        let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
        Ok(format!(
            "# Paxon run state (written by the program; the settings are in paxon.toml)\n\n{body}"
        ))
    }
}

/// Puts the run state of a state file (its table, in the current format) into the table of
/// the settings file, in place of what that has of it: the sections of [`STATE_SECTIONS`] and
/// the saved connections of each device. A device takes the saved connections of the entry
/// at its place in the state file only if the types are the same.
pub(crate) fn put_state(settings: &mut Table, mut state: Table) {
    for key in STATE_SECTIONS {
        settings.remove(key);
        if let Some(v) = state.remove(key) {
            settings.insert(key.to_string(), v);
        }
    }
    let saved = match state.remove("devices") {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    };
    let Some(Value::Array(devices)) = settings.get_mut("devices") else { return };
    for (i, device) in devices.iter_mut().enumerate() {
        let Some(device) = device.as_table_mut() else { continue };
        device.remove("saved_connections");
        let Some(entry) = saved.get(i).and_then(Value::as_table) else { continue };
        if entry.get("type") == device.get("type")
            && let Some(c) = entry.get("saved_connections")
        {
            device.insert("saved_connections".to_string(), c.clone());
        }
    }
}

/// Writes `text` to `path` atomically: into a temporary file next to it, then renamed over the
/// old one, so a crash leaves either the old or the new file. A file that has the text
/// already is left alone. True when written.
pub(crate) fn write_if_changed(path: &Path, text: &str) -> Result<bool, Error> {
    if fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(false);
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)?;
        sync_dir(path);
        Ok::<(), io::Error>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map(|()| true).map_err(Error::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FILE_NAME;

    /// A settings file of format 1 as the versions before `state.toml` wrote it: settings and
    /// run state in one file (the format 0 file of `paxon-format0.toml` written again).
    const FORMAT_1_WITH_STATE: &str = include_str!("../testdata/paxon-format1-with-state.toml");
    const FORMAT_0_FILE: &str = include_str!("../testdata/paxon-format0.toml");

    fn has_state(text: &str) -> bool {
        text.lines().any(|l| {
            let l = l.trim();
            STATE_SECTIONS.iter().any(|s| l == format!("[{s}]") || l.starts_with(&format!("[{s}.")))
                || l.starts_with("[[history.")
                || l.starts_with("[[devices.saved_connections]]")
        })
    }

    /// The run state of an earlier settings file is read from it as long as there is no
    /// state.toml; the next save moves it to state.toml, drops it from paxon.toml, and nothing
    /// is lost.
    #[test]
    fn the_state_moves_out_of_an_earlier_settings_file() {
        for (format, file) in [(1, FORMAT_1_WITH_STATE), (0, FORMAT_0_FILE)] {
            assert!(has_state(file), "format {format}: the test file has run state");
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(FILE_NAME);
            fs::write(&path, file).unwrap();
            let loaded = Config::load_tolerant(&path).unwrap();
            assert_eq!(loaded.warnings, [], "format {format}");
            assert_eq!(loaded.newer, None);
            let c = loaded.value;
            assert_eq!(c, Config::from_toml(file).unwrap(), "format {format}: read as before");
            // the run state is there
            assert_eq!(c.history.send_text_before, "s test@dl\r\n");
            assert_eq!(c.devices[0].saved_connections[0].channel, Some(2));
            assert_eq!(c.windows.main.input_height, 80);
            assert_eq!(c.state.last_version, "4.0.4003");
            assert!(!state_path(&path).exists());

            c.save(&path).unwrap();
            let settings = fs::read_to_string(&path).unwrap();
            let state = fs::read_to_string(state_path(&path)).unwrap();
            assert!(
                !has_state(&settings),
                "format {format}: paxon.toml without run state:\n{settings}"
            );
            assert!(!settings.contains("saved_connections"));
            assert!(settings.starts_with("# Paxon settings\n\nversion = 1\n"));
            assert!(state.contains("\nversion = 1\n"), "{state}");
            assert!(
                state.contains("[windows.main]") && state.contains("[[devices.saved_connections]]")
            );
            // read back as it was, strictly and tolerantly
            assert_eq!(Config::load(&path).unwrap(), c, "format {format}");
            let again = Config::load_tolerant(&path).unwrap();
            assert_eq!((again.value, again.warnings), (c.clone(), vec![]));
            // the run state alone changes state.toml alone
            let mut moved = c.clone();
            moved.windows.main.x = Some(17);
            moved.history.own_callsigns.insert(0, "DL1ABC".into());
            moved.save(&path).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), settings);
            assert_ne!(fs::read_to_string(state_path(&path)).unwrap(), state);
            assert_eq!(Config::load(&path).unwrap(), moved);
        }
    }

    #[test]
    fn the_settings_text_is_the_whole_text_without_the_run_state() {
        // a field added to Config must go into one of the two files
        let mut c = Config::from_toml(FORMAT_1_WITH_STATE).unwrap();
        c.devices.push(Device::new(DeviceKind::Flexnet));
        let mut whole: Table = toml::from_str(&c.to_toml().unwrap()).unwrap();
        let settings: Table = toml::from_str(&c.settings_toml().unwrap()).unwrap();
        let state: Table = toml::from_str(&c.state_toml().unwrap()).unwrap();
        for key in STATE_SECTIONS {
            assert!(!settings.contains_key(key));
            assert_eq!(state.get(key), whole.remove(key).as_ref(), "{key}");
        }
        let Some(Value::Array(devices)) = whole.get_mut("devices") else { panic!("devices") };
        for d in devices.iter_mut() {
            d.as_table_mut().unwrap().remove("saved_connections");
        }
        assert_eq!(settings, whole);
        // an entry for every device, with its type, the connections where there are any
        let Some(Value::Array(saved)) = state.get("devices") else { panic!("state devices") };
        let types: Vec<_> = saved.iter().map(|d| d["type"].as_str().unwrap()).collect();
        assert_eq!(types, ["kiss", "axudp", "flexnet", "hostmode_serial", "flexnet"]);
        assert!(saved[0].get("saved_connections").is_some());
        assert!(saved[1].get("saved_connections").is_none());
        // without saved connections no entries at all
        let mut c = Config::default();
        c.devices.push(Device::new(DeviceKind::Flexnet));
        let state: Table = toml::from_str(&c.state_toml().unwrap()).unwrap();
        assert!(!state.contains_key("devices"));
    }

    /// state.toml comes before what paxon.toml has of the run state; a device takes the saved
    /// connections at its place only if the type is the same.
    #[test]
    fn the_state_file_wins_and_belongs_to_devices_of_its_type() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, FORMAT_1_WITH_STATE).unwrap();
        let state = "version = 1\n[windows.main]\ninput_height = 99\n\n\
            [[devices]]\ntype = \"axudp\"\n[[devices.saved_connections]]\nhandle = 5\n\n\
            [[devices]]\ntype = \"axudp\"\n[[devices.saved_connections]]\nhandle = 6\n";
        fs::write(state_path(&path), state).unwrap();
        for c in [Config::load(&path).unwrap(), Config::load_tolerant(&path).unwrap().value] {
            assert_eq!(c.windows.main.input_height, 99);
            // a section state.toml does not have is the default, not the one of paxon.toml
            assert_eq!(c.history, History::default());
            assert_eq!(c.state, State::default());
            // device 1 is a KISS TNC: not the connections of an AXUDP device
            assert!(c.devices[0].saved_connections.is_empty());
            assert_eq!(c.devices[1].saved_connections.len(), 1);
            assert_eq!(c.devices[1].saved_connections[0].handle, 6);
            assert!(c.devices[2].saved_connections.is_empty());
        }
    }

    #[test]
    fn a_damaged_state_file_costs_the_state_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.general.channels = 7;
        c.windows.main.x = Some(3);
        c.save(&path).unwrap();
        fs::write(state_path(&path), "[windows.main\nx = ").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.general.channels, 7);
        assert_eq!(l.value.windows, Windows::default());
        assert_eq!(l.warnings.len(), 1);
        assert_eq!(l.warnings[0].section, STATE_FILE_NAME);
        // the strict reader takes all or nothing
        assert!(matches!(Config::load(&path), Err(Error::Parse(_))));
        // a value that cannot be read keeps its default and is named
        fs::write(state_path(&path), "version = 1\n[windows.main]\nx = \"left\"\ny = 4\n").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!((l.value.windows.main.x, l.value.windows.main.y), (None, Some(4)));
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
        assert_eq!(l.warnings[0].section, "windows.main.x");
    }

    /// The format of the state file counts as that of the settings file: a newer one is read as
    /// far as this program knows it, and the settings are not written over.
    #[test]
    fn a_newer_state_file_is_a_newer_format() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        Config::default().save(&path).unwrap();
        let newer = CURRENT_VERSION + 1;
        fs::write(state_path(&path), format!("version = {newer}\n[state]\nlast_version = \"9\"\n"))
            .unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.newer, Some(newer));
        assert_eq!(l.value.state.last_version, "9");
        assert!(matches!(Config::load(&path), Err(Error::Newer(v)) if v == newer));
    }

    #[test]
    fn an_unchanged_file_is_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.toml");
        assert!(write_if_changed(&path, "a = 1\n").unwrap());
        assert!(!write_if_changed(&path, "a = 1\n").unwrap());
        assert!(write_if_changed(&path, "a = 2\n").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = 2\n");
        let names: Vec<_> =
            fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["x.toml"]);
    }
}
