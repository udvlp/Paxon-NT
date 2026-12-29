//! A hostmode TNC on a serial port or in the network: settings and the device thread.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::host::{Ended, Host, Port, Timeouts};
use super::{ConnectError, LinkCommand, LinkDevice, LinkEvent, LinkSink, Reason, Startup};
use crate::shutdown::{CloseLimits, Handle, StopFlags};
use crate::telnet;
use crate::tnc::{Link, Rts, com_number, network_address, open_serial, open_tcp, write_all};
use crate::{Detail, DeviceEvent, DeviceStatus, OpenError, StreamError};

pub const DEFAULT_BAUDRATE: u32 = 38400;
/// Offered in the settings dialog.
pub const BAUDRATES: [u32; 7] = [4800, 9600, 19200, 38400, 57600, 115200, 230400];
/// Longest init or deinit command.
pub const MAX_LINE: usize = 256;

/// Settings of a hostmode device (stored as `ComPort`, `Baudrate`, `Init`, `Deinit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostmodeParams {
    /// "COM3", "/dev/ttyUSB0", or the address of a modem in the network ("pxdragon-lan:3000",
    /// over Telnet; it has no baud rate)
    pub port: String,
    pub baudrate: u32,
    /// Commands sent after the start (and when they change).
    pub init: Vec<String>,
    /// Commands sent before the TNC goes back into terminal mode.
    pub deinit: Vec<String>,
    /// What the settings of a PACTOR modem of SCS add.
    pub scs: Option<ScsSettings>,
}

/// The settings of a PACTOR modem of SCS that Paxon gives it at the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScsSettings {
    /// Modulation of the packet port of a DR modem ("%B": "R300"); empty: as it is.
    pub packet_rate: String,
    /// TX delay of the packet port of a DR modem in ms ("T"); 0: as it is.
    pub tx_delay: u32,
    /// Listen mode on the Pactor channel ("%L").
    pub listen: bool,
}

impl Default for HostmodeParams {
    fn default() -> Self {
        HostmodeParams {
            port: String::new(),
            baudrate: DEFAULT_BAUDRATE,
            init: Vec::new(),
            deinit: Vec::new(),
            scs: None,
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
        } else if network_address(&self.port).is_some() {
            self.port.trim().to_string()
        } else {
            format!("{}, {}", self.port, self.baudrate)
        }
    }

