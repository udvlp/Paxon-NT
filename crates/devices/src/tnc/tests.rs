use super::pipe::*;
use super::*;
use crate::{DeviceMessage, StreamFault, kiss, sixpack};

/// A serial port whose flush would never return (`FlushFileBuffers` of some USB serial
/// drivers, `tcdrain` while the TNC holds CTS): a write still completes, and the port's flush
/// is not called.
#[test]
fn serial_writes_do_not_wait_for_the_driver() {
    struct NeverFlushed(Vec<u8>);
    impl Write for NeverFlushed {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            panic!("it would hang here");
        }
    }
    let mut w =
        SerialWriter { port: ManuallyDrop::new(NeverFlushed(Vec::new())), name: "COM3".into() };
    write_all(&mut w, b"\x00\x01\x05JHOST0").unwrap();
    assert_eq!(w.port.0, b"\x00\x01\x05JHOST0");
}

/// The errors of a device that is no longer there (EIO, ENXIO) come from serialport without
/// the system's number: the port has gone all the same and is opened again.
#[cfg(unix)]
#[test]
fn a_port_that_has_gone_is_told_without_the_number_of_the_error() {
    struct Gone;
    impl Write for Gone {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            let kind = serialport::ErrorKind::Unknown;
            Err(serialport::Error::new(kind, "Input/output error").into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut w = SerialWriter { port: ManuallyDrop::new(Gone), name: "ttyUSB0".into() };
    let e = write_all(&mut w, b"abc").unwrap_err();
    assert!(reopens(&e), "{e:?}");
    assert_eq!(e.fault(), StreamFault::Write("Input/output error".into()));
}

/// The bytes queued at the close: as long as the port sends them it waits, also at a low baud
/// rate; a TNC that holds the handshake gets a second more than they take, six at most.
#[test]
fn a_closing_port_waits_for_what_it_still_sends() {
    let begun = Instant::now();
    // 240 bytes take two seconds
    let sent = |ms: u128| u32::try_from(ms * 120 / 1000).unwrap();
    let left =
        wait_until_sent(|| Some(240u32.saturating_sub(sent(begun.elapsed().as_millis()))), 1200);
    assert_eq!(left, Some(0));
    assert!(begun.elapsed() >= Duration::from_millis(1900));

    for (bytes, baudrate, ms) in [(96, 9600, 1100), (4000, 1200, 6000)] {
        let begun = Instant::now();
        assert_eq!(wait_until_sent(|| Some(bytes), baudrate), Some(bytes));
        let waited = begun.elapsed();
        assert!(waited >= Duration::from_millis(ms), "{waited:?}");
        assert!(waited < Duration::from_millis(ms + 3000), "{waited:?}");
    }
    assert_eq!(wait_until_sent(|| None, 9600), None);
}

/// Windows' driver for USB serial devices reports nothing taken when the timeout ends a write,
/// whatever packets of it have gone: a burst still reaches the device once.
#[cfg(windows)]
#[test]
fn a_burst_reaches_a_usb_device_once() {
    /// Takes whole packets of a write, two at most until its timeout, and reports only a write
    /// that went whole.
    struct Usbser(Vec<u8>);
    impl Write for Usbser {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let taken = buf.len().min(128);
            self.0.extend_from_slice(&buf[..taken]);
            Ok(if taken == buf.len() { taken } else { 0 })
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let burst: Vec<u8> = (0..2555u32).map(|i| i as u8).collect();
    let mut w = SerialWriter { port: ManuallyDrop::new(Usbser(Vec::new())), name: "COM3".into() };
    write_all(&mut w, &burst).unwrap();
    assert_eq!(w.port.0, burst);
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

/// A serial port under Windows reports a timeout as `Ok(0)`: tried again as one, before the
/// first byte and within the frame.
#[test]
fn write_retries_while_the_port_takes_nothing() {
    let mut w = Scripted::new([Ok(0), Ok(0), Ok(2), Ok(0), Ok(1), Ok(0)], Ok(2));
    write_all(&mut w, b"hello").unwrap();
    assert_eq!(w.taken, b"hello");
    assert_eq!(w.writes, 7);
    assert!(w.flushed);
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
    for timeout in [Err(ErrorKind::TimedOut), Ok(0)] {
        let mut w = Scripted::new([], timeout);
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || None, limit);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() >= limit, "{:?}", begun.elapsed());
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        assert!(w.writes > 1);
        assert!(w.taken.is_empty());
        assert!(!w.flushed);
    }
}

/// The limit counts from the last bytes the port has taken: a window of frames that takes
/// longer at a low baud rate goes out.
#[test]
fn a_slow_port_gets_a_long_write_done() {
    // (much longer than a byte takes: a busy computer may stop the test for a while)
    let limit = Duration::from_secs(1);
    let mut w = Slow { taken: Vec::new(), turn: false };
    let begun = Instant::now();
    write_until(&mut w, &[7; 20], || None, limit).unwrap();
    assert!(begun.elapsed() > limit);
    assert_eq!(w.taken, [7; 20]);
}

/// Takes a byte, then nothing for 60 ms.
struct Slow {
    taken: Vec<u8>,
    turn: bool,
}

impl Write for Slow {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.turn = !self.turn;
        if !self.turn {
            thread::sleep(Duration::from_millis(60));
            return Ok(0);
        }
        self.taken.push(buf[0]);
        Ok(1)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// After the close's grace a write the TNC has not begun to take is given up at once; one
/// it has begun gets the full limit, so that no frame is cut off.
#[test]
fn write_begun_before_the_close_gets_the_full_limit() {
    let closed = Instant::now().checked_sub(CLOSE_GRACE * 2).expect("uptime");
    for timeout in [Err(ErrorKind::TimedOut), Ok(0)] {
        let mut w = Scripted::new([], timeout);
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || Some(closed), WRITE_TIMEOUT);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() < Duration::from_secs(1), "{:?}", begun.elapsed());
        assert_eq!(w.writes, 1);

        // the first byte is taken, then the port holds the handshake
        let limit = Duration::from_millis(50);
        let mut w = Scripted::new([Ok(1)], timeout);
        let begun = Instant::now();
        let r = write_until(&mut w, b"abc", || Some(closed), limit);
        assert!(matches!(r, Err(StreamError::WriteTimeout)));
        assert!(begun.elapsed() >= limit, "{:?}", begun.elapsed());
        assert!(w.writes > 2);
        assert_eq!(w.taken, b"a");
    }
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
    // a name stands in place of the port, what is stored stays, and nothing opens again
    let named = TncParams { name: " 70 cm ".into(), ..p.clone() };
    assert_eq!(named.radio_name(TncKind::Kiss), "KISS 70 cm");
    assert_eq!(named.radio_name(TncKind::Soundmodem), "Soundmodem 70 cm");
    assert_eq!(named.radio_name(TncKind::Aatis), "AATiS 70 cm");
    assert_eq!(named.radio_id(TncKind::Kiss), "KISS:COM3:2");
    assert!(!p.needs_restart(&named));
    let d = TncParams { port: tcp_address("localhost", DIREWOLF_PORT), ..p.clone() };
    assert_eq!(d.radio_name(TncKind::Direwolf), "KISS localhost:8001");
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

#[test]
fn mac_ports_of_devices_only() {
    let raw = [
        "/dev/cu.Bluetooth-Incoming-Port",
        "/dev/tty.Bluetooth-Incoming-Port",
        "/dev/cu.debug-console",
        "/dev/tty.debug-console",
        "/dev/cu.wlan-debug",
        "/dev/tty.wlan-debug",
        "/dev/cu.usbmodem6P00011",
        "/dev/tty.usbmodem6P00011",
        // a TNC paired over Bluetooth
        "/dev/cu.TH-D75",
        "/dev/tty.TH-D75",
        // without its pair
        "/dev/tty.alone",
    ];
    let ports = mac_ports(raw.map(String::from).to_vec());
    assert_eq!(ports, ["/dev/cu.usbmodem6P00011", "/dev/cu.TH-D75", "/dev/tty.alone"]);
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

/// A KISS TNC behind a pty, as Dire Wolf offers one (`-p`): the slave's name is the port.
/// The pty is left as `openpty` makes it (canonical, with echo), so the device must carry the
/// bytes unchanged on its own.
#[cfg(unix)]
#[test]
fn kiss_over_a_pty() {
    use std::ffi::CStr;
    use std::fs::File;
    use std::os::unix::io::FromRawFd;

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
    // SAFETY: ttyname gives a 0-terminated name or null
    let name = unsafe {
        let p = libc::ttyname(slave);
        assert!(!p.is_null());
        CStr::from_ptr(p).to_string_lossy().into_owned()
    };
    // SAFETY: the descriptors opened above, owned by the files from here on; the slave is
    // kept open as Dire Wolf keeps it, so the pty stays while the device reopens it
    let (mut tnc, _slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };

    let p = TncParams { port: name.clone(), ..Default::default() };
    let (tx, events) = mpsc::channel();
    let mut device = TncDevice::open(TncKind::Kiss, p.clone(), EventSink::new(1, tx));
    let next = || events.recv_timeout(Duration::from_secs(5)).expect("event").event;
    loop {
        match next() {
            DeviceEvent::Status { status: DeviceStatus::Ready, .. } => break,
            DeviceEvent::Status { status: DeviceStatus::Error, detail } => panic!("{detail}"),
            _ => {}
        }
    }
    let read = |tnc: &mut File, n: usize| {
        let mut v = vec![0u8; n];
        tnc.read_exact(&mut v).unwrap();
        v
    };
    let init = kiss::init_sequence(&p);
    assert_eq!(read(&mut tnc, init.len()), init);
    // a frame with the bytes a terminal would change: CR, LF, ^C, ^D, DEL
    let mut f = frame();
    f.extend_from_slice(&[0x0D, 0x0A, 0x03, 0x04, 0x7F, 0x11, 0x13]);
    let wire = kiss::encode(0, 0, &f);
    tnc.write_all(&wire).unwrap();
    assert_eq!(next(), DeviceEvent::Frame(f.clone()));
    assert!(device.send(vec![f]));
    // nothing echoed before the frame
    assert_eq!(read(&mut tnc, wire.len()), wire);
    device.close();
    while next() != DeviceEvent::Closed {}
}

/// A FIFO as port: opened for reading and writing it carries the bytes unchanged and in order,
/// here back to the same link, and a read without bytes times out instead of failing.
#[cfg(unix)]
#[test]
fn a_fifo_carries_bytes() {
    let dir = std::env::temp_dir().join(format!("paxon-fifo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tnc");
    let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: a 0-terminated path
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let Link { mut reader, mut writer, .. } =
        open_serial(path.to_str().unwrap(), 9600, Rts::On, Duration::from_millis(20))
            .expect("open the FIFO");
    let mut buf = [0u8; 64];
    let quiet = reader.read(&mut buf);
    assert!(
        matches!(&quiet, Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)),
        "{quiet:?}"
    );
    let data: Vec<u8> = (0..=255u8).collect();
    write_all(&mut *writer, &data).unwrap();
    let mut got = Vec::new();
    while got.len() < data.len() {
        match reader.read(&mut buf) {
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {}
            Err(e) => panic!("{e}"),
        }
    }
    assert_eq!(got, data);
    drop((reader, writer));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The server's end of a new named pipe with one instance.
#[cfg(windows)]
fn named_pipe(name: &str) -> std::fs::File {
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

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
    // SAFETY: the pipe created above, owned by the file from here on
    unsafe { std::fs::File::from_raw_handle(h) }
}

/// A write goes out while the read beside it waits, which returns with the first bytes.
#[cfg(windows)]
#[test]
fn a_pipe_is_read_and_written_at_once() {
    const LONG: Duration = Duration::from_secs(20);
    let name = format!(r"\\.\pipe\paxon-nt-both-ways-{}", std::process::id());
    let mut server = named_pipe(&name);
    let link = stream::open_unless_serial(&name, LONG).unwrap().unwrap();
    let Link { mut reader, mut writer, .. } = link;
    let begun = Instant::now();
    let reading = thread::spawn(move || {
        let mut buf = [0u8; 100];
        let n = reader.read(&mut buf).unwrap();
        (buf[..n].to_vec(), reader)
    });
    thread::sleep(Duration::from_millis(100));
    writer.write_all(b"out").unwrap();
    let mut got = [0u8; 3];
    server.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"out");
    server.write_all(b"in").unwrap();
    let (got, mut reader) = reading.join().unwrap();
    assert_eq!(got, b"in");
    assert!(begun.elapsed() < LONG / 2);
    // the other end goes: the end of the stream
    drop(server);
    assert_eq!(reader.read(&mut [0; 10]).unwrap(), 0);
    assert!(writer.write(b"x").is_err());
}

/// Reads that end without bytes all the time lose none that come just then.
#[cfg(windows)]
#[test]
fn reads_that_time_out_lose_nothing() {
    const ALL: usize = 60_000;
    let name = format!(r"\\.\pipe\paxon-nt-time-outs-{}", std::process::id());
    let mut server = named_pipe(&name);
    let limit = Duration::from_millis(1);
    let Link { mut reader, writer, .. } =
        stream::open_unless_serial(&name, limit).unwrap().unwrap();
    let data: Vec<u8> = (0..ALL).map(|i| (i % 251) as u8).collect();
    let sending = {
        let data = data.clone();
        thread::spawn(move || {
            for c in data.chunks(97) {
                server.write_all(c).unwrap();
                // at changing points of the reads
                let begun = Instant::now();
                while begun.elapsed() < Duration::from_micros(900 + 7 * u64::from(c[0])) {
                    thread::yield_now();
                }
            }
            server
        })
    };
    let (mut got, mut ended, mut buf) = (Vec::new(), 0, [0u8; 1000]);
    while got.len() < ALL {
        match reader.read(&mut buf) {
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) => {
                assert_eq!(e.kind(), ErrorKind::TimedOut, "{e}");
                ended += 1;
            }
        }
    }
    assert!(got == data, "bytes lost or changed");
    assert!(ended > 20, "only {ended} reads without bytes");
    drop((sending.join().unwrap(), writer));
}

/// Needs a serial port whose TXD and RXD are joined (`PAXON_TEST_COM`, as below): what is
/// written comes back whole, while the reader waits all the time.
#[test]
#[ignore = "needs a serial port with a loopback, named in PAXON_TEST_COM"]
fn serial_bytes_come_back() {
    let Ok(port) = std::env::var("PAXON_TEST_COM") else {
        eprintln!("PAXON_TEST_COM is not set: nothing checked");
        return;
    };
    let Link { mut reader, mut writer, .. } =
        open_serial(&port, 115_200, Rts::On, READ_TIMEOUT).expect("open");
    let data: Vec<u8> = (0..20_000u32).map(|i| (i % 251) as u8).collect();
    let sending = {
        let data = data.clone();
        thread::spawn(move || {
            for (i, c) in data.chunks(300).enumerate() {
                write_all(&mut *writer, c).expect("write");
                if i % 10 == 0 {
                    thread::sleep(READ_TIMEOUT * 3 / 2);
                }
            }
            writer
        })
    };
    let (mut got, mut buf, begun) = (Vec::new(), [0u8; 4096], Instant::now());
    while got.len() < data.len() && begun.elapsed() < Duration::from_secs(20) {
        match reader.read(&mut buf) {
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) => assert_eq!(e.kind(), ErrorKind::TimedOut, "{e}"),
        }
    }
    assert_eq!(got.len(), data.len());
    assert!(got == data, "bytes changed");
    let quiet = Instant::now();
    assert_eq!(reader.read(&mut buf).unwrap_err().kind(), ErrorKind::TimedOut);
    eprintln!("{port}: a read without bytes takes {:?}", quiet.elapsed());
    drop(sending.join().unwrap());
}

/// A KISS TNC behind a named pipe, as test setups use it instead of a serial port.
#[cfg(windows)]
#[test]
fn kiss_over_named_pipe() {
    use std::fs::File;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Pipes::ConnectNamedPipe;

    let name = format!(r"\\.\pipe\paxon-nt-tnc-test-{}", std::process::id());
    let mut server = named_pipe(&name);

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
    unsafe { ConnectNamedPipe(server.as_raw_handle(), std::ptr::null_mut()) };

    let read = |server: &mut File, n: usize| {
        let mut v = vec![0u8; n];
        server.read_exact(&mut v).unwrap();
        v
    };
    let init = kiss::init_sequence(&p);
    assert_eq!(read(&mut server, init.len()), init);
    // a while without bytes: the reads time out without failing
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

/// Measurement, not a check: how long a write to a real serial port takes while the reader
/// thread waits in a read of [`READ_TIMEOUT`] on the cloned handle. Needs a serial port
/// that takes bytes without a device answering (one end of a com0com pair, a USB adapter with
/// nothing attached):
///
/// `PAXON_TEST_COM=COM7 cargo test -p devices --release -- --ignored --nocapture
/// serial_write_beside_a_waiting_read`
///
/// Writes of 20 bytes at 115200 baud take under 2 ms by themselves, and no longer beside the
/// read. (Without overlapped I/O Windows serialises both: they took up to the read timeout.)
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
        !seen.iter().any(|e| matches!(e, DeviceEvent::Status { status: DeviceStatus::Error, .. })),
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
    let link = Arc::new(std::sync::Mutex::new(Some(Link::new(Box::new(host_r), Box::new(host_w)))));
    let settings = LineSettings { baudrate: 9600, rts: Rts::On };
    let port = "sixpack-ring-of-two";
    let start = |tnc: u8| {
        let p = TncParams { port: port.into(), kiss_port: tnc, full_duplex: true, ..com9() };
        let link = Arc::clone(&link);
        let open = move || {
            line::open(port, settings, tnc, || link.lock().unwrap().take().ok_or(OpenError::NoPort))
        };
        let (tx, events) = mpsc::channel();
        let pause = Duration::from_secs(30);
        let device =
            TncDevice::open_with(TncKind::Sixpack, p, EventSink::new(tnc as u32, tx), pause, open);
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
    /// The TNC holds the handshake: writes time out.
    held: bool,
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
        if s.held {
            drop(s);
            thread::sleep(Duration::from_millis(5));
            return Err(ErrorKind::TimedOut.into());
        }
        s.written.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The USB adapter comes after the program (a service starts before the system has found it):
/// the port is tried until it is there. A port that is not set is not.
#[test]
fn a_port_missing_at_the_start_is_opened_later() {
    let missing = Serial { gone: true, ..Serial::default() };
    let pause = Duration::from_millis(20);
    let mut t = Reopening::start_on(missing, TncKind::Kiss, &TncParams::default(), pause);
    for _ in 0..2 {
        assert!(matches!(t.status(DeviceStatus::Error), Detail::Reopening(_)));
    }
    t.serial().gone = false;
    t.status(DeviceStatus::Ready);
    assert_eq!(t.serial().opened, 1);
    t.device.close();

    let port = || "COM9".to_string();
    let source = || io::Error::from(ErrorKind::NotFound);
    assert!(OpenError::Serial { port: port(), source: source().into() }.retry());
    assert!(OpenError::Modem { port: port(), error: String::new() }.retry());
    assert!(!OpenError::NoPort.retry());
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
        Self::start_on(Serial::default(), kind, p, pause)
    }

    fn start_on(serial: Serial, kind: TncKind, p: &TncParams, pause: Duration) -> Reopening {
        let serial = Arc::new(std::sync::Mutex::new(serial));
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
                let mut link = Link::new(Box::new(end()), Box::new(end()));
                link.write_limit = Duration::from_millis(300);
                Ok(link)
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

/// Another channel access goes out while the port stays open, and again after the port was gone.
#[test]
fn another_channel_access_outlasts_a_reopen() {
    let p = com9();
    let mut t = Reopening::start(TncKind::Kiss, &p, Duration::from_millis(50));
    t.status(DeviceStatus::Ready);
    let init = kiss::init_sequence(&p);
    assert_eq!(t.written(init.len()), init);
    let access = ChannelAccess {
        tx_delay: 40,
        persistence: 127,
        slot_time: 8,
        tx_tail: 1,
        full_duplex: false,
        send_params: true,
        ..Default::default()
    };
    t.device.set_access(access);
    let mut new = p.clone();
    new.set_access(access);
    let init = kiss::init_sequence(&new);
    assert_eq!(t.written(init.len()), init);
    assert_eq!(t.serial().opened, 1);
    t.serial().gone = true;
    t.status(DeviceStatus::Error);
    t.serial().gone = false;
    t.status(DeviceStatus::Ready);
    assert_eq!(t.written(init.len()), init);
    t.device.close();
    t.closed();
}

/// A TNC that takes nothing for the time of a write (it hangs, or holds the handshake) does not
/// end the device: the port is opened again until it takes the parameters.
#[test]
fn a_tnc_that_takes_nothing_is_opened_again() {
    let mut t = Reopening::start(TncKind::Kiss, &com9(), Duration::from_millis(50));
    t.status(DeviceStatus::Ready);
    let init = kiss::init_sequence(&com9());
    assert_eq!(t.written(init.len()), init);
    t.serial().held = true;
    assert!(t.device.send(vec![frame()]));
    let timeout = Detail::Reopening(Box::new(Detail::Stream(StreamFault::WriteTimeout)));
    for _ in 0..2 {
        assert_eq!(t.status(DeviceStatus::Error), timeout);
    }
    t.serial().held = false;
    t.status(DeviceStatus::Ready);
    assert!(t.serial().opened >= 3);
    assert_eq!(t.written(init.len()), init);
    assert!(t.device.send(vec![frame()]));
    let wire = kiss::encode(0, 0, &frame());
    assert_eq!(t.written(wire.len()), wire);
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

/// A TNC with lines for its command mode: the device opens for layer 2 once it is in KISS, and
/// its close waits until the TNC has left KISS.
#[test]
fn kiss_is_entered_before_the_operation_and_left_after_it() {
    let (_to_host, host_r) = pipe();
    let (host_w, mut from_host) = pipe();
    let (tx, events) = mpsc::channel();
    let mode = KissMode { init: vec!["KISS ON".into()], leave: true, exit: vec!["TN 0,0".into()] };
    let p = TncParams { mode, send_params: false, ..TncParams::default() };
    let mut device = TncDevice::open_link(
        "KISS test".into(),
        "KISS:test:0".into(),
        "test".into(),
        Box::new(Kiss::new(&p)),
        Link::new(Box::new(host_r), Box::new(host_w)),
        EventSink::new(3, tx),
    );
    let mut received = move || {
        let (mut all, mut buf) = (Vec::new(), [0u8; 256]);
        while let Ok(n) = from_host.read(&mut buf)
            && n > 0
        {
            all.extend_from_slice(&buf[..n]);
        }
        all
    };
    let begun = Instant::now();
    loop {
        match events.recv_timeout(Duration::from_secs(10)).expect("event").event {
            DeviceEvent::Opened { .. } => break,
            DeviceEvent::Frame(f) => panic!("{f:?}"),
            _ => {}
        }
    }
    assert!(begun.elapsed() >= Duration::from_secs(2), "{:?}", begun.elapsed());
    assert_eq!(received(), b"\xC0\xFF\xC0\rKISS ON\r");
    device.close();
    assert_eq!(received(), b"\xC0\xFF\xC0TN 0,0\r");
    let last = events.try_iter().last().map(|e| e.event);
    assert_eq!(last, Some(DeviceEvent::Closed));
}
