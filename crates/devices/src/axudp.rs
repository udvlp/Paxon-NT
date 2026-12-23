//! AXUDP: AX.25 frames in UDP datagrams to one other station (a node or another terminal), as
//! ax25ipd, BPQ, XNet and FlexNet nodes speak it. Every datagram holds one frame without flags
//! and bit stuffing, followed by its FCS (CRC-16 of X.25, low byte first).
//!
//! [`AxudpLink`] holds the logic (who may talk to us, when to look the remote name up again,
//! keepalive);
//! [`AxudpDevice`] adds the socket and two threads: the device thread sends (frames,
//! keepalive), the reader thread receives. Neither waits for a name lookup: each one runs in a
//! short-lived thread of its own and hands its result to the device thread.

use std::fmt;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub use crate::DEFAULT_AX25_PARAMS;
use crate::fcs::{append_fcs, check_fcs};
use crate::shutdown::{CloseLimits, Handle};
use crate::{Detail, Device, DeviceEvent, DeviceStatus, EventSink};

pub const DEFAULT_PORT: u16 = 10093;
/// s; NAT routers often forget a UDP port mapping after 30 s without traffic.
pub const DEFAULT_KEEPALIVE: u32 = 25;
pub const MAX_KEEPALIVE: u32 = 3600;

/// The name of the remote station is looked up again at most this often.
const RESOLVE_INTERVAL: Duration = Duration::from_secs(30);

/// Datagrams with a wrong FCS are reported at once, then at most this often.
const BAD_FCS_INTERVAL: Duration = Duration::from_secs(60);
/// Address fields (at least 14 bytes), control field and FCS.
const MIN_DATAGRAM: usize = 17;

/// The longest datagram taken; a longer one is not a frame of ours.
const MAX_DATAGRAM: usize = 2048;

/// How often the reader thread looks whether it shall end.
const READ_TIMEOUT: Duration = Duration::from_millis(200);

/// Settings of an AXUDP device (stored under the device's key as `Host`, `RemotePort`,
/// `LocalPort`, `Keepalive`, `Parameters`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxudpParams {
    /// Name or IPv4 address of the remote station.
    pub host: String,
    /// The name shown after the status ([`AxudpParams::ready_text`]); empty for none.
    pub name: String,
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
            name: String::new(),
            remote_port: DEFAULT_PORT,
            local_port: DEFAULT_PORT,
            keepalive: DEFAULT_KEEPALIVE,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
        }
    }
}

impl AxudpParams {
    /// Shown as the radio channel's name: "AXUDP" and the device's name, without one the
    /// other station's address.
    pub fn radio_name(&self) -> String {
        match self.name.trim() {
            "" => format!("AXUDP {}", crate::tnc::tcp_address(&self.host, self.remote_port)),
            name => format!("AXUDP {name}"),
        }
    }

    /// Stored (UI channel, connect history): the local port, which only one device can have.
    pub fn radio_id(&self) -> String {
        format!("AXUDP{}", self.local_port)
    }

