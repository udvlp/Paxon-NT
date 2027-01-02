//! TNCs that only key the transmitter and do HDLC: KISS, 6PACK, the TNC7multi and the PR430
//! transceiver on a serial port, the AATiS modems on the USB, Direwolf (KISS over TCP), AGWPE servers (over TCP),
//! the soundmodem (the sound card). Paxon runs layer 2 itself; this module adds the serial port, the TCP
//! connection, the settings and the device thread that drives a [`Protocol`]
//! ([`crate::kiss::Kiss`], [`crate::sixpack::Sixpack`],
//! [`crate::tnc7multi::Tnc7multi`], [`crate::pr430::Pr430`],
//! [`crate::aatis::Aatis`], [`crate::agwpe::Agwpe`], [`crate::soundmodem::Soundmodem`]).
//!
//! The device thread waits on one channel: bytes from the reader thread, frames to send, close.
//! Each protocol step returns what to write, the frames received and a new status ([`Output`]).

use std::io::{self, ErrorKind, Read, Write};
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::TestSignal;
use crate::aatis::Aatis;
use crate::agwpe::{self, Agwpe};
use crate::kiss::Kiss;
use crate::kiss::mode::KissMode;
use crate::launch::{self, Launch, Launcher, Started};
use crate::line::{self, LineSettings, Peers};
use crate::pr430::{self, Pr430};
use crate::shutdown::{CloseLimits, Handle, StopFlags};
use crate::sixpack::Sixpack;
use crate::srp::Srp;
use crate::tnc7multi::{self, Tnc7multi};
use crate::{
    ChannelAccess, DEFAULT_AX25_PARAMS, Detail, Device, DeviceEvent, DeviceStatus, EventSink,
    KissChecksum, OpenError, REOPEN_INTERVAL, RadioSetting, StreamError, is_gone,
};

#[cfg(windows)]
mod overlapped;
mod protocol;
mod serial;

#[cfg(test)]
use serial::{SerialWriter, mac_ports, tidy_ports, wait_until_sent};

pub use protocol::{Output, Pending, Protocol, SampleRates};
pub use serial::{
    Rts, com_number, list_serial_ports, normalize_port_name, open_serial, sort_ports,
};

pub const DEFAULT_BAUDRATE: u32 = 9600;
/// Offered in the settings dialog.
pub const BAUDRATES: [u32; 8] = [1200, 4800, 9600, 19200, 38400, 57600, 115200, 230400];

/// A write of which nothing is taken for this time fails (hardware handshake stuck).
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// A read returns after this without bytes, so that the reader thread sees when to end.
pub const READ_TIMEOUT: Duration = Duration::from_millis(100);

/// The protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TncKind {
    Kiss,
    Sixpack,
    /// A ring of TNCs with the Serial Ring Protocol ([`crate::srp`]): `kiss_port` is the port
    /// of the ring.
    Srp,
    /// The TNC7multi in its FlexNet mode ([`crate::tnc7multi`]), and the settings of its modem.
    Tnc7multi(tnc7multi::Modem),
    /// AS296 or AS607 of AATiS on the USB: `port` names the modem ([`crate::aatis::list_modems`],
    /// empty for the first one found), `baudrate` the mode ([`crate::aatis::MODES`]).
    Aatis,
    /// 6PACK with the commands of the PR430, and what to set on the transceiver.
    Pr430(pr430::Radio),
    /// The software TNC Direwolf, KISS over TCP: `port` is its address "host:port"
    /// ([`tcp_address`]), `kiss_port` its radio channel; the baud rate and RTS/CTS are unused.
    /// Any other program that offers KISS over TCP works as well.
    Direwolf,
    /// The AGW Packet Engine or another program with its TCP interface ([`crate::agwpe`]):
    /// `port` is its address "host:port", `kiss_port` its radio port (0 for the first),
    /// [`TncParams::login`] user and password; the TNC parameters are unused.
    Agwpe,
    /// The soundmodem: a sound card as the modem ([`crate::soundmodem`]); `baudrate` is the
    /// mode, [`TncParams::sound`] holds the devices and the PTT.
    Soundmodem,
}

impl TncKind {
    pub fn name(self) -> &'static str {
        match self {
            TncKind::Sixpack => "6PACK",
            TncKind::Srp => "SRP",
            TncKind::Tnc7multi(_) => "TNC7multi",
            TncKind::Aatis => "AATiS",
            TncKind::Pr430(_) => "PR430",
            // (with an address in place of the serial port)
            TncKind::Kiss | TncKind::Direwolf => "KISS",
            TncKind::Agwpe => "AGWPE",
            TncKind::Soundmodem => "Soundmodem",
        }
    }

    /// TXTAIL and "send parameters" apply, and the KISS port as such (shown in the dialog,
    /// stored; 6PACK has the number of its TNC there).
    pub fn kiss_options(self) -> bool {
        matches!(self, TncKind::Kiss | TncKind::Direwolf)
    }
}

/// Settings of a TNC device (stored as `Port`, `Baudrate`, `RtsCts`, `TxDelay`,
/// `Persistence`, `SlotTime`, `TxTail`, `FullDuplex`, `KissPort`, `SendParams`, `Parameters`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TncParams {
    /// "COM3", "/dev/ttyUSB0"
    pub port: String,
    /// The name shown in place of the port; empty for none.
    pub name: String,
    pub baudrate: u32,
    pub rts_cts: bool,
    /// 10 ms
    pub tx_delay: u8,
    pub persistence: u8,
    /// 10 ms
    pub slot_time: u8,
    /// 10 ms (KISS)
    pub tx_tail: u8,
    pub full_duplex: bool,
    /// Port of a TNC with several, 0..15 (KISS); the number of the TNC in its ring, 0..6
    /// (6PACK); the port of the ring, 0..15 (SRP); the radio port of the server, 0 for the first (AGWPE).
    pub kiss_port: u8,
    /// The checksum of the data frames between computer and TNC (KISS).
    pub checksum: KissChecksum,
    /// The TNC tells when each frame has gone out (KISS with ACKMODE); not together with a
    /// checksum.
    pub ack: bool,
    /// How the TNC is switched into KISS and out of it (KISS).
    pub mode: KissMode,
    /// Send TXDELAY and the others to the TNC (KISS).
    pub send_params: bool,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
    /// Direwolf: the program started when it does not run on this computer; None: it is not
    /// started.
    pub launch: Option<Launch>,
    /// The soundmodem: the sound devices, the PTT and the transmit level.
    pub sound: Option<crate::soundmodem::SoundParams>,
    /// AGWPE: user and password, for a server that asks for them.
    pub login: Option<agwpe::Login>,
}

