//! Every command and every event goes through CBOR and comes back the same: the values that
//! will go between the client and the core in two processes.

use std::fmt::Debug;

use paxcore::testing::ch;

use paxcore::RadioId;
use paxcore::{
    Beacon, BeaconInfo, BeaconState, BinaryProtocol, Calibration, ChannelAccess, ChannelInfo,
    ChannelSnapshot, Charset, Command, ConnStatus, ConnectError, DeviceStatus, DisconnectReason,
    Event, ExtensionSettings, Hardware, HeardFrame, IncomingConnect, Interface, JournalLine,
    JournalRun, L2Stats, LentPort, LineMark, LinkFlags, LinkPhase, LinkStats, LinkStatus,
    LoanCommand, LoanEnd, LoanEvent, LoanRefusal, MyCall, OutputKind, PortInfo, PortRadio,
    PortSnapshot, RadioPort, RadioPorts, RadioSetting, RadioState, RawFrame, RequestId, SavedLink,
    SendFile, SendProtocol, SendSource, Settings, SignalStats, Snapshot, SoundEvent, Station,
    StationType, TestSignal, TransferProgress,
};
use paxcore::{LinkHandle, PortId};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// `v` written as CBOR and read again; its numbers fit JavaScript, its maps have texts as keys.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(v: &T) {
    let bytes = proto::encode(v);
    let back: T = proto::decode(&bytes).unwrap_or_else(|e| panic!("read {v:?}: {e}"));
    assert_eq!(&back, v);
    let value: ciborium::Value = proto::decode(&bytes).unwrap();
    if let Err(what) = fits_typescript(&value) {
        panic!("{v:?}: {what}");
    }
}

/// Integers whose size is at most 2^53 (JavaScript's numbers are exact up to there), maps with
/// texts as keys.
fn fits_typescript(v: &ciborium::Value) -> Result<(), String> {
    use ciborium::Value;
    match v {
        Value::Integer(i) => {
            let i = i128::from(*i);
            if i.unsigned_abs() > 1 << 53 {
                return Err(format!("{i} is beyond 2^53"));
            }
        }
        Value::Array(a) => a.iter().try_for_each(fits_typescript)?,
        Value::Map(m) => {
            for (k, v) in m {
                if !matches!(k, Value::Text(_)) {
                    return Err(format!("map key {k:?} is no text"));
                }
                fits_typescript(v)?;
            }
        }
        Value::Tag(_, v) => fits_typescript(v)?,
        _ => {}
    }
    Ok(())
}

/// The place of a command in the list of its kinds. A new kind does not compile here until it
/// has its number; then `COMMANDS` and the samples need it too.
fn command_kind(c: &Command) -> usize {
    match c {
        Command::ListHardware { .. } => 0,
        Command::Settings { .. } => 1,
        Command::ExtensionSettings { .. } => 2,
        Command::AddPort { .. } => 3,
        Command::RemovePort { .. } => 4,
        Command::SetParams { .. } => 5,
        Command::SetChannels { channels: _ } => 6,
        Command::Connect { .. } => 7,
        Command::Disconnect { .. } => 8,
        Command::SendText { .. } => 9,
        Command::SendTextBlock { .. } => 10,
        Command::SendCommand { .. } => 11,
        Command::SendBytes { .. } => 12,
        Command::SetLocalEcho { .. } => 13,
        Command::SetCharset { .. } => 14,
        Command::LinkStats { .. } => 15,
        Command::DeviceNumbers { numbers: _ } => 16,
        Command::Reserve { .. } => 17,
        Command::SendFile { .. } => 18,
        Command::PutStation { .. } => 19,
        Command::DeleteStation { .. } => 20,
        Command::CancelTransfer { .. } => 21,
        Command::RemoveWaitingFiles { .. } => 22,
        Command::SetInitCommands { .. } => 23,
        Command::SetDeinitCommands { .. } => 24,
        Command::SetKeepalive { .. } => 25,
        Command::Calibrate { .. } => 26,
        Command::PactorBreakIn { .. } => 27,
        Command::PactorChangeOver { .. } => 28,
        Command::Shutdown { .. } => 29,
        Command::JournalPage { .. } => 30,
        Command::ClearJournal { .. } => 31,
        Command::Snapshot { .. } => 32,
        Command::Subscribe { .. } => 33,
        Command::Unknown => 34,
        Command::CoreSettings { .. } => 35,
        Command::PutCoreSettings { .. } => 36,
        Command::ChangeStation { .. } => 37,
        Command::Resume { .. } => 38,
        Command::ListClients { .. } => 39,
        Command::AddClient { .. } => 40,
        Command::RemoveClient { .. } => 41,
        Command::Upload { .. } => 42,
        Command::ListFolder { .. } => 43,
        Command::Download { .. } => 44,
        Command::KeepRunning { .. } => 45,
        Command::SendTextKey { .. } => 46,
        Command::TextKeys { .. } => 47,
        Command::SetPush { .. } => 48,
        Command::SignalStats { .. } => 49,
        Command::Heard { .. } => 50,
        Command::Frames { .. } => 51,
        Command::Beacon { .. } => 52,
        Command::NodeState { .. } => 53,
        Command::NodeDisconnect { .. } => 54,
        Command::NodeReconnect { .. } => 55,
        Command::SerialPorts { .. } => 56,
        Command::TestSignal { .. } => 57,
        Command::PutBeacon { .. } => 58,
        Command::SendBeacon { .. } => 59,
        Command::DeleteBeacon { id: _ } => 60,
        Command::ProgramServers { .. } => 61,
        Command::LentPorts { .. } => 62,
        Command::OtherPorts { .. } => 63,
        Command::BorrowPort { .. } => 64,
        Command::Loan { .. } => 65,
        Command::ReturnPort { .. } => 66,
        Command::SetRadio { .. } => 67,
        Command::RadioState { .. } => 68,
        Command::Ping { .. } => 69,
        Command::CheckPort { .. } => 70,
        Command::ModemView { .. } => 71,
        Command::Waterfall { .. } => 72,
        Command::SetChannelAccess { .. } => 73,
    }
}
const COMMANDS: usize = 74;

