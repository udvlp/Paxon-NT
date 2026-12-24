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

use std::cell::Cell;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use paxon_relay::protocol::{
    CORE_PATH, CoreId, FromRelay, Identity, SessionId, Ticket, TicketHash, ToRelay, VERSION,
    connect_path, decode, encode, session_path,
};
use proto::wire::{ReadMessage, WriteMessage};
use tungstenite::protocol::Message;

use crate::clients::{Clients, sibling};
use crate::log;
use crate::push::Notification;
use crate::server::{HANDSHAKE, ServerHandle};
use crate::transport::{Close, Reader, Transport};

/// A ping on the control connection at least this often (NAT tables forget quiet links).
const PING: Duration = Duration::from_secs(25);
/// How long the relay may take to answer a step of the login.
const ANSWER: Duration = Duration::from_secs(15);
/// How often the setting and the tickets are looked at.
const LOOK: Duration = Duration::from_secs(2);
/// The pauses before connecting again, growing up to 5 minutes.
const AGAIN: [u64; 8] = [1, 2, 5, 10, 30, 60, 120, 300];
/// The pause of a relay session's pump when nothing moved.
const PUMP_IDLE: Duration = Duration::from_millis(5);
/// The control connection ends when nothing came from the relay for this long (it answers
/// every ping): a connection half open is seen (CC-23).
const SILENT: Duration = Duration::from_secs(2 * 25 + 10);

/// The file of the core's key pair for the relay, for the settings file `settings`.
pub fn identity_path(settings: &Path) -> PathBuf {
    sibling(settings, "relay.key")
}

/// The core's key pair for the relay: read, or made and written (readable by the user only).
pub fn identity(settings: &Path) -> io::Result<Identity> {
    let path = identity_path(settings);
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let key = proto::Key::from_text(text.trim())
                .ok_or_else(|| io::Error::other(format!("{}: not a key", path.display())))?;
            Ok(Identity::from_seed(*key.as_bytes()))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let me = Identity::generate();
            let text = proto::Key::from_bytes(me.seed()).to_text();
            crate::lock::write_private(&path, format!("{text}\n").as_bytes())?;
            Ok(me)
        }
        Err(e) => Err(e),
    }
}

/// The core's ID at the relay if it has a key pair for it already.
pub fn core_id(settings: &Path) -> Option<CoreId> {
    identity_path(settings).exists().then(|| identity(settings).ok()).flatten().map(|i| i.core_id())
}

