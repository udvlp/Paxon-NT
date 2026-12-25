//! A `paxon-core` reached through a relay on loopback: the core logs in as the setting says,
//! a client with a key of the core gets through (prelude, Noise and messages, each a message
//! the relay passes on),
//! a key taken back is refused at the relay, and the core leaves when the setting is cleared;
//! a relay that goes away and comes back finds the core logged in again.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, Event, RequestId};
use paxon_base::paths::clients_path;
use paxon_link::clients::Clients;
use paxon_link::lock;
use paxon_link::relay;
use paxon_relay::server::{Limits, Settings, spawn};
use proto::stream::connect;
use proto::{Hello, Key, Role, ToClient, ToCore};

const WAIT: Duration = Duration::from_secs(20);

/// A running `paxon-core`, killed when dropped.
struct Core(Child);

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn settings(dir: &Path, relay: &str) -> PathBuf {
    let mut c = config::Config::default();
    c.general.language = "en".into();
    c.general.relay = relay.into();
    let path = dir.join("paxon.toml");
    c.save(&path).unwrap();
    path
}

/// Tries `f` until it gives something.
fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let begun = Instant::now();
    loop {
        if let Some(t) = f() {
            return t;
        }
        assert!(begun.elapsed() < WAIT, "not {what}");
        thread::sleep(Duration::from_millis(100));
    }
}

/// A relay on loopback that lets sessions run at full speed.
fn relay_at(listen: &str) -> paxon_relay::server::Running {
    let limits = Limits { session_bytes_per_second: 0, ..Limits::default() };
    spawn(Settings { listen: listen.into(), limits, ..Settings::default() }).unwrap()
}

/// A connection through the relay that has the core's snapshot.
fn snapshot_through(url: &str, id: &paxon_relay::protocol::CoreId, key: &Key) {
    let t = until("through the relay", || relay::client::client(url, id, key, WAIT).ok());
    let hello =
        Hello { program: "test".into(), name: "test".into(), knows: vec![], ..Hello::default() };
    let c = connect(t.reader, t.writer, Role::Desktop, ("laptop", key), &hello).unwrap();
    let (mut sender, mut receiver) = (c.sender, c.receiver);
    receiver.get_ref().lift(WAIT);
    sender.send(&ToCore::Command { command: Command::Snapshot { request: RequestId(1) } }).unwrap();
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < WAIT, "no snapshot");
        if let ToClient::Event { event: Event::Snapshot { request, .. }, .. } =
            receiver.receive::<ToClient<Event>>().unwrap()
        {
            assert_eq!(request, RequestId(1));
            return;
        }
    }
}

#[test]
fn the_core_logs_in_again_when_the_relay_comes_back() {
    let r = relay_at("127.0.0.1:0");
    let addr: SocketAddr = r.addr();
    let url = format!("ws://{addr}");
    let dir = tempfile::tempdir().unwrap();
    let s = settings(dir.path(), &url);
    let mut clients = Clients::default();
    let key: Key = clients.add("laptop", "2026-12-18".into()).unwrap();
    clients.save(&clients_path(&s)).unwrap();
    let _core = Core(
        Process::new(env!("CARGO_BIN_EXE_paxon-core")).arg("--config").arg(&s).spawn().unwrap(),
    );
    until("started", || lock::running(&s));
    let id = until("a core ID", || relay::key::core_id(&s));
    snapshot_through(&url, &id, &key);
    // a key the core never gave is refused at the relay
    let stranger = Key::from_bytes([9; 32]);
    let refused = relay::client::client(&url, &id, &stranger, WAIT).err().unwrap();
    assert!(refused.contains("ticket"), "{refused}");

    // the relay goes away (and with it everything it knew) and comes back at its address
    drop(r);
    thread::sleep(Duration::from_millis(1500));
    let _r = relay_at(&addr.to_string());
    snapshot_through(&url, &id, &key);
}

