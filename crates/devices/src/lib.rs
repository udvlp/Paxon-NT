//! Devices that carry AX.25: AXUDP, AXIP, IPKISS (a TNC on the network), KISS, 6PACK and SRP TNCs, the TNC7multi, the PR430 transceiver, the
//! AATiS USB modems, AGWPE servers and the soundmodem (frames), hostmode TNCs and FlexNet (links, layer 2 in the
//! TNC or the FlexNet kernel).
//!
//! Every device runs its I/O in threads of its own. It talks to the rest of the program only
//! through channels: frames to send go in through [`Device::send`], received frames and status
//! changes come out as [`DeviceEvent`]s on the channel given when the device is opened. Frames
//! are AX.25 without flags and FCS, as layer 2 (crate `ax25`) builds and reads them.
//!
//! The protocol logic is kept apart from the I/O (sans-I/O): [`fcs`], [`axudp`], [`axip`], [`ipkiss`],
//! [`kiss`], [`sixpack`], [`srp`], [`tnc7multi`], [`pr430`], [`aatis`] and [`agwpe`] take bytes and time and return bytes,
//! so they can be tested without sockets, serial ports or USB. [`axudp::AxudpDevice`] (for AXIP
//! and IPKISS too) and [`tnc::TncDevice`] add the threads.

pub mod aatis;
pub mod addon;
pub mod agwpe;
mod air;
pub mod axip;
pub mod axudp;
pub mod civ;
mod error;
pub mod fcs;
pub mod flexnet;
pub mod hostmode;
pub mod ipkiss;
pub mod kiss;
pub mod launch;
pub mod line;
pub mod link;
#[cfg(target_family = "wasm")]
mod no_hid;
#[cfg(test)]
#[path = "../tests/ports/mod.rs"]
mod ports;
pub mod pr430;
pub mod ptt;
mod queue;
pub mod shutdown;
pub mod sixpack;
mod sound;
pub mod soundmodem;
pub mod srp;
mod status;
pub mod telnet;
pub mod tnc;
pub mod tnc7multi;
pub mod trace;
mod transmitter;

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

pub use error::{OpenError, StreamError, is_gone};
pub use status::{AgwpeFault, Detail, DeviceStatus, FlexFault, FlexStart, ResyncStep, StreamFault};

/// How long a serial device whose port has gone ([`is_gone`]) or takes nothing waits before it
/// opens the port again (hostmode, KISS, 6PACK, SRP, TNC7multi, PR430, AATiS).
pub const REOPEN_INTERVAL: Duration = Duration::from_secs(5);

/// How long links kept at the last end of the program wait for a port that is not there at the
/// start: long enough for a system that has just started, and not longer than the other station
/// goes without a sign of life before it asks for one.
pub const RESTORE_WAIT: Duration = Duration::from_secs(180);

/// Layer 2 parameters in the notation of TheFirmware, one per line, as Paxon stores them.
/// Layer 2 reads them; the devices only keep them.
pub const DEFAULT_AX25_PARAMS: &str =
    "O 7\r\nF 300\r\nN 10\r\n@T2 10\r\n@T3 18000\r\n@I 60\r\nR 0\r\nY 10\r\n@U 0\r\n@L 9000";

pub use paxtypes::{
    ChannelAccess, HeardFrame, KissChecksum, ModemLevel, ModemStage, ModemView, RadioSetting,
    RadioState, SignalStats, TestSignal, Waterfall,
};

/// What a device thread reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    /// New state and what goes with it ("Ready - host:port"); the program puts the detail
    /// into words.
    Status { status: DeviceStatus, detail: Detail },
    /// The transport is open. `radio_name` is shown, `radio_id` is stored (UI channel, connect
    /// history) and names what only one device can have (the local UDP port, the serial port, for AXIP
    /// and IPKISS the other station).
    Opened { radio_name: String, radio_id: String },
    /// A received frame (AX.25 without FCS).
    Frame(Vec<u8>),
    /// The device holds frames handed over until the channel is free (true), or they have gone
    /// out (false); only from devices that do the channel access here.
    Waiting(bool),
    /// The TNC tells of each frame when it has gone out (KISS with ACKMODE).
    FramesOut(FramesOut),
    /// How the soundmodem receives, some times a second while it runs.
    Signal(SignalStats),
    /// The spectrum of the soundmodem's recording: the lines since the last ones.
    Waterfall(Waterfall),
    /// How the transceiver stands, when that has changed (PR430).
    Radio(RadioState),
    /// How the last [`DeviceEvent::Frame`] came in at the station that has passed it on (AXUDP
    /// version 2).
    Heard(HeardFrame),
    /// The station has logged in at the address it sends from, or is logged in no more (the user
    /// access over AXUDP). Before the first frame this holds for.
    Login { call: ax25::Callsign, on: bool },
    /// A note for the debug log.
    Debug(String),
    /// The device thread has ended; no more events follow.
    Closed,
}

