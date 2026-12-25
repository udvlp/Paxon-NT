//! The client's side of a core in a process of its own: [`RemoteLink`], a
//! [`CoreLink`] over a WebSocket ([`proto`], [`crate::transport`]), and [`connect_local`], which
//! finds the core of a settings
//! file by its lock file or starts it (`paxon-core` next to the program) and connects with the
//! local key. A connection lost without the core's end is made again: the link tries every few
//! seconds (a local core that is gone is started again) and counts the connections
//! ([`LinkState::generation`]); the client then asks for the state again.

use std::io;
use std::net::Shutdown;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, CoreLink, Event, LinkState, RequestId, Waker};
use proto::stream::{self, Receiver, Sender};
use proto::wire::WriteMessage;
use proto::{Hello, Key, Role, ToClient, ToCore};

use crate::clients::{LOCAL, sibling};
use crate::lock::{self, CoreInfo};
use crate::relay;
use crate::server::{HANDSHAKE, HEARTBEAT, SILENCE};
use crate::transport::{self, Closer, Reader, Transport};
use crate::version;

/// The halves of a connection.
type In = Box<dyn Reader>;
type Out = Box<dyn WriteMessage + Send>;
use paxon_relay::protocol::CoreId;

/// How long a core started here has to write its lock file, and how long the end of a core
/// is waited for.
const START: Duration = Duration::from_secs(15);
const END: Duration = Duration::from_secs(30);
/// How long a connection to a core may take to be made.
const CONNECT: Duration = Duration::from_secs(5);
/// The waits between the tries to connect again: longer each time, up to the last.
const AGAIN: [Duration; 4] = [
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];
/// The wait after a core refused the key: longer than a core blocks an address after
/// failures ([`crate::server::BLOCK`]), so that a window whose key was taken away does not
/// lock out the others behind its address (CC-22).
const REFUSED: Duration = Duration::from_secs(120);

/// The core connected to.
#[derive(Clone)]
enum Target {
    /// The core of a settings file on this computer, started from `program` if it is not
    /// running and the core of the system service (its settings `service`) is not either;
    /// `on_service`: the link is on the service's core.
    Local {
        program: PathBuf,
        settings: PathBuf,
        service: Option<PathBuf>,
        on_service: Arc<AtomicBool>,
    },
    /// A core on another computer: at `address` directly (empty: none), else through `relay`.
    Remote { address: String, relay: Option<(String, CoreId)>, name: String, key: Key },
}

/// The events come, the state of the connection.
struct Inbox {
    events: Vec<Event>,
    state: LinkState,
    /// The core has said it ends, or it was told to: its going is no loss, it is not
    /// connected to again.
    ending: bool,
    /// The connection has ended for good (ending, or the link dropped).
    closed: bool,
}

/// The connection being used: what goes to its writer and its end (to end the reader).
struct Conn {
    /// To the connection's writer thread: the window never waits for the network (CC-13).
    out: mpsc::Sender<ToCore<Command>>,
    /// The commands given to the writer and not yet written.
    unwritten: Arc<AtomicUsize>,
    closer: Closer,
    /// The core's program version.
    program: String,
    /// The name of the core's computer, as it told it.
    computer: String,
    /// The commands and devices beyond the protocol version that the core knows (K-1).
    knows: paxcore::knows::Knows,
}

impl Conn {
    /// Gives `command` to the writer; false: the connection has ended.
    fn send(&self, command: Command) -> bool {
        self.unwritten.fetch_add(1, Ordering::SeqCst);
        self.out.send(ToCore::Command { command }).is_ok()
    }
}

struct Shared {
    inbox: Mutex<Inbox>,
    changed: Condvar,
    conn: Mutex<Option<Conn>>,
    /// What a connection that broke needs to resume ([`Command::Resume`]).
    resume: Mutex<Resume>,
    /// The link has been dropped: the threads end.
    done: AtomicBool,
    /// Asked to try again now ([`CoreLink::try_now`]): the pause ends, the waits start anew.
    now: AtomicBool,
    target: Target,
    wake: Waker,
}

/// What resuming after a broken connection needs: the run of the core and the last event
/// had; the client's subscription to give the new connection; the commands not answered yet
/// (with one of them lost, the client asks for the state anew).
#[derive(Default)]
struct Resume {
    run: Option<u64>,
    last: u64,
    subscribe: Option<Command>,
    pending: std::collections::HashSet<paxcore::RequestId>,
    /// A command may not have reached the core: sent without a connection, or not written
    /// when it broke. The client asks for the state anew, so that it shows the core's
    /// (CC-16).
    lost: bool,
}

impl Shared {
    fn resume(&self) -> MutexGuard<'_, Resume> {
        self.resume.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The connection is new to the client: it asks for the state again.
    fn new_generation(&self) {
        {
            let mut r = self.resume();
            r.pending.clear();
            r.lost = false;
        }
        let mut i = self.inbox();
        i.state.generation = i.state.generation.wrapping_add(1);
        self.notify(i);
    }

    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.inbox.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn conn(&self) -> MutexGuard<'_, Option<Conn>> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn quit(&self) -> bool {
        self.done.load(Ordering::SeqCst) || self.inbox().ending
    }

    /// Something has changed: the waiting are told, the window woken.
    fn notify(&self, inbox: MutexGuard<'_, Inbox>) {
        self.changed.notify_all();
        drop(inbox);
        (self.wake)();
    }
}

/// A core in another process, over TCP.
pub struct RemoteLink {
    shared: Arc<Shared>,
}

/// This client's [`Hello`].
fn hello() -> Hello {
    // the events and devices beyond the protocol version that this client knows (K-1)
    let mut knows = paxcore::knows::knows(Event::BEYOND);
    knows.extend(paxcore::knows::knows(paxcore::knows::DEVICES));
    knows.push(paxcore::knows::KISS_SETTINGS.into());
    knows.push(paxcore::knows::CIV_PTT.into());
    knows.push(paxcore::knows::SOUND_CHANNELS.into());
    knows.push(paxcore::knows::MONITOR_FILTER.into());
    knows.push(paxcore::knows::AWAY_GREETING.into());
    knows.push(paxcore::knows::NODE_PORTS.into());
    knows.push(paxcore::knows::NODE_CONVERS.into());
    Hello { program: version::RELEASE.into(), name: computer_name(), knows, ..Hello::default() }
}

/// This computer's name (its host name without the domain, in lower case: `oscar` of
/// `OSCAR.example.org`); empty if the system tells none. `HOSTNAME` is a variable of the shell, not of a program
/// started from the desktop: on Unix the system is asked.
pub fn computer_name() -> String {
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    #[cfg(unix)]
    let name = {
        let mut buf = [0u8; 256];
        // SAFETY: the buffer and its length; the name ends with a NUL within it, or is cut
        let ok = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } == 0;
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        if ok { String::from_utf8_lossy(&buf[..end]).into_owned() } else { String::new() }
    };
    #[cfg(not(any(windows, unix)))]
    let name = String::new();
    short_host(&name)
}

