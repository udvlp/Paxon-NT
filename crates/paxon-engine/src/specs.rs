//! What the devices of the settings are for the core: a frame port of the `devices` crate
//! ([`DeviceSpec`]) with its layer 2 parameters, or a device with a layer 2 of its own
//! ([`LinkSpec`]).

use std::path::Path;

use config::DeviceKind;
use devices::addon::{AddonDevice, AddonParams, SoundParams};
use devices::axip::{AxipDevice, AxipParams};
use devices::axudp::{AxudpDevice, AxudpParams, AxudpUsersDevice, AxudpUsersParams};
use devices::flexnet::FlexnetDevice;
use devices::hostmode::{HostmodeDevice, HostmodeParams, ScsSettings};
use devices::ipkiss::{IpkissDevice, IpkissParams};
use devices::kiss::mode::KissMode;
use devices::tnc::{TncDevice, TncKind, TncParams};
use devices::{Device, EventSink};
use paxcore::{Calibration, LinkDevice, LinkOpener, LinkParams, PortInfo};
use paxon_addon::description::{self, Fault};

/// What to open.
#[derive(Clone, Debug)]
pub enum DeviceSpec {
    Axudp(AxudpParams),
    AxudpUsers(AxudpUsersParams),
    Axip(AxipParams),
    Ipkiss(IpkissParams),
    Tnc(TncKind, Box<TncParams>),
    /// The port of another Paxon: what it tells about itself, and its layer 2 parameters. The
    /// core opens it by itself ([`crate::ports::Borrow`]).
    Paxon(PortInfo, String),
}

impl DeviceSpec {
    /// What the port tells the core once it is open.
    pub fn info(&self) -> PortInfo {
        match self {
            DeviceSpec::Axudp(p) => PortInfo {
                name: p.radio_name(),
                id: p.radio_id(),
                ready_text: p.ready_text(),
                ..Default::default()
            },
            DeviceSpec::AxudpUsers(p) => PortInfo {
                name: p.radio_name(),
                id: p.radio_id(),
                ready_text: p.ready_text(),
                ..Default::default()
            },
            DeviceSpec::Axip(p) => PortInfo {
                name: p.radio_name(),
                id: p.radio_id(),
                ready_text: p.ready_text(),
                ..Default::default()
            },
            DeviceSpec::Ipkiss(p) => PortInfo {
                name: p.radio_name(),
                id: p.radio_id(),
                ready_text: String::new(),
                ..Default::default()
            },
            DeviceSpec::Tnc(k, p) => PortInfo {
                name: p.radio_name(*k),
                id: p.radio_id(*k),
                ready_text: p.ready_text_for(*k),
                ..Default::default()
            },
            DeviceSpec::Paxon(info, _) => info.clone(),
        }
    }

    /// The layer 2 parameters stored with the device (TheFirmware notation).
    pub fn ax25_text(&self) -> &str {
        match self {
            DeviceSpec::Axudp(p) => &p.ax25,
            DeviceSpec::AxudpUsers(p) => &p.ax25,
            DeviceSpec::Axip(p) => &p.ax25,
            DeviceSpec::Ipkiss(p) => &p.ax25,
            DeviceSpec::Tnc(_, p) => &p.ax25,
            DeviceSpec::Paxon(_, ax25) => ax25,
        }
    }

    /// None: not a device of the `devices` crate.
    pub(crate) fn start(&self, events: EventSink) -> Option<Box<dyn Device>> {
        Some(match self {
            DeviceSpec::Axudp(p) => Box::new(AxudpDevice::open(p.clone(), events)),
            DeviceSpec::AxudpUsers(p) => Box::new(AxudpUsersDevice::open(p.clone(), events)),
            DeviceSpec::Axip(p) => Box::new(AxipDevice::open(p.clone(), events)),
            DeviceSpec::Ipkiss(p) => Box::new(IpkissDevice::open(p.clone(), events)),
            DeviceSpec::Tnc(k, p) => Box::new(TncDevice::open(*k, TncParams::clone(p), events)),
            DeviceSpec::Paxon(..) => return None,
        })
    }
}

