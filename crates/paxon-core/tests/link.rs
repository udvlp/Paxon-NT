//! The window's side of a core in a process of its own: [`connect_local`] starts `paxon-core`
//! for a settings file (or finds it running), the [`RemoteLink`] is a `CoreLink` like the core
//! in the window's process; at its end the core keeps its links in the settings file, and
//! only them. A core started by a window ends after its last window has gone, unless the
//! settings keep it running.

#[path = "../../devices/tests/ports/mod.rs"]
mod ports;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use paxcore::PortId;
use paxcore::testing::ch;
use paxcore::{Command, ConnStatus, CoreLink, Event, RequestId};
use paxon_link::link::{RemoteLink, connect_local};
use paxon_link::lock;

use ports::free_port;

const WAIT: Duration = Duration::from_secs(20);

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
    c.devices = vec![config::Device::new(kind)];
    let path = dir.join("paxon.toml");
    c.save(&path).unwrap();
    path
}

/// The cores started end soon after their last window (they inherit the variable).
fn short_linger() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before any thread of this test program starts a core
    ONCE.call_once(|| unsafe { std::env::set_var("PAXON_CORE_LINGER_MS", "300") });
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
        Window::open_with(settings, None)
    }

    /// A window that takes the core of the service with the settings `service` if it runs.
    fn open_with(settings: &Path, service: Option<&Path>) -> Window {
        let link = connect_local(program(), settings, service, Arc::new(|| {})).unwrap();
        // as a window starts: from its first question on it hears all
        link.send(Command::Snapshot { request: RequestId(1) });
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

    /// Closes the window: it leaves the core.
    fn close(&mut self) -> Vec<Event> {
        Box::new(self.link.take().unwrap()).shutdown(true)
    }

    /// Running without a window, Stop core.
    fn stop_core(&mut self) -> Vec<Event> {
        self.link.take().unwrap().stop_core(true)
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
            // (asked first: one that ends by itself just now may have left its process ID to
            // the core of another test)
            if paxon_link::link::end_core(s).is_err()
                && let Some(info) = lock::running(s)
            {
                kill(info.pid);
            }
        }
    }
}

fn connected(e: &Event) -> bool {
    matches!(e, Event::Channel { info: i } if i.channel == 1 && i.status == ConnStatus::Connected)
}

/// K-11: a window takes the running core of the system service and starts none of its own;
/// without the service it starts its own.
#[test]
fn a_window_takes_the_core_of_the_service() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let (pa, pb) = (free_port(), free_port());
    let service = settings(&dir.path().join("service"), "TEST1", pa, pb);
    let own = settings(&dir.path().join("own"), "TEST2", pb, pa);
    let _cores = Cores(vec![service.clone(), own.clone()]);
    // the service's core (here started by a window of its own)
    let mut s = Window::open(&service);
    let pid = lock::running(&service).unwrap().pid;
    let mut w = Window::open_with(&own, Some(&service));
    // the service core's settings (its call)
    w.wait("the state", |e| {
        matches!(e, Event::Snapshot { snapshot, .. } if snapshot.settings.my_calls[0].call == "TEST1")
    });
    assert!(lock::running(&own).is_none(), "no core of its own");
    assert_eq!(lock::running(&service).unwrap().pid, pid);
    w.close();
    s.close();
    until("the service core ended", || lock::running(&service).is_none());
    // no service: its own
    let mut w = Window::open_with(&own, Some(&service));
    assert!(lock::running(&own).is_some());
    w.close();
}

/// A window that leaves its core with `KeepRunning` leaves it running (the user chose
/// "run in the background" when closing it); the next window that comes and goes without it
/// ends the core as before.
#[test]
fn a_core_asked_to_keep_running_outlives_its_window_once() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let own = settings(dir.path(), "TEST1", free_port(), free_port());
    let _cores = Cores(vec![own.clone()]);
    let mut w = Window::open(&own);
    let pid = lock::running(&own).unwrap().pid;
    w.wait("the state", |e| matches!(e, Event::Snapshot { .. }));
    assert!(w.link().send(Command::KeepRunning {}));
    w.close();
    // well past the linger of 300 ms
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(lock::running(&own).map(|i| i.pid), Some(pid), "still running");
    let mut w = Window::open(&own);
    w.wait("the state", |e| matches!(e, Event::Snapshot { .. }));
    assert_eq!(lock::running(&own).map(|i| i.pid), Some(pid), "the same core");
    w.close();
    until("the core ended", || lock::running(&own).is_none());
}

/// A window that changes the address for other computers has the running core listen there at
/// once, and only this computer reach it again when it is taken away; the core tells how
/// others reach it. This computer's windows reach it all the while at the address of its lock.
#[test]
fn a_new_address_for_other_computers_applies_at_once() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let own = settings(dir.path(), "TEST1", free_port(), free_port());
    let _cores = Cores(vec![own.clone()]);
    let mut w = Window::open(&own);
    let local = lock::running(&own).unwrap().address;
    assert!(local.ip().is_loopback(), "{local}");
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut request = 10;
    let mut put = |w: &mut Window, listen: &str| {
        request += 1;
        w.log.clear();
        w.link().send(Command::CoreSettings { request: RequestId(request) });
        let Event::CoreSettings { settings: text, .. } =
            w.wait("the settings", |e| matches!(e, Event::CoreSettings { .. }))
        else {
            unreachable!()
        };
        let mut c = config::Config::default().with_core_settings(&text).unwrap().value;
        c.general.listen = listen.into();
        let new = c.settings_toml().unwrap();
        let base = Some(config::revision(&text));
        w.link().send(Command::PutCoreSettings { settings: new, base });
        request += 1;
        w.link().send(Command::ListClients { request: RequestId(request) });
        let Event::Clients { reach, .. } =
            w.wait("the clients", |e| matches!(e, Event::Clients { .. }))
        else {
            unreachable!()
        };
        reach.unwrap()
    };
    let reach = put(&mut w, &format!("127.0.0.1:{port}"));
    assert!(reach.listening && reach.port == port && reach.error.is_empty(), "{reach:?}");
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_ok());
    let reach = put(&mut w, "");
    assert!(!reach.listening && reach.listen.is_empty(), "{reach:?}");
    until("the listener ended", || std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
    assert_eq!(lock::running(&own).unwrap().address, local);
    w.close();
}

