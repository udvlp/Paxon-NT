//! The relay server: WebSockets on tokio, all state in memory.
//!
//! Paths: [`CORE_PATH`] (a core's control connection), `/connect/<core-id>` (a client),
//! `/session/<session>` (a core's data connection). Requests without a WebSocket upgrade get
//! plain answers: `GET /health` (`ok`, for monitoring), `GET /` (a page naming the relay and its
//! version, for a browser), anything else 404. TLS is the business of a reverse proxy in front
//! (`trust_proxy` takes the client's address from its `X-Forwarded-For`).
//!
//! The log has connection events and counters only, never contents and never addresses; core
//! and session IDs appear shortened. Addresses live only in the counts of the limits, in
//! memory, for as long as their window lasts.

mod limits;
mod opening;
mod programs;
mod push;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use log::{debug, info, warn};
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc, oneshot, watch};
use tokio::time::{sleep, sleep_until, timeout, timeout_at};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::frame::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::{Message, WebSocketConfig};

pub use limits::Limits;
use limits::{IpEntry, IpKey, Throttle};
pub use programs::BuildSettings;
use programs::{Builds, Counts};
pub use push::PushSettings;
use push::{Notification, PER_CORE, Pusher};

use crate::protocol::{
    Bound, CORE_PATH, CoreId, FromRelay, MAX_PUSH, Nonce, Reason, SessionId, TicketHash, ToRelay,
    VERSION, close, decode, encode, nonce, verify_login, verify_session,
};

/// The relay's settings: the command line and the settings file (TOML).
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// The address to listen on.
    pub listen: String,
    /// Take the client's address from the last entry of `X-Forwarded-For` (set this only
    /// behind a reverse proxy that writes it).
    pub trust_proxy: bool,
    pub limits: Limits,
    /// Access to the push service for the notifications of the app; without it there are none.
    pub push: PushSettings,
    /// The keys by which release builds are told from others.
    pub builds: BuildSettings,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            listen: "127.0.0.1:8080".into(),
            trust_proxy: false,
            limits: Limits::default(),
            push: PushSettings::default(),
            builds: BuildSettings::default(),
        }
    }
}

impl Settings {
    /// The settings of a settings file; what it leaves out keeps its default.
    pub fn from_toml(text: &str) -> Result<Settings, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

type Ws = WebSocketStream<TcpStream>;

/// What the relay tells a core's control connection.
enum Control {
    Incoming(SessionId),
    /// The push service no longer knows the device.
    PushGone(String),
    Close(u16),
}

/// A logged-in core.
struct Core {
    /// Which control connection it is (a new login replaces an older one).
    conn: u64,
    ip: IpKey,
    tickets: HashSet<TicketHash>,
    tx: mpsc::UnboundedSender<Control>,
    /// Its places among the notifications under way.
    pushes: Arc<Semaphore>,
}

/// A session, waiting for the core's data connection (`pending`) or running.
struct Session {
    core: CoreId,
    ticket: TicketHash,
    kill: watch::Sender<Option<u16>>,
    pending: Option<oneshot::Sender<Ws>>,
}

/// A core's data and notifications of the day.
#[derive(Default)]
struct Usage {
    day: u64,
    bytes: u64,
    pushes: u32,
}

#[derive(Default)]
struct State {
    cores: HashMap<CoreId, Core>,
    sessions: HashMap<SessionId, Session>,
    usage: HashMap<CoreId, Usage>,
    ips: HashMap<IpKey, IpEntry>,
    next_conn: u64,
}

#[derive(Default)]
struct Stats {
    logins: AtomicU64,
    sessions: AtomicU64,
    bytes: AtomicU64,
    refused: AtomicU64,
    foreign: AtomicU64,
    pushes: AtomicU64,
    /// The programs of the logins and of the clients' sessions.
    cores_programs: Counts,
    clients_programs: Counts,
}

struct Shared {
    limits: Limits,
    trust_proxy: bool,
    state: Mutex<State>,
    stats: Stats,
    pusher: Option<Pusher>,
    builds: Builds,
}

fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn window(&self) -> Duration {
        ms(self.limits.window_ms)
    }

