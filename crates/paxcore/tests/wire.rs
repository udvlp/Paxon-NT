//! Every command and every event goes through CBOR and comes back the same: the values that
//! will go between the client and the core in two processes.

use std::fmt::Debug;

use paxcore::{
    BinMode, ChannelInfo, ChannelSnapshot, Charset, Command, ConnStatus, ConnectError,
    DeviceStatus, DisconnectReason, Event, ExtensionSettings, Hardware, IncomingConnect,
    JournalLine, JournalRun, L2Stats, LineMark, LinkFlags, LinkPhase, LinkStats, LinkStatus,
    MyCall, OutputKind, PortInfo, PortSnapshot, RadioPort, RadioPorts, RequestId, SavedLink,
    SendFile, SendProtocol, SendSource, Settings, Snapshot, SoundEvent, Station, StationType,
    TransferProgress,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// `v` written as CBOR and read again.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(v: &T) {
    let mut bytes = Vec::new();
    ciborium::into_writer(v, &mut bytes).expect("written");
    let back: T = ciborium::from_reader(bytes.as_slice()).expect("read");
    assert_eq!(&back, v);
}

/// The place of a command in the list of its kinds. A new kind does not compile here until it
/// has its number; then `COMMANDS` and the samples need it too.
fn command_kind(c: &Command) -> usize {
    match c {
        Command::ListHardware { .. } => 0,
        Command::Settings(_) => 1,
        Command::ExtensionSettings(_) => 2,
        Command::AddPort { .. } => 3,
        Command::RemovePort { .. } => 4,
        Command::SetParams { .. } => 5,
        Command::SetChannels(_) => 6,
        Command::Connect { .. } => 7,
        Command::Disconnect { .. } => 8,
        Command::SendText { .. } => 9,
        Command::SendTextBlock { .. } => 10,
        Command::SendCommand { .. } => 11,
        Command::SendBytes { .. } => 12,
        Command::SetLocalEcho { .. } => 13,
        Command::SetCharset { .. } => 14,
        Command::LinkStats { .. } => 15,
        Command::DeviceNumbers(_) => 16,
        Command::Reserve { .. } => 17,
        Command::SendFile { .. } => 18,
        Command::PutStation(_) => 19,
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
    }
}
const COMMANDS: usize = 34;

/// As [`command_kind`] for the events.
fn event_kind(e: &Event) -> usize {
    match e {
        Event::PortStatus { .. } => 0,
        Event::RadioPorts { .. } => 1,
        Event::Output { .. } => 2,
        Event::BoxListLine { .. } => 3,
        Event::PathChanged { .. } => 4,
        Event::LineMark { .. } => 5,
        Event::Channel(_) => 6,
        Event::LinkStatus { .. } => 7,
        Event::LinkStats { .. } => 8,
        Event::ConnectResult { .. } => 9,
        Event::Connected { .. } => 10,
        Event::Disconnected { .. } => 11,
        Event::Transfer { .. } => 12,
        Event::CanCancel { .. } => 13,
        Event::SendQueue { .. } => 14,
        Event::DisconnectAgain { .. } => 15,
        Event::Channels(_) => 16,
        Event::Message(_) => 17,
        Event::Stations(_) => 18,
        Event::Hardware { .. } => 19,
        Event::StationsNotSaved(_) => 20,
        Event::Station { .. } => 21,
        Event::Sound { .. } => 22,
        Event::LinksSaved(_) => 23,
        Event::Stopped => 24,
        Event::JournalPage { .. } => 25,
        Event::LogError(_) => 26,
        Event::Snapshot { .. } => 27,
    }
}
const EVENTS: usize = 28;

fn station() -> Station {
    let mut s = Station::new("DB0ABC-8");
    s.name = "Box".into();
    s
}

