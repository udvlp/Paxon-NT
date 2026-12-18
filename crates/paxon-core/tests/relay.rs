//! A `paxon-core` reached through a relay on loopback: the core logs in as the setting says,
//! a client with a key of the core gets through (prelude, Noise and messages over the relay),
//! a key taken back is refused at the relay, and the core leaves when the setting is cleared.

use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::{Command, Event, RequestId};
use paxon_core::clients::{Clients, clients_path};
use paxon_core::{lock, relay};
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

#[test]
fn a_client_reaches_the_core_through_the_relay() {
    let limits = Limits { session_bytes_per_second: 0, ..Limits::default() };
    let r = spawn(Settings { listen: "127.0.0.1:0".into(), trust_proxy: false, limits }).unwrap();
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
    let id = until("a core ID", || relay::core_id(&s));

    // through the relay as soon as the core has logged in
    let (reader, writer) = until("through the relay", || relay::client(&url, &id, &key).ok());
    let hello = Hello { program: "test".into(), name: "test".into(), knows: vec![] };
    let c = connect(reader, writer, Role::Desktop, ("laptop", &key), &hello).unwrap();
    let (mut sender, mut receiver) = (c.sender, c.receiver);
    sender.send(&ToCore::Command { command: Command::Snapshot { request: RequestId(1) } }).unwrap();
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < WAIT, "no snapshot");
        if let ToClient::Event { event: Event::Snapshot { request, .. }, .. } =
            receiver.receive::<ToClient<Event>>().unwrap()
        {
            assert_eq!(request, RequestId(1));
            break;
        }
    }

    // the key taken back: the relay no longer lets it through
    let mut clients = Clients::load(&clients_path(&s)).unwrap();
    clients.remove("laptop");
    clients.save(&clients_path(&s)).unwrap();
    let refused = until("refused", || relay::client(&url, &id, &key).err());
    assert!(refused.contains("ticket"), "{refused}");

    // the relay set off: the core leaves it
    let mut c = config::Config::load(&s).unwrap();
    c.general.relay.clear();
    c.save_core(&s).unwrap();
    // (once: the relay limits wrong tickets per address)
    let log = s.with_file_name("paxon-core.log");
    until("gone from the relay", || {
        std::fs::read_to_string(&log).ok().filter(|l| l.contains("left (setting changed)"))
    });
    let gone = relay::client(&url, &id, &key).err().unwrap();
    assert!(gone.contains("not reachable"), "{gone}");
}