    /// Status text when ready: the device's name (the address shows as its parameters).
    pub fn ready_text(&self) -> String {
        self.name.trim().to_string()
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters change).
    pub fn needs_restart(&self, new: &AxudpParams) -> bool {
        self.host != new.host
            || self.remote_port != new.remote_port
            || self.local_port != new.local_port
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

impl ResolveError {
    /// The failure as the status of the device shows it.
    pub fn detail(&self) -> Detail {
        match self {
            ResolveError::NoAddress => Detail::NoAddress,
            ResolveError::NotFound { host, .. } => Detail::HostNotFound(host.clone()),
        }
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.detail().fmt(f)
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
    /// The name is looked up again at most this often.
    resolve_interval: Duration,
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
            resolve_interval: RESOLVE_INTERVAL,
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

    /// Takes a datagram. Only the station that was set up may talk to us: its IP address, from
    /// any source port, as in Paxon. That is all the check there is: AXUDP has no
    /// authentication, and whoever can send datagrams with that source address (on the path,
    /// or spoofed where the network lets it through) can put frames into layer 2. Kept so on
    /// purpose, as in Paxon (review DEV-15).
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
        let interval = self.resolve_interval;
        if !self.remote_is_name || now.duration_since(self.last_resolve) < interval {
            return false;
        }
        let foreign = std::mem::take(&mut self.foreign);
        if foreign || (outbox > 0 && now.duration_since(self.last_heard) >= interval) {
            self.last_resolve = now;
            return true;
        }
        false
    }

    /// A datagram came from another address and [`Self::should_resolve`] has not answered it
    /// with a lookup yet.
    pub fn foreign(&self) -> bool {
        self.foreign
    }

    /// A datagram came from another address (seen by the reader, which drops it).
    pub fn heard_foreign(&mut self) {
        self.foreign = true;
    }

    /// How long until [`Self::should_resolve`] wants a lookup for the datagrams that came from
    /// elsewhere, without frames to send; `None`: there were none, or the remote is no name.
    pub fn resolve_due(&self, now: Instant) -> Option<Duration> {
        if !self.remote_is_name || !self.foreign {
            return None;
        }
        Some(self.resolve_interval.saturating_sub(now.duration_since(self.last_resolve)))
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

/// Looks the remote host up ([`resolve`]; tests put their own in).
type Resolver = Arc<dyn Fn(&str, u16) -> Result<SocketAddrV4, ResolveError> + Send + Sync>;

enum Command {
    Send(Vec<Vec<u8>>),
    /// A new keepalive time in s.
    Keepalive(u32),
    /// From the reader thread: a datagram of the remote station's address.
    Datagram(IpAddr, Vec<u8>),
    /// From the reader thread: a datagram came from another address, the first one since the
    /// last lookup.
    Foreign,
    /// From a lookup thread: the address of the remote station, or why it has none.
    Resolved(Result<Ipv4Addr, Detail>),
    /// From [`Device::close`]: the commands before it are done.
    Close,
}

/// A running AXUDP device.
pub struct AxudpDevice(Handle<Command>);

impl AxudpDevice {
    /// Starts the device thread. It reports `Init` and `Opened` (the socket is open), then
    /// `Ready` once the remote station has an address; or `Error` and `Closed` when the socket
    /// cannot be opened. A name that cannot be looked up leaves the device in `Init`; it tries
    /// again every 30 s.
    pub fn open(params: AxudpParams, events: EventSink) -> Self {
        Self::open_with(params, events, Arc::new(resolve), RESOLVE_INTERVAL)
    }

    /// As [`Self::open`], with the lookup and the time between two lookups given.
    fn open_with(
        params: AxudpParams,
        events: EventSink,
        resolver: Resolver,
        interval: Duration,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let own_tx = tx.clone();
        let name = format!("axudp-{}", params.local_port);
        let thread = name.clone();
        AxudpDevice(Handle::spawn_on(
            tx,
            rx,
            name,
            events,
            move |events, rx, _| {
                run(&params, &events, rx, own_tx, resolver, interval);
                events.send(DeviceEvent::Closed);
            },
            |events, e| events.not_started(&thread, &e),
        ))
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for AxudpDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(Command::Send(frames))
    }

    fn set_keepalive(&self, seconds: u32) {
        self.0.send(Command::Keepalive(seconds));
    }

    /// The frames handed over before still go out. Nothing in the device thread waits for
    /// long (name lookups run in threads of their own), so it ends at once.
    fn close(&mut self) {
        self.0.close_waking(Command::Close);
    }
}

/// Dropped without [`Device::close`]: the thread still needs the wake command, it does not
/// look at the stop flag while it waits for commands.
impl Drop for AxudpDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// What the reader thread knows of the link: the remote station's address, to drop the
/// datagrams of others at once, and whether it has told the device thread of one of them that
/// no lookup has answered yet. The device thread alone has the [`AxudpLink`].
#[derive(Debug)]
struct Gate {
    /// The IPv4 address of the remote station.
    remote: AtomicU32,
    foreign: AtomicBool,
}

impl Gate {
    fn new(ip: Ipv4Addr) -> Gate {
        Gate { remote: AtomicU32::new(ip.into()), foreign: AtomicBool::new(false) }
    }

    fn set_remote_ip(&self, ip: Ipv4Addr) {
        self.remote.store(ip.into(), Ordering::Relaxed);
    }

    fn is_remote(&self, from: IpAddr) -> bool {
        matches!(from, IpAddr::V4(ip) if u32::from(ip) == self.remote.load(Ordering::Relaxed))
    }
}

/// [`AxudpLink::should_resolve`]; once it has answered the datagrams from elsewhere, the reader
/// reports the next one again.
fn should_resolve(link: &mut AxudpLink, gate: &Gate, outbox: usize, now: Instant) -> bool {
    let lookup = link.should_resolve(outbox, now);
    if !link.foreign() {
        gate.foreign.store(false, Ordering::Relaxed);
    }
    lookup
}

/// The earlier of `wait` and `d`.
fn sooner(wait: &mut Option<Duration>, d: Duration) {
    *wait = Some(wait.map_or(d, |w| w.min(d)));
}

/// The device thread with its socket open.
struct Running<'a> {
    params: &'a AxudpParams,
    events: &'a EventSink,
    socket: UdpSocket,
    /// The reader's socket until the reader starts.
    reader_socket: Option<UdpSocket>,
    /// For the reader and the lookup threads.
    tx: Sender<Command>,
    resolver: Resolver,
    interval: Duration,
    /// None until the remote station has an address.
    link: Option<AxudpLink>,
    /// The reader's view of the link.
    gate: Option<Arc<Gate>>,
    reader: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
    /// A lookup thread is running.
    looking: bool,
    /// When to look the name up again after a lookup without an address at the start.
    retry_at: Option<Instant>,
    keepalive: u32,
    /// Datagrams of the remote station with a wrong FCS, and when they were last reported.
    bad_fcs: u32,
    bad_fcs_told: Option<Instant>,
}

impl Running<'_> {
    /// Looks the remote name up in a thread of its own: a lookup can take many seconds, and
    /// frames, keepalives and the close must not wait for it. The result comes back as
    /// [`Command::Resolved`]. One lookup at a time.
    fn lookup(&mut self) {
        if self.looking {
            return;
        }
        let tx = self.tx.clone();
        let resolver = Arc::clone(&self.resolver);
        let host = self.params.host.clone();
        let port = self.params.remote_port;
        let spawned = thread::Builder::new()
            .name(format!("axudp-dns-{}", self.params.local_port))
            .spawn(move || {
                let r = resolver(&host, port).map(|a| *a.ip()).map_err(|e| e.detail());
                let _ = tx.send(Command::Resolved(r));
            });
        match spawned {
            Ok(_) => self.looking = true,
            Err(e) => self.resolved(Err(Detail::Text(e.to_string())), Instant::now()),
        }
    }

    /// The result of a lookup.
    fn resolved(&mut self, result: Result<Ipv4Addr, Detail>, now: Instant) {
        self.looking = false;
        match (result, &self.link) {
            (Ok(ip), Some(_)) => self.set_remote_ip(ip),
            (Ok(ip), None) => self.start(ip, now),
            // the station keeps the address it has
            (Err(_), Some(_)) => {}
            (Err(detail), None) => {
                self.events.status(DeviceStatus::Init, detail);
                self.retry_at = Some(now + self.interval);
            }
        }
    }

    /// A new address of the remote station, for the link and the reader.
    fn set_remote_ip(&mut self, ip: Ipv4Addr) {
        if let (Some(link), Some(gate)) = (&mut self.link, &self.gate) {
            link.set_remote_ip(ip);
            gate.set_remote_ip(ip);
        }
    }

    /// The remote station has its first address: frames can go out and come in.
    fn start(&mut self, ip: Ipv4Addr, now: Instant) {
        let Some(reader_socket) = self.reader_socket.take() else {
            return;
        };
        let remote = SocketAddrV4::new(ip, self.params.remote_port);
        let remote_is_name = self.params.host.trim().parse::<Ipv4Addr>().is_err();
        let mut link = AxudpLink::new(remote, remote_is_name, self.keepalive, now);
        link.resolve_interval = self.interval;
        let gate = Arc::new(Gate::new(ip));
        // the socket comes back when the thread cannot be started: the next try takes it
        let socket = Arc::new(reader_socket);
        let spawned = {
            let socket = Arc::clone(&socket);
            let gate = Arc::clone(&gate);
            let stop = Arc::clone(&self.stop);
            let tx = self.tx.clone();
            thread::Builder::new()
                .name(format!("axudp-rx-{}", self.params.local_port))
                .spawn(move || read_loop(&socket, &gate, &stop, &tx))
        };
        match spawned {
            Ok(reader) => self.reader = Some(reader),
            Err(e) => {
                self.reader_socket = Arc::into_inner(socket);
                self.events.status(DeviceStatus::Init, Detail::Text(e.to_string()));
                self.retry_at = Some(now + self.interval);
                return;
            }
        }
        self.link = Some(link);
        self.gate = Some(gate);
        self.retry_at = None;
        self.events.status(DeviceStatus::Ready, Detail::Text(self.params.ready_text()));
        // opens the port mapping of a router at once, so that connects can come in
        if self.keepalive > 0 {
            let _ = self.socket.send_to(&[], remote);
        }
    }

    /// What is due now (keepalive, a new lookup); returns how long to wait for a command at
    /// most (`None`: for ever).
    fn service(&mut self, now: Instant) -> Option<Duration> {
        let mut wait = None;
        if let (Some(link), Some(gate)) = (&mut self.link, &self.gate) {
            let (keepalive, next) = link.service(now);
            if keepalive {
                let _ = self.socket.send_to(&[], link.remote());
            }
            if let Some(n) = next {
                sooner(&mut wait, n);
            }
            // datagrams came from elsewhere: a lookup as soon as one is allowed again
            match link.resolve_due(now) {
                Some(d) if !self.looking && d.is_zero() => {
                    if should_resolve(link, gate, 0, now) {
                        self.lookup();
                    }
                }
                Some(d) if !self.looking => sooner(&mut wait, d),
                _ => {}
            }
        } else if let Some(t) = self.retry_at {
            if t <= now {
                self.retry_at = None;
                self.lookup();
            } else {
                sooner(&mut wait, t - now);
            }
        }
        wait
    }

    /// Sends frames to the address the remote station has now. Without one yet they are
    /// dropped; layer 2 repeats what matters.
    fn send(&mut self, frames: &[Vec<u8>]) {
        let (Some(link), Some(gate)) = (&mut self.link, &self.gate) else {
            return;
        };
        let now = Instant::now();
        let lookup = !self.looking && should_resolve(link, gate, frames.len(), now);
        let to = link.remote();
        if !frames.is_empty() {
            for f in frames.iter().filter(|f| !f.is_empty()) {
                let _ = self.socket.send_to(&encode(f), to);
            }
            link.sent(now);
        }
        if lookup {
            self.lookup();
        }
    }

    /// A datagram of the remote station's address (the reader has dropped the others): its
    /// frame goes to layer 2.
    fn receive(&mut self, from: IpAddr, datagram: &[u8]) {
        let Some(link) = &mut self.link else { return };
        // `Foreign` only when the address changed since the reader looked: the link notes it
        let now = Instant::now();
        match link.receive(from, datagram, now) {
            Ok(frame) => {
                self.events.send(DeviceEvent::Frame(frame));
            }
            Err(Discard::BadFcs) => self.bad_fcs(now),
            // too short: keepalives
            Err(Discard::Foreign | Discard::TooShort) => {}
        }
    }

    /// UDP has a checksum of its own: a wrong FCS is no accident of the way but says that the
    /// other station sends something else. The device list shows it, otherwise the port would
    /// just seem deaf.
    fn bad_fcs(&mut self, now: Instant) {
        self.bad_fcs = self.bad_fcs.saturating_add(1);
        if self.bad_fcs_told.is_some_and(|t| now.duration_since(t) < BAD_FCS_INTERVAL) {
            return;
        }
        self.bad_fcs_told = Some(now);
        self.events.status(DeviceStatus::Ready, Detail::BadFcs(self.bad_fcs));
    }
}

/// The device thread.
fn run(
    params: &AxudpParams,
    events: &EventSink,
    rx: Receiver<Command>,
    tx: Sender<Command>,
    resolver: Resolver,
    interval: Duration,
) {
    let host = params.host.trim();
    if host.is_empty() {
        events.status(DeviceStatus::Error, Detail::NoRemote);
        return;
    }
    events.status(DeviceStatus::Init, Detail::UdpPort(params.local_port));

    let socket = match UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, params.local_port))
    {
        Ok(s) => s,
        Err(e) => {
            let error = e.to_string();
            events.status(
                DeviceStatus::Error,
                Detail::UdpPortFailed { port: params.local_port, error },
            );
            return;
        }
    };
    if let Err(e) = socket.set_read_timeout(Some(READ_TIMEOUT)) {
        events.status(DeviceStatus::Error, Detail::Text(e.to_string()));
        return;
    }
    let reader_socket = match socket.try_clone() {
        Ok(s) => s,
        Err(e) => {
            events.status(DeviceStatus::Error, Detail::Text(e.to_string()));
            return;
        }
    };
    events
        .send(DeviceEvent::Opened { radio_name: params.radio_name(), radio_id: params.radio_id() });

