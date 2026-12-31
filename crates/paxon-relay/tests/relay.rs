//! A relay on localhost with a fake core and fake clients, both synchronous (`tungstenite`) as
//! the core's relay link will be.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use paxon_relay::protocol::{
    Bound, BuildKey, CORE_PATH, CoreId, FromRelay, Identity, MAX_PUSH, Program, Reason, Ticket,
    TicketHash, ToRelay, VERSION, close, connect_path, decode, encode, session_path,
};
use paxon_relay::server::{BuildSettings, Limits, PushSettings, Running, Settings, spawn};
use tungstenite::protocol::Message;

type Sock = tungstenite::WebSocket<TcpStream>;

const KEY: [u8; 32] = [0x11; 32];
const OTHER_KEY: [u8; 32] = [0x22; 32];

fn relay(limits: Limits) -> Running {
    let settings = Settings {
        listen: "127.0.0.1:0".into(),
        trust_proxy: false,
        limits,
        ..Settings::default()
    };
    spawn(settings).expect("relay starts")
}

/// Limits for fast tests: no throttle.
fn quick() -> Limits {
    Limits { session_bytes_per_second: 0, ..Limits::default() }
}

fn open(addr: SocketAddr, path: &str) -> Sock {
    let s = TcpStream::connect(addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let (ws, _) = tungstenite::client(format!("ws://{addr}{path}"), s).unwrap();
    ws
}

fn send(ws: &mut Sock, m: &ToRelay) {
    ws.send(Message::Binary(encode(m).into())).unwrap();
}

/// The next message of the relay's protocol.
fn recv(ws: &mut Sock) -> FromRelay {
    loop {
        match ws.read().unwrap() {
            Message::Binary(b) => return decode(&b).expect("a relay message"),
            Message::Ping(_) | Message::Pong(_) => {}
            m => panic!("unexpected {m:?}"),
        }
    }
}

/// The next binary message, passed through.
fn recv_bytes(ws: &mut Sock) -> Vec<u8> {
    loop {
        match ws.read().unwrap() {
            Message::Binary(b) => return b.to_vec(),
            Message::Ping(_) | Message::Pong(_) => {}
            m => panic!("unexpected {m:?}"),
        }
    }
}

/// Reads until the relay closes; its close code.
fn close_code(ws: &mut Sock) -> Option<u16> {
    loop {
        match ws.read() {
            Ok(Message::Close(f)) => return f.map(|f| f.code.into()),
            Ok(_) => {}
            Err(e) => panic!("no close frame: {e}"),
        }
    }
}

fn hashes(keys: &[[u8; 32]]) -> Vec<TicketHash> {
    keys.iter().map(|k| Ticket::of(k).hash()).collect()
}

struct FakeCore {
    me: Identity,
    control: Sock,
    /// The relay passes notifications on.
    push: bool,
}

impl FakeCore {
    fn login(addr: SocketAddr, seed: u8, keys: &[[u8; 32]]) -> Result<FakeCore, Reason> {
        let me = Identity::from_seed([seed; 32]);
        let mut control = open(addr, CORE_PATH);
        let FromRelay::Challenge { version, nonce } = recv(&mut control) else {
            panic!("no challenge")
        };
        assert_eq!(version, VERSION);
        send(&mut control, &me.login(&nonce, hashes(keys), None));
        match recv(&mut control) {
            FromRelay::LoggedIn { max_frame, push } => {
                assert!(max_frame >= 65536);
                Ok(FakeCore { me, control, push })
            }
            FromRelay::Refused { reason } => Err(reason),
            m => panic!("unexpected {m:?}"),
        }
    }

    fn id(&self) -> CoreId {
        self.me.core_id()
    }

    /// Takes the next waiting client: the data connection, ready.
    fn accept(&mut self, addr: SocketAddr) -> Sock {
        let FromRelay::Incoming { session } = recv(&mut self.control) else {
            panic!("no incoming")
        };
        let mut data = open(addr, &session_path(&session));
        let FromRelay::Challenge { nonce, .. } = recv(&mut data) else { panic!("no challenge") };
        send(&mut data, &self.me.accept(&session, &nonce));
        assert_eq!(recv(&mut data), FromRelay::Ready { max_frame: 65536 });
        data
    }
}

/// A client asking for `core` with the ticket of `key`.
fn connect(addr: SocketAddr, core: CoreId, key: [u8; 32]) -> Result<Sock, Reason> {
    connect_as(addr, core, key, None)
}

/// [`connect`] with a client that names its program.
fn connect_as(
    addr: SocketAddr,
    core: CoreId,
    key: [u8; 32],
    program: Option<Program>,
) -> Result<Sock, Reason> {
    let mut ws = open(addr, &connect_path(&core));
    send(&mut ws, &ToRelay::Connect { version: VERSION, ticket: Ticket::of(&key), program });
    match recv(&mut ws) {
        FromRelay::Ready { .. } => Ok(ws),
        FromRelay::Refused { reason } => Err(reason),
        m => panic!("unexpected {m:?}"),
    }
}

/// A client and the core's side of its session.
fn pair(addr: SocketAddr, core: &mut FakeCore, key: [u8; 32]) -> (Sock, Sock) {
    let id = core.id();
    let client = thread::spawn(move || connect(addr, id, key));
    let data = core.accept(addr);
    (client.join().unwrap().expect("client admitted"), data)
}

#[test]
fn pairs_by_ticket_and_passes_bytes_unchanged() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    // every byte value, the largest message, an empty one
    let all: Vec<u8> = (0..=255).collect();
    let big: Vec<u8> = (0..65536).map(|i| (i * 7 % 251) as u8).collect();
    for m in [all.clone(), big.clone(), Vec::new(), b"prelude".to_vec()] {
        client.send(Message::Binary(m.clone().into())).unwrap();
        assert_eq!(recv_bytes(&mut data), m);
        data.send(Message::Binary(m.clone().into())).unwrap();
        assert_eq!(recv_bytes(&mut client), m);
    }
    // many in a row, both ways at once
    for i in 0..200u32 {
        client.send(Message::Binary(i.to_be_bytes().to_vec().into())).unwrap();
        data.send(Message::Binary((i + 1000).to_be_bytes().to_vec().into())).unwrap();
    }
    for i in 0..200u32 {
        assert_eq!(recv_bytes(&mut data), i.to_be_bytes());
        assert_eq!(recv_bytes(&mut client), (i + 1000).to_be_bytes());
    }
    // a second client of the same core runs beside the first
    let (mut client2, mut data2) = pair(r.addr(), &mut core, KEY);
    client2.send(Message::Binary(b"two".to_vec().into())).unwrap();
    client.send(Message::Binary(b"one".to_vec().into())).unwrap();
    assert_eq!(recv_bytes(&mut data2), b"two");
    assert_eq!(recv_bytes(&mut data), b"one");
}

