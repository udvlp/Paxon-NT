//! From the settings file to the core: the core's settings, the ports of the configured
//! devices.

use std::path::PathBuf;

use config::Config;
use paxcore::{ChannelNo, MyCall, PortId, SavedLink, Settings};

use crate::specs::{DeviceSpec, device_spec};

/// Settings taken over again from the earlier Paxon (Delphi), replacing the settings file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// `HKCU\Software\Ulf Haueisen\Paxon` (Windows)
    Registry,
    /// an export of that key (.reg)
    RegFile(PathBuf),
}

/// The settings of a start and what happened to their file.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    /// The settings file of this start, read or not; the data of the program (station
    /// database, text buffers) is in its folder. None: no config folder.
    pub file: Option<PathBuf>,
    /// Where to save the settings: `file`, or None: they are not saved (no config folder,
    /// a settings file that could not be read and not be set aside or copied, a settings
    /// file of a newer version). The data folder stays in use all the same.
    pub path: Option<PathBuf>,
    /// What happened, if anything worth telling (for the log).
    pub note: Option<String>,
    /// The settings file could not be read: the program starts with the defaults and tells
    /// the user.
    pub damaged: Option<Damaged>,
    /// Parts of the settings file could not be read and have their defaults, or it is of a
    /// newer version: the program tells the user.
    pub incomplete: Option<Incomplete>,
}

impl Loaded {
    fn new(config: Config, path: Option<PathBuf>, note: Option<String>) -> Loaded {
        Loaded { config, file: path.clone(), path, note, damaged: None, incomplete: None }
    }

    /// The message of the start about the settings file, if there is one, in the current
    /// language.
    pub fn report(&self) -> Option<String> {
        let damaged = self.damaged.as_ref().map(Damaged::message);
        damaged.or_else(|| self.incomplete.as_ref().map(Incomplete::message))
    }

    /// The folder of the program's data: that of the settings file.
    pub fn data_folder(&self) -> Option<&std::path::Path> {
        self.file.as_deref().and_then(std::path::Path::parent)
    }

    /// Writes a settings file of which parts could not be read anew without them, once it has
    /// been copied: the user is told once, not at every start until something else saves the
    /// settings. Does nothing for any other file.
    pub fn save_what_was_read(&self) -> Result<(), config::Error> {
        let copied = |i: &&Incomplete| i.kept.is_some() && Some(&i.file) == self.file.as_ref();
        match (&self.path, self.incomplete.as_ref().filter(copied)) {
            (Some(p), Some(_)) => self.config.save_core(p),
            _ => Ok(()),
        }
    }

    /// Whether the settings do not tell how many channels there were: the file could not be
    /// read, or not that value of it, and the number is the default.
    pub fn channels_unknown(&self) -> bool {
        let unread = |i: &Incomplete| {
            i.warnings.iter().any(|w| w.section == "general" || w.section == "general.channels")
        };
        self.damaged.is_some() || self.incomplete.as_ref().is_some_and(unread)
    }

    /// With a number of channels that is not known ([`Loaded::channels_unknown`]): at least
    /// as many channels as have a text buffer file in the data folder (`highest_buffer`:
    /// the highest channel that has one), so that the channels are there again with their
    /// text. Without this the default number would be saved, and the buffer files of the
    /// channels above it removed at the next start as those of channels no longer there.
    pub fn keep_channels(&mut self, highest_buffer: Option<usize>) {
        self.keep_channels_of(highest_buffer);
    }

    /// [`Loaded::keep_channels`] with the text buffers in the data folder: the window and the
    /// core in a process of its own (which would remove the journals of the channels above
    /// the default, CC-4).
    pub fn keep_buffered_channels(&mut self) {
        if self.channels_unknown() {
            let dir = self.data_folder().map(paxon_base::paths::text_buffers);
            let highest = dir.as_deref().and_then(paxcore::journal::highest_channel);
            self.keep_channels_of(highest);
        }
    }

    fn keep_channels_of(&mut self, highest_buffer: Option<usize>) {
        if let Some(highest) = highest_buffer.filter(|_| self.channels_unknown()) {
            let highest = u32::try_from(highest).unwrap_or(config::MAX_CHANNELS);
            let channels = &mut self.config.general.channels;
            *channels = (*channels).max(highest).clamp(config::MIN_CHANNELS, config::MAX_CHANNELS);
        }
    }
}

/// A settings file of which parts could not be read (a value this version does not know, a
/// device of an unknown kind), or one of a newer version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incomplete {
    /// The settings file, or its state file when only that could not be read.
    pub file: PathBuf,
    /// What was not read, and why.
    pub warnings: Vec<config::Warning>,
    /// The copy of the file as it was, made before the settings are saved over it; None:
    /// it could not be copied, or the file is of a newer version: the file stays as it is
    /// and the settings of this start are not saved.
    pub kept: Option<PathBuf>,
    /// The format of the file, if it was written by a newer version of the program. Such
    /// a file is never written over.
    pub newer: Option<u32>,
}