/// The hashes of the tickets of the clients in the file `path` (the local key has none).
pub fn tickets(path: &Path) -> Vec<TicketHash> {
    let Ok(c) = Clients::load(path) else { return Vec::new() };
    c.clients
        .iter()
        .filter_map(|c| proto::Key::from_text(&c.key))
        .map(|k| Ticket::of(k.as_bytes()).hash())
        .collect()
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
pub struct Outbox(Arc<Mutex<VecDeque<(Instant, Notification)>>>);

/// The notifications that wait at most, and how long (a relay that is away for a moment).
const OUTBOX: usize = 64;
const STALE: Duration = Duration::from_secs(10 * 60);

impl Outbox {
    fn lock(&self) -> std::sync::MutexGuard<'_, VecDeque<(Instant, Notification)>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Hands `n` to the relay as soon as it is there; the oldest go when there are too many.
    pub fn put(&self, n: Notification) {
        let mut o = self.lock();
        if o.len() == OUTBOX {
            o.pop_front();
        }
        o.push_back((Instant::now(), n));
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
    state: Arc<Mutex<RelayState>>,
}

impl RelayLink {
    pub fn start(parts: RelayParts) -> RelayLink {
        let settings = parts.settings.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(RelayState::default()));
        {
            let (stop, state) = (stop.clone(), state.clone());
            thread::spawn(move || run(&parts, &stop, &state));
        }
        RelayLink { settings, stop, state }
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
    }
}

fn set(state: &Mutex<RelayState>, f: impl FnOnce(&mut RelayState)) {
    f(&mut state.lock().unwrap_or_else(|e| e.into_inner()));
}

/// Connects while the setting has a relay, again after a failure with growing pauses.
fn run(parts: &RelayParts, stop: &AtomicBool, state: &Mutex<RelayState>) {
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
            thread::sleep(LOOK);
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
                while begun.elapsed() < pause
                    && !stop.load(Ordering::SeqCst)
                    && (parts.url)().trim() == url
                {
                    thread::sleep(Duration::from_millis(250));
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
    let mut known = tickets(&parts.clients);
    send(&mut ws, &me.login(&nonce, known.clone()))?;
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
    ws.get_ref().tcp().set_read_timeout(Some(Duration::from_millis(500))).map_err(io_text)?;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = ws.close(None);
            return Ok(());
        }
        if looked.elapsed() >= LOOK {
            looked = Instant::now();
            if (parts.url)().trim() != url {
                log::info(format_args!("relay {url}: left (setting changed)"));
                let _ = ws.close(None);
                return Ok(());
            }
            let now = tickets(&parts.clients);
            if now != known {
                send(&mut ws, &ToRelay::Tickets { tickets: now.clone() })?;
                known = now;
            }
        }
        // (a relay that does not pass them on: they are gone)
        for n in parts.outbox.take().into_iter().filter(|_| push) {
            let Notification { platform, token, payload } = n;
            send(&mut ws, &ToRelay::Notify { platform: platform.into(), token, payload })?;
        }
        if pinged.elapsed() >= PING {
            pinged = Instant::now();
            ws.send(Message::Ping(Vec::new().into())).map_err(ws_text)?;
        }
        if heard.elapsed() >= SILENT {
            return Err(format!("nothing from the relay for {} s", SILENT.as_secs()));
        }
        let read = ws.read();
        if read.is_ok() {
            heard = Instant::now();
        }
        match read {
            Ok(Message::Binary(b)) => match decode::<FromRelay>(&b) {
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
            Ok(_) => {}
            Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
            Err(e) => return Err(ws_text(e)),
        }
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

/// Whether a Noise message passes the relay (`max_frame`: its largest message).
fn fits(max_frame: u32) -> Result<(), String> {
    if (max_frame as usize) < proto::noise::NOISE_MAX {
        return Err(format!("the relay passes messages of at most {max_frame} bytes"));
    }
    Ok(())
}

/// Messages for the relay waiting to go: when they are many, the writer waits (and the
/// server's own limit drops a client that does not keep up, CC-24).
const WAITING: usize = 16;

/// What the writer gives the pump.
enum Out {
    Message(Vec<u8>),
    Close,
}

/// How a pumped WebSocket is to end ([`Close`]).
#[derive(Default)]
struct Ends {
    reading: AtomicBool,
    both: AtomicBool,
}

impl Close for Ends {
    fn shutdown(&self, how: Shutdown) {
        match how {
            Shutdown::Read => self.reading.store(true, Ordering::SeqCst),
            Shutdown::Both => self.both.store(true, Ordering::SeqCst),
            // (the writer closes with its close)
            Shutdown::Write => {}
        }
    }
}

/// How long the last messages and the goodbye of a pumped WebSocket may take.
const GOODBYE: Duration = Duration::from_secs(2);

/// The WebSocket `ws` (a relay session, or a core behind TLS) as a [`Transport`]: a thread
/// owns it and passes the messages both ways at once, so that a message still going out to a
/// slow relay does not keep the other way waiting (CC-24). Reads wait until `deadline` from
/// now, then as [`Reader::lift`] says.
fn pumped(ws: Ws, deadline: Duration) -> Transport {
    let (out, todo) = mpsc::sync_channel(WAITING);
    let (came, inbox) = mpsc::sync_channel(WAITING);
    let (pumping, pumped) = mpsc::channel::<()>();
    let ends = Arc::new(Ends::default());
    {
        let ends = ends.clone();
        thread::spawn(move || {
            pump(ws, &todo, came, &ends);
            drop(pumping);
        });
    }
    let reader = Pumped {
        inbox,
        until: Cell::new(Some(Instant::now() + deadline)),
        timeout: Cell::new(deadline),
    };
    Transport {
        reader: Box::new(reader),
        writer: Box::new(PumpWriter { out, pumped }),
        closer: ends,
    }
}

/// Passes the messages of the writer to `ws` and those of `ws` to the reader until one side
/// goes.
fn pump(mut ws: Ws, todo: &Receiver<Out>, came: SyncSender<Vec<u8>>, ends: &Ends) {
    let mut came = Some(came);
    if ws.get_ref().tcp().set_nonblocking(true).is_err() {
        return;
    }
    // a message written to the WebSocket and not yet all out
    let mut unsent = false;
    // a message of the WebSocket the reader has not taken yet
    let mut held: Option<Vec<u8>> = None;
    let closing = loop {
        if ends.both.load(Ordering::SeqCst) {
            break true;
        }
        if ends.reading.load(Ordering::SeqCst) {
            came = None;
        }
        let mut moved = false;
        if !unsent {
            match todo.try_recv() {
                Ok(Out::Message(bytes)) => {
                    moved = true;
                    match ws.write(Message::Binary(bytes.into())) {
                        Ok(()) => {}
                        Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                        Err(_) => break false,
                    }
                    unsent = true;
                }
                Ok(Out::Close) | Err(TryRecvError::Disconnected) => break true,
                Err(TryRecvError::Empty) => {}
            }
        }
        if unsent {
            match ws.flush() {
                Ok(()) => unsent = false,
                Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                Err(_) => break false,
            }
        }
        if let Some(m) = held.take() {
            match came.as_ref().map(|c| c.try_send(m)) {
                Some(Ok(())) => moved = true,
                Some(Err(TrySendError::Full(m))) => held = Some(m),
                // the reader has gone: what comes is passed over
                Some(Err(TrySendError::Disconnected(_))) | None => came = None,
            }
        }
        if held.is_none() {
            match ws.read() {
                Ok(Message::Binary(b)) => {
                    moved = true;
                    held = Some(b.to_vec());
                }
                Ok(Message::Close(_)) => break true,
                Ok(_) => moved = true,
                Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                Err(_) => break false,
            }
        }
        if !moved {
            thread::sleep(PUMP_IDLE);
        }
    };
    if closing {
        // what is written still goes, and the goodbye (or the answer to the peer's)
        let tcp = ws.get_ref().tcp();
        let _ = tcp.set_nonblocking(false);
        let _ = tcp.set_write_timeout(Some(GOODBYE));
        let _ = ws.close(None);
        let _ = ws.flush();
    }
    let _ = ws.get_ref().tcp().shutdown(Shutdown::Both);
}

/// The reading half of a pumped WebSocket.
struct Pumped {
    inbox: Receiver<Vec<u8>>,
    /// The deadline of the handshake, then none.
    until: Cell<Option<Instant>>,
    /// How long a read waits after the handshake.
    timeout: Cell<Duration>,
}

impl ReadMessage for Pumped {
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, proto::Error> {
        let wait = match self.until.get() {
            Some(until) => until.saturating_duration_since(Instant::now()),
            None => self.timeout.get(),
        };
        match self.inbox.recv_timeout(wait) {
            Ok(m) if m.len() > max => Err(proto::Error::TooLarge(m.len())),
            Ok(m) => Ok(m),
            Err(RecvTimeoutError::Timeout) => Err(proto::Error::Io(io::ErrorKind::TimedOut.into())),
            Err(RecvTimeoutError::Disconnected) => {
                Err(proto::Error::Io(io::ErrorKind::ConnectionAborted.into()))
            }
        }
    }
}

impl Reader for Pumped {
    fn lift(&self, timeout: Duration) {
        self.until.set(None);
        self.timeout.set(timeout);
    }
}

/// The writing half of a pumped WebSocket.
struct PumpWriter {
    out: SyncSender<Out>,
    /// Nothing comes here: disconnected once the pump has ended.
    pumped: Receiver<()>,
}

impl WriteMessage for PumpWriter {
    fn write_message(&mut self, message: &[u8]) -> Result<(), proto::Error> {
        self.out
            .send(Out::Message(message.to_vec()))
            .map_err(|_| proto::Error::Io(io::ErrorKind::ConnectionAborted.into()))
    }

    /// Returns once all is out (at most [`GOODBYE`]): a program that ends next takes the pump
    /// with it.
    fn close(&mut self) {
        if self.out.send(Out::Close).is_ok() {
            let _ = self.pumped.recv_timeout(GOODBYE);
        }
    }
}

/// A client's way to the core `core` through the relay `url` with the client key `key`; its
/// reads wait at most `deadline` until lifted.
pub fn client(
    url: &str,
    core: &CoreId,
    key: &proto::Key,
    deadline: Duration,
) -> Result<Transport, String> {
    let mut ws = open(url, &connect_path(core))?;
    send(&mut ws, &ToRelay::Connect { version: VERSION, ticket: Ticket::of(key.as_bytes()) })?;
    match answer(&mut ws)? {
        FromRelay::Ready { max_frame } => fits(max_frame)?,
        m => return Err(unexpected(&m)),
    }
    Ok(pumped(ws, deadline))
}

/// A core at the WebSocket address `url` (`wss://`: behind a reverse proxy with TLS); its reads
/// wait at most `deadline` until lifted.
pub fn direct(url: &str, deadline: Duration) -> Result<Transport, String> {
    Ok(pumped(open(url, "")?, deadline))
}

/// A read that only timed out (nothing came meanwhile).
fn waiting(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

fn io_text(e: io::Error) -> String {
    e.to_string()
}

fn ws_text(e: tungstenite::Error) -> String {
    e.to_string()
}

fn unexpected(m: &FromRelay) -> String {
    match m {
        FromRelay::Refused { reason } => format!("refused: {reason}"),
        m => format!("unexpected answer {m:?}"),
    }
}

type Ws = tungstenite::WebSocket<Conn>;

fn send(ws: &mut Ws, m: &ToRelay) -> Result<(), String> {
    ws.send(Message::Binary(encode(m).into())).map_err(ws_text)
}

/// The relay's next message of its own protocol, within [`ANSWER`].
fn answer(ws: &mut Ws) -> Result<FromRelay, String> {
    ws.get_ref().tcp().set_read_timeout(Some(ANSWER)).map_err(io_text)?;
    loop {
        match ws.read().map_err(ws_text)? {
            Message::Binary(b) => return decode(&b).ok_or_else(|| "unreadable answer".into()),
            Message::Close(_) => return Err("closed by the relay".into()),
            _ => {}
        }
    }
}

/// The connection under the WebSocket: plain (`ws://`) or TLS (`wss://`).
enum Conn {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Conn {
    fn tcp(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(s) if s.conn.is_handshaking() => s.read(buf),
            // reads without writing first what waits to go out (rustls's stream would, and a
            // relay slow to take it would keep the reading waiting, CC-24)
            Conn::Tls(s) => loop {
                match s.conn.reader().read(buf) {
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    r => return r,
                }
                if s.conn.read_tls(&mut s.sock)? == 0 {
                    // (the reader tells whether the peer said goodbye first)
                    return s.conn.reader().read(buf);
                }
                s.conn.process_new_packets().map_err(io::Error::other)?;
            },
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

/// The parts of a relay address: TLS, host, port, path before the relay's own.
#[derive(Debug, PartialEq, Eq)]
pub struct RelayUrl {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub prefix: String,
}

/// Reads a relay address (`wss://relay.example.org`, `ws://192.0.2.1:9454/paxon`).
pub fn parse_url(url: &str) -> Result<RelayUrl, String> {
    let url = url.trim();
    let (tls, rest) = if let Some(r) = url.strip_prefix("wss://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("ws://") {
        (false, r)
    } else {
        return Err(format!("\"{url}\": not ws:// or wss://"));
    };
    let (authority, prefix) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6.split_once(']').ok_or_else(|| format!("\"{url}\": no host"))?;
        (h.to_string(), after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        }
    };
    if host.is_empty() {
        return Err(format!("\"{url}\": no host"));
    }
    let port = match port {
        Some(p) => p.parse().map_err(|_| format!("\"{url}\": port"))?,
        None if tls => 443,
        None => 80,
    };
    let prefix = prefix.trim_end_matches('/');
    let prefix = if prefix.is_empty() { String::new() } else { format!("/{prefix}") };
    Ok(RelayUrl { tls, host, port, prefix })
}

/// rustls with ring and the platform's certificates, made once.
fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            // ring, as the update check (aws-lc-rs needs CMake and NASM)
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            use rustls_platform_verifier::ConfigVerifierExt;
            rustls::ClientConfig::with_platform_verifier().map(Arc::new).map_err(|e| e.to_string())
        })
        .clone()
}

/// A WebSocket to `path` of the relay `url`.
fn open(url: &str, path: &str) -> Result<Ws, String> {
    let u = parse_url(url)?;
    let host = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() };
    let addrs = (u.host.as_str(), u.port).to_socket_addrs().map_err(|e| format!("{host}: {e}"))?;
    let mut last = format!("{host}: no address");
    let mut tcp = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, Duration::from_secs(10)) {
            Ok(s) => {
                tcp = Some(s);
                break;
            }
            Err(e) => last = format!("{a}: {e}"),
        }
    }
    let tcp = tcp.ok_or(last)?;
    let _ = tcp.set_nodelay(true);
    tcp.set_read_timeout(Some(ANSWER)).map_err(io_text)?;
    let conn = if u.tls {
        let name = rustls::pki_types::ServerName::try_from(u.host.clone())
            .map_err(|e| format!("{host}: {e}"))?;
        let c = rustls::ClientConnection::new(tls_config()?, name).map_err(|e| e.to_string())?;
        Conn::Tls(Box::new(rustls::StreamOwned::new(c, tcp)))
    } else {
        Conn::Plain(tcp)
    };
    let scheme = if u.tls { "wss" } else { "ws" };
    let full = format!("{scheme}://{host}:{}{}{path}", u.port, u.prefix);
    match tungstenite::client(full.as_str(), conn) {
        Ok((ws, _)) => Ok(ws),
        Err(tungstenite::HandshakeError::Failure(e)) => Err(format!("{full}: {e}")),
        Err(tungstenite::HandshakeError::Interrupted(_)) => Err(format!("{full}: no answer")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_addresses_read() {
        let u = parse_url("wss://relay.example.org").unwrap();
        assert_eq!(
            u,
            RelayUrl {
                tls: true,
                host: "relay.example.org".into(),
                port: 443,
                prefix: String::new()
            }
        );
        let u = parse_url(" ws://192.0.2.1:9454/paxon/ ").unwrap();
        assert_eq!((u.tls, u.port, u.prefix.as_str()), (false, 9454, "/paxon"));
        assert_eq!(parse_url("ws://[::1]:9454").unwrap().host, "::1");
        assert!(parse_url("http://x").is_err());
        assert!(parse_url("wss://").is_err());
        assert!(parse_url("ws://x:port").is_err());
    }

    #[test]
    fn the_identity_is_made_once_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert!(core_id(&settings).is_none());
        let id = identity(&settings).unwrap().core_id();
        assert_eq!(core_id(&settings), Some(id));
        assert_eq!(identity(&settings).unwrap().core_id(), id);
    }
}
