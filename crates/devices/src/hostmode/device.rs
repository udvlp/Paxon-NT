//! A hostmode TNC on a serial port: settings and the device thread.

use std::io::{ErrorKind, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::host::{Host, Port, StopFlags, Timeouts};
use super::{HostmodeCommand, HostmodeEvent, HostmodeSink, LinkDevice, Reason, Startup};
use crate::shutdown::CloseLimits;
use crate::tnc::{Link, Rts, com_number, open_serial, write_all};
use crate::{DeviceEvent, DeviceStatus, OpenError, StreamError};

pub const DEFAULT_BAUDRATE: u32 = 38400;
/// Offered in the settings dialog.
pub const BAUDRATES: [u32; 7] = [4800, 9600, 19200, 38400, 57600, 115200, 230400];
/// Longest init or deinit command.
pub const MAX_LINE: usize = 256;

/// Settings of a hostmode device (stored as `ComPort`, `Baudrate`, `Init`, `Deinit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostmodeParams {
    /// "COM3", "/dev/ttyUSB0"
    pub port: String,
    pub baudrate: u32,
    /// Commands sent after the start (and when they change).
    pub init: Vec<String>,
    /// Commands sent before the TNC goes back into terminal mode.
    pub deinit: Vec<String>,
}

impl Default for HostmodeParams {
    fn default() -> Self {
        HostmodeParams {
            port: String::new(),
            baudrate: DEFAULT_BAUDRATE,
            init: Vec::new(),
            deinit: Vec::new(),
        }
    }
}

impl HostmodeParams {
    /// Names the device in the IDs of its radio ports ("HM3" + port): the COM number as in
    /// Paxon, other port names as they are.
    pub fn device_id(&self) -> String {
        let p = self.port.trim();
        match com_number(p) {
            Some(n) => n.to_string(),
            None => p.to_string(),
        }
    }

    /// The device list's parameter column: "COM3, 38400".
    pub fn parameter_text(&self) -> String {
        if self.port.is_empty() {
            "-".to_string()
        } else {
            format!("{}, {}", self.port, self.baudrate)
        }
    }

    /// The device has to be opened again for `new`; otherwise changed init commands go to the
    /// running device ([`HostmodeCommand::InitCommands`]).
    pub fn needs_restart(&self, new: &HostmodeParams) -> bool {
        self.port != new.port || self.baudrate != new.baudrate
    }

    pub fn init_changed(&self, new: &HostmodeParams) -> bool {
        self.init != new.init
    }
}

/// Init or deinit commands as stored: each ends with a 0 byte (Latin-1). Longer commands are
/// cut to [`MAX_LINE`].
pub fn decode_lines(stored: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = stored;
    while let Some(i) = rest.iter().position(|&b| b == 0) {
        lines.push(super::latin1(&rest[..i.min(MAX_LINE)]));
        rest = &rest[i + 1..];
    }
    lines
}

/// The commands for storing (trimmed, each with a 0 byte); empty for none.
pub fn encode_lines(lines: &[String]) -> Vec<u8> {
    let mut out = Vec::new();
    for l in lines {
        out.extend(super::to_latin1(l.trim()));
        out.push(0);
    }
    out
}

/// A [`Port`] over a byte stream ([`Link`]: serial port, pipe).
pub struct LinkPort {
    reader: Box<dyn Read + Send>,
    writer: Box<dyn Write + Send>,
}

impl LinkPort {
    pub fn new(link: Link) -> Self {
        LinkPort { reader: link.reader, writer: link.writer }
    }
}

fn is_timeout(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

impl Port for LinkPort {
    fn write(&mut self, data: &[u8]) -> Result<(), StreamError> {
        write_all(self.writer.as_mut(), data)
    }

    fn read(&mut self, timeout: Duration) -> Result<Vec<u8>, StreamError> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 1024];
        loop {
            match self.reader.read(&mut buf) {
                Ok(0) => return Err(StreamError::Closed),
                Ok(n) => return Ok(buf[..n].to_vec()),
                Err(e) if is_timeout(&e) => {
                    if Instant::now() >= deadline {
                        return Ok(Vec::new());
                    }
                }
                Err(e) => return Err(StreamError::Read(e)),
            }
        }
    }

    /// Bounded: a device that never stops sending (a TNC in terminal mode with its monitor
    /// on, noise at the wrong baud rate) must not hold the device thread here.
    fn purge(&mut self) {
        let deadline = Instant::now() + PURGE_TIME;
        let mut buf = [0u8; 1024];
        let mut total = 0;
        while total < PURGE_BYTES && Instant::now() < deadline {
            match self.reader.read(&mut buf) {
                Ok(n) if n > 0 => total += n,
                _ => break,
            }
        }
    }
}

