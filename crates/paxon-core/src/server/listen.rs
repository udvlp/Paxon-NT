//! The connections of the server: the listeners, the handshakes with their limits, and a thread
//! that reads and one that writes for each client.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::Subscription;
use paxon_base::log;
use paxon_link::clients::Keys;
use paxon_link::transport::{Closer, Reader, Timed, Transport};
use proto::stream::{self, Accepted, Incoming};
use proto::ws;
use proto::{Hello, Key, ToClient, ToCore};

#[cfg(test)]
use super::tests;
use super::{Client, Msg, STRIKES, Times};
use crate::dialect::{Current, Dialect};

/// How long a failed handshake is held before the connection closes (a guesser slowed down).
const FAILED: Duration = Duration::from_secs(1);
/// Handshakes under way at once, in all and from one address; more connections are closed
/// at once (CC-8).
const HANDSHAKES: usize = 64;
pub(super) const HANDSHAKES_PER_ADDRESS: usize = 8;

/// The handshakes under way, in all and per address.
#[derive(Default)]
struct Handshakes {
    under_way: Mutex<(usize, HashMap<IpAddr, usize>)>,
}

impl Handshakes {
    /// One more from `ip`, unless there are too many: ended when the guard goes.
    fn begin(self: &Arc<Self>, ip: IpAddr) -> Option<HandshakeGuard> {
        let mut u = self.under_way.lock().unwrap_or_else(|e| e.into_inner());
        let of = u.1.get(&ip).copied().unwrap_or(0);
        if u.0 >= HANDSHAKES || of >= HANDSHAKES_PER_ADDRESS {
            return None;
        }
        u.0 += 1;
        u.1.insert(ip, of + 1);
        Some(HandshakeGuard { all: self.clone(), ip })
    }
}

struct HandshakeGuard {
    all: Arc<Handshakes>,
    ip: IpAddr,
}

impl Drop for HandshakeGuard {
    fn drop(&mut self) {
        let mut u = self.all.under_way.lock().unwrap_or_else(|e| e.into_inner());
        u.0 = u.0.saturating_sub(1);
        if let Some(n) = u.1.get_mut(&self.ip) {
            *n -= 1;
            if *n == 0 {
                u.1.remove(&self.ip);
            }
        }
    }
}

/// The socket read during the handshake: the whole handshake has one deadline, not each
/// read (a peer that sends a byte now and then is cut off all the same, CC-8). Lifted once
/// the client is in.
struct Deadline {
    stream: TcpStream,
    until: std::cell::Cell<Option<Instant>>,
}

impl Deadline {
    fn new(stream: TcpStream, limit: Duration) -> Deadline {
        Deadline { stream, until: std::cell::Cell::new(Some(Instant::now() + limit)) }
    }
}

impl Timed for Deadline {
    /// No deadline from now; reads wait at most `timeout`.
    fn lift(&self, timeout: Duration) {
        self.until.set(None);
        let _ = self.stream.set_read_timeout(Some(timeout));
    }
}

impl io::Read for Deadline {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(until) = self.until.get() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(Some(left))?;
        }
        self.stream.read(buf)
    }
}

