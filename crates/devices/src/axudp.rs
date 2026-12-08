//! AXUDP: AX.25 frames in UDP datagrams to one other station (a node or another terminal), as
//! ax25ipd, BPQ, XNet and FlexNet nodes speak it. Every datagram holds one frame without flags
//! and bit stuffing, followed by its FCS (CRC-16 of X.25, low byte first).
//!
//! [`AxudpLink`] holds the logic (who may talk to us, when to look the remote name up again,
//! keepalive);
//! [`AxudpDevice`] adds the socket and two threads: the device thread sends (frames, keepalive,
//! lookups), the reader thread receives.

use std::fmt;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::fcs::{append_fcs, check_fcs};
use crate::shutdown::{CloseLimits, Progress, join_bounded};
use crate::{Device, DeviceEvent, DeviceStatus, EventSink};

pub const DEFAULT_PORT: u16 = 10093;
/// s; NAT routers often forget a UDP port mapping after 30 s without traffic.
pub const DEFAULT_KEEPALIVE: u32 = 25;
pub const MAX_KEEPALIVE: u32 = 3600;

/// Layer 2 parameters in the notation of TheFirmware, one per line, as Paxon stores them.
/// Layer 2 reads them; the devices only keep them.
pub const DEFAULT_AX25_PARAMS: &str =
    "O 7\r\nF 300\r\nN 10\r\n@T2 10\r\n@T3 18000\r\n@I 60\r\nR 0\r\nY 10\r\n@U 0";

/// The name of the remote station is looked up again at most this often.
const RESOLVE_INTERVAL: Duration = Duration::from_secs(30);

/// Address fields (at least 14 bytes), control field and FCS.
const MIN_DATAGRAM: usize = 17;

/// Receive buffer; a longer datagram is not a frame of ours.
const MAX_DATAGRAM: usize = 2048;

/// How often the reader thread looks whether it shall end.
const READ_TIMEOUT: Duration = Duration::from_millis(200);

/// Settings of an AXUDP device (stored under the device's key as `Host`, `RemotePort`,
/// `LocalPort`, `Keepalive`, `Parameters`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxudpParams {
    /// Name or IPv4 address of the remote station.
    pub host: String,
    pub remote_port: u16,
    pub local_port: u16,
    /// s without a sent datagram until an empty one goes out; 0: never.
    pub keepalive: u32,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
}

impl Default for AxudpParams {
    fn default() -> Self {
        AxudpParams {
            host: String::new(),
            remote_port: DEFAULT_PORT,
            local_port: DEFAULT_PORT,
            keepalive: DEFAULT_KEEPALIVE,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
        }
    }
}

impl AxudpParams {
    /// Shown as the radio channel's name.
    pub fn radio_name(&self) -> String {
        format!("AXUDP {}:{}", self.host, self.remote_port)
    }

    /// Stored (UI channel, connect history): the local port, which only one device can have.
    pub fn radio_id(&self) -> String {
        format!("AXUDP{}", self.local_port)
    }

    /// Status text when ready.
    pub fn ready_text(&self) -> String {
        format!("{}:{}", self.host, self.remote_port)
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters change).
    pub fn needs_restart(&self, new: &AxudpParams) -> bool {
        self.host != new.host
            || self.remote_port != new.remote_port
            || self.local_port != new.local_port
    }
}

/// A port as typed in the settings dialog; [`DEFAULT_PORT`] when it is not one.
pub fn parse_port(text: &str) -> u16 {
    match text.trim().parse::<i64>() {
        Ok(n) if (1..=65535).contains(&n) => n as u16,
        _ => DEFAULT_PORT,
    }
}

/// The keepalive as typed in the settings dialog, limited to 0..=[`MAX_KEEPALIVE`]; `old` when
/// it is no number.
pub fn parse_keepalive(text: &str, old: u32) -> u32 {
    match text.trim().parse::<i64>() {
        Ok(n) => n.clamp(0, MAX_KEEPALIVE as i64) as u32,
        Err(_) => old,
    }
}

