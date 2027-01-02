//! The settings, grouped as in Paxon's settings dialog. Each field notes its meaning, unit,
//! range and default.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};

pub use paxtypes::{
    Announcement, BinaryProtocol, ChannelAccess, Charset, DEFAULT_SOUNDS, IncomingConnect,
    KissChecksum, RadioSetting, Signal, SoundEvent, StationType, TextKind,
};

use crate::color::Color;
use crate::migrate::CURRENT_VERSION;

/// All settings of Paxon.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The format of the settings file: [`CURRENT_VERSION`] once read and when written. A
    /// file without it has the format 0 (see [`crate::migrate`]).
    pub version: u32,
    pub general: General,
    /// The servers for other programs
    pub programs: Programs,
    pub display: Display,
    pub monitor: Monitor,
    pub files: Files,
    pub extended: Extended,
    /// The own callsigns
    pub my_calls: Vec<MyCall>,
    pub texts: Texts,
    /// Remote command name (lower case) -> allowed
    pub remote_commands: BTreeMap<String, bool>,
    /// The beacons, those of PaxNet among them. The core changes them
    /// (`paxcore::Command::PutBeacon`), no window writes them with the other settings
    pub beacons: Vec<BeaconSettings>,
    /// What transceivers are tuned to at a click, for all that the settings tune
    /// ([`DeviceKind::radio`])
    pub radio_memories: Vec<RadioMemory>,
    /// The sounds of the events (in the file by [`SoundEvent::name`])
    pub sounds: BTreeMap<SoundEvent, Sound>,
    /// The events the system shows a notification of while the program is not in front
    /// ([`Config::notifies`])
    pub notifications: BTreeMap<SoundEvent, bool>,
    /// The experiments switched on, by [`Experiment::name`] ([`Config::experiment`]); those of a
    /// newer program stay
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub experiments: BTreeMap<String, bool>,
    /// The devices, in the order of their port numbers
    pub devices: Vec<Device>,
    pub templates: Templates,
    /// What the program keeps for itself while it runs (the file `state.toml`), besides the
    /// saved connections of the devices, which go with their device.
    #[serde(flatten)]
    pub run: RunState,
}

/// A feature still on trial, which a core has only when it is switched on in its settings
/// (Settings › Advanced › Experiments): for all its windows, and for one without a window. What
/// was set up with it goes when it is switched off ([`Config::drop_experiments`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Experiment {
    /// Lending a device and the port of another Paxon ([`Device::lent`], [`DeviceKind::Paxon`]).
    LendPorts,
}

impl Experiment {
    /// All, in the order the dialog lists them.
    pub const ALL: [Experiment; 1] = [Experiment::LendPorts];

    /// Its name in the settings file.
    pub fn name(self) -> &'static str {
        match self {
            Experiment::LendPorts => "lend_ports",
        }
    }
}

/// The run state: what the program keeps for itself, not the user's settings. It is written
/// to the state file ([`crate::store`]), often (every window move, every entry of a list).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunState {
    pub windows: Windows,
    pub history: History,
    pub state: State,
}

// ------------------------------------------------------------------------------------------------
// General

pub const MIN_CHANNELS: u32 = 1;
pub const MAX_CHANNELS: u32 = 40;
pub const MIN_CONSOLE_ROWS: u32 = 500;
pub const MAX_CONSOLE_ROWS: u32 = 30000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// Language of the program: "DE" or the suffix of a language file; "" until chosen
    pub language: String,
    /// What happens with incoming connects, default accept
    pub incoming_connects: IncomingConnect,
    /// Show sent text in the console of the channel, default true
    pub local_echo: bool,
    /// Lines kept per channel, 500..30000, default 1250
    pub console_rows: u32,
    /// Connection channels, 1..40, default 8
    pub channels: u32,
    /// Time stamps in the consoles, default false
    pub timestamp: bool,
    /// Splash screen at start, default true
    pub splash_screen: bool,
    /// Look for a new version on GitHub at the start and every hour: None until the user
    /// has answered (a band in the main window asks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_check: Option<bool>,
    /// The core started by the window goes on running when the last window has closed (its
    /// connections stay), default false: it ends with the last window
    pub core_keep_running: bool,
    /// Where the core listens for clients on other computers ("0.0.0.0:9453": on every
    /// network of the computer; without a port 7040, `proto::DEFAULT_PORT`); empty: only on
    /// this computer. Followed while the core runs; a core started with `--listen` takes that
    /// address instead.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub listen: String,
    /// The relay the core is reached through from outside ("wss://relay.example.org"); empty:
    /// none. The user's consent: off until set. Followed while the core runs.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    /// A start with the same settings while a window runs opens another window on the same
    /// core (only with a core in a process of its own), default false: it brings the running
    /// window to the front
    pub more_windows: bool,
    /// Closing the window with connections up asks whether the core is to go on running in
    /// the background (when it would end with the window), default true; "do not ask again"
    /// turns it off
    pub ask_at_exit: bool,
}

impl Default for General {
    fn default() -> Self {
        General {
            language: String::new(),
            incoming_connects: IncomingConnect::Accept,
            local_echo: true,
            console_rows: 1250,
            channels: 8,
            timestamp: false,
            splash_screen: true,
            update_check: None,
            core_keep_running: false,
            listen: String::new(),
            relay: String::new(),
            more_windows: false,
            ask_at_exit: true,
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Other programs

/// The usual TCP port of a KISS server (that of Direwolf).
pub const KISS_SERVER_PORT: u32 = 8001;
/// The usual TCP port of an AGWPE server.
pub const AGWPE_SERVER_PORT: u32 = 8000;

/// The servers of the core over which other programs (APRS) use its radio channels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Programs {
    /// KISS over TCP: the raw AX.25 frames
    pub kiss: ProgramServer,
    /// The TCP interface of the AGW Packet Engine
    pub agwpe: ProgramServer,
}

impl Default for Programs {
    fn default() -> Self {
        Programs {
            kiss: ProgramServer::at(KISS_SERVER_PORT),
            agwpe: ProgramServer::at(AGWPE_SERVER_PORT),
        }
    }
}

impl Programs {
    /// Nothing set: left out of the settings file.
    pub fn is_default(&self) -> bool {
        *self == Programs::default()
    }
}

/// One of the servers of [`Programs`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgramServer {
    /// It runs, default false
    pub on: bool,
    /// TCP port, 1..65535, default 8001 (KISS) and 8000 (AGWPE); 0: the default
    pub port: u32,
    /// Programs on other computers reach it as well, default false: only those of the core's
    /// computer. Neither protocol has a password worth the name: whoever reaches the port sends
    pub network: bool,
    /// With `network` only from these addresses, "192.168.1.20" or "192.168.1.0/24"; empty: all.
    /// The core's computer always reaches it
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<String>,
    /// The radio channel, as the settings of PaxNet name it (`PortInfo::node_id`), or the radio
    /// port of a hostmode TNC or FlexNet by its ID ("HM31"); empty: all, numbered in the order
    /// of the devices, first those of PaxNet
    #[serde(skip_serializing_if = "String::is_empty")]
    pub radio: String,
    /// The programs also get the frames that Paxon and the other programs send, default false
    pub sent: bool,
}

impl ProgramServer {
    fn at(port: u32) -> ProgramServer {
        ProgramServer { port, ..ProgramServer::default() }
    }

    fn normalize(&mut self, port: u32) {
        if !(1..=65535).contains(&self.port) {
            self.port = port;
        }
        self.allowed.retain(|a| !a.trim().is_empty());
    }

    /// Whether a program at `address` may use the server. An entry of [`Self::allowed`] nobody
    /// can read lets nobody in.
    pub fn allows(&self, address: IpAddr) -> bool {
        address.is_loopback()
            || self.network
                && (self.allowed.is_empty()
                    || self.allowed.iter().filter_map(|a| network_of(a)).any(|n| n.has(address)))
    }

    /// The first entry of [`Self::allowed`] that is neither an address nor a network.
    pub fn bad_address(&self) -> Option<&str> {
        self.allowed.iter().find(|a| network_of(a).is_none()).map(String::as_str)
    }
}

/// An IPv4 network; a single address has 32 bits.
struct Network {
    address: u32,
    bits: u32,
}

impl Network {
    fn has(&self, address: IpAddr) -> bool {
        let IpAddr::V4(a) = address.to_canonical() else { return false };
        // (with 0 bits nothing is left to compare)
        let differs = (a.to_bits() ^ self.address).checked_shr(32 - self.bits).unwrap_or(0);
        differs == 0
    }
}

/// "192.168.1.20" or "192.168.1.0/24"
fn network_of(text: &str) -> Option<Network> {
    let (address, bits) = match text.trim().split_once('/') {
        Some((a, bits)) => (a, bits.trim().parse().ok().filter(|b| *b <= 32)?),
        None => (text.trim(), 32),
    };
    let address: Ipv4Addr = address.trim().parse().ok()?;
    Some(Network { address: address.to_bits(), bits })
}

// ------------------------------------------------------------------------------------------------
// Display

/// Console font sizes in percent of 12 pixels.
pub const CONSOLE_FONT_PERCENTS: [u32; 7] = [75, 100, 125, 150, 200, 250, 300];

/// The colours of output, input and monitor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub output_background: Color,
    /// Connect and disconnect messages
    pub output_status: Color,
    pub output_received: Color,
    pub output_sent: Color,
    pub output_local: Color,
    pub input_background: Color,
    pub input_new: Color,
    pub input_sent: Color,
    pub monitor_background: Color,
    pub monitor_header_received: Color,
    pub monitor_header_sent: Color,
    pub monitor_data: Color,
    pub monitor_local: Color,
}

/// The default colours, in the order of [`Colors::as_array`]; also the custom colours of the
/// colour dialog until some are chosen.
pub const DEFAULT_COLORS: [Color; 13] = [
    Color::WHITE,
    Color::BLACK,
    Color::Rgb(0x00, 0x00, 0x7F),
    Color::Rgb(0x9F, 0x00, 0x00),
    Color::Rgb(0x00, 0x6C, 0x7F),
    Color::WHITE,
    Color::BLACK,
    Color::Rgb(0xC0, 0x00, 0x00),
    Color::WHITE,
    Color::Rgb(0x00, 0x00, 0x7F),
    Color::Rgb(0x9F, 0x00, 0x00),
    Color::Rgb(0x00, 0x7F, 0x00),
    Color::Rgb(0x60, 0x60, 0x60),
];

impl Colors {
    /// The colours in a fixed order: output, input, monitor, each background first.
    pub fn as_array(&self) -> [Color; 13] {
        [
            self.output_background,
            self.output_status,
            self.output_received,
            self.output_sent,
            self.output_local,
            self.input_background,
            self.input_new,
            self.input_sent,
            self.monitor_background,
            self.monitor_header_received,
            self.monitor_header_sent,
            self.monitor_data,
            self.monitor_local,
        ]
    }

    pub fn from_array(c: [Color; 13]) -> Colors {
        Colors {
            output_background: c[0],
            output_status: c[1],
            output_received: c[2],
            output_sent: c[3],
            output_local: c[4],
            input_background: c[5],
            input_new: c[6],
            input_sent: c[7],
            monitor_background: c[8],
            monitor_header_received: c[9],
            monitor_header_sent: c[10],
            monitor_data: c[11],
            monitor_local: c[12],
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        Colors::from_array(DEFAULT_COLORS)
    }
}

/// Where the toolbar buttons show their captions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolbarText {
    None,
    #[default]
    Right,
    Bottom,
}

/// Whether the program is drawn light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    /// As the system is set
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    /// Light, dark or as the system is set (default)
    pub appearance: Appearance,
    /// Console font size in percent, one of [`CONSOLE_FONT_PERCENTS`], default 100
    pub font_percent: u32,
    /// The modern console font (Paxon Modern, from IBM Plex Mono) instead of Paxon's bitmap font; default on
    pub modern_font: bool,
    pub colors: Colors,
    /// The custom colours of the colour dialog; empty means the default colours
    pub custom_colors: Vec<Color>,
    /// Toolbar captions, default right of the icons
    pub toolbar_text: ToolbarText,
    /// The language of this window, if it has one of its own: else that of the core
    /// (`general.language`, also the language of the texts sent to stations without one of
    /// their own). Only settings of before or written by hand have it: Tools › Language sets
    /// that of the core
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            appearance: Appearance::System,
            font_percent: 100,
            modern_font: true,
            colors: Colors::default(),
            custom_colors: Vec::new(),
            toolbar_text: ToolbarText::Right,
            language: String::new(),
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Monitor

