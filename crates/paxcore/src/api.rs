//! Commands to the core and events from it, and the values they carry.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use ax25::Params;
use serde::{Deserialize, Serialize};

use devices::hostmode::{LinkDevice, LinkSink, RadioId, RadioPort, Startup};

use crate::device::DeviceKind;
pub use crate::ids::{ChannelNo, Console, LinkHandle, PortId};

use crate::port::{DeviceStatus, PortInfo};
use crate::state::Snapshot;
/// The events a sound can go with ([`Event::Sound`]).
pub use paxtypes::SoundEvent;
/// The other station's kind, protocol for files and what happens when it connects; the
/// character set for it.
pub use paxtypes::{
    BinaryProtocol, BitErrors, Calibration, ChannelAccess, Charset, HeardFrame, IncomingConnect,
    ModemLevel, ModemStage, ModemView, RadioSetting, RadioState, SignalStats, StationType,
    TestSignal, TextKind, Waterfall,
};
/// A station of the station database.
pub use stationdb::Entry as Station;

/// Opens a link device (hostmode TNC, FlexNet) for [`BuiltDevice::Link`](crate::BuiltDevice::Link): called with the
/// sink for the device's events and what the device needs at the start (monitor flags, own
/// calls, the links kept at the last end of the program). It runs in the thread of the core
/// that opens and closes the ports one after the other, after the ports removed before have
/// been closed; the device opens in its own thread.
pub type LinkOpener = Box<dyn FnOnce(LinkSink, Startup) -> Box<dyn LinkDevice> + Send>;

/// Settings of a link port.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkParams {
    /// Remote commands of a new link count only after the device has delivered all data the
    /// link had received so far ([`devices::hostmode::LinkEvent::ReceiveIdle`]): hostmode
    /// TNCs. FlexNet: false.
    pub remote_after_idle: bool,
    /// The links carry a stream of bytes: the bounds of what is handed over at once get lost on
    /// the way (extensions).
    #[serde(default)]
    pub stream: bool,
    /// The device asks stations whether they hear this one
    /// ([`devices::hostmode::LinkCommand::Ping`]).
    #[serde(default)]
    pub pings: bool,
    /// The device tells how its modem stands ([`devices::hostmode::LinkCommand::View`]).
    #[serde(default)]
    pub views: bool,
}

/// Monitor flags.
pub mod monitor {
    pub const STATUS: u32 = 2;
    pub const INFORMATION: u32 = 4;
    pub const INFORMATION_CONTENT: u32 = 8;
    pub const UNPROTO: u32 = 16;
    pub const LOCAL: u32 = 64;
    pub const INFORMATION_BINARY: u32 = 128;
    pub const PORT: u32 = 256;
    /// The monitor runs when one of these is set.
    pub const ENABLED: u32 = STATUS | INFORMATION | UNPROTO;
    /// The default of a new installation.
    pub const DEFAULT: u32 = STATUS | INFORMATION | INFORMATION_CONTENT | UNPROTO | LOCAL | PORT;
}

/// An own call and the SSIDs to use with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyCall {
    /// Without SSID.
    pub call: String,
    pub ssids: Vec<u8>,
}

impl MyCall {
    pub fn new(call: &str, ssids: &[u8]) -> MyCall {
        MyCall { call: call.trim().to_ascii_uppercase(), ssids: ssids.to_vec() }
    }

    /// The call with the SSID; without "-0".
    pub fn with_ssid(&self, ssid: u8) -> String {
        if ssid == 0 { self.call.clone() } else { format!("{}-{}", self.call, ssid) }
    }
}

/// Settings of the core.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Connection channels (1..=40); the monitor is a console besides them ([`Console`]).
    pub channels: usize,
    pub my_calls: Vec<MyCall>,
    /// [`monitor`] flags.
    pub monitor: u32,
    /// The monitor shows only frames from, to or over these callsigns ("DB0ABC DG1FAZ-7
    /// DB0*"; without an SSID: with any); empty: all.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub monitor_calls: String,
    /// The monitor shows only the radio channel with this radio ID (as `ui_radio`); empty, or
    /// one that no port has now: all.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub monitor_radio: String,
    /// Default for stations without an entry of their own (see [`crate::Extensions`]).
    pub incoming: IncomingConnect,
    /// Send the SID on incoming connects and as answer to the SID of a station called.
    pub send_sid: bool,
    pub hide_sent_sid: bool,
    pub hide_received_sid: bool,
    /// Echo of sent text in the channel (default of new connections).
    pub local_echo: bool,
    /// Date and time at the end of "Connected to" and "Disconnected from", the time of day to
    /// the millisecond in front of each monitor header (Timestamp; Paxon: a line with date
    /// and time below the status lines, nothing in the monitor).
    pub timestamp: bool,
    /// Sent after an incoming connect (after the SID); empty: none. Variables are not
    /// expanded here (see [`crate::Extensions::greeting`]).
    pub greeting: String,
    /// Program version for the SID ("4.0.4030").
    pub version: String,
    /// UI frames from the monitor channel: the stored radio ID (Config.UIPort: "AXUDP10093",
    /// "HM31", "FLEX03"), looked up when sending among the open frame ports and the radio
    /// ports of the link ports; failing that `ui_port`. Then destination path and own call.
    pub ui_radio: String,
    pub ui_port: Option<PortId>,
    pub ui_destination: String,
    pub ui_my_call: String,
    /// Lines the journal of each console keeps.
    pub console_rows: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            channels: 8,
            my_calls: Vec::new(),
            monitor: monitor::DEFAULT,
            monitor_calls: String::new(),
            monitor_radio: String::new(),
            incoming: IncomingConnect::Accept,
            send_sid: true,
            hide_sent_sid: true,
            hide_received_sid: true,
            local_echo: true,
            timestamp: false,
            greeting: String::new(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            ui_radio: String::new(),
            ui_port: None,
            ui_destination: String::new(),
            ui_my_call: String::new(),
            console_rows: 1250,
        }
    }
}

/// A result without a value on the wire: the error, or nothing for success (the unit of `Ok`
/// would not come back through the tagged enums).
mod error_or_ok {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, E: Serialize>(
        r: &Result<(), E>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        r.as_ref().err().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, E: Deserialize<'de>>(
        d: D,
    ) -> Result<Result<(), E>, D::Error> {
        Ok(Option::<E>::deserialize(d)?.map_or(Ok(()), Err))
    }
}

/// A beacon ([`Command::Beacon`]): a text sent as UI frame.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beacon {
    /// The ID of the radio channel (as [`Settings::ui_radio`]).
    pub radio: String,
    pub my_call: String,
    /// The destination and the digipeaters ("BEACON DB0ABC").
    pub destination: String,
    /// At most [`BEACON_MAX_TEXT`] bytes in code page 1252.
    pub text: String,
    /// Sent again every so many minutes ([`BEACON_MIN_MINUTES`] to [`BEACON_MAX_MINUTES`]);
    /// 0: once.
    pub minutes: u32,
}

pub const BEACON_MIN_MINUTES: u32 = 1;
pub const BEACON_MAX_MINUTES: u32 = 1440;
pub const BEACON_MAX_TEXT: usize = 256;

/// The beacon that repeats ([`Event::Beacon`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconState {
    pub beacon: Beacon,
    /// The seconds until it goes out next, when this was told.
    pub next: u32,
    /// It is due, but its radio channel is not ready: it goes out once that is.
    pub waiting: bool,
    /// How often it went out since it was started.
    pub sent: u32,
}

/// A beacon of the core as it runs ([`Event::Beacons`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeaconInfo {
    /// Names it in [`Command::PutBeacon`] while the core runs.
    pub id: u32,
    pub beacon: config::BeaconSettings,
    /// The seconds until it goes out next, when this was told; None: it is switched off.
    pub next: Option<u32>,
    /// The seconds since it went out last; None: not yet since the start of the core.
    pub last: Option<u32>,
    /// It is due, but its radio channel is not ready, or PaxNet does not run: it goes out once
    /// that has changed.
    pub waiting: bool,
    /// It was not sent the last time: this file it names was not there.
    pub missing: Option<String>,
    /// How often it went out since the core was started.
    pub sent: u32,
}

/// Least and most connection channels.
pub const MIN_CHANNELS: usize = 1;
pub const MAX_CHANNELS: usize = 40;