/// A host name without its domain, in lower case (Windows tells it in capitals).
fn short_host(name: &str) -> String {
    name.trim().split('.').next().unwrap_or_default().to_lowercase()
}

/// Why an update request got no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateRequestError {
    /// The core closed: it is older than update requests (before 4.0.4035).
    TooOld,
    /// Not reached, a key it does not take, or another failure.
    Failed(String),
}

impl std::fmt::Display for UpdateRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateRequestError::TooOld => {
                f.write_str("the core is too old to be updated from here")
            }
            UpdateRequestError::Failed(e) => f.write_str(e),
        }
    }
}

/// Why no connection to a core was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// The core at `at` speaks another protocol version, `newer` than this program's or
    /// older; `program`, its program version if it told: one side is to be updated.
    Version {
        at: String,
        newer: bool,
        protocol: u16,
        program: String,
    },
    /// The core at `at` does not know the key.
    UnknownKey {
        at: String,
    },
    /// The core of this computer that the window started did not start, and told why.
    Start(crate::failed::StartFailure),
    /// The system service's core of the settings `settings` runs, but this user may not read
    /// its key: not (yet) in its group (K-11).
    ServiceHidden {
        settings: PathBuf,
    },
    Other(String),
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnectError::Version { at, protocol, program, .. } if program.is_empty() => {
                write!(f, "{at}: protocol version {protocol}")
            }
            ConnectError::Version { at, protocol, program, .. } => {
                write!(f, "{at}: protocol version {protocol} (Paxon NT {program})")
            }
            ConnectError::UnknownKey { at } => write!(f, "{at}: unknown key"),
            ConnectError::Start(failure) => write!(f, "{failure}"),
            ConnectError::ServiceHidden { settings } => write!(
                f,
                "the service core of {} runs, but this user may not read its key (a member of \
                 its group after logging in again)",
                settings.display()
            ),
            ConnectError::Other(e) => f.write_str(e),
        }
    }
}

impl From<String> for ConnectError {
    fn from(e: String) -> ConnectError {
        ConnectError::Other(e)
    }
}

/// Connects to `target`: its address, the connection and what it reads from.
fn open(target: &Target) -> Result<(String, Conn, Receiver<In>), ConnectError> {
    match target {
        Target::Local { program, settings, service, on_service } => match lock::running(settings) {
            Some(info) => {
                let begun = Instant::now();
                // a newer core is not stopped by an older window: this program is the one to
                // be updated (CC-15); with its protocol it serves the window
                let newer = update::newer(&info.program, version::RELEASE).is_some();
                if info.program == version::RELEASE || newer {
                    let tried = open_at(&info.address.to_string(), LOCAL, &info.key);
                    if tried.is_ok() || newer {
                        return tried;
                    }
                }
                // an older core (still running after an update) of the user's service is
                // restarted by it
                if crate::service::restart_user_core(info.pid)
                    && let Some(now) = lock::running(settings)
                    && now.pid != info.pid
                    && update::newer(version::RELEASE, &now.program).is_none()
                {
                    return open_at(&now.address.to_string(), LOCAL, &now.key);
                }
                // another is stopped, one that is ending (no longer listening) waited for; then
                // one started
                let info = lock::running(settings).unwrap_or(info);
                let _ = pull_brake(&info);
                wait_ended(settings, begun);
                open_started(program, settings)
            }
            // the core of the system service, if it runs and this user may read its lock
            // file (K-11), before one of its own is started; once the window is on it, it waits
            // for it (its service manager starts it again) and starts no second core
            None => match service.as_deref().map(|s| (s, lock::running(s))) {
                Some((_, Some(info))) => {
                    on_service.store(true, Ordering::SeqCst);
                    open_at(&info.address.to_string(), LOCAL, &info.key)
                }
                // (no second core beside it: devices and ports are the service's); a folder
                // this user may not look into is the service manager's to tell (every package
                // creates it, the service switched on or not)
                Some((s, None))
                    if lock::hidden(s).unwrap_or_else(|| {
                        crate::service::active(crate::service::Scope::System)
                    }) =>
                {
                    Err(ConnectError::ServiceHidden { settings: s.to_path_buf() })
                }
                _ if on_service.load(Ordering::SeqCst) => Err(ConnectError::Other(format!(
                    "the service core of {} is not running",
                    service.as_deref().unwrap_or(settings).display()
                ))),
                _ => open_started(program, settings),
            },
        },
        Target::Remote { address, relay, name, key } => {
            // directly first (the same network), then through the relay
            let direct = if address.is_empty() { None } else { Some(open_at(address, name, key)) };
            match (direct, relay) {
                (Some(Ok(done)), _) => Ok(done),
                (direct, Some((url, core))) => {
                    let through = format!("relay {}", short_url(url));
                    let session = relay::client(url, core, key, LIMITS.handshake)
                        .map_err(|e| format!("{through}: {e}"))?;
                    open_on(session, &through, name, key, LIMITS).map_err(|e| match (direct, e) {
                        // the version tells what to do, wherever it came from
                        (Some(Err(d @ ConnectError::Version { .. })), _)
                        | (_, d @ ConnectError::Version { .. }) => d,
                        (Some(Err(d)), e) => ConnectError::Other(format!("{d}; {e}")),
                        (_, e) => e,
                    })
                }
                (Some(Err(e)), None) => Err(e),
                (None, None) => Err(ConnectError::Other("no address".into())),
            }
        }
    }
}