/// Every finding of a check, with each verdict.
fn port_points() -> Vec<paxcore::PortPoint> {
    use paxcore::PortFinding as F;
    use paxcore::Verdict::{Bad, Good, Unknown};
    let text = "COM3 weg".to_string();
    let (rate, frames, ms) = (1200, 2, 3733);
    let findings = [
        (Unknown, F::Off),
        (Unknown, F::Opening),
        (Bad, F::Failed { text }),
        (Good, F::Works),
        (Good, F::TncAnswers),
        (Bad, F::TncSilent),
        (Unknown, F::TncUnknown),
        (Bad, F::NoSound),
        (Bad, F::Silence),
        (Bad, F::Overdriven),
        (Good, F::LevelGood { level: -12 }),
        (Bad, F::LevelLow { level: -41 }),
        (Unknown, F::LevelUnknown { level: -24 }),
        (Good, F::ChannelGood),
        (Bad, F::ChannelBusy { minutes: 4 }),
        (Good, F::Heard { stations: 3, minutes: 60 }),
        (Unknown, F::HeardNothing { minutes: 12 }),
        (Good, F::Damaged { percent: 5, frames: 40 }),
        (Unknown, F::DamagedUnknown { frames: 3 }),
        (Good, F::AirTimeGood { rate, frames, ms, tx_delay: Some(250) }),
        (Good, F::AirTimeGood { rate, frames, ms, tx_delay: None }),
        (Bad, F::AirTimeLong { rate, frames: 7, ms: 13066 }),
        (Bad, F::TxDelayLong { rate: 9600, frames: 1, ms: 233, tx_delay: 300 }),
        (Unknown, F::AirTimeUnknown),
    ];
    let point = |(verdict, finding)| paxcore::PortPoint { verdict, finding };
    findings.into_iter().map(point).collect()
}

/// As [`command_kind`] for the events.
fn event_kind(e: &Event) -> usize {
    match e {
        Event::PortStatus { .. } => 0,
        Event::RadioPorts { .. } => 1,
        Event::Output { .. } => 2,
        Event::BoxListLine { .. } => 3,
        Event::PathChanged { .. } => 4,
        Event::LineMark { .. } => 5,
        Event::Channel { .. } => 6,
        Event::LinkStatus { .. } => 7,
        Event::LinkStats { .. } => 8,
        Event::ConnectResult { .. } => 9,
        Event::Connected { .. } => 10,
        Event::Disconnected { .. } => 11,
        Event::Transfer { .. } => 12,
        Event::CanCancel { .. } => 13,
        Event::SendQueue { .. } => 14,
        Event::DisconnectAgain { .. } => 15,
        Event::Channels { count: _ } => 16,
        Event::Message { text: _ } => 17,
        Event::Stations { stations: _ } => 18,
        Event::Hardware { .. } => 19,
        Event::StationsNotSaved { error: _ } => 20,
        Event::Station { .. } => 21,
        Event::Sound { .. } => 22,
        Event::LinksSaved { links: _ } => 23,
        Event::Stopped { .. } => 24,
        Event::JournalPage { .. } => 25,
        Event::LogError { text: _ } => 26,
        Event::Snapshot { .. } => 27,
        Event::Unknown => 28,
        Event::CoreSettings { .. } => 29,
        Event::Report { .. } => 30,
        Event::CoreSettingsChanged { .. } => 31,
        Event::CoreSettingsRefused { .. } => 32,
        Event::StationRefused { .. } => 33,
        Event::Session { .. } => 34,
        Event::Resumed { .. } => 35,
        Event::Clients { .. } => 36,
        Event::Uploaded { .. } => 37,
        Event::Folder { .. } => 38,
        Event::Downloaded { .. } => 39,
        Event::StationChanged { .. } => 40,
        Event::SentBy { .. } => 41,
        Event::UpdateProgram { .. } => 42,
        Event::CoreState { .. } => 43,
        Event::TextKeys { .. } => 44,
        Event::SignalStats { .. } => 45,
        Event::Heard { .. } => 46,
        Event::Frames { .. } => 47,
        Event::Beacon { .. } => 48,
        Event::CorrectionFile { .. } => 49,
        Event::NodeState { .. } => 50,
        Event::SerialPorts { .. } => 51,
        Event::Beacons { .. } => 52,
        Event::ProgramServers { .. } => 53,
        Event::LentPorts { .. } => 54,
        Event::OtherPorts { .. } => 55,
        Event::PortBorrowed { .. } => 56,
        Event::Loan { .. } => 57,
        Event::RadioState { .. } => 58,
        Event::PingResult { .. } => 59,
        Event::PortCheck { .. } => 60,
        Event::ModemView { .. } => 61,
        Event::Waterfall { .. } => 62,
    }
}
const EVENTS: usize = 63;

/// The commands and events of protocol version 2: a message added later without a new
/// version is in `Command::BEYOND` / `Event::BEYOND`, which a peer gets only if its Hello
/// names it (K-1). A new protocol version takes them here and empties those lists.
const VERSION_COMMANDS: &[&str] = &[
    "ListHardware",
    "Settings",
    "ExtensionSettings",
    "AddPort",
    "RemovePort",
    "SetParams",
    "SetChannels",
    "Connect",
    "Disconnect",
    "SendText",
    "SendTextBlock",
    "SendCommand",
    "SendBytes",
    "SetLocalEcho",
    "SetCharset",
    "LinkStats",
    "DeviceNumbers",
    "Reserve",
    "SendFile",
    "PutStation",
    "DeleteStation",
    "CancelTransfer",
    "RemoveWaitingFiles",
    "SetInitCommands",
    "SetDeinitCommands",
    "SetKeepalive",
    "Calibrate",
    "PactorBreakIn",
    "PactorChangeOver",
    "Shutdown",
    "JournalPage",
    "ClearJournal",
    "Snapshot",
    "Subscribe",
    "Unknown",
    "CoreSettings",
    "PutCoreSettings",
    "ChangeStation",
    "Resume",
    "ListClients",
    "AddClient",
    "RemoveClient",
    "Upload",
    "ListFolder",
    "Download",
];
const VERSION_EVENTS: &[&str] = &[
    "PortStatus",
    "RadioPorts",
    "Output",
    "BoxListLine",
    "PathChanged",
    "LineMark",
    "Channel",
    "LinkStatus",
    "LinkStats",
    "ConnectResult",
    "Connected",
    "Disconnected",
    "Transfer",
    "CanCancel",
    "SendQueue",
    "DisconnectAgain",
    "Channels",
    "Message",
    "Stations",
    "Hardware",
    "StationsNotSaved",
    "Station",
    "Sound",
    "LinksSaved",
    "Stopped",
    "JournalPage",
    "LogError",
    "Snapshot",
    "Unknown",
    "CoreSettings",
    "Report",
    "CoreSettingsChanged",
    "CoreSettingsRefused",
    "StationRefused",
    "Session",
    "Resumed",
    "Clients",
    "Uploaded",
    "Folder",
    "Downloaded",
    "StationChanged",
    "SentBy",
];