/// K-8: the window's own core gives way to a service being set up: it ends, the link starts
/// no other meanwhile and goes over to the service's core once that runs.
#[test]
fn the_own_core_gives_way_to_the_service() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let (pa, pb) = (free_port(), free_port());
    let service = settings(&dir.path().join("service"), "TEST1", pa, pb);
    let own = settings(&dir.path().join("own"), "TEST2", pb, pa);
    let _cores = Cores(vec![service.clone(), own.clone()]);
    let mut w = Window::open_with(&own, Some(&service));
    assert!(lock::running(&own).is_some());
    w.link().wait_for_service(true);
    paxon_link::link::end_core(&own).unwrap();
    assert!(lock::running(&own).is_none());
    std::thread::sleep(Duration::from_millis(1500));
    assert!(lock::running(&own).is_none(), "no core of its own meanwhile");
    // the service's core (here started by a window of its own)
    let mut s = Window::open(&service);
    let address = lock::running(&service).unwrap().address.to_string();
    until("the link on the service's core", || {
        w.link().link_state().is_some_and(|l| l.connected && l.address == address)
    });
    assert!(lock::running(&own).is_none());
    w.close();
    s.close();
}

/// K-4: the core of a service set up on this computer (its settings named by
/// `PAXON_TEST_SERVICE`) answers a window over loopback; run by CI after
/// `paxon-core --install-service`.
#[test]
#[ignore]
fn the_service_core_answers() {
    let service = PathBuf::from(std::env::var("PAXON_TEST_SERVICE").expect("PAXON_TEST_SERVICE"));
    until("the service core runs", || lock::running(&service).is_some());
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("paxon.toml");
    let mut w = Window::open_with(&own, Some(&service));
    w.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    assert!(lock::running(&own).is_none(), "no core of its own");
    w.close();
}

