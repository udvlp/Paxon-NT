//! The two files of the settings: `paxon.toml` with the settings, stable and readable by hand,
//! and `state.toml` next to it with what the program keeps for itself while it runs (window
//! placements, the lists of last used entries, the dirty flag and the version of the last
//! start, the connections kept over a restart). The program changes the state often (every
//! window move, every entry of a list); the settings only when the user changes them.
//!
//! In memory the run state is the [`RunState`] of a [`Config`] (`config.run`: `windows`,
//! `history`, `state`, [`STATE_SECTIONS`]) and the `saved_connections` of its devices, which
//! go with their device. Files of format 1 before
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

/// Name of the file of the run state next to `paxon.toml` ([`crate::FILE_NAME`]).
pub const STATE_FILE_NAME: &str = "state.toml";

/// The sections of the run state, besides the `saved_connections` of every device.
pub const STATE_SECTIONS: [&str; 3] = ["windows", "history", "state"];

/// The file of the run state that belongs to the settings file `settings`, in its folder:
/// `state.toml` for `paxon.toml`, `<stem>.state.toml` for any other `<stem>.toml`, and
/// `<name>.state.toml` for a file not named `.toml`. So every settings file has a state of
/// its own: another one in the same folder (`--config test.toml`) does not share it, and a
/// copy such as `paxon.toml.bak` or `paxon.toml.broken` has none (it is read with the run
/// state it holds itself, if any) instead of the live one of `paxon.toml`.
pub fn state_path(settings: &Path) -> PathBuf {
    let name = settings.file_name().unwrap_or_default();
    // (where file names do not tell case apart, neither does this)
    let same = |a: &std::ffi::OsStr, b: &str| {
        if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
    };
    if same(name, crate::FILE_NAME) {
        return settings.with_file_name(STATE_FILE_NAME);
    }
    let mut state = match (settings.file_stem(), settings.extension()) {
        (Some(stem), Some(ext)) if same(ext, "toml") => stem.to_owned(),
        _ => name.to_owned(),
    };
    state.push(".state.toml");
    settings.with_file_name(state)
}

/// The name of the state file of `settings` ([`state_path`]), as warnings name it.
pub fn state_file_name(settings: &Path) -> String {
    state_path(settings).file_name().unwrap_or_default().to_string_lossy().into_owned()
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
    devices: Vec<DeviceSettings<'a>>,
    templates: &'a Templates,
}

/// A device of the settings file: its settings, without the saved connections.
#[derive(Serialize)]
struct DeviceSettings<'a> {
    #[serde(flatten)]
    kind: &'a DeviceKind,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    disabled: bool,
}

/// Settings and run state in one file, in the order of the files before the state file.
#[derive(Serialize)]
struct WholeFile<'a> {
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
    devices: &'a [Device],
    windows: &'a Windows,
    history: &'a History,
    templates: &'a Templates,
    state: &'a State,
}

/// The text of [`Config::to_toml`].
pub(crate) fn whole_toml(c: &Config) -> Result<String, Error> {
    let file = WholeFile {
        version: c.version,
        general: &c.general,
        display: &c.display,
        monitor: &c.monitor,
        files: &c.files,
        extended: &c.extended,
        my_calls: &c.my_calls,
        texts: &c.texts,
        remote_commands: &c.remote_commands,
        sounds: &c.sounds,
        devices: &c.devices,
        windows: &c.run.windows,
        history: &c.run.history,
        templates: &c.templates,
        state: &c.run.state,
    };
    let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
    Ok(format!("# Paxon settings\n\n{body}"))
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

/// The saved connections of a device, with its type and what tells it from the other devices
/// of that type ([`device_id`]): they are taken only for a device of the same type and id
/// ([`put_state`]).
#[derive(Serialize)]
struct DeviceState<'a> {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    saved_connections: &'a [SavedConnection],
}

/// What tells a device from the others of its type, as far as the settings have it: the
/// serial port (with the port of a multi-port KISS TNC, the TNC of a 6PACK ring but the
/// first), the other station and both UDP ports; empty for the FlexNet kernel. Of the values as
/// they are used ([`DeviceKind::normalize`]), so that a value the program corrects does not
/// make another device of it.
fn device_id(kind: &DeviceKind) -> String {
    let mut kind = kind.clone();
    kind.normalize();
    match &kind {
        DeviceKind::Kiss(t) => format!("{}#{}", t.port, t.kiss_port),
        DeviceKind::Sixpack(t) if t.kiss_port > 0 => format!("{}#{}", t.port, t.kiss_port),
        DeviceKind::Sixpack(t) | DeviceKind::Aatis(t) => t.port.clone(),
        DeviceKind::Pr430(p) => p.port.clone(),
        DeviceKind::Direwolf(d) => format!("{}:{}#{}", d.host, d.port, d.kiss_port),
        DeviceKind::Axudp(a) => format!("{}:{}/{}", a.host, a.remote_port, a.local_port),
        DeviceKind::HostmodeSerial(h) => h.port.clone(),
        DeviceKind::Kernel(k) => k.interface.clone(),
        DeviceKind::Soundmodem(s) => s.input.clone(),
        DeviceKind::Flexnet => String::new(),
    }
}

