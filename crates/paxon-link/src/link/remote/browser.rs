//! The connections in a browser: its WebSockets, whose events come one after the other on the
//! page's only thread. To a relay, or to a core behind TLS; a page that came over HTTPS may not
//! open plain ones.
//!
//! What belongs to the page (the sockets and their handlers) stays in [`LINES`]; the link and the
//! rest of the program, which is written for threads, knows a connection by its number.
//!
//! A browser holds the timers of a page not seen back, to one a minute at worst, but not what
//! comes in on a WebSocket. So the heartbeat goes with a message of the core as well: it sends one
//! every ten seconds at least.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::net::Shutdown;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Duration;

use paxcore::{Command, Waker};
use paxon_relay::protocol::{self, FromRelay, Ticket, ToRelay, connect_path};
use portable::time::Instant;
use proto::client::{Greeted, Handshake, Packer, Progress, Unpacker};
use proto::{Hello, Role, ToCore};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{BinaryType, MessageEvent, WebSocket};

use super::{Conn, ConnectError, RemoteLink, Shared, Target, hello, short_url};
use crate::messages;
use crate::transport::{Address, Close, HANDSHAKE, HEARTBEAT, SILENCE, address, shown};

/// How often the connections are looked at: heartbeats due, silent ones.
const LOOK: Duration = Duration::from_secs(5);

/// What is told once a connection is made, or why there is none.
type Done = Box<dyn FnOnce(Result<Opened, ConnectError>)>;

/// A connection made.
struct Opened {
    id: u64,
    /// The core's address as the user sees it.
    at: String,
    relay: bool,
    hello: Hello,
}

/// How far a connection is.
enum Stage {
    /// The WebSocket opens, the relay answers (`ticket`), or the handshake with the core runs.
    Making { ticket: Option<Ticket>, handshake: Option<Handshake>, done: Option<Done> },
    /// `again`: made again, not yet resumed or new ([`Shared::came`]).
    Open { packer: Packer, unpacker: Unpacker, shared: Weak<Shared>, again: bool },
}

struct Line {
    ws: WebSocket,
    /// What the WebSocket calls.
    _handlers: Vec<Closure<dyn Fn(web_sys::Event)>>,
    stage: Stage,
    key: (String, proto::Key),
    hello: Hello,
    at: String,
    relay: bool,
    /// The last message of the core (or when the connection was begun), the last one sent.
    heard: Instant,
    sent: Instant,
}

/// A link that waits before it tries again.
struct Waiting {
    /// Which wait it is: a try asked for meanwhile makes the timer of this one void.
    number: u64,
    shared: Weak<Shared>,
}

#[derive(Default)]
struct Lines {
    next: u64,
    open: BTreeMap<u64, Line>,
    /// By the address of the link's [`Shared`].
    waiting: BTreeMap<usize, Waiting>,
    /// Looks at the connections, from the first one on.
    look: Option<portable::Every>,
}

thread_local! {
    static LINES: RefCell<Lines> = RefCell::default();
}

/// With the connection `id`, if there is one. Nothing outside of this file is called meanwhile:
/// it might send.
fn with<T>(id: u64, f: impl FnOnce(&mut Line) -> T) -> Option<T> {
    LINES.with_borrow_mut(|l| l.open.get_mut(&id).map(f))
}

/// Takes the connection `id` out. Its handlers go later: one of them may be running.
fn take(id: u64) -> Option<Line> {
    let line = LINES.with_borrow_mut(|l| l.open.remove(&id))?;
    let ws = &line.ws;
    ws.set_onopen(None);
    ws.set_onmessage(None);
    ws.set_onclose(None);
    ws.set_onerror(None);
    Some(line)
}

fn put_away(line: Line) {
    let _ = line.ws.close();
    portable::after(Duration::ZERO, move || drop(line));
}

/// To the WebSocket of a connection.
pub(in crate::link) struct Out(u64);

impl Out {
    /// Sends `message`; false: the connection has ended.
    pub(in crate::link) fn send(&self, message: ToCore<Command>) -> bool {
        with(self.0, |l| l.send(&message)).unwrap_or(false)
    }

    /// Whether the browser still holds something back that was sent.
    pub(in crate::link) fn unwritten(&self) -> bool {
        with(self.0, |l| l.ws.buffered_amount() > 0).unwrap_or(false)
    }
}

