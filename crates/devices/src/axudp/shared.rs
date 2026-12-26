//! The sockets of the AXUDP and AXIP devices: AXUDP devices with the same local port share one,
//! and so do all AXIP devices ([`Carrier`]). Every device sends from it; one reader thread per
//! socket hands each datagram to the device whose station sent it, those of all others to the
//! user access of the port ([`super::users`]), if there is one. The first device opens the
//! socket, the last one closes it.
//!
//! Only device threads and the reader come here, never the thread of the core.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::{Carrier, Command, MAX_DATAGRAM};
use crate::axip;

/// How often the reader thread looks whether it shall end.
const READ_TIMEOUT: Duration = Duration::from_millis(200);

/// After an error of the socket the reader waits this long, and after this many in a row it
/// gives the socket up.
const ERROR_PAUSE: Duration = Duration::from_millis(50);
const MAX_ERRORS: u32 = 20;

/// With a user access on the port unknown addresses are nothing special: the other devices are
/// told of each only this often, for so many addresses at most.
const TOLD_AGAIN: Duration = Duration::from_secs(600);
const MAX_TOLD: usize = 1000;

/// The socket of a carrier, None while no device has it. Locked while the socket is opened
/// or closed, so that a device that comes meanwhile finds the port free.
type Slot = Arc<Mutex<Option<Open>>>;

/// A slot for each carrier used so far.
static SLOTS: Mutex<BTreeMap<Carrier, Slot>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn slot(carrier: Carrier) -> Slot {
    Arc::clone(lock(&SLOTS).entry(carrier).or_default())
}

/// Opens the socket of a carrier.
fn open_socket(carrier: Carrier) -> io::Result<UdpSocket> {
    match carrier {
        Carrier::Udp(port) => UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)),
        Carrier::Ip => axip::open_socket(),
    }
}

/// What a received packet of a carrier holds; None: nothing for a device.
fn payload(carrier: Carrier, packet: &[u8]) -> Option<&[u8]> {
    match carrier {
        Carrier::Udp(_) => Some(packet),
        Carrier::Ip => axip::payload(packet),
    }
}

struct Open {
    port: Arc<Port>,
    /// Runs from the first station's address on; the system keeps what comes before.
    reader: Option<JoinHandle<()>>,
    /// The [`Share`]s.
    shares: usize,
}

struct Port {
    socket: UdpSocket,
    stop: AtomicBool,
    routes: Mutex<Routes>,
}

/// Which device gets the datagrams of which station.
#[derive(Default)]
pub(super) struct Routes {
    list: Vec<Route>,
    next: u64,
    /// The socket has failed: nobody joins it any more.
    failed: Option<String>,
    /// The device that gets the datagrams of all stations no other has.
    users: Option<u64>,
    /// The addresses it got datagrams of, and when the other devices were told of them.
    told: HashMap<Ipv4Addr, Instant>,
}

struct Route {
    id: u64,
    tx: Sender<Command>,
    /// None until the station has an address.
    remote: Option<SocketAddrV4>,
    /// The address asked for that another device has.
    wanted: Option<SocketAddrV4>,
    /// It wants to be the user access, which another device is.
    wants_users: bool,
    /// The device has been told of a datagram from elsewhere and has not answered it yet.
    foreign: bool,
}

impl Routes {
    pub(super) fn add(&mut self, tx: Sender<Command>) -> Result<u64, String> {
        if let Some(e) = &self.failed {
            return Err(e.clone());
        }
        let id = self.next;
        self.next += 1;
        let route =
            Route { id, tx, remote: None, wanted: None, wants_users: false, foreign: false };
        self.list.push(route);
        Ok(id)
    }

    fn remove(&mut self, id: u64) {
        self.set_remote(id, None);
        self.list.retain(|r| r.id != id);
        if self.users == Some(id) {
            self.users = None;
            for r in self.list.iter_mut().filter(|r| r.wants_users) {
                r.wants_users = false;
                let _ = r.tx.send(Command::Free);
            }
        }
    }