/// A link kept across an end of the program: the layer 2 state from
/// [`ax25::Engine::link_snapshot`] and the connection.
/// Storing it is the caller's business; it comes back with [`Command::AddPort`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLink {
    pub port: PortId,
    /// The link on the port.
    pub handle: LinkHandle,
    /// Frame port: the layer 2 state; link port: none (the TNC or kernel keeps it).
    pub l2: Option<ax25::LinkSnapshot>,
    pub my_call: String,
    /// Current path (after connects through digipeaters).
    pub path: String,
    /// The path the link was set up with.
    pub real_path: String,
    pub outgoing: bool,
    pub history: Vec<String>,
    /// The channel it had; None (0 on the wire): the next free one.
    #[serde(with = "crate::ids::channel_or_zero")]
    pub channel: Option<ChannelNo>,
    pub station_type: StationType,
    pub local_echo: bool,
    /// The other station's protocol for files; none: not known yet.
    pub bin_mode: Option<BinaryProtocol>,
    /// Compression is on (`//COMP`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compression: bool,
    #[serde(default, skip_serializing_if = "Charset::is_default")]
    pub charset: Charset,
    /// The other station writes UTF-8 (counts for [`Charset::Auto`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub utf8: bool,
}

/// The protocol a file is sent with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendProtocol {
    /// As text, line endings converted to CR.
    Text,
    AutoBin,
    Didadit,
    /// Encoded with 7Plus, its parts as text (since `proto::VERSION` 2).
    SevenPlus,
    /// As text between ` go_text. NAME` and ` stop_text.` (since `proto::VERSION` 2).
    GoText,
    /// Only for a core that names it ([`crate::knows::SEND_YAPP`]).
    Yapp,
}

/// Where the data of a file to send comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendSource {
    /// A file on the machine of the core; `parts`: the BinSplit parts to send (index = part
    /// - 1), None: all.
    File { path: PathBuf, parts: Option<Vec<bool>> },
    /// Data from the user (typed text, a file signed with PGP), sent as `name`.
    Data {
        name: String,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
}

/// A file to send ([`Command::SendFile`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendFile {
    pub source: SendSource,
    pub protocol: SendProtocol,
    /// Text sent before and after the file as typed (CR LF line ends, `%n` and the other
    /// values filled in by the core); None: none.
    pub text_before: Option<String>,
    pub text_after: Option<String>,
    /// Size of a BinSplit part in kB; None: the file is sent whole. Only AutoBin and Didadit
    /// split.
    pub part_kb: Option<u32>,
}

/// The settings of the extensions ([`crate::Extensions::set_settings`]): the parts of the
/// program's settings that transfers, remote commands, texts and PGP checks use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ExtensionSettings {
    pub texts: config::Texts,
    /// Remote command name (lower case) -> allowed.
    pub remote_commands: BTreeMap<String, bool>,
    /// Event name -> sound.
    pub sounds: BTreeMap<SoundEvent, config::Sound>,
    pub files: config::Files,
    pub extended: config::Extended,
}

/// The devices of the core's computer the settings of a device can choose from
/// ([`Command::ListHardware`], [`crate::DeviceFactory::hardware`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hardware {
    /// Serial ports by name ("COM3", "/dev/ttyUSB0").
    pub serial_ports: Vec<String>,
    /// AATiS USB modems.
    pub modems: Vec<String>,
    /// Sound cards for recording and playing (the soundmodem).
    pub sound_inputs: Vec<String>,
    pub sound_outputs: Vec<String>,
    /// Always empty: the AX.25 interfaces of the Linux kernel, for a device there was up to
    /// 4.0.4048. A window or an app of protocol version 2 does not read the message without
    /// it; it goes with the next version.
    pub interfaces: Vec<Interface>,
    /// The operating system of the core's computer as Rust names it
    /// (`std::env::consts::OS`: "windows", "linux", "macos"): which kinds of device it can
    /// run and how it names serial ports. Empty: a core of before that did not tell it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub system: String,
    /// The core keys the soundmodem over CI-V too ([`config::SoundmodemSettings::civ`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub civ_ptt: bool,
    /// The core uses the channel of the sound card a soundmodem is set to
    /// ([`config::SoundmodemSettings::input_channel`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sound_channels: bool,
    /// The core sends the tones of a soundmodem at different levels
    /// ([`config::SoundmodemSettings::emphasis`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sound_emphasis: bool,
    /// The core's soundmodem has Robust Packet ([`config::is_robust`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub robust_packet: bool,
    /// The users of the core's access over AXUDP can log in
    /// ([`config::AxudpUsersSettings::login`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub user_login: bool,
    /// USB sound chips of the CM108 family, which key the transmitter. Empty from a core of
    /// before too, which did not tell them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cm108: Vec<String>,
    /// The extensions in the core's folder for them, those that cannot be used too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<ExtensionInfo>,
}

/// An extension of the core's computer ([`Hardware::extensions`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionInfo {
    /// The name of its folder ([`config::AddonSettings::extension`]).
    pub id: String,
    /// What it is; None: it cannot be used.
    pub description: Option<paxon_addon::description::Description>,
    /// Why it cannot be used, in the core's language.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fault: String,
}

/// An AX.25 interface of the Linux kernel ([`Hardware::interfaces`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    /// "ax0"
    pub name: String,
    /// Its call ("DB0XYZ-10"); `None` if it cannot be read.
    pub call: Option<String>,
    pub mtu: Option<usize>,
    pub up: bool,
}

/// Names a command the asker waits for an answer to ([`Command::Connect`],
/// [`Command::LinkStats`], [`Command::ListHardware`]); the answer carries it, so that the asker
/// knows its own answer. The asker chooses it; the core only hands it back.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct RequestId(pub u32);

/// Where the notifications of a client go and which it wants ([`Command::SetPush`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushTarget {
    pub platform: PushPlatform,
    /// The device at the push service (Firebase Cloud Messaging).
    pub token: String,
    /// A station has connected.
    #[serde(default)]
    pub incoming: bool,
    /// A station has sent text (told together, at most once a minute for each channel).
    #[serde(default)]
    pub text: bool,
    /// A connection has ended, or did not come about.
    #[serde(default)]
    pub disconnected: bool,
    /// A file transfer is done, cancelled or has failed.
    #[serde(default)]
    pub transfer: bool,
}

/// The system of a phone ([`PushTarget`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PushPlatform {
    Android,
    Ios,
}

/// The core's link to a relay ([`Event::Clients`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayInfo {
    /// The relay's address as set; empty: off.
    pub url: String,
    /// The core's ID at the relay; empty: none yet (made when the relay is first used).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core_id: String,
    /// Logged in at the relay.
    #[serde(default)]
    pub online: bool,
    /// Why the last attempt failed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// The relay passes notifications on ([`Command::SetPush`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub push: bool,
}

/// How the core runs ([`Event::CoreState`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoreRun {
    /// Started by a window, it ends after the last one has gone.
    #[default]
    Window,
    /// It goes on running without a window (started by hand, or kept running).
    Background,
    /// As a service of the system or of the user.
    Service,
}

/// How other computers reach the core directly, not through a relay ([`Event::Clients`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    /// The address set for other computers (`general.listen` with its port, "0.0.0.0:7040");
    /// empty: this computer only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub listen: String,
    /// Listening there now.
    #[serde(default)]
    pub listening: bool,
    /// Why it does not (it tries again a while later).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
    /// The addresses of the core's computer at which others reach it ("192.168.0.34").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<String>,
    /// The port it listens on (0: none).
    #[serde(default)]
    pub port: u16,
    /// Given on the core's command line (`--listen`): the setting does not change it.
    #[serde(default)]
    pub fixed: bool,
}

/// A client with a key of its own ([`Event::Clients`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteClient {
    pub name: String,
    /// When its key was made (as the core wrote it down).
    pub created: String,
    /// When it last connected (RFC 3339, UTC); empty: never, or an older core.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last: String,
    /// Connected now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub connected: bool,
}

/// A file or folder on the core's computer ([`Event::Folder`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    pub name: String,
    /// A folder (else a file).
    #[serde(default)]
    pub folder: bool,
    #[serde(default)]
    pub size: u64,
    /// Last changed, `YYYY-MM-DD HH:MM` local time of the core (empty: not known).
    #[serde(default)]
    pub modified: String,
}

/// The folders on the core's computer that empty folders in its settings mean, as the core
/// works them out there (a client on another computer cannot).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefaultFolders {
    /// Received files.
    pub receive: String,
    /// The root of the remote file commands.
    pub remote: String,
}

/// The consoles a client wants the output of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subscription {
    /// None: all channels.
    pub channels: Option<Vec<ChannelNo>>,
    pub monitor: bool,
}

/// All channels, not the monitor: that only on request (plan §3).
impl Default for Subscription {
    fn default() -> Self {
        Subscription { channels: None, monitor: false }
    }
}

