//! [`RemoteLink`]: a [`CoreLink`] over a WebSocket ([`proto`], [`crate::transport`]). A
//! connection lost without the core's end is made again: the link tries every few seconds (a
//! local core that is gone is started again) and counts the connections
//! ([`LinkState::generation`]); the client then asks for the state again.

use std::net::Shutdown;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, CoreLink, Event, LinkState, RequestId, Waker};
use proto::stream::{self, Receiver, Sender};
use proto::wire::WriteMessage;
use proto::{Hello, Key, Role, ToClient, ToCore};

use super::local::{self, END, wait_ended};
use crate::clients::LOCAL;
use crate::lock::CoreInfo;
use crate::messages;
use crate::relay::client;
use crate::transport::{self, Closer, HANDSHAKE, HEARTBEAT, Reader, SILENCE, Transport};
use paxon_base::version;
use paxon_relay::protocol::CoreId;

/// The halves of a connection.
pub(super) type In = Box<dyn Reader>;
type Out = Box<dyn WriteMessage + Send>;
/// A connection made: the core's address, the connection and what it reads from.
pub(super) type Opened = (String, Conn, Receiver<In>);

/// How long a connection to a core may take to be made.
pub(super) const CONNECT: Duration = Duration::from_secs(5);
/// The waits between the tries to connect again: longer each time, up to the last.
const AGAIN: [Duration; 4] = [
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];
/// The wait after a core refused the key: longer than a core blocks an address after
/// failures (`server::BLOCK`, a minute), so that a window whose key was taken away does not
/// lock out the others behind its address (CC-22).
const REFUSED: Duration = Duration::from_secs(120);

/// The core connected to.
#[derive(Clone)]
pub(super) enum Target {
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
    /// As `Remote`, for the core of this computer that borrows a port there
    /// ([`paxcore::knows::BORROWER`]). A connection that breaks is not made again: the port is
    /// borrowed anew.
    Borrower(Box<Target>),
    /// The core of this computer at `address`, for a command of the command line
    /// ([`paxcore::knows::TOOL`]).
    Tool { address: String, key: Key },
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
pub(super) struct Conn {
    /// To the connection's writer thread: the window never waits for the network (CC-13).
    out: mpsc::Sender<ToCore<Command>>,
    /// The commands given to the writer and not yet written.
    unwritten: Arc<AtomicUsize>,
    pub(super) closer: Closer,
    /// The core's program version.
    pub(super) program: String,
    /// The name of the core's computer, as it told it.
    pub(super) computer: String,
    /// The commands and devices beyond the protocol version that the core knows (K-1).
    knows: paxcore::knows::Knows,
    /// Through the core's relay, not at its address.
    relay: bool,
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
    /// The pauses of the link's threads ([`Shared::rest`]).
    pause: Mutex<()>,
    stirred: Condvar,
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
    /// A command without an answer has been sent since the core was heard last: the line may
    /// have been dead by then, and what was written into it is lost if it breaks now.
    unheard: bool,
    /// The connection has broken and the client has not resumed yet. A command sent now makes
    /// the core go on with its events, and those missed would come after newer ones: the state
    /// anew.
    broken: bool,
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

    /// Rests for `time`, or until `over`: looked at now and after every [`Shared::stir`].
    fn rest(&self, time: Duration, over: impl Fn() -> bool) {
        let pause = self.pause.lock().unwrap_or_else(|e| e.into_inner());
        drop(self.stirred.wait_timeout_while(pause, time, |()| !over()));
    }

