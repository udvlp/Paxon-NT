//! From the settings file to the core: the core's settings, the ports of the configured
//! devices.

use std::path::PathBuf;

use config::{Config, DeviceKind};
use devices::axudp::AxudpParams;
use devices::flexnet::FlexnetDevice;
use devices::hostmode::{HostmodeDevice, HostmodeParams};
use devices::tnc::{TncKind, TncParams};
use paxcore::{
    BinMode, IncomingConnect, LinkDevice, LinkOpener, LinkParams, MyCall, SavedLink, Settings,
    StationType,
};

use crate::ports::DeviceSpec;

/// Settings taken over again from the earlier Paxon (Delphi), replacing the settings file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// `HKCU\Software\Ulf Haueisen\Paxon` (Windows)
    Registry,
    /// an export of that key (.reg)
    RegFile(PathBuf),
}

/// The settings at start: the settings file; without one, the old settings in the registry if
/// there are any (Windows), else the defaults. Returns where to save them
/// (None: no config folder) and a note about what happened, if anything worth telling.
/// `file`: another settings file than the one in the config folder. `import`: take the
/// old settings even though the file exists; the old file is kept as
/// `<name>.bak`. A failed import leaves the file alone and starts with it.
pub fn load_config(
    file: Option<PathBuf>,
    import: Option<Import>,
) -> (Config, Option<PathBuf>, Option<String>) {
    let path = file.or_else(Config::default_path);
    let Some(p) = &path else {
        return (Config::default(), None, Some("no config folder: settings are not saved".into()));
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
                    let bak = p.with_extension("toml.bak");
                    match std::fs::copy(p, &bak) {
                        Ok(_) => note += &format!(", old settings kept as {}", bak.display()),
                        // without the copy the file must stay: start with it unchanged
                        Err(e) => {
                            return match Config::load(p) {
                                Ok(c) => {
                                    (c, path, Some(format!("{}: {e}; not imported", bak.display())))
                                }
                                Err(_) => (
                                    Config::default(),
                                    None,
                                    Some(format!("{}: {e}", bak.display())),
                                ),
                            };
                        }
                    }
                }
                return (c, path, Some(note));
            }
            Err(e) => {
                let note = format!("import failed: {e}");
                return match p.is_file().then(|| Config::load(p)) {
                    Some(Ok(c)) => (c, path, Some(note)),
                    Some(Err(_)) => (Config::default(), None, Some(note)),
                    None => (Config::default(), path, Some(note)),
                };
            }
        }
    }
    if p.is_file() {
        return match Config::load(p) {
            Ok(c) => (c, path, None),
            Err(e) => (Config::default(), None, Some(format!("{}: {e}", p.display()))),
        };
    }
    match Config::import_registry() {
        Ok(c) => (c, path, Some("settings imported from the registry".into())),
        // no old key (or no registry): the defaults
        Err(_) => (Config::default(), path, None),
    }
}

/// The core's settings from the program's.
pub fn core_settings(c: &Config) -> Settings {
    Settings {
        channels: c.general.channels as usize,
        my_calls: c.my_calls.iter().map(|m| MyCall::new(&m.call, &m.ssids)).collect(),
        monitor: monitor_flags(&c.monitor),
        incoming: match c.general.incoming_connects {
            config::IncomingConnect::Accept => IncomingConnect::Accept,
            config::IncomingConnect::Ignore => IncomingConnect::Ignore,
            config::IncomingConnect::Busy => IncomingConnect::Busy,
        },
        send_sid: c.extended.sid.send,
        hide_sent_sid: c.extended.sid.hide_sent,
        hide_received_sid: c.extended.sid.hide_received,
        local_echo: c.general.local_echo,
        timestamp: c.general.timestamp,
        greeting: crate::ext::wire_text(&c.texts.greeting),
        ui_radio: c.monitor.ui_port.clone(),
        ui_port: ui_port(c),
        ui_destination: c.monitor.ui_destination.clone(),
        ui_my_call: c.monitor.ui_my_call.clone(),
        version: crate::version::PRODUCT.to_string(),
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
pub fn ui_port(c: &Config) -> Option<u32> {
    ports(c).into_iter().find(|(_, s)| s.info().id == c.monitor.ui_port).map(|(no, _)| no)
}

/// [`core_settings`] for devices that run as the ports `numbers` (one per device of the
/// settings, in their order) rather than as their place in the list.
pub fn core_settings_for_ports(c: &Config, numbers: &[u32]) -> Settings {
    let mut s = core_settings(c);
    s.ui_port = ui_port(c).map(|no| numbers.get(no as usize).copied().unwrap_or(no));
    s
}

/// A device of the settings as a port; None for kinds not supported yet (FlexNet, hostmode).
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
        send_params: t.send_params,
        ax25: t.parameters.clone(),
    };
    match kind {
        DeviceKind::Axudp(a) => Some(DeviceSpec::Axudp(AxudpParams {
            host: a.host.clone(),
            remote_port: a.remote_port.clamp(1, 65535) as u16,
            local_port: a.local_port.clamp(1, 65535) as u16,
            keepalive: a.keepalive,
            ax25: a.parameters.clone(),
        })),
        DeviceKind::Kiss(t) => Some(DeviceSpec::Tnc(TncKind::Kiss, tnc(t))),
        DeviceKind::Sixpack(t) => Some(DeviceSpec::Tnc(TncKind::Sixpack, tnc(t))),
        DeviceKind::Flexnet | DeviceKind::HostmodeSerial(_) => None,
    }
}

