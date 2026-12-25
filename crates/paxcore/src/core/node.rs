//! The node (PaxNet) on the frame ports: hands it what happens on its links and does what it
//! asks for.
//!
//! The settings have it as a device ([`config::DeviceKind::Node`]), so it has a port of its own
//! ([`NodeLayer`]), over which the operator connects to and through it. The links of the node
//! are none of the connections: they take no channel and show nowhere but in the monitor. The
//! engine tells them from the program's own ([`ax25::Engine::set_node_calls`]); their events
//! branch off here ([`Core::node_event`]) before the connections see them.

use std::hash::{BuildHasher, Hasher};
use std::time::Duration;

use ax25::Callsign;
use config::NodeSettings;
use node::{Action, Beacon, Clock, Config, Input, LinkConfig, LinkId, Node, PortConfig, Rule, Way};

use super::transmitter::Shared;
use super::{Core, Layer, PortEntry, RX_LIMIT};
use crate::api::{DisconnectReason, LinkHandle, SavedLink};
use crate::ids::PortId;
use crate::link::{DiscLevel, LayerEvent, Monitored, NodeLayer, NodeSide, Refusal, own_calls};
use crate::port::{DeviceStatus, PortInfo};
use crate::say::Say;
use crate::text;

/// Name of the port of the node.
const NAME: &str = "PaxNet";
/// Radio ID of the port of the node.
pub const NODE_RADIO_ID: &str = "PAXNET";

/// The node and its links.
pub(super) struct NodeHost {
    node: Node,
    /// Its own port.
    port: PortId,
    settings: NodeSettings,
    links: Vec<NodeLink>,
    /// When the node wants to be polled again (ms of [`Time`]).
    next: Option<u64>,
    /// The tests play the node: its inputs go here instead.
    #[cfg(test)]
    played: Option<Vec<Input>>,
}

/// A link of the node: its number there, and where it is.
struct NodeLink {
    id: LinkId,
    port: PortId,
    link: LinkHandle,
    /// An incoming link the node has not answered yet.
    waiting: bool,
    /// The I frames the node takes at a time.
    room: usize,
    /// The room for I frames of the node it has been told last.
    told: Option<usize>,
}

impl NodeHost {
    pub(super) fn node(&self) -> &Node {
        &self.node
    }

    pub(super) fn settings(&self) -> &NodeSettings {
        &self.settings
    }

    pub(super) fn node_mut(&mut self) -> &mut Node {
        &mut self.node
    }

    fn input(&mut self, now: Clock, input: Input) {
        #[cfg(test)]
        if let Some(p) = &mut self.played {
            p.push(input);
            return;
        }
        self.node.input(now, input);
    }

    /// A port as the node names it.
    fn name_of(&self, port: PortId) -> node::Port {
        if port == self.port { node::Port::PROGRAM } else { node::Port(port.0) }
    }

    fn by_id(&self, id: LinkId) -> Option<usize> {
        self.links.iter().position(|l| l.id == id)
    }

    fn add(&mut self, id: LinkId, port: PortId, link: LinkHandle, waiting: bool) {
        self.links.push(NodeLink { id, port, link, waiting, room: RX_LIMIT, told: None });
    }
}

/// The reason as the engine had it.
fn reason(r: DisconnectReason) -> ax25::Reason {
    match r {
        DisconnectReason::Busy => ax25::Reason::Busy,
        DisconnectReason::LinkFailure => ax25::Reason::LinkFailure,
        _ => ax25::Reason::Normal,
    }
}

impl Core {
    /// The time as the node takes it.
    pub(super) fn clock(&self) -> Clock {
        Clock { ms: self.time().ms, wall: self.now.wall }
    }

    /// Adds the node with its port `no`. If it runs there already it goes on with the new
    /// settings, and its visitors stay.
    pub(super) fn add_node(&mut self, no: PortId, settings: NodeSettings, saved: Vec<SavedLink>) {
        // (the node keeps no links)
        for s in &saved {
            self.drop_saved(s);
        }
        match &mut self.node {
            Some(h) if h.port == no => h.settings = settings,
            // there is only one
            Some(_) => return self.port_status(no, DeviceStatus::Error, String::new(), None),
            None => {
                let generation = self.new_generation(no);
                self.ports.push(PortEntry {
                    no,
                    generation,
                    running: true,
                    lost: false,
                    signal: None,
                    info: Some(PortInfo {
                        name: NAME.into(),
                        id: NODE_RADIO_ID.into(),
                        ready_text: String::new(),
                    }),
                    opening: None,
                    waiting: None,
                    layer: Layer::Node(NodeLayer::default()),
                });
                self.node = Some(NodeHost {
                    // (std takes the keys of its hashes from the system's random numbers)
                    node: Node::new(
                        Config::default(),
                        std::hash::RandomState::new().build_hasher().finish(),
                    ),
                    port: no,
                    settings,
                    links: Vec::new(),
                    next: None,
                    #[cfg(test)]
                    played: None,
                });
            }
        }
        self.refresh_node();
        self.node_status();
    }

    /// The state of the node's port: without a callsign of its own it does not work, and a line
    /// of its settings that means nothing is named.
    fn node_status(&mut self) {
        let Some(h) = &self.node else { return };
        let (no, works) = (h.port, !h.node.config().calls.is_empty());
        let info = self.port_index(no).and_then(|i| self.ports[i].info.clone());
        if works {
            let s = &h.settings;
            let beacon = |l: &&String| Beacon::parse(&text::encode(l)).is_none();
            let rule = |l: &&String| Rule::parse(l).is_none();
            let link = |l: &&String| LinkConfig::parse(l).is_none();
            let way = |l: &&String| Way::parse(l).is_none();
            let shared = |l: &&String| Shared::parse(l).is_none();
            let lines = s.beacons.iter().filter(beacon).chain(s.blocked.iter().filter(rule));
            let lines = lines.chain(s.links.iter().filter(link));
            let lines = lines.chain(s.search.iter().filter(way));
            let mut lines = lines.chain(s.shared.iter().filter(shared));
            let bad = lines.find(|l| !l.trim().is_empty()).cloned();
            let text = bad.map(|l| self.ext.say(&Say::NodeBadLine(l))).unwrap_or_default();
            self.port_status(no, DeviceStatus::Ready, text, info);
        } else {
            let text = self.ext.say(&Say::NoNodeCall);
            self.port_status(no, DeviceStatus::Error, text, info);
        }
    }