    /// The device is the user access from now on; false when another one is: it hears of it when
    /// that has gone ([`Command::Free`]).
    pub(super) fn set_users(&mut self, id: u64) -> bool {
        let free = self.users.is_none_or(|u| u == id);
        if free {
            self.users = Some(id);
        }
        if let Some(r) = self.list.iter_mut().find(|r| r.id == id) {
            r.wants_users = !free;
        }
        free
    }

    /// Whether the other devices are to be told of a datagram for the user access from this
    /// address.
    fn is_news(&mut self, ip: Ipv4Addr, now: Instant) -> bool {
        if self.told.get(&ip).is_some_and(|t| now.duration_since(*t) < TOLD_AGAIN) {
            return false;
        }
        if self.told.len() >= MAX_TOLD {
            self.told.clear();
        }
        self.told.insert(ip, now);
        true
    }

    /// The address of a device's station; false when another device has this station: then the
    /// device has none, and hears of it when the address gets free ([`Command::Free`]).
    pub(super) fn set_remote(&mut self, id: u64, remote: Option<SocketAddrV4>) -> bool {
        let taken = remote.is_some() && self.list.iter().any(|r| r.id != id && r.remote == remote);
        let Some(r) = self.list.iter_mut().find(|r| r.id == id) else { return false };
        let new = if taken { None } else { remote };
        let old = std::mem::replace(&mut r.remote, new);
        r.wanted = if taken { remote } else { None };
        r.foreign = false;
        if old.is_some() && old != new {
            for r in self.list.iter_mut().filter(|r| r.wanted == old) {
                r.wanted = None;
                let _ = r.tx.send(Command::Free);
            }
        }
        !taken
    }

    /// The device has looked at the datagrams from elsewhere: it is told of the next one again.
    pub(super) fn answered(&mut self, id: u64) {
        if let Some(r) = self.list.iter_mut().find(|r| r.id == id) {
            r.foreign = false;
        }
    }

    /// One received datagram goes to the device whose station has this address and port, else to
    /// the only one whose station has this address (a router may have changed the port); from an
    /// address that no station has, to the user access.
    ///
    /// Other stations may have got a new address: a datagram of an unknown address may be from
    /// any of them, one of a known address with another port from those that use this port.
    /// Their devices are told once, until they have looked at it ([`Self::answered`]): anybody
    /// can send datagrams to the socket, and the queues must not grow with them.
    pub(super) fn take(&mut self, from: SocketAddr, datagram: &[u8]) {
        let SocketAddr::V4(from) = from else { return };
        let exact = self.list.iter().position(|r| r.remote == Some(from));
        let mut there = self.list.iter().enumerate().filter_map(|(i, r)| {
            let same = r.remote.is_some_and(|a| a.ip() == from.ip());
            same.then_some(i)
        });
        let first = there.next();
        let only = first.filter(|_| there.next().is_none());
        let users = self.users.filter(|_| first.is_none());
        let users = users.and_then(|id| self.list.iter().position(|r| r.id == id));
        if let Some(i) = exact.or(only).or(users) {
            let _ = self.list[i].tx.send(Command::Datagram(from, datagram.to_vec()));
        }
        if exact.is_some() || (users.is_some() && !self.is_news(*from.ip(), Instant::now())) {
            return;
        }
        for r in &mut self.list {
            let Some(remote) = r.remote.filter(|a| a.ip() != from.ip()) else { continue };
            if (first.is_none() || remote.port() == from.port()) && !r.foreign {
                r.foreign = true;
                let _ = r.tx.send(Command::Foreign);
            }
        }
    }

    /// The socket is of no use any more: all its devices leave it.
    fn fail(&mut self, error: &str) {
        self.failed = Some(error.to_string());
        for r in &self.list {
            let _ = r.tx.send(Command::Failed(error.to_string()));
        }
    }
}

/// Why a station cannot be set, or a device be the user access.
pub(super) enum PartnerError {
    /// Another device on the port has it, or is it.
    Taken,
    /// The reader thread cannot be started.
    Reader(io::Error),
}