    /// The counts of `ip`, in the current window.
    fn ip<'a>(&self, st: &'a mut State, ip: IpKey) -> &'a mut IpEntry {
        let now = Instant::now();
        let e = st.ips.entry(ip).or_insert_with(|| IpEntry::new(now));
        e.refresh(now, self.window());
        e
    }

    fn blocked(&self, st: &mut State, ip: IpKey) -> bool {
        self.ip(st, ip).failures >= self.limits.failures_per_ip
    }

    fn fail(&self, st: &mut State, ip: IpKey) {
        self.ip(st, ip).failures += 1;
    }

    /// Whether the clients of `ip` are blocked (tickets guessed wrong).
    fn clients_blocked(&self, st: &mut State, ip: IpKey) -> bool {
        self.ip(st, ip).client_failures >= self.limits.failures_per_ip
    }

    /// A core's login: the number of its control connection.
    fn login(
        &self,
        ip: IpKey,
        key: &[u8; 32],
        challenge: &Nonce,
        signature: &[u8; 64],
        tickets: Vec<TicketHash>,
        tx: mpsc::UnboundedSender<Control>,
    ) -> Result<(CoreId, u64), Reason> {
        let l = &self.limits;
        let mut st = self.lock();
        let e = self.ip(&mut st, ip);
        if e.failures >= l.failures_per_ip || e.logins >= l.logins_per_ip {
            return Err(Reason::Limit);
        }
        e.logins += 1;
        if !verify_login(key, challenge, signature) {
            e.failures += 1;
            return Err(Reason::Signature);
        }
        if tickets.len() > l.tickets_per_core {
            return Err(Reason::Limit);
        }
        let id = CoreId::of(key);
        let again_here = st.cores.get(&id).is_some_and(|c| c.ip == ip);
        if !again_here && self.ip(&mut st, ip).cores >= l.cores_per_ip {
            return Err(Reason::Limit);
        }
        let conn = st.next_conn;
        st.next_conn += 1;
        let tickets = tickets.into_iter().collect();
        let core = Core { conn, ip, tickets, tx, pushes: Arc::new(Semaphore::new(PER_CORE)) };
        if let Some(old) = st.cores.insert(id, core) {
            let _ = old.tx.send(Control::Close(close::REPLACED));
            if let Some(e) = st.ips.get_mut(&old.ip) {
                e.cores = e.cores.saturating_sub(1);
            }
        }
        self.ip(&mut st, ip).cores += 1;
        Self::revoke(&mut st, id);
        Ok((id, conn))
    }

    /// The control connection `conn` of `id` has ended.
    fn logout(&self, id: CoreId, conn: u64) {
        let mut st = self.lock();
        if st.cores.get(&id).is_some_and(|c| c.conn == conn) {
            let core = st.cores.remove(&id).expect("checked");
            if let Some(e) = st.ips.get_mut(&core.ip) {
                e.cores = e.cores.saturating_sub(1);
            }
        }
    }

    /// New tickets of a core; false if there are too many.
    fn set_tickets(&self, id: CoreId, conn: u64, tickets: Vec<TicketHash>) -> bool {
        if tickets.len() > self.limits.tickets_per_core {
            return false;
        }
        let mut st = self.lock();
        if let Some(core) = st.cores.get_mut(&id).filter(|c| c.conn == conn) {
            core.tickets = tickets.into_iter().collect();
            Self::revoke(&mut st, id);
        }
        true
    }

    /// Ends the sessions of `id` whose ticket the core no longer knows.
    fn revoke(st: &mut State, id: CoreId) {
        let Some(core) = st.cores.get(&id) else { return };
        for s in st.sessions.values().filter(|s| s.core == id) {
            if !core.tickets.contains(&s.ticket) {
                let _ = s.kill.send(Some(close::REVOKED));
            }
        }
    }

    fn over_quota(&self, st: &State, core: CoreId) -> bool {
        let limit = self.limits.core_bytes_per_day;
        limit > 0 && st.usage.get(&core).is_some_and(|u| u.day == today() && u.bytes >= limit)
    }

    /// Counts a message of `bytes` for `core`; false once the day's data are used up.
    fn charge(&self, core: CoreId, bytes: usize) -> bool {
        self.stats.bytes.fetch_add(bytes as u64, Ordering::Relaxed);
        let limit = self.limits.core_bytes_per_day;
        if limit == 0 {
            return true;
        }
        let day = today();
        let mut st = self.lock();
        let u = st.usage.entry(core).or_default();
        if u.day != day {
            *u = Usage { day, ..Usage::default() };
        }
        u.bytes += (bytes + MESSAGE_COST) as u64;
        u.bytes <= limit
    }

    /// Counts a notification of `core`; false once those of the day are used up.
    fn count_push(&self, core: CoreId) -> bool {
        let day = today();
        let mut st = self.lock();
        let u = st.usage.entry(core).or_default();
        if u.day != day {
            *u = Usage { day, ..Usage::default() };
        }
        u.pushes = u.pushes.saturating_add(1);
        u.pushes <= self.limits.core_pushes_per_day
    }

    /// Passes a notification of `core` on to the push service, within the limits.
    fn notify(&self, core: CoreId, n: Notification) {
        let Some(pusher) = &self.pusher else { return };
        if n.payload.len() > MAX_PUSH || !n.fits() {
            debug!("notification of core {} dropped: not valid", core.short());
            return;
        }
        if !self.count_push(core) {
            debug!("notification of core {} dropped: too many today", core.short());
            return;
        }
        let of_core = self.lock().cores.get(&core).map(|c| (c.tx.clone(), c.pushes.clone()));
        let Some((tx, pushes)) = of_core else { return };
        self.stats.pushes.fetch_add(1, Ordering::Relaxed);
        pusher.send(n, pushes, move |token| {
            let _ = tx.send(Control::PushGone(token));
        });
    }

    /// A client asks for `core` with the ticket hash `ticket`: a waiting session, told to the
    /// core.
    #[allow(clippy::type_complexity)]
    fn open_session(
        &self,
        ip: IpKey,
        core: CoreId,
        ticket: TicketHash,
    ) -> Result<(SessionId, oneshot::Receiver<Ws>, watch::Receiver<Option<u16>>), Reason> {
        let mut st = self.lock();
        if self.clients_blocked(&mut st, ip) {
            return Err(Reason::Limit);
        }
        let known = st.cores.get(&core).map(|c| c.tickets.contains(&ticket));
        match known {
            // a core offline (a core ID is not guessed): not a failure (CC-12)
            None => return Err(Reason::Unreachable),
            Some(false) => {
                self.ip(&mut st, ip).client_failures += 1;
                return Err(Reason::Ticket);
            }
            Some(true) => {}
        }
        if st.sessions.values().filter(|s| s.core == core).count() >= self.limits.sessions_per_core
        {
            return Err(Reason::Busy);
        }
        if self.over_quota(&st, core) {
            return Err(Reason::Limit);
        }
        let id = SessionId::random();
        let (ptx, prx) = oneshot::channel();
        let (ktx, krx) = watch::channel(None);
        let tx = &st.cores[&core].tx;
        if tx.send(Control::Incoming(id)).is_err() {
            return Err(Reason::Unreachable);
        }
        st.sessions.insert(id, Session { core, ticket, kill: ktx, pending: Some(ptx) });
        Ok((id, prx, krx))
    }

    /// The core's data connection for `session`: where to hand it.
    fn take_session(
        &self,
        ip: IpKey,
        session: SessionId,
        key: &[u8; 32],
        challenge: &Nonce,
        signature: &[u8; 64],
    ) -> Result<oneshot::Sender<Ws>, Reason> {
        let mut st = self.lock();
        if self.blocked(&mut st, ip) {
            return Err(Reason::Limit);
        }
        if !verify_session(key, &session, challenge, signature) {
            self.fail(&mut st, ip);
            return Err(Reason::Signature);
        }
        let core = CoreId::of(key);
        let pending =
            st.sessions.get_mut(&session).filter(|s| s.core == core).and_then(|s| s.pending.take());
        match pending {
            Some(p) => Ok(p),
            None => {
                self.fail(&mut st, ip);
                Err(Reason::Session)
            }
        }
    }

    fn end_session(&self, session: SessionId) {
        self.lock().sessions.remove(&session);
    }

    /// Drops what has expired; says how many cores and sessions there are.
    fn tidy(&self) -> (usize, usize) {
        let now = Instant::now();
        let window = self.window();
        let day = today();
        let mut st = self.lock();
        st.ips.retain(|_, e| !e.stale(now, window));
        st.usage.retain(|_, u| u.day == day);
        (st.cores.len(), st.sessions.len())
    }
}