    /// The port `no` has gone: if it was the node's, the node goes too, with its links.
    pub(super) fn node_gone(&mut self, no: PortId) {
        let Some(h) = self.node.take_if(|h| h.port == no) else { return };
        for l in h.links {
            if let Some(p) = self.node_port(l.port) {
                if l.waiting {
                    p.refuse(l.link, Refusal::Busy, false, &[]);
                } else {
                    p.disconnect(l.link, DiscLevel::Kill);
                }
            }
        }
        self.set_transmitters(&[]);
        self.node_dama();
        self.node_only();
        self.node_calls();
        for f in self.ports.iter_mut().filter_map(|p| p.frame()) {
            f.engine.clear_compression();
        }
    }

    /// The settings of the node with what the core knows besides: its frame ports, the calls of
    /// the program.
    fn node_config(&self, s: &NodeSettings) -> Config {
        let own = own_calls(&self.settings.my_calls);
        let own: Vec<Callsign> = own.iter().filter_map(|c| Callsign::parse(c)).collect();
        let calls = s.calls().into_iter().map(Callsign::from);
        let port = |p: &PortEntry| {
            let info = p.info.as_ref().filter(|i| !i.is_in(&s.ports_off))?;
            matches!(p.layer, Layer::Frame(_)).then(|| PortConfig {
                port: node::Port(p.no.0),
                number: self.device_number(p.no),
                name: info.name.clone(),
                users: !info.is_in(&s.closed_ports),
                find: info.is_in(&s.find_ports),
                netrom: info.is_in(&s.netrom_ports),
            })
        };
        let mut ports: Vec<PortConfig> = self.ports.iter().filter_map(port).collect();
        ports.sort_by_key(|p| p.number);
        Config {
            calls: calls.filter(|c| !own.contains(c)).collect(),
            version: self.settings.version.clone(),
            own,
            ports,
            timeout: s.timeout,
            connects: s.connects,
            blocked: s.blocked.iter().filter_map(|l| Rule::parse(l)).collect(),
            beacons: s.beacons.iter().filter_map(|l| Beacon::parse(&text::encode(l))).collect(),
            greeting: text::encode(&s.greeting),
            info: text::encode(&s.info),
            news: text::encode(&s.news),
            help: text::encode(&s.help),
            links: s.links.iter().filter_map(|l| LinkConfig::parse(l)).collect(),
            horizon: s.horizon,
            alias: s.alias.clone(),
            program: format!("{NAME}{}", self.settings.version.rsplit('.').next().unwrap_or("")),
            nodes_minutes: s.nodes_minutes,
            search: s.search.iter().filter_map(|l| Way::parse(l)).collect(),
            sysop_password: text::encode(s.sysop().unwrap_or_default()),
        }
    }

    /// What the node works with may have changed: its settings, those of the program, the ports.
    pub(super) fn refresh_node(&mut self) {
        let Some(h) = &self.node else { return };
        let config = self.node_config(&h.settings);
        let shared = h.settings.shared.clone();
        self.set_transmitters(&shared);
        self.node_dama();
        self.node_only();
        let Some(h) = &self.node else { return };
        let before = h.node.config();
        if config == *before {
            return;
        }
        let turned = config.calls.is_empty() != before.calls.is_empty();
        if let Some(h) = &mut self.node {
            h.node.set_config(config);
        }
        self.node_calls();
        if turned {
            self.node_status();
        }
    }

    /// The ports on which the node is DAMA master.
    fn node_dama(&mut self) {
        let s = self.node.as_ref().filter(|h| !h.settings.calls().is_empty());
        let s = s.map(|h| &h.settings);
        for p in &mut self.ports {
            let on = s
                .zip(p.info.as_ref())
                .is_some_and(|(s, i)| i.is_in(&s.dama_ports) && !i.is_in(&s.ports_off));
            if let Layer::Frame(f) = &mut p.layer
                && f.engine.is_dama_master() != on
            {
                f.engine.set_dama_master(on);
            }
        }
    }

    /// The ports that are for the node alone: the program's calls do not count there.
    fn node_only(&mut self) {
        let s = self.node.as_ref().map(|h| &h.settings).filter(|s| !s.calls().is_empty());
        for p in &mut self.ports {
            let on = s.zip(p.info.as_ref()).is_some_and(|(s, i)| i.is_node_only(s));
            if let Layer::Frame(f) = &mut p.layer {
                f.set_node_only(on, &self.settings);
            }
        }
    }

    /// The ports the node works on learn its calls.
    fn node_calls(&mut self) {
        let none = Config::default();
        let c = self.node.as_ref().map_or(&none, |h| h.node.config());
        for p in &mut self.ports {
            let on = c.ports.iter().any(|q| q.port.0 == p.no.0);
            match &mut p.layer {
                Layer::Frame(f) => f.engine.set_node_calls(if on { &c.calls } else { &[] }),
                Layer::Node(n) => n.set_calls(&c.calls),
                Layer::Device(_) => {}
            }
        }
    }

    /// The running port `no`, if the node can work there.
    fn node_port(&mut self, no: PortId) -> Option<&mut dyn NodeSide> {
        self.ports.iter_mut().find(|p| p.no == no && p.running).and_then(|p| p.node_side())
    }

    /// Takes the events of port `port` that are the node's; the others come back.
    pub(super) fn node_event(&mut self, port: PortId, e: LayerEvent) -> Option<LayerEvent> {
        let now = self.clock();
        let Some(h) = &mut self.node else {
            // the node has gone since
            if let LayerEvent::NodeIncoming { link, .. } = e {
                if let Some(p) = self.node_port(port) {
                    p.refuse(link, Refusal::Busy, false, &[]);
                }
                return None;
            }
            return Some(e);
        };
        let on = h.name_of(port);
        let known =
            |link: &LinkHandle| h.links.iter().position(|l| l.port == port && l.link == *link);
        let (i, link) = match &e {
            LayerEvent::NodeIncoming { .. } | LayerEvent::NodeDigipeat(_) => (0, None),
            LayerEvent::Monitor(Monitored::Frame { frame, sent }) => {
                let frame = frame.clone();
                h.input(
                    now,
                    match sent {
                        true => Input::Sent { port: on, frame },
                        false => Input::Heard { port: on, frame },
                    },
                );
                return Some(e);
            }
            LayerEvent::Data { link, .. }
            | LayerEvent::Connected { link }
            | LayerEvent::Disconnected { link, .. }
            | LayerEvent::Incoming { link, .. }
            | LayerEvent::FrameReject { link, .. } => match known(link) {
                Some(i) => (i, Some(h.links[i].id)),
                None => return Some(e),
            },
            _ => return Some(e),
        };
        let input = match (e, link) {
            (LayerEvent::NodeIncoming { link: handle, my, peer, via }, _) => {
                let link = h.node.new_link();
                h.add(link, port, handle, true);
                Input::Incoming { link, port: on, my, peer, via }
            }
            (LayerEvent::NodeDigipeat(frame), _) => Input::Digipeat { port: on, frame },
            (LayerEvent::Data { pid, data, .. }, Some(link)) => Input::Data { link, pid, data },
            (LayerEvent::Connected { .. }, Some(link)) => Input::Up { link },
            (LayerEvent::Disconnected { reason: r, .. }, Some(link)) => {
                h.links.remove(i);
                Input::Down { link, reason: reason(r) }
            }
            // the engine reports a link set up again as a connect with `reset`
            (LayerEvent::Incoming { .. }, Some(link)) => Input::Reset { link },
            // the frame reject itself; what comes of it follows
            _ => return None,
        };
        h.input(now, input);
        None
    }

