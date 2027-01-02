//! The server with its files (settings, keys) beside a core that only notes what it is told.

use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use config::{AxudpSettings, Config, Device, DeviceKind};
use paxcore::{Command, CoreLink, Event, PortId, RequestId};
use paxon_engine::state::Change;
use paxon_link::clients::{Clients, Keys, LOCAL};
use proto::stream::{self, Receiver, Sender};
use proto::ws::{WsReader, WsWriter};
use proto::{Hello, Key, Role, ToClient, ToCore};

use super::{Ended, Pulse, Server, ServerHandle, Times};

/// What the core was told.
#[derive(Default)]
struct Told {
    commands: Vec<Command>,
    lent: Vec<Vec<PortId>>,
}

struct Core(Arc<Mutex<Told>>, Arc<Mutex<Option<Instant>>>);

impl CoreLink for Core {
    fn send(&self, c: Command) -> bool {
        self.0.lock().unwrap().commands.push(c);
        true
    }

    fn lent_written(&self, ports: Vec<PortId>) {
        self.0.lock().unwrap().lent.push(ports);
    }

    fn take_events(&self) -> Vec<Event> {
        Vec::new()
    }

    fn shutdown(self: Box<Self>, _: bool) -> Vec<Event> {
        vec![Event::Stopped { restart: false }]
    }

    fn last_round(&self) -> Option<Instant> {
        *self.1.lock().unwrap()
    }
}

struct Rig {
    dir: tempfile::TempDir,
    addr: SocketAddr,
    handle: ServerHandle,
    told: Arc<Mutex<Told>>,
    /// When the core last went round, as it tells.
    round: Arc<Mutex<Option<Instant>>>,
    pulse: Pulse,
    local: Key,
    /// Takes the keys back once they have been looked up.
    take_back: Arc<AtomicBool>,
    run: Option<JoinHandle<Ended>>,
}

impl Rig {
    /// A server with the settings `config` and no clients' keys yet.
    fn new(config: &Config) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        config.save_core(&dir.path().join("paxon.toml")).unwrap();
        let local = Key::from_bytes([1; 32]);
        let (file, key) = (dir.path().join("paxon-clients.toml"), local.clone());
        let clients = file.clone();
        let take_back = Arc::new(AtomicBool::new(false));
        let taken = take_back.clone();
        let keys: Keys = Arc::new(move |name: &str| {
            if name == LOCAL {
                return Some(key.clone());
            }
            let found = Clients::load(&file).ok()?.key(name);
            if taken.load(Ordering::SeqCst) {
                Clients::default().save(&file).unwrap();
            }
            found
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let times = Times { keys: Duration::from_millis(200), ..Times::default() };
        let server = Server::new(listener, keys, Hello::default())
            .with_times(times)
            .with_settings(dir.path().join("paxon.toml"))
            .with_clients(clients);
        let handle = server.handle();
        let told = Arc::new(Mutex::new(Told::default()));
        let round = Arc::default();
        let core = Box::new(Core(told.clone(), Arc::clone(&round)));
        let pulse = server.pulse();
        let run = Some(thread::spawn(move || server.run(core)));
        Rig { dir, addr, handle, told, round, pulse, local, take_back, run }
    }

    fn window(&self) -> Window {
        Window::connect(self.addr, LOCAL, &self.local)
    }

    /// The file of the clients' keys, and a key there for each of `names`, as `paxon-core
    /// --add-client` makes them.
    fn add_clients<const N: usize>(&self, names: [&str; N]) -> (PathBuf, [Key; N]) {
        let path = self.dir.path().join("paxon-clients.toml");
        let mut c = Clients::load(&path).unwrap();
        let keys = names.map(|n| c.add(n, String::new()).unwrap());
        c.save(&path).unwrap();
        (path, keys)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.handle.stop(false);
        if let Some(run) = self.run.take() {
            let _ = run.join();
        }
    }
}

struct Window {
    sender: Sender<WsWriter<std::net::TcpStream>>,
    receiver: Receiver<WsReader<std::net::TcpStream>>,
}

impl Window {
    fn connect(addr: SocketAddr, name: &str, key: &Key) -> Window {
        let (_, r, w) = proto::ws::dial(&addr.to_string(), Duration::from_secs(5)).unwrap();
        r.get_ref().set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        // (one that knows all: it is told all of the settings)
        let mut knows = paxcore::knows::knows(Event::BEYOND);
        knows.extend(paxcore::knows::knows(paxcore::knows::DEVICES));
        for k in [
            paxcore::knows::KISS_SETTINGS,
            paxcore::knows::KISS_ACK,
            paxcore::knows::CIV_PTT,
            paxcore::knows::SOUND_CHANNELS,
            paxcore::knows::SOUND_EMPHASIS,
            paxcore::knows::ROBUST_PACKET,
            paxcore::knows::USER_LOGIN,
            paxcore::knows::MONITOR_FILTER,
            paxcore::knows::AWAY_GREETING,
            paxcore::knows::NODE_PORTS,
            paxcore::knows::NODE_CONVERS,
            paxcore::knows::NODE_COMMANDS,
            paxcore::knows::NODE_LINK_PORTS,
            paxcore::knows::NODE_MAILBOX,
            paxcore::knows::DEVICE_NAMES,
            paxcore::knows::LENDING,
        ] {
            knows.push(k.into());
        }
        let hello = Hello { knows, ..Hello::default() };
        let c = stream::connect(r, w, Role::Desktop, (name, key), &hello).unwrap();
        Window { sender: c.sender, receiver: c.receiver }
    }