impl Default for TncParams {
    fn default() -> Self {
        TncParams {
            port: String::new(),
            name: String::new(),
            baudrate: DEFAULT_BAUDRATE,
            rts_cts: false,
            tx_delay: 25,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            kiss_port: 0,
            checksum: KissChecksum::None,
            ack: false,
            mode: KissMode::default(),
            send_params: true,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
            launch: None,
            sound: None,
            login: None,
        }
    }
}

impl TncParams {
    /// Shown as the radio channel's name: the kind and the device's name. Without one the port;
    /// a port of a multi-port KISS TNC, a port of an SRP ring or a TNC of a 6PACK ring other than
    /// the first with its number ("6PACK COM3 #1").
    pub fn radio_name(&self, kind: TncKind) -> String {
        let name = self.name.trim();
        match kind {
            _ if !name.is_empty() => format!("{} {name}", kind.name()),
            TncKind::Aatis if self.port.is_empty() => kind.name().to_string(),
            TncKind::Soundmodem => crate::soundmodem::radio_name(self),
            TncKind::Kiss | TncKind::Sixpack | TncKind::Srp if self.kiss_port > 0 => {
                format!("{} {} #{}", kind.name(), self.port, self.kiss_port)
            }
            // the server counts its radio ports from 1
            TncKind::Agwpe if self.kiss_port > 0 => {
                format!("{} {} #{}", kind.name(), self.port, u32::from(self.kiss_port) + 1)
            }
            _ => format!("{} {}", kind.name(), self.port),
        }
    }

    /// Stored (UI channel, connect history): the port, which only one device can have, with
    /// the KISS port, the port of an SRP ring or the TNC of a 6PACK ring (not for the first TNC, whose id stays as it
    /// was).
    pub fn radio_id(&self, kind: TncKind) -> String {
        match kind {
            TncKind::Kiss => format!("KISS:{}:{}", self.port, self.kiss_port),
            TncKind::Sixpack if self.kiss_port > 0 => {
                format!("6PACK:{}:{}", self.port, self.kiss_port)
            }
            TncKind::Sixpack => format!("6PACK:{}", self.port),
            TncKind::Srp => format!("SRP:{}:{}", self.port, self.kiss_port),
            TncKind::Tnc7multi(_) => format!("TNC7MULTI:{}", self.port),
            TncKind::Aatis => format!("AATIS:{}", self.port),
            TncKind::Pr430(_) => format!("PR430:{}", self.port),
            TncKind::Direwolf => format!("DIREWOLF:{}:{}", self.port, self.kiss_port),
            TncKind::Agwpe => format!("AGWPE:{}:{}", self.port, u32::from(self.kiss_port) + 1),
            TncKind::Soundmodem => crate::soundmodem::radio_id(self),
        }
    }

    /// Status text when ready.
    pub fn ready_text(&self) -> String {
        format!("{}, {}", self.port, self.baudrate)
    }

    /// Status text when ready, as the device of `kind` has it: the port and the baud rate, the
    /// modem and its mode (AATiS), the address (Direwolf, AGWPE).
    pub fn ready_text_for(&self, kind: TncKind) -> String {
        match kind {
            TncKind::Aatis => crate::aatis::ready_text(self),
            TncKind::Soundmodem => crate::soundmodem::ready_text(self),
            TncKind::Direwolf | TncKind::Agwpe => self.port.clone(),
            TncKind::Kiss
            | TncKind::Sixpack
            | TncKind::Srp
            | TncKind::Tnc7multi(_)
            | TncKind::Pr430(_) => self.ready_text(),
        }
    }

    /// The device has to be opened again for `new` (otherwise only its name and the layer 2
    /// parameters change).
    pub fn needs_restart(&self, new: &TncParams) -> bool {
        fn transport(p: &TncParams) -> impl PartialEq + '_ {
            (
                &p.port,
                p.baudrate,
                p.rts_cts,
                p.tx_delay,
                p.persistence,
                p.slot_time,
                p.tx_tail,
                p.full_duplex,
                p.kiss_port,
                p.send_params,
                (p.checksum, p.ack, &p.mode, &p.launch, &p.sound, &p.login),
            )
        }
        transport(self) != transport(new)
    }

    /// Takes another channel access ([`Device::set_access`]).
    pub fn set_access(&mut self, access: ChannelAccess) {
        let ChannelAccess { tx_delay, persistence, slot_time, tx_tail, .. } = access;
        let ChannelAccess { full_duplex, send_params, level, emphasis, .. } = access;
        (self.tx_delay, self.persistence, self.slot_time) = (tx_delay, persistence, slot_time);
        (self.tx_tail, self.full_duplex, self.send_params) = (tx_tail, full_duplex, send_params);
        if let Some(s) = &mut self.sound {
            (s.level, s.emphasis) = (level, emphasis);
        }
    }
}

