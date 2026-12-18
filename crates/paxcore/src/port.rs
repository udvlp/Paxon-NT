//! A port: something that carries raw AX.25 frames (without flags and FCS) to and from the
//! radio, such as an AXUDP socket or a KISS TNC.
//!
//! The core owns the port and calls it from one thread at a time. What the port receives it
//! hands to a [`PortSink`] from whatever thread it reads in; the sink wakes the core.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::Input;

/// Device status: the devices' states.
pub use devices::DeviceStatus;

/// The text of a device status in the program's language.
pub trait StatusText {
    /// The text of the status as Paxon shows it.
    fn text(self) -> &'static str;
}

impl StatusText for DeviceStatus {
    fn text(self) -> &'static str {
        i18n::tr!(match self {
            DeviceStatus::Ready => i18n::device::STATUS_READY,
            DeviceStatus::Init => i18n::device::STATUS_INIT,
            DeviceStatus::Error => i18n::device::STATUS_ERROR,
            DeviceStatus::Inactive => i18n::device::STATUS_INACTIVE,
        })
    }
}

/// What an opened port tells about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PortInfo {
    /// Shown in the connect dialog ("AXUDP host:10093", "AXUDP" and the name of a named device).
    pub name: String,
    /// Stored in settings (UI port, connect history); must stay the same when ports are added,
    /// removed or moved ("AXUDP10093").
    pub id: String,
    /// Text of the ready status ("host:10093").
    pub ready_text: String,
}

/// Why a port could not be opened or has failed; its text is the error status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PortError {
    /// The device reported an error with this text.
    Device(String),
    /// The device ended before it was open.
    Closed,
    /// The device is gone without a word.
    Lost,
}

impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PortError::Device(text) => text,
            PortError::Closed => DeviceStatus::Inactive.text(),
            PortError::Lost => DeviceStatus::Error.text(),
        })
    }
}

impl std::error::Error for PortError {}

/// A transport for AX.25 frames. `send`, `service` and `set_keepalive` run in the core thread
/// and must not block for long. `open` and `close` may wait for the device: the core has them
/// run in a thread of its own, one port after the other.
pub trait Port: Send {
    /// Opens the transport. Frames received later go to `sink`, from any thread.
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError>;

    /// Sends one frame (AX.25 without FCS).
    fn send(&mut self, frame: &[u8]);

    /// Sends the frames of one round of layer 2 together, oldest first: a device that does
    /// the channel access sends them in one transmission.
    fn send_all(&mut self, frames: Vec<Vec<u8>>) {
        for f in &frames {
            self.send(f);
        }
    }

    /// Work outside the frames (keepalive, channel access, keeping a TNC in step). Returns
    /// when it wants to be called again (None: not before the next frame or command); Err ends
    /// the port with this error.
    fn service(&mut self, _now: Instant) -> Result<Option<Duration>, PortError> {
        Ok(None)
    }

    /// Closes the transport; no frames go to the sink afterwards.
    fn close(&mut self);

    /// A new keepalive time in s (0: none) for the open transport (AXUDP); others ignore it.
    fn set_keepalive(&mut self, _seconds: u32) {}

    /// Calibrates the TNC for `minutes` (6PACK); 0 starts no more calibrations. Others ignore
    /// it.
    fn calibrate(&mut self, _minutes: u32) {}

    /// A DAMA master controls the channel: frames go out as soon as the channel is free
    /// (persistence 255); false: the channel access as set again. Ports without channel
    /// access ignore it.
    fn set_dama(&mut self, _on: bool) {}
}

/// Where a port puts what it receives. Cloneable and usable from any thread.
#[derive(Clone)]
pub struct PortSink {
    pub(crate) tx: Sender<Input>,
    pub(crate) port: u32,
    pub(crate) generation: u64,
}

impl PortSink {
    /// A received frame (AX.25 without FCS). False when the core has ended.
    pub fn frame(&self, frame: Vec<u8>) -> bool {
        self.put(Input::Frame {
            port: self.port,
            generation: self.generation,
            frame,
            by_other: false,
        })
    }