impl Line {
    fn send(&mut self, message: &ToCore<Command>) -> bool {
        let Stage::Open { packer, .. } = &mut self.stage else { return false };
        if self.ws.ready_state() != WebSocket::OPEN {
            return false;
        }
        let pieces = messages::write_command(message).and_then(|b| packer.pack(&b));
        match pieces {
            Ok(pieces) => {
                self.sent = Instant::now();
                self.write(&pieces)
            }
            // (nothing went: the connection goes on, CC-31)
            Err(proto::Error::Encode(_)) => true,
            Err(_) => false,
        }
    }

    fn write(&self, pieces: &[Vec<u8>]) -> bool {
        pieces.iter().all(|p| self.ws.send_with_u8_array(p).is_ok())
    }

    /// The handshake with the core begins.
    fn greet(&mut self) -> Result<(), proto::Error> {
        let key = (self.key.0.as_str(), &self.key.1);
        let (handshake, first) = Handshake::start(proto::VERSION, Role::Desktop, key, &self.hello)?;
        if let Stage::Making { handshake: h, .. } = &mut self.stage {
            *h = Some(handshake);
        }
        self.write(&[first]);
        Ok(())
    }

    /// Why the connection came to nothing, as [`ConnectError`].
    fn error(&self, e: proto::Error) -> ConnectError {
        let at = self.at.clone();
        match e {
            proto::Error::Version { protocol, program } => {
                ConnectError::Version { at, newer: protocol > proto::VERSION, protocol, program }
            }
            proto::Error::UnknownKey(_) => ConnectError::UnknownKey { at },
            e => ConnectError::Other(format!("{at}: {e}")),
        }
    }
}

/// Ends a connection.
struct Ending(u64);

impl Close for Ending {
    fn shutdown(&self, _: Shutdown) {
        // (what was sent still goes, then the browser says goodbye)
        with(self.0, |l| drop(l.ws.close()));
    }
}

/// One way to a core.
struct Way {
    url: String,
    at: String,
    ticket: Option<Ticket>,
}

/// The ways to `target`, the first first.
fn ways(
    address_text: &str,
    relay: Option<&(String, protocol::CoreId)>,
    key: &proto::Key,
) -> Vec<Way> {
    let secure =
        web_sys::window().and_then(|w| w.location().protocol().ok()).is_some_and(|p| p == "https:");
    let mut ways = Vec::new();
    let direct = match address(address_text) {
        Some(Address::Tls(url)) => Some(url),
        // (refused by the browser on a page that came over HTTPS)
        Some(Address::Plain { host, path }) if !secure => Some(format!("ws://{host}{path}")),
        _ => None,
    };
    if let Some(url) = direct {
        ways.push(Way { url, at: shown(address_text), ticket: None });
    }
    if let Some((url, core)) = relay {
        ways.push(Way {
            url: format!("{}{}", url.trim().trim_end_matches('/'), connect_path(core)),
            at: format!("relay {}", short_url(url)),
            ticket: Some(Ticket::of(key.as_bytes())),
        });
    }
    ways
}

/// Connects to `target`; `done` is told.
fn open(target: &Target, done: Done) {
    let Target::Remote { address, relay, name, key } = target else {
        return done(Err(ConnectError::Other("not in a browser".into())));
    };
    let mut ways = ways(address, relay.as_ref(), key);
    if ways.is_empty() {
        let why = if address.is_empty() {
            "no address".to_string()
        } else {
            format!("{}: a page reaches wss:// addresses only, or a relay", shown(address))
        };
        return done(Err(ConnectError::Other(why)));
    }
    let first = ways.remove(0);
    let then = ways.pop();
    let key = (name.clone(), key.clone());
    let again = key.clone();
    begin(
        first,
        key,
        Box::new(move |result| match (result, then) {
            (Err(e), Some(way)) => begin(
                way,
                again,
                Box::new(move |second| {
                    done(second.map_err(|s| match (e, s) {
                        // the version tells what to do, wherever it came from
                        (d @ ConnectError::Version { .. }, _)
                        | (_, d @ ConnectError::Version { .. }) => d,
                        (d, s) => ConnectError::Other(format!("{d}; {s}")),
                    }));
                }),
            ),
            (result, _) => done(result),
        }),
    );
}

