//! The core's server: clients connect with a WebSocket ([`proto`], directly or through a relay,
//! [`paxon_link::transport`]), each with a thread that reads its commands and one that writes
//! its events (`listen`); the core runs in its own thread as in the window. One loop in the
//! calling thread (`hub`) passes commands to the core and events to the clients:
//!
//! - an answer (an event with a [`paxcore::RequestId`]) goes only to the client that asked; the ids of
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

use std::io;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use paxcore::{Command, CoreLink, Event, Subscription, Waker};
use paxon_engine::state::Change;
use paxon_link::clients::Keys;
use paxon_link::transport::{Closer, HANDSHAKE, HEARTBEAT, SILENCE, Transport};
use proto::{Hello, Key, ToClient};

use crate::network::Network;
use crate::push::Push;

mod hub;
#[cfg(test)]
mod hub_tests;
mod listen;
mod port_log;
mod settings;

use hub::Hub;

/// Failed handshakes of an address after which it is blocked for [`Times::block`].
pub const STRIKES: u32 = 5;
/// How long an address is blocked after its last failure; failures longer ago than this
/// are forgotten.
pub const BLOCK: Duration = Duration::from_secs(60);

/// The times of a server ([`Server::with_times`]; the tests take shorter ones).
#[derive(Clone, Copy, Debug)]
pub struct Times {
    pub heartbeat: Duration,
    pub silence: Duration,
    pub handshake: Duration,
    pub block: Duration,
    /// The events that may wait for a client (`QUEUE`).
    pub queue: usize,
    /// How often the file of the clients' keys is looked at (`KEYS`).
    pub keys: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Times {
            heartbeat: HEARTBEAT,
            silence: SILENCE,
            handshake: HANDSHAKE,
            block: BLOCK,
            queue: QUEUE,
            keys: KEYS,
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

/// How often the server looks whether a key has been taken back or made anew in the file
/// (`paxon-core --remove-client` changes it without telling the core).
const KEYS: Duration = Duration::from_secs(5);

/// The events waiting for a client; more and it is dropped (a slow line).
const QUEUE: usize = 4096;

/// How many events to all clients the server keeps for a client that comes back
/// ([`Command::Resume`]). Fewer than a client's queue holds: a client dropped because it did
/// not keep up has missed more, and asks for the state anew (a snapshot) instead.
pub const KEPT: usize = QUEUE / 4;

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
    /// The core has changed settings ([`ServerHandle::settings_changed`]).
    SettingsChanged {
        by: String,
        change: Change,
    },
    /// An update request for a window of this computer ([`paxon_system::upgrade::by_window`]):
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
    /// The key it came with.
    used: Key,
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
    /// No window: a command of the command line ([`paxcore::knows::TOOL`]) or a `borrower`.
    tool: bool,
    /// A script or an AI agent ([`paxcore::knows::API`]); a `tool` too.
    api: bool,
    /// Another core that borrows a port ([`paxcore::knows::BORROWER`]). It gets what is for it
    /// alone.
    borrower: bool,
    /// Whether it gets the events as they come: from its first command, or once a client
    /// that comes back has had what it missed ([`Command::Resume`]); before, they would
    /// come twice and out of order (CC-6).
    live: bool,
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

    /// The core runs with these settings, changed by the sysop `by` of its node at the prompt or
    /// by a client (empty): they go into the settings file and to the clients.
    pub fn settings_changed(&self, by: &str, change: Change) {
        let _ = self.tx.send(Msg::SettingsChanged { by: by.to_string(), change });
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
    pulse: Pulse,
    /// The notifications for clients that are not connected.
    push: Option<Push>,
    /// The listener for other computers (`general.listen`).
    network: Network,
}

/// When the server's loop and the core's last both went round: for the watchdog of the service.
/// Both do every few seconds at least.
#[derive(Clone)]
pub struct Pulse(Arc<Mutex<Instant>>);

impl Default for Pulse {
    fn default() -> Pulse {
        Pulse(Arc::new(Mutex::new(Instant::now())))
    }
}

impl Pulse {
    /// The server goes round, the core last did at `core` (None: not known).
    fn beat(&self, core: Option<Instant>) {
        let now = Instant::now();
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = core.map_or(now, |c| c.min(now));
    }

    /// For how long the server or its core has not gone round.
    pub fn silent(&self) -> Duration {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).elapsed()
    }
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
            pulse: Pulse::default(),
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

    /// The clients manage their keys in the file `path`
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

    /// Tells whether the server and its core go on, once it runs.
    pub fn pulse(&self) -> Pulse {
        self.pulse.clone()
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
        Hub::new(self, core).run()
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Shutdown, TcpStream};
    use std::sync::atomic::Ordering;
    use std::thread;
    use std::time::Instant;

    use paxcore::{CoreHandle, RequestId, Settings};
    use proto::stream;
    use proto::ws::{self, WsReader, WsWriter};
    use proto::{Key, ToCore};
    use serde::{Deserialize, Serialize};

    use super::hub::Kept;
    use super::listen::{HANDSHAKES_PER_ADDRESS, Strikes, from_this_computer, to_window};
    use super::*;
    use crate::dialect::Dialect;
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
            ..Times::default()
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
        let keys: Keys =
            Arc::new(move |name| (name == paxon_link::clients::LOCAL).then(|| k.clone()));
        let server = Server::new(listener, keys, Hello::default());
        let handle = server.handle();
        let core = Box::new(Flood(Arc::new(Mutex::new(Vec::new()))));
        let run = thread::spawn(move || server.run(core));
        let (_s, r, w) = ws(addr);
        let local = (paxon_link::clients::LOCAL, &key);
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
        let _older = join(paxon_link::clients::LOCAL, &Hello::default());
        assert!(!to_window(&handle.tx, "4.0.5000", "laptop@192.0.2.1:5"));
        let (_s, mut window) = join(paxon_link::clients::LOCAL, &knows);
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
        // a command of the command line is told at once, and is no client to anyone
        let tool = vec!["CoreState".into(), paxcore::knows::TOOL.into()];
        let (_s3, _w3, mut tool) = join(&Hello { knows: tool, ..Hello::default() });
        assert_eq!(state(&mut tool), (paxcore::CoreRun::Window, 2, true));
        s2.shutdown(Shutdown::Both).unwrap();
        drop((s2, w2, older));
        assert_eq!(state(&mut first), (paxcore::CoreRun::Window, 1, true));
        assert_eq!(state(&mut tool), (paxcore::CoreRun::Window, 1, true));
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
        // (32 MB in all, 24 MB of them left when deflated, as the letters come in no order: more
        // than the slow client's socket takes)
        let mut x: u32 = 1;
        let text: String = (0..8000)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                char::from(b'0' + (x >> 26) as u8)
            })
            .collect();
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
