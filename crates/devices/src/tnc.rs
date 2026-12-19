//! TNCs that only key the transmitter and do HDLC: KISS, 6PACK and the PR430 transceiver on a
//! serial port, the AATiS modems on the USB, Direwolf (KISS over TCP), the soundmodem (the
//! sound card). Paxon runs layer 2 itself; this module adds the serial port, the TCP
//! connection, the settings and the device thread that drives a [`Protocol`]
//! ([`crate::kiss::Kiss`], [`crate::sixpack::Sixpack`], [`crate::pr430::Pr430`],
//! [`crate::aatis::Aatis`], [`crate::soundmodem::Soundmodem`]).
//!
//! The device thread waits on one channel: bytes from the reader thread, frames to send, close.
//! Each protocol step returns what to write, the frames received and a new status ([`Output`]).

use std::io::{self, ErrorKind, Read, Write};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::aatis::Aatis;
use crate::kiss::Kiss;
use crate::launch::{self, Launch, Launcher, Started};
use crate::line::{self, LineSettings, Peers};
use crate::pr430::{self, Pr430};
use crate::shutdown::{CloseLimits, Handle, StopFlags};
use crate::sixpack::Sixpack;
use crate::{
    DEFAULT_AX25_PARAMS, Detail, Device, DeviceEvent, DeviceStatus, EventSink, OpenError,
    REOPEN_INTERVAL, StreamError, is_gone,
};

pub const DEFAULT_BAUDRATE: u32 = 9600;
/// Offered in the settings dialog.
pub const BAUDRATES: [u32; 8] = [1200, 4800, 9600, 19200, 38400, 57600, 115200, 230400];

/// A write that does not finish in this time fails (hardware handshake stuck).
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(10);
/// A read returns after this without bytes, so that the reader thread sees when to end.
pub const READ_TIMEOUT: Duration = Duration::from_millis(100);

/// The protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TncKind {
    Kiss,
    Sixpack,
    /// AS296 or AS607 of AATiS on the USB: `port` names the modem ([`crate::aatis::list_modems`],
    /// empty for the first one found), `baudrate` the mode ([`crate::aatis::MODES`]).
    Aatis,
    /// 6PACK with the commands of the PR430, and what to set on the transceiver.
    Pr430(pr430::Radio),
    /// The software TNC Direwolf, KISS over TCP: `port` is its address "host:port"
    /// ([`tcp_address`]), `kiss_port` its radio channel; the baud rate and RTS/CTS are unused.
    /// Any other program that offers KISS over TCP works as well.
    Direwolf,
    /// The soundmodem: a sound card as the modem ([`crate::soundmodem`]); `baudrate` is the
    /// mode, [`TncParams::sound`] holds the devices and the PTT.
    Soundmodem,
}

impl TncKind {
    pub fn name(self) -> &'static str {
        match self {
            TncKind::Kiss => "KISS",
            TncKind::Sixpack => "6PACK",
            TncKind::Aatis => "AATiS",
            TncKind::Pr430(_) => "PR430",
            TncKind::Direwolf => "Direwolf",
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
    /// (6PACK).
    pub kiss_port: u8,
    /// Send TXDELAY and the others to the TNC (KISS).
    pub send_params: bool,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
    /// Direwolf: the program started when it does not run on this computer; None: it is not
    /// started.
    pub launch: Option<Launch>,
    /// The soundmodem: the sound devices, the PTT and the transmit level.
    pub sound: Option<crate::soundmodem::SoundParams>,
}

impl Default for TncParams {
    fn default() -> Self {
        TncParams {
            port: String::new(),
            baudrate: DEFAULT_BAUDRATE,
            rts_cts: false,
            tx_delay: 25,
            persistence: 63,
            slot_time: 10,
            tx_tail: 3,
            full_duplex: false,
            kiss_port: 0,
            send_params: true,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
            launch: None,
            sound: None,
        }
    }
}

impl TncParams {
    /// Shown as the radio channel's name; a port of a multi-port KISS TNC or a TNC of a 6PACK
    /// ring other than the first with its number ("6PACK COM3 #1").
    pub fn radio_name(&self, kind: TncKind) -> String {
        match kind {
            TncKind::Aatis if self.port.is_empty() => kind.name().to_string(),
            TncKind::Soundmodem => crate::soundmodem::radio_name(self),
            TncKind::Kiss | TncKind::Sixpack if self.kiss_port > 0 => {
                format!("{} {} #{}", kind.name(), self.port, self.kiss_port)
            }
            _ => format!("{} {}", kind.name(), self.port),
        }
    }

    /// Stored (UI channel, connect history): the port, which only one device can have, with
    /// the KISS port or the TNC of a 6PACK ring (not for the first TNC, whose id stays as it
    /// was).
    pub fn radio_id(&self, kind: TncKind) -> String {
        match kind {
            TncKind::Kiss => format!("KISS:{}:{}", self.port, self.kiss_port),
            TncKind::Sixpack if self.kiss_port > 0 => {
                format!("6PACK:{}:{}", self.port, self.kiss_port)
            }
            TncKind::Sixpack => format!("6PACK:{}", self.port),
            TncKind::Aatis => format!("AATIS:{}", self.port),
            TncKind::Pr430(_) => format!("PR430:{}", self.port),
            TncKind::Direwolf => format!("DIREWOLF:{}:{}", self.port, self.kiss_port),
            TncKind::Soundmodem => crate::soundmodem::radio_id(self),
        }
    }

    /// Status text when ready.
    pub fn ready_text(&self) -> String {
        format!("{}, {}", self.port, self.baudrate)
    }

    /// Status text when ready, as the device of `kind` has it: the port and the baud rate, the
    /// modem and its mode (AATiS), the address (Direwolf).
    pub fn ready_text_for(&self, kind: TncKind) -> String {
        match kind {
            TncKind::Aatis => crate::aatis::ready_text(self),
            TncKind::Soundmodem => crate::soundmodem::ready_text(self),
            TncKind::Direwolf => self.port.clone(),
            TncKind::Kiss | TncKind::Sixpack | TncKind::Pr430(_) => self.ready_text(),
        }
    }

    /// The device list's parameter column.
    pub fn parameter_text(&self) -> String {
        if self.port.is_empty() { "-".to_string() } else { self.ready_text() }
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters
    /// change).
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
                &p.launch,
                &p.sound,
            )
        }
        transport(self) != transport(new)
    }
}

/// A port name as typed in the settings dialog: "com3" becomes "COM3".
pub fn normalize_port_name(text: &str) -> String {
    let s = text.trim();
    if com_suffix(s).is_some() { s.to_ascii_uppercase() } else { s.to_string() }
}

/// What follows "COM" (case ignored) in a port name; None for other names, also those with
/// other than ASCII characters in front.
fn com_suffix(port: &str) -> Option<&str> {
    let (com, rest) = (port.get(..3)?, port.get(3..)?);
    com.eq_ignore_ascii_case("COM").then_some(rest)
}

/// The number of a COM port ("com12": 12); None for other names.
pub fn com_number(port: &str) -> Option<u32> {
    com_suffix(port)?.parse().ok()
}

/// A number typed in the settings dialog, limited to `min..=max`; `old` when it is no number.
pub fn parse_clamped(text: &str, old: i64, min: i64, max: i64) -> i64 {
    text.trim().parse::<i64>().unwrap_or(old).clamp(min, max)
}

/// The serial ports of this computer, COM ports sorted by number. On Windows the ports the
/// drivers have entered under `HKLM\HARDWARE\DEVICEMAP\SERIALCOMM`.
pub fn list_serial_ports() -> Vec<String> {
    tidy_ports(system_ports())
}

#[cfg(windows)]
fn system_ports() -> Vec<String> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::types::FromRegValue;

    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"HARDWARE\DEVICEMAP\SERIALCOMM", KEY_READ)
    else {
        return Vec::new();
    };
    // values that are no string are left out
    key.enum_values()
        .filter_map(Result::ok)
        .filter_map(|(_, v)| String::from_reg_value(&v).ok())
        .collect()
}

#[cfg(not(windows))]
fn system_ports() -> Vec<String> {
    serialport::available_ports()
        .map(|v| v.into_iter().map(|p| p.port_name).collect())
        .unwrap_or_default()
}

/// Trimmed, without empty names and doubles (ignoring case), sorted.
fn tidy_ports(raw: Vec<String>) -> Vec<String> {
    let mut ports: Vec<String> = Vec::new();
    for p in raw {
        let p = p.trim();
        if !p.is_empty() && !ports.iter().any(|q| q.eq_ignore_ascii_case(p)) {
            ports.push(p.to_string());
        }
    }
    sort_ports(&mut ports);
    ports
}

/// "COM2" before "COM10"; other names after the COM ports, by name (ignoring case).
pub fn sort_ports(ports: &mut [String]) {
    let number = |s: &str| com_number(s).unwrap_or(u32::MAX);
    ports.sort_by(|a, b| {
        number(a).cmp(&number(b)).then_with(|| a.to_ascii_uppercase().cmp(&b.to_ascii_uppercase()))
    });
}

/// What a protocol step produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// Bytes for the TNC.
    pub write: Vec<u8>,
    /// Received frames (AX.25 without FCS).
    pub frames: Vec<Vec<u8>>,
    /// A new device status.
    pub status: Option<(DeviceStatus, Detail)>,
    /// Notes for the debug log.
    pub debug: Vec<String>,
}