impl Subscription {
    /// Whether `e` goes out: console output only of the channels subscribed.
    pub fn wants(&self, e: &Event) -> bool {
        match e.console() {
            None => true,
            Some(Console::Monitor) => self.monitor,
            Some(Console::Channel(ch)) => self.channels.as_ref().is_none_or(|c| c.contains(&ch)),
        }
    }
}

impl Command {
    /// The id of a command that is answered: the answer ([`Event::request_mut`]) carries it.
    pub fn request_mut(&mut self) -> Option<&mut RequestId> {
        match self {
            Command::ListHardware { request }
            | Command::SerialPorts { request }
            | Command::Connect { request, .. }
            | Command::ChangeStation { request, .. }
            | Command::ListClients { request }
            | Command::AddClient { request, .. }
            | Command::RemoveClient { request, .. }
            | Command::LinkStats { request, .. }
            | Command::SignalStats { request, .. }
            | Command::RadioState { request, .. }
            | Command::Ping { request, .. }
            | Command::CheckPort { request, .. }
            | Command::ModemView { request, .. }
            | Command::Waterfall { request, .. }
            | Command::Heard { request, .. }
            | Command::Frames { request, .. }
            | Command::NodeState { request }
            | Command::ProgramServers { request }
            | Command::LentPorts { request }
            | Command::OtherPorts { request, .. }
            | Command::BorrowPort { request, .. }
            | Command::JournalPage { request, .. }
            | Command::CoreSettings { request }
            | Command::Upload { request, .. }
            | Command::ListFolder { request, .. }
            | Command::Download { request, .. }
            | Command::TextKeys { request, .. }
            | Command::Snapshot { request } => Some(request),
            _ => None,
        }
    }
}

impl Event {
    /// The id of the command this event answers; None: an event for every client.
    pub fn request_mut(&mut self) -> Option<&mut RequestId> {
        match self {
            Event::LinkStats { request, .. }
            | Event::SignalStats { request, .. }
            | Event::RadioState { request, .. }
            | Event::PingResult { request, .. }
            | Event::PortCheck { request, .. }
            | Event::ModemView { request, .. }
            | Event::Waterfall { request, .. }
            | Event::Heard { request, .. }
            | Event::Frames { request, .. }
            | Event::NodeState { request, .. }
            | Event::ProgramServers { request, .. }
            | Event::LentPorts { request, .. }
            | Event::OtherPorts { request, .. }
            | Event::PortBorrowed { request, .. }
            | Event::ConnectResult { request, .. }
            | Event::StationRefused { request, .. }
            | Event::StationChanged { request }
            | Event::Clients { request, .. }
            | Event::Uploaded { request, .. }
            | Event::Folder { request, .. }
            | Event::Downloaded { request, .. }
            | Event::TextKeys { request, .. }
            | Event::Hardware { request, .. }
            | Event::SerialPorts { request, .. }
            | Event::JournalPage { request, .. }
            | Event::CoreSettings { request, .. }
            | Event::Snapshot { request, .. } => Some(request),
            _ => None,
        }
    }

    /// The console of console output ([`Command::Subscribe`]).
    pub fn console(&self) -> Option<Console> {
        match self {
            Event::Output { channel, .. }
            | Event::LineMark { channel, .. }
            | Event::BoxListLine { channel } => Some(*channel),
            _ => None,
        }
    }
}