/// A device's share of the socket of its carrier.
pub(super) struct Share {
    slot: Slot,
    /// None only while it is dropped.
    port: Option<Arc<Port>>,
    id: u64,
    carrier: Carrier,
}

impl Share {
    /// Opens the socket, or joins the devices that have it open. `tx`: the device thread.
    pub fn open(carrier: Carrier, tx: Sender<Command>) -> io::Result<Share> {
        let slot = slot(carrier);
        let mut open = lock(&slot);
        if open.is_none() {
            let socket = open_socket(carrier)?;
            socket.set_read_timeout(Some(READ_TIMEOUT))?;
            let port = Port { socket, stop: AtomicBool::new(false), routes: Mutex::default() };
            let port = Arc::new(port);
            *open = Some(Open { port, reader: None, shares: 0 });
        }
        let Some(o) = open.as_mut() else { unreachable!("opened above") };
        let id = lock(&o.port.routes).add(tx).map_err(io::Error::other)?;
        o.shares += 1;
        let port = Some(Arc::clone(&o.port));
        drop(open);
        Ok(Share { slot, port, id, carrier })
    }

    fn routes(&self) -> Option<MutexGuard<'_, Routes>> {
        self.port.as_ref().map(|p| lock(&p.routes))
    }

    /// From now on the device gets the datagrams of `remote`. After an error it gets none.
    pub fn set_remote(&self, remote: SocketAddrV4) -> Result<(), PartnerError> {
        if !self.routes().is_some_and(|mut r| r.set_remote(self.id, Some(remote))) {
            return Err(PartnerError::Taken);
        }
        self.start_reader().map_err(|e| {
            if let Some(mut r) = self.routes() {
                r.set_remote(self.id, None);
            }
            PartnerError::Reader(e)
        })
    }

    /// From now on the device gets the datagrams of all stations that no other has.
    pub fn set_users(&self) -> Result<(), PartnerError> {
        if !self.routes().is_some_and(|mut r| r.set_users(self.id)) {
            return Err(PartnerError::Taken);
        }
        self.start_reader().map_err(PartnerError::Reader)
    }

    fn start_reader(&self) -> io::Result<()> {
        let mut open = lock(&self.slot);
        let Some(o) = open.as_mut().filter(|o| o.reader.is_none()) else { return Ok(()) };
        let port = Arc::clone(&o.port);
        let name = format!("{}-rx", self.carrier.thread_name());
        let carrier = self.carrier;
        let run = move || {
            read_loop(|buf| receive(&port.socket, buf), carrier, &port.stop, &port.routes);
        };
        o.reader = Some(thread::Builder::new().name(name).spawn(run)?);
        Ok(())
    }

    /// See [`Routes::answered`].
    pub fn answered(&self) {
        if let Some(mut r) = self.routes() {
            r.answered(self.id);
        }
    }

    pub fn send(&self, datagram: &[u8], to: SocketAddrV4) {
        let Some(port) = &self.port else { return };
        // Windows may report here that a station did not get an earlier datagram (ICMP "port
        // unreachable"), also one of another device: this one has not gone out then
        for _ in 0..3 {
            match port.socket.send_to(datagram, to) {
                Err(e) if e.kind() == ErrorKind::ConnectionReset => {}
                _ => return,
            }
        }
    }
}

impl Drop for Share {
    /// The last one waits for the reader; then the port is free.
    fn drop(&mut self) {
        if let Some(mut r) = self.routes() {
            r.remove(self.id);
        }
        // before the lock goes: the socket is closed with its last reference
        self.port = None;
        let mut open = lock(&self.slot);
        let Some(o) = open.as_mut() else { return };
        o.shares -= 1;
        if o.shares > 0 {
            return;
        }
        o.port.stop.store(true, Ordering::Relaxed);
        if let Some(reader) = o.reader.take() {
            let _ = reader.join();
        }
        *open = None;
    }
}