/// The byte stream to the TNC: a reader that returns after a while without bytes
/// (`TimedOut`/`WouldBlock`), and a writer.
pub struct Link {
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
    /// The other devices on a shared serial port ([`crate::line::open`]).
    pub peers: Option<Peers>,
    /// A sound card: the stream is its samples ([`crate::soundmodem::open`]).
    pub sample_rates: Option<SampleRates>,
    /// The names of its two devices ([`Protocol::set_sound_devices`]).
    pub sound_devices: Option<(String, String)>,
    /// How long a write is tried before it fails ([`WRITE_TIMEOUT`]; shorter in the tests).
    pub(crate) write_limit: Duration,
}

impl Link {
    /// A byte stream of the device alone.
    pub fn new(reader: Box<dyn Read + Send>, writer: Box<dyn Write + Send>) -> Link {
        Link {
            reader,
            writer,
            peers: None,
            sample_rates: None,
            sound_devices: None,
            write_limit: WRITE_TIMEOUT,
        }
    }
}

/// The TCP port on which Direwolf offers KISS unless its configuration says otherwise
/// (`KISSPORT`).
pub const DIREWOLF_PORT: u16 = 8001;

/// How long a TCP connection to a TNC program may take to come up, for each address of its
/// name.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a TCP connection to a TNC program is silent before the system asks whether the
/// other end is still there, and the time between the questions when it does not answer (the
/// system gives up after about ten).
#[cfg(not(target_family = "wasm"))]
const KEEPALIVE: Duration = Duration::from_secs(60);
#[cfg(not(target_family = "wasm"))]
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);

/// The address "host:port" of a TNC program; an IPv6 address in brackets, empty without a
/// host.
pub fn tcp_address(host: &str, port: u16) -> String {
    let host = host.trim();
    if host.is_empty() {
        String::new()
    } else if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// The address in a port name that is none of this computer but "host:port"
/// ("pxdragon-lan:3000"); None for serial ports, pipes and device files.
pub fn network_address(port: &str) -> Option<&str> {
    let port = port.trim();
    let (host, number) = port.rsplit_once(':')?;
    let named = !host.is_empty() && !host.contains(['/', '\\']);
    (named && number.parse::<u16>().is_ok_and(|n| n > 0)).then_some(port)
}

/// Connects to a TNC program over TCP (Direwolf's KISS port, an AGWPE server), trying each address the name
/// resolves to. A read without bytes returns after `read_timeout`; a write that the program
/// does not take times out after [`READ_TIMEOUT`] (and `write_all` tries again). A computer
/// that is gone without a word is noticed by the keepalive (`KEEPALIVE`): KISS itself asks
/// for nothing, so a station that only listens would wait for ever.
pub fn open_tcp(address: &str, read_timeout: Duration) -> Result<Link, OpenError> {
    open_tcp_unless(address, read_timeout, &|| false)
}

/// As [`open_tcp`]; no further address is tried once the device is closed (`stopped`).
fn open_tcp_unless(
    address: &str,
    read_timeout: Duration,
    stopped: &dyn Fn() -> bool,
) -> Result<Link, OpenError> {
    use std::net::{TcpStream, ToSocketAddrs};

    if address.is_empty() {
        return Err(OpenError::NoPort);
    }
    let fail = |source| OpenError::Connect { address: address.to_string(), source };
    let mut last = io::Error::new(ErrorKind::NotFound, "no address");
    for a in address.to_socket_addrs().map_err(fail)? {
        match TcpStream::connect_timeout(&a, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream.set_nodelay(true).map_err(fail)?;
                // (a system without it: as before)
                #[cfg(not(target_family = "wasm"))]
                let _ = socket2::SockRef::from(&stream).set_tcp_keepalive(
                    &socket2::TcpKeepalive::new()
                        .with_time(KEEPALIVE)
                        .with_interval(KEEPALIVE_INTERVAL),
                );
                stream.set_read_timeout(Some(read_timeout)).map_err(fail)?;
                stream.set_write_timeout(Some(READ_TIMEOUT)).map_err(fail)?;
                let writer = stream.try_clone().map_err(fail)?;
                return Ok(Link::new(Box::new(stream), Box::new(writer)));
            }
            Err(e) => last = e,
        }
        if stopped() {
            break;
        }
    }
    Err(fail(last))
}

/// Once the device is closing, a TNC that holds the handshake gets this long (from the
/// close on) to take what was handed over before.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

/// Once the device is closing, a modem whose queue is here ([`Protocol::pending`]) gets this
/// long to find the channel free for the frames handed over before.
const CLOSE_SEND: Duration = Duration::from_millis(3500);
/// A transmission begun by then is finished, but the device ends after this long.
const CLOSE_SENT: Duration = Duration::from_secs(10);
/// While it is closing the device thread looks at its limits this often.
const CLOSE_POLL: Duration = Duration::from_millis(100);

/// The pause after a write that took nothing, for a port that reports it without waiting.
pub(crate) const WRITE_PAUSE: Duration = Duration::from_millis(1);

/// Writes all bytes; retries while the port only times out, up to [`WRITE_TIMEOUT`] since it
/// last took some (a window of frames can take longer than that at 1200 baud). Under
/// Windows a serial port that times out reports success with no bytes taken (`Ok(0)`), not an
/// error: that is a timeout as well.
pub(crate) fn write_all(w: &mut dyn Write, data: &[u8]) -> Result<(), StreamError> {
    write_until(w, data, || None, WRITE_TIMEOUT)
}