fn saved_link() -> SavedLink {
    SavedLink {
        port: 2,
        handle: 7,
        l2: vec!["V2 1 0".into(), "S 3".into()],
        my_call: "DG1FAZ-1".into(),
        path: "DB0ABC DB0XYZ".into(),
        real_path: "DB0ABC".into(),
        outgoing: true,
        history: vec!["DB0XYZ".into()],
        channel: 3,
        station_type: StationType::Box,
        local_echo: false,
        bin_mode: BinMode::Didadit,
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
        ui_port: Some(3),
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
        Command::Settings(settings),
        Command::ExtensionSettings(Box::new(extensions)),
        Command::AddPort { port: 2, device, saved: vec![saved_link()] },
        Command::AddPort { port: 3, device: config::DeviceKind::Flexnet, saved: Vec::new() },
        Command::RemovePort { port: 2 },
        Command::SetParams { port: 2, params: ax25::Params::default() },
        Command::SetChannels(20),
        Command::Connect {
            request,
            channel: Some(4),
            port: 2,
            radio: Some(255),
            my_call: "DG1FAZ".into(),
            path: "DB0ABC VIA DB0XYZ".into(),
        },
        Command::Disconnect { channel: 4 },
        Command::SendText { channel: 0, text: "Grüße\n".into() },
        Command::SendTextBlock { channel: 1, text: "^G".into() },
        Command::SendCommand { channel: 1, text: "L\n".into() },
        Command::SendBytes { channel: 1, data: vec![0, 0xC0, 0xFF] },
        Command::SetLocalEcho { channel: 1, on: false },
        Command::SetCharset { channel: 1, charset: Charset::Utf8 },
        Command::LinkStats { request, channel: 1 },
        Command::DeviceNumbers(vec![Some(0), None, Some(2)]),
        Command::Reserve { channel: 5, reserved: true },
        Command::SendFile {
            channel: 1,
            file: file(SendSource::File { path: "C:/Daten/a.zip".into(), parts: Some(vec![true]) }),
        },
        Command::SendFile {
            channel: 1,
            file: file(SendSource::Data { name: "text.txt".into(), data: b"abc".to_vec() }),
        },
        Command::PutStation(station()),
        Command::DeleteStation { call: "DB0ABC-8".into() },
        Command::CancelTransfer { channel: 1 },
        Command::RemoveWaitingFiles { channel: 1 },
        Command::SetInitCommands { port: 3, lines: vec!["M IUSC".into()] },
        Command::SetDeinitCommands { port: 3, lines: Vec::new() },
        Command::SetKeepalive { port: 2, seconds: 30 },
        Command::Calibrate { port: 2, minutes: 1 },
        Command::PactorBreakIn { channel: 2 },
        Command::PactorChangeOver { channel: 2 },
        Command::Shutdown { keep_links: true },
        Command::JournalPage {
            request: RequestId(3),
            channel: 2,
            before: Some(1 << 40),
            count: 50,
        },
        Command::JournalPage { request: RequestId(4), channel: 0, before: None, count: 1250 },
        Command::ClearJournal { channel: 2 },
        Command::Snapshot { request: RequestId(5) },
        Command::Subscribe { channels: Some(vec![1, 3]), monitor: false },
        Command::Subscribe { channels: None, monitor: true },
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
        interfaces: vec![devices::kernel::Interface {
            name: "ax0".into(),
            call: Some("DB0XYZ-10".into()),
            mtu: Some(256),
            up: true,
        }],
    };
    let info = ChannelInfo {
        channel: 2,
        status: ConnStatus::Connected,
        port: 1,
        my_call: "DG1FAZ".into(),
        call: "DB0ABC".into(),
        digis: "DB0XYZ".into(),
        station_type: StationType::Digi,
        outgoing: true,
        local_echo: true,
        pactor: false,
        bin_mode: BinMode::AutoBin,
        charset: Charset::Auto,
    };
    vec![
        Event::PortStatus {
            port: 1,
            status: DeviceStatus::Ready,
            text: "Bereit - host:10093".into(),
            info: Some(PortInfo {
                name: "AXUDP host:10093".into(),
                id: "AXUDP10093".into(),
                ready_text: "host:10093".into(),
            }),
        },
        Event::PortStatus { port: 2, status: DeviceStatus::Error, text: String::new(), info: None },
        Event::RadioPorts {
            port: 3,
            device_name: "PTC-II".into(),
            version: "3.2".into(),
            ports: vec![RadioPort { name: "PTC-II PACTOR".into(), handle: 255, id: "HM31".into() }],
        },
        Event::Output { channel: 0, kind: OutputKind::MonitorRx, text: "fm DB0ABC\n".into() },
        Event::BoxListLine { channel: 1 },
        Event::PathChanged { channel: 1, reconnect: true },
        Event::LineMark { channel: 1, mark: LineMark::Disconnected },
        Event::Channel(info),
        Event::LinkStatus { channel: 2, status },
        Event::LinkStats {
            request,
            channel: 2,
            stats: Some(LinkStats { status: Some(status), rx_bytes: 1, tx_bytes: 2, l2: Some(l2) }),
        },
        Event::LinkStats { request, channel: 9, stats: None },
        Event::ConnectResult { request, channel: 2, result: Ok(()) },
        Event::ConnectResult { request, channel: 0, result: Err(ConnectError::NotSimultaneous) },
        Event::Connected { channel: 2, outgoing: false },
        Event::Disconnected { channel: 2, reason: DisconnectReason::LinkFailure },
        Event::Transfer {
            channel: 2,
            progress: Some(TransferProgress {
                file_name: "a.zip".into(),
                percent: 12.5,
                bytes: 1024,
                total: 8192,
                baud: 1200,
                preparing: false,
            }),
        },
        Event::Transfer { channel: 2, progress: None },
        Event::CanCancel { channel: 2, can: true },
        Event::SendQueue { channel: 2, files: vec!["a.zip".into(), "b.txt".into()], waiting: 1 },
        Event::DisconnectAgain { channel: 2 },
        Event::Channels(10),
        Event::Message("Keine Verbindung".into()),
        Event::Stations(vec![station(), Station::new("DL1ABC")]),
        Event::Hardware { request, hardware },
        Event::StationsNotSaved("no file".into()),
        Event::Station { call: "DB0ABC-8".into(), station: Some(station()) },
        Event::Station { call: "DL1ABC".into(), station: None },
        Event::Sound { event: SoundEvent::Ring, call: Some("DL1ABC".into()) },
        Event::Sound { event: SoundEvent::ProgramStart, call: None },
        Event::LinksSaved(vec![saved_link()]),
        Event::Stopped,
        Event::JournalPage {
            request,
            channel: 1,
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
        Event::LogError("Journal01.pxj: access denied".into()),
        Event::Snapshot { request, snapshot: Box::new(snapshot()) },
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
    let radio = RadioPorts { device_name: "TNC2".into(), version: "2.7b".into(), ports: vec![] };
    Snapshot {
        settings: Settings::default(),
        revision: 3,
        ports: vec![PortSnapshot {
            port: 1,
            status: DeviceStatus::Ready,
            text: "Ready".into(),
            info: Some(info),
            radio: Some(radio),
        }],
        channels: vec![
            ChannelSnapshot::default(),
            ChannelSnapshot {
                link: Some(LinkStatus::default()),
                transfer: Some(TransferProgress::default()),
                can_cancel: true,
                send_queue: vec!["a.txt".into()],
                waiting: 1,
                reserved: true,
                ..ChannelSnapshot::default()
            },
        ],
    }
}
