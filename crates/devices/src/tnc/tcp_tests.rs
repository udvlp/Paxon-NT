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

#[test]
fn network_ports() {
    for port in ["pxdragon-lan:3000", "192.0.2.7:3000", "[::1]:3000"] {
        assert_eq!(network_address(&format!(" {port} ")), Some(port));
    }
    for port in [
        "COM3",
        "/dev/ttyUSB0",
        "/dev/serial/by-path/pci-0000:00:14.0-usb-0:2:1",
        r"\\.\pipe\tnc:1",
        ":3000",
        "pxdragon-lan",
        "pxdragon-lan:",
        "pxdragon-lan:0",
        "pxdragon-lan:70000",
        "",
    ] {
        assert_eq!(network_address(port), None, "{port}");
    }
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
    let mut device = TncDevice::open_with(TncKind::Direwolf, p, EventSink::new(7, tx), pause, open);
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

/// A message from the client to the made-up AGWPE server: radio port, kind, data.
fn agwpe_message(s: &mut TcpStream) -> (u8, u8, Vec<u8>) {
    let header = read_n(s, agwpe::HEADER_LEN);
    let len = u32::from_le_bytes(header[28..32].try_into().unwrap()) as usize;
    (header[0], header[4], read_n(s, len))
}

/// The client that connects next, after the start of the interface: login, the question for
/// the radio ports, raw frames on.
fn agwpe_client(l: &TcpListener) -> TcpStream {
    let (mut s, _) = l.accept().unwrap();
    let (port, kind, data) = agwpe_message(&mut s);
    assert_eq!((port, kind, data.len()), (0, agwpe::LOGIN, 510));
    assert!(data.starts_with(b"DL1ABC\0") && data[255..].starts_with(b"geheim\0"));
    assert_eq!(agwpe_message(&mut s), (0, agwpe::PORTS, Vec::new()));
    assert_eq!(agwpe_message(&mut s), (0, agwpe::RAW_ON, Vec::new()));
    s
}

/// The next error of the device: the cause it opens the connection again for.
fn reopened_for(events: &Receiver<DeviceMessage>) -> Detail {
    wait(events, |e| match e {
        DeviceEvent::Status { status: DeviceStatus::Error, detail: Detail::Reopening(cause) } => {
            Some((**cause).clone())
        }
        _ => None,
    })
}

/// AGWPE over TCP against a server made up here: logged in and asked for its radio ports, the
/// device is ready with the name of its own, carries frames both ways (also cut into pieces)
/// and connects again, with the whole start, when the server ends the connection, sends
/// something else than the interface or lacks the radio port.
#[test]
fn agwpe_over_tcp() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let p = TncParams {
        port: address.clone(),
        kiss_port: 1,
        login: Some(agwpe::Login { user: "DL1ABC".into(), password: "geheim".into() }),
        ..TncParams::default()
    };
    let (tx, events) = mpsc::channel();
    let open = {
        let a = address.clone();
        move || open_tcp(&a, READ_TIMEOUT)
    };
    let pause = Duration::from_millis(50);
    let mut device = TncDevice::open_with(TncKind::Agwpe, p, EventSink::new(7, tx), pause, open);

    let ready = |s: &mut TcpStream| {
        s.write_all(&agwpe::encode(0, agwpe::PORTS, b"2;Port1 VHF;Port2 UHF;\0")).unwrap();
        let expect = format!("Port2 UHF, {address}");
        wait(&events, |e| match e {
            DeviceEvent::Status { status: DeviceStatus::Ready, detail: Detail::Text(t) } => {
                (*t == expect).then_some(())
            }
            _ => None,
        });
    };
    let mut s = agwpe_client(&l);
    ready(&mut s);

    let f = vec![0x40; 16];
    assert!(device.send(vec![f.clone()]));
    let mut data = vec![0x10];
    data.extend(&f);
    assert_eq!(agwpe_message(&mut s), (1, agwpe::RAW_FRAME, data));
    // a frame of another radio port, then one of ours in pieces
    let received = vec![0x42; 16];
    s.write_all(&agwpe::encode_frame(0, &[0x44; 16])).unwrap();
    for piece in agwpe::encode_frame(1, &received).chunks(20) {
        s.write_all(piece).unwrap();
        s.flush().unwrap();
        thread::sleep(Duration::from_millis(20));
    }
    let got = wait(&events, |e| match e {
        DeviceEvent::Frame(g) => Some(g.clone()),
        _ => None,
    });
    assert_eq!(got, received);

    // the server ends the connection
    drop(s);
    assert!(matches!(reopened_for(&events), Detail::Stream(_)));
    let mut s = agwpe_client(&l);
    ready(&mut s);

    // no AGWPE: a length out of all proportion
    s.write_all(&[0xFF; 50]).unwrap();
    let fault = |f| Detail::Stream(crate::StreamFault::Agwpe(f));
    assert_eq!(reopened_for(&events), fault(crate::AgwpeFault::OutOfStep));
    let mut s = agwpe_client(&l);
    s.write_all(&agwpe::encode(0, agwpe::PORTS, b"1;Port1 VHF;")).unwrap();
    assert_eq!(reopened_for(&events), fault(crate::AgwpeFault::NoRadioPort(2)));
    let mut s = agwpe_client(&l);
    ready(&mut s);
    device.close();
}

/// A device closed while it connects starts no Direwolf any more, and one closed after the
/// start does not wait for it.
#[test]
fn a_closed_device_starts_no_direwolf() {
    let starts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let flags = Arc::new(StopFlags::default());
    let launcher = |stop: bool| {
        let (starts, flags) = (Arc::clone(&starts), Arc::clone(&flags));
        Launcher::with_spawn(Launch::default(), move |_: &Launch| {
            starts.fetch_add(1, Ordering::SeqCst);
            if stop {
                flags.stop(false);
            }
            let mut program = launch::sleeper()?;
            program.kill()?;
            Ok(program)
        })
    };
    let (tx, _events) = mpsc::channel();
    // (without an address every connect fails at once)
    let open = |l| direwolf_open_with(String::new(), Some(l), EventSink::new(7, tx.clone()));

    let begun = Instant::now();
    assert!(open(launcher(true))(&flags).is_err());
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert!(begun.elapsed() < LAUNCH_WAIT, "{:?}", begun.elapsed());

    assert!(open(launcher(false))(&flags).is_err());
    assert_eq!(starts.load(Ordering::SeqCst), 1, "started though closed");
}