/// The datagram for a frame (AX.25 without FCS): the frame and its FCS.
pub fn encode(frame: &[u8]) -> Vec<u8> {
    let mut d = Vec::with_capacity(frame.len() + 2);
    d.extend_from_slice(frame);
    append_fcs(&mut d);
    d
}

/// Why a datagram carries no frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discard {
    /// From another address than the remote station's (it may have a new address).
    Foreign,
    TooShort,
    BadFcs,
}

/// The frame in a datagram, without its FCS.
pub fn decode(datagram: &[u8]) -> Result<&[u8], Discard> {
    if datagram.len() < MIN_DATAGRAM {
        return Err(Discard::TooShort);
    }
    if !check_fcs(datagram) {
        return Err(Discard::BadFcs);
    }
    Ok(&datagram[..datagram.len() - 2])
}

/// Why a host has no address.
#[derive(Debug)]
pub enum ResolveError {
    /// No host is given.
    NoAddress,
    /// The lookup failed (`source`), or found no IPv4 address.
    NotFound { host: String, source: Option<io::Error> },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::NoAddress => f.write_str("Keine Adresse angegeben"),
            ResolveError::NotFound { host, .. } => write!(f, "Adresse {host} nicht gefunden"),
        }
    }
}

impl std::error::Error for ResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ResolveError::NotFound { source: Some(e), .. } => Some(e),
            _ => None,
        }
    }
}

/// Looks a host up: a numeric IPv4 address or a name (first IPv4 address).
pub fn resolve(host: &str, port: u16) -> Result<SocketAddrV4, ResolveError> {
    let host = host.trim();
    if host.is_empty() {
        return Err(ResolveError::NoAddress);
    }
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return Ok(SocketAddrV4::new(ip, port));
    }
    let not_found = |source| ResolveError::NotFound { host: host.to_string(), source };
    let addrs = (host, port).to_socket_addrs().map_err(|e| not_found(Some(e)))?;
    for a in addrs {
        if let SocketAddr::V4(a) = a {
            return Ok(a);
        }
    }
    Err(not_found(None))
}

/// The state of an open AXUDP link without the socket: which address frames go to and come
/// from, and the times for lookups and keepalives.
#[derive(Debug, Clone)]
pub struct AxudpLink {
    remote: SocketAddrV4,
    remote_is_name: bool,
    foreign: bool,
    keepalive: Duration,
    last_heard: Instant,
    last_resolve: Instant,
    last_sent: Instant,
}

impl AxudpLink {
    /// A new keepalive time in s, 0: none (the settings changed while the device runs).
    pub fn set_keepalive(&mut self, seconds: u32) {
        self.keepalive = Duration::from_secs(seconds as u64);
    }

    /// `keepalive` in s, 0: none.
    pub fn new(remote: SocketAddrV4, remote_is_name: bool, keepalive: u32, now: Instant) -> Self {
        AxudpLink {
            remote,
            remote_is_name,
            foreign: false,
            keepalive: Duration::from_secs(keepalive as u64),
            last_heard: now,
            last_resolve: now,
            last_sent: now,
        }
    }

    pub fn remote(&self) -> SocketAddrV4 {
        self.remote
    }

    /// The remote host is a name, not a numeric address; its address can change.
    pub fn remote_is_name(&self) -> bool {
        self.remote_is_name
    }

    /// Takes a datagram. Only the station that was set up may talk to us (its address; any
    /// port).
    pub fn receive(
        &mut self,
        from: IpAddr,
        datagram: &[u8],
        now: Instant,
    ) -> Result<Vec<u8>, Discard> {
        if from != IpAddr::V4(*self.remote.ip()) {
            self.foreign = true;
            return Err(Discard::Foreign);
        }
        let frame = decode(datagram)?;
        self.last_heard = now;
        Ok(frame.to_vec())
    }

    /// Before sending `outbox` frames: true when the remote name shall be looked up again
    /// (datagrams came from elsewhere, or the station does not answer). Call it also with 0
    /// after a foreign datagram. Then pass the result of the lookup to [`Self::set_remote_ip`].
    pub fn should_resolve(&mut self, outbox: usize, now: Instant) -> bool {
        if !self.remote_is_name || now.duration_since(self.last_resolve) < RESOLVE_INTERVAL {
            return false;
        }
        let foreign = std::mem::take(&mut self.foreign);
        if foreign || (outbox > 0 && now.duration_since(self.last_heard) >= RESOLVE_INTERVAL) {
            self.last_resolve = now;
            return true;
        }
        false
    }

