//! AXUDP devices on one local port, each with a station of its own, on 127.0.0.1.
//!
//! In a test program of its own that starts no process, as `axudp_drop.rs`.

use std::io::ErrorKind;
use std::net::UdpSocket;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use devices::axudp::{AxudpDevice, AxudpParams, AxudpUsersDevice, AxudpUsersParams, encode};
use devices::{Detail, Device, DeviceEvent, DeviceMessage, DeviceStatus, EventSink};
use ports::free_port;

mod ports;

const WAIT: Duration = Duration::from_secs(20);

fn is_free(port: u16) -> bool {
    UdpSocket::bind(("0.0.0.0", port)).is_ok()
}

/// A UI frame DL1ABC -> CQ with `text`.
fn frame(text: &str) -> Vec<u8> {
    let mut f = Vec::new();
    for (call, ssid) in [("CQ    ", 0xE0), ("DL1ABC", 0x61)] {
        f.extend(call.bytes().map(|b| b << 1));
        f.push(ssid);
    }
    f.extend_from_slice(&[0x03, 0xF0]);
    f.extend_from_slice(text.as_bytes());
    f
}

/// Another station: a socket on a port of its own.
struct Station(UdpSocket);

impl Station {
    fn new() -> Station {
        let s = UdpSocket::bind(("127.0.0.1", free_port())).unwrap();
        s.set_read_timeout(Some(WAIT)).unwrap();
        Station(s)
    }

    fn port(&self) -> u16 {
        self.0.local_addr().unwrap().port()
    }

    fn send(&self, to: u16, text: &str) {
        self.0.send_to(&encode(&frame(text)), ("127.0.0.1", to)).unwrap();
    }

    /// The next datagram is the frame with `text`, from the port `from`.
    fn expect(&self, from: u16, text: &str) {
        let mut buf = [0u8; 512];
        let (n, sender) = loop {
            match self.0.recv_from(&mut buf) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => break r.expect("datagram"),
            }
        };
        assert_eq!(buf[..n], encode(&frame(text))[..]);
        assert_eq!(sender.port(), from);
    }
}

struct Opened {
    device: AxudpDevice,
    events: Receiver<DeviceMessage>,
}

impl Opened {
    fn new(local_port: u16, remote_port: u16) -> Opened {
        let (tx, events) = mpsc::channel();
        let params = AxudpParams {
            host: "127.0.0.1".into(),
            remote_port,
            local_port,
            keepalive: 0,
            ..Default::default()
        };
        Opened { device: AxudpDevice::open(params, EventSink::new(1, tx)), events }
    }

    fn ready(local_port: u16, remote_port: u16) -> Opened {
        let d = Opened::new(local_port, remote_port);
        assert_eq!(d.settled(), (DeviceStatus::Ready, Detail::Text(String::new())));
        d
    }

    fn next(&self) -> DeviceEvent {
        self.events.recv_timeout(WAIT).expect("event").event
    }

    /// The next status but `Init`.
    fn settled(&self) -> (DeviceStatus, Detail) {
        loop {
            match self.next() {
                DeviceEvent::Status { status: DeviceStatus::Init, .. }
                | DeviceEvent::Opened { .. } => {}
                DeviceEvent::Status { status, detail } => return (status, detail),
                e => panic!("{e:?}"),
            }
        }
    }

    fn send(&self, text: &str) {
        assert!(self.device.send(vec![frame(text)]));
    }

    /// The next event is the frame with `text`.
    fn expect(&self, text: &str) {
        assert_eq!(self.next(), DeviceEvent::Frame(frame(text)));
    }

    fn close(mut self) {
        self.device.close();
        assert_eq!(self.next(), DeviceEvent::Closed);
    }
}