/// Requests to the core. On the wire (CBOR) a map with the variant's name under `t`; a variant
/// the core does not know comes as [`Command::Unknown`] and is ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
// (AddPort of the node is the largest, and rare)
#[allow(clippy::large_enum_variant)]
pub enum Command {
    /// Asks which devices the computer of the core has: [`Event::Hardware`] answers. They are
    /// looked for beside the core thread.
    ListHardware {
        request: RequestId,
    },
    /// Asks for the serial ports of the core's computer only ([`Event::SerialPorts`]): quick
    /// enough to be asked again and again while a dialog lists them (USB adapters come and
    /// go), which looking for the sound cards is not.
    SerialPorts {
        request: RequestId,
    },
    /// Replaces the settings; a changed channel count works as [`Command::SetChannels`].
    Settings {
        settings: Settings,
    },
    /// Replaces the settings of the extensions.
    ExtensionSettings {
        settings: Box<ExtensionSettings>,
    },
    /// Adds a port with the device `device` describes and opens it; `saved`: links of this
    /// port kept at the last end of the program. The core's
    /// [`DeviceFactory`](crate::DeviceFactory) builds the
    /// device: a frame port (layer 2 in the core) or a link port (hostmode TNC, FlexNet: layer
    /// 2 runs in the device; its radio ports come as [`Event::RadioPorts`] once it has
    /// started). The port opens in the background ([`Event::PortStatus`] tells how it went);
    /// commands that need a frame port (a connect) wait until then, and the commands after
    /// them too.
    AddPort {
        port: PortId,
        device: DeviceKind,
        saved: Vec<SavedLink>,
    },
    /// Ends the links of the port and closes it. The port is gone at once; its device is
    /// closed in the background, before the next port is opened.
    RemovePort {
        port: PortId,
    },
    /// The links of the port use these parameters; those that are up take them over as well
    /// ([`ax25::Engine::set_params`]), in a core before 4.0.4074 only T2, T3 and the like.
    SetParams {
        port: PortId,
        params: Params,
    },
    /// Sets the number of connection channels; channels in use at the end stay.
    SetChannels {
        channels: usize,
    },
    /// Sets up a link from `my_call` to `path` ("CALL DIGI DIGI", "VIA" allowed). Without SSID
    /// in `my_call`, the first free SSID of the own call is used. `channel`: the channel to use
    /// if it is free, else the next free one. Answered with [`Event::ConnectResult`].
    /// On a link port the connect goes through the radio port `radio` ([`RadioPort::handle`]
    /// of [`Event::RadioPorts`]; none: the first one) and the answer comes once the device has
    /// answered. On a frame port `radio` is ignored.
    Connect {
        request: RequestId,
        channel: Option<ChannelNo>,
        port: PortId,
        radio: Option<RadioId>,
        my_call: String,
        path: String,
    },
    /// First call: disconnect after all data has gone; second: at once; third: without
    /// waiting for the other station.
    Disconnect {
        channel: ChannelNo,
    },
    /// Text typed into the channel: line ends become CR, code page as set for the channel,
    /// control characters ("^G"), wrapped at 78 columns for terminals and boxes, echoed.
    /// In the monitor: UI frames to the destination of the settings.
    SendText {
        channel: Console,
        text: String,
    },
    /// A text block (Ctrl+0..9) on the connection of the channel: as [`Command::SendText`].
    SendTextBlock {
        channel: ChannelNo,
        text: String,
    },
    /// A command line of the program (the box commands): line ends become
    /// CR, code page as set for the channel, echoed; no control characters, not wrapped.
    SendCommand {
        channel: ChannelNo,
        text: String,
    },
    /// Bytes as they are: no conversion, no echo.
    SendBytes {
        channel: ChannelNo,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    SetLocalEcho {
        channel: ChannelNo,
        on: bool,
    },
    /// The character set of the connection on `channel`.
    SetCharset {
        channel: ChannelNo,
        charset: Charset,
    },
    /// Asks for the figures of the link on `channel` ([`Event::LinkStats`]).
    LinkStats {
        request: RequestId,
        channel: ChannelNo,
    },
    /// Asks how the modem of `port` receives ([`Event::SignalStats`]).
    SignalStats {
        request: RequestId,
        port: PortId,
    },
    /// Sets `radio` on the transceiver of `port` ([`config::DeviceKind::radio`]) while the port
    /// goes on running; the core has the settings of the device written itself. With `disconnect`
    /// the links of the port end first, if the transceiver goes to another frequency or mode
    /// (from 4.0.4063, as the next one beyond protocol version 2).
    SetRadio {
        port: PortId,
        radio: RadioSetting,
        disconnect: bool,
    },
    /// Asks how the transceiver of `port` stands ([`Event::RadioState`]).
    RadioState {
        request: RequestId,
        port: PortId,
    },
    /// The channel access of the TNC of `port` from now on
    /// ([`config::DeviceKind::channel_access`]); the port goes on running and its links stay (from
    /// 4.0.4074, beyond protocol version 2).
    SetChannelAccess {
        port: PortId,
        access: ChannelAccess,
    },
    /// Sends one TEST frame from `my_call` to `path` ("CALL DIGI DIGI") on the frame port `port`,
    /// which the station sends back (from 4.0.4065, beyond protocol version 2); on that of an
    /// extension its ping. Answered with [`Event::PingResult`].
    Ping {
        request: RequestId,
        port: PortId,
        my_call: String,
        path: String,
    },
    /// Asks what can be told of `port` without sending: whether its device works, what it hears
    /// and whether its settings fit together ([`Event::PortCheck`]; from 4.0.4066, beyond
    /// protocol version 2).
    CheckPort {
        request: RequestId,
        port: PortId,
    },
    /// Asks how the modem of `port` stands (an extension), for a window that shows it
    /// ([`Event::ModemView`]; from 4.0.4066, beyond protocol version 2).
    ModemView {
        request: RequestId,
        port: PortId,
    },
    /// Asks for the spectrum of what the soundmodem of `port` records, line by line, for a
    /// window that shows it ([`Event::Waterfall`]): the lines from number `from` on (0: all
    /// that the core keeps, those of the last half minute; from 4.0.4070, beyond protocol
    /// version 2).
    Waterfall {
        request: RequestId,
        port: PortId,
        from: u64,
    },
    /// Asks for the stations heard ([`Event::Heard`]); `revision`: that of the list the client
    /// has, 0 without one.
    Heard {
        request: RequestId,
        revision: u32,
    },
    /// Asks for the frames of all radio channels, received and sent, for a recording or to
    /// read along a connection ([`Event::Frames`]): those after number `after`; None: none yet,
    /// only the number of the last one. The core keeps the last 2000.
    Frames {
        request: RequestId,
        after: Option<u32>,
    },
    /// For clients that know only one beacon, the one of [`Event::Beacon`]: sends a beacon once,
    /// or again and again in place of that one. None: that one is switched off. Its text has no
    /// variables (from 4.0.4049, beyond protocol version 2).
    Beacon {
        beacon: Option<Beacon>,
    },
    /// Changes the beacon with this [`BeaconInfo::id`], or adds one (0). The core keeps them in
    /// its settings and tells all with [`Event::Beacons`]. One that is switched on goes out at
    /// once (as the two that follow beyond protocol version 2).
    PutBeacon {
        id: u32,
        beacon: config::BeaconSettings,
    },
    /// Sends a beacon once, now.
    SendBeacon {
        beacon: config::BeaconSettings,
    },
    DeleteBeacon {
        id: u32,
    },
    /// Asks how the servers for other programs stand ([`Event::ProgramServers`]; from 4.0.4057,
    /// beyond protocol version 2).
    ProgramServers {
        request: RequestId,
    },
    /// Asks what the node (PaxNet) knows and who uses it ([`Event::NodeState`]; from 4.0.4049,
    /// as the two that follow beyond protocol version 2).
    NodeState {
        request: RequestId,
    },
    /// Ends a connect to the node or through it ([`NodeVisitor::link`]).
    NodeDisconnect {
        link: u64,
    },
    /// Sets the link of the node to a neighbour up anew ([`NodeNeighbour::port`],
    /// [`NodeNeighbour::call`]).
    NodeReconnect {
        port: u32,
        call: String,
    },
    /// The ports of the devices in the order of the device list (None: a device without a
    /// port): the monitor shows a port by its place there (renumbered when devices
    /// are added, removed or moved); a port not listed by its own number.
    DeviceNumbers {
        numbers: Vec<Option<PortId>>,
    },
    /// Keeps a channel for a connect being entered in the connect dialog: incoming
    /// connects and connects without a channel take another one; `Connect` to it still works.
    Reserve {
        channel: ChannelNo,
        reserved: bool,
    },
    /// Puts a file into the send queue of the connection: the core has the protocols made
    /// that send it ([`Extensions::send_file`](crate::Extensions::send_file); one per part of
    /// a split file), each gets the data stream once those before it have ended. A file that
    /// cannot be sent is told with [`Event::Message`].
    SendFile {
        channel: ChannelNo,
        file: SendFile,
    },
    /// Puts a station into the station database, in place of the one with its callsign
    /// ([`Event::Station`] follows if it has changed).
    PutStation {
        station: Station,
    },
    /// Puts `station` in place of the station `call` (None: deletes it) if that is still as
    /// the window had it: at the revision `base` ([`Station::revision_of`], 0: none); then
    /// [`Event::StationChanged`] answers (and [`Event::Station`] goes to all). Else nothing
    /// changes and [`Event::StationRefused`] answers.
    ChangeStation {
        request: RequestId,
        call: String,
        station: Option<Station>,
        base: u64,
    },
    /// Deletes a station of the station database ([`Event::Station`] follows).
    DeleteStation {
        call: String,
    },
    /// The user stops a transfer.
    CancelTransfer {
        channel: ChannelNo,
    },
    /// The user removes the files waiting in the send queue; the one being sent stays.
    RemoveWaitingFiles {
        channel: ChannelNo,
    },
    /// New init commands for the TNC of a link port, sent at once (hostmode).
    SetInitCommands {
        port: PortId,
        lines: Vec<String>,
    },
    /// New deinit commands for the TNC of a link port, sent when it ends (hostmode).
    SetDeinitCommands {
        port: PortId,
        lines: Vec<String>,
    },
    /// A new keepalive time in s (0: none) for the running transport of a frame port (AXUDP,
    /// AXIP).
    SetKeepalive {
        port: PortId,
        seconds: u32,
    },
    /// Calibrates the TNC of a frame port for `minutes` (6PACK); 0 starts no more
    /// calibrations.
    Calibrate {
        port: PortId,
        minutes: u32,
    },
    /// The soundmodem of the port sends a test signal for `seconds`, 60 at most; 0 ends it.
    TestSignal {
        port: PortId,
        signal: TestSignal,
        seconds: u32,
    },
    /// Pactor: break in ("%I") on the link of the channel (PTC on a hostmode port).
    PactorBreakIn {
        channel: ChannelNo,
    },
    /// Pactor: change over ("%O") on the link of the channel.
    PactorChangeOver {
        channel: ChannelNo,
    },
    /// Ends the core. With `keep_links` the links in information transfer stay up and come
    /// back as [`Event::LinksSaved`]; the others are disconnected. A link device is closed
    /// with `keep_links` ([`LinkDevice::close`]): all its links stay in the TNC or kernel,
    /// those not saved come back as incoming links at the next start.
    Shutdown {
        keep_links: bool,
    },
    /// The last `count` lines of the journal of a channel's console before line `before`
    /// (None: the newest), answered by [`Event::JournalPage`].
    JournalPage {
        request: RequestId,
        channel: Console,
        before: Option<u64>,
        count: usize,
    },
    /// Empties the journal of a channel's console (Edit › Clear).
    ClearJournal {
        channel: Console,
    },
    /// The state of the core, answered by [`Event::Snapshot`].
    Snapshot {
        request: RequestId,
    },
    /// Which consoles the client wants the output of ([`Event::Output`], [`Event::LineMark`],
    /// [`Event::BoxListLine`]): the channels `channels` (None: all) and, with `monitor`, the
    /// monitor. Until then: all of them.
    Subscribe {
        channels: Option<Vec<ChannelNo>>,
        monitor: bool,
    },
    /// Asks for the settings of a core in a process of its own (the text of its settings file,
    /// without the window's part: `config::Config::settings_toml`): [`Event::CoreSettings`]
    /// answers. A core in the window's process ignores it.
    CoreSettings {
        request: RequestId,
    },
    /// The clients with a key of their own ([`Event::Clients`] answers).
    ListClients {
        request: RequestId,
    },
    /// A new client `name` with a new key: [`Event::Clients`] answers with the key, shown
    /// once to be given to the other computer.
    AddClient {
        request: RequestId,
        name: String,
    },
    /// Takes the key of the client `name` back: it cannot connect any more (a lost laptop).
    /// [`Event::Clients`] answers.
    RemoveClient {
        request: RequestId,
        name: String,
    },
    /// After a connection that broke: the events since `after` (the `seq` of the last event
    /// had) of the core's run `run` ([`Event::Session`]), as far as the core still has them
    /// ([`Event::Resumed`] follows them). Comes after the [`Command::Subscribe`] of the new
    /// connection.
    Resume {
        run: u64,
        after: u64,
    },
    /// The core's settings as a window has changed them (a text as [`Event::CoreSettings`]
    /// has it): a core in a process of its own writes them to its settings file. They take
    /// effect through the commands that go with the change ([`Command::Settings`], the ports).
    /// `base`: the revision of the settings the change was made from (`config::revision`);
    /// if the core's have changed since, the change is refused
    /// ([`Event::CoreSettingsRefused`]). None: written without that check.
    PutCoreSettings {
        settings: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<u64>,
    },
    /// A piece of a file the client puts on the core's computer (to send it from there,
    /// [`SendSource::File`]): `data` at `offset` of the file `name` of the upload `upload`
    /// (a number of the client's, new for every file); `last`, the file is complete.
    /// [`Event::Uploaded`] answers every piece (the client sends the next then).
    Upload {
        request: RequestId,
        upload: u64,
        name: String,
        offset: u64,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
        last: bool,
    },
    /// The files and folders in `path` on the core's computer; empty: the places to start
    /// from (the folder of received files, the home folder, the drives). [`Event::Folder`]
    /// answers.
    ListFolder {
        request: RequestId,
        path: String,
    },
    /// A piece of the file `path` on the core's computer from `offset`
    /// ([`Event::Downloaded`]).
    Download {
        request: RequestId,
        path: String,
        offset: u64,
    },
    /// A core that ends without clients goes on running once the last client is gone this
    /// time (the user chose it when closing a window with connections up); the next client
    /// that comes and goes ends it again. A core that keeps running anyway is not changed.
    KeepRunning {},
    /// The text block of `key` (1 to 9, 0) on the connection of the channel, made by the
    /// core as the window makes it for Ctrl+1..9: the text of the other station from the
    /// station database, else the general one, with its variables; nothing for an empty text
    /// or without a connection (from 4.0.4041, beyond protocol version 2).
    SendTextKey {
        channel: ChannelNo,
        key: u8,
    },
    /// Which text keys give a text for the connection of the channel now ([`Event::TextKeys`];
    /// from 4.0.4041, beyond protocol version 2).
    TextKeys {
        request: RequestId,
        channel: ChannelNo,
    },
    /// Which notifications the core sends this client while it is not connected, through its
    /// relay and the push service of the phone; None: none (any more). Kept for the client's
    /// key until told otherwise, so the app tells it at each connection (from 4.0.4048,
    /// beyond protocol version 2).
    SetPush {
        push: Option<PushTarget>,
    },
    /// Asks for the ports lent to other Paxons ([`Event::LentPorts`]; from 4.0.4060, as those
    /// that follow beyond protocol version 2).
    LentPorts {
        request: RequestId,
    },
    /// Asks the core for the ports that the Paxon of the access line `access`
    /// (`paxon://connect?...`) lends ([`Event::OtherPorts`]).
    OtherPorts {
        request: RequestId,
        access: String,
    },
    /// Borrows the lent port `port` ([`LentPort::id`]): this client alone uses it until it goes
    /// ([`Event::PortBorrowed`]). `by`: the name of its key, which the core fills in.
    BorrowPort {
        request: RequestId,
        port: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        by: String,
    },
    /// For the borrowed port `loan` ([`Event::PortBorrowed`]).
    Loan {
        loan: u32,
        what: LoanCommand,
    },
    /// Gives the port `port` ([`LentPort::id`]) back: it is no longer lent, and its owner uses it
    /// again.
    ReturnPort {
        port: String,
    },
    /// A command of a newer client that this core does not know; ignored.
    #[serde(other)]
    Unknown,
}

/// State of a connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnStatus {
    #[default]
    Disconnected,
    Disconnecting,
    Connecting,
    Connected,
}

