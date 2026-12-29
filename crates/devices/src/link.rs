//! What link devices (hostmode TNCs, FlexNet, extensions) and paxcore say to each
//! other: the commands ([`LinkCommand`]), the events ([`LinkEvent`]) and the types that go with them. Layer 2 of
//! such a device runs in the TNC or the FlexNet kernel; paxcore sees links, not frames (see
//! [`crate::hostmode`] for how it uses them).

use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::{DeviceEvent, DeviceStatus};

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

/// A radio port of a link device as connects and UI frames name it. On the wire the number
/// of the Delphi version: the port's, -1 for [`RadioId::Only`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(into = "i32", try_from = "i32")]
pub enum RadioId {
    /// The TNC has one radio port: the path goes without a number.
    Only,
    /// The port number put before the path ("1:DB0ABC"); FlexNet's channel.
    Port(u8),
}

impl RadioId {
    /// The Pactor port of a PTC.
    pub const PACTOR: RadioId = RadioId::Port(255);

    /// The port's number; none for [`RadioId::Only`].
    pub fn number(self) -> Option<u8> {
        match self {
            RadioId::Only => None,
            RadioId::Port(n) => Some(n),
        }
    }
}

impl From<RadioId> for i32 {
    fn from(r: RadioId) -> i32 {
        r.number().map_or(-1, i32::from)
    }
}

impl TryFrom<i32> for RadioId {
    type Error = String;

    fn try_from(n: i32) -> Result<RadioId, String> {
        match n {
            -1 => Ok(RadioId::Only),
            _ => u8::try_from(n).map(RadioId::Port).map_err(|_| format!("no radio port {n}")),
        }
    }
}

/// A radio port of the device, offered for connects and UI frames.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RadioPort {
    /// "TNC3 Port 1", "PTC-II PACTOR"
    pub name: String,
    pub handle: RadioId,
    /// Stored (UI channel, connect history): "HM31".
    pub id: String,
}

/// Why a link ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
    /// Send `text` (e.g. remote prompt + "all channels are busy" + CR), then disconnect.
    Busy { text: Vec<u8> },
    /// Disconnect without a word.
    Ignore,
}

/// Frame types of the monitor (`FT_I` .. `FT_UI`, numbered as in FlexNet; the frames of AX.25
/// 2.2 after them, which only the own layer 2 reports).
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
    Sabme,
    Srej,
    Xid,
    Test,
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
    /// What Paxon's status bar shows: for hostmode [`crate::hostmode::state_bits`], for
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
    /// So many frames the device takes before the first of them has gone out; None: as few as
    /// a link with the frames of AX.25 needs.
    pub window: Option<usize>,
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
    /// [`LinkCommand::OwnCalls`].
    pub own_calls: Vec<Vec<String>>,
    pub restored: Vec<RestoredLink>,
}