/// What a TNC tells of the frames handed over ([`DeviceEvent::FramesOut`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramesOut {
    /// It tells from now on; it has none at this moment.
    Begin,
    /// So many more have gone out, in their order (or got lost on the way).
    Sent(usize),
    /// It tells no more.
    End,
}

/// An event together with the device that sent it, so that one channel can serve all devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMessage {
    pub device: u32,
    pub event: DeviceEvent,
}

/// Where a device thread sends its events: a function that takes each event in the thread
/// that reports it and says whether anybody still listens.
#[derive(Clone)]
pub struct EventSink(Arc<dyn Fn(DeviceEvent) -> bool + Send + Sync>);

impl std::fmt::Debug for EventSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EventSink")
    }
}

impl EventSink {
    /// The events as `DeviceMessage`s of `device` into a channel.
    pub fn new(device: u32, tx: Sender<DeviceMessage>) -> Self {
        EventSink::from_fn(move |event| tx.send(DeviceMessage { device, event }).is_ok())
    }

    /// The events to `f`; it returns false when nobody listens any more.
    pub fn from_fn(f: impl Fn(DeviceEvent) -> bool + Send + Sync + 'static) -> Self {
        EventSink(Arc::new(f))
    }

    /// Sends an event; false when nobody listens any more.
    pub fn send(&self, event: DeviceEvent) -> bool {
        (self.0)(event)
    }

    pub fn status(&self, status: DeviceStatus, detail: Detail) -> bool {
        self.send(DeviceEvent::Status { status, detail })
    }

    /// The device thread `name` did not start ([`shutdown::Handle::spawn`]): `Error`, then
    /// `Closed`.
    pub(crate) fn not_started(&self, name: &str, e: &std::io::Error) {
        self.status(DeviceStatus::Error, not_started(name, e));
        self.send(DeviceEvent::Closed);
    }
}

/// The callsign of the station whose transmitter was heard with an AX.25 frame: the last
/// digipeater that has repeated it, else its source.
pub(crate) fn sender(frame: &[u8]) -> String {
    let heard = |f: ax25::Frame| f.via.iter().rev().find(|d| d.repeated).map_or(f.src, |d| d.call);
    match ax25::Frame::decode(frame).map(heard) {
        Some(c) if c.ssid() > 0 => format!("{}-{}", c.call(), c.ssid()),
        Some(c) => c.call().to_string(),
        None => String::new(),
    }
}

/// The detail of a device whose thread `name` did not start.
pub(crate) fn not_started(name: &str, e: &std::io::Error) -> Detail {
    Detail::OpenFailed { port: name.to_string(), error: e.to_string() }
}

/// A running device. Dropping it closes it as well.
pub trait Device: Send {
    /// Hands frames (AX.25 without FCS) to the device thread. False when the thread has ended.
    fn send(&self, frames: Vec<Vec<u8>>) -> bool;
    /// Ends the device threads and waits for them, within [`shutdown::CloseLimits`]; a thread
    /// that does not end in time is left running. The last event is [`DeviceEvent::Closed`].
    fn close(&mut self);
    /// A new keepalive time in s (0: none) for the running device; devices without one ignore
    /// it.
    fn set_keepalive(&self, _seconds: u32) {}
    /// Calibrates the TNC for `minutes` (6PACK, SRP); 0 starts no more calibrations. Devices
    /// without calibration ignore it.
    fn calibrate(&self, _minutes: u32) {}
    /// Sends a test signal for `seconds`; 0 ends it. Devices other than the soundmodem ignore
    /// it.
    fn test_signal(&self, _signal: TestSignal, _seconds: u32) {}
    /// A DAMA master controls the channel: what layer 2 hands over goes out at once, as the
    /// master expects the answer to its poll at once. Devices whose channel access Paxon does
    /// (AATiS, 6PACK, TNC7multi, PR430) send without looking at the DCD, as FlexNet does; KISS, IPKISS and SRP TNCs get
    /// persistence 255 and slot time 0 and keep their own DCD. False: the channel access as
    /// set again. Devices without channel access ignore it.
    fn set_dama(&self, _on: bool) {}
    /// What is set on the transceiver of the running device from now on, also after its port has
    /// been opened again (PR430); others ignore it.
    fn set_radio(&self, _radio: RadioSetting) {}
    /// The channel access of the running device from now on, also after its port has been opened
    /// again (the TNCs but AATiS, the soundmodem); others ignore it.
    fn set_access(&self, _access: ChannelAccess) {}
    /// The station has given the right password, or its callsign may no longer be logged in
    /// (the user access over AXUDP); others ignore it. [`DeviceEvent::Login`] tells what has become
    /// of it.
    fn set_login(&self, _call: ax25::Callsign, _on: bool) {}
}