/// A device of the settings as a frame port; None for the link-port kinds (FlexNet,
/// hostmode, extensions), which [`link_spec`] gives.
pub fn device_spec(kind: &DeviceKind) -> Option<DeviceSpec> {
    let byte = |v: u32| v.min(255) as u8;
    let tnc = |t: &config::TncSettings| TncParams {
        port: t.port.clone(),
        name: t.name.clone(),
        baudrate: t.baudrate,
        rts_cts: t.rts_cts,
        tx_delay: byte(t.tx_delay),
        persistence: byte(t.persistence),
        slot_time: byte(t.slot_time),
        tx_tail: byte(config::TX_TAIL),
        full_duplex: t.full_duplex,
        kiss_port: t.kiss_port.min(15) as u8,
        checksum: t.kiss_checksum,
        ack: t.kiss_ack,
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
        DeviceKind::AxudpUsers(a) => Some(DeviceSpec::AxudpUsers(AxudpUsersParams {
            name: a.name.clone(),
            local_port: a.local_port.clamp(1, 65535) as u16,
            direct: a.direct,
            login: a.login,
            // (the core's own side has it: `ports::Devices`)
            file: None,
            ax25: a.parameters.clone(),
        })),
        DeviceKind::Axip(a) => Some(DeviceSpec::Axip(AxipParams {
            host: a.host.clone(),
            name: a.name.clone(),
            keepalive: a.keepalive,
            ax25: a.parameters.clone(),
        })),
        DeviceKind::Ipkiss(i) => {
            let port = |p: u32| p.clamp(1, 65535) as u16;
            let byte = |v: u32| v.min(255) as u8;
            Some(DeviceSpec::Ipkiss(IpkissParams {
                host: i.host.clone(),
                name: i.name.clone(),
                axip: i.axip,
                remote_port: port(i.remote_port),
                local_port: port(i.local_port),
                crc: i.crc,
                tx_delay: byte(i.tx_delay),
                persistence: byte(i.persistence),
                slot_time: byte(i.slot_time),
                tx_tail: byte(config::TX_TAIL),
                full_duplex: i.full_duplex,
                ax25: i.parameters.clone(),
            }))
        }
        DeviceKind::Kiss(t) => Some(DeviceSpec::Tnc(TncKind::Kiss, Box::new(tnc(t)))),
        DeviceKind::Sixpack(t) => Some(DeviceSpec::Tnc(TncKind::Sixpack, Box::new(tnc(t)))),
        DeviceKind::Srp(t) => Some(DeviceSpec::Tnc(TncKind::Srp, Box::new(tnc(t)))),
        DeviceKind::Aatis(t) => Some(DeviceSpec::Tnc(TncKind::Aatis, Box::new(tnc(t)))),
        DeviceKind::Tnc7multi(t) => {
            let modem = devices::tnc7multi::Modem {
                rate: t.rate,
                modulation: t.modulation.min(config::TNC7MULTI_MAX_MODULATION) as u16,
                mute: byte(t.mute),
                tx_filter: t.tx_filter.min(15) as u8,
            };
            let params = TncParams {
                port: t.port.clone(),
                name: t.name.clone(),
                baudrate: t.baudrate,
                tx_delay: byte(t.tx_delay),
                persistence: byte(t.persistence),
                slot_time: byte(t.slot_time),
                full_duplex: t.full_duplex,
                ax25: t.parameters.clone(),
                ..TncParams::default()
            };
            Some(DeviceSpec::Tnc(TncKind::Tnc7multi(modem), Box::new(params)))
        }
        DeviceKind::Pr430(p) => {
            let radio = kind.radio().unwrap_or_default().into();
            let params = TncParams {
                port: p.port.clone(),
                name: p.name.clone(),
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
                name: d.name.clone(),
                tx_delay: byte(d.tx_delay),
                persistence: byte(d.persistence),
                slot_time: byte(d.slot_time),
                tx_tail: byte(config::TX_TAIL),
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
                name: a.name.clone(),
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
            let sound = devices::soundmodem::SoundParams {
                input: s.input.clone(),
                input_side: side(s.input_channel),
                output: s.output.clone(),
                output_side: s.output_channel.map(side),
                number: s.number,
                ptt: ptt_params(s.ptt, &s.ptt_port, s.gpio, s.civ.as_ref()),
                level: s.level.clamp(1, 100) as u8,
                emphasis: s
                    .emphasis
                    .clamp(-config::SOUNDMODEM_MAX_EMPHASIS, config::SOUNDMODEM_MAX_EMPHASIS)
                    as i8,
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
                    name: s.name.clone(),
                    baudrate: s.baudrate,
                    tx_delay: byte(s.tx_delay),
                    persistence: byte(s.persistence),
                    slot_time: byte(s.slot_time),
                    tx_tail: byte(config::TX_TAIL),
                    full_duplex: s.full_duplex,
                    ax25: s.parameters.clone(),
                    sound: Some(sound),
                    ..TncParams::default()
                }),
            ))
        }
        DeviceKind::Paxon(p) => Some(DeviceSpec::Paxon(borrowed_info(p), p.parameters.clone())),
        // (the core has the node itself)
        DeviceKind::Flexnet(_)
        | DeviceKind::HostmodeSerial(_)
        | DeviceKind::Pactor(_)
        | DeviceKind::Addon(_)
        | DeviceKind::Node(_) => None,
    }
}