    /// The links of the node on port `port` have gone without an event.
    pub(super) fn node_port_gone(&mut self, port: PortId) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        while let Some(i) = h.links.iter().position(|l| l.port == port) {
            let link = h.links.remove(i).id;
            h.input(now, Input::Down { link, reason: ax25::Reason::LinkFailure });
        }
    }

    /// In a round of port `pi`: the I frames the node takes from its links.
    pub(super) fn node_rooms(&mut self, pi: usize) {
        let Core { ports, node: Some(h), .. } = self else { return };
        let p = &mut ports[pi];
        let no = p.no;
        if let Some(side) = p.node_side() {
            for l in h.links.iter().filter(|l| l.port == no) {
                side.set_room(l.link, l.room);
            }
        }
    }

    /// Lets the node work. Returns whether it had something for the ports.
    pub(super) fn run_node(&mut self) -> bool {
        let now = self.clock();
        let mut any = false;
        // what the inputs since have led to; it counts for the room
        let early = self.node.as_mut().map(|h| h.node.take_actions());
        for a in early.into_iter().flatten() {
            any = true;
            self.node_action(a);
        }
        let Core { ports, node: Some(h), .. } = self else { return false };
        // the room of its links for I frames, where it has changed
        let mut rooms = Vec::new();
        for l in &mut h.links {
            let p = ports.iter_mut().find(|p| p.no == l.port && p.running);
            let free = p.and_then(|p| p.node_side()).and_then(|p| p.free(l.link));
            let Some(frames) = free.filter(|_| !l.waiting) else { continue };
            if l.told.replace(frames) != Some(frames) {
                rooms.push(Input::Room { link: l.id, frames });
            }
        }
        for r in rooms {
            h.input(now, r);
        }
        h.next = h.node.poll(now);
        let actions = h.node.take_actions();
        any |= !actions.is_empty();
        for a in actions {
            self.node_action(a);
        }
        any
    }

    /// The node had something for the ports in every round: it goes on at once, after what has
    /// come in meanwhile.
    pub(super) fn node_again(&mut self) {
        let now = self.clock();
        if let Some(h) = &mut self.node {
            h.next = Some(now.ms);
        }
    }

    /// The time until the node wants to be polled.
    pub(super) fn node_timer(&self, now: crate::link::Time) -> Option<Duration> {
        let next = self.node.as_ref()?.next?;
        Some(Duration::from_millis(next.saturating_sub(now.ms)))
    }

    fn node_action(&mut self, a: Action) {
        let now = self.clock();
        match a {
            Action::Connect { link, port, my, peer, via } => {
                let Some(h) = &self.node else { return };
                let port = if port == node::Port::PROGRAM { h.port } else { PortId(port.0) };
                let result = match self.node_port(port) {
                    Some(p) => p.connect_as(my, peer, via).map_err(reason),
                    None => Err(ax25::Reason::LinkFailure),
                };
                let Some(h) = &mut self.node else { return };
                match result {
                    Ok(handle) => h.add(link, port, handle, false),
                    Err(reason) => h.input(now, Input::Down { link, reason }),
                }
            }
            Action::Accept { link } => self.node_link(link, |f, l| {
                f.accept(l.link, false);
                l.waiting = false;
            }),
            Action::Refuse { link } => self.node_refuse(link),
            Action::Send { link, pid, data } => self.node_link(link, |p, l| {
                p.send_info(l.link, pid, data);
                // the node hears of the room it has now in any case
                l.told = None;
            }),
            Action::SetRoom { link, frames } => self.node_link(link, |_, l| l.room = frames),
            Action::Disconnect { link, after_data } => {
                let h = self.node.as_ref();
                if h.is_some_and(|h| h.by_id(link).is_some_and(|i| h.links[i].waiting)) {
                    self.node_refuse(link);
                    if let Some(h) = &mut self.node {
                        h.input(now, Input::Down { link, reason: ax25::Reason::Normal });
                    }
                    return;
                }
                let level = if after_data { DiscLevel::End } else { DiscLevel::Cancel };
                self.node_link(link, |f, l| {
                    f.disconnect(l.link, level);
                });
            }
            Action::Compression { port, calls } => {
                let p = self.ports.iter_mut().find(|p| p.no.0 == port.0);
                if let Some(f) = p.and_then(|p| p.frame()) {
                    f.engine.set_compression(&calls);
                }
            }
            Action::Login { port, peer, right } => {
                let port = match port.0 {
                    p if port == node::Port::NETROM || port == node::Port::PROGRAM => {
                        if p == node::Port::NETROM.0 { "NET/ROM".into() } else { "-".into() }
                    }
                    p => self.device_number(PortId(p)).to_string(),
                };
                self.ext.sysop_login(&port, &peer.to_string(), right);
            }
            Action::SendFrame { port, frame } => {
                if let Some(p) = self.node_port(PortId(port.0)) {
                    p.send_frame(frame);
                }
            }
        }
    }

    /// Calls `f` with a link of the node and its port, if it is still there.
    fn node_link(&mut self, id: LinkId, f: impl FnOnce(&mut dyn NodeSide, &mut NodeLink)) {
        let Core { ports, node: Some(h), .. } = self else { return };
        let Some(i) = h.by_id(id) else { return };
        let l = &mut h.links[i];
        let port = ports.iter_mut().find(|p| p.no == l.port).and_then(|p| p.node_side());
        if let Some(port) = port {
            f(port, l);
        }
    }

    fn node_refuse(&mut self, link: LinkId) {
        self.node_link(link, |p, l| p.refuse(l.link, Refusal::Busy, false, &[]));
        if let Some(h) = &mut self.node
            && let Some(i) = h.by_id(link)
        {
            h.links.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ax25::{Callsign, Control, Digi, Frame, PID_TEXT, Unnumbered};
    use node::Port;

    use super::*;
    use crate::link::TX_LIMIT;
    use crate::testing::{CON1, TestCore, TestNet, ch};
    use crate::{Command, Event, LoopbackPort, LoopbackSwitch, MyCall, OutputKind, Settings};

    const SEC: Duration = Duration::from_secs(1);

    fn call(s: &str) -> Callsign {
        Callsign::parse(s).unwrap()
    }

    fn core(net: &TestNet, call: &str) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[0])];
        net.core(Settings { my_calls, ..Settings::default() }, Arc::new(crate::NoExtensions))
    }

    /// The port of the node.
    const NODE: PortId = PortId(9);

    fn add_node(core: &TestCore, settings: NodeSettings) {
        let device = config::DeviceKind::Node(settings);
        core.send(Command::AddPort { port: NODE, device, saved: Vec::new() });
    }

    fn settings(call: &str) -> NodeSettings {
        NodeSettings { call: call.into(), ..NodeSettings::default() }
    }

    fn connect(core: &TestCore, port: PortId, my_call: &str, path: &str) {
        core.send(Command::Connect {
            request: crate::RequestId(1),
            port,
            radio: None,
            my_call: my_call.into(),
            path: path.into(),
            channel: None,
        });
    }

    /// The caller on port 1 of the core with the node, the destination on port 2.
    struct Line {
        net: TestNet,
        caller: TestCore,
        node: TestCore,
        dest: TestCore,
        to_dest: LoopbackSwitch,
    }

    impl Line {
        fn new() -> Line {
            let net = TestNet::new();
            let (caller, node, dest) =
                (core(&net, "DG1FAZ"), core(&net, "DL1OWN"), core(&net, "DB0TST"));
            add_node(&node, settings("DB0NOD"));
            let (a, near, _) = LoopbackPort::pair("a", "near");
            let (far, b, to_dest) = LoopbackPort::pair("far", "b");
            for (core, no, port) in
                [(&caller, 1, a), (&node, 1, near), (&node, 2, far), (&dest, 1, b)]
            {
                core.send(core.devices().add_port(
                    PortId(no),
                    Box::new(port),
                    ax25::Params::default(),
                    Vec::new(),
                ));
            }
            net.settle();
            Line { net, caller, node, dest, to_dest }
        }

        /// The test plays the node from now on.
        fn play(&self) {
            self.node.with_core(|c| c.node.as_mut().unwrap().played = Some(Vec::new()));
        }

        /// What the node has been told in the next second, but for frames heard and room.
        fn told(&self) -> Vec<Input> {
            self.net.advance(SEC);
            let all = self
                .node
                .with_core(|c| std::mem::take(c.node.as_mut().unwrap().played.as_mut().unwrap()));
            all.into_iter()
                .filter(|i| {
                    !matches!(i, Input::Heard { .. } | Input::Sent { .. } | Input::Room { .. })
                })
                .collect()
        }

        fn act(&self, a: Action) {
            self.node.with_core(|c| c.node_action(a));
        }

        fn new_link(&self) -> LinkId {
            self.node.with_core(|c| c.node.as_mut().unwrap().node.new_link())
        }

        fn connect(&self, path: &str) {
            connect(&self.caller, PortId(1), "DG1FAZ", path);
        }
    }

    fn received(events: &[Event]) -> String {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Output { kind: OutputKind::Received, text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    fn no_links(core: &TestCore) -> bool {
        core.with_core(|c| c.node.as_ref().unwrap().links.is_empty())
    }

    /// UI frames for both ports of the node at the same time: when they come out (ms).
    fn sent_together(line: &Line) -> Vec<(u32, u128)> {
        let start = line.net.elapsed();
        let frame = |to| {
            let control = Control::U(Unnumbered::Ui);
            let info = vec![b'x'; 150];
            let (src, dest) = (call("DB0NOD"), call(to));
            Frame { src, dest, control, v2: true, cmd: true, info, ..Frame::default() }.encode()
        };
        for _ in 0..2 {
            for (port, to) in [(1, "ONE"), (2, "TWO")] {
                line.act(Action::SendFrame { port: Port(port), frame: frame(to) });
            }
        }
        let mut out = Vec::new();
        for _ in 0..100 {
            line.net.advance(Duration::from_millis(100));
            for (n, core) in [(1, &line.caller), (2, &line.dest)] {
                let heard = |e: &Event| {
                    matches!(e, Event::Output { channel: crate::Console::Monitor, text, .. }
                        if text.contains("xxx"))
                };
                if core.take_events().iter().any(heard) {
                    out.push((n, (line.net.elapsed() - start).as_millis()));
                }
            }
        }
        out
    }

    #[test]
    fn ports_on_one_transmitter_take_turns() {
        let line = Line::new();
        let each = |all: &[(u32, u128)], n| all.iter().find(|s| s.0 == n).unwrap().1;
        let apart = sent_together(&line);
        assert_eq!(each(&apart, 1), each(&apart, 2), "{apart:?}");

        add_node(&line.node, NodeSettings { shared: vec!["1 2".into()], ..settings("DB0NOD") });
        line.net.settle();
        let turns = sent_together(&line);
        // two frames of 166 bytes at 1200 baud
        assert!(each(&turns, 2) >= each(&turns, 1) + 2200, "{turns:?}");
        assert!(each(&turns, 2) < 5000, "{turns:?}");
    }

    /// A frame of the node on a port, `len` bytes of text long.
    fn beacon(port: u32, len: usize) -> Action {
        let f = Frame {
            src: call("DB0NOD"),
            dest: call("QST"),
            control: ax25::Unnumbered::Ui.into(),
            v2: true,
            cmd: true,
            pid: PID_TEXT,
            info: vec![b'x'; len],
            ..Frame::default()
        };
        Action::SendFrame { port: Port(port), frame: f.encode() }
    }

    #[test]
    fn a_port_does_not_keep_the_transmitter() {
        let line = Line::new();
        add_node(&line.node, NodeSettings { shared: vec!["1 2".into()], ..settings("DB0NOD") });
        line.net.settle();
        // port 1 has more than there is time for: a frame of 1.4 s every second
        let mut came = None;
        for n in 0..300 {
            if n % 10 == 0 {
                line.act(beacon(1, 150));
            }
            if n == 5 {
                line.act(beacon(2, 150));
            }
            line.net.advance(Duration::from_millis(100));
            let shown = |e: &Event| matches!(e, Event::Output { text, .. } if text.contains("xxx"));
            if line.dest.take_events().iter().any(shown) {
                came.get_or_insert(n);
            }
        }
        assert!(came.is_some_and(|n| n < 50), "{came:?}");
    }

    #[test]
    fn a_port_that_ends_does_not_wait_for_its_turn() {
        for whole in [false, true] {
            let line = Line::new();
            let shared = vec!["1 2".into()];
            add_node(&line.node, NodeSettings { shared, ..settings("DB0NOD") });
            line.net.settle();
            line.connect("DB0NOD");
            line.net.advance(SEC * 20);
            let connected = |e: &Event| matches!(e, Event::Connected { .. });
            assert!(line.caller.take_events().iter().any(connected));
            line.act(beacon(2, 250));
            line.net.advance(Duration::from_millis(100));
            line.node.send(match whole {
                true => Command::Shutdown { keep_links: false },
                false => Command::RemovePort { port: PortId(1) },
            });
            line.net.advance(SEC * 5);
            let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
            assert!(line.caller.take_events().iter().any(ended), "{whole}");
        }
    }

    #[test]
    fn header_compression_goes_with_the_node() {
        let line = Line::new();
        line.act(Action::Compression { port: Port(2), calls: vec![call("DB0TST")] });
        let known = |line: &Line| {
            line.node.with_core(|c| {
                let mut all = c.ports.iter_mut().filter_map(|p| p.frame());
                all.any(|f| f.engine.compression().is_some())
            })
        };
        assert!(known(&line));
        line.node.send(Command::RemovePort { port: NODE });
        line.net.settle();
        assert!(!known(&line));
    }

    #[test]
    fn a_dama_port_marks_its_frames() {
        let line = Line::new();
        let dama_ports = vec!["LOOPnear".into()];
        add_node(&line.node, NodeSettings { dama_ports, ..settings("DB0NOD") });
        line.net.settle();
        let masters = |line: &Line| {
            line.node.with_core(|c| {
                let all = c.ports.iter_mut().filter_map(|p| p.frame());
                all.map(|f| f.engine.is_dama_master()).collect::<Vec<_>>()
            })
        };
        assert_eq!(masters(&line), [true, false]);
        line.connect("DB0NOD");
        line.net.advance(SEC * 10);
        assert!(received(&line.caller.take_events()).contains("PaxNet V"));
        assert!(line.caller.with_core(|c| c.ports[0].frame().unwrap().engine.dama()));
        line.node.send(Command::RemovePort { port: NODE });
        line.net.settle();
        assert_eq!(masters(&line), [false, false]);
    }

    /// Three nodes in a row, each a core of its own, with a station at each end.
    #[test]
    fn nodes_reach_each_other_over_flexnet() {
        for nets in ["", "NETROM", "INP3"] {
            let net = TestNet::new();
            let names = ["DB0AAA", "DB0BBB", "DB0CCC"];
            let cores: Vec<TestCore> =
                ["DG1FAZ", "DL1AAA", "DL1BBB", "DL1CCC", "DB0TST"].map(|c| core(&net, c)).into();
            // the port of each core that leads on is 1, the one back 2
            for i in 0..4 {
                let (a, b, _) = LoopbackPort::pair(&format!("a{i}"), &format!("b{i}"));
                for (core, no, port) in [(&cores[i], 1, a), (&cores[i + 1], 2, b)] {
                    core.send(core.devices().add_port(
                        PortId(no),
                        Box::new(port),
                        ax25::Params::default(),
                        Vec::new(),
                    ));
                }
            }
            for (i, name) in names.iter().enumerate() {
                let mut links = Vec::new();
                if let Some(n) = names.get(i + 1) {
                    links.push(format!("1 {n} {nets}"));
                }
                if i > 0 {
                    links.push(format!("2 {} {nets}", names[i - 1]));
                }
                let alias = if nets.is_empty() { String::new() } else { format!("N{}", i + 1) };
                let nodes_minutes = 5;
                let s = NodeSettings { links, alias, nodes_minutes, ..settings(name) };
                add_node(&cores[i + 1], s);
            }
            net.advance(SEC * 60 * 30);
            for c in &cores {
                c.take_events();
            }
            // a connect straight through needs FlexNet; NET/ROM leads from prompt to prompt
            let caller = &cores[0];
            let line = |text: &str, wait: u32| {
                caller.send(Command::SendText { channel: CON1, text: text.into() });
                net.advance(SEC * wait);
                received(&caller.take_events())
            };
            connect(caller, PortId(1), "DG1FAZ", "DB0AAA");
            net.advance(SEC * 10);
            assert!(received(&caller.take_events()).contains("- DB0AAA"));
            let a = line("c db0ccc\r", 30);
            assert!(a.contains("*** connected to DB0CCC") && a.contains("- DB0CCC"), "{nets}: {a}");
            let a = line("c 1:db0tst\r", 30);
            assert!(a.contains("*** connected to DB0TST"), "{nets}: {a}");
            line("hello\r", 30);
            assert!(received(&cores[4].take_events()).contains("hello"));
            cores[4].send(Command::SendText { channel: CON1, text: "answer\r".repeat(300) });
            let mut a = String::new();
            // (the core holds what nobody reads)
            for _ in 0..60 {
                net.advance(SEC * 5);
                a += &received(&caller.take_events());
            }
            assert_eq!(a.matches("answer").count(), 300, "{nets}");

            // what a window sees, and may do
            let first = &cores[1];
            let state = || {
                first.send(Command::NodeState { request: crate::RequestId(1) });
                net.settle();
                let state = first.take_events().into_iter().find_map(|e| match e {
                    Event::NodeState { state, .. } => Some(*state),
                    _ => None,
                });
                state.unwrap()
            };
            let s = state();
            assert_eq!(s.call, "DB0AAA");
            assert!(s.uptime > 1800 && !s.neighbours.is_empty(), "{s:?}");
            assert!(s.neighbours.iter().all(|n| (n.port, n.call.as_str()) == (1, "DB0BBB")));
            assert!(s.neighbours.iter().any(|n| n.state == crate::NodeLinkState::Up), "{s:?}");
            assert!(s.destinations.iter().any(|d| d.call == "DB0CCC" && d.via == "DB0BBB"));
            let [v] = &s.visitors[..] else { panic!("{s:?}") };
            assert_eq!((v.call.as_str(), v.port, v.up), ("DG1FAZ", Some(2), true));
            // (at the far node of NET/ROM he comes in over a circuit, whose number is another)
            cores[3].send(Command::NodeState { request: crate::RequestId(1) });
            net.settle();
            let far = cores[3].take_events().into_iter().find_map(|e| match e {
                Event::NodeState { state, .. } => state.visitors.first().map(|v| v.link),
                _ => None,
            });
            let far = far.unwrap();
            assert!(far < 1 << 53);
            cores[3].send(Command::NodeDisconnect { link: far });
            net.advance(SEC * 60);
            let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
            assert!(cores[4].take_events().iter().any(ended), "{nets}");
            // (without a delay on the way it is up again at once)
            first.send(Command::NodeReconnect { port: 1, call: "DB0BBB".into() });
            net.settle();
            assert!(state().neighbours.iter().any(|n| n.state == crate::NodeLinkState::Up));
        }
    }

    #[test]
    fn a_station_nobody_has_heard_is_not_reached() {
        let line = Line::new();
        line.connect("DB0XXX DB0NOD");
        line.net.advance(SEC);
        let ev = line.caller.take_events();
        let busy =
            |e: &Event| matches!(e, Event::Disconnected { reason: DisconnectReason::Busy, .. });
        assert!(ev.iter().any(busy), "{ev:?}");
        assert!(no_links(&line.node));
    }

    #[test]
    fn without_a_node_nothing_answers() {
        let line = Line::new();
        line.node.send(Command::RemovePort { port: NODE });
        line.connect("DB0NOD");
        line.net.advance(SEC);
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(!line.caller.take_events().iter().any(ended));
    }

    #[test]
    fn a_connect_passes_the_node_to_another_port() {
        let line = Line::new();
        line.play();
        line.connect("DB0TST DB0NOD");
        let told = line.told();
        let [Input::Incoming { link: near, port: Port(1), my, peer, via }] = &told[..] else {
            panic!("{told:?}");
        };
        assert_eq!((*my, *peer), (call("DB0TST"), call("DG1FAZ")));
        assert_eq!(via[..], [Digi { call: call("DB0NOD"), repeated: true }]);

        let far = line.new_link();
        let (my, peer, via) = (*peer, *my, via.clone());
        line.act(Action::Connect { link: far, port: Port(2), my, peer, via });
        // (the greeting of the destination follows)
        assert_eq!(line.told()[0], Input::Up { link: far });
        let connected = |e: &Event| matches!(e, Event::Connected { .. });
        assert!(line.dest.take_events().iter().any(connected));
        assert!(!line.caller.take_events().iter().any(connected), "only after the node's answer");
        line.act(Action::Accept { link: *near });
        line.told();
        assert!(line.caller.take_events().iter().any(connected));

        // data both ways, none of it on a channel of the core in between
        line.caller.send(Command::SendText { channel: CON1, text: "hello\r".into() });
        let told = line.told();
        let mut got = Vec::new();
        for i in told {
            let Input::Data { link, pid: PID_TEXT, data } = i else { panic!("{i:?}") };
            assert_eq!(link, *near);
            got.extend_from_slice(&data);
        }
        assert!(got.ends_with(b"hello\r"));
        line.act(Action::Send { link: far, pid: PID_TEXT, data: got });
        line.told();
        assert!(received(&line.dest.take_events()).contains("hello"));
        let ev = line.node.take_events();
        assert!(!ev.iter().any(|e| matches!(e, Event::Connected { .. } | Event::Output { .. }
            if !matches!(e, Event::Output { channel: crate::Console::Monitor, .. }))));

        // the end of one half is told, the other ends when the node says so
        line.act(Action::Disconnect { link: far, after_data: true });
        let down = Input::Down { link: far, reason: ax25::Reason::Normal };
        assert_eq!(line.told(), [down]);
        line.act(Action::Disconnect { link: *near, after_data: true });
        line.told();
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(line.caller.take_events().iter().any(ended));
        assert!(line.node.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
    }

    #[test]
    fn a_link_that_cannot_be_set_up_goes_down() {
        let line = Line::new();
        line.play();
        let connect = |port| {
            let link = line.new_link();
            let (my, peer) = (call("DG1FAZ"), call("DB0TST"));
            line.act(Action::Connect { link, port: Port(port), my, peer, via: Vec::new() });
            link
        };
        let link = connect(7);
        let failed = |link| Input::Down { link, reason: ax25::Reason::LinkFailure };
        assert_eq!(line.told(), [failed(link)], "no such port");
        line.to_dest.set_down(true);
        let first = connect(2);
        let second = connect(2);
        let busy = Input::Down { link: second, reason: ax25::Reason::Busy };
        assert_eq!(line.told(), [busy], "the same calls twice");
        // the port goes with the link
        line.node.send(Command::RemovePort { port: PortId(2) });
        let told = line.told();
        assert!(matches!(told[..], [Input::Down { link, .. }] if link == first), "{told:?}");
    }

    #[test]
    fn the_room_of_a_link() {
        let line = Line::new();
        line.play();
        let link = line.new_link();
        let (my, peer) = (call("DG1FAZ"), call("DB0TST"));
        line.act(Action::Connect { link, port: Port(2), my, peer, via: Vec::new() });
        assert_eq!(line.told()[0], Input::Up { link });
        line.to_dest.set_down(true);
        for _ in 0..TX_LIMIT {
            line.act(Action::Send { link, pid: 0xCF, data: vec![1] });
        }
        line.net.settle();
        let rooms = |line: &Line| -> Vec<usize> {
            let all = line
                .node
                .with_core(|c| std::mem::take(c.node.as_mut().unwrap().played.as_mut().unwrap()));
            let room = |i| match i {
                Input::Room { frames, .. } => Some(frames),
                _ => None,
            };
            all.into_iter().filter_map(room).collect()
        };
        assert_eq!(rooms(&line), [0]);
        line.to_dest.set_down(false);
        line.net.advance(SEC * 60);
        assert_eq!(rooms(&line).last(), Some(&TX_LIMIT));
    }

    #[test]
    fn a_frame_to_repeat_on_another_port() {
        let line = Line::new();
        line.play();
        let mut ui = Frame {
            src: call("DG1FAZ"),
            dest: call("QST"),
            via: vec![Digi { call: call("DB0NOD"), repeated: false }],
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            pid: 0xCF,
            info: b"nodes".to_vec(),
            ..Frame::default()
        };
        line.caller.with_core(|c| c.node_port(PortId(1)).unwrap().send_frame(ui.encode()));
        let told = line.told();
        let [Input::Digipeat { port: Port(1), frame }] = &told[..] else { panic!("{told:?}") };
        ui.via[0].repeated = true;
        assert_eq!(*frame, ui.encode());

        add_node(&line.dest, settings("DB0ZZZ"));
        line.net.settle();
        line.dest.with_core(|c| c.node.as_mut().unwrap().played = Some(Vec::new()));
        line.act(Action::SendFrame { port: Port(2), frame: frame.clone() });
        line.told();
        let heard = line.dest.with_core(|c| c.node.as_mut().unwrap().played.take().unwrap());
        assert_eq!(heard, [Input::Heard { port: Port(1), frame: ui }]);
    }

    /// Three programs in a row: the first is connected to the node of the second.
    fn at_the_prompt() -> Line {
        let line = Line::new();
        // the destination is heard on its port
        let ui = Frame {
            src: call("DB0TST"),
            dest: call("QST"),
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            pid: PID_TEXT,
            ..Frame::default()
        };
        line.dest.with_core(|c| c.node_port(PortId(1)).unwrap().send_frame(ui.encode()));
        line.net.advance(SEC);
        line.connect("DB0NOD");
        line.net.advance(SEC * 2);
        line
    }

    fn typed(line: &Line, core: &TestCore, text: &str) -> String {
        core.send(Command::SendText { channel: CON1, text: text.into() });
        line.net.advance(SEC * 3);
        received(&core.take_events())
    }

    /// What `core` receives in the next minutes.
    fn taken(line: &Line, core: &TestCore) -> String {
        let mut got = String::new();
        for _ in 0..300 {
            line.net.advance(SEC);
            got += &received(&core.take_events());
        }
        got
    }

    #[test]
    fn a_visitor_of_the_node() {
        let line = at_the_prompt();
        let hello = received(&line.caller.take_events());
        let version = env!("CARGO_PKG_VERSION");
        assert!(hello.contains(&format!("PaxNet V{version} - DB0NOD")), "{hello}");
        assert!(typed(&line, &line.caller, "mh\n").contains("   2 DB0TST"));
        let parms = typed(&line, &line.caller, "p\n");
        assert!(
            parms.contains("   1 Loopback near") && parms.contains("   2 Loopback far"),
            "{parms}"
        );

        // onwards, the destination sees the visitor and the node
        assert!(typed(&line, &line.caller, "c db0tst\n").contains("*** connected to DB0TST"));
        let path = line.dest.take_events().into_iter().find_map(|e| match e {
            Event::Channel { info } if !info.call.is_empty() => Some((info.call, info.digis)),
            _ => None,
        });
        assert_eq!(path, Some(("DG1FAZ".into(), "DB0NOD".into())));
        typed(&line, &line.caller, "hello\n");
        assert!(received(&line.dest.take_events()).contains("hello"));
        // and back when it ends the link
        line.dest.send(Command::Disconnect { channel: ch(1) });
        line.net.advance(SEC * 3);
        let back = received(&line.caller.take_events());
        assert!(back.contains("*** reconnected to DB0NOD\n"), "{back}");
        typed(&line, &line.caller, "q\n");
        assert!(no_links(&line.node));
        // none of it on a channel of the core in between
        let connected = |e: &Event| matches!(e, Event::Connected { .. });
        assert!(!line.node.take_events().iter().any(connected));
    }

    #[test]
    fn the_answer_only_after_that_of_the_destination() {
        let line = at_the_prompt();
        line.caller.send(Command::Disconnect { channel: ch(1) });
        line.net.advance(SEC * 3);
        line.caller.take_events();
        let connected = |e: &Event| matches!(e, Event::Connected { .. });
        line.to_dest.set_down(true);
        line.connect("DB0TST DB0NOD");
        line.net.advance(SEC * 5);
        assert!(!line.caller.take_events().iter().any(connected));
        line.to_dest.set_down(false);
        line.net.advance(SEC * 20);
        assert!(line.caller.take_events().iter().any(connected));
        assert!(line.dest.take_events().iter().any(connected));

        // a file's worth of data arrives whole
        let text: String = (0..400).map(|n| format!("line {n:03} of the text\n")).collect();
        line.caller.send(Command::SendText { channel: CON1, text: text.clone() });
        // (while nobody takes it, the destination holds the node, and the node the caller)
        line.net.advance(SEC * 100);
        assert!(line.caller.with_core(|c| c.conns[0].unack + c.conns[0].device_queue.len() > 0));
        assert!(taken(&line, &line.dest).contains(&text));

        // the link to the destination is lost
        line.to_dest.set_down(true);
        line.caller.send(Command::SendText { channel: CON1, text: "still there?\n".into() });
        line.net.advance(SEC * 1800);
        let ev = line.caller.take_events();
        let lost = received(&ev);
        assert!(lost.contains("*** DB0NOD: Link failure with DB0TST\n"), "{lost}");
        let ended =
            |e: &Event| matches!(e, Event::Disconnected { reason: DisconnectReason::Normal, .. });
        assert!(ev.iter().any(ended));
        assert!(no_links(&line.node));
    }

    #[test]
    fn the_operator_connects_over_the_node() {
        let line = at_the_prompt();
        line.node.take_events();
        // to the prompt on its own port
        connect(&line.node, NODE, "DL1OWN", "DB0NOD");
        line.net.advance(SEC);
        assert!(received(&line.node.take_events()).contains("PaxNet V"));
        let users = typed(&line, &line.node, "u\n");
        assert!(users.contains("   1 DG1FAZ") && users.contains("   - DL1OWN"), "{users}");
        assert!(typed(&line, &line.node, "c db0tst\n").contains("*** connected to DB0TST"));
        assert!(typed(&line, &line.dest, "welcome\n").is_empty());
        assert!(received(&line.node.take_events()).contains("welcome"));
        line.node.send(Command::Disconnect { channel: ch(1) });
        line.net.advance(SEC * 3);
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(line.node.take_events().iter().any(ended));
        assert!(line.dest.take_events().iter().any(ended));

        // straight through it
        connect(&line.node, NODE, "DL1OWN", "DB0TST");
        line.net.advance(SEC * 3);
        let connected = |e: &Event| matches!(e, Event::Connected { .. });
        assert!(line.node.take_events().iter().any(connected));
        assert!(line.dest.take_events().iter().any(connected));
    }

    #[test]
    fn the_program_is_reached_through_the_node() {
        let line = at_the_prompt();
        line.node.take_events();
        assert!(typed(&line, &line.caller, "c dl1own\n").contains("*** connected to DL1OWN"));
        let port = line.node.take_events().into_iter().find_map(|e| match e {
            Event::Channel { info } if !info.call.is_empty() => {
                Some((info.port, info.call, info.digis))
            }
            _ => None,
        });
        assert_eq!(port, Some((NODE, "DG1FAZ".into(), "DB0NOD".into())));
        assert!(typed(&line, &line.caller, "hello\n").is_empty());
        assert!(received(&line.node.take_events()).contains("hello"));
        // much text to a link that is slower than the program
        let text: String = (0..400).map(|n| format!("line {n:03} of the text\n")).collect();
        line.node.send(Command::SendText { channel: CON1, text: text.clone() });
        assert!(taken(&line, &line.caller).contains(&text));
        // the port goes and all with it
        line.node.send(Command::RemovePort { port: NODE });
        line.net.advance(SEC * 3);
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(line.node.take_events().iter().any(ended));
        assert!(line.caller.take_events().iter().any(ended));
    }

    #[test]
    fn other_settings_leave_the_visitors() {
        let line = at_the_prompt();
        line.node.take_events();
        let status = |line: &Line| {
            line.net.settle();
            let of_node = |e| match e {
                Event::PortStatus { port: NODE, status, detail, .. } => Some((status, detail)),
                _ => None,
            };
            line.node.take_events().into_iter().filter_map(of_node).collect::<Vec<_>>()
        };
        add_node(&line.node, NodeSettings { info: "new info".into(), ..settings("DB0NOD") });
        assert_eq!(status(&line), [(DeviceStatus::Ready, String::new())]);
        assert!(typed(&line, &line.caller, "i\n").contains("new info"));
        // a line that means nothing is told
        let blocked = vec!["DL9*".into(), "DL1ABC-1".into()];
        add_node(&line.node, NodeSettings { blocked, ..settings("DB0NOD") });
        assert_eq!(status(&line)[0].1, "Zeile nicht verstanden: DL1ABC-1");
        // a second node there is none
        let device = config::DeviceKind::Node(settings("DB0ZZZ"));
        line.node.send(Command::AddPort { port: PortId(5), device, saved: Vec::new() });
        line.net.settle();
        let second = |e: &Event| {
            matches!(e, Event::PortStatus { port: PortId(5), status: DeviceStatus::Error, .. })
        };
        assert!(line.node.take_events().iter().any(second));
        // the call of the program is not the node's
        add_node(&line.node, settings("DL1OWN"));
        let told = status(&line);
        assert_eq!(told.last().unwrap().0, DeviceStatus::Error, "{told:?}");
    }

    #[test]
    fn a_port_the_node_does_not_work_on() {
        let line = Line::new();
        let id = line.node.with_core(|c| c.ports.iter().find(|p| p.no.0 == 1)?.info.clone());
        let ports_off = vec![id.unwrap().id];
        add_node(&line.node, NodeSettings { ports_off, ..settings("DB0NOD") });
        line.connect("DB0NOD");
        line.net.advance(SEC);
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(!line.caller.take_events().iter().any(ended), "no answer at all");
        assert!(no_links(&line.node));
    }

    /// What the settings of the node call port `no` of its core.
    fn node_id(line: &Line, no: u32) -> String {
        let info = line.node.with_core(|c| c.ports.iter().find(|p| p.no.0 == no)?.info.clone());
        info.unwrap().node_id()
    }

    /// The numbers of the settings count at the prompt and in the monitor, as long as there is
    /// the node.
    #[test]
    fn ports_with_numbers_of_their_own() {
        let line = Line::new();
        let number = |no| line.node.with_core(|c| c.device_number(PortId(no)));
        assert_eq!((number(1), number(2)), (1, 2));
        let port_numbers =
            vec![format!("12 {}", node_id(&line, 1)), format!("1 {}", node_id(&line, 2))];
        add_node(&line.node, NodeSettings { port_numbers, ..settings("DB0NOD") });
        line.net.settle();
        assert_eq!((number(1), number(2)), (12, 1));
        line.connect("DB0NOD");
        line.net.advance(SEC);
        let users = typed(&line, &line.caller, "u\n");
        assert!(users.contains("  12 DG1FAZ"), "{users}");
        assert!(typed(&line, &line.caller, "c db0tst 1\n").contains("*** connected to DB0TST"));
        line.node.send(Command::RemovePort { port: NODE });
        line.net.settle();
        assert_eq!((number(1), number(2)), (1, 2));
    }

    /// A port for the node alone: a connect to a call of the program gets no answer there, but
    /// goes through the node; without the node the port is the program's again.
    #[test]
    fn a_port_for_the_node_alone() {
        let line = Line::new();
        let only = |ports_off: Vec<String>| {
            let only_ports = vec![node_id(&line, 1)];
            add_node(&line.node, NodeSettings { only_ports, ports_off, ..settings("DB0NOD") });
            line.net.settle();
        };
        // whether a connect of the caller to `path` is taken; it ends then
        let taken = |path: &str| {
            line.caller.take_events();
            line.connect(path);
            line.net.advance(SEC * 3);
            let up = |e: &Event| matches!(e, Event::Connected { .. });
            let up = line.caller.take_events().iter().any(up);
            for _ in 0..2 {
                line.caller.send(Command::Disconnect { channel: ch(1) });
                line.net.advance(SEC * 3);
            }
            up
        };
        assert!(taken("DL1OWN"));
        only(Vec::new());
        assert!(!taken("DL1OWN"));
        assert!(taken("DL1OWN DB0NOD"));
        // the settings of the program change nothing in that
        let my_calls = vec![MyCall::new("DL1OWN", &[0, 1])];
        line.node
            .send(Command::Settings { settings: Settings { my_calls, ..Settings::default() } });
        line.net.settle();
        assert!(!taken("DL1OWN-1"));
        // the node does not work there, or is gone
        only(vec![node_id(&line, 1)]);
        assert!(taken("DL1OWN-1"));
        only(Vec::new());
        assert!(!taken("DL1OWN"));
        line.node.send(Command::RemovePort { port: NODE });
        line.net.settle();
        assert!(taken("DL1OWN"));
    }
}
