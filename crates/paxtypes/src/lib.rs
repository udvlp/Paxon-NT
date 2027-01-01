//! Types that several crates share: the settings (`config`), the station database
//! (`stationdb`), the services and the core (`paxcore`), and through the core the protocol to
//! the windows. One type each, so that no crate has to translate between copies.
//!
//! The names in serialized form (settings, station database, protocol) are lower case (but
//! those of [`Charset`], which the protocol had first as they are in Rust); the
//! numbers the earlier Paxon (Delphi) stored are read and written by `number`/`from_number`.

mod access;
mod binary;
mod call;
mod charset;
mod kiss;
mod modem;
mod radio;
mod signal;
mod sound;
mod station;
mod text;
mod waterfall;

pub use access::ChannelAccess;
pub use binary::BinaryProtocol;
pub use call::{Callsign, NoCallsign, parse_ssid, strip_ssid};
pub use charset::Charset;
pub use kiss::KissChecksum;
pub use modem::{ModemLevel, ModemStage, ModemView};
pub use radio::{RadioSetting, RadioState};
pub use signal::{BitErrors, Calibration, HeardFrame, SignalStats, TestSignal};
pub use sound::{Announcement, DEFAULT_SOUNDS, Signal, SoundEvent, SoundEventInfo};
pub use station::{IncomingConnect, StationType};
pub use text::TextKind;
pub use waterfall::Waterfall;

#[cfg(test)]
mod tests;
