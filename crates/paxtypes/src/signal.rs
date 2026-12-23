//! How a modem at the sound card receives.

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