/// As [`write_all`], with `limit` instead of [`WRITE_TIMEOUT`] (shorter in the tests); once
/// the device is closing (`stopped_at`), gives up when the TNC holds the handshake past
/// [`CLOSE_GRACE`] after the close, so that the close does not wait for it. `data` (whole
/// frames) goes out whole or not at all: once the TNC has taken a part of it, the rest gets
/// the full `limit`, so that no frame is cut off.
fn write_until(
    w: &mut dyn Write,
    data: &[u8],
    stopped_at: impl Fn() -> Option<Instant>,
    limit: Duration,
) -> Result<(), StreamError> {
    let mut taken = Instant::now();
    let mut rest = data;
    while !rest.is_empty() {
        match w.write(rest) {
            Ok(0) => std::thread::sleep(WRITE_PAUSE),
            Ok(n) => {
                rest = &rest[n..];
                taken = Instant::now();
                continue;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(e) => return Err(StreamError::Write(e)),
        }
        let untouched = rest.len() == data.len();
        let grace_over = stopped_at().is_some_and(|t| t.elapsed() >= CLOSE_GRACE);
        if taken.elapsed() >= limit || (untouched && grace_over) {
            return Err(StreamError::WriteTimeout);
        }
    }
    w.flush().map_err(StreamError::Write)
}

/// Port names that are no serial port: a named pipe (Windows), a FIFO or pty (Unix). A read
/// returns after its timeout without bytes as on a serial port.
mod stream {
    #[cfg(unix)]
    use std::fs::File;

    use super::*;

    /// The pause between two looks for bytes where the system does not tell of them.
    #[cfg(unix)]
    const LOOK: Duration = Duration::from_millis(5);

    /// Reads and writes without blocking; waits for the system to tell that it goes on.
    #[cfg(unix)]
    struct Unblocked {
        file: File,
        /// A read without bytes, or a write that takes none, returns after this.
        timeout: Duration,
    }

    #[cfg(unix)]
    impl Unblocked {
        /// Tries `go` until it does not block any more, `timeout` at most.
        fn waited(
            &mut self,
            events: libc::c_short,
            mut go: impl FnMut(&mut File) -> io::Result<usize>,
        ) -> io::Result<usize> {
            let until = Instant::now() + self.timeout;
            let mut told = false;
            loop {
                match go(&mut self.file) {
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                    r => return r,
                }
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(ErrorKind::TimedOut.into());
                }
                // (told that it goes on, and it did not)
                if told {
                    thread::sleep(LOOK.min(left));
                }
                told = wait_for(&self.file, events, left);
            }
        }
    }

    /// Waits until the system tells one of `events` of `file`, or an error, for `limit` at
    /// most. True if it did, or cannot (macOS has devices it does not tell of).
    #[cfg(unix)]
    fn wait_for(file: &File, events: libc::c_short, limit: Duration) -> bool {
        use std::os::unix::io::AsRawFd;

        let mut asked = libc::pollfd { fd: file.as_raw_fd(), events, revents: 0 };
        // (rounded up, so as not to go round in the last millisecond)
        let ms = limit.as_millis().min(60_000) as libc::c_int + 1;
        // SAFETY: one entry, whose descriptor belongs to `file`
        unsafe { libc::poll(&raw mut asked, 1, ms) != 0 }
    }

    #[cfg(unix)]
    impl Read for Unblocked {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.waited(libc::POLLIN, |f| f.read(buf))
        }
    }

    #[cfg(unix)]
    impl Write for Unblocked {
        /// (`write_all` tries again after a time-out)
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.waited(libc::POLLOUT, |f| f.write(buf))
        }

        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }

    /// A name starting with `\\` that is no character device: opened as it is.
    #[cfg(windows)]
    pub fn open_unless_serial(port: &str, timeout: Duration) -> Result<Option<Link>, OpenError> {
        use std::fs::OpenOptions;
        use std::os::windows::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;

        use super::overlapped::Duplex;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OVERLAPPED, FILE_TYPE_CHAR, FILE_TYPE_PIPE, GetFileType,
        };

        if !port.starts_with(r"\\") {
            return Ok(None);
        }
        let fail = |source| OpenError::File { port: port.to_string(), source };
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        // (at once as a pipe is needed: opened twice it would be the next one to connect)
        let file = options.clone().custom_flags(FILE_FLAG_OVERLAPPED).open(port).map_err(fail)?;
        // SAFETY: the handle belongs to `file`, which lives until the end of the call
        match unsafe { GetFileType(file.as_raw_handle()) } {
            // a serial port: closed here, opened again with its settings
            FILE_TYPE_CHAR => Ok(None),
            FILE_TYPE_PIPE => {
                let reader = Duplex::new(file, timeout).map_err(fail)?;
                let writer = reader.try_clone().map_err(fail)?;
                Ok(Some(Link::new(Box::new(reader), Box::new(writer))))
            }
            _ => {
                drop(file);
                let file = options.open(port).map_err(fail)?;
                let writer = file.try_clone().map_err(fail)?;
                Ok(Some(Link::new(Box::new(file), Box::new(writer))))
            }
        }
    }

    #[cfg(not(windows))]
    pub fn open_unless_serial(_port: &str, _: Duration) -> Result<Option<Link>, OpenError> {
        Ok(None)
    }

    #[cfg(windows)]
    pub fn open_after_serial_failed(_port: &str, _: Duration) -> Option<Link> {
        None
    }

    /// A FIFO, or a character device that is no serial port (see [`no_serial_port`]). A real
    /// serial port is not opened this way: there the failure was a setting the port refused
    /// (the baud rate), and carrying bytes without line settings would hide it.
    #[cfg(unix)]
    pub fn open_after_serial_failed(port: &str, timeout: Duration) -> Option<Link> {
        use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};

        let kind = std::fs::metadata(port).ok()?.file_type();
        if !(kind.is_fifo() || kind.is_char_device()) {
            return None;
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(port)
            .ok()?;
        if kind.is_char_device() && !no_serial_port(&file) {
            return None;
        }
        let writer = file.try_clone().ok()?;
        let reader = Unblocked { file, timeout };
        let writer = Unblocked { file: writer, timeout: READ_TIMEOUT };
        Some(Link::new(Box::new(reader), Box::new(writer)))
    }

    /// The character device is no terminal, or a terminal without modem lines: a pty, on
    /// which opening as a serial port fails when DTR is set (`TIOCMBIS` gives `ENOTTY`).
    #[cfg(unix)]
    pub(super) fn no_serial_port(file: &File) -> bool {
        use std::os::unix::io::AsRawFd;

        let fd = file.as_raw_fd();
        let mut lines: libc::c_int = 0;
        // SAFETY: the descriptor belongs to `file`; TIOCMGET writes one int to `lines`
        unsafe {
            libc::isatty(fd) == 0
                || (libc::ioctl(fd, libc::TIOCMGET, &raw mut lines) == -1
                    && io::Error::last_os_error().raw_os_error() == Some(libc::ENOTTY))
        }
    }

    #[cfg(not(any(windows, unix)))]
    pub fn open_after_serial_failed(_port: &str, _: Duration) -> Option<Link> {
        None
    }
}