/// Where a connection wants to go.
#[derive(Clone, Copy, Debug)]
enum Route {
    Core,
    Connect(CoreId),
    Session(SessionId),
}

impl Route {
    fn of(path: &str) -> Option<Route> {
        if path == CORE_PATH {
            return Some(Route::Core);
        }
        if let Some(id) = path.strip_prefix("/connect/") {
            return id.parse().ok().map(Route::Connect);
        }
        if let Some(id) = path.strip_prefix("/session/") {
            return id.parse().ok().map(Route::Session);
        }
        None
    }
}

/// Serves on `listener` until `shutdown` completes.
pub async fn serve(
    listener: TcpListener,
    settings: Settings,
    shutdown: impl Future<Output = ()>,
) -> io::Result<()> {
    let pusher = Pusher::new(&settings.push).map_err(io::Error::other)?;
    if pusher.is_some() {
        info!("notifications are passed on");
    }
    let builds = Builds::new(&settings.builds).map_err(io::Error::other)?;
    if builds.known() {
        info!("release builds are told from others");
    }
    let shared = Arc::new(Shared {
        limits: settings.limits.clone(),
        trust_proxy: settings.trust_proxy,
        state: Mutex::default(),
        stats: Stats::default(),
        pusher,
        builds,
    });
    let permits = Arc::new(Semaphore::new(settings.limits.connections));
    // connections per address that have not yet said what they want (behind a proxy, from
    // which all come, counted in `handle` by the address it names, CC-37)
    let openings = Openings { all: Arc::default(), max: settings.limits.opening_per_ip };
    let tidy = tokio::spawn(housekeeping(shared.clone()));
    info!("relay listening on {}", listener.local_addr()?);
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            r = listener.accept() => match r {
                Ok((stream, peer)) => {
                    let Ok(permit) = permits.clone().try_acquire_owned() else {
                        debug!("connection refused: too many connections");
                        continue;
                    };
                    let mut open = None;
                    if !shared.trust_proxy {
                        open = openings.begin(IpKey::of(peer.ip()));
                        if open.is_none() {
                            debug!("connection refused: too many from its address");
                            continue;
                        }
                    }
                    let (shared, openings) = (shared.clone(), openings.clone());
                    tokio::spawn(async move {
                        handle(shared, stream, peer, openings, open).await;
                        drop(permit);
                    });
                }
                Err(e) => {
                    warn!("accept: {e}");
                    sleep(ms(100)).await;
                }
            },
        }
    }
    tidy.abort();
    report(&shared);
    info!("relay stopped");
    Ok(())
}

