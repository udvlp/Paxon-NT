//! A transceiver that the settings of its device tune (PR430, UV-K5): what is set on it and what
//! it reports.

use serde::{Deserialize, Serialize};

/// What is set on the transceiver, in the numbers of its device's settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioSetting {
    /// Hz, receiving; 0 leaves it as the transceiver has it.
    pub frequency: u32,
    /// The frequency for sending minus the one for receiving, Hz.
    pub shift: i32,
    /// 0 unchanged, 1 FSK 9600 baud, 2 AFSK 1200 baud (reported also 3: FM).
    pub mode: u32,
    /// 0 unchanged, 1 low, 2 medium, 3 high.
    pub power: u32,
}

/// How a transceiver stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RadioState {
    /// What it is to have: what follows is about that.
    pub wanted: RadioSetting,
    /// It answers.
    pub here: bool,
    /// What it reports; what it has not reported is 0. It does not report its power: that is the
    /// one last set on it.
    pub reported: RadioSetting,
    /// It has what is wanted.
    pub settled: bool,
    /// It was told several times what is wanted and reports something else, or it cannot be told.
    pub refused: bool,
    /// The strength of what it receives, 0 to 63.
    pub s_meter: u8,
    /// It hears a signal.
    pub dcd: bool,
    /// It has frames that are not sent yet.
    pub sending: bool,
}