#[test]
fn a_message_over_the_limit_ends_the_session() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    let _ = client.send(Message::Binary(vec![0; 65537].into()));
    assert_eq!(close_code(&mut data), Some(close::PEER_GONE));
}

#[test]
fn wrong_ticket_and_unknown_core_are_refused() {
    let r = relay(quick());
    let core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    assert_eq!(connect(r.addr(), core.id(), OTHER_KEY).err(), Some(Reason::Ticket));
    let nobody = Identity::from_seed([9; 32]).core_id();
    assert_eq!(connect(r.addr(), nobody, KEY).err(), Some(Reason::Unreachable));
    // a path the relay does not know is no WebSocket at all
    let s = TcpStream::connect(r.addr()).unwrap();
    let url = format!("ws://{}/connect/not-an-id", r.addr());
    assert!(tungstenite::client(url, s).is_err());
}

#[test]
fn a_dropped_client_is_seen_by_the_core() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (client, mut data) = pair(r.addr(), &mut core, KEY);
    // the connection breaks without a close frame
    drop(client);
    assert_eq!(close_code(&mut data), Some(close::PEER_GONE));
}

#[test]
fn a_dropped_core_is_seen_by_the_client() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    data.close(None).unwrap();
    assert_eq!(close_code(&mut client), Some(close::PEER_GONE));
}

#[test]
fn sessions_outlive_the_control_connection() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let id = core.id();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    drop(core);
    client.send(Message::Binary(b"still".to_vec().into())).unwrap();
    assert_eq!(recv_bytes(&mut data), b"still");
    // but a new client finds the core gone (once the relay has seen the control connection go)
    let deadline = Instant::now() + Duration::from_secs(5);
    while connect(r.addr(), id, KEY).err() != Some(Reason::Unreachable) {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_removed_ticket_ends_its_sessions() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY, OTHER_KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    let (mut other, _other_data) = pair(r.addr(), &mut core, OTHER_KEY);
    send(&mut core.control, &ToRelay::Tickets { tickets: hashes(&[OTHER_KEY]) });
    assert_eq!(close_code(&mut client), Some(close::REVOKED));
    assert_eq!(close_code(&mut data), Some(close::REVOKED));
    other.send(Message::Binary(b"on".to_vec().into())).unwrap();
    assert_eq!(connect(r.addr(), core.id(), KEY).err(), Some(Reason::Ticket));
}