    /// A new address of the remote station; the port stays.
    pub fn set_remote_ip(&mut self, ip: Ipv4Addr) {
        self.remote.set_ip(ip);
    }

    /// Frames have been sent.
    pub fn sent(&mut self, now: Instant) {
        self.last_sent = now;
    }

    /// Keepalive: an empty datagram after the keepalive time without any sent datagram. A NAT
    /// router keeps the port mapping open with it, so that frames of the remote station still
    /// arrive while no link is up or a link is quiet. Returns whether to send one now (counted
    /// as sent), and how long until the next check (`None`: never).
    pub fn service(&mut self, now: Instant) -> (bool, Option<Duration>) {
        if self.keepalive.is_zero() {
            return (false, None);
        }
        let mut send = false;
        if now.duration_since(self.last_sent) >= self.keepalive {
            send = true;
            self.last_sent = now;
        }
        let wait = self.keepalive.saturating_sub(now.duration_since(self.last_sent));
        (send, Some(wait))
    }
}

enum Command {
    Send(Vec<Vec<u8>>),
    /// A new keepalive time in s.
    Keepalive(u32),
    /// From the reader thread: a datagram came from another address.
    Foreign,
    Close,
}

/// A running AXUDP device.
pub struct AxudpDevice {
    tx: Sender<Command>,
    thread: Option<JoinHandle<()>>,
    limits: CloseLimits,
}

impl AxudpDevice {
    /// Starts the device thread. It reports `Init`, then `Opened` and `Ready`, or `Error` and
    /// `Closed` when the socket cannot be opened.
    pub fn open(params: AxudpParams, events: EventSink) -> Self {
        let (tx, rx) = mpsc::channel();
        let reader_tx = tx.clone();
        let thread = thread::Builder::new()
            .name(format!("axudp-{}", params.local_port))
            .spawn(move || {
                run(&params, &events, rx, reader_tx);
                events.send(DeviceEvent::Closed);
            })
            .expect("spawn AXUDP thread");
        AxudpDevice { tx, thread: Some(thread), limits: CloseLimits::default() }
    }
}

impl Device for AxudpDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.tx.send(Command::Send(frames)).is_ok()
    }

    fn set_keepalive(&self, seconds: u32) {
        let _ = self.tx.send(Command::Keepalive(seconds));
    }

    /// A thread that does not end in time (a name lookup that hangs) is left running; it
    /// closes the socket when it gets to the close.
    fn close(&mut self) {
        let _ = self.tx.send(Command::Close);
        if let Some(t) = self.thread.take() {
            join_bounded(t, &Progress::default(), self.limits);
        }
    }
}