/// An error that tells of a datagram sent earlier (an ICMP answer to it, on Windows) and
/// nothing about the socket.
fn is_of_a_datagram(e: &io::Error) -> bool {
    // the time to live of a datagram has expired; no error kind of its own
    const WSAENETRESET: i32 = 10052;
    let kinds = [
        ErrorKind::ConnectionReset,
        ErrorKind::ConnectionRefused,
        ErrorKind::HostUnreachable,
        ErrorKind::NetworkUnreachable,
    ];
    kinds.contains(&e.kind()) || e.raw_os_error() == Some(WSAENETRESET)
}

/// The next datagram, or an error after [`READ_TIMEOUT`].
fn receive(socket: &UdpSocket, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
    #[cfg(windows)]
    wait_readable(socket)?;
    socket.recv_from(buf)
}

/// Waits for a datagram (or an error to fetch) without receiving it: a receive that times out
/// on Windows drops a datagram that comes at that moment.
#[cfg(windows)]
fn wait_readable(socket: &UdpSocket) -> io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{POLLRDNORM, WSAPOLLFD, WSAPoll};
    let mut fd = WSAPOLLFD { fd: socket.as_raw_socket() as _, events: POLLRDNORM, revents: 0 };
    // SAFETY: one valid entry, the socket is open as long as `socket` is borrowed
    match unsafe { WSAPoll(&mut fd, 1, READ_TIMEOUT.as_millis() as i32) } {
        0 => Err(ErrorKind::TimedOut.into()),
        // WSAPoll leaves its error where WSAGetLastError and GetLastError find it
        n if n < 0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// The reader thread: the datagrams `recv` gets to their devices.
fn read_loop(
    mut recv: impl FnMut(&mut [u8]) -> io::Result<(usize, SocketAddr)>,
    carrier: Carrier,
    stop: &AtomicBool,
    routes: &Mutex<Routes>,
) {
    // room for any UDP datagram: one longer than the buffer would be an error on Windows
    // (WSAEMSGSIZE, no error kind of its own) and make the reader pause
    let mut buf = vec![0u8; 65_536];
    let mut errors = 0;
    while !stop.load(Ordering::Relaxed) {
        match recv(&mut buf) {
            Ok((n, mut from)) => {
                errors = 0;
                if carrier == Carrier::Ip {
                    // raw sockets know no ports, whatever the system puts there
                    from.set_port(0);
                }
                let datagram = payload(carrier, &buf[..n]);
                if let Some(d) = datagram.filter(|d| d.len() <= MAX_DATAGRAM) {
                    lock(routes).take(from, d);
                }
            }
            // nothing came; or (Linux) a signal ended the wait, which a read with a timeout is
            // not restarted after
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                ) =>
            {
                errors = 0;
            }
            Err(e) if is_of_a_datagram(&e) => {}
            Err(e) => {
                errors += 1;
                if errors >= MAX_ERRORS {
                    lock(routes).fail(&e.to_string());
                    return;
                }
                thread::sleep(ERROR_PAUSE);
            }
        }
    }
}

