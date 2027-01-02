//! Two `paxon-core` processes, each with an AXUDP device, the one sending to the other on
//! the loopback interface: clients connect to them over TCP (with the key of the lock file),
//! connect the two stations, send text both ways, disconnect and end the cores.

#[path = "../../devices/tests/ports/mod.rs"]
mod ports;

use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use paxcore::PortId;
use paxcore::testing::{CH1, CON1, ch};
use paxcore::{Command, ConnStatus, Console, Event, OutputKind, RequestId};
use paxon_link::clients::LOCAL;
use paxon_link::lock;
use proto::stream::{Sender, connect};
use proto::ws::WsWriter;
use proto::{Hello, Key, Role, ToClient, ToCore};

use ports::free_port;

const WAIT: Duration = Duration::from_secs(20);

/// The settings of a core with the call `call` and an AXUDP device from `local` to `remote`.
fn settings(dir: &Path, call: &str, local: u16, remote: u16) -> PathBuf {
    let mut c = config::Config::default();
    c.general.language = "en".into();
    c.my_calls = vec![config::MyCall { call: call.into(), ssids: vec![0] }];
    c.devices = vec![axudp(local, remote)];
    let path = dir.join("paxon.toml");
    c.save(&path).unwrap();
    path
}

/// An AXUDP device from `local` to `remote`.
fn axudp(local: u16, remote: u16) -> config::Device {
    let parameters = format!("{}\nF 50\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS);
    let kind = config::DeviceKind::Axudp(config::AxudpSettings {
        host: "127.0.0.1".into(),
        remote_port: remote.into(),
        local_port: local.into(),
        keepalive: 0,
        parameters,
        ..Default::default()
    });
    config::Device::new(kind)
}

/// A running `paxon-core`: ended (killed) when dropped if it did not end itself.
struct Core {
    child: Child,
    settings: PathBuf,
}

impl Core {
    fn start(settings: PathBuf) -> Core {
        let child = Process::new(env!("CARGO_BIN_EXE_paxon-core"))
            .arg("--config")
            .arg(&settings)
            .spawn()
            .unwrap();
        let begun = Instant::now();
        while lock::running(&settings).is_none() {
            assert!(begun.elapsed() < WAIT, "the core did not start");
            thread::sleep(Duration::from_millis(50));
        }
        Core { child, settings }
    }

    /// Waits for the process to end by itself.
    fn ended(&mut self) -> bool {
        let begun = Instant::now();
        while begun.elapsed() < WAIT {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.success();
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A client of a core.
struct Client {
    sender: Sender<WsWriter<TcpStream>>,
    /// To break the connection.
    stream: TcpStream,
    events: Receiver<Event>,
    log: Vec<Event>,
}

impl Client {
    fn connect(core: &Core, key: Option<Key>) -> Result<Client, proto::Error> {
        Client::knowing(core, key, &[])
    }

    /// A client that knows PaxNet and all its settings, as a window does.
    fn window(core: &Core) -> Client {
        use paxcore::knows::*;
        let node = [NODE_PORTS, NODE_CONVERS, NODE_COMMANDS, NODE_LINK_PORTS, NODE_MAILBOX];
        let sound = [CIV_PTT, SOUND_CHANNELS, SOUND_EMPHASIS, ROBUST_PACKET];
        let settings =
            [&[KISS_SETTINGS, KISS_ACK, DEVICE_NAMES, USER_LOGIN], &sound[..], &node[..]].concat();
        let more = [settings.as_slice(), &[MONITOR_FILTER, AWAY_GREETING], DEVICES].concat();
        Client::knowing(core, None, &more).unwrap()
    }

    fn knowing(core: &Core, key: Option<Key>, more: &[&str]) -> Result<Client, proto::Error> {
        let info = lock::running(&core.settings).expect("running");
        let (stream, reader, writer) =
            proto::ws::dial(&info.address.to_string(), Duration::from_secs(5)).unwrap();
        let _ = reader.get_ref().set_read_timeout(None);
        let hello = Hello {
            program: "test".into(),
            name: "test".into(),
            knows: paxcore::knows::knows(&[Event::BEYOND, more].concat()),
            ..Hello::default()
        };
        let key = key.unwrap_or(info.key);
        let c = connect(reader, writer, Role::Desktop, (LOCAL, &key), &hello)?;
        let mut receiver = c.receiver;
        let (tx, events) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(m) = receiver.receive::<ToClient<Event>>() {
                if let ToClient::Event { event, .. } = m
                    && tx.send(event).is_err()
                {
                    break;
                }
            }
        });
        Ok(Client { sender: c.sender, stream, events, log: Vec::new() })
    }

    /// The connection breaks (a window that crashes, a network that goes).
    fn break_off(self) {
        let _ = self.stream.shutdown(std::net::Shutdown::Both);
    }

    fn send(&mut self, command: Command) {
        self.sender.send(&ToCore::Command { command }).unwrap();
    }

    /// The events that came by now.
    fn pump(&mut self) {
        self.log.extend(self.events.try_iter());
    }

    /// Waits for an event that `f` accepts (among those come before as well).
    fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Event {
        let begun = Instant::now();
        loop {
            self.pump();
            if let Some(e) = self.log.iter().find(|e| f(e)) {
                return e.clone();
            }
            assert!(begun.elapsed() < WAIT, "no {what}: {:?}", self.log);
            if let Ok(e) = self.events.recv_timeout(Duration::from_millis(50)) {
                self.log.push(e);
            }
        }
    }

    fn received(&self, channel: usize) -> String {
        let mut text = String::new();
        for e in &self.log {
            // (the lines of a convers server come as its status)
            if let Event::Output { channel: c, kind, text: t } = e
                && matches!(kind, OutputKind::Received | OutputKind::Info)
                && *c == channel
            {
                text.push_str(t);
            }
        }
        text
    }

    fn wait_text(&mut self, channel: usize, text: &str) {
        let begun = Instant::now();
        while !self.received(channel).contains(text) {
            assert!(begun.elapsed() < WAIT, "no \"{text}\": {:?}", self.received(channel));
            if let Ok(e) = self.events.recv_timeout(Duration::from_millis(50)) {
                self.log.push(e);
            }
        }
    }
}

fn connected(channel: usize) -> impl Fn(&Event) -> bool {
    move |e| matches!(e, Event::Channel { info: i } if i.channel == channel && i.status == ConnStatus::Connected)
}

/// `paxon-core --version` names the release with its build, as `paxon --version` does.
#[test]
fn the_version_has_the_build() {
    let out = Process::new(env!("CARGO_BIN_EXE_paxon-core")).arg("--version").output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let first = text.lines().next().unwrap_or_default();
    use paxon_base::version::{RELEASE, platform};
    // (on Linux a program reads the version alone: `print_version`)
    let platform = if cfg!(target_os = "linux") { "".into() } else { format!(" {}", platform()) };
    assert_eq!(first, format!("Paxon NT {RELEASE}{platform}"));
    assert_eq!(text.lines().last(), Some("https://paxon.app"));
}

#[test]
fn two_cores_connect_over_axudp_driven_by_clients_over_tcp() {
    let dir = tempfile::tempdir().unwrap();
    let (da, db) = (dir.path().join("A"), dir.path().join("B"));
    std::fs::create_dir_all(&da).unwrap();
    std::fs::create_dir_all(&db).unwrap();
    let (pa, pb) = (free_port(), free_port());
    let mut core_a = Core::start(settings(&da, "TEST1", pa, pb));
    let mut core_b = Core::start(settings(&db, "TEST2", pb, pa));

    // a wrong key gets no connection
    assert!(Client::connect(&core_a, Some(Key::from_bytes([9; 32]))).is_err());

    let mut a = Client::connect(&core_a, None).unwrap();
    // (a client hears what goes to all from its first question on, as a window asks for the
    // state when it starts)
    let mut b = Client::connect(&core_b, None).unwrap();
    b.send(Command::Snapshot { request: RequestId(1) });
    // a client of A for channel 1 only, without the monitor
    let mut one = Client::connect(&core_a, None).unwrap();
    one.send(Command::Subscribe { channels: Some(vec![ch(1)]), monitor: false });
    one.send(Command::Snapshot { request: RequestId(1) });
    // a second client of A that wants no console: it sees the states, not the text, and not
    // the answers to the first
    let mut quiet = Client::connect(&core_a, None).unwrap();
    quiet.send(Command::Subscribe { channels: Some(vec![]), monitor: false });
    quiet.send(Command::Snapshot { request: RequestId(1) });
    let s = quiet.wait("snapshot", |e| matches!(e, Event::Snapshot { .. }));
    let Event::Snapshot { request, snapshot } = s else { unreachable!() };
    assert_eq!(request, RequestId(1));
    assert_eq!(snapshot.ports.len(), 1);
    a.send(Command::Snapshot { request: RequestId(1) });
    a.wait("snapshot", |e| matches!(e, Event::Snapshot { .. }));

    a.send(Command::Connect {
        request: RequestId(1),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "TEST1".into(),
        path: "TEST2".into(),
    });
    match a.wait("connect result", |e| matches!(e, Event::ConnectResult { .. })) {
        Event::ConnectResult { request: RequestId(1), result: Ok(()), .. } => {}
        e => panic!("connect refused: {e:?}"),
    }
    a.wait("A connected", connected(1));
    b.wait("B connected", connected(1));
    quiet.wait("A connected (second client)", connected(1));

    a.send(Command::SendText { channel: ch(1), text: "Hallo von A, Grüße\n".into() });
    b.wait_text(1, "Hallo von A, Grüße\n");
    b.send(Command::SendText { channel: ch(1), text: "Antwort von B\n".into() });
    a.wait_text(1, "Antwort von B\n");
    one.wait_text(1, "Antwort von B\n");

    // the window that sends a file goes in the middle of it: the core sends it to the end
    let text: String = (1..=200).map(|i| format!("Zeile {i} der langen Datei\n")).collect();
    let file = paxcore::SendFile {
        source: paxcore::SendSource::Data { name: "lang.txt".into(), data: text.into_bytes() },
        protocol: paxcore::SendProtocol::Text,
        text_before: None,
        text_after: None,
        part_kb: None,
    };
    a.send(Command::SendFile { channel: ch(1), file });
    // (a connection that breaks may take a command with it that the core has not read yet)
    b.wait_text(1, "Zeile 1 der langen Datei\n");
    a.break_off();
    b.wait_text(1, "Zeile 200 der langen Datei\n");
    // and a window that comes again finds the connection as it was
    let mut a = Client::connect(&core_a, None).unwrap();
    a.send(Command::Snapshot { request: RequestId(2) });
    match a.wait("snapshot", |e| matches!(e, Event::Snapshot { .. })) {
        Event::Snapshot { snapshot, .. } => {
            let ch = snapshot.channels.iter().find(|c| c.info.channel == 1).expect("channel 1");
            assert_eq!(ch.info.status, ConnStatus::Connected);
        }
        e => panic!("{e:?}"),
    }
    one.pump();
    assert!(!one.log.iter().any(|e| matches!(e, Event::Output { channel: Console::Monitor, .. })));

    a.send(Command::Disconnect { channel: ch(1) });
    a.wait("A disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));
    b.wait("B disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));
    quiet.pump();
    assert!(!quiet.log.iter().any(|e| matches!(e, Event::ConnectResult { .. })));
    assert!(!quiet.log.iter().any(|e| matches!(e, Event::Output { channel: CON1, .. })));
    assert_eq!(quiet.log.iter().filter(|e| matches!(e, Event::Snapshot { .. })).count(), 1);

    a.send(Command::Shutdown { keep_links: true });
    b.send(Command::Shutdown { keep_links: true });
    a.wait("A stopped", |e| matches!(e, Event::Stopped { .. }));
    assert!(core_a.ended(), "A ended");
    assert!(core_b.ended(), "B ended");
    assert!(lock::running(&core_a.settings).is_none());
    assert!(!lock::lock_path(&core_a.settings).exists());
    // the journal of the console is the core's
    assert!(da.join("Text Buffers").join("Journal01.pxj").exists());
}

/// PaxNet from the settings: a core between two others that do not hear each other. A visitor
/// connects onwards from the prompt, then through the node; its operator visits it too. Those
/// connections go on when the core of the node starts again, as for an update.
#[test]
fn paxnet_connects_two_cores_that_do_not_hear_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let folder = |name: &str| {
        let d = dir.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let (pa, na, nc, pc) = (free_port(), free_port(), free_port(), free_port());
    let node = settings(&folder("N"), "TEST2", na, pa);
    let mut c = config::Config::load(&node).unwrap();
    c.devices.push(axudp(nc, pc));
    let paxnet = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
    c.save(&node).unwrap();
    let core_a = Core::start(settings(&folder("A"), "TEST1", pa, na));
    let mut core_n = Core::start(node.clone());
    let core_c = Core::start(settings(&folder("C"), "TEST3", pc, nc));

    let connect = |request, port, my_call: &str, path: &str| Command::Connect {
        request: RequestId(request),
        channel: Some(ch(1)),
        port: PortId(port),
        radio: None,
        my_call: my_call.into(),
        path: path.into(),
    };
    let mut a = Client::connect(&core_a, None).unwrap();
    let mut c = Client::connect(&core_c, None).unwrap();
    c.send(Command::Snapshot { request: RequestId(1) });
    a.send(connect(1, 0, "TEST1", "DB0NOD"));
    a.wait_text(1, "PaxNet");
    a.wait_text(1, "=>");
    a.send(Command::SendText { channel: ch(1), text: "c 1:test3\n".into() });
    a.wait_text(1, "*** connected to TEST3");
    c.wait("C connected", connected(1));
    a.send(Command::SendText { channel: ch(1), text: "Hallo von A\n".into() });
    c.wait_text(1, "Hallo von A\n");
    c.send(Command::SendText { channel: ch(1), text: "Antwort von C\n".into() });
    a.wait_text(1, "Antwort von C\n");
    a.send(Command::Disconnect { channel: ch(1) });
    a.wait("A disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));
    c.wait("C disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));

    // the node has heard TEST3: the way through it needs no port
    // (C tells its end when the DISC has come, the node ends its link with C's answer: until
    // then it refuses a new one of the same stations)
    c.log.clear();
    let begun = Instant::now();
    for request in 2.. {
        a.log.clear();
        a.send(connect(request, 0, "TEST1", "TEST3 DB0NOD"));
        let end = |e: &Event| matches!(e, Event::Disconnected { channel: CH1, .. });
        let e = a.wait("A connected or refused", |e| connected(1)(e) || end(e));
        if connected(1)(&e) {
            break;
        }
        let busy = matches!(e, Event::Disconnected { reason: paxcore::DisconnectReason::Busy, .. });
        assert!(busy && begun.elapsed() < WAIT, "A not connected: {e:?}");
        thread::sleep(Duration::from_millis(100));
    }
    c.wait("C connected", connected(1));
    a.send(Command::SendText { channel: ch(1), text: "Durch den Knoten\n".into() });
    c.wait_text(1, "Durch den Knoten\n");

    // the operator of the node, on its own port
    let mut n = Client::connect(&core_n, None).unwrap();
    n.send(connect(1, 2, "TEST2", "DB0NOD"));
    n.wait_text(1, "=>");
    n.send(Command::SendText { channel: ch(1), text: "mheard\n".into() });
    n.wait_text(1, "TEST3");

    n.send(Command::Shutdown { keep_links: true });
    n.wait("the end", |e| matches!(e, Event::Stopped { .. }));
    assert!(core_n.ended());
    let state = paxon_base::paths::node_state_path(&node);
    assert!(state.exists());
    a.send(Command::SendText { channel: ch(1), text: "Vor dem Start\n".into() });
    core_n = Core::start(node.clone());
    c.wait_text(1, "Vor dem Start\n");
    c.send(Command::SendText { channel: ch(1), text: "Nach dem Start\n".into() });
    a.wait_text(1, "Nach dem Start\n");
    let mut n = Client::connect(&core_n, None).unwrap();
    n.send(Command::SendText { channel: ch(1), text: "users\n".into() });
    n.wait_text(1, "TEST1");
    assert!(!state.exists());

    // and again with another device before the others in the settings, which moves the ports
    n.send(Command::Shutdown { keep_links: true });
    n.wait("the end", |e| matches!(e, Event::Stopped { .. }));
    assert!(core_n.ended());
    let mut moved = config::Config::load(&node).unwrap();
    moved.devices.insert(0, axudp(free_port(), free_port()));
    moved.save(&node).unwrap();
    core_n = Core::start(node);
    a.send(Command::SendText { channel: ch(1), text: "Anderer Port\n".into() });
    c.wait_text(1, "Anderer Port\n");
    c.send(Command::SendText { channel: ch(1), text: "Noch da\n".into() });
    a.wait_text(1, "Noch da\n");
    let mut n = Client::connect(&core_n, None).unwrap();
    n.send(Command::SendText { channel: ch(1), text: "mheard\n".into() });
    n.wait_text(1, "TEST3");
    for client in [&mut a, &mut c, &mut n] {
        client.pump();
        assert!(!client.log.iter().any(|e| matches!(e, Event::Disconnected { .. })));
    }
}

/// What the operator of a node sets in the convers is in its file soon: a core that is killed
/// has it as well.
#[test]
fn the_convers_knows_its_visitors_after_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    let path = settings(dir.path(), "TEST2", free_port(), free_port());
    let mut c = config::Config::load(&path).unwrap();
    let paxnet = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
    c.save(&path).unwrap();
    let convers = |core: &Core| {
        let mut n = Client::connect(core, None).unwrap();
        n.send(Command::Connect {
            request: RequestId(1),
            channel: Some(ch(1)),
            port: PortId(1),
            radio: None,
            my_call: "TEST2".into(),
            path: "DB0NOD".into(),
        });
        n.wait_text(1, "=>");
        n.send(Command::SendText { channel: ch(1), text: "convers\n".into() });
        n.wait_text(1, "/quit leaves");
        n
    };
    let core = Core::start(path.clone());
    let mut n = convers(&core);
    n.wait_text(1, "tell the others your name");
    n.send(Command::SendText { channel: ch(1), text: "/personal Tom, Ulm\n".into() });
    let file = paxon_base::paths::convers_path(&path);
    let begun = Instant::now();
    while !std::fs::read_to_string(&file).is_ok_and(|t| t.contains("Tom, Ulm")) {
        assert!(begun.elapsed() < WAIT, "not written");
        thread::sleep(Duration::from_millis(100));
    }
    // (killed)
    drop(core);
    let core = Core::start(path);
    let mut n = convers(&core);
    n.send(Command::SendText { channel: ch(1), text: "/personal\n".into() });
    // (lines with *** are no text of a station)
    let answer = "your personal text: Tom, Ulm";
    n.wait("the text", |e| matches!(e, Event::Output { text, .. } if text.contains(answer)));
}

/// The sysop of a node changes its settings from another station: they go into the settings
/// file of its core, and its windows are told.
#[test]
fn the_sysop_of_a_node_changes_its_settings_from_afar() {
    const PASSWORD: &str = "the quick brown fox jumps";
    let dir = tempfile::tempdir().unwrap();
    let folder = |name: &str| {
        let d = dir.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let (pa, na) = (free_port(), free_port());
    let node = settings(&folder("N"), "TEST2", na, pa);
    let mut c = config::Config::load(&node).unwrap();
    let paxnet = config::NodeSettings {
        call: "DB0NOD".into(),
        sysop_password: PASSWORD.into(),
        ..Default::default()
    };
    c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
    c.save(&node).unwrap();
    let core_a = Core::start(settings(&folder("A"), "TEST1", pa, na));
    let core_n = Core::start(node.clone());
    let mut a = Client::connect(&core_a, None).unwrap();
    let mut n = Client::connect(&core_n, None).unwrap();
    n.send(Command::Snapshot { request: RequestId(1) });
    n.wait("the snapshot", |e| matches!(e, Event::Snapshot { .. }));
    a.send(Command::Connect {
        request: RequestId(1),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "TEST1".into(),
        path: "DB0NOD".into(),
    });
    a.wait_text(1, "=>");
    let say = |a: &mut Client, text: &str, answer: &str| {
        a.log.clear();
        a.send(Command::SendText { channel: ch(1), text: text.into() });
        a.wait_text(1, answer);
        a.received(1)
    };
    let q = say(&mut a, "sysop\n", "\n\n=>");
    let places = q.lines().find_map(|l| l.strip_prefix("DB0NOD>")).unwrap();
    let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
    let password: String = places.split_whitespace().map(char).collect();
    say(&mut a, &format!("{password}\n"), "*** ok");
    say(&mut a, "write i\n", "/EX");
    say(&mut a, "On the hill\n/ex\n", "*** ok");
    let told = n.wait("the change", |e| matches!(e, Event::CoreSettingsChanged { .. }));
    let Event::CoreSettingsChanged { settings, .. } = told else { unreachable!() };
    // (this client has not said that it knows the node)
    assert!(settings.contains("TEST2") && !settings.contains("DB0NOD"), "{settings}");
    let kept = || {
        let c = config::Config::load(&node).unwrap();
        let config::DeviceKind::Node(n) = c.devices[1].kind.clone() else { unreachable!() };
        n
    };
    assert_eq!((kept().info.as_str(), kept().sysop_password.as_str()), ("On the hill", PASSWORD));
    // on trial: not in the file
    say(&mut a, "set alias hill\n", "on trial");
    assert_eq!(kept().alias, "");
}

/// Asks the prompt on channel 1 for the ports until the answer is as it has to be: a port comes
/// into the list once it is open, which the prompt does not wait for.
fn parms_once(w: &mut Client, fits: impl Fn(&str) -> bool) -> String {
    let begun = Instant::now();
    loop {
        w.log.clear();
        w.send(Command::SendText { channel: ch(1), text: "p\n".into() });
        w.wait_text(1, "=>");
        let answer = w.received(1);
        if fits(&answer) {
            return answer;
        }
        assert!(begun.elapsed() < Duration::from_secs(20), "{answer}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// PaxNet's own operator attaches an AXUDP port at the prompt and takes it away again.
#[test]
fn a_port_attached_goes_into_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = settings(dir.path(), "TEST2", free_port(), free_port());
    let mut c = config::Config::load(&path).unwrap();
    let paxnet = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
    let off = config::Device { disabled: true, ..axudp(free_port(), free_port()) };
    c.devices.push(off);
    c.save(&path).unwrap();
    let core = Core::start(path.clone());
    let mut w = Client::window(&core);
    w.send(Command::Connect {
        request: RequestId(1),
        channel: Some(ch(1)),
        port: PortId(1),
        radio: None,
        my_call: "TEST2".into(),
        path: "DB0NOD".into(),
    });
    w.wait_text(1, "=>");
    let say = |w: &mut Client, text: String, answer: &str| {
        w.log.clear();
        w.send(Command::SendText { channel: ch(1), text });
        w.wait_text(1, answer);
        w.received(1)
    };
    let devices = |w: &mut Client, count: usize| {
        w.wait("the change", |e| {
            matches!(e, Event::CoreSettingsChanged { device_numbers: Some(n), .. } if n.len() == count)
        });
        config::Config::load(&path).unwrap().devices
    };
    let (local, remote) = (free_port(), free_port());
    // (the number of the device that is switched off)
    let taken = format!("attach 2 axudp 127.0.0.1 l{local} d{remote}\n");
    say(&mut w, taken, "switched off at the computer");
    say(&mut w, format!("attach 16 axudp 127.0.0.1 l{local} d{remote} Berg\n"), "*** ok");
    let all = devices(&mut w, 4);
    let config::DeviceKind::Axudp(a) = &all[3].kind else { panic!("{all:?}") };
    let ports = (a.local_port, a.remote_port);
    assert_eq!((a.name.as_str(), ports), ("Berg", (local.into(), remote.into())));
    let parms = parms_once(&mut w, |a| a.contains("\n  16 Berg "));
    assert!(parms.contains("\n   0 "), "{parms}");
    say(&mut w, "detach 16\n".into(), "*** ok");
    assert_eq!(devices(&mut w, 3).len(), 3);
    parms_once(&mut w, |a| a.contains("\n   0 ") && !a.contains("  16 "));
}

/// A device gets another name while it runs, which does not start it anew: the node goes on
/// finding its port in its settings, which name it so from then on (number, what it does there).
#[test]
fn the_node_knows_a_device_by_its_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = settings(dir.path(), "TEST2", free_port(), free_port());
    let mut c = config::Config::load(&path).unwrap();
    let paxnet = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
    c.save(&path).unwrap();
    let core = Core::start(path.clone());
    let mut w = Client::window(&core);
    w.send(Command::CoreSettings { request: RequestId(2) });
    let told = w.wait("the settings", |e| matches!(e, Event::CoreSettings { .. }));
    let Event::CoreSettings { settings: before, .. } = told else { unreachable!() };
    w.send(Command::Connect {
        request: RequestId(1),
        channel: Some(ch(1)),
        port: PortId(1),
        radio: None,
        my_call: "TEST2".into(),
        path: "DB0NOD".into(),
    });
    w.wait_text(1, "=>");
    // as a window does it on OK
    let config::DeviceKind::Axudp(axudp) = &mut c.devices[0].kind else { unreachable!() };
    axudp.name = "Berg".into();
    let info = paxon_engine::specs::device_spec(&c.devices[0].kind).unwrap().info();
    let config::DeviceKind::Node(node) = &mut c.devices[1].kind else { unreachable!() };
    node.set_port_number(&info.node_id(), 7);
    let device = c.devices[1].kind.clone();
    w.send(Command::AddPort { port: PortId(1), device, saved: Vec::new() });
    w.send(Command::PutCoreSettings {
        settings: c.settings_toml().unwrap(),
        base: Some(config::revision(&before)),
    });
    parms_once(&mut w, |a| a.contains("\n   7 Berg "));
}

/// Two nodes that are FlexNet neighbours over AXUDP: a visitor of the one goes on to the other
/// and to a station there, and a window sees the link and ends the connection.
#[test]
fn two_nodes_are_flexnet_neighbours() {
    let dir = tempfile::tempdir().unwrap();
    let folder = |name: &str| {
        let d = dir.path().join(name);
        std::fs::create_dir_all(&d).unwrap();
        d
    };
    let ports: Vec<u16> = (0..6).map(|_| free_port()).collect();
    let [pa, na, ab, ba, nc, pc] = ports[..] else { unreachable!() };
    // the station of each node is on port 0, the other node on port 1
    let node = |name: &str, call: &str, station, to: (u16, u16), neighbour: &str| {
        // (the calls of the program are not the node's)
        let path = settings(&folder(name), "TEST2", station, to.0);
        let mut c = config::Config::load(&path).unwrap();
        c.devices.push(axudp(to.1, if to.1 == ab { ba } else { ab }));
        let links = vec![format!("1 {neighbour} FLEXNET")];
        let paxnet = config::NodeSettings { call: call.into(), links, ..Default::default() };
        c.devices.push(config::Device::new(config::DeviceKind::Node(paxnet)));
        c.save(&path).unwrap();
        Core::start(path)
    };
    let core_a = Core::start(settings(&folder("A"), "TEST1", pa, na));
    let first = node("N1", "DB0AAA", na, (pa, ab), "DB0BBB");
    let _second = node("N2", "DB0BBB", nc, (pc, ba), "DB0AAA");
    let core_c = Core::start(settings(&folder("C"), "TEST3", pc, nc));

    let mut window = Client::connect(&first, None).unwrap();
    let state = |window: &mut Client, up: &dyn Fn(&paxcore::NodeState) -> bool| {
        let begun = Instant::now();
        loop {
            window.log.clear();
            window.send(Command::NodeState { request: RequestId(1) });
            let e = window.wait("state", |e| matches!(e, Event::NodeState { .. }));
            let Event::NodeState { state, .. } = e else { unreachable!() };
            if up(&state) {
                return *state;
            }
            assert!(begun.elapsed() < WAIT * 3, "{state:?}");
            thread::sleep(Duration::from_millis(200));
        }
    };
    let s =
        state(&mut window, &|s| s.neighbours.iter().any(|n| n.state == paxcore::NodeLinkState::Up));
    assert_eq!((s.call.as_str(), s.neighbours[0].call.as_str()), ("DB0AAA", "DB0BBB"));

    let mut a = Client::connect(&core_a, None).unwrap();
    let mut c = Client::connect(&core_c, None).unwrap();
    c.send(Command::Snapshot { request: RequestId(1) });
    a.send(Command::Connect {
        request: RequestId(1),
        channel: Some(ch(1)),
        port: PortId(0),
        radio: None,
        my_call: "TEST1".into(),
        path: "DB0AAA".into(),
    });
    a.wait_text(1, "=>");
    a.send(Command::SendText { channel: ch(1), text: "c db0bbb\n".into() });
    a.wait_text(1, "*** connected to DB0BBB");
    a.send(Command::SendText { channel: ch(1), text: "c 0:test3\n".into() });
    a.wait_text(1, "*** connected to TEST3");
    a.send(Command::SendText { channel: ch(1), text: "Hallo von A\n".into() });
    c.wait_text(1, "Hallo von A\n");
    c.send(Command::SendText { channel: ch(1), text: "Antwort von C\n".into() });
    a.wait_text(1, "Antwort von C\n");

    let s = state(&mut window, &|s| !s.visitors.is_empty());
    let [v] = &s.visitors[..] else { panic!("{s:?}") };
    assert_eq!((v.call.as_str(), v.port, v.up), ("TEST1", Some(0), true));
    window.send(Command::NodeDisconnect { link: v.link });
    a.wait("A disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));
    c.wait("C disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));
}

/// Settings that do not tell the number of channels: the core in a process of its own keeps
/// the channels that have a journal, and their journals (CC-4).
#[test]
fn a_core_with_damaged_settings_keeps_the_journals_of_its_channels() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("paxon.toml");
    std::fs::write(&settings, b"= 1\n").unwrap();
    let buffers = paxon_base::paths::text_buffers(dir.path());
    std::fs::create_dir_all(&buffers).unwrap();
    let twelve = buffers.join("Journal0C.pxj");
    std::fs::write(&twelve, b"").unwrap();
    let mut core = Core::start(settings.clone());
    let mut c = Client::connect(&core, None).unwrap();
    // the windows are told those channels
    c.send(Command::CoreSettings { request: RequestId(1) });
    let told = c.wait("the settings", |e| matches!(e, Event::CoreSettings { .. }));
    let Event::CoreSettings { settings: text, .. } = told else { unreachable!() };
    assert!(text.contains("channels = 12"), "{text}");
    c.send(Command::Shutdown { keep_links: true });
    c.wait("the end", |e| matches!(e, Event::Stopped { .. }));
    assert!(core.ended());
    assert!(twelve.exists(), "the journal of channel 12 is gone");
    let kept = config::Config::load(&settings).unwrap();
    assert_eq!(kept.general.channels, 12, "{}", std::fs::read_to_string(&settings).unwrap());
}

/// An address in the settings that is not this computer's (one it had, the network not up):
/// the core starts all the same, for this computer alone (trying again), and tells every
/// window why. The address given on the command line still fails.
#[test]
fn a_core_whose_address_is_gone_starts_for_this_computer_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = settings(dir.path(), "TEST1", free_port(), free_port());
    let mut c = config::Config::load(&path).unwrap();
    // TEST-NET-1 (RFC 5737): no computer's own address
    c.general.listen = "192.0.2.1".into();
    c.save(&path).unwrap();
    let mut core = Core::start(path.clone());
    let info = lock::running(&path).unwrap();
    assert!(info.address.ip().is_loopback(), "{}", info.address);
    let mut client = Client::connect(&core, None).unwrap();
    let told = client.wait("the report", |e| matches!(e, Event::Report { .. }));
    let Event::Report { text } = told else { unreachable!() };
    assert!(text.contains("192.0.2.1:7040") && text.contains("keeps trying"), "{text}");
    let log = std::fs::read_to_string(dir.path().join("paxon-core.log")).unwrap();
    assert!(log.contains("192.0.2.1:7040") && log.contains("only this computer"), "{log}");
    client.send(Command::Shutdown { keep_links: true });
    client.wait("the end", |e| matches!(e, Event::Stopped { .. }));
    assert!(core.ended());

    let out = Process::new(env!("CARGO_BIN_EXE_paxon-core"))
        .arg("--config")
        .arg(&path)
        .args(["--listen", "192.0.2.1:7040", "--foreground"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(lock::running(&path).is_none());
}

/// A core for another settings file in the folder of a running core does not start: the
/// journals and the station database there are the first's (CC-5).
#[test]
fn a_second_core_in_the_same_folder_does_not_start() {
    let dir = tempfile::tempdir().unwrap();
    let first = settings(dir.path(), "TEST1", free_port(), free_port());
    let _core = Core::start(first.clone());
    let second = dir.path().join("test.toml");
    std::fs::copy(&first, &second).unwrap();
    let mut child = Process::new(env!("CARGO_BIN_EXE_paxon-core"))
        .arg("--config")
        .arg(&second)
        .spawn()
        .unwrap();
    let begun = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break Some(s);
        }
        if begun.elapsed() > WAIT {
            let _ = child.kill();
            break None;
        }
        thread::sleep(Duration::from_millis(50));
    };
    assert!(status.is_some_and(|s| !s.success()), "the second core runs");
    let text = std::fs::read_to_string(dir.path().join("paxon-core.log")).unwrap();
    assert!(text.contains("another core uses the folder") && text.contains("paxon.toml"), "{text}");
    assert!(lock::running(&second).is_none());
}

/// `--backup` while the core runs (its journals are open), `--restore` only without it.
#[test]
fn a_backup_is_made_while_the_core_runs_and_put_back_after_it() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let path = settings(dir.path(), "TEST1", free_port(), free_port());
    let zip = dir.path().join("backup.zip");
    let run = |args: &[&str], password: &str| {
        let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
        p.arg("--config").arg(&path).args(args).arg(&zip);
        p.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
        let mut child = p.spawn().unwrap();
        writeln!(child.stdin.take().unwrap(), "{password}").unwrap();
        child.wait().unwrap().success()
    };
    let mut core = Core::start(path.clone());
    assert!(run(&["--with-texts", "--with-keys", "--backup"], "pass word"));
    assert!(!run(&["--restore"], "pass word"), "the core runs");
    let mut c = Client::connect(&core, None).unwrap();
    c.send(Command::Shutdown { keep_links: true });
    c.wait("the end", |e| matches!(e, Event::Stopped { .. }));
    assert!(core.ended());

    let mut now = config::Config::load(&path).unwrap();
    now.my_calls[0].call = "TEST2".into();
    now.save(&path).unwrap();
    let call = || config::Config::load(&path).unwrap().my_calls[0].call.clone();
    assert!(!run(&["--restore"], "another"));
    assert_eq!(call(), "TEST2");
    assert!(run(&["--restore"], "pass word"));
    assert_eq!(call(), "TEST1");
    assert_eq!(std::fs::read_dir(dir.path().join("Backups")).unwrap().count(), 1);
}

/// `--check` tells what is wrong without a change, and the core names it in its log with the
/// ports and PaxNet.
#[test]
fn the_settings_are_checked_and_named_in_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon.toml");
    let check = || {
        let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
        let out = p.arg("--check").arg("--config").arg(&file).output().unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    };
    let (here, there) = (free_port(), free_port());
    let text = |more: &str| {
        format!(
            "version = 1\n[general]\nlanguage = \"en\"\n\
             [[devices]]\ntype = \"axudp\"\nhost = \"127.0.0.1\"\nname = \"DB0ABC\"\n\
             remote_port = {there}\nlocal_port = {here}\nkeepalive = 0\n\
             [[devices]]\ntype = \"node\"\ncall = \"DB0XYZ\"\n\
             port_numbers = [\"5 AXUDP{here} DB0ABC\"]\n{more}"
        )
    };
    std::fs::write(&file, text("links = [\"5 DB0ABC\"]\n")).unwrap();
    let (code, said) = check();
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("   5  axudp ") && said.contains("PaxNet: DB0XYZ-0"), "{said}");

    let bad = text("links = [\"6 DB0ABC\"]\nsysop_pasword = \"x\"\n");
    std::fs::write(&file, &bad).unwrap();
    let (code, said) = check();
    assert_eq!(code, Some(1), "{said}");
    let wrong = ["sysop_pasword: no setting of this name", "port 6 does not exist"];
    assert!(wrong.iter().all(|w| said.contains(w)), "{said}");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), bad);

    let _core = Core::start(file.clone());
    let port = format!("port 5 (AXUDP{here} DB0ABC)");
    let lines = [format!("{port}: axudp"), format!("{port}: ready"), "PaxNet: DB0XYZ-0".into()];
    let begun = Instant::now();
    loop {
        let log = dir.path().join(paxon_base::log::CORE_FILE);
        let log = std::fs::read_to_string(log).unwrap_or_default();
        if lines.iter().map(String::as_str).chain(wrong).all(|l| log.contains(l)) {
            break;
        }
        assert!(begun.elapsed() < WAIT, "{log}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// A service with settings that cannot be read ends and leaves the file as it is. (Not on
/// Windows, where it would write into the system's log.)
#[cfg(target_os = "linux")]
#[test]
fn a_service_does_not_start_without_its_settings() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon.toml");
    std::fs::write(&file, "[[devices]\n").unwrap();
    let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
    let out = p.arg("--service").arg("--config").arg(&file).output().unwrap();
    assert_eq!(out.status.code(), Some(paxon_system::service::UNUSABLE_SETTINGS.into()));
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.contains("line 1") && said.contains("does not start"), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "[[devices]\n");
    assert!(!dir.path().join("paxon.toml.damaged").exists());
}

/// A command of the command line on the core of `settings`, with `input`: its exit code and
/// what it says.
fn asked(settings: &Path, args: &[&str], input: &str) -> (Option<i32>, String) {
    use std::io::Write;
    use std::process::Stdio;
    let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
    p.args(args).arg("--config").arg(settings);
    p.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = p.spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

/// The settings of a core with PaxNet DB0NOD on an AXUDP device.
fn paxnet(dir: &Path) -> PathBuf {
    let path = settings(dir, "TEST2", free_port(), free_port());
    let mut c = config::Config::load(&path).unwrap();
    let node = config::NodeSettings { call: "DB0NOD".into(), ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Node(node)));
    c.save(&path).unwrap();
    path
}

/// `--status` tells the ports and PaxNet, with an exit code for programs that watch the core.
#[test]
fn the_status_of_a_core() {
    let dir = tempfile::tempdir().unwrap();
    let file = paxnet(dir.path());
    let json = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();

    let (code, said) = asked(&file, &["--status"], "");
    assert!(code == Some(2) && said.contains("no core runs"), "{said}");
    let (code, said) = asked(&file, &["--status", "--json"], "");
    assert_eq!((code, &json(&said)["running"]), (Some(2), &false.into()));
    assert!(lock::running(&file).is_none(), "it starts none");

    let core = Core::start(file.clone());
    let mut window = Client::window(&core);
    window.send(Command::Snapshot { request: RequestId(1) });
    let (code, said) = asked(&file, &["--status"], "");
    assert_eq!(code, Some(0), "{said}");
    for part in ["windows and apps connected: 1\n", "   0  AXUDP", "  ready", "PaxNet: DB0NOD"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    let (code, said) = asked(&file, &["--status", "--json"], "");
    let s = json(&said);
    assert_eq!((code, &s["ok"], &s["run"]), (Some(0), &true.into(), &"background".into()));
    assert_eq!(
        (&s["ports"][0]["type"], &s["ports"][0]["state"]),
        (&"axudp".into(), &"ready".into())
    );
    assert_eq!(s["ports"].as_array().unwrap().len(), 1);
    assert_eq!(s["paxnet"]["running"], true);
    // the window has heard nothing of it
    window.pump();
    let counted = |e: &&Event| matches!(e, Event::CoreState { .. });
    assert_eq!(window.log.iter().filter(counted).count(), 1);
    drop((window, core));

    // a TNC that is not there
    let mut c = config::Config::load(&file).unwrap();
    let port = dir.path().join("none").to_string_lossy().into_owned();
    let tnc = config::TncSettings { port, ..Default::default() };
    c.devices.push(config::Device::new(config::DeviceKind::Kiss(tnc)));
    c.save(&file).unwrap();
    let _core = Core::start(file.clone());
    let (code, said) = asked(&file, &["--status"], "");
    assert!(code == Some(1) && said.contains("does not work"), "{code:?} {said}");
}

/// `--node` is the prompt of PaxNet as its operator has it; its connection ends with it, also
/// when it is killed or the core ends.
#[test]
fn the_prompt_of_paxnet_in_the_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let file = paxnet(dir.path());
    let mut core = Core::start(file.clone());
    let (code, said) = asked(&file, &["--node", "nonsense!"], "");
    assert!(code == Some(1) && said.contains("no callsign"), "{said}");

    // from a file: the commands, what PaxNet answers, the end
    let (code, said) =
        asked(&file, &["--node", "dl1abc"], "users\nwrite i\nAuf dem Hügel ^G\n/ex\n");
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("PaxNet") && said.contains("DL1ABC") && said.contains("=>"), "{said}");
    let c = config::Config::load(&file).unwrap();
    let info = &c.running_paxnet().unwrap().info;
    assert!(info.contains("Hügel ^G"), "{info} {said}");
    let (code, said) = asked(&file, &["--node", "DL1ABC-3"], "quit\n");
    assert!(code == Some(0) && said.contains("PaxNet"), "{said}");

    let mut window = Client::window(&core);
    window.send(Command::Snapshot { request: RequestId(1) });
    let prompt = || {
        let mut p = Process::new(env!("CARGO_BIN_EXE_paxon-core"));
        p.args(["--node", "DL1ABC", "--config"]).arg(&file);
        p.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null());
        p.spawn().unwrap()
    };
    let mut child = prompt();
    window.wait("connected", connected(1));
    child.kill().unwrap();
    child.wait().unwrap();
    window.wait("disconnected", |e| matches!(e, Event::Disconnected { channel: CH1, .. }));

    // the core ends: the prompt too, and nobody finds the connection after the next start
    window.log.clear();
    let mut child = prompt();
    window.wait("connected", connected(1));
    window.send(Command::Shutdown { keep_links: true });
    assert!(core.ended());
    child.wait().unwrap();
    let c = config::Config::load(&file).unwrap();
    assert!(c.devices.iter().all(|d| d.saved_connections.is_empty()));
}

/// `--setup-core` opens a core to the own network, with a key for a window; asked once more, it
/// keeps what is set.
#[test]
fn a_core_set_up_from_a_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon.toml");
    let (code, said) = asked(&file, &["--setup-core"], "en\nl\nlaptop\nn\n");
    assert!(code == Some(0) && said.contains("nothing changed") && !file.exists(), "{said}");
    let (code, said) = asked(&file, &["--setup-core"], "en\nl\nlaptop\ny\n");
    assert!(code == Some(0) && said.contains("key of client \"laptop\""), "{said}");
    assert!(said.contains("must let in: 7040/tcp"), "{said}");
    let set = std::fs::read_to_string(&file).unwrap();
    assert_eq!(config::Config::load(&file).unwrap().general.listen, "0.0.0.0:7040");
    let (code, said) = asked(&file, &["--clients"], "");
    assert!(code == Some(0) && said.starts_with("laptop\t"), "{said}");

    let (code, said) = asked(&file, &["--setup-core"], "\n\n\n\n");
    assert!(code == Some(0) && !said.contains("key of client"), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), set);
}