/// Opens the WebSocket of `way`.
fn begin(way: Way, key: (String, proto::Key), done: Done) {
    let ws = match WebSocket::new(&way.url) {
        Ok(ws) => ws,
        Err(_) => return done(Err(ConnectError::Other(format!("{}: no address", way.at)))),
    };
    ws.set_binary_type(BinaryType::Arraybuffer);
    let id = LINES.with_borrow_mut(|l| {
        l.next += 1;
        if l.look.is_none() {
            l.look = portable::Every::start("connections", LOOK, look);
        }
        l.next
    });
    let handler = |f: fn(u64, &web_sys::Event)| {
        Closure::<dyn Fn(web_sys::Event)>::new(move |e: web_sys::Event| f(id, &e))
    };
    let (opened, message) = (handler(|id, _| opened(id)), handler(message));
    // (an error is followed by the close, which says more)
    let closed = handler(|id, _| lost(id, "no connection"));
    ws.set_onopen(Some(opened.as_ref().unchecked_ref()));
    ws.set_onmessage(Some(message.as_ref().unchecked_ref()));
    ws.set_onclose(Some(closed.as_ref().unchecked_ref()));
    let now = Instant::now();
    let line = Line {
        ws,
        _handlers: vec![opened, message, closed],
        relay: way.ticket.is_some(),
        stage: Stage::Making { ticket: way.ticket, handshake: None, done: Some(done) },
        key,
        hello: hello(),
        at: way.at,
        heard: now,
        sent: now,
    };
    LINES.with_borrow_mut(|l| l.open.insert(id, line));
}

/// The WebSocket is open.
fn opened(id: u64) {
    let greeted = with(id, |l| {
        l.heard = Instant::now();
        match &l.stage {
            Stage::Making { ticket: Some(ticket), .. } => {
                let connect = ToRelay::Connect { version: protocol::VERSION, ticket: *ticket };
                l.write(&[protocol::encode(&connect)]);
                Ok(())
            }
            _ => l.greet(),
        }
    });
    if let Some(Err(e)) = greeted {
        failed(id, |l| l.error(e));
    }
}

/// What a message came to.
enum Came {
    Nothing,
    /// A message of the core for the link.
    Event(Arc<Shared>, Result<Vec<u8>, proto::Error>),
    Made(Done, Opened),
    /// The connection is of no use.
    Failed(ConnectError),
}

fn message(id: u64, e: &web_sys::Event) {
    let Some(e) = e.dyn_ref::<MessageEvent>() else { return };
    let Ok(data) = e.data().dyn_into::<js_sys::ArrayBuffer>() else { return };
    let bytes = js_sys::Uint8Array::new(&data).to_vec();
    match with(id, |l| l.came(id, &bytes)) {
        None | Some(Came::Nothing) => {}
        Some(Came::Failed(e)) => failed(id, |_| e),
        Some(Came::Made(done, opened)) => done(Ok(opened)),
        Some(Came::Event(shared, message)) => event(id, &shared, message),
    }
}

/// A message of the core, for the link.
fn event(id: u64, shared: &Shared, message: Result<Vec<u8>, proto::Error>) {
    // (its own flag: what is told of the message may send, with the connection)
    let Some(mut again) = with(id, |l| match &l.stage {
        Stage::Open { again, .. } => *again,
        Stage::Making { .. } => false,
    }) else {
        return;
    };
    let goes_on = shared.came(message.and_then(|b| messages::read_event(&b)), &mut again);
    with(id, |l| {
        if let Stage::Open { again: a, .. } = &mut l.stage {
            *a = again;
        }
        if l.sent.elapsed() >= HEARTBEAT {
            l.send(&ToCore::Heartbeat);
        }
    });
    if !goes_on {
        after_loss(id);
    }
}