#[test]
fn the_window_runs_on_a_core_of_its_own_which_keeps_its_links() {
    short_linger();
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
    // each window hears the events from its first question on: the link comes after that
    let first = |e: &Event| matches!(e, Event::Snapshot { request: RequestId(1), .. });
    again.wait("snapshot (second window)", first);
    b.wait("snapshot of B", first);

    a.link().send(Command::Snapshot { request: RequestId(3) });
    a.wait("snapshot", |e| matches!(e, Event::Snapshot { request: RequestId(3), .. }));
    a.link().send(Command::Connect {
        request: RequestId(4),
        channel: Some(ch(1)),
        port: PortId(0),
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
    let events = a.stop_core();
    assert!(matches!(events.last(), Some(Event::Stopped { .. })));
    assert!(events.iter().any(|e| matches!(e, Event::LinksSaved { links } if links.len() == 1)));
    // (stop_core has waited for the core to write its settings)
    assert!(lock::running(&sa).is_none());
    let c = config::Config::load(&sa).unwrap();
    assert_eq!(c.general.channels, 5);
    assert_eq!(c.devices[0].saved_connections.len(), 1);
    // the other window of A is told that the core ends, not that it is lost
    again.wait("A stopped (second window)", |e| matches!(e, Event::Stopped { .. }));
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
    // the last window closed: the core ends soon
    let events = b.close();
    assert!(matches!(events.last(), Some(Event::Stopped { .. })));
    until("B's core ended", || lock::running(&sb).is_none());
}

/// A core left running without a window ends for an update, its links kept, and runs again
/// afterwards, also without a window; one that does not run leaves nothing to take up.
#[test]
fn a_core_steps_aside_for_an_update_and_comes_back() {
    use paxon_link::aside;
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("U"), "TEST9", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    assert_eq!(aside::step_aside(&s), Ok(()));
    assert!(!aside::take_note(&s), "no core ran");
    let mut w = Window::open(&s);
    w.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    w.link().send(Command::KeepRunning {});
    w.close();
    std::thread::sleep(Duration::from_millis(800));
    let pid = lock::running(&s).expect("goes on without a window").pid;
    // as the setup asks for it
    let done = std::process::Command::new(program())
        .args(["--step-aside", "--config"])
        .arg(&s)
        .status()
        .unwrap();
    assert!(done.success());
    assert!(lock::running(&s).is_none());
    assert!(aside::take_note(&s));
    assert!(!aside::take_note(&s), "taken once");
    aside::come_back(program(), &s).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let again = lock::running(&s).expect("runs again without a window").pid;
    assert_ne!(again, pid);
}

/// After an update of the Linux packages a core that goes on without a window ends, its links
/// kept, for the window started again to start the new one.
#[test]
fn a_core_makes_way_after_an_update_of_the_packages() {
    use paxon_link::{aside, packages};
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("P"), "TEST9", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    aside::come_back(program(), &s).unwrap();
    assert!(lock::running(&s).is_some());
    packages::renew_core(&s);
    assert!(lock::running(&s).is_none());
    assert!(aside::take_note(&s));
}

/// The core of the user's service is restarted by systemd, not ended (it would stay away);
/// another core is not. With a systemd of the user, on a computer without that service:
/// `cargo test -p paxon-core --test link users_service -- --ignored`.
#[cfg(target_os = "linux")]
#[test]
#[ignore]
fn the_core_of_the_users_service_is_restarted() {
    use paxon_link::{aside, packages};
    use paxon_system::service;
    let systemctl = |args: &[&str]| {
        std::process::Command::new("systemctl").arg("--user").args(args).status().unwrap().success()
    };
    assert!(!systemctl(&["is-active", "--quiet", service::UNIT]), "a service of the user runs");
    let dir = tempfile::tempdir().unwrap();
    let mine = settings(&dir.path().join("S"), "TEST9", free_port(), free_port());
    let other = settings(&dir.path().join("O"), "TEST8", free_port(), free_port());
    let _cores = Cores(vec![mine.clone(), other.clone()]);
    let started = std::process::Command::new("systemd-run")
        .args(["--user", "--unit", service::UNIT, "--service-type=notify"])
        .arg(program())
        .args(["--service", "--config"])
        .arg(&mine)
        .status()
        .unwrap();
    assert!(started.success());
    aside::come_back(program(), &other).unwrap();
    let pid = |s: &std::path::Path| lock::running(s).map(|i| i.pid);
    let (first, elsewhere) = (pid(&mine).unwrap(), pid(&other).unwrap());
    assert!(!service::restart_user_core(elsewhere));
    packages::renew_core(&mine);
    let again = pid(&mine);
    let noted = aside::take_note(&mine);
    let active = systemctl(&["is-active", "--quiet", service::UNIT]);
    systemctl(&["stop", service::UNIT]);
    assert!(again.is_some_and(|p| p != first) && active && !noted, "{first} {again:?}");
    assert_eq!(pid(&other), Some(elsewhere));
}

/// The setup ends the programs that run from its folder, and only those, notes how they ran,
/// and starts them again as they were.
#[cfg(windows)]
#[test]
fn the_setup_ends_the_programs_of_its_folder_and_starts_them_again() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("Program Files");
    std::fs::create_dir_all(&installed).unwrap();
    let copy = installed.join("paxon-core.exe");
    std::fs::copy(program(), &copy).unwrap();
    let mine = settings(&dir.path().join("my data"), "TEST9", free_port(), free_port());
    let other = settings(&dir.path().join("O"), "TEST8", free_port(), free_port());
    let _cores = Cores(vec![mine.clone(), other.clone()]);
    paxon_link::aside::come_back(&copy, &mine).unwrap();
    paxon_link::aside::come_back(program(), &other).unwrap();
    let pid = lock::running(&mine).expect("runs without a window").pid;
    let elsewhere = lock::running(&other).unwrap().pid;
    let close = || {
        let mut c = std::process::Command::new(program());
        c.arg("--close-running").arg(&installed).arg("--again").arg(dir.path());
        c.status().unwrap()
    };
    assert!(close().success());
    assert!(lock::running(&mine).is_none());
    assert_eq!(lock::running(&other).map(|i| i.pid), Some(elsewhere), "from another folder");
    // it can be replaced now
    std::fs::copy(program(), &copy).unwrap();
    let note = dir.path().join(paxon_system::running::CORES);
    let line = format!("{}\tconfig={}\n", copy.display(), mine.display());
    assert_eq!(std::fs::read_to_string(&note).unwrap(), line);
    assert!(!dir.path().join(paxon_system::running::WINDOWS).exists());
    // nothing runs: nothing to do, and the note stays
    assert!(close().success());
    assert_eq!(std::fs::read_to_string(&note).unwrap(), line);
    match paxon_system::running::start_again(&note) {
        Ok(()) => {}
        // (a test run without a desktop: no user to start it as)
        Err(e) if e.contains("the user's desktop") => {
            eprintln!("{e}");
            return;
        }
        Err(e) => panic!("{e}"),
    }
    let again = lock::running(&mine).expect("runs again without a window").pid;
    assert_ne!(again, pid);
    // before the folder goes
    assert!(close().success());
}

/// Other console rows make the journals anew, longer or shorter; the core goes on and its
/// connections stay.
#[test]
fn other_console_rows_leave_the_connections_alone() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let (pa, pb) = (free_port(), free_port());
    let sa = settings(&dir.path().join("A"), "TEST7", pa, pb);
    let sb = settings(&dir.path().join("B"), "TEST8", pb, pa);
    let _cores = Cores(vec![sa.clone(), sb.clone()]);
    let mut a = Window::open(&sa);
    let pid = lock::running(&sa).unwrap().pid;
    let mut b = Window::open(&sb);
    let first = |e: &Event| matches!(e, Event::Snapshot { request: RequestId(1), .. });
    let Event::Snapshot { snapshot, .. } = a.wait("snapshot of A", first) else { unreachable!() };
    b.wait("snapshot of B", first);
    a.link().send(Command::Connect {
        request: RequestId(4),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "TEST7".into(),
        path: "TEST8".into(),
    });
    a.wait("A connected", connected);
    b.wait("B connected", connected);

    let mut text = a.link().core_settings().unwrap();
    for (n, rows) in [3000, 500, 30_000, 1250].into_iter().enumerate() {
        // as OK of the settings dialog does it
        let mut c = config::Config::default().with_core_settings(&text).unwrap().value;
        c.general.console_rows = rows;
        let mut s = snapshot.settings.clone();
        s.console_rows = rows as usize;
        a.link().send(Command::DeviceNumbers { numbers: vec![Some(PortId(0))] });
        a.link().send(Command::Settings { settings: s });
        let base = Some(config::revision(&text));
        text = c.settings_toml().unwrap();
        a.link().send(Command::PutCoreSettings { settings: text.clone(), base });
        let line = format!("line {n}\r");
        a.link().send(Command::SendText { channel: paxcore::Console::Channel(ch(1)), text: line });
        let request = RequestId(20 + n as u32);
        let page =
            |channel| Command::JournalPage { request, channel, before: None, count: rows as usize };
        a.link().send(page(paxcore::Console::Channel(ch(1))));
        a.wait(
            "the journal",
            |e| matches!(e, Event::JournalPage { request: r, .. } if *r == request),
        );
        let said = format!("line {n}");
        b.wait(
            "the line at B",
            |e| matches!(e, Event::Output { text, .. } if text.contains(&said)),
        );
        until("written", || config::Config::load(&sa).unwrap().general.console_rows == rows);
    }
    a.log.extend(a.link().take_events());
    let gone = |e: &&Event| {
        matches!(e, Event::Channel { info: i } if i.channel == 1
            && i.status == ConnStatus::Disconnected)
    };
    let last = a.log.iter().rposition(connected).unwrap();
    assert_eq!(a.log[last..].iter().find(gone), None);
    assert_eq!(b.log.iter().skip_while(|e| !connected(e)).find(gone), None);
    assert_eq!(lock::running(&sa).unwrap().pid, pid, "the same core");
    a.stop_core();
    b.stop_core();
}