/// The socket of a carrier fails.
#[cfg(test)]
pub(super) fn fail(carrier: Carrier, error: &str) {
    let slot = slot(carrier);
    let open = lock(&slot);
    lock(&open.as_ref().expect("no device has the socket").port.routes).fail(error);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, Receiver};

    fn addr(s: &str) -> SocketAddrV4 {
        s.parse().unwrap()
    }

    /// Routes to the stations `remotes`, with the queues of their devices.
    fn routes(remotes: &[&str]) -> (Routes, Vec<(u64, Receiver<Command>)>) {
        let mut routes = Routes::default();
        let mut queues = Vec::new();
        for r in remotes {
            let (tx, rx) = mpsc::channel();
            let id = routes.add(tx).unwrap();
            assert!(routes.set_remote(id, Some(addr(r))));
            queues.push((id, rx));
        }
        (routes, queues)
    }

    /// What each device has got: datagrams as `d`, reports of others as `f`, an address that
    /// got free as `!`, a failed socket as `x`.
    fn got(queues: &[(u64, Receiver<Command>)]) -> Vec<String> {
        let mark = |c| match c {
            Command::Datagram(..) => 'd',
            Command::Foreign => 'f',
            Command::Free => '!',
            Command::Failed(_) => 'x',
            _ => '?',
        };
        queues.iter().map(|(_, rx)| rx.try_iter().map(mark).collect()).collect()
    }

    #[test]
    fn datagrams_go_by_address_and_port_then_by_address() {
        let (mut r, q) = routes(&["10.0.0.1:93", "10.0.0.1:10093", "10.0.0.2:93"]);
        let mut take = |from: &str| {
            r.take(SocketAddr::V4(addr(from)), b"x");
            got(&q)
        };
        assert_eq!(take("10.0.0.1:93"), ["d", "", ""]);
        assert_eq!(take("10.0.0.1:10093"), ["", "d", ""]);
        assert_eq!(take("10.0.0.2:93"), ["", "", "d"]);
        // the only one with this address, whatever the port
        assert_eq!(take("10.0.0.2:4711"), ["", "", "d"]);
        // two have this address: nobody can tell
        assert_eq!(take("10.0.0.1:4711"), ["", "", ""]);
        // from elsewhere: told once
        assert_eq!(take("10.0.0.3:4711"), ["f", "f", "f"]);
        assert_eq!(take("10.0.0.3:4711"), ["", "", ""]);
    }

    /// The station at 10.0.0.1:93 may have moved to the address of the other one.
    #[test]
    fn a_station_that_moved_to_a_known_address_is_looked_up() {
        let (mut r, q) = routes(&["10.0.0.1:93", "10.0.0.2:10093", "10.0.0.3:94"]);
        r.take(SocketAddr::V4(addr("10.0.0.2:93")), b"x");
        assert_eq!(got(&q), ["f", "d", ""]);
        r.answered(q[0].0);
        assert!(r.set_remote(q[0].0, Some(addr("10.0.0.2:93"))));
        r.take(SocketAddr::V4(addr("10.0.0.2:93")), b"x");
        assert_eq!(got(&q), ["d", "", ""]);
    }

    /// The user access gets what no other device has, the source port with it; the others are told
    /// of an unknown address, but not of each datagram.
    #[test]
    fn the_user_access_gets_the_rest() {
        let (mut r, mut q) = routes(&["10.0.0.1:93", "10.0.0.2:93", "10.0.0.2:94"]);
        for _ in 0..2 {
            let (tx, rx) = mpsc::channel();
            q.push((r.add(tx).unwrap(), rx));
        }
        let (users, second) = (q[3].0, q[4].0);
        assert!(r.set_users(users) && r.set_users(users));
        assert!(!r.set_users(second), "one only");
        r.take(SocketAddr::V4(addr("10.0.0.1:93")), b"x");
        r.take(SocketAddr::V4(addr("10.0.0.1:5")), b"x");
        assert_eq!(got(&q), ["dd", "", "", "", ""]);
        r.take(SocketAddr::V4(addr("10.0.0.2:5")), b"x");
        assert_eq!(got(&q), ["", "", "", "", ""], "of one of two devices");
        r.take(SocketAddr::V4(addr("10.0.0.9:5")), b"x");
        assert!(
            matches!(q[3].1.try_recv(), Ok(Command::Datagram(f, _)) if f == addr("10.0.0.9:5"))
        );
        assert_eq!(got(&q), ["f", "f", "f", "", ""]);
        q[..3].iter().for_each(|(id, _)| r.answered(*id));
        r.take(SocketAddr::V4(addr("10.0.0.9:6")), b"x");
        assert_eq!(got(&q), ["", "", "", "d", ""], "told of it before");
        // the next one takes its place
        r.remove(users);
        assert_eq!(got(&q), ["", "", "", "", "!"]);
        assert!(r.set_users(second));
        r.take(SocketAddr::V4(addr("10.0.0.9:6")), b"x");
        assert_eq!(got(&q)[4], "d");
    }

    #[test]
    fn a_station_belongs_to_one_device() {
        let (mut r, q) = routes(&["10.0.0.1:93", "10.0.0.2:93"]);
        let (first, second) = (q[0].0, q[1].0);
        // its own address again
        assert!(r.set_remote(first, Some(addr("10.0.0.1:93"))));
        assert!(!r.set_remote(second, Some(addr("10.0.0.1:93"))));
        r.take(SocketAddr::V4(addr("10.0.0.1:93")), b"x");
        assert_eq!(got(&q), ["d", ""]);
        // the address the second one had is free, that of the first once it goes
        assert!(r.set_remote(first, Some(addr("10.0.0.2:93"))));
        assert_eq!(got(&q), ["", "!"]);
        assert!(r.set_remote(second, Some(addr("10.0.0.1:93"))));
        r.remove(first);
        assert_eq!(got(&q), ["", ""], "nobody waits for it");
    }

    #[test]
    fn a_failed_socket_takes_no_more_devices() {
        let (mut r, q) = routes(&["10.0.0.1:93", "10.0.0.2:93"]);
        let (tx, waiting) = mpsc::channel();
        r.add(tx).unwrap();
        r.fail("gone");
        assert_eq!(got(&q), ["x", "x"]);
        assert!(matches!(waiting.try_recv(), Ok(Command::Failed(e)) if e == "gone"));
        assert_eq!(r.add(mpsc::channel().0), Err("gone".to_string()));
    }

    /// The reader goes on after ICMP answers and single errors, and gives a socket up that only
    /// fails.
    #[test]
    fn reader_tells_apart_what_an_error_is_about() {
        let (r, q) = routes(&["10.0.0.1:93"]);
        let from = SocketAddr::V4(addr("10.0.0.1:93"));
        let mut n = 0;
        let recv = |_: &mut [u8]| {
            n += 1;
            match n {
                1..=100 => Err(ErrorKind::ConnectionReset.into()),
                101 | 103 => Err(io::Error::other("once")),
                102 | 104 => Ok((20, from)),
                _ => Err(io::Error::other("for good")),
            }
        };
        read_loop(recv, Carrier::Udp(93), &AtomicBool::new(false), &Mutex::new(r));
        assert_eq!(got(&q), ["ddx"]);
        assert_eq!(n, 104 + MAX_ERRORS);
    }

    /// Packets of a raw socket go by the address alone, without their IP header; what is none
    /// of AXIP goes nowhere, and an address without a device gets nothing.
    #[test]
    fn packets_of_a_raw_socket_go_by_the_address() {
        let (r, q) = routes(&["10.0.0.1:0", "10.0.0.2:0"]);
        let packet = |from: &str, protocol: u8, payload: &[u8]| {
            let mut p = vec![0x46, 0, 0, 0, 0, 0, 0, 0, 64, protocol];
            p.resize(24, 0);
            p.extend_from_slice(payload);
            (SocketAddr::V4(addr(from)), p)
        };
        let mut packets = vec![
            // (a port, as a system might put the protocol there)
            packet("10.0.0.2:93", 93, b"two"),
            packet("10.0.0.1:0", 93, b"one"),
            packet("10.0.0.1:0", 17, b"udp"),
            packet("10.0.0.9:0", 93, b"foreign"),
        ]
        .into_iter();
        let recv = |buf: &mut [u8]| {
            let (from, p) = packets.next().ok_or_else(|| io::Error::other("at the end"))?;
            buf[..p.len()].copy_from_slice(&p);
            Ok((p.len(), from))
        };
        read_loop(recv, Carrier::Ip, &AtomicBool::new(false), &Mutex::new(r));
        let got: Vec<Vec<(SocketAddrV4, Vec<u8>)>> = q
            .iter()
            .map(|(_, rx)| {
                let datagram = |c| match c {
                    Command::Datagram(from, d) => Some((from, d)),
                    _ => None,
                };
                rx.try_iter().filter_map(datagram).collect()
            })
            .collect();
        assert_eq!(got[0], [(addr("10.0.0.1:0"), b"one".to_vec())]);
        assert_eq!(got[1], [(addr("10.0.0.2:0"), b"two".to_vec())]);
    }
}
