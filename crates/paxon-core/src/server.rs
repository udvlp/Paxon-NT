//! The core's server: clients connect with a WebSocket ([`proto`], directly or through a relay,
//! [`crate::transport`]), each with a thread that reads its
//! commands and one that writes its events; the core runs in its own thread as in the window.
//! One loop in the calling thread passes commands to the core and events to the clients:
//!
//! - an answer (an event with a [`RequestId`]) goes only to the client that asked; the ids of
//!   the clients are mapped to ids of the server, so that two clients may use the same;
//! - console output only to the clients that subscribed to its console
//!   ([`Command::Subscribe`] is the server's, per client; the core sends all);
//! - everything else to every client.
//!
//! A client that does not keep up (its queue full) or is silent for [`SILENCE`] is dropped.
//! An address that failed the handshake [`STRIKES`] times is not let in for a while
//! ([`Times::block`]); this computer's never.
//!
//! A core started by a client for itself ([`Server::ends_alone`]) ends when its last client
//! has gone (or none came), unless it is to go on running.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::dialect::{Current, Dialect};
use config::Config;
use paxcore::{Command, CoreLink, Event, RequestId, Subscription, Waker};
use proto::stream::{self, Accepted, Incoming};
use proto::ws::{self, WsReader};
use proto::{Hello, Key, ToClient, ToCore};

use crate::log;
use crate::network::{Network, Spawn};
use crate::push::Push;
use crate::transport::{Closer, Reader, Transport};

/// A client sends a heartbeat when it had nothing to send for this long; the core as well.
pub const HEARTBEAT: Duration = Duration::from_secs(10);
/// A client silent for this long is dropped.
pub const SILENCE: Duration = Duration::from_secs(30);
/// The time a client has for the handshake.
pub const HANDSHAKE: Duration = Duration::from_secs(10);
/// Failed handshakes of an address after which it is blocked for [`Times::block`].
pub const STRIKES: u32 = 5;
/// How long an address is blocked after its last failure; failures longer ago than this
/// are forgotten.
pub const BLOCK: Duration = Duration::from_secs(60);
/// How long a failed handshake is held before the connection closes (a guesser slowed down).
const FAILED: Duration = Duration::from_secs(1);
/// Handshakes under way at once, in all and from one address; more connections are closed
/// at once (CC-8).
const HANDSHAKES: usize = 64;
const HANDSHAKES_PER_ADDRESS: usize = 8;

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

    /// No deadline from now; reads wait at most `timeout`.
    fn lift(&self, timeout: Duration) {
        self.until.set(None);
        let _ = self.stream.set_read_timeout(Some(timeout));
    }
}

