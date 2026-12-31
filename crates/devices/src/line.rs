//! A serial port shared by several devices. Each port of a multi-port KISS TNC, each TNC of a
//! 6PACK ring and each port of an SRP ring is a device of its own, with its own settings and layer 2, but they all hang on
//! one serial port. The first device to open the port opens it; the others attach to it
//! ([`open`]). A reader thread hands every byte from the port to all devices on it (each
//! protocol takes what is addressed to it); the writes of the devices go out one after the
//! other and whole, so that the bytes of a frame are never split by those of another device.
//! The port closes when the last device lets go of it, before that device's thread goes on, so
//! that it can open the port again at once.
//!
//! A device that asks for other line settings (baud rate, handshake) than the port was opened
//! with is refused ([`OpenError::Shared`]) and tries again: the settings of a port change once
//! all its devices have closed it.

use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::OpenError;
use crate::tnc::{Link, READ_TIMEOUT, Rts, WRITE_PAUSE, WRITE_TIMEOUT};

/// The line settings a port is opened with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineSettings {
    pub baudrate: u32,
    pub rts: Rts,
}

impl fmt::Display for LineSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.baudrate)?;
        if self.rts == Rts::Handshake {
            f.write_str(", RTS/CTS")?;
        }
        Ok(())
    }
}

/// What the reader thread hands to a device.
enum Chunk {
    Data(Vec<u8>),
    /// The other end has closed the stream.
    Closed,
    Failed(io::Error),
}

/// A device on the line: its number, its tag (the TNC or KISS port it serves) and where its
/// bytes go.
struct Member {
    id: u64,
    tag: u8,
    tx: Sender<Chunk>,
    /// It is closing ([`Peers::last_to_leave`]).
    leaving: bool,
    /// It has lines that switch the ring on ([`Peers::asks`]).
    lines: bool,
}

struct Line {
    /// As [`resolved`].
    port: String,
    settings: LineSettings,
    writer: Mutex<Box<dyn Write + Send>>,
    members: Mutex<Vec<Member>>,
    /// The device that switches the TNC into KISS ([`Peers::switches`]) or asks the ring for its
    /// state ([`Peers::asks`]), 0 before one has.
    switcher: AtomicU64,
    /// Set when the last device has let go: the reader thread ends.
    stop: AtomicBool,
    reader: Mutex<Option<JoinHandle<()>>>,
}

/// The lines open now. Locked before the members of a line, and never while a port is being
/// opened: that can take seconds (a Bluetooth TNC that is off), and every device on a line needs
/// the lock, also to let go.
static LINES: Mutex<Vec<Arc<Line>>> = Mutex::new(Vec::new());