/// [`device_id`] of a device of the settings file; None if the device cannot be read.
fn table_device_id(device: &Table) -> Option<String> {
    let kind: DeviceKind = Value::Table(device.clone()).try_into().ok()?;
    Some(device_id(&kind))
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
            devices: self
                .devices
                .iter()
                .map(|d| DeviceSettings { kind: &d.kind, disabled: d.disabled })
                .collect(),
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
                id: device_id(&d.kind),
                saved_connections: &d.saved_connections,
            })
            .collect();
        if devices.iter().all(|d| d.saved_connections.is_empty()) {
            devices.clear();
        }
        let file = StateFile {
            version: CURRENT_VERSION,
            windows: &self.run.windows,
            history: &self.run.history,
            state: &self.run.state,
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
/// the saved connections of each device.
///
/// A device takes the saved connections of the entry of the same type and id
/// ([`device_id`]): the one at its place if that fits, else the first other one no device has
/// taken. So the connections stay with their device when the two files do not have the same
/// devices (the program ended after writing the state file, before the settings file, with a
/// device removed). A state file without ids (written before there were any), or a device
/// that cannot be read, goes by the place alone: the entry at the device's place, if the
/// types are the same.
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
    let with_ids = saved.iter().any(|e| e.get("id").is_some());
    let mut taken = vec![false; saved.len()];
    let Some(Value::Array(devices)) = settings.get_mut("devices") else { return };
    for (i, device) in devices.iter_mut().enumerate() {
        let Some(device) = device.as_table_mut() else { continue };
        device.remove("saved_connections");
        let kind = device.get("type").cloned();
        let id = if with_ids { table_device_id(device) } else { None };
        let fits = |j: usize| {
            let Some(e) = saved.get(j).and_then(Value::as_table) else { return false };
            !taken[j]
                && e.get("type") == kind.as_ref()
                && id.as_deref().is_none_or(|id| e.get("id").and_then(Value::as_str) == Some(id))
        };
        let found = match &id {
            Some(_) => std::iter::once(i).chain(0..saved.len()).find(|&j| fits(j)),
            None => Some(i).filter(|&j| fits(j)),
        };
        let Some(j) = found else { continue };
        taken[j] = true;
        if let Some(c) = saved[j].get("saved_connections") {
            device.insert("saved_connections".to_string(), c.clone());
        }
    }
}