    /// The device has to be opened again for `new`; otherwise changed init commands go to the
    /// running device ([`LinkCommand::InitCommands`]).
    pub fn needs_restart(&self, new: &HostmodeParams) -> bool {
        self.port != new.port
            || self.scs != new.scs
            || (self.baudrate != new.baudrate && network_address(&self.port).is_none())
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

/// How long one read of the port waits for bytes: [`LinkPort::read`] waits for its own
/// timeout in reads of this length.
const PORT_READ_TIMEOUT: Duration = Duration::from_millis(10);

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
pub struct HostmodeDevice(Handle<LinkCommand>);

/// Waits `pause` before the port is opened again. Meanwhile connects fail at once, changed
/// settings are kept for the next run, and commands for the links lost are dropped; those for
/// the restored links, which have not been lost, wait until `restore` for the port with them.
/// False if the device is closed meanwhile.
fn wait_to_reopen(ended: &mut Ended, flags: &StopFlags, pause: Duration, restore: Instant) -> bool {
    fn take(c: LinkCommand, ended: &mut Ended) {
        match c {
            LinkCommand::Connect { request, .. } => {
                ended.sink.send(LinkEvent::ConnectResult {
                    request,
                    result: Err(ConnectError::DeviceError),
                });
            }
            LinkCommand::OwnCalls(calls) => ended.startup.own_calls = calls,
            LinkCommand::Monitor(m) => ended.startup.monitor = m,
            LinkCommand::InitCommands(lines) => ended.params.init = lines,
            LinkCommand::DeinitCommands(lines) => ended.params.deinit = lines,
            c if !ended.startup.restored.is_empty() => ended.inbox.push_back(c),
            _ => {}
        }
    }
    let until = Instant::now() + pause;
    for c in std::mem::take(&mut ended.inbox) {
        take(c, ended);
    }
    loop {
        if flags.stopped() {
            return false;
        }
        if Instant::now() >= restore && !ended.startup.restored.is_empty() {
            disconnect_restored(&ended.sink, &mut ended.startup);
            ended.inbox.clear();
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        match ended.commands.recv_timeout(left.min(Duration::from_millis(50))) {
            Ok(c) => take(c, ended),
            Err(RecvTimeoutError::Timeout) => {}
            // the owner has gone without closing
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
}

impl HostmodeDevice {
    /// Starts the device thread on the serial port of `params`, or on the network port of a modem. It reports `Init`, then
    /// `Opened`, [`LinkEvent::Info`] and `Ready`, or `Error`. A port that is not there or goes
    /// away while the device runs (USB adapter pulled) is opened again every
    /// [`Timeouts::reopen`]; the links on one that has gone are lost, the restored ones wait
    /// [`Timeouts::restore`] for a port missing at the start.
    pub fn open(params: HostmodeParams, startup: Startup, sink: LinkSink) -> Self {
        let open = {
            let (port, baudrate) = (params.port.clone(), params.baudrate);
            move || {
                if port.is_empty() {
                    return Err(OpenError::NoPort);
                }
                if let Some(address) = network_address(&port) {
                    return open_tcp(address, PORT_READ_TIMEOUT)
                        .map(|link| LinkPort::new(telnet::over(link)));
                }
                // RTS on (not toggled with the data as in Paxon 3: see `Rts`); a short read
                // timeout, so that the waits of `Timeouts` (55 ms) are kept
                open_serial(&port, baudrate, Rts::On, PORT_READ_TIMEOUT).map(LinkPort::new)
            }
        };
        Self::open_with(params, startup, sink, Timeouts::default(), open)
    }

    /// As [`open`](Self::open) with the port that `open` opens, again after it has gone.
    pub fn open_with<P: Port + 'static>(
        params: HostmodeParams,
        startup: Startup,
        sink: LinkSink,
        timeouts: Timeouts,
        open: impl FnMut() -> Result<P, OpenError> + Send + 'static,
    ) -> Self {
        Self::spawn(params, startup, sink, timeouts, open, true)
    }

    /// Starts the device thread on another port (tests). It ends when
    /// the port goes away.
    pub fn open_port(
        params: HostmodeParams,
        port: impl Port + 'static,
        startup: Startup,
        sink: LinkSink,
        timeouts: Timeouts,
    ) -> Self {
        let mut port = Some(port);
        let open = move || port.take().ok_or(OpenError::NoPort);
        Self::spawn(params, startup, sink, timeouts, open, false)
    }

    fn spawn<P: Port + 'static>(
        params: HostmodeParams,
        startup: Startup,
        sink: LinkSink,
        timeouts: Timeouts,
        mut open: impl FnMut() -> Result<P, OpenError> + Send + 'static,
        reopen: bool,
    ) -> Self {
        let name = format!("hostmode-{}", params.port);
        let thread = name.clone();
        let run = move |(sink, mut startup): (LinkSink, Startup), rx, flags: Arc<StopFlags>| {
            sink.status(DeviceStatus::Init, Detail::OpeningPort);
            let (mut ended, mut failure) = match open() {
                Ok(port) => {
                    let host = Host::new(port, params, startup, sink, rx, flags.clone(), timeouts);
                    let mut ended = host.run();
                    let failure = ended.failure.take().map(|e| Detail::from(&e));
                    (ended, failure)
                }
                Err(e) => {
                    sink.debug(format!("Schnittstelle nicht geöffnet: {e}"));
                    if !reopen || !e.retry() {
                        // the status line names the step that failed; why goes to the debug
                        // log
                        sink.status(DeviceStatus::Error, Detail::OpeningPort);
                        disconnect_restored(&sink, &mut startup);
                        sink.device(DeviceEvent::Closed);
                        return;
                    }
                    let inbox = VecDeque::new();
                    let ended = Ended { sink, commands: rx, inbox, params, startup, failure: None };
                    (ended, Some(Detail::from(&e)))
                }
            };
            let restore = Instant::now() + timeouts.restore;
            while let Some(mut cause) = failure.take() {
                if !reopen {
                    ended.sink.status(DeviceStatus::Error, cause);
                    break;
                }
                // the port has gone or is not there yet: open it again until it is back or
                // the device is closed
                let port = loop {
                    ended.sink.status(DeviceStatus::Error, Detail::Reopening(Box::new(cause)));
                    if !wait_to_reopen(&mut ended, &flags, timeouts.reopen, restore) {
                        break None;
                    }
                    ended.sink.status(DeviceStatus::Init, Detail::OpeningPort);
                    match open() {
                        Ok(port) => break Some(port),
                        // (the status names it: nothing for the log each time)
                        Err(e) => cause = Detail::from(&e),
                    }
                };
                let Some(port) = port else { break };
                let Ended { sink, commands, inbox, params, startup, .. } = ended;
                let host =
                    Host::new(port, params, startup, sink, commands, flags.clone(), timeouts);
                ended = host.with_inbox(inbox).run();
                failure = ended.failure.take().map(|e| Detail::from(&e));
            }
            disconnect_restored(&ended.sink, &mut ended.startup);
            ended.sink.device(DeviceEvent::Closed);
        };
        HostmodeDevice(Handle::spawn(name, (sink, startup), run, |(sink, mut startup), e| {
            sink.status(DeviceStatus::Error, crate::not_started(&thread, &e));
            disconnect_restored(&sink, &mut startup);
            sink.device(DeviceEvent::Closed);
        }))
    }

    /// How long [`LinkDevice::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl LinkDevice for HostmodeDevice {
    fn command(&self, command: LinkCommand) -> bool {
        self.0.send(command)
    }

    /// A thread that does not end in time is left running; it skips the rest of its teardown
    /// and closes the port when it gets to it.
    fn close(&mut self, keep_links: bool) {
        self.0.close(keep_links);
    }
}

/// Links restored before the start would stay in their channels: they end.
fn disconnect_restored(sink: &LinkSink, startup: &mut Startup) {
    for r in startup.restored.drain(..) {
        sink.send(LinkEvent::Disconnected { handle: r.handle, reason: Reason::Normal, path: None });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, mpsc};
    use std::thread;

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
        let mut port = LinkPort::new(Link::new(
            Box::new(Babbling(Arc::clone(&give_up))),
            Box::new(std::io::sink()),
        ));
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
    fn open_error_names_the_cause() {
        let (tx, rx) = mpsc::channel();
        let params =
            HostmodeParams { port: r"\\.\paxon-nt-no-such-port".into(), ..Default::default() };
        let mut d = HostmodeDevice::open(
            params,
            Startup::default(),
            LinkSink::new(move |e| tx.send(e).is_ok()),
        );
        let mut debug = Vec::new();
        let error = loop {
            match rx.recv_timeout(Duration::from_secs(5)).expect("event") {
                LinkEvent::Device(DeviceEvent::Debug(t)) => debug.push(t),
                LinkEvent::Device(DeviceEvent::Status { status: DeviceStatus::Error, detail }) => {
                    break detail;
                }
                _ => {}
            }
        };
        // it is tried again
        assert!(
            matches!(&error, Detail::Reopening(d) if matches!(**d, Detail::OpenFailed { .. })),
            "{error:?}"
        );
        // the cause is in the debug log as well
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
            LinkSink::new(move |e| tx.send(e).is_ok()),
            Timeouts::default(),
        );
        d.set_close_limits(CloseLimits {
            idle: Duration::from_millis(200),
            total: Duration::from_secs(1),
        });
        let begun = Instant::now();
        d.close(false);
        let waited = begun.elapsed();
        assert!(
            (Duration::from_millis(200)..Duration::from_secs(10)).contains(&waited),
            "{waited:?}"
        );
        assert!(!d.command(LinkCommand::Monitor(0)));

        // the thread ends by itself once the port gives up
        release.store(true, Ordering::SeqCst);
        loop {
            let e = rx.recv_timeout(Duration::from_secs(5)).expect("the thread ends");
            if e == LinkEvent::Device(DeviceEvent::Closed) {
                break;
            }
        }
    }
}