/// Every message's tag is the `t` it goes with; one that the protocol version does not have
/// is listed as beyond it (K-1).
#[test]
fn messages_beyond_the_version_are_named() {
    assert_eq!(proto::VERSION, 2, "a new version: update VERSION_COMMANDS/VERSION_EVENTS");
    let t = |bytes: Vec<u8>| -> String {
        let v: ciborium::Value = proto::decode(&bytes).unwrap();
        let m = v.into_map().unwrap();
        let (_, t) = m.into_iter().find(|(k, _)| k.as_text() == Some("t")).unwrap();
        t.into_text().unwrap()
    };
    for c in commands() {
        if matches!(c, Command::Unknown) {
            continue;
        }
        assert_eq!(t(proto::encode(&c)), c.tag(), "{c:?}");
        assert_eq!(
            VERSION_COMMANDS.contains(&c.tag()),
            !Command::BEYOND.contains(&c.tag()),
            "{}: in the version or beyond it",
            c.tag()
        );
    }
    for e in events() {
        if matches!(e, Event::Unknown) {
            continue;
        }
        assert_eq!(t(proto::encode(&e)), e.tag(), "{e:?}");
        assert_eq!(
            VERSION_EVENTS.contains(&e.tag()),
            !Event::BEYOND.contains(&e.tag()),
            "{}: in the version or beyond it",
            e.tag()
        );
    }
}

fn station() -> Station {
    let mut s = Station::new("DB0ABC-8");
    s.name = "Box".into();
    s
}

fn beacon_settings() -> config::BeaconSettings {
    config::BeaconSettings {
        channel: "AXUDP10093 host".into(),
        call: "DG1FAZ-1".into(),
        destination: "APRS WIDE2-1".into(),
        text: "%C: %(wx.txt)".into(),
        minutes: 20,
        active: true,
        restart: false,
    }
}

fn beacon_info() -> BeaconInfo {
    BeaconInfo {
        id: 3,
        beacon: beacon_settings(),
        next: Some(1200),
        last: Some(5),
        waiting: true,
        missing: Some("wx.txt".into()),
        sent: 7,
    }
}

fn radio() -> RadioSetting {
    RadioSetting { frequency: 438_300_000, shift: -7_600_000, mode: 1, power: 3 }
}

fn beacon() -> Beacon {
    Beacon {
        radio: "AXUDP10093".into(),
        my_call: "DG1FAZ-1".into(),
        destination: "BEACON DB0ABC".into(),
        text: "Grüße aus JN49\n".into(),
        minutes: 30,
    }
}

/// Every net and state of a link, a visitor at the prompt and one through NET/ROM.
fn node_state() -> paxcore::NodeState {
    use paxcore::{
        NodeDestination, NodeLinkState as L, NodeMailbox, NodeNeighbour, NodeNet, NodeVisitor,
    };
    let neighbour = |call: &str, net, state| NodeNeighbour {
        port: 2,
        call: call.into(),
        net,
        state,
        ..Default::default()
    };
    paxcore::NodeState {
        call: "DB0ABC".into(),
        uptime: 90_061,
        neighbours: vec![
            NodeNeighbour {
                own: Some(12),
                other: Some(14),
                cost: Some(13),
                destinations: 1200,
                ..neighbour("DB0XYZ", NodeNet::FlexNet, L::Up)
            },
            neighbour("DB0NET", NodeNet::NetRom, L::Connecting),
            neighbour("DB0INP-2", NodeNet::Inp3, L::Waiting),
            neighbour("DB0BOX-8", NodeNet::Local, L::Down),
        ],
        destinations: vec![NodeDestination {
            call: "DB0FAR-1".into(),
            high: 9,
            alias: "FARNOD".into(),
            net: NodeNet::NetRom,
            cost: 192,
            via: "DB0NET".into(),
        }],
        visitors: vec![
            NodeVisitor {
                link: 7,
                port: Some(2),
                radio: None,
                call: "DG1FAZ-1".into(),
                since: 75,
                to: String::new(),
                up: true,
            },
            NodeVisitor {
                link: (1 << 53) - 1,
                port: None,
                radio: None,
                call: "DL1ABC".into(),
                since: 3,
                to: "DB0FAR-8".into(),
                up: false,
            },
        ],
        mailbox: Some(NodeMailbox { messages: 31, unread: 4, bytes: 70_000 }),
    }
}

fn saved_link() -> SavedLink {
    SavedLink {
        port: PortId(2),
        handle: LinkHandle(7),
        l2: Some(ax25::LinkSnapshot {
            my: "DG1FAZ-1".into(),
            path: "DB0ABC DB0XYZ".into(),
            vs: 3,
            vr: 1,
            va: 2,
            srtt: 1800,
            modulo_128: false,
            window: 127,
            info: 256,
            send: vec![b"ab".to_vec()],
            received: vec![Vec::new()],
            segments: None,
        }),
        my_call: "DG1FAZ-1".into(),
        path: "DB0ABC DB0XYZ".into(),
        real_path: "DB0ABC".into(),
        outgoing: true,
        history: vec!["DB0XYZ".into()],
        channel: Some(ch(3)),
        station_type: StationType::Box,
        local_echo: false,
        bin_mode: Some(BinaryProtocol::Didadit),
        compression: false,
        charset: Charset::Latin1,
        utf8: false,
    }
}