/// What the monitor shows, and where UI frames typed in the monitor go.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Monitor {
    /// Supervisory and unnumbered frames (connects, acknowledgements), default true
    pub status: bool,
    /// Information frames, default true
    pub information: bool,
    /// The data of information frames, default true
    pub information_content: bool,
    /// Binary data of information frames too, default false
    pub information_binary: bool,
    /// UI frames, default true
    pub unproto: bool,
    /// Frames of own connections, default true
    pub local: bool,
    /// The port number of each frame, default true
    pub port: bool,
    /// Only frames from, to or over these callsigns ("DB0ABC DG1FAZ-7 DB0*"; without an SSID:
    /// with any); "" all
    pub filter_calls: String,
    /// Only frames of the radio port with this ID ("AXUDP10093"); "" all
    pub filter_port: String,
    /// Destination of UI frames
    pub ui_destination: String,
    /// Radio port ID of UI frames ("AXUDP10093"); "" none
    pub ui_port: String,
    /// Source callsign of UI frames
    pub ui_my_call: String,
}

impl Default for Monitor {
    fn default() -> Self {
        Monitor {
            status: true,
            information: true,
            information_content: true,
            information_binary: false,
            unproto: true,
            local: true,
            port: true,
            filter_calls: String::new(),
            filter_port: String::new(),
            ui_destination: String::new(),
            ui_port: String::new(),
            ui_my_call: String::new(),
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Files

/// Folders; "" means the default: the user's downloads for received files, "Paxon" below the
/// user's documents for the remote commands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    /// Folder for received files
    pub receive: String,
    /// Root folder of the remote file commands
    pub remote: String,
    /// Which stations may start a file transfer to Paxon by sending its header line, default
    /// all (as Paxon did); written only when set otherwise
    #[serde(skip_serializing_if = "AutoReceive::is_always")]
    pub auto_receive: AutoReceive,
    /// Received 7Plus parts are decoded once all parts of the file are there; default on,
    /// written only when off
    #[serde(skip_serializing_if = "is_true")]
    pub decode_7plus: bool,
    /// The parts of a decoded 7Plus file are deleted; default on, written only when off
    #[serde(skip_serializing_if = "is_true")]
    pub delete_7plus_parts: bool,
}

impl Default for Files {
    fn default() -> Self {
        Files {
            receive: String::new(),
            remote: String::new(),
            auto_receive: AutoReceive::default(),
            decode_7plus: true,
            delete_7plus_parts: true,
        }
    }
}

fn is_true(b: &bool) -> bool {
    *b
}

/// Whether a header line (`#BIN#`, `#DIDADIT#`, ` go_7+.`, ` go_text.`) from the other
/// station starts a reception.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoReceive {
    #[default]
    Always,
    /// Not from a station the database calls a mailbox or a digipeater/node: a file
    /// header in a message or a node's text would take over the connection.
    NotBoxOrDigi,
    Never,
}

impl AutoReceive {
    fn is_always(&self) -> bool {
        *self == AutoReceive::Always
    }
}

// ------------------------------------------------------------------------------------------------
// Extended

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extended {
    pub pgp: Pgp,
    pub sid: Sid,
}

/// PGP signatures and keys.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pgp {
    /// Take public keys from received text into the key ring, default false
    pub collect_public_keys: bool,
    /// Show the full output of gpg, default false
    pub detailed_output: bool,
    /// Comment line of signed text
    pub comment: String,
    /// Fingerprint of the key last used for signing
    pub key: String,
}

/// The system identifier ([PAXON-3.7-…$]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sid {
    /// Send it after a connect, default true
    pub send: bool,
    /// Hide the sent one in the console, default true
    pub hide_sent: bool,
    /// Hide received ones in the console, default true
    pub hide_received: bool,
}

impl Default for Sid {
    fn default() -> Self {
        Sid { send: true, hide_sent: true, hide_received: true }
    }
}

// ------------------------------------------------------------------------------------------------
// Own callsigns

/// An own callsign with the SSIDs it is used with.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MyCall {
    pub call: String,
    /// 0..15, at least one (0 if none)
    pub ssids: Vec<u8>,
}

// ------------------------------------------------------------------------------------------------
// Texts

/// The global texts; lines end with LF (sent as CR).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texts {
    /// Sent on connect; none: the greeting of the program in its current language
    #[serde(skip_serializing_if = "Option::is_none")]
    pub greeting: Option<String>,
    /// Sent on connect instead of the greeting while no window is connected to the core; empty
    /// or blank: the greeting (from 4.0.4049)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub away_greeting: String,
    /// Sent on //quit; none: the text of the program in its current language
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    /// Answer to //info
    pub info: String,
    /// Answer to //news
    pub news: String,
    /// The text keys 1..9, 0
    pub text_1: String,
    pub text_2: String,
    pub text_3: String,
    pub text_4: String,
    pub text_5: String,
    pub text_6: String,
    pub text_7: String,
    pub text_8: String,
    pub text_9: String,
    pub text_0: String,
}

impl Texts {
    /// The text of a kind as it is set. None: a greeting or end that is not set, so that the
    /// program's text in its current language applies.
    pub fn get(&self, kind: TextKind) -> Option<&str> {
        match kind {
            TextKind::Greeting => self.greeting.as_deref(),
            TextKind::End => self.end.as_deref(),
            _ => self.plain(kind).map(|s| s.as_str()),
        }
    }

    /// Sets the text of a kind; None for greeting and end: the program's text again (the
    /// other kinds are empty then).
    pub fn set(&mut self, kind: TextKind, text: Option<String>) {
        match kind {
            TextKind::Greeting => self.greeting = text,
            TextKind::End => self.end = text,
            _ => {
                if let Some(slot) = self.plain_mut(kind) {
                    *slot = text.unwrap_or_default();
                }
            }
        }
    }

    /// The text of a kind that is always set (all but greeting and end).
    fn plain(&self, kind: TextKind) -> Option<&String> {
        Some(match kind {
            TextKind::Greeting | TextKind::End => return None,
            TextKind::AwayGreeting => &self.away_greeting,
            TextKind::Info => &self.info,
            TextKind::News => &self.news,
            TextKind::Key1 => &self.text_1,
            TextKind::Key2 => &self.text_2,
            TextKind::Key3 => &self.text_3,
            TextKind::Key4 => &self.text_4,
            TextKind::Key5 => &self.text_5,
            TextKind::Key6 => &self.text_6,
            TextKind::Key7 => &self.text_7,
            TextKind::Key8 => &self.text_8,
            TextKind::Key9 => &self.text_9,
            TextKind::Key0 => &self.text_0,
        })
    }

    fn plain_mut(&mut self, kind: TextKind) -> Option<&mut String> {
        Some(match kind {
            TextKind::Greeting | TextKind::End => return None,
            TextKind::AwayGreeting => &mut self.away_greeting,
            TextKind::Info => &mut self.info,
            TextKind::News => &mut self.news,
            TextKind::Key1 => &mut self.text_1,
            TextKind::Key2 => &mut self.text_2,
            TextKind::Key3 => &mut self.text_3,
            TextKind::Key4 => &mut self.text_4,
            TextKind::Key5 => &mut self.text_5,
            TextKind::Key6 => &mut self.text_6,
            TextKind::Key7 => &mut self.text_7,
            TextKind::Key8 => &mut self.text_8,
            TextKind::Key9 => &mut self.text_9,
            TextKind::Key0 => &mut self.text_0,
        })
    }
}

// ------------------------------------------------------------------------------------------------
// Remote commands

/// The built-in remote commands with their default state.
pub const REMOTE_COMMANDS: [(&str, bool); 23] = [
    ("activity", false),
    ("binmode", true),
    ("cd", false),
    ("comp", true),
    ("cstatus", false),
    ("delete", false),
    ("dir", false),
    ("disconnect", true),
    ("echo", true),
    ("help", true),
    ("info", true),
    ("mheard", true),
    ("name", true),
    ("news", true),
    ("quit", true),
    ("read", false),
    ("ring", true),
    ("rtt", true),
    ("sid", true),
    ("sys", true),
    ("time", true),
    ("uptime", true),
    ("version", true),
];

pub fn default_remote_commands() -> BTreeMap<String, bool> {
    REMOTE_COMMANDS.iter().map(|&(n, on)| (n.to_string(), on)).collect()
}

// ------------------------------------------------------------------------------------------------
// Sounds

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub signal: Signal,
    /// Wave file of the signal; a bare file name is in the program's Sound\Default folder
    pub wav_file: String,
    pub announcement: Announcement,
}

/// The notifications there are at first: a station calls (connects, `//RING`).
pub fn default_notifications() -> BTreeMap<SoundEvent, bool> {
    [(SoundEvent::ConnectedIn, true), (SoundEvent::Ring, true)].into()
}

