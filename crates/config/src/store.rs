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
//!
//! The window (client) and the core keep files of their own: the core `paxon.toml` and
//! `state.toml` (the saved connections, the database check), the window `client.toml` and
//! `client.state.toml` with what [`CLIENT_SETTINGS`] and [`CLIENT_STATE`] name (look,
//! sounds, window places, lists). In memory they are one [`Config`]; each side writes only
//! its files ([`Config::save_core`], [`Config::save_client`]). The window's values in the
//! core's files (written before the split) count only as long as the window has no files.

use portable::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use toml::{Table, Value};

use crate::migrate::CURRENT_VERSION;
use crate::settings::*;
use crate::{Error, sync_dir};

/// Name of the file of the run state next to `paxon.toml` ([`crate::FILE_NAME`]).
pub const STATE_FILE_NAME: &str = "state.toml";
/// Name of the file of the window's settings next to `paxon.toml`.
pub const CLIENT_FILE_NAME: &str = "client.toml";
/// Name of the file of the window's run state next to `paxon.toml`.
pub const CLIENT_STATE_FILE_NAME: &str = "client.state.toml";

/// The window's values among the settings: a section, or a value of a section.
pub const CLIENT_SETTINGS: [(&str, Option<&str>); 7] = [
    ("general", Some("splash_screen")),
    ("general", Some("update_check")),
    ("general", Some("more_windows")),
    ("general", Some("ask_at_exit")),
    ("display", None),
    ("sounds", None),
    ("notifications", None),
];
/// The window's values among the run state.
pub const CLIENT_STATE: [(&str, Option<&str>); 3] =
    [("windows", None), ("history", None), ("state", Some("dirty"))];

/// The sections of the run state, besides the `saved_connections` of every device.
pub const STATE_SECTIONS: [&str; 3] = ["windows", "history", "state"];

/// The file of the run state that belongs to the settings file `settings`, in its folder:
/// `state.toml` for `paxon.toml`, `<stem>.state.toml` for any other `<stem>.toml`, and
/// `<name>.state.toml` for a file not named `.toml`. So every settings file has a state of
/// its own: another one in the same folder (`--config test.toml`) does not share it, and a
/// copy such as `paxon.toml.bak` or `paxon.toml.broken` has none (it is read with the run
/// state it holds itself, if any) instead of the live one of `paxon.toml`.
pub fn state_path(settings: &Path) -> PathBuf {
    side_path(settings, STATE_FILE_NAME, ".state.toml")
}

/// The file of the window's settings that belongs to the settings file `settings`, named as
/// [`state_path`] names the state: `client.toml`, `<stem>.client.toml`.
pub fn client_path(settings: &Path) -> PathBuf {
    side_path(settings, CLIENT_FILE_NAME, ".client.toml")
}

/// The file of the window's run state: `client.state.toml`, `<stem>.client.state.toml`.
pub fn client_state_path(settings: &Path) -> PathBuf {
    side_path(settings, CLIENT_STATE_FILE_NAME, ".client.state.toml")
}

/// The files read with the settings file `settings`, with their names as warnings name them:
/// the state, the window's settings, the window's state.
pub fn side_files(settings: &Path) -> [(String, PathBuf); 3] {
    [state_path(settings), client_path(settings), client_state_path(settings)]
        .map(|p| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), p))
}

/// A file next to `settings`: `usual` for `paxon.toml`, else `<stem><suffix>`.
fn side_path(settings: &Path, usual: &str, suffix: &str) -> PathBuf {
    let name = settings.file_name().unwrap_or_default();
    // (where file names do not tell case apart, neither does this)
    let same = |a: &std::ffi::OsStr, b: &str| {
        if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
    };
    if same(name, crate::FILE_NAME) {
        return settings.with_file_name(usual);
    }
    let mut state = match (settings.file_stem(), settings.extension()) {
        (Some(stem), Some(ext)) if same(ext, "toml") => stem.to_owned(),
        _ => name.to_owned(),
    };
    state.push(suffix);
    settings.with_file_name(state)
}

/// Whether the settings file `path` still has the window's settings in it (one written before
/// they had files of their own).
pub(crate) fn unsplit(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else { return false };
    let Ok(table) = toml::from_str::<Table>(&text) else { return false };
    CLIENT_SETTINGS.iter().any(|(section, key)| match (table.get(*section), key) {
        (Some(_), None) => true,
        (Some(s), Some(k)) => s.get(k).is_some(),
        (None, _) => false,
    })
}