impl Incomplete {
    /// The warnings the message lists; more are counted.
    const LISTED: usize = 8;

    /// The message for the user, in the current language.
    pub fn message(&self) -> String {
        let file = self.file.display().to_string();
        let mut lines: Vec<String> =
            self.warnings.iter().take(Self::LISTED).map(|w| w.to_string()).collect();
        if self.warnings.len() > Self::LISTED {
            lines.push(format!("... (+{})", self.warnings.len() - Self::LISTED));
        }
        let list = lines.join("\r");
        if let Some(format) = self.newer {
            let mut text = i18n::tr!(
                i18n::main::SETTINGS_NEWER,
                file,
                format.to_string(),
                config::CURRENT_VERSION.to_string()
            );
            if !list.is_empty() {
                text.push_str("\r\r");
                text.push_str(&i18n::tr!(i18n::main::SETTINGS_NEWER_DEFAULTS, list.as_str()));
            }
            return text;
        }
        match &self.kept {
            Some(k) => i18n::tr!(
                i18n::main::SETTINGS_INCOMPLETE,
                file,
                list.as_str(),
                k.display().to_string()
            ),
            None => i18n::tr!(i18n::main::SETTINGS_INCOMPLETE_NOT_SAVED, file, list.as_str()),
        }
    }
}

/// A settings file that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damaged {
    pub file: PathBuf,
    pub error: String,
    /// Where the file was moved to, unchanged; None: it could not be moved, so it stays
    /// where it is and the settings of this start are not saved over it.
    pub kept: Option<PathBuf>,
}

impl Damaged {
    /// The message for the user, in the current language.
    pub fn message(&self) -> String {
        let file = self.file.display().to_string();
        match &self.kept {
            Some(k) => i18n::tr!(
                i18n::main::SETTINGS_DAMAGED,
                file,
                self.error.as_str(),
                k.display().to_string()
            ),
            None => i18n::tr!(i18n::main::SETTINGS_DAMAGED_NOT_SAVED, file, self.error.as_str()),
        }
    }
}