/// A channel of a sound card.
fn side(c: config::SoundChannel) -> devices::soundmodem::Side {
    match c {
        config::SoundChannel::Left => devices::soundmodem::Side::Left,
        config::SoundChannel::Right => devices::soundmodem::Side::Right,
    }
}

/// How a modem with a sound card keys its transmitter.
fn ptt_params(
    method: config::PttMethod,
    port: &str,
    gpio: u32,
    civ: Option<&config::CivSettings>,
) -> devices::ptt::PttParams {
    use devices::ptt::PttKind;
    let kind = match method {
        _ if civ.is_some() => PttKind::Civ,
        config::PttMethod::None => PttKind::None,
        config::PttMethod::Rts => PttKind::Rts,
        config::PttMethod::Dtr => PttKind::Dtr,
        config::PttMethod::Cm108 => PttKind::Cm108,
    };
    let address = |a: u32| a.clamp(1, config::CIV_MAX_ADDRESS) as u8;
    let civ = civ.map(|c| devices::civ::CivParams {
        address: address(c.address),
        own: address(c.own),
        baudrate: c.baudrate.max(300),
    });
    devices::ptt::PttParams {
        kind,
        port: port.trim().to_string(),
        gpio: gpio.clamp(1, 8) as u8,
        civ: civ.unwrap_or_default(),
    }
}

/// The way to the other Paxon whose port `p` is: its access line with the address of the
/// settings, if they have one; None: there is no valid line.
pub fn borrowed_access(p: &config::PaxonSettings) -> Option<paxon_relay::access::Access> {
    let mut access = paxon_relay::access::Access::parse(&p.access).ok()?;
    if !p.address.trim().is_empty() {
        access.address = Some(p.address.trim().to_string());
    }
    Some(access)
}