/// A lock for each port opened so far, held while it is opened: a device that comes meanwhile
/// waits and attaches to it. Locked before [`LINES`].
static OPENING: Mutex<Vec<(String, Arc<Mutex<()>>)>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A poisoned lock (a thread panicked while holding it) still holds usable data.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Port names name the same port: COM ports ignoring case on Windows.
fn same_port(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

/// The port behind a name: a Unix system has several for one (`/dev/serial/by-id/...` is a link
/// to `/dev/ttyUSB0`). One that is not there keeps its name.
pub(crate) fn resolved(port: &str) -> String {
    let path = Some(port).filter(|p| cfg!(unix) && p.starts_with('/'));
    let device = path.and_then(|p| std::fs::canonicalize(p).ok());
    device.and_then(|p| p.to_str().map(String::from)).unwrap_or_else(|| port.to_string())
}

/// The lock of `port` in [`OPENING`].
fn opening(port: &str) -> Arc<Mutex<()>> {
    let mut ports = lock(&OPENING);
    if let Some((_, l)) = ports.iter().find(|(p, _)| same_port(p, port)) {
        return Arc::clone(l);
    }
    let l = Arc::default();
    ports.push((port.to_string(), Arc::clone(&l)));
    l
}

/// The byte stream of a device on the serial port `port`, shared with the other devices on it.
/// `tag` is what the device serves on the port (the number of its TNC or KISS port); `open`
/// opens the port when no device has it open yet. Err([`OpenError::Shared`]) when the port is
/// open with other settings than `settings`.
pub fn open(
    port: &str,
    settings: LineSettings,
    tag: u8,
    open: impl FnOnce() -> Result<Link, OpenError>,
) -> Result<Link, OpenError> {
    let device = resolved(port);
    let opening = opening(&device);
    let _opening = lock(&opening);
    let mut lines = lock(&LINES);
    let line = match lines.iter().find(|l| same_port(&l.port, &device)).cloned() {
        Some(l) if l.settings != settings => {
            return Err(OpenError::Shared {
                port: port.to_string(),
                settings: l.settings.to_string(),
            });
        }
        Some(l) => l,
        None => {
            drop(lines);
            let Link { reader, writer, .. } = open()?;
            // from here to the entry in the list: a reader that fails at once takes it out
            lines = lock(&LINES);
            let line = Arc::new(Line {
                port: device,
                settings,
                writer: Mutex::new(writer),
                members: Mutex::new(Vec::new()),
                switcher: AtomicU64::new(0),
                stop: AtomicBool::new(false),
                reader: Mutex::new(None),
            });
            let handle = {
                let line = Arc::clone(&line);
                thread::Builder::new()
                    .name(format!("line-{port}"))
                    .spawn(move || read_loop(&line, reader))
                    // the port closes again with the line; the device shows the error
                    .map_err(|source| OpenError::File { port: port.to_string(), source })?
            };
            *lock(&line.reader) = Some(handle);
            lines.push(Arc::clone(&line));
            line
        }
    };
    let (tx, rx) = mpsc::channel();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    lock(&line.members).push(Member { id, tag, tx, leaving: false, lines: false });
    drop(lines);
    Ok(Link {
        reader: Box::new(Tap { line: Arc::clone(&line), id, rx, pending: Vec::new() }),
        writer: Box::new(LineWriter(Arc::clone(&line))),
        peers: Some(Peers { line, id }),
        sample_rates: None,
        sound_devices: None,
        write_limit: WRITE_TIMEOUT,
    })
}

/// A copy of an I/O error for each device: the code of the system, or the kind and the text.
fn copy_error(e: &io::Error) -> io::Error {
    match e.raw_os_error() {
        Some(code) => io::Error::from_raw_os_error(code),
        None => io::Error::new(e.kind(), e.to_string()),
    }
}

fn transient(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

/// The reader thread: the bytes of the port to every device on it, until the last device has
/// let go or the port fails. A failed line is forgotten at once, so that a device opening the
/// port again opens it anew.
fn read_loop(line: &Arc<Line>, mut reader: Box<dyn Read + Send>) {
    let mut buf = [0u8; 4096];
    let end = loop {
        if line.stop.load(Ordering::Relaxed) {
            return;
        }
        match reader.read(&mut buf) {
            Ok(0) => break None,
            Ok(n) => {
                for m in lock(&line.members).iter() {
                    let _ = m.tx.send(Chunk::Data(buf[..n].to_vec()));
                }
            }
            Err(e) if transient(&e) => {}
            Err(e) => break Some(e),
        }
    };
    lock(&LINES).retain(|l| !Arc::ptr_eq(l, line));
    for m in lock(&line.members).iter() {
        let _ = m.tx.send(match &end {
            None => Chunk::Closed,
            Some(e) => Chunk::Failed(copy_error(e)),
        });
    }
}

/// The reading end of a device; a read without bytes returns `TimedOut` after
/// [`READ_TIMEOUT`]. Dropped, the device has let go of the line.
struct Tap {
    line: Arc<Line>,
    id: u64,
    rx: Receiver<Chunk>,
    pending: Vec<u8>,
}

impl Read for Tap {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pending.is_empty() {
            match self.rx.recv_timeout(READ_TIMEOUT) {
                Ok(Chunk::Data(d)) => self.pending = d,
                Ok(Chunk::Closed) | Err(RecvTimeoutError::Disconnected) => return Ok(0),
                Ok(Chunk::Failed(e)) => return Err(e),
                Err(RecvTimeoutError::Timeout) => return Err(ErrorKind::TimedOut.into()),
            }
        }
        let n = buf.len().min(self.pending.len());
        buf[..n].copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        Ok(n)
    }
}

impl Drop for Tap {
    /// The last device closes the port: the reader thread ends (and drops its end of the port)
    /// before this returns; the writing end goes with the last [`LineWriter`].
    fn drop(&mut self) {
        let last = {
            let mut lines = lock(&LINES);
            let mut members = lock(&self.line.members);
            members.retain(|m| m.id != self.id);
            let last = members.is_empty();
            if last {
                lines.retain(|l| !Arc::ptr_eq(l, &self.line));
                self.line.stop.store(true, Ordering::Relaxed);
            }
            last
        };
        if last && let Some(reader) = lock(&self.line.reader).take() {
            let _ = reader.join();
        }
    }
}

/// The writing end of a device: each write goes out whole before another device's.
struct LineWriter(Arc<Line>);

impl Write for LineWriter {
    /// Writes all of `buf` while holding the port; a timeout before the first byte (an error or
    /// `Ok(0)`, see [`crate::tnc::write_all`]) is returned as such (the caller decides whether
    /// to try again), after it the rest is tried until nothing is taken for [`WRITE_TIMEOUT`].
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut w = lock(&self.0.writer);
        let mut taken = Instant::now();
        let mut done = 0;
        while done < buf.len() {
            match w.write(&buf[done..]) {
                Ok(0) if done == 0 || taken.elapsed() >= WRITE_TIMEOUT => break,
                Ok(0) => std::thread::sleep(WRITE_PAUSE),
                Ok(n) => {
                    done += n;
                    taken = Instant::now();
                }
                Err(e) if done == 0 => return Err(e),
                Err(e) if transient(&e) && taken.elapsed() < WRITE_TIMEOUT => {}
                Err(_) => break,
            }
        }
        Ok(done)
    }

    fn flush(&mut self) -> io::Result<()> {
        lock(&self.0.writer).flush()
    }
}