    fn send(&mut self, command: Command) {
        self.sender.send(&ToCore::Command { command }).unwrap();
    }

    /// The next event `f` takes.
    fn wait<T>(&mut self, f: impl Fn(Event) -> Option<T>) -> T {
        loop {
            if let ToClient::Event { event, .. } = self.receiver.receive().unwrap()
                && let Some(found) = f(event)
            {
                return found;
            }
        }
    }

    /// Whether the core ends the connection (soon: one that is silent for long it ends too).
    fn ended(&mut self) -> bool {
        let begun = Instant::now();
        while self.receiver.receive::<ToClient<Event>>().is_ok() {}
        begun.elapsed() < Duration::from_secs(8)
    }

    /// Everything sent before has been taken: the settings as the core has them.
    fn settings(&mut self) -> String {
        self.send(Command::CoreSettings { request: RequestId(99) });
        self.wait(|e| match e {
            Event::CoreSettings { settings, .. } => Some(settings),
            _ => None,
        })
    }
}

fn axudp(host: &str, lent: bool) -> Device {
    let settings = AxudpSettings { host: host.into(), ..Default::default() };
    Device { lent, ..Device::new(DeviceKind::Axudp(settings)) }
}

/// A device deleted before one that is lent: the ports of the devices come before their new
/// list. Never is another port taken for the lent one, whose connections would end.
#[test]
fn a_device_deleted_leaves_the_lent_port_lent() {
    let mut c = Config::default();
    c.set_experiment(config::Experiment::LendPorts, true);
    c.devices = vec![axudp("a", false), axudp("b", true), axudp("c", false)];
    let rig = Rig::new(&c);
    let mut w = rig.window();
    let base = Some(config::revision(&w.settings()));
    c.devices.remove(0);
    let numbers = vec![Some(PortId(1)), Some(PortId(2))];
    w.send(Command::DeviceNumbers { numbers });
    w.send(Command::PutCoreSettings { settings: c.settings_toml().unwrap(), base });
    w.settings();
    assert_eq!(rig.told.lock().unwrap().lent, [[PortId(1)]]);
}

/// Two windows change the devices at once: the ports each tells come before its settings. The
/// file keeps those of the settings taken, and the window refused is told them.
#[test]
fn the_ports_of_settings_refused_are_none_of_the_file() {
    let mut c = Config { devices: vec![axudp("a", false)], ..Default::default() };
    let rig = Rig::new(&c);
    let (mut first, mut late) = (rig.window(), rig.window());
    let base = Some(config::revision(&first.settings()));
    late.settings();
    let numbers = |ports: &[u32]| ports.iter().map(|&p| Some(PortId(p))).collect::<Vec<_>>();
    c.devices.push(axudp("b", false));
    first.send(Command::DeviceNumbers { numbers: numbers(&[0, 1]) });
    first.settings();
    late.send(Command::DeviceNumbers { numbers: numbers(&[2]) });
    late.settings();
    first.send(Command::PutCoreSettings { settings: c.settings_toml().unwrap(), base });
    let told = late.wait(|e| match e {
        Event::CoreSettingsChanged { device_numbers, .. } => Some(device_numbers),
        _ => None,
    });
    assert_eq!(told, Some(numbers(&[0, 1])));
    let theirs = Config { devices: vec![axudp("c", false)], ..Default::default() };
    // (told again meanwhile, as with a second change)
    late.send(Command::DeviceNumbers { numbers: numbers(&[3]) });
    late.send(Command::PutCoreSettings { settings: theirs.settings_toml().unwrap(), base });
    let told = late.wait(|e| match e {
        Event::CoreSettingsRefused { device_numbers, .. } => Some(device_numbers),
        _ => None,
    });
    assert_eq!(told, Some(numbers(&[0, 1])));
}

/// A sysop of PaxNet takes a port away and adds one: the devices behind it keep their ports.
#[test]
fn ports_of_the_sysop_go_into_the_file() {
    let devices = vec![axudp("a", false), axudp("b", false), axudp("c", false)];
    let mut c = Config { devices, ..Default::default() };
    c.programs.kiss.radio = "AXUDP1 b".into();
    let rig = Rig::new(&c);
    let mut w = rig.window();
    let base = Some(config::revision(&w.settings()));
    let changed = paxcore::PortsChanged {
        added: vec![(PortId(1003), axudp("d", false).kind)],
        changed: vec![(PortId(1), axudp("e", false).kind)],
        removed: vec![PortId(0)],
        renamed: vec![("AXUDP1 b".into(), "AXUDP1 e".into())],
    };
    rig.handle.settings_changed("DB0SYS", Change::Ports(changed));
    let told = w.wait(|e| match e {
        Event::CoreSettingsChanged { device_numbers, .. } => Some(device_numbers),
        _ => None,
    });
    assert_eq!(told, Some(vec![Some(PortId(1)), Some(PortId(2)), Some(PortId(1003))]));
    let path = rig.dir.path().join("paxon.toml");
    let hosts = |c: &Config| -> Vec<String> {
        let host = |d: &Device| match &d.kind {
            DeviceKind::Axudp(a) => a.host.clone(),
            _ => String::new(),
        };
        c.devices.iter().map(host).collect()
    };
    let written = Config::load_core(&path).unwrap();
    assert_eq!(hosts(&written), ["e", "c", "d"]);
    assert_eq!(written.programs.kiss.radio, "AXUDP1 e");

    // the settings a window has made from those before are refused
    w.send(Command::PutCoreSettings { settings: c.settings_toml().unwrap(), base });
    let told = w.wait(|e| match e {
        Event::CoreSettingsRefused { device_numbers, .. } => Some(device_numbers),
        _ => None,
    });
    assert_eq!(told.unwrap().len(), 3);

    // at the end of the core, one after the other
    let mut numbers = Some(vec![Some(PortId(1)), Some(PortId(2)), Some(PortId(1003))]);
    let gone = |port| paxcore::PortsChanged { removed: vec![PortId(port)], ..Default::default() };
    super::settings::write_last(&path, Change::Ports(gone(1)), &mut numbers);
    super::settings::write_last(&path, Change::Ports(gone(1003)), &mut numbers);
    assert_eq!(hosts(&Config::load_core(&path).unwrap()), ["c"]);
}

fn beacon(text: &str) -> config::BeaconSettings {
    config::BeaconSettings { text: text.into(), ..Default::default() }
}

/// The beacons the core has changed at its end, when no client is there any more.
#[test]
fn beacons_changed_at_the_end_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("paxon.toml");
    let c = Config { beacons: vec![beacon("before")], ..Default::default() };
    c.save_core(&path).unwrap();
    super::settings::write_last(&path, Change::Beacons(vec![beacon("after")]), &mut None);
    assert_eq!(Config::load_core(&path).unwrap().beacons, [beacon("after")]);
}