/// Every minute drops what has expired; every hour logs the counters.
async fn housekeeping(shared: Arc<Shared>) {
    let mut minutes = 0u64;
    loop {
        sleep(Duration::from_secs(60)).await;
        shared.tidy();
        minutes += 1;
        if minutes.is_multiple_of(60) {
            report(&shared);
        }
    }
}

fn report(shared: &Shared) {
    let (cores, sessions) = shared.tidy();
    let s = &shared.stats;
    info!(
        "{cores} cores, {sessions} sessions; since the start {} logins, {} sessions, {} bytes, \
         {} refused, {} notifications, {} sessions not of Paxon",
        s.logins.load(Ordering::Relaxed),
        s.sessions.load(Ordering::Relaxed),
        s.bytes.load(Ordering::Relaxed),
        s.refused.load(Ordering::Relaxed),
        s.pushes.load(Ordering::Relaxed),
        s.foreign.load(Ordering::Relaxed),
    );
    info!(
        "programs since the start: cores {}; clients {}",
        s.cores_programs.text(),
        s.clients_programs.text()
    );
}

/// A relay running on a thread of its own (for tests and embedding); stops when dropped.
pub struct Running {
    addr: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    /// Where it listens.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Stops it; every connection is dropped.
    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.halt();
    }
}

/// Starts a relay on a thread of its own, listening on `settings.listen`.
pub fn spawn(settings: Settings) -> io::Result<Running> {
    let std_listener = std::net::TcpListener::bind(&settings.listen)?;
    std_listener.set_nonblocking(true)?;
    let addr = std_listener.local_addr()?;
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let (stop, stopped) = oneshot::channel::<()>();
    let thread = std::thread::Builder::new().name("paxon-relay".into()).spawn(move || {
        rt.block_on(async move {
            match TcpListener::from_std(std_listener) {
                Ok(l) => {
                    if let Err(e) = serve(l, settings, async { _ = stopped.await }).await {
                        warn!("relay: {e}");
                    }
                }
                Err(e) => warn!("relay: {e}"),
            }
        });
        rt.shutdown_timeout(Duration::from_secs(1));
    })?;
    Ok(Running { addr, stop: Some(stop), thread: Some(thread) })
}

/// The longest request head looked at; a longer one is left to the WebSocket handshake.
const HEAD_LIMIT: usize = 4096;

/// The page at `/` for a browser.
const HOME: &str = concat!(
    "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n",
    "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n",
    "<title>Paxon NT Relay ",
    env!("CARGO_PKG_VERSION"),
    "</title>\n</head>\n<body style=\"font-family: system-ui, sans-serif; margin: 3em\">\n",
    "<p>Paxon NT Relay ",
    env!("CARGO_PKG_VERSION"),
    "</p>\n</body>\n</html>\n"
);

/// What a connection's first request asks for.
#[derive(Debug, PartialEq)]
enum Asked {
    /// A WebSocket upgrade (or a head too long to look at): the handshake decides.
    WebSocket,
    /// `GET /health` (`head`: `HEAD`, without the body).
    Health { head: bool },
    /// `GET /`, the page.
    Home { head: bool },
    /// Any other plain request: 404.
    Other,
    /// Nothing complete in time.
    Nothing,
}

impl Asked {
    /// Reads a complete request head (up to the empty line).
    fn of(head: &[u8]) -> Asked {
        let text = String::from_utf8_lossy(head);
        let mut lines = text.split("\r\n");
        let upgrade = lines.clone().skip(1).any(|l| {
            l.split_once(':').is_some_and(|(k, v)| {
                k.trim().eq_ignore_ascii_case("upgrade")
                    && v.to_ascii_lowercase().contains("websocket")
            })
        });
        if upgrade {
            return Asked::WebSocket;
        }
        let mut first = lines.next().unwrap_or("").split(' ');
        let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
        let head = method == "HEAD";
        if method != "GET" && !head {
            return Asked::Other;
        }
        match target.split('?').next().unwrap_or("") {
            "/health" => Asked::Health { head },
            "/" => Asked::Home { head },
            _ => Asked::Other,
        }
    }
}

