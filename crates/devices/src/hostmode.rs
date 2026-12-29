//! Hostmode TNCs (WA8DED/TheFirmware hostmode: TNC2, TNC3, PTC-II) on a serial port.
//!
//! Unlike KISS and 6PACK, layer 2 runs in the TNC: the TNC connects, disconnects, retries and
//! acknowledges itself, Paxon only gives it commands ("C DB0ABC", "D") and data and polls it for
//! what happened. Such a device therefore reports links, not frames: [`LinkEvent`]s
//! (connected, disconnected, data, link status, monitored frames), and takes
//! [`LinkCommand`]s (connect, disconnect, send data). FlexNet ([`crate::flexnet`]) keeps
//! layer 2 outside Paxon as well and uses the same events and commands.
//!
//! # How paxcore uses a link device
//!
//! A port is either a frame port ([`crate::Device`]: AXUDP, KISS, 6PACK; frames go through the
//! `ax25` engine of paxcore) or a link port ([`LinkDevice`]: hostmode, FlexNet; no engine, the
//! device is the engine). For a link port paxcore
//! - offers the radio ports of [`LinkEvent::Info`] in the connect dialog,
//! - sends [`LinkCommand::Connect`] with its own request number and the own calls to try
//!   (the SSID iterator stays in paxcore); [`LinkEvent::ConnectResult`] gives the handle of
//!   the link, [`LinkEvent::Connected`] follows once the other station has answered,
//! - answers every [`LinkEvent::Incoming`] with [`LinkCommand::Accept`] or
//!   [`LinkCommand::Refuse`] (free channel, incoming connects allowed),
//! - sends the data of a link with [`LinkCommand::Send`] and ends it with
//!   [`LinkCommand::Disconnect`],
//! - shows [`LinkEvent::LinkStatus`] in the status bar of the channel,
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

pub use device::{HostmodeDevice, HostmodeParams, ScsSettings};
pub use host::{Host, Port, Timeouts};

pub use crate::link::{
    ConnectError, DiscLevel, FrameType, LinkCommand, LinkDevice, LinkEvent, LinkSink, LinkStatus,
    MonitorFrame, RadioId, RadioPort, Reason, Refusal, RestoredLink, Startup, interleave_calls,
    monitor,
};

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

/// Bytes as Latin-1 text (the TNC's texts); text as Latin-1 bytes for the TNC, other
/// characters become '?'. Shared with the FlexNet kernel interface.
pub use flexnet_api::{latin1, to_latin1};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_bar_bits() {
        assert_eq!(state_bits(4), 0);
        assert_eq!(state_bits(2), 3);
        assert_eq!(state_bits(12), 7 | 8 | 16);
        assert_eq!(state_bits(13), 6 | 8);
        assert_eq!(state_bits(8), 16);
    }

    #[test]
    fn latin1_round_trip() {
        assert_eq!(latin1(&[0x41, 0xE4]), "Aä");
        assert_eq!(to_latin1("Aä€"), [0x41, 0xE4, b'?']);
    }
}
