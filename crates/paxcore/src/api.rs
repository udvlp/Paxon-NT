//! Commands to the core and events from it, and the values they carry.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use ax25::Params;
use serde::{Deserialize, Serialize};

use devices::hostmode::{LinkDevice, LinkSink, RadioPort, Startup};

use crate::device::DeviceKind;

use crate::port::{DeviceStatus, PortInfo};
use crate::state::Snapshot;
/// The events a sound can go with ([`Event::Sound`]).
pub use services::sounds::SoundEvent;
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

/// What happens to an incoming connect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncomingConnect {
    /// On the next free channel; without one the other station gets a message and is
    /// disconnected.
    #[default]
    Accept,
    /// No answer at all.
    Ignore,
    /// Answered with DM (busy).
    Busy,
}

/// Kind of the other station.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StationType {
    #[default]
    Unknown,
    Digi,
    Box,
    Convers,
    Terminal,
    Cluster,
}

impl StationType {
    /// The number it is stored as.
    pub fn code(self) -> u8 {
        match self {
            StationType::Unknown => 1,
            StationType::Digi => 2,
            StationType::Box => 3,
            StationType::Convers => 4,
            StationType::Terminal => 5,
            StationType::Cluster => 6,
        }
    }

    pub fn from_code(c: u8) -> Option<StationType> {
        Some(match c {
            1 => StationType::Unknown,
            2 => StationType::Digi,
            3 => StationType::Box,
            4 => StationType::Convers,
            5 => StationType::Terminal,
            6 => StationType::Cluster,
            _ => return None,
        })
    }
}

/// The same six kinds under the names of the settings, the station database and the core.
macro_rules! station_type_from {
    ($from:ty => $to:ty) => {
        impl From<$from> for $to {
            fn from(t: $from) -> $to {
                type F = $from;
                type T = $to;
                match t {
                    F::Unknown => T::Unknown,
                    F::Digi => T::Digi,
                    F::Box => T::Box,
                    F::Convers => T::Convers,
                    F::Terminal => T::Terminal,
                    F::Cluster => T::Cluster,
                }
            }
        }
    };
}

station_type_from!(stationdb::StationType => StationType);
station_type_from!(StationType => stationdb::StationType);
station_type_from!(config::StationType => StationType);
station_type_from!(StationType => config::StationType);

impl From<config::IncomingConnect> for IncomingConnect {
    fn from(c: config::IncomingConnect) -> IncomingConnect {
        match c {
            config::IncomingConnect::Accept => IncomingConnect::Accept,
            config::IncomingConnect::Ignore => IncomingConnect::Ignore,
            config::IncomingConnect::Busy => IncomingConnect::Busy,
        }
    }
}

/// Settings of the core.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Connection channels (1..=40); channel 0 is the monitor.
    pub channels: usize,
    pub my_calls: Vec<MyCall>,
    /// [`monitor`] flags.
    pub monitor: u32,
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
    pub ui_port: Option<u32>,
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

/// Least and most connection channels.
pub const MIN_CHANNELS: usize = 1;
pub const MAX_CHANNELS: usize = 40;

/// The binary protocol of the other station: set by
/// `//binmode`, or Didadit when its SID offers it; the send dialog starts with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinMode {
    #[default]
    Unknown,
    Text,
    AutoBin,
    Didadit,
}

impl BinMode {
    /// The number stored as BinMode of a saved connection.
    pub fn code(self) -> i32 {
        match self {
            BinMode::Unknown => 0,
            BinMode::Text => 1,
            BinMode::AutoBin => 2,
            BinMode::Didadit => 5,
        }
    }

    pub fn from_code(c: i32) -> BinMode {
        match c {
            1 => BinMode::Text,
            2 => BinMode::AutoBin,
            5 => BinMode::Didadit,
            _ => BinMode::Unknown,
        }
    }
}

/// The protocol a saved connection keeps; none for one not known.
impl From<Option<config::BinaryProtocol>> for BinMode {
    fn from(p: Option<config::BinaryProtocol>) -> BinMode {
        match p {
            None => BinMode::Unknown,
            Some(config::BinaryProtocol::Text) => BinMode::Text,
            Some(config::BinaryProtocol::AutoBin) => BinMode::AutoBin,
            Some(config::BinaryProtocol::Didadit) => BinMode::Didadit,
        }
    }
}

impl From<BinMode> for Option<config::BinaryProtocol> {
    fn from(m: BinMode) -> Option<config::BinaryProtocol> {
        match m {
            BinMode::Unknown => None,
            BinMode::Text => Some(config::BinaryProtocol::Text),
            BinMode::AutoBin => Some(config::BinaryProtocol::AutoBin),
            BinMode::Didadit => Some(config::BinaryProtocol::Didadit),
        }
    }
}