/// The relay's host (and port) without the scheme, for the status line.
fn short_url(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// Connects to the core at `address` ([`transport::address`]) with the key `name`.
fn open_at(
    address: &str,
    name: &str,
    key: &Key,
) -> Result<(String, Conn, Receiver<In>), ConnectError> {
    let shown = transport::shown(address);
    let t = transport::dial(address, CONNECT, LIMITS.handshake, LIMITS.silence)?;
    open_on(t, &shown, name, key, LIMITS)
}

/// How long the window waits for its core (CC-13).
#[derive(Clone, Copy)]
struct Limits {
    /// For the whole handshake.
    handshake: Duration,
    /// Then: a connection silent for longer is lost (the core sends heartbeats), and so is
    /// one that takes no more in that time.
    silence: Duration,
}

const LIMITS: Limits = Limits { handshake: HANDSHAKE, silence: SILENCE };

/// The handshake with the core on `transport` (reached at `address`) with the key `name`; a
/// core that hangs does not hold the window (its reads wait at most `limits.handshake`).
fn open_on(
    transport: Transport,
    address: &str,
    name: &str,
    key: &Key,
    limits: Limits,
) -> Result<(String, Conn, Receiver<In>), ConnectError> {
    let Transport { reader, writer, closer } = transport;
    let c =
        stream::connect(reader, writer, Role::Desktop, (name, key), &hello()).map_err(
            |e| match e {
                proto::Error::Version { protocol, program } => ConnectError::Version {
                    at: address.to_string(),
                    newer: protocol > proto::VERSION,
                    protocol,
                    program,
                },
                proto::Error::UnknownKey(_) => ConnectError::UnknownKey { at: address.into() },
                e => ConnectError::Other(format!("{address}: {e}")),
            },
        )?;
    let program = c.hello.program.clone();
    let computer = c.hello.name.clone();
    let knows = c.hello.knows.iter().cloned().collect();
    // then a connection silent for longer than the core's heartbeats allow is lost (CC-13)
    c.receiver.get_ref().lift(limits.silence);
    let unwritten = Arc::new(AtomicUsize::new(0));
    let out = writer_thread(c.sender, closer.clone(), unwritten.clone());
    Ok((address.to_string(), Conn { out, unwritten, closer, program, computer, knows }, c.receiver))
}

/// The thread that writes what the client sends; a write that does not go through in time
/// ([`Limits::silence`]) ends the connection (the reader then sees it lost).
fn writer_thread(
    mut sender: Sender<Out>,
    closer: Closer,
    unwritten: Arc<AtomicUsize>,
) -> mpsc::Sender<ToCore<Command>> {
    let (tx, rx) = mpsc::channel::<ToCore<Command>>();
    thread::spawn(move || {
        for m in rx {
            match sender.send(&m) {
                Ok(()) => {}
                // (nothing went: the connection goes on, CC-31)
                Err(proto::Error::Encode(_)) => {}
                Err(_) => {
                    closer.shutdown(Shutdown::Both);
                    break;
                }
            }
            if matches!(m, ToCore::Command { .. }) {
                unwritten.fetch_sub(1, Ordering::SeqCst);
            }
        }
    });
    tx
}

/// How long the core's settings are waited for ([`RemoteLink::core_settings`]).
const SETTINGS_WAIT: Duration = Duration::from_secs(10);

/// Asks the local core of `info` to stop, whatever version it is (the emergency brake); its
/// links are kept.
pub fn pull_brake(info: &CoreInfo) -> Result<(), String> {
    let t = transport::dial(&info.address.to_string(), CONNECT, CONNECT, CONNECT)?;
    let stopped = stream::stop(t.reader, t.writer, &info.key).map_err(|e| e.to_string());
    t.closer.shutdown(Shutdown::Both);
    stopped
}

/// Ends the core of `settings` if it runs (its links kept) and waits until it has ended: the
/// window's own core gives way to a service being set up (K-8).
pub fn end_core(settings: &Path) -> Result<(), String> {
    let Some(info) = lock::running(settings) else { return Ok(()) };
    let begun = Instant::now();
    pull_brake(&info)?;
    wait_ended(settings, begun);
    match lock::running(settings) {
        Some(_) => Err(format!("the core of {} does not end", settings.display())),
        None => Ok(()),
    }
}

/// Waits until the core of `settings` has ended (its lock file is gone), at most [`END`] from
/// `begun`.
fn wait_ended(settings: &Path, begun: Instant) {
    while lock::running(settings).is_some() && begun.elapsed() < END {
        thread::sleep(Duration::from_millis(50));
    }
}

impl RemoteLink {
    /// The core's settings (the text of its settings file, [`Command::CoreSettings`]), waited
    /// for; None if the core does not answer in time or could not read them. Other events stay.
    pub fn core_settings(&self) -> Option<String> {
        const ASK: RequestId = RequestId(u32::MAX);
        if !CoreLink::send(self, Command::CoreSettings { request: ASK }) {
            return None;
        }
        let begun = Instant::now();
        let mut inbox = self.shared.inbox();
        loop {
            let answer = inbox
                .events
                .iter()
                .position(|e| matches!(e, Event::CoreSettings { request, .. } if *request == ASK));
            if let Some(i) = answer {
                let Event::CoreSettings { settings, .. } = inbox.events.remove(i) else {
                    return None;
                };
                return Some(settings).filter(|s| !s.is_empty());
            }
            let left = SETTINGS_WAIT.checked_sub(begun.elapsed())?;
            if inbox.closed {
                return None;
            }
            inbox =
                self.shared.changed.wait_timeout(inbox, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Connects to the core at `address` with the key named `name`; `wake` is called whenever
    /// events have come or the connection has changed (from the link's threads).
    pub fn connect(
        address: &str,
        key: (&str, &Key),
        wake: Waker,
    ) -> Result<RemoteLink, ConnectError> {
        let (name, key) = (key.0.to_string(), key.1.clone());
        let address = address.to_string();
        RemoteLink::start(Target::Remote { address, relay: None, name, key }, wake)
    }

    /// Connects to the core `core` through the relay `url` with the key named `name`.
    pub fn connect_relay(
        url: &str,
        core: &CoreId,
        key: (&str, &Key),
        wake: Waker,
    ) -> Result<RemoteLink, ConnectError> {
        let (name, key) = (key.0.to_string(), key.1.clone());
        let relay = Some((url.to_string(), *core));
        RemoteLink::start(Target::Remote { address: String::new(), relay, name, key }, wake)
    }

    fn start(target: Target, wake: Waker) -> Result<RemoteLink, ConnectError> {
        let (address, conn, receiver) = open(&target)?;
        let local = matches!(target, Target::Local { .. });
        let program = conn.program.clone();
        let state =
            LinkState { address, local, connected: true, generation: 0, program, refused: false };
        let shared = Arc::new(Shared {
            inbox: Mutex::new(Inbox { events: Vec::new(), state, ending: false, closed: false }),
            changed: Condvar::new(),
            conn: Mutex::new(Some(conn)),
            resume: Mutex::new(Resume::default()),
            done: AtomicBool::new(false),
            now: AtomicBool::new(false),
            target,
            wake,
        });
        {
            let shared = shared.clone();
            thread::spawn(move || read(&shared, receiver));
        }
        {
            let shared = shared.clone();
            thread::spawn(move || heartbeat(&shared));
        }
        Ok(RemoteLink { shared })
    }

    /// Ends the core (for all its clients) and waits for its last events; a local core also
    /// until it has written its settings (its lock file is gone).
    pub fn stop_core(self, keep_links: bool) -> Vec<Event> {
        self.shared.inbox().ending = true;
        self.send(Command::Shutdown { keep_links });
        let begun = Instant::now();
        let mut events = Vec::new();
        {
            let mut i = self.shared.inbox();
            loop {
                let stopped = i.events.iter().any(|e| matches!(e, Event::Stopped { .. }));
                events.append(&mut i.events);
                if stopped || !i.state.connected || begun.elapsed() > END {
                    break;
                }
                i = self
                    .shared
                    .changed
                    .wait_timeout(i, Duration::from_millis(200))
                    .map(|r| r.0)
                    .unwrap_or_else(|e| e.into_inner().0);
            }
        }
        if let Target::Local { settings, .. } = &self.shared.target {
            wait_ended(settings, begun);
        }
        if !events.iter().any(|e| matches!(e, Event::Stopped { .. })) {
            events.push(Event::Stopped { restart: false });
        }
        events
    }

    /// Breaks the connection as a network would (tests): the link connects again.
    #[doc(hidden)]
    pub fn break_connection(&self) {
        if let Some(c) = self.shared.conn().as_ref() {
            c.closer.shutdown(Shutdown::Both);
        }
    }

    /// Whether the core is connected now.
    pub fn connected(&self) -> bool {
        self.shared.inbox().state.connected
    }

    /// Whether the connection has ended for good (the core has ended).
    pub fn closed(&self) -> bool {
        self.shared.inbox().closed
    }
}

/// Reads the events of the connection; when it breaks without the core's end, connects again
/// and resumes where it was if the core still has what was missed ([`Command::Resume`]), else
/// the client asks for the state anew ([`LinkState::generation`]).
fn read(shared: &Shared, mut receiver: Receiver<In>) {
    // a connection made again, not yet resumed or new
    let mut again = false;
    loop {
        loop {
            let m = receiver.receive::<ToClient<Event>>();
            match m {
                Ok(ToClient::Event { event: Event::Session { run }, .. }) => {
                    let mut r = shared.resume();
                    let same = r.run == Some(run) && r.last > 0 && r.pending.is_empty() && !r.lost;
                    // another run of the core counts its events anew
                    if r.run != Some(run) {
                        r.last = 0;
                    }
                    r.run = Some(run);
                    if again && same {
                        let mut commands = r.subscribe.clone().into_iter().collect::<Vec<_>>();
                        commands.push(Command::Resume { run, after: r.last });
                        drop(r);
                        if let Some(c) = shared.conn().as_mut() {
                            for command in commands {
                                let _ = c.send(command);
                            }
                        }
                    } else if again {
                        drop(r);
                        shared.new_generation();
                    }
                    again = false;
                }
                Ok(ToClient::Event { event: Event::Resumed { complete }, seq }) => {
                    shared.resume().last = seq;
                    if !complete {
                        shared.new_generation();
                    }
                }
                Ok(ToClient::Event { mut event, seq }) => {
                    // a core that does not tell its run: the state anew
                    if std::mem::take(&mut again) {
                        shared.new_generation();
                    }
                    {
                        let mut r = shared.resume();
                        // had already (CC-6)
                        if seq != 0 && seq <= r.last {
                            continue;
                        }
                        r.last = r.last.max(seq);
                        if let Some(request) = event.request_mut() {
                            r.pending.remove(request);
                        }
                    }
                    let mut i = shared.inbox();
                    // a core on another computer that ends without this window asking: the
                    // window stays and connects again once it is back (started anew there,
                    // updated by hand), the connection meanwhile lost
                    if let Event::Stopped { restart } = &mut event
                        && !i.state.local
                        && !i.ending
                    {
                        *restart = true;
                    }
                    // a core that comes back: connect again (CC-2)
                    i.ending |= matches!(event, Event::Stopped { restart: false });
                    i.events.push(event);
                    shared.notify(i);
                }
                Ok(ToClient::Heartbeat | ToClient::Unknown) => {}
                // read and opened, but not understood (a newer core's): passed over, the
                // stream goes on in step (CC-14)
                Err(proto::Error::Decode(e)) => {
                    crate::log::info(format_args!("a message of the core passed over: {e}"));
                }
                Err(_) => {
                    // (gone before the window hears of it: what it sends then is not sent)
                    // what was not written when it broke may be lost
                    if let Some(c) = shared.conn().take()
                        && c.unwritten.load(Ordering::SeqCst) > 0
                    {
                        shared.resume().lost = true;
                    }
                    let mut i = shared.inbox();
                    i.state.connected = false;
                    i.closed = i.ending;
                    shared.notify(i);
                    break;
                }
            }
        }
        // again, after a pause that grows
        let mut tries = 0;
        let mut refused = false;
        receiver = loop {
            let pause = if refused { REFUSED } else { AGAIN[tries.min(AGAIN.len() - 1)] };
            let begun = Instant::now();
            while begun.elapsed() < pause {
                if shared.quit() {
                    let mut i = shared.inbox();
                    i.closed = true;
                    shared.notify(i);
                    return;
                }
                if shared.now.swap(false, Ordering::SeqCst) {
                    tries = 0;
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            tries += 1;
            let opened = open(&shared.target);
            refused = matches!(opened, Err(ConnectError::UnknownKey { .. }));
            {
                // the window says why it does not get through (K-18)
                let mut i = shared.inbox();
                if i.state.refused != refused {
                    i.state.refused = refused;
                    shared.notify(i);
                }
            }
            if let Ok((address, conn, receiver)) = opened {
                let program = conn.program.clone();
                *shared.conn() = Some(conn);
                let mut i = shared.inbox();
                i.state.address = address;
                i.state.program = program;
                i.state.connected = true;
                i.state.refused = false;
                shared.notify(i);
                // resumed or new: told by the first event (Event::Session)
                again = true;
                break receiver;
            }
        };
    }
}

/// A heartbeat every [`HEARTBEAT`], whatever else goes.
fn heartbeat(shared: &Shared) {
    loop {
        let begun = Instant::now();
        while begun.elapsed() < HEARTBEAT {
            if shared.done.load(Ordering::SeqCst) {
                return;
            }
            thread::sleep(Duration::from_millis(250));
        }
        if let Some(c) = shared.conn().as_mut() {
            let _ = c.out.send(ToCore::<Command>::Heartbeat);
        }
    }
}

impl CoreLink for RemoteLink {
    fn try_now(&self) {
        self.shared.now.store(true, Ordering::SeqCst);
    }

    fn send(&self, mut command: Command) -> bool {
        // a command the core does not read is not sent: it would only be passed over (K-1)
        if self.shared.conn().as_ref().is_some_and(|c| !command.known_by(&c.knows)) {
            crate::log::error(format_args!("the core does not know the command {}", command.tag()));
            return true;
        }
        {
            let mut r = self.shared.resume();
            if matches!(command, Command::Subscribe { .. }) {
                r.subscribe = Some(command.clone());
            }
            // (a station change is answered only if it is refused by a core before 4.0.4036)
            if !matches!(command, Command::ChangeStation { .. })
                && let Some(request) = command.request_mut()
            {
                r.pending.insert(*request);
            }
        }
        let sent = self.shared.conn().as_ref().is_some_and(|c| c.send(command));
        if !sent {
            self.shared.resume().lost = true;
        }
        sent
    }

    fn take_events(&self) -> Vec<Event> {
        std::mem::take(&mut self.shared.inbox().events)
    }

    /// Leaves the core: it goes on running for its other clients; a local core started by a
    /// window ends a few seconds after its last client (`--with-clients`) and keeps its links
    /// itself. [`RemoteLink::stop_core`] ends it.
    fn shutdown(self: Box<Self>, _keep_links: bool) -> Vec<Event> {
        self.shared.inbox().ending = true;
        // the commands given last are written before the connection closes (`KeepRunning`
        // of a window that ends), a moment at most
        let begun = Instant::now();
        while self.shared.conn().as_ref().is_some_and(|c| c.unwritten.load(Ordering::SeqCst) > 0)
            && begun.elapsed() < Duration::from_secs(1)
        {
            thread::sleep(Duration::from_millis(10));
        }
        let mut events = self.take_events();
        events.push(Event::Stopped { restart: false });
        events
    }

    fn separate(&self) -> bool {
        true
    }

    fn wait_for_service(&self, wait: bool) {
        if let Target::Local { on_service, .. } = &self.shared.target {
            on_service.store(wait, Ordering::SeqCst);
        }
    }

    fn drives(&self, kind: &config::DeviceKind) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| paxcore::knows::device_known_by(kind, &c.knows))
    }

    fn filters_monitor(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::MONITOR_FILTER))
    }

    fn greets_away(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::AWAY_GREETING))
    }

    fn numbers_ports(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_PORTS))
    }

    fn has_convers(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_CONVERS))
    }

    fn sends_yapp(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::SEND_YAPP))
    }

    fn records_frames(&self) -> bool {
        let command = Command::Frames { request: Default::default(), after: None };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn lists_serial_ports(&self) -> bool {
        let command = Command::SerialPorts { request: Default::default() };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn sends_beacon(&self) -> bool {
        let command = Command::Beacon { beacon: None };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn link_state(&self) -> Option<LinkState> {
        Some(self.shared.inbox().state.clone())
    }

    fn may_end_with_window(&self) -> bool {
        matches!(&self.shared.target, Target::Local { on_service, .. }
            if !on_service.load(Ordering::SeqCst))
    }
}

impl Drop for RemoteLink {
    fn drop(&mut self) {
        self.shared.done.store(true, Ordering::SeqCst);
        if let Some(c) = self.shared.conn().as_ref() {
            c.closer.shutdown(Shutdown::Both);
        }
    }
}

/// `paxon-core` next to this program, if it is there.
pub fn core_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) { "paxon-core.exe" } else { "paxon-core" };
    let p = exe.with_file_name(name);
    p.is_file().then_some(p)
}