impl Drop for AxudpDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// The device thread.
fn run(
    params: &AxudpParams,
    events: &EventSink,
    rx: Receiver<Command>,
    reader_tx: Sender<Command>,
) {
    if params.host.trim().is_empty() {
        events.status(DeviceStatus::Error, "Keine Gegenstation eingetragen");
        return;
    }
    events.status(DeviceStatus::Init, format!("UDP-Port {}", params.local_port));

    let remote = match resolve(&params.host, params.remote_port) {
        Ok(a) => a,
        Err(e) => {
            events.status(DeviceStatus::Error, e.to_string());
            return;
        }
    };
    let remote_is_name = params.host.trim().parse::<Ipv4Addr>().is_err();
    let socket = match UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, params.local_port))
    {
        Ok(s) => s,
        Err(e) => {
            events.status(DeviceStatus::Error, format!("UDP-Port {}: {e}", params.local_port));
            return;
        }
    };
    if let Err(e) = socket.set_read_timeout(Some(READ_TIMEOUT)) {
        events.status(DeviceStatus::Error, e.to_string());
        return;
    }
    let reader_socket = match socket.try_clone() {
        Ok(s) => s,
        Err(e) => {
            events.status(DeviceStatus::Error, e.to_string());
            return;
        }
    };

    let link = Arc::new(Mutex::new(AxudpLink::new(
        remote,
        remote_is_name,
        params.keepalive,
        Instant::now(),
    )));
    let stop = Arc::new(AtomicBool::new(false));
    let reader = {
        let link = Arc::clone(&link);
        let stop = Arc::clone(&stop);
        let events = events.clone();
        thread::Builder::new()
            .name(format!("axudp-rx-{}", params.local_port))
            .spawn(move || read_loop(&reader_socket, &link, &stop, &events, &reader_tx))
            .expect("spawn AXUDP reader")
    };

    events
        .send(DeviceEvent::Opened { radio_name: params.radio_name(), radio_id: params.radio_id() });
    events.status(DeviceStatus::Ready, params.ready_text());

    // opens the port mapping of a router at once, so that connects can come in
    if params.keepalive > 0 {
        let _ = socket.send_to(&[], remote);
    }

    loop {
        let (keepalive, wait) = link.lock().unwrap().service(Instant::now());
        if keepalive {
            let to = link.lock().unwrap().remote();
            let _ = socket.send_to(&[], to);
        }
        let cmd = match wait {
            Some(w) => rx.recv_timeout(w),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let (frames, outbox) = match cmd {
            Ok(Command::Send(frames)) => {
                let n = frames.len();
                (frames, n)
            }
            Ok(Command::Foreign) => (Vec::new(), 0),
            Ok(Command::Keepalive(s)) => {
                link.lock().unwrap().set_keepalive(s);
                continue;
            }
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => continue,
        };
        // the lookup can take a while: outside the lock
        let now = Instant::now();
        let lookup = link.lock().unwrap().should_resolve(outbox, now);
        if lookup && let Ok(a) = resolve(&params.host, params.remote_port) {
            link.lock().unwrap().set_remote_ip(*a.ip());
        }
        if frames.is_empty() {
            continue;
        }
        let to = link.lock().unwrap().remote();
        for f in frames.iter().filter(|f| !f.is_empty()) {
            let _ = socket.send_to(&encode(f), to);
        }
        link.lock().unwrap().sent(now);
    }

    stop.store(true, Ordering::Relaxed);
    let _ = reader.join();
}

