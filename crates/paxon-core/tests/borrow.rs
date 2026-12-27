//! A core that lends a port and one that uses it, as processes: the owner of the radio
//! (`owner`), the other Paxon with the operator (`desk`) and a station on the air (`far`). The
//! desk reaches the owner through a [`Network`] that can break.

#[path = "../../devices/tests/ports/mod.rs"]
mod ports;

use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use config::Experiment::LendPorts;
use config::{AxudpSettings, Config, Device, DeviceKind, NodeSettings, PaxonSettings};
use paxcore::testing::ch;
use paxcore::{Command, ConnStatus, CoreLink, DeviceStatus, Event, OutputKind, PortId, RequestId};
use paxon_base::paths::clients_path;
use paxon_link::clients::Clients;
use paxon_link::link::{RemoteLink, connect_local};
use paxon_link::lock;

use ports::free_port;

const WAIT: Duration = Duration::from_secs(30);
const NAME: &str = "desk";

/// The way of the desk to the owner.
struct Network {
    address: SocketAddr,
    to: Arc<Mutex<Option<SocketAddr>>>,
    open: Arc<Mutex<Vec<TcpStream>>>,
}

impl Network {
    fn new() -> Network {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let to = Arc::new(Mutex::new(None::<SocketAddr>));
        let open = Arc::new(Mutex::new(Vec::new()));
        let (way, kept) = (to.clone(), open.clone());
        std::thread::spawn(move || {
            for near in listener.incoming().map_while(Result::ok) {
                let far = way.lock().unwrap().and_then(|a| TcpStream::connect(a).ok());
                let Some(far) = far else { continue };
                for (mut from, mut to) in [
                    (near.try_clone().unwrap(), far.try_clone().unwrap()),
                    (far.try_clone().unwrap(), near.try_clone().unwrap()),
                ] {
                    std::thread::spawn(move || {
                        let _ = std::io::copy(&mut from, &mut to);
                        let _ = to.shutdown(Shutdown::Both);
                    });
                }
                kept.lock().unwrap().extend([near, far]);
            }
        });
        Network { address, to, open }
    }

    fn lead_to(&self, core: &Path) {
        *self.to.lock().unwrap() = Some(lock::running(core).unwrap().address);
    }

