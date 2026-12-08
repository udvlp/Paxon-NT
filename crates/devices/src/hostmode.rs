//! Hostmode TNCs (WA8DED/TheFirmware hostmode: TNC2, TNC3, PTC-II) on a serial port.
//!
//! Unlike KISS and 6PACK, layer 2 runs in the TNC: the TNC connects, disconnects, retries and
//! acknowledges itself, Paxon only gives it commands ("C DB0ABC", "D") and data and polls it for
//! what happened. Such a device therefore reports links, not frames: [`HostmodeEvent`]s
//! (connected, disconnected, data, link status, monitored frames), and takes
//! [`HostmodeCommand`]s (connect, disconnect, send data). FlexNet ([`crate::flexnet`]) keeps
//! layer 2 outside Paxon as well and uses the same events and commands.
//!
//! # How paxcore uses a link device
//!
//! A port is either a frame port ([`crate::Device`]: AXUDP, KISS, 6PACK; frames go through the
//! `ax25` engine of paxcore) or a link port ([`LinkDevice`]: hostmode, FlexNet; no engine, the
//! device is the engine). For a link port paxcore
//! - offers the radio ports of [`HostmodeEvent::Info`] in the connect dialog,
//! - sends [`HostmodeCommand::Connect`] with its own request number and the own calls to try
//!   (the SSID iterator stays in paxcore); [`HostmodeEvent::ConnectResult`] gives the handle of
//!   the link, [`HostmodeEvent::Connected`] follows once the other station has answered,
//! - answers every [`HostmodeEvent::Incoming`] with [`HostmodeCommand::Accept`] or
//!   [`HostmodeCommand::Refuse`] (free channel, incoming connects allowed),
//! - sends the data of a link with [`HostmodeCommand::Send`] and ends it with
//!   [`HostmodeCommand::Disconnect`],
//! - shows [`HostmodeEvent::LinkStatus`] in the status bar of the channel,
//! - when Paxon ends, closes with `keep_links` and saves its links (handle, path, own call);
//!   the next start hands them back in [`Startup::restored`], and the device checks them.
//!
//! A link is named by its handle: the TNC channel (hostmode) or the QSO number (FlexNet).
//!
//! The parts: [`frame`] packs commands and takes answers apart (sans-I/O), [`text`] reads the
//! TNC's texts (link status, monitor headers, paths), [`host`] is the poll loop over a [`Port`],
//! [`device`] adds the serial port and the thread.

pub mod device;
pub mod frame;
pub mod host;
pub mod text;

#[cfg(test)]
mod fake;

use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::{DeviceEvent, DeviceStatus};

pub use device::{HostmodeDevice, HostmodeParams};
pub use host::{Host, Port, Timeouts};

/// Bits of the monitor setting (`Config.Monitor`).
pub mod monitor {
    pub const STATUS: u32 = 2;
    pub const INFORMATION: u32 = 4;
    pub const INFORMATION_CONTENT: u32 = 8;
    pub const UNPROTO: u32 = 16;
    /// Show local events of the TNC (init answers, Pactor commands).
    pub const LOCAL: u32 = 64;
    pub const ENABLED: u32 = STATUS | INFORMATION | UNPROTO;
}

/// Sent to a station refused for lack of a free channel (after the remote prompt).
pub fn all_ports_busy() -> &'static str {
    i18n::tr!(i18n::hostmode::ALL_PORTS_BUSY)
}

/// A radio port of the device, offered for connects and UI frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioPort {
    /// "TNC3 Port 1", "PTC-II PACTOR"
    pub name: String,
    /// The port number put before the path ("1:DB0ABC"); -1 when the TNC has only one.
    /// 255 is the Pactor port of a PTC.
    pub handle: i32,
    /// Stored (UI channel, connect history): "HM31".
    pub id: String,
}

/// Why a link ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// DISCONNECTED fm, LINK RESET
    Normal,
    /// BUSY fm
    Busy,
    /// LINK FAILURE, or the TNC no longer has the link
    LinkFailure,
}

