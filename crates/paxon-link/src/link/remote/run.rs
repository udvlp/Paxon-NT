//! The connections in threads: one reads, one writes, one sends heartbeats.

use std::net::Shutdown;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use paxcore::{Command, CoreLink, Event, RequestId, Waker};
use portable::time::{Duration, Instant};
use proto::stream::{self, Receiver, Sender};
use proto::wire::WriteMessage;
use proto::{Hello, Key, Role, ToCore};

use super::super::local::{self, END, wait_ended};
use super::{Conn, ConnectError, RemoteLink, Shared, Target, hello, short_url};
use crate::clients::LOCAL;
use crate::lock::CoreInfo;
use crate::messages;
use crate::relay::client;
use crate::transport::{self, Closer, HANDSHAKE, HEARTBEAT, Reader, SILENCE, Transport};

/// The halves of a connection.
pub(in crate::link) type In = Box<dyn Reader>;
type Writer = Box<dyn WriteMessage + Send>;
/// A connection made: the core's address, the connection and what it reads from.
pub(in crate::link) type Opened = (String, Conn, Receiver<In>);

/// How long a connection to a core may take to be made.
pub(in crate::link) const CONNECT: Duration = Duration::from_secs(5);
/// To the connection's writer thread.
pub(in crate::link) struct Out {
    to: mpsc::Sender<ToCore<Command>>,
    /// The commands given to the writer and not yet written.
    unwritten: Arc<AtomicUsize>,
}

impl Out {
    /// Gives `message` to the writer; false: the connection has ended.
    pub(in crate::link) fn send(&self, message: ToCore<Command>) -> bool {
        if matches!(message, ToCore::Command { .. }) {
            self.unwritten.fetch_add(1, Ordering::SeqCst);
        }
        self.to.send(message).is_ok()
    }

    /// Whether commands wait to be written.
    pub(in crate::link) fn unwritten(&self) -> bool {
        self.unwritten.load(Ordering::SeqCst) > 0
    }
}

/// The connection is tried again now: the thread that rests until then has been stirred.
pub(in crate::link) fn try_now(_: &Shared) {}

/// Waits until the commands given last are written (`KeepRunning` of a window that ends), a
/// moment at most.
pub(in crate::link) fn written(shared: &Shared) {
    let begun = Instant::now();
    while shared.conn().as_ref().is_some_and(|c| c.out.unwritten())
        && begun.elapsed() < Duration::from_secs(1)
    {
        thread::sleep(Duration::from_millis(10));
    }
}

/// Connects to `target`: its address, the connection and what it reads from.
pub(in crate::link) fn open(target: &Target) -> Result<Opened, ConnectError> {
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
        Target::Api { there, name } => {
            let mut hello = hello.clone();
            hello.name.clone_from(name);
            hello.knows.extend([paxcore::knows::TOOL, paxcore::knows::API].map(String::from));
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

/// Connects to the core at `address` ([`transport::address`]) with the key `name`.
pub(in crate::link) fn open_at(
    address: &str,
    name: &str,
    key: &Key,
) -> Result<Opened, ConnectError> {
    let shown = transport::shown(address);
    let t = transport::dial(address, CONNECT, LIMITS.handshake, LIMITS.silence)?;
    open_on(t, &shown, name, key, LIMITS)
}

/// How long the window waits for its core (CC-13).
#[derive(Clone, Copy)]
pub(in crate::link) struct Limits {
    /// For the whole handshake.
    pub(in crate::link) handshake: Duration,
    /// Then: a connection silent for longer is lost (the core sends heartbeats), and so is
    /// one that takes no more in that time.
    pub(in crate::link) silence: Duration,
}

const LIMITS: Limits = Limits { handshake: HANDSHAKE, silence: SILENCE };

/// The handshake with the core on `transport` (reached at `address`) with the key `name`; a
/// core that hangs does not hold the window (its reads wait at most `limits.handshake`).
pub(in crate::link) fn open_on(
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
    // then a connection silent for longer than the core's heartbeats allow is lost (CC-13)
    c.receiver.get_ref().lift(limits.silence);
    let conn = Conn::new(writer_thread(c.sender, closer.clone()), closer, &c.hello);
    Ok((address.to_string(), conn, c.receiver))
}

/// The thread that writes what the client sends; a write that does not go through in time
/// ([`Limits::silence`]) ends the connection (the reader then sees it lost).
fn writer_thread(mut sender: Sender<Writer>, closer: Closer) -> Out {
    let (tx, rx) = mpsc::channel::<ToCore<Command>>();
    let unwritten = Arc::new(AtomicUsize::new(0));
    let out = Out { to: tx, unwritten: unwritten.clone() };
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
    out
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

    /// [`RemoteLink::connect_tool`] for a script or an AI agent that calls itself `name`
    /// ([`paxcore::knows::API`]); the link ends when the connection breaks.
    pub fn connect_api(
        core: &CoreInfo,
        name: String,
        wake: Waker,
    ) -> Result<RemoteLink, ConnectError> {
        let (address, key) = (core.address.to_string(), core.key.clone());
        let there = Box::new(Target::Tool { address, key });
        RemoteLink::start(Target::Api { there, name }, wake)
    }

    pub(in crate::link) fn start(target: Target, wake: Waker) -> Result<RemoteLink, ConnectError> {
        let (address, conn, receiver) = open(&target)?;
        let link = RemoteLink::of(target, address, conn, wake);
        let shared = &link.shared;
        {
            let shared = shared.clone();
            thread::spawn(move || read(&shared, receiver));
        }
        {
            let shared = shared.clone();
            thread::spawn(move || heartbeat(&shared));
        }
        Ok(link)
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
}

/// Reads the events of the connection; when it breaks without the core's end, connects again
/// and resumes where it was if the core still has what was missed ([`Command::Resume`]), else
/// the client asks for the state anew ([`LinkState::generation`]).
fn read(shared: &Shared, mut receiver: Receiver<In>) {
    // a connection made again, not yet resumed or new
    let mut again = false;
    loop {
        while shared
            .came(receiver.receive_bytes().and_then(|b| messages::read_event(&b)), &mut again)
        {
        }
        if !shared.target.comes_back() {
            return;
        }
        // again, after a pause that grows
        let mut tries = 0;
        let mut refused = false;
        receiver = loop {
            let pause = Shared::wait_before(tries, refused);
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
            match open(&shared.target) {
                Ok((address, conn, receiver)) => {
                    shared.again(address, conn);
                    again = true;
                    break receiver;
                }
                Err(e) => {
                    refused = matches!(e, ConnectError::UnknownKey { .. });
                    shared.not_again(refused);
                }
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
            let _ = c.out.send(ToCore::Heartbeat);
        }
    }
}
