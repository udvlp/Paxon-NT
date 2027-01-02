//! What each side of the protocol knows (K-1): every message's tag (its `t`), and those
//! added after the protocol version (`proto::VERSION`) was set, which go only to a peer that
//! names them in its `Hello.knows`. A message added without a new protocol version is listed
//! in `BEYOND` (`paxcore/tests/wire.rs` checks it against the messages of the version).
//!
//! A kind of device added so ([`DEVICES`]) is named in the `Hello` of both sides: a window
//! offers it only for a core that knows it, and the core keeps it from a window that does not
//! (`paxon_core::hidden`), which would delete it with the next change of the settings.

use std::collections::HashSet;

use crate::{Command, Event};

/// The tags of a peer's `Hello.knows`.
pub type Knows = HashSet<String>;

/// The kinds of device added after the protocol version, as a `Hello` names them.
pub const DEVICES: &[&str] = &[
    "device-agwpe",
    "device-node",
    "device-axip",
    "device-srp",
    "device-ipkiss",
    "device-axudp-users",
    "device-paxon",
    "device-tnc7multi",
    "device-extension",
    "device-pactor",
];

/// The settings of a KISS TNC added after the protocol version (its checksum, the lines into
/// KISS and out of it), as the `Hello` of a window names them: one that does not know them
/// gives the devices back without them, and the core puts them back (`paxon_core::hidden`).
pub const KISS_SETTINGS: &str = "kiss-settings";

/// Whether a KISS TNC tells when a frame has gone out ([`config::TncSettings::kiss_ack`]),
/// added after the protocol version, as [`KISS_SETTINGS`].
pub const KISS_ACK: &str = "kiss-ack";

/// The filter of the monitor (callsigns, radio channel), added after the protocol version, as
/// the `Hello` of both sides names it: a window offers it only for a core that has it, and what
/// a window that does not know it leaves out of the settings the core puts back.
pub const MONITOR_FILTER: &str = "monitor-filter";

/// The greeting while no window is connected ([`config::Texts::away_greeting`]), added after
/// the protocol version, as [`MONITOR_FILTER`].
pub const AWAY_GREETING: &str = "away-greeting";

/// Keying the soundmodem over CI-V ([`config::SoundmodemSettings::civ`]), added after the
/// protocol version, as [`KISS_SETTINGS`]; a core tells a window in [`crate::Hardware`].
pub const CIV_PTT: &str = "civ-ptt";

/// The channels of the sound card and the number of a soundmodem
/// ([`config::SoundmodemSettings::input_channel`]), added after the protocol version, as
/// [`CIV_PTT`].
pub const SOUND_CHANNELS: &str = "sound-channels";

/// The levels of the tones of a soundmodem ([`config::SoundmodemSettings::emphasis`]), added
/// after the protocol version, as [`CIV_PTT`].
pub const SOUND_EMPHASIS: &str = "sound-emphasis";

/// The modes of Robust Packet of a soundmodem ([`config::is_robust`]), added after the protocol
/// version, as [`CIV_PTT`].
pub const ROBUST_PACKET: &str = "robust-packet";

/// The login of the users of the access over AXUDP ([`config::AxudpUsersSettings::login`]), added
/// after the protocol version, as [`KISS_SETTINGS`]; a core tells a window in [`crate::Hardware`].
pub const USER_LOGIN: &str = "user-login";

/// The numbers of the ports of PaxNet and the ports for it alone
/// ([`config::NodeSettings::port_numbers`], [`config::NodeSettings::only_ports`]), added after
/// the protocol version, as the `Hello` of both sides names them: as [`MONITOR_FILTER`].
pub const NODE_PORTS: &str = "node-ports";

/// The convers servers PaxNet is joined with ([`config::NodeSettings::convers`]), added after
/// the protocol version, as [`NODE_PORTS`].
pub const NODE_CONVERS: &str = "node-convers";

/// The commands of the sysop's own at the prompt of PaxNet ([`config::NodeSettings::commands`]),
/// added after the protocol version, as [`NODE_PORTS`].
pub const NODE_COMMANDS: &str = "node-commands";

