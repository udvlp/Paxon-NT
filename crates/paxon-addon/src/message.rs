//! The messages over the pipes, and how they are written.
//!
//! A unit is its length as a `u32`, little endian, a byte with its kind and its content: a
//! message in CBOR, or samples as `f32`, little endian. Messages an older side does not know
//! come as `Unknown` and are passed over, unknown fields too; new fields have a default.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};

use paxtypes::{ModemView, SignalStats};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The longest unit: two minutes of samples and some room.
const MAX_UNIT: usize = 24 << 20;
const MESSAGE: u8 = 0;
const SAMPLES: u8 = 1;

/// Bits of [`ToAddon::Hello::monitor`] and [`ToAddon::Monitor`]: what the core wants to be told
/// for its monitor.
pub mod monitor {
    /// The frames that set up and end links ([`FromAddon::Monitor`](super::FromAddon::Monitor)).
    pub const STATUS: u32 = 2;
    /// Those with data.
    pub const INFORMATION: u32 = 4;
    /// With the data in them.
    pub const INFORMATION_CONTENT: u32 = 8;
    /// UI frames.
    pub const UNPROTO: u32 = 16;
    /// [`FromAddon::Local`](super::FromAddon::Local).
    pub const LOCAL: u32 = 64;
}

/// What the core says. Requests carry a number that the answer hands back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToAddon {
    /// The first message; the answer is [`FromAddon::Hello`].
    Hello {
        /// [`crate::VERSION`] of the core.
        version: u32,
        /// The values of the settings of the description.
        settings: BTreeMap<String, String>,
        /// Bits of [`monitor`].
        monitor: u32,
        /// The own calls with their SSIDs, those the modem answers to.
        calls: Vec<String>,
    },
    /// The sound card is open: samples follow.
    Open,
    /// The sound card has gone, and the link with it. Until [`ToAddon::Open`] nothing can be
    /// done.
    Closed,
    /// The transmission has ended; the samples recorded until then have been handed over. The
    /// answer is [`FromAddon::Heard`] as for samples.
    Sent,
    /// Other modems on the same transceiver: one hears a station, one sends. Meanwhile nothing
    /// new begins.
    Others { hear: bool, send: bool },
    /// Calls a station; the answer is [`FromAddon::ConnectResult`].
    Connect {
        request: u32,
        /// The station and the digipeaters.
        path: String,
        my_call: String,
    },
    /// Takes a link ([`FromAddon::Incoming`]).
    Accept { handle: u16 },
    /// Does not take it: `text` is sent, then it is ended; without a text at once. Nothing more
    /// is told of the link.
    Refuse {
        handle: u16,
        #[serde(default, with = "serde_bytes")]
        text: Vec<u8>,
    },
    /// Ends a link; the answer is [`FromAddon::Disconnected`].
    Disconnect { handle: u16, how: Ending },
    /// Data for a link.
    Send {
        handle: u16,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    /// Nobody takes the data of the link now: it is kept, or it is taken again.
    Hold { handle: u16, on: bool },
    /// A frame to everybody, once the channel is free.
    SendUi {
        /// The station and the digipeaters.
        path: String,
        my_call: String,
        #[serde(with = "serde_bytes")]
        text: Vec<u8>,
    },
    /// The own calls have changed.
    Calls { calls: Vec<String> },
    /// Bits of [`monitor`].
    Monitor { flags: u32 },
    /// Asks a station whether it hears this one; the answer is [`FromAddon::Pinged`]. One that
    /// still waits for the channel after `within` milliseconds is not sent any more.
    Ping { request: u32, my_call: String, path: String, within: u32 },
    /// Asks how the modem stands; the answer is [`FromAddon::View`].
    View { request: u32 },
    /// The device closes: links are ended, then follows [`FromAddon::Finished`].
    Finish,
    #[serde(other)]
    Unknown,
}

/// How a link is ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ending {
    /// After the data handed over so far.
    AfterData,
    /// At once, but the other side is told.
    Now,
    /// Without a word.
    Forget,
}