fn commands() -> Vec<Command> {
    let request = RequestId(41);
    let config = config::Config::default();
    let settings = Settings {
        channels: 12,
        my_calls: vec![MyCall::new("dg1faz", &[0, 1, 15])],
        incoming: IncomingConnect::Busy,
        greeting: "Hallo %N\r".into(),
        ui_port: Some(PortId(3)),
        ..Settings::default()
    };
    let extensions = ExtensionSettings {
        texts: config.texts.clone(),
        remote_commands: [("ring".to_string(), false)].into_iter().collect(),
        sounds: config.sounds.clone(),
        files: config.files.clone(),
        extended: config.extended.clone(),
    };
    let device = config::DeviceKind::Axudp(config::AxudpSettings::default());
    let file = |source| SendFile {
        source,
        protocol: SendProtocol::Didadit,
        text_before: Some("Datei:\r\n".into()),
        text_after: None,
        part_kb: Some(64),
    };
    vec![
        Command::ListHardware { request },
        Command::Settings {
            settings: Settings {
                monitor_calls: "DB0ABC DG1FAZ-7".into(),
                monitor_radio: "HM31".into(),
                ..settings.clone()
            },
        },
        Command::Settings { settings },
        Command::ExtensionSettings { settings: Box::new(extensions) },
        Command::AddPort { port: PortId(2), device, saved: vec![saved_link()] },
        Command::AddPort {
            port: PortId(3),
            device: config::DeviceKind::Flexnet(Default::default()),
            saved: Vec::new(),
        },
        // (beyond the version, `knows::DEVICES`)
        Command::AddPort {
            port: PortId(4),
            device: config::DeviceKind::Agwpe(config::AgwpeSettings {
                radio_port: 2,
                user: "dl1abc".into(),
                password: "geheim".into(),
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(6),
            device: config::DeviceKind::Axip(config::AxipSettings {
                host: "db0xyz.de".into(),
                name: "Nord".into(),
                keepalive: 60,
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(7),
            device: config::DeviceKind::Srp(config::TncSettings {
                port: "COM3".into(),
                baudrate: 19200,
                kiss_port: 1,
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(11),
            device: config::DeviceKind::Tnc7multi(config::Tnc7multiSettings {
                port: "COM5".into(),
                rate: 1200,
                mute: 100,
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(12),
            device: config::DeviceKind::Pactor(config::PactorSettings {
                modem: config::HostmodeSerialSettings {
                    port: "pxdragon-lan:3000".into(),
                    init: vec!["O 4".into()],
                    ..Default::default()
                },
                packet_rate: "R600".into(),
                tx_delay: 250,
                listen: false,
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(8),
            device: config::DeviceKind::Ipkiss(config::IpkissSettings {
                host: "192.168.44.4".into(),
                crc: false,
                tx_delay: 10,
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(9),
            device: config::DeviceKind::AxudpUsers(config::AxudpUsersSettings {
                name: "Users".into(),
                local_port: 10094,
                direct: true,
                login: true,
                users: vec!["DL1ABC 0123456789abcdefghijklmn".into()],
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(10),
            device: config::DeviceKind::Paxon(config::PaxonSettings {
                name: "Berg".into(),
                access: "paxon://connect?name=buero&key=00&address=192.168.0.34%3A7040".into(),
                port: "KISSCOM3".into(),
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::AddPort {
            port: PortId(5),
            device: config::DeviceKind::Node(config::NodeSettings {
                call: "DB0ABC".into(),
                ssid_high: 3,
                ports_off: vec!["KISSCOM3".into()],
                blocked: vec!["2:DL9* 1".into()],
                beacons: vec!["30 1 QST :PaxNet".into()],
                links: vec!["2 DB0XYZ".into(), "1 DB0NET DB0DIG NETROM 192".into()],
                alias: "ABCNOD".into(),
                closed_ports: vec!["AXUDP10093".into()],
                find_ports: vec!["KISSCOM4".into()],
                netrom_ports: vec!["KISSCOM4".into()],
                dama_ports: vec!["KISSCOM4".into()],
                shared: vec!["1 2".into()],
                search: vec!["1 DB0DIG".into()],
                port_numbers: vec!["2 KISSCOM4".into()],
                only_ports: vec!["KISSCOM4".into()],
                sysop_password: "0123456789abcdefghijklmn".into(),
                ..Default::default()
            }),
            saved: Vec::new(),
        },
        Command::RemovePort { port: PortId(2) },
        Command::SetParams { port: PortId(2), params: ax25::Params::default() },
        Command::SetChannels { channels: 20 },
        Command::Connect {
            request,
            channel: Some(ch(4)),
            port: PortId(2),
            radio: Some(RadioId::PACTOR),
            my_call: "DG1FAZ".into(),
            path: "DB0ABC VIA DB0XYZ".into(),
        },
        Command::Disconnect { channel: ch(4) },
        Command::SendText { channel: ch(0), text: "Grüße\n".into() },
        Command::SendTextBlock { channel: ch(1), text: "^G".into() },
        Command::SendCommand { channel: ch(1), text: "L\n".into() },
        Command::SendBytes { channel: ch(1), data: vec![0, 0xC0, 0xFF] },
        Command::SetLocalEcho { channel: ch(1), on: false },
        Command::SetCharset { channel: ch(1), charset: Charset::Utf8 },
        Command::LinkStats { request, channel: ch(1) },
        Command::DeviceNumbers { numbers: vec![Some(PortId(0)), None, Some(PortId(2))] },
        Command::Reserve { channel: ch(5), reserved: true },
        Command::SendFile {
            channel: ch(1),
            file: file(SendSource::File { path: "C:/Daten/a.zip".into(), parts: Some(vec![true]) }),
        },
        Command::SendFile {
            channel: ch(1),
            file: file(SendSource::Data { name: "text.txt".into(), data: b"abc".to_vec() }),
        },
        Command::PutStation { station: station() },
        Command::DeleteStation { call: "DB0ABC-8".into() },
        Command::ChangeStation {
            request,
            call: "DB0ABC-8".into(),
            station: Some(station()),
            base: 0x000a_bcde_f012_3456,
        },
        Command::ChangeStation { request, call: "DL1ABC".into(), station: None, base: 0 },
        Command::Resume { run: 0x001f_ffff_ffff_ffff, after: 4711 },
        Command::ListClients { request },
        Command::AddClient { request, name: "laptop".into() },
        Command::RemoveClient { request, name: "laptop".into() },
        Command::Upload {
            request,
            upload: 3,
            name: "bild.jpg".into(),
            offset: 262_144,
            data: vec![0xff, 0xd8, 0, 1],
            last: true,
        },
        Command::ListFolder { request, path: "/home/pi/Paxon/Empfang".into() },
        Command::Download { request, path: "/home/pi/Paxon/Empfang/bild.jpg".into(), offset: 0 },
        Command::CancelTransfer { channel: ch(1) },
        Command::RemoveWaitingFiles { channel: ch(1) },
        Command::SetInitCommands { port: PortId(3), lines: vec!["M IUSC".into()] },
        Command::SetDeinitCommands { port: PortId(3), lines: Vec::new() },
        Command::SetKeepalive { port: PortId(2), seconds: 30 },
        Command::Calibrate { port: PortId(2), minutes: 1 },
        Command::PactorBreakIn { channel: ch(2) },
        Command::PactorChangeOver { channel: ch(2) },
        Command::Shutdown { keep_links: true },
        Command::JournalPage {
            request: RequestId(3),
            channel: ch(2),
            before: Some(1 << 40),
            count: 50,
        },
        Command::JournalPage { request: RequestId(4), channel: ch(0), before: None, count: 1250 },
        Command::ClearJournal { channel: ch(2) },
        Command::Snapshot { request: RequestId(5) },
        Command::Subscribe { channels: Some(vec![ch(1), ch(3)]), monitor: false },
        Command::Subscribe { channels: None, monitor: true },
        Command::CoreSettings { request: RequestId(6) },
        Command::PutCoreSettings {
            settings: "# Paxon settings\n\nversion = 1\n".into(),
            base: Some(0x0012_3456_789a_bcde),
        },
        Command::KeepRunning {},
        Command::SendTextKey { channel: ch(2), key: 0 },
        Command::TextKeys { request: RequestId(7), channel: ch(2) },
        Command::SetPush {
            push: Some(paxcore::PushTarget {
                platform: paxcore::PushPlatform::Android,
                token: "device:token".into(),
                incoming: true,
                text: true,
                disconnected: false,
                transfer: false,
            }),
        },
        Command::SetPush { push: None },
        Command::SignalStats { request, port: PortId(2) },
        Command::SetRadio { port: PortId(2), radio: radio(), disconnect: true },
        Command::RadioState { request, port: PortId(2) },
        Command::Ping {
            request,
            port: PortId(2),
            my_call: "DG1FAZ".into(),
            path: "DB0ABC DB0XYZ".into(),
        },
        Command::CheckPort { request, port: PortId(2) },
        Command::ModemView { request, port: PortId(2) },
        Command::Waterfall { request, port: PortId(2), from: 1200 },
        Command::SetChannelAccess {
            port: PortId(2),
            access: ChannelAccess {
                tx_delay: 25,
                persistence: 63,
                slot_time: 10,
                tx_tail: 1,
                full_duplex: false,
                send_params: true,
                level: 50,
                emphasis: -3,
            },
        },
        Command::Heard { request, revision: 7 },
        Command::Frames { request, after: Some(41) },
        Command::Frames { request, after: None },
        Command::Beacon { beacon: Some(beacon()) },
        Command::Beacon { beacon: None },
        Command::NodeState { request },
        Command::NodeDisconnect { link: (1 << 53) - 1 },
        Command::NodeReconnect { port: 2, call: "DB0XYZ-3".into() },
        Command::SerialPorts { request },
        Command::TestSignal { port: PortId(2), signal: TestSignal::Mark, seconds: 60 },
        Command::TestSignal { port: PortId(2), signal: TestSignal::Space, seconds: 0 },
        Command::TestSignal { port: PortId(2), signal: TestSignal::Alternating, seconds: 5 },
        Command::TestSignal { port: PortId(2), signal: TestSignal::BitErrors, seconds: 60 },
        Command::PutBeacon { id: 0, beacon: beacon_settings() },
        Command::PutBeacon { id: 3, beacon: config::BeaconSettings::default() },
        Command::SendBeacon { beacon: beacon_settings() },
        Command::DeleteBeacon { id: 3 },
        Command::ProgramServers { request },
        Command::LentPorts { request },
        Command::OtherPorts { request, access: "paxon://connect?name=buero&key=00".into() },
        Command::BorrowPort { request, port: "KISSCOM3".into(), by: String::new() },
        Command::BorrowPort { request, port: "KISSCOM3".into(), by: "buero".into() },
        Command::Loan {
            loan: 3,
            what: LoanCommand::Frames { frames: vec![RawFrame { data: vec![0x86, 0xA2, 0x03] }] },
        },
        Command::Loan { loan: 3, what: LoanCommand::Dama { on: true } },
        Command::Loan { loan: 3, what: LoanCommand::Calibrate { minutes: 5 } },
        Command::Loan {
            loan: 3,
            what: LoanCommand::TestSignal { signal: TestSignal::Mark, seconds: 60 },
        },
        Command::Loan { loan: 3, what: LoanCommand::End },
        Command::ReturnPort { port: "KISSCOM3".into() },
        Command::Unknown,
    ]
}

fn events() -> Vec<Event> {
    let request = RequestId(u32::MAX);
    let status = LinkStatus {
        flags: LinkFlags { phase: LinkPhase::Polling, busy: true, remote_busy: false },
        unack: 3,
        tries: 2,
        frack: Some(0),
        max_frame: Some(7),
    };
    let l2 = L2Stats {
        srtt: 800,
        t1: 3000,
        i_sent: 12,
        i_resent: 1,
        i_received: 9,
        rejects: 1,
        dama: true,
    };
    let hardware = Hardware {
        serial_ports: vec!["COM3".into()],
        modems: vec!["AS607".into()],
        sound_inputs: vec!["Mikrofon".into()],
        sound_outputs: Vec::new(),
        interfaces: vec![Interface {
            name: "ax0".into(),
            call: Some("DB0XYZ-10".into()),
            mtu: Some(256),
            up: true,
        }],
        system: "linux".into(),
        civ_ptt: true,
        sound_channels: true,
        sound_emphasis: true,
        robust_packet: true,
        user_login: true,
        cm108: vec!["AIOC".into()],
        extensions: vec![
            paxcore::ExtensionInfo {
                id: "broken".into(),
                description: None,
                fault: "kein Programm für dieses System".into(),
            },
            paxcore::ExtensionInfo {
                id: "example".into(),
                description: Some(extension()),
                fault: String::new(),
            },
        ],
    };
    let info = ChannelInfo {
        channel: ch(2),
        status: ConnStatus::Connected,
        port: PortId(1),
        my_call: "DG1FAZ".into(),
        call: "DB0ABC".into(),
        digis: "DB0XYZ".into(),
        station_type: StationType::Digi,
        outgoing: true,
        local_echo: true,
        pactor: false,
        bin_mode: Some(BinaryProtocol::AutoBin),
        charset: Charset::Auto,
    };
    vec![
        Event::PortStatus {
            port: PortId(1),
            status: DeviceStatus::Ready,
            detail: "host:10093".into(),
            info: Some(PortInfo {
                name: "AXUDP host:10093".into(),
                id: "AXUDP10093".into(),
                ready_text: "host:10093".into(),
                ..Default::default()
            }),
        },
        Event::PortStatus {
            port: PortId(2),
            status: DeviceStatus::Error,
            detail: String::new(),
            info: None,
        },
        Event::RadioPorts {
            port: PortId(3),
            device_name: "PTC-II".into(),
            version: "3.2".into(),
            ports: vec![RadioPort {
                name: "PTC-II PACTOR".into(),
                handle: RadioId::PACTOR,
                id: "HM31".into(),
            }],
            pings: false,
            views: false,
        },
        Event::RadioPorts {
            port: PortId(4),
            device_name: "Example modem".into(),
            version: "1.0.0".into(),
            ports: vec![RadioPort {
                name: "Example modem".into(),
                handle: RadioId::Only,
                id: "EXAMPLE:USB".into(),
            }],
            pings: true,
            views: true,
        },
        Event::Output { channel: ch(0), kind: OutputKind::MonitorRx, text: "fm DB0ABC\n".into() },
        Event::BoxListLine { channel: ch(1) },
        Event::PathChanged { channel: ch(1), reconnect: true },
        Event::LineMark { channel: ch(1), mark: LineMark::Disconnected },
        Event::Channel { info },
        Event::LinkStatus { channel: ch(2), status },
        Event::LinkStats {
            request,
            channel: ch(2),
            stats: Some(LinkStats { status: Some(status), rx_bytes: 1, tx_bytes: 2, l2: Some(l2) }),
        },
        Event::LinkStats { request, channel: ch(9), stats: None },
        Event::ConnectResult { request, channel: Some(ch(2)), result: Ok(()) },
        Event::ConnectResult { request, channel: None, result: Err(ConnectError::NotSimultaneous) },
        Event::Connected { channel: ch(2), outgoing: false },
        Event::Disconnected { channel: ch(2), reason: DisconnectReason::LinkFailure },
        Event::Transfer {
            channel: ch(2),
            progress: Some(TransferProgress {
                file_name: "a.zip".into(),
                percent: 12.5,
                bytes: 1024,
                total: 8192,
                baud: 1200,
                preparing: false,
            }),
        },
        Event::Transfer { channel: ch(2), progress: None },
        Event::CanCancel { channel: ch(2), can: true },
        Event::SendQueue {
            channel: ch(2),
            files: vec!["a.zip".into(), "b.txt".into()],
            waiting: 1,
        },
        Event::DisconnectAgain { channel: ch(2) },
        Event::Channels { count: 10 },
        Event::Message { text: "Keine Verbindung".into() },
        Event::Stations { stations: vec![station(), Station::new("DL1ABC")] },
        Event::Hardware { request, hardware },
        Event::StationsNotSaved { error: "no file".into() },
        Event::Station { call: "DB0ABC-8".into(), station: Some(station()) },
        Event::Station { call: "DL1ABC".into(), station: None },
        Event::StationRefused { request, call: "DB0ABC-8".into(), station: Some(station()) },
        Event::StationChanged { request },
        Event::SentBy { channel: ch(2), by: "XPS17".into() },
        Event::UpdateProgram { version: "4.0.4040".into(), by: "laptop@192.0.2.1:50000".into() },
        Event::CoreState {
            run: paxcore::CoreRun::Service,
            up: 259_200,
            clients: 2,
            reach: Some(paxcore::Reach {
                listen: "0.0.0.0:7040".into(),
                listening: true,
                addresses: vec!["192.168.0.34".into()],
                port: 7040,
                ..Default::default()
            }),
            relay: Some(paxcore::RelayInfo {
                url: "wss://relay.paxon.app".into(),
                online: true,
                ..Default::default()
            }),
        },
        Event::CoreState {
            run: paxcore::CoreRun::Window,
            up: 5,
            clients: 1,
            reach: None,
            relay: None,
        },
        Event::TextKeys { request, channel: ch(2), keys: vec![1, 2, 0] },
        Event::TextKeys { request, channel: ch(3), keys: vec![] },
        Event::SignalStats {
            request,
            port: PortId(2),
            stats: Some(paxcore::SignalStats {
                level: -12,
                clipped: false,
                dcd: true,
                frames: 120,
                corrected: 3,
                damaged: 2,
                last: Some(paxcore::HeardFrame {
                    from: "DB0ABC-1".into(),
                    level: -9,
                    clipped: true,
                    quality: 87,
                    corrected: 4,
                }),
                bit_errors: None,
            }),
        },
        Event::SignalStats {
            request,
            port: PortId(4),
            stats: Some(paxcore::SignalStats {
                level: -12,
                bit_errors: Some(paxcore::BitErrors {
                    bits: 96_000,
                    errors: 12,
                    last_bits: 10_000,
                    last_errors: 1,
                }),
                ..Default::default()
            }),
        },
        Event::SignalStats { request, port: PortId(3), stats: None },
        Event::RadioState {
            request,
            port: PortId(2),
            radio: Some(PortRadio {
                setting: radio(),
                state: Some(RadioState {
                    wanted: radio(),
                    here: true,
                    reported: radio(),
                    settled: true,
                    refused: false,
                    s_meter: 42,
                    dcd: true,
                    sending: false,
                }),
                links: vec!["DB0ABC".into()],
                ending: true,
            }),
        },
        Event::RadioState { request, port: PortId(3), radio: None },
        Event::PingResult { request, ms: Some(1240), error: None },
        Event::PingResult { request, ms: None, error: Some(ConnectError::DeviceError) },
        Event::PortCheck { request, port: PortId(2), points: port_points() },
        Event::ModemView { request, port: PortId(2), view: None },
        Event::Waterfall { request, port: PortId(2), lines: None },
        Event::Waterfall {
            request,
            port: PortId(2),
            lines: Some(paxcore::Waterfall {
                next: 1202,
                top: 3000,
                width: 2,
                marks: vec![1290, 1710],
                lines: vec![90, 91, 180, 92],
            }),
        },
        Event::ModemView {
            request,
            port: PortId(2),
            view: Some(Box::new(paxcore::ModemView {
                stage: paxcore::ModemStage::Linked,
                width: "narrow".into(),
                my_call: "DG1FAZ".into(),
                path: "DB0ABC".into(),
                sends: true,
                hears: false,
                sent: Some(paxcore::ModemLevel { level: 11, rate: 2682 }),
                heard: Some(paxcore::ModemLevel { level: 4, rate: 175 }),
                snr: Some(-3),
                offset: Some(-12),
                input: -9,
                clipped: false,
                waiting: 800,
                bytes_sent: 12_000,
                bytes_heard: 300,
                seconds: 95,
                frames: 40,
                damaged: 2,
                top: 3400,
                spectrum: vec![0, 120, 200, 130],
                points: vec![[64, 0], [-64, 3]],
            })),
        },
        Event::Heard {
            request,
            revision: 9,
            stations: Some(vec![
                paxcore::HeardStation {
                    call: "DB0ABC-1".into(),
                    port: PortId(2),
                    radio: 0,
                    ago: 5,
                    via: vec![],
                    frames: 120,
                    signal: Some(paxcore::HeardSignal { level: -9, quality: 87 }),
                },
                paxcore::HeardStation {
                    call: "DG1FAZ".into(),
                    port: PortId(3),
                    radio: 1,
                    ago: 4000,
                    via: vec!["DB0XY".into(), "DB0ABC-1".into()],
                    frames: 1,
                    signal: None,
                },
            ]),
        },
        Event::Heard { request, revision: 9, stations: None },
        Event::Frames {
            request,
            last: 42,
            frames: vec![paxcore::RecordedFrame {
                port: PortId(2),
                radio: 1,
                sent: true,
                at: 1_798_000_000_123,
                data: vec![0x86, 0xA2, 0x03, 0xF0],
            }],
        },
        Event::Beacon {
            state: Some(BeaconState { beacon: beacon(), next: 1800, waiting: false, sent: 3 }),
        },
        Event::Beacon { state: None },
        Event::CorrectionFile {
            channel: ch(2),
            name: "bild.jpg".into(),
            lines: 3,
            file: "/home/pi/Downloads/bild.cor".into(),
        },
        Event::NodeState { request, state: Box::default() },
        Event::NodeState { request, state: Box::new(node_state()) },
        Event::ProgramServers {
            request,
            kiss: paxcore::ProgramServerState {
                listen: "0.0.0.0:8001".into(),
                listening: true,
                programs: vec![paxcore::ConnectedProgram {
                    address: "127.0.0.1:50123".into(),
                    links: vec!["DL1ABC-7 > DB0ABC".into()],
                }],
                radios: vec!["KISS COM3".into(), "AXUDP DB0ABC".into()],
                ..Default::default()
            },
            agwpe: paxcore::ProgramServerState {
                listen: "127.0.0.1:8000".into(),
                error: "address in use".into(),
                device_port: true,
                ..Default::default()
            },
        },
        Event::SerialPorts { request, ports: vec!["COM3".into(), "/dev/ttyUSB0".into()] },
        Event::LentPorts {
            request,
            ports: vec![
                LentPort { id: "KISSCOM3".into(), name: "KISS COM3".into(), by: "buero".into() },
                LentPort { id: "AXUDP10093".into(), name: "AXUDP".into(), by: String::new() },
            ],
        },
        Event::OtherPorts { request, ports: Vec::new(), error: "connection refused".into() },
        Event::OtherPorts {
            request,
            ports: vec![LentPort { id: "KISSCOM3".into(), ..Default::default() }],
            error: String::new(),
        },
        Event::PortBorrowed {
            request,
            loan: Some(3),
            refused: None,
            calibration: Default::default(),
        },
        Event::PortBorrowed {
            request,
            loan: Some(4),
            refused: None,
            calibration: Calibration {
                tnc: true,
                signals: vec![TestSignal::Mark, TestSignal::BitErrors],
            },
        },
        Event::PortBorrowed {
            request,
            loan: None,
            refused: Some(LoanRefusal::UnknownPort),
            calibration: Default::default(),
        },
        Event::PortBorrowed {
            request,
            loan: None,
            refused: Some(LoanRefusal::NotLent),
            calibration: Default::default(),
        },
        Event::PortBorrowed {
            request,
            loan: None,
            refused: Some(LoanRefusal::InUse { by: "buero".into() }),
            calibration: Default::default(),
        },
        Event::Loan {
            loan: 3,
            what: LoanEvent::Frame { frame: RawFrame { data: vec![0x86, 0xA2, 0x03] } },
        },
        Event::Loan { loan: 3, what: LoanEvent::Waiting { on: true } },
        Event::Loan { loan: 3, what: LoanEvent::Signal { stats: SignalStats::default() } },
        Event::Loan { loan: 3, what: LoanEvent::Heard { frame: HeardFrame::default() } },
        Event::Loan { loan: 3, what: LoanEvent::Lost { text: "COM3".into() } },
        Event::Loan { loan: 3, what: LoanEvent::Ready },
        Event::Loan { loan: 3, what: LoanEvent::Ended { why: LoanEnd::Returned } },
        Event::Loan { loan: 3, what: LoanEvent::Ended { why: LoanEnd::Gone } },
        Event::Loan { loan: 3, what: LoanEvent::Ended { why: LoanEnd::Replaced } },
        Event::Beacons { beacons: vec![beacon_info(), BeaconInfo::default()] },
        Event::Session { run: 0x0012_3456_789a_bcde },
        Event::Uploaded {
            request,
            path: "/home/pi/.paxon/Uploads/3/bild.jpg".into(),
            error: String::new(),
        },
        Event::Uploaded { request, path: String::new(), error: "disk full".into() },
        Event::Folder {
            request,
            path: "/home/pi/Paxon/Empfang".into(),
            entries: vec![
                paxcore::FolderEntry {
                    name: "alt".into(),
                    folder: true,
                    size: 0,
                    modified: String::new(),
                },
                paxcore::FolderEntry {
                    name: "bild.jpg".into(),
                    folder: false,
                    size: 52_301,
                    modified: "2026-12-19 10:04".into(),
                },
            ],
            error: String::new(),
        },
        Event::Downloaded {
            request,
            path: "/home/pi/Paxon/Empfang/bild.jpg".into(),
            offset: 0,
            size: 52_301,
            data: vec![0xff, 0xd8],
            error: String::new(),
        },
        Event::Resumed { complete: true },
        Event::Clients {
            request,
            clients: vec![paxcore::RemoteClient {
                name: "laptop".into(),
                created: "2026-12-18".into(),
                ..Default::default()
            }],
            key: Some(
                "0123abcd 0123abcd 0123abcd 0123abcd 0123abcd 0123abcd 0123abcd 0123abcd".into(),
            ),
            error: String::new(),
            relay: Some(paxcore::RelayInfo {
                url: "wss://relay.example.org".into(),
                core_id: "abcdefghijklmnopqrstuvwxyz".into(),
                online: true,
                error: String::new(),
                push: false,
            }),
            reach: None,
        },
        Event::Clients {
            request,
            clients: vec![],
            key: None,
            error: "kein Name".into(),
            relay: None,
            reach: None,
        },
        Event::Clients {
            request,
            clients: vec![],
            key: None,
            error: String::new(),
            relay: None,
            reach: Some(paxcore::Reach {
                listen: "0.0.0.0:7040".into(),
                listening: true,
                error: String::new(),
                addresses: vec!["192.168.0.34".into()],
                port: 7040,
                fixed: false,
            }),
        },
        Event::Clients {
            request,
            clients: vec![paxcore::RemoteClient {
                name: "laptop".into(),
                created: "2026-12-18".into(),
                last: "2026-12-20T21:08:46Z".into(),
                connected: true,
            }],
            key: None,
            error: String::new(),
            relay: None,
            reach: None,
        },
        Event::Sound { event: SoundEvent::Ring, call: Some("DL1ABC".into()) },
        Event::Sound { event: SoundEvent::ProgramStart, call: None },
        Event::LinksSaved { links: vec![saved_link()] },
        Event::Stopped { restart: false },
        Event::Stopped { restart: true },
        Event::JournalPage {
            request,
            channel: ch(1),
            lines: vec![
                JournalLine {
                    no: 7,
                    runs: vec![
                        JournalRun {
                            kind: OutputKind::Received,
                            time: 1_766_000_000,
                            text: "Hallo ".into(),
                        },
                        JournalRun {
                            kind: OutputKind::Sent,
                            time: 1_766_000_001,
                            text: "Welt".into(),
                        },
                    ],
                    end: Some(1_766_000_002),
                    mark: Some(LineMark::Connected),
                    list: true,
                },
                JournalLine { no: 8, ..JournalLine::default() },
            ],
        },
        Event::LogError { text: "Journal01.pxj: access denied".into() },
        Event::Snapshot { request, snapshot: Box::new(snapshot()) },
        Event::CoreSettings {
            request,
            settings: "# Paxon settings\n\nversion = 1\n".into(),
            device_numbers: Some(vec![Some(PortId(0)), None, Some(PortId(3))]),
            folders: None,
        },
        Event::CoreSettings {
            request,
            settings: "# Paxon settings\n\nversion = 1\n".into(),
            device_numbers: None,
            folders: Some(paxcore::DefaultFolders {
                receive: "/Users/ulf/Downloads".into(),
                remote: "/Users/ulf/Documents/Paxon".into(),
            }),
        },
        Event::CoreSettingsChanged {
            settings: "# Paxon settings\n\nversion = 1\n".into(),
            device_numbers: None,
        },
        Event::CoreSettingsRefused {
            by: "laptop".into(),
            settings: "# Paxon settings\n\nversion = 1\n".into(),
            device_numbers: Some(vec![Some(PortId(1))]),
        },
        Event::Report { text: "Die Stationsdatenbank wurde nicht vollständig geprüft.".into() },
        Event::Unknown,
    ]
}

/// The numbers `kind` gives the samples: every one from 0 to `count`.
fn all_kinds<T>(samples: &[T], kind: fn(&T) -> usize, count: usize) {
    let mut seen: Vec<usize> = samples.iter().map(kind).collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, (0..count).collect::<Vec<_>>(), "a kind without a sample");
}

#[test]
fn every_command_goes_through_cbor_and_back() {
    let samples = commands();
    all_kinds(&samples, command_kind, COMMANDS);
    for c in &samples {
        round_trip(c);
    }
}

#[test]
fn every_event_goes_through_cbor_and_back() {
    let samples = events();
    all_kinds(&samples, event_kind, EVENTS);
    for e in &samples {
        round_trip(e);
    }
}

fn snapshot() -> Snapshot {
    let info = PortInfo { name: "AXUDP".into(), ..PortInfo::default() };
    let radio =
        RadioPorts { device_name: "TNC2".into(), version: "2.7b".into(), ..Default::default() };
    Snapshot {
        settings: Settings::default(),
        revision: 3,
        ports: vec![PortSnapshot {
            port: PortId(1),
            status: DeviceStatus::Ready,
            detail: "host:10093".into(),
            info: Some(info),
            radio: Some(radio),
        }],
        channels: vec![
            ChannelSnapshot::default(),
            ChannelSnapshot {
                info: ChannelInfo { channel: ch(2), ..ChannelInfo::default() },
                link: Some(LinkStatus::default()),
                transfer: Some(TransferProgress::default()),
                can_cancel: true,
                send_queue: vec!["a.txt".into()],
                waiting: 1,
                reserved: true,
            },
        ],
        stations: None,
        beacon: None,
        beacons: None,
    }
}

/// A message of a newer peer: its tag is not known here, its fields neither.
#[test]
fn unknown_messages_are_read_as_unknown() {
    #[derive(Serialize)]
    struct Newer {
        t: &'static str,
        channel: usize,
        what: Vec<String>,
    }
    let mut bytes = Vec::new();
    ciborium::into_writer(
        &Newer { t: "SomethingNew", channel: ch(3), what: vec!["x".into()] },
        &mut bytes,
    )
    .unwrap();
    let c: Command = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(c, Command::Unknown);
    let e: Event = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(e, Event::Unknown);
    // a known message with a field it does not know yet
    #[derive(Serialize)]
    struct More {
        t: &'static str,
        channel: usize,
        later: bool,
    }
    let mut bytes = Vec::new();
    ciborium::into_writer(&More { t: "ClearJournal", channel: ch(2), later: true }, &mut bytes)
        .unwrap();
    let c: Command = ciborium::from_reader(bytes.as_slice()).unwrap();
    assert_eq!(c, Command::ClearJournal { channel: ch(2) });
}

/// `Event::Stopped` was a unit variant: a window of before reads the core's restart as an end,
/// a window of now reads the bytes of a core of before (and the same bytes are sent when the
/// core does not come back).
#[test]
fn stopped_reads_both_ways() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(tag = "t")]
    enum Before {
        Stopped,
    }
    let restart = proto::encode(&Event::Stopped { restart: true });
    assert_eq!(proto::decode::<Before>(&restart).unwrap(), Before::Stopped);
    #[derive(Serialize)]
    #[serde(tag = "t")]
    enum Old {
        Stopped,
    }
    let old = proto::encode(&Old::Stopped);
    assert_eq!(proto::decode::<Event>(&old).unwrap(), Event::Stopped { restart: false });
    assert_eq!(proto::encode(&Event::Stopped { restart: false }), old);
}

fn golden_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_messages.txt")
}

const HEADER: &str = "\
# The samples of crates/paxcore/tests/wire.rs as CBOR in hex: what goes between client and
# core. Every line must still be read by the current code; one that is not is a change an
# older peer cannot follow (raise proto::VERSION). Rewritten by:
# PAXON_BLESS=1 cargo test -p paxcore --test wire
";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn record() -> String {
    let mut out = format!("{HEADER}protocol {}\n\n[commands]\n", proto::VERSION);
    for c in commands() {
        writeln!(out, "{}", hex(&proto::encode(&c))).unwrap();
    }
    out.push_str("\n[events]\n");
    for e in events() {
        writeln!(out, "{}", hex(&proto::encode(&e))).unwrap();
    }
    out
}

/// Every recorded message is read; then the samples must give the same bytes.
#[test]
fn the_messages_are_the_recorded_ones() {
    let now = record();
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(golden_file(), &now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(golden_file()).expect("tests/golden_messages.txt");
    let recorded = recorded.replace("\r\n", "\n");
    let protocol = format!("protocol {}", proto::VERSION);
    assert!(
        recorded.lines().any(|l| l == protocol),
        "recorded for another protocol version: PAXON_BLESS=1 records {protocol}"
    );
    let unknown = [hex(&proto::encode(&Command::Unknown)), hex(&proto::encode(&Event::Unknown))];
    let mut section = "";
    for (no, line) in recorded.lines().enumerate() {
        if line.starts_with('[') {
            section = line;
            continue;
        }
        if line.is_empty() || line.starts_with('#') || line.starts_with("protocol") {
            continue;
        }
        let bytes = unhex(line);
        let read = if section == "[commands]" {
            proto::decode::<Command>(&bytes).map(|c| c == Command::Unknown)
        } else {
            proto::decode::<Event>(&bytes).map(|e| e == Event::Unknown)
        };
        match read {
            Ok(true) if !unknown.iter().any(|u| u == line) => {
                panic!("line {}: no longer known; raise proto::VERSION", no + 1)
            }
            Ok(_) => {}
            Err(e) => panic!("line {}: no longer read ({e}); raise proto::VERSION", no + 1),
        }
    }
    assert!(
        recorded == now,
        "the messages are encoded otherwise than recorded, but the recorded ones are still \
         read: a compatible change; PAXON_BLESS=1 records it"
    );
}

/// An extension with settings of every kind.
fn extension() -> paxon_addon::description::Description {
    let text = r#"
        id = "example"
        name = "Example modem"
        version = "1.0.0"
        interface = 1
        kind = "modem"
        views = true
        text = { de = "Ein Beispiel.", en = "An example." }
        [[setting]]
        key = "speed"
        type = "choice"
        default = "slow"
        label = { de = "Tempo", en = "Speed" }
        choice = [
            { value = "slow", label = { de = "langsam", en = "slow" }, pings = true },
            { value = "fast", label = { de = "schnell", en = "fast" }, hint = { de = "Braucht viel.", en = "Needs much." } },
        ]
        [[setting]]
        key = "tries"
        type = "number"
        default = "10"
        min = 1
        max = 20
        label = { de = "Versuche", en = "Tries" }
        [[setting]]
        key = "loud"
        type = "switch"
        default = "no"
        label = { de = "Laut", en = "Loud" }
        [[setting]]
        key = "note"
        type = "text"
        default = ""
        max = 40
        label = { de = "Notiz", en = "Note" }
    "#;
    paxon_addon::description::Description::parse(text).unwrap()
}