impl Line {
    fn came(&mut self, id: u64, bytes: &[u8]) -> Came {
        self.heard = Instant::now();
        match &mut self.stage {
            Stage::Open { unpacker, shared, .. } => {
                let Some(shared) = shared.upgrade() else { return Came::Nothing };
                match unpacker.take(bytes) {
                    Ok(None) => Came::Nothing,
                    Ok(Some(message)) => Came::Event(shared, Ok(message)),
                    Err(e) => Came::Event(shared, Err(e)),
                }
            }
            Stage::Making { ticket: ticket @ Some(_), .. } => {
                *ticket = None;
                let refused = match protocol::decode::<FromRelay>(bytes) {
                    Some(FromRelay::Ready { max_frame }) => crate::relay::fits(max_frame).err(),
                    Some(FromRelay::Refused { reason }) => Some(format!("refused: {reason}")),
                    Some(m) => Some(format!("unexpected answer {m:?}")),
                    None => Some("unreadable answer".into()),
                };
                if let Some(why) = refused {
                    return Came::Failed(ConnectError::Other(format!("{}: {why}", self.at)));
                }
                match self.greet() {
                    Ok(()) => Came::Nothing,
                    Err(e) => Came::Failed(self.error(e)),
                }
            }
            Stage::Making { handshake: None, .. } => Came::Nothing,
            Stage::Making { handshake: Some(h), done, .. } => match h.receive(bytes) {
                Err(e) => Came::Failed(self.error(e)),
                Ok(Progress::More) => Came::Nothing,
                Ok(Progress::Send(out)) => {
                    self.write(&out);
                    Came::Nothing
                }
                Ok(Progress::Done(greeted)) => {
                    let Greeted { packer, unpacker, hello, .. } = *greeted;
                    let done = done.take();
                    self.stage =
                        Stage::Open { packer, unpacker, shared: Weak::new(), again: false };
                    self.sent = Instant::now();
                    let opened = Opened { id, at: self.at.clone(), relay: self.relay, hello };
                    done.map_or(Came::Nothing, |done| Came::Made(done, opened))
                }
            },
        }
    }
}

/// The connection `id`, not made yet, comes to nothing.
fn failed(id: u64, why: impl FnOnce(&Line) -> ConnectError) {
    let Some(mut line) = take(id) else { return };
    let why = why(&line);
    let done = match &mut line.stage {
        Stage::Making { done, .. } => done.take(),
        Stage::Open { .. } => None,
    };
    put_away(line);
    if let Some(done) = done {
        done(Err(why));
    }
}

/// The connection `id` has ended without being asked to, or is silent.
fn lost(id: u64, why: &str) {
    let shared = with(id, |l| match &l.stage {
        Stage::Open { shared, .. } => Some(shared.upgrade()),
        Stage::Making { .. } => None,
    });
    match shared {
        None => {}
        Some(None) => failed(id, |l| {
            let ended = proto::Error::Io(std::io::ErrorKind::ConnectionAborted.into());
            match &l.stage {
                Stage::Making { handshake: Some(h), .. } => l.error(h.ended(ended)),
                _ => ConnectError::Other(format!("{}: {why}", l.at)),
            }
        }),
        // (the link has gone)
        Some(Some(None)) => {
            if let Some(l) = take(id) {
                put_away(l);
            }
        }
        Some(Some(Some(shared))) => {
            // (with the connection still there: it tells whether something was not written)
            shared.broke();
            after_loss(id);
        }
    }
}

/// The connection `id` has broken, as its link knows: made again after a pause.
fn after_loss(id: u64) {
    let Some(line) = take(id) else { return };
    let shared = match &line.stage {
        Stage::Open { shared, .. } => shared.upgrade(),
        Stage::Making { .. } => None,
    };
    put_away(line);
    if let Some(shared) = shared {
        rest(&shared, 0, false);
    }
}

/// Waits before the try number `tries` to connect again ([`Shared::wait_before`]).
fn rest(shared: &Arc<Shared>, tries: usize, refused: bool) {
    if shared.quit() {
        let mut i = shared.inbox();
        i.closed = true;
        shared.notify(i);
        return;
    }
    // (told to try now while the last try ran)
    let now = shared.now.swap(false, Ordering::SeqCst);
    let (tries, pause) =
        if now { (0, Duration::ZERO) } else { (tries, Shared::wait_before(tries, refused)) };
    let place = Arc::as_ptr(shared) as usize;
    let number = LINES.with_borrow_mut(|l| {
        l.next += 1;
        l.waiting.insert(place, Waiting { number: l.next, shared: Arc::downgrade(shared) });
        l.next
    });
    portable::after(pause, move || {
        let due = LINES.with_borrow_mut(|l| {
            let due = l.waiting.get(&place).is_some_and(|w| w.number == number);
            if due { l.waiting.remove(&place) } else { None }
        });
        if let Some(shared) = due.and_then(|w| w.shared.upgrade()) {
            again(&shared, tries);
        }
    });
}

/// Told when the core a link had is one of another protocol version now (updated meanwhile):
/// its version.
pub static OTHER_VERSION: std::sync::OnceLock<fn(u16)> = std::sync::OnceLock::new();