#[test]
fn the_core_ends_with_its_last_window_unless_it_is_kept_running() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("C"), "TEST3", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut first = Window::open(&s);
    let mut second = Window::open(&s);
    let pid = lock::running(&s).unwrap().pid;
    // one window gone: the core stays for the other
    first.close();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(lock::running(&s).map(|i| i.pid), Some(pid));
    second.link().send(Command::Snapshot { request: RequestId(1) });
    second.wait("snapshot", |e| matches!(e, Event::Snapshot { request: RequestId(1), .. }));
    // kept running: the last window gone, the core stays
    let mut c = config::Config::load(&s).unwrap();
    c.general.core_keep_running = true;
    c.save(&s).unwrap();
    second.close();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(lock::running(&s).map(|i| i.pid), Some(pid));
    // a window comes and goes again: still running; Running without a window, Stop core ends it
    let mut third = Window::open(&s);
    assert_eq!(lock::running(&s).map(|i| i.pid), Some(pid));
    let mut fourth = Window::open(&s);
    third.close();
    let events = fourth.stop_core();
    assert!(matches!(events.last(), Some(Event::Stopped { .. })));
    assert!(lock::running(&s).is_none());
    // not kept: the last window gone, the core ends
    let mut c = config::Config::load(&s).unwrap();
    c.general.core_keep_running = false;
    c.save(&s).unwrap();
    let mut last = Window::open(&s);
    assert_ne!(lock::running(&s).map(|i| i.pid), Some(pid));
    last.close();
    until("the core ended", || lock::running(&s).is_none());
}

/// PaxNet switched on keeps the core running without a window; switched off, the core ends with
/// the last one.
#[test]
fn paxnet_keeps_the_core_running() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("N"), "TEST9", free_port(), free_port());
    let mut c = config::Config::load(&s).unwrap();
    let node = config::NodeSettings { call: "DB0ABC".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(node)));
    c.save(&s).unwrap();
    let _cores = Cores(vec![s.clone()]);
    let mut window = Window::open(&s);
    let pid = lock::running(&s).unwrap().pid;
    window.close();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(lock::running(&s).map(|i| i.pid), Some(pid));
    let mut window = Window::open(&s);
    let mut c = config::Config::load(&s).unwrap();
    c.devices.last_mut().unwrap().disabled = true;
    c.save(&s).unwrap();
    window.close();
    until("the core ended", || lock::running(&s).is_none());
}

/// The beacons are in the settings file: those of PaxNet written as lines before are taken over,
/// one a window makes is written and goes on after a new start if it is to, and a window that
/// writes the settings, also one of before, leaves them alone.
#[test]
fn the_core_keeps_the_beacons() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("B"), "TEST9", free_port(), free_port());
    let mut c = config::Config::load(&s).unwrap();
    let beacons = vec!["30 0 QST :Digi".into(), "x".into()];
    let node = config::NodeSettings { call: "DB0ABC".into(), beacons, ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(node)));
    c.save(&s).unwrap();
    let _cores = Cores(vec![s.clone()]);
    let kept = || config::Config::load(&s).unwrap().beacons;
    let lines = || config::Config::load(&s).unwrap().running_paxnet().unwrap().beacons.clone();
    let list = |w: &mut Window| {
        w.link().send(Command::Snapshot { request: RequestId(1) });
        match w.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. })) {
            Event::Snapshot { snapshot, .. } => snapshot.beacons.unwrap(),
            _ => unreachable!(),
        }
    };

    let mut w = Window::open(&s);
    assert!(w.link().keeps_beacons());
    let digi = kept();
    assert_eq!((digi.len(), &digi[0].text[..], &digi[0].call[..]), (1, "Digi", ""));
    assert_eq!(lines(), ["x"]);
    assert_eq!(list(&mut w)[0].beacon, digi[0]);
    let own = |text: &str, restart| config::BeaconSettings {
        call: "TEST9".into(),
        text: text.into(),
        restart,
        ..Default::default()
    };
    // (the settings of before are a base still when only a beacon has changed)
    let base = Some(config::revision(&w.link().core_settings().unwrap()));
    for (text, restart) in [("stays", true), ("ends", false)] {
        w.link().send(Command::PutBeacon { id: 0, beacon: own(text, restart) });
    }
    let all = [digi[0].clone(), own("stays", true), own("ends", false)];
    until("written", || kept() == all);
    w.wait("the change", |e| matches!(e, Event::CoreSettingsChanged { .. }));
    // a window that knows none of them, and has a line more for PaxNet
    let mut old = config::Config::load(&s).unwrap();
    old.beacons.clear();
    old.general.channels = 6;
    if let config::DeviceKind::Node(n) = &mut old.devices[1].kind {
        n.beacons = vec!["10 * QST :new".into()];
    }
    let settings = old.settings_toml().unwrap();
    w.link().send(Command::PutCoreSettings { settings, base });
    until("written", || kept().len() == 4);
    assert_eq!(config::Config::load(&s).unwrap().general.channels, 6);
    assert_eq!((&kept()[..3], &kept()[3].text[..]), (&all[..], "new"));
    assert_eq!(lines(), ["x"]);
    w.stop_core();

    let mut w = Window::open(&s);
    let on: Vec<bool> = list(&mut w).iter().map(|b| b.next.is_some()).collect();
    assert_eq!(on, [true, true, false, true]);
    w.stop_core();
}

/// A termination signal ends the core as a client would: its settings written, its lock file
/// gone.
#[cfg(unix)]
#[test]
fn a_termination_signal_ends_the_core_cleanly() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("D"), "TEST4", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let w = Window::open(&s);
    let pid = lock::running(&s).unwrap().pid;
    let status = std::process::Command::new("kill").args(["-TERM", &pid.to_string()]).status();
    assert!(status.unwrap().success());
    until("the core ended", || lock::running(&s).is_none());
    until("the window told", || w.link().closed());
    let log = std::fs::read_to_string(dir.path().join("D").join("paxon-core.log")).unwrap();
    assert!(log.contains("core ended"), "{log}");
}

/// A core of another version (still running after an update) is stopped with the emergency
/// brake, with its key from the lock file only; it keeps its links.
#[test]
fn the_emergency_brake_stops_the_local_core() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("E"), "TEST5", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut w = Window::open(&s);
    let info = lock::running(&s).unwrap();
    let wrong = lock::CoreInfo { key: proto::Key::from_bytes([1; 32]), ..info.clone() };
    assert!(paxon_link::link::pull_brake(&wrong).is_err());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(lock::running(&s).map(|i| i.pid), Some(info.pid));
    paxon_link::link::pull_brake(&info).unwrap();
    // one look at the lock: between two the core may end
    until("the core ended", || lock::running(&s).is_none_or(|i| i.pid != info.pid));
    // replaced by the core of the window that braked: the other windows connect again (CC-2)
    w.wait("the window told", |e| matches!(e, Event::Stopped { restart: true }));
    assert!(!w.link().closed());
    let log = std::fs::read_to_string(dir.path().join("E").join("paxon-core.log")).unwrap();
    assert!(log.contains("emergency brake"), "{log}");
}