/// The other devices on a shared line, as a protocol sees them ([`crate::tnc::Protocol::set_peers`]).
#[derive(Clone)]
pub struct Peers {
    line: Arc<Line>,
    id: u64,
}

impl Peers {
    /// The tags (TNC or KISS port numbers below 16) the other devices on the line serve, as a
    /// bit mask.
    pub fn others(&self) -> u16 {
        lock(&self.line.members)
            .iter()
            .filter(|m| m.id != self.id && m.tag < 16)
            .fold(0, |mask, m| mask | 1 << m.tag)
    }

    /// Whether this device is the one that switches the TNC into KISS: the first that asks,
    /// once; `again`: the same one, or another once that has let go of the line.
    pub fn switches(&self, again: bool) -> bool {
        let members = lock(&self.line.members);
        let by = self.line.switcher.load(Ordering::Relaxed);
        let mine = by == 0 || again && (by == self.id || members.iter().all(|m| m.id != by));
        if mine {
            self.line.switcher.store(self.id, Ordering::Relaxed);
        }
        mine
    }

    /// Whether this device is the one that asks an SRP ring for its state and switches it on: the
    /// same one until it lets go of the line. A device with `lines` for that comes before one
    /// without, so that it is enough to set them for one port of the ring.
    pub fn asks(&self, lines: bool) -> bool {
        let mut members = lock(&self.line.members);
        if let Some(m) = members.iter_mut().find(|m| m.id == self.id) {
            m.lines = lines;
        }
        let any = members.iter().any(|m| m.lines);
        let by = self.line.switcher.load(Ordering::Relaxed);
        let other = members.iter().any(|m| m.id == by && m.id != self.id && (m.lines || !any));
        let mine = !other && (lines || !any);
        if mine {
            self.line.switcher.store(self.id, Ordering::Relaxed);
        }
        mine
    }

    /// This device is closing. Whether all others on the line are as well: the last one
    /// switches the TNC out of KISS.
    pub fn last_to_leave(&self) -> bool {
        let mut members = lock(&self.line.members);
        if let Some(m) = members.iter_mut().find(|m| m.id == self.id) {
            m.leaving = true;
        }
        members.iter().all(|m| m.leaving)
    }
}