/// `<path>.<ext>`, or `<path>.<n>.<ext>` with the first number that is free if that exists
/// (as the backups of the station database): nothing kept earlier is overwritten.
fn spare_name(path: &std::path::Path, ext: &str) -> PathBuf {
    let mut n = 0;
    loop {
        let mut name = path.as_os_str().to_owned();
        name.push(if n == 0 { format!(".{ext}") } else { format!(".{n}.{ext}") });
        let candidate = PathBuf::from(name);
        if !portable::fs::is_there(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// The start with a settings file that cannot be read (`error`): the file is moved aside as
/// `<name>.damaged` (numbered if there is one already), the program starts with the defaults
/// and saves them in its place. A file that cannot be moved stays untouched: the settings are
/// not saved then. The data folder stays in use either way.
///
/// Only a file with contents that are no settings is moved. One that could not be read at
/// all (locked by another program, no access) may be intact: it stays, and nothing is saved.
fn damaged(p: &std::path::Path, error: config::Error, note: Option<String>) -> Loaded {
    // (text that is no UTF-8 comes as an I/O error with this kind)
    let contents = match &error {
        config::Error::Parse(_) => true,
        config::Error::Io(e) => e.kind() == std::io::ErrorKind::InvalidData,
        _ => false,
    };
    let kept = contents
        .then(|| {
            let aside = spare_name(p, "damaged");
            portable::fs::rename(p, &aside)
                .or_else(|_| portable::fs::copy(p, &aside).map(|_| ()))
                .is_ok()
                .then_some(aside)
        })
        .flatten();
    let error = error.to_string();
    let log = format!("{}: {error}", p.display());
    Loaded {
        config: Config::default(),
        file: Some(p.to_path_buf()),
        path: kept.is_some().then(|| p.to_path_buf()),
        note: Some(note.map_or(log.clone(), |n| format!("{n}; {log}"))),
        damaged: Some(Damaged { file: p.to_path_buf(), error, kept }),
        incomplete: None,
    }
}

/// The start with the settings file `p`. It is read as far as it can be: a value, a device
/// or a section that cannot be read has its default and is reported ([`Incomplete`]).
/// Saving would lose what the file has there, so the file is copied first, unchanged, as
/// `<name>.broken` (numbered if there is one already); without the copy the settings are
/// not saved.
///
/// A file of a newer version of the program is read as far as this one knows it and never
/// written: the newer program keeps settings there that this one would lose. The program
/// runs with what it could read, and the settings of this start are not saved.
///
/// A file that is no settings file at all is set aside ([`damaged`]).
fn read(p: &std::path::Path, note: Option<String>) -> Loaded {
    read_of(p, note, false)
}

/// [`read`]; `core`: the core's files alone ([`Config::load_core_tolerant`]).
fn read_of(p: &std::path::Path, note: Option<String>, core: bool) -> Loaded {
    let loaded = if core { Config::load_core_tolerant(p) } else { Config::load_tolerant(p) };
    let config::Loaded { value, warnings, newer } = match loaded {
        Ok(l) => l,
        Err(e) => return damaged(p, e, note),
    };
    if warnings.is_empty() && newer.is_none() {
        return Loaded::new(value, Some(p.to_path_buf()), note);
    }
    // A state file (or a file of the window) that could not be read is no damage of the
    // settings file: the settings are there, only its values have their defaults. It is set
    // aside as `<name>.broken` (moved, so that the next save writes a fresh one); one that
    // cannot be moved or copied (locked, no access) stays as it is, and nothing is saved.
    let sides = config::side_files(p);
    let bad_sides: Vec<_> = sides
        .iter()
        .filter(|(name, _)| warnings.iter().any(|w| &w.section == name))
        .map(|(_, path)| path.clone())
        .collect();
    let settings_bad = warnings.iter().any(|w| sides.iter().all(|(name, _)| &w.section != name));
    let mut aside = Vec::new();
    let saved = match newer {
        Some(_) => false,
        None => {
            let mut ok = true;
            if settings_bad {
                let copy = spare_name(p, "broken");
                ok &= portable::fs::copy(p, &copy).is_ok();
                aside.push(copy);
            }
            for state in &bad_sides {
                let moved = spare_name(state, "broken");
                ok &= portable::fs::rename(state, &moved)
                    .or_else(|_| portable::fs::copy(state, &moved).map(|_| ()))
                    .is_ok();
                aside.push(moved);
            }
            ok
        }
    };
    let kept = saved.then(|| aside.first().cloned()).flatten();
    let mut list: Vec<String> = warnings.iter().map(|w| w.to_string()).collect();
    if let Some(v) = newer {
        list.insert(0, format!("written by a newer Paxon (format {v}), settings are not saved"));
    }
    if saved {
        let moved = aside.iter().skip(usize::from(settings_bad));
        for (state, kept) in bad_sides.iter().zip(moved) {
            list.push(format!("{} kept as {}", state.display(), kept.display()));
        }
    }
    let log = format!("{}: {}", p.display(), list.join("; "));
    // the message names the file that could not be read: the state file, if only that
    let file = match &bad_sides[..] {
        [state, ..] if !settings_bad => state.clone(),
        _ => p.to_path_buf(),
    };
    Loaded {
        config: value,
        file: Some(p.to_path_buf()),
        path: kept.is_some().then(|| p.to_path_buf()),
        note: Some(note.map_or(log.clone(), |n| format!("{n}; {log}"))),
        damaged: None,
        incomplete: Some(Incomplete { file, warnings, kept, newer }),
    }
}

/// The settings at start: the settings file; without one, the old settings in the registry if
/// there are any (Windows), else the defaults. Returns the file, where to save them
/// (see [`Loaded`]) and a note about what happened, if anything worth telling.
/// `file`: another settings file than the one in the config folder. `import`: take the
/// old settings even though the file exists; the old file is kept as
/// `<name>.bak` (numbered if there is one already). A failed import leaves the file alone and
/// starts with it. A settings file that cannot be read is set aside ([`Damaged`]); one that
/// can be read in parts only is copied before it is saved again ([`Incomplete`]).
pub fn load_config(file: Option<PathBuf>, import: Option<Import>) -> Loaded {
    let path = file.or_else(Config::default_path);
    let Some(p) = &path else {
        let note = "no config folder: settings are not saved".to_string();
        return Loaded::new(Config::default(), None, Some(note));
    };
    if let Some(i) = import {
        let imported = match &i {
            Import::Registry => Config::import_registry(),
            Import::RegFile(f) => Config::import_reg_file(f),
        };
        match imported {
            Ok(c) => {
                let mut note = String::from("settings imported");
                if portable::fs::is_file(p) {
                    let bak = spare_name(p, "bak");
                    match portable::fs::copy(p, &bak) {
                        Ok(_) => note += &format!(", old settings kept as {}", bak.display()),
                        // without the copy the file must stay: start with it unchanged
                        Err(e) => {
                            let note = format!("{}: {e}; not imported", bak.display());
                            return read(p, Some(note));
                        }
                    }
                }
                return Loaded::new(c, path, Some(note));
            }
            Err(e) => {
                let note = format!("import failed: {e}");
                return if portable::fs::is_file(p) {
                    read(p, Some(note))
                } else {
                    Loaded::new(Config::default(), path, Some(note))
                };
            }
        }
    }
    if portable::fs::is_file(p) {
        return read(p, None);
    }
    match Config::import_registry() {
        Ok(c) => Loaded::new(c, path, Some("settings imported from the registry".into())),
        // no old key (or no registry): the defaults
        Err(_) => Loaded::new(Config::default(), path, None),
    }
}

/// [`load_config`] for the core in a process of its own: of an existing settings file only
/// the core's files count, the settings and the state file; the window's files next to them
/// (written perhaps by a newer window) neither make the core take its settings for newer
/// nor change them (CC-19).
pub fn load_core_config(file: PathBuf) -> Loaded {
    if portable::fs::is_file(&file) {
        return read_of(&file, None, true);
    }
    load_config(Some(file), None)
}

/// The core's settings from the program's.
pub fn core_settings(c: &Config) -> Settings {
    Settings {
        channels: c.general.channels as usize,
        my_calls: c.my_calls.iter().map(|m| MyCall::new(&m.call, &m.ssids)).collect(),
        monitor: monitor_flags(&c.monitor),
        monitor_calls: c.monitor.filter_calls.clone(),
        monitor_radio: c.monitor.filter_port.clone(),
        incoming: c.general.incoming_connects,
        send_sid: c.extended.sid.send,
        hide_sent_sid: c.extended.sid.hide_sent,
        hide_received_sid: c.extended.sid.hide_received,
        local_echo: c.general.local_echo,
        timestamp: c.general.timestamp,
        greeting: crate::state::global_text(&c.texts, paxtypes::TextKind::Greeting),
        ui_radio: c.monitor.ui_port.clone(),
        ui_port: ui_port(c),
        ui_destination: c.monitor.ui_destination.clone(),
        ui_my_call: c.monitor.ui_my_call.clone(),
        version: paxon_base::version::RELEASE.to_string(),
        console_rows: c.general.console_rows as usize,
    }
}

/// The monitor switches of the settings as the core's monitor flags.
pub fn monitor_flags(m: &config::Monitor) -> u32 {
    use paxcore::monitor_flags as f;
    [
        (m.status, f::STATUS),
        (m.information, f::INFORMATION),
        (m.information_content, f::INFORMATION_CONTENT),
        (m.information_binary, f::INFORMATION_BINARY),
        (m.unproto, f::UNPROTO),
        (m.local, f::LOCAL),
        (m.port, f::PORT),
    ]
    .into_iter()
    .filter(|&(on, _)| on)
    .fold(0, |flags, (_, bit)| flags | bit)
}

/// The port of the UI frames: the device whose radio ID is stored as the UI port.
pub fn ui_port(c: &Config) -> Option<PortId> {
    let mut ports = ports(c).into_iter();
    ports.find(|(_, s)| s.info().id == c.monitor.ui_port).map(|(no, _)| PortId(no))
}

/// [`core_settings`] for devices that run as the ports `numbers` (one per device of the
/// settings, in their order) rather than as their place in the list.
pub fn core_settings_for_ports(c: &Config, numbers: &[PortId]) -> Settings {
    let mut s = core_settings(c);
    s.ui_port = ui_port(c).map(|no| numbers.get(no.0 as usize).copied().unwrap_or(no));
    s
}

/// The ports of the configured devices that are not disabled; the port number is the device's
/// place in the list.
pub fn ports(c: &Config) -> Vec<(u32, DeviceSpec)> {
    c.devices
        .iter()
        .enumerate()
        .filter(|(_, d)| !d.disabled)
        .filter_map(|(i, d)| device_spec(&d.kind).map(|s| (i as u32, s)))
        .collect()
}

/// The language of the system for the first start: German or English from the user's locale
/// (the POSIX locale `C` is English), None for any other (the language dialog asks then).
pub fn system_language() -> Option<&'static str> {
    language_of_locale(&system_locale())
}

/// "DE" or "EN" from a locale name ("de-DE", "de_AT.UTF-8", "en-US", "C.UTF-8"); None for
/// others.
pub fn language_of_locale(locale: &str) -> Option<&'static str> {
    let primary = locale.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
    match primary.as_str() {
        "de" => Some("DE"),
        "en" | "c" | "posix" => Some("EN"),
        _ => None,
    }
}

/// The user's locale: GetUserDefaultLocaleName on Windows, LC_ALL, LC_MESSAGES or LANG
/// elsewhere. With none of them set it is `C`, as POSIX has it; empty on macOS, where programs
/// started from the Finder never have one.
#[cfg(windows)]
fn system_locale() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    let mut buf = [0u16; 85];
    // SAFETY: the buffer holds LOCALE_NAME_MAX_LENGTH (85) characters
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..(n.max(1) as usize - 1)])
}