/// The window takes the core's settings from the core and gives them back changed; the core
/// writes them to its files, the window's files stay the window's.
#[test]
fn the_window_reads_and_changes_the_settings_of_the_core() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("F"), "TEST6", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut w = Window::open(&s);
    let text = w.link().core_settings().unwrap();
    assert!(text.contains("TEST6") && !text.contains("[display"), "{text}");
    let mine = config::Config::default();
    let mut c = mine.with_core_settings(&text).unwrap().value;
    assert_eq!(c.my_calls[0].call, "TEST6");
    c.general.channels = 6;
    c.display.font_percent = 175;
    // a second window on the same core is told, the one that changed them is not
    let mut other = Window::open(&s);
    // (answered once the core has it: it is there before the change comes)
    other.link().send(Command::Snapshot { request: RequestId(1) });
    other.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    w.link().send(Command::DeviceNumbers { numbers: vec![Some(PortId(4))] });
    let base = Some(config::revision(&text));
    // (with a field this core does not know: it reads the text otherwise)
    let first = format!("{}\n[later]\nfield = 1\n", c.settings_toml().unwrap());
    w.link().send(Command::PutCoreSettings { settings: first.clone(), base });
    until("written", || config::Config::load(&s).unwrap().general.channels == 6);
    let told = other.wait("the change", |e| matches!(e, Event::CoreSettingsChanged { .. }));
    let Event::CoreSettingsChanged { settings, device_numbers } = told else { unreachable!() };
    assert!(settings.contains("channels = 6"), "{settings}");
    assert_eq!(device_numbers, Some(vec![Some(PortId(4))]));
    std::thread::sleep(Duration::from_millis(200));
    w.log.extend(w.link().take_events());
    assert!(!w.log.iter().any(|e| matches!(e, Event::CoreSettingsChanged { .. })), "{:?}", w.log);
    // the ports also come with the settings asked for
    other.link().send(Command::CoreSettings { request: paxcore::RequestId(7) });
    let answer = other.wait("the settings", |e| matches!(e, Event::CoreSettings { .. }));
    let Event::CoreSettings { device_numbers, folders, .. } = answer else { unreachable!() };
    // with what empty folders in them mean on the core's computer
    assert_eq!(folders, Some(paxon_engine::state::default_folders(s.parent())));
    assert_eq!(device_numbers, Some(vec![Some(PortId(4))]));
    // a change made from the settings before is refused: the other window learns by whom
    let mut late = c.clone();
    late.general.channels = 9;
    let stale = late.settings_toml().unwrap();
    other.link().send(Command::PutCoreSettings { settings: stale, base });
    let refused = other.wait("the refusal", |e| matches!(e, Event::CoreSettingsRefused { .. }));
    let Event::CoreSettingsRefused { by, settings, .. } = refused else { unreachable!() };
    assert!(by.starts_with("local") && settings.contains("channels = 6"), "{by}: {settings}");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(config::Config::load(&s).unwrap().general.channels, 6);
    // a change made from no settings of the core is refused as well (CC-3)
    let mut blind = late.clone();
    blind.general.channels = 3;
    let blind = blind.settings_toml().unwrap();
    other.link().send(Command::PutCoreSettings { settings: blind, base: None });
    other.wait("the refusal", |e| matches!(e, Event::CoreSettingsRefused { .. }));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(config::Config::load(&s).unwrap().general.channels, 6);
    // the window that wrote them last makes its next change from its own text (CC-18)
    let mut next = c.clone();
    next.general.channels = 7;
    let base = Some(config::revision(&first));
    w.link().send(Command::PutCoreSettings { settings: next.settings_toml().unwrap(), base });
    until("written again", || config::Config::load(&s).unwrap().general.channels == 7);
    other.close();
    let window = config::client_path(&s);
    let before = std::fs::read_to_string(&window).unwrap();
    assert!(!before.contains("175"));
    w.stop_core();
    assert_eq!(std::fs::read_to_string(&window).unwrap(), before);
    assert_eq!(config::Config::load(&s).unwrap().general.channels, 7);
}

/// A channel a window keeps for its connect dialog is given free when the window goes.
#[test]
fn a_reservation_ends_with_its_window() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("R"), "TEST7", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    let mut b = Window::open(&s);
    a.link().send(Command::Reserve { channel: ch(1), reserved: true });
    // (answered after the reservation: the core has it before the other window connects)
    a.link().send(Command::Snapshot { request: RequestId(2) });
    a.wait(
        "the snapshot",
        |e| matches!(e, Event::Snapshot { request, .. } if *request == RequestId(2)),
    );
    let connect = |w: &mut Window, request: u32| {
        w.link().send(Command::Connect {
            request: RequestId(request),
            channel: None,
            port: PortId(0),
            radio: None,
            my_call: "TEST7".into(),
            path: format!("TEST{request}"),
        });
        let answer = w.wait(
            "the connect",
            |e| matches!(e, Event::ConnectResult { request: r, .. } if *r == RequestId(request)),
        );
        let Event::ConnectResult { channel, result, .. } = answer else { unreachable!() };
        assert!(result.is_ok(), "{result:?}");
        channel
    };
    assert_eq!(connect(&mut b, 8), Some(ch(2)), "channel 1 is kept by the other window");
    a.close();
    // its reservation goes with it: the next connect takes channel 1
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(connect(&mut b, 9), Some(ch(1)));
    b.stop_core();
}

