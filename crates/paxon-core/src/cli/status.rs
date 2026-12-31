//! `--status`: how the core of this computer does, its ports and PaxNet, for people and with
//! `--json` for programs.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use config::Config;
use paxcore::{
    Command, CoreLink, CoreRun, DeviceStatus, Event, NodeLinkState, NodeNet, NodeState, PortId,
    RequestId, Snapshot,
};
use paxon_engine::check::{self, PortLine};
use paxon_link::link::RemoteLink;
use serde::Serialize;

use super::running;

/// The exit codes: a device does not work; there is no core to ask.
pub(super) const TROUBLE: u8 = 1;
pub(super) const NOT_RUNNING: u8 = 2;

/// How long an answer of the core is waited for, and a port that is just being opened (a TNC
/// that is not there is tried again and again: in between its port is as if new).
const ANSWER: Duration = Duration::from_secs(10);
const OPENING: Duration = Duration::from_secs(5);

/// What `--status --json` prints. Its names stay: programs read them.
#[derive(Debug, Serialize)]
struct Status {
    running: bool,
    /// Every device that is switched on works, and PaxNet runs if it is.
    ok: bool,
    program: String,
    settings: PathBuf,
    /// In seconds, as all times but those of PaxNet's links.
    uptime: u64,
    run: CoreRun,
    /// Windows and apps connected.
    clients: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    listen: Option<Reached>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relay: Option<Reached>,
    ports: Vec<Port>,
    /// The servers for other programs that are switched on.
    programs: Vec<ProgramServer>,
    /// None: it is not switched on.
    paxnet: Option<PaxNet>,
}

/// A way other computers reach the core.
#[derive(Debug, Serialize)]
struct Reached {
    address: String,
    ok: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    error: String,
}

#[derive(Debug, Serialize)]
pub(super) struct Port {
    number: u32,
    #[serde(rename = "type")]
    pub(super) kind: String,
    name: String,
    state: PortState,
    #[serde(skip_serializing_if = "String::is_empty")]
    detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum PortState {
    Ready,
    Starting,
    Error,
    /// Switched off in the settings.
    Off,
}

/// A server for other programs.
#[derive(Debug, Serialize)]
struct ProgramServer {
    /// "KISS" or "AGWPE"
    protocol: &'static str,
    address: String,
    ok: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    error: String,
    connected: Vec<Program>,
}

/// A program connected to a server.
#[derive(Debug, Serialize)]
struct Program {
    address: String,
    /// "DL1ABC-7 > DB0ABC"
    #[serde(skip_serializing_if = "Vec::is_empty")]
    links: Vec<String>,
}

impl Program {
    fn text(&self) -> String {
        if self.links.is_empty() {
            return self.address.clone();
        }
        format!("{} ({})", self.address, self.links.join(", "))
    }
}

#[derive(Debug, Serialize)]
pub(super) struct PaxNet {
    running: bool,
    call: String,
    uptime: u64,
    neighbours: Vec<Neighbour>,
    destinations: Vec<Destination>,
    visitors: Vec<Visitor>,
    mailbox: Option<Mailbox>,
}

#[derive(Debug, Serialize)]
struct Mailbox {
    messages: u32,
    unread: u32,
    bytes: u64,
}

#[derive(Debug, Serialize)]
struct Neighbour {
    call: String,
    port: u32,
    net: &'static str,
    state: &'static str,
    /// The time of the link as PaxNet and as the neighbour measures it, in 1/10 s.
    own_time: Option<u32>,
    other_time: Option<u32>,
    destinations: u32,
}

#[derive(Debug, Serialize)]
struct Destination {
    call: String,
    /// The highest SSID.
    high: u8,
    #[serde(skip_serializing_if = "String::is_empty")]
    alias: String,
    net: &'static str,
    /// In 1/10 s; with NET/ROM the quality.
    cost: u32,
    via: String,
}

#[derive(Debug, Serialize)]
struct Visitor {
    call: String,
    /// None: over NET/ROM, or the operator of the core.
    port: Option<u32>,
    since: u64,
    /// Empty: at the prompt.
    to: String,
    connected: bool,
}

/// Prints how the core of `settings` does; the exit code.
pub(super) fn run(settings: &Path, or_service: bool, json: bool) -> u8 {
    match ask(settings, or_service) {
        Ok(s) => {
            let text = if json { to_json(&s) } else { s.text() };
            println!("{}", text.trim_end());
            if s.ok { 0 } else { TROUBLE }
        }
        Err(e) => {
            if json {
                println!("{}", to_json(&serde_json::json!({ "error": e, "running": false })));
            } else {
                eprintln!("{e}");
            }
            NOT_RUNNING
        }
    }
}

/// Prints how the core of `settings` does, which has just been started.
pub(super) fn wait_and_print(settings: &Path) {
    let until = Instant::now() + ANSWER;
    while paxon_link::lock::running(settings).is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
    }
    run(settings, false, false);
}

fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// The core being asked.
pub(super) struct Asked {
    pub(super) link: RemoteLink,
    woken: mpsc::Receiver<()>,
    events: VecDeque<Event>,
    /// How it runs, once told.
    state: Option<Event>,
}

impl Asked {
    /// The core of `settings`, or that of the system service if `or_service`, and the settings it
    /// has.
    pub(super) fn connect(settings: &Path, or_service: bool) -> Result<(Asked, PathBuf), String> {
        let (tx, woken) = mpsc::channel();
        let wake = Arc::new(move || {
            let _ = tx.send(());
        });
        let (settings, link) = running::connect(settings, or_service, wake)?;
        Ok((Asked { link, woken, events: VecDeque::new(), state: None }, settings))
    }

    fn config(&mut self) -> Result<(Config, Places), String> {
        self.link.send(Command::CoreSettings { request: RequestId(1) });
        let (text, numbers) = self.wait(|e| match e {
            Event::CoreSettings { settings, device_numbers, .. } => {
                Some((settings, device_numbers))
            }
            _ => None,
        })?;
        let config = Config::from_toml_tolerant(&text).map_err(|e| e.to_string())?.value;
        let places = Places::new(&config, numbers);
        Ok((config, places))
    }

    /// The devices of its settings and their ports.
    pub(super) fn places(&mut self) -> Result<Places, String> {
        self.config().map(|(_, places)| places)
    }

    /// The first event `f` takes.
    pub(super) fn wait<T>(&mut self, f: impl Fn(Event) -> Option<T>) -> Result<T, String> {
        let until = Instant::now() + ANSWER;
        loop {
            self.events.extend(self.link.take_events());
            while let Some(e) = self.events.pop_front() {
                if matches!(e, Event::CoreState { .. }) {
                    self.state = Some(e.clone());
                }
                if let Some(found) = f(e) {
                    return Ok(found);
                }
            }
            if !self.link.connected() {
                return Err("the core has ended".into());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("the core does not answer".into());
            }
            let _ = self.woken.recv_timeout(left.min(Duration::from_secs(1)));
        }
    }

    fn snapshot(&mut self) -> Result<Snapshot, String> {
        self.link.send(Command::Snapshot { request: RequestId(1) });
        self.wait(|e| match e {
            Event::Snapshot { snapshot, .. } => Some(*snapshot),
            _ => None,
        })
    }
}