/// What the port of another Paxon tells about itself. Its ID has the other Paxon in it (its ID
/// at the relay, else its address) and the port there.
fn borrowed_info(p: &config::PaxonSettings) -> PortInfo {
    let place = borrowed_access(p).map(|a| match (a.relay, a.address) {
        (Some((_, core)), _) => core.short(),
        (None, Some(address)) => {
            let host = address.split_once("://").map_or(address.as_str(), |(_, rest)| rest);
            host.split('/').next().unwrap_or_default().to_lowercase()
        }
        (None, None) => String::new(),
    });
    let place = place.unwrap_or_default();
    let name = match (p.name.trim(), p.port.trim()) {
        ("", "") => "Paxon".to_string(),
        ("", port) => format!("Paxon {port}"),
        (name, _) => format!("Paxon {name}"),
    };
    let id = format!("PAXON:{place}/{}", p.port.trim());
    PortInfo { name, id, ready_text: p.name.trim().to_string(), ..Default::default() }
}

/// How a device with these settings is calibrated.
pub fn calibration(kind: &DeviceKind) -> Calibration {
    match kind {
        DeviceKind::Sixpack(_) | DeviceKind::Srp(_) | DeviceKind::Pr430(_) => {
            Calibration { tnc: true, ..Calibration::default() }
        }
        DeviceKind::Soundmodem(s) => {
            let signals = devices::soundmodem::test_signals(s.baudrate).to_vec();
            Calibration { signals, ..Calibration::default() }
        }
        DeviceKind::Addon(_) => {
            let signals = vec![devices::TestSignal::Alternating];
            Calibration { signals, ..Calibration::default() }
        }
        _ => Calibration::default(),
    }
}

/// The layer 2 parameters of a frame port: the stored text, and how T2 follows the air time
/// (AXUDP, AXIP: not at all; AATiS, TNC7multi and PR430: the speed of the mode; KISS, IPKISS, 6PACK, SRP,
/// Direwolf and the AATiS satellite modes: measured). None for devices without them.
pub fn ax25_params(kind: &DeviceKind) -> Option<ax25::Params> {
    use ax25::AirTime;
    use devices::pr430::Mode;
    let (text, air) = match kind {
        DeviceKind::Axudp(a) => (&a.parameters, AirTime::Off),
        DeviceKind::AxudpUsers(a) => (&a.parameters, AirTime::Off),
        DeviceKind::Axip(a) => (&a.parameters, AirTime::Off),
        DeviceKind::Ipkiss(i) => (&i.parameters, AirTime::Learn),
        DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => {
            (&t.parameters, AirTime::Learn)
        }
        DeviceKind::Aatis(t) => (
            &t.parameters,
            match t.baudrate {
                9600 | 4800 | 1200 => AirTime::Rate(t.baudrate),
                _ => AirTime::Learn,
            },
        ),
        DeviceKind::Tnc7multi(t) => (&t.parameters, AirTime::Rate(t.rate)),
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
        DeviceKind::Paxon(p) => (&p.parameters, AirTime::Learn),
        // (a connection with Robust Packet begins slow and may become so again)
        DeviceKind::Soundmodem(s) if config::is_robust(s.baudrate) => {
            (&s.parameters, AirTime::Rate(200))
        }
        DeviceKind::Soundmodem(s) => (&s.parameters, AirTime::Rate(s.baudrate)),
        _ => return None,
    };
    Some(ax25::Params { air, ..ax25::Params::parse(text) })
}

/// A device whose layer 2 runs outside Paxon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkSpec {
    Hostmode(HostmodeParams),
    Flexnet,
    Addon { params: Box<AddonParams>, pings: bool, views: bool },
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
            LinkSpec::Addon { params, .. } => Box::new(move |sink, startup| {
                Box::new(AddonDevice::open(*params, startup, sink)) as Box<dyn LinkDevice>
            }),
        }
    }

    /// Hostmode TNCs deliver the data of a link received before Paxon started first; remote
    /// commands count only after that. FlexNet has no such backlog.
    pub fn params(&self) -> LinkParams {
        LinkParams {
            remote_after_idle: matches!(self, LinkSpec::Hostmode(_)),
            stream: matches!(self, LinkSpec::Addon { .. }),
            pings: matches!(self, LinkSpec::Addon { pings: true, .. }),
            views: matches!(self, LinkSpec::Addon { views: true, .. }),
        }
    }
}