enum Command {
    Input(Vec<u8>),
    /// From the reader thread: the port has failed.
    Failed(StreamError),
    Send(Vec<Vec<u8>>),
    Calibrate(u32),
    TestSignal(TestSignal, u32),
    /// The DAMA state has changed ([`Changed::dama`]).
    Dama,
    /// What is set on the transceiver has changed ([`Changed::radio`]).
    Radio,
    /// The channel access has changed ([`Changed::access`]).
    Access,
    /// From [`Device::close`], after the stop flag: the commands before it are done.
    Close,
}

/// A running KISS, 6PACK or SRP device.
pub struct TncDevice(Handle<Command>, Arc<Changed>);

/// What has been changed on the running device; outlasts a reopen of the port.
#[derive(Default)]
struct Changed {
    /// DAMA on (see [`Device::set_dama`]).
    dama: AtomicBool,
    /// What is set on the transceiver ([`Device::set_radio`]).
    radio: Mutex<Option<RadioSetting>>,
    /// The channel access ([`Device::set_access`]).
    access: Mutex<Option<ChannelAccess>>,
}

/// What a lock of [`Changed`] holds.
fn held<T>(m: &Mutex<Option<T>>) -> MutexGuard<'_, Option<T>> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the device thread needs besides the protocol and the link.
struct Names {
    radio_name: String,
    radio_id: String,
    ready_text: String,
    changed: Arc<Changed>,
}

/// A new protocol object for `kind`: each run on a port (also after the port has been opened
/// again) starts with the state of a fresh one (6PACK: the TNC is detected again).
pub fn new_protocol(kind: TncKind, params: &TncParams) -> Box<dyn Protocol> {
    match kind {
        TncKind::Kiss => Box::new(Kiss::new(params)),
        TncKind::Sixpack => Box::new(Sixpack::new(params)),
        TncKind::Srp => Box::new(Srp::new(params)),
        TncKind::Tnc7multi(modem) => Box::new(Tnc7multi::new(params, modem)),
        TncKind::Aatis => Box::new(Aatis::new(params)),
        TncKind::Pr430(radio) => Box::new(Pr430::new(params, radio)),
        TncKind::Direwolf => Box::new(Kiss::direwolf(params)),
        TncKind::Agwpe => Box::new(Agwpe::new(params)),
        TncKind::Soundmodem => Box::new(crate::soundmodem::Soundmodem::new(params)),
    }
}

/// How long a TNC program just started gets to take the connection before the device waits
/// [`REOPEN_INTERVAL`] for the next try.
const LAUNCH_WAIT: Duration = Duration::from_secs(3);

/// Opens the connection to Direwolf; when nobody listens and the settings say so
/// ([`TncParams::launch`], an address of this computer), starts Direwolf first
/// ([`Launcher`]) and gives it [`LAUNCH_WAIT`] to listen. A device closed meanwhile starts
/// nothing any more.
fn direwolf_open(
    params: &TncParams,
    events: EventSink,
) -> impl FnMut(&StopFlags) -> Result<Link, OpenError> + Send + 'static {
    let address = params.port.clone();
    let launcher = params.launch.clone().filter(|_| launch::is_local(&address)).map(Launcher::new);
    direwolf_open_with(address, launcher, events)
}

/// As [`direwolf_open`] with the launcher given (tests).
fn direwolf_open_with<S>(
    address: String,
    mut launcher: Option<Launcher<S>>,
    events: EventSink,
) -> impl FnMut(&StopFlags) -> Result<Link, OpenError> + Send + 'static
where
    S: FnMut(&Launch) -> std::io::Result<std::process::Child> + Send + 'static,
{
    move |flags| {
        let connect = || open_tcp_unless(&address, READ_TIMEOUT, &|| flags.stopped());
        let failed = match connect() {
            Ok(link) => return Ok(link),
            Err(e) => e,
        };
        let Some(launcher) = launcher.as_mut().filter(|_| !flags.stopped()) else {
            return Err(failed);
        };
        if let Some(status) = launcher.ended() {
            events.send(DeviceEvent::Debug(format!("Direwolf beendet: {status}")));
        }
        match launcher.after_failure(Instant::now()) {
            Ok(Started::No) => Err(failed),
            Ok(Started::Yes(line)) => {
                events.send(DeviceEvent::Debug(format!("Direwolf gestartet: {line}")));
                let until = Instant::now() + LAUNCH_WAIT;
                let mut last = failed;
                while Instant::now() < until && !flags.stopped() {
                    std::thread::sleep(Duration::from_millis(250));
                    match connect() {
                        Ok(link) => return Ok(link),
                        Err(e) => last = e,
                    }
                }
                Err(last)
            }
            Err(source) => Err(OpenError::Launch { program: launcher.command_line(), source }),
        }
    }
}