fn ask(settings: &Path, or_service: bool) -> Result<Status, String> {
    let (mut core, settings) = Asked::connect(settings, or_service)?;
    let program = core.link.link_state().map(|s| s.program).unwrap_or_default();
    let (config, places) = core.config()?;
    let begun = Instant::now();
    let ports = loop {
        let ports = places.states(&core.snapshot()?);
        let opening = ports.iter().any(|p| p.state == PortState::Starting);
        if !opening || begun.elapsed() > OPENING {
            break ports;
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    core.link.send(Command::NodeState { request: RequestId(1) });
    let node = core.wait(|e| match e {
        Event::NodeState { state, .. } => Some(*state),
        _ => None,
    })?;
    let programs = if core.link.serves_programs() {
        core.link.send(Command::ProgramServers { request: RequestId(1) });
        let (kiss, agwpe) = core.wait(|e| match e {
            Event::ProgramServers { kiss, agwpe, .. } => Some((kiss, agwpe)),
            _ => None,
        })?;
        [("KISS", kiss), ("AGWPE", agwpe)].into_iter().filter_map(program_server).collect()
    } else {
        Vec::new()
    };
    if core.state.is_none() {
        core.wait(|e| matches!(e, Event::CoreState { .. }).then_some(()))?;
    }
    let Some(Event::CoreState { run, up, clients, reach, relay }) = core.state else {
        return Err("the core does not answer".into());
    };

    let paxnet = config.running_paxnet().map(|_| paxnet(node, &places));
    let ok = ports.iter().all(|p| matches!(p.state, PortState::Ready | PortState::Off))
        && programs.iter().all(|p: &ProgramServer| p.ok)
        && paxnet.as_ref().is_none_or(|p| p.running);
    let reached = |address, ok, error| Reached { address, ok, error };
    Ok(Status {
        running: true,
        ok,
        program,
        settings,
        uptime: up,
        run,
        clients,
        listen: reach
            .filter(|r| !r.listen.is_empty())
            .map(|r| reached(r.listen, r.listening, r.error)),
        relay: relay.map(|r| reached(r.url, r.online, r.error)),
        ports: ports.into_iter().filter(|p| p.kind != "node").collect(),
        programs,
        paxnet,
    })
}

/// A server for other programs; None: it is switched off.
fn program_server(
    (protocol, s): (&'static str, paxcore::ProgramServerState),
) -> Option<ProgramServer> {
    let error = if s.device_port { "a device connects to this port".into() } else { s.error };
    let server = ProgramServer {
        protocol,
        address: s.listen,
        ok: s.listening,
        error,
        connected: (s.programs.into_iter())
            .map(|p| Program { address: p.address, links: p.links })
            .collect(),
    };
    (!server.address.is_empty()).then_some(server)
}

/// The devices of the settings and the ports the core has them as.
pub(super) struct Places {
    lines: Vec<PortLine>,
    /// None: the port has the place of its device ([`Event::CoreSettings`]).
    numbers: Option<Vec<Option<PortId>>>,
}

impl Places {
    pub(super) fn new(config: &Config, numbers: Option<Vec<Option<PortId>>>) -> Places {
        Places { lines: check::ports(config), numbers }
    }

    /// The port of the device at `place` in the settings.
    pub(super) fn port(&self, place: usize) -> Option<PortId> {
        match &self.numbers {
            Some(n) => n.get(place).copied().flatten(),
            None => u32::try_from(place).ok().map(PortId),
        }
    }

    /// Each device but PaxNet, and the port the core has it as.
    pub(super) fn devices(&self) -> impl Iterator<Item = (&PortLine, Option<PortId>)> {
        let lines = self.lines.iter().enumerate().filter(|(_, l)| l.kind != "node");
        lines.map(|(place, line)| (line, self.port(place)))
    }

    /// The port of PaxNet.
    pub(super) fn node(&self) -> Option<PortId> {
        let place = self.lines.iter().position(|l| l.on && l.kind == "node")?;
        self.port(place)
    }

    /// The number users know the port by.
    pub(super) fn number(&self, port: u32) -> u32 {
        let place = (0..self.lines.len()).find(|&i| self.port(i) == Some(PortId(port)));
        place.map_or(port, |i| self.lines[i].number)
    }

    /// Each device with the state of its port, in the order of the settings.
    pub(super) fn states(&self, core: &Snapshot) -> Vec<Port> {
        let state = |(place, line): (usize, &PortLine)| {
            let port = self.port(place);
            let there = core.ports.iter().find(|p| Some(p.port) == port);
            let (state, detail) = match there {
                _ if !line.on => (PortState::Off, String::new()),
                Some(p) => {
                    let state = match p.status {
                        DeviceStatus::Ready => PortState::Ready,
                        DeviceStatus::Init => PortState::Starting,
                        DeviceStatus::Error | DeviceStatus::Inactive => PortState::Error,
                    };
                    (state, p.detail.clone())
                }
                None => (PortState::Error, "the core does not have it".to_string()),
            };
            Port {
                number: line.number,
                kind: line.kind.clone(),
                name: line.name.clone(),
                state,
                detail,
            }
        };
        self.lines.iter().enumerate().map(state).collect()
    }
}

fn net(n: NodeNet) -> &'static str {
    match n {
        NodeNet::FlexNet => "flexnet",
        NodeNet::NetRom => "netrom",
        NodeNet::Inp3 => "inp3",
        NodeNet::Local => "local",
    }
}

pub(super) fn paxnet(n: NodeState, places: &Places) -> PaxNet {
    let neighbour = |p: paxcore::NodeNeighbour| Neighbour {
        call: p.call,
        port: places.number(p.port),
        net: net(p.net),
        state: match p.state {
            NodeLinkState::Down => "down",
            NodeLinkState::Connecting => "connecting",
            NodeLinkState::Waiting => "waiting",
            NodeLinkState::Up => "up",
        },
        own_time: p.own,
        other_time: p.other,
        destinations: p.destinations,
    };
    let destination = |d: paxcore::NodeDestination| Destination {
        call: d.call,
        high: d.high,
        alias: d.alias,
        net: net(d.net),
        cost: d.cost,
        via: d.via,
    };
    let visitor = |v: paxcore::NodeVisitor| Visitor {
        call: v.call,
        port: v.port.map(|p| places.number(p)),
        since: v.since,
        to: v.to,
        connected: v.up,
    };
    PaxNet {
        running: !n.call.is_empty(),
        call: n.call,
        uptime: n.uptime,
        neighbours: n.neighbours.into_iter().map(neighbour).collect(),
        destinations: n.destinations.into_iter().map(destination).collect(),
        visitors: n.visitors.into_iter().map(visitor).collect(),
        mailbox: n.mailbox.map(|m| Mailbox {
            messages: m.messages,
            unread: m.unread,
            bytes: m.bytes,
        }),
    }
}

/// "3 d 4 h", "12 min", "40 s".
fn time(seconds: u64) -> String {
    match (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60) {
        (0, 0, 0) => format!("{seconds} s"),
        (0, 0, m) => format!("{m} min"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, h, _) => format!("{d} d {h} h"),
    }
}

impl Status {
    fn text(&self) -> String {
        let mut t = String::new();
        // (writing into a String does not fail)
        let _ = self.write(&mut t);
        t
    }

    fn write(&self, t: &mut String) -> std::fmt::Result {
        let run = match self.run {
            CoreRun::Service => "as a service",
            CoreRun::Background => "in the background",
            CoreRun::Window => "for its windows",
        };
        writeln!(t, "Paxon NT {}, running {run} for {}", self.program, time(self.uptime))?;
        writeln!(t, "{}", self.settings.display())?;
        writeln!(t, "windows and apps connected: {}", self.clients)?;
        for (what, ways) in [("listens on", &self.listen), ("relay", &self.relay)] {
            if let Some(w) = ways {
                let state = if w.ok { "ok".to_string() } else { not_working(&w.error) };
                writeln!(t, "{what} {}: {state}", w.address)?;
            }
        }
        writeln!(t, "\nports:")?;
        let width = self.ports.iter().map(|p| p.name.chars().count()).max().unwrap_or(0);
        for p in &self.ports {
            let state = match p.state {
                PortState::Ready if p.detail.is_empty() => "ready".into(),
                PortState::Ready => format!("ready, {}", p.detail),
                PortState::Starting => "starting".into(),
                PortState::Error => not_working(&p.detail),
                PortState::Off => "switched off".into(),
            };
            writeln!(t, "{:>4}  {:<width$}  {state}", p.number, p.name)?;
        }
        if !self.programs.is_empty() {
            writeln!(t, "\nservers for other programs:")?;
        }
        for p in &self.programs {
            let state = match p.connected.len() {
                _ if !p.ok => not_working(&p.error),
                0 => "ready, no program connected".into(),
                _ => {
                    let programs: Vec<String> = p.connected.iter().map(Program::text).collect();
                    format!("ready, connected: {}", programs.join(", "))
                }
            };
            writeln!(t, "  {:<5}  {}: {state}", p.protocol, p.address)?;
        }
        match &self.paxnet {
            None => writeln!(t, "\nPaxNet: not switched on"),
            Some(p) if !p.running => writeln!(t, "\nPaxNet: does not run"),
            Some(p) => p.write(t),
        }
    }
}

fn not_working(why: &str) -> String {
    if why.is_empty() { "does not work".into() } else { format!("does not work: {why}") }
}

impl PaxNet {
    fn write(&self, t: &mut String) -> std::fmt::Result {
        writeln!(t, "\nPaxNet: {}, running for {}", self.call, time(self.uptime))?;
        if let Some(m) = &self.mailbox {
            let (messages, unread, kb) = (m.messages, m.unread, m.bytes.div_ceil(1024));
            writeln!(t, "\nmailbox: {messages} messages, {unread} unread, {kb} kB")?;
        }
        writeln!(t, "\nneighbours: {}", self.neighbours.len())?;
        for n in &self.neighbours {
            let tenths =
                |v: Option<u32>| v.map_or("-".to_string(), |v| format!("{}.{} s", v / 10, v % 10));
            let times = match (n.own_time, n.other_time) {
                (None, None) => String::new(),
                (own, other) => format!(", {} / {}", tenths(own), tenths(other)),
            };
            let (call, port) = (&n.call, n.port);
            writeln!(
                t,
                "  {call:<9}  port {port:<2}  {:<7}  {}{times}, destinations: {}",
                n.net, n.state, n.destinations
            )?;
        }
        writeln!(t, "\ndestinations: {}", self.destinations.len())?;
        for d in &self.destinations {
            // (the call has its lowest SSID; as at the prompt: "DB0ABC 0-8")
            let (call, low) = d.call.split_once('-').unwrap_or((&d.call, "0"));
            let high = d.high.to_string();
            let ssids = if low == high { high } else { format!("{low}-{high}") };
            let cost = match d.net {
                "netrom" => format!("quality {}", d.cost),
                _ => format!("{}.{} s", d.cost / 10, d.cost % 10),
            };
            let alias = if d.alias.is_empty() { "" } else { "  " };
            writeln!(t, "  {call:<9}  {ssids:<5}  {cost:<11}  via {}{alias}{}", d.via, d.alias)?;
        }
        writeln!(t, "\nconnected: {}", self.visitors.len())?;
        for v in &self.visitors {
            let port = v.port.map_or("-".to_string(), |p| p.to_string());
            let to = match (v.to.as_str(), v.connected) {
                ("", _) => "at the prompt".to_string(),
                (to, true) => format!("to {to}"),
                (to, false) => format!("calls {to}"),
            };
            writeln!(t, "  {:<9}  port {port:<2}  {to}, for {}", v.call, time(v.since))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        let shown = [40, 700, 3600, 90_000, 0].map(time);
        assert_eq!(shown, ["40 s", "11 min", "1 h 0 min", "1 d 1 h", "0 s"]);
    }

    /// PaxNet as people and as programs get it.
    #[test]
    fn paxnet_is_told() {
        let mut c = Config::default();
        let kiss = config::TncSettings { port: "/dev/ttyACM0".into(), ..Default::default() };
        let node = config::NodeSettings {
            call: "DB0XYZ".into(),
            port_numbers: vec!["7 KISS:/dev/ttyACM0:0".into()],
            ..Default::default()
        };
        c.devices.push(config::Device::new(config::DeviceKind::Kiss(kiss)));
        c.devices.push(config::Device::new(config::DeviceKind::Node(node)));
        // a window has changed the devices: they have other ports than their places
        let places = Places::new(&c, Some(vec![Some(PortId(4)), Some(PortId(2))]));
        assert_eq!(places.node(), Some(PortId(2)));
        let p = paxnet(
            NodeState {
                call: "DB0XYZ".into(),
                uptime: 61,
                neighbours: vec![paxcore::NodeNeighbour {
                    port: 4,
                    call: "DB0ABC".into(),
                    state: NodeLinkState::Up,
                    own: Some(12),
                    destinations: 1,
                    ..Default::default()
                }],
                destinations: vec![paxcore::NodeDestination {
                    call: "DB0DEF-1".into(),
                    high: 8,
                    cost: 34,
                    via: "DB0ABC".into(),
                    ..Default::default()
                }],
                visitors: vec![paxcore::NodeVisitor {
                    port: Some(4),
                    call: "DL1ABC".into(),
                    since: 5,
                    ..Default::default()
                }],
                mailbox: Some(paxcore::NodeMailbox { messages: 31, unread: 4, bytes: 70_000 }),
            },
            &places,
        );
        let mut text = String::new();
        p.write(&mut text).unwrap();
        for part in [
            "PaxNet: DB0XYZ, running for 1 min\n",
            "\nmailbox: 31 messages, 4 unread, 69 kB\n",
            "  DB0ABC     port 7   flexnet  up, 1.2 s / -, destinations: 1\n",
            "  DB0DEF     1-8    3.4 s        via DB0ABC\n",
            "  DL1ABC     port 7   at the prompt, for 5 s\n",
        ] {
            assert!(text.contains(part), "{part}{text}");
        }
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["neighbours"][0]["state"], "up");
        assert_eq!(json["visitors"][0]["port"], 7);
        assert_eq!(json["mailbox"]["unread"], 4);
    }
}