/// What paxcore asks of a link device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkCommand {
    /// Connects to `path` ("DB0ABC DB0XYZ") on radio port `port` ([`RadioPort::handle`]).
    /// `my_calls` are tried in turn while the TNC says the station is connected already; the
    /// answer is [`LinkEvent::ConnectResult`] with the same `request`. A request still
    /// waiting at `deadline` fails with [`ConnectError::Timeout`].
    Connect {
        request: u32,
        port: RadioId,
        path: String,
        my_calls: Vec<String>,
        deadline: Instant,
    },
    /// Takes an incoming link ([`LinkEvent::Incoming`]).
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
    /// Nobody takes the data of the link now (`on`): it is left in the device, which tells the
    /// other station once it has too much (RNR); or it is taken again.
    Hold {
        handle: u16,
        on: bool,
    },
    /// A UI frame from `my_call` to `dest` ("CQ DB0XYZ") on radio port `port`.
    SendUi {
        port: RadioId,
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
    /// Sends a tone for so many seconds, to set the transmit level by; 0 ends it. Only the
    /// extensions do.
    TestSignal(u32),
    /// Asks how the modem stands, for a window that shows it; the answer is
    /// [`LinkEvent::View`] with the same `request`. Only extensions do.
    View {
        request: u32,
    },
    /// Asks a station whether it hears this one, without a link; the answer is
    /// [`LinkEvent::Pinged`] with the same `request`. One that still waits for the channel after
    /// `deadline` is not sent any more. Only extensions that can do.
    Ping {
        request: u32,
        my_call: String,
        /// The station and the digipeaters.
        path: String,
        deadline: Instant,
    },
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
pub enum LinkEvent {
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
    /// Answer to [`LinkCommand::Connect`]: the handle of the new link and the own call
    /// used. The link is being set up; [`LinkEvent::Connected`] follows.
    ConnectResult { request: u32, result: Result<(u16, String), ConnectError> },
    /// An outgoing link is up. `path` is what the TNC reports ("CONNECTED to").
    Connected { handle: u16, path: String },
    /// A link paxcore does not know yet: a station connected to us, or the device found a link
    /// on the TNC. Answer with [`LinkCommand::Accept`] or [`LinkCommand::Refuse`].
    /// `connect_text`: send the connect text (false for a link found while polling). `radio`:
    /// the radio port it has come over, if the device tells.
    Incoming {
        handle: u16,
        path: String,
        my_call: String,
        connect_text: bool,
        radio: Option<RadioId>,
    },
    /// A link has ended. `path` is set when the TNC names the station.
    Disconnected { handle: u16, reason: Reason, path: Option<String> },
    /// "FRAME REJECT": shown in the channel.
    FrameReject { handle: u16, text: String },
    /// Received data.
    Data { handle: u16, data: Vec<u8> },
    /// All data received so far has been delivered (once per link): remote commands may run.
    ReceiveIdle { handle: u16 },
    /// Answer to [`LinkCommand::Ping`]: whether the station has answered.
    Pinged { request: u32, result: Result<bool, ConnectError> },
    /// Answer to [`LinkCommand::View`].
    View { request: u32, view: Box<crate::ModemView> },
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
pub struct LinkMessage {
    pub device: u32,
    pub event: LinkEvent,
}

/// Where a link device sends its events. A function, so that paxcore can put them into the
/// channel it reads anyway.
pub struct LinkSink(Box<dyn Fn(LinkEvent) -> bool + Send>);

impl LinkSink {
    /// `f` returns false when nobody listens any more.
    pub fn new(f: impl Fn(LinkEvent) -> bool + Send + 'static) -> Self {
        LinkSink(Box::new(f))
    }

    /// Sends the events of device `device` to `tx`.
    pub fn channel(device: u32, tx: Sender<LinkMessage>) -> Self {
        Self::new(move |event| tx.send(LinkMessage { device, event }).is_ok())
    }

    pub fn send(&self, event: LinkEvent) -> bool {
        (self.0)(event)
    }

    pub fn device(&self, event: DeviceEvent) -> bool {
        self.send(LinkEvent::Device(event))
    }

    pub fn status(&self, status: DeviceStatus, detail: crate::Detail) -> bool {
        self.device(DeviceEvent::Status { status, detail })
    }

    pub fn debug(&self, text: impl Into<String>) -> bool {
        self.device(DeviceEvent::Debug(text.into()))
    }
}

/// A running link device (hostmode, FlexNet, extensions). Dropping it closes it without keeping links.
pub trait LinkDevice: Send {
    /// Hands a command to the device thread. False when the thread has ended.
    fn command(&self, command: LinkCommand) -> bool;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_ids_are_the_numbers_of_before() {
        for (radio, n) in [(RadioId::Only, -1), (RadioId::Port(0), 0), (RadioId::PACTOR, 255)] {
            assert_eq!(i32::from(radio), n);
            assert_eq!(RadioId::try_from(n), Ok(radio));
        }
        assert!(RadioId::try_from(256).is_err());
        assert!(RadioId::try_from(-2).is_err());
    }

    #[test]
    fn calls_interleaved() {
        let calls =
            vec![vec!["DL1XYZ".to_string(), "DL1XYZ-1".to_string()], vec!["DB0ABC".to_string()]];
        assert_eq!(interleave_calls(&calls), ["DL1XYZ", "DB0ABC", "DL1XYZ-1"]);
        assert!(interleave_calls(&[]).is_empty());
    }

    #[test]
    fn frame_types() {
        assert_eq!(FrameType::from_u8(1), Some(FrameType::I));
        assert_eq!(FrameType::from_u8(10), Some(FrameType::Ui));
        assert_eq!(FrameType::from_u8(0), None);
        assert_eq!(FrameType::from_u8(11), None);
    }
}