/// The core of the settings file `settings`: the one running, else that of the system service
/// with the settings `service` if it runs and its lock file may be read, else one started now
/// from `program`; connected with the local key.
pub fn connect_local(
    program: &Path,
    settings: &Path,
    service: Option<&Path>,
    wake: Waker,
) -> Result<RemoteLink, ConnectError> {
    let target = Target::Local {
        program: program.to_path_buf(),
        settings: settings.to_path_buf(),
        service: service.map(Path::to_path_buf),
        on_service: Arc::default(),
    };
    RemoteLink::start(target, wake)
}

/// The settings of the system service's core that a window with the settings file `settings`
/// takes before it starts a core of its own (K-11): only a window with the user's default
/// settings does.
pub fn service_settings(settings: &Path) -> Option<PathBuf> {
    let service = crate::service::system_config();
    let default = config::Config::default_path()?;
    (settings == default && settings != service).then_some(service)
}

/// Starts the core of `settings` ([`start_local`]) and connects to it. A core that ends right
/// after its lock file was there (the data folder taken: it holds the lock of its settings
/// first) is not reached: then why it did not start, as it wrote it.
fn open_started(
    program: &Path,
    settings: &Path,
) -> Result<(String, Conn, Receiver<In>), ConnectError> {
    let info = start_local(program, settings)?;
    open_at(&info.address.to_string(), LOCAL, &info.key).map_err(|e| {
        // (written as it ends: a moment for it)
        let begun = Instant::now();
        loop {
            if let Some(failure) = crate::failed::take(settings) {
                break ConnectError::Start(failure);
            }
            if begun.elapsed() > Duration::from_secs(1) {
                break e;
            }
            thread::sleep(Duration::from_millis(50));
        }
    })
}