/// PaxNet on the radio channels of devices with layer 2 of their own
/// ([`config::NodeSettings::link_ports`]), added after the protocol version, as [`NODE_PORTS`].
pub const NODE_LINK_PORTS: &str = "node-link-ports";

/// The mailbox of PaxNet ([`config::NodeSettings::mailbox`]), added after the protocol version,
/// as [`NODE_PORTS`].
pub const NODE_MAILBOX: &str = "node-mailbox";

/// The names of all devices ([`config::DeviceKind::name`]), added after the protocol version, as
/// [`NODE_PORTS`]: before only AXUDP and AXIP devices had one.
pub const DEVICE_NAMES: &str = "device-names";

/// Sending with YAPP ([`crate::SendProtocol::Yapp`]), added after the protocol version, as the
/// `Hello` of a core names it: a window offers it only for such a core.
pub const SEND_YAPP: &str = "send-yapp";

/// Clients on other computers manage the clients' keys too ([`crate::Command::AddClient`],
/// [`crate::Command::RemoveClient`]), added after the protocol version, as the `Hello` of a core
/// names it: one of before lets only the window on its own computer.
pub const CLIENT_KEYS: &str = "client-keys";

/// The language of a station's texts ([`crate::Station::language`]), added after the protocol
/// version, as the `Hello` of a core names it: a window offers it only for such a core. A
/// change by a window that does not know it leaves it as it is (`Extensions::change_station`).
pub const STATION_LANGUAGE: &str = "station-language";

/// The passwords of Winlink (`stationdb::PasswordMethod::Winlink`), added after the protocol
/// version, as the `Hello` of both sides names them: a window offers them only for a core that
/// knows them, and the core keeps them from a window that does not, which could not read the
/// station (`paxon_core::hidden`); its changes leave them (`Extensions::change_station`).
pub const WINLINK_PASSWORDS: &str = "winlink-passwords";

/// Whether the devices of the settings are lent to another Paxon ([`config::Device::lent`]),
/// added after the protocol version, as [`KISS_SETTINGS`].
pub const LENDING: &str = "lending";

/// The `Hello` of another core that borrows a port of this one ([`Command::BorrowPort`]): no
/// window either, as [`TOOL`].
pub const BORROWER: &str = "borrower";

/// The `Hello` of a command of the core's own command line (`paxon-core --status`): it is no
/// window. The core does not count it among its clients, stations are greeted as if nobody were
/// there, and the connection it has set up ends with it.
pub const TOOL: &str = "tool";

/// With [`TOOL`] in the `Hello` of the interface for scripts and AI agents (`paxon-core --api`,
/// `--mcp`): the core logs who comes, whom it calls and when it goes.
pub const API: &str = "api";

/// The name of `kind` in [`DEVICES`]; None: a kind of the protocol version.
pub fn device(kind: &config::DeviceKind) -> Option<&'static str> {
    match kind {
        config::DeviceKind::Agwpe(_) => Some(DEVICES[0]),
        config::DeviceKind::Node(_) => Some(DEVICES[1]),
        config::DeviceKind::Axip(_) => Some(DEVICES[2]),
        config::DeviceKind::Srp(_) => Some(DEVICES[3]),
        config::DeviceKind::Ipkiss(_) => Some(DEVICES[4]),
        config::DeviceKind::AxudpUsers(_) => Some(DEVICES[5]),
        config::DeviceKind::Paxon(_) => Some(DEVICES[6]),
        config::DeviceKind::Tnc7multi(_) => Some(DEVICES[7]),
        config::DeviceKind::Addon(_) => Some(DEVICES[8]),
        config::DeviceKind::Pactor(_) => Some(DEVICES[9]),
        _ => None,
    }
}

/// Whether a peer that knows `knows` beyond the protocol version knows the kind of device.
pub fn device_known_by(kind: &config::DeviceKind, knows: &Knows) -> bool {
    device(kind).is_none_or(|name| knows.contains(name))
}

