//! What a modem at the sound card with links of its own (an extension) shows of itself.

use serde::{Deserialize, Serialize};

/// How far the link of the modem is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModemStage {
    /// The sound card or the PTT cannot be used.
    Closed,
    /// There is none.
    #[default]
    Free,
    /// The call waits until nobody is on the air.
    Waiting,
    Calling,
    Linked,
    Ending,
}

/// A level of the modem and its bits per second.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModemLevel {
    pub level: u8,
    pub rate: u32,
}

/// The modem at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModemView {
    pub stage: ModemStage,
    /// The bandwidth, as the modem names it.
    pub width: String,
    pub my_call: String,
    /// The other station and the digipeaters.
    pub path: String,
    /// The transmitter is on.
    pub sends: bool,
    /// Somebody else is on the air.
    pub hears: bool,
    /// The level of the last frames sent and heard; None: no frame yet.
    pub sent: Option<ModemLevel>,
    pub heard: Option<ModemLevel>,
    /// The signal to noise ratio of what was heard last, in dB (on HF in 2500 Hz).
    pub snr: Option<i8>,
    /// By how much the other station is too high, in Hz; None: the modem does not measure it.
    pub offset: Option<i16>,
    /// The peak of the recording in the last moment, as [`crate::SignalStats::level`].
    pub input: i8,
    pub clipped: bool,
    /// Bytes not with the other side yet.
    pub waiting: u32,
    /// What the link has brought, in bytes, and how long there is one, in seconds.
    pub bytes_sent: u64,
    pub bytes_heard: u64,
    pub seconds: u32,
    /// Frames heard since the device started, and those that could not be read.
    pub frames: u32,
    pub damaged: u32,
    /// The spectrum of the recording from 0 Hz to `top`, in steps of half a dB: 255 is the end
    /// of the sound card's range.
    pub top: u16,
    pub spectrum: Vec<u8>,
    /// The points of the last frame heard; those sent have a mean power of [`ModemView::ONE`]
    /// squared.
    pub points: Vec<[i8; 2]>,
}

impl ModemView {
    pub const ONE: f32 = 64.0;
}