/// A link kept across an end of the program: the layer 2 state from
/// [`ax25::Engine::link_snapshot`] and the connection.
/// Storing it is the caller's business; it comes back with [`Command::AddPort`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLink {
    pub port: u32,
    /// Frame port: the handle of the engine; link port: the handle of the device (TNC
    /// channel, FlexNet QSO).
    pub handle: u32,
    /// Frame port: the layer 2 state; link port: none (the TNC or kernel keeps it).
    pub l2: Option<ax25::LinkSnapshot>,
    pub my_call: String,
    /// Current path (after connects through digipeaters).
    pub path: String,
    /// The path the link was set up with.
    pub real_path: String,
    pub outgoing: bool,
    pub history: Vec<String>,
    pub channel: usize,
    pub station_type: StationType,
    pub local_echo: bool,
    pub bin_mode: BinMode,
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
    pub sounds: BTreeMap<String, config::Sound>,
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
    /// AX.25 interfaces of the Linux kernel.
    pub interfaces: Vec<devices::kernel::Interface>,
    /// The operating system of the core's computer as Rust names it
    /// (`std::env::consts::OS`: "windows", "linux", "macos"): which kinds of device it can
    /// run and how it names serial ports. Empty: a core of before that did not tell it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub system: String,
}

/// Names a command the asker waits for an answer to ([`Command::Connect`],
/// [`Command::LinkStats`], [`Command::ListHardware`]); the answer carries it, so that the asker
/// knows its own answer. The asker chooses it; the core only hands it back.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct RequestId(pub u32);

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
}

/// A client with a key of its own ([`Event::Clients`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteClient {
    pub name: String,
    /// When its key was made (as the core wrote it down).
    pub created: String,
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

/// The consoles a client wants the output of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subscription {
    /// None: all channels.
    pub channels: Option<Vec<usize>>,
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
        let Some(ch) = e.console() else {
            return true;
        };
        if ch == 0 { self.monitor } else { self.channels.as_ref().is_none_or(|c| c.contains(&ch)) }
    }
}

impl Command {
    /// The id of a command that is answered: the answer ([`Event::request_mut`]) carries it.
    pub fn request_mut(&mut self) -> Option<&mut RequestId> {
        match self {
            Command::ListHardware { request }
            | Command::Connect { request, .. }
            | Command::ChangeStation { request, .. }
            | Command::ListClients { request }
            | Command::AddClient { request, .. }
            | Command::RemoveClient { request, .. }
            | Command::LinkStats { request, .. }
            | Command::JournalPage { request, .. }
            | Command::CoreSettings { request }
            | Command::Upload { request, .. }
            | Command::ListFolder { request, .. }
            | Command::Download { request, .. }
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
            | Event::ConnectResult { request, .. }
            | Event::StationRefused { request, .. }
            | Event::StationChanged { request }
            | Event::Clients { request, .. }
            | Event::Uploaded { request, .. }
            | Event::Folder { request, .. }
            | Event::Downloaded { request, .. }
            | Event::Hardware { request, .. }
            | Event::JournalPage { request, .. }
            | Event::CoreSettings { request, .. }
            | Event::Snapshot { request, .. } => Some(request),
            _ => None,
        }
    }