/// The sounds Paxon sets up when there are none ([`DEFAULT_SOUNDS`]).
pub fn default_sounds() -> BTreeMap<SoundEvent, Sound> {
    DEFAULT_SOUNDS
        .iter()
        .map(|&(e, f)| {
            (
                e,
                Sound {
                    signal: Signal::Wave,
                    wav_file: f.into(),
                    announcement: Announcement::Undefined,
                },
            )
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------
// Devices

/// Layer 2 parameters of the AX.25 devices, one per line in TNC command syntax ("O 7" maximum
/// frames, "F 300" round trip time in 10 ms …).
pub const DEFAULT_AX25_PARAMETERS: &str =
    "O 7\nF 300\nN 10\n@T2 10\n@T3 18000\n@I 60\nR 0\nY 10\n@U 0\n@L 9000";

/// A device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    #[serde(flatten)]
    pub kind: DeviceKind,
    /// Switched off: the program does not start the device and leaves its port (serial port,
    /// UDP port, ...) to other devices; default false
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// Lent to another Paxon: it alone uses the radio channel ([`DeviceKind::Paxon`] there),
    /// this one does not; default false
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lent: bool,
    /// Connections kept over a restart of the program
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_connections: Vec<SavedConnection>,
}

impl Device {
    pub fn new(kind: DeviceKind) -> Device {
        Device { kind, disabled: false, lent: false, saved_connections: Vec::new() }
    }

    /// Whether the port of the device is lent to another Paxon.
    pub fn is_lent(&self) -> bool {
        self.lent && self.kind.can_be_lent()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
// (there are a handful of devices, one of them the node)
#[allow(clippy::large_enum_variant)]
pub enum DeviceKind {
    /// KISS TNC on a serial port; Paxon runs AX.25
    Kiss(TncSettings),
    /// 6PACK TNC on a serial port (TX tail, KISS port and sending the parameters unused)
    Sixpack(TncSettings),
    /// AX.25 over UDP
    Axudp(AxudpSettings),
    /// The FlexNet kernel: no settings but its name
    Flexnet(FlexnetSettings),
    /// Hostmode TNC on a serial port; the TNC runs AX.25
    HostmodeSerial(HostmodeSerialSettings),
    /// PACTOR modem of SCS (PTC-II family, DR-7x00, DR-9400), a hostmode TNC with PACTOR as a
    /// radio channel of its own; the modem runs AX.25
    Pactor(PactorSettings),
    /// AATiS USB modem AS296 or AS607; Paxon runs AX.25. `port` names the modem (empty: the
    /// first one found), `baudrate` the mode ([`AATIS_MODES`]); RTS/CTS, TX tail, KISS port
    /// and sending the parameters unused
    Aatis(TncSettings),
    /// PR430 transceiver on a serial port (6PACK with its commands at 57600 baud);
    /// Paxon runs AX.25
    Pr430(Pr430Settings),
    /// The software TNC Direwolf, KISS over TCP; Paxon runs AX.25
    Direwolf(DirewolfSettings),
    /// The AGW Packet Engine or another program with its TCP interface, raw frames; Paxon
    /// runs AX.25
    Agwpe(AgwpeSettings),
    /// The soundmodem: a sound card as the modem (AFSK, G3RUH); Paxon runs AX.25
    Soundmodem(SoundmodemSettings),
    /// AX.25 straight over IP (protocol 93); Paxon runs AX.25
    Axip(AxipSettings),
    /// A port of a ring of TNCs with the Serial Ring Protocol, `kiss_port`, on a serial port
    /// (sending the parameters unused); Paxon runs AX.25
    Srp(TncSettings),
    /// The TNC7multi on a serial port in its FlexNet mode, which takes the settings of its modem
    /// from Paxon; Paxon runs AX.25
    Tnc7multi(Tnc7multiSettings),
    /// A radio port of a TNC on the network (TNC4e with IPKISS), over AXUDP or AXIP; Paxon runs
    /// AX.25
    Ipkiss(IpkissSettings),
    /// AX.25 over UDP for stations nobody has entered, from any address; Paxon runs AX.25
    AxudpUsers(AxudpUsersSettings),
    /// The port of another Paxon, which lends it
    Paxon(PaxonSettings),
    /// A modem that is an extension, with a layer 2 of its own
    #[serde(rename = "extension")]
    Addon(AddonSettings),
    /// PaxNet, the node (digipeater) on the ports on which Paxon runs AX.25. No device, but a
    /// port for the program: its operator connects to and through the node over it. Paxon can
    /// run only one
    Node(NodeSettings),
}

/// The modes of an AATiS modem, stored as its baud rate: 9600, 4800 and 1200 baud, and 9600
/// and 1200 baud in the two directions (9612, 1296).
pub const AATIS_MODES: [u32; 5] = [9600, 4800, 1200, 9612, 1296];

/// The channel access of a device ([`DeviceKind::access_mut`]).
#[derive(Debug)]
pub struct Access<'a> {
    /// 10 ms, 0..255
    pub tx_delay: &'a mut u32,
    /// 0..255
    pub persistence: &'a mut u32,
    /// 10 ms, 0..255
    pub slot_time: &'a mut u32,
}

impl DeviceKind {
    /// The name the user has given the device, trimmed, "" for none; None: the node, which has
    /// none.
    pub fn name(&self) -> Option<&str> {
        let name = match self {
            DeviceKind::Kiss(t)
            | DeviceKind::Sixpack(t)
            | DeviceKind::Srp(t)
            | DeviceKind::Aatis(t) => &t.name,
            DeviceKind::Tnc7multi(t) => &t.name,
            DeviceKind::Pr430(p) => &p.name,
            DeviceKind::Direwolf(d) => &d.name,
            DeviceKind::Agwpe(a) => &a.name,
            DeviceKind::Soundmodem(s) => &s.name,
            DeviceKind::Addon(v) => &v.name,
            DeviceKind::Axudp(a) => &a.name,
            DeviceKind::Axip(a) => &a.name,
            DeviceKind::AxudpUsers(a) => &a.name,
            DeviceKind::Paxon(p) => &p.name,
            DeviceKind::Ipkiss(i) => &i.name,
            DeviceKind::HostmodeSerial(h) => &h.name,
            DeviceKind::Pactor(p) => &p.modem.name,
            DeviceKind::Flexnet(f) => &f.name,
            DeviceKind::Node(_) => return None,
        };
        Some(name.trim())
    }

    /// The name of the device ([`Self::name`]) to change it.
    pub fn name_mut(&mut self) -> Option<&mut String> {
        match self {
            DeviceKind::Kiss(t)
            | DeviceKind::Sixpack(t)
            | DeviceKind::Srp(t)
            | DeviceKind::Aatis(t) => Some(&mut t.name),
            DeviceKind::Tnc7multi(t) => Some(&mut t.name),
            DeviceKind::Pr430(p) => Some(&mut p.name),
            DeviceKind::Direwolf(d) => Some(&mut d.name),
            DeviceKind::Agwpe(a) => Some(&mut a.name),
            DeviceKind::Soundmodem(s) => Some(&mut s.name),
            DeviceKind::Addon(v) => Some(&mut v.name),
            DeviceKind::Axudp(a) => Some(&mut a.name),
            DeviceKind::Axip(a) => Some(&mut a.name),
            DeviceKind::AxudpUsers(a) => Some(&mut a.name),
            DeviceKind::Paxon(p) => Some(&mut p.name),
            DeviceKind::Ipkiss(i) => Some(&mut i.name),
            DeviceKind::HostmodeSerial(h) => Some(&mut h.name),
            DeviceKind::Pactor(p) => Some(&mut p.modem.name),
            DeviceKind::Flexnet(f) => Some(&mut f.name),
            DeviceKind::Node(_) => None,
        }
    }

    /// What tells a device from the others of its type, as far as the settings have it: the
    /// serial port (with the port of a multi-port KISS TNC, the port of an SRP ring, the TNC of
    /// a 6PACK ring but the first), the other station and both UDP ports; empty for the FlexNet
    /// kernel. Of the values as they are used ([`Self::normalize`]), so that a value the program
    /// corrects does not make another device of it; never of its name.
    pub fn device_id(&self) -> String {
        let mut kind = self.clone();
        kind.normalize();
        match &kind {
            DeviceKind::Kiss(t) | DeviceKind::Srp(t) => format!("{}#{}", t.port, t.kiss_port),
            DeviceKind::Sixpack(t) if t.kiss_port > 0 => format!("{}#{}", t.port, t.kiss_port),
            DeviceKind::Sixpack(t) | DeviceKind::Aatis(t) => t.port.clone(),
            DeviceKind::Tnc7multi(t) => t.port.clone(),
            DeviceKind::Pr430(p) => p.port.clone(),
            DeviceKind::Direwolf(d) => format!("{}:{}#{}", d.host, d.port, d.kiss_port),
            DeviceKind::Agwpe(a) => format!("{}:{}#{}", a.host, a.port, a.radio_port),
            DeviceKind::Axudp(a) => format!("{}:{}/{}", a.host, a.remote_port, a.local_port),
            DeviceKind::Axip(a) => a.host.clone(),
            DeviceKind::AxudpUsers(a) => a.local_port.to_string(),
            DeviceKind::Paxon(p) => format!("{}#{}", p.place(), p.port),
            DeviceKind::Ipkiss(i) => i.host.clone(),
            DeviceKind::HostmodeSerial(h) => h.port.clone(),
            DeviceKind::Pactor(p) => p.modem.port.clone(),
            DeviceKind::Soundmodem(s) if s.number > 0 => format!("{}#{}", s.input, s.number),
            DeviceKind::Soundmodem(s) => s.input.clone(),
            DeviceKind::Addon(v) if v.input_channel.is_left() => v.input.clone(),
            DeviceKind::Addon(v) => format!("{}#R", v.input),
            // (there is only one of each)
            DeviceKind::Flexnet(_) | DeviceKind::Node(_) => String::new(),
        }
    }

    /// Whether another Paxon can borrow the port: it hands over raw frames, and is none that is
    /// borrowed itself. Not one whose users log in: that is done here.
    pub fn can_be_lent(&self) -> bool {
        if matches!(self, DeviceKind::AxudpUsers(a) if a.login) {
            return false;
        }
        !matches!(
            self,
            DeviceKind::Paxon(_)
                | DeviceKind::Node(_)
                | DeviceKind::Flexnet(_)
                | DeviceKind::HostmodeSerial(_)
                | DeviceKind::Pactor(_)
                | DeviceKind::Addon(_)
        )
    }

    /// The settings of a TNC in hostmode: of the kind of its own or of a PACTOR modem.
    pub fn hostmode(&self) -> Option<&HostmodeSerialSettings> {
        match self {
            DeviceKind::HostmodeSerial(h) => Some(h),
            DeviceKind::Pactor(p) => Some(&p.modem),
            _ => None,
        }
    }

    /// How a device keys its transmitter, if it takes that from these settings.
    pub fn access_mut(&mut self) -> Option<Access<'_>> {
        macro_rules! access {
            ($of:expr) => {
                Some(Access {
                    tx_delay: &mut $of.tx_delay,
                    persistence: &mut $of.persistence,
                    slot_time: &mut $of.slot_time,
                })
            };
        }
        match self {
            DeviceKind::Kiss(t) if !t.send_params => None,
            DeviceKind::Direwolf(d) if !d.send_params => None,
            DeviceKind::Kiss(t)
            | DeviceKind::Sixpack(t)
            | DeviceKind::Srp(t)
            | DeviceKind::Aatis(t) => access!(t),
            DeviceKind::Direwolf(d) => access!(d),
            DeviceKind::Ipkiss(i) => access!(i),
            DeviceKind::Tnc7multi(t) => access!(t),
            DeviceKind::Pr430(p) => access!(p),
            DeviceKind::Soundmodem(s) => access!(s),
            DeviceKind::Axudp(_)
            | DeviceKind::AxudpUsers(_)
            | DeviceKind::Axip(_)
            | DeviceKind::Agwpe(_)
            | DeviceKind::Paxon(_)
            | DeviceKind::Flexnet(_)
            | DeviceKind::HostmodeSerial(_)
            | DeviceKind::Pactor(_)
            | DeviceKind::Addon(_)
            | DeviceKind::Node(_) => None,
        }
    }

    /// What the settings set on the transceiver of the device; None: they tune none.
    pub fn radio(&self) -> Option<RadioSetting> {
        match self {
            DeviceKind::Pr430(p) => Some(RadioSetting {
                frequency: p.frequency,
                shift: p.shift,
                mode: p.mode,
                power: p.power,
            }),
            _ => None,
        }
    }

    /// Sets on the transceiver of the device what `radio` says, as far as it can be; false: the
    /// settings tune none.
    pub fn set_radio(&mut self, radio: &RadioSetting) -> bool {
        let DeviceKind::Pr430(p) = self else { return false };
        let RadioSetting { frequency, shift, mode, power } = *radio;
        (p.frequency, p.shift, p.mode, p.power) = (frequency, shift, mode, power);
        self.normalize();
        true
    }

    /// The channel access of a TNC or soundmodem that takes another one while it runs; None: the
    /// others, which have to be opened again for it.
    pub fn channel_access(&self) -> Option<ChannelAccess> {
        let byte = |v: u32| v.min(255) as u8;
        macro_rules! access {
            ($of:expr) => {
                Some(ChannelAccess {
                    tx_delay: byte($of.tx_delay),
                    persistence: byte($of.persistence),
                    slot_time: byte($of.slot_time),
                    tx_tail: byte($of.tx_tail),
                    full_duplex: $of.full_duplex,
                    send_params: $of.send_params,
                    ..ChannelAccess::default()
                })
            };
        }
        match self {
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => access!(t),
            DeviceKind::Direwolf(d) => access!(d),
            DeviceKind::Soundmodem(s) => Some(ChannelAccess {
                tx_delay: byte(s.tx_delay),
                persistence: byte(s.persistence),
                slot_time: byte(s.slot_time),
                tx_tail: byte(s.tx_tail),
                full_duplex: s.full_duplex,
                send_params: true,
                level: byte(s.level.clamp(1, 100)),
                emphasis: s.emphasis.clamp(-SOUNDMODEM_MAX_EMPHASIS, SOUNDMODEM_MAX_EMPHASIS) as i8,
            }),
            DeviceKind::Pr430(p) => Some(ChannelAccess {
                tx_delay: byte(p.tx_delay),
                persistence: byte(p.persistence),
                slot_time: byte(p.slot_time),
                send_params: true,
                ..ChannelAccess::default()
            }),
            DeviceKind::Tnc7multi(t) => Some(ChannelAccess {
                tx_delay: byte(t.tx_delay),
                persistence: byte(t.persistence),
                slot_time: byte(t.slot_time),
                full_duplex: t.full_duplex,
                send_params: true,
                ..ChannelAccess::default()
            }),
            _ => None,
        }
    }

    /// Sets what [`DeviceKind::channel_access`] gives; false: the device takes none while it runs.
    pub fn set_channel_access(&mut self, access: &ChannelAccess) -> bool {
        macro_rules! set {
            ($of:expr) => {{
                $of.tx_delay = access.tx_delay.into();
                $of.persistence = access.persistence.into();
                $of.slot_time = access.slot_time.into();
                $of.tx_tail = access.tx_tail.into();
                $of.full_duplex = access.full_duplex;
                $of.send_params = access.send_params;
            }};
        }
        match self {
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => set!(t),
            DeviceKind::Direwolf(d) => set!(d),
            DeviceKind::Soundmodem(s) => {
                s.tx_delay = access.tx_delay.into();
                s.persistence = access.persistence.into();
                s.slot_time = access.slot_time.into();
                s.tx_tail = access.tx_tail.into();
                s.full_duplex = access.full_duplex;
                s.level = access.level.clamp(1, 100).into();
                s.emphasis = access.emphasis.into();
            }
            DeviceKind::Pr430(p) => {
                p.tx_delay = access.tx_delay.into();
                p.persistence = access.persistence.into();
                p.slot_time = access.slot_time.into();
            }
            DeviceKind::Tnc7multi(t) => {
                t.tx_delay = access.tx_delay.into();
                t.persistence = access.persistence.into();
                t.slot_time = access.slot_time.into();
                t.full_duplex = access.full_duplex;
            }
            _ => return false,
        }
        true
    }

    /// Values out of range set to the nearest that is in range, or to the default.
    pub fn normalize(&mut self) {
        match self {
            DeviceKind::Kiss(t) | DeviceKind::Sixpack(t) | DeviceKind::Srp(t) => {
                t.baudrate = t.baudrate.clamp(50, 4_000_000);
                t.tx_delay = t.tx_delay.min(255);
                t.persistence = t.persistence.min(255);
                t.slot_time = t.slot_time.min(255);
                t.tx_tail = t.tx_tail.min(255);
                t.kiss_port = t.kiss_port.min(15);
                t.kiss_checksum = t.kiss_checksum.for_port(t.kiss_port);
                t.kiss_ack &= t.kiss_checksum.is_none();
                limit_lines(&mut t.kiss_init);
                limit_lines(&mut t.kiss_exit);
            }
            DeviceKind::Aatis(t) => {
                if !AATIS_MODES.contains(&t.baudrate) {
                    t.baudrate = AATIS_MODES[0];
                }
                t.tx_delay = t.tx_delay.min(255);
                t.persistence = t.persistence.min(255);
                t.slot_time = t.slot_time.min(255);
            }
            DeviceKind::Direwolf(d) => {
                if !(1..=65535).contains(&d.port) {
                    d.port = DIREWOLF_DEFAULT_PORT;
                }
                d.tx_delay = d.tx_delay.min(255);
                d.persistence = d.persistence.min(255);
                d.slot_time = d.slot_time.min(255);
                d.tx_tail = d.tx_tail.min(255);
                d.kiss_port = d.kiss_port.min(15);
            }
            DeviceKind::Agwpe(a) => {
                a.host = a.host.trim().to_string();
                if !(1..=65535).contains(&a.port) {
                    a.port = AGWPE_DEFAULT_PORT;
                }
                a.radio_port = a.radio_port.clamp(1, AGWPE_MAX_RADIO_PORT);
            }
            DeviceKind::Node(n) => n.normalize(),
            DeviceKind::Axudp(a) => {
                for p in [&mut a.remote_port, &mut a.local_port] {
                    if !(1..=65535).contains(p) {
                        *p = AXUDP_DEFAULT_PORT;
                    }
                }
                a.keepalive = a.keepalive.min(AXUDP_MAX_KEEPALIVE);
            }
            DeviceKind::AxudpUsers(a) => {
                if !(1..=65535).contains(&a.local_port) {
                    a.local_port = AXUDP_DEFAULT_PORT;
                }
                a.users.retain(|l| !l.trim().is_empty());
                a.users.truncate(AXUDP_MAX_USERS);
            }
            DeviceKind::Paxon(p) => {
                p.access = p.access.trim().to_string();
                p.address = p.address.trim().to_string();
                p.port = p.port.trim().to_string();
            }
            DeviceKind::Axip(a) => {
                a.host = a.host.trim().to_string();
                a.keepalive = a.keepalive.min(AXUDP_MAX_KEEPALIVE);
            }
            DeviceKind::Ipkiss(i) => {
                i.host = i.host.trim().to_string();
                for port in [&mut i.remote_port, &mut i.local_port] {
                    if !(1..=65535).contains(port) {
                        *port = IPKISS_DEFAULT_PORT;
                    }
                }
                for v in [&mut i.tx_delay, &mut i.persistence, &mut i.slot_time, &mut i.tx_tail] {
                    *v = (*v).min(255);
                }
            }
            DeviceKind::HostmodeSerial(h) => h.normalize(),
            DeviceKind::Pactor(p) => {
                p.modem.normalize();
                p.tx_delay = p.tx_delay.min(PACTOR_MAX_TX_DELAY);
                if !PACTOR_PACKET_RATES.contains(&p.packet_rate.as_str()) {
                    p.packet_rate.clear();
                }
            }
            DeviceKind::Tnc7multi(t) => {
                t.baudrate = t.baudrate.clamp(50, 4_000_000);
                t.tx_delay = t.tx_delay.min(TNC7MULTI_MAX_TX_DELAY);
                t.persistence = t.persistence.min(255);
                t.slot_time = t.slot_time.min(255);
                if !TNC7MULTI_RATES.contains(&t.rate) {
                    t.rate = Tnc7multiSettings::default().rate;
                }
                t.modulation = t.modulation.clamp(100, TNC7MULTI_MAX_MODULATION);
                t.mute = t.mute.min(255);
                t.tx_filter = t.tx_filter.min(15);
            }
            DeviceKind::Pr430(p) => {
                p.tx_delay = p.tx_delay.min(255);
                p.persistence = p.persistence.min(255);
                p.slot_time = p.slot_time.min(255);
                if p.frequency != 0 && !pr430_takes(p.frequency) {
                    p.frequency = 0;
                }
                p.shift = p.shift.clamp(-PR430_MAX_SHIFT, PR430_MAX_SHIFT);
                if p.mode > 2 {
                    p.mode = 0;
                }
                if p.power > 3 {
                    p.power = 0;
                }
            }
            DeviceKind::Soundmodem(s) => {
                // (the mode for HF there is now: 1200 baud would be too wide for the band)
                if s.baudrate == SOUNDMODEM_AFSK_300 {
                    s.baudrate = 200;
                }
                if !SOUNDMODEM_MODES.contains(&s.baudrate) {
                    s.baudrate = SoundmodemSettings::default().baudrate;
                }
                s.gpio = s.gpio.clamp(1, 8);
                s.level = s.level.clamp(1, 100);
                s.tx_delay = s.tx_delay.min(255);
                s.persistence = s.persistence.min(255);
                s.slot_time = s.slot_time.min(255);
                s.tx_tail = s.tx_tail.min(255);
            }
            DeviceKind::Addon(v) => {
                v.gpio = v.gpio.clamp(1, 8);
                v.level = v.level.clamp(1, 100);
            }
            DeviceKind::Flexnet(_) => {}
        }
        if let DeviceKind::Sixpack(t) = self {
            t.kiss_port = t.kiss_port.min(6);
        }
    }
}

/// The band of the PR430 in Hz (the transceiver is set only strictly between the two, also
/// with the shift).
pub const PR430_MIN_FREQUENCY: u32 = 430_000_000;
pub const PR430_MAX_FREQUENCY: u32 = 440_000_000;
/// The same on 2 m, for the Quansheng UV-K5 V3 with its 6PACK firmware, which is driven as a
/// PR430.
pub const PR430_MIN_FREQUENCY_2M: u32 = 144_000_000;
pub const PR430_MAX_FREQUENCY_2M: u32 = 146_000_000;
/// A frequency in Hz that the settings of a PR430 take.
pub fn pr430_takes(hz: u32) -> bool {
    (PR430_MIN_FREQUENCY..=PR430_MAX_FREQUENCY).contains(&hz)
        || (PR430_MIN_FREQUENCY_2M..=PR430_MAX_FREQUENCY_2M).contains(&hz)
}
/// The largest shift the PR430 takes (100 kHz steps in a signed byte), Hz.
pub const PR430_MAX_SHIFT: i32 = 12_700_000;

/// The PR430 transceiver on a serial port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pr430Settings {
    /// Serial port: "COM3", "/dev/ttyUSB0"
    pub port: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Delay from keying the transmitter to the data, 10 ms, 0..255 (at most 251 sent),
    /// default 6
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Frequency set on the transceiver, Hz, 430000000..440000000 (12.5 kHz raster), on a
    /// UV-K5 V3 also 144000000..146000000; 0 leaves the transceiver's, default 0
    pub frequency: u32,
    /// Repeater shift set with the frequency, Hz (100 kHz steps, -12700000..12700000),
    /// default 0
    pub shift: i32,
    /// Mode set on the transceiver: 0 unchanged, 1 FSK 9600 baud, 2 AFSK 1200 baud, default 0
    pub mode: u32,
    /// Transmit power: 0 unchanged, 1 low, 2 medium, 3 high, default 0
    pub power: u32,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for Pr430Settings {
    fn default() -> Self {
        Pr430Settings {
            port: String::new(),
            name: String::new(),
            tx_delay: 6,
            persistence: 63,
            slot_time: 10,
            frequency: 0,
            shift: 0,
            mode: 0,
            power: 0,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// The speeds of the modem of a TNC7multi, bit/s: 1200 AFSK and 9600 FSK are built in, more
/// than 9600 need a further modem.
pub const TNC7MULTI_RATES: [u32; 14] = [
    1200, 2400, 3600, 4800, 7200, 9600, 14400, 19200, 28800, 38400, 57600, 76800, 102_400, 115_200,
];
/// The highest TX delay of a TNC7multi, 10 ms.
pub const TNC7MULTI_MAX_TX_DELAY: u32 = 51;
/// The highest voltage of its modulation, mV peak to peak.
pub const TNC7MULTI_MAX_MODULATION: u32 = 2200;

/// The TNC7multi on a serial port, its switch in the position for FlexNet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tnc7multiSettings {
    /// Serial port: "COM3", "/dev/ttyUSB0"
    pub port: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Bits per second of the serial port, 50..4000000, default 460800 (that of the TNC on the
    /// USB with firmware 1.22; before 115200, on RS232 38400)
    pub baudrate: u32,
    /// Speed on the air, one of [`TNC7MULTI_RATES`], default 9600
    pub rate: u32,
    /// Voltage of the modulation, mV peak to peak, 100..2200 (sent in steps of 10), default 1000
    pub modulation: u32,
    /// Number of the filter of the modulation (TxFIR), 0..15, default 0
    pub tx_filter: u32,
    /// Receiver mute after sending, ms, 0..255, default 0
    pub mute: u32,
    /// Delay from keying the transmitter to the data, 10 ms, 0..51, default 15
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Send without waiting for a free channel, default false
    pub full_duplex: bool,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for Tnc7multiSettings {
    fn default() -> Self {
        Tnc7multiSettings {
            port: String::new(),
            name: String::new(),
            baudrate: 460_800,
            rate: 9600,
            modulation: 1000,
            tx_filter: 0,
            mute: 0,
            tx_delay: 15,
            persistence: 63,
            slot_time: 10,
            full_duplex: false,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// KISS, 6PACK and SRP TNC on a serial port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TncSettings {
    /// Serial port: "COM3", "/dev/ttyUSB0"
    pub port: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Bits per second, 50..4000000, default 9600
    pub baudrate: u32,
    /// RTS/CTS handshake, default false
    pub rts_cts: bool,
    /// Delay from keying the transmitter to the data, 10 ms, 0..255, default 25
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Hold of the transmitter after the data (KISS, SRP), 10 ms, 0..255, default 3
    pub tx_tail: u32,
    /// Send without waiting for a free channel, default false
    pub full_duplex: bool,
    /// Port of a multi-port KISS TNC, 0..15, default 0; for 6PACK the number of the TNC in its
    /// ring, 0..6, for SRP the port of the ring
    pub kiss_port: u32,
    /// Checksum of the data frames between computer and TNC (KISS), default none; SMACK leaves
    /// the KISS ports 0..7, RMNC port 0; written only when set
    #[serde(skip_serializing_if = "KissChecksum::is_none")]
    pub kiss_checksum: KissChecksum,
    /// The TNC tells when each frame has gone out (KISS with ACKMODE), default false; not
    /// together with a checksum; written only when set
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub kiss_ack: bool,
    /// Lines for the command mode of the TNC that switch it into KISS (KISS, SRP), `^` for control
    /// characters, at most 32 with 256 characters each; none: it is in KISS already. For SRP
    /// only when the ring does not answer. This and the next two are written only when set
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kiss_init: Vec<String>,
    /// Leave KISS when the device closes (KISS, SRP), default false
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub kiss_leave: bool,
    /// Lines for the command mode after that (KISS, SRP), as `kiss_init`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kiss_exit: Vec<String>,
    /// Send TX delay and the others to the TNC (KISS), default true
    pub send_params: bool,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl TncSettings {
    /// A new 6PACK TNC: with a shorter TX delay, 150 ms. A file without the key keeps the default.
    pub fn sixpack() -> TncSettings {
        TncSettings { tx_delay: 15, ..TncSettings::default() }
    }
}

/// The lines of [`TncSettings::kiss_init`] and [`TncSettings::kiss_exit`] at most, and their
/// characters.
const MAX_KISS_LINES: usize = 32;
const MAX_KISS_LINE: usize = 256;

/// The lines for the command mode of a KISS TNC within their limits.
fn limit_lines(lines: &mut Vec<String>) {
    lines.truncate(MAX_KISS_LINES);
    for l in lines {
        if let Some((end, _)) = l.char_indices().nth(MAX_KISS_LINE) {
            l.truncate(end);
        }
    }
}

impl Default for TncSettings {
    fn default() -> Self {
        TncSettings {
            port: String::new(),
            name: String::new(),
            baudrate: 9600,
            rts_cts: false,
            tx_delay: 25,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            kiss_port: 0,
            kiss_checksum: KissChecksum::None,
            kiss_ack: false,
            kiss_init: Vec::new(),
            kiss_leave: false,
            kiss_exit: Vec::new(),
            send_params: true,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// The TCP port on which Direwolf offers KISS unless its configuration says otherwise.
pub const DIREWOLF_DEFAULT_PORT: u32 = 8001;

/// The software TNC Direwolf, reached over TCP with KISS (or another program that offers KISS
/// over TCP). Unless `send_params` is set, Direwolf keeps the timing of its configuration file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DirewolfSettings {
    /// Computer Direwolf runs on, name or address, default "localhost"
    pub host: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its KISS TCP port, 1..65535, default 8001
    pub port: u32,
    /// Radio channel of Direwolf (KISS port), 0..15, default 0
    pub kiss_port: u32,
    /// Delay from keying the transmitter to the data, 10 ms, 0..255, default 30
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Hold of the transmitter after the data, 10 ms, 0..255, default 10
    pub tx_tail: u32,
    /// Send without waiting for a free channel, default false
    pub full_duplex: bool,
    /// Send TX delay and the others to Direwolf, default false (its configuration rules)
    pub send_params: bool,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
    /// Start Direwolf when it does not run on this computer, default false
    pub start: bool,
    /// The program started, a path or a name on the PATH, default "direwolf"
    pub program: String,
    /// Its configuration file (passed with `-c`), empty: Direwolf looks for its own
    pub config_file: String,
}

impl Default for DirewolfSettings {
    fn default() -> Self {
        DirewolfSettings {
            host: "localhost".into(),
            name: String::new(),
            port: DIREWOLF_DEFAULT_PORT,
            kiss_port: 0,
            tx_delay: 30,
            persistence: 63,
            slot_time: 10,
            tx_tail: 10,
            full_duplex: false,
            send_params: false,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
            start: false,
            program: "direwolf".into(),
            config_file: String::new(),
        }
    }
}

/// The TCP port of an AGWPE server unless its settings say otherwise.
pub const AGWPE_DEFAULT_PORT: u32 = 8000;

/// The most radio ports of an AGWPE server.
pub const AGWPE_MAX_RADIO_PORT: u32 = 100;

/// The AGW Packet Engine, or another program that offers its TCP interface (Direwolf, UZ7HO's
/// soundmodem). The timing of the transmitter is the server's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgwpeSettings {
    /// Computer the server runs on, name or address, default "localhost"
    pub host: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its TCP port, 1..65535, default 8000
    pub port: u32,
    /// Radio port of the server as it counts them ("Port1"), 1..100, default 1
    pub radio_port: u32,
    /// User for a server that asks for a login, empty: none
    pub user: String,
    /// Password of the user (the interface sends it as it is)
    pub password: String,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for AgwpeSettings {
    fn default() -> Self {
        AgwpeSettings {
            host: "localhost".into(),
            name: String::new(),
            port: AGWPE_DEFAULT_PORT,
            radio_port: 1,
            user: String::new(),
            password: String::new(),
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// Lines of a list of [`NodeSettings`] at most.
pub const NODE_MAX_LINES: usize = 200;
/// The highest number of a port of PaxNet.
pub const NODE_MAX_PORT: u32 = 99;
/// Characters of a text of [`NodeSettings`] at most.
pub const NODE_MAX_TEXT: usize = 8000;
/// The smallest and largest [`NodeSettings::horizon`].
pub const NODE_HORIZON: (u32, u32) = (16, 5000);
/// Characters of [`NodeSettings::alias`] at most.
pub const NODE_MAX_ALIAS: usize = 6;
/// Characters of [`NodeSettings::sysop_password`] at least; with fewer nobody gets in.
pub const NODE_MIN_PASSWORD: usize = 20;
/// ... and at most.
const NODE_MAX_PASSWORD: usize = 200;

/// The mailbox of PaxNet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailboxSettings {
    pub on: bool,
    /// The SSID of the node's callsign that leads straight into it; None: only MAIL at the prompt
    pub ssid: Option<u8>,
    /// Greeting, on a line of its own
    pub greeting: String,
    /// Answer to INFO in the mailbox
    pub info: String,
    /// The boards: `NAME [DAYS] [S] description`; the days a message lives there, 0 = for ever,
    /// default 90; S: only the sysop writes there
    pub boards: Vec<String>,
    /// kB of a message at most, 1..1000, default 64
    pub max_size: u32,
    /// Messages a station may send in 24 hours, 0 = any number, default 50
    pub max_day: u32,
    /// MB of all messages at most, 1..1000, default 50
    pub max_total: u32,
    /// Days a personal message is kept after it has been read, 0 = for ever, default 30
    pub read_days: u32,
    /// ... and one that has not been, default 180
    pub unread_days: u32,
    /// The hour of the day (0..23) from which on it is tidied up, default 4
    pub hour: u32,
}

impl Default for MailboxSettings {
    fn default() -> Self {
        MailboxSettings {
            on: false,
            ssid: None,
            greeting: String::new(),
            info: String::new(),
            boards: vec!["ALL 90 Everything for everybody".into()],
            max_size: 64,
            max_day: 50,
            max_total: 50,
            read_days: 30,
            unread_days: 180,
            hour: 4,
        }
    }
}

/// PaxNet, the node (digipeater).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NodeSettings {
    /// Callsign of the node without SSID; empty: it does not run
    pub call: String,
    /// The node takes connects to this SSID, which it also names itself with, ...
    pub ssid_low: u8,
    /// ... up to this one, 0..15
    pub ssid_high: u8,
    /// The ports the node does not work on, by the radio ID, with AXUDP and the name of the
    /// device ("KISSCOM3", "AXUDP10093 host:10093"; "AXUDP10093": all on that UDP port),
    /// default none
    pub ports_off: Vec<String>,
    /// The radio channels of devices with layer 2 of their own (TNC in host mode, FlexNet) on
    /// which visitors reach the node, and it stations, by the radio ID ("HM31"), default none
    pub link_ports: Vec<String>,
    /// Minutes without a frame after which a visitor is disconnected, default 0 = never
    pub timeout: u32,
    /// Connects a station may have at a time, 0 = any number, default 16
    pub connects: u32,
    /// Stations that may not connect, or only so often: `[port:]pattern [connects]`, with "*"
    /// and "?" in the pattern
    pub blocked: Vec<String>,
    /// Beacons as they were written before [`Config::beacons`], which the core puts them into:
    /// `minutes port destination [digipeaters] :text`, port "*" = all
    pub beacons: Vec<String>,
    /// Greeting, on the same line after "PaxNet" and the version
    pub greeting: String,
    /// Answer to INFO
    pub info: String,
    /// Answer to AKTUELL
    pub news: String,
    /// Answer to HELP, empty: the list of the commands
    pub help: String,
    /// Commands of the prompt that connect to a certain station: `name [port:]call
    /// [digipeaters]`, also `name -ssid` for one of the node's callsign
    pub commands: Vec<String>,
    /// Neighbours: `port call [digipeaters] [FLEXNET|NETROM|INP3|LOCAL] [number] [character]`,
    /// the number the quality (NETROM) or the upper SSID (LOCAL), the character one of
    /// `- ! > ) + = <` (what a FlexNet link may do), or FlexNet's `$` for LOCAL, `#` for one
    /// the users do not see and `@` for one that is tested. A LOCAL may have one of the node's own
    /// SSIDs: it gets the connects to it, the node while it does not answer
    pub links: Vec<String>,
    /// Destinations that cost this much (100 ms) or more are not reached, 16..5000, default 3000
    pub horizon: u32,
    /// Alias of the node in NET/ROM, up to 6 characters; empty: no NET/ROM
    pub alias: String,
    /// Minutes between the NODES broadcasts, 0 = none, default 60
    pub nodes_minutes: u32,
    /// The ports (named as in [`Self::ports_off`]) on which only nodes may connect, default none
    pub closed_ports: Vec<String>,
    /// The ports on which FlexNet neighbours find each other, default none
    pub find_ports: Vec<String>,
    /// The ports on which NODES broadcasts are sent and taken, default none
    pub netrom_ports: Vec<String>,
    /// The ports on which the node is DAMA master, default none
    pub dama_ports: Vec<String>,
    /// Ports on one transmitter: their numbers and the baud rate, "1 2 9600" (300 or more, 1200
    /// without one)
    pub shared: Vec<String>,
    /// Ways FIND asks on: `port [digipeaters]`
    pub search: Vec<String>,
    /// The convers servers of other nodes that of PaxNet is joined with: `[port:]call
    /// [digipeaters]` or `host[:port]` on the Internet (port 3600 without one)
    pub convers: Vec<String>,
    /// The numbers of the ports, for users, in the lines of these settings and in the monitor:
    /// "3 KISSCOM3" (named as in [`Self::ports_off`]); one that is not here has that of its
    /// place among the devices
    pub port_numbers: Vec<String>,
    /// The ports that are for the node alone: the program takes no connects there and does not
    /// offer them for its own, default none
    pub only_ports: Vec<String>,
    /// Password of the sysop; empty, or shorter than [`NODE_MIN_PASSWORD`]: no sysop from
    /// outside ([`NodeSettings::sysop`])
    pub sysop_password: String,
    /// Its mailbox
    pub mailbox: MailboxSettings,
}

impl Default for NodeSettings {
    fn default() -> Self {
        NodeSettings {
            call: String::new(),
            ssid_low: 0,
            ssid_high: 0,
            ports_off: Vec::new(),
            link_ports: Vec::new(),
            timeout: 0,
            connects: 16,
            blocked: Vec::new(),
            beacons: Vec::new(),
            greeting: String::new(),
            info: String::new(),
            news: String::new(),
            help: String::new(),
            commands: Vec::new(),
            links: Vec::new(),
            horizon: 3000,
            alias: String::new(),
            nodes_minutes: 60,
            closed_ports: Vec::new(),
            find_ports: Vec::new(),
            netrom_ports: Vec::new(),
            dama_ports: Vec::new(),
            shared: Vec::new(),
            search: Vec::new(),
            convers: Vec::new(),
            port_numbers: Vec::new(),
            only_ports: Vec::new(),
            sysop_password: String::new(),
            mailbox: MailboxSettings::default(),
        }
    }
}

impl NodeSettings {
    /// Values out of range set to the nearest that is in range.
    pub fn normalize(&mut self) {
        self.call = self.call.trim().to_ascii_uppercase();
        self.ssid_low = self.ssid_low.min(15);
        self.ssid_high = self.ssid_high.clamp(self.ssid_low, 15);
        self.timeout = self.timeout.min(24 * 60);
        self.connects = self.connects.min(100);
        self.horizon = self.horizon.clamp(NODE_HORIZON.0, NODE_HORIZON.1);
        self.nodes_minutes = self.nodes_minutes.min(24 * 60);
        // (one word on the air)
        let alias = self.alias.chars().filter(char::is_ascii_graphic).take(NODE_MAX_ALIAS);
        self.alias = alias.map(|c| c.to_ascii_uppercase()).collect();
        for lines in [
            &mut self.blocked,
            &mut self.beacons,
            &mut self.links,
            &mut self.shared,
            &mut self.search,
            &mut self.convers,
            &mut self.commands,
            &mut self.ports_off,
            &mut self.link_ports,
            &mut self.closed_ports,
            &mut self.find_ports,
            &mut self.netrom_ports,
            &mut self.dama_ports,
            &mut self.port_numbers,
            &mut self.only_ports,
            &mut self.mailbox.boards,
        ] {
            lines.retain(|l| !l.trim().is_empty());
            lines.truncate(NODE_MAX_LINES);
        }
        let m = &mut self.mailbox;
        m.max_size = m.max_size.clamp(1, 1000);
        m.max_day = m.max_day.min(10_000);
        m.max_total = m.max_total.clamp(1, 1000);
        m.read_days = m.read_days.min(9999);
        m.unread_days = m.unread_days.min(9999);
        m.hour = m.hour.min(23);
        m.ssid = m.ssid.filter(|s| *s <= 15);
        let own = [&mut self.greeting, &mut self.info, &mut self.news, &mut self.help];
        let texts = own.into_iter().chain([&mut m.greeting, &mut m.info]);
        for (text, max) in
            texts.map(|t| (t, NODE_MAX_TEXT)).chain([(&mut self.sysop_password, NODE_MAX_PASSWORD)])
        {
            if let Some((i, _)) = text.char_indices().nth(max) {
                text.truncate(i);
            }
        }
    }

    /// The numbers of [`Self::port_numbers`] with the ports they are for.
    pub fn numbered_ports(&self) -> impl Iterator<Item = (u32, &str)> {
        self.port_numbers.iter().filter_map(|l| {
            let (number, port) = l.trim().split_once(' ')?;
            Some((number.parse().ok().filter(|n| *n <= NODE_MAX_PORT)?, port.trim()))
        })
    }

    /// The number set for the port.
    pub fn port_number(&self, port: &str) -> Option<u32> {
        self.numbered_ports().find(|(_, p)| *p == port).map(|(n, _)| n)
    }

    /// Sets the number of the port; no other keeps it.
    pub fn set_port_number(&mut self, port: &str, number: u32) {
        if self.port_number(port) == Some(number) {
            return;
        }
        let others = self.numbered_ports().filter(|(n, p)| *n != number && *p != port);
        let mut lines: Vec<String> = others.map(|(n, p)| format!("{n} {p}")).collect();
        lines.push(format!("{number} {port}"));
        self.port_numbers = lines;
    }

    /// The password the sysop logs in with from outside; None: nobody does.
    pub fn sysop(&self) -> Option<&str> {
        let p = self.sysop_password.as_str();
        (p.chars().count() >= NODE_MIN_PASSWORD).then_some(p)
    }

    /// The callsigns of the node, the one it names itself with first; none if [`Self::call`]
    /// is no callsign (or one with an SSID).
    pub fn calls(&self) -> Vec<paxtypes::Callsign> {
        let call = self.call.trim();
        if call.contains('-') {
            return Vec::new();
        }
        let one = |ssid: u8| paxtypes::Callsign::parse(&format!("{call}-{ssid}"));
        (self.ssid_low.min(15)..=self.ssid_high.min(15)).filter_map(one).collect()
    }
}

/// The modes of the soundmodem, stored as their baud rate: 1200 baud AFSK (1200/2200 Hz), 9600
/// baud FSK after G3RUH; Robust Packet by its bit rate, 200 for R300 and 600 for R600
/// ([`is_robust`]).
pub const SOUNDMODEM_MODES: [u32; 4] = [1200, 9600, 200, 600];

/// 300 baud AFSK (1600/1800 Hz), a mode of the soundmodem up to 4.0.4069.
const SOUNDMODEM_AFSK_300: u32 = 300;

/// Whether a mode of [`SOUNDMODEM_MODES`] is Robust Packet, which came after the others.
pub fn is_robust(baudrate: u32) -> bool {
    matches!(baudrate, 200 | 600)
}

/// How the soundmodem keys the transmitter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PttMethod {
    /// Not at all: VOX of the transceiver or of the interface
    #[default]
    None,
    /// The RTS line of a serial port
    Rts,
    /// The DTR line of a serial port
    Dtr,
    /// A GPIO pin of a USB sound chip of the CM108 family
    Cm108,
}

/// The forward error correction of the frames the soundmodem sends; it receives all of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundmodemFec {
    /// Plain AX.25
    #[default]
    None,
    /// FX.25, readable by AX.25 receivers too
    Fx25,
    /// IL2P
    Il2p,
    /// IL2P with the trailing CRC (required of the IL2P packets received too)
    Il2pCrc,
}

/// A channel of a stereo sound card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoundChannel {
    /// The first channel, of a mono device too
    #[default]
    Left,
    Right,
}

impl SoundChannel {
    fn is_left(&self) -> bool {
        *self == SoundChannel::Left
    }
}

/// The CI-V interface of an Icom transceiver, over which the soundmodem keys it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CivSettings {
    /// The address of the transceiver, 1..239, default 164 (A4h, the IC-705)
    pub address: u32,
    /// Paxon's own address, 1..239, default 224 (E0h)
    pub own: u32,
    /// Baud rate, default 19200
    pub baudrate: u32,
}

impl Default for CivSettings {
    fn default() -> Self {
        CivSettings { address: 0xA4, own: 0xE0, baudrate: 19200 }
    }
}

/// The highest address a CI-V message can hold (its control codes are above).
pub const CIV_MAX_ADDRESS: u32 = 0xEF;

/// The soundmodem: a sound card as the modem.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundmodemSettings {
    /// The recording device as the system names it; empty: the system's default
    pub input: String,
    /// The playing device as the system names it; empty: the system's default
    pub output: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The mode by its baud rate ([`SOUNDMODEM_MODES`]: 200 and 600 are Robust Packet), default
    /// 1200
    pub baudrate: u32,
    /// Forward error correction of the frames sent, default none
    pub fec: SoundmodemFec,
    /// Keying the transmitter, default none
    pub ptt: PttMethod,
    /// The serial port of the PTT (RTS, DTR, CI-V) or the CM108 device (empty: the first one found)
    pub ptt_port: String,
    /// The GPIO pin of the CM108, 1..8, default 3
    pub gpio: u32,
    /// Transmit level in percent of full scale, 1..100, default 50
    pub level: u32,
    /// Delay from keying the transmitter to the data, 10 ms, 0..255, default 30
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Flags after the data, 10 ms, 0..255, default 3
    pub tx_tail: u32,
    /// Send without waiting for a free channel, and listen while sending, default false
    pub full_duplex: bool,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
    /// Keying over CI-V in place of `ptt`, which is `none` then; default not. (Not one of
    /// [`PttMethod`]: a window of before could not read the settings.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub civ: Option<CivSettings>,
    /// The channel of the recording device that is heard, default left
    #[serde(skip_serializing_if = "SoundChannel::is_left")]
    pub input_channel: SoundChannel,
    /// The channel of the playing device that is used, default all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_channel: Option<SoundChannel>,
    /// Tells the soundmodems with one recording device apart ([`number_soundmodems`]), default 0
    #[serde(skip_serializing_if = "is_zero")]
    pub number: u32,
    /// At 1200 baud 2200 Hz go out louder than 1200 Hz by so many dB (negative: quieter), up to
    /// [`SOUNDMODEM_MAX_EMPHASIS`] either way, default 0
    #[serde(skip_serializing_if = "is_flat")]
    pub emphasis: i32,
}

/// A modem that is an extension: a program in the folder `extensions` beside the settings, which
/// the core gives the sound card, keyed as that of the soundmodem.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AddonSettings {
    /// The recording device as the system names it; empty: the system's default
    pub input: String,
    /// The playing device as the system names it; empty: the system's default
    pub output: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The extension: the name of its folder
    pub extension: String,
    /// The values of its own settings; those it does not know are passed over, and the defaults
    /// are not written
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, String>,
    /// Keying the transmitter, default none
    pub ptt: PttMethod,
    /// The serial port of the PTT (RTS, DTR, CI-V) or the CM108 device (empty: the first one found)
    pub ptt_port: String,
    /// The GPIO pin of the CM108, 1..8, default 3
    pub gpio: u32,
    /// Transmit level in percent of full scale, 1..100, default 50
    pub level: u32,
    /// Keying over CI-V in place of `ptt`, which is `none` then; default not
    #[serde(skip_serializing_if = "Option::is_none")]
    pub civ: Option<CivSettings>,
    /// The channel of the recording device that is heard, default left
    #[serde(skip_serializing_if = "SoundChannel::is_left")]
    pub input_channel: SoundChannel,
    /// The channel of the playing device that is used, default all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_channel: Option<SoundChannel>,
}

impl Default for AddonSettings {
    fn default() -> Self {
        AddonSettings {
            input: String::new(),
            output: String::new(),
            name: String::new(),
            extension: String::new(),
            values: BTreeMap::new(),
            ptt: PttMethod::None,
            ptt_port: String::new(),
            gpio: 3,
            level: 50,
            civ: None,
            input_channel: SoundChannel::Left,
            output_channel: None,
        }
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The most by which one tone of the soundmodem goes out louder than the other, in dB.
pub const SOUNDMODEM_MAX_EMPHASIS: i32 = 12;

fn is_flat(db: &i32) -> bool {
    *db == 0
}

/// Gives each soundmodem of `kinds` whose recording device and number an earlier one has the
/// lowest number that is free (2 for the second): the stored radio channels name them so.
pub fn number_soundmodems<'a>(kinds: impl IntoIterator<Item = &'a mut DeviceKind>) {
    let mut seen: Vec<(String, u32)> = Vec::new();
    for kind in kinds {
        let DeviceKind::Soundmodem(s) = kind else { continue };
        let taken = |n: u32| seen.iter().any(|(i, m)| *i == s.input && *m == n);
        if taken(s.number) {
            s.number = (2..).find(|&n| !taken(n)).unwrap_or_default();
        }
        seen.push((s.input.clone(), s.number));
    }
}

impl Default for SoundmodemSettings {
    fn default() -> Self {
        SoundmodemSettings {
            input: String::new(),
            output: String::new(),
            name: String::new(),
            baudrate: 1200,
            fec: SoundmodemFec::None,
            ptt: PttMethod::None,
            ptt_port: String::new(),
            gpio: 3,
            level: 50,
            tx_delay: 30,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
            civ: None,
            input_channel: SoundChannel::Left,
            output_channel: None,
            number: 0,
            emphasis: 0,
        }
    }
}

pub const AXUDP_DEFAULT_PORT: u32 = 10093;
pub const AXUDP_DEFAULT_KEEPALIVE: u32 = 25;
pub const AXUDP_MAX_KEEPALIVE: u32 = 3600;

/// AX.25 over UDP.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxudpSettings {
    /// Host name or address of the other station
    pub host: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// UDP port of the other station, 1..65535, default 10093
    pub remote_port: u32,
    /// Own UDP port, 1..65535, default 10093
    pub local_port: u32,
    /// Seconds without a sent datagram until an empty one goes out, 0 never, 0..3600,
    /// default 25
    pub keepalive: u32,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for AxudpSettings {
    fn default() -> Self {
        AxudpSettings {
            host: String::new(),
            name: String::new(),
            remote_port: AXUDP_DEFAULT_PORT,
            local_port: AXUDP_DEFAULT_PORT,
            keepalive: AXUDP_DEFAULT_KEEPALIVE,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// Who may log in at the user access, at most.
const AXUDP_MAX_USERS: usize = 1000;

/// AX.25 over UDP for users: stations from any address, whose callsigns the device remembers
/// with the address they came from. Told from the others by its UDP port, on which AXUDP devices
/// may be too: they have their stations first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxudpUsersSettings {
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Own UDP port, 1..65535, default 10093, to which the users send
    pub local_port: u32,
    /// Frames of a user for another one go there directly too, default false: users hear only
    /// this station
    pub direct: bool,
    /// The users log in at the prompt of PaxNet (LOGIN), default false. Until then they get
    /// nowhere else, and nothing is repeated for them
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub login: bool,
    /// Who may log in, a line each: callsign and password ("DL1ABC password"), for every SSID.
    /// A password has [`NODE_MIN_PASSWORD`] characters at least
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub users: Vec<String>,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for AxudpUsersSettings {
    fn default() -> Self {
        AxudpUsersSettings {
            name: String::new(),
            local_port: AXUDP_DEFAULT_PORT,
            direct: false,
            login: false,
            users: Vec::new(),
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

impl AxudpUsersSettings {
    /// Callsign (in capitals, without an SSID) and password of a line of [`Self::users`]; None:
    /// it is none, or the password is too short.
    pub fn user(line: &str) -> Option<(String, &str)> {
        let (call, password) = line.trim().split_once(char::is_whitespace)?;
        let password = password.trim();
        let call = paxtypes::Callsign::parse(call).filter(|_| !call.contains('-'))?;
        let long = password.chars().count() >= NODE_MIN_PASSWORD;
        long.then(|| (call.base().to_string(), password))
    }

    /// The lines of [`Self::users`] that let nobody in, by their number from 1, with what stands
    /// first in them: the rest may be a password.
    pub fn bad_lines(&self) -> impl Iterator<Item = (usize, &str)> {
        let bad = self.users.iter().zip(1..).filter(|(l, _)| AxudpUsersSettings::user(l).is_none());
        bad.map(|(l, i)| (i, l.split_whitespace().next().unwrap_or_default()))
    }

    /// Those who can log in; of two lines for a callsign the first counts.
    pub fn registered(&self) -> impl Iterator<Item = (String, &str)> {
        self.users.iter().filter_map(|l| AxudpUsersSettings::user(l))
    }
}

/// The port of another Paxon that lends it ([`Device::lent`] there): the radio is on that
/// computer, AX.25 runs here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaxonSettings {
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The access line of a key the other Paxon has made for this one
    /// (`paxon://connect?name=...&key=...&address=...`). It has the key in it.
    pub access: String,
    /// Where the other Paxon is ("192.0.2.34", "shack:7040"); empty: as the access line says
    /// (one made without a relay names no address)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub address: String,
    /// The port there, as PaxNet's settings name it ("KISSCOM3", "AXUDP10093 Name")
    pub port: String,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for PaxonSettings {
    fn default() -> Self {
        PaxonSettings {
            name: String::new(),
            access: String::new(),
            address: String::new(),
            port: String::new(),
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

impl PaxonSettings {
    /// Where the other Paxon is: its address and that of the access line, without the key and its name, which may
    /// change.
    fn place(&self) -> String {
        let query = self.access.split_once('?').map_or("", |(_, q)| q);
        let is_place = |p: &&str| !p.starts_with("key=") && !p.starts_with("name=");
        let line = query.split('&').filter(is_place);
        [self.address.trim()].into_iter().chain(line).collect::<Vec<_>>().join("&")
    }
}

/// AX.25 straight over IP. There are no ports: a device is told from the others by its other
/// station alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AxipSettings {
    /// Host name or address of the other station
    pub host: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Seconds without a sent packet until an empty one goes out, 0 never, 0..3600, default 0
    pub keepalive: u32,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for AxipSettings {
    fn default() -> Self {
        AxipSettings {
            host: String::new(),
            name: String::new(),
            keepalive: 0,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// The UDP port of a TNC with IPKISS.
pub const IPKISS_DEFAULT_PORT: u32 = 93;

/// A radio port of a TNC on the network (TNC4e with IPKISS), told from the others by its address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IpkissSettings {
    /// Address or host name of the radio port of the TNC
    pub host: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// AXIP (IP protocol 93) instead of AXUDP, default false
    pub axip: bool,
    /// UDP port of the TNC (AXUDP), 1..65535, default 93
    pub remote_port: u32,
    /// Own UDP port (AXUDP), 1..65535, default 93, to which the TNC sends
    pub local_port: u32,
    /// The TNC sends a checksum with its frames, default true; false for `ipkiss -c`
    pub crc: bool,
    /// Delay from keying the transmitter to the data, 10 ms, 0..255, default 25
    pub tx_delay: u32,
    /// Chance of sending on a free channel, 256ths minus one, 0..255, default 63
    pub persistence: u32,
    /// Wait between checks of the channel, 10 ms, 0..255, default 10
    pub slot_time: u32,
    /// Hold of the transmitter after the data, 10 ms, 0..255, default 3
    pub tx_tail: u32,
    /// Send without waiting for a free channel, default false
    pub full_duplex: bool,
    /// Layer 2 parameters, one per line (see [`DEFAULT_AX25_PARAMETERS`])
    pub parameters: String,
}

impl Default for IpkissSettings {
    fn default() -> Self {
        IpkissSettings {
            host: String::new(),
            name: String::new(),
            axip: false,
            remote_port: IPKISS_DEFAULT_PORT,
            local_port: IPKISS_DEFAULT_PORT,
            crc: true,
            tx_delay: 25,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            parameters: DEFAULT_AX25_PARAMETERS.into(),
        }
    }
}

/// Hostmode TNC on a serial port or in the network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostmodeSerialSettings {
    /// Serial port: "COM3", "/dev/ttyUSB0"; "COMn" outside Windows means the n-th serial
    /// port. "host:port" for a modem in the network ("pxdragon-lan:3000", over Telnet).
    /// Default "COM1".
    pub port: String,
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Bits per second, default 38400 (without meaning in the network)
    pub baudrate: u32,
    /// Commands sent on start, at most 256 characters each
    pub init: Vec<String>,
    /// Commands sent on end, at most 256 characters each
    pub deinit: Vec<String>,
}

impl Default for HostmodeSerialSettings {
    fn default() -> Self {
        HostmodeSerialSettings {
            port: "COM1".into(),
            name: String::new(),
            baudrate: 38400,
            init: Vec::new(),
            deinit: Vec::new(),
        }
    }
}

impl HostmodeSerialSettings {
    fn normalize(&mut self) {
        self.baudrate = self.baudrate.clamp(50, 4_000_000);
        for line in self.init.iter_mut().chain(self.deinit.iter_mut()) {
            if let Some((i, _)) = line.char_indices().nth(256) {
                line.truncate(i);
            }
        }
    }
}

/// The modulations of the packet port of a PACTOR modem, as its command "%B" names them: robust
/// packet with 300 and 600 baud, 1200 and 9600 baud.
pub const PACTOR_PACKET_RATES: [&str; 4] = ["R300", "R600", "1200", "9600"];
/// The highest TX delay of its packet port, ms.
pub const PACTOR_MAX_TX_DELAY: u32 = 30_000;

/// PACTOR modem of SCS on a serial port or in the network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PactorSettings {
    #[serde(flatten)]
    pub modem: HostmodeSerialSettings,
    /// Modulation of the packet port of a DR modem, one of [`PACTOR_PACKET_RATES`]; empty: as the
    /// modem has it, default
    pub packet_rate: String,
    /// Delay from keying the transmitter to the data on the packet port of a DR modem, ms,
    /// 0..30000; 0: as the modem has it, default
    pub tx_delay: u32,
    /// Show the PACTOR connections of others (listen mode), default true
    pub listen: bool,
}

impl Default for PactorSettings {
    fn default() -> Self {
        PactorSettings {
            modem: HostmodeSerialSettings::default(),
            packet_rate: String::new(),
            tx_delay: 0,
            listen: true,
        }
    }
}

/// The FlexNet kernel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FlexnetSettings {
    /// The name shown after the device's status ("Ready - name"); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// A connection saved on exit and restored on the next start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedConnection {
    /// The device's number of the link (AX.25 link, TNC channel, FlexNet QSO)
    pub handle: u32,
    /// Current path (after connects through digipeaters and nodes)
    pub path: String,
    /// The path the link was set up with
    pub real_path: String,
    /// Own callsign of the link
    pub my_call: String,
    pub outgoing: bool,
    /// Connect history: the stations connected through
    pub history: Vec<String>,
    /// Channel of the connection; none: no channel
    pub channel: Option<u32>,
    /// Kind of the other station, default unknown
    pub station_type: StationType,
    /// The other station's protocol for files; none: not known yet
    pub binary_protocol: Option<BinaryProtocol>,
    /// Compression is on (`//COMP`)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub compression: bool,
    /// Character set text is sent in, default Latin1
    #[serde(skip_serializing_if = "Charset::is_default")]
    pub charset: Charset,
    /// The other station writes UTF-8 (counts for the character set Auto)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub utf8: bool,
    /// Show sent text in the console, default true
    pub local_echo: bool,
    /// Layer 2 state of the link (AX.25 devices only; hostmode TNCs and FlexNet keep it
    /// themselves)
    pub link: Option<ax25::LinkSnapshot>,
}

impl Default for SavedConnection {
    fn default() -> Self {
        SavedConnection {
            handle: 0,
            path: String::new(),
            real_path: String::new(),
            my_call: String::new(),
            outgoing: false,
            history: Vec::new(),
            channel: None,
            station_type: StationType::Unknown,
            binary_protocol: None,
            compression: false,
            charset: Charset::default(),
            utf8: false,
            local_echo: true,
            link: None,
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Window positions

/// State of the main window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Windows {
    pub main: MainWindow,
    /// The link inspectors, where the next one opens; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub link_inspector: Position,
    /// The window that reads along a connection; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub follow: Position,
    /// The window of PaxNet; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub node_view: Position,
    /// The settings of PaxNet; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub node_device: Position,
    /// The settings; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub settings: Position,
    /// The connect dialog: its size only, it is always centred (not written before it has one)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub connect: Position,
    /// The window of the transceivers; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub radio_view: Position,
    /// The window of the transceivers stays above the others (not written if not)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub radio_view_on_top: bool,
    /// The window of the modems that tell how they stand; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub modem_view: Position,
    /// The window of these modems stays above the others (not written if not)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub modem_view_on_top: bool,
    /// The window of the waterfall; none: centred (not written then)
    #[serde(skip_serializing_if = "Position::is_unset")]
    pub waterfall: Position,
    /// The window of the waterfall stays above the others (not written if not)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waterfall_on_top: bool,
    /// The lists whose columns were moved, as `<window>/<list>`: the columns from left to right,
    /// counted from 0 as the program declares them
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub columns: ColumnOrders,
}

/// The order of the columns of lists ([`Windows::columns`]).
pub type ColumnOrders = BTreeMap<String, Vec<usize>>;

/// The main window in logical pixels; none: 2/3 of the screen, centred.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MainWindow {
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// The display scale `x` and `y` were stored at, in dots per inch (96: 100 %); none
    /// (stored by an older version or imported): taken from the monitors.
    pub dpi: Option<u32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub state: WindowState,
    /// Height of the input pane in pixels, default 64
    pub input_height: i32,
    /// Height of the monitor pane in pixels, default 64
    pub monitor_height: i32,
    /// The channel active at the end (0: the monitor), active again at the next start; none:
    /// channel 1
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<u32>,
}

impl Default for MainWindow {
    fn default() -> Self {
        MainWindow {
            x: None,
            y: None,
            dpi: None,
            width: None,
            height: None,
            state: WindowState::Normal,
            input_height: 64,
            monitor_height: 64,
            channel: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Position {
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// The display scale the position was stored at (as [`MainWindow::dpi`]).
    pub dpi: Option<u32>,
    /// The outer size in logical pixels, of a window that keeps it (the device status); none:
    /// as designed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<i32>,
}

impl Position {
    /// The size alone, for a window that opens centred.
    pub fn size_only(self) -> Position {
        Position { width: self.width, height: self.height, ..Position::default() }
    }

    /// Nothing stored.
    pub fn is_unset(&self) -> bool {
        *self == Position::default()
    }
}

// ------------------------------------------------------------------------------------------------
// History (MRU lists)

/// A station of the connect dialog with the port it was called on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MruStation {
    pub call: String,
    /// Radio channel ID; "" if none
    pub port: String,
}

/// The lists of the connect dialog for one core, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CoreCalls {
    pub own_callsigns: Vec<String>,
    pub stations: Vec<MruStation>,
    pub ui_destinations: Vec<MruStation>,
}

/// The lists of last used entries, newest first. Those of the connect dialog belong to the core
/// the window runs on, each has its own ([`History::go_to_core`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    /// The core `own_callsigns`, `stations` and `ui_destinations` are of: the place of one on
    /// another computer, "" for this computer's; None in a file from before there was one per
    /// core
    #[serde(skip_serializing_if = "Option::is_none")]
    pub core: Option<String>,
    /// Own callsigns of the connect dialog
    pub own_callsigns: Vec<String>,
    /// Stations of the connect dialog
    pub stations: Vec<MruStation>,
    /// Destinations of the monitor's connect dialog
    pub ui_destinations: Vec<MruStation>,
    /// Text sent before a file, as typed (sent byte for byte)
    pub send_text_before: String,
    /// Text sent after a file, as typed
    pub send_text_after: String,
    /// The beacon sent last (not written before the first one)
    #[serde(skip_serializing_if = "Beacon::is_unset")]
    pub beacon: Beacon,
    /// How files and pictures were sent last (not written while unchanged)
    #[serde(skip_serializing_if = "Sending::is_unset")]
    pub sending: Sending,
    /// The lists of the connect dialog of the other cores, by core
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub cores: std::collections::BTreeMap<String, CoreCalls>,
}

impl History {
    /// The window runs on `core` now ([`History::core`]): the lists of the connect dialog are
    /// those of this core, the ones of the core before are kept for it. Lists from before there
    /// was one per core go to the first core the window runs on.
    pub fn go_to_core(&mut self, core: &str) {
        if self.core.as_deref() == Some(core) {
            return;
        }
        let Some(before) = self.core.replace(core.to_string()) else { return };
        let calls = self.cores.remove(core).unwrap_or_default();
        let old = CoreCalls {
            own_callsigns: std::mem::replace(&mut self.own_callsigns, calls.own_callsigns),
            stations: std::mem::replace(&mut self.stations, calls.stations),
            ui_destinations: std::mem::replace(&mut self.ui_destinations, calls.ui_destinations),
        };
        if old != CoreCalls::default() {
            self.cores.insert(before, old);
        }
    }
}

/// What the send dialog and its picture dialog keep.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sending {
    /// Files go as ZIP if that makes them smaller
    pub zip: bool,
    /// The longer edge of a picture made smaller, in pixels
    pub picture_edge: u32,
    /// Its JPEG quality
    pub picture_quality: u32,
}

impl Default for Sending {
    fn default() -> Self {
        Sending { zip: false, picture_edge: 640, picture_quality: 60 }
    }
}

impl Sending {
    /// As at first.
    pub fn is_unset(&self) -> bool {
        *self == Sending::default()
    }
}

/// Radio memories at most.
pub const MAX_RADIO_MEMORIES: usize = 200;

/// A frequency to tune a transceiver to, with what belongs to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioMemory {
    /// The name in the list
    pub name: String,
    /// What is set on the transceiver: `frequency`, `shift`, `mode` and `power` as in the
    /// settings of the device
    #[serde(flatten)]
    pub radio: RadioSetting,
    /// The station to connect to there, as in the connect dialog ("DB0ABC", "DB0ABC DB0XYZ"
    /// with a digipeater); empty for none
    #[serde(skip_serializing_if = "String::is_empty")]
    pub station: String,
}

impl RadioMemory {
    /// Values out of range set to the nearest that is in range; false: it has no frequency a
    /// transceiver can be tuned to.
    pub fn normalize(&mut self) -> bool {
        let mut device = DeviceKind::Pr430(Pr430Settings::default());
        device.set_radio(&self.radio);
        self.radio = device.radio().unwrap_or_default();
        self.radio.frequency != 0
    }
}

/// Beacons at most.
pub const MAX_BEACONS: usize = 200;
/// The time between two transmissions of a beacon (min).
pub const BEACON_MINUTES: (u32, u32) = (1, 1440);

/// A beacon: a text sent as UI frame again and again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeaconSettings {
    /// The radio channel by its ID, with AXUDP and the name of the device (as
    /// [`NodeSettings::ports_off`]); "*": every port of the sender, default
    pub channel: String,
    /// The callsign it is sent under; empty, default: that of PaxNet, without which it rests
    pub call: String,
    /// Destination and digipeaters ("BEACON DB0ABC")
    pub destination: String,
    /// The text with its variables (`%T`, `%(file)`, ...)
    pub text: String,
    /// Sent every so many minutes ([`BEACON_MINUTES`]), default 30
    pub minutes: u32,
    /// Switched on, default true
    pub active: bool,
    /// Sent again after a new start of the core, default true; else it is switched off then
    pub restart: bool,
}

impl BeaconSettings {
    /// The channel that means every port.
    pub const ALL: &str = "*";

    pub fn normalize(&mut self) {
        for word in [&mut self.channel, &mut self.call, &mut self.destination] {
            *word = word.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        self.call.make_ascii_uppercase();
        self.destination.make_ascii_uppercase();
        self.minutes = self.minutes.clamp(BEACON_MINUTES.0, BEACON_MINUTES.1);
    }
}

impl Default for BeaconSettings {
    fn default() -> Self {
        BeaconSettings {
            channel: BeaconSettings::ALL.into(),
            call: String::new(),
            destination: "BEACON".into(),
            text: String::new(),
            minutes: 30,
            active: true,
            restart: true,
        }
    }
}

/// The entries of the beacon dialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Beacon {
    /// Radio channel ID
    pub port: String,
    pub my_call: String,
    /// With its digipeaters
    pub destination: String,
    pub text: String,
    /// Between two of them, if it repeats
    pub minutes: u32,
    pub repeat: bool,
    /// [`BeaconSettings::restart`]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub restart: bool,
    /// An APRS position report, not the text
    pub aprs: bool,
    /// Its destination, with its digipeaters
    pub aprs_destination: String,
    /// Locator or coordinates, as typed in
    pub place: String,
    /// Table and symbol of APRS
    pub symbol: String,
    pub comment: String,
}

impl Default for Beacon {
    fn default() -> Self {
        Beacon {
            port: String::new(),
            my_call: String::new(),
            destination: String::new(),
            text: String::new(),
            minutes: 10,
            repeat: false,
            restart: false,
            aprs: false,
            aprs_destination: String::new(),
            place: String::new(),
            symbol: "/-".into(),
            comment: String::new(),
        }
    }
}

impl Beacon {
    /// Nothing stored.
    pub fn is_unset(&self) -> bool {
        *self == Beacon::default()
    }
}

// ------------------------------------------------------------------------------------------------
// Templates

/// The templates of the texts sent before and after a file. None until the program has put
/// in its built-in ones, in the language it has then ([`TemplateList::merge_defaults`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Templates {
    pub send_text_before: TemplateList,
    pub send_text_after: TemplateList,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TemplateList {
    /// The version of Paxon's built-in templates merged in last ("" never)
    pub version: String,
    pub items: Vec<String>,
}

/// The version of the built-in templates.
pub const TEMPLATES_VERSION: &str = "1";

impl TemplateList {
    /// Templates stored with another version than [`TEMPLATES_VERSION`] get the built-in
    /// `defaults` they lack (compared without regard to ASCII case) appended, and the version is
    /// set. Returns whether the list changed.
    pub fn merge_defaults(&mut self, defaults: &[String]) -> bool {
        if self.version == TEMPLATES_VERSION {
            return false;
        }
        for d in defaults {
            if !self.items.iter().any(|t| t.eq_ignore_ascii_case(d)) {
                self.items.push(d.clone());
            }
        }
        self.version = TEMPLATES_VERSION.to_string();
        true
    }
}

// ------------------------------------------------------------------------------------------------
// State

/// Values Paxon keeps for itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Set while running, cleared on a clean exit
    pub dirty: bool,
    /// Check the station database on the next start
    pub force_database_check: bool,
    /// Version of the last start
    pub last_version: String,
}

impl State {
    /// A start of another version than the last one checks the station database once.
    pub fn started(&mut self, version: &str) {
        if self.last_version != version {
            self.force_database_check = true;
            self.last_version = version.to_string();
        }
    }
}

// ------------------------------------------------------------------------------------------------

impl Default for Config {
    fn default() -> Self {
        Config {
            version: CURRENT_VERSION,
            general: General::default(),
            programs: Programs::default(),
            display: Display::default(),
            monitor: Monitor::default(),
            files: Files::default(),
            extended: Extended::default(),
            my_calls: Vec::new(),
            texts: Texts::default(),
            remote_commands: default_remote_commands(),
            beacons: Vec::new(),
            radio_memories: Vec::new(),
            sounds: default_sounds(),
            notifications: default_notifications(),
            experiments: BTreeMap::new(),
            devices: Vec::new(),
            templates: Templates::default(),
            run: RunState::default(),
        }
    }
}

/// The custom colours the colour dialog has room for; more are not kept.
pub const MAX_CUSTOM_COLORS: usize = 16;

impl Config {
    /// Whether the system shows a notification of `event`.
    pub fn notifies(&self, event: SoundEvent) -> bool {
        self.notifications.get(&event).copied().unwrap_or(false)
    }

    /// Whether `experiment` is switched on.
    pub fn experiment(&self, experiment: Experiment) -> bool {
        self.experiments.get(experiment.name()).copied().unwrap_or(false)
    }

    /// Switches `experiment` on or off; what was set up with it goes with it.
    pub fn set_experiment(&mut self, experiment: Experiment, on: bool) {
        if on {
            self.experiments.insert(experiment.name().into(), true);
        } else {
            self.experiments.remove(experiment.name());
            self.drop_experiments();
        }
    }

    /// Takes out what belongs to an experiment that is not switched on; what that was, by its
    /// place in the settings.
    pub fn drop_experiments(&mut self) -> Vec<String> {
        let mut dropped = Vec::new();
        if !self.experiment(Experiment::LendPorts) {
            for (i, d) in self.devices.iter_mut().enumerate() {
                if matches!(d.kind, DeviceKind::Paxon(_)) {
                    dropped.push(format!("devices[{}]", i + 1));
                } else if std::mem::take(&mut d.lent) {
                    dropped.push(format!("devices[{}].lent", i + 1));
                }
            }
            self.devices.retain(|d| !matches!(d.kind, DeviceKind::Paxon(_)));
        }
        dropped
    }

    /// Whether PaxNet is switched on: its core goes on without a window.
    pub fn runs_paxnet(&self) -> bool {
        self.running_paxnet().is_some()
    }

    /// The settings of PaxNet while it is switched on.
    pub fn running_paxnet(&self) -> Option<&NodeSettings> {
        self.devices.iter().filter(|d| !d.disabled).find_map(|d| match &d.kind {
            DeviceKind::Node(n) if !n.calls().is_empty() => Some(n),
            _ => None,
        })
    }

    /// Brings every value into its range, as Paxon does when it reads them.
    pub fn normalize(&mut self) {
        let g = &mut self.general;
        g.channels = g.channels.clamp(MIN_CHANNELS, MAX_CHANNELS);
        g.console_rows = g.console_rows.clamp(MIN_CONSOLE_ROWS, MAX_CONSOLE_ROWS);
        if !CONSOLE_FONT_PERCENTS.contains(&self.display.font_percent) {
            self.display.font_percent = 100;
        }
        self.programs.kiss.normalize(KISS_SERVER_PORT);
        self.programs.agwpe.normalize(AGWPE_SERVER_PORT);
        for d in &mut self.devices {
            d.kind.normalize();
        }
        number_soundmodems(self.devices.iter_mut().map(|d| &mut d.kind));
        self.beacons.iter_mut().for_each(BeaconSettings::normalize);
        self.beacons.truncate(MAX_BEACONS);
        self.radio_memories.truncate(MAX_RADIO_MEMORIES);
        self.radio_memories.retain_mut(RadioMemory::normalize);
        self.display.custom_colors.truncate(MAX_CUSTOM_COLORS);
        let w = &mut self.run.windows.main;
        w.input_height = w.input_height.max(0);
        w.monitor_height = w.monitor_height.max(0);
        for c in &mut self.my_calls {
            c.call = c.call.trim().to_ascii_uppercase();
            c.ssids.retain(|&s| s <= 15);
            c.ssids.sort_unstable();
            c.ssids.dedup();
            if c.ssids.is_empty() {
                c.ssids.push(0);
            }
        }
        let m = &mut self.monitor;
        m.ui_my_call = legacy_ssids(&m.ui_my_call);
        let h = &mut self.run.history;
        // (the lists of other cores came after the old program's way of writing them)
        for s in &mut h.own_callsigns {
            *s = legacy_ssids(s);
        }
        for s in h.stations.iter_mut().chain(h.ui_destinations.iter_mut()) {
            s.call = legacy_ssids(&s.call);
        }
        // two entries the old program wrote differently (`-$F`, `-15`) are one now: the
        // newest (first) stays, at its place
        dedup_keep_first(&mut h.own_callsigns, |s| s.clone());
        dedup_keep_first(&mut h.stations, |s| s.call.clone());
        dedup_keep_first(&mut h.ui_destinations, |s| s.call.clone());
    }
}

/// Removes the entries of `list` whose key an earlier entry has; the order stays.
fn dedup_keep_first<T, K: Ord>(list: &mut Vec<T>, key: impl Fn(&T) -> K) {
    let mut seen = std::collections::BTreeSet::new();
    list.retain(|e| seen.insert(key(e)));
}

/// The words of `text` with SSIDs as the old program took them (`-$F`, `-+3`, `--0`, `-03`)
/// written as Paxon NT takes them (`-15`, `-3`, `-0`); everything else as it is.
pub(crate) fn legacy_ssids(text: &str) -> String {
    let word = |w: &str| -> Option<String> {
        let (call, ssid) = w.split_once('-')?;
        let t = ssid.trim();
        let (neg, t) = match t.as_bytes().first() {
            Some(b'-') => (true, &t[1..]),
            Some(b'+') => (false, &t[1..]),
            _ => (false, t),
        };
        let n = match t.strip_prefix('$') {
            Some(h) if !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()) => {
                u32::from_str_radix(h, 16).ok()?
            }
            None if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) => t.parse().ok()?,
            _ => return None,
        };
        (!call.is_empty() && n <= 15 && !(neg && n != 0)).then(|| format!("{call}-{n}"))
    };
    text.split(' ').map(|w| word(w).unwrap_or_else(|| w.to_string())).collect::<Vec<_>>().join(" ")
}
