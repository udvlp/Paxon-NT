//! The serial port: the names of the ports, opening one with its line settings, and its
//! reader and writer.

use super::*;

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
    let ports = serialport::available_ports()
        .map(|v| v.into_iter().map(|p| p.port_name).collect())
        .unwrap_or_default();
    if cfg!(target_os = "macos") { mac_ports(ports) } else { ports }
}

/// The ports of macOS a device can be on. Each one is there twice, `/dev/cu.*` to call out and
/// `/dev/tty.*` for calls coming in, of which only the first is kept; and the system's own (the
/// serial port of its Bluetooth, the consoles for debugging) are left out.
#[cfg(any(test, not(windows)))]
pub(super) fn mac_ports(mut ports: Vec<String>) -> Vec<String> {
    const OWN: [&str; 3] = ["Bluetooth-Incoming-Port", "debug-console", "wlan-debug"];
    ports.retain(|p| {
        let name = p.strip_prefix("/dev/cu.").or_else(|| p.strip_prefix("/dev/tty."));
        !name.is_some_and(|n| OWN.contains(&n))
    });
    let all = ports.clone();
    ports.retain(|p| match p.strip_prefix("/dev/tty.") {
        Some(name) => !all.contains(&format!("/dev/cu.{name}")),
        None => true,
    });
    ports
}

/// Trimmed, without empty names and doubles (ignoring case), sorted.
pub(super) fn tidy_ports(raw: Vec<String>) -> Vec<String> {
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
    let result = open_serial_port(port, baudrate, rts, read_timeout)
        .map_err(|source| OpenError::Serial { port: port.to_string(), source });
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
) -> serialport::Result<Link> {
    let (reader, writer) = open_native(port, baudrate, rts, read_timeout)?;
    let reader = SerialReader { port: ManuallyDrop::new(reader), name: port.to_string() };
    let writer = SerialWriter { port: ManuallyDrop::new(writer), name: port.to_string() };
    Ok(Link::new(Box::new(reader), Box::new(writer)))
}

/// The port and a copy of it.
#[cfg(unix)]
fn open_native(
    port: &str,
    baudrate: u32,
    rts: Rts,
    read_timeout: Duration,
) -> serialport::Result<(NativePort, NativePort)> {
    use serialport::SerialPort;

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
        .open_native()?;
    p.write_data_terminal_ready(true)?;
    match rts {
        Rts::On => p.write_request_to_send(true)?,
        Rts::Handshake => {}
    }
    p.clear(serialport::ClearBuffer::All)?;
    let copy = p.try_clone_native()?;
    Ok((p, copy))
}

/// The port and a copy of it. Opened here and not by serialport, which opens without
/// `FILE_FLAG_OVERLAPPED` (see [`super::overlapped`]); the settings are those it makes.
///
/// The driver ends a read without bytes by the port's timeouts, so that nothing is broken off
/// while bytes come in; `LATE` is for one that does not (Wine's, with overlapped I/O).
#[cfg(windows)]
fn open_native(
    port: &str,
    baudrate: u32,
    rts: Rts,
    read_timeout: Duration,
) -> serialport::Result<(NativePort, NativePort)> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OVERLAPPED;

    /// How late the driver may be with it.
    const LATE: Duration = Duration::from_millis(100);

    // (COM10 and above need the prefix)
    let path = if port.starts_with('\\') { port.to_string() } else { format!(r"\\.\{port}") };
    let open = || {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)?;
        set_up(&file, baudrate, rts, read_timeout)?;
        let p = NativePort::new(file, read_timeout + LATE)?;
        let copy = p.try_clone()?;
        Ok((p, copy))
    };
    open().map_err(serial_error)
}

/// A browser gives a program no serial port.
#[cfg(target_family = "wasm")]
fn open_native(
    _port: &str,
    _baudrate: u32,
    _rts: Rts,
    _read_timeout: Duration,
) -> serialport::Result<(NativePort, NativePort)> {
    Err(serialport::Error::new(serialport::ErrorKind::NoDevice, "no serial ports here"))
}