#[test]
fn a_login_needs_the_challenge_signed() {
    let r = relay(quick());
    let me = Identity::from_seed([1; 32]);
    let mut control = open(r.addr(), CORE_PATH);
    let FromRelay::Challenge { .. } = recv(&mut control) else { panic!() };
    // signed some other challenge
    send(&mut control, &me.login(&[0; 32], Vec::new(), None));
    assert_eq!(recv(&mut control), FromRelay::Refused { reason: Reason::Signature });
}

#[test]
fn a_session_needs_the_cores_signature() {
    let r = relay(Limits { pairing_ms: 500, ..quick() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (id, addr) = (core.id(), r.addr());
    let client = thread::spawn(move || connect(addr, id, KEY));
    let FromRelay::Incoming { session } = recv(&mut core.control) else { panic!() };
    // another core tries to take the session
    let thief = Identity::from_seed([2; 32]);
    let mut data = open(r.addr(), &session_path(&session));
    let FromRelay::Challenge { nonce, .. } = recv(&mut data) else { panic!() };
    send(&mut data, &thief.accept(&session, &nonce));
    assert_eq!(recv(&mut data), FromRelay::Refused { reason: Reason::Session });
    // the client is not let through to it and hears that the core did not come
    assert_eq!(client.join().unwrap().err(), Some(Reason::Unreachable));
}

#[test]
fn a_core_that_does_not_take_the_session_is_unreachable() {
    let r = relay(Limits { pairing_ms: 300, ..quick() });
    let core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let start = Instant::now();
    assert_eq!(connect(r.addr(), core.id(), KEY).err(), Some(Reason::Unreachable));
    assert!(start.elapsed() < Duration::from_secs(5));
}

/// `n` pings with as much in them as a ping can carry.
fn pings(n: usize) -> Vec<u8> {
    let mut one = vec![0x89, 0x80 | 125, 0, 0, 0, 0];
    one.resize(6 + 125, 0);
    one.repeat(n)
}

/// The answers to pings of a core that does not read do not pile up in the relay: it keeps a
/// part of them and the newest one.
#[test]
fn pings_without_reading_do_not_fill_the_memory() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let some = pings(1000);
    for _ in 0..500 {
        core.control.get_mut().write_all(&some).unwrap();
    }
    core.control.send(Message::Ping(b"last".to_vec().into())).unwrap();
    let mut answers = 0;
    loop {
        match core.control.read().unwrap() {
            Message::Pong(p) if &p[..] == b"last" => break,
            Message::Pong(_) => answers += 1,
            m => panic!("unexpected {m:?}"),
        }
    }
    // (the buffers of the system hold some megabytes)
    assert!(answers < 250_000, "{answers} of 500000 answers were kept");
    // it is still served
    let _ = pair(r.addr(), &mut core, KEY);
}

/// A core that does not take what the relay has to say is let go, not waited for without end.
#[test]
fn a_core_that_does_not_read_is_let_go() {
    // (a large message may wait, so that the socket is full before the relay's buffer)
    let limits =
        Limits { max_frame: 64 << 20, handshake_ms: 1000, pairing_ms: 500, ..Limits::default() };
    let r = relay(limits);
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let id = core.id();
    let some = pings(1000);
    // The system may take a message although nobody reads: more pings then, and the next one.
    let gone = (0..10).any(|_| {
        let written = (0..50).try_for_each(|_| core.control.get_mut().write_all(&some));
        let asked = Instant::now();
        assert_eq!(connect(r.addr(), id, KEY).err(), Some(Reason::Unreachable));
        // refused at once: no longer logged in
        let gone = asked.elapsed() < Duration::from_millis(250);
        assert!(written.is_ok() || gone, "{written:?}, but the core is still logged in");
        if !gone {
            thread::sleep(Duration::from_millis(700));
        }
        gone
    });
    assert!(gone, "the connection still stands");
}

#[test]
fn a_new_login_replaces_the_old_one() {
    let r = relay(quick());
    let mut first = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let mut second = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    assert_eq!(close_code(&mut first.control), Some(close::REPLACED));
    let (mut client, mut data) = pair(r.addr(), &mut second, KEY);
    client.send(Message::Binary(b"x".to_vec().into())).unwrap();
    assert_eq!(recv_bytes(&mut data), b"x");
}

#[test]
fn sessions_per_core_are_limited() {
    let r = relay(Limits { sessions_per_core: 1, ..quick() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (client, mut data) = pair(r.addr(), &mut core, KEY);
    assert_eq!(connect(r.addr(), core.id(), KEY).err(), Some(Reason::Busy));
    drop(client);
    assert_eq!(close_code(&mut data), Some(close::PEER_GONE));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let id = core.id();
        let addr = r.addr();
        let c = thread::spawn(move || connect(addr, id, KEY));
        // the core takes it if the relay let it through
        if let Ok(FromRelay::Incoming { session }) = try_recv(&mut core.control) {
            let mut data = open(addr, &session_path(&session));
            let FromRelay::Challenge { nonce, .. } = recv(&mut data) else { panic!() };
            send(&mut data, &core.me.accept(&session, &nonce));
        }
        if c.join().unwrap().is_ok() {
            break;
        }
        assert!(Instant::now() < deadline);
    }
}

/// The next message within a short time.
fn try_recv(ws: &mut Sock) -> Result<FromRelay, ()> {
    ws.get_ref().set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    let r = match ws.read() {
        Ok(Message::Binary(b)) => decode(&b).ok_or(()),
        _ => Err(()),
    };
    ws.get_ref().set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    r
}

#[test]
fn failed_attempts_per_address_are_limited() {
    let r = relay(Limits { failures_per_ip: 2, ..quick() });
    let core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    assert_eq!(connect(r.addr(), core.id(), OTHER_KEY).err(), Some(Reason::Ticket));
    assert_eq!(connect(r.addr(), core.id(), OTHER_KEY).err(), Some(Reason::Ticket));
    // now even the right ticket waits for the window to pass
    assert_eq!(connect(r.addr(), core.id(), KEY).err(), Some(Reason::Limit));
    // the clients' failures do not block a core of the same address (CC-12)
    assert!(FakeCore::login(r.addr(), 2, &[KEY]).is_ok());
}

/// Asking for a core that is offline is no failure: a client waiting for its core (being
/// updated) is not blocked (CC-12).
#[test]
fn a_core_offline_blocks_no_one() {
    let r = relay(Limits { failures_per_ip: 2, ..quick() });
    let id = FakeCore::login(r.addr(), 1, &[KEY]).unwrap().id();
    // (the core gone)
    while connect(r.addr(), id, KEY).err() != Some(Reason::Unreachable) {
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..5 {
        assert_eq!(connect(r.addr(), id, KEY).err(), Some(Reason::Unreachable));
    }
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let _ = pair(r.addr(), &mut core, KEY);
}

#[test]
fn logins_per_address_are_limited() {
    let r = relay(Limits { cores_per_ip: 2, ..quick() });
    let _a = FakeCore::login(r.addr(), 1, &[]).unwrap();
    let _b = FakeCore::login(r.addr(), 2, &[]).unwrap();
    assert_eq!(FakeCore::login(r.addr(), 3, &[]).err(), Some(Reason::Limit));
    // the same core again replaces itself
    assert!(FakeCore::login(r.addr(), 2, &[]).is_ok());

    let r = relay(Limits { logins_per_ip: 2, ..quick() });
    let _a = FakeCore::login(r.addr(), 1, &[]).unwrap();
    let _b = FakeCore::login(r.addr(), 1, &[]).unwrap();
    assert_eq!(FakeCore::login(r.addr(), 1, &[]).err(), Some(Reason::Limit));
}

#[test]
fn the_days_data_per_core_are_limited() {
    let r = relay(Limits { core_bytes_per_day: 1000, ..quick() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    client.send(Message::Binary(vec![1; 600].into())).unwrap();
    assert_eq!(recv_bytes(&mut data).len(), 600);
    data.send(Message::Binary(vec![2; 600].into())).unwrap();
    assert_eq!(close_code(&mut client), Some(close::QUOTA));
    assert_eq!(close_code(&mut data), Some(close::QUOTA));
    assert_eq!(connect(r.addr(), core.id(), KEY).err(), Some(Reason::Limit));
}

#[test]
fn idle_sessions_end() {
    let r = relay(Limits { session_idle_ms: 300, ..quick() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    assert_eq!(close_code(&mut client), Some(close::IDLE));
    assert_eq!(close_code(&mut data), Some(close::IDLE));
}

#[test]
fn sessions_are_throttled() {
    let r = relay(Limits { session_bytes_per_second: 500_000, ..Limits::default() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
    let start = Instant::now();
    let writer = thread::spawn(move || {
        for _ in 0..16 {
            client.send(Message::Binary(vec![0; 65536].into())).unwrap();
        }
        client
    });
    let mut got = 0;
    while got < 16 * 65536 {
        got += recv_bytes(&mut data).len();
    }
    // a second's worth goes at once, the other half takes half a second
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(400), "{took:?}");
    let _client = writer.join().unwrap();
}

/// Messages and pings without contents cost their share as well.
#[test]
fn empty_messages_are_throttled() {
    let r = relay(Limits { session_bytes_per_second: 100_000, ..Limits::default() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    for empty in [Message::Binary(Vec::new().into()), Message::Ping(Vec::new().into())] {
        let (mut client, mut data) = pair(r.addr(), &mut core, KEY);
        let start = Instant::now();
        for _ in 0..4000 {
            client.write(empty.clone()).unwrap();
        }
        client.send(Message::Binary(b"last".to_vec().into())).unwrap();
        while recv_bytes(&mut data) != b"last" {}
        let took = start.elapsed();
        assert!(took >= Duration::from_secs(1), "{empty:?}: {took:?}");
    }
}

/// The reply to a plain HTTP request, sent in two pieces as a slow client might.
fn plain(r: &Running, request: &str) -> String {
    let mut s = TcpStream::connect(r.addr()).unwrap();
    let (a, b) = request.split_at(7);
    s.write_all(a.as_bytes()).unwrap();
    thread::sleep(Duration::from_millis(30));
    s.write_all(b.as_bytes()).unwrap();
    let mut reply = String::new();
    s.read_to_string(&mut reply).unwrap();
    reply
}

#[test]
fn health() {
    let r = relay(quick());
    let reply = plain(&r, "GET /health HTTP/1.1\r\nHost: relay\r\n\r\n");
    assert!(reply.starts_with("HTTP/1.1 200 OK"), "{reply}");
    assert!(reply.ends_with("\r\n\r\nok\n"), "{reply}");
}

/// A browser gets a page with the version at `/`, 404 elsewhere; neither is a WebSocket.
#[test]
fn a_browser_gets_a_page() {
    let r = relay(quick());
    let get = |path: &str| {
        plain(&r, &format!("GET {path} HTTP/1.1\r\nHost: relay\r\nAccept: text/html\r\n\r\n"))
    };
    let home = get("/");
    assert!(home.starts_with("HTTP/1.1 200 OK"), "{home}");
    assert!(home.contains("text/html"), "{home}");
    let name = format!("Paxon NT Relay {}", env!("CARGO_PKG_VERSION"));
    assert!(home.contains(&format!("<p>{name}</p>")), "{home}");
    let head = plain(&r, "HEAD / HTTP/1.1\r\nHost: relay\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200 OK") && head.ends_with("\r\n\r\n"), "{head}");
    for path in ["/favicon.ico", "/connect/x", CORE_PATH] {
        let other = get(path);
        assert!(other.starts_with("HTTP/1.1 404 Not Found"), "{path}: {other}");
    }
    // a WebSocket still gets through at the same path
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let (_client, _data) = pair(r.addr(), &mut core, KEY);
}

#[test]
fn a_stopped_relay_drops_everything() {
    let r = relay(quick());
    let addr = r.addr();
    let mut core = FakeCore::login(addr, 1, &[KEY]).unwrap();
    let (mut client, _data) = pair(addr, &mut core, KEY);
    r.stop();
    assert!(client.read().is_err() || client.read().is_err());
}

/// Behind a proxy that adds a header line of its own, the address is that of its last line,
/// not one a client wrote in a line before (CC-25).
#[test]
fn behind_a_proxy_the_last_forwarded_line_counts() {
    use tungstenite::client::IntoClientRequest;
    let limits = Limits { failures_per_ip: 1, ..quick() };
    let settings =
        Settings { listen: "127.0.0.1:0".into(), trust_proxy: true, limits, ..Settings::default() };
    let r = spawn(settings).expect("relay starts");
    let core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let addr = r.addr();
    let ask = |client_says: &str| {
        let mut req =
            format!("ws://{addr}{}", connect_path(&core.id())).into_client_request().unwrap();
        let h = req.headers_mut();
        h.append("x-forwarded-for", client_says.parse().unwrap());
        h.append("x-forwarded-for", "203.0.113.9".parse().unwrap());
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let (mut ws, _) = tungstenite::client(req, s).unwrap();
        send(
            &mut ws,
            &ToRelay::Connect { version: VERSION, ticket: Ticket::of(&OTHER_KEY), program: None },
        );
        match recv(&mut ws) {
            FromRelay::Refused { reason } => reason,
            m => panic!("unexpected {m:?}"),
        }
    };
    assert_eq!(ask("198.51.100.1"), Reason::Ticket);
    // another address made up by the client: still the proxy's, blocked
    assert_eq!(ask("198.51.100.2"), Reason::Limit);
}

/// One address holds only a few connections that have not finished their handshake; more are
/// closed at once (CC-37).
#[test]
fn silent_connections_of_one_address_are_limited() {
    let r = relay(Limits { opening_per_ip: 2, ..quick() });
    let silent: Vec<TcpStream> = (0..2).map(|_| TcpStream::connect(r.addr()).unwrap()).collect();
    thread::sleep(Duration::from_millis(100));
    let mut extra = TcpStream::connect(r.addr()).unwrap();
    extra.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let begun = Instant::now();
    let mut buf = [0; 16];
    assert!(matches!(extra.read(&mut buf), Ok(0) | Err(_)));
    assert!(begun.elapsed() < Duration::from_secs(2));
    // once they go, others come in
    drop(silent);
    thread::sleep(Duration::from_millis(200));
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    let _ = pair(r.addr(), &mut core, KEY);
}

/// The WebSocket handshake alone does not end that: who says nothing after it still counts.
/// Those who have said what they want do not, however many there are at one address.
#[test]
fn a_connection_counts_until_it_says_what_it_wants() {
    let r = relay(Limits { opening_per_ip: 2, ..quick() });
    let mut cores: Vec<FakeCore> =
        (1..=5).map(|i| FakeCore::login(r.addr(), i, &[KEY]).unwrap()).collect();
    let _sessions: Vec<_> = cores.iter_mut().map(|c| pair(r.addr(), c, KEY)).collect();
    let silent: Vec<Sock> = (0..2).map(|_| open(r.addr(), CORE_PATH)).collect();
    let mut extra = TcpStream::connect(r.addr()).unwrap();
    extra.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let gone = extra.read(&mut [0; 16]);
    assert!(
        gone.as_ref().map_or_else(|e| e.kind() == ErrorKind::ConnectionReset, |n| *n == 0),
        "{gone:?}"
    );
    drop(silent);
    thread::sleep(Duration::from_millis(200));
    let _ = pair(r.addr(), &mut cores[0], KEY);
}

/// Behind a proxy the address it names counts, not that of the proxy; without one named
/// nobody is counted, as all would be the proxy.
#[test]
fn behind_a_proxy_silent_connections_count_by_the_forwarded_address() {
    use tungstenite::client::IntoClientRequest;
    let limits = Limits { opening_per_ip: 2, ..quick() };
    let settings =
        Settings { listen: "127.0.0.1:0".into(), trust_proxy: true, limits, ..Settings::default() };
    let r = spawn(settings).expect("relay starts");
    let addr = r.addr();
    let open_from = |address: Option<&str>| {
        let mut req = format!("ws://{addr}{CORE_PATH}").into_client_request().unwrap();
        if let Some(a) = address {
            req.headers_mut().append("x-forwarded-for", a.parse().unwrap());
        }
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        tungstenite::client(req, s).map(|(ws, _)| ws).map_err(|e| e.to_string())
    };
    let _silent: Vec<_> = (0..2).map(|_| open_from(Some("203.0.113.9")).unwrap()).collect();
    let refused = open_from(Some("203.0.113.9")).expect_err("the third is refused");
    assert!(refused.contains("429"), "{refused}");
    assert!(open_from(Some("203.0.113.10")).is_ok());
    let _unnamed: Vec<_> = (0..5).map(|_| open_from(None).unwrap()).collect();
}

/// A push service on loopback: hands out access tokens and answers each message with what
/// `answer` says; tells the requests (path, headers, body).
fn fake_push(
    answer: impl Fn(usize) -> (u16, &'static str) + Send + 'static,
) -> (SocketAddr, std::sync::mpsc::Receiver<(String, String, String)>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut messages = 0;
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut seen = Vec::new();
            let mut buf = [0; 4096];
            let (head, body) = loop {
                let n = s.read(&mut buf).unwrap();
                seen.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&seen).into_owned();
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let length: usize = head
                    .lines()
                    .find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok())
                    .unwrap();
                if body.len() >= length {
                    break (head.to_string(), body.to_string());
                }
            };
            let path = head.split(' ').nth(1).unwrap().to_string();
            let (status, text) = if path == "/token" {
                (200, r#"{"access_token":"access","expires_in":3600}"#)
            } else {
                messages += 1;
                answer(messages)
            };
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
            let _ = tx.send((path, head, body));
        }
    });
    (addr, rx)
}

/// A relay that passes notifications on to the push service at `push`.
fn relay_with_push(push: SocketAddr, limits: Limits) -> (Running, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("account.json");
    // a key made for this test only
    let key = include_str!("push_test_key.pem").replace('\n', "\\n");
    let account = format!(
        r#"{{"type":"service_account","project_id":"paxon-test","private_key":"{key}",
            "client_email":"relay@paxon-test","token_uri":"http://{push}/token"}}"#
    );
    std::fs::write(&path, account).unwrap();
    let settings = Settings {
        listen: "127.0.0.1:0".into(),
        limits,
        push: PushSettings {
            service_account: path.to_str().unwrap().into(),
            endpoint: format!("http://{push}"),
        },
        ..Settings::default()
    };
    // (the file is read once, while the relay starts)
    (spawn(settings).expect("relay starts"), dir)
}

fn notify(core: &mut FakeCore, token: &str, payload: Vec<u8>) {
    let m = ToRelay::Notify { platform: "android".into(), token: token.into(), payload };
    send(&mut core.control, &m);
}

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn notifications_go_to_the_push_service() {
    let (push, asked) = fake_push(|_| (200, "{}"));
    let (r, _dir) = relay_with_push(push, quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    assert!(core.push);
    notify(&mut core, "device", vec![1, 2, 3]);
    let (path, _, body) = asked.recv_timeout(WAIT).unwrap();
    assert_eq!(path, "/token");
    // the signed claims: three parts
    let assertion = body.split("assertion=").nth(1).unwrap();
    assert_eq!(assertion.split('.').count(), 3, "{body}");
    let (path, head, body) = asked.recv_timeout(WAIT).unwrap();
    assert_eq!(path, "/v1/projects/paxon-test/messages:send");
    assert!(head.to_lowercase().contains("authorization: bearer access"), "{head}");
    assert!(body.contains(r#""token":"device""#) && body.contains(r#""p":"AQID""#), "{body}");
    // the access token serves again
    notify(&mut core, "device", vec![4]);
    assert_eq!(asked.recv_timeout(WAIT).unwrap().0, "/v1/projects/paxon-test/messages:send");
    // too much content, no such platform: not passed on
    notify(&mut core, "device", vec![0; MAX_PUSH + 1]);
    notify(&mut core, "", vec![1]);
    assert!(asked.recv_timeout(Duration::from_millis(500)).is_err());
}

#[test]
fn a_device_that_is_gone_is_told_to_the_core() {
    let gone = r#"{"error":{"status":"NOT_FOUND","details":[{"errorCode":"UNREGISTERED"}]}}"#;
    let (push, _asked) = fake_push(move |_| (404, gone));
    let (r, _dir) = relay_with_push(push, quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    notify(&mut core, "old", vec![1]);
    assert_eq!(recv(&mut core.control), FromRelay::PushGone { token: "old".into() });
}

#[test]
fn an_access_token_refused_is_made_anew() {
    let (push, asked) = fake_push(|n| if n == 1 { (401, "{}") } else { (200, "{}") });
    let (r, _dir) = relay_with_push(push, quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    notify(&mut core, "device", vec![1]);
    let paths: Vec<_> = (0..4).map(|_| asked.recv_timeout(WAIT).unwrap().0).collect();
    let send = "/v1/projects/paxon-test/messages:send";
    assert_eq!(paths, ["/token", send, "/token", send]);
}

#[test]
fn notifications_are_limited_per_core_and_day() {
    let (push, asked) = fake_push(|_| (200, "{}"));
    let (r, _dir) = relay_with_push(push, Limits { core_pushes_per_day: 1, ..quick() });
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    notify(&mut core, "device", vec![1]);
    notify(&mut core, "device", vec![2]);
    assert_eq!(asked.recv_timeout(WAIT).unwrap().0, "/token");
    assert!(asked.recv_timeout(WAIT).unwrap().2.contains("AQ=="));
    assert!(asked.recv_timeout(Duration::from_millis(500)).is_err());
}

/// While the push service does not answer, one core cannot take all the places of the
/// notifications under way: those of another still go.
#[test]
fn notifications_of_one_core_leave_room_for_others() {
    let (answer, wait) = std::sync::mpsc::channel::<()>();
    let (push, asked) = fake_push(move |_| {
        let _ = wait.recv();
        (200, "{}")
    });
    let (r, _dir) = relay_with_push(push, quick());
    let mut many = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    for _ in 0..70 {
        notify(&mut many, "many", vec![1]);
    }
    // (the answer comes after the relay has read them)
    many.control.send(Message::Ping(Vec::new().into())).unwrap();
    assert!(matches!(many.control.read(), Ok(Message::Pong(_))));
    let mut one = FakeCore::login(r.addr(), 2, &[KEY]).unwrap();
    notify(&mut one, "one", vec![1]);
    one.control.send(Message::Ping(Vec::new().into())).unwrap();
    assert!(matches!(one.control.read(), Ok(Message::Pong(_))));
    drop(answer);
    let bodies: Vec<String> =
        std::iter::from_fn(|| asked.recv_timeout(Duration::from_secs(2)).ok().map(|a| a.2))
            .collect();
    let of = |token: &str| {
        let token = format!(r#""token":"{token}""#);
        bodies.iter().filter(|b| b.contains(&token)).count()
    };
    assert_eq!((of("many"), of("one")), (16, 1));
}

#[test]
fn a_relay_without_a_service_account_passes_no_notifications_on() {
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 1, &[KEY]).unwrap();
    assert!(!core.push);
    // one all the same: passed over, the core stays
    notify(&mut core, "device", vec![1]);
    let _ = pair(r.addr(), &mut core, KEY);
}

/// The lines of the log; every relay of these tests writes into it.
static LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

struct Lines;

fn listen_to_the_log() {
    // (the first of the tests that read it)
    let _ = log::set_logger(&Lines);
    log::set_max_level(log::LevelFilter::Info);
}

impl log::Log for Lines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, r: &log::Record) {
        LOG.lock().unwrap().push(r.args().to_string());
    }

    fn flush(&self) {}
}

/// Sessions that do not begin as Paxon's are named in the log, once each, and go on.
#[test]
fn sessions_of_other_software_are_logged() {
    listen_to_the_log();
    let r = relay(quick());
    let mut core = FakeCore::login(r.addr(), 0x77, &[KEY]).unwrap();
    let of_core = format!("of core {} is not of Paxon", core.id().short());
    let prelude = |role| proto::Prelude::new(role).to_bytes().to_vec();
    let paxon = (prelude(proto::Role::Desktop), prelude(proto::Role::Core));
    let other = (b"GET / HTTP/1.1".to_vec(), b"HTTP/1.1 200 OK".to_vec());
    for ((ask, answer), logged) in [(paxon, 0), (other, 1)] {
        let (mut c, mut d) = pair(r.addr(), &mut core, KEY);
        for _ in 0..2 {
            c.send(Message::Binary(ask.clone().into())).unwrap();
            assert_eq!(recv_bytes(&mut d), ask);
            d.send(Message::Binary(answer.clone().into())).unwrap();
            assert_eq!(recv_bytes(&mut c), answer);
        }
        let lines = LOG.lock().unwrap().clone();
        assert_eq!(lines.iter().filter(|l| l.contains(&of_core)).count(), logged);
    }
    r.stop();
    let lines = LOG.lock().unwrap().clone();
    let counted = "2 sessions, 90 bytes, 0 refused, 0 notifications, 1 sessions not of Paxon";
    assert!(lines.iter().any(|l| l.ends_with(counted)), "{lines:?}");
}

/// The programs of cores and clients stand in the log: release builds, others, none named.
#[test]
fn programs_are_logged_and_counted() {
    listen_to_the_log();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("keys");
    std::fs::write(&file, format!("{}\n", "5c".repeat(32))).unwrap();
    let builds = BuildSettings { key_file: file.to_str().unwrap().into() };
    let listen = "127.0.0.1:0".into();
    let r = spawn(Settings { listen, limits: quick(), builds, ..Settings::default() }).unwrap();
    let build = BuildKey::parse(&"5c".repeat(32)).unwrap();

    // the core: a release build
    let me = Identity::from_seed([0x78; 32]);
    let id = me.core_id();
    let mut control = open(r.addr(), CORE_PATH);
    let FromRelay::Challenge { nonce, .. } = recv(&mut control) else { panic!("no challenge") };
    let bound = Bound::Login { key: &me.public(), nonce: &nonce };
    let program = Program::new("Paxon NT", "4.0.4070", Some(&build), bound);
    send(&mut control, &me.login(&nonce, hashes(&[KEY]), Some(program)));
    assert!(matches!(recv(&mut control), FromRelay::LoggedIn { .. }));
    let mut core = FakeCore { me, control, push: false };

    let ticket = Ticket::of(&KEY);
    let bound = Bound::Connect { core: &id, ticket: &ticket };
    let clients = [
        (
            Some(Program::new("Paxon NT", "4.0.4070", Some(&build), bound)),
            "Paxon NT 4.0.4070 (release build)",
        ),
        (
            Some(Program::new("Paxon NT", "4.0.4070", None, bound)),
            "Paxon NT 4.0.4070 (not a release build)",
        ),
        (Some(Program::new("Fork", "1", None, bound)), "Fork 1 (not Paxon)"),
        (None, "program not named"),
    ];
    let named = clients.map(|(program, named)| {
        let addr = r.addr();
        let client = thread::spawn(move || connect_as(addr, id, KEY, program).unwrap());
        let _data = core.accept(addr);
        client.join().unwrap();
        named
    });
    r.stop();
    let lines = LOG.lock().unwrap().clone();
    let has = |end: String| assert!(lines.iter().any(|l| l.ends_with(&end)), "{end}: {lines:?}");
    has(format!("core {} logged in, Paxon NT 4.0.4070 (release build)", id.short()));
    for n in named {
        has(format!("of core {}: client {n}", id.short()));
    }
    has("cores 1 release, 0 unsealed, 0 other, 0 not named; \
         clients 1 release, 1 unsealed, 1 other, 1 not named"
        .into());
}
