//! From the settings file to the core: the core's settings, the ports of the configured
//! devices.

use std::path::PathBuf;

use config::{Config, DeviceKind};
use devices::axudp::AxudpParams;
use devices::flexnet::FlexnetDevice;
use devices::hostmode::{HostmodeDevice, HostmodeParams};
use devices::kiss::mode::KissMode;
use devices::tnc::{TncKind, TncParams};
use paxcore::{ChannelNo, LinkDevice, LinkOpener, LinkParams, MyCall, PortId, SavedLink, Settings};

use crate::ports::DeviceSpec;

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
            let dir = self.data_folder().map(crate::host::text_buffers);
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
        if !candidate.exists() {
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
            std::fs::rename(p, &aside)
                .or_else(|_| std::fs::copy(p, &aside).map(|_| ()))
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
                ok &= std::fs::copy(p, &copy).is_ok();
                aside.push(copy);
            }
            for state in &bad_sides {
                let moved = spare_name(state, "broken");
                ok &= std::fs::rename(state, &moved)
                    .or_else(|_| std::fs::copy(state, &moved).map(|_| ()))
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
                if p.is_file() {
                    let bak = spare_name(p, "bak");
                    match std::fs::copy(p, &bak) {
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
                return if p.is_file() {
                    read(p, Some(note))
                } else {
                    Loaded::new(Config::default(), path, Some(note))
                };
            }
        }
    }
    if p.is_file() {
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
    if file.is_file() {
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
        greeting: crate::ext::global_text(&c.texts, paxtypes::TextKind::Greeting),
        ui_radio: c.monitor.ui_port.clone(),
        ui_port: ui_port(c),
        ui_destination: c.monitor.ui_destination.clone(),
        ui_my_call: c.monitor.ui_my_call.clone(),
        version: crate::version::RELEASE.to_string(),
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

/// The layer 2 parameters of a frame port: the stored text, and how T2 follows the air time
/// (AXUDP: not at all; AATiS and PR430: the speed of the mode; KISS, 6PACK, Direwolf and the
/// AATiS satellite modes: measured), and the AX.25 version (AXUDP connects with AX.25 2.2
/// unless the text sets @V). None for devices without them.
pub fn ax25_params(kind: &DeviceKind) -> Option<ax25::Params> {
    use ax25::AirTime;
    use devices::pr430::Mode;
    let (text, air) = match kind {
        DeviceKind::Axudp(a) => (&a.parameters, AirTime::Off),
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) => (&t.parameters, AirTime::Learn),
        DeviceKind::Aatis(t) => (
            &t.parameters,
            match t.baudrate {
                9600 | 4800 | 1200 => AirTime::Rate(t.baudrate),
                _ => AirTime::Learn,
            },
        ),
        DeviceKind::Pr430(p) => (
            &p.parameters,
            match Mode::from_number(p.mode) {
                Some(Mode::Fsk) => AirTime::Rate(9600),
                Some(Mode::Afsk) => AirTime::Rate(1200),
                _ => AirTime::Learn,
            },
        ),
        DeviceKind::Direwolf(d) => (&d.parameters, AirTime::Learn),
        DeviceKind::Agwpe(a) => (&a.parameters, AirTime::Learn),
        DeviceKind::Soundmodem(s) => (&s.parameters, AirTime::Rate(s.baudrate)),
        _ => return None,
    };
    let p = ax25::Params::parse(text);
    let version = match kind {
        DeviceKind::Axudp(_) => p.version.or(Some(default_ax25_version(true))),
        _ => p.version,
    };
    Some(ax25::Params { air, version, ..p })
}

/// The AX.25 version of a frame port whose parameters set none (@V): AXUDP connects with
/// SABME, radio ports with SABM and accept 2.2 (the engine's default, so their parameters
/// keep none).
pub fn default_ax25_version(axudp: bool) -> ax25::Version {
    if axudp { ax25::Version::Connect } else { ax25::Version::Accept }
}

/// A device of the settings as a frame port; None for the link-port kinds (FlexNet,
/// hostmode), which [`link_spec`] gives.
pub fn device_spec(kind: &DeviceKind) -> Option<DeviceSpec> {
    let byte = |v: u32| v.min(255) as u8;
    let tnc = |t: &config::TncSettings| TncParams {
        port: t.port.clone(),
        baudrate: t.baudrate,
        rts_cts: t.rts_cts,
        tx_delay: byte(t.tx_delay),
        persistence: byte(t.persistence),
        slot_time: byte(t.slot_time),
        tx_tail: byte(t.tx_tail),
        full_duplex: t.full_duplex,
        kiss_port: t.kiss_port.min(15) as u8,
        checksum: t.kiss_checksum,
        mode: KissMode {
            init: t.kiss_init.clone(),
            leave: t.kiss_leave,
            exit: t.kiss_exit.clone(),
        },
        send_params: t.send_params,
        ax25: t.parameters.clone(),
        launch: None,
        sound: None,
        login: None,
    };
    match kind {
        DeviceKind::Axudp(a) => Some(DeviceSpec::Axudp(AxudpParams {
            host: a.host.clone(),
            name: a.name.clone(),
            remote_port: a.remote_port.clamp(1, 65535) as u16,
            local_port: a.local_port.clamp(1, 65535) as u16,
            keepalive: a.keepalive,
            ax25: a.parameters.clone(),
        })),
        DeviceKind::Kiss(t) => Some(DeviceSpec::Tnc(TncKind::Kiss, Box::new(tnc(t)))),
        DeviceKind::Sixpack(t) => Some(DeviceSpec::Tnc(TncKind::Sixpack, Box::new(tnc(t)))),
        DeviceKind::Aatis(t) => Some(DeviceSpec::Tnc(TncKind::Aatis, Box::new(tnc(t)))),
        DeviceKind::Pr430(p) => {
            let radio = devices::pr430::Radio {
                frequency: p.frequency,
                shift: p.shift,
                mode: devices::pr430::Mode::from_number(p.mode)
                    .filter(|&m| m != devices::pr430::Mode::Fm),
                power: p.power.min(3) as u8,
            };
            let params = TncParams {
                port: p.port.clone(),
                baudrate: devices::pr430::BAUDRATE,
                rts_cts: false,
                tx_delay: byte(p.tx_delay),
                persistence: byte(p.persistence),
                slot_time: byte(p.slot_time),
                full_duplex: false,
                ax25: p.parameters.clone(),
                ..TncParams::default()
            };
            Some(DeviceSpec::Tnc(TncKind::Pr430(radio), Box::new(params)))
        }
        DeviceKind::Direwolf(d) => Some(DeviceSpec::Tnc(
            TncKind::Direwolf,
            Box::new(TncParams {
                port: devices::tnc::tcp_address(&d.host, d.port.clamp(1, 65535) as u16),
                tx_delay: byte(d.tx_delay),
                persistence: byte(d.persistence),
                slot_time: byte(d.slot_time),
                tx_tail: byte(d.tx_tail),
                full_duplex: d.full_duplex,
                kiss_port: d.kiss_port.min(15) as u8,
                send_params: d.send_params,
                ax25: d.parameters.clone(),
                launch: d.start.then(|| devices::launch::Launch {
                    program: d.program.clone(),
                    config: d.config_file.clone(),
                }),
                ..TncParams::default()
            }),
        )),
        DeviceKind::Agwpe(a) => Some(DeviceSpec::Tnc(
            TncKind::Agwpe,
            Box::new(TncParams {
                port: devices::tnc::tcp_address(&a.host, a.port.clamp(1, 65535) as u16),
                // (the server counts its radio ports from 1, the interface from 0)
                kiss_port: (a.radio_port.clamp(1, config::AGWPE_MAX_RADIO_PORT) - 1) as u8,
                login: (!a.user.is_empty()).then(|| devices::agwpe::Login {
                    user: a.user.clone(),
                    password: a.password.clone(),
                }),
                ax25: a.parameters.clone(),
                ..TncParams::default()
            }),
        )),
        DeviceKind::Soundmodem(s) => {
            use devices::ptt::{PttKind, PttParams};
            let kind = match s.ptt {
                config::PttMethod::None => PttKind::None,
                config::PttMethod::Rts => PttKind::Rts,
                config::PttMethod::Dtr => PttKind::Dtr,
                config::PttMethod::Cm108 => PttKind::Cm108,
            };
            let address = |a: u32| a.clamp(1, config::CIV_MAX_ADDRESS) as u8;
            let civ = s.civ.as_ref().map(|c| devices::civ::CivParams {
                address: address(c.address),
                own: address(c.own),
                baudrate: c.baudrate.max(300),
            });
            let kind = if civ.is_some() { PttKind::Civ } else { kind };
            let side = |c| match c {
                config::SoundChannel::Left => devices::soundmodem::Side::Left,
                config::SoundChannel::Right => devices::soundmodem::Side::Right,
            };
            let sound = devices::soundmodem::SoundParams {
                input: s.input.clone(),
                input_side: side(s.input_channel),
                output: s.output.clone(),
                output_side: s.output_channel.map(side),
                number: s.number,
                ptt: PttParams {
                    kind,
                    port: s.ptt_port.trim().to_string(),
                    gpio: s.gpio.clamp(1, 8) as u8,
                    civ: civ.unwrap_or_default(),
                },
                level: s.level.clamp(1, 100) as u8,
                fec: match s.fec {
                    config::SoundmodemFec::None => devices::soundmodem::Fec::None,
                    config::SoundmodemFec::Fx25 => devices::soundmodem::Fec::Fx25,
                    config::SoundmodemFec::Il2p => devices::soundmodem::Fec::Il2p,
                    config::SoundmodemFec::Il2pCrc => devices::soundmodem::Fec::Il2pCrc,
                },
            };
            Some(DeviceSpec::Tnc(
                TncKind::Soundmodem,
                Box::new(TncParams {
                    baudrate: s.baudrate,
                    tx_delay: byte(s.tx_delay),
                    persistence: byte(s.persistence),
                    slot_time: byte(s.slot_time),
                    tx_tail: byte(s.tx_tail),
                    full_duplex: s.full_duplex,
                    ax25: s.parameters.clone(),
                    sound: Some(sound),
                    ..TncParams::default()
                }),
            ))
        }
        DeviceKind::Flexnet | DeviceKind::HostmodeSerial(_) => None,
    }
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

/// A device whose layer 2 runs outside Paxon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkSpec {
    Hostmode(HostmodeParams),
    Flexnet,
}

impl LinkSpec {
    /// What the core calls to open the device.
    pub fn opener(self) -> LinkOpener {
        match self {
            LinkSpec::Hostmode(p) => Box::new(move |sink, startup| {
                Box::new(HostmodeDevice::open(p, startup, sink)) as Box<dyn LinkDevice>
            }),
            LinkSpec::Flexnet => Box::new(|sink, startup| {
                Box::new(FlexnetDevice::open(startup, sink)) as Box<dyn LinkDevice>
            }),
        }
    }

    /// Hostmode TNCs deliver the data of a link received before Paxon started first; remote
    /// commands count only after that. FlexNet has no such backlog.
    pub fn params(&self) -> LinkParams {
        LinkParams { remote_after_idle: matches!(self, LinkSpec::Hostmode(_)) }
    }
}

/// The language of the system for the first start: German
/// or English from the user's locale, None for any other (the language dialog asks then).
pub fn system_language() -> Option<&'static str> {
    language_of_locale(&system_locale())
}

