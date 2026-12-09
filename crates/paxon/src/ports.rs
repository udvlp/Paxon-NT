//! The devices of the `devices` crate as ports of the core (opening, sending, closing).
//!
//! A device runs in threads of its own and reports through a channel of `DeviceMessage`s. The
//! adapter starts it in `Port::open`, waits a short time for it to open (so that a port that
//! cannot be opened shows its error at once) and then hands what the device reports to the
//! core's `PortSink` from a forwarding thread.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use devices::axudp::{AxudpDevice, AxudpParams};
use devices::shutdown::{CloseLimits, Progress, join_bounded};
use devices::tnc::{TncDevice, TncKind, TncParams};
use devices::{Device, DeviceEvent, DeviceMessage, EventSink};
use paxcore::{DeviceStatus, Port, PortError, PortInfo, PortSink};

/// How long `open` waits for the device to report that it is open. A device still starting
/// after that (a name lookup, a 6PACK TNC that does not answer yet) goes on in the background.
const OPEN_WAIT: Duration = Duration::from_secs(2);

/// How long `close` waits for the forwarder after the device has been closed: it only has to
/// hand on the last events.
const FORWARDER_LIMITS: CloseLimits =
    CloseLimits { idle: Duration::from_secs(1), total: Duration::from_secs(1) };

/// What to open.
#[derive(Clone, Debug)]
pub enum DeviceSpec {
    Axudp(AxudpParams),
    Tnc(TncKind, TncParams),
}

impl DeviceSpec {
    /// What the port tells the core once it is open.
    pub fn info(&self) -> PortInfo {
        match self {
            DeviceSpec::Axudp(p) => {
                PortInfo { name: p.radio_name(), id: p.radio_id(), ready_text: p.ready_text() }
            }
            DeviceSpec::Tnc(k, p) => {
                PortInfo { name: p.radio_name(*k), id: p.radio_id(*k), ready_text: p.ready_text() }
            }
        }
    }

    /// The layer 2 parameters stored with the device (TheFirmware notation).
    pub fn ax25_text(&self) -> &str {
        match self {
            DeviceSpec::Axudp(p) => &p.ax25,
            DeviceSpec::Tnc(_, p) => &p.ax25,
        }
    }

    fn start(&self, events: EventSink) -> Box<dyn Device> {
        match self {
            DeviceSpec::Axudp(p) => Box::new(AxudpDevice::open(p.clone(), events)),
            DeviceSpec::Tnc(k, p) => Box::new(TncDevice::open(*k, p.clone(), events)),
        }
    }
}

/// A device of the `devices` crate as a port of the core.
pub struct DevicePort {
    spec: DeviceSpec,
    device: Option<Box<dyn Device>>,
    forwarder: Option<JoinHandle<()>>,
}

impl DevicePort {
    pub fn new(spec: DeviceSpec) -> DevicePort {
        DevicePort { spec, device: None, forwarder: None }
    }
}

fn status_of(s: devices::DeviceStatus) -> DeviceStatus {
    match s {
        devices::DeviceStatus::Ready => DeviceStatus::Ready,
        devices::DeviceStatus::Init => DeviceStatus::Init,
        devices::DeviceStatus::Error => DeviceStatus::Error,
        devices::DeviceStatus::Inactive => DeviceStatus::Inactive,
    }
}

/// "Bereit - host:port" as the device list shows it.
fn status_text(s: DeviceStatus, detail: &str) -> String {
    if detail.is_empty() { s.text().to_string() } else { format!("{} - {detail}", s.text()) }
}

/// Hands one event to the core; false when no more follow (or nobody listens).
fn forward(sink: &PortSink, event: DeviceEvent) -> bool {
    match event {
        DeviceEvent::Frame(f) => sink.frame(f),
        DeviceEvent::Status { status, text } => match status_of(status) {
            DeviceStatus::Error => {
                sink.fail(&text);
                true
            }
            s => sink.status(s, &status_text(s, &text)),
        },
        DeviceEvent::Opened { .. } => true,
        // diagnostics go to stderr and the error log
        DeviceEvent::Debug(t) => {
            crate::log::error(&t);
            true
        }
        DeviceEvent::Closed => false,
    }
}

fn spawn_forwarder(rx: Receiver<DeviceMessage>, sink: PortSink) -> JoinHandle<()> {
    thread::Builder::new()
        .name("port-forwarder".into())
        .spawn(move || {
            for m in rx {
                if !forward(&sink, m.event) {
                    break;
                }
            }
        })
        .expect("start the port forwarder")
}

impl Port for DevicePort {
    fn open(&mut self, sink: PortSink) -> Result<PortInfo, PortError> {
        self.close();
        let (tx, rx) = mpsc::channel();
        let mut device = self.spec.start(EventSink::new(0, tx));
        let deadline = Instant::now() + OPEN_WAIT;
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(wait) {
                Ok(m) => match m.event {
                    DeviceEvent::Opened { .. } => break,
                    DeviceEvent::Status { status: devices::DeviceStatus::Error, text } => {
                        device.close();
                        return Err(PortError::Device(text));
                    }
                    DeviceEvent::Closed => {
                        device.close();
                        return Err(PortError::Closed);
                    }
                    // Init while starting: shown by the core already
                    DeviceEvent::Status { .. } => {}
                    DeviceEvent::Debug(t) => crate::log::error(&t),
                    DeviceEvent::Frame(f) => {
                        sink.frame(f);
                    }
                },
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    device.close();
                    return Err(PortError::Lost);
                }
            }
        }
        self.forwarder = Some(spawn_forwarder(rx, sink));
        self.device = Some(device);
        Ok(self.spec.info())
    }

    fn send(&mut self, frame: &[u8]) {
        if let Some(d) = &self.device {
            d.send(vec![frame.to_vec()]);
        }
    }

    fn set_keepalive(&mut self, seconds: u32) {
        if let Some(d) = &self.device {
            d.set_keepalive(seconds);
        }
    }

    fn close(&mut self) {
        // the device thread sends Closed last, which ends the forwarder; a device thread left
        // running (it did not end in time) leaves its forwarder running too, and the core
        // ignores what they still report (the sink belongs to an old generation of the port)
        if let Some(mut d) = self.device.take() {
            d.close();
        }
        if let Some(f) = self.forwarder.take() {
            join_bounded(f, &Progress::default(), FORWARDER_LIMITS);
        }
    }
}

impl Drop for DevicePort {
    fn drop(&mut self) {
        self.close();
    }
}