/// The reader thread: datagrams to frames.
fn read_loop(
    socket: &UdpSocket,
    link: &Mutex<AxudpLink>,
    stop: &AtomicBool,
    events: &EventSink,
    tx: &Sender<Command>,
) {
    let mut buf = [0u8; MAX_DATAGRAM];
    while !stop.load(Ordering::Relaxed) {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(r) => r,
            Err(e) => {
                match e.kind() {
                    // nothing came; or (Windows) an ICMP "port unreachable" of an earlier
                    // datagram, or a datagram longer than the buffer
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::ConnectionReset => {}
                    _ => thread::sleep(Duration::from_millis(50)),
                }
                continue;
            }
        };
        let result = link.lock().unwrap().receive(from.ip(), &buf[..n], Instant::now());
        match result {
            Ok(frame) => {
                if !events.send(DeviceEvent::Frame(frame)) {
                    return;
                }
            }
            Err(Discard::Foreign) => {
                let _ = tx.send(Command::Foreign);
            }
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceMessage;

    fn frame() -> Vec<u8> {
        // UI frame DL1ABC -> CQ, PID F0, "hi"
        let mut f = Vec::new();
        for (call, last) in [("CQ    ", false), ("DL1ABC", true)] {
            f.extend(call.bytes().map(|b| b << 1));
            f.push(if last { 0x61 } else { 0xE0 });
        }
        f.extend_from_slice(&[0x03, 0xF0, b'h', b'i']);
        f
    }

    #[test]
    fn encode_decode() {
        let f = frame();
        let d = encode(&f);
        assert_eq!(d.len(), f.len() + 2);
        assert_eq!(decode(&d), Ok(&f[..]));
        let mut bad = d.clone();
        bad[15] ^= 0x01;
        assert_eq!(decode(&bad), Err(Discard::BadFcs));
        assert_eq!(decode(&d[..16]), Err(Discard::TooShort));
        assert_eq!(decode(&[]), Err(Discard::TooShort));
    }

    #[test]
    fn settings_parse() {
        assert_eq!(parse_port(" 8093 "), 8093);
        assert_eq!(parse_port("0"), DEFAULT_PORT);
        assert_eq!(parse_port("70000"), DEFAULT_PORT);
        assert_eq!(parse_port("x"), DEFAULT_PORT);
        assert_eq!(parse_keepalive("-5", 25), 0);
        assert_eq!(parse_keepalive("99999", 25), MAX_KEEPALIVE);
        assert_eq!(parse_keepalive("", 25), 25);
        let p = AxudpParams { host: "db0xyz.example".into(), ..Default::default() };
        assert_eq!(p.radio_name(), "AXUDP db0xyz.example:10093");
        assert_eq!(p.radio_id(), "AXUDP10093");
        assert_eq!(p.ready_text(), "db0xyz.example:10093");
        let mut q = p.clone();
        q.keepalive = 0;
        q.ax25 = "O 3".into();
        assert!(!p.needs_restart(&q));
        q.local_port = 1;
        assert!(p.needs_restart(&q));
    }

    #[test]
    fn resolve_numeric() {
        assert_eq!(resolve(" 127.0.0.1 ", 5).ok(), Some(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5)));
        let e = resolve("", 5).unwrap_err();
        assert!(matches!(e, ResolveError::NoAddress));
        assert_eq!(e.to_string(), "Keine Adresse angegeben");
    }

    #[test]
    fn link_receive_filters_sender() {
        let t0 = Instant::now();
        let remote = SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 1), 93);
        let mut l = AxudpLink::new(remote, true, 0, t0);
        let d = encode(&frame());
        assert_eq!(l.receive("10.0.0.2".parse().unwrap(), &d, t0), Err(Discard::Foreign));
        assert_eq!(l.receive("10.0.0.1".parse().unwrap(), &d, t0), Ok(frame()));
        // too early for a lookup, but the foreign flag stays
        assert!(!l.should_resolve(0, t0 + Duration::from_secs(10)));
        assert!(l.should_resolve(0, t0 + Duration::from_secs(30)));
        // at most every 30 s
        assert!(!l.should_resolve(1, t0 + Duration::from_secs(45)));
        // the flag was taken; without frames to send, no silence counts
        assert!(!l.should_resolve(0, t0 + Duration::from_secs(61)));
        // frames to send, and nothing heard since t0
        assert!(l.should_resolve(1, t0 + Duration::from_secs(61)));
        l.set_remote_ip(Ipv4Addr::new(10, 0, 0, 2));
        assert_eq!(l.remote(), SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 2), 93));
    }

    #[test]
    fn link_numeric_never_resolves() {
        let t0 = Instant::now();
        let mut l = AxudpLink::new(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1), false, 0, t0);
        let _ = l.receive("10.0.0.2".parse().unwrap(), &[], t0);
        assert!(!l.should_resolve(5, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn link_keepalive() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut l = AxudpLink::new(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1), false, 25, t0);
        assert_eq!(l.service(t0 + s(10)), (false, Some(s(15))));
        l.sent(t0 + s(20));
        assert_eq!(l.service(t0 + s(30)), (false, Some(s(15))));
        assert_eq!(l.service(t0 + s(45)), (true, Some(s(25))));
        let mut off = AxudpLink::new(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1), false, 0, t0);
        assert_eq!(off.service(t0 + s(1000)), (false, None));
        // changed while running
        off.set_keepalive(5);
        assert_eq!(off.service(t0 + s(1000)), (true, Some(s(5))));
        l.set_keepalive(0);
        assert_eq!(l.service(t0 + s(1000)), (false, None));
    }

    /// A keepalive set while the device runs sends empty datagrams to the remote station.
    #[test]
    fn keepalive_of_a_running_device() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer.set_read_timeout(Some(Duration::from_millis(400))).unwrap();
        let (tx, rx) = mpsc::channel();
        let params = AxudpParams {
            host: "127.0.0.1".into(),
            remote_port: peer.local_addr().unwrap().port(),
            local_port: free_port(),
            keepalive: 0,
            ..Default::default()
        };
        let mut d = AxudpDevice::open(params, EventSink::new(1, tx));
        wait_ready(&rx, 1);
        let mut buf = [0u8; 64];
        assert!(peer.recv_from(&mut buf).is_err());
        d.set_keepalive(1);
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(peer.recv_from(&mut buf).unwrap().0, 0);
        d.close();
    }

    fn free_port() -> u16 {
        UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn next_event(rx: &Receiver<DeviceMessage>) -> DeviceMessage {
        rx.recv_timeout(Duration::from_secs(5)).expect("event")
    }

    fn wait_ready(rx: &Receiver<DeviceMessage>, device: u32) {
        loop {
            let m = next_event(rx);
            assert_eq!(m.device, device);
            match m.event {
                DeviceEvent::Status { status: DeviceStatus::Ready, .. } => return,
                DeviceEvent::Status { status: DeviceStatus::Error, text } => panic!("{text}"),
                _ => {}
            }
        }
    }

    /// Two devices on 127.0.0.1 exchange frames.
    #[test]
    fn loopback() {
        let (pa, pb) = (free_port(), free_port());
        let (txa, rxa) = mpsc::channel();
        let (txb, rxb) = mpsc::channel();
        let params = |local, remote| AxudpParams {
            host: "127.0.0.1".into(),
            remote_port: remote,
            local_port: local,
            keepalive: 0,
            ..Default::default()
        };
        let mut a = AxudpDevice::open(params(pa, pb), EventSink::new(1, txa));
        let mut b = AxudpDevice::open(params(pb, pa), EventSink::new(2, txb));
        wait_ready(&rxa, 1);
        wait_ready(&rxb, 2);

        let f1 = frame();
        let mut f2 = frame();
        f2.extend_from_slice(b" there");
        assert!(a.send(vec![f1.clone(), f2.clone()]));
        assert_eq!(next_event(&rxb).event, DeviceEvent::Frame(f1.clone()));
        assert_eq!(next_event(&rxb).event, DeviceEvent::Frame(f2));
        assert!(b.send(vec![f1.clone()]));
        assert_eq!(next_event(&rxa).event, DeviceEvent::Frame(f1));

        // a datagram with a wrong FCS is dropped
        let raw = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut bad = encode(&frame());
        bad[0] ^= 2;
        raw.send_to(&bad, ("127.0.0.1", pb)).unwrap();
        assert!(rxb.recv_timeout(Duration::from_millis(300)).is_err());

        a.close();
        assert_eq!(next_event(&rxa).event, DeviceEvent::Closed);
        assert!(!a.send(vec![frame()]));
        b.close();
        assert_eq!(next_event(&rxb).event, DeviceEvent::Closed);
    }

    #[test]
    fn open_errors() {
        let (tx, rx) = mpsc::channel();
        let mut d = AxudpDevice::open(AxudpParams::default(), EventSink::new(7, tx));
        assert_eq!(
            next_event(&rx).event,
            DeviceEvent::Status {
                status: DeviceStatus::Error,
                text: "Keine Gegenstation eingetragen".into()
            }
        );
        assert_eq!(next_event(&rx).event, DeviceEvent::Closed);
        d.close();

        // the local port is taken
        let busy = UdpSocket::bind("0.0.0.0:0").unwrap();
        let port = busy.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let _d = AxudpDevice::open(
            AxudpParams { host: "127.0.0.1".into(), local_port: port, ..Default::default() },
            EventSink::new(8, tx),
        );
        assert!(matches!(
            next_event(&rx).event,
            DeviceEvent::Status { status: DeviceStatus::Init, .. }
        ));
        match next_event(&rx).event {
            DeviceEvent::Status { status: DeviceStatus::Error, text } => {
                assert!(text.starts_with(&format!("UDP-Port {port}: ")), "{text}")
            }
            e => panic!("{e:?}"),
        }
    }
}