/// "DE" or "EN" from a locale name ("de-DE", "de_AT.UTF-8", "en-US"); None for others.
pub fn language_of_locale(locale: &str) -> Option<&'static str> {
    let primary = locale.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
    match primary.as_str() {
        "de" => Some("DE"),
        "en" => Some("EN"),
        _ => None,
    }
}

/// The user's locale: GetUserDefaultLocaleName on Windows, LC_ALL, LC_MESSAGES or LANG elsewhere.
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
        .unwrap_or_default()
}

/// The serial port with the COM number `n` on this system.
pub fn com_port_name(n: u32) -> String {
    com_port_name_on(n, cfg!(windows))
}

/// The serial port with the COM number `n` on Windows (`windows`) or another system.
pub fn com_port_name_on(n: u32, windows: bool) -> String {
    if windows {
        format!("COM{n}")
    } else {
        // no COM numbers elsewhere: COM1 is the first serial port
        format!("/dev/ttyS{}", n.saturating_sub(1))
    }
}

/// The number of a port named "COMn" (case ignored, as Windows does).
pub use devices::tnc::com_number;

/// The serial port of a hostmode device on this system ("COMn" outside Windows is the n-th
/// serial port).
pub fn hostmode_port(h: &config::HostmodeSerialSettings) -> String {
    hostmode_port_on(h, cfg!(windows))
}