/// The line settings, the timeouts, DTR and RTS; what waits in the port is dropped.
#[cfg(windows)]
fn set_up(port: &std::fs::File, baudrate: u32, rts: Rts, read_timeout: Duration) -> io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Devices::Communication::{
        COMMTIMEOUTS, DCB, EscapeCommFunction, GetCommState, NOPARITY, ONESTOPBIT, PURGE_RXABORT,
        PURGE_RXCLEAR, PURGE_TXABORT, PURGE_TXCLEAR, PurgeComm, SETDTR, SETRTS, SetCommState,
        SetCommTimeouts,
    };

    // `DCB::_bitfield`: fBinary, fOutxCtsFlow, fRtsControl (`RTS_CONTROL_ENABLE`), and all that
    // is set here; the others (fTXContinueOnXoff, reserved ones) stay as they are
    const BINARY: u32 = 1;
    const CTS_FLOW: u32 = 1 << 2;
    const RTS_ENABLE: u32 = 1 << 12;
    const OURS: u32 = 0b0111_1111_0111_1111;

    let h = port.as_raw_handle();
    let done = |ok: i32| if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) };
    // SAFETY: DCB is plain data; the handle is open for all of the calls
    unsafe {
        let mut dcb: DCB = std::mem::zeroed();
        dcb.DCBlength = size_of::<DCB>() as u32;
        done(GetCommState(h, &raw mut dcb))?;
        dcb.BaudRate = baudrate;
        dcb.ByteSize = 8;
        dcb.Parity = NOPARITY;
        dcb.StopBits = ONESTOPBIT;
        dcb.XonChar = 17;
        dcb.XoffChar = 19;
        dcb.ErrorChar = 0;
        dcb.EofChar = 26;
        dcb._bitfield = (dcb._bitfield & !OURS)
            | BINARY
            | if rts == Rts::Handshake { CTS_FLOW | RTS_ENABLE } else { 0 };
        done(SetCommState(h, &raw const dcb))?;
        // a read returns with the first bytes there are, after `read_timeout` without
        let ms = |d: Duration| d.as_millis().min(u128::from(u32::MAX - 1)) as u32;
        let times = COMMTIMEOUTS {
            ReadIntervalTimeout: u32::MAX,
            ReadTotalTimeoutMultiplier: u32::MAX,
            ReadTotalTimeoutConstant: ms(read_timeout),
            WriteTotalTimeoutMultiplier: 0,
            WriteTotalTimeoutConstant: ms(READ_TIMEOUT),
        };
        done(SetCommTimeouts(h, &raw const times))?;
        done(EscapeCommFunction(h, SETDTR))?;
        if rts == Rts::On {
            done(EscapeCommFunction(h, SETRTS))?;
        }
        done(PurgeComm(h, PURGE_RXABORT | PURGE_RXCLEAR | PURGE_TXABORT | PURGE_TXCLEAR))
    }
}

/// An error as serialport words it: without the system's number.
#[cfg(windows)]
fn serial_error(e: io::Error) -> serialport::Error {
    let kind = match e.kind() {
        ErrorKind::NotFound | ErrorKind::PermissionDenied => serialport::ErrorKind::NoDevice,
        _ => serialport::ErrorKind::Io(ErrorKind::Other),
    };
    let text = e.to_string();
    serialport::Error::new(kind, text.split(" (os error").next().unwrap_or_default())
}

/// How long the bytes still queued for a serial port get to go out when it is closed; outside
/// Windows, where a write returns long before they are sent, on top of the time they take on
/// the wire.
#[cfg(not(target_family = "wasm"))]
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

/// The most they get outside Windows, less than the owner of the device waits for its end
/// ([`crate::shutdown::CloseLimits`]).
#[cfg(any(unix, test))]
const DRAIN_LIMIT: Duration = Duration::from_secs(6);

/// Waits until a port at `baudrate` has sent what is queued for it, for so long at most. What
/// `queued` says at the end: the bytes left, None from a port that cannot tell (it has gone).
#[cfg(any(unix, test))]
pub(super) fn wait_until_sent(
    mut queued: impl FnMut() -> Option<u32>,
    baudrate: u32,
) -> Option<u32> {
    let begun = Instant::now();
    let mut left = queued()?;
    // a start and a stop bit for each byte
    let wire = Duration::from_secs_f64(f64::from(left) * 10.0 / f64::from(baudrate.max(1)));
    let limit = (wire + DRAIN_TIMEOUT).min(DRAIN_LIMIT);
    while left > 0 && begun.elapsed() < limit {
        thread::sleep(Duration::from_millis(20));
        left = queued()?;
    }
    Some(left)
}