/// Two cores set up from the command line alone, the one by the questions of `--setup-paxnet`,
/// the other by its file: `--node` at the one goes through PaxNet to the other.
#[test]
fn from_a_terminal_through_paxnet_to_another() {
    let (pa, pb) = (free_port(), free_port());
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let file = a.path().join("paxon.toml");
    let answers = format!(
        "en\ndb0aaa\n0\n0\n1\ndb0bbb\n127.0.0.1\n{pb}\n{pa}\ny\n\n\nHello from A\nn\nl\nlaptop\ny\n"
    );
    let (code, said) = asked(&file, &["--setup-paxnet"], &answers.replace("\ny\n", "\nx\n"));
    assert!(code == Some(1) && !file.exists(), "{said}");
    let (code, said) = asked(&file, &["--setup-paxnet"], &answers);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("access line") && said.contains(&format!("{pa}/udp, 7040/tcp")),
        "{said}"
    );
    let (code, said) = asked(&file, &["--check"], "");
    assert_eq!(code, Some(0), "{said}");
    // (another core or test may have the port of the settings)
    let mut c = config::Config::load(&file).unwrap();
    c.general.listen.clear();
    c.save(&file).unwrap();

    let other = b.path().join("paxon.toml");
    let text = format!(
        "version = 1\n[[devices]]\ntype = \"axudp\"\nhost = \"127.0.0.1\"\nname = \"A\"\n\
         remote_port = {pa}\nlocal_port = {pb}\n[[devices]]\ntype = \"node\"\n\
         call = \"DB0BBB\"\ngreeting = \"Hello from B\"\nlinks = [\"0 DB0AAA\"]\n"
    );
    std::fs::write(&other, text).unwrap();
    let (_a, _b) = (Core::start(file.clone()), Core::start(other));
    let until = Instant::now() + WAIT;
    let up = || asked(&file, &["--status"], "").1.contains("flexnet  up");
    while !up() {
        assert!(Instant::now() < until, "no neighbours: {}", asked(&file, &["--status"], "").1);
        thread::sleep(Duration::from_millis(200));
    }
    let (code, said) = asked(&file, &["--node", "DL1ABC"], "c db0bbb\n");
    assert_eq!(code, Some(0), "{said}");
    assert!(said.contains("Hello from A") && said.contains("Hello from B"), "{said}");

    // the settings are not changed under a core that runs
    for command in ["--setup-core", "--setup-paxnet", "--edit"] {
        let (code, said) = asked(&file, &[command], "");
        assert!(code == Some(1) && said.contains("end it first"), "{said}");
    }
}