/// Writes `text` to `path` atomically: into a temporary file next to it, then renamed over the
/// old one, so a crash leaves either the old or the new file. A file that has the text
/// already is left alone. True when written. A symbolic link stays one: the file it points to
/// is replaced (and keeps its rights on Unix).
pub(crate) fn write_if_changed(path: &Path, text: &str) -> Result<bool, Error> {
    if fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(false);
    }
    let target;
    let path = if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        target = fs::canonicalize(path)?;
        target.as_path()
    } else {
        path
    };
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        // the rights of the file it replaces (one the user made private stays so)
        #[cfg(unix)]
        if let Ok(m) = fs::metadata(path) {
            f.set_permissions(m.permissions())?;
        }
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
            assert_eq!(c.run.history.send_text_before, "s test@dl\r\n");
            assert_eq!(c.devices[0].saved_connections[0].channel, Some(2));
            assert_eq!(c.run.windows.main.input_height, 80);
            assert_eq!(c.run.state.last_version, "4.0.4003");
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
            moved.run.windows.main.x = Some(17);
            moved.run.history.own_callsigns.insert(0, "DL9XYZ".into());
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
            assert_eq!(c.run.windows.main.input_height, 99);
            // a section state.toml does not have is the default, not the one of paxon.toml
            assert_eq!(c.run.history, History::default());
            assert_eq!(c.run.state, State::default());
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
        c.run.windows.main.x = Some(3);
        c.save(&path).unwrap();
        fs::write(state_path(&path), "[windows.main\nx = ").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.general.channels, 7);
        assert_eq!(l.value.run.windows, Windows::default());
        assert_eq!(l.warnings.len(), 1);
        assert_eq!(l.warnings[0].section, STATE_FILE_NAME);
        // the strict reader takes all or nothing
        assert!(matches!(Config::load(&path), Err(Error::Parse(_))));
        // a value that cannot be read keeps its default and is named
        fs::write(state_path(&path), "version = 1\n[windows.main]\nx = \"left\"\ny = 4\n").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!((l.value.run.windows.main.x, l.value.run.windows.main.y), (None, Some(4)));
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
        assert_eq!(l.warnings[0].section, "windows.main.x");
    }

    /// Window positions keep the display scale they were stored at (WI-8); a state file
    /// written before has none, which leaves the scale to the monitors.
    #[test]
    fn window_positions_keep_their_scale() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.run.windows.main.x = Some(-1200);
        c.run.windows.main.y = Some(40);
        c.run.windows.main.dpi = Some(144);
        c.run.windows.device_status = Position { x: Some(5), y: Some(6), dpi: Some(120) };
        c.save(&path).unwrap();
        let state = fs::read_to_string(state_path(&path)).unwrap();
        assert!(state.contains("dpi = 144"), "{state}");
        let l = Config::load(&path).unwrap();
        assert_eq!(l.run.windows, c.run.windows);
        // an older state file: positions without a scale
        let old = "version = 1\n[windows.main]\nx = 10\ny = 20\nwidth = 800\nheight = 600\n\
                   [windows.device_status]\nx = 1\ny = 2\n";
        fs::write(state_path(&path), old).unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.warnings, vec![]);
        let w = &l.value.run.windows;
        assert_eq!((w.main.x, w.main.y, w.main.dpi), (Some(10), Some(20), None));
        assert_eq!(w.device_status, Position { x: Some(1), y: Some(2), dpi: None });
        // and none is not written
        let mut c = l.value;
        c.save(&path).unwrap();
        assert!(!fs::read_to_string(state_path(&path)).unwrap().contains("dpi"));
        c.run.windows.main.dpi = Some(96);
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap().run.windows.main.dpi, Some(96));
    }

    /// A state file that cannot be read at all (here: no UTF-8; also no access or locked by
    /// another program) is a warning about the state file for the tolerant reader, which reads
    /// the settings all the same; it is no error of the settings file.
    #[test]
    fn an_unreadable_state_file_is_a_warning_about_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.general.channels = 7;
        c.run.windows.main.x = Some(3);
        c.save(&path).unwrap();
        fs::write(state_path(&path), b"version = 1\n[windows.main]\nx = \"\xe4\"\n").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.general.channels, 7);
        assert_eq!(l.value.run.windows, Windows::default());
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
        assert_eq!(l.warnings[0].section, STATE_FILE_NAME);
        assert_eq!(l.newer, None);
        // the strict reader takes all or nothing
        assert!(matches!(Config::load(&path), Err(Error::Io(_))));
        // a folder in place of the file cannot be read either
        fs::remove_file(state_path(&path)).unwrap();
        fs::create_dir(state_path(&path)).unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.general.channels, 7);
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
        assert_eq!(l.warnings[0].section, STATE_FILE_NAME);
    }

    #[test]
    fn every_settings_file_has_a_state_file_of_its_own() {
        let dir = Path::new("cfg");
        let state = |name: &str| state_path(&dir.join(name));
        assert_eq!(state("paxon.toml"), dir.join("state.toml"));
        assert_eq!(state("test.toml"), dir.join("test.state.toml"));
        assert_eq!(state("paxon.toml.bak"), dir.join("paxon.toml.bak.state.toml"));
        assert_eq!(state("paxon.toml.1.broken"), dir.join("paxon.toml.1.broken.state.toml"));
        assert_eq!(state("settings"), dir.join("settings.state.toml"));
        assert_eq!(state_file_name(&dir.join("test.toml")), "test.state.toml");
        if cfg!(windows) {
            assert_eq!(state("Paxon.TOML"), dir.join("state.toml"));
        }

        // another settings file in the folder of paxon.toml does not share its state, and a
        // copy of paxon.toml does not read the live state of the original
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.run.windows.main.x = Some(11);
        c.save(&main).unwrap();
        let test = dir.path().join("test.toml");
        let mut t = Config::default();
        t.run.windows.main.x = Some(22);
        t.save(&test).unwrap();
        assert!(dir.path().join("test.state.toml").is_file());
        assert_eq!(Config::load(&main).unwrap().run.windows.main.x, Some(11));
        assert_eq!(Config::load(&test).unwrap().run.windows.main.x, Some(22));
        let bak = dir.path().join("paxon.toml.bak");
        fs::copy(&main, &bak).unwrap();
        let l = Config::load_tolerant(&bak).unwrap();
        assert_eq!((l.value.run.windows.main.x, l.warnings), (None, vec![]));
        // a copy that has the run state inside (written before the state file) keeps it
        fs::write(&bak, FORMAT_1_WITH_STATE).unwrap();
        assert_eq!(Config::load(&bak).unwrap().run.state.last_version, "4.0.4003");
    }

    /// The saved connections stay with their device when the state file was written for
    /// other devices than the settings file has: the program ended between writing the state
    /// file and the settings file, after a device was removed.
    #[test]
    fn saved_connections_follow_their_device() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let axudp = |host: &str| {
            Device::new(DeviceKind::Axudp(AxudpSettings {
                host: host.into(),
                ..Default::default()
            }))
        };
        let connection = |handle| SavedConnection { handle, ..Default::default() };
        let devices = vec![axudp("a.example"), axudp("b.example"), axudp("c.example")];
        let mut before = Config { devices, ..Config::default() };
        before.devices[0].saved_connections.push(connection(1));
        before.devices[1].saved_connections.push(connection(2));
        before.save(&path).unwrap();
        // the first device removed: only the state file is written
        let mut after = before.clone();
        after.devices.remove(0);
        write_if_changed(&state_path(&path), &after.state_toml().unwrap()).unwrap();
        let c = Config::load(&path).unwrap();
        assert_eq!(c.devices.len(), 3);
        assert!(c.devices[0].saved_connections.is_empty(), "not those of b.example");
        assert_eq!(c.devices[1].saved_connections, [connection(2)]);
        assert!(c.devices[2].saved_connections.is_empty());
        // both files written: as saved
        after.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), after);
        // two devices alike take the entries in their order
        let devices = vec![axudp("a.example"), axudp("a.example")];
        let mut twins = Config { devices, ..Config::default() };
        twins.devices[1].saved_connections.push(connection(7));
        twins.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), twins);
    }

    /// A switched-off device is written as `disabled = true` into the settings file, not into
    /// the state file, and keeps its saved connections; an active one has no such line, and a
    /// device of an earlier file without it is active.
    #[test]
    fn a_disabled_device_is_kept_as_such() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let kiss = |port: &str| {
            Device::new(DeviceKind::Kiss(TncSettings { port: port.into(), ..Default::default() }))
        };
        let mut c = Config {
            devices: vec![kiss("COM3"), kiss("COM3"), Device::new(DeviceKind::Flexnet)],
            ..Config::default()
        };
        c.devices[0].disabled = true;
        c.devices[2].disabled = true;
        c.devices[0].saved_connections.push(SavedConnection { handle: 4, ..Default::default() });
        c.devices[2].saved_connections.push(SavedConnection { handle: 5, ..Default::default() });
        c.save(&path).unwrap();
        let settings = fs::read_to_string(&path).unwrap();
        assert_eq!(settings.matches("disabled = true").count(), 2, "{settings}");
        assert!(!settings.contains("disabled = false"), "{settings}");
        assert!(!fs::read_to_string(state_path(&path)).unwrap().contains("disabled"));
        assert_eq!(Config::load(&path).unwrap(), c);
        let old = "version = 1\n\n[[devices]]\ntype = \"kiss\"\nport = \"COM3\"\n";
        assert!(!Config::from_toml(old).unwrap().devices[0].disabled);
    }

    /// The name of an AXUDP device is written only when it has one.
    #[test]
    fn an_axudp_name_is_written_when_set() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let axudp = |name: &str| {
            Device::new(DeviceKind::Axudp(AxudpSettings {
                host: "db0xyz.de".into(),
                name: name.into(),
                ..Default::default()
            }))
        };
        let c = Config { devices: vec![axudp("DB0XYZ"), axudp("")], ..Config::default() };
        c.save(&path).unwrap();
        let settings = fs::read_to_string(&path).unwrap();
        assert_eq!(settings.matches("name = \"DB0XYZ\"").count(), 1, "{settings}");
        assert!(!settings.contains("name = \"\""), "{settings}");
        assert_eq!(Config::load(&path).unwrap(), c);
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
        assert_eq!(l.value.run.state.last_version, "9");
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

    /// A settings file that is a symbolic link stays one, and the file keeps its rights.
    #[cfg(unix)]
    #[test]
    fn a_linked_file_stays_linked() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.toml");
        let link = dir.path().join("paxon.toml");
        fs::write(&real, "old").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(write_if_changed(&link, "new").unwrap());
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
        assert_eq!(fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