    let mut dev = Running {
        params,
        events,
        socket,
        reader_socket: Some(reader_socket),
        tx,
        resolver,
        interval,
        link: None,
        gate: None,
        reader: None,
        stop: Arc::new(AtomicBool::new(false)),
        looking: false,
        retry_at: None,
        keepalive: params.keepalive,
        bad_fcs: 0,
        bad_fcs_told: None,
    };
    match host.parse::<Ipv4Addr>() {
        Ok(ip) => dev.start(ip, Instant::now()),
        Err(_) => {
            // the socket is open, the station not yet known
            events.status(DeviceStatus::Init, Detail::UdpPort(params.local_port));
            dev.lookup();
        }
    }

    loop {
        let cmd = match dev.service(Instant::now()) {
            Some(w) => rx.recv_timeout(w),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match cmd {
            Ok(Command::Send(frames)) => dev.send(&frames),
            Ok(Command::Datagram(from, datagram)) => dev.receive(from, &datagram),
            // `service` starts the lookup when one is allowed
            Ok(Command::Foreign) => {
                if let Some(link) = &mut dev.link {
                    link.heard_foreign();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Command::Keepalive(s)) => {
                dev.keepalive = s;
                if let Some(link) = &mut dev.link {
                    link.set_keepalive(s);
                }
            }
            Ok(Command::Resolved(r)) => dev.resolved(r, Instant::now()),
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    dev.stop.store(true, Ordering::Relaxed);
    if let Some(r) = dev.reader.take() {
        let _ = r.join();
    }
}

/// The reader thread: the datagrams of the remote station to the device thread.
fn read_loop(socket: &UdpSocket, gate: &Gate, stop: &AtomicBool, tx: &Sender<Command>) {
    // room for any UDP datagram: one longer than the buffer would be an error on Windows
    // (WSAEMSGSIZE, no error kind of its own) and make the reader pause
    let mut buf = vec![0u8; 65_536];
    while !stop.load(Ordering::Relaxed) {
        let (n, from) = match socket.recv_from(&mut buf) {
            Ok(r) => r,
            Err(e) => {
                match e.kind() {
                    // nothing came; or (Windows) an ICMP "port unreachable" of an earlier
                    // datagram; or (Linux) a signal ended the wait, which a read with a
                    // timeout is not restarted after
                    ErrorKind::WouldBlock
                    | ErrorKind::TimedOut
                    | ErrorKind::ConnectionReset
                    | ErrorKind::Interrupted => {}
                    _ => thread::sleep(Duration::from_millis(50)),
                }
                continue;
            }
        };
        if n > MAX_DATAGRAM {
            continue;
        }
        if !take_datagram(gate, from.ip(), &buf[..n], tx) {
            return;
        }
    }
}

/// One received datagram: one of the remote station goes to the device thread. Datagrams from
/// another address tell it once, until it has looked at it ([`should_resolve`]): anybody can
/// send datagrams to the socket, and the queue of the device thread must not grow with them.
/// False when the device thread has ended.
fn take_datagram(gate: &Gate, from: IpAddr, datagram: &[u8], tx: &Sender<Command>) -> bool {
    if gate.is_remote(from) {
        return tx.send(Command::Datagram(from, datagram.to_vec())).is_ok();
    }
    if !gate.foreign.swap(true, Ordering::Relaxed) {
        let _ = tx.send(Command::Foreign);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceMessage;
    use std::sync::Mutex;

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
    fn names_of_the_port() {
        let p = AxudpParams { host: "db0xyz.example".into(), ..Default::default() };
        assert_eq!(p.radio_name(), "AXUDP db0xyz.example:10093");
        assert_eq!(p.radio_id(), "AXUDP10093");
        assert_eq!(p.ready_text(), "");
        let named = AxudpParams { name: " DB0XYZ ".into(), ..p.clone() };
        assert_eq!(named.ready_text(), "DB0XYZ");
        assert_eq!(named.radio_name(), "AXUDP DB0XYZ");
        let v6 = AxudpParams { host: "2001:db8::1".into(), remote_port: 93, ..p.clone() };
        assert_eq!(v6.radio_name(), "AXUDP [2001:db8::1]:93");
        assert!(!p.needs_restart(&named), "a new name does not restart the device");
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
        assert_eq!(e.detail(), Detail::NoAddress);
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
        assert!(receive(&peer, &mut buf).is_err());
        d.set_keepalive(1);
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert_eq!(receive(&peer, &mut buf).unwrap(), 0);
        d.close();
    }

    /// A device dropped without a close ends its thread at once and frees its port.
    #[test]
    fn drop_closes_the_device() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let (tx, rx) = mpsc::channel();
        let local_port = free_port();
        let params = AxudpParams {
            host: "127.0.0.1".into(),
            remote_port: peer.local_addr().unwrap().port(),
            local_port,
            keepalive: 0,
            ..Default::default()
        };
        let d = AxudpDevice::open(params, EventSink::new(1, tx));
        wait_ready(&rx, 1);
        let begun = Instant::now();
        drop(d);
        assert!(begun.elapsed() < Duration::from_secs(2), "{:?}", begun.elapsed());
        assert_eq!(next_event(&rx).event, DeviceEvent::Closed);
        UdpSocket::bind(("0.0.0.0", local_port)).expect("the port is free again");
    }

    fn free_port() -> u16 {
        UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    /// The length of the next datagram of `peer` within its read timeout. A signal ends the
    /// wait on Linux (EINTR, also without a handler of our own; seen on GitHub's runners):
    /// waited again then.
    fn receive(peer: &UdpSocket, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            match peer.recv_from(buf) {
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                r => return r.map(|(n, _)| n),
            }
        }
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
                DeviceEvent::Status { status: DeviceStatus::Error, detail } => panic!("{detail}"),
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

        // a datagram with a wrong FCS is dropped, and the device says so, but not each time
        let raw = UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut bad = encode(&frame());
        bad[0] ^= 2;
        raw.send_to(&bad, ("127.0.0.1", pb)).unwrap();
        let detail = Detail::BadFcs(1);
        let told = DeviceEvent::Status { status: DeviceStatus::Ready, detail };
        assert_eq!(next_event(&rxb).event, told);
        raw.send_to(&bad, ("127.0.0.1", pb)).unwrap();
        // a keepalive is none
        raw.send_to(&[], ("127.0.0.1", pb)).unwrap();
        assert!(rxb.recv_timeout(Duration::from_millis(300)).is_err());

        a.close();
        assert_eq!(next_event(&rxa).event, DeviceEvent::Closed);
        assert!(!a.send(vec![frame()]));
        b.close();
        assert_eq!(next_event(&rxb).event, DeviceEvent::Closed);
    }

    /// Datagrams from elsewhere are reported to the device thread once, not one by one.
    #[test]
    fn foreign_datagrams_queue_one_command() {
        let t0 = Instant::now();
        let station = Ipv4Addr::new(10, 0, 0, 1);
        let mut link = AxudpLink::new(SocketAddrV4::new(station, 93), true, 0, t0);
        let gate = Gate::new(station);
        let (tx, rx) = mpsc::channel();
        let stranger: IpAddr = "10.0.0.2".parse().unwrap();
        let d = encode(&frame());
        for _ in 0..1000 {
            assert!(take_datagram(&gate, stranger, &d, &tx));
        }
        let commands: Vec<Command> = rx.try_iter().collect();
        assert!(matches!(commands[..], [Command::Foreign]));
        link.heard_foreign();
        // the lookup answers them; the next one from elsewhere is reported again
        let later = t0 + RESOLVE_INTERVAL;
        assert_eq!(link.resolve_due(t0 + Duration::from_secs(10)), Some(s(20)));
        assert_eq!(link.resolve_due(later), Some(Duration::ZERO));
        assert!(should_resolve(&mut link, &gate, 0, later));
        assert_eq!(link.resolve_due(later), None);
        for _ in 0..10 {
            take_datagram(&gate, stranger, &d, &tx);
        }
        assert_eq!(rx.try_iter().count(), 1);
        // datagrams of the station itself still come through, to the link
        assert!(take_datagram(&gate, IpAddr::V4(station), &d, &tx));
        let Ok(Command::Datagram(from, datagram)) = rx.try_recv() else { panic!("no datagram") };
        assert_eq!(link.receive(from, &datagram, later), Ok(frame()));
        // a new address: the reader follows it
        gate.set_remote_ip(Ipv4Addr::new(10, 0, 0, 2));
        assert!(take_datagram(&gate, stranger, &d, &tx));
        assert!(matches!(rx.try_recv(), Ok(Command::Datagram(..))));
    }

    /// The remote station's name has a new address: its datagrams come from elsewhere and are
    /// dropped, the name is looked up again, and from then on its frames come in and frames go
    /// out to the new address.
    #[test]
    fn foreign_datagram_looks_the_remote_up_again() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let (tx, rx) = mpsc::channel();
        // the first lookup gives an address nobody sends from (TEST-NET-1), later ones the
        // peer's
        let calls = Arc::new(Mutex::new(0));
        let resolver: Resolver = {
            let calls = Arc::clone(&calls);
            Arc::new(move |_, port| {
                let mut c = calls.lock().unwrap();
                *c += 1;
                let ip = if *c == 1 { Ipv4Addr::new(192, 0, 2, 1) } else { Ipv4Addr::LOCALHOST };
                Ok(SocketAddrV4::new(ip, port))
            })
        };
        let params = named(peer.local_addr().unwrap().port());
        let local_port = params.local_port;
        let mut d = AxudpDevice::open_with(
            params,
            EventSink::new(1, tx),
            resolver,
            Duration::from_millis(10),
        );
        wait_ready(&rx, 1);
        assert_eq!(*calls.lock().unwrap(), 1);
        let datagram = encode(&frame());
        // the first datagram comes from elsewhere: dropped
        peer.send_to(&datagram, ("127.0.0.1", local_port)).unwrap();
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        // once the lookup has answered, the station's frames come through
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            peer.send_to(&datagram, ("127.0.0.1", local_port)).unwrap();
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(m) => {
                    assert_eq!(m.event, DeviceEvent::Frame(frame()));
                    break;
                }
                Err(_) => assert!(Instant::now() < deadline, "no frame after the lookup"),
            }
        }
        assert!(*calls.lock().unwrap() >= 2);
        // and frames go to the new address
        assert!(d.send(vec![frame()]));
        let mut buf = [0u8; 64];
        let n = receive(&peer, &mut buf).unwrap();
        assert_eq!(buf[..n], datagram[..]);
        d.close();
    }

    /// A datagram longer than [`MAX_DATAGRAM`] is no frame of ours; one of that length is.
    #[test]
    fn longest_datagram_is_taken() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let (tx, rx) = mpsc::channel();
        let params = AxudpParams {
            host: "127.0.0.1".into(),
            remote_port: peer.local_addr().unwrap().port(),
            local_port: free_port(),
            keepalive: 0,
            ..Default::default()
        };
        let local_port = params.local_port;
        let mut d = AxudpDevice::open(params, EventSink::new(1, tx));
        wait_ready(&rx, 1);
        let mut longest = frame();
        longest.resize(MAX_DATAGRAM - 2, b'x');
        let mut too_long = longest.clone();
        too_long.push(b'y');
        assert_eq!(encode(&too_long).len(), MAX_DATAGRAM + 1);
        peer.send_to(&encode(&too_long), ("127.0.0.1", local_port)).unwrap();
        peer.send_to(&encode(&longest), ("127.0.0.1", local_port)).unwrap();
        assert_eq!(next_event(&rx).event, DeviceEvent::Frame(longest));
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
        d.close();
    }

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn not_found(host: &str) -> ResolveError {
        ResolveError::NotFound { host: host.to_string(), source: None }
    }