impl Output {
    /// A received frame; two addresses and the control byte at least, layer 2 checks the rest.
    pub fn received(&mut self, frame: Vec<u8>) {
        if frame.len() >= 15 {
            self.frames.push(frame);
        }
    }

    pub fn debug(&mut self, text: impl Into<String>) {
        self.debug.push(text.into());
    }
}

/// The protocol between host and TNC, without I/O. `now` is the time of the call.
pub trait Protocol: Send {
    /// After the port has been opened.
    fn start(&mut self, now: Instant, out: &mut Output);
    /// How long the device thread waits for [`Self::started`] after the start (reading
    /// meanwhile) before it opens the device for layer 2.
    fn start_wait(&self) -> Duration {
        Duration::ZERO
    }
    /// The TNC has answered. The device thread reports ready only then; a protocol that is
    /// not started after [`Self::start_wait`] sets the status itself in [`Self::service`].
    fn started(&self) -> bool {
        true
    }
    /// Bytes from the TNC.
    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output);
    /// Frames from layer 2 (AX.25 without FCS).
    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output);
    /// Timers; returns how long until it wants to be called again (`None`: no timer).
    fn service(&mut self, _now: Instant, _out: &mut Output) -> Option<Duration> {
        None
    }
    /// Calibrates the TNC for `minutes` (6PACK); 0 starts no more calibrations.
    fn calibrate(&mut self, _minutes: u32, _now: Instant, _out: &mut Output) {}
    /// Under DAMA (see [`Device::set_dama`]) the channel access sends at once, without looking
    /// at the DCD; also called after the start when DAMA is on.
    fn set_dama(&mut self, _on: bool, _out: &mut Output) {}
    /// The port is shared with other devices ([`crate::line`]); called before the start.
    fn set_peers(&mut self, _peers: Peers) {}
    /// The stream carries samples of a sound card at these rates (the soundmodem); called
    /// before the start.
    fn set_sample_rates(&mut self, _rates: SampleRates) {}
}

/// The sample rates of a sound card: recording, playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRates {
    pub input: u32,
    pub output: u32,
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
}

impl Link {
    /// A byte stream of the device alone.
    pub fn new(reader: Box<dyn Read + Send>, writer: Box<dyn Write + Send>) -> Link {
        Link { reader, writer, peers: None, sample_rates: None }
    }
}

/// How the RTS line of a serial port is driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rts {
    /// Always on.
    On,
    /// Hardware handshake RTS/CTS.
    Handshake,
}

// No `RTS_CONTROL_TOGGLE` (RTS on only while bytes are sent), which Paxon 3 used for hostmode
// TNCs: Windows' serial driver (serial.sys) waits on closing such a port, in the kernel and
// without a limit, until it has lowered RTS after every write it counted. Once that count is
// off, which happened on an onboard COM1 under Windows 7 after the port had run a while, the
// close never ends: the process cannot be ended, not even in the Task Manager, and keeps the
// port until Windows restarts. TNCs take RTS on as well (Linux, macOS and Wine never toggled).

/// Opens a serial port: binary, 8N1, no software handshake, DTR on, RTS as `rts` says.
///
/// A name that is no serial port carries the bytes as they are, without line settings: on
/// Windows a name starting with `\\` that is no character device (a named pipe,
/// `\\.\pipe\...`), on Unix a FIFO or a character device without modem lines (a pty). A serial
/// port that refuses its settings is an error. A read without bytes returns after
/// `read_timeout` ([`READ_TIMEOUT`] for a reader thread; shorter for a protocol that waits for
/// answers in its own time, as hostmode does).
pub fn open_serial(
    port: &str,
    baudrate: u32,
    rts: Rts,
    read_timeout: Duration,
) -> Result<Link, OpenError> {
    if let Some(link) = stream::open_unless_serial(port, read_timeout)? {
        return Ok(link);
    }
    let result = open_serial_port(port, baudrate, rts, read_timeout);
    if result.is_err()
        && let Some(link) = stream::open_after_serial_failed(port, read_timeout)
    {
        return Ok(link);
    }
    result
}

fn open_serial_port(
    port: &str,
    baudrate: u32,
    rts: Rts,
    read_timeout: Duration,
) -> Result<Link, OpenError> {
    use serialport::SerialPort;

    let fail = |source| OpenError::Serial { port: port.to_string(), source };
    let mut p = serialport::new(port, baudrate)
        .data_bits(serialport::DataBits::Eight)
        .parity(serialport::Parity::None)
        .stop_bits(serialport::StopBits::One)
        .flow_control(if rts == Rts::Handshake {
            serialport::FlowControl::Hardware
        } else {
            serialport::FlowControl::None
        })
        .timeout(read_timeout)
        .open_native()
        .map_err(fail)?;
    p.write_data_terminal_ready(true).map_err(fail)?;
    match rts {
        Rts::On => p.write_request_to_send(true).map_err(fail)?,
        Rts::Handshake => {}
    }
    p.clear(serialport::ClearBuffer::All).map_err(fail)?;
    let writer = p.try_clone().map_err(fail)?;
    let reader = SerialReader { port: ManuallyDrop::new(p), name: port.to_string() };
    let writer = SerialWriter { port: ManuallyDrop::new(writer), name: port.to_string() };
    Ok(Link::new(Box::new(reader), Box::new(writer)))
}

/// How long the bytes still queued for a serial port get to go out when it is closed.
#[cfg(windows)]
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// The reading end of a serial port, dropped when the device lets go of the port. It closes the
/// port as Paxon 3.19 does: some USB serial drivers wait on closing until the bytes still queued
/// have gone out, and if they never go (the TNC holds them back), the close hangs in the
/// kernel; the process cannot end any more and keeps the port until Windows restarts. So what
/// is queued gets [`DRAIN_TIMEOUT`] to go out, then `PurgeComm` drops the rest and breaks off
/// what is pending, and only then is the port closed. Each step goes to the log
/// ([`crate::trace`]).
struct SerialReader {
    port: ManuallyDrop<NativePort>,
    name: String,
}

#[cfg(windows)]
type NativePort = serialport::COMPort;
#[cfg(unix)]
type NativePort = serialport::TTYPort;

impl Read for SerialReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.port.read(buf)
    }
}

impl Drop for SerialReader {
    fn drop(&mut self) {
        #[cfg(windows)]
        self.drain_and_purge();
        // SAFETY: dropped once, here; the port is not used after this
        unsafe { ManuallyDrop::drop(&mut self.port) };
        crate::trace::step(&format!("{}: Lese-Handle geschlossen", self.name));
    }
}

impl SerialReader {
    #[cfg(windows)]
    fn drain_and_purge(&self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Devices::Communication::{
            COMSTAT, ClearCommError, PURGE_RXABORT, PURGE_RXCLEAR, PURGE_TXABORT, PURGE_TXCLEAR,
            PurgeComm,
        };

        let name = &self.name;
        crate::trace::step(&format!("{name}: wird geschlossen"));
        let h = self.port.as_raw_handle();
        let begun = Instant::now();
        let queued = loop {
            let mut errors = 0;
            // SAFETY: COMSTAT is plain data; the handle is the port's, open until `self.port`
            // drops
            let mut stat: COMSTAT = unsafe { std::mem::zeroed() };
            let ok = unsafe { ClearCommError(h, &raw mut errors, &raw mut stat) } != 0;
            if !ok {
                break None;
            }
            if stat.cbOutQue == 0 || begun.elapsed() >= DRAIN_TIMEOUT {
                break Some(stat.cbOutQue);
            }
            thread::sleep(Duration::from_millis(20));
        };
        let ms = begun.elapsed().as_millis();
        crate::trace::step(&match queued {
            Some(n) => format!("{name}: nach {ms} ms noch {n} Bytes zu senden"),
            None => format!("{name}: ClearCommError nach {ms} ms fehlgeschlagen"),
        });
        // SAFETY: as above
        unsafe { PurgeComm(h, PURGE_TXABORT | PURGE_RXABORT | PURGE_TXCLEAR | PURGE_RXCLEAR) };
        crate::trace::step(&format!("{name}: PurgeComm fertig"));
    }
}

/// The writing end of a serial port; its `flush` does nothing on Windows. There the port's
/// `flush` is `FlushFileBuffers`, which waits without a timeout until the driver reports
/// everything sent, and some USB serial drivers never do: the device thread then hangs in the
/// kernel, and the process cannot be ended any more, not even in the Task Manager, and keeps
/// the port until Windows restarts (as Paxon 3 did when closing a hostmode TNC, up to 3.18).
/// A write returns only once the driver has taken the bytes (`WriteFile` without overlapped
/// I/O, bounded by the port's write timeout), so there is nothing to wait for. Its handle is
/// a copy of the reader's; the port closes with the later of the two (logged,
/// [`crate::trace`]).
struct SerialWriter<W> {
    port: ManuallyDrop<W>,
    name: String,
}

impl<W: Write> Write for SerialWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.port.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        if cfg!(windows) { Ok(()) } else { self.port.flush() }
    }
}

impl<W> Drop for SerialWriter<W> {
    fn drop(&mut self) {
        // SAFETY: dropped once, here; the port is not used after this
        unsafe { ManuallyDrop::drop(&mut self.port) };
        crate::trace::step(&format!("{}: Schreib-Handle geschlossen", self.name));
    }
}

