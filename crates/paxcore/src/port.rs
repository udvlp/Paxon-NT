//! A port: something that carries raw AX.25 frames (without flags and FCS) to and from the
//! radio, such as an AXUDP or AXIP socket or a KISS TNC.
//!
//! The core owns the port and calls it from one thread at a time. What the port receives it
//! hands to a [`PortSink`] from whatever thread it reads in; the sink wakes the core.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::api::{
    Calibration, ChannelAccess, HeardFrame, RadioSetting, RadioState, SignalStats, TestSignal,
    Waterfall,
};
use crate::core::Input;
use crate::ids::PortId;
use devices::FramesOut;

/// Device status: the devices' states.
pub use devices::DeviceStatus;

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
    /// The port of another Paxon: how the device there is calibrated (from 4.0.4060); of one's
    /// own devices the settings tell it.
    #[serde(default, skip_serializing_if = "Calibration::is_none")]
    pub calibration: Calibration,
}

impl PortInfo {
    /// The kind of the device and what it is called: "AXUDP", "host:10093". One that has no
    /// name is called by its kind.
    pub fn kind_and_name(&self) -> (&str, &str) {
        self.name.split_once(' ').unwrap_or((&self.name, &self.name))
    }

    /// Names the port in the settings of the node: its ID, for AXUDP the device's name after
    /// it, since devices on one UDP port have the same ID. (That of an AXIP port has the other
    /// station in it, which only one device can have.)
    pub fn node_id(&self) -> String {
        match self.name.strip_prefix("AXUDP ") {
            Some(name) if self.id.starts_with("AXUDP") => format!("{} {name}", self.id),
            _ => self.id.clone(),
        }
    }

    /// Which of the ports with the [`Self::node_id`]s `ids` the name `name` means: the one with
    /// this ID, else the only one that has it but for the name of the device after it, which may
    /// have changed.
    pub fn named(ids: &[String], name: &str) -> Option<usize> {
        if let Some(i) = ids.iter().position(|id| id == name) {
            return Some(i);
        }
        let bare = |id: &str| id.split(' ').next().unwrap_or_default().to_string();
        let axudp = |id: &str| id.starts_with("AXUDP") && bare(id) == bare(name);
        let mut same = (0..ids.len()).filter(|&i| axudp(&ids[i]));
        same.next().filter(|_| same.next().is_none())
    }

    /// Whether the port is in a list of the node's settings, by its [`Self::node_id`] or by its
    /// ID alone, which means all ports with it.
    pub fn is_in(&self, list: &[String]) -> bool {
        list.contains(&self.id) || list.contains(&self.node_id())
    }

    /// Whether the port is for the node with these settings alone, not for the program.
    pub fn is_node_only(&self, node: &config::NodeSettings) -> bool {
        self.is_in(&node.only_ports) && !self.is_in(&node.ports_off)
    }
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

impl PortError {
    /// What the port shows beside its error status: the device's text, nothing else.
    pub fn detail(&self) -> &str {
        match self {
            PortError::Device(text) => text,
            PortError::Closed | PortError::Lost => "",
        }
    }
}

/// For logs.
impl std::fmt::Display for PortError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PortError::Device(text) => text,
            PortError::Closed => "the device ended before it was open",
            PortError::Lost => "the device is gone",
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

    /// A new keepalive time in s (0: none) for the open transport (AXUDP, AXIP); others ignore
    /// it.
    fn set_keepalive(&mut self, _seconds: u32) {}

    /// Calibrates the TNC for `minutes` (6PACK); 0 starts no more calibrations. Others ignore
    /// it.
    fn calibrate(&mut self, _minutes: u32) {}

    /// Sends a test signal for `seconds` (the soundmodem; an extension as a link port gets
    /// [`devices::link::LinkCommand::TestSignal`]); 0 ends it. Others ignore it.
    fn test_signal(&mut self, _signal: TestSignal, _seconds: u32) {}

    /// A DAMA master controls the channel: frames go out as soon as the channel is free
    /// (persistence 255); false: the channel access as set again. Ports without channel
    /// access ignore it.
    fn set_dama(&mut self, _on: bool) {}

    /// What is set on the transceiver of the open transport from now on
    /// ([`config::DeviceKind::radio`]). Others ignore it.
    fn set_radio(&mut self, _radio: RadioSetting) {}

    /// The channel access of the open transport from now on
    /// ([`config::DeviceKind::channel_access`]). Others ignore it.
    fn set_access(&mut self, _access: ChannelAccess) {}

    /// The station has logged in, or its callsign may no longer be logged in (the user access
    /// over AXUDP, which tells with [`PortSink::login`] who is). Others ignore it.
    fn set_login(&mut self, _call: ax25::Callsign, _on: bool) {}
}

/// Where a port puts what it receives. Cloneable and usable from any thread.
#[derive(Clone)]
pub struct PortSink {
    pub(crate) tx: Sender<Input>,
    pub(crate) port: PortId,
    pub(crate) generation: u64,
}

impl PortSink {
    /// A received frame (AX.25 without FCS). False when the core has ended.
    pub fn frame(&self, frame: Vec<u8>) -> bool {
        self.put(Input::Frame { port: self.port, generation: self.generation, frame })
    }

    /// The transport holds frames sent until the channel is free (true), or they have gone out
    /// (false): layer 2 does not count that time for the answer to them.
    pub fn waiting(&self, on: bool) -> bool {
        self.put(Input::Waiting { port: self.port, generation: self.generation, on })
    }

    /// Which frames have gone out, from a transport whose TNC tells.
    pub fn frames_out(&self, what: FramesOut) -> bool {
        self.put(Input::FramesOut { port: self.port, generation: self.generation, what })
    }

    /// How the modem of the port receives, for whoever asks ([`crate::Command::SignalStats`]).
    pub fn signal(&self, stats: SignalStats) -> bool {
        self.put(Input::Signal { port: self.port, generation: self.generation, stats })
    }

    /// New lines of the spectrum of the recording, for whoever asks
    /// ([`crate::Command::Waterfall`]).
    pub fn waterfall(&self, lines: Waterfall) -> bool {
        self.put(Input::Waterfall { port: self.port, generation: self.generation, lines })
    }

    /// How the transceiver of the port stands, for whoever asks ([`crate::Command::RadioState`]).
    pub fn radio(&self, state: RadioState) -> bool {
        self.put(Input::Radio { port: self.port, generation: self.generation, state })
    }

    /// The station is logged in at the address it sends from, or is no more; before the first
    /// frame this holds for.
    pub fn login(&self, call: ax25::Callsign, on: bool) -> bool {
        self.put(Input::Login { port: self.port, generation: self.generation, call, on })
    }

    /// How the last frame came in at the station that has passed it on, for the list of the
    /// stations heard ([`crate::Command::Heard`]).
    pub fn heard(&self, frame: HeardFrame) -> bool {
        self.put(Input::Heard { port: self.port, generation: self.generation, frame })
    }

    /// How the device behind the port is calibrated, once that is known
    /// ([`PortInfo::calibration`]).
    pub fn calibration(&self, calibration: Calibration) -> bool {
        self.put(Input::Calibration { port: self.port, generation: self.generation, calibration })
    }

    /// A change of the status the port wants to show (e.g. "Init" while a TNC starts), with
    /// what the device says beyond it ([`crate::Event::PortStatus`]).
    pub fn status(&self, status: DeviceStatus, detail: &str) -> bool {
        self.put(Input::PortStatus {
            port: self.port,
            generation: self.generation,
            status,
            detail: detail.to_string(),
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
            ..Default::default()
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