    /// The resting threads look again: called after every change that ends a pause, without the
    /// lock of the inbox (`over` takes it).
    fn stir(&self) {
        // (between a thread's look and its rest nothing is missed)
        drop(self.pause.lock().unwrap_or_else(|e| e.into_inner()));
        self.stirred.notify_all();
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
    knows.push(paxcore::knows::KISS_ACK.into());
    knows.push(paxcore::knows::CIV_PTT.into());
    knows.push(paxcore::knows::SOUND_CHANNELS.into());
    knows.push(paxcore::knows::MONITOR_FILTER.into());
    knows.push(paxcore::knows::AWAY_GREETING.into());
    knows.push(paxcore::knows::NODE_PORTS.into());
    knows.push(paxcore::knows::NODE_CONVERS.into());
    knows.push(paxcore::knows::NODE_COMMANDS.into());
    knows.push(paxcore::knows::NODE_LINK_PORTS.into());
    knows.push(paxcore::knows::NODE_MAILBOX.into());
    knows.push(paxcore::knows::DEVICE_NAMES.into());
    knows.push(paxcore::knows::LENDING.into());
    knows.push(paxcore::knows::WINLINK_PASSWORDS.into());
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
pub(super) fn short_host(name: &str) -> String {
    name.trim().split('.').next().unwrap_or_default().to_lowercase()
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
pub(super) fn open(target: &Target) -> Result<Opened, ConnectError> {
    open_as(target, &hello())
}

/// [`open`] with the `hello` of this client.
fn open_as(target: &Target, hello: &Hello) -> Result<Opened, ConnectError> {
    match target {
        Target::Local { program, settings, service, on_service } => {
            local::open(program, settings, service.as_deref(), on_service)
        }
        Target::Tool { address, key } => {
            let t = transport::dial(address, CONNECT, LIMITS.handshake, LIMITS.silence)?;
            let mut hello = hello.clone();
            hello.knows.push(paxcore::knows::TOOL.into());
            shake_hands(t, address, (LOCAL, key), &hello, LIMITS)
        }
        Target::Borrower(there) => {
            let mut hello = hello.clone();
            hello.knows.push(paxcore::knows::BORROWER.into());
            open_as(there, &hello)
        }
        Target::Remote { address, relay, name, key } => {
            // directly first (the same network), then through the relay
            let key = (name.as_str(), key);
            let direct = (!address.is_empty()).then(|| {
                let shown = transport::shown(address);
                let t = transport::dial(address, CONNECT, LIMITS.handshake, LIMITS.silence)?;
                shake_hands(t, &shown, key, hello, LIMITS)
            });
            match (direct, relay) {
                (Some(Ok(done)), _) => Ok(done),
                (direct, Some((url, core))) => {
                    let through = format!("relay {}", short_url(url));
                    let session = client::client(url, core, key.1, LIMITS.handshake)
                        .map_err(|e| format!("{through}: {e}"))?;
                    let mut opened = shake_hands(session, &through, key, hello, LIMITS);
                    if let Ok((_, conn, _)) = &mut opened {
                        conn.relay = true;
                    }
                    opened.map_err(|e| match (direct, e) {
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
pub(super) fn short_url(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// Connects to the core at `address` ([`transport::address`]) with the key `name`.
pub(super) fn open_at(address: &str, name: &str, key: &Key) -> Result<Opened, ConnectError> {
    let shown = transport::shown(address);
    let t = transport::dial(address, CONNECT, LIMITS.handshake, LIMITS.silence)?;
    open_on(t, &shown, name, key, LIMITS)
}

/// How long the window waits for its core (CC-13).
#[derive(Clone, Copy)]
pub(super) struct Limits {
    /// For the whole handshake.
    pub(super) handshake: Duration,
    /// Then: a connection silent for longer is lost (the core sends heartbeats), and so is
    /// one that takes no more in that time.
    pub(super) silence: Duration,
}

const LIMITS: Limits = Limits { handshake: HANDSHAKE, silence: SILENCE };

/// The handshake with the core on `transport` (reached at `address`) with the key `name`; a
/// core that hangs does not hold the window (its reads wait at most `limits.handshake`).
pub(super) fn open_on(
    transport: Transport,
    address: &str,
    name: &str,
    key: &Key,
    limits: Limits,
) -> Result<Opened, ConnectError> {
    shake_hands(transport, address, (name, key), &hello(), limits)
}

/// [`open_on`] with the `hello` of this client.
fn shake_hands(
    transport: Transport,
    address: &str,
    key: (&str, &Key),
    hello: &Hello,
    limits: Limits,
) -> Result<Opened, ConnectError> {
    let Transport { reader, writer, closer } = transport;
    let c = stream::connect(reader, writer, Role::Desktop, key, hello).map_err(|e| match e {
        proto::Error::Version { protocol, program } => ConnectError::Version {
            at: address.to_string(),
            newer: protocol > proto::VERSION,
            protocol,
            program,
        },
        proto::Error::UnknownKey(_) => ConnectError::UnknownKey { at: address.into() },
        e => ConnectError::Other(format!("{address}: {e}")),
    })?;
    let program = c.hello.program.clone();
    let computer = c.hello.name.clone();
    let knows = c.hello.knows.iter().cloned().collect();
    // then a connection silent for longer than the core's heartbeats allow is lost (CC-13)
    c.receiver.get_ref().lift(limits.silence);
    let unwritten = Arc::new(AtomicUsize::new(0));
    let out = writer_thread(c.sender, closer.clone(), unwritten.clone());
    let conn = Conn { out, unwritten, closer, program, computer, knows, relay: false };
    Ok((address.to_string(), conn, c.receiver))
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
            match messages::write_command(&m).and_then(|b| sender.send_bytes(&b)) {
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

    /// Connects to the core `core` that runs on this computer, for a command of the command
    /// line: no window ([`paxcore::knows::TOOL`]).
    pub fn connect_tool(core: &CoreInfo, wake: Waker) -> Result<RemoteLink, ConnectError> {
        let (address, key) = (core.address.to_string(), core.key.clone());
        RemoteLink::start(Target::Tool { address, key }, wake)
    }

    pub(super) fn start(target: Target, wake: Waker) -> Result<RemoteLink, ConnectError> {
        let (address, conn, receiver) = open(&target)?;
        let local = !matches!(target, Target::Remote { .. } | Target::Borrower(_));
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
            pause: Mutex::new(()),
            stirred: Condvar::new(),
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
        self.shared.stir();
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
    let once = matches!(shared.target, Target::Borrower(_));
    // a connection made again, not yet resumed or new
    let mut again = false;
    loop {
        loop {
            let m = receiver.receive_bytes().and_then(|b| messages::read_event(&b));
            if m.is_ok() {
                shared.resume().unheard = false;
            }
            match m {
                Ok(ToClient::Event { event: Event::Session { run }, .. }) => {
                    let mut r = shared.resume();
                    let same = r.run == Some(run) && r.last > 0 && r.pending.is_empty() && !r.lost;
                    // another run of the core counts its events anew
                    if r.run != Some(run) {
                        r.last = 0;
                    }
                    r.run = Some(run);
                    r.broken = false;
                    if again && same {
                        let mut commands = r.subscribe.clone().into_iter().collect::<Vec<_>>();
                        commands.push(Command::Resume { run, after: r.last });
                        // (with the lock of `r`: before any other command)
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
                        shared.resume().broken = false;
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
                    paxon_base::log::info(format_args!("a message of the core passed over: {e}"));
                }
                Err(_) => {
                    // (gone before the window hears of it: what it sends then is not sent)
                    // what was not written when it broke may be lost, or went into a dead line
                    let conn = shared.conn().take();
                    let unwritten = conn.is_some_and(|c| c.unwritten.load(Ordering::SeqCst) > 0);
                    {
                        let mut r = shared.resume();
                        r.lost |= unwritten | std::mem::take(&mut r.unheard);
                        r.broken = true;
                    }
                    let mut i = shared.inbox();
                    i.state.connected = false;
                    i.closed = i.ending || once;
                    shared.notify(i);
                    if once {
                        return;
                    }
                    break;
                }
            }
        }
        // again, after a pause that grows
        let mut tries = 0;
        let mut refused = false;
        receiver = loop {
            let pause = if refused { REFUSED } else { AGAIN[tries.min(AGAIN.len() - 1)] };
            shared.rest(pause, || shared.quit() || shared.now.load(Ordering::SeqCst));
            if shared.quit() {
                let mut i = shared.inbox();
                i.closed = true;
                shared.notify(i);
                return;
            }
            if shared.now.swap(false, Ordering::SeqCst) {
                tries = 0;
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
        shared.rest(HEARTBEAT, || shared.done.load(Ordering::SeqCst));
        if shared.done.load(Ordering::SeqCst) {
            return;
        }
        if let Some(c) = shared.conn().as_mut() {
            let _ = c.out.send(ToCore::<Command>::Heartbeat);
        }
    }
}

impl CoreLink for RemoteLink {
    fn try_now(&self) {
        self.shared.now.store(true, Ordering::SeqCst);
        self.shared.stir();
    }

    fn send(&self, mut command: Command) -> bool {
        // a command the core does not read is not sent: it would only be passed over (K-1)
        if self.shared.conn().as_ref().is_some_and(|c| !command.known_by(&c.knows)) {
            paxon_base::log::error(format_args!(
                "the core does not know the command {}",
                command.tag()
            ));
            return true;
        }
        {
            let mut r = self.shared.resume();
            if matches!(command, Command::Subscribe { .. }) {
                // (told again with the resume)
                r.subscribe = Some(command.clone());
            } else if !matches!(command, Command::ChangeStation { .. })
                && let Some(request) = command.request_mut()
            {
                r.pending.insert(*request);
            } else {
                // (a station change is answered only if it is refused by a core before 4.0.4036)
                r.unheard = true;
                r.lost |= r.broken;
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
        self.shared.stir();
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

    fn has_station_languages(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::STATION_LANGUAGE))
    }

    fn has_winlink_passwords(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::WINLINK_PASSWORDS))
    }

    fn numbers_ports(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_PORTS))
    }

    fn names_devices(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::DEVICE_NAMES))
    }

    fn has_convers(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_CONVERS))
    }

    fn has_node_link_ports(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_LINK_PORTS))
    }

    fn has_mailbox(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_MAILBOX))
    }

    fn has_node_commands(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::NODE_COMMANDS))
    }

    fn tunes_radios(&self) -> bool {
        let command = Command::RadioState { request: Default::default(), port: paxcore::PortId(0) };
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn pings(&self) -> bool {
        let command = Command::Ping {
            request: Default::default(),
            port: paxcore::PortId(0),
            my_call: String::new(),
            path: String::new(),
        };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn checks_ports(&self) -> bool {
        let command = Command::CheckPort { request: Default::default(), port: paxcore::PortId(0) };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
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

    fn sends_test_signals(&self) -> bool {
        let (port, signal) = (paxcore::PortId(0), paxcore::TestSignal::Mark);
        let command = Command::TestSignal { port, signal, seconds: 0 };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn lends_ports(&self) -> bool {
        let command = Command::LentPorts { request: Default::default() };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn keys_from_afar(&self) -> bool {
        let conn = self.shared.conn();
        conn.as_ref().is_some_and(|c| c.knows.contains(paxcore::knows::CLIENT_KEYS))
    }

    fn through_relay(&self) -> Option<bool> {
        self.shared.conn().as_ref().map(|c| c.relay)
    }

    fn serves_programs(&self) -> bool {
        let command = Command::ProgramServers { request: Default::default() };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn sends_beacon(&self) -> bool {
        let command = Command::Beacon { beacon: None };
        self.shared.conn().as_ref().is_some_and(|c| command.known_by(&c.knows))
    }

    fn keeps_beacons(&self) -> bool {
        let command = Command::DeleteBeacon { id: 0 };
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
        self.shared.stir();
        if let Some(c) = self.shared.conn().as_ref() {
            c.closer.shutdown(Shutdown::Both);
        }
    }
}