/// What the request asks for; looks at its head without taking it.
async fn asked(stream: &TcpStream, within: Duration) -> Asked {
    let deadline = tokio::time::Instant::now() + within;
    let mut buf = vec![0; HEAD_LIMIT];
    let (mut seen, mut pause) = (0, 10);
    loop {
        let n = match timeout_at(deadline, stream.peek(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => n,
            _ => return Asked::Nothing,
        };
        if let Some(end) = buf[..n].windows(4).position(|w| w == b"\r\n\r\n") {
            return Asked::of(&buf[..end]);
        }
        if n == buf.len() {
            return Asked::WebSocket;
        }
        // looking does not wait for more of it: less and less often while nothing comes
        pause = if n > seen { 10 } else { (pause * 2).min(200) };
        seen = n;
        sleep(ms(pause)).await;
    }
}

/// Answers a plain HTTP request and closes.
async fn answer_plain(mut stream: TcpStream, asked: Asked) {
    // read the request's head, so that closing does not reset the connection
    let mut head = Vec::new();
    let mut buf = [0; 512];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < HEAD_LIMIT {
        match timeout(Duration::from_secs(2), stream.read(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => head.extend_from_slice(&buf[..n]),
            _ => return,
        }
    }
    let (status, kind, body, head) = match asked {
        Asked::Health { head } => ("200 OK", "text/plain", "ok\n", head),
        Asked::Home { head } => ("200 OK", "text/html; charset=utf-8", HOME, head),
        _ => ("404 Not Found", "text/plain", "not found\n", false),
    };
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{}",
        body.len(),
        if head { "" } else { body }
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Room to read into, kept by every connection (it grows for a longer message); most are idle.
const READ_BUFFER: usize = 8 * 1024;
/// What waits for a peer that does not read, besides a message under way (`WRITE_WAITING`:
/// the answers to its pings; without a limit they would pile up for as long as it sends).
const WRITE_BUFFER: usize = 8 * 1024;
const WRITE_WAITING: usize = 64 * 1024;

fn ws_config(limits: &Limits) -> WebSocketConfig {
    WebSocketConfig::default()
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(WRITE_BUFFER)
        .max_write_buffer_size(WRITE_BUFFER + WRITE_WAITING + limits.max_frame)
        .max_message_size(Some(limits.max_frame))
        .max_frame_size(Some(limits.max_frame))
}

/// The connections per address that have not yet said what they want.
#[derive(Clone)]
struct Openings {
    all: Arc<Mutex<HashMap<IpKey, usize>>>,
    max: usize,
}

impl Openings {
    /// One more of `ip`; None if there are too many.
    fn begin(&self, ip: IpKey) -> Option<Opening> {
        let mut m = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        let n = m.get(&ip).copied().unwrap_or(0);
        if n >= self.max {
            return None;
        }
        m.insert(ip, n + 1);
        Some(Opening { all: self.all.clone(), ip })
    }
}

/// A connection before its first message; counted until this goes.
struct Opening {
    all: Arc<Mutex<HashMap<IpKey, usize>>>,
    ip: IpKey,
}

impl Drop for Opening {
    fn drop(&mut self) {
        let mut m = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(n) = m.get_mut(&self.ip) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.ip);
            }
        }
    }
}

async fn handle(
    shared: Arc<Shared>,
    stream: TcpStream,
    peer: SocketAddr,
    openings: Openings,
    mut open: Option<Opening>,
) {
    let _ = stream.set_nodelay(true);
    let handshake = ms(shared.limits.handshake_ms);
    match asked(&stream, handshake).await {
        Asked::WebSocket => {}
        Asked::Nothing => return,
        plain => {
            answer_plain(stream, plain).await;
            return;
        }
    }
    let mut route = None;
    let mut forwarded: Option<IpAddr> = None;
    let trust_proxy = shared.trust_proxy;
    let callback = |req: &Request, resp: Response| -> Result<Response, ErrorResponse> {
        route = Route::of(req.uri().path());
        if trust_proxy {
            // the last entry of the last header: the one the proxy added (a proxy may add a
            // header line of its own after the client's, CC-25)
            forwarded = req
                .headers()
                .get_all("x-forwarded-for")
                .iter()
                .next_back()
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit(',').next())
                .and_then(|v| v.trim().parse().ok());
        }
        let refused = |status: StatusCode, why: &str| {
            let mut r = ErrorResponse::new(Some(why.into()));
            *r.status_mut() = status;
            Err(r)
        };
        if route.is_none() {
            return refused(StatusCode::NOT_FOUND, "not found");
        }
        if let Some(ip) = forwarded {
            open = openings.begin(IpKey::of(ip));
            if open.is_none() {
                return refused(StatusCode::TOO_MANY_REQUESTS, "too many connections");
            }
        }
        Ok(resp)
    };
    let accept = tokio_tungstenite::accept_hdr_async_with_config(
        stream,
        callback,
        Some(ws_config(&shared.limits)),
    );
    let Ok(Ok(ws)) = timeout(handshake, accept).await else { return };
    let ip = IpKey::of(forwarded.unwrap_or(peer.ip()));
    match route {
        Some(Route::Core) => core(&shared, ws, ip, open).await,
        Some(Route::Connect(id)) => client(&shared, ws, ip, open, id).await,
        Some(Route::Session(id)) => data(&shared, ws, ip, open, id).await,
        None => {}
    }
}