/// What the extension says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum FromAddon {
    /// The answer to [`ToAddon::Hello`].
    Hello {
        /// [`crate::VERSION`] of the extension.
        version: u32,
        /// Stands in the status of the device behind the sound card, the bandwidth for example.
        #[serde(default)]
        text: String,
        /// Why it cannot work, instead of doing so.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// What was handed over is worked off: one for each unit of samples and each
    /// [`ToAddon::Sent`], after what followed from it. The core waits a moment for it, and takes
    /// a program for dead that does not answer any more.
    Heard,
    /// The channel, whenever that changes: `busy`, somebody is on the air; `free`, there is no
    /// link either and nobody else has one, so that something else can be sent.
    Channel { busy: bool, free: bool },
    /// Answer to [`ToAddon::Connect`]; the link is being set up.
    ConnectResult {
        request: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handle: Option<u16>,
        /// There is a link already; else the path cannot be called.
        #[serde(default)]
        busy: bool,
    },
    /// The link called is up.
    Connected { handle: u16, path: String },
    /// A station has connected; the answer is [`ToAddon::Accept`] or [`ToAddon::Refuse`].
    Incoming { handle: u16, path: String, my_call: String },
    /// A link has ended.
    Disconnected { handle: u16, why: End },
    /// Received data.
    Data {
        handle: u16,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    /// How a link stands: when that has changed, and after each [`ToAddon::Send`].
    Link {
        handle: u16,
        up: bool,
        /// Its end is under way.
        ending: bool,
        /// Bytes not with the other side yet, and how many of them it wants at hand.
        waiting: u32,
        wanted: u32,
    },
    /// Whether the station has answered; None: it could not be asked.
    Pinged {
        request: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answered: Option<bool>,
    },
    /// Answer to [`ToAddon::View`].
    View { request: u32, view: Box<ModemView> },
    /// How the modem receives, some times a second.
    Signal { signal: SignalStats },
    /// A frame for the monitor.
    Monitor { frame: Frame },
    /// A line for the local monitor.
    Local { text: String },
    /// Answer to [`ToAddon::Finish`]: nothing is left to be sent.
    Finished,
    #[serde(other)]
    Unknown,
}

/// Why a link ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// One of the two sides wanted it.
    Normal,
    /// The other station does not take the call.
    Busy,
    /// It is not heard any more, or has not answered.
    Failure,
}

/// The frames of the monitor, named as those of AX.25.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameKind {
    /// The call of a station, its answer and the end.
    Sabm,
    Ua,
    Disc,
    /// Data.
    I,
    #[default]
    Ui,
    /// A ping.
    Test,
}

/// A frame for the monitor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub source: String,
    pub target: String,
    /// "DB0ABC DB0XYZ*": the star after the last one that has passed it on.
    pub via: String,
    pub kind: FrameKind,
    pub pid: u8,
    /// Sent by this station.
    pub sent: bool,
    #[serde(with = "serde_bytes")]
    pub text: Vec<u8>,
}

/// What goes over a pipe.
#[derive(Debug, Clone, PartialEq)]
pub enum Unit<M> {
    Message(M),
    Samples(Vec<f32>),
}

fn invalid(e: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

impl<M: Serialize> Unit<M> {
    /// As it goes over the pipe.
    pub fn to_bytes(&self) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; 4];
        match self {
            Unit::Message(m) => {
                bytes.push(MESSAGE);
                ciborium::into_writer(m, &mut bytes).map_err(invalid)?;
            }
            Unit::Samples(samples) => {
                bytes.reserve(1 + samples.len() * 4);
                bytes.push(SAMPLES);
                bytes.extend(samples.iter().flat_map(|x| x.to_le_bytes()));
            }
        }
        let length = bytes.len() - 4;
        if length > MAX_UNIT {
            return Err(invalid("too long"));
        }
        bytes[..4].copy_from_slice(&(length as u32).to_le_bytes());
        Ok(bytes)
    }

    pub fn write(&self, to: &mut impl Write) -> io::Result<()> {
        to.write_all(&self.to_bytes()?)?;
        to.flush()
    }
}

impl<M: DeserializeOwned> Unit<M> {
    /// The next unit; None: the other side has ended.
    pub fn read(from: &mut impl Read) -> io::Result<Option<Unit<M>>> {
        let mut length = [0; 4];
        match from.read_exact(&mut length) {
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            r => r?,
        }
        let length = u32::from_le_bytes(length) as usize;
        if length == 0 || length > MAX_UNIT {
            return Err(invalid(format!("a unit of {length} bytes")));
        }
        // (not made as long as announced before it has come)
        let mut bytes = Vec::new();
        if from.take(length as u64).read_to_end(&mut bytes)? < length {
            return Ok(None);
        }
        let content = &bytes[1..];
        match bytes[0] {
            MESSAGE => ciborium::from_reader(content).map(Unit::Message).map(Some).map_err(invalid),
            SAMPLES => {
                let (samples, rest) = content.as_chunks::<4>();
                if !rest.is_empty() {
                    return Err(invalid("a part of a sample"));
                }
                let samples = samples.iter().map(|b| f32::from_le_bytes(*b)).collect();
                Ok(Some(Unit::Samples(samples)))
            }
            kind => Err(invalid(format!("a unit of kind {kind}"))),
        }
    }
}