/// The extension with these settings, from the folder of the extensions.
fn addon_spec(v: &config::AddonSettings, folder: Option<&Path>) -> LinkSpec {
    let found = match folder {
        _ if v.extension.is_empty() => Err(i18n::device::ADDON_NONE.text().to_string()),
        Some(f) => description::find(f, &v.extension).map_err(|e| fault_text(&e)),
        None => Err(fault_text(&Fault::Missing((&v.extension).into()))),
    };
    let sound = SoundParams {
        input: v.input.clone(),
        input_side: side(v.input_channel),
        output: v.output.clone(),
        output_side: v.output_channel.map(side),
        ptt: ptt_params(v.ptt, &v.ptt_port, v.gpio, v.civ.as_ref()),
    };
    let level = v.level.clamp(1, 100) as u8;
    let mut params = AddonParams {
        program: Err(String::new()),
        name: v.extension.clone(),
        radio: String::new(),
        settings: v.values.clone(),
        sound,
        level,
    };
    let (mut pings, mut views) = (false, false);
    match found {
        Ok(f) => {
            params.settings = f.description.values(&v.values);
            let chosen = f.description.chosen(&params.settings);
            (pings, views) = (chosen.pings, f.description.views);
            (params.name, params.radio) = (chosen.name, chosen.radio);
            params.program = Ok(f.program);
        }
        Err(e) => params.program = Err(e),
    }
    LinkSpec::Addon { params: Box::new(params), pings, views }
}

/// Why an extension cannot be used, in the language of the program.
pub fn fault_text(fault: &Fault) -> String {
    use i18n::device as D;
    use i18n::tr;
    let shown = |p: &Path| p.display().to_string();
    match fault {
        Fault::Missing(path) => tr!(D::ADDON_MISSING, shown(path)),
        Fault::Description(e) => format!("{}: {e}", description::FILE),
        Fault::Interface(v) => tr!(D::ADDON_INTERFACE, *v),
        Fault::Program(path) => tr!(D::ADDON_PROGRAM, shown(path)),
        Fault::Open(path) => tr!(D::ADDON_OPEN, shown(path)),
    }
}

/// Whether the device has a layer 2 of its own ([`link_spec`]).
pub fn is_link(kind: &DeviceKind) -> bool {
    kind.hostmode().is_some() || matches!(kind, DeviceKind::Flexnet(_) | DeviceKind::Addon(_))
}

/// A link device of the settings; None for frame devices. `extensions`: the folder of the
/// extensions.
pub fn link_spec(kind: &DeviceKind, extensions: Option<&Path>) -> Option<LinkSpec> {
    match kind {
        DeviceKind::HostmodeSerial(h) => Some(LinkSpec::Hostmode(hostmode_params(h, None))),
        DeviceKind::Pactor(p) => {
            let scs = ScsSettings {
                packet_rate: p.packet_rate.clone(),
                tx_delay: p.tx_delay.min(config::PACTOR_MAX_TX_DELAY),
                listen: p.listen,
            };
            Some(LinkSpec::Hostmode(hostmode_params(&p.modem, Some(scs))))
        }
        DeviceKind::Flexnet(_) => Some(LinkSpec::Flexnet),
        DeviceKind::Addon(v) => Some(addon_spec(v, extensions)),
        _ => None,
    }
}