/// Says something to a peer; false if it has gone or does not take it (does not read).
async fn send(shared: &Shared, ws: &mut Ws, message: &FromRelay) -> bool {
    let sent = ws.send(Message::Binary(encode(message).into()));
    matches!(timeout(ms(shared.limits.handshake_ms), sent).await, Ok(Ok(())))
}

/// What a new connection wants, its first message; `None` if none came in time or it did not
/// read. With it the connection no longer counts as `_open`.
async fn first(shared: &Shared, ws: &mut Ws, _open: Option<Opening>) -> Option<ToRelay> {
    let deadline = tokio::time::Instant::now() + ms(shared.limits.handshake_ms);
    loop {
        match timeout_at(deadline, ws.next()).await {
            Ok(Some(Ok(Message::Binary(b)))) => return decode(&b),
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) => {}
            _ => return None,
        }
    }
}

fn close_frame(code: u16) -> CloseFrame {
    CloseFrame { code: code.into(), reason: "".into() }
}

async fn close_ws(ws: &mut Ws, code: u16) {
    let _ = timeout(Duration::from_secs(1), ws.close(Some(close_frame(code)))).await;
}

async fn refuse(shared: &Shared, mut ws: Ws, reason: Reason) {
    shared.stats.refused.fetch_add(1, Ordering::Relaxed);
    debug!("refused: {reason}");
    let _ = timeout(Duration::from_secs(1), send(shared, &mut ws, &FromRelay::Refused { reason }))
        .await;
    let _ = timeout(Duration::from_secs(1), ws.close(None)).await;
}

fn max_frame(shared: &Shared) -> u32 {
    u32::try_from(shared.limits.max_frame).unwrap_or(u32::MAX)
}

/// A core's control connection.
async fn core(shared: &Shared, mut ws: Ws, ip: IpKey, open: Option<Opening>) {
    let challenge = nonce();
    if !send(shared, &mut ws, &FromRelay::Challenge { version: VERSION, nonce: challenge }).await {
        return;
    }
    let Some(ToRelay::Login { version, key, signature, tickets, program }) =
        first(shared, &mut ws, open).await
    else {
        return refuse(shared, ws, Reason::Protocol).await;
    };
    if version == 0 {
        return refuse(shared, ws, Reason::Version).await;
    }
    let (tx, mut rx) = mpsc::unbounded_channel();
    let (id, conn) = match shared.login(ip, &key, &challenge, &signature, tickets, tx) {
        Ok(c) => c,
        Err(r) => return refuse(shared, ws, r).await,
    };
    shared.stats.logins.fetch_add(1, Ordering::Relaxed);
    let bound = Bound::Login { key: &key, nonce: &challenge };
    let (origin, program) = shared.builds.of(program.as_ref(), bound);
    shared.stats.cores_programs.count(origin);
    info!("core {} logged in, {program}", id.short());
    let mut code = None;
    let push = shared.pusher.is_some();
    if send(shared, &mut ws, &FromRelay::LoggedIn { max_frame: max_frame(shared), push }).await {
        code = control(shared, &mut ws, id, conn, &mut rx).await;
    }
    shared.logout(id, conn);
    if let Some(code) = code {
        close_ws(&mut ws, code).await;
    }
    info!("core {} gone", id.short());
}