impl Command {
    /// The commands added after the protocol version: a core names them in its `Hello`.
    pub const BEYOND: &'static [&'static str] = &[
        "KeepRunning",
        "SendTextKey",
        "TextKeys",
        "SetPush",
        "SignalStats",
        "Heard",
        "Frames",
        "Beacon",
        "NodeState",
        "NodeDisconnect",
        "NodeReconnect",
        "SerialPorts",
        "TestSignal",
        "PutBeacon",
        "SendBeacon",
        "DeleteBeacon",
        "ProgramServers",
        "LentPorts",
        "OtherPorts",
        "BorrowPort",
        "Loan",
        "ReturnPort",
        "SetRadio",
        "RadioState",
        "Ping",
        "CheckPort",
        "ModemView",
        "Waterfall",
        "SetChannelAccess",
    ];

    /// The command's tag, as it goes over the wire (`t`).
    pub fn tag(&self) -> &'static str {
        match self {
            Command::ListHardware { .. } => "ListHardware",
            Command::Settings { .. } => "Settings",
            Command::ExtensionSettings { .. } => "ExtensionSettings",
            Command::AddPort { .. } => "AddPort",
            Command::RemovePort { .. } => "RemovePort",
            Command::SetParams { .. } => "SetParams",
            Command::SetChannels { .. } => "SetChannels",
            Command::Connect { .. } => "Connect",
            Command::Disconnect { .. } => "Disconnect",
            Command::SendText { .. } => "SendText",
            Command::SendTextBlock { .. } => "SendTextBlock",
            Command::SendCommand { .. } => "SendCommand",
            Command::SendBytes { .. } => "SendBytes",
            Command::SetLocalEcho { .. } => "SetLocalEcho",
            Command::SetCharset { .. } => "SetCharset",
            Command::LinkStats { .. } => "LinkStats",
            Command::DeviceNumbers { .. } => "DeviceNumbers",
            Command::Reserve { .. } => "Reserve",
            Command::SendFile { .. } => "SendFile",
            Command::PutStation { .. } => "PutStation",
            Command::DeleteStation { .. } => "DeleteStation",
            Command::CancelTransfer { .. } => "CancelTransfer",
            Command::RemoveWaitingFiles { .. } => "RemoveWaitingFiles",
            Command::SetInitCommands { .. } => "SetInitCommands",
            Command::SetDeinitCommands { .. } => "SetDeinitCommands",
            Command::SetKeepalive { .. } => "SetKeepalive",
            Command::Calibrate { .. } => "Calibrate",
            Command::PactorBreakIn { .. } => "PactorBreakIn",
            Command::PactorChangeOver { .. } => "PactorChangeOver",
            Command::Shutdown { .. } => "Shutdown",
            Command::JournalPage { .. } => "JournalPage",
            Command::ClearJournal { .. } => "ClearJournal",
            Command::Snapshot { .. } => "Snapshot",
            Command::Subscribe { .. } => "Subscribe",
            Command::Unknown => "Unknown",
            Command::CoreSettings { .. } => "CoreSettings",
            Command::PutCoreSettings { .. } => "PutCoreSettings",
            Command::ChangeStation { .. } => "ChangeStation",
            Command::Resume { .. } => "Resume",
            Command::ListClients { .. } => "ListClients",
            Command::AddClient { .. } => "AddClient",
            Command::RemoveClient { .. } => "RemoveClient",
            Command::Upload { .. } => "Upload",
            Command::ListFolder { .. } => "ListFolder",
            Command::Download { .. } => "Download",
            Command::KeepRunning { .. } => "KeepRunning",
            Command::SendTextKey { .. } => "SendTextKey",
            Command::TextKeys { .. } => "TextKeys",
            Command::SetPush { .. } => "SetPush",
            Command::SignalStats { .. } => "SignalStats",
            Command::Heard { .. } => "Heard",
            Command::Frames { .. } => "Frames",
            Command::Beacon { .. } => "Beacon",
            Command::NodeState { .. } => "NodeState",
            Command::NodeDisconnect { .. } => "NodeDisconnect",
            Command::NodeReconnect { .. } => "NodeReconnect",
            Command::SerialPorts { .. } => "SerialPorts",
            Command::TestSignal { .. } => "TestSignal",
            Command::PutBeacon { .. } => "PutBeacon",
            Command::SendBeacon { .. } => "SendBeacon",
            Command::DeleteBeacon { .. } => "DeleteBeacon",
            Command::ProgramServers { .. } => "ProgramServers",
            Command::LentPorts { .. } => "LentPorts",
            Command::OtherPorts { .. } => "OtherPorts",
            Command::BorrowPort { .. } => "BorrowPort",
            Command::Loan { .. } => "Loan",
            Command::ReturnPort { .. } => "ReturnPort",
            Command::SetRadio { .. } => "SetRadio",
            Command::RadioState { .. } => "RadioState",
            Command::Ping { .. } => "Ping",
            Command::CheckPort { .. } => "CheckPort",
            Command::ModemView { .. } => "ModemView",
            Command::Waterfall { .. } => "Waterfall",
            Command::SetChannelAccess { .. } => "SetChannelAccess",
        }
    }

    /// Whether a core that knows `knows` beyond the protocol version reads the command.
    pub fn known_by(&self, knows: &Knows) -> bool {
        let content = match self {
            Command::AddPort { device, .. } => device_known_by(device, knows),
            Command::SendFile { file, .. } if file.protocol == crate::SendProtocol::Yapp => {
                knows.contains(SEND_YAPP)
            }
            _ => true,
        };
        content && known(self.tag(), Self::BEYOND, knows)
    }
}