    fn named(remote_port: u16) -> AxudpParams {
        AxudpParams {
            host: "peer.test".into(),
            remote_port,
            local_port: free_port(),
            keepalive: 0,
            ..Default::default()
        }
    }

    /// A lookup that hangs holds up neither the frames nor the close.
    #[test]
    fn hanging_lookup_blocks_nothing() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let (tx, rx) = mpsc::channel();
        // the first lookup answers, every later one hangs until the test ends
        let (began_tx, began) = mpsc::channel();
        let (release, hang) = mpsc::channel::<()>();
        let hang = Mutex::new(hang);
        let calls = Mutex::new(0);
        let resolver: Resolver = Arc::new(move |_, port| {
            let n = {
                let mut c = calls.lock().unwrap();
                *c += 1;
                *c
            };
            if n > 1 {
                let _ = began_tx.send(());
                let _ = hang.lock().unwrap().recv();
            }
            Ok(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))
        });
        // interval 0: every frame to send asks for a new lookup
        let mut d = AxudpDevice::open_with(
            named(peer.local_addr().unwrap().port()),
            EventSink::new(1, tx),
            resolver,
            Duration::ZERO,
        );
        wait_ready(&rx, 1);
        let mut buf = [0u8; 64];
        assert!(d.send(vec![frame()]));
        assert_eq!(receive(&peer, &mut buf).unwrap(), frame().len() + 2);
        began.recv_timeout(Duration::from_secs(5)).expect("second lookup");
        // the lookup hangs now: frames still go out, to the address known
        assert!(d.send(vec![frame()]));
        assert_eq!(receive(&peer, &mut buf).unwrap(), frame().len() + 2);
        d.set_close_limits(CloseLimits {
            idle: Duration::from_secs(5),
            total: Duration::from_secs(5),
        });
        let t = Instant::now();
        d.close();
        assert!(t.elapsed() < Duration::from_secs(2), "close waited for the lookup");
        loop {
            if next_event(&rx).event == DeviceEvent::Closed {
                break;
            }
        }
        drop(release);
    }

    /// A lookup that hangs at the start: the device is open, can be closed and reports no
    /// error.
    #[test]
    fn hanging_first_lookup_can_be_closed() {
        let (tx, rx) = mpsc::channel();
        let (release, hang) = mpsc::channel::<()>();
        let hang = Mutex::new(hang);
        let resolver: Resolver = Arc::new(move |host, _| {
            let _ = hang.lock().unwrap().recv();
            Err(not_found(host))
        });
        let mut d =
            AxudpDevice::open_with(named(1), EventSink::new(1, tx), resolver, RESOLVE_INTERVAL);
        let mut seen = Vec::new();
        loop {
            match next_event(&rx).event {
                DeviceEvent::Opened { .. } => break,
                DeviceEvent::Status { status, .. } => seen.push(status),
                e => panic!("{e:?}"),
            }
        }
        assert_eq!(seen, [DeviceStatus::Init]);
        // frames without an address are dropped
        assert!(d.send(vec![frame()]));
        let t = Instant::now();
        d.close();
        assert!(t.elapsed() < Duration::from_secs(2), "close waited for the lookup");
        loop {
            match next_event(&rx).event {
                DeviceEvent::Closed => break,
                DeviceEvent::Status { status, .. } => assert_eq!(status, DeviceStatus::Init),
                e => panic!("{e:?}"),
            }
        }
        drop(release);
    }

    /// A name without an address leaves the device in `Init`; it is looked up again and the
    /// device gets ready once it has one.
    #[test]
    fn unknown_host_is_looked_up_again() {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let (tx, rx) = mpsc::channel();
        let calls = Mutex::new(0);
        let resolver: Resolver = Arc::new(move |host, port| {
            let mut c = calls.lock().unwrap();
            *c += 1;
            if *c <= 2 {
                Err(not_found(host))
            } else {
                Ok(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))
            }
        });
        let params = named(peer.local_addr().unwrap().port());
        let (ready_text, local_port) = (params.ready_text(), params.local_port);
        let mut d = AxudpDevice::open_with(
            params,
            EventSink::new(1, tx),
            resolver,
            Duration::from_millis(10),
        );
        let mut texts = Vec::new();
        loop {
            match next_event(&rx).event {
                DeviceEvent::Status { status: DeviceStatus::Ready, detail } => {
                    assert_eq!(detail, Detail::Text(ready_text));
                    break;
                }
                DeviceEvent::Status { status: DeviceStatus::Init, detail } => texts.push(detail),
                DeviceEvent::Opened { .. } => texts.push(Detail::Text("opened".into())),
                e => panic!("{e:?}"),
            }
        }
        let port = Detail::UdpPort(local_port);
        let missing = Detail::HostNotFound("peer.test".into());
        assert_eq!(
            texts,
            [port.clone(), Detail::Text("opened".into()), port, missing.clone(), missing]
        );
        assert!(d.send(vec![frame()]));
        let mut buf = [0u8; 64];
        assert_eq!(receive(&peer, &mut buf).unwrap(), frame().len() + 2);
        d.close();
    }

    #[test]
    fn open_errors() {
        let (tx, rx) = mpsc::channel();
        let mut d = AxudpDevice::open(AxudpParams::default(), EventSink::new(7, tx));
        assert_eq!(
            next_event(&rx).event,
            DeviceEvent::Status { status: DeviceStatus::Error, detail: Detail::NoRemote }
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
            DeviceEvent::Status {
                status: DeviceStatus::Error,
                detail: Detail::UdpPortFailed { port: p, .. },
            } => assert_eq!(p, port),
            e => panic!("{e:?}"),
        }
    }
}