/// Why a connection ended (the reasons the devices report; the AX.25 engine's are mapped onto
/// them).
pub use devices::link::Reason as DisconnectReason;

/// Why a connect was not started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectError {
    /// Invalid call or path.
    Unknown,
    /// No such port.
    NoDevice,
    ChannelAlreadyConnected,
    /// Links exist with every SSID of the own call.
    NoSsid,
    /// The port is not open.
    DeviceError,
    NoFreeChannel,
    /// The device did not answer in time (link ports).
    DeviceTimeout,
    /// Pactor and packet are not possible at once (PTC).
    NotSimultaneous,
}

/// For logs; the program words the error in its language.
impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConnectError::DeviceTimeout => "the device did not answer in time",
            ConnectError::NotSimultaneous => "Pactor and packet are not possible at once",
            ConnectError::Unknown => "invalid call or path",
            ConnectError::NoDevice => "no such port",
            ConnectError::ChannelAlreadyConnected => "the channel is connected already",
            ConnectError::NoSsid => "links exist with every SSID of the own call",
            ConnectError::DeviceError => "the port is not open",
            ConnectError::NoFreeChannel => "no free channel",
        })
    }
}

impl std::error::Error for ConnectError {}

/// Kind of console output; decides the colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputKind {
    /// Text of the other station.
    Received,
    /// Echo of sent text.
    Sent,
    /// Connected, disconnected.
    Status,
    /// Messages of the program (prompts, transfers).
    Info,
    /// Monitor header of a received frame.
    MonitorRx,
    /// Monitor header of a sent frame.
    MonitorTx,
    /// Monitor: the content of a frame.
    MonitorText,
    /// Monitor: local events of a TNC (init answers, Pactor commands).
    MonitorLocal,
}

/// A line of the journal of a console: the text between two line breaks, as the core wrote it
/// ([`Event::Output`], [`Event::LineMark`], [`Event::BoxListLine`]). The console wraps it to
/// its width.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    /// The number of the line, counting all lines of the channel's journal.
    pub no: u64,
    /// The text, in the pieces it was written in.
    pub runs: Vec<JournalRun>,
    /// When the line was ended (seconds since 1970, UTC); None: the last line, open, the
    /// cursor on it.
    pub end: Option<i64>,
    /// The line starts a status line of this kind.
    pub mark: Option<LineMark>,
    /// The line is a line of a mailbox's message list.
    pub list: bool,
}

/// Text of one kind written in one second, part of a [`JournalLine`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalRun {
    pub kind: OutputKind,
    /// Seconds since 1970, UTC.
    pub time: i64,
    pub text: String,
}

/// What a status line on a console reports ([`Event::LineMark`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineMark {
    Connected,
    Disconnected,
}

/// What a channel shows about its connection (button caption and hint, status bar).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub channel: ChannelNo,
    pub status: ConnStatus,
    pub port: PortId,
    pub my_call: String,
    /// The other station (changes with connects through digipeaters).
    pub call: String,
    pub digis: String,
    pub station_type: StationType,
    pub outgoing: bool,
    /// Own text is shown in the console.
    pub local_echo: bool,
    /// The link runs on the Pactor port of a PTC.
    pub pactor: bool,
    /// The other station's protocol for files: set by `//binmode`, or DIDADIT when its SID
    /// offers it; the send dialog starts with it. None: not known yet.
    pub bin_mode: Option<BinaryProtocol>,
    pub charset: Charset,
}

/// What a link is busy with besides sending and receiving, for the status bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkPhase {
    #[default]
    Normal,
    /// A frame reject is pending.
    FrameReject,
    /// A REJ has been sent.
    Reject,
    /// Waiting for an acknowledgement (polling).
    Polling,
}

/// The state of a link as the status bar shows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkFlags {
    pub phase: LinkPhase,
    /// The own side is busy.
    pub busy: bool,
    /// The other station is busy.
    pub remote_busy: bool,
}

impl LinkFlags {
    /// The state value the devices report (TheFirmware's status bar value, FlexNet's kernel
    /// state): bits 0..2 3 = frame reject, 6 = REJ sent, 7 = polling; 0x08 own side busy,
    /// 0x10 other side busy.
    pub(crate) fn from_bits(b: u8) -> LinkFlags {
        LinkFlags {
            phase: match b & 0x07 {
                3 => LinkPhase::FrameReject,
                6 => LinkPhase::Reject,
                7 => LinkPhase::Polling,
                _ => LinkPhase::Normal,
            },
            busy: b & 0x08 != 0,
            remote_busy: b & 0x10 != 0,
        }
    }
}

/// Layer 2 state of a connection for the status bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkStatus {
    pub flags: LinkFlags,
    /// Frames not yet acknowledged or waiting.
    pub unack: usize,
    pub tries: u32,
    /// T1 in seconds; 0 stands for DAMA (the link sends only when the master polls).
    pub frack: Option<u32>,
    pub max_frame: Option<u32>,
}

impl LinkStatus {
    /// "reject busy", "polling rbusy" ...
    pub fn state_text(&self) -> String {
        let mut v = Vec::new();
        match self.flags.phase {
            LinkPhase::FrameReject => v.push("frmr"),
            LinkPhase::Reject => v.push("reject"),
            LinkPhase::Polling => v.push("polling"),
            LinkPhase::Normal => {}
        }
        if self.flags.busy {
            v.push("busy");
        }
        if self.flags.remote_busy {
            v.push("rbusy");
        }
        v.join(" ")
    }
}

