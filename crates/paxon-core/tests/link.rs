//! The window's side of a core in a process of its own: [`connect_local`] starts `paxon-core`
//! for a settings file (or finds it running), the [`RemoteLink`] is a `CoreLink` like the core
//! in the window's process; at its end the core keeps its links in the settings file, and
//! only them.

use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use paxcore::{Command, ConnStatus, CoreLink, Event, RequestId};
use paxon_core::link::{RemoteLink, connect_local};
use paxon_core::lock;

const WAIT: Duration = Duration::from_secs(20);

fn free_port() -> u16 {
    UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn settings(dir: &Path, call: &str, local: u16, remote: u16) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let mut c = config::Config::default();
    c.general.language = "en".into();
    c.my_calls = vec![config::MyCall { call: call.into(), ssids: vec![0] }];
    let parameters = format!("{}\nF 50\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS);
    let kind = config::DeviceKind::Axudp(config::AxudpSettings {
        host: "127.0.0.1".into(),
        remote_port: remote.into(),
        local_port: local.into(),
        keepalive: 0,
        parameters,
        ..Default::default()
    });
    c.devices = vec![config::Device { kind, disabled: false, saved_connections: vec![] }];
    let path = dir.join("paxon.toml");
    c.save(&path).unwrap();
    path
}

fn program() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_paxon-core"))
}

/// The events of a link, kept.
struct Window {
    link: Option<RemoteLink>,
    log: Vec<Event>,
}

impl Window {
    fn open(settings: &Path) -> Window {
        let link = connect_local(program(), settings, Arc::new(|| {})).unwrap();
        Window { link: Some(link), log: Vec::new() }
    }

    fn link(&self) -> &RemoteLink {
        self.link.as_ref().unwrap()
    }

    fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Event {
        let begun = Instant::now();
        loop {
            self.log.extend(self.link().take_events());
            if let Some(e) = self.log.iter().find(|e| f(e)) {
                return e.clone();
            }
            assert!(begun.elapsed() < WAIT, "no {what}: {:?}", self.log);
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn shutdown(&mut self) -> Vec<Event> {
        Box::new(self.link.take().unwrap()).shutdown(true)
    }
}

/// Waits until `f` is true.
fn until(what: &str, f: impl Fn() -> bool) {
    let begun = Instant::now();
    while !f() {
        assert!(begun.elapsed() < WAIT, "not {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Ends a process the hard way.
fn kill(pid: u32) {
    let pid = pid.to_string();
    let mut c = if cfg!(windows) {
        let mut c = std::process::Command::new("taskkill");
        c.args(["/F", "/PID", &pid]);
        c
    } else {
        let mut c = std::process::Command::new("kill");
        c.args(["-9", &pid]);
        c
    };
    let _ = c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// The cores started by a test, ended whatever happens (a core left running would keep the
/// test's output open, and cargo waiting).
struct Cores(Vec<PathBuf>);

impl Drop for Cores {
    fn drop(&mut self) {
        for s in &self.0 {
            if let Some(info) = lock::running(s) {
                kill(info.pid);
            }
        }
    }
}

fn connected(e: &Event) -> bool {
    matches!(e, Event::Channel(i) if i.channel == 1 && i.status == ConnStatus::Connected)
}

#[test]
fn the_window_runs_on_a_core_of_its_own_which_keeps_its_links() {
    let dir = tempfile::tempdir().unwrap();
    let (pa, pb) = (free_port(), free_port());
    let sa = settings(&dir.path().join("A"), "TEST1", pa, pb);
    let sb = settings(&dir.path().join("B"), "TEST2", pb, pa);
    let _cores = Cores(vec![sa.clone(), sb.clone()]);
    // started by the first, found running by the second
    let mut a = Window::open(&sa);
    assert!(a.link().separate());
    let pid = lock::running(&sa).unwrap().pid;
    let mut again = Window::open(&sa);
    assert_eq!(lock::running(&sa).unwrap().pid, pid);
    let mut b = Window::open(&sb);

    a.link().send(Command::Snapshot { request: RequestId(3) });
    a.wait("snapshot", |e| matches!(e, Event::Snapshot { request: RequestId(3), .. }));
    a.link().send(Command::Connect {
        request: RequestId(4),
        channel: Some(1),
        port: 0,
        radio: None,
        my_call: "TEST1".into(),
        path: "TEST2".into(),
    });
    a.wait("A connected", connected);
    b.wait("B connected", connected);
    again.wait("A connected (second window)", connected);

    // meanwhile the window changes the settings: the core keeps that and adds its links
    let mut c = config::Config::load(&sa).unwrap();
    c.general.channels = 5;
    c.save(&sa).unwrap();
    let events = a.shutdown();
    assert!(matches!(events.last(), Some(Event::Stopped)));
    assert!(events.iter().any(|e| matches!(e, Event::LinksSaved { links } if links.len() == 1)));
    // (shutdown has waited for the core to write its settings)
    assert!(lock::running(&sa).is_none());
    let c = config::Config::load(&sa).unwrap();
    assert_eq!(c.general.channels, 5);
    assert_eq!(c.devices[0].saved_connections.len(), 1);
    // the other window of A is told that the core ends, not that it is lost
    again.wait("A stopped (second window)", |e| matches!(e, Event::Stopped));
    until("A closed (second window)", || again.link().closed());
    assert_eq!(again.link().link_state().unwrap().generation, 0);
    // B's core gone without a word: the window sees the connection lost, the core started
    // again and connected again
    let old = lock::running(&sb).unwrap().pid;
    kill(old);
    until("B lost", || !b.link().connected());
    until("B again", || b.link().link_state().is_some_and(|s| s.connected && s.generation == 1));
    assert!(!b.link().closed());
    assert_ne!(lock::running(&sb).unwrap().pid, old);
    b.link().send(Command::Snapshot { request: RequestId(5) });
    b.wait("snapshot again", |e| matches!(e, Event::Snapshot { request: RequestId(5), .. }));
    let events = b.shutdown();
    assert!(matches!(events.last(), Some(Event::Stopped)));
}