/// A window changes beacons faster than the core has them written: its next change is made from
/// its own last, which nobody else has changed meanwhile. The beacons themselves go by commands.
#[test]
fn beacons_changed_in_a_row_are_no_change_of_another() {
    let mut c = Config { beacons: vec![beacon("one")], ..Default::default() };
    let rig = Rig::new(&c);
    let mut w = rig.window();
    let mut base = config::revision(&w.settings());
    let mut put = |w: &mut Window, c: &Config| {
        let settings = c.settings_toml().unwrap();
        let base = std::mem::replace(&mut base, config::revision(&settings));
        w.send(Command::PutCoreSettings { settings, base: Some(base) });
        w.send(Command::CoreSettings { request: RequestId(1) });
        w.wait(|e| match e {
            Event::CoreSettings { .. } => Some(()),
            Event::CoreSettingsRefused { .. } => panic!("refused"),
            _ => None,
        });
    };
    for text in ["two", "three", "four"] {
        c.beacons = vec![beacon(text)];
        put(&mut w, &c);
    }
    // the core has the first one written now
    rig.handle.settings_changed("", Change::Beacons(vec![beacon("two")]));
    c.general.core_keep_running = true;
    put(&mut w, &c);
    let written = Config::load_core(&rig.dir.path().join("paxon.toml")).unwrap();
    assert!(written.general.core_keep_running);
    assert_eq!(written.beacons, [beacon("two")]);
}

