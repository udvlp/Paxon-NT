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