impl Reader for WsReader<Deadline> {
    fn lift(&self, timeout: Duration) {
        self.get_ref().lift(timeout);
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

/// The times of a server ([`Server::with_times`]; the tests take shorter ones).
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub heartbeat: Duration,
    pub silence: Duration,
    pub handshake: Duration,
    pub block: Duration,
    /// The events that may wait for a client (`QUEUE`).
    pub queue: usize,
}

impl Default for Times {
    fn default() -> Self {
        Times {
            heartbeat: HEARTBEAT,
            silence: SILENCE,
            handshake: HANDSHAKE,
            block: BLOCK,
            queue: QUEUE,
        }
    }
}

/// The failed handshakes per address: how many, the last when. This computer is never
/// blocked: its windows, tunnels and clients share the address, and one of them must not
/// lock the others out (CC-22).
#[derive(Default)]
struct Strikes {
    strikes: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl Strikes {
    fn strikes(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, (u32, Instant)>> {
        self.strikes.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether `ip` is blocked now.
    fn blocked(&self, ip: IpAddr, block: Duration) -> bool {
        let mut s = self.strikes();
        s.retain(|_, (_, last)| last.elapsed() < block);
        s.get(&ip).is_some_and(|(n, _)| *n >= STRIKES)
    }

    fn failed(&self, ip: IpAddr, block: Duration) {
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

    fn succeeded(&self, ip: IpAddr) {
        self.strikes().remove(&ip);
    }
}
/// How long a core that ends waits for its writers to send the last events: the program ends
/// after it, and its threads with it.
const LAST_EVENTS: Duration = Duration::from_secs(1);
/// How often the server looks whether the way the core runs has changed (its relay, its
/// address for other computers, the setting that keeps it running): a change of the clients
/// is told at once.
const LOOK: Duration = Duration::from_secs(5);

/// How the core runs ([`Event::CoreState`]), as the clients were told it.
#[derive(PartialEq)]
struct State {
    run: paxcore::CoreRun,
    clients: usize,
    reach: paxcore::Reach,
    relay: Option<paxcore::RelayInfo>,
}

impl State {
    /// The event that tells it, the core up for `up`.
    fn event(&self, up: Duration) -> Event {
        Event::CoreState {
            run: self.run,
            up: up.as_secs(),
            clients: u32::try_from(self.clients).unwrap_or(u32::MAX),
            reach: Some(self.reach.clone()),
            relay: self.relay.clone(),
        }
    }
}

/// When a core without clients ends ([`Server::ends_alone`]).
#[derive(Clone)]
pub struct Alone {
    /// How long the first client may take to come.
    pub first: Duration,
    /// How long the core waits after the last client has gone (one coming back, a window
    /// started again).
    pub linger: Duration,
    /// Whether the core goes on running all the same (a setting, read when it would end).
    pub keep: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Alone {
    /// A core started by the window: the first client within a minute, gone three seconds
    /// after the last.
    pub fn new(keep: Arc<dyn Fn() -> bool + Send + Sync>) -> Alone {
        Alone { first: Duration::from_secs(60), linger: Duration::from_secs(3), keep }
    }
}

/// The events waiting for a client; more and it is dropped (a slow line).
const QUEUE: usize = 4096;

/// How many events to all clients the server keeps for a client that comes back
/// ([`Command::Resume`]). Fewer than a client's queue holds: a client dropped because it did
/// not keep up has missed more, and asks for the state anew (a snapshot) instead.
pub const KEPT: usize = QUEUE / 4;

/// The events kept for clients that come back: those to all clients, with their `seq`.
#[derive(Default)]
struct Kept {
    events: std::collections::VecDeque<(u64, Event)>,
    /// The highest `seq` no longer kept.
    gone: u64,
}

impl Kept {
    fn push(&mut self, seq: u64, e: &Event) {
        if self.events.len() == KEPT
            && let Some((s, _)) = self.events.pop_front()
        {
            self.gone = s;
        }
        self.events.push_back((seq, e.clone()));
    }

    /// The events after `after`, if none of them has gone.
    fn since(&self, after: u64) -> Option<impl Iterator<Item = &(u64, Event)>> {
        (after >= self.gone).then(|| self.events.iter().filter(move |(s, _)| *s > after))
    }
}

/// A number for this run of the core: clients that come back resume only in the same run.
fn new_run() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default();
    (nanos ^ (u64::from(std::process::id()) << 32)) & ((1 << 53) - 1)
}

/// The keys the server lets in, looked up for each connection (so that a key taken back
/// counts at once).
pub type Keys = Arc<dyn Fn(&str) -> Option<Key> + Send + Sync>;

/// What the loop of the server is told.
// (AddPort of the node is the largest, and rare)
#[allow(clippy::large_enum_variant)]
enum Msg {
    /// The core has events.
    Wake,
    Joined {
        id: u64,
        client: Client,
    },
    Command {
        id: u64,
        command: Command,
    },
    Left {
        id: u64,
    },
    /// End the core (from [`ServerHandle::stop`]); `restart`: it comes back, its clients
    /// connect again ([`Event::Stopped`]).
    Stop {
        keep_links: bool,
        restart: bool,
    },
    /// A connection that came another way (a relay session, [`ServerHandle::adopt`]).
    Adopt {
        transport: Transport,
        origin: String,
    },
    /// The answer to a command about files, for the client `id`.
    Answer {
        id: u64,
        event: Event,
    },
    /// The push service no longer knows a device ([`ServerHandle::push_gone`]).
    PushGone {
        token: String,
    },
    /// The sysop `by` of the node has changed devices ([`ServerHandle::devices_changed`]).
    DevicesChanged {
        by: String,
        devices: Vec<(paxcore::PortId, config::DeviceKind)>,
    },
    /// An update request for a window of this computer ([`crate::upgrade::by_window`]):
    /// `reply`, whether one has it.
    UpdateProgram {
        version: String,
        by: String,
        reply: Sender<bool>,
    },
}

struct Client {
    /// The name of its key and where it is (`laptop@192.0.2.1:50000`).
    name: String,
    /// The name of its key.
    key: String,
    /// The computer it runs on, as its Hello names it (may be empty).
    computer: String,
    /// The events and devices beyond the protocol version it knows (K-1).
    knows: paxcore::knows::Knows,
    out: SyncSender<ToClient<Event>>,
    /// To end its reader as well.
    closer: Closer,
    /// Nothing comes here: disconnected once its writer has ended.
    written: Receiver<()>,
    subscription: Subscription,
    /// Whether it gets the events as they come: from its first command, or once a client
    /// that comes back has had what it missed ([`Command::Resume`]); before, they would
    /// come twice and out of order (CC-6).
    live: bool,
}

/// Hands the update request of `by` to a window of this computer that knows
/// [`Event::UpdateProgram`]; whether there was one.
fn to_window(tx: &Sender<Msg>, version: &str, by: &str) -> bool {
    let (reply, taken) = mpsc::channel();
    let asked = Msg::UpdateProgram { version: version.into(), by: by.into(), reply };
    tx.send(asked).is_ok() && taken.recv_timeout(Duration::from_secs(5)) == Ok(true)
}

/// Stops a running server from another thread (a termination signal).
#[derive(Clone)]
pub struct ServerHandle {
    tx: Sender<Msg>,
}

impl ServerHandle {
    /// Ends the core as `Command::Shutdown` does: its clients close.
    pub fn stop(&self, keep_links: bool) {
        let _ = self.tx.send(Msg::Stop { keep_links, restart: false });
    }

    /// Ends the core, keeping its links, to come back (its service manager starts it
    /// again): its clients connect again.
    pub fn restart(&self) {
        let _ = self.tx.send(Msg::Stop { keep_links: true, restart: true });
    }

    /// Serves a connection that came another way (a relay session) as one of the listener:
    /// the handshake with the clients' keys, then the client. `origin` names it in the log
    /// ("relay"); a key guessed wrong does not block an address.
    pub fn adopt(&self, transport: Transport, origin: String) {
        let _ = self.tx.send(Msg::Adopt { transport, origin });
    }

    /// The push service no longer knows the device `token`: no more notifications for it.
    pub fn push_gone(&self, token: String) {
        let _ = self.tx.send(Msg::PushGone { token });
    }

    /// The core runs with these settings of devices, changed by the sysop `by` of its node at
    /// the prompt: they go into the settings file and to the clients.
    pub fn devices_changed(&self, by: &str, devices: Vec<(paxcore::PortId, config::DeviceKind)>) {
        let _ = self.tx.send(Msg::DevicesChanged { by: by.to_string(), devices });
    }
}

/// What a server tells at its end.
pub struct Ended {
    /// The core's last events (the links kept, the station database not saved).
    pub events: Vec<Event>,
    /// The ports of the devices in the order of the device list as a client last told them
    /// ([`Command::DeviceNumbers`]); None: as the core started them.
    pub device_numbers: Option<Vec<Option<paxcore::PortId>>>,
}

/// A server listening, its core not started yet.
pub struct Server {
    listener: TcpListener,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    keys: Keys,
    hello: Hello,
    times: Times,
    alone: Option<Alone>,
    /// The settings file the clients read and change the core's settings in.
    settings: Option<PathBuf>,
    /// A message for the user, told to every client that connects ([`Event::Report`]).
    report: Option<String>,
    /// The file of the clients' keys ([`Command::AddClient`] etc.).
    clients: Option<PathBuf>,
    /// How the core's link to a relay stands (told with [`Event::Clients`]).
    relay: Option<RelayInfoFn>,
    /// Whether a client is connected ([`Server::attended`]).
    attended: Arc<AtomicBool>,
    /// The notifications for clients that are not connected.
    push: Option<Push>,
    /// The listener for other computers (`general.listen`).
    network: Network,
}

/// How the core's link to a relay stands now.
pub type RelayInfoFn = Box<dyn Fn() -> paxcore::RelayInfo + Send>;

impl Server {
    /// Listens on `listener`; `hello` is what the core tells each client of itself.
    pub fn new(listener: TcpListener, keys: Keys, hello: Hello) -> Server {
        let (tx, rx) = mpsc::channel();
        let times = Times::default();
        Server {
            listener,
            tx,
            rx,
            keys,
            hello,
            times,
            alone: None,
            settings: None,
            report: None,
            clients: None,
            attended: Arc::default(),
            relay: None,
            push: None,
            network: Network::default(),
        }
    }

    /// Other computers reach the core as `network` says (besides the listener of
    /// [`Server::new`], at which this computer's windows find it); a window that changes the
    /// setting changes it at once.
    pub fn with_network(self, network: Network) -> Server {
        Server { network, ..self }
    }

    /// The core ends without clients as `alone` says.
    pub fn ends_alone(self, alone: Alone) -> Server {
        Server { alone: Some(alone), ..self }
    }

    /// The clients read and change the core's settings in the settings file `path`
    /// ([`Command::CoreSettings`], [`Command::PutCoreSettings`]).
    pub fn with_settings(self, path: PathBuf) -> Server {
        Server { settings: Some(path), ..self }
    }

    /// The local client manages the keys of the clients in the file `path`
    /// ([`Command::ListClients`], [`Command::AddClient`], [`Command::RemoveClient`]).
    pub fn with_clients(self, path: PathBuf) -> Server {
        Server { clients: Some(path), ..self }
    }

    /// The core has a link to a relay that stands as `info` says.
    pub fn with_relay(self, info: RelayInfoFn) -> Server {
        Server { relay: Some(info), ..self }
    }

    /// Clients that are not connected are notified by `push` ([`Command::SetPush`]).
    pub fn with_push(self, push: Push) -> Server {
        Server { push: Some(push), ..self }
    }

    /// `text` is told to every client that connects ([`Event::Report`]).
    pub fn with_report(self, text: String) -> Server {
        Server { report: Some(text), ..self }
    }

    pub fn with_times(self, times: Times) -> Server {
        Server { times, ..self }
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub fn handle(&self) -> ServerHandle {
        ServerHandle { tx: self.tx.clone() }
    }

    /// Whether a client is connected (a window or the app), as the server keeps it while it
    /// runs: the core greets otherwise without one.
    pub fn attended(&self) -> Arc<AtomicBool> {
        self.attended.clone()
    }

    /// The waker for the core: it wakes the loop of the server.
    pub fn waker(&self) -> Waker {
        let tx = Mutex::new(self.tx.clone());
        Arc::new(move || {
            let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send(Msg::Wake);
        })
    }

    /// Serves the clients of `core` (started with [`Server::waker`]) until it ends.
    pub fn run(self, core: Box<dyn CoreLink>) -> Ended {
        let Server {
            listener,
            tx,
            rx,
            keys,
            hello,
            times,
            alone,
            settings,
            report,
            clients: keys_file,
            attended,
            relay,
            mut push,
            mut network,
        } = self;
        let addr = listener.local_addr().ok();
        let stopping = Arc::new(AtomicBool::new(false));
        let ids = Arc::new(AtomicU64::new(0));
        // each listener in a thread of its own
        let spawn: Spawn = {
            let (tx, stopping, ids) = (tx.clone(), stopping.clone(), ids.clone());
            let (keys, hello) = (keys.clone(), hello.clone());
            Box::new(move |listener, own| {
                let (tx, stopping, ids) = (tx.clone(), stopping.clone(), ids.clone());
                let (keys, hello) = (keys.clone(), hello.clone());
                thread::spawn(move || {
                    listen(listener, tx, keys, hello, times, [&stopping, &own], &ids)
                });
            })
        };
        spawn(listener, Arc::new(AtomicBool::new(false)));
        network.start(&spawn);
        // the commands about files run in a thread of their own, one after the other: a slow
        // disk or a network drive that is gone does not hold the events of all clients (CC-29)
        let files = settings.clone().map(|p| {
            let (files, todo) = mpsc::channel::<(u64, Command)>();
            let tx = tx.clone();
            thread::spawn(move || {
                for (id, command) in todo {
                    if let Some(event) = crate::files::answer(&p, id, &command)
                        && tx.send(Msg::Answer { id, event }).is_err()
                    {
                        break;
                    }
                }
            });
            files
        });
        let mut clients: BTreeMap<u64, Client> = BTreeMap::new();
        // the server's request ids: the client and its own id
        let mut asked: HashMap<RequestId, (u64, RequestId)> = HashMap::new();
        let mut next_request = 0u32;
        let mut seq = 0u64;
        let mut device_numbers = None;
        // this run of the core, and the events kept for clients that come back
        let run = new_run();
        let mut kept = Kept::default();
        // who changed the core's settings last (told when a change is refused)
        let mut changed_by = None::<String>;
        // the revision of the settings last written as a window sent them, and of the file
        // then: its next change may be made from either (a window that knows other fields
        // than the core reads them otherwise, CC-18)
        let mut accepted = None::<(u64, u64)>;
        // the channels each client keeps for its connect dialog: given free when it goes
        let mut reserved: HashMap<u64, BTreeSet<paxcore::ChannelNo>> = HashMap::new();
        // since when the core has had no client, and how long it waits then
        let mut empty = Some((Instant::now(), alone.as_ref().map(|a| a.first)));
        // whether the core comes back: its clients connect again
        let mut restart = false;
        // a client asked it to go on running once it is alone (`Command::KeepRunning`)
        let mut keep_once = false;
        // how the core runs, as the clients were told it last, and when to look again
        let started = Instant::now();
        let mut told = None::<State>;
        let mut look = Instant::now();
        let last = loop {
            attended.store(!clients.is_empty(), Ordering::Relaxed);
            if Instant::now() >= look || told.as_ref().is_none_or(|t| t.clients != clients.len()) {
                let run = if crate::upgrade::as_service() {
                    paxcore::CoreRun::Service
                } else if alone.as_ref().is_none_or(|a| keep_once || (a.keep)()) {
                    paxcore::CoreRun::Background
                } else {
                    paxcore::CoreRun::Window
                };
                let now = State {
                    run,
                    clients: clients.len(),
                    reach: network.reach(),
                    relay: relay.as_ref().map(|f| f()).filter(|r| !r.url.is_empty()),
                };
                if told.as_ref() != Some(&now) {
                    let event = now.event(started.elapsed());
                    for c in clients.values() {
                        let _ = c.out.try_send(ToClient::Event { seq: 0, event: event.clone() });
                    }
                    told = Some(now);
                }
                look = Instant::now() + LOOK;
            }
            // the last client gone (left or dropped)
            if clients.is_empty() && empty.is_none() {
                empty = Some((Instant::now(), alone.as_ref().map(|a| a.linger)));
            }
            // waited for: the end of a core alone, another try at the address for other
            // computers
            let ending = match (&alone, empty) {
                (Some(_), Some((since, Some(wait)))) => Some(since + wait),
                _ => None,
            };
            // (texts for clients that are not connected)
            if let Some(p) = &mut push {
                p.tick(Instant::now());
            }
            let texts = push.as_ref().and_then(Push::due);
            let until = [ending, network.again(), texts, Some(look)].into_iter().flatten().min();
            let msg = match until {
                Some(until) => {
                    match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                        Ok(m) => Ok(m),
                        Err(RecvTimeoutError::Timeout) => {
                            network.retry(&spawn);
                            if let (Some(a), Some((since, Some(_)))) = (&alone, empty)
                                && ending.is_some_and(|t| Instant::now() >= t)
                            {
                                if std::mem::take(&mut keep_once) || (a.keep)() {
                                    // asked again only when a client has come and gone
                                    empty = Some((since, None));
                                } else {
                                    log::info("no client: the core ends");
                                    break core.shutdown(true);
                                }
                            }
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => Err(()),
                    }
                }
                None => rx.recv().map_err(|_| ()),
            };
            let Ok(msg) = msg else {
                break core.shutdown(true);
            };
            // a command makes its client live; one that comes back is so after its resume
            if let Msg::Command { id, command } = &msg
                && !matches!(
                    command,
                    Command::Subscribe { .. } | Command::Resume { .. } | Command::SetPush { .. }
                )
                && let Some(c) = clients.get_mut(id)
            {
                c.live = true;
            }
            match msg {
                Msg::Wake => {}
                Msg::Joined { id, client } => {
                    log::info(format_args!("client \"{}\" connected", client.name));
                    // when it connected last, for the list of the clients
                    if let Some(p) = &keys_file
                        && client.key != crate::clients::LOCAL
                        && let Err(e) = crate::clients::seen(p, &client.key)
                    {
                        log::error(format_args!("{}: {e}", p.display()));
                    }
                    let _ = client
                        .out
                        .try_send(ToClient::Event { seq: 0, event: Event::Session { run } });
                    // every window hears it, not only the first (K-19)
                    if let Some(text) = report.clone() {
                        let event = ToClient::Event { seq: 0, event: Event::Report { text } };
                        let _ = client.out.try_send(event);
                    }
                    if let Some(p) = &mut push {
                        p.connected(&client.key);
                    }
                    clients.insert(id, client);
                    empty = None;
                    continue;
                }
                Msg::Left { id } => {
                    if let Some(c) = clients.remove(&id) {
                        log::info(format_args!("client \"{}\" disconnected", c.name));
                        c.closer.shutdown(Shutdown::Both);
                    }
                    asked.retain(|_, (client, _)| *client != id);
                    for channel in reserved.remove(&id).unwrap_or_default() {
                        if !core.send(Command::Reserve { channel, reserved: false }) {
                            break;
                        }
                    }
                    continue;
                }
                Msg::Command { id, command: Command::SetPush { push: target } } => {
                    if let (Some(p), Some(c)) = (&mut push, clients.get(&id)) {
                        p.set(&c.key, target);
                    }
                    continue;
                }
                Msg::PushGone { token } => {
                    if let Some(p) = &mut push {
                        p.gone(&token);
                    }
                    continue;
                }
                Msg::DevicesChanged { by, devices } => {
                    let Some(p) = settings.as_deref() else { continue };
                    match write_devices(p, devices, device_numbers.as_deref()) {
                        Ok(settings) => {
                            changed_by = Some(by);
                            accepted = None;
                            let e = Event::CoreSettingsChanged {
                                settings,
                                device_numbers: device_numbers.clone(),
                            };
                            // (no client has the number 0: all are told)
                            tell_others(e, 0, &mut clients, &mut seq, &mut kept);
                        }
                        Err(e) => log::error(format_args!("settings not written: {e}")),
                    }
                    continue;
                }
                Msg::UpdateProgram { version, by, reply } => {
                    let event = Event::UpdateProgram { version, by };
                    let window = clients
                        .values()
                        .find(|c| c.key == crate::clients::LOCAL && event.known_by(&c.knows));
                    let sent = window.is_some_and(|c| {
                        c.out.try_send(ToClient::Event { seq: 0, event: event.clone() }).is_ok()
                    });
                    let _ = reply.send(sent);
                    continue;
                }
                Msg::Stop { keep_links, restart: again } => {
                    restart = again;
                    break core.shutdown(keep_links);
                }
                Msg::Adopt { transport, origin } => {
                    let id = ids.fetch_add(1, Ordering::SeqCst) + 1;
                    let (tx, keys, hello) = (tx.clone(), keys.clone(), hello.clone());
                    thread::spawn(move || {
                        let none = Strikes::default();
                        // not with the local key (nor the emergency brake): only clients' keys
                        let way = Way {
                            address: None,
                            peer: origin.clone(),
                            local: false,
                            strikes: &none,
                            handshake: None,
                        };
                        if let Err(e) = serve_client(id, transport, way, &tx, &keys, &hello, times)
                        {
                            log::notice(format_args!("connection from {origin} refused: {e}"));
                        }
                    });
                    continue;
                }
                // a client come back: what it has missed, if it is all still there
                Msg::Command { id, command: Command::Resume { run: theirs, after } } => {
                    let Some(c) = clients.get_mut(&id) else { continue };
                    c.live = true;
                    let since = kept.since(after).filter(|_| theirs == run);
                    let complete = since.is_some();
                    let mut full = false;
                    for (s, e) in since.into_iter().flatten() {
                        if c.subscription.wants(e) {
                            let m = ToClient::Event { seq: *s, event: e.clone() };
                            full |= c.out.try_send(m).is_err();
                        }
                    }
                    let m = ToClient::Event { seq, event: Event::Resumed { complete } };
                    full |= c.out.try_send(m).is_err();
                    log::info(format_args!(
                        "client \"{}\" resumed after {after}{}",
                        c.name,
                        if complete { "" } else { ": not all kept" }
                    ));
                    if full && let Some(c) = clients.remove(&id) {
                        log::info(format_args!(
                            "client \"{}\" dropped: it does not keep up",
                            c.name
                        ));
                        c.closer.shutdown(Shutdown::Both);
                    }
                    continue;
                }
                // the keys of the clients: answered to the asker only; a client whose key is
                // taken back or made anew goes at once (CC-28)
                Msg::Command {
                    id,
                    command:
                        command @ (Command::ListClients { .. }
                        | Command::AddClient { .. }
                        | Command::RemoveClient { .. }),
                } => {
                    let Some(c) = clients.get(&id) else { continue };
                    let answer = match &keys_file {
                        Some(p) => crate::clients::manage(p, &c.key, &command),
                        None => None,
                    };
                    let mut answer = answer.unwrap_or_else(|| Event::Clients {
                        request: command.clone().request_mut().copied().unwrap_or_default(),
                        clients: vec![],
                        key: None,
                        error: "no keys here".into(),
                        relay: None,
                        reach: None,
                    });
                    if let Event::Clients { relay: r, reach, clients: listed, .. } = &mut answer {
                        *r = relay.as_ref().map(|f| f());
                        *reach = Some(network.reach());
                        for l in listed {
                            l.connected = clients
                                .values()
                                .any(|c| crate::clients::same_name(&c.key, &l.name));
                        }
                    }
                    if let (
                        Command::RemoveClient { name, .. } | Command::AddClient { name, .. },
                        Event::Clients { error, .. },
                    ) = (&command, &answer)
                        && error.is_empty()
                    {
                        log::info(format_args!("key of client \"{name}\" taken back"));
                        if let Some(p) = &mut push {
                            p.forget(name);
                        }
                        // (the asker gets its answer)
                        let gone: Vec<u64> = clients
                            .iter()
                            .filter(|(k, g)| crate::clients::same_name(&g.key, name) && **k != id)
                            .map(|(k, _)| *k)
                            .collect();
                        for g in gone.iter().filter_map(|k| clients.remove(k)) {
                            g.closer.shutdown(Shutdown::Both);
                        }
                    }
                    tell_one(answer, id, &mut clients, &mut seq);
                    continue;
                }
                Msg::Command { id, command: Command::Subscribe { channels, monitor } } => {
                    if let Some(c) = clients.get_mut(&id) {
                        c.subscription = Subscription { channels, monitor };
                    }
                    continue;
                }
                // files on the core's computer: answered to the asker alone
                Msg::Command {
                    id,
                    command:
                        command @ (Command::Upload { .. }
                        | Command::ListFolder { .. }
                        | Command::Download { .. }),
                } => {
                    if let Some(files) = &files {
                        let _ = files.send((id, command));
                    }
                    continue;
                }
                Msg::Answer { id, event } => {
                    tell_one(event, id, &mut clients, &mut seq);
                    continue;
                }
                Msg::Command { command: Command::Shutdown { keep_links }, .. } => {
                    break core.shutdown(keep_links);
                }
                Msg::Command { command: Command::KeepRunning {}, .. } => {
                    log::info("asked to go on running without clients this time");
                    keep_once = true;
                    continue;
                }
                Msg::Command { id, command: Command::CoreSettings { request } } => {
                    let text = match settings.as_deref().map(read_settings) {
                        Some(Ok(text)) => text,
                        Some(Err(e)) => {
                            log::error(format_args!("settings not read: {e}"));
                            String::new()
                        }
                        None => String::new(),
                    };
                    next_request = next_request.wrapping_add(1);
                    asked.insert(RequestId(next_request), (id, request));
                    let e = Event::CoreSettings {
                        request: RequestId(next_request),
                        settings: text,
                        device_numbers: device_numbers.clone(),
                        folders: settings
                            .as_deref()
                            .map(|p| crate::ext::default_folders(p.parent())),
                    };
                    pass_on(e, &mut clients, &mut asked, &mut seq, &mut kept);
                    continue;
                }
                Msg::Command { id, command: Command::PutCoreSettings { settings: text, base } } => {
                    if let Some(p) = settings.as_deref() {
                        let who = clients.get(&id).map(|c| c.name.clone()).unwrap_or_default();
                        let knows = clients.get(&id).map(|c| c.knows.clone()).unwrap_or_default();
                        // made from settings that have changed since, or from none though the
                        // file has some (a window that did not get them, CC-3): refused
                        let now = read_settings(p).ok();
                        let current = |base: u64, now: &str| {
                            // (the client has them as it was told them, `crate::hidden`)
                            config::revision(&crate::hidden::shown(now, &knows)) == base
                                || accepted == Some((base, config::revision(now)))
                        };
                        if let Some(now) = &now
                            && !base.is_some_and(|b| current(b, now))
                        {
                            let by = changed_by.clone().unwrap_or_else(|| {
                                p.file_name().unwrap_or_default().to_string_lossy().into_owned()
                            });
                            log::info(format_args!(
                                "settings of \"{who}\" refused: changed meanwhile by \"{by}\""
                            ));
                            let e = Event::CoreSettingsRefused {
                                by,
                                settings: now.clone(),
                                device_numbers: device_numbers.clone(),
                            };
                            tell_one(e, id, &mut clients, &mut seq);
                            continue;
                        }
                        // (the revision the client goes on from is that of its own text)
                        let theirs = config::revision(&text);
                        let text = match &now {
                            Some(now) => crate::hidden::settings_back(now, text, &knows),
                            None => text,
                        };
                        match write_settings(p, &text) {
                            Ok(true) => {
                                log::info(format_args!("settings changed by \"{who}\""));
                                changed_by = Some(who);
                                accepted =
                                    read_settings(p).ok().map(|n| (theirs, config::revision(&n)));
                                // the other windows take them over
                                if let Ok(settings) = read_settings(p) {
                                    let e = Event::CoreSettingsChanged {
                                        settings,
                                        device_numbers: device_numbers.clone(),
                                    };
                                    tell_others(e, id, &mut clients, &mut seq, &mut kept);
                                }
                                if let Ok(c) = Config::load_core_tolerant(p) {
                                    let numbers = device_numbers.as_deref();
                                    core.devices_written(by_port(&c.value.devices, numbers));
                                    // the texts to stations in the language now set
                                    if let Some(l) =
                                        i18n::Language::from_code(&c.value.general.language)
                                    {
                                        i18n::set_language(l);
                                    }
                                    // other computers reach it at the address now set
                                    network.set(listen_address(&c.value.general.listen), &spawn);
                                }
                            }
                            Ok(false) => {}
                            Err(e) => log::error(format_args!("settings not written: {e}")),
                        }
                    }
                    continue;
                }
                Msg::Command { id, mut command } => {
                    // from a window that was not told all devices (`crate::hidden`)
                    if let Command::AddPort { device, .. } = &mut command
                        && let Some(c) = clients.get(&id)
                        && !crate::hidden::device_settings_known(&c.knows)
                        && let Some(p) = settings.as_deref()
                        && let Ok(now) = Config::load_core_tolerant(p)
                    {
                        let now = &now.value;
                        crate::hidden::device_settings_back(now, device, &mut vec![], &c.knows);
                    }
                    if let Command::Settings { settings: theirs } = &mut command
                        && let Some(c) = clients.get(&id)
                        && !c.knows.contains(paxcore::knows::MONITOR_FILTER)
                        && let Some(now) = settings.as_deref().and_then(|p| read_settings(p).ok())
                    {
                        crate::hidden::filter_back(&now, theirs, &c.knows);
                    }
                    if matches!(command, Command::DeviceNumbers { .. } | Command::Settings { .. })
                        && let Some(c) = clients.get(&id)
                        && !crate::hidden::knows_all(&c.knows)
                        && let Some(now) = settings.as_deref().and_then(|p| read_settings(p).ok())
                    {
                        match &mut command {
                            Command::DeviceNumbers { numbers } => {
                                let theirs = std::mem::take(numbers);
                                *numbers = crate::hidden::numbers_back(
                                    &now,
                                    &device_numbers,
                                    theirs,
                                    &c.knows,
                                );
                            }
                            Command::Settings { settings } if settings.ui_port.is_none() => {
                                settings.ui_port =
                                    crate::hidden::ui_port(&now, &device_numbers, &c.knows);
                            }
                            _ => {}
                        }
                    }
                    match &command {
                        Command::DeviceNumbers { numbers } => {
                            device_numbers = Some(numbers.clone())
                        }
                        // (what the core runs with from now on; the file is written on
                        // `PutCoreSettings`)
                        Command::Settings { settings: s } => log::info(format_args!(
                            "settings of \"{}\" taken: {} channels, {} lines",
                            clients.get(&id).map(|c| c.name.as_str()).unwrap_or_default(),
                            s.channels,
                            s.console_rows
                        )),
                        Command::Reserve { channel, reserved: true } => {
                            reserved.entry(id).or_default().insert(*channel);
                        }
                        Command::Reserve { channel, reserved: false } => {
                            for kept in reserved.values_mut() {
                                kept.remove(channel);
                            }
                        }
                        _ => {}
                    }
                    // the other windows hear who sent before the echo comes (K-14)
                    let sent_in = match &command {
                        Command::SendText { channel, .. } => Some(*channel),
                        Command::SendTextBlock { channel, .. }
                        | Command::SendTextKey { channel, .. }
                        | Command::SendCommand { channel, .. } => Some((*channel).into()),
                        _ => None,
                    };
                    if let Some(channel) = sent_in.filter(|_| clients.len() > 1) {
                        let by = clients.get(&id).map(|c| {
                            if c.computer.is_empty() { c.key.clone() } else { c.computer.clone() }
                        });
                        if let Some(by) = by {
                            let e = Event::SentBy { channel, by };
                            tell_others(e, id, &mut clients, &mut seq, &mut kept);
                        }
                    }
                    if let Some(r) = command.request_mut() {
                        next_request = next_request.wrapping_add(1);
                        asked.insert(RequestId(next_request), (id, *r));
                        *r = RequestId(next_request);
                    }
                    if !core.send(command) {
                        break core.shutdown(true);
                    }
                    continue;
                }
            }
            let mut ended = false;
            for e in core.take_events() {
                ended |= matches!(e, Event::Stopped { .. });
                if let Some(p) = &mut push {
                    let here = |key: &str| {
                        clients.values().any(|c| crate::clients::same_name(&c.key, key))
                    };
                    p.take(&e, here, Instant::now());
                }
                pass_on(e, &mut clients, &mut asked, &mut seq, &mut kept);
            }
            if ended {
                break Vec::new();
            }
        };
        let mut rest = Vec::new();
        for mut e in last {
            if let Event::Stopped { restart: r } = &mut e {
                *r = restart;
            }
            rest.push(e.clone());
            pass_on(e, &mut clients, &mut asked, &mut seq, &mut kept);
        }
        // the writers send what is queued, then end with their senders
        let mut writers = Vec::new();
        for (_, c) in std::mem::take(&mut clients) {
            drop(c.out);
            c.closer.shutdown(Shutdown::Read);
            writers.push(c.written);
        }
        stopping.store(true, Ordering::SeqCst);
        network.stop();
        if let Some(a) = addr {
            // wakes the listener to see it should end
            let _ = TcpStream::connect_timeout(&a, Duration::from_secs(1));
        }
        // the program ends next: the clients would not hear of the end otherwise
        let until = Instant::now() + LAST_EVENTS;
        for w in writers {
            let _ = w.recv_timeout(until.saturating_duration_since(Instant::now()));
        }
        Ended { events: rest, device_numbers }
    }
}

/// Whether a connection from `peer`, reached at `here`, comes from this computer, so that it
/// may use the local key (and pull the emergency brake) and is never blocked: over loopback,
/// or from the address it reached. A core listening on an address of the network
/// (`--listen 192.168.0.34:8888`) is reached from that address by the windows of its own
/// computer; another computer cannot send from it (the system drops such packets).
fn from_this_computer(peer: Option<SocketAddr>, here: Option<SocketAddr>) -> bool {
    let Some(peer) = peer.map(|a| a.ip().to_canonical()) else { return false };
    peer.is_loopback() || here.is_some_and(|h| h.ip().to_canonical() == peer)
}

/// The core's settings in the settings file `path` (as far as they can be read).
fn read_settings(path: &Path) -> Result<String, String> {
    let c = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    c.value.settings_toml().map_err(|e| e.to_string())
}

/// The core's settings `text` into the settings file `path`; the run state there stays.
/// True: they have changed.
fn write_settings(path: &Path, text: &str) -> Result<bool, String> {
    let fail = |e: config::Error| format!("{}: {e}", path.display());
    let now = Config::load_core_tolerant(path).map_err(fail)?;
    if now.newer.is_some() {
        return Err(format!("{}: written by a newer Paxon", path.display()));
    }
    let changed = now.value.settings_toml().map_err(fail)? != text;
    let new = now.value.with_core_settings(text).map_err(fail)?;
    // (written also unchanged: a file of before is split then)
    new.value.save_core(path).map_err(fail)?;
    Ok(changed)
}

/// The devices of the settings with their ports; `numbers`: the port of each (None: its place).
fn by_port(
    devices: &[config::Device],
    numbers: Option<&[Option<paxcore::PortId>]>,
) -> Vec<(paxcore::PortId, config::DeviceKind)> {
    let port = |i: usize| match numbers {
        Some(n) => n.get(i).copied().flatten(),
        None => Some(paxcore::PortId(i as u32)),
    };
    let devices = devices.iter().enumerate();
    devices.filter_map(|(i, d)| Some((port(i)?, d.kind.clone()))).collect()
}

/// Devices with other settings into the settings file `path`, by their ports; `numbers`: the
/// port of each device there (None: its place). The settings as they are then.
fn write_devices(
    path: &Path,
    devices: Vec<(paxcore::PortId, config::DeviceKind)>,
    numbers: Option<&[Option<paxcore::PortId>]>,
) -> Result<String, String> {
    let now = Config::load_core_tolerant(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut new = now.value;
    for (port, kind) in devices {
        let i = match numbers {
            Some(n) => n.iter().position(|p| *p == Some(port)),
            None => Some(port.0 as usize),
        };
        let device = i.and_then(|i| new.devices.get_mut(i));
        // (the list may have changed since: only a device of the same kind)
        let same = |d: &&mut config::Device| {
            std::mem::discriminant(&d.kind) == std::mem::discriminant(&kind)
        };
        match device.filter(same) {
            Some(d) => d.kind = kind,
            None => return Err(format!("no such device: {}", port.0)),
        }
    }
    let text = new.settings_toml().map_err(|e| e.to_string())?;
    write_settings(path, &text)?;
    read_settings(path)
}

/// Gives `e` to the client `id` alone.
fn tell_one(e: Event, id: u64, clients: &mut BTreeMap<u64, Client>, seq: &mut u64) {
    *seq += 1;
    let full = clients
        .get(&id)
        .is_some_and(|c| c.out.try_send(ToClient::Event { seq: *seq, event: e }).is_err());
    if full && let Some(c) = clients.remove(&id) {
        log::info(format_args!("client \"{}\" dropped: it does not keep up", c.name));
        c.closer.shutdown(Shutdown::Both);
    }
}

/// Gives `e` to every client but `id`; a client that does not keep up is dropped.
fn tell_others(
    e: Event,
    id: u64,
    clients: &mut BTreeMap<u64, Client>,
    seq: &mut u64,
    kept: &mut Kept,
) {
    *seq += 1;
    kept.push(*seq, &e);
    let mut slow = Vec::new();
    for (&other, c) in clients.iter().filter(|(other, c)| **other != id && c.live) {
        if c.out.try_send(ToClient::Event { seq: *seq, event: e.clone() }).is_err() {
            slow.push(other);
        }
    }
    for other in slow {
        if let Some(c) = clients.remove(&other) {
            log::info(format_args!("client \"{}\" dropped: it does not keep up", c.name));
            c.closer.shutdown(Shutdown::Both);
        }
    }
}

/// Gives `e` to the clients it is for; a client that does not keep up is dropped.
fn pass_on(
    mut e: Event,
    clients: &mut BTreeMap<u64, Client>,
    asked: &mut HashMap<RequestId, (u64, RequestId)>,
    seq: &mut u64,
    kept: &mut Kept,
) {
    *seq += 1;
    let only = match e.request_mut() {
        Some(r) => match asked.remove(r) {
            Some((client, theirs)) => {
                *r = theirs;
                Some(client)
            }
            // asked by a client that has gone
            None => return,
        },
        None => None,
    };
    // kept for clients that come back: what goes to all
    if only.is_none() {
        kept.push(*seq, &e);
    }
    let mut slow = Vec::new();
    for (id, c) in clients.iter() {
        // (the end goes to all)
        let waits = !c.live && !matches!(e, Event::Stopped { .. });
        if only.is_some_and(|o| o != *id) || (only.is_none() && waits) || !c.subscription.wants(&e)
        {
            continue;
        }
        match c.out.try_send(ToClient::Event { seq: *seq, event: e.clone() }) {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => slow.push(*id),
        }
    }
    for id in slow {
        if let Some(c) = clients.remove(&id) {
            log::info(format_args!("client \"{}\" dropped: it does not keep up", c.name));
            c.closer.shutdown(Shutdown::Both);
        }
    }
}

/// Where the core listens for other computers by the setting `general.listen` (empty: none;
/// port 7040 when it names none).
pub fn listen_address(setting: &str) -> String {
    let s = setting.trim();
    if s.is_empty() { String::new() } else { proto::with_port(s) }
}

/// Accepts clients until one of `stopping` is set (the core ends, the listener is changed).
fn listen(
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
    // the local key only from this computer (it manages the clients' keys, CC-9), not through
    // a proxy on it
    let local = here && !request.forwarded;
    let transport =
        Transport { reader: Box::new(reader), writer: Box::new(writer), closer: Arc::new(stream) };
    let way = Way { address, peer: peer.clone(), local, strikes, handshake: Some(handshake) };
    if let Err(e) = serve_client(id, transport, way, tx, keys, hello, times) {
        refused(&e);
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
    let accepted = stream::accept(
        reader,
        writer,
        |name| if name == crate::clients::LOCAL && !local { None } else { keys(name) },
        hello,
        PREV,
    );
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
            if crate::upgrade::by_window(&request.version) && to_window(tx, &request.version, &by) {
                log::info(format_args!(
                    "{by} asks to update to {}: the window of this computer does",
                    request.version
                ));
                let _ = request.answer(proto::upgrade::Answer::Started, "");
                return Ok(());
            }
            let stop = tx.clone();
            let (answer, reason) = crate::upgrade::start(&request.version, &by, move || {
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
    // each client in the messages of its protocol version (K-2)
    match connected.version {
        proto::VERSION => session::<Current>(id, connected, key_name, &peer, closer, tx, times),
        // (raising proto::VERSION: here the arm of `crate::dialect::prev`, see there)
        #[cfg(test)]
        tests::OLD => session::<tests::Old>(id, connected, key_name, &peer, closer, tx, times),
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
    key_name: String,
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
        computer: connected.hello.name.clone(),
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
            match sender.send(&m) {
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
        match receiver.receive::<ToCore<D::Command>>() {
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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use paxcore::{CoreHandle, Settings};
    use proto::ws::WsWriter;
    use serde::{Deserialize, Serialize};

    use super::*;
    use paxcore::testing::ch;

    /// A WebSocket to the server at `addr`: the socket, its reader and its writer.
    fn ws(addr: SocketAddr) -> (TcpStream, WsReader<TcpStream>, WsWriter<TcpStream>) {
        let (s, r, w) = proto::ws::dial(&addr.to_string(), Duration::from_secs(5)).unwrap();
        let _ = r.get_ref().set_read_timeout(None);
        (s, r, w)
    }

    /// The events kept for clients that come back: those after a `seq`, as long as none of
    /// them has gone.
    #[test]
    fn kept_events_resume_only_while_none_is_gone() {
        let mut k = Kept::default();
        for s in 1..=KEPT as u64 {
            k.push(s, &Event::Stopped { restart: false });
        }
        assert_eq!(k.since(0).unwrap().count(), KEPT);
        assert_eq!(
            k.since(KEPT as u64 - 2).unwrap().map(|(s, _)| *s).collect::<Vec<_>>(),
            [KEPT as u64 - 1, KEPT as u64]
        );
        k.push(KEPT as u64 + 1, &Event::Stopped { restart: false });
        assert!(k.since(0).is_none(), "the first is gone");
        assert_eq!(k.since(1).unwrap().count(), KEPT);
    }

    /// A client quiet for longer than the handshake may take stays connected; one quiet for
    /// longer than the silence is dropped.
    #[test]
    fn a_quiet_client_stays_until_its_silence_is_too_long() {
        let times = Times {
            heartbeat: Duration::from_secs(60),
            silence: Duration::from_millis(2500),
            handshake: Duration::from_millis(500),
            block: BLOCK,
            queue: QUEUE,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([5; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default()).with_times(times);
        let handle = server.handle();
        let attended = server.attended();
        assert!(!attended.load(Ordering::Relaxed));
        let waker = server.waker();
        let ext = Arc::new(paxcore::NoExtensions);
        let devices = Arc::new(paxcore::NoDevices);
        let core =
            Box::new(CoreHandle::spawn(Settings::default(), ext, devices, Some(waker), None));
        let run = thread::spawn(move || server.run(core));
        let (_s, r, w) = ws(addr);
        let c =
            stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default()).unwrap();
        let (mut sender, mut receiver) = (c.sender, c.receiver);
        thread::sleep(Duration::from_millis(1200));
        sender
            .send(&ToCore::Command { command: Command::Snapshot { request: RequestId(7) } })
            .unwrap();
        let got = loop {
            let m = receiver.receive::<ToClient<Event>>().expect("still connected");
            if let ToClient::Event { event: Event::Snapshot { request, .. }, .. } = m {
                break request;
            }
        };
        assert_eq!(got, RequestId(7));
        assert!(attended.load(Ordering::Relaxed));
        // now silent for longer than the silence
        let begun = Instant::now();
        let ended = loop {
            match receiver.receive::<ToClient<Event>>() {
                Err(_) => break begun.elapsed(),
                Ok(_) => assert!(begun.elapsed() < Duration::from_secs(10)),
            }
        };
        assert!(ended >= Duration::from_millis(2000), "{ended:?}");
        while attended.load(Ordering::Relaxed) {
            assert!(begun.elapsed() < Duration::from_secs(10));
            thread::sleep(Duration::from_millis(10));
        }
        handle.stop(false);
        run.join().unwrap();
    }

    /// A writer that takes its time for each message, and tells when it has closed.
    struct Slow {
        writer: WsWriter<TcpStream>,
        closed: Arc<AtomicBool>,
    }

    impl proto::wire::WriteMessage for Slow {
        fn write_message(&mut self, message: &[u8]) -> Result<(), proto::Error> {
            thread::sleep(Duration::from_millis(100));
            self.writer.write_message(message)
        }

        fn close(&mut self) {
            self.writer.close();
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    /// The server ends only once its writers have sent the last events: the program ends right
    /// after it, and a client whose writer is slow would not hear that the core has ended.
    #[test]
    fn the_last_events_are_sent_before_the_server_ends() {
        let key = Key::from_bytes([6; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let waker = server.waker();
        let ext = Arc::new(paxcore::NoExtensions);
        let devices = Arc::new(paxcore::NoDevices);
        let core =
            Box::new(CoreHandle::spawn(Settings::default(), ext, devices, Some(waker), None));
        let run = thread::spawn(move || server.run(core));
        // a connection that came another way, its writer slow
        let way = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = way.local_addr().unwrap();
        let closed = Arc::new(AtomicBool::new(false));
        let slow = closed.clone();
        let adopting = thread::spawn(move || {
            let (s, _) = way.accept().unwrap();
            let (r, w) = (s.try_clone().unwrap(), s.try_clone().unwrap());
            let (reader, writer, _) = ws::server(r, w, |_| Ok(())).unwrap();
            let writer = Box::new(Slow { writer, closed: slow });
            let transport = Transport { reader: Box::new(reader), writer, closer: Arc::new(s) };
            handle.adopt(transport, "test".into());
            handle
        });
        let (_s, r, w) = ws(addr);
        let handle = adopting.join().unwrap();
        let c =
            stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default()).unwrap();
        let (mut sender, mut receiver) = (c.sender, c.receiver);
        sender
            .send(&ToCore::Command { command: Command::Snapshot { request: RequestId(7) } })
            .unwrap();
        loop {
            let m = receiver.receive::<ToClient<Event>>().unwrap();
            if matches!(m, ToClient::Event { event: Event::Snapshot { .. }, .. }) {
                break;
            }
        }
        handle.stop(false);
        run.join().unwrap();
        assert!(closed.load(Ordering::SeqCst), "the server ended before its writer");
        loop {
            let m = receiver.receive::<ToClient<Event>>().expect("told of the end");
            if matches!(m, ToClient::Event { event: Event::Stopped { .. }, .. }) {
                break;
            }
        }
    }

    /// A peer that sends a byte now and then is cut off at the end of the handshake's time;
    /// one that claims a key name of megabytes at once; not more than a few handshakes of one
    /// address are served at once (CC-8).
    #[test]
    fn a_handshake_is_short_in_time_and_bytes() {
        use std::io::{Read as _, Write as _};
        let times = Times { handshake: Duration::from_millis(600), ..Times::default() };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let k = Key::from_bytes([9; 32]);
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default()).with_times(times);
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let prelude = proto::Prelude::new(proto::Role::Desktop).to_bytes();
        let closed = |s: &mut TcpStream| {
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut buf = [0; 64];
            loop {
                match s.read(&mut buf) {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {}
                }
            }
        };
        // a trickle: closed after the handshake's time, though each byte came in time
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(&prelude).unwrap();
        let begun = Instant::now();
        let trickle = {
            let mut s = s.try_clone().unwrap();
            thread::spawn(move || {
                for _ in 0..20 {
                    thread::sleep(Duration::from_millis(200));
                    if s.write_all(&[0]).is_err() {
                        break;
                    }
                }
            })
        };
        closed(&mut s);
        assert!(begun.elapsed() < Duration::from_secs(3), "{:?}", begun.elapsed());
        trickle.join().unwrap();
        // a key name of 16 MiB: refused at its length
        let (mut s, _r, mut w) = ws(addr);
        proto::wire::WriteMessage::write_message(&mut w, &prelude).unwrap();
        let mut big = vec![0x82, 0x80 | 127];
        big.extend_from_slice(&0x00FF_FFFFu64.to_be_bytes());
        big.extend_from_slice(&[1, 2, 3, 4]);
        s.write_all(&big).unwrap();
        let begun = Instant::now();
        closed(&mut s);
        assert!(begun.elapsed() < Duration::from_millis(1500 + 500));
        // a few handshakes of one address at once; the next is closed at once
        thread::sleep(Duration::from_millis(1200));
        let waiting: Vec<TcpStream> =
            (0..HANDSHAKES_PER_ADDRESS).map(|_| TcpStream::connect(addr).unwrap()).collect();
        thread::sleep(Duration::from_millis(100));
        let mut extra = TcpStream::connect(addr).unwrap();
        let begun = Instant::now();
        closed(&mut extra);
        assert!(begun.elapsed() < Duration::from_millis(400), "{:?}", begun.elapsed());
        drop(waiting);
        handle.stop(false);
        run.join().unwrap();
    }

    /// A client that comes back gets what it missed once, in order, and only then the
    /// events as they come (CC-6).
    #[test]
    fn a_resumed_client_gets_each_event_once_in_order() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([10; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let waker = server.waker();
        let events = Arc::new(Mutex::new(Vec::new()));
        let serving = {
            let core = Box::new(Flood(events.clone()));
            thread::spawn(move || server.run(core))
        };
        let join = || {
            let (_s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default())
                .unwrap();
            let (sender, mut receiver) = (c.sender, c.receiver);
            let Ok(ToClient::Event { event: Event::Session { run }, .. }) = receiver.receive()
            else {
                panic!("no session")
            };
            (sender, receiver, run)
        };
        let say = |n: usize| {
            events.lock().unwrap().push(Event::Message { text: n.to_string() });
            waker();
        };
        let message = |m: ToClient<Event>| match m {
            ToClient::Event { seq, event: Event::Message { text } } => Some((seq, text)),
            _ => None,
        };
        let (mut first, mut got, run_id) = join();
        first
            .send(&ToCore::Command { command: Command::Snapshot { request: RequestId(1) } })
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        for n in 1..=3 {
            say(n);
        }
        let seqs: Vec<u64> = (0..3).map(|_| message(got.receive().unwrap()).unwrap().0).collect();
        // the one coming back: what comes before its resume waits for it
        let (mut back, mut receiver, run) = join();
        assert_eq!(run, run_id);
        say(4);
        thread::sleep(Duration::from_millis(200));
        let after = seqs[0];
        back.send(&ToCore::Command {
            command: Command::Subscribe { channels: None, monitor: false },
        })
        .unwrap();
        back.send(&ToCore::Command { command: Command::Resume { run, after } }).unwrap();
        let mut texts = Vec::new();
        let mut last = after;
        loop {
            match receiver.receive::<ToClient<Event>>().unwrap() {
                ToClient::Event { event: Event::Resumed { complete }, .. } => {
                    assert!(complete);
                    break;
                }
                m => {
                    if let Some((seq, text)) = message(m) {
                        assert!(seq > last, "{seq} after {last}");
                        last = seq;
                        texts.push(text);
                    }
                }
            }
        }
        assert_eq!(texts, ["2", "3", "4"]);
        // then live
        say(5);
        let (seq, text) = loop {
            if let Some(m) = message(receiver.receive().unwrap()) {
                break m;
            }
        };
        assert!(seq > last && text == "5");
        handle.stop(false);
        serving.join().unwrap();
    }

    /// A message the core cannot read (a newer window's) is passed over; the connection
    /// stays (CC-14).
    #[test]
    fn a_message_the_core_cannot_read_is_passed_over() {
        #[derive(serde::Serialize)]
        #[serde(tag = "t")]
        enum Newer {
            Subscribe { channels: &'static str },
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([11; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let waker = server.waker();
        let events = Arc::new(Mutex::new(Vec::new()));
        let serving = {
            let core = Box::new(Flood(events.clone()));
            thread::spawn(move || server.run(core))
        };
        let (_s, r, w) = ws(addr);
        let c =
            stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default()).unwrap();
        let (mut sender, mut receiver) = (c.sender, c.receiver);
        sender.send(&ToCore::Command { command: Newer::Subscribe { channels: "all" } }).unwrap();
        sender
            .send(&ToCore::Command { command: Command::Snapshot { request: RequestId(1) } })
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        events.lock().unwrap().push(Event::Message { text: "still here".into() });
        waker();
        loop {
            let m = receiver.receive::<ToClient<Event>>().expect("still connected");
            if let ToClient::Event { event: Event::Message { text }, .. } = m {
                assert_eq!(text, "still here");
                break;
            }
        }
        handle.stop(false);
        serving.join().unwrap();
    }

    #[test]
    fn the_local_key_is_only_for_this_computer() {
        let a = |a: &str| Some(a.parse::<SocketAddr>().unwrap());
        // the core listening on loopback or on all addresses
        let at = |p: &str| from_this_computer(a(p), a("127.0.0.1:7040"));
        assert!(at("127.0.0.1:5") && at("[::1]:5") && at("[::ffff:127.0.0.1]:5"));
        assert!(!at("192.168.1.2:5") && !at("[2001:db8::1]:5"));
        assert!(!from_this_computer(None, a("127.0.0.1:7040")));
        // the core listening on an address of the network: this computer comes from it, as
        // the window did on a PR-VM with `--listen 192.168.0.34:8888`
        let lan = |p: &str| from_this_computer(a(p), a("192.168.0.34:8888"));
        assert!(lan("192.168.0.34:35428") && lan("[::ffff:192.168.0.34]:5"));
        assert!(lan("127.0.0.1:5"));
        assert!(!lan("192.168.0.35:5") && !lan("10.0.0.1:5"));
        let v6 = |p: &str| from_this_computer(a(p), a("[2001:db8::7]:8888"));
        assert!(v6("[2001:db8::7]:5") && !v6("[2001:db8::8]:5"));
        assert!(!from_this_computer(a("192.168.0.34:5"), None));
    }

    /// A core listening on an address of the network takes the local key from a window of its
    /// own computer, which reaches it from that address (4.0.4037 refused it: the window did
    /// not start on a PR-VM with `--listen 192.168.0.34:8888`).
    #[test]
    fn a_core_on_a_network_address_takes_the_local_key_from_this_computer() {
        // this computer's address on the way out (no packet is sent); none: nothing to test
        let Some(ip) = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.connect("192.0.2.1:9").map(|()| s))
            .and_then(|s| s.local_addr())
            .ok()
            .map(|a| a.ip())
            .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        else {
            eprintln!("no network address: not tested");
            return;
        };
        let Ok(listener) = TcpListener::bind((ip, 0)) else {
            eprintln!("{ip}: cannot listen, not tested");
            return;
        };
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([6; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |name| (name == crate::clients::LOCAL).then(|| k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let (_s, r, w) = ws(addr);
        let local = (crate::clients::LOCAL, &key);
        let c = stream::connect(r, w, proto::Role::Desktop, local, &Hello::default());
        assert!(c.is_ok(), "{ip}: {:?}", c.err());
        drop(c);
        handle.stop(false);
        run.join().unwrap();
    }

    /// An update request goes to a window of this computer (the local key) that knows
    /// `UpdateProgram`, not to a client on another computer nor to an older window.
    #[test]
    fn an_update_request_goes_to_a_window_of_this_computer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([9; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let knows = Hello { knows: vec!["UpdateProgram".into()], ..Hello::default() };
        let join = |name: &str, hello: &Hello| {
            let (_s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, (name, &key), hello).unwrap();
            let mut receiver = c.receiver;
            let first = receiver.receive::<ToClient<Event>>().unwrap();
            assert!(matches!(first, ToClient::Event { event: Event::Session { .. }, .. }));
            (c.sender, receiver)
        };
        // a client on another computer and an older window: no one to hand it to
        let _other = join("laptop", &knows);
        let _older = join(crate::clients::LOCAL, &Hello::default());
        assert!(!to_window(&handle.tx, "4.0.5000", "laptop@192.0.2.1:5"));
        let (_s, mut window) = join(crate::clients::LOCAL, &knows);
        assert!(to_window(&handle.tx, "4.0.5000", "laptop@192.0.2.1:5"));
        let got = loop {
            if let ToClient::Event { event: Event::UpdateProgram { version, by }, .. } =
                window.receive::<ToClient<Event>>().unwrap()
            {
                break (version, by);
            }
        };
        assert_eq!(got, ("4.0.5000".into(), "laptop@192.0.2.1:5".into()));
        handle.stop(false);
        run.join().unwrap();
    }

    /// Each client that knows `CoreState` hears how the core runs when it connects, and again
    /// when another client comes or goes.
    #[test]
    fn the_clients_hear_how_the_core_runs() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([7; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default())
            .ends_alone(Alone::new(Arc::new(|| false)));
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let knows = Hello { knows: vec!["CoreState".into()], ..Hello::default() };
        let join = |hello: &Hello| {
            let (s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, ("laptop", &key), hello).unwrap();
            (s, c.sender, c.receiver)
        };
        // the next state told, passing over the rest
        let state = |r: &mut proto::stream::Receiver<WsReader<TcpStream>>| loop {
            if let ToClient::Event { event: Event::CoreState { run, clients, reach, .. }, .. } =
                r.receive::<ToClient<Event>>().unwrap()
            {
                break (run, clients, reach.is_some());
            }
        };
        let (_s1, _w1, mut first) = join(&knows);
        assert_eq!(state(&mut first), (paxcore::CoreRun::Window, 1, true));
        let (s2, w2, older) = join(&Hello::default());
        assert_eq!(state(&mut first), (paxcore::CoreRun::Window, 2, true));
        s2.shutdown(Shutdown::Both).unwrap();
        drop((s2, w2, older));
        assert_eq!(state(&mut first), (paxcore::CoreRun::Window, 1, true));
        handle.stop(false);
        run.join().unwrap();
    }

    /// A core that ends to come back tells its clients so; one ended for good does not (CC-2).
    #[test]
    fn the_clients_hear_whether_the_core_comes_back() {
        for restart in [true, false] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let key = Key::from_bytes([8; 32]);
            let k = key.clone();
            let keys: Keys = Arc::new(move |_| Some(k.clone()));
            let server = Server::new(listener, keys, Hello::default());
            let handle = server.handle();
            let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
            let run = thread::spawn(move || server.run(core));
            let (_s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default())
                .unwrap();
            let mut receiver = c.receiver;
            // joined: its session told
            let first = receiver.receive::<ToClient<Event>>().unwrap();
            assert!(matches!(first, ToClient::Event { event: Event::Session { .. }, .. }));
            if restart {
                handle.restart()
            } else {
                handle.stop(true)
            }
            let got = loop {
                if let ToClient::Event { event: Event::Stopped { restart }, .. } =
                    receiver.receive::<ToClient<Event>>().unwrap()
                {
                    break restart;
                }
            };
            assert_eq!(got, restart);
            run.join().unwrap();
        }
    }

    /// The message of the core's start (its station database not checked) goes to every client
    /// that connects, not only to the first (K-19).
    #[test]
    fn every_client_hears_the_report_of_the_start() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([8; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server =
            Server::new(listener, keys, Hello::default()).with_report("nicht geprüft".into());
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let mut clients = Vec::new();
        for name in ["a", "b"] {
            let (_s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, (name, &key), &Hello::default())
                .unwrap();
            let mut receiver = c.receiver;
            let first = receiver.receive::<ToClient<Event>>().unwrap();
            assert!(matches!(first, ToClient::Event { event: Event::Session { .. }, .. }));
            let report = receiver.receive::<ToClient<Event>>().unwrap();
            assert!(
                matches!(&report, ToClient::Event { event: Event::Report { text }, .. } if text == "nicht geprüft"),
                "{name}: {report:?}"
            );
            // kept open while the next one connects
            clients.push((receiver, c.sender));
        }
        handle.stop(true);
        run.join().unwrap();
    }

    /// Text a window sends: the other windows hear the computer it came from, the window
    /// itself does not (K-14).
    #[test]
    fn the_other_windows_hear_who_sent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([8; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let mut windows = Vec::new();
        for computer in ["XPS17", "PI"] {
            let (_s, r, w) = ws(addr);
            let hello = Hello { name: computer.into(), ..Hello::default() };
            let c = stream::connect(r, w, proto::Role::Desktop, ("k", &key), &hello).unwrap();
            let (mut sender, mut receiver) = (c.sender, c.receiver);
            let first = receiver.receive::<ToClient<Event>>().unwrap();
            assert!(matches!(first, ToClient::Event { event: Event::Session { .. }, .. }));
            // live from its first command
            sender
                .send(&ToCore::Command { command: Command::Snapshot { request: RequestId(1) } })
                .unwrap();
            windows.push((sender, receiver));
        }
        thread::sleep(Duration::from_millis(200));
        let text = Command::SendText { channel: ch(2), text: "Hallo\r".into() };
        windows[0].0.send(&ToCore::Command { command: text }).unwrap();
        let told = loop {
            if let ToClient::Event { event: e @ Event::SentBy { .. }, .. } =
                windows[1].1.receive::<ToClient<Event>>().unwrap()
            {
                break e;
            }
        };
        assert_eq!(told, Event::SentBy { channel: ch(2), by: "XPS17".into() });
        // the sender hears nothing of it: the next it gets is the end
        handle.stop(true);
        loop {
            match windows[0].1.receive::<ToClient<Event>>() {
                Ok(ToClient::Event { event: Event::SentBy { .. }, .. }) => panic!("told itself"),
                Ok(ToClient::Event { event: Event::Stopped { .. }, .. }) | Err(_) => break,
                Ok(_) => {}
            }
        }
        run.join().unwrap();
    }

    /// A core that sends `Event::Message`s when the test says so.
    /// The protocol version of [`Old`].
    pub(super) const OLD: u16 = proto::VERSION - 1;

    /// A made-up version before the current one, for the session of an app in it (K-2): `Snap`
    /// for `Snapshot`, `Gone` with no current meaning; of the events only `Session` and the
    /// answer to `Snap`.
    pub(super) struct Old;

    #[derive(Serialize, Deserialize)]
    #[serde(tag = "t")]
    pub(super) enum OldCommand {
        Snap { request: RequestId },
        Gone,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "t")]
    pub(super) enum OldEvent {
        Session { run: u64 },
        Snap { request: RequestId },
    }

    impl Dialect for Old {
        const VERSION: u16 = OLD;
        type Command = OldCommand;
        type Event = OldEvent;

        fn command(command: OldCommand) -> Result<Command, String> {
            match command {
                OldCommand::Snap { request } => Ok(Command::Snapshot { request }),
                OldCommand::Gone => Err("Gone has no meaning any more".into()),
            }
        }

        fn event(event: Event, _: &paxcore::knows::Knows) -> Option<OldEvent> {
            match event {
                Event::Session { run } => Some(OldEvent::Session { run }),
                Event::Snapshot { request, .. } => Some(OldEvent::Snap { request }),
                _ => None,
            }
        }
    }

    /// An app of the version before the core's is served in its messages: it hears that a
    /// newer version is due, its commands reach the core as the current ones (one with no
    /// meaning is passed over), and of the events it gets only what its version can say.
    #[test]
    fn an_app_of_the_version_before_gets_its_messages() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([12; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let waker = server.waker();
        let ext = Arc::new(paxcore::NoExtensions);
        let devices = Arc::new(paxcore::NoDevices);
        let core =
            Box::new(CoreHandle::spawn(Settings::default(), ext, devices, Some(waker), None));
        let run = thread::spawn(move || server.run(core));
        let (_s, r, w) = ws(addr);
        let hello = Hello { name: "phone".into(), ..Hello::default() };
        let c = stream::connect_with(OLD, r, w, proto::Role::App, ("x", &key), &hello).unwrap();
        assert_eq!(c.version, OLD);
        assert_eq!(c.hello.protocol, proto::VERSION, "a newer version is due");
        let (mut sender, mut receiver) = (c.sender, c.receiver);
        // every message in Old's words: one it cannot say would not be read
        let mut next = || loop {
            if let ToClient::Event { event, .. } =
                receiver.receive::<ToClient<OldEvent>>().expect("in Old's words")
            {
                return event;
            }
        };
        assert!(matches!(next(), OldEvent::Session { .. }));
        sender.send(&ToCore::Command { command: OldCommand::Gone }).unwrap();
        let snap = OldCommand::Snap { request: RequestId(3) };
        sender.send(&ToCore::Command { command: snap }).unwrap();
        assert_eq!(next(), OldEvent::Snap { request: RequestId(3) });
        handle.stop(false);
        run.join().unwrap();
    }

    /// A client that asked for notifications gets them once it has gone, not while it is
    /// connected; asking makes it no live client (one that comes back resumes after it).
    #[test]
    fn a_client_that_has_gone_is_notified() {
        let dir = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([12; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let (told, notified) = mpsc::channel();
        let sink = Box::new(move |n| {
            let _ = told.send(n);
        });
        let push = Push::new(dir.path().join("push.toml"), keys.clone(), sink);
        let server = Server::new(listener, keys, Hello::default()).with_push(push);
        let handle = server.handle();
        let waker = server.waker();
        let events = Arc::new(Mutex::new(Vec::new()));
        let core = Box::new(Flood(events.clone()));
        let run = thread::spawn(move || server.run(core));
        let connects = || {
            let info = paxcore::ChannelInfo {
                channel: ch(1),
                call: "DL1ABC".into(),
                ..Default::default()
            };
            events.lock().unwrap().extend([
                Event::Connected { channel: ch(1), outgoing: false },
                Event::Channel { info },
            ]);
            waker();
        };
        let (s, r, w) = ws(addr);
        let c =
            stream::connect(r, w, proto::Role::App, ("phone", &key), &Hello::default()).unwrap();
        let (mut sender, mut receiver) = (c.sender, c.receiver);
        let target = paxcore::PushTarget {
            platform: paxcore::PushPlatform::Ios,
            token: "device".into(),
            incoming: true,
            text: false,
            disconnected: false,
            transfer: false,
        };
        let command = Command::SetPush { push: Some(target) };
        sender.send(&ToCore::Command { command }).unwrap();
        thread::sleep(Duration::from_millis(200));
        connects();
        assert!(notified.recv_timeout(Duration::from_millis(500)).is_err());
        // (the event waits for its resume)
        assert!(matches!(
            receiver.receive().unwrap(),
            ToClient::Event { event: Event::Session { .. }, .. }
        ));
        let resume = Command::Resume { run: 0, after: 0 };
        sender.send(&ToCore::Command { command: resume }).unwrap();
        assert!(matches!(
            receiver.receive().unwrap(),
            ToClient::Event { event: Event::Resumed { .. }, .. }
        ));
        s.shutdown(Shutdown::Both).unwrap();
        thread::sleep(Duration::from_millis(300));
        connects();
        let n = notified.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((n.platform, n.token.as_str()), ("ios", "device"));
        // the device is gone: none any more
        handle.push_gone("device".into());
        connects();
        assert!(notified.recv_timeout(Duration::from_millis(500)).is_err());
        handle.stop(false);
        run.join().unwrap();
    }

    struct Flood(Arc<Mutex<Vec<Event>>>);

    impl CoreLink for Flood {
        fn send(&self, _: Command) -> bool {
            true
        }

        fn take_events(&self) -> Vec<Event> {
            std::mem::take(&mut self.0.lock().unwrap())
        }

        fn shutdown(self: Box<Self>, _: bool) -> Vec<Event> {
            vec![Event::Stopped { restart: false }]
        }
    }

    /// A client that does not read is dropped once its queue is full; the one that reads gets
    /// every event, and the slow one gets in again.
    #[test]
    fn a_client_that_does_not_keep_up_is_dropped_and_the_others_go_on() {
        use std::io::Read as _;
        let times = Times { queue: 64, ..Times::default() };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([6; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default()).with_times(times);
        let handle = server.handle();
        let waker = server.waker();
        let events = Arc::new(Mutex::new(Vec::new()));
        let core = Box::new(Flood(events.clone()));
        let run = thread::spawn(move || server.run(core));
        let join = |name: &str| {
            let (s, r, w) = ws(addr);
            let c = stream::connect(r, w, proto::Role::Desktop, (name, &key), &Hello::default())
                .unwrap();
            let mut sender = c.sender;
            // a command: the events come (CC-6)
            let live = Command::Snapshot { request: RequestId(1) };
            sender.send(&ToCore::Command { command: live }).unwrap();
            (s, sender, c.receiver)
        };
        // the slow one reads nothing
        let (slow, _slow_sender, _slow_receiver) = join("slow");
        let (_fast, _fast_sender, mut fast) = join("fast");
        // both known to the server before the flood
        thread::sleep(Duration::from_millis(300));
        // (32 MB in all: more than the slow client's socket takes)
        let text = "x".repeat(8000);
        const N: usize = 4000;
        let read = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = Arc::clone(&read);
        let reader = thread::spawn(move || {
            let mut got = 0;
            while got < N {
                match fast.receive::<ToClient<Event>>() {
                    Ok(ToClient::Event { event: Event::Message { .. }, .. }) => {
                        got += 1;
                        count.store(got, Ordering::Relaxed);
                    }
                    Ok(_) => {}
                    Err(e) => panic!("the fast client lost its connection after {got}: {e}"),
                }
            }
            got
        });
        // a few at a time, half a queue ahead of the client that reads: on a busy computer it
        // may get no time for long
        for chunk in 0..N / 4 {
            while chunk * 4 >= read.load(Ordering::Relaxed) + 32 && !reader.is_finished() {
                thread::sleep(Duration::from_millis(1));
            }
            {
                let mut e = events.lock().unwrap();
                for i in 0..4 {
                    e.push(Event::Message { text: format!("{} {text}", chunk * 4 + i) });
                }
            }
            waker();
        }
        assert_eq!(reader.join().unwrap(), N);
        // the slow one was dropped: its socket ends (after what was in it)
        slow.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut sink = vec![0; 1 << 16];
        let ended = loop {
            match (&slow).read(&mut sink) {
                Ok(0) => break true,
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break false,
                Err(e) if e.kind() == io::ErrorKind::TimedOut => break false,
                Err(_) => break true,
            }
        };
        assert!(ended, "the slow client is still connected");
        // and it gets in again
        let (_again, mut sender, mut receiver) = join("slow");
        sender.send(&ToCore::<Command>::Heartbeat).unwrap();
        match receiver.receive::<ToClient<Event>>().unwrap() {
            ToClient::Event { event: Event::Session { .. }, .. } => {}
            m => panic!("{m:?}"),
        }
        handle.stop(false);
        run.join().unwrap();
    }

    /// An address with too many failed handshakes is not let in, with the right key neither,
    /// until its block has passed, counted from its last failure (CC-22).
    #[test]
    fn guessing_keys_blocks_the_address_for_a_while() {
        let block = Duration::from_secs(10);
        let strikes = Strikes::default();
        let ip: IpAddr = "192.0.2.7".parse().unwrap();
        // six seconds pass (not waited for: a busy computer sleeps longer)
        let pass = || strikes.strikes().get_mut(&ip).unwrap().1 -= Duration::from_secs(6);
        for _ in 1..STRIKES {
            strikes.failed(ip, block);
        }
        pass();
        assert!(!strikes.blocked(ip, block));
        strikes.failed(ip, block);
        assert!(strikes.blocked(ip, block));
        assert!(!strikes.blocked("192.0.2.8".parse().unwrap(), block), "another address");
        // (the first failure longer ago than the block)
        pass();
        assert!(strikes.blocked(ip, block), "the block counts from the last failure");
        pass();
        assert!(!strikes.blocked(ip, block), "the block has passed");
    }

    /// Failed handshakes from this computer block nothing: its windows share the address
    /// with the one that failed (CC-22).
    #[test]
    fn this_computer_is_not_blocked() {
        let block = Duration::from_secs(60);
        let times = Times { block, ..Times::default() };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let key = Key::from_bytes([5; 32]);
        let k = key.clone();
        let keys: Keys = Arc::new(move |_| Some(k.clone()));
        let server = Server::new(listener, keys, Hello::default()).with_times(times);
        let handle = server.handle();
        let waker = server.waker();
        let ext = Arc::new(paxcore::NoExtensions);
        let devices = Arc::new(paxcore::NoDevices);
        let core =
            Box::new(CoreHandle::spawn(Settings::default(), ext, devices, Some(waker), None));
        let run = thread::spawn(move || server.run(core));
        let attempt = move |key: Key| {
            let (_s, r, w) = ws(addr);
            let _ = r.get_ref().set_read_timeout(Some(Duration::from_secs(5)));
            stream::connect(r, w, proto::Role::Desktop, ("x", &key), &Hello::default()).is_ok()
        };
        let wrong: Vec<_> = (0..STRIKES)
            .map(|_| thread::spawn(move || attempt(Key::from_bytes([6; 32]))))
            .collect();
        for w in wrong {
            assert!(!w.join().unwrap());
        }
        assert!(attempt(key), "blocked");
        handle.stop(false);
        run.join().unwrap();
    }
}