/// The TCP port on which Direwolf offers KISS unless its configuration says otherwise
/// (`KISSPORT`).
pub const DIREWOLF_PORT: u16 = 8001;

/// How long a TCP connection to a TNC program may take to come up, for each address of its
/// name.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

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

/// Connects to a TNC program over TCP (Direwolf's KISS port), trying each address the name
/// resolves to. A read without bytes returns after `read_timeout`; a write that the program
/// does not take times out after [`READ_TIMEOUT`] (and [`write_all`] tries again).
pub fn open_tcp(address: &str, read_timeout: Duration) -> Result<Link, OpenError> {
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
                stream.set_read_timeout(Some(read_timeout)).map_err(fail)?;
                stream.set_write_timeout(Some(READ_TIMEOUT)).map_err(fail)?;
                let writer = stream.try_clone().map_err(fail)?;
                return Ok(Link::new(Box::new(stream), Box::new(writer)));
            }
            Err(e) => last = e,
        }
    }
    Err(fail(last))
}

/// Once the device is closing, a TNC that holds the handshake gets this long (from the
/// close on) to take what was handed over before.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

/// Writes all bytes; retries while the port only times out, up to [`WRITE_TIMEOUT`].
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
    let start = Instant::now();
    let mut rest = data;
    while !rest.is_empty() {
        match w.write(rest) {
            Ok(0) => return Err(StreamError::WriteTimeout),
            Ok(n) => rest = &rest[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) =>
            {
                let untouched = rest.len() == data.len();
                let grace_over = stopped_at().is_some_and(|t| t.elapsed() >= CLOSE_GRACE);
                if start.elapsed() >= limit || (untouched && grace_over) {
                    return Err(StreamError::WriteTimeout);
                }
            }
            Err(e) => return Err(StreamError::Write(e)),
        }
    }
    w.flush().map_err(StreamError::Write)
}

/// Port names that are no serial port: a named pipe (Windows), a FIFO or pty (Unix). Reads
/// do not block; they are polled, so that a read returns after its timeout without bytes as on
/// a serial port.
mod stream {
    use std::fs::File;

    use super::*;

    /// Pause between two looks for bytes.
    const POLL: Duration = Duration::from_millis(5);

    struct Reader {
        file: File,
        /// A read without bytes returns after this.
        timeout: Duration,
        /// A pipe: ask how many bytes wait before reading (a read would block).
        #[cfg(windows)]
        pipe: bool,
    }

    impl Read for Reader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let start = Instant::now();
            loop {
                if let Some(n) = self.try_read(buf)? {
                    return Ok(n);
                }
                if start.elapsed() >= self.timeout {
                    return Err(ErrorKind::TimedOut.into());
                }
                thread::sleep(POLL);
            }
        }
    }

    impl Reader {
        /// None: no bytes yet.
        #[cfg(windows)]
        fn try_read(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>> {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Foundation::{ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED};
            use windows_sys::Win32::System::Pipes::PeekNamedPipe;

            if !self.pipe {
                return self.file.read(buf).map(Some);
            }
            let mut waiting = 0u32;
            // SAFETY: the handle belongs to `self.file`; only the number of waiting bytes is
            // asked for, no buffer is passed
            let ok = unsafe {
                PeekNamedPipe(
                    self.file.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    &mut waiting,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                let e = io::Error::last_os_error();
                // the other end has closed the pipe
                return match e.raw_os_error().map(|c| c as u32) {
                    Some(ERROR_BROKEN_PIPE | ERROR_PIPE_NOT_CONNECTED) => Ok(Some(0)),
                    _ => Err(e),
                };
            }
            if waiting == 0 {
                return Ok(None);
            }
            let n = buf.len().min(waiting as usize);
            self.file.read(&mut buf[..n]).map(Some)
        }

        #[cfg(not(windows))]
        fn try_read(&mut self, buf: &mut [u8]) -> io::Result<Option<usize>> {
            match self.file.read(buf) {
                Ok(n) => Ok(Some(n)),
                Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(None),
                Err(e) => Err(e),
            }
        }
    }

    /// Writes; a write that would block is tried again for up to [`READ_TIMEOUT`], then it
    /// times out (and [`write_all`] tries again).
    struct Writer(File);

    impl Write for Writer {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let start = Instant::now();
            loop {
                match self.0.write(buf) {
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        if start.elapsed() >= READ_TIMEOUT {
                            return Err(ErrorKind::TimedOut.into());
                        }
                        thread::sleep(POLL);
                    }
                    r => return r,
                }
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    /// A name starting with `\\` that is no character device: opened as it is.
    #[cfg(windows)]
    pub fn open_unless_serial(port: &str, timeout: Duration) -> Result<Option<Link>, OpenError> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_TYPE_CHAR, FILE_TYPE_PIPE, GetFileType,
        };

        if !port.starts_with(r"\\") {
            return Ok(None);
        }
        let fail = |source| OpenError::File { port: port.to_string(), source };
        let file = std::fs::OpenOptions::new().read(true).write(true).open(port).map_err(fail)?;
        // SAFETY: the handle belongs to `file`, which lives until the end of the call
        let kind = unsafe { GetFileType(file.as_raw_handle()) };
        if kind == FILE_TYPE_CHAR {
            // a serial port: closed here, opened again with its settings
            return Ok(None);
        }
        let writer = file.try_clone().map_err(fail)?;
        Ok(Some(Link::new(
            Box::new(Reader { file, timeout, pipe: kind == FILE_TYPE_PIPE }),
            Box::new(Writer(writer)),
        )))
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
        let reader = Box::new(Reader { file, timeout });
        Some(Link::new(reader, Box::new(Writer(writer))))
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
    /// The DAMA state has changed (it is in [`Names::dama`]).
    Dama,
    /// From [`Device::close`], after the stop flag: the commands before it are done.
    Close,
}

/// A running KISS or 6PACK device.
pub struct TncDevice(Handle<Command>, Arc<AtomicBool>);

/// What the device thread needs besides the protocol and the link.
struct Names {
    radio_name: String,
    radio_id: String,
    ready_text: String,
    /// DAMA on (see [`Device::set_dama`]); outlasts a reopen of the port.
    dama: Arc<AtomicBool>,
}

/// A new protocol object for `kind`: each run on a port (also after the port has been opened
/// again) starts with the state of a fresh one (6PACK: the TNC is detected again).
pub fn new_protocol(kind: TncKind, params: &TncParams) -> Box<dyn Protocol> {
    match kind {
        TncKind::Kiss => Box::new(Kiss::new(params)),
        TncKind::Sixpack => Box::new(Sixpack::new(params)),
        TncKind::Aatis => Box::new(Aatis::new(params)),
        TncKind::Pr430(radio) => Box::new(Pr430::new(params, radio)),
        TncKind::Direwolf => Box::new(Kiss::direwolf(params)),
        TncKind::Soundmodem => Box::new(crate::soundmodem::Soundmodem::new(params)),
    }
}

/// How long a TNC program just started gets to take the connection before the device waits
/// [`REOPEN_INTERVAL`] for the next try.
const LAUNCH_WAIT: Duration = Duration::from_secs(3);

/// Opens the connection to Direwolf; when nobody listens and the settings say so
/// ([`TncParams::launch`], an address of this computer), starts Direwolf first
/// ([`Launcher`]) and gives it [`LAUNCH_WAIT`] to listen.
fn direwolf_open(
    params: &TncParams,
    events: EventSink,
) -> impl FnMut() -> Result<Link, OpenError> + Send + 'static {
    let address = params.port.clone();
    let launcher = params.launch.clone().filter(|_| launch::is_local(&address)).map(Launcher::new);
    direwolf_open_with(address, launcher, events)
}

