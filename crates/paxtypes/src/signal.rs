//! How a modem at the sound card receives, and what it sends to adjust the transceiver by.

use serde::{Deserialize, Serialize};

/// What the soundmodem hears, and what came of it since the device started.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalStats {
    /// The peak of the recording in the last moment, in dB below the end of the sound card's
    /// range: 0 at most, -99 for silence.
    pub level: i8,
    /// It was too strong for the sound card.
    pub clipped: bool,
    /// The modem hears a signal of its mode (DCD).
    pub dcd: bool,
    /// Frames received, the corrected ones included.
    pub frames: u32,
    /// Frames only FX.25 or IL2P got whole.
    pub corrected: u32,
    /// Frames damaged on the air: known by their addresses, but lost.
    pub damaged: u32,
    /// The last frame received.
    pub last: Option<HeardFrame>,
    /// The bit errors of the test signal ([`TestSignal::BitErrors`]) of another station that is
    /// or was last on the channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_errors: Option<BitErrors>,
}

/// The bit errors of a test signal received.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BitErrors {
    /// The bits since it came, and how many of them were wrong.
    pub bits: u32,
    pub errors: u32,
    /// Those of about the last second.
    pub last_bits: u32,
    pub last_errors: u32,
}

/// What the soundmodem sends without frames, to adjust the transceiver by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestSignal {
    /// The mark tone (AFSK).
    Mark,
    /// The space tone (AFSK).
    Space,
    /// Mark and space bit by bit; at 9600 baud a tone of 4800 Hz.
    Alternating,
    /// 9600 baud: a signal whose wrong bits the receiver counts ([`BitErrors`]).
    BitErrors,
}

/// How a device can be calibrated, for the window that offers it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Calibration {
    /// Its TNC calibrates by itself for a time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tnc: bool,
    /// The test signals it sends.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signals: Vec<TestSignal>,
}

impl Calibration {
    /// Whether it cannot be calibrated.
    pub fn is_none(&self) -> bool {
        !self.tnc && self.signals.is_empty()
    }
}

/// How a frame came in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeardFrame {
    /// The callsign of the station heard: the last digipeater, else the source.
    pub from: String,
    /// As [`SignalStats::level`], while it came.
    pub level: i8,
    pub clipped: bool,
    /// How clean its bits were, in percent.
    pub quality: u8,
    /// The bytes the error correction has corrected.
    pub corrected: u16,
}
