//! When and how long a TNC keys its transmitter.

use serde::{Deserialize, Serialize};

/// The channel access of a TNC or soundmodem, as far as it takes another one while it runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelAccess {
    /// 10 ms
    pub tx_delay: u8,
    pub persistence: u8,
    /// 10 ms
    pub slot_time: u8,
    /// 10 ms
    pub tx_tail: u8,
    pub full_duplex: bool,
    /// The TNC is told these values (KISS); otherwise it keeps its own.
    pub send_params: bool,
    /// The transmit level of a soundmodem in percent of full scale.
    pub level: u8,
    /// dB by which the soundmodem sends 2200 Hz louder than 1200 Hz at 1200 baud.
    pub emphasis: i8,
}