/// Copies the file `path`, if there is one, to `<name>.bak` (`<name>.1.bak`, ... if that
/// exists already).
pub(crate) fn keep_copy(path: &Path) -> Result<(), Error> {
    if !portable::fs::is_there(path) {
        return Ok(());
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut copy = path.with_file_name(format!("{name}.bak"));
    let mut n = 1;
    while portable::fs::is_there(&copy) {
        copy = path.with_file_name(format!("{name}.{n}.bak"));
        n += 1;
    }
    fs::copy(path, &copy)?;
    Ok(())
}

/// Puts the window's values of one of its files (its table) into the table of the settings,
/// in place of what that has of them: `paths` ([`CLIENT_SETTINGS`], [`CLIENT_STATE`]) name
/// them.
pub(crate) fn put_client(settings: &mut Table, mut client: Table, paths: &[(&str, Option<&str>)]) {
    for (section, key) in paths {
        match key {
            None => {
                settings.remove(*section);
                if let Some(v) = client.remove(*section) {
                    settings.insert(section.to_string(), v);
                }
            }
            Some(key) => {
                let value = client
                    .get_mut(*section)
                    .and_then(Value::as_table_mut)
                    .and_then(|t| t.remove(*key));
                let entry = settings
                    .entry(section.to_string())
                    .or_insert_with(|| Value::Table(Table::new()));
                if let Some(t) = entry.as_table_mut() {
                    t.remove(*key);
                    if let Some(v) = value {
                        t.insert(key.to_string(), v);
                    }
                }
            }
        }
    }
}

/// The name of the state file of `settings` ([`state_path`]), as warnings name it.
pub fn state_file_name(settings: &Path) -> String {
    state_path(settings).file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// The core's settings: without the run state and the window's settings, in the order of
/// [`Config`].
#[derive(Serialize)]
struct SettingsFile<'a> {
    version: u32,
    general: GeneralCore<'a>,
    #[serde(skip_serializing_if = "Programs::is_default")]
    programs: &'a Programs,
    monitor: &'a Monitor,
    files: &'a Files,
    extended: &'a Extended,
    my_calls: &'a [MyCall],
    texts: &'a Texts,
    remote_commands: &'a std::collections::BTreeMap<String, bool>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    beacons: &'a [BeaconSettings],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    radio_memories: &'a [RadioMemory],
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    experiments: &'a std::collections::BTreeMap<String, bool>,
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
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    lent: bool,
}

/// The core's part of [`General`].
#[derive(Serialize)]
struct GeneralCore<'a> {
    language: &'a str,
    incoming_connects: &'a IncomingConnect,
    local_echo: bool,
    console_rows: u32,
    channels: u32,
    timestamp: bool,
    core_keep_running: bool,
    #[serde(skip_serializing_if = "str::is_empty")]
    listen: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    relay: &'a str,
}

/// The window's part of [`General`].
#[derive(Serialize)]
struct GeneralClient {
    splash_screen: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    update_check: Option<bool>,
    more_windows: bool,
    ask_at_exit: bool,
}

/// The two parts of `g`: every value in one of them.
fn general_parts(g: &General) -> (GeneralCore<'_>, GeneralClient) {
    let General {
        language,
        incoming_connects,
        local_echo,
        console_rows,
        channels,
        timestamp,
        splash_screen,
        update_check,
        core_keep_running,
        listen,
        relay,
        more_windows,
        ask_at_exit,
    } = g;
    let core = GeneralCore {
        language,
        incoming_connects,
        local_echo: *local_echo,
        console_rows: *console_rows,
        channels: *channels,
        timestamp: *timestamp,
        core_keep_running: *core_keep_running,
        listen,
        relay,
    };
    let client = GeneralClient {
        splash_screen: *splash_screen,
        update_check: *update_check,
        more_windows: *more_windows,
        ask_at_exit: *ask_at_exit,
    };
    (core, client)
}

/// The core's part of [`State`].
#[derive(Serialize)]
struct StateCore<'a> {
    force_database_check: bool,
    last_version: &'a str,
}

/// The window's part of [`State`].
#[derive(Serialize)]
struct StateClient {
    dirty: bool,
}

/// The two parts of `s`: every value in one of them.
fn state_parts(s: &State) -> (StateCore<'_>, StateClient) {
    let State { dirty, force_database_check, last_version } = s;
    (
        StateCore { force_database_check: *force_database_check, last_version },
        StateClient { dirty: *dirty },
    )
}

/// The window's settings.
#[derive(Serialize)]
struct ClientFile<'a> {
    version: u32,
    general: GeneralClient,
    display: &'a Display,
    sounds: &'a std::collections::BTreeMap<SoundEvent, Sound>,
    notifications: &'a std::collections::BTreeMap<SoundEvent, bool>,
}

/// The window's run state.
#[derive(Serialize)]
struct ClientStateFile<'a> {
    version: u32,
    windows: &'a Windows,
    history: &'a History,
    state: StateClient,
}