/// [`LinkPort::purge`] gives up after this many bytes ...
const PURGE_BYTES: usize = 64 * 1024;
/// ... or this time.
const PURGE_TIME: Duration = Duration::from_millis(500);

/// A running hostmode device.
pub struct HostmodeDevice {
    tx: Sender<HostmodeCommand>,
    flags: Arc<StopFlags>,
    thread: Option<JoinHandle<()>>,
    limits: CloseLimits,
}

impl HostmodeDevice {
    /// Starts the device thread on the serial port of `params`. It reports `Init`, then
    /// `Opened`, [`HostmodeEvent::Info`] and `Ready`, or `Error`.
    pub fn open(params: HostmodeParams, startup: Startup, sink: HostmodeSink) -> Self {
        let open = {
            let (port, baudrate) = (params.port.clone(), params.baudrate);
            move || {
                if port.is_empty() {
                    return Err(OpenError::NoPort);
                }
                // as Paxon: RTS toggles with the data, 512-byte driver queues (Windows)
                open_serial(&port, baudrate, Rts::Toggle).map(LinkPort::new)
            }
        };
        Self::spawn(params, startup, sink, Timeouts::default(), open)
    }

    /// Starts the device thread on another port (tests, a TNC behind TCP later).
    pub fn open_port(
        params: HostmodeParams,
        port: impl Port + 'static,
        startup: Startup,
        sink: HostmodeSink,
        timeouts: Timeouts,
    ) -> Self {
        Self::spawn(params, startup, sink, timeouts, move || Ok(port))
    }

    fn spawn<P: Port + 'static>(
        params: HostmodeParams,
        startup: Startup,
        sink: HostmodeSink,
        timeouts: Timeouts,
        open: impl FnOnce() -> Result<P, OpenError> + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let flags = Arc::new(StopFlags::default());
        let thread_flags = Arc::clone(&flags);
        let thread = thread::Builder::new()
            .name(format!("hostmode-{}", params.port))
            .spawn(move || {
                sink.status(DeviceStatus::Init, i18n::tr!(i18n::hostmode::OPENING_PORT));
                match open() {
                    Ok(port) => {
                        let host =
                            Host::new(port, params, startup, sink, rx, thread_flags, timeouts);
                        let sink = host.run();
                        sink.device(DeviceEvent::Closed);
                    }
                    Err(e) => {
                        // the status line names the step that failed; why goes to the debug
                        // log
                        sink.debug(format!("Schnittstelle nicht geöffnet: {e}"));
                        sink.status(DeviceStatus::Error, i18n::tr!(i18n::hostmode::OPENING_PORT));
                        // links restored before the start would stay in their channels
                        for r in startup.restored {
                            sink.send(HostmodeEvent::Disconnected {
                                handle: r.handle,
                                reason: Reason::Normal,
                                path: None,
                            });
                        }
                        sink.device(DeviceEvent::Closed);
                    }
                }
            })
            .expect("spawn hostmode thread");
        HostmodeDevice { tx, flags, thread: Some(thread), limits: CloseLimits::default() }
    }

    /// How long [`LinkDevice::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.limits = limits;
    }
}

impl LinkDevice for HostmodeDevice {
    fn command(&self, command: HostmodeCommand) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished()) && self.tx.send(command).is_ok()
    }

    /// A thread that does not end in time is left running; it skips the rest of its teardown
    /// and closes the port when it gets to it.
    fn close(&mut self, keep_links: bool) {
        if let Some(t) = self.thread.take() {
            self.flags.stop_and_join(t, keep_links, self.limits);
        }
    }
}