/// Connects again, for the time `tries`.
fn again(shared: &Arc<Shared>, tries: usize) {
    if shared.quit() {
        return rest(shared, 0, false);
    }
    let tries = if shared.now.swap(false, Ordering::SeqCst) { 0 } else { tries };
    let weak = Arc::downgrade(shared);
    open(
        &shared.target,
        Box::new(move |result| {
            // (the link may have gone meanwhile)
            let Some(shared) = weak.upgrade() else {
                if let Ok(opened) = result
                    && let Some(l) = take(opened.id)
                {
                    put_away(l);
                }
                return;
            };
            match result {
                Ok(opened) => {
                    attach(opened.id, &shared, true);
                    let (at, conn) = opened.conn();
                    shared.again(at, conn);
                }
                Err(e) => {
                    if let (ConnectError::Version { protocol, .. }, Some(tell)) =
                        (&e, OTHER_VERSION.get())
                    {
                        tell(*protocol);
                    }
                    let refused = matches!(e, ConnectError::UnknownKey { .. });
                    shared.not_again(refused);
                    rest(&shared, tries + 1, refused);
                }
            }
        }),
    );
}

/// From now on the messages of the connection `id` are for `shared`.
fn attach(id: u64, shared: &Arc<Shared>, made_again: bool) {
    with(id, |l| {
        if let Stage::Open { shared: s, again, .. } = &mut l.stage {
            *s = Arc::downgrade(shared);
            *again = made_again;
        }
    });
}

impl Opened {
    fn conn(self) -> (String, Conn) {
        let mut conn = Conn::new(Out(self.id), Arc::new(Ending(self.id)), &self.hello);
        conn.relay = self.relay;
        (self.at, conn)
    }
}

/// Looks at the connections: a heartbeat where nothing went for a while; one silent for longer
/// than the core's heartbeats allow is lost, one not made in time comes to nothing.
fn look() {
    let ids: Vec<u64> = LINES.with_borrow(|l| l.open.keys().copied().collect());
    for id in ids {
        let silent = with(id, |l| match &l.stage {
            Stage::Making { .. } => l.heard.elapsed() > HANDSHAKE,
            Stage::Open { .. } => {
                if l.sent.elapsed() + LOOK / 2 >= HEARTBEAT {
                    l.send(&ToCore::Heartbeat);
                }
                l.heard.elapsed() > SILENCE
            }
        });
        if silent == Some(true) {
            timed_out(id);
        }
    }
}

fn timed_out(id: u64) {
    let making = with(id, |l| matches!(l.stage, Stage::Making { .. })) == Some(true);
    if making {
        failed(id, |l| l.error(proto::Error::Io(std::io::ErrorKind::TimedOut.into())));
    } else {
        lost(id, "silent");
    }
}

/// The connection is tried again now, if the link rests.
pub(in crate::link) fn try_now(shared: &Shared) {
    let place = std::ptr::from_ref(shared) as usize;
    let waiting = LINES.with_borrow_mut(|l| l.waiting.remove(&place));
    if let Some(shared) = waiting.and_then(|w| w.shared.upgrade()) {
        again(&shared, 0);
    }
}

/// What was sent goes before the connection closes: the browser sees to it.
pub(in crate::link) fn written(_: &Shared) {}

impl RemoteLink {
    /// Connects to `target` and tells `done`; `wake` is called whenever events have come or the
    /// connection has changed.
    pub(in crate::link) fn begin(
        target: Target,
        wake: Waker,
        done: impl FnOnce(Result<RemoteLink, ConnectError>) + 'static,
    ) {
        let to = target.clone();
        open(
            &to,
            Box::new(move |result| {
                done(result.map(|opened| {
                    let id = opened.id;
                    let (at, conn) = opened.conn();
                    let link = RemoteLink::of(target, at, conn, wake);
                    attach(id, &link.shared, false);
                    link
                }));
            }),
        );
    }

    /// Tries the core of `target` and leaves again at once: the name of its computer and its
    /// program version.
    pub(in crate::link) fn begin_try(
        target: &Target,
        done: impl FnOnce(Result<(String, String), ConnectError>) + 'static,
    ) {
        open(
            target,
            Box::new(move |result| {
                done(result.map(|opened| {
                    if let Some(l) = take(opened.id) {
                        put_away(l);
                    }
                    (opened.hello.name, opened.hello.program)
                }));
            }),
        );
    }
}