/// As [`direwolf_open`] with the launcher given (tests).
fn direwolf_open_with<S>(
    address: String,
    mut launcher: Option<Launcher<S>>,
    events: EventSink,
) -> impl FnMut() -> Result<Link, OpenError> + Send + 'static
where
    S: FnMut(&Launch) -> std::io::Result<std::process::Child> + Send + 'static,
{
    move || {
        let failed = match open_tcp(&address, READ_TIMEOUT) {
            Ok(link) => return Ok(link),
            Err(e) => e,
        };
        let Some(launcher) = &mut launcher else { return Err(failed) };
        if let Some(status) = launcher.ended() {
            events.send(DeviceEvent::Debug(format!("Direwolf beendet: {status}")));
        }
        match launcher.after_failure(Instant::now()) {
            Ok(Started::No) => Err(failed),
            Ok(Started::Yes(line)) => {
                events.send(DeviceEvent::Debug(format!("Direwolf gestartet: {line}")));
                let until = Instant::now() + LAUNCH_WAIT;
                let mut last = failed;
                while Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(250));
                    match open_tcp(&address, READ_TIMEOUT) {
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
    /// `Opened` and `Ready` (6PACK: `Init` with a note while the TNC does not answer), or
    /// `Error`. A port that goes away while the device runs (USB adapter pulled, [`is_gone`])
    /// is opened again every [`REOPEN_INTERVAL`] (status `Error` with [`Detail::Reopening`]
    /// meanwhile); once it is back the device starts afresh (KISS parameters sent again) and
    /// reports `Opened` and `Ready` again. An AATiS modem is looked for on the USB
    /// ([`crate::aatis::open`]) and opened again after it was unplugged as well. Direwolf is
    /// connected to over TCP ([`open_tcp`]); while it does not run, also when the device
    /// starts, the device tries again every [`REOPEN_INTERVAL`].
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
            return Self::open_with(kind, params, events, REOPEN_INTERVAL, open);
        }
        let open = {
            let (port, baudrate, rts_cts) = (params.port.clone(), params.baudrate, params.rts_cts);
            // the ports of a multi-port KISS TNC and the TNCs of a 6PACK ring are devices of
            // their own on one serial port
            let tag = matches!(kind, TncKind::Kiss | TncKind::Sixpack).then_some(params.kiss_port);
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
        open: impl FnMut() -> Result<Link, OpenError> + Send + 'static,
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
            dama: Arc::default(),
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
            Names { radio_name, radio_id, ready_text: ready_text.clone(), dama: Arc::default() };
        let mut protocol = Some(protocol);
        // without reopening each is taken once
        let protocols = move || protocol.take().expect("one run");
        let mut link = Some(link);
        let open = move || link.take().ok_or(OpenError::NoPort);
        Self::spawn(names, protocols, events, open, ready_text, None)
    }

    fn spawn(
        names: Names,
        mut protocols: impl FnMut() -> Box<dyn Protocol> + Send + 'static,
        events: EventSink,
        mut open: impl FnMut() -> Result<Link, OpenError> + Send + 'static,
        init_text: String,
        reopen: Option<Duration>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let reader_tx = tx.clone();
        let name = format!("tnc-{}", names.radio_id);
        let dama = Arc::clone(&names.dama);
        let handle = Handle::spawn_on(tx, rx, name, move |rx, flags| {
            let init = || {
                if !init_text.is_empty() {
                    events.status(DeviceStatus::Init, Detail::Text(init_text.clone()));
                }
            };
            init();
            let first = open();
            // the port has gone (or a TNC program does not run yet): it is opened again until
            // it is back or the device is closed
            let mut open_again = |mut cause: Detail, pause: Duration| loop {
                events.status(DeviceStatus::Error, Detail::Reopening(Box::new(cause)));
                if !wait_to_reopen(&rx, &flags, pause) {
                    return None;
                }
                init();
                match open() {
                    Ok(link) => return Some(link),
                    Err(e) => {
                        events
                            .send(DeviceEvent::Debug(format!("Schnittstelle nicht geöffnet: {e}")));
                        cause = Detail::from(&e);
                    }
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
                    Some(pause) if is_gone(&e) => link = open_again(Detail::from(&e), pause),
                    _ => {
                        events.status(DeviceStatus::Error, Detail::from(&e));
                    }
                }
            }
            events.send(DeviceEvent::Closed);
        });
        TncDevice(handle, dama)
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

    fn set_dama(&self, on: bool) {
        if self.1.swap(on, Ordering::Relaxed) != on {
            self.0.send(Command::Dama);
        }
    }

    /// The frames handed over before still go out while the TNC takes them; a TNC that holds
    /// the handshake gets [`CLOSE_GRACE`] for them, frames it has not begun to take by then are
    /// dropped whole. A thread that does not end in time is left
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
    let Link { reader, mut writer, peers, sample_rates } = link;
    if let Some(peers) = peers {
        protocol.set_peers(peers);
    }
    if let Some(rates) = sample_rates {
        protocol.set_sample_rates(rates);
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

    let failure = drive(names, protocol.as_mut(), writer.as_mut(), events, rx, flags);

    stop.store(true, Ordering::Relaxed);
    let _ = reader.join();
    failure.filter(|_| !flags.stopped())
}

/// Hands what a protocol step produced on. Err: the port has failed.
fn flush(
    out: &mut Output,
    writer: &mut dyn Write,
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
    if !o.write.is_empty() {
        write_until(writer, &o.write, || flags.stopped_at(), WRITE_TIMEOUT)?;
    }
    Ok(())
}

/// The loop of the device thread; returns the failure that ended it.
fn drive(
    names: &Names,
    protocol: &mut dyn Protocol,
    writer: &mut dyn Write,
    events: &EventSink,
    rx: &Receiver<Command>,
    flags: &StopFlags,
) -> Option<StreamError> {
    let dama = &names.dama;
    let mut out = Output::default();
    let started_at = Instant::now();
    protocol.start(started_at, &mut out);
    if dama.load(Ordering::Relaxed) {
        protocol.set_dama(true, &mut out);
    }
    if let Err(e) = flush(&mut out, writer, events, flags) {
        return Some(e);
    }
    let start_wait = protocol.start_wait();
    let mut opened = false;

    loop {
        let now = Instant::now();
        let mut wait = None;
        if !opened {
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
                wait = Some(start_wait - waited);
            }
        }
        if opened {
            wait = protocol.service(now, &mut out);
            if let Err(e) = flush(&mut out, writer, events, flags) {
                return Some(e);
            }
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
                if opened {
                    protocol.send(&frames, now, &mut out);
                }
            }
            Ok(Command::Calibrate(minutes)) => {
                if opened {
                    protocol.calibrate(minutes, now, &mut out);
                }
            }
            Ok(Command::Dama) => protocol.set_dama(dama.load(Ordering::Relaxed), &mut out),
            Ok(Command::Failed(e)) => return Some(e),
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
pub mod pipe {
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
mod tests {
    use super::pipe::*;
    use super::*;
    use crate::{DeviceMessage, StreamFault, kiss, sixpack};

    /// A serial port whose flush would never return (`FlushFileBuffers` of some USB serial
    /// drivers): on Windows a write still completes, and the port's flush is not called.
    #[cfg(windows)]
    #[test]
    fn serial_writes_do_not_wait_for_the_driver() {
        struct NeverFlushed(Vec<u8>);
        impl Write for NeverFlushed {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                panic!("FlushFileBuffers would hang here");
            }
        }
        let mut w =
            SerialWriter { port: ManuallyDrop::new(NeverFlushed(Vec::new())), name: "COM3".into() };
        write_all(&mut w, b"\x00\x01\x05JHOST0").unwrap();
        assert_eq!(w.port.0, b"\x00\x01\x05JHOST0");
    }

    /// A port that answers the writes in turn as `script` says (bytes taken at most, or the
    /// error of the write), then as `rest` for ever.
    struct Scripted {
        script: std::collections::VecDeque<Result<usize, ErrorKind>>,
        rest: Result<usize, ErrorKind>,
        writes: usize,
        taken: Vec<u8>,
        flushed: bool,
    }

    impl Scripted {
        fn new<const N: usize>(
            script: [Result<usize, ErrorKind>; N],
            rest: Result<usize, ErrorKind>,
        ) -> Self {
            let script = script.into();
            Scripted { script, rest, writes: 0, taken: Vec::new(), flushed: false }
        }
    }

    impl Write for Scripted {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            let n = self.script.pop_front().unwrap_or(self.rest)?.min(buf.len());
            self.taken.extend_from_slice(&buf[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.flushed = true;
            Ok(())
        }
    }

    /// A port that takes nothing (`Ok(0)`) would never take the rest: the write fails at once.
    #[test]
    fn write_taken_by_nobody_fails_at_once() {
        let mut w = Scripted::new([], Ok(0));
        let begun = Instant::now();
        assert!(matches!(write_all(&mut w, b"abc"), Err(StreamError::WriteTimeout)));
        assert_eq!(w.writes, 1);
        assert!(!w.flushed);
        assert!(begun.elapsed() < Duration::from_secs(1));
    }

    /// Timeouts, `WouldBlock` and `Interrupted` are tried again; the bytes go out whole, in
    /// pieces, and are flushed.
    #[test]
    fn write_retries_while_the_port_only_times_out() {
        for kind in [ErrorKind::TimedOut, ErrorKind::WouldBlock, ErrorKind::Interrupted] {
            let mut w = Scripted::new([Err(kind); 3], Ok(2));
            write_all(&mut w, b"hello").unwrap();
            assert_eq!(w.taken, b"hello", "{kind:?}");
            assert_eq!(w.writes, 3 + 3, "{kind:?}");
            assert!(w.flushed);
        }
    }

    /// A port that times out for good: the write fails once the limit has run out, not before.
    #[test]
    fn write_timing_out_for_good_fails_after_the_limit() {
        let limit = Duration::from_millis(50);
        let mut w = Scripted::new([], Err(ErrorKind::TimedOut));
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || None, limit);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() >= limit, "{:?}", begun.elapsed());
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        assert!(w.writes > 1);
        assert!(w.taken.is_empty());
    }

    /// After the close's grace a write the TNC has not begun to take is given up at once; one
    /// it has begun gets the full limit, so that no frame is cut off.
    #[test]
    fn write_begun_before_the_close_gets_the_full_limit() {
        let closed = Instant::now().checked_sub(CLOSE_GRACE * 2).expect("uptime");
        let mut w = Scripted::new([], Err(ErrorKind::TimedOut));
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || Some(closed), WRITE_TIMEOUT);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        assert_eq!(w.writes, 1);

        // the first byte is taken, then the port holds the handshake
        let limit = Duration::from_millis(50);
        let mut w = Scripted::new([Ok(1)], Err(ErrorKind::TimedOut));
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || Some(closed), limit);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() >= limit, "{:?}", begun.elapsed());
        assert!(w.writes > 2);
        assert_eq!(w.taken, b"a");
    }

    /// The events of a KISS device whose port fails every write in its way, until `Closed`.
    fn failing_device(writer: Scripted) -> Vec<DeviceEvent> {
        let (_to_host, host_r) = pipe();
        let (tx, events) = mpsc::channel();
        let p = TncParams::default();
        let device = TncDevice::open_link(
            "KISS test".into(),
            "KISS:test:0".into(),
            "test".into(),
            Box::new(Kiss::new(&p)),
            Link::new(Box::new(host_r), Box::new(writer)),
            EventSink::new(3, tx),
        );
        // the init sequence fails already; a frame would too
        let _ = device.send(vec![frame()]);
        let mut seen = Vec::new();
        loop {
            let e = events.recv_timeout(Duration::from_secs(5)).expect("event").event;
            let end = e == DeviceEvent::Closed;
            seen.push(e);
            if end {
                return seen;
            }
        }
    }

    /// A write error ends the device: `Error` with the reason, then `Closed`.
    #[test]
    fn write_error_ends_the_device() {
        let seen = failing_device(Scripted::new([], Err(ErrorKind::Other)));
        let text = io::Error::from(ErrorKind::Other).to_string();
        let error = DeviceEvent::Status {
            status: DeviceStatus::Error,
            detail: Detail::Stream(StreamFault::Write(text)),
        };
        assert_eq!(seen[seen.len() - 2..], [error, DeviceEvent::Closed], "{seen:?}");

        // a port that takes nothing
        let seen = failing_device(Scripted::new([], Ok(0)));
        let error = DeviceEvent::Status {
            status: DeviceStatus::Error,
            detail: Detail::Stream(StreamFault::WriteTimeout),
        };
        assert_eq!(seen[seen.len() - 2..], [error, DeviceEvent::Closed], "{seen:?}");
    }

    #[test]
    fn params_texts() {
        let p = TncParams { port: "COM3".into(), kiss_port: 2, ..Default::default() };
        assert_eq!(p.radio_name(TncKind::Kiss), "KISS COM3 #2");
        assert_eq!(p.radio_id(TncKind::Kiss), "KISS:COM3:2");
        assert_eq!(p.radio_name(TncKind::Sixpack), "6PACK COM3 #2");
        assert_eq!(p.radio_id(TncKind::Sixpack), "6PACK:COM3:2");
        let first = TncParams { kiss_port: 0, ..p.clone() };
        assert_eq!(first.radio_name(TncKind::Kiss), "KISS COM3");
        assert_eq!(first.radio_name(TncKind::Sixpack), "6PACK COM3");
        assert_eq!(first.radio_id(TncKind::Sixpack), "6PACK:COM3");
        assert_eq!(p.ready_text(), "COM3, 9600");
        assert_eq!(p.ready_text_for(TncKind::Sixpack), "COM3, 9600");
        assert_eq!(TncParams::default().parameter_text(), "-");
        let d = TncParams { port: tcp_address("localhost", DIREWOLF_PORT), ..p.clone() };
        assert_eq!(d.radio_name(TncKind::Direwolf), "Direwolf localhost:8001");
        assert_eq!(d.radio_id(TncKind::Direwolf), "DIREWOLF:localhost:8001:2");
        assert_eq!(d.ready_text_for(TncKind::Direwolf), "localhost:8001");
        assert!(TncKind::Direwolf.kiss_options());
        let mut q = p.clone();
        q.ax25 = "O 2".into();
        assert!(!p.needs_restart(&q));
        q.tx_tail = 9;
        assert!(p.needs_restart(&q));
    }

    #[test]
    fn dialog_values() {
        assert_eq!(normalize_port_name(" com12 "), "COM12");
        assert_eq!(normalize_port_name("/dev/ttyUSB0"), "/dev/ttyUSB0");
        // byte 3 is inside a character
        assert_eq!(normalize_port_name("äö"), "äö");
        assert_eq!(normalize_port_name("ä"), "ä");
        assert_eq!(normalize_port_name("coä"), "coä");
        assert_eq!(normalize_port_name("comä"), "COMä");
        assert_eq!(com_number("com12"), Some(12));
        assert_eq!(com_number("COM"), None);
        assert_eq!(com_number("äöü"), None);
        assert_eq!(parse_clamped("300", 25, 0, 255), 255);
        assert_eq!(parse_clamped("x", 25, 0, 255), 25);
        assert_eq!(parse_clamped("16", 0, 0, 15), 15);
    }

    #[test]
    fn port_order() {
        let mut v: Vec<String> =
            ["COM10", "/dev/ttyS0", "COM2", "com1", "COMx"].iter().map(|s| s.to_string()).collect();
        sort_ports(&mut v);
        assert_eq!(v, ["com1", "COM2", "COM10", "/dev/ttyS0", "COMx"]);
        // ignoring case means upper case: "_" after the letters
        let mut v: Vec<String> = ["_x", "ab", "Zz"].iter().map(|s| s.to_string()).collect();
        sort_ports(&mut v);
        assert_eq!(v, ["ab", "Zz", "_x"]);
    }

    #[test]
    fn port_list_tidied() {
        let raw = [" COM3 ", "", "COM10", "com3", "COM1", "Ä"].map(String::from).to_vec();
        assert_eq!(tidy_ports(raw), ["COM1", "COM3", "COM10", "Ä"]);
        // the system's list comes out the same way
        let ports = list_serial_ports();
        assert_eq!(tidy_ports(ports.clone()), ports);
    }

    /// Only a pty is carried without line settings, not whatever fails to open as a serial
    /// port.
    #[cfg(unix)]
    #[test]
    fn pty_is_no_serial_port() {
        use std::ffi::CStr;
        use std::fs::File;
        use std::os::unix::io::{AsRawFd, FromRawFd};

        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty writes the two descriptors; no name, settings or size asked for
        let r = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert_eq!(r, 0);
        // SAFETY: the descriptors opened above, owned by the files from here on
        let (_master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
        assert!(stream::no_serial_port(&slave));
        // SAFETY: ttyname gives a 0-terminated name or null
        let name = unsafe {
            let p = libc::ttyname(slave.as_raw_fd());
            assert!(!p.is_null());
            CStr::from_ptr(p).to_string_lossy().into_owned()
        };
        assert!(stream::open_after_serial_failed(&name, READ_TIMEOUT).is_some());
        // no FIFO and no character device
        assert!(stream::open_after_serial_failed("/", READ_TIMEOUT).is_none());
        // no terminal
        assert!(stream::no_serial_port(&File::open("/dev/null").unwrap()));
        assert!(stream::open_after_serial_failed("/dev/null", READ_TIMEOUT).is_some());
    }

    /// A KISS TNC behind a named pipe, as test setups use it instead of a serial port.
    #[cfg(windows)]
    #[test]
    fn kiss_over_named_pipe() {
        use std::fs::File;
        use std::os::windows::io::FromRawHandle;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
        use windows_sys::Win32::System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
        };

        let name = format!(r"\\.\pipe\paxon-nt-tnc-test-{}", std::process::id());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: a 0-terminated name, default security
        let h = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                std::ptr::null(),
            )
        };
        assert_ne!(h, INVALID_HANDLE_VALUE);
        // SAFETY: the pipe created above; `server` owns it from here on
        let mut server = unsafe { File::from_raw_handle(h) };

        let p = TncParams { port: name.clone(), ..Default::default() };
        let (tx, events) = mpsc::channel();
        let mut device = TncDevice::open(TncKind::Kiss, p.clone(), EventSink::new(1, tx));
        let next = || events.recv_timeout(Duration::from_secs(5)).expect("event").event;
        loop {
            match next() {
                DeviceEvent::Status { status: DeviceStatus::Ready, detail } => {
                    assert_eq!(detail, Detail::Text(format!("{name}, 9600")));
                    break;
                }
                DeviceEvent::Status { status: DeviceStatus::Error, detail } => panic!("{detail}"),
                _ => {}
            }
        }
        // the device is connected already: this returns at once
        // SAFETY: the pipe created above
        unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) };

        let read = |server: &mut File, n: usize| {
            let mut v = vec![0u8; n];
            server.read_exact(&mut v).unwrap();
            v
        };
        let init = kiss::init_sequence(&p);
        assert_eq!(read(&mut server, init.len()), init);
        // a while without bytes: the reader polls and times out without failing
        thread::sleep(READ_TIMEOUT * 3);
        let wire = kiss::encode(0, 0, &frame());
        server.write_all(&wire).unwrap();
        assert_eq!(next(), DeviceEvent::Frame(frame()));
        assert!(device.send(vec![frame()]));
        assert_eq!(read(&mut server, wire.len()), wire);

        // the other end goes away: the device waits to open the pipe again
        drop(server);
        loop {
            match next() {
                DeviceEvent::Status { status: DeviceStatus::Error, detail } => {
                    assert!(matches!(detail, Detail::Reopening(_)), "{detail:?}");
                    break;
                }
                DeviceEvent::Closed => panic!("closed"),
                _ => {}
            }
        }
        device.close();
        while next() != DeviceEvent::Closed {}
    }

    /// Measurement for DEV-3 of the review, not a check: how long a write to a real serial
    /// port takes while the reader thread waits in a read of [`READ_TIMEOUT`] on the cloned
    /// handle. Needs a serial port that takes bytes without a device answering (one end of a
    /// com0com pair, a USB adapter with nothing attached):
    ///
    /// `PAXON_TEST_COM=COM7 cargo test -p devices --release -- --ignored --nocapture
    /// serial_write_beside_a_waiting_read`
    ///
    /// Writes of 20 bytes at 115200 baud take under 2 ms by themselves. If Windows serialises
    /// the I/O of both handles, they take up to `READ_TIMEOUT` (100 ms) instead.
    #[test]
    #[ignore = "needs a serial port, named in PAXON_TEST_COM"]
    fn serial_write_beside_a_waiting_read() {
        let Ok(port) = std::env::var("PAXON_TEST_COM") else {
            eprintln!("PAXON_TEST_COM is not set: nothing measured");
            return;
        };
        let Link { mut reader, mut writer, .. } =
            open_serial(&port, 115_200, Rts::On, READ_TIMEOUT).expect("open");
        let stop = Arc::new(AtomicBool::new(false));
        let reading = {
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                let mut buf = [0u8; 256];
                while !stop.load(Ordering::Relaxed) {
                    let _ = reader.read(&mut buf);
                }
            })
        };
        let data = [0xC0u8; 20];
        let mut times = Vec::new();
        for i in 0..50u64 {
            // at changing points of the reader's wait
            thread::sleep(Duration::from_millis(7 + i % 13));
            let t = Instant::now();
            write_all(&mut *writer, &data).expect("write");
            times.push(t.elapsed());
        }
        stop.store(true, Ordering::Relaxed);
        reading.join().unwrap();
        times.sort();
        let total: Duration = times.iter().sum();
        eprintln!(
            "{port}: write of {} bytes beside a read of {READ_TIMEOUT:?}: min {:?}, median {:?}, \
             mean {:?}, max {:?}",
            data.len(),
            times[0],
            times[times.len() / 2],
            total / times.len() as u32,
            times[times.len() - 1],
        );
    }

    #[test]
    fn close_leaves_a_hanging_thread_behind() {
        /// A writer that hangs until released.
        struct Stuck(Arc<AtomicBool>);
        impl Write for Stuck {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                while !self.0.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(5));
                }
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let release = Arc::new(AtomicBool::new(false));
        let (_to_host, host_r) = pipe();
        let (tx, events) = mpsc::channel();
        let p = TncParams::default();
        let mut device = TncDevice::open_link(
            "KISS test".into(),
            "KISS:test:0".into(),
            "test".into(),
            Box::new(Kiss::new(&p)),
            Link::new(Box::new(host_r), Box::new(Stuck(Arc::clone(&release)))),
            EventSink::new(3, tx),
        );
        device.set_close_limits(CloseLimits {
            idle: Duration::from_millis(200),
            total: Duration::from_secs(1),
        });
        let begun = Instant::now();
        device.close();
        assert!(begun.elapsed() < Duration::from_secs(2));
        release.store(true, Ordering::SeqCst);
        while events.recv_timeout(Duration::from_secs(5)).expect("the thread ends").event
            != DeviceEvent::Closed
        {}
    }

    struct Tnc {
        /// what the device wrote
        from_host: PipeReader,
        /// what the "TNC" sends
        to_host: PipeWriter,
        events: Receiver<DeviceMessage>,
        device: TncDevice,
    }

    fn start(protocol: Box<dyn Protocol>) -> Tnc {
        let (host_w, from_host) = pipe();
        let (to_host, host_r) = pipe();
        let (tx, events) = mpsc::channel();
        let device = TncDevice::open_link(
            "KISS test".into(),
            "KISS:test:0".into(),
            "test".into(),
            protocol,
            Link::new(Box::new(host_r), Box::new(host_w)),
            EventSink::new(3, tx),
        );
        Tnc { from_host, to_host, events, device }
    }

    fn event(t: &Tnc) -> DeviceEvent {
        t.events.recv_timeout(Duration::from_secs(5)).expect("event").event
    }

    fn wait_ready(t: &Tnc) {
        loop {
            if let DeviceEvent::Status { status: DeviceStatus::Ready, .. } = event(t) {
                return;
            }
        }
    }

    /// Reads at least `n` bytes the device wrote.
    fn written(t: &mut Tnc, n: usize) -> Vec<u8> {
        let mut v = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut buf = [0u8; 1024];
        while v.len() < n && Instant::now() < deadline {
            if let Ok(k) = t.from_host.read(&mut buf) {
                v.extend_from_slice(&buf[..k]);
            }
        }
        v
    }

    fn frame() -> Vec<u8> {
        let mut f = Vec::new();
        for (call, ssid) in [("DB0ABC", 0xE0u8), ("DL1XYZ", 0x61)] {
            f.extend(call.bytes().map(|b| b << 1));
            f.push(ssid);
        }
        f.extend_from_slice(&[0x03, 0xF0, 0xC0, 0xDB]);
        f
    }

    /// A TNC that holds the handshake: every write times out.
    struct Held;

    impl Write for Held {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            thread::sleep(Duration::from_millis(10));
            Err(ErrorKind::TimedOut.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// DEV-14: the close waits for writes the TNC holds up no longer than [`CLOSE_GRACE`], and
    /// it is no failure.
    #[test]
    fn close_while_the_tnc_holds_the_handshake() {
        let (_to_host, host_r) = pipe();
        let (tx, events) = mpsc::channel();
        let p = TncParams::default();
        let mut device = TncDevice::open_link(
            "KISS test".into(),
            "KISS:test:0".into(),
            "test".into(),
            Box::new(Kiss::new(&p)),
            Link::new(Box::new(host_r), Box::new(Held)),
            EventSink::new(3, tx),
        );
        assert!(device.send(vec![frame()]));
        thread::sleep(Duration::from_millis(50));
        let begun = Instant::now();
        device.close();
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        let seen: Vec<DeviceEvent> = events.try_iter().map(|m| m.event).collect();
        assert_eq!(seen.last(), Some(&DeviceEvent::Closed));
        assert!(
            !seen
                .iter()
                .any(|e| matches!(e, DeviceEvent::Status { status: DeviceStatus::Error, .. })),
            "{seen:?}"
        );
    }

    /// A TNC that holds the handshake for a moment while the device closes still gets the
    /// frames handed over before the close, whole.
    #[test]
    fn close_waits_briefly_for_a_held_handshake() {
        /// Times out while `held`, keeps what it takes.
        struct Brief {
            held: Arc<AtomicBool>,
            taken: Arc<std::sync::Mutex<Vec<u8>>>,
        }
        impl Write for Brief {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if self.held.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(10));
                    return Err(ErrorKind::TimedOut.into());
                }
                self.taken.lock().unwrap().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let held = Arc::new(AtomicBool::new(false));
        let taken = Arc::new(std::sync::Mutex::new(Vec::new()));
        let (_to_host, host_r) = pipe();
        let (tx, events) = mpsc::channel();
        let p = TncParams::default();
        let mut device = TncDevice::open_link(
            "KISS test".into(),
            "KISS:test:0".into(),
            "test".into(),
            Box::new(Kiss::new(&p)),
            Link::new(
                Box::new(host_r),
                Box::new(Brief { held: Arc::clone(&held), taken: Arc::clone(&taken) }),
            ),
            EventSink::new(3, tx),
        );
        loop {
            let e = events.recv_timeout(Duration::from_secs(5)).expect("event").event;
            if let DeviceEvent::Status { status: DeviceStatus::Ready, .. } = e {
                break;
            }
        }
        held.store(true, Ordering::SeqCst);
        assert!(device.send(vec![frame()]));
        assert!(device.send(vec![frame(), frame()]));
        thread::sleep(Duration::from_millis(50));
        let release = {
            let held = Arc::clone(&held);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                held.store(false, Ordering::SeqCst);
            })
        };
        let begun = Instant::now();
        device.close();
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        release.join().unwrap();
        let mut expected = kiss::init_sequence(&p);
        for _ in 0..3 {
            expected.extend(kiss::encode(0, 0, &frame()));
        }
        assert_eq!(*taken.lock().unwrap(), expected);
        let seen: Vec<DeviceEvent> = events.try_iter().map(|m| m.event).collect();
        assert_eq!(seen.last(), Some(&DeviceEvent::Closed));
    }

    #[test]
    fn kiss_device() {
        let p = TncParams::default();
        let mut t = start(Box::new(Kiss::new(&p)));
        assert!(matches!(event(&t), DeviceEvent::Status { status: DeviceStatus::Init, .. }));
        assert_eq!(
            event(&t),
            DeviceEvent::Opened { radio_name: "KISS test".into(), radio_id: "KISS:test:0".into() }
        );
        wait_ready(&t);
        let init = kiss::init_sequence(&p);
        assert_eq!(written(&mut t, init.len()), init);

        assert!(t.device.send(vec![frame()]));
        let wire = kiss::encode(0, 0, &frame());
        assert_eq!(written(&mut t, wire.len()), wire);

        // the TNC sends the frame in two pieces
        t.to_host.write_all(&wire[..5]).unwrap();
        t.to_host.write_all(&wire[5..]).unwrap();
        assert_eq!(event(&t), DeviceEvent::Frame(frame()));

        t.device.close();
        assert_eq!(event(&t), DeviceEvent::Closed);
    }

    /// A device dropped without a close ends its thread at once.
    #[test]
    fn drop_closes_the_device() {
        let p = TncParams::default();
        let t = start(Box::new(Kiss::new(&p)));
        wait_ready(&t);
        let Tnc { events, device, .. } = t;
        let begun = Instant::now();
        drop(device);
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        let seen: Vec<DeviceEvent> = events.try_iter().map(|m| m.event).collect();
        assert_eq!(seen.last(), Some(&DeviceEvent::Closed), "{seen:?}");
    }

    #[test]
    fn link_failure_ends_thread() {
        let p = TncParams { send_params: false, ..Default::default() };
        let t = start(Box::new(Kiss::new(&p)));
        wait_ready(&t);
        let Tnc { to_host, events, .. } = t;
        // the TNC end goes away: reads return 0
        drop(to_host);
        let mut got_error = false;
        loop {
            match events.recv_timeout(Duration::from_secs(5)).expect("event").event {
                DeviceEvent::Status { status: DeviceStatus::Error, .. } => got_error = true,
                DeviceEvent::Closed => break,
                _ => {}
            }
        }
        assert!(got_error);
    }

    /// A TNC that does not answer: the device opens, but never says "ready".
    #[test]
    fn sixpack_device_without_tnc_is_not_ready() {
        let t = start(Box::new(Sixpack::new(&TncParams::default())));
        let mut opened = false;
        let mut statuses = Vec::new();
        while statuses.len() < 2 {
            match event(&t) {
                DeviceEvent::Opened { .. } => opened = true,
                DeviceEvent::Status { status, .. } => statuses.push(status),
                _ => {}
            }
        }
        assert!(opened);
        assert_eq!(statuses, [DeviceStatus::Init, DeviceStatus::Init]);
    }

    #[test]
    fn sixpack_device_waits_for_tnc() {
        let p = TncParams { full_duplex: true, ..Default::default() };
        let mut t = start(Box::new(Sixpack::new(&p)));
        // the count request goes out; the ring of one TNC answers at once, the TNC sends a
        // priority byte
        assert_eq!(written(&mut t, 1), [sixpack::RESYNC]);
        t.to_host.write_all(&[sixpack::FOUND_TNC, 0x80]).unwrap();
        let begun = Instant::now();
        wait_ready(&t);
        assert!(begun.elapsed() < Duration::from_millis(1000));

        assert!(t.device.send(vec![frame()]));
        let mut wire = sixpack::encode(0, p.tx_delay, &frame());
        wire.push(sixpack::LED_IDLE | sixpack::LED_STA);
        // the LED byte and the count request of every second may come before it
        let mut got = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !got.windows(wire.len()).any(|w| w == wire.as_slice()) {
            assert!(Instant::now() < deadline, "{got:02x?}");
            got.extend(written(&mut t, 1));
        }
    }

    /// The calibration asked for reaches the TNC.
    #[test]
    fn sixpack_device_calibrates() {
        let mut t = start(Box::new(Sixpack::new(&TncParams::default())));
        assert_eq!(written(&mut t, 1), [sixpack::RESYNC]);
        t.to_host.write_all(&[sixpack::FOUND_TNC, 0x80]).unwrap();
        wait_ready(&t);
        t.device.calibrate(1);
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut got = Vec::new();
        while !got.contains(&sixpack::CALIBRATE) {
            assert!(Instant::now() < deadline, "{got:02x?}");
            got.extend(written(&mut t, 1));
        }
    }

    /// Two 6PACK devices, the TNCs 0 and 1 of one ring, on one serial port: the port is opened
    /// once, each device sends with the number of its TNC and gets only the frames of its TNC.
    #[test]
    fn sixpack_ring_of_two_devices() {
        let (host_w, mut from_host) = pipe();
        let (mut to_host, host_r) = pipe();
        let link =
            Arc::new(std::sync::Mutex::new(Some(Link::new(Box::new(host_r), Box::new(host_w)))));
        let settings = LineSettings { baudrate: 9600, rts: Rts::On };
        let port = "sixpack-ring-of-two";
        let start = |tnc: u8| {
            let p = TncParams { port: port.into(), kiss_port: tnc, full_duplex: true, ..com9() };
            let link = Arc::clone(&link);
            let open = move || {
                line::open(port, settings, tnc, || {
                    link.lock().unwrap().take().ok_or(OpenError::NoPort)
                })
            };
            let (tx, events) = mpsc::channel();
            let pause = Duration::from_secs(30);
            let device = TncDevice::open_with(
                TncKind::Sixpack,
                p,
                EventSink::new(tnc as u32, tx),
                pause,
                open,
            );
            (device, events)
        };
        let (d0, e0) = start(0);
        let (d1, e1) = start(1);

        // both ask the ring to count itself; a ring of two answers, both TNCs are alive
        let mut got = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut buf = [0u8; 256];
        while got.iter().filter(|&&b| b == sixpack::RESYNC).count() < 2 {
            assert!(Instant::now() < deadline, "{got:02x?}");
            if let Ok(n) = from_host.read(&mut buf) {
                got.extend_from_slice(&buf[..n]);
            }
        }
        to_host.write_all(&[sixpack::RESYNC + 2, 0x80, 0x81]).unwrap();
        let ready = |events: &Receiver<DeviceMessage>| loop {
            let e = events.recv_timeout(Duration::from_secs(5)).expect("ready").event;
            if let DeviceEvent::Status { status: DeviceStatus::Ready, .. } = e {
                return;
            }
        };
        ready(&e0);
        ready(&e1);

        // TNC 1 sends what its device hands over
        assert!(d1.send(vec![frame()]));
        let wire = sixpack::encode(1, com9().tx_delay, &frame());
        let mut got = Vec::new();
        while !got.windows(wire.len()).any(|w| w == wire.as_slice()) {
            assert!(Instant::now() < deadline + Duration::from_secs(5), "{got:02x?}");
            if let Ok(n) = from_host.read(&mut buf) {
                got.extend_from_slice(&buf[..n]);
            }
        }

        // a frame TNC 1 received reaches its device only
        let mut received = vec![0x98 | 1];
        received.extend_from_slice(&sixpack::encode(1, 0, &frame())[1..]);
        to_host.write_all(&received).unwrap();
        let frame_of = |events: &Receiver<DeviceMessage>, wait: Duration| {
            let until = Instant::now() + wait;
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match events.recv_timeout(left) {
                    Ok(m) => {
                        if let DeviceEvent::Frame(f) = m.event {
                            return Some(f);
                        }
                    }
                    Err(_) => break,
                }
            }
            None
        };
        assert_eq!(frame_of(&e1, Duration::from_secs(5)), Some(frame()));
        assert_eq!(frame_of(&e0, Duration::from_millis(300)), None);
        drop(d0);
        drop(d1);
        assert!(link.lock().unwrap().is_none(), "opened once");
    }

    /// A serial port that can go away (USB adapter pulled) and come back; counts its opens.
    #[derive(Default)]
    struct Serial {
        gone: bool,
        opened: u32,
        /// What the device wrote.
        written: Vec<u8>,
        /// What the TNC sends.
        to_host: std::collections::VecDeque<u8>,
        /// A read fails with this once (an error that is no sign of a port gone).
        read_error: Option<String>,
    }

    /// One end of an open [`Serial`]; dead once the port has gone, also after it is back (the
    /// handle of a port pulled stays invalid).
    struct SerialEnd(Arc<std::sync::Mutex<Serial>>, u32);

    impl Read for SerialEnd {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            {
                let mut s = self.0.lock().unwrap();
                if s.gone || s.opened != self.1 {
                    return Err(ErrorKind::BrokenPipe.into());
                }
                if let Some(e) = s.read_error.take() {
                    return Err(io::Error::other(e));
                }
                if !s.to_host.is_empty() {
                    let n = buf.len().min(s.to_host.len());
                    for (b, v) in buf.iter_mut().zip(s.to_host.drain(..n)) {
                        *b = v;
                    }
                    return Ok(n);
                }
            }
            thread::sleep(Duration::from_millis(5));
            Err(ErrorKind::TimedOut.into())
        }
    }

    impl Write for SerialEnd {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut s = self.0.lock().unwrap();
            if s.gone || s.opened != self.1 {
                return Err(ErrorKind::BrokenPipe.into());
            }
            s.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Reopening {
        serial: Arc<std::sync::Mutex<Serial>>,
        events: Receiver<DeviceMessage>,
        device: TncDevice,
        /// Everything the device reported so far.
        seen: Vec<DeviceEvent>,
    }

    impl Reopening {
        /// A device on a [`Serial`] that opens it again `pause` after it has gone.
        fn start(kind: TncKind, p: &TncParams, pause: Duration) -> Reopening {
            let serial = Arc::new(std::sync::Mutex::new(Serial::default()));
            let open = {
                let serial = Arc::clone(&serial);
                move || {
                    let mut s = serial.lock().unwrap();
                    if s.gone {
                        let source = ErrorKind::NotFound.into();
                        return Err(OpenError::File { port: "COM9".into(), source });
                    }
                    s.opened += 1;
                    let end = || SerialEnd(Arc::clone(&serial), s.opened);
                    Ok(Link::new(Box::new(end()), Box::new(end())))
                }
            };
            let (tx, events) = mpsc::channel();
            let device = TncDevice::open_with(kind, p.clone(), EventSink::new(5, tx), pause, open);
            Reopening { serial, events, device, seen: Vec::new() }
        }

        fn serial(&self) -> std::sync::MutexGuard<'_, Serial> {
            self.serial.lock().unwrap()
        }

        fn wait<T>(&mut self, what: &str, f: impl Fn(&DeviceEvent) -> Option<T>) -> T {
            loop {
                let e = self.events.recv_timeout(Duration::from_secs(5)).expect(what).event;
                let r = f(&e);
                self.seen.push(e);
                if let Some(r) = r {
                    return r;
                }
            }
        }

        fn status(&mut self, status: DeviceStatus) -> Detail {
            self.wait("status", |e| match e {
                DeviceEvent::Status { status: s, detail } if *s == status => Some(detail.clone()),
                _ => None,
            })
        }

        /// Waits until the device has written `n` bytes since the last call and takes them.
        fn written(&self, n: usize) -> Vec<u8> {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.serial().written.len() < n && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(5));
            }
            std::mem::take(&mut self.serial().written)
        }

        fn closed(&mut self) {
            self.wait("Closed", |e| (*e == DeviceEvent::Closed).then_some(()));
        }
    }

    fn reopen_failed(d: &Detail) -> bool {
        matches!(d, Detail::Reopening(c) if matches!(**c, Detail::OpenFailed { .. }))
    }

    fn com9() -> TncParams {
        TncParams { port: "COM9".into(), ..Default::default() }
    }

    /// The serial port of a KISS TNC goes away (USB adapter pulled): the device says so, tries
    /// to open it again and again, and once it is back sends the KISS parameters again and
    /// carries frames as before.
    #[test]
    fn kiss_port_gone_is_reopened() {
        let p = TncParams { tx_delay: 40, ..com9() };
        let mut t = Reopening::start(TncKind::Kiss, &p, Duration::from_millis(50));
        t.status(DeviceStatus::Ready);
        let init = kiss::init_sequence(&p);
        assert_eq!(t.written(init.len()), init);

        t.serial().gone = true;
        let begun = Instant::now();
        // the reader notices it: nothing was being written
        let pipe = io::Error::from(ErrorKind::BrokenPipe).to_string();
        let gone = Detail::Reopening(Box::new(Detail::Stream(crate::StreamFault::Read(pipe))));
        assert_eq!(t.status(DeviceStatus::Error), gone);
        assert!(begun.elapsed() < Duration::from_secs(1));
        // frames meanwhile are dropped
        assert!(t.device.send(vec![frame()]));
        // it tries again, and again
        for _ in 0..2 {
            let d = t.status(DeviceStatus::Error);
            assert!(reopen_failed(&d), "{d:?}");
        }
        assert_eq!(t.serial().opened, 1);

        // back: the device starts afresh
        t.serial().gone = false;
        t.wait("Opened", |e| matches!(e, DeviceEvent::Opened { .. }).then_some(()));
        assert_eq!(t.status(DeviceStatus::Ready), Detail::Text("COM9, 9600".into()));
        assert_eq!(t.serial().opened, 2);
        assert_eq!(t.written(init.len()), init);
        assert!(t.device.send(vec![frame()]));
        let wire = kiss::encode(0, 0, &frame());
        assert_eq!(t.written(wire.len()), wire);
        t.serial().to_host.extend(&wire);
        t.wait("Frame", |e| (*e == DeviceEvent::Frame(frame())).then_some(()));
        assert!(!t.seen.contains(&DeviceEvent::Closed));

        t.device.close();
        t.closed();
    }

    /// The 6PACK TNC is looked for again after its port has come back.
    #[test]
    fn sixpack_port_gone_is_reopened() {
        let mut t = Reopening::start(TncKind::Sixpack, &com9(), Duration::from_millis(50));
        for run in 1..=2 {
            assert_eq!(t.written(1), [sixpack::RESYNC], "run {run}");
            t.serial().to_host.push_back(sixpack::FOUND_TNC);
            t.status(DeviceStatus::Ready);
            assert_eq!(t.serial().opened, run);
            if run == 1 {
                t.serial().gone = true;
                let d = t.status(DeviceStatus::Error);
                assert!(matches!(d, Detail::Reopening(_)), "{d:?}");
                let d = t.status(DeviceStatus::Error);
                assert!(reopen_failed(&d), "{d:?}");
                t.serial().written.clear();
                t.serial().gone = false;
            }
        }
        t.device.close();
        t.closed();
    }

    /// A close while the device waits to open the port again ends it at once.
    #[test]
    fn close_while_reopening() {
        let mut t = Reopening::start(TncKind::Kiss, &com9(), Duration::from_secs(30));
        t.status(DeviceStatus::Ready);
        t.serial().gone = true;
        let d = t.status(DeviceStatus::Error);
        assert!(matches!(d, Detail::Reopening(_)), "{d:?}");
        let begun = Instant::now();
        t.device.close();
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        t.closed();
        assert_eq!(t.serial().opened, 1);
    }

    /// An error that is no sign of the port gone ends the device as before.
    #[test]
    fn other_failure_is_not_reopened() {
        let mut t = Reopening::start(TncKind::Kiss, &com9(), Duration::from_millis(50));
        t.status(DeviceStatus::Ready);
        t.serial().read_error = Some("parity".into());
        let d = t.status(DeviceStatus::Error);
        assert!(matches!(d, Detail::Stream(crate::StreamFault::Read(_))), "{d:?}");
        t.closed();
        assert_eq!(t.serial().opened, 1);
    }
}