/// A station heard on a radio channel ([`Event::Heard`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeardStation {
    pub call: String,
    pub port: PortId,
    /// The radio port of a device with several, as its monitor numbers them; else 0.
    pub radio: u8,
    /// The seconds since it was heard last.
    pub ago: u32,
    /// The digipeaters it came through, in their order; empty: heard directly.
    pub via: Vec<String>,
    /// Frames heard of it, the repeated ones too.
    pub frames: u32,
    /// How its last frame came in, where the modem tells (the soundmodem, a receiver on AXUDP).
    pub signal: Option<HeardSignal>,
}

/// A port of this core that is lent ([`Event::LentPorts`]): another Paxon can use it as a device
/// of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LentPort {
    /// Its name in settings ([`crate::PortInfo::node_id`]), by which it is borrowed.
    pub id: String,
    /// As the lists show it.
    pub name: String,
    /// Who uses it now: the name of the key; empty: nobody.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// Why a port cannot be borrowed ([`Event::PortBorrowed`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanRefusal {
    /// There is no such port.
    UnknownPort,
    /// It is not lent (any more).
    NotLent,
    /// Another Paxon uses it, with the key `by`.
    InUse { by: String },
}

/// A point of the check of a port ([`Event::PortCheck`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortPoint {
    pub verdict: Verdict,
    pub finding: PortFinding,
}

/// What a point of a check means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Good,
    Bad,
    /// It cannot be told (yet).
    Unknown,
}

/// What the check of a port has found. First comes the device: [`Self::Off`] to
/// [`Self::Works`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortFinding {
    /// The core has no such port: its device is switched off.
    Off,
    /// The device is still being opened.
    Opening,
    /// It does not work, with what it says.
    Failed {
        text: String,
    },
    /// The interface or sound card is open.
    Works,
    TncAnswers,
    TncSilent,
    /// A TNC that never says whether it is there (KISS), and nothing has been heard yet.
    TncUnknown,
    /// The sound card hands over nothing.
    NoSound,
    /// It hands over nothing but silence.
    Silence,
    /// The recording is too strong for the sound card.
    Overdriven,
    /// The level of the last frame in dB, as [`SignalStats::level`].
    LevelGood {
        level: i8,
    },
    LevelLow {
        level: i8,
    },
    /// No frame yet to judge the level by; the peak of the last minute.
    LevelUnknown {
        level: i8,
    },
    /// The channel gets free.
    ChannelGood,
    /// It has been busy for so long without a break.
    ChannelBusy {
        minutes: u32,
    },
    /// So many stations were heard in the last `minutes` (60, less after the start).
    Heard {
        stations: u32,
        minutes: u32,
    },
    HeardNothing {
        minutes: u32,
    },
    /// So many percent of the `frames` that came were damaged.
    Damaged {
        percent: u8,
        frames: u32,
    },
    /// Too few frames to say how many are damaged.
    DamagedUnknown {
        frames: u32,
    },
    /// The longest transmission of a connection: `frames` full frames take `ms` at `rate`
    /// bit/s, and `tx_delay` ms come before them if these settings set it.
    AirTimeGood {
        rate: u32,
        frames: u32,
        ms: u32,
        tx_delay: Option<u32>,
    },
    /// It takes too long.
    AirTimeLong {
        rate: u32,
        frames: u32,
        ms: u32,
    },
    /// Keying the transmitter takes longer than the frames.
    TxDelayLong {
        rate: u32,
        frames: u32,
        ms: u32,
        tx_delay: u32,
    },
    /// The speed on the air is not known yet.
    AirTimeUnknown,
}

/// An AX.25 frame without flags and checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawFrame {
    #[serde(with = "serde_bytes")]
    pub data: Vec<u8>,
}

/// What the borrower wants of a port ([`Command::Loan`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanCommand {
    /// Sends the frames, all together.
    Frames { frames: Vec<RawFrame> },
    /// A DAMA master controls the channel ([`crate::Port::set_dama`]).
    Dama { on: bool },
    /// As [`Command::Calibrate`].
    Calibrate { minutes: u32 },
    /// As [`Command::TestSignal`].
    TestSignal { signal: TestSignal, seconds: u32 },
    /// The borrower goes; the port stays lent.
    End,
}

/// What comes from a borrowed port ([`Event::Loan`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanEvent {
    /// A received frame.
    Frame { frame: RawFrame },
    /// As [`crate::PortSink::waiting`].
    Waiting { on: bool },
    /// As [`crate::PortSink::signal`].
    Signal { stats: SignalStats },
    /// As [`crate::PortSink::heard`].
    Heard { frame: HeardFrame },
    /// The device there does not work, with what it says; it may come back.
    Lost { text: String },
    /// It works (again).
    Ready,
    /// The loan has ended.
    Ended { why: LoanEnd },
}

/// Why a loan has ended ([`LoanEvent::Ended`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanEnd {
    /// The owner has taken the port back.
    Returned,
    /// The device has gone there (removed, or started anew with other settings).
    Gone,
    /// The same key has borrowed it again.
    Replaced,
}

/// A frame of a radio channel for a recording ([`Event::Frames`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedFrame {
    pub port: PortId,
    /// The radio port of a device with several, as its monitor numbers them; else 0.
    pub radio: u8,
    /// Sent by this station, as far as the device tells.
    pub sent: bool,
    /// When, in milliseconds since 1970 (UTC).
    pub at: i64,
    /// The AX.25 frame without flags and checksum; of a device with a layer 2 of its own put
    /// together from what its monitor reports.
    #[serde(with = "serde_bytes")]
    pub data: Vec<u8>,
}

/// As [`HeardFrame`] tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeardSignal {
    /// In dB below the end of the sound card's range; of other receivers their field strength.
    pub level: i8,
    /// In percent; 0: not told.
    pub quality: u8,
}

/// How a server for other programs stands ([`Event::ProgramServers`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramServerState {
    /// Where it is to listen ("127.0.0.1:8001"); empty: it is off.
    pub listen: String,
    pub listening: bool,
    /// Why it does not, as the system says; it tries again.
    pub error: String,
    /// It does not, since a device of the core connects to this port (Direwolf, AGWPE).
    pub device_port: bool,
    pub programs: Vec<ConnectedProgram>,
    /// The names of its radio channels in the order of their numbers, the first one 0.
    pub radios: Vec<String>,
}

/// A program connected to a server ([`ProgramServerState`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectedProgram {
    /// "127.0.0.1:50123"
    pub address: String,
    /// Its connections with stations, who has called first: "DL1ABC-7 > DB0ABC".
    pub links: Vec<String>,
}

/// What the node (PaxNet) knows and who uses it ([`Event::NodeState`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeState {
    /// The call it names itself with; empty: it does not run.
    pub call: String,
    /// Seconds since it was started.
    pub uptime: u64,
    pub neighbours: Vec<NodeNeighbour>,
    pub destinations: Vec<NodeDestination>,
    pub visitors: Vec<NodeVisitor>,
    /// None: it has no mailbox, or one whose messages cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mailbox: Option<NodeMailbox>,
}

/// What the mailbox of the node has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeMailbox {
    pub messages: u32,
    /// Those to a callsign that have not been read.
    pub unread: u32,
    /// Bytes of all messages.
    pub bytes: u64,
}

/// A protocol between nodes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeNet {
    #[default]
    FlexNet,
    NetRom,
    /// NET/ROM with times measured in place of qualities.
    Inp3,
    /// None: a station the operator has entered.
    Local,
}

/// The transceiver of a port ([`Event::RadioState`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortRadio {
    /// What its settings set on it.
    pub setting: RadioSetting,
    /// How it stands; None: its port does not run, or it has not told yet.
    pub state: Option<RadioState>,
    /// The other stations of the links on the port, those of the node and of other programs
    /// among them.
    pub links: Vec<String>,
    /// The links end, then the transceiver is set ([`Command::SetRadio`]).
    pub ending: bool,
}

/// The link of the node to a neighbour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NodeLinkState {
    #[default]
    Down,
    Connecting,
    /// Set up, but the neighbour has not answered as a node yet.
    Waiting,
    Up,
}

/// A node or station next to the node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeNeighbour {
    /// The port ([`PortId`]) its link is on.
    pub port: u32,
    /// The radio port of a device with layer 2 of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<RadioId>,
    pub call: String,
    pub net: NodeNet,
    pub state: NodeLinkState,
    /// The time of the link as the node measures it and as the neighbour does, in 100 ms.
    pub own: Option<u32>,
    pub other: Option<u32>,
    /// What the link costs, as [`NodeDestination::cost`].
    pub cost: Option<u32>,
    /// Destinations it has told of.
    pub destinations: u32,
}