/// Waits `pause` before a port that has gone is opened again. What comes meanwhile is dropped:
/// frames for links that are lost, what the reader of the old port still reported. False if
/// the device is closed meanwhile.
fn wait_to_reopen(rx: &Receiver<Command>, flags: &StopFlags, pause: Duration) -> bool {
    let until = Instant::now() + pause;
    loop {
        if flags.stopped() {
            return false;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        match rx.recv_timeout(left) {
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return false,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

impl TncDevice {
    /// Starts the device thread on the serial port of `params`. It reports `Init`, then
    /// `Opened` and `Ready` (6PACK, SRP, TNC7multi: `Init` with a note while the TNC does not answer), or
    /// `Error`. A port that goes away while the device runs (USB adapter pulled, [`is_gone`])
    /// or takes nothing for ten seconds is opened again every [`REOPEN_INTERVAL`] (status
    /// `Error` with [`Detail::Reopening`] meanwhile); once it is back the device starts afresh (KISS parameters sent again) and
    /// reports `Opened` and `Ready` again. An AATiS modem is looked for on the USB
    /// ([`crate::aatis::open`]) and opened again after it was unplugged as well. Direwolf and
    /// AGWPE servers are connected to over TCP ([`open_tcp`]); while they do not run, also when
    /// the device starts, the device tries again every [`REOPEN_INTERVAL`].
    pub fn open(kind: TncKind, params: TncParams, events: EventSink) -> Self {
        if kind == TncKind::Aatis {
            let p = params.clone();
            let open = move || crate::aatis::open(&p);
            return Self::open_with(kind, params, events, REOPEN_INTERVAL, open);
        }
        if kind == TncKind::Soundmodem {
            let p = params.clone();
            let open = move || crate::soundmodem::open(&p);
            return Self::open_with(kind, params, events, REOPEN_INTERVAL, open);
        }
        if kind == TncKind::Direwolf {
            let open = direwolf_open(&params, events.clone());
            return Self::open_unless_stopped(kind, params, events, REOPEN_INTERVAL, open);
        }
        if kind == TncKind::Agwpe {
            let address = params.port.clone();
            let open = move |flags: &StopFlags| {
                open_tcp_unless(&address, READ_TIMEOUT, &|| flags.stopped())
            };
            return Self::open_unless_stopped(kind, params, events, REOPEN_INTERVAL, open);
        }
        let open = {
            let (port, baudrate, rts_cts) = (params.port.clone(), params.baudrate, params.rts_cts);
            // the ports of a multi-port KISS TNC or of an SRP ring and the TNCs of a 6PACK ring
            // are devices of their own on one serial port
            let shares = matches!(kind, TncKind::Kiss | TncKind::Sixpack | TncKind::Srp);
            let tag = shares.then_some(params.kiss_port);
            move || {
                if port.is_empty() {
                    return Err(OpenError::NoPort);
                }
                let rts = if rts_cts { Rts::Handshake } else { Rts::On };
                let serial = || open_serial(&port, baudrate, rts, READ_TIMEOUT);
                match tag {
                    Some(tag) => line::open(&port, LineSettings { baudrate, rts }, tag, serial),
                    None => serial(),
                }
            }
        };
        Self::open_with(kind, params, events, REOPEN_INTERVAL, open)
    }

    /// As [`open`](Self::open) with the byte stream that `open` opens, again after it has gone;
    /// `reopen` is the pause before each new try.
    pub fn open_with(
        kind: TncKind,
        params: TncParams,
        events: EventSink,
        reopen: Duration,
        mut open: impl FnMut() -> Result<Link, OpenError> + Send + 'static,
    ) -> Self {
        Self::open_unless_stopped(kind, params, events, reopen, move |_| open())
    }

    /// As [`open_with`](Self::open_with); `open` can see that the device is closed meanwhile.
    fn open_unless_stopped(
        kind: TncKind,
        params: TncParams,
        events: EventSink,
        reopen: Duration,
        open: impl FnMut(&StopFlags) -> Result<Link, OpenError> + Send + 'static,
    ) -> Self {
        let ready_text = params.ready_text_for(kind);
        let init_text = match kind {
            TncKind::Aatis | TncKind::Soundmodem => params.radio_name(kind),
            _ => params.port.clone(),
        };
        let names = Names {
            radio_name: params.radio_name(kind),
            radio_id: params.radio_id(kind),
            ready_text,
            changed: Arc::default(),
        };
        let protocols = move || new_protocol(kind, &params);
        Self::spawn(names, protocols, events, open, init_text, Some(reopen))
    }

    /// Starts the device thread on another byte stream (tests, TCP-KISS later). It ends when the
    /// stream fails.
    pub fn open_link(
        radio_name: String,
        radio_id: String,
        ready_text: String,
        protocol: Box<dyn Protocol>,
        link: Link,
        events: EventSink,
    ) -> Self {
        let names =
            Names { radio_name, radio_id, ready_text: ready_text.clone(), changed: Arc::default() };
        let mut protocol = Some(protocol);
        // without reopening each is taken once
        let protocols = move || protocol.take().expect("one run");
        let mut link = Some(link);
        let open = move |_: &StopFlags| link.take().ok_or(OpenError::NoPort);
        Self::spawn(names, protocols, events, open, ready_text, None)
    }

    fn spawn(
        names: Names,
        mut protocols: impl FnMut() -> Box<dyn Protocol> + Send + 'static,
        events: EventSink,
        mut open: impl FnMut(&StopFlags) -> Result<Link, OpenError> + Send + 'static,
        init_text: String,
        reopen: Option<Duration>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let reader_tx = tx.clone();
        let name = format!("tnc-{}", names.radio_id);
        let changed = Arc::clone(&names.changed);
        let thread = name.clone();
        let run = move |events: EventSink, rx: Receiver<Command>, flags: Arc<StopFlags>| {
            let init = || {
                if !init_text.is_empty() {
                    events.status(DeviceStatus::Init, Detail::Text(init_text.clone()));
                }
            };
            init();
            let first = open(&flags);
            // the port has gone (or a TNC program does not run yet): it is opened again until
            // it is back or the device is closed
            let mut open_again = |mut cause: Detail, pause: Duration| loop {
                events.status(DeviceStatus::Error, Detail::Reopening(Box::new(cause)));
                if !wait_to_reopen(&rx, &flags, pause) {
                    return None;
                }
                init();
                match open(&flags) {
                    Ok(link) => return Some(link),
                    // (the status names it: nothing for the log each time)
                    Err(e) => cause = Detail::from(&e),
                }
            };
            let mut link = match first {
                Ok(link) => Some(link),
                Err(e) => match reopen {
                    Some(pause) if e.retry() => open_again(Detail::from(&e), pause),
                    _ => {
                        events.status(DeviceStatus::Error, Detail::from(&e));
                        None
                    }
                },
            };
            while let Some(l) = link.take() {
                let failure = run(&names, protocols(), l, &events, &rx, reader_tx.clone(), &flags);
                let Some(e) = failure else { break };
                match reopen {
                    Some(pause) if reopens(&e) => link = open_again(Detail::from(&e), pause),
                    _ => {
                        events.status(DeviceStatus::Error, Detail::from(&e));
                    }
                }
            }
            events.send(DeviceEvent::Closed);
        };
        let handle = Handle::spawn_on(tx, rx, name, events, run, |events, e| {
            events.not_started(&thread, &e)
        });
        TncDevice(handle, changed)
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for TncDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(Command::Send(frames))
    }

    fn calibrate(&self, minutes: u32) {
        self.0.send(Command::Calibrate(minutes));
    }

    fn test_signal(&self, signal: TestSignal, seconds: u32) {
        self.0.send(Command::TestSignal(signal, seconds));
    }

    fn set_dama(&self, on: bool) {
        if self.1.dama.swap(on, Ordering::Relaxed) != on {
            self.0.send(Command::Dama);
        }
    }

    fn set_radio(&self, radio: RadioSetting) {
        *held(&self.1.radio) = Some(radio);
        self.0.send(Command::Radio);
    }

    fn set_access(&self, access: ChannelAccess) {
        *held(&self.1.access) = Some(access);
        self.0.send(Command::Access);
    }

    /// The frames handed over before still go out while the TNC takes them; a TNC that holds
    /// the handshake gets `CLOSE_GRACE` for them, frames it has not begun to take by then are
    /// dropped whole. A modem that waits for a free channel here (soundmodem, AATiS) gets
    /// `CLOSE_SEND` for that, and what it has begun to send goes out.
    /// A thread that does not end in time is left
    /// running; it closes the port when it gets to it.
    fn close(&mut self) {
        self.0.close_waking(Command::Close);
    }
}

/// Dropped without [`Device::close`]: the thread still needs the wake command, it does not
/// look at the stop flag while it waits for commands.
impl Drop for TncDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// The device thread once the link is open. Returns the failure of the port that ended it;
/// None when the device was closed (a write given up while closing is no failure of the
/// port).
fn run(
    names: &Names,
    mut protocol: Box<dyn Protocol>,
    link: Link,
    events: &EventSink,
    rx: &Receiver<Command>,
    reader_tx: Sender<Command>,
    flags: &StopFlags,
) -> Option<StreamError> {
    let Link { reader, mut writer, peers, sample_rates, sound_devices, write_limit } = link;
    if let Some(peers) = peers {
        protocol.set_peers(peers);
    }
    if let Some(rates) = sample_rates {
        protocol.set_sample_rates(rates);
    }
    if let Some((input, output)) = sound_devices {
        protocol.set_sound_devices(&input, &output);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let stop = Arc::clone(&stop);
        let spawned = thread::Builder::new()
            .name(format!("tnc-rx-{}", names.radio_id))
            .spawn(move || read_loop(reader, &stop, &reader_tx));
        // nothing would read the port: it fails as a port that cannot be read
        match spawned {
            Ok(reader) => reader,
            Err(e) => return Some(StreamError::Read(e)),
        }
    };

    let mut writer = LimitedWriter { writer: writer.as_mut(), limit: write_limit };
    let failure = drive(names, protocol.as_mut(), &mut writer, events, rx, flags);

    stop.store(true, Ordering::Relaxed);
    let _ = reader.join();
    failure.filter(|_| !flags.stopped())
}

/// Whether the device opens its port again after `e`: the port has gone, or the TNC has taken
/// nothing for [`WRITE_TIMEOUT`] (it holds the handshake, hangs or is switched off) and may do
/// so again.
fn reopens(e: &StreamError) -> bool {
    is_gone(e) || matches!(e, StreamError::WriteTimeout)
}

/// The writer of a [`Link`] with its limit.
struct LimitedWriter<'a> {
    writer: &'a mut dyn Write,
    limit: Duration,
}

/// Hands what a protocol step produced on. Err: the port has failed.
fn flush(
    out: &mut Output,
    writer: &mut LimitedWriter,
    events: &EventSink,
    flags: &StopFlags,
) -> Result<(), StreamError> {
    let o = std::mem::take(out);
    for d in o.debug {
        events.send(DeviceEvent::Debug(d));
    }
    for f in o.frames {
        events.send(DeviceEvent::Frame(f));
    }
    if let Some((s, t)) = o.status {
        events.status(s, t);
    }
    if let Some(s) = o.signal {
        events.send(DeviceEvent::Signal(s));
    }
    if let Some(w) = o.waterfall {
        events.send(DeviceEvent::Waterfall(w));
    }
    for f in o.frames_out {
        events.send(DeviceEvent::FramesOut(f));
    }
    if let Some(r) = o.radio {
        events.send(DeviceEvent::Radio(r));
    }
    if !o.write.is_empty() {
        write_until(writer.writer, &o.write, || flags.stopped_at(), writer.limit)?;
    }
    if let Some(e) = o.failed {
        return Err(StreamError::Agwpe(e));
    }
    Ok(())
}

/// The loop of the device thread; returns the failure that ended it.
fn drive(
    names: &Names,
    protocol: &mut dyn Protocol,
    writer: &mut LimitedWriter,
    events: &EventSink,
    rx: &Receiver<Command>,
    flags: &StopFlags,
) -> Option<StreamError> {
    let Changed { dama, radio, access } = &*names.changed;
    let (radio, access) = (|| *held(radio), || *held(access));
    let mut out = Output::default();
    if let Some(a) = access() {
        protocol.set_access(a, &mut out);
    }
    let started_at = Instant::now();
    protocol.start(started_at, &mut out);
    if dama.load(Ordering::Relaxed) {
        protocol.set_dama(true, &mut out);
    }
    if let Some(r) = radio() {
        protocol.set_radio(r);
    }
    if let Err(e) = flush(&mut out, writer, events, flags) {
        return Some(e);
    }
    let start_wait = protocol.start_wait();
    let mut opened = false;
    let mut closing: Option<Instant> = None;
    let mut waiting = false;

    loop {
        let now = Instant::now();
        if let Some(since) = closing {
            let waited = now.duration_since(since);
            let more = match protocol.pending(now) {
                Pending::Nothing => false,
                Pending::Waiting => waited < CLOSE_SEND,
                Pending::Sending => waited < CLOSE_SENT,
            };
            if !more || flags.abandoned() {
                return None;
            }
            flags.alive();
        }
        let mut wait = None;
        if !opened {
            let prepared = protocol.prepare(now, &mut out);
            if let Err(e) = flush(&mut out, writer, events, flags) {
                return Some(e);
            }
            let waited = now.duration_since(started_at);
            if protocol.started() || waited >= start_wait {
                opened = true;
                events.send(DeviceEvent::Opened {
                    radio_name: names.radio_name.clone(),
                    radio_id: names.radio_id.clone(),
                });
                // a TNC that has not answered is not ready: the protocol reports its status
                // from `service`, right below
                if protocol.started() {
                    events.status(DeviceStatus::Ready, Detail::Text(names.ready_text.clone()));
                }
            } else {
                let left = start_wait - waited;
                wait = Some(prepared.map_or(left, |p| p.min(left)));
            }
        }
        if opened {
            wait = protocol.service(now, &mut out);
            if let Err(e) = flush(&mut out, writer, events, flags) {
                return Some(e);
            }
            if protocol.waiting(now) != waiting {
                waiting = !waiting;
                events.send(DeviceEvent::Waiting(waiting));
            }
        }

        if closing.is_some() {
            wait = Some(wait.unwrap_or(CLOSE_POLL).min(CLOSE_POLL));
        }
        let cmd = match wait {
            Some(w) => rx.recv_timeout(w),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        match cmd {
            Ok(Command::Input(data)) => protocol.input(&data, now, &mut out),
            Ok(Command::Send(frames)) => {
                // layer 2 only sends once the device is ready
                if opened && closing.is_none() {
                    protocol.send(&frames, now, &mut out);
                }
            }
            Ok(Command::Calibrate(minutes)) => {
                if opened && closing.is_none() {
                    protocol.calibrate(minutes, now, &mut out);
                }
            }
            Ok(Command::TestSignal(signal, seconds)) => {
                if opened && closing.is_none() {
                    protocol.test_signal(signal, seconds, now);
                }
            }
            Ok(Command::Dama) => protocol.set_dama(dama.load(Ordering::Relaxed), &mut out),
            Ok(Command::Radio) => {
                if let Some(r) = radio() {
                    protocol.set_radio(r);
                }
            }
            Ok(Command::Access) => {
                if let Some(a) = access() {
                    protocol.set_access(a, &mut out);
                }
            }
            Ok(Command::Failed(e)) => return Some(e),
            Ok(Command::Close) if opened => {
                if closing.is_none() {
                    closing = Some(now);
                    protocol.close(now, &mut out);
                }
            }
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if let Err(e) = flush(&mut out, writer, events, flags) {
            return Some(e);
        }
    }
}

/// The reader thread: bytes from the TNC to the device thread.
fn read_loop(mut reader: Box<dyn Read + Send>, stop: &AtomicBool, tx: &Sender<Command>) {
    let mut buf = [0u8; 4096];
    while !stop.load(Ordering::Relaxed) {
        match reader.read(&mut buf) {
            Ok(0) => {
                let _ = tx.send(Command::Failed(StreamError::Closed));
                return;
            }
            Ok(n) => {
                if tx.send(Command::Input(buf[..n].to_vec())).is_err() {
                    return;
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(e) => {
                let _ = tx.send(Command::Failed(StreamError::Read(e)));
                return;
            }
        }
    }
}

/// An in-memory byte stream for tests: what one side writes, the other reads.
#[cfg(test)]
pub(crate) mod pipe {
    use super::*;

    /// The reading end; returns `TimedOut` after a while without bytes.
    pub struct PipeReader {
        rx: Receiver<Vec<u8>>,
        pending: Vec<u8>,
    }

    /// The writing end.
    #[derive(Clone)]
    pub struct PipeWriter {
        tx: Sender<Vec<u8>>,
    }

    pub fn pipe() -> (PipeWriter, PipeReader) {
        let (tx, rx) = mpsc::channel();
        (PipeWriter { tx }, PipeReader { rx, pending: Vec::new() })
    }

    impl Read for PipeReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pending.is_empty() {
                match self.rx.recv_timeout(Duration::from_millis(20)) {
                    Ok(v) => self.pending = v,
                    Err(RecvTimeoutError::Timeout) => return Err(ErrorKind::TimedOut.into()),
                    Err(RecvTimeoutError::Disconnected) => return Ok(0),
                }
            }
            let n = buf.len().min(self.pending.len());
            buf[..n].copy_from_slice(&self.pending[..n]);
            self.pending.drain(..n);
            Ok(n)
        }
    }

    impl Write for PipeWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.tx.send(buf.to_vec()).map_err(|_| io::Error::from(ErrorKind::BrokenPipe))?;
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tcp_tests;