#[cfg(test)]
mod tcp_tests {
    use std::net::{TcpListener, TcpStream};

    use super::*;
    use crate::{DeviceMessage, kiss};

    /// The question for the version on KISS port 0.
    const QUERY: [u8; 7] = [0xC0, 0x06, b'T', b'N', b'C', b':', 0xC0];

    fn wait<T>(events: &Receiver<DeviceMessage>, f: impl Fn(&DeviceEvent) -> Option<T>) -> T {
        loop {
            let e = events.recv_timeout(Duration::from_secs(10)).expect("event").event;
            if let Some(r) = f(&e) {
                return r;
            }
        }
    }

    fn read_n(s: &mut TcpStream, n: usize) -> Vec<u8> {
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut v = vec![0; n];
        s.read_exact(&mut v).unwrap();
        v
    }

    #[test]
    fn addresses() {
        assert_eq!(tcp_address(" localhost ", 8001), "localhost:8001");
        assert_eq!(tcp_address("::1", 8001), "[::1]:8001");
        assert_eq!(tcp_address("[::1]", 8001), "[::1]:8001");
        assert_eq!(tcp_address("", 8001), "");
        assert!(matches!(open_tcp("", READ_TIMEOUT), Err(OpenError::NoPort)));
    }

    /// Direwolf over TCP: while it does not run, also when the device starts, the device tries
    /// again; then it asks for the version and shows it, carries frames both ways and connects
    /// again when Direwolf ends the connection.
    #[test]
    fn direwolf_over_tcp() {
        // Direwolf's port, held from the start (a port given back could be taken by another
        // test meanwhile); until `running` it refuses as a port nobody listens on
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        let running = Arc::new(AtomicBool::new(false));
        let p = TncParams { port: address.clone(), send_params: false, ..TncParams::default() };
        let (tx, events) = mpsc::channel();
        let open = {
            let (a, running) = (address.clone(), Arc::clone(&running));
            move || {
                if !running.load(Ordering::SeqCst) {
                    let source = ErrorKind::ConnectionRefused.into();
                    return Err(OpenError::Connect { address: a.clone(), source });
                }
                open_tcp(&a, READ_TIMEOUT)
            }
        };
        let pause = Duration::from_millis(50);
        let mut device =
            TncDevice::open_with(TncKind::Direwolf, p, EventSink::new(7, tx), pause, open);
        let d = wait(&events, |e| match e {
            DeviceEvent::Status { status: DeviceStatus::Error, detail } => Some(detail.clone()),
            _ => None,
        });
        assert!(matches!(&d, Detail::Reopening(c) if matches!(**c, Detail::OpenFailed { .. })));

        running.store(true, Ordering::SeqCst);
        let (mut s, _) = l.accept().unwrap();
        assert_eq!(read_n(&mut s, QUERY.len()), QUERY);
        s.write_all(&kiss::encode(0, kiss::CMD_SETHARDWARE, b"DIREWOLF 1.7")).unwrap();
        let text = wait(&events, |e| match e {
            DeviceEvent::Status { status: DeviceStatus::Ready, detail: Detail::Text(t) }
                if t.starts_with("DIREWOLF") =>
            {
                Some(t.clone())
            }
            _ => None,
        });
        assert_eq!(text, format!("DIREWOLF 1.7, {address}"));

        let f = vec![0x40; 16];
        assert!(device.send(vec![f.clone()]));
        let wire = kiss::encode(0, kiss::CMD_DATA, &f);
        assert_eq!(read_n(&mut s, wire.len()), wire);
        s.write_all(&wire).unwrap();
        let got = wait(&events, |e| match e {
            DeviceEvent::Frame(g) => Some(g.clone()),
            _ => None,
        });
        assert_eq!(got, f);

        // Direwolf ends the connection: the device connects again and asks again
        drop(s);
        let (mut s, _) = l.accept().unwrap();
        assert_eq!(read_n(&mut s, QUERY.len()), QUERY);
        device.close();
    }
}