    /// A frame another program sent on the channel of the port (a Linux interface the kernel
    /// and other programs share): only monitored. False when the core has ended.
    pub fn sent_by_other(&self, frame: Vec<u8>) -> bool {
        self.put(Input::Frame {
            port: self.port,
            generation: self.generation,
            frame,
            by_other: true,
        })
    }

    /// The longest information field the transport carries (a Linux interface with a small
    /// MTU): layer 2 sends no longer I and UI fields. False when the core has ended.
    pub fn max_info(&self, n: usize) -> bool {
        self.put(Input::MaxInfo { port: self.port, generation: self.generation, n })
    }

    /// A change of the status the port wants to show (e.g. "Init" while a TNC starts).
    pub fn status(&self, status: DeviceStatus, text: &str) -> bool {
        self.put(Input::PortStatus {
            port: self.port,
            generation: self.generation,
            status,
            text: text.to_string(),
        })
    }

    /// The transport has failed: the core ends the port (links and connections) with this
    /// error status.
    pub fn fail(&self, text: &str) -> bool {
        self.put(Input::PortFailed {
            port: self.port,
            generation: self.generation,
            text: text.to_string(),
        })
    }

    /// The transport has gone (a serial port pulled) and opens itself again: the core ends the
    /// links of the port as failed, starts its layer 2 afresh and shows this error status;
    /// connects fail until the transport reports [`DeviceStatus::Ready`] again with
    /// [`Self::status`]. Reported again while the transport keeps trying, it only updates the
    /// status.
    pub fn lost(&self, text: &str) -> bool {
        self.put(Input::PortLost {
            port: self.port,
            generation: self.generation,
            text: text.to_string(),
        })
    }

    fn put(&self, input: Input) -> bool {
        self.tx.send(input).is_ok()
    }
}

/// One end of an in-memory link between two ports, for tests: what one end sends, the other
/// receives. Frames can be dropped to simulate a link that is down. A clone is the same end
/// (to open it again in another core).
#[derive(Clone)]
pub struct LoopbackPort {
    name: String,
    own: Arc<Mutex<Option<PortSink>>>,
    other: Arc<Mutex<Option<PortSink>>>,
    down: Arc<Mutex<bool>>,
    tap: Option<Sender<Vec<u8>>>,
}

/// Switches the frames of a loopback pair on and off (both directions).
#[derive(Clone)]
pub struct LoopbackSwitch(Arc<Mutex<bool>>);

impl LoopbackSwitch {
    /// Frames are dropped while `down`.
    pub fn set_down(&self, down: bool) {
        *self.0.lock().unwrap() = down;
    }
}

impl LoopbackPort {
    /// Two connected ends.
    pub fn pair(name_a: &str, name_b: &str) -> (LoopbackPort, LoopbackPort, LoopbackSwitch) {
        let a = Arc::new(Mutex::new(None));
        let b = Arc::new(Mutex::new(None));
        let down = Arc::new(Mutex::new(false));
        let pa = LoopbackPort {
            name: name_a.into(),
            own: a.clone(),
            other: b.clone(),
            down: down.clone(),
            tap: None,
        };
        let pb =
            LoopbackPort { name: name_b.into(), own: b, other: a, down: down.clone(), tap: None };
        (pa, pb, LoopbackSwitch(down))
    }

    /// Copies of the frames this end sends go to `tap` as well.
    pub fn with_tap(mut self, tap: Sender<Vec<u8>>) -> LoopbackPort {
        self.tap = Some(tap);
        self
    }
}

impl Port for LoopbackPort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        *self.own.lock().unwrap() = Some(sink);
        Ok(PortInfo {
            name: format!("Loopback {}", self.name),
            id: format!("LOOP{}", self.name),
            ready_text: self.name.clone(),
        })
    }

    fn send(&mut self, frame: &[u8]) {
        if let Some(t) = &self.tap {
            let _ = t.send(frame.to_vec());
        }
        if *self.down.lock().unwrap() {
            return;
        }
        // clone the sink: the other side's core must not be called under our lock
        let sink = self.other.lock().unwrap().clone();
        if let Some(s) = sink {
            s.frame(frame.to_vec());
        }
    }

    fn close(&mut self) {
        *self.own.lock().unwrap() = None;
    }
}