impl Event {
    /// The events added after the protocol version: a client names them in its `Hello`.
    pub const BEYOND: &'static [&'static str] = &[
        "UpdateProgram",
        "CoreState",
        "TextKeys",
        "SignalStats",
        "Heard",
        "Frames",
        "Beacon",
        "CorrectionFile",
        "NodeState",
        "SerialPorts",
        "Beacons",
        "ProgramServers",
        "LentPorts",
        "OtherPorts",
        "PortBorrowed",
        "Loan",
        "RadioState",
        "PingResult",
        "PortCheck",
        "ModemView",
        "Waterfall",
    ];

    /// The event's tag, as it goes over the wire (`t`).
    pub fn tag(&self) -> &'static str {
        match self {
            Event::PortStatus { .. } => "PortStatus",
            Event::RadioPorts { .. } => "RadioPorts",
            Event::Output { .. } => "Output",
            Event::BoxListLine { .. } => "BoxListLine",
            Event::PathChanged { .. } => "PathChanged",
            Event::LineMark { .. } => "LineMark",
            Event::Channel { .. } => "Channel",
            Event::LinkStatus { .. } => "LinkStatus",
            Event::LinkStats { .. } => "LinkStats",
            Event::ConnectResult { .. } => "ConnectResult",
            Event::Connected { .. } => "Connected",
            Event::Disconnected { .. } => "Disconnected",
            Event::Transfer { .. } => "Transfer",
            Event::CanCancel { .. } => "CanCancel",
            Event::SendQueue { .. } => "SendQueue",
            Event::DisconnectAgain { .. } => "DisconnectAgain",
            Event::Channels { .. } => "Channels",
            Event::Message { .. } => "Message",
            Event::Stations { .. } => "Stations",
            Event::Hardware { .. } => "Hardware",
            Event::StationsNotSaved { .. } => "StationsNotSaved",
            Event::Station { .. } => "Station",
            Event::Sound { .. } => "Sound",
            Event::LinksSaved { .. } => "LinksSaved",
            Event::Stopped { .. } => "Stopped",
            Event::JournalPage { .. } => "JournalPage",
            Event::LogError { .. } => "LogError",
            Event::Snapshot { .. } => "Snapshot",
            Event::Unknown => "Unknown",
            Event::CoreSettings { .. } => "CoreSettings",
            Event::Report { .. } => "Report",
            Event::CoreSettingsChanged { .. } => "CoreSettingsChanged",
            Event::CoreSettingsRefused { .. } => "CoreSettingsRefused",
            Event::StationRefused { .. } => "StationRefused",
            Event::Session { .. } => "Session",
            Event::Resumed { .. } => "Resumed",
            Event::Clients { .. } => "Clients",
            Event::Uploaded { .. } => "Uploaded",
            Event::Folder { .. } => "Folder",
            Event::Downloaded { .. } => "Downloaded",
            Event::StationChanged { .. } => "StationChanged",
            Event::SentBy { .. } => "SentBy",
            Event::UpdateProgram { .. } => "UpdateProgram",
            Event::CoreState { .. } => "CoreState",
            Event::TextKeys { .. } => "TextKeys",
            Event::SignalStats { .. } => "SignalStats",
            Event::Heard { .. } => "Heard",
            Event::Frames { .. } => "Frames",
            Event::Beacon { .. } => "Beacon",
            Event::CorrectionFile { .. } => "CorrectionFile",
            Event::NodeState { .. } => "NodeState",
            Event::ProgramServers { .. } => "ProgramServers",
            Event::LentPorts { .. } => "LentPorts",
            Event::OtherPorts { .. } => "OtherPorts",
            Event::PortBorrowed { .. } => "PortBorrowed",
            Event::Loan { .. } => "Loan",
            Event::SerialPorts { .. } => "SerialPorts",
            Event::Beacons { .. } => "Beacons",
            Event::RadioState { .. } => "RadioState",
            Event::PingResult { .. } => "PingResult",
            Event::PortCheck { .. } => "PortCheck",
            Event::ModemView { .. } => "ModemView",
            Event::Waterfall { .. } => "Waterfall",
        }
    }

    /// Whether a client that knows `knows` beyond the protocol version reads the event.
    pub fn known_by(&self, knows: &Knows) -> bool {
        known(self.tag(), Self::BEYOND, knows)
    }
}