/// Starts `paxon-core` for `settings` (without a console window) and waits for its lock file;
/// ended before, why it did not start, as it wrote it (`failed`).
fn start_local(program: &Path, settings: &Path) -> Result<CoreInfo, ConnectError> {
    crate::failed::clear(settings);
    let mut p = crate::quiet::command(program);
    p.arg("--config").arg(settings).arg("--with-clients");
    p.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = p.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let begun = Instant::now();
    let started = loop {
        if let Some(info) = lock::running(settings) {
            break Ok(info);
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(crate::failed::take(settings).map_or_else(
                || ConnectError::Other(format!("{} ended ({status})", program.display())),
                ConnectError::Start,
            ));
        }
        if begun.elapsed() > START {
            break Err(ConnectError::Other(format!("{} did not start", program.display())));
        }
        thread::sleep(Duration::from_millis(50));
    };
    // waited for when it ends: no zombie on Unix for each core the window starts (CC-40)
    let _ = thread::Builder::new().name("core process".into()).spawn(move || child.wait());
    started
}

/// Which core the window of a settings file runs on (`<stem>-remote.toml` next to the
/// settings, readable by the user only, set in the core switcher): the core of this
/// computer, or one on another computer with the key it gave this client
/// (`paxon-core --add-client NAME`). The other computer's data is kept while the local core
/// is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CoreChoice {
    /// The core on another computer.
    #[serde(default)]
    pub remote: bool,
    /// `computer:port`, or a WebSocket address (`ws://...`, `wss://...`).
    #[serde(default)]
    pub address: String,
    /// The name of the key.
    #[serde(default)]
    pub name: String,
    /// [`Key::to_text`].
    #[serde(default)]
    pub key: String,
    /// The relay the core is reached through when not at `address` (empty: none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    /// The core's ID at the relay.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core: String,
}

impl CoreChoice {
    /// The file of the choice for the settings file `settings`.
    pub fn path(settings: &Path) -> PathBuf {
        sibling(settings, "remote.toml")
    }

    /// The choice for `settings`; none made (or unreadable): the local core.
    pub fn load(settings: &Path) -> CoreChoice {
        std::fs::read_to_string(CoreChoice::path(settings))
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, settings: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        crate::lock::write_private(&CoreChoice::path(settings), text.as_bytes())
    }

    /// The core on the other computer as the window keeps its own files of it (the input
    /// lines): its ID at the relay if it has one, else its address; the same core whether it is
    /// reached at its address or through the relay.
    pub fn place(&self) -> String {
        match self.relay() {
            Some((_, core)) => core.to_string(),
            None => transport::shown(&self.address),
        }
    }

    /// The key, if its text is one.
    pub fn key(&self) -> Option<Key> {
        Key::from_text(&self.key)
    }

    /// The relay and the core's ID there, if both read.
    pub fn relay(&self) -> Option<(String, CoreId)> {
        let url = self.relay.trim();
        if url.is_empty() {
            return None;
        }
        Some((url.to_string(), self.core.trim().parse().ok()?))
    }

