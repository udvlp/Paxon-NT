//! The core's link to a relay (`paxon-relay`): a core behind NAT is reached through it without
//! port forwarding. A control connection (`<relay>/core`) logs in with the core's own key pair
//! (`<stem>-relay.key`, apart from the clients' keys) and tells the relay the hashes of the
//! clients' tickets, so that only clients with a key of this core get through. For every client
//! the relay announces, a data connection (`<relay>/session/<id>`) is served as a client of the
//! server ([`ServerHandle::adopt`]): each message of the protocol is one WebSocket message the
//! relay passes on as it is, end to end as over a direct WebSocket; the relay sees only
//! ciphertext.
//!
//! Off until the user turns it on (`general.relay`, the relay's address); the link follows the
//! setting while the core runs. Synchronous like the rest of the core (`tungstenite`, TLS with
//! rustls and the platform's certificates).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use paxon_relay::protocol::{
    Bound, CORE_PATH, FromRelay, Identity, SessionId, Ticket, TicketHash, ToRelay, session_path,
};
use tungstenite::protocol::Message;

use crate::push::Notification;
use crate::server::ServerHandle;
use paxon_base::log;
use paxon_link::clients::Clients;
use paxon_link::relay::client::{
    Ws, answer, goodbye, io_text, message, open, pumped, read_message, send, unexpected, waiting,
    ws_text,
};
use paxon_link::relay::fits;
use paxon_link::relay::key::{core_id, identity, identity_path};
use paxon_link::relay::program::program;
use paxon_link::relay::wait::{Bell, Socket};
use paxon_link::transport::HANDSHAKE;

/// A ping on the control connection at least this often (NAT tables forget quiet links).
const PING: Duration = Duration::from_secs(25);
/// How often the setting and the tickets are looked at (their files may be changed by hand).
const LOOK: Duration = Duration::from_secs(2);
/// The pauses before connecting again, growing up to 5 minutes.
const AGAIN: [u64; 8] = [1, 2, 5, 10, 30, 60, 120, 300];
/// The control connection ends when nothing came from the relay for this long (it answers
/// every ping): a connection half open is seen (CC-23).
const SILENT: Duration = Duration::from_secs(2 * 25 + 10);
/// How often the control connection is looked at where the system does not let it wait.
const IDLE: Duration = Duration::from_millis(250);

/// The hashes of the tickets of the clients in the file `path` (the local key has none).
pub fn tickets(path: &Path) -> Result<Vec<TicketHash>, String> {
    let c = Clients::load(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let keys = c.clients.iter().filter_map(|c| proto::Key::from_text(&c.key));
    Ok(keys.map(|k| Ticket::of(k.as_bytes()).hash()).collect())
}

/// How the link to the relay stands (for the log and the windows).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RelayState {
    /// The relay's address as set; empty: off.
    pub url: String,
    /// Logged in at the relay.
    pub online: bool,
    /// Why the last attempt failed.
    pub error: String,
    /// The relay passes notifications on.
    pub push: bool,
}

/// The notifications waiting for the control connection ([`crate::push`]).
#[derive(Clone, Default)]
pub struct Outbox {
    waiting: Arc<Mutex<VecDeque<(Instant, Notification)>>>,
    /// Rung for what is put in and when the link is to end.
    bell: Arc<Bell>,
}

/// The notifications that wait at most, and how long (a relay that is away for a moment).
const OUTBOX: usize = 64;
const STALE: Duration = Duration::from_secs(10 * 60);