/// The control connection after the login: the close code to end it with, if any.
async fn control(
    shared: &Shared,
    ws: &mut Ws,
    id: CoreId,
    conn: u64,
    rx: &mut mpsc::UnboundedReceiver<Control>,
) -> Option<u16> {
    let idle = ms(shared.limits.core_idle_ms);
    let mut seen = tokio::time::Instant::now();
    loop {
        tokio::select! {
            m = timeout_at(seen + idle, ws.next()) => {
                seen = tokio::time::Instant::now();
                match m {
                    Err(_) => return Some(close::IDLE),
                    Ok(None | Some(Err(_)) | Some(Ok(Message::Close(_)))) => return None,
                    Ok(Some(Ok(Message::Binary(b)))) => match decode(&b) {
                        Some(ToRelay::Tickets { tickets }) => {
                            if !shared.set_tickets(id, conn, tickets) {
                                return Some(close::PROTOCOL);
                            }
                        }
                        Some(ToRelay::Notify { platform, token, payload }) => {
                            shared.notify(id, Notification { platform, token, payload });
                        }
                        // a newer core's message: not for this relay
                        Some(ToRelay::Unknown) => {}
                        _ => return Some(close::PROTOCOL),
                    },
                    Ok(Some(Ok(Message::Text(_)))) => return Some(close::PROTOCOL),
                    Ok(Some(Ok(_))) => {}
                }
            }
            c = rx.recv() => match c {
                Some(Control::Incoming(session)) => {
                    if !send(shared, ws, &FromRelay::Incoming { session }).await {
                        return None;
                    }
                }
                Some(Control::PushGone(token)) => {
                    if !send(shared, ws, &FromRelay::PushGone { token }).await {
                        return None;
                    }
                }
                Some(Control::Close(code)) => return Some(code),
                None => return Some(close::REPLACED),
            },
        }
    }
}

/// A client asking for its core.
async fn client(shared: &Shared, mut ws: Ws, ip: IpKey, open: Option<Opening>, core: CoreId) {
    let Some(ToRelay::Connect { version, ticket, program }) = first(shared, &mut ws, open).await
    else {
        return refuse(shared, ws, Reason::Protocol).await;
    };
    if version == 0 {
        return refuse(shared, ws, Reason::Version).await;
    }
    let (session, paired, mut kill) = match shared.open_session(ip, core, ticket.hash()) {
        Ok(s) => s,
        Err(r) => return refuse(shared, ws, r).await,
    };
    let core_ws = tokio::select! {
        r = timeout(ms(shared.limits.pairing_ms), paired) => r.ok().and_then(Result::ok),
        _ = kill.changed() => None,
    };
    let Some(core_ws) = core_ws else {
        shared.end_session(session);
        let revoked = *kill.borrow() == Some(close::REVOKED);
        let reason = if revoked { Reason::Ticket } else { Reason::Unreachable };
        return refuse(shared, ws, reason).await;
    };
    let bound = Bound::Connect { core: &core, ticket: &ticket };
    let (origin, program) = shared.builds.of(program.as_ref(), bound);
    shared.stats.clients_programs.count(origin);
    info!("session {} of core {}: client {program}", session.short(), core.short());
    pipe(shared, session, core, ws, core_ws, &mut kill).await;
    shared.end_session(session);
}

/// A core's data connection for `session`.
async fn data(shared: &Shared, mut ws: Ws, ip: IpKey, open: Option<Opening>, session: SessionId) {
    let challenge = nonce();
    if !send(shared, &mut ws, &FromRelay::Challenge { version: VERSION, nonce: challenge }).await {
        return;
    }
    let Some(ToRelay::Accept { version, key, signature }) = first(shared, &mut ws, open).await
    else {
        return refuse(shared, ws, Reason::Protocol).await;
    };
    if version == 0 {
        return refuse(shared, ws, Reason::Version).await;
    }
    match shared.take_session(ip, session, &key, &challenge, &signature) {
        // the client's task runs the session from here
        Ok(to_client) => {
            if let Err(ws) = to_client.send(ws) {
                refuse(shared, ws, Reason::Unreachable).await;
            }
        }
        Err(r) => refuse(shared, ws, r).await,
    }
}

/// Why passing on in one direction ended.
enum Stop {
    /// The side read from has gone (or closed).
    SourceGone,
    /// The side written to has gone.
    TargetGone,
    /// The core's data for the day are used up.
    Quota,
    /// The side read from sent what it must not.
    Protocol,
}

/// What a message costs besides its bytes, a ping too: the frame and the packet around it.
/// Without it empty ones would pass without any limit.
const MESSAGE_COST: usize = 64;

/// A session that runs, for both directions.
struct Passing<'a> {
    shared: &'a Shared,
    session: SessionId,
    core: CoreId,
    start: Instant,
    /// When the last message passed, in milliseconds since `start`.
    last: AtomicU64,
    opening: opening::Opening,
}

impl Passing<'_> {
    /// Another program uses the relay for data of its own: counted and logged, not ended.
    fn foreign(&self) {
        self.shared.stats.foreign.fetch_add(1, Ordering::Relaxed);
        warn!("session {} of core {} is not of Paxon", self.session.short(), self.core.short());
    }
}