#[test]
fn several_stations_on_one_port() {
    let port = free_port();
    let stations = [Station::new(), Station::new(), Station::new()];
    let devices = stations.each_ref().map(|s| Opened::ready(port, s.port()));
    // from a port that none of them has: nobody can tell whose it is
    Station::new().send(port, "stranger");
    for (i, (s, d)) in stations.iter().zip(&devices).enumerate() {
        s.send(port, &format!("to {i}"));
        d.send(&format!("from {i}"));
    }
    for (i, (s, d)) in stations.iter().zip(&devices).enumerate() {
        d.expect(&format!("to {i}"));
        s.expect(port, &format!("from {i}"));
    }
    devices.into_iter().for_each(Opened::close);
    assert!(is_free(port));
}

#[test]
fn devices_come_and_go() {
    let port = free_port();
    let (a, b) = (Station::new(), Station::new());
    let mut first = Opened::ready(port, a.port());
    let mut second = Opened::ready(port, b.port());
    for n in 0..5 {
        // the first one, then the second one, again and again: the other one goes on
        first.close();
        second.send("alone");
        b.expect(port, "alone");
        b.send(port, "alone");
        second.expect("alone");
        first = Opened::ready(port, a.port());
        let text = format!("both {n}");
        a.send(port, &text);
        b.send(port, &text);
        first.expect(&text);
        second.expect(&text);
        second.close();
        second = Opened::ready(port, b.port());
    }
    first.close();
    assert!(!is_free(port));
    second.close();
    assert!(is_free(port));
    // and again, by the only one
    for _ in 0..3 {
        Opened::ready(port, a.port()).close();
        assert!(is_free(port));
    }
}

/// Devices that open the port while the last one of the others closes it.
#[test]
fn devices_come_and_go_at_once() {
    let port = free_port();
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let station = Station::new();
                for n in 0..8 {
                    let d = Opened::ready(port, station.port());
                    d.send(&n.to_string());
                    station.expect(port, &n.to_string());
                    d.close();
                }
            });
        }
    });
    assert!(is_free(port));
}

/// Windows reports a station that is not there (ICMP "port unreachable") at the socket.
#[test]
fn a_station_that_is_not_there_disturbs_nobody() {
    let port = free_port();
    let there = Station::new();
    let nobody = Opened::ready(port, free_port());
    let device = Opened::ready(port, there.port());
    for n in 0..50 {
        let text = n.to_string();
        nobody.send(&text);
        device.send(&text);
        there.expect(port, &text);
        there.send(port, &text);
        device.expect(&text);
    }
    // it has nothing to say, up to its end
    nobody.close();
    device.close();
}

#[test]
fn a_station_of_another_device() {
    let port = free_port();
    let station = Station::new();
    let first = Opened::ready(port, station.port());
    let second = Opened::new(port, station.port());
    let partner = format!("127.0.0.1:{}", station.port());
    assert_eq!(second.settled(), (DeviceStatus::Error, Detail::PartnerTaken { port, partner }));
    second.send("dropped");
    first.send("first");
    station.expect(port, "first");
    station.send(port, "first");
    first.expect("first");
    // the station gets free: the other device takes it at once
    first.close();
    assert_eq!(second.settled().0, DeviceStatus::Ready);
    station.send(port, "second");
    second.expect("second");
    second.send("second");
    station.expect(port, "second");
    second.close();
    assert!(is_free(port));
}

#[test]
fn a_port_of_another_program() {
    let port = free_port();
    let other = UdpSocket::bind(("0.0.0.0", port)).unwrap();
    let station = Station::new();
    for _ in 0..2 {
        let d = Opened::new(port, station.port());
        let (status, detail) = d.settled();
        assert_eq!(status, DeviceStatus::Error);
        assert!(matches!(detail, Detail::UdpPortFailed { port: p, .. } if p == port));
        assert_eq!(d.next(), DeviceEvent::Closed);
    }
    drop(other);
    Opened::ready(port, station.port()).close();
}