/// Two windows change the same station: the later change, made from the station before
/// the first, is refused and told to its window alone.
#[test]
fn a_station_changed_meanwhile_is_not_overwritten() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("S"), "TEST8", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    let mut b = Window::open(&s);
    let change = |w: &Window, name: &str, base: u64| {
        let mut e = paxcore::Station::new("DB0ABC");
        e.name = name.into();
        w.link().send(Command::ChangeStation {
            request: RequestId(1),
            call: "DB0ABC".into(),
            station: Some(e),
            base,
        });
    };
    // (both hear what goes to all from their first question on)
    a.wait("the state", |e| matches!(e, Event::Snapshot { .. }));
    b.wait("the state", |e| matches!(e, Event::Snapshot { .. }));
    change(&a, "Erster", 0);
    // taken: answered to the one that asked (its question is done with, CC-20)
    a.wait("taken", |e| matches!(e, Event::StationChanged { request: RequestId(1) }));
    let told = b.wait("the new station", |e| matches!(e, Event::Station { station: Some(_), .. }));
    let Event::Station { station: Some(first), .. } = told else { unreachable!() };
    assert_eq!(first.name, "Erster");
    // b had no station when it began: too late
    change(&b, "Zweiter", 0);
    let refused = b.wait("the refusal", |e| matches!(e, Event::StationRefused { .. }));
    let Event::StationRefused { station: Some(now), .. } = refused else { unreachable!() };
    assert_eq!(now.name, "Erster");
    // from the station as it is now: taken
    change(&b, "Zweiter", paxcore::Station::revision_of(Some(&first)));
    a.wait(
        "the change",
        |e| matches!(e, Event::Station { station: Some(st), .. } if st.name == "Zweiter"),
    );
    assert!(!a.log.iter().any(|e| matches!(e, Event::StationRefused { .. })), "{:?}", a.log);
    b.close();
    a.stop_core();
}

/// A connection that breaks while the core runs on: the window gets what it missed, and
/// need not ask for the state anew.
#[test]
fn a_broken_connection_resumes_where_it_was() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("C"), "TEST5", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    let mut b = Window::open(&s);
    a.wait("snapshot", |e| matches!(e, Event::Snapshot { .. }));
    a.link().break_connection();
    until("broken", || !a.link().connected());
    // meanwhile on the core: a connect in channel 1
    b.link().send(Command::Connect {
        request: RequestId(2),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "TEST5".into(),
        path: "TEST6".into(),
    });
    b.wait("the connect", |e| matches!(e, Event::ConnectResult { .. }));
    // the window is back, has seen the connect, and is the same connection to its window
    a.wait("the connect missed", |e| matches!(e, Event::Channel { info: i } if i.channel == 1));
    assert!(a.link().connected());
    assert_eq!(a.link().link_state().unwrap().generation, 0);
    // (the core logs it after it has sent the events)
    let log = || std::fs::read_to_string(s.with_file_name("paxon-core.log")).unwrap();
    until("resumed in the log", || log().contains("resumed after"));
    a.close();
    b.stop_core();
}

/// The window on the core's computer makes a key for another computer, which connects with
/// it; made anew or taken back, the other computer is let go at once and not let in again
/// with the old key (CC-28). The other computer makes and takes back keys too; it goes, with
/// its answer, once it has taken back its own.
#[test]
fn a_key_made_by_the_window_lets_another_computer_in_until_taken_back() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("K"), "TEST7", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    a.link().send(Command::AddClient { request: RequestId(1), name: "laptop".into() });
    let key = match a.wait("the key", |e| matches!(e, Event::Clients { .. })) {
        Event::Clients { key: Some(key), clients, error, .. } => {
            assert!(error.is_empty(), "{error}");
            assert_eq!(clients.len(), 1);
            assert_eq!(clients[0].name, "laptop");
            proto::Key::from_text(&key).unwrap()
        }
        e => panic!("{e:?}"),
    };
    let address = a.link().link_state().unwrap().address;
    let laptop = RemoteLink::connect(&address, ("laptop", &key), Arc::new(|| {})).unwrap();
    let mut b = Window { link: Some(laptop), log: Vec::new() };
    b.link().send(Command::Snapshot { request: RequestId(9) });
    b.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    b.link().send(Command::AddClient { request: RequestId(2), name: "phone".into() });
    assert!(b.link().keys_from_afar());
    assert_eq!(b.link().through_relay(), Some(false));
    let phone = match b.wait("its key", |e| matches!(e, Event::Clients { .. })) {
        Event::Clients { key: Some(key), clients, .. } => {
            assert_eq!(clients.len(), 2);
            proto::Key::from_text(&key).unwrap()
        }
        e => panic!("{e:?}"),
    };
    let with_phone = || RemoteLink::connect(&address, ("phone", &phone), Arc::new(|| {}));
    let mut p = Window { link: Some(with_phone().unwrap()), log: Vec::new() };
    p.link().send(Command::RemoveClient { request: RequestId(7), name: "Phone".into() });
    let last = p.wait("the answer", |e| matches!(e, Event::Clients { .. }));
    assert!(matches!(last, Event::Clients { ref clients, ref error, .. }
        if clients.len() == 1 && error.is_empty()));
    until("the phone let go", || !p.link().connected());
    assert!(with_phone().is_err());
    p.close();
    // a new key for the name (the laptop was lost)
    a.link().send(Command::AddClient { request: RequestId(3), name: "laptop".into() });
    let new = match a
        .wait("the new key", |e| matches!(e, Event::Clients { request: RequestId(3), .. }))
    {
        Event::Clients { key: Some(key), .. } => proto::Key::from_text(&key).unwrap(),
        e => panic!("{e:?}"),
    };
    until("the lost laptop let go", || !b.link().connected());
    // its link tries again and says that the key is refused (K-18)
    until("the refusal", || b.link().link_state().is_some_and(|s| s.refused && !s.connected));
    assert!(RemoteLink::connect(&address, ("laptop", &key), Arc::new(|| {})).is_err());
    b.close();
    let laptop = RemoteLink::connect(&address, ("laptop", &new), Arc::new(|| {})).unwrap();
    let mut b = Window { link: Some(laptop), log: Vec::new() };
    b.link().send(Command::Snapshot { request: RequestId(10) });
    b.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    // the list says that it is connected, and since when it was last
    a.link().send(Command::ListClients { request: RequestId(5) });
    match a.wait("the list", |e| matches!(e, Event::Clients { request: RequestId(5), .. })) {
        Event::Clients { clients, .. } => {
            assert!(clients[0].connected && !clients[0].last.is_empty(), "{clients:?}");
        }
        e => panic!("{e:?}"),
    }
    a.link().send(Command::RemoveClient { request: RequestId(4), name: "laptop".into() });
    until("the laptop let go", || !b.link().connected());
    assert!(RemoteLink::connect(&address, ("laptop", &new), Arc::new(|| {})).is_err());
    b.close();
    a.stop_core();
}