/// Passes binary messages from `from` (the client: `from_client`, or the core) to `to`.
async fn forward(
    passing: &Passing<'_>,
    from_client: bool,
    from: &mut SplitStream<Ws>,
    to: &mut SplitSink<Ws, Message>,
    throttle: &mut Throttle,
) -> Stop {
    let Passing { shared, core, start, last, opening, .. } = passing;
    let mut first = true;
    loop {
        let m = match from.next().await {
            Some(Ok(m)) => m,
            Some(Err(WsError::Capacity(_))) => return Stop::Protocol,
            _ => return Stop::SourceGone,
        };
        let (bytes, passed_on) = match m {
            Message::Binary(b) => (b.len(), Some(b)),
            Message::Ping(b) | Message::Pong(b) => (b.len(), None),
            Message::Close(_) => return Stop::SourceGone,
            Message::Text(_) => {
                if opening.foreign() {
                    passing.foreign();
                }
                return Stop::Protocol;
            }
            Message::Frame(_) => continue,
        };
        if let Some(b) = &passed_on
            && std::mem::take(&mut first)
            && opening.first(from_client, b)
        {
            passing.foreign();
        }
        let now = Instant::now();
        if passed_on.is_some() {
            last.store(now.duration_since(*start).as_millis() as u64, Ordering::Relaxed);
        }
        if !shared.charge(*core, bytes) {
            return Stop::Quota;
        }
        let wait = throttle.take(bytes + MESSAGE_COST, now);
        if !wait.is_zero() {
            sleep(wait).await;
        }
        if let Some(b) = passed_on
            && to.send(Message::Binary(b)).await.is_err()
        {
            return Stop::TargetGone;
        }
    }
}

/// Returns once nothing has passed for `limit`.
async fn idle(last: &AtomicU64, start: Instant, limit: Duration) {
    loop {
        let due = start + ms(last.load(Ordering::Relaxed)) + limit;
        if Instant::now() >= due {
            return;
        }
        sleep_until(due.into()).await;
    }
}

/// The close codes for the client and the core when one direction stopped; `forward` tells
/// whether it ran from the client to the core.
fn codes(stop: Stop, from_client: bool) -> (Option<u16>, Option<u16>) {
    let (source, target) = match stop {
        Stop::SourceGone => (None, Some(close::PEER_GONE)),
        Stop::TargetGone => (Some(close::PEER_GONE), None),
        Stop::Quota => (Some(close::QUOTA), Some(close::QUOTA)),
        Stop::Protocol => (Some(close::PROTOCOL), Some(close::PEER_GONE)),
    };
    if from_client { (source, target) } else { (target, source) }
}

/// Runs a session between the client `a` and the core `b` until it ends.
async fn pipe(
    shared: &Shared,
    session: SessionId,
    core: CoreId,
    mut a: Ws,
    mut b: Ws,
    kill: &mut watch::Receiver<Option<u16>>,
) {
    let ready = FromRelay::Ready { max_frame: max_frame(shared) };
    if !send(shared, &mut a, &ready).await || !send(shared, &mut b, &ready).await {
        close_ws(&mut a, close::PEER_GONE).await;
        close_ws(&mut b, close::PEER_GONE).await;
        return;
    }
    shared.stats.sessions.fetch_add(1, Ordering::Relaxed);
    info!("session {} of core {} started", session.short(), core.short());
    let l = &shared.limits;
    let start = Instant::now();
    let opening = opening::Opening::default();
    let passing = Passing { shared, session, core, start, last: AtomicU64::new(0), opening };
    let mut up = Throttle::new(l.session_bytes_per_second, l.max_frame, start);
    let mut down = Throttle::new(l.session_bytes_per_second, l.max_frame, start);
    let (mut a_tx, mut a_rx) = a.split();
    let (mut b_tx, mut b_rx) = b.split();
    let (to_a, to_b) = tokio::select! {
        s = forward(&passing, true, &mut a_rx, &mut b_tx, &mut up) => codes(s, true),
        s = forward(&passing, false, &mut b_rx, &mut a_tx, &mut down) => codes(s, false),
        _ = kill.changed() => {
            let code = kill.borrow().unwrap_or(close::PEER_GONE);
            (Some(code), Some(code))
        }
        _ = idle(&passing.last, start, ms(l.session_idle_ms)) => {
            (Some(close::IDLE), Some(close::IDLE))
        }
    };
    let one_second = Duration::from_secs(1);
    for (tx, code) in [(&mut a_tx, to_a), (&mut b_tx, to_b)] {
        if let Some(code) = code {
            let _ = timeout(one_second, tx.send(Message::Close(Some(close_frame(code))))).await;
        }
    }
    info!(
        "session {} of core {} ended after {} s",
        session.short(),
        core.short(),
        start.elapsed().as_secs()
    );
}