/// A destination the node knows a way to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDestination {
    /// With its lowest SSID.
    pub call: String,
    /// Its highest SSID.
    pub high: u8,
    /// Its name in NET/ROM; empty: none.
    pub alias: String,
    pub net: NodeNet,
    /// In 100 ms; with [`NodeNet::NetRom`] the quality, 255 the best.
    pub cost: u32,
    /// The neighbour the way goes through.
    pub via: String,
}

/// A station connected to the node or through it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeVisitor {
    /// A number of the core's for [`Command::NodeDisconnect`], below 2^53 (JavaScript).
    pub link: u64,
    /// The port ([`PortId`]) it comes in on; None: NET/ROM, or the operator of the program.
    pub port: Option<u32>,
    /// The radio port of a device with layer 2 of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<RadioId>,
    pub call: String,
    /// Seconds since its connect.
    pub since: u64,
    /// The station it is connected to; empty: at the prompt.
    pub to: String,
    /// The link to that station is up; at the prompt always.
    pub up: bool,
}

/// The figures of the link of a connection for the link inspector ([`Command::LinkStats`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkStats {
    /// The layer 2 state as the status bar shows it; None before the link reports one.
    pub status: Option<LinkStatus>,
    /// Bytes of data received from the link and handed to it since the connect.
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    /// What Paxon's own AX.25 layer knows of the link (frame ports); None on a link port,
    /// whose layer 2 is in the device.
    pub l2: Option<L2Stats>,
}

/// The figures of Paxon's own AX.25 layer for a link (see [`ax25::LinkInfo`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct L2Stats {
    /// Smoothed round trip time and T1, in ms.
    pub srtt: u32,
    pub t1: u32,
    /// I frames sent (the repeated ones included), sent again, received in sequence.
    pub i_sent: u32,
    pub i_resent: u32,
    pub i_received: u32,
    /// REJ and SREJ frames received.
    pub rejects: u32,
    /// The other station is a DAMA master.
    pub dama: bool,
}

/// Progress of a transfer (set by a [`Protocol`](crate::Protocol)).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TransferProgress {
    pub file_name: String,
    pub percent: f32,
    pub bytes: u64,
    /// Size of the file; 0 while not known.
    pub total: u64,
    /// Effective baud rate in bit/s; 0 while not known.
    pub baud: u32,
    /// The file is being prepared (its checksum computed) and nothing has gone out yet.
    pub preparing: bool,
}