/// Why a connect failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectError {
    /// Every own call is connected to the station already.
    NoSsid,
    /// "*** SIMULTANEOUS ..." (PTC: Pactor and packet at once)
    NotSimultaneous,
    /// The Pactor channel is busy.
    ChannelAlreadyConnected,
    /// All channels of the TNC are busy.
    NoFreeChannel,
    /// The TNC refused, the path is too long, or the device has ended.
    DeviceError,
    /// The request waited past its deadline (resync).
    Timeout,
}

/// How a link is ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscLevel {
    /// Disconnect after the data sent so far.
    End,
    /// Disconnect at once.
    Cancel,
    /// Forget the link at once; the device reports it disconnected right away.
    Kill,
}

/// How an incoming link is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Send `text` (e.g. remote prompt + [`all_ports_busy`] + CR), then disconnect.
    Busy { text: Vec<u8> },
    /// Disconnect without a word.
    Ignore,
}

/// Frame types of the monitor (`FT_I` .. `FT_UI`, numbered as in FlexNet).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameType {
    I = 1,
    Rr,
    Rnr,
    Rej,
    Sabm,
    Disc,
    Dm,
    Ua,
    Frmr,
    Ui,
}

impl FrameType {
    pub fn from_u8(v: u8) -> Option<FrameType> {
        use FrameType::*;
        [I, Rr, Rnr, Rej, Sabm, Disc, Dm, Ua, Frmr, Ui].get((v as usize).wrapping_sub(1)).copied()
    }
}

/// A monitored frame as the device describes it; the device number is added by paxcore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorFrame {
    pub port: u8,
    pub src: String,
    pub dest: String,
    /// "DB0ABC DB0XYZ*"
    pub digis: String,
    pub pid: u8,
    pub kind: FrameType,
    pub rx_seq: u8,
    pub tx_seq: u8,
    pub command: bool,
    pub poll_final: bool,
    pub dama: bool,
    /// Sent by this station (FlexNet only).
    pub sent: bool,
    pub text: Vec<u8>,
}

impl Default for MonitorFrame {
    fn default() -> Self {
        MonitorFrame {
            port: 0,
            src: String::new(),
            dest: String::new(),
            digis: String::new(),
            pid: 0,
            kind: FrameType::Ui,
            rx_seq: 0,
            tx_seq: 0,
            command: false,
            poll_final: false,
            dama: false,
            sent: false,
            text: Vec::new(),
        }
    }
}

/// State of a link for the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkStatus {
    /// Link state as the device numbers it: hostmode as TheFirmware (`ax25::State`: 0
    /// disconnected, 1 link setup, 4 information transfer, ...), FlexNet `l2_state & 0x3F`.
    pub state: u8,
    /// What Paxon's status bar shows: for hostmode [`state_bits`], for
    /// FlexNet the kernel's state.
    pub ax25_state: u8,
    /// Frames not yet sent or not yet acknowledged, the device's queue included.
    pub unack: usize,
    pub tries: u32,
    pub max_frame: Option<u32>,
    /// FRACK in seconds.
    pub frack: Option<u32>,
    /// The device is tearing the link down (FlexNet state 4): the connection shows
    /// "disconnecting". Hostmode TNCs do not report it; there the status changes when the
    /// disconnect command goes out.
    pub disconnecting: bool,
}

/// The status bar value of a TheFirmware link state: 3 frame reject, 6 REJ sent, 7 waiting
/// for acknowledgement, plus 8 own side busy and 16 other side busy.
pub fn state_bits(s: u8) -> u8 {
    let mut q = match s {
        2 => 3,
        5 | 13 | 14 | 15 => 6,
        6 | 10 | 11 | 12 => 7,
        _ => 0,
    };
    if matches!(s, 7 | 9 | 10 | 12 | 13 | 15) {
        q |= 0x08;
    }
    if matches!(s, 8 | 9 | 11 | 12 | 14 | 15) {
        q |= 0x10;
    }
    q
}

/// A link that was up when Paxon ended, handed back at the next start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredLink {
    pub handle: u16,
    /// The other station and the digipeaters ("DB0ABC DB0XYZ").
    pub path: String,
    pub my_call: String,
}