#[cfg(not(windows))]
fn system_locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_else(|| if cfg!(target_os = "macos") { "" } else { "C" }.to_string())
}

/// A link kept at the last end of the program, as stored with its device.
pub fn saved_link(port: PortId, s: &config::SavedConnection) -> SavedLink {
    SavedLink {
        port,
        handle: paxcore::LinkHandle(s.handle),
        l2: s.link.clone(),
        my_call: s.my_call.clone(),
        path: s.path.clone(),
        real_path: s.real_path.clone(),
        outgoing: s.outgoing,
        history: s.history.clone(),
        channel: s.channel.and_then(|c| ChannelNo::new(usize::try_from(c).ok()?)),
        station_type: s.station_type,
        local_echo: s.local_echo,
        bin_mode: s.binary_protocol,
        compression: s.compression,
        charset: s.charset,
        utf8: s.utf8,
    }
}

/// A link kept by the core at the end, to be stored with its device.
pub fn saved_connection(l: &SavedLink) -> config::SavedConnection {
    config::SavedConnection {
        handle: l.handle.0,
        path: l.path.clone(),
        real_path: l.real_path.clone(),
        my_call: l.my_call.clone(),
        outgoing: l.outgoing,
        history: l.history.clone(),
        channel: l.channel.map(|c| c.get() as u32),
        station_type: l.station_type,
        binary_protocol: l.bin_mode,
        compression: l.compression,
        charset: l.charset,
        utf8: l.utf8,
        local_echo: l.local_echo,
        link: l.l2.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specs::{LinkSpec, com_port_name, link_spec};
    use config::DeviceKind;
    use paxcore::testing::ch;
    use paxcore::{BinaryProtocol, StationType};

    /// The link ports of the configured devices, numbered as [`ports`].
    fn link_ports(c: &Config) -> Vec<(u32, LinkSpec)> {
        c.devices
            .iter()
            .enumerate()
            .filter_map(|(i, d)| link_spec(&d.kind, None).map(|s| (i as u32, s)))
            .collect()
    }

    /// Other stations see the release with its build in the SID: "{Paxon-4.0.4030-D}".
    #[test]
    fn the_sid_names_the_build() {
        let v = core_settings(&Config::default()).version;
        assert_eq!(v, paxon_base::version::RELEASE);
        let sid = paxcore::own_sid(&v, "D", true);
        assert_eq!(
            sid,
            format!("{{Paxon-{}.{}-D}}", paxon_base::version::VERSION, paxon_base::version::BUILD)
        );
    }

    #[test]
    fn import_replaces_the_file_and_keeps_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let mut old = Config::default();
        old.general.channels = 3;
        old.save(&file).unwrap();
        let reg = dir.path().join("paxon.reg");
        portable::fs::write(
            &reg,
            "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\Ulf Haueisen\\Paxon]\r\n\"SplashScreen\"=\"0\"\r\n",
        )
        .unwrap();
        let expected = Config::import_reg_file(&reg).unwrap();
        let l = load_config(Some(file.clone()), Some(Import::RegFile(reg.clone())));
        assert_eq!(l.config.to_toml().unwrap(), expected.to_toml().unwrap());
        assert_eq!(l.path.as_deref(), Some(file.as_path()));
        assert!(l.note.unwrap().contains("paxon.toml.bak"));
        assert!(l.damaged.is_none());
        let bak = Config::load(&dir.path().join("paxon.toml.bak")).unwrap();
        assert_eq!(bak.general.channels, 3);

        // a failed import starts with the file as it is
        let missing = Some(Import::RegFile(dir.path().join("missing.reg")));
        let l = load_config(Some(file.clone()), missing);
        assert_eq!(l.config.general.channels, 3);
        assert!(l.path.is_some());
        assert!(l.note.unwrap().starts_with("import failed"));

        // a second import keeps the first backup and numbers its own
        old.general.channels = 5;
        old.save(&file).unwrap();
        let l = load_config(Some(file.clone()), Some(Import::RegFile(reg)));
        assert!(l.note.unwrap().contains("paxon.toml.1.bak"));
        let first = Config::load(&dir.path().join("paxon.toml.bak")).unwrap();
        assert_eq!(first.general.channels, 3, "the first backup is not overwritten");
        let second = Config::load(&dir.path().join("paxon.toml.1.bak")).unwrap();
        assert_eq!(second.general.channels, 5);
    }

    /// A settings file that cannot be read is set aside unchanged; the program starts with
    /// the defaults, saves them in its place and has a message for the user.
    #[test]
    fn an_unreadable_settings_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let broken = b"[general]\nchannels = \"viele\xe4\n";
        portable::fs::write(&file, broken).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.path.as_deref(), Some(file.as_path()), "saved in its place");
        assert_eq!(l.data_folder(), Some(dir.path()));
        assert_eq!(l.config.to_toml().unwrap(), Config::default().to_toml().unwrap());
        let d = l.damaged.expect("reported");
        let aside = dir.path().join("paxon.toml.damaged");
        assert_eq!((d.file.as_path(), d.kept.as_deref()), (file.as_path(), Some(aside.as_path())));
        assert!(!d.error.is_empty());
        assert_eq!(portable::fs::read(&aside).unwrap(), broken);
        assert!(!file.exists(), "moved, not copied");
        let text = d.message();
        assert!(text.contains("paxon.toml.damaged") && text.contains(&d.error), "{text}");

        // the next broken file does not overwrite the one kept
        portable::fs::write(&file, b"= 1\n").unwrap();
        let l = load_config(Some(file.clone()), None);
        let second = dir.path().join("paxon.toml.1.damaged");
        assert_eq!(l.damaged.unwrap().kept.as_deref(), Some(second.as_path()));
        assert_eq!(portable::fs::read(&aside).unwrap(), broken);
        assert_eq!(portable::fs::read(&second).unwrap(), b"= 1\n");

        // also when an import was asked for and failed
        portable::fs::write(&file, b"= 2\n").unwrap();
        let missing = Some(Import::RegFile(dir.path().join("missing.reg")));
        let l = load_config(Some(file.clone()), missing);
        assert!(l.path.is_some());
        assert!(l.note.unwrap().starts_with("import failed"));
        assert!(l.damaged.unwrap().kept.unwrap().ends_with("paxon.toml.2.damaged"));
    }

    /// A settings file with a value and a device this version cannot read: the rest is
    /// taken, the user is told, and the file is copied unchanged before it is saved again.
    #[test]
    fn a_settings_file_read_in_parts_is_copied_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let mut good = Config::default();
        good.general.channels = 12;
        good.my_calls.push(config::MyCall { call: "DL1ABC".into(), ssids: vec![0] });
        good.devices.push(config::Device::new(DeviceKind::Flexnet(Default::default())));
        let text =
            good.to_toml().unwrap().replace("console_rows = 1250", "console_rows = \"many\"")
                + "\n[[devices]]\ntype = \"tfwin\"\n";
        assert!(text.contains("\"many\""));
        portable::fs::write(&file, &text).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.path.as_deref(), Some(file.as_path()), "saved in its place");
        assert!(l.damaged.is_none());
        // everything else is there
        assert_eq!(l.config.general.channels, 12);
        assert_eq!(l.config.general.console_rows, Config::default().general.console_rows);
        assert_eq!(l.config.my_calls, good.my_calls);
        assert_eq!(l.config.devices, good.devices);
        let i = l.incomplete.clone().expect("reported");
        let sections: Vec<&str> = i.warnings.iter().map(|w| w.section.as_str()).collect();
        assert_eq!(sections, ["general.console_rows", "devices[2]"]);
        let copy = dir.path().join("paxon.toml.broken");
        assert_eq!(i.kept.as_deref(), Some(copy.as_path()));
        assert_eq!(portable::fs::read_to_string(&copy).unwrap(), text, "the file as it was");
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), text, "untouched until saved");
        let message = l.report().unwrap();
        for part in ["paxon.toml.broken", "general.console_rows", "devices[2]", "tfwin"] {
            assert!(message.contains(part), "{part}: {message}");
        }
        assert!(l.note.as_ref().unwrap().contains("general.console_rows"));

        // written without them, the file has no more to report and nothing is copied again
        l.save_what_was_read().unwrap();
        let again = load_config(Some(file.clone()), None);
        assert!(again.incomplete.is_none() && again.report().is_none());
        assert_eq!(again.config, l.config);
        assert!(!dir.path().join("paxon.toml.1.broken").exists());

        // the next such file does not overwrite the copy; a value of a list entry counts too
        let next = "version = 1\n\n[[devices]]\ntype = \"kiss\"\nbaudrate = \"fast\"\n\n\
            [[devices]]\ntype = \"flexnet\"\n";
        portable::fs::write(&file, next).unwrap();
        let l = load_config(Some(file.clone()), None);
        let kinds: Vec<&DeviceKind> = l.config.devices.iter().map(|d| &d.kind).collect();
        assert!(matches!(kinds[..], [DeviceKind::Kiss(_), DeviceKind::Flexnet(_)]), "{kinds:?}");
        let i = l.incomplete.expect("reported");
        assert_eq!(i.warnings[0].section, "devices[1].baudrate");
        let second = dir.path().join("paxon.toml.1.broken");
        assert_eq!(i.kept.as_deref(), Some(second.as_path()));
        assert_eq!(portable::fs::read_to_string(&second).unwrap(), next);
        assert_eq!(portable::fs::read_to_string(&copy).unwrap(), text);
    }

    /// A settings file of a newer version is never written: the program runs with what it
    /// could read and does not save the settings, the data folder stays in use, and the
    /// user is told.
    #[test]
    fn a_settings_file_of_a_newer_version_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let newer = "version = 99\nfuture = true\n\n[general]\nchannels = 5\nmode = \"new\"\n";
        portable::fs::write(&file, newer).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.config.general.channels, 5);
        assert_eq!(l.path, None, "not saved");
        assert_eq!(l.file.as_deref(), Some(file.as_path()));
        assert_eq!(l.data_folder(), Some(dir.path()), "the data folder stays in use");
        assert!(l.damaged.is_none() && !l.channels_unknown());
        let i = l.incomplete.clone().expect("reported");
        assert_eq!((i.newer, i.kept.as_ref(), i.warnings.len()), (Some(99), None, 0));
        let message = l.report().unwrap();
        // (the language of the tests is German)
        for part in ["paxon.toml", "99", "nicht gespeichert"] {
            assert!(message.contains(part), "{part}: {message}");
        }
        assert!(l.note.as_ref().unwrap().contains("format 99"));
        // nothing was written or copied
        l.save_what_was_read().unwrap();
        let names: Vec<String> = portable::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["paxon.toml"]);
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), newer);

        // with values this version cannot read: they are listed too
        let newer = "version = 2\n\n[general]\nchannels = \"many\"\n";
        portable::fs::write(&file, newer).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!((l.path.as_ref(), l.channels_unknown()), (None, true));
        let message = l.report().unwrap();
        assert!(message.contains("general.channels"), "{message}");
        assert!(!dir.path().join("paxon.toml.broken").exists());
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), newer);
    }

    /// A state file that cannot be read (no UTF-8 here; also locked or no access) costs the
    /// run state only: the settings file is no damaged one and stays where it is, the state
    /// file is set aside as `.broken` and written afresh by the next save.
    #[test]
    fn an_unreadable_state_file_leaves_the_settings_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let mut good = Config::default();
        good.general.channels = 12;
        good.run.windows.main.x = Some(5);
        good.save(&file).unwrap();
        let settings = portable::fs::read(&file).unwrap();
        let state = config::state_path(&file);
        let broken = b"version = 1\n[windows.main]\nx = \"\xe4\"\n";
        portable::fs::write(&state, broken).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert!(l.damaged.is_none(), "{:?}", l.damaged);
        assert_eq!(l.path.as_deref(), Some(file.as_path()), "saved in its place");
        assert_eq!(l.config.general.channels, 12);
        assert_eq!(l.config.run.windows, config::Windows::default());
        assert!(!l.channels_unknown());
        assert_eq!(portable::fs::read(&file).unwrap(), settings, "the settings file stays");
        assert!(!dir.path().join("paxon.toml.damaged").exists());
        assert!(!dir.path().join("paxon.toml.broken").exists(), "nothing wrong with it");
        let aside = dir.path().join("state.toml.broken");
        assert_eq!(portable::fs::read(&aside).unwrap(), broken);
        let i = l.incomplete.clone().expect("reported");
        assert_eq!((i.file.as_path(), i.kept.as_deref()), (state.as_path(), Some(aside.as_path())));
        assert_eq!(i.warnings[0].section, "state.toml");
        let message = l.report().unwrap();
        assert!(message.contains("state.toml.broken"), "{message}");
        // saved, both files are read again as they should
        l.config.save(&file).unwrap();
        let again = load_config(Some(file.clone()), None);
        assert!(again.report().is_none());
        assert_eq!(again.config, l.config);
    }

    /// A `version` that names no format: the file is set aside as one that cannot be read,
    /// its format is not guessed.
    #[test]
    fn a_settings_file_with_a_version_that_is_none_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let text = "version = \"new\"\n\n[general]\nchannels = 5\n";
        portable::fs::write(&file, text).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.config.general.channels, Config::default().general.channels);
        assert!(l.incomplete.is_none());
        let d = l.damaged.expect("reported");
        let aside = dir.path().join("paxon.toml.damaged");
        assert_eq!(d.kept.as_deref(), Some(aside.as_path()));
        assert!(d.error.contains("version"), "{}", d.error);
        assert_eq!(portable::fs::read_to_string(&aside).unwrap(), text);
        assert_eq!((l.path.as_deref(), l.file.as_deref()), (Some(&*file), Some(&*file)));
    }

    /// Defaults in place of the number of channels: the channels that have a text buffer
    /// file are kept, so that the files are not removed as those of channels no longer
    /// there once the defaults are saved.
    #[test]
    fn channels_with_text_buffers_survive_settings_that_could_not_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let default = Config::default().general.channels;
        let channels = |text: &[u8], highest: Option<usize>| {
            portable::fs::write(&file, text).unwrap();
            let mut l = load_config(Some(file.clone()), None);
            l.keep_channels(highest);
            (l.channels_unknown(), l.config.general.channels)
        };
        // a file that cannot be read
        assert_eq!(channels(b"= 1\n", Some(12)), (true, 12));
        assert_eq!(channels(b"= 1\n", Some(3)), (true, default), "never fewer");
        assert_eq!(channels(b"= 1\n", None), (true, default));
        assert_eq!(channels(b"= 1\n", Some(255)), (true, config::MAX_CHANNELS));
        // the value, or its section, could not be read
        let bad_value = b"version = 1\n\n[general]\nchannels = \"many\"\n";
        assert_eq!(channels(bad_value, Some(12)), (true, 12));
        assert_eq!(channels(b"version = 1\ngeneral = 5\n", Some(12)), (true, 12));
        // the number is known: it stays, also below the buffers there are
        let other = b"version = 1\n\n[general]\nchannels = 4\nconsole_rows = \"many\"\n";
        assert_eq!(channels(other, Some(12)), (false, 4));
        assert_eq!(channels(b"version = 1\n\n[general]\nchannels = 4\n", Some(12)), (false, 4));
    }

    /// A greeting that was never set is the program's in its language, not a German one
    /// kept in the settings.
    #[test]
    fn the_greeting_follows_the_language_until_it_is_set() {
        use crate::state::settings_text;
        use i18n::Language::{English, German};
        use paxtypes::TextKind;
        let mut c = Config::default();
        assert_eq!(settings_text(&c.texts, TextKind::Greeting, English), "\nHello %n...\n");
        assert_eq!(settings_text(&c.texts, TextKind::Greeting, German), "\nHallo %n...\n");
        assert_eq!(settings_text(&c.texts, TextKind::End, English), "<Paxon>: Bye...\n");
        assert_eq!(settings_text(&c.texts, TextKind::Info, English), "");
        // as sent (the language of the tests is the default one, German)
        assert_eq!(core_settings(&c).greeting, "\rHallo %n...\r");
        // saving does not keep it
        let text = c.to_toml().unwrap();
        assert!(!text.contains("Hallo") && !text.contains("greeting"), "{text}");
        // one that is set stays in every language, also an empty one
        c.texts.greeting = Some("Moin\n".into());
        assert_eq!(settings_text(&c.texts, TextKind::Greeting, English), "Moin\n");
        assert_eq!(core_settings(&c).greeting, "Moin\r");
        c.texts.greeting = Some(String::new());
        assert_eq!(settings_text(&c.texts, TextKind::Greeting, English), "");
    }

    #[test]
    fn devices_become_ports() {
        let mut c = Config::default();
        c.devices.push(config::Device::new(DeviceKind::Flexnet(Default::default())));
        c.devices.push(config::Device::new(DeviceKind::Axudp(config::AxudpSettings {
            host: "127.0.0.1".into(),
            local_port: 10094,
            ..Default::default()
        })));
        c.monitor.ui_port = "AXUDP10094".into();
        let p = ports(&c);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, 1);
        assert_eq!(p[0].1.info().id, "AXUDP10094");
        assert_eq!(core_settings(&c).ui_port, Some(PortId(1)));
        let l = link_ports(&c);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0], (0, LinkSpec::Flexnet));
        assert!(!l[0].1.params().remote_after_idle);
        // a disabled device is no port, and no UI port either
        c.devices[1].disabled = true;
        assert!(ports(&c).is_empty());
        assert_eq!(core_settings(&c).ui_port, None);
    }

    #[test]
    fn language_of_the_locale() {
        assert_eq!(language_of_locale("de-DE"), Some("DE"));
        assert_eq!(language_of_locale("de_AT.UTF-8"), Some("DE"));
        assert_eq!(language_of_locale("en-US"), Some("EN"));
        assert_eq!(language_of_locale("fr-FR"), None);
        assert_eq!(language_of_locale("ca_ES.UTF-8"), None);
        // the POSIX locale is English
        assert_eq!(language_of_locale("C"), Some("EN"));
        assert_eq!(language_of_locale("C.UTF-8"), Some("EN"));
        assert_eq!(language_of_locale("POSIX"), Some("EN"));
        assert_eq!(language_of_locale(""), None);
        // Windows always names a locale, and without one the others have C; macOS may have none
        assert!(cfg!(target_os = "macos") || !system_locale().is_empty());
    }

    #[test]
    fn hostmode_devices_become_link_ports() {
        let mut c = Config::default();
        c.devices.push(config::Device::new(DeviceKind::HostmodeSerial(
            config::HostmodeSerialSettings {
                port: "COM3".into(),
                baudrate: 9600,
                init: vec!["T 25".into()],
                ..Default::default()
            },
        )));
        let l = link_ports(&c);
        assert_eq!(l.len(), 1);
        let LinkSpec::Hostmode(p) = &l[0].1 else { panic!("hostmode expected") };
        assert_eq!(p.port, com_port_name(3));
        assert_eq!(p.baudrate, 9600);
        assert_eq!(p.init, ["T 25"]);
        assert!(l[0].1.params().remote_after_idle);
        assert!(ports(&c).is_empty());
    }

    #[test]
    fn saved_links_round_trip() {
        let l = SavedLink {
            port: PortId(2),
            handle: paxcore::LinkHandle(5),
            l2: Some(ax25::LinkSnapshot {
                my: "DG1FAZ".into(),
                path: "DB0XYZ".into(),
                vs: 1,
                srtt: 1200,
                send: vec![vec![0x41, 0x42]],
                ..ax25::LinkSnapshot::default()
            }),
            my_call: "DG1FAZ".into(),
            path: "DB0XYZ".into(),
            real_path: "DB0XYZ".into(),
            outgoing: true,
            history: vec!["DB0XYZ".into()],
            channel: Some(ch(3)),
            station_type: StationType::Box,
            local_echo: false,
            bin_mode: Some(BinaryProtocol::Didadit),
            compression: true,
            charset: paxcore::Charset::Auto,
            utf8: true,
        };
        assert_eq!(saved_link(PortId(2), &saved_connection(&l)), l);
        let unknown =
            SavedLink { channel: None, station_type: StationType::Unknown, bin_mode: None, ..l };
        assert_eq!(saved_link(PortId(2), &saved_connection(&unknown)), unknown);
    }

    #[test]
    fn monitor_switches_become_flags() {
        use paxcore::monitor_flags as f;
        assert_eq!(monitor_flags(&config::Monitor::default()), f::DEFAULT);
        let m = config::Monitor { status: false, information_binary: true, ..Default::default() };
        assert_eq!(monitor_flags(&m), f::DEFAULT & !f::STATUS | f::INFORMATION_BINARY);
    }
}