impl fmt::Debug for Peers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Peers({}: {:#06x})", self.line.port, self.others())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tnc::pipe::{PipeReader, PipeWriter, pipe};
    use std::time::Duration;

    const SETTINGS: LineSettings = LineSettings { baudrate: 9600, rts: Rts::On };

    /// A port of its own for each test (the lines are shared by the whole process).
    struct Port {
        name: String,
        /// The TNC's end: what it sends, what it got.
        to_host: Option<PipeWriter>,
        from_host: PipeReader,
        opened: Arc<std::sync::atomic::AtomicUsize>,
        host: Option<Link>,
    }

    impl Port {
        fn new(name: &str) -> Port {
            let (to_host, host_r) = pipe();
            let (host_w, from_host) = pipe();
            let host = Link::new(Box::new(host_r), Box::new(host_w));
            Port {
                name: name.to_string(),
                to_host: Some(to_host),
                from_host,
                opened: Arc::default(),
                host: Some(host),
            }
        }

        fn open(&mut self, tag: u8) -> Result<Link, OpenError> {
            let host = &mut self.host;
            let opened = Arc::clone(&self.opened);
            open(&self.name, SETTINGS, tag, move || {
                opened.fetch_add(1, Ordering::SeqCst);
                host.take().ok_or(OpenError::NoPort)
            })
        }

        fn received(&mut self) -> Vec<u8> {
            let mut all = Vec::new();
            let mut buf = [0u8; 256];
            while let Ok(n) = self.from_host.read(&mut buf) {
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&buf[..n]);
            }
            all
        }
    }

    fn read_some(r: &mut dyn Read) -> io::Result<Vec<u8>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut buf = [0u8; 256];
        loop {
            match r.read(&mut buf) {
                Ok(n) => return Ok(buf[..n].to_vec()),
                Err(e) if transient(&e) && Instant::now() < deadline => {}
                Err(e) => return Err(e),
            }
        }
    }

    fn open_lines(name: &str) -> usize {
        lock(&LINES).iter().filter(|l| l.port == name).count()
    }

    #[test]
    fn devices_share_one_port() {
        let mut port = Port::new("line-test-share");
        let mut a = port.open(0).expect("first");
        let mut b = port.open(1).expect("second");
        assert_eq!(port.opened.load(Ordering::SeqCst), 1, "opened once");
        assert_eq!(a.peers.as_ref().unwrap().others(), 0b10);
        assert_eq!(b.peers.as_ref().unwrap().others(), 0b01);

        // every byte reaches both
        port.to_host.as_mut().unwrap().write_all(b"ring").unwrap();
        assert_eq!(read_some(a.reader.as_mut()).unwrap(), b"ring");
        assert_eq!(read_some(b.reader.as_mut()).unwrap(), b"ring");

        // writes go out one after the other
        a.writer.write_all(b"one").unwrap();
        b.writer.write_all(b"two").unwrap();
        assert_eq!(port.received(), b"onetwo");

        // the first lets go: the port stays open for the second
        drop(a);
        assert_eq!(b.peers.as_ref().unwrap().others(), 0);
        assert_eq!(open_lines("line-test-share"), 1);
        port.to_host.as_mut().unwrap().write_all(b"still").unwrap();
        assert_eq!(read_some(b.reader.as_mut()).unwrap(), b"still");

        // the last lets go: the port is closed when the drop returns
        drop(b);
        assert_eq!(open_lines("line-test-share"), 0);
        assert!(port.open(0).is_err(), "opened anew (the test port opens once)");
        assert_eq!(port.opened.load(Ordering::SeqCst), 2);
    }

    /// A link to the port is another name of it.
    #[cfg(unix)]
    #[test]
    fn two_names_are_one_port() {
        let dir = tempfile::tempdir().unwrap();
        let (tty, link) = (dir.path().join("ttyUSB0"), dir.path().join("by-id"));
        std::fs::write(&tty, "").unwrap();
        std::os::unix::fs::symlink(&tty, &link).unwrap();
        let mut port = Port::new(tty.to_str().unwrap());
        let a = port.open(0).expect("first");
        port.name = link.to_str().unwrap().to_string();
        let b = port.open(1).expect("second");
        assert_eq!(port.opened.load(Ordering::SeqCst), 1, "opened once");
        assert_eq!(a.peers.as_ref().unwrap().others(), 0b10);
        // other settings are told with the name asked for
        let other = LineSettings { baudrate: 1200, ..SETTINGS };
        let refused = open(&port.name, other, 2, || Err(OpenError::NoPort));
        assert!(matches!(refused, Err(OpenError::Shared { port: p, .. }) if p == port.name));
        drop((a, b));
        // one that is not there
        assert_eq!(resolved("/dev/paxon-not-there"), "/dev/paxon-not-there");
    }

    /// One device switches the TNC into KISS, the last one out of it.
    #[test]
    fn one_device_switches_the_tnc() {
        let mut port = Port::new("line-test-switch");
        let a = port.open(0).expect("first");
        let b = port.open(1).expect("second");
        let (pa, pb) = (a.peers.clone().unwrap(), b.peers.clone().unwrap());
        assert!(pb.switches(false));
        assert!(!pa.switches(false) && !pb.switches(false));
        assert!(!pa.switches(true) && pb.switches(true));
        assert!(!pb.last_to_leave());
        drop(b);
        // the one that did it is gone
        assert!(!pa.switches(false) && pa.switches(true));
        assert!(pa.last_to_leave());
    }

    /// A port that reports timeouts as `Ok(0)` (Windows): the frame begun goes out whole, a
    /// timeout before its first byte is the caller's.
    #[test]
    fn a_frame_begun_goes_out_whole() {
        /// Takes a byte at every other write; the first takes nothing.
        struct Slow(Arc<Mutex<Vec<u8>>>, bool);
        impl Write for Slow {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                let n = usize::from(self.1);
                self.1 = !self.1;
                lock(&self.0).extend_from_slice(&buf[..n]);
                Ok(n)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let taken = Arc::new(Mutex::new(Vec::new()));
        let (_to_host, host_r) = pipe();
        let slow = Slow(Arc::clone(&taken), false);
        let mut a =
            open("line-test-slow", SETTINGS, 0, || Ok(Link::new(Box::new(host_r), Box::new(slow))))
                .expect("open");
        assert_eq!(a.writer.write(b"frame").unwrap(), 0);
        assert_eq!(a.writer.write(b"frame").unwrap(), 5);
        crate::tnc::write_all(a.writer.as_mut(), b"next").unwrap();
        assert_eq!(*lock(&taken), b"framenext");
    }

    /// A port whose opening takes long (a Bluetooth TNC that is off) does not hold up another
    /// one; a second device on it waits and joins.
    #[test]
    fn a_slow_port_does_not_hold_up_the_others() {
        let (go, wait) = mpsc::channel::<()>();
        let (begun, opening) = mpsc::channel();
        // (the TNC's end stays: without it the port would have gone)
        let (_to_host, host_r) = pipe();
        let (host_w, _from_host) = pipe();
        let slow = thread::spawn(move || {
            open("line-test-slow-open", SETTINGS, 0, || {
                begun.send(()).unwrap();
                wait.recv().unwrap();
                Ok(Link::new(Box::new(host_r), Box::new(host_w)))
            })
        });
        opening.recv().unwrap();
        let (done, other) = mpsc::channel();
        thread::spawn(move || {
            let mut port = Port::new("line-test-quick");
            drop(port.open(0).expect("quick"));
            done.send(()).unwrap();
        });
        let quick = other.recv_timeout(Duration::from_secs(5));
        let (joined, second) = mpsc::channel();
        thread::spawn(move || {
            let link = open("line-test-slow-open", SETTINGS, 1, || Err(OpenError::NoPort));
            joined.send(link.is_ok()).unwrap();
        });
        assert!(second.recv_timeout(Duration::from_millis(100)).is_err());
        go.send(()).unwrap();
        let _link = slow.join().unwrap().expect("slow");
        assert_eq!(second.recv_timeout(Duration::from_secs(5)), Ok(true));
        quick.expect("the other port waited");
    }

    #[test]
    fn other_settings_are_refused() {
        let mut port = Port::new("line-test-settings");
        let _a = port.open(0).expect("first");
        let fast = LineSettings { baudrate: 19200, rts: Rts::On };
        match open("line-test-settings", fast, 1, || Err(OpenError::NoPort)) {
            Err(e @ OpenError::Shared { .. }) => {
                assert!(e.retry());
                assert_eq!(
                    e.to_string(),
                    "line-test-settings: in use by another device with other settings (9600)"
                );
            }
            other => panic!("{:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn a_failed_port_reaches_every_device_and_is_forgotten() {
        let mut port = Port::new("line-test-failed");
        let mut a = port.open(0).expect("first");
        let mut b = port.open(1).expect("second");
        // the TNC's end goes: the stream is closed
        drop(port.to_host.take());
        assert_eq!(read_some(a.reader.as_mut()).unwrap(), b"");
        assert_eq!(read_some(b.reader.as_mut()).unwrap(), b"");
        assert_eq!(open_lines("line-test-failed"), 0, "forgotten before the devices let go");
        drop(a);
        drop(b);
    }
}