fn hostmode_params(h: &config::HostmodeSerialSettings, scs: Option<ScsSettings>) -> HostmodeParams {
    HostmodeParams {
        port: hostmode_port(h),
        baudrate: h.baudrate,
        init: h.init.clone(),
        deinit: h.deinit.clone(),
        scs,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// PaxNet finds its ports again by [`PortInfo::node_id`] after a restart and in its
    /// settings: that of an AXIP device is its other station, whatever its name, and never that
    /// of an AXUDP device to the same station.
    #[test]
    fn an_axip_port_has_an_id_of_its_own_that_stays() {
        let info = |k: DeviceKind| device_spec(&k).expect("a frame port").info();
        let axip = |host: &str, name: &str| {
            let (host, name) = (host.into(), name.into());
            info(DeviceKind::Axip(config::AxipSettings { host, name, ..Default::default() }))
        };
        let port = axip("DB0XYZ.de", "Nord");
        assert_eq!((port.name.as_str(), port.id.as_str()), ("AXIP Nord", "AXIP:db0xyz.de"));
        assert_eq!(port.node_id(), "AXIP:db0xyz.de");
        assert_eq!(axip("db0xyz.de ", "").node_id(), port.node_id());
        assert_ne!(axip("db0abc.de", "Nord").node_id(), port.node_id());
        let axudp = info(DeviceKind::Axudp(config::AxudpSettings {
            host: "db0xyz.de".into(),
            name: "Nord".into(),
            ..Default::default()
        }));
        assert_ne!(axudp.node_id(), port.node_id());
        assert_ne!(axudp.id, port.id);
    }

    #[test]
    fn t2_follows_the_air_time_of_radio_devices() {
        use ax25::AirTime;
        use config::{AxudpSettings, Pr430Settings, TncSettings};
        let air = |k: DeviceKind| ax25_params(&k).map(|p| p.air);
        assert_eq!(air(DeviceKind::Axudp(AxudpSettings::default())), Some(AirTime::Off));
        assert_eq!(air(DeviceKind::Axip(config::AxipSettings::default())), Some(AirTime::Off));
        assert_eq!(air(DeviceKind::Kiss(TncSettings::default())), Some(AirTime::Learn));
        let aatis = |baudrate| DeviceKind::Aatis(TncSettings { baudrate, ..Default::default() });
        assert_eq!(air(aatis(4800)), Some(AirTime::Rate(4800)));
        assert_eq!(air(aatis(9612)), Some(AirTime::Learn), "satellite mode");
        let pr430 = |mode| DeviceKind::Pr430(Pr430Settings { mode, ..Default::default() });
        assert_eq!(air(pr430(2)), Some(AirTime::Rate(1200)));
        assert_eq!(air(pr430(0)), Some(AirTime::Learn), "mode left as it is");
        let sound = |baudrate| {
            air(DeviceKind::Soundmodem(config::SoundmodemSettings {
                baudrate,
                ..Default::default()
            }))
        };
        assert_eq!(sound(9600), Some(AirTime::Rate(9600)));
        assert_eq!(sound(600), Some(AirTime::Rate(200)), "Robust Packet");
        // the stored text is read as before
        let p = ax25_params(&DeviceKind::Kiss(TncSettings::default())).unwrap();
        assert_eq!(p.to_text(), ax25::Params::parse(config::DEFAULT_AX25_PARAMETERS).to_text());
    }

    #[test]
    fn ports_connect_with_ax25_2_2_only_if_the_text_says_so() {
        use ax25::Version;
        use config::{AxudpSettings, TncSettings};
        let version = |k: DeviceKind| ax25_params(&k).unwrap().ax25_version();
        assert_eq!(version(DeviceKind::Axudp(AxudpSettings::default())), Version::Accept);
        assert_eq!(version(DeviceKind::Kiss(TncSettings::default())), Version::Accept);
        for (line, v) in [("@V 0", Version::V20), ("@V 2", Version::Connect)] {
            let parameters = format!("{}\n{line}", config::DEFAULT_AX25_PARAMETERS);
            let axudp = AxudpSettings { parameters: parameters.clone(), ..Default::default() };
            assert_eq!(version(DeviceKind::Axudp(axudp)), v);
            let kiss = TncSettings { parameters, ..Default::default() };
            assert_eq!(version(DeviceKind::Kiss(kiss)), v);
        }
    }
}