/// A message of the protocol version, or one beyond it that the peer knows.
fn known(tag: &str, beyond: &[&str], knows: &Knows) -> bool {
    !beyond.contains(&tag) || knows.contains(tag)
}

/// The tags `beyond` for a `Hello.knows`.
pub fn knows(beyond: &[&str]) -> Vec<String> {
    beyond.iter().map(|t| t.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_beyond_the_version_goes_only_to_who_knows_it() {
        let beyond = ["New"];
        let none = Knows::new();
        let some: Knows = ["New".to_string()].into();
        assert!(known("Message", &beyond, &none));
        assert!(!known("New", &beyond, &none));
        assert!(known("New", &beyond, &some));
        assert_eq!(knows(&beyond), vec!["New".to_string()]);
    }

    /// An AGWPE device, the node, an AXIP and an SRP device go only to a core that knows them,
    /// the kinds of the version to all.
    #[test]
    fn a_device_beyond_the_version_goes_only_to_who_knows_it() {
        let add = |device| Command::AddPort { port: crate::PortId(0), device, saved: Vec::new() };
        let agwpe = add(config::DeviceKind::Agwpe(Default::default()));
        let some: Knows = knows(DEVICES).into_iter().collect();
        assert!(!agwpe.known_by(&Knows::new()) && agwpe.known_by(&some));
        let node = add(config::DeviceKind::Node(Default::default()));
        assert!(!node.known_by(&["device-agwpe".to_string()].into()) && node.known_by(&some));
        let axip = add(config::DeviceKind::Axip(Default::default()));
        let before = ["device-agwpe".to_string(), "device-node".to_string()].into();
        assert!(!axip.known_by(&before) && axip.known_by(&some));
        let srp = add(config::DeviceKind::Srp(Default::default()));
        let before = DEVICES[..3].iter().map(|d| d.to_string()).collect();
        assert!(!srp.known_by(&before) && srp.known_by(&some));
        let ipkiss = add(config::DeviceKind::Ipkiss(Default::default()));
        let before = DEVICES[..4].iter().map(|d| d.to_string()).collect();
        assert!(!ipkiss.known_by(&before) && ipkiss.known_by(&some));
        assert!(add(config::DeviceKind::Flexnet(Default::default())).known_by(&Knows::new()));
    }

    /// A file goes with YAPP only to a core that sends with it.
    #[test]
    fn a_send_protocol_beyond_the_version_goes_only_to_who_knows_it() {
        let send = |protocol| Command::SendFile {
            channel: crate::testing::ch(1),
            file: crate::SendFile {
                source: crate::SendSource::Data { name: "a".into(), data: Vec::new() },
                protocol,
                text_before: None,
                text_after: None,
                part_kb: None,
            },
        };
        let yapp = send(crate::SendProtocol::Yapp);
        assert!(!yapp.known_by(&Knows::new()) && yapp.known_by(&[SEND_YAPP.to_string()].into()));
        assert!(send(crate::SendProtocol::GoText).known_by(&Knows::new()));
    }
}