/// What the device needs besides its parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Startup {
    /// Bits of [`monitor`].
    pub monitor: u32,
    /// The own calls, each with the SSIDs in use ("DL1XYZ", "DL1XYZ-1"), see
    /// [`HostmodeCommand::OwnCalls`].
    pub own_calls: Vec<Vec<String>>,
    pub restored: Vec<RestoredLink>,
}

/// What paxcore asks of a link device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostmodeCommand {
    /// Connects to `path` ("DB0ABC DB0XYZ") on radio port `port` ([`RadioPort::handle`]).
    /// `my_calls` are tried in turn while the TNC says the station is connected already; the
    /// answer is [`HostmodeEvent::ConnectResult`] with the same `request`. A request still
    /// waiting at `deadline` fails with [`ConnectError::Timeout`].
    Connect {
        request: u32,
        port: i32,
        path: String,
        my_calls: Vec<String>,
        deadline: Instant,
    },
    /// Takes an incoming link ([`HostmodeEvent::Incoming`]).
    Accept {
        handle: u16,
    },
    /// Refuses an incoming link.
    Refuse {
        handle: u16,
        how: Refusal,
    },
    Disconnect {
        handle: u16,
        level: DiscLevel,
    },
    /// Data for a link; split into frames of at most 256 bytes.
    Send {
        handle: u16,
        data: Vec<u8>,
    },
    /// A UI frame from `my_call` to `dest` ("CQ DB0XYZ") on radio port `port`.
    SendUi {
        port: i32,
        dest: String,
        my_call: String,
        text: Vec<u8>,
    },
    /// The own calls changed. Each inner list is one call with its SSIDs; the TNC channels
    /// get them in turn: the first SSID of every call, then the second, ...
    OwnCalls(Vec<Vec<String>>),
    /// The monitor setting changed (bits of [`monitor`]).
    Monitor(u32),
    /// New init commands for the TNC (hostmode); sent at once.
    InitCommands(Vec<String>),
    /// New deinit commands for the TNC (hostmode), sent when the device ends.
    DeinitCommands(Vec<String>),
    /// Pactor: break in ("%I") or change over ("%O") on the link.
    PactorBreakIn {
        handle: u16,
    },
    PactorChangeOver {
        handle: u16,
    },
}

/// What a link device reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostmodeEvent {
    /// Status, Opened, Debug, Closed as with every device.
    Device(DeviceEvent),
    /// The device is initialised: its radio ports (replacing earlier ones).
    Info {
        /// "TNC2", "TNC3", "PTC-II", "Hostmode", "PC/FlexNet"
        device_name: String,
        /// What the TNC or kernel says about itself.
        version: String,
        ports: Vec<RadioPort>,
        /// The Pactor channel of a PTC; links on it are Pactor links.
        pactor_channel: Option<u16>,
    },
    /// Answer to [`HostmodeCommand::Connect`]: the handle of the new link and the own call
    /// used. The link is being set up; [`HostmodeEvent::Connected`] follows.
    ConnectResult { request: u32, result: Result<(u16, String), ConnectError> },
    /// An outgoing link is up. `path` is what the TNC reports ("CONNECTED to").
    Connected { handle: u16, path: String },
    /// A link paxcore does not know yet: a station connected to us, or the device found a link
    /// on the TNC. Answer with [`HostmodeCommand::Accept`] or [`HostmodeCommand::Refuse`].
    /// `connect_text`: send the connect text (false for a link found while polling).
    Incoming { handle: u16, path: String, my_call: String, connect_text: bool },
    /// A link has ended. `path` is set when the TNC names the station.
    Disconnected { handle: u16, reason: Reason, path: Option<String> },
    /// "FRAME REJECT": shown in the channel.
    FrameReject { handle: u16, text: String },
    /// Received data.
    Data { handle: u16, data: Vec<u8> },
    /// All data received so far has been delivered (once per link): remote commands may run.
    ReceiveIdle { handle: u16 },
    /// The link status changed.
    LinkStatus { handle: u16, status: LinkStatus },
    /// A monitored frame.
    Monitor(MonitorFrame),
    /// Local monitor text ("[TNC COM3, 38400: Init]" and the answers), with
    /// [`monitor::LOCAL`].
    LocalMonitor { title: String, text: String },
}