impl Outbox {
    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(Instant, Notification)>> {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hands `n` to the relay as soon as it is there; the oldest go when there are too many.
    pub fn put(&self, n: Notification) {
        let mut o = self.lock();
        if o.len() == OUTBOX {
            o.pop_front();
        }
        o.push_back((Instant::now(), n));
        drop(o);
        self.bell.ring();
    }

    /// What waits and is not too old; nothing is left.
    fn take(&self) -> Vec<Notification> {
        let all = std::mem::take(&mut *self.lock());
        all.into_iter().filter(|(at, _)| at.elapsed() < STALE).map(|(_, n)| n).collect()
    }
}

/// What the link needs from the core.
pub struct RelayParts {
    /// The relay's address as the settings have it now (empty: off).
    pub url: Arc<dyn Fn() -> String + Send + Sync>,
    /// The settings file: the key pair is next to it ([`identity`], made when first needed).
    pub settings: PathBuf,
    /// The file of the clients' keys.
    pub clients: PathBuf,
    pub server: ServerHandle,
    /// The notifications to pass on.
    pub outbox: Outbox,
}

/// The running link; ends when dropped.
pub struct RelayLink {
    settings: PathBuf,
    stop: Arc<AtomicBool>,
    bell: Arc<Bell>,
    state: Arc<Mutex<RelayState>>,
}

impl RelayLink {
    pub fn start(parts: RelayParts) -> RelayLink {
        let (settings, bell) = (parts.settings.clone(), parts.outbox.bell.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(RelayState::default()));
        {
            let (stop, state) = (stop.clone(), state.clone());
            thread::spawn(move || run(&parts, &stop, &state));
        }
        RelayLink { settings, stop, bell, state }
    }

    pub fn state(&self) -> RelayState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The state as the windows are told it ([`paxcore::Event::Clients`]).
    pub fn info(&self) -> paxcore::RelayInfo {
        let s = self.state();
        let core_id = core_id(&self.settings).map(|i| i.to_string()).unwrap_or_default();
        paxcore::RelayInfo { url: s.url, core_id, online: s.online, error: s.error, push: s.push }
    }
}

impl Drop for RelayLink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.bell.ring();
    }
}