/// The window's link through the relay (the core switcher with an access line): it gets
/// the state, and after a broken connection it is through the relay again.
#[test]
fn the_window_runs_on_a_core_behind_the_relay() {
    use paxcore::CoreLink;
    let r = relay_at("127.0.0.1:0");
    let url = format!("ws://{}", r.addr());
    let dir = tempfile::tempdir().unwrap();
    let s = settings(dir.path(), &url);
    let mut clients = Clients::default();
    let key: Key = clients.add("laptop", "2026-12-18".into()).unwrap();
    clients.save(&clients_path(&s)).unwrap();
    let _core = Core(
        Process::new(env!("CARGO_BIN_EXE_paxon-core")).arg("--config").arg(&s).spawn().unwrap(),
    );
    until("started", || lock::running(&s));
    let id = until("a core ID", || relay::key::core_id(&s));
    let line = paxon_link::access::of(&s, "laptop", &key).to_line();
    let choice = paxon_link::link::CoreChoice::from_access(
        &paxon_link::access::Access::parse(&line).unwrap(),
    );
    assert_eq!(choice.relay(), Some((url.clone(), id)));
    let link = until("logged in at the relay", || choice.connect(std::sync::Arc::new(|| {})).ok());
    let state = link.link_state().unwrap();
    assert!(state.address.starts_with("relay 127.0.0.1:"), "{}", state.address);
    assert!(!state.local);
    // (asked again now and then: a command sent while the connection is down is lost)
    let snapshot = |link: &paxon_link::link::RemoteLink, request: u32| {
        let mut tries = 0;
        until("a snapshot", || {
            if tries % 20 == 0 {
                link.send(Command::Snapshot { request: RequestId(request) });
            }
            tries += 1;
            link.take_events().into_iter().find(
                |e| matches!(e, Event::Snapshot { request: q, .. } if *q == RequestId(request)),
            )
        });
    };
    snapshot(&link, 1);
    let before = link.link_state().unwrap().generation;
    link.break_connection();
    // through the relay again: a new session there, the state asked anew or resumed
    snapshot(&link, 2);
    let after = link.link_state().unwrap();
    assert!(after.connected && after.address.starts_with("relay "), "{after:?}");
    assert!(after.generation >= before);
}

#[test]
fn a_client_reaches_the_core_through_the_relay() {
    let r = relay_at("127.0.0.1:0");
    let url = format!("ws://{}", r.addr());
    let dir = tempfile::tempdir().unwrap();
    let s = settings(dir.path(), &url);
    let mut clients = Clients::default();
    let key: Key = clients.add("laptop", "2026-12-18".into()).unwrap();
    clients.save(&clients_path(&s)).unwrap();
    let _core = Core(
        Process::new(env!("CARGO_BIN_EXE_paxon-core")).arg("--config").arg(&s).spawn().unwrap(),
    );
    until("started", || lock::running(&s));
    let id = until("a core ID", || relay::key::core_id(&s));

    // through the relay as soon as the core has logged in
    snapshot_through(&url, &id, &key);

    // the key taken back: the relay no longer lets it through
    let mut clients = Clients::load(&clients_path(&s)).unwrap();
    clients.remove("laptop");
    clients.save(&clients_path(&s)).unwrap();
    let refused = until("refused", || relay::client::client(&url, &id, &key, WAIT).err());
    assert!(refused.contains("ticket"), "{refused}");

    // the relay set off: the core leaves it
    let mut c = config::Config::load(&s).unwrap();
    c.general.relay.clear();
    c.save_core(&s).unwrap();
    let log = s.with_file_name("paxon-core.log");
    until("gone from the relay", || {
        std::fs::read_to_string(&log).ok().filter(|l| l.contains("left (setting changed)"))
    });
    // (the core says so before the relay has seen the connection end; a few tries only, as the
    // relay limits wrong tickets per address)
    let mut gone = String::new();
    for _ in 0..5 {
        gone = relay::client::client(&url, &id, &key, WAIT).err().unwrap();
        if gone.contains("not reachable") {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }
    assert!(gone.contains("not reachable"), "{gone}");
}
