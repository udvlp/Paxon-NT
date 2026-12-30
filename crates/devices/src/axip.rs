//! AXIP: AX.25 frames straight in IP packets of protocol 93 (RFC 1226) to one other station, as
//! ax25ipd, BPQ and JNOS speak it. Every packet holds one frame with its FCS, as a datagram of
//! AXUDP does; only the UDP header is missing.
//!
//! So the device is that of [`crate::axudp`] over a raw socket: the same lookups, the same check
//! of the sender, the same dropped frames. What differs:
//!
//! - There are no ports. The stations are told apart by their address alone, so each address can
//!   belong to one device only, and all AXIP devices share the one raw socket.
//! - A raw socket gives the IPv4 header with each packet received, on every system
//!   ([`payload`] takes it off); for packets sent the system makes the header.
//! - The system gives a raw socket only to a program with special rights: Linux with
//!   `CAP_NET_RAW`, macOS to root, Windows to administrators. Without them the device ends with
//!   [`crate::Detail::RawSocketDenied`].
//! - The keepalive is off unless set: it keeps the port mapping of a router open, and AXIP has
//!   no ports to map. It is of use only behind a firewall that forgets a quiet station.
//!
//! IPv4 only, as AXUDP. Fragments are put together by the system before a raw socket sees them.

use std::io;
use std::net::UdpSocket;

use crate::axudp::{AxudpDevice, Carrier, Peer};
pub use crate::axudp::{MAX_KEEPALIVE, decode, encode};
use crate::shutdown::CloseLimits;
use crate::{DEFAULT_AX25_PARAMS, Device, EventSink};

/// The IP protocol number of AX.25.
pub const IP_PROTOCOL: u8 = 93;
/// s: off.
pub const DEFAULT_KEEPALIVE: u32 = 0;

/// Settings of an AXIP device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxipParams {
    /// Name or IPv4 address of the remote station.
    pub host: String,
    /// The name shown after the status ([`AxipParams::ready_text`]); empty for none.
    pub name: String,
    /// s without a sent packet until an empty one goes out; 0: never.
    pub keepalive: u32,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
}

impl Default for AxipParams {
    fn default() -> Self {
        AxipParams {
            host: String::new(),
            name: String::new(),
            keepalive: DEFAULT_KEEPALIVE,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
        }
    }
}

impl AxipParams {
    /// Shown as the radio channel's name: "AXIP" and the device's name, without one the other
    /// station's address.
    pub fn radio_name(&self) -> String {
        match self.name.trim() {
            "" => format!("AXIP {}", self.host.trim()),
            name => format!("AXIP {name}"),
        }
    }

    /// Stored (UI channel, connect history, the node's settings): the other station as set,
    /// which is all that tells AXIP devices apart. The device's name is not in it: a new one
    /// changes nothing.
    pub fn radio_id(&self) -> String {
        format!("AXIP:{}", self.host.trim().to_lowercase())
    }

    /// Status text when ready: the device's name (the address shows as its parameters).
    pub fn ready_text(&self) -> String {
        self.name.trim().to_string()
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters and
    /// the keepalive change).
    pub fn needs_restart(&self, new: &AxipParams) -> bool {
        self.host != new.host
    }
}

impl From<AxipParams> for Peer {
    fn from(p: AxipParams) -> Peer {
        Peer {
            carrier: Carrier::Ip,
            radio_name: p.radio_name(),
            radio_id: p.radio_id(),
            ready_text: p.ready_text(),
            host: p.host,
            remote_port: 0,
            keepalive: p.keepalive,
            tnc: None,
        }
    }
}

/// What an IPv4 packet of AXIP holds, as a raw socket gives it: with its header, options too.
/// None for what is no such packet.
///
/// The length in the header is not looked at: macOS gives it in another byte order and without
/// the header; the packet is as long as what was received.
pub fn payload(packet: &[u8]) -> Option<&[u8]> {
    let first = *packet.first()?;
    let header = usize::from(first & 0x0F) * 4;
    if first >> 4 != 4 || header < 20 || packet.get(9) != Some(&IP_PROTOCOL) {
        return None;
    }
    packet.get(header..)
}

/// Opens a raw socket for AXIP, on all addresses of the computer.
///
/// The type is that of a UDP socket: std has none for raw sockets, and sending to and receiving
/// from an address are the same calls of the system for both.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn open_socket() -> io::Result<UdpSocket> {
    use std::net::{Ipv4Addr, SocketAddrV4};