/// A window of before AGWPE devices (its Hello names none) on a newer core: it is told the
/// settings without the AGWPE device and PaxNet, and what it changes, twice, leaves those in
/// the settings with their ports.
#[test]
fn an_older_window_leaves_the_devices_it_does_not_know() {
    use proto::{Hello, Role, ToClient, ToCore};

    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("H"), "TEST8", free_port(), free_port());
    let mut c = config::Config::load(&s).unwrap();
    let agwpe = config::DeviceKind::Agwpe(config::AgwpeSettings {
        host: "127.0.0.1".into(),
        port: free_port().into(),
        ..Default::default()
    });
    c.devices.insert(0, config::Device::new(agwpe));
    c.devices.push(config::Device::new(config::DeviceKind::Node(config::NodeSettings {
        call: "DB0ABC".into(),
        links: vec!["1 DB0XYZ".into()],
        netrom_ports: vec!["AXUDP".into()],
        alias: "ABCNOD".into(),
        sysop_password: "0123456789abcdefghijklmn".into(),
        ..Default::default()
    })));
    c.save(&s).unwrap();
    let _cores = Cores(vec![s.clone()]);
    let mut w = Window::open(&s);
    // (answered once the core has it: from then on it is told of changes)
    w.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    assert!(w.link().drives(&c.devices[0].kind));

    let core = lock::running(&s).unwrap();
    let (_socket, r, wr) = proto::ws::dial(&core.address.to_string(), WAIT).unwrap();
    let key = (paxon_link::clients::LOCAL, &core.key);
    let old = proto::stream::connect(r, wr, Role::Desktop, key, &Hello::default()).unwrap();
    assert!(old.hello.knows.iter().any(|k| k == "device-agwpe"), "{:?}", old.hello.knows);
    let (mut sender, mut receiver) = (old.sender, old.receiver);
    let mut send = |command: Command| sender.send(&ToCore::Command { command }).unwrap();
    send(Command::CoreSettings { request: RequestId(3) });
    let (text, numbers) = loop {
        if let ToClient::Event {
            event: Event::CoreSettings { settings, device_numbers, .. }, ..
        } = receiver.receive::<ToClient<Event>>().unwrap()
        {
            break (settings, device_numbers);
        }
    };
    assert!(!text.contains("agwpe") && !text.contains("\"node\""), "{text}");
    // its AXUDP device is port 1; the ports 0 and 2 are taken by those it does not see
    assert_eq!(numbers, Some(vec![Some(PortId(1)), Some(PortId(0)), Some(PortId(2))]));
    let mut base = config::revision(&text);
    let mut theirs = config::Config::default().with_core_settings(&text).unwrap().value;
    for channels in [6, 7] {
        theirs.general.channels = channels;
        let settings = theirs.settings_toml().unwrap();
        send(Command::DeviceNumbers { numbers: vec![Some(PortId(1))] });
        send(Command::PutCoreSettings { settings: settings.clone(), base: Some(base) });
        base = config::revision(&settings);
        until("written", || config::Config::load(&s).unwrap().general.channels == channels);
        assert_eq!(config::Config::load(&s).unwrap().devices, c.devices);
        // the window that knows it is told all of them
        let told = w.wait("the change", |e| matches!(e, Event::CoreSettingsChanged { .. }));
        let Event::CoreSettingsChanged { settings, device_numbers } = told else { unreachable!() };
        assert!(settings.contains("agwpe") && settings.contains("\"node\""), "{settings}");
        assert_eq!(device_numbers, Some(vec![Some(PortId(0)), Some(PortId(1)), Some(PortId(2))]));
        w.log.clear();
    }
    w.stop_core();
}

/// A window on another computer stays when the core there ends without its asking (stopped
/// there, to be updated by hand): it is told that the core may come back, sees the
/// connection lost and connects again once the core runs again.
#[test]
fn a_window_on_another_computer_outlives_the_end_of_the_core() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("O"), "TEST9", free_port(), free_port());
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut c = config::Config::load(&s).unwrap();
    c.general.listen = format!("127.0.0.1:{port}");
    c.save(&s).unwrap();
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    a.link().send(Command::AddClient { request: RequestId(1), name: "laptop".into() });
    let key = match a.wait("the key", |e| matches!(e, Event::Clients { .. })) {
        Event::Clients { key: Some(key), .. } => proto::Key::from_text(&key).unwrap(),
        e => panic!("{e:?}"),
    };
    let address = format!("127.0.0.1:{port}");
    let laptop = RemoteLink::connect(&address, ("laptop", &key), Arc::new(|| {})).unwrap();
    let mut b = Window { link: Some(laptop), log: Vec::new() };
    b.link().send(Command::Snapshot { request: RequestId(9) });
    b.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    a.stop_core();
    b.wait("the end told", |e| matches!(e, Event::Stopped { restart: true }));
    until("the connection lost", || !b.link().connected());
    assert!(!b.link().closed());
    // the core runs again: the window on the other computer is back
    let mut a = Window::open(&s);
    until("connected again", || b.link().connected());
    b.link().send(Command::Snapshot { request: RequestId(10) });
    b.wait("the snapshot again", |e| matches!(e, Event::Snapshot { request: RequestId(10), .. }));
    b.close();
    a.stop_core();
}

/// A window on another computer asks the core to update itself: with a client's key it gets
/// the core's answer (a core started by a window, no service, has no way to restart), with
/// another key nothing; the core goes on. The link tells the core's version.
#[test]
fn an_update_request_gets_the_cores_answer() {
    use proto::upgrade::Answer;
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("U"), "TEST8", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    a.link().send(Command::AddClient { request: RequestId(1), name: "laptop".into() });
    let key = match a.wait("the key", |e| matches!(e, Event::Clients { .. })) {
        Event::Clients { key: Some(key), .. } => key,
        e => panic!("{e:?}"),
    };
    let state = a.link().link_state().unwrap();
    assert_eq!(state.program, paxon_base::version::RELEASE);
    let choice = paxon_link::link::CoreChoice {
        remote: true,
        address: state.address.clone(),
        name: "laptop".into(),
        key,
        ..Default::default()
    };
    let (answer, why) = choice.request_update("99.0.1").unwrap();
    assert_eq!(answer, Answer::NoWay, "{why}");
    // not a service and not the macOS app or an AppImage: by hand
    assert_eq!(proto::upgrade::Reason::of(&why), Some(proto::upgrade::Reason::ByHand), "{why}");
    let (answer, _) = choice.request_update(&update::current_version()).unwrap();
    assert_eq!(answer, Answer::NotNewer);
    let stranger = paxon_link::link::CoreChoice {
        key: proto::Key::from_bytes([5; 32]).to_text(),
        ..choice.clone()
    };
    assert!(stranger.request_update("99.0.1").is_err());
    // `--self-update` asks with the key of the lock file
    let info = paxon_link::lock::running(&s).unwrap();
    let (answer, why) = paxon_link::link::request_local_update(&info, "99.0.1").unwrap();
    assert_eq!(answer, Answer::NoWay, "{why}");
    // the core goes on
    a.link().send(Command::Snapshot { request: RequestId(2) });
    a.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    a.stop_core();
}