    /// The choice an access line gives (the core on another computer).
    pub fn from_access(a: &crate::access::Access) -> CoreChoice {
        let (relay, core) =
            a.relay.as_ref().map(|(r, c)| (r.clone(), c.to_string())).unwrap_or_default();
        CoreChoice {
            remote: true,
            address: a.address.clone().unwrap_or_default(),
            name: a.name.clone(),
            key: Key::from_text(&a.key).map(|k| k.to_text()).unwrap_or_default(),
            relay,
            core,
        }
    }

    /// Asks the core on the other computer to install `version` (an update request): at its
    /// address, else through its relay. Its answer and reason.
    pub fn request_update(
        &self,
        version: &str,
    ) -> Result<(proto::upgrade::Answer, String), UpdateRequestError> {
        use UpdateRequestError::{Failed, TooOld};
        let key = self.key().ok_or_else(|| Failed(format!("{}: no key", self.address)))?;
        // (the core answers once it has looked for the release)
        const ANSWER: Duration = Duration::from_secs(30);
        let ask = |t: Transport, at: &str| {
            let asked = stream::request_update(t.reader, t.writer, (&self.name, &key), version);
            t.closer.shutdown(Shutdown::Both);
            asked.map_err(|e| match e {
                proto::Error::NoUpdate => TooOld,
                e => Failed(format!("{at}: {e}")),
            })
        };
        let address = self.address.trim();
        let direct = if address.is_empty() {
            None
        } else {
            let shown = transport::shown(address);
            Some(
                transport::dial(address, CONNECT, ANSWER, ANSWER)
                    .map_err(Failed)
                    .and_then(|t| ask(t, &shown)),
            )
        };
        match (direct, self.relay()) {
            (Some(Ok(done)), _) => Ok(done),
            (Some(Err(TooOld)), _) => Err(TooOld),
            (direct, Some((url, core))) => {
                let through = format!("relay {}", short_url(&url));
                let session = relay::client(&url, &core, &key, ANSWER)
                    .map_err(|e| Failed(format!("{through}: {e}")))?;
                ask(session, &through).map_err(|e| match (direct, e) {
                    (Some(Err(Failed(d))), Failed(e)) => Failed(format!("{d}; {e}")),
                    (_, e) => e,
                })
            }
            (Some(Err(e)), None) => Err(e),
            (None, None) => Err(Failed("no address".into())),
        }
    }

    /// Connects to the core on the other computer: at its address, else through its relay.
    pub fn connect(&self, wake: Waker) -> Result<RemoteLink, ConnectError> {
        RemoteLink::start(self.target()?, wake)
    }

    /// Tries the core on the other computer as [`CoreChoice::connect`] reaches it and leaves
    /// again at once: what it told of itself, or why it could not be reached.
    pub fn try_core(&self) -> Result<Tried, ConnectError> {
        let (_, conn, _) = open(&self.target()?)?;
        conn.closer.shutdown(Shutdown::Both);
        Ok(Tried { computer: conn.computer, program: conn.program })
    }

    fn target(&self) -> Result<Target, ConnectError> {
        let key = self.key().ok_or_else(|| format!("{}: no key", self.address))?;
        Ok(Target::Remote {
            address: self.address.trim().to_string(),
            relay: self.relay(),
            name: self.name.clone(),
            key,
        })
    }
}

/// What a core on another computer told of itself when it was tried
/// ([`CoreChoice::try_core`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tried {
    /// The name of its computer.
    pub computer: String,
    /// Its program version.
    pub program: String,
}

/// A core on another computer in the window's list of favourites (the core switcher of its
/// title bar): its short name and how it is reached, as in [`CoreChoice`].
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Favorite {
    /// The short name the user gave it.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub address: String,
    /// The name of the key.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core: String,
}

impl Favorite {
    /// The favourite of the core `choice` names, with the short name `label`.
    pub fn of(choice: &CoreChoice, label: &str) -> Favorite {
        Favorite {
            label: label.trim().to_string(),
            address: choice.address.clone(),
            name: choice.name.clone(),
            key: choice.key.clone(),
            relay: choice.relay.clone(),
            core: choice.core.clone(),
        }
    }

    /// The choice of this core.
    pub fn choice(&self) -> CoreChoice {
        CoreChoice {
            remote: true,
            address: self.address.clone(),
            name: self.name.clone(),
            key: self.key.clone(),
            relay: self.relay.clone(),
            core: self.core.clone(),
        }
    }

    /// Whether `choice` names this core, reached the same way with the same key.
    pub fn is(&self, choice: &CoreChoice) -> bool {
        let same = |a: &str, b: &str| a.trim() == b.trim();
        choice.remote
            && same(&self.address, &choice.address)
            && same(&self.name, &choice.name)
            && same(&self.key, &choice.key)
            && same(&self.relay, &choice.relay)
            && same(&self.core, &choice.core)
    }
}

/// A short name for the core `choice` names, until the user gives it one: the computer the
/// core told (`told`), else the host of its address, else the start of its ID at the relay;
/// a host name in lower case.
pub fn default_label(choice: &CoreChoice, told: &str) -> String {
    if !told.trim().is_empty() {
        return told.trim().to_lowercase();
    }
    // `pi`, `pi:7040`, `[::1]:7040`, `ws://pi:7040/x`, `wss://pi.example.org/paxon`; a bare
    // IPv6 address (more than one colon) has no port
    let a = choice.address.trim();
    let a = a.split_once("://").map_or(a, |(_, rest)| rest);
    let a = a.split('/').next().unwrap_or_default();
    let host = match a.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None if a.matches(':').count() == 1 => a.split(':').next().unwrap_or_default(),
        None => a,
    };
    if !host.is_empty() {
        return host.to_lowercase();
    }
    choice.core.trim().chars().take(8).collect()
}

/// The window's favourites (`<stem>-cores.toml` next to the settings, readable by the user
/// only: it holds keys): the cores on other computers it offers in the order the user keeps
/// them. The core of this computer is not among them: it is always offered first.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Favorites {
    #[serde(default)]
    pub cores: Vec<Favorite>,
}

impl Favorites {
    /// The file of the favourites for the settings file `settings`.
    pub fn path(settings: &Path) -> PathBuf {
        sibling(settings, "cores.toml")
    }

    /// The favourites for `settings`. Before there were any (an older version): the core on
    /// another computer chosen in the core switcher, if one was.
    pub fn load(settings: &Path) -> Favorites {
        match std::fs::read_to_string(Favorites::path(settings)) {
            Ok(t) => toml::from_str(&t).unwrap_or_default(),
            Err(_) => {
                let c = CoreChoice::load(settings);
                let known = !c.key.trim().is_empty()
                    && (!c.address.trim().is_empty() || !c.relay.trim().is_empty());
                let cores =
                    if known { vec![Favorite::of(&c, &default_label(&c, ""))] } else { Vec::new() };
                Favorites { cores }
            }
        }
    }