    use socket2::{Domain, Protocol, Socket, Type};
    let socket =
        Socket::new(Domain::IPV4, Type::RAW, Some(Protocol::from(i32::from(IP_PROTOCOL))))?;
    // Windows receives nothing on a socket that is not bound
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0).into())?;
    Ok(socket.into())
}

/// A browser has no sockets.
#[cfg(target_family = "wasm")]
pub(crate) fn open_socket() -> io::Result<UdpSocket> {
    Err(io::ErrorKind::Unsupported.into())
}

/// A running AXIP device.
pub struct AxipDevice(AxudpDevice);

impl AxipDevice {
    /// Starts the device thread, which reports as that of [`AxudpDevice::open`]; an address
    /// that another AXIP device has is an `Error` ([`crate::Detail::AddressTaken`]) until that
    /// device gives it up.
    pub fn open(params: AxipParams, events: EventSink) -> Self {
        AxipDevice(AxudpDevice::open_peer(params, events))
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for AxipDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(frames)
    }

    fn set_keepalive(&self, seconds: u32) {
        self.0.set_keepalive(seconds);
    }

    fn close(&mut self) {
        self.0.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axudp::Discard;
    use crate::{Detail, DeviceEvent, DeviceStatus};
    use std::net::Ipv4Addr;
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    /// UI frame DL1ABC -> CQ, PID F0, "hi"
    fn frame() -> Vec<u8> {
        let mut f = Vec::new();
        for (call, ssid) in [("CQ    ", 0xE0), ("DL1ABC", 0x61)] {
            f.extend(call.bytes().map(|b| b << 1));
            f.push(ssid);
        }
        f.extend_from_slice(&[0x03, 0xF0, b'h', b'i']);
        f
    }

    /// An IPv4 packet with `options` bytes of options.
    fn packet(protocol: u8, options: usize, payload: &[u8]) -> Vec<u8> {
        let header = 20 + options;
        let mut p = vec![0; header];
        p[0] = 0x40 | (header / 4) as u8;
        p[2..4].copy_from_slice(&((header + payload.len()) as u16).to_be_bytes());
        p[8] = 64;
        p[9] = protocol;
        p[12..16].copy_from_slice(&[10, 0, 0, 1]);
        p[16..20].copy_from_slice(&[10, 0, 0, 2]);
        p.extend_from_slice(payload);
        p
    }

    #[test]
    fn a_frame_goes_into_a_packet_and_out_again() {
        let f = frame();
        for options in [0, 4, 40] {
            let p = packet(93, options, &encode(&f));
            assert_eq!(payload(&p).map(decode), Some(Ok(&f[..])), "{options} bytes of options");
        }
        // the length as macOS gives it
        let mut p = packet(93, 0, &encode(&f));
        p[2..4].copy_from_slice(&((f.len() + 2) as u16).to_le_bytes());
        assert_eq!(payload(&p).map(decode), Some(Ok(&f[..])));
    }

    #[test]
    fn a_wrong_fcs_and_a_short_packet_are_dropped() {
        let mut p = packet(93, 0, &encode(&frame()));
        p[25] ^= 1;
        assert_eq!(payload(&p).map(decode), Some(Err(Discard::BadFcs)));
        // a keepalive, and a rest that has no room for two addresses
        assert_eq!(payload(&packet(93, 0, b"")).map(decode), Some(Err(Discard::TooShort)));
        assert_eq!(payload(&packet(93, 0, &[0; 9])).map(decode), Some(Err(Discard::TooShort)));
        // a frame without its FCS
        assert_eq!(payload(&packet(93, 0, &frame())).map(decode), Some(Err(Discard::BadFcs)));
    }

    #[test]
    fn what_is_no_packet_of_axip_has_no_payload() {
        let good = packet(93, 4, b"x");
        assert_eq!(payload(&good), Some(&b"x"[..]));
        // cut off within the header
        for n in 0..24 {
            assert_eq!(payload(&good[..n]), None, "{n} bytes");
        }
        assert_eq!(payload(&packet(17, 0, b"x")), None, "UDP");
        let mut v6 = good.clone();
        v6[0] = 0x66;
        assert_eq!(payload(&v6), None, "not IPv4");
        let mut short = good;
        short[0] = 0x44;
        assert_eq!(payload(&short), None, "a header of 16 bytes");
    }

    #[test]
    fn names_and_id() {
        let p = AxipParams { host: " DB0XYZ.example ".into(), ..Default::default() };
        assert_eq!(p.radio_name(), "AXIP DB0XYZ.example");
        assert_eq!(p.radio_id(), "AXIP:db0xyz.example");
        let named = AxipParams { name: " Nord ".into(), ..p.clone() };
        assert_eq!((named.radio_name(), named.ready_text()), ("AXIP Nord".into(), "Nord".into()));
        // a name and a keepalive are no reason to open it again, and leave the id
        assert_eq!(named.radio_id(), p.radio_id());
        assert!(!p.needs_restart(&AxipParams { keepalive: 60, ..named }));
        assert!(p.needs_restart(&AxipParams { host: "44.1.2.3".into(), ..p.clone() }));
    }

    fn open(host: &str) -> (AxipDevice, Receiver<DeviceEvent>) {
        let (tx, rx) = mpsc::channel();
        let params = AxipParams { host: host.into(), ..Default::default() };
        (AxipDevice::open(params, EventSink::from_fn(move |e| tx.send(e).is_ok())), rx)
    }

    /// The status of the next event that has one of `wanted`.
    fn status(rx: &Receiver<DeviceEvent>, wanted: DeviceStatus) -> Detail {
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).expect("status") {
                DeviceEvent::Status { status, detail } if status == wanted => return detail,
                _ => {}
            }
        }
    }

    /// Whether the system gives this program a raw socket.
    fn has_rights() -> bool {
        open_socket().is_ok()
    }

    #[test]
    fn without_a_station_the_device_ends_with_an_error() {
        let (_d, rx) = open(" ");
        assert_eq!(status(&rx, DeviceStatus::Error), Detail::NoRemote);
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(DeviceEvent::Closed));
    }

    /// The refusal of each system is told as such, any other error with its text.
    #[test]
    fn a_refused_socket_is_told_from_a_failed_one() {
        // Linux and macOS: EPERM; Windows: WSAEACCES
        let refused = io::Error::from_raw_os_error(if cfg!(windows) { 10013 } else { 1 });
        assert_eq!(Carrier::Ip.not_open(&refused), Detail::RawSocketDenied);
        let failed = Carrier::Ip.not_open(&io::Error::other("out of buffers"));
        assert_eq!(failed, Detail::RawSocketFailed("out of buffers".into()));
    }

    /// The device of a program without the rights says so and ends.
    #[test]
    fn without_rights_the_device_says_so() {
        if has_rights() {
            println!("skipped: this program may open raw sockets");
            return;
        }
        let (_d, rx) = open("127.0.0.1");
        assert_eq!(status(&rx, DeviceStatus::Error), Detail::RawSocketDenied);
        assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok(DeviceEvent::Closed));
    }

    /// With a raw socket of the system: the computer hears itself on 127.0.0.1. A second device
    /// for the same address waits until the first one gives it up; the packet itself is as RFC
    /// 1226 has it.
    #[test]
    #[ignore = "needs the right to open raw sockets (root, CAP_NET_RAW, administrator)"]
    fn frames_go_through_a_raw_socket() {
        if !has_rights() {
            println!("skipped: no right to open raw sockets");
            return;
        }
        let wire = open_socket().unwrap();
        wire.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let (mut one, one_rx) = open("127.0.0.1");
        status(&one_rx, DeviceStatus::Ready);
        let (two, two_rx) = open("127.0.0.1");
        assert_eq!(status(&two_rx, DeviceStatus::Error), Detail::AddressTaken("127.0.0.1".into()));

        assert!(one.send(vec![frame()]));
        let mut buf = [0; 2048];
        let (n, from) = wire.recv_from(&mut buf).expect("the packet");
        assert_eq!(from.ip(), Ipv4Addr::LOCALHOST);
        assert_eq!((buf[0], buf[9]), (0x45, 93), "IPv4 without options, protocol 93");
        assert_eq!(buf[20..n], encode(&frame())[..]);
        let got = one_rx.recv_timeout(Duration::from_secs(5));
        assert_eq!(got, Ok(DeviceEvent::Frame(frame())));

        one.close();
        status(&two_rx, DeviceStatus::Ready);
        assert!(two.send(vec![frame()]));
        assert_eq!(two_rx.recv_timeout(Duration::from_secs(5)), Ok(DeviceEvent::Frame(frame())));
    }
}