/// The ports of the configured devices; the port number is the device's place in the list.
pub fn ports(c: &Config) -> Vec<(u32, DeviceSpec)> {
    c.devices
        .iter()
        .enumerate()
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
    if cfg!(windows) {
        format!("COM{n}")
    } else {
        // no COM numbers elsewhere: COM1 is the first serial port
        format!("/dev/ttyS{}", n.saturating_sub(1))
    }
}

/// The number of a port named "COMn".
pub fn com_number(port: &str) -> Option<u32> {
    port.strip_prefix("COM")?.parse().ok()
}

/// The serial port of a hostmode device on this system ("COMn" outside Windows is the n-th
/// serial port).
pub fn hostmode_port(h: &config::HostmodeSerialSettings) -> String {
    com_number(&h.port).map_or_else(|| h.port.clone(), com_port_name)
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
pub fn link_ports(c: &Config) -> Vec<(u32, LinkSpec)> {
    c.devices
        .iter()
        .enumerate()
        .filter_map(|(i, d)| link_spec(&d.kind).map(|s| (i as u32, s)))
        .collect()
}

/// A link kept at the last end of the program, as stored with its device.
pub fn saved_link(port: u32, s: &config::SavedConnection) -> SavedLink {
    SavedLink {
        port,
        handle: s.handle,
        l2: s.link_state.clone(),
        my_call: s.my_call.clone(),
        path: s.path.clone(),
        real_path: s.real_path.clone(),
        outgoing: s.outgoing,
        history: s.history.clone(),
        channel: s.channel.unwrap_or(0) as usize,
        station_type: match s.station_type {
            config::StationType::Unknown => StationType::Unknown,
            config::StationType::Digi => StationType::Digi,
            config::StationType::Box => StationType::Box,
            config::StationType::Convers => StationType::Convers,
            config::StationType::Terminal => StationType::Terminal,
            config::StationType::Cluster => StationType::Cluster,
        },
        local_echo: s.local_echo,
        bin_mode: match s.binary_protocol {
            None => BinMode::Unknown,
            Some(config::BinaryProtocol::Text) => BinMode::Text,
            Some(config::BinaryProtocol::AutoBin) => BinMode::AutoBin,
            Some(config::BinaryProtocol::Didadit) => BinMode::Didadit,
        },
    }
}

/// A link kept by the core at the end, to be stored with its device.
pub fn saved_connection(l: &SavedLink) -> config::SavedConnection {
    config::SavedConnection {
        handle: l.handle,
        path: l.path.clone(),
        real_path: l.real_path.clone(),
        my_call: l.my_call.clone(),
        outgoing: l.outgoing,
        history: l.history.clone(),
        channel: (l.channel > 0).then_some(l.channel as u32),
        station_type: match l.station_type {
            StationType::Unknown => config::StationType::Unknown,
            StationType::Digi => config::StationType::Digi,
            StationType::Box => config::StationType::Box,
            StationType::Convers => config::StationType::Convers,
            StationType::Terminal => config::StationType::Terminal,
            StationType::Cluster => config::StationType::Cluster,
        },
        binary_protocol: match l.bin_mode {
            BinMode::Unknown => None,
            BinMode::Text => Some(config::BinaryProtocol::Text),
            BinMode::AutoBin => Some(config::BinaryProtocol::AutoBin),
            BinMode::Didadit => Some(config::BinaryProtocol::Didadit),
        },
        local_echo: l.local_echo,
        link_state: l.l2.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let (c, path, note) = load_config(Some(file.clone()), Some(Import::RegFile(reg)));
        assert_eq!(c.to_toml().unwrap(), expected.to_toml().unwrap());
        assert_eq!(path.as_deref(), Some(file.as_path()));
        assert!(note.unwrap().contains("paxon.toml.bak"));
        let bak = Config::load(&dir.path().join("paxon.toml.bak")).unwrap();
        assert_eq!(bak.general.channels, 3);

        // a failed import starts with the file as it is
        let missing = Some(Import::RegFile(dir.path().join("missing.reg")));
        let (c, path, note) = load_config(Some(file.clone()), missing);
        assert_eq!(c.general.channels, 3);
        assert!(path.is_some());
        assert!(note.unwrap().starts_with("import failed"));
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
        assert_eq!(core_settings(&c).ui_port, Some(1));
        let l = link_ports(&c);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0], (0, LinkSpec::Flexnet));
        assert!(!l[0].1.params().remote_after_idle);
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
            port: 2,
            handle: 5,
            l2: vec!["V=1".into(), "I=00 41,42".into()],
            my_call: "DG1FAZ".into(),
            path: "DB0XYZ".into(),
            real_path: "DB0XYZ".into(),
            outgoing: true,
            history: vec!["DB0XYZ".into()],
            channel: 3,
            station_type: StationType::Box,
            local_echo: false,
            bin_mode: paxcore::BinMode::Didadit,
        };
        assert_eq!(saved_link(2, &saved_connection(&l)), l);
        let unknown = SavedLink {
            channel: 0,
            station_type: StationType::Unknown,
            bin_mode: BinMode::Unknown,
            ..l
        };
        assert_eq!(saved_link(2, &saved_connection(&unknown)), unknown);
    }

    #[test]
    fn monitor_switches_become_flags() {
        use paxcore::monitor_flags as f;
        assert_eq!(monitor_flags(&config::Monitor::default()), f::DEFAULT);
        let m = config::Monitor { status: false, information_binary: true, ..Default::default() };
        assert_eq!(monitor_flags(&m), f::DEFAULT & !f::STATUS | f::INFORMATION_BINARY);
    }
}