    /// The console of console output ([`Command::Subscribe`]).
    pub fn console(&self) -> Option<usize> {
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
pub enum Command {
    /// Asks which devices the computer of the core has: [`Event::Hardware`] answers. They are
    /// looked for beside the core thread.
    ListHardware {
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
        port: u32,
        device: DeviceKind,
        saved: Vec<SavedLink>,
    },
    /// Ends the links of the port and closes it. The port is gone at once; its device is
    /// closed in the background, before the next port is opened.
    RemovePort {
        port: u32,
    },
    /// New links of the port use these parameters; existing ones keep theirs.
    SetParams {
        port: u32,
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
        channel: Option<usize>,
        port: u32,
        radio: Option<i32>,
        my_call: String,
        path: String,
    },
    /// First call: disconnect after all data has gone; second: at once; third: without
    /// waiting for the other station.
    Disconnect {
        channel: usize,
    },
    /// Text typed into the channel: line ends become CR, code page as set for the channel,
    /// control characters ("^G"), wrapped at 78 columns for terminals and boxes, echoed.
    /// In channel 0: UI frames to the destination of the settings.
    SendText {
        channel: usize,
        text: String,
    },
    /// A text block (Ctrl+0..9) on the connection of the channel: as [`Command::SendText`].
    /// Nothing in channel 0.
    SendTextBlock {
        channel: usize,
        text: String,
    },
    /// A command line of the program (the box commands): line ends become
    /// CR, code page as set for the channel, echoed; no control characters, not wrapped.
    SendCommand {
        channel: usize,
        text: String,
    },
    /// Bytes as they are: no conversion, no echo.
    SendBytes {
        channel: usize,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    SetLocalEcho {
        channel: usize,
        on: bool,
    },
    /// The character set of the connection on `channel`.
    SetCharset {
        channel: usize,
        charset: Charset,
    },
    /// Asks for the figures of the link on `channel` ([`Event::LinkStats`]).
    LinkStats {
        request: RequestId,
        channel: usize,
    },
    /// The ports of the devices in the order of the device list (None: a device without a
    /// port): the monitor shows a port by its place there (renumbered when devices
    /// are added, removed or moved); a port not listed by its own number.
    DeviceNumbers {
        numbers: Vec<Option<u32>>,
    },
    /// Keeps a channel for a connect being entered in the connect dialog: incoming
    /// connects and connects without a channel take another one; `Connect` to it still works.
    Reserve {
        channel: usize,
        reserved: bool,
    },
    /// Puts a file into the send queue of the connection: the core has the protocols made
    /// that send it ([`Extensions::send_file`](crate::Extensions::send_file); one per part of
    /// a split file), each gets the data stream once those before it have ended. A file that
    /// cannot be sent is told with [`Event::Message`].
    SendFile {
        channel: usize,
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
        channel: usize,
    },
    /// The user removes the files waiting in the send queue; the one being sent stays.
    RemoveWaitingFiles {
        channel: usize,
    },
    /// New init commands for the TNC of a link port, sent at once (hostmode).
    SetInitCommands {
        port: u32,
        lines: Vec<String>,
    },
    /// New deinit commands for the TNC of a link port, sent when it ends (hostmode).
    SetDeinitCommands {
        port: u32,
        lines: Vec<String>,
    },
    /// A new keepalive time in s (0: none) for the running transport of a frame port (AXUDP).
    SetKeepalive {
        port: u32,
        seconds: u32,
    },
    /// Calibrates the TNC of a frame port for `minutes` (6PACK); 0 starts no more
    /// calibrations.
    Calibrate {
        port: u32,
        minutes: u32,
    },
    /// Pactor: break in ("%I") on the link of the channel (PTC on a hostmode port).
    PactorBreakIn {
        channel: usize,
    },
    /// Pactor: change over ("%O") on the link of the channel.
    PactorChangeOver {
        channel: usize,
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
        channel: usize,
        before: Option<u64>,
        count: usize,
    },
    /// Empties the journal of a channel's console (Edit › Clear).
    ClearJournal {
        channel: usize,
    },
    /// The state of the core, answered by [`Event::Snapshot`].
    Snapshot {
        request: RequestId,
    },
    /// Which consoles the client wants the output of ([`Event::Output`], [`Event::LineMark`],
    /// [`Event::BoxListLine`]): the channels `channels` (None: all) and, with `monitor`, the
    /// monitor. Until then: all of them.
    Subscribe {
        channels: Option<Vec<usize>>,
        monitor: bool,
    },
    /// Asks for the settings of a core in a process of its own (the text of its settings file,
    /// without the window's part: `config::Config::settings_toml`): [`Event::CoreSettings`]
    /// answers. A core in the window's process ignores it.
    CoreSettings {
        request: RequestId,
    },
    /// The core's settings as a window has changed them (a text as [`Event::CoreSettings`]
    /// has it): a core in a process of its own writes them to its settings file. They take
    /// effect through the commands that go with the change ([`Command::Settings`], the ports).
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

impl ConnStatus {
    /// Text of the status line.
    pub fn text(self) -> &'static str {
        i18n::tr!(match self {
            ConnStatus::Disconnected => i18n::channel::STATE_DISCONNECTED,
            ConnStatus::Disconnecting => i18n::channel::STATE_DISCONNECT,
            ConnStatus::Connecting => i18n::channel::STATE_CONNECT,
            ConnStatus::Connected => i18n::channel::STATE_CONNECTED,
        })
    }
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

impl ConnectError {
    /// The message of the connect dialog.
    pub fn text(self) -> &'static str {
        use i18n::connect as C;
        i18n::tr!(match self {
            ConnectError::DeviceTimeout => C::DEVICE_TIMEOUT,
            ConnectError::NotSimultaneous => C::NOT_SIMULTANEOUS,
            ConnectError::Unknown => C::UNKNOWN_ERROR,
            ConnectError::NoDevice => C::NO_DEVICE,
            ConnectError::ChannelAlreadyConnected => C::CHANNEL_ALREADY_CONNECTED,
            ConnectError::NoSsid => C::NO_SSID,
            ConnectError::DeviceError => C::DEVICE_ERROR,
            ConnectError::NoFreeChannel => C::NO_FREE_CHANNEL,
        })
    }
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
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

/// The character set a connection sends text in (menu Connection › Character set). Received
/// text is always read character by character, as UTF-8 where the bytes form a UTF-8
/// character, else as code page 1252.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Charset {
    /// UTF-8 once the other station has written UTF-8, else code page 1252.
    Auto,
    /// Code page 1252 (the Latin-1 of Windows); the default.
    #[default]
    Latin1,
    /// UTF-8.
    Utf8,
}

/// What a channel shows about its connection (button caption and hint, status bar).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub channel: usize,
    pub status: ConnStatus,
    pub port: u32,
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
    pub bin_mode: BinMode,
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
    PortStatus {
        port: u32,
        status: DeviceStatus,
        text: String,
        info: Option<PortInfo>,
    },
    /// The radio ports of a link port, for the connect dialog (replacing earlier ones); sent
    /// when the device has started.
    RadioPorts {
        port: u32,
        /// "TNC2", "TNC3", "PTC-II", "Hostmode", "PC/FlexNet"
        device_name: String,
        /// What the TNC or kernel says about itself.
        version: String,
        ports: Vec<RadioPort>,
    },
    /// Text for the console of a channel (0: monitor). Lines end in "\n".
    Output {
        channel: usize,
        kind: OutputKind,
        text: String,
    },
    /// The line a mailbox just sent (the one above the console's cursor line, after its
    /// `Output`) is a line of a message list.
    BoxListLine {
        channel: usize,
    },
    /// A digipeater connected on to another station ("*** connected to") or back to one on
    /// the way ("*** reconnected to"); the `Channel` with the new call came before.
    PathChanged {
        channel: usize,
        reconnect: bool,
    },
    /// The console's cursor line (after the `Output` so far) starts a status line of this kind
    /// (the console marks it in its gutter).
    LineMark {
        channel: usize,
        mark: LineMark,
    },
    /// The connection of a channel changed (status, call, station type).
    Channel {
        info: ChannelInfo,
    },
    /// Layer 2 state of the connection of a channel changed.
    LinkStatus {
        channel: usize,
        status: LinkStatus,
    },
    /// Answer to [`Command::LinkStats`]; None: no connection on the channel.
    LinkStats {
        request: RequestId,
        channel: usize,
        stats: Option<LinkStats>,
    },
    /// Answer to [`Command::Connect`]; `channel` is the one used (0 if none).
    ConnectResult {
        request: RequestId,
        channel: usize,
        #[serde(with = "error_or_ok")]
        result: Result<(), ConnectError>,
    },
    Connected {
        channel: usize,
        outgoing: bool,
    },
    Disconnected {
        channel: usize,
        reason: DisconnectReason,
    },
    /// Transfer progress; None when the transfer has ended.
    Transfer {
        channel: usize,
        progress: Option<TransferProgress>,
    },
    /// Whether a transfer can be cancelled now.
    CanCancel {
        channel: usize,
        can: bool,
    },
    /// The send queue of the connection of a channel changed (SendFileQueue): the names of
    /// the files, the one being sent first until it is done. `waiting` of them are not being
    /// sent yet (WaitingCount).
    SendQueue {
        channel: usize,
        files: Vec<String>,
        waiting: usize,
    },
    /// A disconnect asked for again (the second level): the sound of
    /// the disconnect once more; the first level shows as `ConnStatus::Disconnecting`.
    DisconnectAgain {
        channel: usize,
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
        channel: usize,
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
    CoreSettings {
        request: RequestId,
        settings: String,
        #[serde(default)]
        device_numbers: Option<Vec<Option<u32>>>,
    },
    /// A change of the core's settings ([`Command::PutCoreSettings`]) made from settings that
    /// `by` (a client, or the settings file) has changed since: not written. The settings
    /// now, the ports of the devices as with [`Event::CoreSettings`]; only to the window that
    /// made the change.
    CoreSettingsRefused {
        by: String,
        settings: String,
        device_numbers: Option<Vec<Option<u32>>>,
    },
    /// Another window has changed the core's settings ([`Command::PutCoreSettings`]): the
    /// settings now, the ports of the devices as with [`Event::CoreSettings`].
    CoreSettingsChanged {
        settings: String,
        device_numbers: Option<Vec<Option<u32>>>,
    },
    /// Another window (on the computer `by`, as its Hello names it) sent text in channel
    /// `channel`: told to the other windows before the echo, which they show (K-14).
    SentBy {
        channel: usize,
        by: String,
    },
    /// An event of a newer core that this client does not know; ignored.
    #[serde(other)]
    Unknown,
}