impl Drop for HostmodeDevice {
    fn drop(&mut self) {
        self.close(false);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    /// A port whose writes hang until released.
    struct Stuck(Arc<AtomicBool>);

    impl Port for Stuck {
        fn write(&mut self, _data: &[u8]) -> Result<(), StreamError> {
            while !self.0.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
            Err(StreamError::WriteTimeout)
        }

        fn read(&mut self, _timeout: Duration) -> Result<Vec<u8>, StreamError> {
            Ok(Vec::new())
        }

        fn purge(&mut self) {}
    }

    #[test]
    fn device_id_of_odd_port_names() {
        let id =
            |port: &str| HostmodeParams { port: port.into(), ..Default::default() }.device_id();
        assert_eq!(id(" com3 "), "3");
        assert_eq!(id("COM"), "COM");
        assert_eq!(id("COMx"), "COMx");
        // byte 3 is inside a character
        assert_eq!(id("äöü"), "äöü");
        assert_eq!(id("äö"), "äö");
    }

    #[test]
    fn purge_ends_while_the_device_keeps_sending() {
        /// A byte on every read, without end.
        struct Babbling(Arc<AtomicBool>);
        impl Read for Babbling {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                // the test ends even if purge does not
                if self.0.load(Ordering::SeqCst) {
                    return Ok(0);
                }
                buf[0] = b'x';
                Ok(1)
            }
        }
        let give_up = Arc::new(AtomicBool::new(false));
        let mut port = LinkPort::new(Link {
            reader: Box::new(Babbling(Arc::clone(&give_up))),
            writer: Box::new(std::io::sink()),
        });
        let (tx, rx) = mpsc::channel();
        let t = thread::spawn(move || {
            port.purge();
            let _ = tx.send(());
        });
        let ended = rx.recv_timeout(Duration::from_secs(5)).is_ok();
        give_up.store(true, Ordering::SeqCst);
        t.join().unwrap();
        assert!(ended, "purge did not return");
    }

    #[test]
    fn open_error_names_the_step() {
        let (tx, rx) = mpsc::channel();
        let params =
            HostmodeParams { port: r"\\.\paxon-nt-no-such-port".into(), ..Default::default() };
        let mut d = HostmodeDevice::open(
            params,
            Startup::default(),
            HostmodeSink::new(move |e| tx.send(e).is_ok()),
        );
        let mut debug = Vec::new();
        let error = loop {
            match rx.recv_timeout(Duration::from_secs(5)).expect("event") {
                HostmodeEvent::Device(DeviceEvent::Debug(t)) => debug.push(t),
                HostmodeEvent::Device(DeviceEvent::Status {
                    status: DeviceStatus::Error,
                    text,
                }) => {
                    break text;
                }
                _ => {}
            }
        };
        assert_eq!(error, i18n::tr!(i18n::hostmode::OPENING_PORT));
        // the cause is in the debug log
        assert!(debug.iter().any(|t| t.contains("paxon-nt-no-such-port")), "{debug:?}");
        d.close(false);
    }

    #[test]
    fn close_leaves_a_hanging_thread_behind() {
        let release = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let mut d = HostmodeDevice::open_port(
            HostmodeParams { port: "COM9".into(), ..Default::default() },
            Stuck(Arc::clone(&release)),
            Startup::default(),
            HostmodeSink::new(move |e| tx.send(e).is_ok()),
            Timeouts::default(),
        );
        d.set_close_limits(CloseLimits {
            idle: Duration::from_millis(200),
            total: Duration::from_secs(1),
        });
        let begun = Instant::now();
        d.close(false);
        let waited = begun.elapsed();
        assert!(waited >= Duration::from_millis(200) && waited < Duration::from_secs(2));
        assert!(!d.command(HostmodeCommand::Monitor(0)));

        // the thread ends by itself once the port gives up
        release.store(true, Ordering::SeqCst);
        loop {
            let e = rx.recv_timeout(Duration::from_secs(5)).expect("the thread ends");
            if e == HostmodeEvent::Device(DeviceEvent::Closed) {
                break;
            }
        }
    }
}