fn set(state: &Mutex<RelayState>, f: impl FnOnce(&mut RelayState)) {
    f(&mut state.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Connects while the setting has a relay, again after a failure with growing pauses.
fn run(parts: &RelayParts, stop: &AtomicBool, state: &Mutex<RelayState>) {
    let bell = &parts.outbox.bell;
    let mut tries = 0;
    while !stop.load(Ordering::SeqCst) {
        let url = (parts.url)().trim().to_string();
        set(state, |s| {
            s.url = url.clone();
            s.online = false;
            s.push = false;
        });
        if url.is_empty() {
            tries = 0;
            bell.wait(LOOK);
            continue;
        }
        let ended = identity(&parts.settings)
            .map_err(|e| format!("{}: {e}", identity_path(&parts.settings).display()))
            .and_then(|me| control(parts, &me, &url, stop, state));
        // logged in this time: a failure afterwards starts the pauses from the shortest
        let mut was_online = false;
        set(state, |s| {
            was_online = std::mem::take(&mut s.online);
            s.push = false;
        });
        if was_online {
            tries = 0;
        }
        match ended {
            Ok(()) => tries = 0,
            Err(e) => {
                log::info(format_args!("relay {url}: {e}"));
                set(state, |s| s.error = e);
                // again after a pause, at once if the setting changes
                let pause = Duration::from_secs(AGAIN[tries.min(AGAIN.len() - 1)]);
                tries += 1;
                let begun = Instant::now();
                loop {
                    let left = pause.saturating_sub(begun.elapsed());
                    if left.is_zero() || stop.load(Ordering::SeqCst) || (parts.url)().trim() != url
                    {
                        break;
                    }
                    bell.wait(left.min(LOOK));
                }
            }
        }
    }
}

/// The control connection until the setting changes or the core ends (Ok) or it fails.
fn control(
    parts: &RelayParts,
    me: &Identity,
    url: &str,
    stop: &AtomicBool,
    state: &Mutex<RelayState>,
) -> Result<(), String> {
    let mut ws = open(url, CORE_PATH)?;
    let nonce = match answer(&mut ws)? {
        FromRelay::Challenge { nonce, .. } => nonce,
        m => return Err(unexpected(&m)),
    };
    let mut known = tickets(&parts.clients)?;
    // (told once)
    let mut unread = false;
    let program = program(Bound::Login { key: &me.public(), nonce: &nonce });
    send(&mut ws, &me.login(&nonce, known.clone(), Some(program)))?;
    let push = match answer(&mut ws)? {
        FromRelay::LoggedIn { push, .. } => push,
        m => return Err(unexpected(&m)),
    };
    log::info(format_args!("relay {url}: logged in as {}", me.core_id()));
    set(state, |s| {
        s.online = true;
        s.push = push;
        s.error.clear();
    });
    let (mut pinged, mut looked, mut heard) = (Instant::now(), Instant::now(), Instant::now());
    // what is written waits in the WebSocket until the relay takes it
    ws.get_ref().tcp().set_nonblocking(true).map_err(io_text)?;
    let mut socket = Socket::new(&parts.outbox.bell, ws.get_ref().tcp(), IDLE);
    let mut unsent = false;
    loop {
        if stop.load(Ordering::SeqCst) {
            goodbye(&mut ws);
            return Ok(());
        }
        if looked.elapsed() >= LOOK {
            looked = Instant::now();
            if (parts.url)().trim() != url {
                log::info(format_args!("relay {url}: left (setting changed)"));
                goodbye(&mut ws);
                return Ok(());
            }
            match tickets(&parts.clients) {
                Ok(now) => {
                    unread = false;
                    if now != known {
                        queue(&mut ws, message(&ToRelay::Tickets { tickets: now.clone() }))?;
                        unsent = true;
                        known = now;
                    }
                }
                // (that takes no key back: the tickets stay until it can be read)
                Err(e) if !std::mem::replace(&mut unread, true) => log::error(e),
                Err(_) => {}
            }
        }
        // (a relay that does not pass them on: they are gone)
        for n in parts.outbox.take().into_iter().filter(|_| push) {
            let Notification { platform, token, payload } = n;
            let notify = ToRelay::Notify { platform: platform.into(), token, payload };
            queue(&mut ws, message(&notify))?;
            unsent = true;
        }
        if pinged.elapsed() >= PING {
            pinged = Instant::now();
            queue(&mut ws, Message::Ping(Vec::new().into()))?;
            unsent = true;
        }
        if heard.elapsed() >= SILENT {
            return Err(format!("nothing from the relay for {} s", SILENT.as_secs()));
        }
        if unsent {
            unsent = !gone_out(ws.flush())?;
        }
        let read = ws.read();
        if read.is_ok() {
            heard = Instant::now();
        }
        match read {
            Ok(Message::Binary(b)) => match read_message(&b) {
                Some(FromRelay::Incoming { session }) => {
                    let (url, server) = (url.to_string(), parts.server.clone());
                    let me = Identity::from_seed(me.seed());
                    thread::spawn(move || {
                        if let Err(e) = data(&url, session, &me, &server) {
                            log::info(format_args!("relay session {}: {e}", session.short()));
                        }
                    });
                }
                Some(FromRelay::PushGone { token }) => parts.server.push_gone(token),
                Some(FromRelay::Refused { reason }) => return Err(reason.to_string()),
                _ => {}
            },
            Ok(Message::Close(f)) => {
                return Err(f.map_or("closed by the relay".into(), |f| {
                    format!("closed by the relay ({})", u16::from(f.code))
                }));
            }
            // (the WebSocket has its answer ready)
            Ok(m) => unsent |= m.is_ping(),
            Err(tungstenite::Error::Io(e)) if waiting(&e) => {
                let left = |since: Instant, time: Duration| time.saturating_sub(since.elapsed());
                let limit = left(looked, LOOK).min(left(pinged, PING)).min(left(heard, SILENT));
                socket.wait(true, unsent, Some(limit));
            }
            Err(e) => return Err(ws_text(e)),
        }
    }
}

/// Gives `m` to a WebSocket whose socket does not block; it goes out with its `flush`.
fn queue(ws: &mut Ws, m: Message) -> Result<(), String> {
    gone_out(ws.write(m)).map(|_| ())
}

/// Whether all has gone out; the rest waits for the socket.
fn gone_out(written: tungstenite::Result<()>) -> Result<bool, String> {
    match written {
        Ok(()) => Ok(true),
        Err(tungstenite::Error::Io(e)) if waiting(&e) => Ok(false),
        Err(e) => Err(ws_text(e)),
    }
}

/// A data connection for `session`, served by the server as a client of its own.
fn data(url: &str, session: SessionId, me: &Identity, server: &ServerHandle) -> Result<(), String> {
    let mut ws = open(url, &session_path(&session))?;
    let nonce = match answer(&mut ws)? {
        FromRelay::Challenge { nonce, .. } => nonce,
        m => return Err(unexpected(&m)),
    };
    send(&mut ws, &me.accept(&session, &nonce))?;
    match answer(&mut ws)? {
        FromRelay::Ready { max_frame } => fits(max_frame)?,
        m => return Err(unexpected(&m)),
    }
    server.adopt(pumped(ws, HANDSHAKE), format!("relay {}", session.short()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};

    use paxon_relay::protocol::{Reason, VERSION, decode, encode};

    use super::*;

    /// What is told at once comes long before the next look.
    const SOON: Duration = Duration::from_millis(1000);

    type Relay = tungstenite::WebSocket<TcpStream>;

    fn tell(relay: &mut Relay, m: &FromRelay) {
        relay.send(Message::Binary(encode(m).into())).unwrap();
    }

    fn told(relay: &mut Relay) -> ToRelay {
        match relay.read().unwrap() {
            Message::Binary(b) => decode(&b).unwrap(),
            m => panic!("{m:?}"),
        }
    }

    /// The core logs in at a relay of the test.
    fn log_in(listener: &TcpListener) -> Relay {
        let tcp = listener.accept().unwrap().0;
        tcp.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut relay = tungstenite::accept(tcp).unwrap();
        tell(&mut relay, &FromRelay::Challenge { version: VERSION, nonce: [1; 32] });
        let ToRelay::Login { program: Some(p), .. } = told(&mut relay) else { panic!("no login") };
        assert_eq!((p.name.as_str(), p.version.as_str()), ("Paxon NT", env!("CARGO_PKG_VERSION")));
        tell(&mut relay, &FromRelay::LoggedIn { max_frame: 1 << 20, push: true });
        relay
    }

    /// While nothing goes on, the link passes on at once what it is given, answers the relay,
    /// tells new tickets, logs in again and ends.
    #[test]
    fn a_resting_link_looks_when_told() {
        let dir = tempfile::tempdir().unwrap();
        let clients = dir.path().join("clients.toml");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let keys: paxon_link::clients::Keys = Arc::new(|_| None);
        let own = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = crate::server::Server::new(own, keys, proto::Hello::default());
        let outbox = Outbox::default();
        let link = RelayLink::start(RelayParts {
            url: Arc::new(move || url.clone()),
            settings: dir.path().join("paxon.toml"),
            clients: clients.clone(),
            server: server.handle(),
            outbox: outbox.clone(),
        });
        let mut relay = log_in(&listener);
        let rest = || thread::sleep(Duration::from_millis(300));
        rest();
        assert!(link.state().online);
        // more than the socket takes at once: all arrive, in their order
        for (n, len) in [(1, 100), (40, 100_000)] {
            let begun = Instant::now();
            for i in 0..n {
                let payload = vec![i; len];
                outbox.put(Notification { platform: "fcm", token: "t".into(), payload });
            }
            rest();
            for i in 0..n {
                let ToRelay::Notify { payload, .. } = told(&mut relay) else { panic!() };
                assert!(payload == vec![i; len]);
            }
            assert!(begun.elapsed() < SOON);
        }
        rest();
        let begun = Instant::now();
        relay.send(Message::Ping(vec![7].into())).unwrap();
        assert_eq!(relay.read().unwrap(), Message::Pong(vec![7].into()));
        assert!(begun.elapsed() < SOON);
        // a client more, seen at the next look
        let mut c = Clients::default();
        c.add("app", paxon_link::clients::today()).unwrap();
        c.save(&clients).unwrap();
        let ToRelay::Tickets { tickets } = told(&mut relay) else { panic!() };
        assert_eq!(tickets.len(), 1);
        // a file that cannot be read takes nobody's ticket back
        std::fs::write(&clients, "no TOML").unwrap();
        thread::sleep(LOOK + Duration::from_millis(500));
        c.add("laptop", paxon_link::clients::today()).unwrap();
        c.save(&clients).unwrap();
        let ToRelay::Tickets { tickets } = told(&mut relay) else { panic!() };
        assert_eq!(tickets.len(), 2);
        // refused: again after the shortest pause
        let refused = Instant::now();
        tell(&mut relay, &FromRelay::Refused { reason: Reason::Busy });
        let mut relay = log_in(&listener);
        assert!(refused.elapsed() >= Duration::from_secs(AGAIN[0]));
        assert!(refused.elapsed() < Duration::from_secs(AGAIN[0]) + SOON);
        rest();
        let begun = Instant::now();
        drop(link);
        assert!(matches!(relay.read(), Ok(Message::Close(_))));
        assert!(begun.elapsed() < SOON);
    }
}