    pub fn save(&self, settings: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        crate::lock::write_private(&Favorites::path(settings), text.as_bytes())
    }

    /// The favourite `choice` names.
    pub fn position(&self, choice: &CoreChoice) -> Option<usize> {
        self.cores.iter().position(|f| f.is(choice))
    }

    /// The short name of the core `choice` names: its favourite's, else [`default_label`].
    pub fn label_of(&self, choice: &CoreChoice) -> String {
        match self.position(choice) {
            Some(i) => self.cores[i].label.clone(),
            None => default_label(choice, ""),
        }
    }

    /// Adds `favorite`, or puts it in the place of the one reached the same way (a new key
    /// for a core that refused the old one); its index.
    pub fn put(&mut self, favorite: Favorite) -> usize {
        let same = |a: &str, b: &str| a.trim() == b.trim();
        let place = self.cores.iter().position(|f| {
            same(&f.address, &favorite.address)
                && same(&f.relay, &favorite.relay)
                && same(&f.core, &favorite.core)
        });
        match place {
            Some(i) => {
                self.cores[i] = favorite;
                i
            }
            None => {
                self.cores.push(favorite);
                self.cores.len() - 1
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};

    use proto::wire::ReadMessage;
    use proto::ws::{WsReader, WsWriter};

    use super::*;

    /// The core's side of a WebSocket from the listener `l`.
    fn accept_ws(l: &TcpListener) -> (WsReader<TcpStream>, WsWriter<TcpStream>) {
        let (s, _) = l.accept().unwrap();
        let (r, w, _) = proto::ws::server(s.try_clone().unwrap(), s, |_| Ok(())).unwrap();
        (r, w)
    }

    /// [`open_on`] to the core at `address` with the key "laptop".
    fn open_with(
        address: &str,
        key: &Key,
        limits: Limits,
    ) -> Result<(String, Conn, Receiver<In>), ConnectError> {
        let t = transport::dial(address, CONNECT, limits.handshake, limits.silence)?;
        open_on(t, address, "laptop", key, limits)
    }

    /// A core tried tells its computer and version and is left at once; one that does not know
    /// the key says so.
    #[test]
    fn a_core_tried_tells_its_computer() {
        let key = Key::from_bytes([5; 32]);
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        let core = thread::spawn(move || {
            let hello = Hello {
                program: "4.0.5000".into(),
                name: "shack".into(),
                knows: vec![],
                ..Hello::default()
            };
            for known in [true, false] {
                let (r, w) = accept_ws(&l);
                let keys = |_: &str| known.then(|| Key::from_bytes([5; 32]));
                if let Ok(stream::Incoming::Client(mut a)) =
                    stream::accept(r, w, keys, &hello, None)
                {
                    // left at once
                    assert!(a.connected.receiver.receive::<ToCore<Command>>().is_err());
                }
            }
        });
        let choice = CoreChoice {
            remote: true,
            address: address.clone(),
            name: "laptop".into(),
            key: key.to_text(),
            ..CoreChoice::default()
        };
        let tried = choice.try_core().unwrap();
        assert_eq!(tried, Tried { computer: "shack".into(), program: "4.0.5000".into() });
        assert!(matches!(choice.try_core(), Err(ConnectError::UnknownKey { .. })));
        core.join().unwrap();
    }

    /// A core of another protocol version: the error says which, and that it is newer or older.
    #[test]
    fn a_core_of_another_version_says_which_side_to_update() {
        for (version, newer) in [(proto::VERSION + 1, true), (proto::VERSION - 1, false)] {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = l.local_addr().unwrap().to_string();
            let core = thread::spawn(move || {
                let (mut r, mut w) = accept_ws(&l);
                assert_eq!(r.read_message(proto::PRELUDE_LEN).unwrap().len(), proto::PRELUDE_LEN);
                let mine = proto::Prelude { version, role: Role::Core };
                w.write_message(&mine.to_bytes()).unwrap();
                w.write_message(b"4.0.9999").unwrap();
                // until the client has read it
                let _ = r.read_message(16);
            });
            let key = Key::from_bytes([1; 32]);
            let e = RemoteLink::connect(&address, ("laptop", &key), Arc::new(|| {})).err().unwrap();
            assert_eq!(
                e,
                ConnectError::Version {
                    at: address.clone(),
                    newer,
                    protocol: version,
                    program: "4.0.9999".into(),
                }
            );
            assert!(e.to_string().contains("Paxon NT 4.0.9999"), "{e}");
            core.join().unwrap();
        }
    }

    /// The short name of a core without one: the computer it told, else its address's host,
    /// else the start of its ID at the relay.
    #[test]
    fn a_core_without_a_short_name_gets_its_host() {
        let at = |a: &str| {
            let c = CoreChoice { remote: true, address: a.into(), ..CoreChoice::default() };
            default_label(&c, "")
        };
        assert_eq!(at("pi"), "pi");
        assert_eq!(at("pi:7040"), "pi");
        assert_eq!(at("192.168.0.34:8888"), "192.168.0.34");
        assert_eq!(at("[::1]:7040"), "::1");
        assert_eq!(at("fe80::1"), "fe80::1");
        assert_eq!(at("wss://pi.example.org/paxon"), "pi.example.org");
        let relayed = CoreChoice {
            remote: true,
            core: "6m3jrlmhm7cphmsmkvyib7j4se".into(),
            ..CoreChoice::default()
        };
        assert_eq!(default_label(&relayed, ""), "6m3jrlmh");
        assert_eq!(default_label(&relayed, " shack "), "shack");
        assert_eq!(default_label(&relayed, "SHACK"), "shack");
        assert_eq!(short_host("XPS17.example.org"), "xps17");
        assert_eq!(short_host("oscar.example.org"), "oscar");
    }

    /// The favourites: taken over once from the core chosen before there were any, then their
    /// own file; one core once, the same way with the same key.
    #[test]
    fn the_favorites_take_over_the_core_chosen_before() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert_eq!(Favorites::load(&settings), Favorites::default());
        let pi = CoreChoice {
            remote: false,
            address: "pi:7040".into(),
            name: "laptop".into(),
            key: "k".repeat(25),
            ..CoreChoice::default()
        };
        pi.save(&settings).unwrap();
        let f = Favorites::load(&settings);
        assert_eq!(f.cores.len(), 1);
        assert_eq!(f.cores[0].label, "pi");
        assert_eq!(f.position(&CoreChoice { remote: true, ..pi.clone() }), Some(0));
        assert_eq!(f.position(&pi), None, "the local core is none of them");
        // once written, the file is theirs: emptied, it stays empty
        Favorites::default().save(&settings).unwrap();
        assert_eq!(Favorites::load(&settings), Favorites::default());
        let mut f = Favorites::default();
        let remote = CoreChoice { remote: true, ..pi.clone() };
        assert_eq!(f.put(Favorite::of(&remote, "Shack")), 0);
        let other = CoreChoice { address: "qth:7040".into(), ..remote.clone() };
        assert_eq!(f.put(Favorite::of(&other, "QTH")), 1);
        assert_eq!(f.put(Favorite::of(&remote, "Shack 2")), 0, "the same core");
        let new_key = CoreChoice { key: "n".repeat(25), ..remote.clone() };
        assert_eq!(f.put(Favorite::of(&new_key, "Shack 2")), 0, "a new key for it");
        assert_eq!(f.position(&remote), None);
        assert_eq!(f.position(&new_key), Some(0));
        f.save(&settings).unwrap();
        let back = Favorites::load(&settings);
        assert_eq!(back, f);
        assert_eq!(back.cores[0].label, "Shack 2");
        assert_eq!(back.cores[1].choice(), other);
    }

    /// A core that hangs holds the window neither in the handshake nor after it (CC-13).
    #[test]
    fn a_silent_core_is_left() {
        use std::io::Read;
        let key = Key::from_bytes([3; 32]);
        let limits =
            Limits { handshake: Duration::from_millis(300), silence: Duration::from_millis(300) };
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        // in the handshake: a core that takes the connection and says nothing
        let silent = thread::spawn({
            let l = l.try_clone().unwrap();
            move || {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read_to_end(&mut Vec::new());
            }
        });
        let begun = Instant::now();
        assert!(open_with(&address, &key, limits).is_err());
        assert!(begun.elapsed() < Duration::from_secs(5));
        silent.join().unwrap();
        // after it: a core that answers the handshake, then sends nothing
        let core = thread::spawn(move || {
            let (r, w) = accept_ws(&l);
            let hello = Hello {
                program: "core".into(),
                name: String::new(),
                knows: vec![],
                ..Hello::default()
            };
            let accepted = stream::accept(r, w, |_| Some(Key::from_bytes([3; 32])), &hello, None);
            let Ok(stream::Incoming::Client(mut a)) = accepted else { panic!() };
            // until the client goes
            let _ = a.connected.receiver.receive::<ToCore<Command>>();
        });
        // (this handshake succeeds, on a busy computer too)
        let limits = Limits { handshake: Duration::from_secs(20), ..limits };
        let (_, _conn, mut receiver) = open_with(&address, &key, limits).unwrap();
        let begun = Instant::now();
        assert!(receiver.receive::<ToClient<Event>>().is_err());
        assert!(begun.elapsed() < Duration::from_secs(5));
        drop(_conn);
        drop(receiver);
        core.join().unwrap();
    }

    /// An event the window cannot read (a newer core's) is passed over; the connection stays
    /// (CC-14).
    #[test]
    fn an_event_the_window_cannot_read_is_passed_over() {
        #[derive(serde::Serialize)]
        #[serde(tag = "t")]
        enum Newer {
            Message { text: u32 },
        }
        let key = Key::from_bytes([4; 32]);
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        let core = thread::spawn(move || {
            let (r, w) = accept_ws(&l);
            let hello = Hello {
                program: "core".into(),
                name: String::new(),
                knows: vec![],
                ..Hello::default()
            };
            let accepted = stream::accept(r, w, |_| Some(Key::from_bytes([4; 32])), &hello, None);
            let Ok(stream::Incoming::Client(a)) = accepted else { panic!() };
            let (mut sender, mut receiver) = (a.connected.sender, a.connected.receiver);
            sender.send(&ToClient::Event { seq: 1, event: Newer::Message { text: 7 } }).unwrap();
            let text = "still here".to_string();
            sender.send(&ToClient::Event { seq: 2, event: Event::Message { text } }).unwrap();
            // until the window goes
            while receiver.receive::<ToCore<Command>>().is_ok() {}
        });
        let link = RemoteLink::connect(&address, ("laptop", &key), Arc::new(|| {})).unwrap();
        let begun = Instant::now();
        let mut got = Vec::new();
        while !got.iter().any(|e| matches!(e, Event::Message { .. })) {
            assert!(begun.elapsed() < Duration::from_secs(5), "{got:?}");
            got.extend(link.take_events());
            thread::sleep(Duration::from_millis(20));
        }
        assert!(link.connected());
        Box::new(link).shutdown(false);
        core.join().unwrap();
    }

    /// A local core newer than the window, of another protocol: the window says so and leaves
    /// it running; an older one is stopped (CC-15).
    #[test]
    fn only_an_older_local_core_is_stopped() {
        for (program, stopped) in ["4.1.9999", "4.0.1"].into_iter().zip([false, true]) {
            let dir = tempfile::tempdir().unwrap();
            let settings = dir.path().join("paxon.toml");
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = l.local_addr().unwrap();
            let lock = lock::CoreLock::take(&settings, addr, program).unwrap();
            // a core of the next protocol: tells its version, or is asked to stop (and ends)
            let core = thread::spawn(move || {
                let _lock = lock;
                let (mut r, mut w) = accept_ws(&l);
                let theirs: [u8; proto::PRELUDE_LEN] =
                    r.read_message(proto::PRELUDE_LEN).unwrap().try_into().unwrap();
                if proto::brake::is_stop(&theirs) {
                    return true;
                }
                let mine = proto::Prelude { version: proto::VERSION + 1, role: Role::Core };
                w.write_message(&mine.to_bytes()).unwrap();
                w.write_message(program.as_bytes()).unwrap();
                let _ = r.read_message(16);
                false
            });
            let target = Target::Local {
                program: dir.path().join("none"),
                settings,
                service: None,
                on_service: Arc::default(),
            };
            let e = open(&target).err().unwrap();
            assert_eq!(core.join().unwrap(), stopped, "{program}");
            if !stopped {
                assert!(matches!(e, ConnectError::Version { newer: true, .. }), "{e:?}");
            }
        }
    }

    #[test]
    fn the_choice_is_kept_next_to_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert!(CoreChoice::path(&settings).ends_with("paxon-remote.toml"));
        assert_eq!(CoreChoice::load(&settings), CoreChoice::default());
        let key = Key::from_bytes([7; 32]);
        let c = CoreChoice {
            remote: true,
            address: "pi:40259".into(),
            name: "laptop".into(),
            key: key.to_text(),
            relay: "wss://relay.example.org".into(),
            core: "6m3jrlmhm7cphmsmkvyib7j4se".into(),
        };
        c.save(&settings).unwrap();
        assert_eq!(CoreChoice::load(&settings), c);
        assert_eq!(c.key(), Some(key));
        assert_eq!(c.relay().map(|r| r.0), Some("wss://relay.example.org".into()));
        // nothing listens there: an error, soon (no relay: nothing goes out to the network)
        let c = CoreChoice { address: "127.0.0.1:1".into(), relay: String::new(), ..c };
        assert!(c.connect(Arc::new(|| {})).is_err());
    }
}