/// The failed handshakes per address: how many, the last when. This computer is never
/// blocked: its windows, tunnels and clients share the address, and one of them must not
/// lock the others out (CC-22).
#[derive(Default)]
pub(super) struct Strikes {
    strikes: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl Strikes {
    pub(super) fn strikes(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, (u32, Instant)>> {
        self.strikes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether `ip` is blocked now.
    pub(super) fn blocked(&self, ip: IpAddr, block: Duration) -> bool {
        let mut s = self.strikes();
        s.retain(|_, (_, last)| last.elapsed() < block);
        s.get(&ip).is_some_and(|(n, _)| *n >= STRIKES)
    }

    pub(super) fn failed(&self, ip: IpAddr, block: Duration) {
        if ip.is_loopback() {
            return;
        }
        let mut s = self.strikes();
        let e = s.entry(ip).or_insert((0, Instant::now()));
        if e.1.elapsed() >= block {
            e.0 = 0;
        }
        *e = (e.0 + 1, Instant::now());
        if e.0 == STRIKES {
            log::notice(format_args!("{ip} blocked: {STRIKES} failed attempts"));
        }
    }

    pub(super) fn succeeded(&self, ip: IpAddr) {
        self.strikes().remove(&ip);
    }
}

/// Whether a connection from `peer`, reached at `here`, comes from this computer, so that it
/// may use the local key (and pull the emergency brake) and is never blocked: over loopback,
/// or from the address it reached. A core listening on an address of the network
/// (`--listen 192.168.0.34:8888`) is reached from that address by the windows of its own
/// computer; another computer cannot send from it (the system drops such packets).
pub(super) fn from_this_computer(peer: Option<SocketAddr>, here: Option<SocketAddr>) -> bool {
    let Some(peer) = peer.map(|a| a.ip().to_canonical()) else { return false };
    peer.is_loopback() || here.is_some_and(|h| h.ip().to_canonical() == peer)
}

/// Hands the update request of `by` to a window of this computer that knows
/// [`Event::UpdateProgram`]; whether there was one.
pub(super) fn to_window(tx: &Sender<Msg>, version: &str, by: &str) -> bool {
    let (reply, taken) = mpsc::channel();
    let asked = Msg::UpdateProgram { version: version.into(), by: by.into(), reply };
    tx.send(asked).is_ok() && taken.recv_timeout(Duration::from_secs(5)) == Ok(true)
}

/// Accepts clients until one of `stopping` is set (the core ends, the listener is changed).
pub(super) fn listen(
    listener: TcpListener,
    tx: Sender<Msg>,
    keys: Keys,
    hello: Hello,
    times: Times,
    stopping: [&AtomicBool; 2],
    ids: &AtomicU64,
) {
    let strikes = Arc::new(Strikes::default());
    let handshakes = Arc::new(Handshakes::default());
    for stream in listener.incoming() {
        if stopping.iter().any(|s| s.load(Ordering::SeqCst)) {
            break;
        }
        let Ok(stream) = stream else { continue };
        // a blocked address is not even answered
        if stream.peer_addr().is_ok_and(|a| strikes.blocked(a.ip(), times.block)) {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        }
        // not more handshakes at once than the core serves (a thread each)
        let Some(guard) = stream.peer_addr().ok().and_then(|a| handshakes.begin(a.ip())) else {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        };
        let id = ids.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, keys, hello) = (tx.clone(), keys.clone(), hello.clone());
        let strikes = strikes.clone();
        thread::spawn(move || {
            serve_tcp(id, stream, &tx, &keys, &hello, times, &strikes, guard);
        });
    }
}

/// The opening handshake of a WebSocket from the listener, then [`serve_client`].
#[allow(clippy::too_many_arguments)]
fn serve_tcp(
    id: u64,
    stream: TcpStream,
    tx: &Sender<Msg>,
    keys: &Keys,
    hello: &Hello,
    times: Times,
    strikes: &Strikes,
    handshake: HandshakeGuard,
) {
    let address = stream.peer_addr().ok();
    let here = from_this_computer(address, stream.local_addr().ok());
    let peer = address.map_or_else(|| "?".to_string(), |a| a.to_string());
    let refused = |e: &dyn std::fmt::Display| {
        log::notice(format_args!("connection from {peer} refused: {e}"));
        // (this computer is never blocked, CC-22)
        if let Some(a) = address.filter(|_| !here) {
            strikes.failed(a.ip(), times.block);
        }
        thread::sleep(FAILED);
    };
    let _ = stream.set_nodelay(true);
    // (the writer waits as long as it must: a client that does not keep up is dropped by the
    // loop, which shuts its connection down)
    let (Ok(reader), Ok(writer)) = (stream.try_clone(), stream.try_clone()) else { return };
    let reader = Deadline::new(reader, times.handshake);
    // a page in a browser of this computer does not reach the core: only programs (no origin),
    // apps and paxon.app's own pages
    let check = |r: &ws::Request| match &r.origin {
        Some(o) if !ws::origin_allowed(o) => Err(ws::Refusal::Forbidden),
        _ => Ok(()),
    };
    let (reader, writer, request) = match ws::server(reader, writer, check) {
        Ok(done) => done,
        Err(e) => return refused(&e),
    };
    // the local key only from this computer (CC-9: it cannot be taken back), not through a
    // proxy on it
    let local = here && !request.forwarded;
    let transport =
        Transport { reader: Box::new(reader), writer: Box::new(writer), closer: Arc::new(stream) };
    let way = Way { address, peer: peer.clone(), local, strikes, handshake: Some(handshake) };
    if let Err(e) = serve_client(id, transport, way, tx, keys, hello, times) {
        refused(&e);
    }
}

/// Serves a connection that came another way (a relay session, `origin` in the log): not with
/// the local key (nor the emergency brake), only with the clients' keys; no address to block.
pub(super) fn adopted(
    id: u64,
    transport: Transport,
    origin: &str,
    tx: &Sender<Msg>,
    keys: &Keys,
    hello: &Hello,
    times: Times,
) {
    let none = Strikes::default();
    let way = Way {
        address: None,
        peer: origin.to_string(),
        local: false,
        strikes: &none,
        handshake: None,
    };
    if let Err(e) = serve_client(id, transport, way, tx, keys, hello, times) {
        log::notice(format_args!("connection from {origin} refused: {e}"));
    }
}

/// How a connection came: its address (none through a relay), its name in the log, whether it
/// may use the local key; the failures of its address, its place among the handshakes.
struct Way<'a> {
    address: Option<SocketAddr>,
    peer: String,
    local: bool,
    strikes: &'a Strikes,
    handshake: Option<HandshakeGuard>,
}

/// The handshake with one client, then its reader (in this thread) and its writer. Err: the
/// handshake failed.
fn serve_client(
    id: u64,
    transport: Transport,
    way: Way<'_>,
    tx: &Sender<Msg>,
    keys: &Keys,
    hello: &Hello,
    times: Times,
) -> Result<(), proto::Error> {
    let Way { address, peer, local, strikes, handshake } = way;
    let Transport { reader, writer, closer } = transport;
    let used = RefCell::new(None);
    let key = |name: &str| {
        let key = if name == paxon_link::clients::LOCAL && !local { None } else { keys(name) };
        used.replace(key.clone());
        key
    };
    let accepted = stream::accept(reader, writer, key, hello, PREV);
    drop(handshake);
    let Accepted { connected, key_name, .. } = match accepted {
        Ok(Incoming::Client(a)) => a,
        Ok(Incoming::Stop) => {
            log::notice(format_args!("{peer} pulled the emergency brake: the core ends"));
            // replaced by the core of the window that braked
            let _ = tx.send(Msg::Stop { keep_links: true, restart: true });
            return Ok(());
        }
        Ok(Incoming::Update(request)) => {
            if let Some(a) = address {
                strikes.succeeded(a.ip());
            }
            let by = format!("{}@{peer}", request.key_name);
            // a window of this computer updates window and core together
            if paxon_system::upgrade::by_window(&request.version)
                && to_window(tx, &request.version, &by)
            {
                log::info(format_args!(
                    "{by} asks to update to {}: the window of this computer does",
                    request.version
                ));
                let _ = request.answer(proto::upgrade::Answer::Started, "");
                return Ok(());
            }
            let stop = tx.clone();
            let (answer, reason) = paxon_system::upgrade::start(&request.version, &by, move || {
                let _ = stop.send(Msg::Stop { keep_links: true, restart: true });
            });
            if !reason.is_empty() {
                log::notice(format_args!("update request of {by}: {answer:?}, {reason}"));
            }
            let _ = request.answer(answer, &reason);
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    if let Some(a) = address {
        strikes.succeeded(a.ip());
    }
    let Some(used) = used.into_inner() else { return Ok(()) };
    let key = (key_name, used);
    // each client in the messages of its protocol version (K-2)
    match connected.version {
        proto::VERSION => session::<Current>(id, connected, key, &peer, closer, tx, times),
        // (raising proto::VERSION: here the arm of `crate::dialect::prev`, see there)
        #[cfg(test)]
        tests::OLD => session::<tests::Old>(id, connected, key, &peer, closer, tx, times),
        v => log::error(format_args!("{peer}: no messages of protocol {v}")),
    }
    Ok(())
}

/// The protocol version before the current one in which the core serves apps (K-2,
/// [`crate::dialect::prev`]); in the tests a made-up one ([`tests::Old`]).
#[cfg(not(test))]
const PREV: Option<u16> = crate::dialect::prev::VERSION;
#[cfg(test)]
const PREV: Option<u16> = Some(tests::OLD);

/// A client after the handshake, whose messages are those of `D`: its reader (in this
/// thread) and its writer.
fn session<D: Dialect>(
    id: u64,
    connected: stream::Connected<Box<dyn Reader>, Box<dyn proto::wire::WriteMessage + Send>>,
    (key_name, used): (String, Key),
    peer: &str,
    closer: Closer,
    tx: &Sender<Msg>,
    times: Times,
) {
    let (out, queue) = mpsc::sync_channel(times.queue);
    let (writing, written) = mpsc::channel::<()>();
    let name = format!("{key_name}@{peer}");
    // the events and devices beyond the protocol version that the client knows (K-1)
    let knows: paxcore::knows::Knows = connected.hello.knows.iter().cloned().collect();
    let client = Client {
        name: name.clone(),
        key: key_name,
        used,
        computer: connected.hello.name.clone(),
        tool: knows.contains(paxcore::knows::TOOL) || knows.contains(paxcore::knows::BORROWER),
        api: knows.contains(paxcore::knows::API),
        borrower: knows.contains(paxcore::knows::BORROWER),
        knows: knows.clone(),
        out,
        closer: closer.clone(),
        written,
        subscription: Subscription::default(),
        live: false,
    };
    if tx.send(Msg::Joined { id, client }).is_err() {
        return;
    }
    let mut sender = connected.sender;
    let mut receiver = connected.receiver;
    receiver.get_ref().lift(times.silence);
    thread::spawn(move || {
        loop {
            let m = match queue.recv_timeout(times.heartbeat) {
                Ok(ToClient::Event { seq, event }) => match D::event(event, &knows) {
                    Some(event) => ToClient::Event { seq, event },
                    None => continue,
                },
                Ok(ToClient::Heartbeat) => ToClient::Heartbeat,
                Ok(ToClient::Unknown) => continue,
                Err(RecvTimeoutError::Timeout) => ToClient::Heartbeat,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            match D::write(&m).and_then(|b| sender.send_bytes(&b)) {
                Ok(()) => {}
                // (nothing went: the connection goes on, CC-31)
                Err(proto::Error::Encode(e)) => log::error(format_args!("event not sent: {e}")),
                Err(_) => break,
            }
        }
        sender.close();
        closer.shutdown(Shutdown::Write);
        drop(writing);
    });
    loop {
        match receiver.receive_bytes().and_then(|b| D::read(&b)) {
            Ok(ToCore::Command { command }) => match D::command(command) {
                Ok(command) => {
                    if tx.send(Msg::Command { id, command }).is_err() {
                        break;
                    }
                }
                Err(why) => log::info(format_args!("{name}: a command passed over: {why}")),
            },
            Ok(ToCore::Heartbeat | ToCore::Unknown) => {}
            // read and opened, but not understood (a newer client's): passed over, the stream
            // goes on in step (CC-14)
            Err(proto::Error::Decode(e)) => log::info(format_args!("a message passed over: {e}")),
            Err(_) => break,
        }
    }
    let _ = tx.send(Msg::Left { id });
}
