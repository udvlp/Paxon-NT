use portable::time::{Duration, Instant};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use paxcore::{ChannelNo, Command, CoreLink, Event, Waker};
use proto::stream;
use proto::wire::{ReadMessage, WriteMessage};
use proto::ws::{WsReader, WsWriter};
use proto::{Hello, Key, Role, ToClient, ToCore};

use super::remote::{CONNECT, Limits, Opened, Target, open, open_on, short_host};
use super::*;
use crate::{lock, transport};

/// The core's side of a WebSocket from the listener `l`.
fn accept_ws(l: &TcpListener) -> (WsReader<TcpStream>, WsWriter<TcpStream>) {
    let (s, _) = l.accept().unwrap();
    let (r, w, _) = proto::ws::server(s.try_clone().unwrap(), s, |_| Ok(())).unwrap();
    (r, w)
}

/// [`open_on`] to the core at `address` with the key "laptop".
fn open_with(address: &str, key: &Key, limits: Limits) -> Result<Opened, ConnectError> {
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
            if let Ok(stream::Incoming::Client(mut a)) = stream::accept(r, w, keys, &hello, None) {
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

/// The threads of a link end with it at once, also while they rest, and `try_now` ends the pause
/// before the next try.
#[test]
fn a_resting_link_looks_when_told() {
    const SOON: Duration = Duration::from_millis(1000);
    /// Every thread of a link has the waker, and so has the link.
    fn ended(waker: &Waker) {
        let begun = Instant::now();
        while Arc::strong_count(waker) > 1 {
            assert!(begun.elapsed() < SOON, "a thread goes on");
            thread::sleep(Duration::from_millis(5));
        }
    }
    let key = Key::from_bytes([4; 32]);
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let accept = |l: &TcpListener| {
        let (r, w) = accept_ws(l);
        let keys = |_: &str| Some(Key::from_bytes([4; 32]));
        let Ok(stream::Incoming::Client(a)) = stream::accept(r, w, keys, &Hello::default(), None)
        else {
            panic!()
        };
        a.connected
    };
    for broken in [false, true] {
        let waker: Waker = Arc::new(|| {});
        let (link, core) = thread::scope(|s| {
            let core = s.spawn(|| accept(&l));
            let link = RemoteLink::connect(&address, ("laptop", &key), waker.clone()).unwrap();
            (link, core.join().unwrap())
        });
        // (into the pause of the heartbeat)
        thread::sleep(Duration::from_millis(100));
        if broken {
            drop(core);
            // the first try, after half a second, fails; the next would come 2 s later
            drop(l.accept().unwrap());
            thread::sleep(Duration::from_millis(200));
            let begun = Instant::now();
            link.try_now();
            drop(l.accept().unwrap());
            assert!(begun.elapsed() < SOON);
            thread::sleep(Duration::from_millis(200));
        } else {
            // the core closes once the window has gone, as it does
            thread::spawn(move || {
                let mut core = core;
                while core.receiver.receive::<ToCore<Command>>().is_ok() {}
            });
        }
        drop(link);
        ended(&waker);
    }
}

type End = stream::Connected<WsReader<TcpStream>, WsWriter<TcpStream>>;

/// A core of one client that goes on as the test says: its connections, accepted one by one.
struct FakeCore {
    listener: TcpListener,
    key: Key,
}

impl FakeCore {
    fn new() -> FakeCore {
        FakeCore {
            listener: TcpListener::bind("127.0.0.1:0").unwrap(),
            key: Key::from_bytes([5; 32]),
        }
    }

    fn accept(&self) -> End {
        let (r, w) = accept_ws(&self.listener);
        let keys = |_: &str| Some(self.key.clone());
        let Ok(stream::Incoming::Client(a)) = stream::accept(r, w, keys, &Hello::default(), None)
        else {
            panic!()
        };
        a.connected
    }

    /// A link to it, and its end of the connection: one that has told run 1 and an event.
    fn linked(&self) -> (RemoteLink, End) {
        let address = self.listener.local_addr().unwrap().to_string();
        let (link, mut core) = thread::scope(|s| {
            let core = s.spawn(|| self.accept());
            let link = RemoteLink::connect(&address, ("laptop", &self.key), Arc::new(|| {}));
            (link.unwrap(), core.join().unwrap())
        });
        core.sender.send(&session()).unwrap();
        core.sender.send(&message(1)).unwrap();
        had(&link, 1);
        (link, core)
    }
}

fn session() -> ToClient<Event> {
    ToClient::Event { seq: 0, event: Event::Session { run: 1 } }
}

fn message(seq: u64) -> ToClient<Event> {
    ToClient::Event { seq, event: Event::Message { text: seq.to_string() } }
}

/// Waits for `message(seq)`.
fn had(link: &RemoteLink, seq: u64) {
    let begun = Instant::now();
    let text = seq.to_string();
    let is = |e: &Event| matches!(e, Event::Message { text: t } if *t == text);
    while !link.take_events().iter().any(is) {
        assert!(begun.elapsed() < Duration::from_secs(10), "no message {seq}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// A command without an answer, given to a line that was dead already: nothing has come from
/// the core since. Once connected again, the client asks for the state anew instead of going on
/// as if the core had it. One after which the core was heard leaves the resume as it is.
#[test]
fn a_command_into_a_dead_line_brings_the_state_anew() {
    for heard in [false, true] {
        let fake = FakeCore::new();
        let (link, mut core) = fake.linked();
        assert!(link.send(Command::Disconnect { channel: ChannelNo::new(1).unwrap() }));
        // (written: the system or the relay has it)
        thread::sleep(Duration::from_millis(200));
        if heard {
            core.sender.send(&message(2)).unwrap();
            had(&link, 2);
        }
        drop(core);
        let mut core = fake.accept();
        core.sender.send(&session()).unwrap();
        core.sender.send(&message(3)).unwrap();
        had(&link, 3);
        assert_eq!(link.link_state().unwrap().generation, u32::from(!heard));
        if heard {
            let m = core.receiver.receive::<ToCore<Command>>().unwrap();
            assert_eq!(m, ToCore::Command { command: Command::Resume { run: 1, after: 2 } });
        }
    }
}

/// A command given to a new connection before the client has resumed on it makes the core go on
/// with its events, and those missed would come too late: the state anew.
#[test]
fn a_command_before_the_resume_brings_the_state_anew() {
    let fake = FakeCore::new();
    let (link, core) = fake.linked();
    drop(core);
    let mut core = fake.accept();
    let begun = Instant::now();
    while !link.connected() {
        assert!(begun.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    assert!(link.send(Command::Disconnect { channel: ChannelNo::new(1).unwrap() }));
    core.sender.send(&session()).unwrap();
    core.sender.send(&message(9)).unwrap();
    had(&link, 9);
    assert_eq!(link.link_state().unwrap().generation, 1);
}
