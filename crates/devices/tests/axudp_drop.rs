//! In a test program of its own: on Linux a process started by another test holds copies of all
//! open sockets from its fork until it runs its program, and the port would still be taken then
//! although the device has closed it.

use std::net::UdpSocket;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use devices::axudp::{AxudpDevice, AxudpParams};
use devices::{DeviceEvent, DeviceMessage, DeviceStatus, EventSink};

/// A device dropped without a close ends its thread at once and frees its port.
#[test]
fn drop_closes_the_device() {
    let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    let free = UdpSocket::bind("0.0.0.0:0").unwrap();
    let local_port = free.local_addr().unwrap().port();
    drop(free);
    let params = AxudpParams {
        host: "127.0.0.1".into(),
        remote_port: peer.local_addr().unwrap().port(),
        local_port,
        keepalive: 0,
        ..Default::default()
    };
    let (tx, rx) = mpsc::channel::<DeviceMessage>();
    let next_event = || rx.recv_timeout(Duration::from_secs(5)).expect("event").event;
    let d = AxudpDevice::open(params, EventSink::new(1, tx));
    loop {
        match next_event() {
            DeviceEvent::Status { status: DeviceStatus::Ready, .. } => break,
            DeviceEvent::Status { status: DeviceStatus::Error, detail } => panic!("{detail}"),
            _ => {}
        }
    }
    let begun = Instant::now();
    drop(d);
    assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
    assert_eq!(next_event(), DeviceEvent::Closed);
    UdpSocket::bind(("0.0.0.0", local_port)).expect("the port is free again");
}