/// An event together with the device that sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostmodeMessage {
    pub device: u32,
    pub event: HostmodeEvent,
}

/// Where a link device sends its events. A function, so that paxcore can put them into the
/// channel it reads anyway.
pub struct HostmodeSink(Box<dyn Fn(HostmodeEvent) -> bool + Send>);

impl HostmodeSink {
    /// `f` returns false when nobody listens any more.
    pub fn new(f: impl Fn(HostmodeEvent) -> bool + Send + 'static) -> Self {
        HostmodeSink(Box::new(f))
    }

    /// Sends the events of device `device` to `tx`.
    pub fn channel(device: u32, tx: Sender<HostmodeMessage>) -> Self {
        Self::new(move |event| tx.send(HostmodeMessage { device, event }).is_ok())
    }

    pub fn send(&self, event: HostmodeEvent) -> bool {
        (self.0)(event)
    }

    pub fn device(&self, event: DeviceEvent) -> bool {
        self.send(HostmodeEvent::Device(event))
    }

    pub fn status(&self, status: DeviceStatus, text: impl Into<String>) -> bool {
        self.device(DeviceEvent::Status { status, text: text.into() })
    }

    pub fn debug(&self, text: impl Into<String>) -> bool {
        self.device(DeviceEvent::Debug(text.into()))
    }
}

/// A running link device (hostmode, FlexNet). Dropping it closes it without keeping links.
pub trait LinkDevice: Send {
    /// Hands a command to the device thread. False when the thread has ended.
    fn command(&self, command: HostmodeCommand) -> bool;
    /// Ends the device thread and waits for it. With `keep_links` (Paxon ends) the links stay
    /// up in the TNC or kernel and are not reported; otherwise they are disconnected and
    /// reported. The last event is [`DeviceEvent::Closed`].
    fn close(&mut self, keep_links: bool);
}

/// The own calls in the order the TNC channels get them: the first SSID of every call, then
/// the second, ...
pub fn interleave_calls(calls: &[Vec<String>]) -> Vec<String> {
    let mut out = Vec::new();
    let longest = calls.iter().map(Vec::len).max().unwrap_or(0);
    for q in 0..longest {
        for c in calls {
            if let Some(s) = c.get(q) {
                out.push(s.clone());
            }
        }
    }
    out
}

/// Bytes as Latin-1 text (the TNC's texts); text as Latin-1 bytes for the TNC, other
/// characters become '?'. Shared with the FlexNet kernel interface.
pub use flexnet_api::{latin1, to_latin1};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_interleaved() {
        let calls =
            vec![vec!["DL1XYZ".to_string(), "DL1XYZ-1".to_string()], vec!["DB0ABC".to_string()]];
        assert_eq!(interleave_calls(&calls), ["DL1XYZ", "DB0ABC", "DL1XYZ-1"]);
        assert!(interleave_calls(&[]).is_empty());
    }

    #[test]
    fn status_bar_bits() {
        assert_eq!(state_bits(4), 0);
        assert_eq!(state_bits(2), 3);
        assert_eq!(state_bits(12), 7 | 8 | 16);
        assert_eq!(state_bits(13), 6 | 8);
        assert_eq!(state_bits(8), 16);
    }

    #[test]
    fn frame_types() {
        assert_eq!(FrameType::from_u8(1), Some(FrameType::I));
        assert_eq!(FrameType::from_u8(10), Some(FrameType::Ui));
        assert_eq!(FrameType::from_u8(0), None);
        assert_eq!(FrameType::from_u8(11), None);
    }

    #[test]
    fn latin1_round_trip() {
        assert_eq!(latin1(&[0x41, 0xE4]), "Aä");
        assert_eq!(to_latin1("Aä€"), [0x41, 0xE4, b'?']);
    }
}