/// An SABM `from` -> `to`.
fn sabm(from: &str, to: &str) -> Vec<u8> {
    let mut f = Vec::new();
    for (call, ssid) in [(to, 0xE0), (from, 0x61)] {
        f.extend(format!("{call:6}").bytes().map(|b| b << 1));
        f.push(ssid);
    }
    f.push(0x3F);
    f
}

struct Access {
    device: AxudpUsersDevice,
    events: Receiver<DeviceMessage>,
}

impl Access {
    fn new(params: &AxudpUsersParams) -> Access {
        let (tx, events) = mpsc::channel();
        Access { device: AxudpUsersDevice::open(params.clone(), EventSink::new(1, tx)), events }
    }

    /// The next event but `Init`, `Opened` and a new number of stations.
    fn next(&self) -> DeviceEvent {
        loop {
            match self.events.recv_timeout(WAIT).expect("event").event {
                DeviceEvent::Status { status: DeviceStatus::Init, .. }
                | DeviceEvent::Status { detail: Detail::Users(_), .. }
                | DeviceEvent::Opened { .. } => {}
                e => return e,
            }
        }
    }

    fn close(mut self) {
        self.device.close();
        assert_eq!(self.next(), DeviceEvent::Closed);
    }
}

const READY: DeviceEvent =
    DeviceEvent::Status { status: DeviceStatus::Ready, detail: Detail::None };

impl Station {
    fn send_raw(&self, to: u16, frame: &[u8]) {
        self.0.send_to(&encode(frame), ("127.0.0.1", to)).unwrap();
    }

    fn expect_raw(&self, frame: &[u8]) {
        let mut buf = [0u8; 512];
        let n = loop {
            match self.0.recv_from(&mut buf) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                r => break r.expect("datagram").0,
            }
        };
        assert_eq!(buf[..n], encode(frame)[..]);
    }
}

/// Stations nobody has entered reach the user access and get its answers at the port they send
/// from; with `direct` each other too. They are known again after a restart.
#[test]
fn users_from_anywhere() {
    let folder = std::env::temp_dir().join(format!("paxon-users-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = Some(folder.join("users.state"));
    let port = free_port();
    let params = AxudpUsersParams { local_port: port, direct: true, file, ..Default::default() };
    let access = Access::new(&params);
    assert_eq!(access.next(), READY);
    let (a, b) = (Station::new(), Station::new());
    a.send_raw(port, &sabm("DL1ABC", "DB0NOD"));
    assert_eq!(access.next(), DeviceEvent::Frame(sabm("DL1ABC", "DB0NOD")));
    b.send_raw(port, &sabm("DL2XYZ", "DL1ABC"));
    assert_eq!(access.next(), DeviceEvent::Frame(sabm("DL2XYZ", "DL1ABC")));
    a.expect_raw(&sabm("DL2XYZ", "DL1ABC"));
    let to = |call: &str| sabm("DB0NOD", call);
    assert!(access.device.send(vec![to("DL9ZZZ"), to("DL2XYZ"), to("DL1ABC")]));
    a.expect_raw(&to("DL1ABC"));
    b.expect_raw(&to("DL2XYZ"));

    // a second one on the port waits until the first has gone
    let second = Access::new(&AxudpUsersParams { direct: false, ..params.clone() });
    let taken = Detail::UsersTaken(port);
    assert!(taken.tries_again());
    let status = DeviceStatus::Error;
    assert_eq!(second.next(), DeviceEvent::Status { status, detail: taken });
    access.close();
    assert_eq!(second.next(), READY);
    second.close();

    let again = Access::new(&params);
    loop {
        // (told with the stations it knows)
        let e = again.events.recv_timeout(WAIT).expect("event").event;
        if e == (DeviceEvent::Status { status: DeviceStatus::Ready, detail: Detail::Users(2) }) {
            break;
        }
    }
    assert!(again.device.send(vec![to("DL1ABC")]));
    a.expect_raw(&to("DL1ABC"));
    again.close();
    assert!(is_free(port));
    std::fs::remove_dir_all(&folder).unwrap();
}