/// Keys taken back and made anew by `paxon-core --remove-client` and `--add-client`, which only
/// write the file: whoever is connected with them goes. A client that has made its own key anew
/// stays, and so do all while the file cannot be read.
#[test]
fn a_key_taken_back_in_the_file_ends_its_connection() {
    let rig = Rig::new(&Config::default());
    let (path, [lost, old, own]) = rig.add_clients(["lost", "old", "own"]);
    let mut lost = Window::connect(rig.addr, "lost", &lost);
    let mut old = Window::connect(rig.addr, "OLD", &old);
    let mut own = Window::connect(rig.addr, "own", &own);
    own.send(Command::AddClient { request: RequestId(1), name: "Own".into() });
    own.wait(|e| matches!(e, Event::Clients { .. }).then_some(()));
    // each has been noted in the file by now
    for w in [&mut lost, &mut old] {
        w.settings();
    }
    let good = std::fs::read(&path).unwrap();
    std::fs::write(&path, "no TOML").unwrap();
    thread::sleep(Duration::from_secs(1));
    for w in [&mut lost, &mut old, &mut own] {
        w.settings();
    }
    std::fs::write(&path, good).unwrap();
    let mut c = Clients::load(&path).unwrap();
    assert!(c.remove("lost"));
    c.add("old", String::new()).unwrap();
    c.save(&path).unwrap();
    assert!(lost.ended());
    assert!(old.ended());
    own.settings();
    rig.window().settings();
}

/// A key taken back while its client is shaking hands: the client is not let in.
#[test]
fn a_key_taken_back_during_the_handshake_counts_no_longer() {
    let rig = Rig::new(&Config::default());
    let (_, [phone]) = rig.add_clients(["phone"]);
    rig.take_back.store(true, Ordering::SeqCst);
    let mut w = Window::connect(rig.addr, "phone", &phone);
    // (it may have gone already)
    let command = Command::Snapshot { request: RequestId(1) };
    let _ = w.sender.send(&ToCore::Command { command });
    assert!(w.ended());
    rig.window().settings();
    assert!(rig.told.lock().unwrap().commands.is_empty());
}

/// The watchdog hears of a core that hangs, though the server goes on, and of one that goes on
/// again.
#[test]
fn a_core_that_hangs_is_told() {
    let rig = Rig::new(&Config::default());
    let hung = Duration::from_secs(3600);
    let wait = |hangs: bool| {
        let until = Instant::now() + Duration::from_secs(20);
        while (rig.pulse.silent() >= hung) != hangs {
            assert!(Instant::now() < until, "silent for {:?}", rig.pulse.silent());
            thread::sleep(Duration::from_millis(10));
        }
    };
    let Some(long_ago) = Instant::now().checked_sub(hung) else { return };
    *rig.round.lock().unwrap() = Some(long_ago);
    wait(true);
    *rig.round.lock().unwrap() = Some(Instant::now());
    wait(false);
}
