//! Devices that carry AX.25: AXUDP, KISS and 6PACK TNCs (frames), hostmode TNCs and FlexNet
//! (links, layer 2 in the TNC or the FlexNet kernel).
//!
//! Every device runs its I/O in threads of its own. It talks to the rest of the program only
//! through channels: frames to send go in through [`Device::send`], received frames and status
//! changes come out as [`DeviceEvent`]s on the channel given when the device is opened. Frames
//! are AX.25 without flags and FCS, as layer 2 (crate `ax25`) builds and reads them.
//!
//! The protocol logic is kept apart from the I/O (sans-I/O): [`fcs`], [`axudp`], [`kiss`] and
//! [`sixpack`] take bytes and time and return bytes, so they can be tested without sockets or
//! serial ports. [`axudp::AxudpDevice`] and [`tnc::TncDevice`] add the threads.

pub mod axudp;
mod error;
pub mod fcs;
pub mod flexnet;
pub mod hostmode;
pub mod kiss;
pub mod shutdown;
pub mod sixpack;
pub mod tnc;

use std::sync::mpsc::Sender;

pub use error::{OpenError, StreamError};

/// State of a device, as the device list shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceStatus {
    Ready,
    Init,
    Error,
    Inactive,
}

impl DeviceStatus {
    /// The text Paxon shows, in the language set.
    pub fn text(self) -> &'static str {
        i18n::tr!(match self {
            DeviceStatus::Ready => i18n::device::STATUS_READY,
            DeviceStatus::Init => i18n::device::STATUS_INIT,
            DeviceStatus::Error => i18n::device::STATUS_ERROR,
            DeviceStatus::Inactive => i18n::device::STATUS_INACTIVE,
        })
    }
}

/// What a device thread reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    /// New state; `text` is the detail after the state ("Bereit - host:port").
    Status { status: DeviceStatus, text: String },
    /// The transport is open. `radio_name` is shown, `radio_id` is stored (UI channel, connect
    /// history) and names what only one device can have (the local UDP port, the serial port).
    Opened { radio_name: String, radio_id: String },
    /// A received frame (AX.25 without FCS).
    Frame(Vec<u8>),
    /// A note for the debug log.
    Debug(String),
    /// The device thread has ended; no more events follow.
    Closed,
}

/// An event together with the device that sent it, so that one channel can serve all devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceMessage {
    pub device: u32,
    pub event: DeviceEvent,
}

/// Where a device thread sends its events.
#[derive(Debug, Clone)]
pub struct EventSink {
    device: u32,
    tx: Sender<DeviceMessage>,
}

impl EventSink {
    pub fn new(device: u32, tx: Sender<DeviceMessage>) -> Self {
        EventSink { device, tx }
    }

    /// Sends an event; false when nobody listens any more.
    pub fn send(&self, event: DeviceEvent) -> bool {
        self.tx.send(DeviceMessage { device: self.device, event }).is_ok()
    }

    pub fn status(&self, status: DeviceStatus, text: impl Into<String>) -> bool {
        self.send(DeviceEvent::Status { status, text: text.into() })
    }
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
}