/// Settings and run state in one file, in the order of the files before the state file.
#[derive(Serialize)]
struct WholeFile<'a> {
    version: u32,
    general: &'a General,
    #[serde(skip_serializing_if = "Programs::is_default")]
    programs: &'a Programs,
    display: &'a Display,
    monitor: &'a Monitor,
    files: &'a Files,
    extended: &'a Extended,
    my_calls: &'a [MyCall],
    texts: &'a Texts,
    remote_commands: &'a std::collections::BTreeMap<String, bool>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    beacons: &'a [BeaconSettings],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    radio_memories: &'a [RadioMemory],
    sounds: &'a std::collections::BTreeMap<SoundEvent, Sound>,
    notifications: &'a std::collections::BTreeMap<SoundEvent, bool>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    experiments: &'a std::collections::BTreeMap<String, bool>,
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
        programs: &c.programs,
        display: &c.display,
        monitor: &c.monitor,
        files: &c.files,
        extended: &c.extended,
        my_calls: &c.my_calls,
        texts: &c.texts,
        remote_commands: &c.remote_commands,
        beacons: &c.beacons,
        radio_memories: &c.radio_memories,
        sounds: &c.sounds,
        notifications: &c.notifications,
        experiments: &c.experiments,
        devices: &c.devices,
        windows: &c.run.windows,
        history: &c.run.history,
        templates: &c.templates,
        state: &c.run.state,
    };
    let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
    Ok(format!("# Paxon settings\n\n{body}"))
}

/// The core's run state.
#[derive(Serialize)]
struct StateFile<'a> {
    version: u32,
    state: StateCore<'a>,
    /// The saved connections of the devices, an entry for every device of the settings in
    /// their order; none when no device has any.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    devices: Vec<DeviceState<'a>>,
}

/// The saved connections of a device, with its type and what tells it from the other devices
/// of that type ([`DeviceKind::device_id`]): they are taken only for a device of the same type and id
/// ([`put_state`]).
#[derive(Serialize)]
struct DeviceState<'a> {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    saved_connections: &'a [SavedConnection],
}

/// [`DeviceKind::device_id`] of a device of the settings file; None if the device cannot be read.
fn table_device_id(device: &Table) -> Option<String> {
    let kind: DeviceKind = Value::Table(device.clone()).try_into().ok()?;
    Some(kind.device_id())
}

/// The `type` of a device as the files name it (`kiss`, `axudp`, ...).
fn type_name(kind: &DeviceKind) -> String {
    Value::try_from(kind)
        .ok()
        .and_then(|v| v.get("type").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_default()
}

impl Config {
    /// The text of `paxon.toml`: the core's settings, without the run state and the window's
    /// settings.
    pub fn settings_toml(&self) -> Result<String, Error> {
        let file = SettingsFile {
            version: CURRENT_VERSION,
            general: general_parts(&self.general).0,
            programs: &self.programs,
            monitor: &self.monitor,
            files: &self.files,
            extended: &self.extended,
            my_calls: &self.my_calls,
            texts: &self.texts,
            remote_commands: &self.remote_commands,
            beacons: &self.beacons,
            radio_memories: &self.radio_memories,
            experiments: &self.experiments,
            devices: self
                .devices
                .iter()
                .map(|d| DeviceSettings { kind: &d.kind, disabled: d.disabled, lent: d.lent })
                .collect(),
            templates: &self.templates,
        };
        let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
        Ok(format!("# Paxon settings\n\n{body}"))
    }

    /// The language of the window: its own, else the core's.
    pub fn window_language(&self) -> &str {
        if self.display.language.is_empty() {
            &self.general.language
        } else {
            &self.display.language
        }
    }

    /// The text of `client.toml`: the window's settings.
    pub fn client_toml(&self) -> Result<String, Error> {
        let file = ClientFile {
            version: CURRENT_VERSION,
            general: general_parts(&self.general).1,
            display: &self.display,
            sounds: &self.sounds,
            notifications: &self.notifications,
        };
        let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
        Ok(format!(
            "# Paxon settings of the window (those of the core are in paxon.toml)\n\n{body}"
        ))
    }

    /// The text of `client.state.toml`: the window's run state.
    pub fn client_state_toml(&self) -> Result<String, Error> {
        let file = ClientStateFile {
            version: CURRENT_VERSION,
            windows: &self.run.windows,
            history: &self.run.history,
            state: state_parts(&self.run.state).1,
        };
        let body = toml::to_string_pretty(&file).map_err(Error::Serialize)?;
        Ok(format!("# Paxon run state of the window (written by the program)\n\n{body}"))
    }

    /// The text of `state.toml`: the core's run state.
    pub fn state_toml(&self) -> Result<String, Error> {
        let mut devices: Vec<DeviceState> = self
            .devices
            .iter()
            .map(|d| DeviceState {
                kind: type_name(&d.kind),
                id: d.kind.device_id(),
                saved_connections: &d.saved_connections,
            })
            .collect();
        if devices.iter().all(|d| d.saved_connections.is_empty()) {
            devices.clear();
        }
        let file =
            StateFile { version: CURRENT_VERSION, state: state_parts(&self.run.state).0, devices };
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

/// Writes `text` into `path` only if there is no such file, whole or not at all; false if
/// there was one (another program wrote it meanwhile, CC-33).
pub(crate) fn write_new(path: &Path, text: &str) -> Result<bool, Error> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".new.tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = create_beside(&tmp, path)?;
        keep_owner(&f, path)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        // a link is made only where no file is: the whole text or nothing
        match fs::hard_link(&tmp, path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            // a file system without links
            Err(_) => match fs::File::create_new(path) {
                // the owner and rights `tmp` was given (`path` is the new file itself now)
                Ok(mut f) => keep_owner(&f, &tmp)
                    .map(|()| {
                        if let Ok(m) = fs::metadata(&tmp) {
                            let _ = f.set_permissions(m.permissions());
                        }
                    })
                    .and_then(|()| f.write_all(text.as_bytes()))
                    .and_then(|()| f.sync_all())
                    .map(|()| true),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
                Err(e) => Err(e),
            },
        }
    })();
    let _ = fs::remove_file(&tmp);
    if result.as_ref().is_ok_and(|w| *w) {
        sync_dir(path);
    }
    result.map_err(Error::from)
}