/// [`hostmode_port`] on Windows (`windows`) or another system: that of the core.
pub fn hostmode_port_on(h: &config::HostmodeSerialSettings, windows: bool) -> String {
    com_number(&h.port).map_or_else(|| h.port.clone(), |n| com_port_name_on(n, windows))
}

/// A link device of the settings; None for frame devices.
pub fn link_spec(kind: &DeviceKind) -> Option<LinkSpec> {
    match kind {
        DeviceKind::HostmodeSerial(h) => Some(LinkSpec::Hostmode(HostmodeParams {
            port: hostmode_port(h),
            baudrate: h.baudrate,
            init: h.init.clone(),
            deinit: h.deinit.clone(),
        })),
        DeviceKind::Flexnet => Some(LinkSpec::Flexnet),
        _ => None,
    }
}

/// The link ports of the configured devices, numbered as [`ports`].
#[cfg(test)]
fn link_ports(c: &Config) -> Vec<(u32, LinkSpec)> {
    c.devices
        .iter()
        .enumerate()
        .filter_map(|(i, d)| link_spec(&d.kind).map(|s| (i as u32, s)))
        .collect()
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
        local_echo: l.local_echo,
        link: l.l2.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxcore::testing::ch;
    use paxcore::{BinaryProtocol, StationType};

    /// Other stations see the release with its build in the SID: "{Paxon-4.0.4030-D}".
    #[test]
    fn the_sid_names_the_build() {
        let v = core_settings(&Config::default()).version;
        assert_eq!(v, crate::version::RELEASE);
        let sid = paxcore::own_sid(&v, "D", true);
        assert_eq!(
            sid,
            format!("{{Paxon-{}.{}-D}}", crate::version::VERSION, crate::version::BUILD)
        );
    }

    #[test]
    fn t2_follows_the_air_time_of_radio_devices() {
        use ax25::AirTime;
        use config::{AxudpSettings, Pr430Settings, TncSettings};
        let air = |k: DeviceKind| ax25_params(&k).map(|p| p.air);
        assert_eq!(air(DeviceKind::Axudp(AxudpSettings::default())), Some(AirTime::Off));
        assert_eq!(air(DeviceKind::Kiss(TncSettings::default())), Some(AirTime::Learn));
        let aatis = |baudrate| DeviceKind::Aatis(TncSettings { baudrate, ..Default::default() });
        assert_eq!(air(aatis(4800)), Some(AirTime::Rate(4800)));
        assert_eq!(air(aatis(9612)), Some(AirTime::Learn), "satellite mode");
        let pr430 = |mode| DeviceKind::Pr430(Pr430Settings { mode, ..Default::default() });
        assert_eq!(air(pr430(2)), Some(AirTime::Rate(1200)));
        assert_eq!(air(pr430(0)), Some(AirTime::Learn), "mode left as it is");
        // the stored text is read as before
        let p = ax25_params(&DeviceKind::Kiss(TncSettings::default())).unwrap();
        assert_eq!(p.to_text(), ax25::Params::parse(config::DEFAULT_AX25_PARAMETERS).to_text());
    }

    #[test]
    fn axudp_connects_with_ax25_2_2_unless_the_text_says_otherwise() {
        use ax25::Version;
        use config::{AxudpSettings, TncSettings};
        let version = |k: DeviceKind| ax25_params(&k).unwrap().ax25_version();
        assert_eq!(version(DeviceKind::Axudp(AxudpSettings::default())), Version::Connect);
        assert_eq!(version(DeviceKind::Kiss(TncSettings::default())), Version::Accept);
        let parameters = format!("{}\n@V 0", config::DEFAULT_AX25_PARAMETERS);
        let axudp = AxudpSettings { parameters: parameters.clone(), ..Default::default() };
        assert_eq!(version(DeviceKind::Axudp(axudp)), Version::V20);
        let kiss = TncSettings { parameters, ..Default::default() };
        assert_eq!(version(DeviceKind::Kiss(kiss)), Version::V20);
    }

    #[test]
    fn import_replaces_the_file_and_keeps_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let mut old = Config::default();
        old.general.channels = 3;
        old.save(&file).unwrap();
        let reg = dir.path().join("paxon.reg");
        std::fs::write(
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
        std::fs::write(&file, broken).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.path.as_deref(), Some(file.as_path()), "saved in its place");
        assert_eq!(l.data_folder(), Some(dir.path()));
        assert_eq!(l.config.to_toml().unwrap(), Config::default().to_toml().unwrap());
        let d = l.damaged.expect("reported");
        let aside = dir.path().join("paxon.toml.damaged");
        assert_eq!((d.file.as_path(), d.kept.as_deref()), (file.as_path(), Some(aside.as_path())));
        assert!(!d.error.is_empty());
        assert_eq!(std::fs::read(&aside).unwrap(), broken);
        assert!(!file.exists(), "moved, not copied");
        let text = d.message();
        assert!(text.contains("paxon.toml.damaged") && text.contains(&d.error), "{text}");

        // the next broken file does not overwrite the one kept
        std::fs::write(&file, b"= 1\n").unwrap();
        let l = load_config(Some(file.clone()), None);
        let second = dir.path().join("paxon.toml.1.damaged");
        assert_eq!(l.damaged.unwrap().kept.as_deref(), Some(second.as_path()));
        assert_eq!(std::fs::read(&aside).unwrap(), broken);
        assert_eq!(std::fs::read(&second).unwrap(), b"= 1\n");

        // also when an import was asked for and failed
        std::fs::write(&file, b"= 2\n").unwrap();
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
        good.devices.push(config::Device::new(DeviceKind::Flexnet));
        let text =
            good.to_toml().unwrap().replace("console_rows = 1250", "console_rows = \"many\"")
                + "\n[[devices]]\ntype = \"tfwin\"\n";
        assert!(text.contains("\"many\""));
        std::fs::write(&file, &text).unwrap();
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
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), text, "the file as it was");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text, "untouched until saved");
        let message = l.report().unwrap();
        for part in ["paxon.toml.broken", "general.console_rows", "devices[2]", "tfwin"] {
            assert!(message.contains(part), "{part}: {message}");
        }
        assert!(l.note.unwrap().contains("general.console_rows"));

        // saved, the file has no more to report and nothing is copied again
        l.config.save(&file).unwrap();
        let again = load_config(Some(file.clone()), None);
        assert!(again.incomplete.is_none() && again.report().is_none());
        assert_eq!(again.config, l.config);
        assert!(!dir.path().join("paxon.toml.1.broken").exists());

        // the next such file does not overwrite the copy; a value of a list entry counts too
        let next = "version = 1\n\n[[devices]]\ntype = \"kiss\"\nbaudrate = \"fast\"\n\n\
            [[devices]]\ntype = \"flexnet\"\n";
        std::fs::write(&file, next).unwrap();
        let l = load_config(Some(file.clone()), None);
        let kinds: Vec<&DeviceKind> = l.config.devices.iter().map(|d| &d.kind).collect();
        assert!(matches!(kinds[..], [DeviceKind::Kiss(_), DeviceKind::Flexnet]), "{kinds:?}");
        let i = l.incomplete.expect("reported");
        assert_eq!(i.warnings[0].section, "devices[1].baudrate");
        let second = dir.path().join("paxon.toml.1.broken");
        assert_eq!(i.kept.as_deref(), Some(second.as_path()));
        assert_eq!(std::fs::read_to_string(&second).unwrap(), next);
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), text);
    }

    /// A settings file of a newer version is never written: the program runs with what it
    /// could read and does not save the settings, the data folder stays in use, and the
    /// user is told.
    #[test]
    fn a_settings_file_of_a_newer_version_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("paxon.toml");
        let newer = "version = 99\nfuture = true\n\n[general]\nchannels = 5\nmode = \"new\"\n";
        std::fs::write(&file, newer).unwrap();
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
        assert!(l.note.unwrap().contains("format 99"));
        // nothing was written or copied
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["paxon.toml"]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);

        // with values this version cannot read: they are listed too
        let newer = "version = 2\n\n[general]\nchannels = \"many\"\n";
        std::fs::write(&file, newer).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!((l.path.as_ref(), l.channels_unknown()), (None, true));
        let message = l.report().unwrap();
        assert!(message.contains("general.channels"), "{message}");
        assert!(!dir.path().join("paxon.toml.broken").exists());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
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
        let settings = std::fs::read(&file).unwrap();
        let state = config::state_path(&file);
        let broken = b"version = 1\n[windows.main]\nx = \"\xe4\"\n";
        std::fs::write(&state, broken).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert!(l.damaged.is_none(), "{:?}", l.damaged);
        assert_eq!(l.path.as_deref(), Some(file.as_path()), "saved in its place");
        assert_eq!(l.config.general.channels, 12);
        assert_eq!(l.config.run.windows, config::Windows::default());
        assert!(!l.channels_unknown());
        assert_eq!(std::fs::read(&file).unwrap(), settings, "the settings file stays");
        assert!(!dir.path().join("paxon.toml.damaged").exists());
        assert!(!dir.path().join("paxon.toml.broken").exists(), "nothing wrong with it");
        let aside = dir.path().join("state.toml.broken");
        assert_eq!(std::fs::read(&aside).unwrap(), broken);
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
        std::fs::write(&file, text).unwrap();
        let l = load_config(Some(file.clone()), None);
        assert_eq!(l.config.general.channels, Config::default().general.channels);
        assert!(l.incomplete.is_none());
        let d = l.damaged.expect("reported");
        let aside = dir.path().join("paxon.toml.damaged");
        assert_eq!(d.kept.as_deref(), Some(aside.as_path()));
        assert!(d.error.contains("version"), "{}", d.error);
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), text);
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
            std::fs::write(&file, text).unwrap();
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
        use crate::ext::settings_text;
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
        c.devices.push(config::Device::new(DeviceKind::Flexnet));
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
        assert_eq!(language_of_locale("C"), None);
        assert_eq!(language_of_locale(""), None);
        // Windows always names a locale
        assert!(!cfg!(windows) || !system_locale().is_empty());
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
