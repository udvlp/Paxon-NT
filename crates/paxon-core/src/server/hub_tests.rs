//! The server with its files (settings, keys) beside a core that only notes what it is told.

use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use config::{AxudpSettings, Config, Device, DeviceKind};
use paxcore::{Command, CoreLink, Event, PortId, RequestId};
use paxon_engine::state::Change;
use paxon_link::clients::{Clients, Keys, LOCAL};
use proto::stream::{self, Receiver, Sender};
use proto::ws::{WsReader, WsWriter};
use proto::{Hello, Key, Role, ToClient, ToCore};

use super::{Ended, Server, ServerHandle};

/// What the core was told.
#[derive(Default)]
struct Told {
    commands: Vec<Command>,
    lent: Vec<Vec<PortId>>,
}

struct Core(Arc<Mutex<Told>>);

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
}

struct Rig {
    dir: tempfile::TempDir,
    addr: SocketAddr,
    handle: ServerHandle,
    told: Arc<Mutex<Told>>,
    local: Key,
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
        let keys: Keys = Arc::new(move |name: &str| {
            if name == LOCAL { Some(key.clone()) } else { Clients::load(&file).ok()?.key(name) }
        });
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = Server::new(listener, keys, Hello::default())
            .with_settings(dir.path().join("paxon.toml"))
            .with_clients(clients);
        let handle = server.handle();
        let told = Arc::new(Mutex::new(Told::default()));
        let core = Box::new(Core(told.clone()));
        let run = Some(thread::spawn(move || server.run(core)));
        Rig { dir, addr, handle, told, local, run }
    }

    fn window(&self) -> Window {
        Window::connect(self.addr, LOCAL, &self.local)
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
            paxcore::knows::MONITOR_FILTER,
            paxcore::knows::AWAY_GREETING,
            paxcore::knows::NODE_PORTS,
            paxcore::knows::NODE_CONVERS,
            paxcore::knows::NODE_COMMANDS,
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
    super::settings::write_last(&path, Change::Beacons(vec![beacon("after")]), None);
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