    fn cut(&self) {
        *self.to.lock().unwrap() = None;
        for s in self.open.lock().unwrap().drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

/// A core with a window on it; it ends with its window's last answer, or killed.
struct Paxon {
    settings: PathBuf,
    link: Option<RemoteLink>,
    log: Vec<Event>,
}

impl Paxon {
    fn start(dir: &Path, call: &str, devices: Vec<Device>) -> Paxon {
        std::fs::create_dir_all(dir).unwrap();
        let mut c = Config::default();
        c.general.language = "en".into();
        c.my_calls = vec![config::MyCall { call: call.into(), ssids: vec![0] }];
        c.devices = devices;
        c.set_experiment(LendPorts, true);
        let settings = dir.join("paxon.toml");
        c.save(&settings).unwrap();
        let mut p = Paxon { settings, link: None, log: Vec::new() };
        p.open();
        p
    }

    fn open(&mut self) {
        let program = Path::new(env!("CARGO_BIN_EXE_paxon-core"));
        let link = connect_local(program, &self.settings, None, Arc::new(|| {})).unwrap();
        link.send(Command::Snapshot { request: RequestId(1) });
        self.link = Some(link);
    }

    fn send(&self, c: Command) {
        assert!(self.link.as_ref().unwrap().send(c));
    }

    /// Takes the next event `f` matches, and those before it.
    fn wait(&mut self, what: &str, f: impl Fn(&Event) -> bool) -> Event {
        let begun = Instant::now();
        loop {
            self.log.extend(self.link.as_ref().unwrap().take_events());
            if let Some(i) = self.log.iter().position(&f) {
                return self.log.drain(..=i).next_back().unwrap();
            }
            if begun.elapsed() > WAIT {
                self.log.retain(|e| !matches!(e, Event::Snapshot { .. }));
                panic!("no {what}: {:?}", self.log);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn port(&mut self, status: DeviceStatus, text: &str) {
        let is = |e: &Event| match e {
            Event::PortStatus { port: PortId(0), status: s, detail, .. } => {
                *s == status && detail.contains(text)
            }
            Event::Snapshot { snapshot, .. } => {
                snapshot.ports.iter().any(|p| p.status == status && p.detail.contains(text))
            }
            _ => false,
        };
        self.wait(&format!("{status:?} {text}"), is);
    }

    fn connect(&self, my_call: &str, path: &str) {
        self.send(Command::Connect {
            request: RequestId(2),
            channel: None,
            port: PortId(0),
            radio: None,
            my_call: my_call.into(),
            path: path.into(),
        });
    }

    fn channel(&mut self, status: ConnStatus) {
        self.wait(
            &format!("{status:?}"),
            |e| matches!(e, Event::Channel { info } if info.channel == 1 && info.status == status),
        );
    }

    /// Waits for the text of the other station.
    fn hears(&mut self, text: &str) {
        let is = |e: &Event| matches!(e, Event::Output { kind: OutputKind::Received, text: t, .. } if t.contains(text));
        self.wait(text, is);
    }

    fn says(&self, text: &str) {
        self.send(Command::SendText { channel: ch(1), text: format!("{text}\n") });
    }

    /// Changes the settings as a window does.
    fn change(&self, f: impl Fn(&mut Config)) {
        let text = self.link.as_ref().unwrap().core_settings().unwrap();
        let mut c = Config::default().with_core_settings(&text).unwrap().value;
        f(&mut c);
        let base = Some(config::revision(&text));
        let settings = c.settings_toml().unwrap();
        self.send(Command::PutCoreSettings { settings, base });
    }

    fn stop(&mut self) {
        if let Some(l) = self.link.take() {
            l.stop_core(true);
        }
    }
}

impl Drop for Paxon {
    /// (a core left running would keep the test's output open)
    fn drop(&mut self) {
        self.stop();
    }
}

fn axudp(local: u16, remote: u16) -> Device {
    Device::new(DeviceKind::Axudp(AxudpSettings {
        host: "127.0.0.1".into(),
        remote_port: remote.into(),
        local_port: local.into(),
        keepalive: 0,
        parameters: format!("{}\nF 100\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS),
        ..Default::default()
    }))
}

struct Bed {
    _dir: tempfile::TempDir,
    network: Network,
    owner: Paxon,
    desk: Paxon,
    far: Paxon,
}

/// The owner, which lends `device`, with a key for the desk; the way there, and the device of
/// the desk for the port `port`.
fn lender(dir: &Path, device: Device, port: String) -> (Network, Paxon, Device) {
    let network = Network::new();
    let owned = Device { lent: true, ..device };
    let owner = Paxon::start(&dir.join("owner"), "DG1FAZ", vec![owned]);
    let mut keys = Clients::default();
    let key = keys.add(NAME, "2026-12-27".into()).unwrap();
    keys.save(&clients_path(&owner.settings)).unwrap();
    network.lead_to(&owner.settings);
    let access = paxon_link::access::Access {
        name: NAME.into(),
        key: key.to_text().replace('-', ""),
        relay: None,
        address: None,
    };
    let borrowed = DeviceKind::Paxon(PaxonSettings {
        name: "Hill".into(),
        access: access.to_line(),
        address: network.address.to_string(),
        port,
        parameters: format!("{}\nF 100\n@T2 5\n", config::DEFAULT_AX25_PARAMETERS),
    });
    (network, owner, Device::new(borrowed))
}

/// The three with the port lent and borrowed; `more`: other devices of the desk.
fn bed(more: Vec<Device>) -> Bed {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (free_port(), free_port());
    let port = format!("AXUDP{a} name of before");
    let (network, mut owner, borrowed) = lender(dir.path(), axudp(a, b), port);
    owner.port(DeviceStatus::Ready, "lent, not in use");
    let far = Paxon::start(&dir.path().join("far"), "DB0TST", vec![axudp(b, a)]);
    let devices = [vec![borrowed], more].concat();
    let mut desk = Paxon::start(&dir.path().join("desk"), "DL5XY", devices);
    desk.port(DeviceStatus::Ready, "Hill");
    owner.port(DeviceStatus::Ready, "lent to desk");
    Bed { _dir: dir, network, owner, desk, far }
}

/// The desk connects over the radio of the owner; the connection outlives a short break of the
/// network, and the owner has none of it.
#[test]
fn a_connection_over_the_port_of_another_core() {
    let Bed { network, mut owner, mut desk, mut far, _dir } = bed(Vec::new());
    desk.connect("DL5XY", "DB0TST");
    desk.channel(ConnStatus::Connected);
    far.channel(ConnStatus::Connected);
    desk.says("hello far");
    far.hears("hello far");
    far.says("hello desk");
    desk.hears("hello desk");

    network.cut();
    owner.port(DeviceStatus::Ready, "lent, not in use");
    desk.says("after the break");
    std::thread::sleep(Duration::from_secs(1));
    network.lead_to(&owner.settings);
    owner.port(DeviceStatus::Ready, "lent to desk");
    far.hears("after the break");
    let lost = |e: &Event| matches!(e, Event::PortStatus { status: DeviceStatus::Error, .. });
    assert!(!desk.log.iter().any(lost), "{:?}", desk.log);
    // the owner cannot connect there itself
    owner.connect("DG1FAZ", "DB0TST");
    let refused = owner.wait("the answer", |e| matches!(e, Event::ConnectResult { .. }));
    assert!(matches!(refused, Event::ConnectResult { result: Err(_), .. }), "{refused:?}");
    desk.send(Command::Disconnect { channel: ch(1) });
    far.channel(ConnStatus::Disconnected);
    for p in [&mut desk, &mut far, &mut owner] {
        p.stop();
    }
}

/// The port comes back both ways: its owner takes it back, or the desk deletes its device.
#[test]
fn the_owner_gets_its_port_back() {
    let Bed { mut owner, mut desk, mut far, network: _network, _dir } = bed(Vec::new());
    let lent = |p: &Paxon| Config::load(&p.settings).unwrap().devices[0].lent;
    owner.change(|c| c.devices[0].lent = false);
    desk.port(DeviceStatus::Error, "taken the port back");
    owner.connect("DG1FAZ", "DB0TST");
    owner.channel(ConnStatus::Connected);
    far.channel(ConnStatus::Connected);
    owner.send(Command::Disconnect { channel: ch(1) });
    owner.channel(ConnStatus::Disconnected);
    // lent again, the desk has it again by itself
    owner.change(|c| c.devices[0].lent = true);
    desk.port(DeviceStatus::Ready, "Hill");
    owner.port(DeviceStatus::Ready, "lent to desk");
    // the window of the desk deletes the device
    desk.change(|c| c.devices.clear());
    let begun = Instant::now();
    while lent(&owner) {
        assert!(begun.elapsed() < WAIT, "not given back");
        std::thread::sleep(Duration::from_millis(50));
    }
    let told = owner.wait("the change", |e| matches!(e, Event::CoreSettingsChanged { .. }));
    assert!(!format!("{told:?}").contains("lent = true"));
    owner.connect("DG1FAZ", "DB0TST");
    owner.channel(ConnStatus::Connected);
}

/// Without the experiment nothing is lent: switched off at the owner, its own calls work there
/// again; at the desk, the port goes back.
#[test]
fn the_experiment_is_switched_off() {
    let Bed { mut owner, mut desk, mut far, network: _network, _dir } = bed(Vec::new());
    desk.connect("DL5XY", "DB0TST");
    desk.channel(ConnStatus::Connected);
    far.channel(ConnStatus::Connected);
    owner.change(|c| c.set_experiment(LendPorts, false));
    desk.channel(ConnStatus::Disconnected);
    desk.port(DeviceStatus::Error, "taken the port back");
    assert!(!std::fs::read_to_string(&owner.settings).unwrap().contains("lent"));
    owner.connect("DG1FAZ", "DB0TST");
    owner.channel(ConnStatus::Connected);
    owner.send(Command::Disconnect { channel: ch(1) });
    owner.channel(ConnStatus::Disconnected);

    owner.change(|c| {
        c.set_experiment(LendPorts, true);
        c.devices[0].lent = true;
    });
    owner.port(DeviceStatus::Ready, "lent to desk");
    desk.change(|c| c.set_experiment(LendPorts, false));
    let begun = Instant::now();
    while Config::load(&owner.settings).unwrap().devices[0].lent {
        assert!(begun.elapsed() < WAIT, "not given back");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!std::fs::read_to_string(&desk.settings).unwrap().contains("paxon://"));
}

/// The desk learns how the device of the owner is calibrated, also while that does not work.
#[test]
fn the_desk_learns_how_the_device_is_calibrated() {
    let dir = tempfile::tempdir().unwrap();
    let port = "no-such-port".to_string();
    let tnc = DeviceKind::Sixpack(config::TncSettings { port, ..Default::default() });
    let id = paxon_engine::specs::device_spec(&tnc).unwrap().info().node_id();
    let (_network, _owner, borrowed) = lender(dir.path(), Device::new(tnc), id);
    let mut desk = Paxon::start(&dir.path().join("desk"), "DL5XY", vec![borrowed]);
    let tnc = |i: &Option<paxcore::PortInfo>| i.as_ref().is_some_and(|i| i.calibration.tnc);
    desk.wait("how it calibrates", |e| match e {
        Event::PortStatus { info, .. } => tnc(info),
        Event::Snapshot { snapshot, .. } => snapshot.ports.iter().any(|p| tnc(&p.info)),
        _ => false,
    });
}

/// PaxNet of the desk answers on the radio of the owner.
#[test]
fn paxnet_runs_over_the_port_of_another_core() {
    let node = NodeSettings { call: "DB0NOD".into(), ..NodeSettings::default() };
    let mut bed = bed(vec![Device::new(DeviceKind::Node(node))]);
    let far = &mut bed.far;
    far.connect("DB0TST", "DB0NOD");
    far.channel(ConnStatus::Connected);
    far.hears("PaxNet");
}