/// The reading end of a serial port, dropped when the device lets go of the port. It closes the
/// port as Paxon 3.19 does: some USB serial drivers wait on closing until the bytes still queued
/// have gone out, and if they never go (the TNC holds them back), the close hangs in the
/// kernel; the process cannot end any more and keeps the port until Windows restarts. So what
/// is queued gets [`DRAIN_TIMEOUT`] to go out, then `PurgeComm` drops the rest and breaks off
/// what is pending, and only then is the port closed. Linux waits up to 30 seconds for them, so
/// there it goes the same way ([`wait_until_sent`]). Each step goes to the log
/// ([`crate::trace`]).
struct SerialReader {
    port: ManuallyDrop<NativePort>,
    name: String,
}

#[cfg(windows)]
type NativePort = super::overlapped::Duplex;
#[cfg(unix)]
type NativePort = serialport::TTYPort;
#[cfg(target_family = "wasm")]
type NativePort = std::fs::File;

/// An error of a read or a write as [`crate::is_gone`] knows it. Outside Windows serialport
/// leaves out the system's number and gives those of a port that is no longer there (EIO,
/// ENXIO, ENODEV) as [`ErrorKind::Other`].
fn told(e: io::Error) -> io::Error {
    if cfg!(unix) && e.kind() == ErrorKind::Other {
        return io::Error::new(ErrorKind::BrokenPipe, e.to_string());
    }
    e
}

impl Read for SerialReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.port.read(buf).map_err(told)
    }
}

impl Drop for SerialReader {
    fn drop(&mut self) {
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

    #[cfg(target_family = "wasm")]
    fn drain_and_purge(&self) {}

    #[cfg(unix)]
    fn drain_and_purge(&mut self) {
        use serialport::{ClearBuffer, FlowControl, SerialPort};

        let (name, port) = (&self.name, &mut self.port);
        crate::trace::step(&format!("{name}: wird geschlossen"));
        let begun = Instant::now();
        let baudrate = port.baud_rate().unwrap_or(DEFAULT_BAUDRATE);
        let left = wait_until_sent(|| port.bytes_to_write().ok(), baudrate);
        let ms = begun.elapsed().as_millis();
        crate::trace::step(&match left {
            Some(n) => format!("{name}: nach {ms} ms noch {n} Bytes zu senden"),
            None => format!("{name}: Sendepuffer nach {ms} ms nicht lesbar"),
        });
        if left.is_some_and(|n| n > 0) {
            let _ = port.clear(ClearBuffer::Output);
            // Linux' drivers of USB adapters drop nothing: without the handshake the rest goes
            // out, or the close would wait for it
            if port.bytes_to_write().is_ok_and(|n| n > 0) {
                let _ = port.set_flow_control(FlowControl::None);
            }
        }
    }
}

/// Bytes a serial port is given in one write on Windows: one packet of a USB serial device
/// (CDC, Windows' driver usbser.sys). When the port's timeout ends a write, this driver reports
/// none of the bytes the device has taken, so what was longer than a packet went out again from
/// its start: at a Quansheng UV-K5 V3 a burst of three long frames repeated itself until
/// [`WRITE_TIMEOUT`]. One packet arrives whole or not at all.
const USB_PACKET: usize = 64;

/// The writing end of a serial port, at most [`USB_PACKET`] bytes at a time on Windows; its
/// `flush` does nothing. The port's `flush` is `FlushFileBuffers`, which waits without a
/// timeout until the driver reports everything sent, and some USB serial drivers never do: the
/// device thread then hangs in the kernel, and the process cannot be ended any more, not even in
/// the Task Manager, and keeps the port until Windows restarts (as Paxon 3 did when closing a
/// hostmode TNC, up to 3.18). Elsewhere it is `tcdrain`, which waits as long as the TNC holds
/// CTS. A write returns only once the driver has taken the bytes
/// (bounded by the port's write timeout), so there is nothing to wait for; what is still queued
/// at the end gets its time when the port is closed ([`SerialReader`]). Its handle is a copy
/// of the reader's; the port closes with the later of the two (logged, [`crate::trace`]).
pub(super) struct SerialWriter<W> {
    pub(super) port: ManuallyDrop<W>,
    pub(super) name: String,
}

impl<W: Write> Write for SerialWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let most = if cfg!(windows) { USB_PACKET } else { usize::MAX };
        self.port.write(&buf[..buf.len().min(most)]).map_err(told)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<W> Drop for SerialWriter<W> {
    fn drop(&mut self) {
        // SAFETY: dropped once, here; the port is not used after this
        unsafe { ManuallyDrop::drop(&mut self.port) };
        crate::trace::step(&format!("{}: Schreib-Handle geschlossen", self.name));
    }
}