/// Creates `tmp`, which is to become `path`, with the rights of the file it replaces (one the
/// user made private stays so), but for those of all others: versions before gave them to files
/// with passwords. One of root's keeps them, as a core under another account may read it. A new one may hold passwords: where others may look into the
/// folder only its user may read it; a folder closed to them (that of the service, whose group
/// reads along) is enough.
fn create_beside(tmp: &Path, path: &Path) -> io::Result<fs::File> {
    let mut options = fs::File::options();
    options.write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
        if let Ok(old) = fs::metadata(path) {
            let f = create_tmp(tmp, options.mode(0o600))?;
            let mode = if old.uid() == 0 { old.mode() } else { old.mode() & !0o007 };
            f.set_permissions(fs::Permissions::from_mode(mode & 0o7777))?;
            return Ok(f);
        }
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        if fs::metadata(dir).is_ok_and(|m| m.mode() & 0o007 != 0) {
            options.mode(0o600);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    create_tmp(tmp, &mut options)
}

/// Makes the file `tmp`, which is to be renamed over another, with `options`. On Unix it is
/// always a new one: in a service's folder its account could have put a link there, and what
/// root writes and hands over ([`keep_owner`]) would be the file it points to.
pub fn create_tmp(tmp: &Path, options: &mut fs::OpenOptions) -> io::Result<fs::File> {
    #[cfg(not(unix))]
    return options.create(true).truncate(true).open(tmp);
    #[cfg(unix)]
    {
        options.create_new(true);
        let mut tries = 0;
        loop {
            match fs::remove_file(tmp) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            match options.open(tmp) {
                // (another program writes the same file at the same time)
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 10 => tries += 1,
                done => return done,
            }
        }
    }
}

/// Gives `file`, which is to replace `path`, the owner and group of the file it replaces, or
/// of its folder when there is none yet: what root writes for a service (`sudo paxon-core
/// --add-client NAME --config /var/lib/paxon/paxon.toml`) stays the service account's, which
/// could not read a key of root's or save settings over them. Only root hands a file over;
/// for anyone else, and on Windows, it does nothing.
pub fn keep_owner(file: &fs::File, path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let Ok(model) = fs::metadata(path).or_else(|_| fs::metadata(dir)) else { return Ok(()) };
        let mine = file.metadata()?;
        if let Some((uid, gid)) = handed_over((mine.uid(), mine.gid()), (model.uid(), model.gid()))
        {
            std::os::unix::fs::fchown(file, Some(uid), Some(gid))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (file, path);
    Ok(())
}

/// The owner and group a new file of `mine` gets from the file or folder `model`: only root's
/// are handed over, and only when they differ.
#[cfg_attr(not(unix), allow(dead_code))]
fn handed_over(mine: (u32, u32), model: (u32, u32)) -> Option<(u32, u32)> {
    (mine.0 == 0 && mine != model).then_some(model)
}

/// Writes `text` to `path` atomically: into a temporary file next to it, then renamed over the
/// old one, so a crash leaves either the old or the new file. A file that has the text
/// already is left alone. True when written. A symbolic link stays one: the file it points to
/// is replaced. Root follows only links that lead nowhere their owner could not write
/// ([`check_link`]).
pub(crate) fn write_if_changed(path: &Path, text: &str) -> Result<bool, Error> {
    if fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(false);
    }
    let (link, target) = (path, link_target(path)?);
    let path = target.as_deref().unwrap_or(path);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let result = (|| {
        let mut f = create_beside(&tmp, path)?;
        if target.is_some() {
            check_link(&f, link, path)?;
        }
        keep_owner(&f, path)?;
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

/// Where the symbolic link `path` leads; None: it is none.
fn link_target(path: &Path) -> io::Result<Option<PathBuf>> {
    let is_link = fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    is_link.then(|| fs::canonicalize(path)).transpose()
}

/// An error if `mine`, a file just created, is root's and the link `link` to `path` is not to
/// be followed ([`may_follow`]).
fn check_link(mine: &fs::File, link: &Path, path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let (of_link, of_file) = (fs::symlink_metadata(link)?.uid(), fs::metadata(path)?.uid());
        if !may_follow(mine.metadata()?.uid(), of_link, of_file) {
            let text = format!("{}: a link to a file of another user", link.display());
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, text));
        }
    }
    #[cfg(not(unix))]
    let _ = (mine, link, path);
    Ok(())
}

/// Whether the user `me` writes through a link of the user `link` to a file of the user `file`:
/// root (`sudo paxon-core --edit`) not where the account of a service has pointed its settings
/// at a file it may not write itself.
#[cfg_attr(not(unix), allow(dead_code))]
fn may_follow(me: u32, link: u32, file: u32) -> bool {
    me != 0 || link == 0 || link == file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FILE_NAME;

    #[test]
    fn whose_links_are_followed() {
        let (root, service, user) = (0, 990, 1000);
        assert!(may_follow(user, user, user) && may_follow(user, user, root));
        assert!(may_follow(root, root, service) && may_follow(root, service, service));
        assert!(!may_follow(root, service, root) && !may_follow(root, service, user));
    }

    /// A settings file of before, which everyone could read, is closed to others with the next
    /// change; what the group may stays, and a link stays one.
    #[cfg(unix)]
    #[test]
    fn others_may_not_read_the_settings() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let (path, link) = (dir.path().join(FILE_NAME), dir.path().join("link.toml"));
        std::os::unix::fs::symlink(&path, &link).unwrap();
        for (i, (before, after)) in
            [(0o644, 0o640), (0o664, 0o660), (0o600, 0o600)].iter().enumerate()
        {
            fs::write(&path, "a").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(*before)).unwrap();
            if fs::metadata(&path).unwrap().uid() == 0 {
                return; // (root's files keep them)
            }
            assert!(write_if_changed(&link, &format!("b{i}")).unwrap());
            assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, *after);
            assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        }
    }

    /// A link in place of the file written first is not followed: what root writes for a
    /// service must not go where the service's account says.
    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_the_new_file_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let (path, other) = (dir.path().join(FILE_NAME), dir.path().join("other"));
        fs::write(&other, "other").unwrap();
        for (tmp, first) in [("new.tmp", true), ("tmp", false)] {
            let link = dir.path().join(format!("{FILE_NAME}.{tmp}"));
            std::os::unix::fs::symlink(&other, link).unwrap();
            assert!(
                if first { write_new(&path, "a") } else { write_if_changed(&path, "b") }.unwrap()
            );
            assert_eq!(fs::read_to_string(&other).unwrap(), "other");
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "b");
        assert!(!fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
    }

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
            assert!(state.contains("[[devices.saved_connections]]"), "{state}");
            let window = fs::read_to_string(client_state_path(&path)).unwrap();
            assert!(window.contains("[windows.main]") && !state.contains("[windows"), "{window}");
            // read back as it was, strictly and tolerantly
            assert_eq!(Config::load(&path).unwrap(), c, "format {format}");
            let again = Config::load_tolerant(&path).unwrap();
            assert_eq!((again.value, again.warnings), (c.clone(), vec![]));
            // the window's run state alone changes client.state.toml alone
            let mut moved = c.clone();
            moved.run.windows.main.x = Some(17);
            moved.run.history.own_callsigns.insert(0, "DL9XYZ".into());
            moved.save(&path).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), settings);
            assert_eq!(fs::read_to_string(state_path(&path)).unwrap(), state);
            assert_ne!(fs::read_to_string(client_state_path(&path)).unwrap(), window);
            assert_eq!(Config::load(&path).unwrap(), moved);
        }
    }

    #[test]
    fn the_settings_text_is_the_whole_text_without_the_run_state() {
        // a field added to Config must go into one of the four files
        let mut c = Config::from_toml(FORMAT_1_WITH_STATE).unwrap();
        c.devices.push(Device::new(DeviceKind::Flexnet(Default::default())));
        c.general.update_check = Some(true);
        c.set_experiment(Experiment::LendPorts, true);
        let whole: Table = toml::from_str(&c.to_toml().unwrap()).unwrap();
        let table = |t: String| toml::from_str::<Table>(&t).unwrap();
        let settings = table(c.settings_toml().unwrap());
        let state = table(c.state_toml().unwrap());
        let client = table(c.client_toml().unwrap());
        let client_state = table(c.client_state_toml().unwrap());
        for key in STATE_SECTIONS {
            assert!(!settings.contains_key(key) && !client.contains_key(key));
        }
        assert!(!state.contains_key("windows") && !state.contains_key("history"));
        for (section, key) in CLIENT_SETTINGS {
            assert!(
                key.is_some_and(|k| settings[section].get(k).is_none())
                    || key.is_none() && settings.get(section).is_none()
            );
        }
        // put together again, the four are the whole
        let mut again = settings.clone();
        put_state(&mut again, state.clone());
        put_client(&mut again, client, &CLIENT_SETTINGS);
        put_client(&mut again, client_state, &CLIENT_STATE);
        assert_eq!(again, whole);
        // an entry for every device, with its type, the connections where there are any
        let Some(Value::Array(saved)) = state.get("devices") else { panic!("state devices") };
        let types: Vec<_> = saved.iter().map(|d| d["type"].as_str().unwrap()).collect();
        assert_eq!(types, ["kiss", "axudp", "flexnet", "hostmode_serial", "flexnet"]);
        assert!(saved[0].get("saved_connections").is_some());
        assert!(saved[1].get("saved_connections").is_none());
        // without saved connections no entries at all
        let mut c = Config::default();
        c.devices.push(Device::new(DeviceKind::Flexnet(Default::default())));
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

    /// The experiments are the core's; one of a newer program stays. What belongs to one that is
    /// off is not taken from the file.
    #[test]
    fn experiments_are_the_cores() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        assert!(!Config::default().settings_toml().unwrap().contains("experiments"));
        let lent = "[[devices]]\ntype = \"kiss\"\nport = \"COM3\"\nlent = true\n";
        let paxon = "[[devices]]\ntype = \"paxon\"\nport = \"KISS:COM4:0\"\n";
        let on = |lend: &str| format!("[experiments]\ntime_travel = true\n{lend}{paxon}{lent}");
        fs::write(&path, on("lend_ports = true\n")).unwrap();
        let l = Config::load_core_tolerant(&path).unwrap();
        let mut c = l.value;
        assert!(l.warnings.is_empty() && c.experiment(Experiment::LendPorts));
        assert!(c.devices.len() == 2 && c.devices[1].lent);
        assert_eq!(Config::from_toml(&c.settings_toml().unwrap()).unwrap(), c);
        assert!(!c.client_toml().unwrap().contains("experiments"));
        c.set_experiment(Experiment::LendPorts, false);
        let text = c.settings_toml().unwrap();
        assert!(text.contains("time_travel = true") && !text.contains("lend_ports"), "{text}");

        fs::write(&path, on("")).unwrap();
        let l = Config::load_core_tolerant(&path).unwrap();
        let sections: Vec<&str> = l.warnings.iter().map(|w| w.section.as_str()).collect();
        assert_eq!(sections, ["devices[1]", "devices[2].lent"]);
        assert!(l.value.devices.len() == 1 && !l.value.devices[0].lent);
        assert_eq!(Config::load_core(&path).unwrap(), l.value);
    }

    #[test]
    fn an_extension_is_a_device() {
        let text = "[[devices]]\ntype = \"extension\"\nextension = \"example\"\n\
                    input = \"USB\"\nvalues = { speed = \"fast\" }\n";
        let c = Config::from_toml(text).unwrap();
        let DeviceKind::Addon(v) = &c.devices[0].kind else { panic!("{:?}", c.devices) };
        assert!(v.extension == "example" && v.input == "USB" && v.output.is_empty());
        assert_eq!(v.values["speed"], "fast");
        assert_eq!(Config::from_toml(&c.settings_toml().unwrap()).unwrap(), c);
        assert_eq!(crate::unknown_keys(text).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_damaged_state_file_costs_the_state_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.general.channels = 7;
        c.run.windows.main.x = Some(3);
        c.run.state.last_version = "4.0.4000.0".into();
        c.save(&path).unwrap();
        fs::write(state_path(&path), "[state\nlast_version = ").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.general.channels, 7);
        assert_eq!(l.value.run.windows, c.run.windows);
        assert_eq!(l.value.run.state.last_version, "");
        assert_eq!(l.warnings.len(), 1);
        assert_eq!(l.warnings[0].section, STATE_FILE_NAME);
        // the strict reader takes all or nothing
        assert!(matches!(Config::load(&path), Err(Error::Parse(_))));
        // so does the window's state file; a value that cannot be read keeps its default and is
        // named
        let window = client_state_path(&path);
        fs::write(&window, "[windows.main\nx = ").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.value.run.windows, Windows::default());
        assert_eq!(l.warnings.last().unwrap().section, CLIENT_STATE_FILE_NAME);
        fs::write(&window, "version = 1\n[windows.main]\nx = \"left\"\ny = 4\n").unwrap();
        fs::write(state_path(&path), "version = 1\n").unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!((l.value.run.windows.main.x, l.value.run.windows.main.y), (None, Some(4)));
        assert_eq!(l.warnings.len(), 1, "{:?}", l.warnings);
        assert_eq!(l.warnings[0].section, "windows.main.x");
    }

    /// The memories of the transceivers are settings of the core, each a table; one without a
    /// frequency a transceiver takes is none.
    #[test]
    fn radio_memories_are_kept() {
        let memory = |name: &str, frequency, station: &str| RadioMemory {
            name: name.into(),
            radio: RadioSetting { frequency, shift: -7_600_000, mode: 2, power: 0 },
            station: station.into(),
        };
        let mut c = Config::default();
        assert!(!c.settings_toml().unwrap().contains("radio_memories"));
        let kept = memory("DB0ABC", 438_300_000, "DB0ABC DB0XYZ");
        c.radio_memories = vec![kept.clone(), memory("KW", 7_050_000, "")];
        let text = c.settings_toml().unwrap();
        assert!(text.contains("[[radio_memories]]\nname = \"DB0ABC\"\nfrequency = 438300000"));
        assert_eq!(Config::from_toml_tolerant(&text).unwrap().value.radio_memories, [kept]);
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
        c.run.windows.link_inspector =
            Position { x: Some(5), y: Some(6), dpi: Some(120), ..Position::default() };
        c.save(&path).unwrap();
        let state = fs::read_to_string(client_state_path(&path)).unwrap();
        assert!(state.contains("dpi = 144"), "{state}");
        let l = Config::load(&path).unwrap();
        assert_eq!(l.run.windows, c.run.windows);
        // an older state file: positions without a scale
        let old = "version = 1\n[windows.main]\nx = 10\ny = 20\nwidth = 800\nheight = 600\n\
                   [windows.link_inspector]\nx = 1\ny = 2\n";
        fs::write(client_state_path(&path), old).unwrap();
        let l = Config::load_tolerant(&path).unwrap();
        assert_eq!(l.warnings, vec![]);
        let w = &l.value.run.windows;
        assert_eq!((w.main.x, w.main.y, w.main.dpi), (Some(10), Some(20), None));
        assert_eq!(w.link_inspector, Position { x: Some(1), y: Some(2), ..Position::default() });
        // and none is not written
        let mut c = l.value;
        c.save(&path).unwrap();
        assert!(!fs::read_to_string(client_state_path(&path)).unwrap().contains("dpi"));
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
            devices: vec![
                kiss("COM3"),
                kiss("COM3"),
                Device::new(DeviceKind::Flexnet(Default::default())),
            ],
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

    /// Every device can have a name but the node; it is kept, and makes no other device of it.
    #[test]
    fn every_device_can_have_a_name() {
        let mut kinds = vec![
            DeviceKind::Kiss(Default::default()),
            DeviceKind::Sixpack(Default::default()),
            DeviceKind::Srp(Default::default()),
            DeviceKind::Aatis(Default::default()),
            DeviceKind::Tnc7multi(Default::default()),
            DeviceKind::Pr430(Default::default()),
            DeviceKind::Direwolf(Default::default()),
            DeviceKind::Agwpe(Default::default()),
            DeviceKind::Soundmodem(Default::default()),
            DeviceKind::Addon(Default::default()),
            DeviceKind::Axudp(Default::default()),
            DeviceKind::AxudpUsers(Default::default()),
            DeviceKind::Paxon(Default::default()),
            DeviceKind::Axip(Default::default()),
            DeviceKind::Ipkiss(Default::default()),
            DeviceKind::HostmodeSerial(Default::default()),
            DeviceKind::Pactor(Default::default()),
            DeviceKind::Flexnet(Default::default()),
        ];
        for (i, k) in kinds.iter_mut().enumerate() {
            let (id, plain) = (k.device_id(), toml::to_string(k).unwrap());
            assert!(!plain.contains("name"), "{plain}");
            *k.name_mut().unwrap() = format!(" Nr. {i} ");
            assert_eq!(k.name(), Some(format!("Nr. {i}").as_str()));
            assert_eq!(k.device_id(), id);
        }
        let mut node = DeviceKind::Node(Default::default());
        assert!(node.name().is_none() && node.name_mut().is_none());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let devices = kinds.into_iter().map(Device::new).collect();
        let mut c = Config { devices, ..Config::default() };
        c.set_experiment(Experiment::LendPorts, true);
        c.save(&path).unwrap();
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

    /// A newer window's file next to the settings: the window reads it as a newer format, the
    /// core reads its own files alone and is not held by it (CC-19).
    #[test]
    fn a_file_written_meanwhile_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("paxon.client.toml");
        assert!(write_new(&path, "a = 1\n").unwrap());
        assert!(!write_new(&path, "a = 2\n").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = 1\n");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "no temporary file left");
    }

    #[test]
    fn a_newer_window_file_does_not_hold_the_core() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let mut c = Config::default();
        c.general.channels = 7;
        c.save(&path).unwrap();
        let newer = CURRENT_VERSION + 1;
        fs::write(client_path(&path), format!("version = {newer}\n")).unwrap();
        assert!(matches!(Config::load(&path), Err(Error::Newer(v)) if v == newer));
        assert_eq!(Config::load_core(&path).unwrap().general.channels, 7);
        let l = Config::load_core_tolerant(&path).unwrap();
        assert_eq!(l.newer, None);
        assert_eq!(l.value.general.channels, 7);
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

    /// The settings hold passwords: in a folder others may look into a new file is its user's
    /// alone. In one closed to them (the service's, where the group reads) it gets the usual
    /// rights, and those of a file that is there stay.
    #[cfg(unix)]
    #[test]
    fn new_files_are_private_in_an_open_folder() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let set = |p: &Path, mode| {
            fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
        };
        let dir = tempfile::tempdir().unwrap();
        // (the rights a file gets here by the umask)
        let usual = dir.path().join("usual");
        fs::write(&usual, "").unwrap();
        for (folder, expected) in [(0o755, 0o600), (0o750, mode(&usual)), (0o700, mode(&usual))] {
            let sub = dir.path().join(format!("{folder:o}"));
            fs::create_dir(&sub).unwrap();
            set(&sub, folder);
            let path = sub.join(FILE_NAME);
            Config::default().save(&path).unwrap();
            for p in [path.clone(), state_path(&path), client_path(&path)] {
                assert_eq!(mode(&p), expected, "{}", p.display());
            }
            set(&path, 0o640);
            assert!(write_if_changed(&path, "a = 1\n").unwrap());
            assert_eq!(mode(&path), 0o640);
        }
    }

    /// The first save of the core splits a settings file of before: the old one is kept, the
    /// window's settings go to its files, and everything reads back as it was. The window
    /// writes its files only.
    #[test]
    fn the_core_splits_an_earlier_settings_file_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, FORMAT_1_WITH_STATE).unwrap();
        let c = Config::load(&path).unwrap();
        assert!(unsplit(&path));
        c.save_core(&path).unwrap();
        assert_eq!(
            fs::read_to_string(path.with_file_name("paxon.toml.bak")).unwrap(),
            FORMAT_1_WITH_STATE
        );
        assert!(!unsplit(&path));
        let core = fs::read_to_string(&path).unwrap();
        assert!(!core.contains("[display") && !core.contains("splash_screen"), "{core}");
        let window = fs::read_to_string(client_path(&path)).unwrap();
        assert!(window.contains("[display]") && window.contains("splash_screen"), "{window}");
        assert_eq!(Config::load(&path).unwrap(), c);
        // once split, no copy more
        c.save_core(&path).unwrap();
        assert!(!path.with_file_name("paxon.toml.1.bak").exists());
        // the window changes its files alone
        let mut w = c.clone();
        w.display.font_percent = 150;
        w.general.splash_screen = !c.general.splash_screen;
        w.general.channels = 3;
        w.save_client(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), core);
        let l = Config::load(&path).unwrap();
        assert_eq!(
            (l.display.font_percent, l.general.splash_screen),
            (150, w.general.splash_screen)
        );
        assert_eq!(l.general.channels, c.general.channels);
    }

    /// The core's settings put into those of a window: its own part stays.
    #[test]
    fn the_core_settings_come_in_place_of_the_windows_copy() {
        let mut window = Config::default();
        window.display.font_percent = 150;
        window.run.windows.main.x = Some(7);
        window.general.channels = 4;
        let mut core = Config::default();
        core.general.channels = 12;
        core.display.font_percent = 100;
        core.my_calls.push(MyCall { call: "DL1ABC".into(), ssids: vec![0] });
        let l = window.with_core_settings(&core.settings_toml().unwrap()).unwrap();
        assert!(l.warnings.is_empty(), "{:?}", l.warnings);
        let c = l.value;
        assert_eq!((c.general.channels, c.my_calls.len()), (12, 1));
        assert_eq!((c.display.font_percent, c.run.windows.main.x), (150, Some(7)));
    }

    /// What root writes for the service (`/var/lib/paxon`, the account paxon 999) becomes the
    /// service's; a user's file stays the user's, and nothing changes where root owns it all.
    #[test]
    fn root_hands_its_new_files_to_the_owner_of_the_old_one_or_the_folder() {
        assert_eq!(handed_over((0, 0), (999, 999)), Some((999, 999)));
        assert_eq!(handed_over((0, 0), (0, 999)), Some((0, 999)));
        assert_eq!(handed_over((0, 0), (0, 0)), None);
        assert_eq!(handed_over((1000, 1000), (999, 999)), None);
        // written by a user who may: the file is the user's already
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("paxon.toml");
        assert!(write_if_changed(&path, "a = 1\n").unwrap());
        assert!(write_if_changed(&path, "a = 2\n").unwrap());
        assert!(!write_new(&path, "a = 3\n").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), "a = 2\n");
    }
}