/// What the core reports. On the wire (CBOR) a map with the variant's name under `t`; a
/// variant the client does not know comes as [`Event::Unknown`] and is ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum Event {
    /// The status of a port. The client words the status in its own language; `detail` is what
    /// the device says beyond it ("host:10093", an error), in the core's, empty when nothing.
    PortStatus {
        port: PortId,
        status: DeviceStatus,
        detail: String,
        info: Option<PortInfo>,
    },
    /// The radio ports of a link port, for the connect dialog (replacing earlier ones); sent
    /// when the device has started.
    RadioPorts {
        port: PortId,
        /// "TNC2", "TNC3", "PTC-II", "Hostmode", "PC/FlexNet"
        device_name: String,
        /// What the TNC or kernel says about itself.
        version: String,
        ports: Vec<RadioPort>,
        /// The device asks stations whether they hear this one ([`Command::Ping`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pings: bool,
        /// It tells how its modem stands ([`Command::ModemView`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        views: bool,
    },
    /// Text for a console. Lines end in "\n".
    Output {
        channel: Console,
        kind: OutputKind,
        text: String,
    },
    /// The line a mailbox just sent (the one above the console's cursor line, after its
    /// `Output`) is a line of a message list.
    BoxListLine {
        channel: Console,
    },
    /// A digipeater connected on to another station ("*** connected to") or back to one on
    /// the way ("*** reconnected to"); the `Channel` with the new call came before.
    PathChanged {
        channel: ChannelNo,
        reconnect: bool,
    },
    /// The console's cursor line (after the `Output` so far) starts a status line of this kind
    /// (the console marks it in its gutter).
    LineMark {
        channel: Console,
        mark: LineMark,
    },
    /// The connection of a channel changed (status, call, station type).
    Channel {
        info: ChannelInfo,
    },
    /// Layer 2 state of the connection of a channel changed.
    LinkStatus {
        channel: ChannelNo,
        status: LinkStatus,
    },
    /// Answer to [`Command::LinkStats`]; None: no connection on the channel.
    LinkStats {
        request: RequestId,
        channel: ChannelNo,
        stats: Option<LinkStats>,
    },
    /// Answer to [`Command::SignalStats`]; None: the device does not run, or is no modem that
    /// tells (only the soundmodem does).
    SignalStats {
        request: RequestId,
        port: PortId,
        stats: Option<SignalStats>,
    },
    /// Answer to [`Command::RadioState`]; None: there is no transceiver that the settings tune
    /// (from 4.0.4063, beyond protocol version 2).
    RadioState {
        request: RequestId,
        port: PortId,
        radio: Option<PortRadio>,
    },
    /// Answer to [`Command::Ping`]: the ms from the frame to its answer, with the wait for the
    /// channel; None: no answer has come, or the frame could not be sent (`error`; from
    /// 4.0.4065, beyond protocol version 2).
    PingResult {
        request: RequestId,
        ms: Option<u32>,
        error: Option<ConnectError>,
    },
    /// Answer to [`Command::CheckPort`]: what has been found, in the order to look at it. A port
    /// that does not work has only the points that say why (from 4.0.4066, beyond protocol
    /// version 2).
    PortCheck {
        request: RequestId,
        port: PortId,
        points: Vec<PortPoint>,
    },
    /// Answer to [`Command::ModemView`]; None: the device does not run, or is no such modem
    /// (from 4.0.4066, beyond protocol version 2).
    ModemView {
        request: RequestId,
        port: PortId,
        view: Option<Box<ModemView>>,
    },
    /// Answer to [`Command::Waterfall`]; None: the device does not run, or is no soundmodem
    /// (from 4.0.4070, beyond protocol version 2).
    Waterfall {
        request: RequestId,
        port: PortId,
        lines: Option<Waterfall>,
    },
    /// Answer to [`Command::Heard`]: the stations heard, the last one first; None: nothing has
    /// changed since `revision`.
    Heard {
        request: RequestId,
        revision: u32,
        stations: Option<Vec<HeardStation>>,
    },
    /// Answer to [`Command::Frames`]: the frames up to number `last`, which count up one by
    /// one; the core keeps the last 2000.
    Frames {
        request: RequestId,
        last: u32,
        frames: Vec<RecordedFrame>,
    },
    /// For clients that know only one beacon: the first one of the program that repeats has been
    /// started or has gone out, or waits for its radio channel; None: it has been ended (from
    /// 4.0.4049, beyond protocol version 2).
    Beacon {
        state: Option<BeaconState>,
    },
    /// The beacons, in the order of the list: one has changed, has gone out or waits (beyond
    /// protocol version 2).
    Beacons {
        beacons: Vec<BeaconInfo>,
    },
    /// Answer to [`Command::ProgramServers`] (from 4.0.4057, beyond protocol version 2).
    ProgramServers {
        request: RequestId,
        kiss: ProgramServerState,
        agwpe: ProgramServerState,
    },
    /// Answer to [`Command::NodeState`]; without a node one without a call (from 4.0.4049,
    /// beyond protocol version 2).
    NodeState {
        request: RequestId,
        state: Box<NodeState>,
    },
    /// Answer to [`Command::Connect`]; `channel` is the one used (None, 0 on the wire: none).
    ConnectResult {
        request: RequestId,
        #[serde(with = "crate::ids::channel_or_zero")]
        channel: Option<ChannelNo>,
        #[serde(with = "error_or_ok")]
        result: Result<(), ConnectError>,
    },
    Connected {
        channel: ChannelNo,
        outgoing: bool,
    },
    Disconnected {
        channel: ChannelNo,
        reason: DisconnectReason,
    },
    /// Transfer progress; None when the transfer has ended.
    Transfer {
        channel: ChannelNo,
        progress: Option<TransferProgress>,
    },
    /// Whether a transfer can be cancelled now.
    CanCancel {
        channel: ChannelNo,
        can: bool,
    },
    /// The send queue of the connection of a channel changed (SendFileQueue): the names of
    /// the files, the one being sent first until it is done. `waiting` of them are not being
    /// sent yet (WaitingCount).
    SendQueue {
        channel: ChannelNo,
        files: Vec<String>,
        waiting: usize,
    },
    /// A disconnect asked for again (the second level): the sound of
    /// the disconnect once more; the first level shows as `ConnStatus::Disconnecting`.
    DisconnectAgain {
        channel: ChannelNo,
    },
    /// The number of connection channels changed.
    Channels {
        count: usize,
    },
    /// A message for the user in a message box, e.g. why a UI frame was not sent.
    Message {
        text: String,
    },
    /// All stations of the station database: the first state of the program's copy, sent
    /// when the core starts (if there are any).
    Stations {
        stations: Vec<Station>,
    },
    /// The answer to [`Command::ListHardware`].
    Hardware {
        request: RequestId,
        hardware: Hardware,
    },
    /// The answer to [`Command::SerialPorts`]: as [`Hardware::serial_ports`].
    SerialPorts {
        request: RequestId,
        ports: Vec<String>,
    },
    /// The station database could not be written to its file: why. Tried again with the
    /// next change.
    StationsNotSaved {
        error: String,
    },
    /// A station of the station database has changed (by the core, or by
    /// [`Command::PutStation`]/[`Command::DeleteStation`]): as it is now, None: deleted.
    Station {
        call: String,
        station: Option<Station>,
    },
    /// The answer to [`Command::ListClients`], [`Command::AddClient`] and
    /// [`Command::RemoveClient`]: the clients now; `key`, the text of the key of a client just
    /// added; `error`, why the command could not be done (empty: done).
    Clients {
        request: RequestId,
        clients: Vec<RemoteClient>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        error: String,
        /// The core's link to a relay (None: a core without one).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        relay: Option<RelayInfo>,
        /// How other computers reach the core directly (None: an older core, whose address
        /// changes from its next start).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reach: Option<Reach>,
    },
    /// The answer to a piece of [`Command::Upload`]: `path`, where the file is on the core's
    /// computer once the last piece is written; `error`, why it was not (the upload ends).
    Uploaded {
        request: RequestId,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        path: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        error: String,
    },
    /// The answer to [`Command::ListFolder`]: the folder as the core names it (its full path,
    /// empty for the places) and what is in it, folders first.
    Folder {
        request: RequestId,
        path: String,
        entries: Vec<FolderEntry>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        error: String,
    },
    /// The answer to [`Command::Download`]: `data` from `offset` of the file `path` of `size`
    /// bytes (empty at its end).
    Downloaded {
        request: RequestId,
        path: String,
        offset: u64,
        size: u64,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        error: String,
    },
    /// The first event of a connection: the run of the core (a number new at each start of
    /// the core) that [`Command::Resume`] names.
    Session {
        run: u64,
    },
    /// The answer to [`Command::Resume`]: `complete`, every event since was told again;
    /// else some were not kept and the client asks for the state anew.
    Resumed {
        complete: bool,
    },
    /// The answer to a [`Command::ChangeStation`] that came too late: the station had been
    /// changed since; as it is now (None: deleted).
    StationRefused {
        request: RequestId,
        call: String,
        station: Option<Station>,
    },
    /// The answer to a [`Command::ChangeStation`] that was taken (from 4.0.4036; an older core
    /// answers only a refusal).
    StationChanged {
        request: RequestId,
    },
    /// A hook asks for the sound of `event` with the station `call` (a transfer, `//ring`, a
    /// PGP check); the program plays it by its own sound settings. The sounds that go with
    /// the other events (connects, received text) are the program's business.
    Sound {
        event: SoundEvent,
        call: Option<String>,
    },
    /// Answer to [`Command::JournalPage`]: lines of the journal, oldest first.
    JournalPage {
        request: RequestId,
        channel: Console,
        lines: Vec<JournalLine>,
    },
    /// Answer to [`Command::Snapshot`].
    Snapshot {
        request: RequestId,
        snapshot: Box<Snapshot>,
    },
    /// An error the program logs and does not show (a journal file that could not be made).
    LogError {
        text: String,
    },
    /// The links kept by [`Command::Shutdown`].
    LinksSaved {
        links: Vec<SavedLink>,
    },
    /// The core has ended; no more events follow. `restart`: it comes back (updated, or
    /// stopped by its service manager or a signal): its windows connect again instead of
    /// closing. Not sent when false (a core of before reads the same bytes).
    Stopped {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        restart: bool,
    },
    /// A message of a core in a process of its own for the user (its station database could
    /// not be checked at its start): the window shows it.
    Report {
        text: String,
    },
    /// Answer to [`Command::CoreSettings`]: the text of the core's settings file; empty if it
    /// could not be read. `device_numbers`: the port of each device of the settings as a
    /// window last told them ([`Command::DeviceNumbers`]); None: numbered by their place.
    /// `folders`: what empty folders in them mean (None: a core before 4.0.4044).
    CoreSettings {
        request: RequestId,
        settings: String,
        #[serde(default)]
        device_numbers: Option<Vec<Option<PortId>>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        folders: Option<DefaultFolders>,
    },
    /// A change of the core's settings ([`Command::PutCoreSettings`]) made from settings that
    /// `by` (a client, or the settings file) has changed since: not written. The settings
    /// now, the ports of the devices as with [`Event::CoreSettings`]; only to the window that
    /// made the change.
    CoreSettingsRefused {
        by: String,
        settings: String,
        device_numbers: Option<Vec<Option<PortId>>>,
    },
    /// Another window has changed the core's settings ([`Command::PutCoreSettings`]): the
    /// settings now, the ports of the devices as with [`Event::CoreSettings`].
    CoreSettingsChanged {
        settings: String,
        device_numbers: Option<Vec<Option<PortId>>>,
    },
    /// Another window (on the computer `by`, as its Hello names it) sent text in channel
    /// `channel`: told to the other windows before the echo, which they show (K-14).
    SentBy {
        channel: Console,
        by: String,
    },
    /// A client on another computer (`by`, its key name and address) asked the core, which
    /// runs without a service to start it again, to update to `version`: the window on the
    /// core's computer updates the program as Help › Check for Updates does, after a notice,
    /// and starts again with the new core (from 4.0.4040, beyond protocol version 2).
    UpdateProgram {
        version: String,
        by: String,
    },
    /// How the core runs: told to each client when it connects and whenever it changes (from
    /// 4.0.4040, beyond protocol version 2).
    CoreState {
        run: CoreRun,
        /// How long the core has been running, in seconds, when this was told.
        up: u64,
        /// The clients connected now (windows, apps), the one told included.
        clients: u32,
        /// How other computers reach it directly.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reach: Option<Reach>,
        /// Its link to a relay (None: none set).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        relay: Option<RelayInfo>,
    },
    /// The answer to [`Command::TextKeys`]: the keys (1 to 9, 0, in that order) whose text
    /// block is not empty for the connection of the channel; none without a connection (from
    /// 4.0.4041, beyond protocol version 2).
    TextKeys {
        request: RequestId,
        channel: ChannelNo,
        keys: Vec<u8>,
    },
    /// The station of channel `channel` sent an error report on the file `name`, sent to it
    /// with 7Plus: the core has written the correction file `file` (a path on its computer) with
    /// the `lines` it asks for. The window asks whether to send it, as text
    /// ([`Command::SendFile`]) (from 4.0.4049, beyond protocol version 2).
    CorrectionFile {
        channel: ChannelNo,
        name: String,
        lines: u32,
        file: String,
    },
    /// Answer to [`Command::LentPorts`] (from 4.0.4060, as those that follow beyond protocol
    /// version 2).
    LentPorts {
        request: RequestId,
        ports: Vec<LentPort>,
    },
    /// Answer to [`Command::OtherPorts`]; `error`: why the other Paxon does not tell (empty: it
    /// has).
    OtherPorts {
        request: RequestId,
        ports: Vec<LentPort>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        error: String,
    },
    /// Answer to [`Command::BorrowPort`]: the number of the loan, or why there is none.
    /// [`LoanEvent::Ready`] or [`LoanEvent::Lost`] follows a loan at once. `calibration`: how the
    /// device is calibrated ([`LoanCommand::Calibrate`], [`LoanCommand::TestSignal`]).
    PortBorrowed {
        request: RequestId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        loan: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refused: Option<LoanRefusal>,
        #[serde(default, skip_serializing_if = "Calibration::is_none")]
        calibration: Calibration,
    },
    /// From the borrowed port `loan`, for its borrower alone.
    Loan {
        loan: u32,
        what: LoanEvent,
    },
    /// An event of a newer core that this client does not know; ignored.
    #[serde(other)]
    Unknown,
}