/// Files over the computer boundary with the core process: a file uploaded in pieces lands in
/// the uploads folder, its folder is listed, it comes back in pieces; the next start of the
/// core empties the uploads.
#[test]
fn files_go_to_the_core_and_come_back() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("F"), "TEST7", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut w = Window::open(&s);
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let mut path = String::new();
    for (i, piece) in data.chunks(256 * 1024).enumerate() {
        let request = RequestId(100 + i as u32);
        let last = (i + 1) * 256 * 1024 >= data.len();
        w.link().send(Command::Upload {
            request,
            upload: 1,
            name: "bild.jpg".into(),
            offset: (i * 256 * 1024) as u64,
            data: piece.to_vec(),
            last,
        });
        let e = w.wait(
            "the piece written",
            |e| matches!(e, Event::Uploaded { request: r, .. } if *r == request),
        );
        let Event::Uploaded { path: p, error, .. } = e else { unreachable!() };
        assert_eq!(error, "");
        assert_eq!(p.is_empty(), !last);
        path = p;
    }
    let uploads = paxon_core::files::uploads_dir(&s);
    assert!(Path::new(&path).starts_with(&uploads), "{path}");

    let folder = Path::new(&path).parent().unwrap().to_string_lossy().into_owned();
    w.link().send(Command::ListFolder { request: RequestId(200), path: folder });
    let e = w.wait("the folder", |e| matches!(e, Event::Folder { request: RequestId(200), .. }));
    let Event::Folder { entries, error, .. } = e else { unreachable!() };
    assert_eq!(error, "");
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].name.as_str(), entries[0].size), ("bild.jpg", data.len() as u64));

    let mut back = Vec::new();
    loop {
        let request = RequestId(300 + back.len() as u32 / 1000);
        w.link().send(Command::Download { request, path: path.clone(), offset: back.len() as u64 });
        let e = w.wait(
            "a piece",
            |e| matches!(e, Event::Downloaded { request: r, .. } if *r == request),
        );
        w.log.clear();
        let Event::Downloaded { data: piece, size, error, .. } = e else { unreachable!() };
        assert_eq!((error.as_str(), size), ("", data.len() as u64));
        if piece.is_empty() {
            break;
        }
        back.extend(piece);
    }
    assert_eq!(back, data);
    w.stop_core();
    // the next start: the uploads are gone
    let w = Window::open(&s);
    assert!(!uploads.exists());
    drop(w);
}

/// A window that comes to a running core gets its stations with the state.
#[test]
fn a_later_window_gets_the_stations() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("P"), "TEST8", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    let mut e = paxcore::Station::new("DB0ABC");
    e.name = "Erster".into();
    let call = "DB0ABC".to_string();
    a.link().send(Command::ChangeStation {
        request: RequestId(1),
        call,
        station: Some(e),
        base: 0,
    });
    a.wait("the change", |e| matches!(e, Event::Station { .. }));
    let mut b = Window::open(&s);
    let told = b.wait("the state", |e| matches!(e, Event::Snapshot { .. }));
    let Event::Snapshot { snapshot, .. } = told else { unreachable!() };
    let stations = snapshot.stations.unwrap();
    assert_eq!(stations.len(), 1);
    assert_eq!(stations[0].name, "Erster");
    b.close();
    a.stop_core();
}

/// A change made while the connection is broken does not reach the core: the window is told
/// (`send` is false), and when it is back it asks for the state anew instead of resuming, so
/// that it shows the core's (CC-16).
#[test]
fn a_change_without_a_connection_brings_the_state_anew() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("L"), "TEST5", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    a.wait("snapshot", |e| matches!(e, Event::Snapshot { .. }));
    a.link().break_connection();
    until("broken", || !a.link().connected());
    let mut e = paxcore::Station::new("DB0ABC");
    e.name = "Lost".into();
    let call = "DB0ABC".to_string();
    let change = Command::ChangeStation { request: RequestId(0), call, station: Some(e), base: 0 };
    assert!(!a.link().send(change));
    until("back", || a.link().connected());
    until("anew", || a.link().link_state().unwrap().generation == 1);
    a.stop_core();
}

/// A file whose name is no Unicode (Latin-1 on Linux, a lone surrogate on Windows) cannot go
/// over the wire: the command is passed over, the window and its connection go on (CC-31).
#[test]
fn a_file_name_the_wire_cannot_carry_is_passed_over() {
    short_linger();
    let dir = tempfile::tempdir().unwrap();
    let s = settings(&dir.path().join("N"), "TEST9", free_port(), free_port());
    let _cores = Cores(vec![s.clone()]);
    let mut a = Window::open(&s);
    #[cfg(unix)]
    let name = {
        use std::os::unix::ffi::OsStringExt;
        std::ffi::OsString::from_vec(b"/tmp/K\xe4se.txt".to_vec())
    };
    #[cfg(windows)]
    let name = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800, 0x2e, 0x74])
    };
    let file = paxcore::SendFile {
        source: paxcore::SendSource::File { path: name.into(), parts: None },
        protocol: paxcore::SendProtocol::Didadit,
        text_before: None,
        text_after: None,
        part_kb: None,
    };
    a.link().send(Command::SendFile { channel: ch(1), file });
    a.link().send(Command::Snapshot { request: RequestId(5) });
    a.wait("the snapshot", |e| matches!(e, Event::Snapshot { request: RequestId(5), .. }));
    assert!(a.link().connected());
    assert_eq!(a.link().link_state().unwrap().generation, 0, "connected anew");
    a.stop_core();
}
