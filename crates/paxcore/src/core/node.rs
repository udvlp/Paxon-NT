//! The node (PaxNet) on the ports: hands it what happens on its links and does what it asks
//! for. Which ports it has there: [`super::node_ports`].
//!
//! The settings have it as a device ([`config::DeviceKind::Node`]), so it has a port of its own
//! ([`NodeLayer`]), over which the operator connects to and through it. The links of the node
//! are none of the connections: they take no channel and show nowhere but in the monitor. The
//! engine tells them from the program's own ([`ax25::Engine::set_node_calls`]); their events
//! branch off here ([`Core::node_event`]) before the connections see them.

use std::time::Duration;

use ax25::Callsign;
use config::{MailboxSettings, NodeSettings};
use node::{
    Action, Clock, Config, ConversLink, Input, LinkConfig, LinkId, Node, OwnCommand, PortConfig,
    Rule, TrunkState, Way, mailbox,
};

use super::node_keep::{Awaited, seed};
use super::node_lines::node_lines;
use super::node_mail::MailKeeper;
use super::node_ports::{digis_of, place_of, port_of};
use super::node_remote::Sysop;
use super::node_tcp::{Line as TcpLine, TcpEvent, TcpLink};
use super::{Core, Layer, PortEntry, RX_LIMIT};
use crate::api::{ConnectError, DisconnectReason, LinkHandle, SavedLink};
use crate::ids::PortId;
use crate::link::{
    DiscLevel, LayerEvent, LinkLayer, LinkRef, Monitored, NodeLayer, NodeSide, Refusal, own_calls,
};
use crate::monitor;
use crate::port::{DeviceStatus, PortInfo};
use crate::say::Say;
use crate::text;

/// Name of the port of the node.
const NAME: &str = "PaxNet";
/// Radio ID of the port of the node.
pub const NODE_RADIO_ID: &str = "PAXNET";

/// What visitors have set in the convers is written so long after the first change (ms).
const CONVERS_WAIT: u64 = 5000;

/// The node and its links.
pub(super) struct NodeHost {
    node: Node,
    /// Its own port.
    port: PortId,
    settings: NodeSettings,
    pub(super) links: Vec<NodeLink>,
    /// Its links over TCP.
    tcp: Vec<NodeTcp>,
    /// When the node wants to be polled again (ms of [`Core::clock`]).
    next: Option<u64>,
    /// The ms of its clock before the start of the program: it goes on across a restart.
    pub(super) offset: u64,
    /// After a restart: what waits for the ports.
    pub(super) awaited: Awaited,
    /// The neighbours whose links are up, as told last, and when that was looked at (ms).
    up: Vec<(node::Port, Callsign, node::Net)>,
    looked: Option<u64>,
    /// When what visitors have set in the convers is written (ms of [`Core::time`]).
    convers_due: Option<u64>,
    /// The messages of its mailbox.
    pub(super) mail: MailKeeper,
    /// The tests play the node: its inputs go here instead.
    #[cfg(test)]
    played: Option<Vec<Input>>,
}

/// A link of the node: its number there, and where it is.
pub(super) struct NodeLink {
    pub(super) id: LinkId,
    pub(super) port: PortId,
    pub(super) link: LinkRef,
    /// Its calls: here, and there (of a link that has gone on after a restart none).
    pub(super) my: Callsign,
    pub(super) peer: Callsign,
    /// An incoming link the node has not answered yet.
    pub(super) waiting: bool,
    /// It rests until its port is there again after a restart.
    pub(super) kept: Option<Box<ax25::NodeLinkSnapshot>>,
    /// The I frames the node takes at a time.
    pub(super) room: usize,
    /// The room for I frames of the node it has been told last.
    told: Option<(usize, usize)>,
    /// The I frames it has been told last that the link has sent, and sent again.
    sent: (u32, u32),
}

impl NodeLink {
    /// Ends it in `layer`, whatever its state.
    pub(super) fn end(&self, layer: &mut dyn LinkLayer, level: DiscLevel) {
        match self.link {
            LinkRef::Pending(request) => layer.cancel_connect(request),
            LinkRef::Link(link) if self.waiting => {
                layer.refuse(link, Refusal::Busy, false, &self.busy());
            }
            LinkRef::Link(link) => drop(layer.disconnect(link, level)),
        }
    }

    /// What a station gets that is turned away by a device, which has taken its link already.
    fn busy(&self) -> Vec<u8> {
        text::encode(&format!("*** {}: busy\r", self.my))
    }
}

/// A link of the node over TCP.
struct NodeTcp {
    id: LinkId,
    link: TcpLink,
    up: bool,
    /// As [`NodeLink::told`].
    told: Option<(usize, usize)>,
}

impl NodeHost {
    pub(super) fn node(&self) -> &Node {
        &self.node
    }

    pub(super) fn settings(&self) -> &NodeSettings {
        &self.settings
    }

    pub(super) fn set_settings(&mut self, settings: NodeSettings) {
        self.settings = settings;
    }

    pub(super) fn port(&self) -> PortId {
        self.port
    }

    pub(super) fn node_mut(&mut self) -> &mut Node {
        &mut self.node
    }

    pub(super) fn input(&mut self, now: Clock, input: Input) {
        #[cfg(test)]
        if let Some(p) = &mut self.played {
            p.push(input);
            return;
        }
        self.node.input(now, input);
    }

    /// A port as the node names it (a frame port, or its own).
    fn name_of(&self, port: PortId) -> node::Port {
        if port == self.port { node::Port::PROGRAM } else { port_of(port, None) }
    }

    fn by_id(&self, id: LinkId) -> Option<usize> {
        self.links.iter().position(|l| l.id == id)
    }

    pub(super) fn add(&mut self, id: LinkId, port: PortId, link: LinkRef, waiting: bool) {
        self.add_between(id, port, link, waiting, (Callsign::default(), Callsign::default()));
    }

    /// A link between `calls`: that here, that of the station.
    fn add_between(
        &mut self,
        id: LinkId,
        port: PortId,
        link: LinkRef,
        waiting: bool,
        (my, peer): (Callsign, Callsign),
    ) {
        let (kept, room, told) = (None, RX_LIMIT, None);
        self.links.push(NodeLink {
            id,
            port,
            link,
            my,
            peer,
            waiting,
            kept,
            room,
            told,
            sent: (0, 0),
        });
    }

    /// The node as it was before a restart.
    pub(super) fn resume(&mut self, node: Node) {
        self.node = node;
        self.next = Some(0);
    }
}

/// Why a device has not set up a link. (Without a free channel, or one connected with the
/// station already, the station may well be there.)
fn no_link(e: ConnectError) -> ax25::Reason {
    match e {
        ConnectError::NoSsid
        | ConnectError::NotSimultaneous
        | ConnectError::ChannelAlreadyConnected
        | ConnectError::NoFreeChannel => ax25::Reason::Busy,
        _ => ax25::Reason::LinkFailure,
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
        let ms = self.time().ms + self.node.as_ref().map_or(0, |h| h.offset);
        Clock { ms, wall: self.now.wall, unix: self.now.utc.as_second() }
    }

    /// Adds the node with its port `no`. If it runs there already it goes on with the new
    /// settings, and its visitors stay.
    pub(super) fn add_node(&mut self, no: PortId, settings: NodeSettings, saved: Vec<SavedLink>) {
        match &mut self.node {
            Some(h) if h.port == no => {
                h.settings = settings;
                saved.iter().for_each(|s| self.drop_saved(s));
            }
            // there is only one
            Some(_) => return self.port_status(no, DeviceStatus::Error, String::new(), None),
            None => {
                let generation = self.new_generation(no);
                let started = self.time().ms;
                let info = PortInfo {
                    name: NAME.into(),
                    id: NODE_RADIO_ID.into(),
                    ready_text: String::new(),
                    ..Default::default()
                };
                let layer = Layer::Node(NodeLayer::default());
                self.ports.push(PortEntry {
                    running: true,
                    info: Some(info),
                    ..PortEntry::new(no, generation, started, layer)
                });
                let store = self.ext.mail_store();
                let mail = MailKeeper::new(store, generation, self.input_tx.clone());
                self.node = Some(NodeHost {
                    node: Node::new(Config::default(), seed()),
                    port: no,
                    settings,
                    links: Vec::new(),
                    tcp: Vec::new(),
                    next: None,
                    offset: 0,
                    awaited: Awaited::default(),
                    up: Vec::new(),
                    looked: None,
                    convers_due: None,
                    mail,
                    #[cfg(test)]
                    played: None,
                });
                self.resume_node(saved);
                let kept = self.ext.kept_convers();
                let now = self.clock();
                if let Some(h) = &mut self.node {
                    h.node.restore_convers_profiles(now, kept);
                }
            }
        }
        self.refresh_node();
        self.node_status();
    }

    /// The state of the node's port: without a callsign of its own it does not work, and a line
    /// of its settings that means nothing is named.
    pub(super) fn node_status(&mut self) {
        let Some(h) = &self.node else { return };
        let (no, works) = (h.port, !h.node.config().calls.is_empty());
        let info = self.port_index(no).and_then(|i| self.ports[i].info.clone());
        if works {
            let bad = node_lines(&h.settings).find(|l| l.ports.is_none());
            let bad = bad.map(|l| l.line.to_string()).or_else(|| self.bad_user_line());
            let text = bad.map(|l| self.ext.say(&Say::NodeBadLine(l))).unwrap_or_default();
            self.port_status(no, DeviceStatus::Ready, text, info);
        } else {
            let text = self.ext.say(&Say::NoNodeCall);
            self.port_status(no, DeviceStatus::Error, text, info);
        }
    }

    /// The port `no` has gone: if it was the node's, the node goes too, with its links.
    pub(super) fn node_gone(&mut self, no: PortId) {
        if self.node.as_ref().is_some_and(|h| h.port == no) {
            self.keep_convers(true);
            // (what is still to be written)
            let actions = self.node.as_mut().map(|h| h.node.take_actions());
            for a in actions.into_iter().flatten().filter(|a| matches!(a, Action::Mail(_))) {
                self.node_action(a);
            }
        }
        let Some(h) = self.node.take_if(|h| h.port == no) else { return };
        for l in h.links {
            if let Some(p) = self.ports.iter_mut().find(|p| p.no == l.port && p.running) {
                l.end(p.layer(), DiscLevel::Kill);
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

    /// The settings of the node with what the core knows besides: its ports, the calls of the
    /// program.
    pub(super) fn node_config(&self, s: &NodeSettings) -> Config {
        let own = own_calls(&self.settings.my_calls);
        let own: Vec<Callsign> = own.iter().filter_map(|c| Callsign::parse(c)).collect();
        let calls = s.calls().into_iter().map(Callsign::from);
        // (one the node does not have leads nowhere, and is told of: `node_lines`)
        // (with the first, the name of the node, nobody would get to the prompt)
        let of_mailbox = s.mailbox.ssid.filter(|n| *n != s.ssid_low);
        let mailbox_call = of_mailbox.and_then(|n| calls.clone().find(|c| c.ssid() == n));
        let there = |p: &PortEntry| {
            let ours = matches!(p.layer, Layer::Frame(_)) && !self.is_lent(p.no);
            ours.then_some((p.no, p.info.clone()?))
        };
        let mut all: Vec<(PortId, PortInfo)> = self.ports.iter().filter_map(there).collect();
        // after a restart those that are not open yet
        for p in self.node.iter().flat_map(|h| h.awaited()) {
            if !all.iter().any(|q| q.0 == p.0) {
                all.push(p.clone());
            }
        }
        let port = |(no, info): &(PortId, PortInfo)| {
            let (kind, name) = info.kind_and_name();
            PortConfig {
                port: port_of(*no, None),
                number: self.number_of(*no, Some(info)),
                kind: kind.into(),
                name: name.into(),
                users: !info.is_in(&s.closed_ports),
                find: info.is_in(&s.find_ports),
                netrom: info.is_in(&s.netrom_ports),
                access: false,
                login: self.login_users(*no),
            }
        };
        let on = all.iter().filter(|(_, info)| !info.is_in(&s.ports_off));
        let mut ports: Vec<PortConfig> = on.map(port).collect();
        let radios = self.numbered_radios().into_iter().filter(|r| r.is_on(s));
        ports.extend(radios.map(|r| {
            let (kind, name) = r.kind_and_name();
            PortConfig {
                port: port_of(r.port, r.radio),
                number: r.number,
                kind: kind.into(),
                name: name.into(),
                users: true,
                access: true,
                ..PortConfig::default()
            }
        }));
        ports.sort_by_key(|p| p.number);
        Config {
            calls: calls.filter(|c| !own.contains(c)).collect(),
            ssid_high: s.ssid_high,
            version: self.settings.version.clone(),
            about: text::encode(&self.ext.node_version()),
            own,
            ports,
            timeout: s.timeout,
            connects: s.connects,
            blocked: s.blocked.iter().filter_map(|l| Rule::parse(l)).collect(),
            beacons: self.node_beacons(),
            greeting: text::encode(&s.greeting),
            info: text::encode(&s.info),
            news: text::encode(&s.news),
            help: text::encode(&s.help),
            commands: s.commands.iter().filter_map(|l| OwnCommand::parse(l)).collect(),
            links: s.links.iter().filter_map(|l| LinkConfig::parse(l)).collect(),
            horizon: s.horizon,
            alias: s.alias.clone(),
            program: format!("{NAME}{}", self.settings.version.rsplit('.').next().unwrap_or("")),
            nodes_minutes: s.nodes_minutes,
            convers: s.convers.iter().filter_map(|l| ConversLink::parse(l)).collect(),
            search: s.search.iter().filter_map(|l| Way::parse(l)).collect(),
            sysop_password: text::encode(s.sysop().unwrap_or_default()),
            mailbox: mailbox_config(&s.mailbox),
            mailbox_call,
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
        self.tell_all_logins();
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
            let on = on && !self.lending.has(p.no);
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
        self.node_calls();
    }

    /// The ports the node works on learn its calls. One for the node alone also those of its
    /// range the program has: the neighbours name them, and the node leads to the program.
    pub(super) fn node_calls(&mut self) {
        let none = Config::default();
        let c = self.node.as_ref().map_or(&none, |h| h.node.config());
        let range = self.node.as_ref().map(|h| h.settings.calls()).unwrap_or_default();
        let range = range.into_iter().map(Callsign::from);
        let taken = range.filter(|r| c.own.contains(r) && !c.calls.is_empty());
        let all: Vec<Callsign> = c.calls.iter().copied().chain(taken).collect();
        for p in &mut self.ports {
            let on = c.ports.iter().any(|q| place_of(q.port).0 == p.no);
            match &mut p.layer {
                Layer::Frame(f) => {
                    let calls = if f.is_node_only() { &all } else { &c.calls };
                    f.engine.set_node_calls(if on { calls } else { &[] });
                }
                Layer::Node(n) => n.set_calls(&c.calls),
                Layer::Device(d) => {
                    d.serve_node(if on { &c.calls } else { &[] }, &self.settings);
                }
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
        let at = |link: LinkRef| h.links.iter().position(|l| l.port == port && l.link == link);
        let known = |link: &LinkHandle| at(LinkRef::Link(*link));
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
            LayerEvent::Monitor(Monitored::Device(m)) => {
                let own = |c: &Callsign| self.programs.links.iter().any(|l| l.my() == *c);
                if let Some(input) = h.monitored(port, m, own) {
                    h.input(now, input);
                }
                return Some(e);
            }
            // a device names no link twice: the one before has gone unheard
            LayerEvent::Incoming { link, my_call, path, reset: false, radio, .. } => {
                if let Some(i) = known(link) {
                    let link = h.links.remove(i).id;
                    h.input(now, Input::Down { link, reason: ax25::Reason::LinkFailure });
                }
                let calls = &h.node.config().calls;
                let my = Callsign::parse(my_call).filter(|c| calls.contains(c));
                let Some(my) = my.filter(|_| port != h.port) else { return Some(e) };
                let peer = path.split_whitespace().next().and_then(Callsign::parse);
                let (from, handle) = (h.called_port(port, *radio), *link);
                let (id, via) = (h.node.new_link(), digis_of(path));
                let calls = (my, peer.unwrap_or_default());
                h.add_between(id, port, LinkRef::Link(handle), true, calls);
                match (from, peer) {
                    (Some(from), Some(peer)) => {
                        h.input(now, Input::Incoming { link: id, port: from, my, peer, via });
                    }
                    _ => self.node_refuse(id),
                }
                return None;
            }
            LayerEvent::ConnectResult { request, result } => {
                let Some(i) = at(LinkRef::Pending(*request)) else { return Some(e) };
                match result {
                    Ok((link, _)) => h.links[i].link = LinkRef::Link(*link),
                    Err(e) => {
                        let (link, reason) = (h.links.remove(i).id, no_link(*e));
                        h.input(now, Input::Down { link, reason });
                    }
                }
                return None;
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
                h.add_between(link, port, LinkRef::Link(handle), true, (my, peer));
                Input::Incoming { link, port: on, my, peer, via }
            }
            (LayerEvent::NodeDigipeat(frame), _) => Input::Digipeat { port: on, frame },
            (LayerEvent::Data { pid, data, .. }, Some(link)) => {
                // (a device may give more at a time than a frame has)
                let mut parts = data.chunks(ax25::MAX_INFO).map(<[u8]>::to_vec);
                let first = parts.next().unwrap_or_default();
                let rest: Vec<_> = parts.collect();
                h.input(now, Input::Data { link, pid, data: first });
                for data in rest {
                    h.input(now, Input::Data { link, pid, data });
                }
                return None;
            }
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
        // (those that rest wait for the port)
        while let Some(i) = h.links.iter().position(|l| l.port == port && l.kept.is_none()) {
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
                if let Some(link) = l.link.link() {
                    side.set_room(link, l.room);
                }
            }
        }
    }

    /// Lets the node work. Returns whether it had something for the ports.
    pub(super) fn run_node(&mut self) -> bool {
        self.run_node_changes();
        self.run_node_awaited();
        let now = self.clock();
        let mut any = false;
        // what the inputs since have led to; it counts for the room
        let early = self.node.as_mut().map(|h| h.node.take_actions());
        for a in early.into_iter().flatten() {
            any = true;
            self.node_action(a);
        }
        let Core { ports, node: Some(h), .. } = self else { return false };
        for p in ports.iter_mut() {
            let no = node::Port(p.no.0);
            let counts = p.frame().map(|f| f.engine.take_counts());
            if let Some(counts) = counts.filter(|c| *c != ax25::Counts::default()) {
                h.node.count(no, counts);
            }
        }
        let down = |p: &&PortEntry| p.status.0 == DeviceStatus::Error;
        let down: Vec<PortId> = ports.iter().filter(down).map(|p| p.no).collect();
        let all = h.node.config().ports.iter().map(|p| p.port);
        h.node.set_down(all.filter(|p| down.contains(&place_of(*p).0)).collect());
        // the room of its links for I frames, where it has changed
        let mut rooms = Vec::new();
        for l in &mut h.links {
            let p = ports.iter_mut().find(|p| p.no == l.port && p.running);
            let side = p.and_then(|p| p.node_side());
            if let Some(sent) = side.as_ref().and_then(|p| p.sent(l.link.link()?))
                && std::mem::replace(&mut l.sent, sent) != sent
            {
                h.node.carried(l.id, sent.0, sent.1);
            }
            let free = side.and_then(|p| p.free(l.link.link()?));
            let Some((frames, most)) = free.filter(|_| !l.waiting) else { continue };
            if l.told.replace((frames, most)) != Some((frames, most)) {
                rooms.push(Input::Room { link: l.id, frames, most });
            }
        }
        for l in h.tcp.iter_mut().filter(|l| l.up) {
            let (frames, most) = l.link.free();
            if l.told.replace((frames, most)) != Some((frames, most)) {
                rooms.push(Input::Room { link: l.id, frames, most });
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
        self.tell_neighbours(now.ms);
        self.keep_convers(false);
        any
    }

    /// Has written what visitors have set in the convers, some time after it has changed (more
    /// may follow), or at once at the `end`.
    pub(super) fn keep_convers(&mut self, end: bool) {
        let now = self.time().ms;
        let Some(h) = &mut self.node else { return };
        if h.node.convers_profiles_changed() {
            h.convers_due.get_or_insert(now + CONVERS_WAIT);
        }
        if end || h.convers_due.is_some_and(|t| t <= now) {
            h.convers_due = None;
            if let Some(profiles) = h.node.take_convers_profiles() {
                self.ext.keep_convers(profiles, end);
            }
        }
    }

    /// Tells the extensions which links to neighbours have come up or gone down (for the log);
    /// looked at once a second at most.
    fn tell_neighbours(&mut self, now: u64) {
        let Some(h) = &mut self.node else { return };
        if h.looked.is_some_and(|at| now.saturating_sub(at) < 1000) {
            return;
        }
        h.looked = Some(now);
        let all = h.node.neighbours().into_iter();
        let up = all.filter(|n| n.state == TrunkState::Up).map(|n| (n.port, n.call, n.net));
        let up: Vec<_> = up.collect();
        if up == h.up {
            return;
        }
        let before = std::mem::replace(&mut h.up, up.clone());
        let gone = before.iter().filter(|n| !up.contains(n)).map(|n| (n, false));
        let new = up.iter().filter(|n| !before.contains(n)).map(|n| (n, true));
        for ((port, call, net), up) in gone.chain(new) {
            let port = self.node_number(*port);
            self.ext.node_neighbour(port, &call.to_string(), super::node_state::net(*net), up);
        }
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
        let node = self.node.as_ref().and_then(|h| Some(h.next?.saturating_sub(h.offset)));
        let convers = self.node.as_ref().and_then(|h| h.convers_due);
        let next = node.into_iter().chain(convers).chain(self.node_changes_due()).min()?;
        Some(Duration::from_millis(next.saturating_sub(now.ms)))
    }

    /// Something has become of a link over TCP.
    pub(super) fn node_tcp(&mut self, line: &std::sync::Arc<TcpLine>, event: TcpEvent) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        let Some(i) = h.tcp.iter().position(|l| l.link.is(line)) else { return };
        let link = h.tcp[i].id;
        let input = match event {
            TcpEvent::Up => {
                h.tcp[i].up = true;
                Input::Up { link }
            }
            TcpEvent::Data(data) => Input::Data { link, pid: ax25::PID_TEXT, data },
            TcpEvent::Down => {
                h.tcp.remove(i);
                Input::Down { link, reason: ax25::Reason::LinkFailure }
            }
        };
        h.input(now, input);
        line.taken();
    }

    /// Does what the node wants of a link over TCP; the action comes back if it is another's.
    fn node_tcp_action(&mut self, a: Action) -> Option<Action> {
        let now = self.clock();
        let Some(h) = &mut self.node else { return Some(a) };
        let at = |id: LinkId| h.tcp.iter().position(|l| l.id == id);
        match a {
            Action::Dial { link: id, address } => {
                let link = TcpLink::dial(address, self.input_tx.clone());
                h.tcp.push(NodeTcp { id, link, up: false, told: None });
            }
            Action::Send { link, pid, data } => match at(link) {
                Some(i) => {
                    h.tcp[i].link.send(data);
                    h.tcp[i].told = None;
                }
                None => return Some(Action::Send { link, pid, data }),
            },
            Action::SetRoom { link, frames } => match at(link) {
                Some(i) => h.tcp[i].link.set_room(frames),
                None => return Some(a),
            },
            Action::Disconnect { link, after_data } => match at(link) {
                Some(i) if after_data && h.tcp[i].up => h.tcp[i].link.finish(),
                Some(i) => {
                    h.tcp.remove(i);
                    h.input(now, Input::Down { link, reason: ax25::Reason::Normal });
                }
                None => return Some(a),
            },
            a => return Some(a),
        }
        None
    }

    pub(super) fn node_action(&mut self, a: Action) {
        let Some(a) = self.node_tcp_action(a) else { return };
        let Some(a) = self.node_awaited_action(a) else { return };
        let now = self.clock();
        match a {
            Action::Connect { link, port, my, peer, via } => {
                let Some(h) = &self.node else { return };
                let (port, radio) = match port {
                    node::Port::PROGRAM => (h.port, None),
                    port => place_of(port),
                };
                let time = self.time();
                let result = match self.node_port(port) {
                    Some(p) => p.connect_as(radio, my, peer, via, time).map_err(reason),
                    None => Err(ax25::Reason::LinkFailure),
                };
                let Some(h) = &mut self.node else { return };
                match result {
                    Ok(l) => h.add_between(link, port, l, false, (my, peer)),
                    Err(reason) => h.input(now, Input::Down { link, reason }),
                }
            }
            Action::Mail(task) => self.node_mail(task),
            // ([`Core::node_tcp_action`])
            Action::Dial { .. } => {}
            Action::Accept { link } => self.node_link(link, |f, l| {
                if let Some(link) = l.link.link() {
                    f.accept(link, false);
                }
                l.waiting = false;
            }),
            Action::Refuse { link } => self.node_refuse(link),
            Action::Send { link, pid, data } => self.node_link(link, |p, l| {
                if let Some(link) = l.link.link() {
                    p.send_info(link, pid, data);
                }
                // the node hears of the room it has now in any case
                l.told = None;
            }),
            Action::SetRoom { link, frames } => {
                if let Some(h) = &mut self.node
                    && let Some(i) = h.by_id(link)
                {
                    h.links[i].room = frames;
                }
            }
            Action::Disconnect { link, after_data } => {
                let h = self.node.as_ref();
                let none = |l: &NodeLink| l.waiting || l.link.link().is_none();
                if h.is_some_and(|h| h.by_id(link).is_some_and(|i| none(&h.links[i]))) {
                    self.node_refuse(link);
                    if let Some(h) = &mut self.node {
                        h.input(now, Input::Down { link, reason: ax25::Reason::Normal });
                    }
                    return;
                }
                self.node_link(link, |f, l| match l.link.link() {
                    Some(link) if after_data => f.finish(link),
                    Some(link) => drop(f.disconnect(link, DiscLevel::Cancel)),
                    None => {}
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
                    _ => self.node_number(port).to_string(),
                };
                self.ext.sysop_login(&port, &peer.to_string(), right);
            }
            Action::UserLogin { port, peer, right } => {
                let port = self.node_number(port).to_string();
                self.ext.user_login(&port, &peer.to_string(), right);
            }
            Action::SetLogin { port, call, on } => self.set_login(place_of(port).0, call, on),
            Action::Change { link, port, peer, since, change } => {
                let own = port == node::Port::PROGRAM;
                let since = since.saturating_sub(self.node.as_ref().map_or(0, |h| h.offset));
                self.node_change(&Sysop { link, port, own, peer, since }, change);
            }
            Action::Trace { link, number, frame, sent } => {
                if let Some(h) = &mut self.node {
                    h.input(
                        now,
                        Input::Traced { link, text: monitor::plain(&frame, sent, number) },
                    );
                }
            }
            Action::SendFrame { port, frame } => {
                if let Some(p) = self.node_port(place_of(port).0) {
                    p.send_frame(frame);
                }
            }
        }
    }

    /// Notes what the node wants on a port that is not there yet after a restart; the action
    /// comes back if it is for another one.
    fn node_awaited_action(&mut self, a: Action) -> Option<Action> {
        let now = self.clock();
        let Some(h) = &mut self.node else { return Some(a) };
        match a {
            Action::Connect { port, .. } if h.awaited.has(PortId(port.0)) => h.awaited.connect(a),
            Action::Disconnect { link, .. } => {
                let rests = h.by_id(link).filter(|&i| h.links[i].kept.is_some());
                if let Some(i) = rests {
                    let l = h.links.remove(i);
                    if let (Some(kept), Some(link)) = (l.kept, l.link.link()) {
                        h.awaited.leave(l.port, link, *kept);
                    }
                } else if !h.awaited.cancel(link) {
                    return Some(a);
                }
                h.input(now, Input::Down { link, reason: ax25::Reason::Normal });
            }
            a => return Some(a),
        }
        None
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

    /// Turns a caller away, or gives up a link the device has not set up yet.
    fn node_refuse(&mut self, link: LinkId) {
        let Core { ports, node: Some(h), .. } = self else { return };
        let Some(l) = h.by_id(link).map(|i| h.links.remove(i)) else { return };
        if let Some(p) = ports.iter_mut().find(|p| p.no == l.port) {
            l.end(p.layer(), DiscLevel::Cancel);
        }
    }
}

fn mailbox_config(s: &MailboxSettings) -> mailbox::Config {
    let text = |t: &str| mailbox::text::from_bytes(&text::encode(t));
    let board = |l: &String| mailbox::Board::parse(&text::encode(l));
    mailbox::Config {
        on: s.on,
        greeting: text(&s.greeting),
        info: text(&s.info),
        boards: s.boards.iter().filter_map(board).collect(),
        max_size: s.max_size as usize * 1024,
        max_day: s.max_day as usize,
        max_total: u64::from(s.max_total) * 1024 * 1024,
        read_days: s.read_days,
        unread_days: s.unread_days,
        hour: s.hour,
        // (the node knows its own)
        call: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ax25::{Callsign, Control, Digi, Frame, PID_TEXT, Unnumbered};
    use node::Port;

    use super::*;
    use crate::link::TX_LIMIT;
    use crate::testing::{CON1, TestCore, TestNet, ch};
    use crate::{Calibration, Command, Event, LoopbackPort, LoopbackSwitch, MyCall, OutputKind};
    use crate::{Settings, TestSignal};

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
            Line::with(Arc::new(crate::NoExtensions))
        }

        /// `ext`: of the core with the node.
        fn with(ext: Arc<dyn crate::Extensions>) -> Line {
            Line::over(ax25::Params::default(), ext)
        }

        /// `params`: of all ports.
        fn over(params: ax25::Params, ext: Arc<dyn crate::Extensions>) -> Line {
            let net = TestNet::new();
            let my_calls = vec![MyCall::new("DL1OWN", &[0])];
            let node = net.core(Settings { my_calls, ..Settings::default() }, ext);
            let (caller, dest) = (core(&net, "DG1FAZ"), core(&net, "DB0TST"));
            add_node(&node, settings("DB0NOD"));
            let (a, near, _) = LoopbackPort::pair("a", "near");
            let (far, b, to_dest) = LoopbackPort::pair("far", "b");
            for (core, no, port) in
                [(&caller, 1, a), (&node, 1, near), (&node, 2, far), (&dest, 1, b)]
            {
                core.send(core.devices().add_port(PortId(no), Box::new(port), params, Vec::new()));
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

    /// A port that notes the texts of the UI frames it gets at once: they go out in one
    /// transmission.
    struct Rounds(LoopbackPort, Arc<Mutex<Vec<Vec<String>>>>);

    impl crate::Port for Rounds {
        fn open(&mut self, sink: crate::PortSink) -> Result<PortInfo, crate::PortError> {
            self.0.open(sink)
        }

        fn send(&mut self, frame: &[u8]) {
            self.0.send(frame);
        }

        fn send_all(&mut self, frames: Vec<Vec<u8>>) {
            let text = |f: &Vec<u8>| crate::text::decode(&Frame::decode(f).unwrap().info);
            self.1.lock().unwrap().push(frames.iter().map(text).collect());
            for f in frames {
                self.send(&f);
            }
        }

        fn close(&mut self) {
            self.0.close();
        }
    }

    /// A beacon that is due soon goes out with a frame that is sent anyway. It quotes a file;
    /// without the file it does not go out.
    #[test]
    fn a_beacon_goes_along_in_one_transmission() {
        #[derive(Default)]
        struct Weather(Mutex<Option<String>>);
        impl crate::Extensions for Weather {
            fn beacon_line(&self, file: &str) -> Option<String> {
                assert_eq!(file, "wx.txt");
                self.0.lock().unwrap().clone()
            }
        }
        let weather = Arc::new(Weather::default());
        let line = Line::with(weather.clone());
        let rounds = Arc::new(Mutex::new(Vec::new()));
        let (port, _other, _) = LoopbackPort::pair("c", "d");
        line.node.send(line.node.devices().add_port(
            PortId(3),
            Box::new(Rounds(port, Arc::clone(&rounds))),
            ax25::Params::default(),
            Vec::new(),
        ));
        line.net.settle();
        let quoting = config::BeaconSettings {
            channel: line.node.with_core(|c| c.ports.last().unwrap().info.clone().unwrap().id),
            text: "%C: %(wx.txt)".into(),
            minutes: 10,
            ..Default::default()
        };
        line.node.send(Command::PutBeacon { id: 0, beacon: quoting });
        line.net.settle();
        let sent = || std::mem::take(&mut *rounds.lock().unwrap());
        line.net.advance(SEC * 10);
        assert!(sent().is_empty(), "no file yet");
        *weather.0.lock().unwrap() = Some("7 °C".into());
        // every ten minutes
        line.net.advance(SEC * 575);
        line.act(beacon(3, 2));
        line.net.advance(SEC * 30);
        assert_eq!(sent(), [["xx", "DB0NOD: 7 °C"]]);
        line.net.advance(SEC * 600);
        assert_eq!(sent(), [["DB0NOD: 7 °C"]]);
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
        assert!(received(&line.caller.take_events()).contains("PaxNet 4."));
        assert!(line.caller.with_core(|c| c.ports[0].frame().unwrap().engine.dama()));
        line.node.send(Command::RemovePort { port: NODE });
        line.net.settle();
        assert_eq!(masters(&line), [false, false]);
    }

    /// A visitor talks to another convers server over TCP; the link takes more than its buffers
    /// hold in both directions, and ends with the partner's line in the settings.
    #[test]
    fn the_convers_over_tcp() {
        use std::io::{Read, Write};

        let line = Line::new();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap().to_string();
        let convers = vec![address];
        add_node(&line.node, NodeSettings { convers, ..settings("DB0NOD") });
        line.net.advance(SEC * 20);
        let (mut there, _) = server.accept().unwrap();
        there.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        // the core goes on until `done` says so of what has come there
        let mut come = Vec::new();
        let mut wait = |there: &mut std::net::TcpStream, done: &dyn Fn(&str) -> bool| {
            for _ in 0..1000 {
                line.net.advance(Duration::from_millis(100));
                let mut buffer = [0; 4096];
                match there.read(&mut buffer) {
                    Ok(0) => return String::from("(closed)"),
                    Ok(n) => come.extend_from_slice(&buffer[..n]),
                    Err(_) => {}
                }
                let text = String::from_utf8_lossy(&come).into_owned();
                if done(&text) {
                    come.clear();
                    return text;
                }
            }
            panic!("{}", String::from_utf8_lossy(&come));
        };
        let hello = wait(&mut there, &|t| t.ends_with('\n'));
        assert!(hello.contains("HOST db0nod pax-4."), "{hello}");
        there.write_all(b"/\xFF\x80HOST far PP-3.12 Admpu\n").unwrap();

        line.connect("DB0NOD");
        line.net.advance(SEC * 5);
        let say = |text: &str| {
            line.caller.send(Command::SendText { channel: CON1, text: text.into() });
        };
        say("conv 5\r");
        wait(&mut there, &|t| t.contains("USER dg1faz db0nod "));
        // (a server hears of the channels its users are in)
        there.write_all(b"/\xFF\x80USER dl1far far 1700000000 -1 5 ~\n").unwrap();
        let mut got = String::new();
        // what the caller gets, until this is in it
        let mut gets = |what: &str| {
            for _ in 0..3000 {
                line.net.advance(SEC);
                for e in line.caller.take_events() {
                    // (the lines of the convers itself count as status)
                    if let Event::Output { channel: CON1, text, .. } = e {
                        got += &text;
                    }
                }
                if got.contains(what) {
                    return std::mem::take(&mut got);
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            panic!("{got}");
        };
        gets("dl1far@far joined channel 5");
        say("hello\r");
        wait(&mut there, &|t| t.contains("CMSG dg1faz 5 hello\n"));
        let text = "x".repeat(200);
        for i in 0..100 {
            let l = format!("CMSG dl1far 5 {i} {text}\n");
            there.write_all(&[b"/\xFF\x80".as_slice(), l.as_bytes()].concat()).unwrap();
        }
        let got = gets("<dl1far>: 99");
        assert_eq!(got.matches("<dl1far>: ").count(), 100);

        add_node(&line.node, settings("DB0NOD"));
        assert_eq!(wait(&mut there, &|_| false), "(closed)");
        assert!(line.node.with_core(|c| c.node.as_ref().unwrap().tcp.is_empty()));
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
                let greeting = format!("- {name}");
                let s = NodeSettings { links, alias, nodes_minutes, greeting, ..settings(name) };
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

    /// The extensions are told when the link to a neighbour comes up and goes down.
    #[test]
    fn neighbours_that_come_and_go_are_told() {
        #[derive(Default)]
        struct Told(std::sync::Mutex<Vec<String>>);
        impl crate::Extensions for Told {
            fn node_neighbour(&self, port: u32, call: &str, net: crate::NodeNet, up: bool) {
                self.0.lock().unwrap().push(format!("{port} {call} {net:?} {up}"));
            }
        }
        let net = TestNet::new();
        let told = Arc::new(Told::default());
        let here = net.core(crate::Settings::default(), told.clone());
        let there = core(&net, "DL1AAA");
        let (a, b, _) = LoopbackPort::pair("a", "b");
        for (core, port) in [(&here, a), (&there, b)] {
            let (port, params) = (Box::new(port), ax25::Params::default());
            core.send(core.devices().add_port(PortId(1), port, params, Vec::new()));
        }
        let with =
            |call: &str, link: &str| NodeSettings { links: vec![link.into()], ..settings(call) };
        add_node(&here, with("DB0AAA", "1 DB0BBB"));
        add_node(&there, with("DB0BBB", "1 DB0AAA"));
        net.advance(SEC * 300);
        assert_eq!(*told.0.lock().unwrap(), ["1 DB0BBB FlexNet true"]);
        there.send(Command::RemovePort { port: NODE });
        net.advance(SEC * 300);
        assert_eq!(told.0.lock().unwrap()[1..], ["1 DB0BBB FlexNet false"]);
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
        the_room_over(ax25::Params::default(), TX_LIMIT);
        // with modulo 128 a whole window and one more
        let version = Some(ax25::Version::Connect);
        the_room_over(ax25::Params { version, ..ax25::Params::default() }, 33);
    }

    /// `most`: the room of a link over ports with these parameters.
    fn the_room_over(params: ax25::Params, most: usize) {
        let line = Line::over(params, Arc::new(crate::NoExtensions));
        line.play();
        let link = line.new_link();
        let (my, peer) = (call("DG1FAZ"), call("DB0TST"));
        line.act(Action::Connect { link, port: Port(2), my, peer, via: Vec::new() });
        assert_eq!(line.told()[0], Input::Up { link });
        line.to_dest.set_down(true);
        for _ in 0..most {
            line.act(Action::Send { link, pid: 0xCF, data: vec![1] });
        }
        line.net.settle();
        let rooms = |line: &Line| -> Vec<(usize, usize)> {
            let all = line
                .node
                .with_core(|c| std::mem::take(c.node.as_mut().unwrap().played.as_mut().unwrap()));
            let room = |i| match i {
                Input::Room { frames, most, .. } => Some((frames, most)),
                _ => None,
            };
            all.into_iter().filter_map(room).collect()
        };
        assert_eq!(rooms(&line), [(0, most)]);
        line.to_dest.set_down(false);
        line.net.advance(SEC * 60);
        assert_eq!(rooms(&line).last(), Some(&(most, most)));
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
        taken_for(line, core, 300)
    }

    fn taken_for(line: &Line, core: &TestCore, seconds: u32) -> String {
        let mut got = String::new();
        for _ in 0..seconds {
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
        assert!(hello.contains(&format!("PaxNet {version} ")), "{hello}");
        assert!(typed(&line, &line.caller, "mh\n").contains("   2 DB0TST"));
        let parms = typed(&line, &line.caller, "p\n");
        let ports = ["   1 near                 Loopback ", "   2 far                  Loopback "];
        assert!(ports.iter().all(|p| parms.contains(p)), "{parms}");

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

    /// An empty line during the link setup brings the visitor back to the prompt, on the radio
    /// and at the port of the node, and the station is not connected any more.
    #[test]
    fn a_connect_onwards_is_given_up() {
        let line = at_the_prompt();
        connect(&line.node, NODE, "DL1OWN", "DB0NOD");
        line.net.advance(SEC);
        for core in [&line.caller, &line.node] {
            core.take_events();
            line.to_dest.set_down(true);
            assert_eq!(typed(&line, core, "c db0tst\n"), "link setup...\n");
            assert_eq!(typed(&line, core, "\n"), "\n*** reconnected to DB0NOD\n\n=>");
            assert!(typed(&line, core, "my\n").starts_with("DB0NOD\n"));
            line.to_dest.set_down(false);
            line.net.advance(SEC * 60);
            let connected = |e: &Event| matches!(e, Event::Connected { .. });
            assert!(!line.dest.take_events().iter().any(connected));
            // the next one
            assert!(typed(&line, core, "c db0tst\n").contains("*** connected to DB0TST"));
            line.dest.send(Command::Disconnect { channel: ch(1) });
            line.net.advance(SEC * 3);
            line.dest.take_events();
        }
    }

    /// The caller still gets what the destination has sent before it has gone; what the caller
    /// sends meanwhile would reach nobody, so the node holds it.
    #[test]
    fn a_caller_whose_destination_has_gone_is_held() {
        let line = at_the_prompt();
        line.caller.send(Command::Disconnect { channel: ch(1) });
        line.net.advance(SEC * 3);
        line.connect("DB0TST DB0NOD");
        line.net.advance(SEC * 20);
        line.caller.take_events();
        let text: String = (0..1200).map(|n| format!("line {n:03} of the text\n")).collect();
        line.dest.send(Command::SendText { channel: ch(1), text: text.clone() });
        // (nobody takes it at the caller, and much of it waits in the node)
        line.net.advance(SEC * 100);
        line.to_dest.set_down(true);
        let links = || line.node.with_core(|c| c.node.as_ref().unwrap().links.len());
        let gone = (0..180).any(|_| {
            line.net.advance(SEC * 10);
            links() == 1
        });
        assert!(gone, "{} links", links());
        line.caller.send(Command::SendText { channel: CON1, text });
        line.net.advance(SEC * 100);
        assert_eq!(links(), 1, "it still gets its data");
        let waits = |c: &mut Core| c.conns[0].unack + c.conns[0].device_queue.len();
        assert!(line.caller.with_core(waits) > 0, "the node has taken it all");
        let got = taken(&line, &line.caller);
        assert!(got.contains("*** DB0NOD: Link failure with DB0TST\n"), "{got}");
        assert!(no_links(&line.node));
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
        assert!(received(&line.node.take_events()).contains("PaxNet 4."));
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

    /// A mailbox on port 2 that has a call of the node (also the one it has its name from).
    #[test]
    fn a_mailbox_under_a_call_of_the_node() {
        for mailbox in ["DB0NOD-8", "DB0NOD"] {
            let line = Line::new();
            let links = vec![format!("2 {mailbox} LOCAL")];
            add_node(&line.node, NodeSettings { ssid_high: 15, links, ..settings("DB0NOD") });
            let ssids = if mailbox == "DB0NOD" { 0 } else { 8 };
            let my_calls = vec![MyCall::new("DB0NOD", &[ssids])];
            line.dest
                .send(Command::Settings { settings: Settings { my_calls, ..Settings::default() } });
            line.net.advance(SEC);
            line.connect(mailbox);
            line.net.advance(SEC * 5);
            let of_mailbox = line.dest.take_events();
            let call = of_mailbox.iter().find_map(|e| match e {
                Event::Channel { info } if !info.call.is_empty() => Some(info.call.clone()),
                _ => None,
            });
            assert_eq!(call.as_deref(), Some("DG1FAZ"), "{mailbox}: {of_mailbox:?}");
            line.dest.send(Command::SendText { channel: CON1, text: "mailbox\n".into() });
            assert!(taken(&line, &line.caller).contains("mailbox"));
            assert!(typed(&line, &line.caller, "hello\n").is_empty());
            assert!(received(&line.dest.take_events()).contains("hello"));
            line.caller.send(Command::Disconnect { channel: ch(1) });
            line.net.advance(SEC * 5);
            assert!(no_links(&line.node));

            // it is switched off
            line.to_dest.set_down(true);
            line.caller.take_events();
            line.connect(mailbox);
            line.net.advance(SEC * 40);
            let text = received(&line.caller.take_events());
            assert!(text.contains("PaxNet 4.") && text.contains("=>"), "{mailbox}: {text}");
        }
    }

    /// Over AXUDP a caller gives up after ten seconds; a station with FlexNet's `@` is known to be
    /// away before somebody calls.
    #[test]
    fn a_mailbox_that_is_away_over_axudp() {
        for sign in ["#", "@"] {
            let params = ax25::Params { irtt: 500, n2: 10, ..ax25::Params::default() };
            let line = Line::over(params, Arc::new(crate::NoExtensions));
            let links = vec![format!("2 DB0NOD-8 {sign}")];
            add_node(&line.node, NodeSettings { ssid_high: 15, links, ..settings("DB0NOD") });
            let my_calls = vec![MyCall::new("DB0NOD", &[8])];
            line.dest
                .send(Command::Settings { settings: Settings { my_calls, ..Settings::default() } });
            line.to_dest.set_down(true);
            line.net.advance(SEC * 15);
            line.connect("DB0NOD-8");
            line.net.advance(if sign == "@" { SEC } else { SEC * 6 });
            let text = received(&line.caller.take_events());
            assert!(text.contains("PaxNet 4.") && text.contains("=>"), "{sign}: {text}");
            line.caller.send(Command::Disconnect { channel: ch(1) });
            line.net.advance(SEC * 5);
            // it is back: the test finds it
            line.to_dest.set_down(false);
            line.net.advance(SEC * 180);
            line.connect("DB0NOD-8");
            line.net.advance(SEC * 5);
            line.dest.send(Command::SendText { channel: CON1, text: "mailbox\n".into() });
            let text = taken(&line, &line.caller);
            assert!(text.contains("mailbox") && !text.contains("PaxNet"), "{sign}: {text}");
        }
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

    /// A call of the node's range that the program has: the neighbours hear of it as well, and a
    /// connect to it gets to the program, on a port for the node alone too.
    #[test]
    fn a_call_of_the_range_that_the_program_has() {
        let line = Line::new();
        let my_calls = vec![MyCall::new("DB0NOD", &[13])];
        line.node
            .send(Command::Settings { settings: Settings { my_calls, ..Settings::default() } });
        for only_ports in [Vec::new(), vec![node_id(&line, 1)]] {
            let range = NodeSettings { ssid_low: 12, ssid_high: 13, ..settings("DB0NOD") };
            add_node(&line.node, NodeSettings { only_ports, ..range });
            line.net.settle();
            let (calls, high) = line.node.with_core(|c| {
                let c = c.node.as_ref().unwrap().node.config();
                (c.calls.clone(), c.ssid_high)
            });
            assert_eq!((calls, high), (vec![call("DB0NOD-12")], 13));
            line.node.take_events();
            line.connect("DB0NOD-13");
            line.net.advance(SEC * 3);
            let up = |e: &Event| matches!(e, Event::Connected { .. });
            assert!(line.caller.take_events().iter().any(up));
            assert!(line.node.take_events().iter().any(up), "the program has it");
            for _ in 0..2 {
                line.caller.send(Command::Disconnect { channel: ch(1) });
                line.net.advance(SEC * 3);
            }
        }
    }

    /// What the node's sysop has changed, as the program is told.
    #[derive(Default)]
    struct Changes(std::sync::Mutex<Vec<Change>>, std::sync::Mutex<Vec<crate::PortsChanged>>);

    /// The sysop and the devices.
    type Change = (String, Vec<(PortId, config::DeviceKind)>);

    impl crate::Extensions for Changes {
        fn devices_changed(&self, call: &str, devices: Vec<(PortId, config::DeviceKind)>) {
            self.0.lock().unwrap().push((call.into(), devices));
        }

        fn ports_changed(&self, _call: &str, ports: crate::PortsChanged) {
            self.1.lock().unwrap().push(ports);
        }
    }

    impl Changes {
        /// The settings of the node written since the last call.
        fn written(&self) -> Vec<NodeSettings> {
            let all = std::mem::take(&mut *self.0.lock().unwrap());
            all.into_iter()
                .flat_map(|(_, devices)| devices)
                .filter_map(|(_, kind)| match kind {
                    config::DeviceKind::Node(n) => Some(n),
                    _ => None,
                })
                .collect()
        }
    }

    const PASSWORD: &str = "the quick brown fox jumps";

    /// The caller connects to `call` and logs in as the sysop.
    fn log_in(line: &Line, call: &str) {
        line.caller.take_events();
        line.connect(call);
        line.net.advance(SEC * 5);
        assert!(received(&line.caller.take_events()).contains("=>"), "{call}");
        answer_login(line, call);
    }

    /// The caller, at the prompt of `call`, logs in as the sysop.
    fn answer_login(line: &Line, call: &str) {
        answer(line, call, "sysop");
    }

    /// ... with the `command` that asks for a password.
    fn answer(line: &Line, call: &str, command: &str) {
        let q =
            typed(line, &line.caller, &format!("{command}\n")) + &taken_for(line, &line.caller, 5);
        let places = q.lines().find_map(|l| l.strip_prefix(&format!("{call}>")[..])).unwrap();
        let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
        let answer: String = places.split_whitespace().map(char).collect();
        let a = typed(line, &line.caller, &format!("{answer}\n"));
        assert!((a + &taken_for(line, &line.caller, 5)).contains("*** ok"));
    }

    /// Port 1 of the node is a user access on which the caller has to log in.
    #[test]
    fn a_user_logs_in() {
        let line = Line::new();
        let port = PortId(1);
        let access = |users: &[&str]| {
            let users = users.iter().map(|u| u.to_string()).collect();
            config::DeviceKind::AxudpUsers(config::AxudpUsersSettings {
                login: true,
                users,
                ..Default::default()
            })
        };
        let set = |kind| line.node.with_core(|c| c.devices_written(vec![(port, kind)]));
        let registered = format!("dg1faz {PASSWORD}");
        line.node.with_core(|c| c.kinds.insert(port, access(&[])));
        set(access(&[&registered]));
        line.net.settle();
        line.node.take_events();
        // neither through the node nor to the program
        for path in ["DB0TST DB0NOD", "DL1OWN"] {
            line.connect(path);
            line.net.advance(SEC * 5);
            let of_program = line.node.take_events();
            let connected = |e: &Event| matches!(e, Event::Connected { .. });
            assert!(!of_program.iter().any(connected), "{path}");
            assert!(!line.dest.take_events().iter().any(connected), "{path}");
            for _ in 0..3 {
                line.caller.send(Command::Disconnect { channel: ch(1) });
            }
            line.net.advance(SEC);
        }
        line.caller.take_events();
        line.connect("DB0NOD");
        line.net.advance(SEC * 5);
        assert!(received(&line.caller.take_events()).contains("*** LOGIN opens the way"));
        let first = typed(&line, &line.caller, "c db0tst\n") + &taken_for(&line, &line.caller, 5);
        assert!(first.contains("*** LOGIN first"), "{first}");
        answer(&line, "DB0NOD", "login");
        let logged_in =
            || line.node.with_core(|c| c.ports.iter().find(|p| p.no == port).unwrap().logins.len());
        assert_eq!(logged_in(), 1);
        let a = typed(&line, &line.caller, "c 2:db0tst\n") + &taken_for(&line, &line.caller, 5);
        assert!(a.contains("*** connected to DB0TST"), "{a}");
        // the sysop takes the callsign out
        set(access(&[]));
        line.net.advance(SEC * 5);
        assert!(no_links(&line.node));
        assert_eq!(logged_in(), 0);
    }

    fn leave(line: &Line) {
        typed(line, &line.caller, "q\n");
        line.net.advance(SEC * 5);
        line.caller.take_events();
    }

    fn with_sysop() -> (Line, Arc<Changes>) {
        let changes = Arc::new(Changes::default());
        let line = Line::with(changes.clone());
        let sysop_password = PASSWORD.into();
        add_node(&line.node, NodeSettings { sysop_password, ..settings("DB0NOD") });
        line.net.settle();
        (line, changes)
    }

    /// MONITOR over the air shows what others send, but nothing of what brings it: over AX.25,
    /// over FlexNet and over a circuit of NET/ROM it would never end otherwise.
    #[test]
    fn the_monitor_does_not_feed_itself() {
        for nets in ["none", "", "NETROM", "INP3"] {
            let line = Line::new();
            let far = nets != "none";
            let node = |name: &str, other: &str, port: u32| NodeSettings {
                sysop_password: PASSWORD.into(),
                links: if far { vec![format!("{port} {other} {nets}")] } else { Vec::new() },
                alias: if nets.len() > 3 { name[3..].into() } else { String::new() },
                nodes_minutes: 5,
                ..settings(name)
            };
            add_node(&line.node, node("DB0NOD", "DB0ZZZ", 2));
            // (his node, and a port besides the one he comes over)
            let at = if far { &line.dest } else { &line.node };
            if far {
                add_node(&line.dest, node("DB0ZZZ", "DB0NOD", 1));
            }
            line.net.advance(SEC * 60 * 30);
            line.caller.take_events();
            line.connect("DB0NOD");
            line.net.advance(SEC * 5);
            if far {
                let a =
                    typed(&line, &line.caller, "c db0zzz\n") + &taken_for(&line, &line.caller, 20);
                assert!(a.contains("*** connected to DB0ZZZ"), "{nets}: {a}");
            }
            line.caller.take_events();
            answer_login(&line, if far { "DB0ZZZ" } else { "DB0NOD" });
            let a = typed(&line, &line.caller, "mon\n");
            assert!(a.contains("*** monitoring"), "{nets}: {a}");
            // NODES and the like of an hour, no more
            let a = taken_for(&line, &line.caller, 3600);
            let lines = a.lines().filter(|l| l.starts_with('[')).count();
            assert!(lines < 200, "{nets}: {lines} lines, {}", &a[..a.len().min(2000)]);
            assert!(!a.contains("DG1FAZ") && !a.contains("lost"), "{nets}: {a}");
            // what others send is there, a line like a remote command indented
            let ui = Frame {
                src: call("DL9XYZ"),
                dest: call("QST"),
                control: Control::U(Unnumbered::Ui),
                v2: true,
                cmd: true,
                pid: PID_TEXT,
                info: b"//q\rHallo\x07".to_vec(),
                ..Frame::default()
            };
            let (from, port) = if far { (&line.node, 2) } else { (&line.dest, 1) };
            from.with_core(|c| c.node_port(PortId(port)).unwrap().send_frame(ui.encode()));
            let a = taken_for(&line, &line.caller, 30);
            let number = if far { 1 } else { 2 };
            let shown = format!("[{number}: DL9XYZ > QST UI^]\n  //q\n  Hallo.\n");
            assert!(a.contains(&shown), "{nets}: {a}");
            let a = typed(&line, &line.caller, "\n") + &taken_for(&line, &line.caller, 20);
            assert!(a.ends_with("\n=>"), "{nets}: {a}");
            at.with_core(|c| assert!(c.node.is_some()));
        }
    }

    fn now(line: &Line) -> NodeSettings {
        line.node.with_core(|c| c.node.as_ref().unwrap().settings.clone())
    }

    #[test]
    fn the_sysop_writes_texts() {
        let (line, changes) = with_sysop();
        line.connect("DB0NOD");
        line.net.advance(SEC * 5);
        let say = |text: &str| typed(&line, &line.caller, text);
        for locked in
            ["my db0xyz\n", "mode 1 -\n", "write i\n", "l 1 db0abc\n", "set alias x\n", "commit\n"]
        {
            assert!(say(locked).contains("*** sysop only"), "{locked}");
        }
        leave(&line);
        log_in(&line, "DB0NOD");
        assert!(say("write i\n").contains("/EX"));
        say("PaxNet in Gießen\n");
        say("\n");
        assert!(!say("q\n").contains("73 de"), "a line of the text");
        assert!(say("/ex\n").contains("*** ok\n\n=>"));
        assert_eq!(now(&line).info, "PaxNet in Gießen\n\nq");
        assert_eq!(changes.written(), [now(&line)]);
        assert!(say("i\n").contains("PaxNet in Gießen\n\nq\n"));
        // a blank line at the end stays, one alone is no text
        say("write a\nnews\n\n");
        say("/ex\n");
        assert_eq!(now(&line).news, "news\n\n");
        assert!(say("a\n").starts_with("news\n\n\n=>"));
        say("write a\n\n");
        say("/ex\n");
        assert_eq!(now(&line).news, "");
        assert_eq!(changes.written().len(), 2);
        // lines that mean nothing change nothing
        say("write b\n10 * QST :x\n");
        assert!(say("10 QST\n/ex\n").contains("not understood: 10 QST\n"));
        say("write b\n10 1 QST :x\n/ab\n");
        assert!(say("read b\n").contains("*** no text"));
        say("write b\n10 1 QST :x\n");
        assert!(say("/ex\n").contains("*** ok"));
        assert!(say("read b\n").contains("10 1 QST :x"));
        assert!(say("b\n").contains("   1   10 QST: x"));
        // (they are none of its settings)
        assert!(now(&line).beacons.is_empty() && changes.written().is_empty());
        // commands of the sysop's own count at once
        say("write m\nmycall DB0ABC\n");
        assert!(say("/ex\n").contains("not understood: mycall DB0ABC\n"));
        say("write m\ndx 9:DB0ABC-6\n");
        assert!(say("/ex\n").contains("*** ok"));
        assert_eq!(now(&line).commands, ["dx 9:DB0ABC-6"]);
        assert!(say("dx\n").contains("*** can't route"));
        let help = say("h\n");
        assert!(help.contains("connect to 9:DB0ABC-6\n") && help.contains("Sysop:"), "{help}");
    }

    #[test]
    fn the_sysop_links_the_convers_from_within() {
        let (line, changes) = with_sysop();
        line.connect("DB0NOD");
        line.net.advance(SEC * 5);
        let say = |text: &str| {
            line.caller.send(Command::SendText { channel: CON1, text: text.into() });
            line.net.advance(SEC * 3);
            // (the lines of the convers itself count as status)
            let text = |e| match e {
                Event::Output { text, .. } => Some(text),
                _ => None,
            };
            line.caller.take_events().into_iter().filter_map(text).collect::<String>()
        };
        say("convers\n");
        assert!(say("/li + 1:db0abc\n").contains("*** sysop only"));
        assert!(say("/li - db0abc\n").contains("*** sysop only"));
        assert!(say("/links\n").contains("*** no links"));
        assert!(changes.written().is_empty() && now(&line).convers.is_empty());
        say("/quit\n");
        leave(&line);
        log_in(&line, "DB0NOD");
        say("convers\n");
        // no prompt: still in the convers
        let answer = say("/li 1:db0abc-7\n");
        assert!(answer.contains("*** ok\n") && !answer.contains("=>"), "{answer}");
        assert_eq!(changes.written(), [now(&line)], "kept at once");
        say("/links add db0xyz 1 1 convers.example.org:3600\n");
        assert_eq!(now(&line).convers, ["1:DB0ABC-7", "convers.example.org:3600"]);
        // another way to the same server
        say("/li + db0abc-7 db0dig\n");
        assert_eq!(now(&line).convers, ["DB0ABC-7 DB0DIG", "convers.example.org:3600"]);
        let shown = say("/li\n");
        assert!(shown.contains("\n     DB0ABC-7 DB0DIG "), "{shown}");
        for (line, error) in [
            ("/li + 9:db0abc\n", "no such port"),
            ("/li + db0nod\n", "the node itself"),
            ("/li + ?\n", "/links + [port:]call"),
            ("/li -\n", "/links + [port:]call"),
            ("/li - db0uvw\n", "no such link"),
            // the links of others, nothing new
            ("/li long\n", "no such server long"),
            ("/li db0abc\n", "no such server db0abc"),
        ] {
            assert!(say(line).contains(error), "{line}");
        }
        // as with (X)NET
        assert!(say("/li db0uvw\n").contains("*** ok"));
        assert!(say("/li db0uvw 1 db0dig\n").contains("*** ok"));
        assert_eq!(now(&line).convers[2..], ["1:DB0UVW DB0DIG"]);
        assert!(say("/li - db0uvw\n").contains("*** ok"));
        // as the servers name it
        assert!(say("/li - db0abc\n").contains("*** ok"));
        assert_eq!(now(&line).convers, ["convers.example.org:3600"]);
        say("/li drop all\n");
        assert!(now(&line).convers.is_empty());
        assert!(say("/quit\n").contains("=>"));
    }

    #[test]
    fn what_may_shut_the_sysop_out_is_on_trial() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        let before = now(&line);
        log_in(&line, "DB0NOD");
        assert!(say("commit\n").contains("nothing is on trial"));
        assert!(say("my db0new 0 3\n").contains("on trial"));
        assert_eq!((now(&line).call.as_str(), now(&line).ssid_high), ("DB0NEW", 3));
        // a text meanwhile is kept, the call is not
        say("write a\nnews\n");
        say("/ex\n");
        let kept = NodeSettings { news: "news".into(), ..before.clone() };
        assert_eq!(changes.written(), std::slice::from_ref(&kept));
        // the old link shows nothing
        assert!(say("commit\n").contains("reconnect"));
        line.net.advance(SEC * 60 * 11);
        assert_eq!(now(&line), kept);
        assert!(changes.written().is_empty());
        line.caller.take_events();
        leave(&line);

        log_in(&line, "DB0NOD");
        say("my db0new\n");
        leave(&line);
        log_in(&line, "DB0NEW");
        assert!(say("commit\n").contains("*** kept"));
        assert_eq!(changes.written(), [NodeSettings { call: "DB0NEW".into(), ..kept }]);
        line.net.advance(SEC * 60 * 11);
        assert_eq!(now(&line).call, "DB0NEW");
        // a call of the program is none for the node
        leave(&line);
        log_in(&line, "DB0NEW");
        assert!(say("my dl1own\n").contains("belongs to the program"));
        // a window gives the node its settings: the trial is over
        say("set alias giess\n");
        add_node(&line.node, NodeSettings { news: "window".into(), ..now(&line) });
        line.net.advance(SEC * 60 * 11);
        assert_eq!((now(&line).news.as_str(), now(&line).alias.as_str()), ("window", "GIESS"));
    }

    #[test]
    fn the_sysop_sets_ports_and_neighbours() {
        let (line, _) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        log_in(&line, "DB0NOD");
        say("l 2 db0abc\nl 2 db0abc netrom 192\nl 2 db0abc >\nl 2 db0xyz\n");
        assert_eq!(now(&line).links, ["2 DB0ABC >", "2 DB0ABC NETROM 192", "2 DB0XYZ"]);
        assert!(say("l 7 db0abc\n").contains("no such port"));
        assert!(say("l - db0abc\n").contains("*** ok"));
        assert!(say("l - db0abc\n").contains("no such neighbour"));
        say("p n 9 2\n");
        assert_eq!(now(&line).links, ["9 DB0XYZ"]);
        assert!(say("p n 9 1\n").contains("another port"));
        say("mode 9 anp\n");
        let id = node_id(&line, 2);
        let s = now(&line);
        assert_eq!(
            [s.find_ports, s.netrom_ports, s.only_ports],
            [[id.clone()], [id.clone()], [id]]
        );
        let shown = say("mode\n");
        assert!(shown.contains("+anp") && shown.contains("   1 "), "{shown}");
        say("mode 9 -\n");
        assert!(now(&line).find_ports.is_empty());
        // a port the node is not on can be put on again
        assert!(say("mode 9 +\n").contains("*** ok"));
        assert!(now(&line).ports_off.is_empty());
        assert!(say("p t 30 1\n").contains("no such parameter"), "AXUDP has none");
        assert!(say("set horizon 9\n").contains("16 to 5000"));
        say("p i 90\n");
        assert!(say("set\n").contains("TIMEOUT   90"));
        assert_eq!(now(&line).timeout, 90);
    }

    #[test]
    fn a_port_starts_anew_with_another_tx_delay() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        // port 2 as a TNC on the network
        let kiss = |tx_delay| {
            config::DeviceKind::Ipkiss(config::IpkissSettings { tx_delay, ..Default::default() })
        };
        let delay = || line.node.with_core(|c| c.kinds.get(&PortId(2)).cloned());
        let port = |name| {
            let (a, _, _) = LoopbackPort::pair(name, "x");
            line.node.devices().add_port(PortId(2), Box::new(a), ax25::Params::default(), vec![])
        };
        let give = || match port("far") {
            Command::AddPort { port, saved, .. } => {
                line.node.send(Command::AddPort { port, device: kiss(25), saved })
            }
            _ => unreachable!(),
        };
        give();
        line.net.settle();
        log_in(&line, "DB0NOD");
        // what the core builds next, and after it
        let _ = (port("far"), port("far"), port("far"));
        let a = say("p t 30 2\n");
        assert!(a.contains("*** the port restarts, its links end\n"), "{a}");
        assert_eq!(delay(), Some(kiss(30)));
        // not kept
        line.net.advance(SEC * 60 * 11);
        assert_eq!(delay(), Some(kiss(25)));
        say("p t 40 2\n");
        line.net.advance(SEC * 30);
        // a window changes something else of the device meanwhile, with the delay of the file
        let other = |tx_delay| {
            let tnc = config::IpkissSettings { tx_delay, persistence: 99, ..Default::default() };
            config::DeviceKind::Ipkiss(tnc)
        };
        line.node.with_core(|c| c.devices_written(vec![(PortId(2), other(25))]));
        assert_eq!(delay(), Some(other(40)));
        leave(&line);
        log_in(&line, "DB0NOD");
        assert!(say("commit\n").contains("*** kept"));
        let all = std::mem::take(&mut *changes.0.lock().unwrap());
        assert_eq!(all, [("DG1FAZ".to_string(), vec![(PortId(2), other(40))])]);
    }

    /// What a sysop who has come over `port` changes.
    fn over(line: &Line, port: node::Port, change: &node::Change) -> Result<String, String> {
        let answer = line.node.with_core(|c| {
            let link = c.node.as_ref().unwrap().links[0].id;
            c.change(&Sysop { link, port, own: false, peer: call("DG1FAZ"), since: 0 }, change)
        });
        line.net.settle();
        answer
    }

    /// The program's operator keeps a TX delay before the port has started anew with it: the new
    /// one is written, not the one it still runs with.
    #[test]
    fn a_tx_delay_kept_before_the_port_starts_anew() {
        let (line, changes) = with_sysop();
        let kiss = |tx_delay| {
            config::DeviceKind::Ipkiss(config::IpkissSettings { tx_delay, ..Default::default() })
        };
        let built = || {
            let (a, _, _) = LoopbackPort::pair("far", "x");
            line.node.devices().add_port(PortId(2), Box::new(a), ax25::Params::default(), vec![])
        };
        let Command::AddPort { port, saved, .. } = built() else { unreachable!() };
        line.node.send(Command::AddPort { port, device: kiss(25), saved });
        line.net.settle();
        connect(&line.node, NODE, "DL1OWN", "DB0NOD");
        line.net.advance(SEC * 3);
        log_in(&line, "DB0NOD");
        let _ = built();
        let change = node::Change::Access { port: 2, item: node::Access::TxDelay, value: 30 };
        let a = over(&line, node::Port(2), &change).unwrap();
        assert!(a.ends_with("*** the port restarts in 10 s, its links end"), "{a}");
        assert_eq!(line.node.with_core(|c| c.kinds.get(&port).cloned()), Some(kiss(25)));
        assert!(typed(&line, &line.node, "commit\n").contains("*** kept"));
        let all = std::mem::take(&mut *changes.0.lock().unwrap());
        assert_eq!(all, [("DL1OWN".to_string(), vec![(port, kiss(30))])]);
        line.net.advance(SEC * 60 * 11);
        assert_eq!(line.node.with_core(|c| c.kinds.get(&port).cloned()), Some(kiss(30)));
    }

    /// MODE has the channel access and the state of a port; RESET starts one anew that hangs.
    #[test]
    fn the_sysop_starts_a_port_anew() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        let tnc = |tx_delay, persistence, slot_time| {
            let t =
                config::IpkissSettings { tx_delay, persistence, slot_time, ..Default::default() };
            config::DeviceKind::Ipkiss(t)
        };
        let built = || {
            let (a, _, _) = LoopbackPort::pair("far", "x");
            line.node.devices().add_port(PortId(2), Box::new(a), ax25::Params::default(), vec![])
        };
        let Command::AddPort { port, saved, .. } = built() else { unreachable!() };
        line.node.send(Command::AddPort { port, device: tnc(25, 63, 10), saved });
        line.net.settle();
        let generation =
            || line.node.with_core(|c| c.ports.iter().find(|p| p.no == port).unwrap().generation);
        let row = || {
            let shown = say("mode 2\n");
            assert!(shown.lines().all(|l| l.len() <= 78), "{shown}");
            let row = shown.lines().find(|l| l.starts_with("   2 ")).unwrap()[34..].to_string();
            row.split_whitespace().collect::<Vec<_>>().join(" ")
        };
        log_in(&line, "DB0NOD");
        assert_eq!(row(), "+ 25 63 10 ok");
        assert!(say("reset 7\n").contains("no such port"));
        assert!(say("reset\n").contains("*** usage: RESET port [call]"));

        // one the answer does not go over, at once
        let _ = (built(), built(), built(), built(), built(), built());
        let before = generation();
        assert!(say("reset 2\n").contains("*** ok, the port restarts, its links end\n"));
        assert_eq!(generation(), before + 1);
        assert_eq!(row(), "+ 25 63 10 ok");

        // one it may go over, after it; somebody else does not cut it off
        for over_it in [node::Port(2), node::Port::NETROM] {
            let before = generation();
            let a = over(&line, over_it, &node::Change::Restart(2));
            assert_eq!(a, Ok("*** ok, the port restarts in 10 s, its links end".into()));
            assert!(row().contains("restart in "), "{}", row());
            assert!(say("reset 2\n").contains("*** ok, it is about to restart\n"));
            assert_eq!(generation(), before);
            line.net.advance(SEC * 11);
            assert_eq!(generation(), before + 1);
        }

        // one that does not, at once
        line.node.with_core(|c| c.port_status(port, DeviceStatus::Error, String::new(), None));
        line.net.advance(SEC * 60);
        assert!(row().starts_with("+ 25 63 10 down 00:01:0"), "{}", row());
        let parms = say("p\n");
        assert!(parms.lines().any(|l| l.starts_with("   2 ") && l[34..].contains("down")));
        line.node.with_core(|c| {
            c.ports.iter_mut().find(|p| p.no == port).unwrap().running = false;
        });
        let before = generation();
        assert!(say("reset 2\n").contains("*** ok, the port restarts\n"));
        assert!(generation() > before);
        assert_eq!(row(), "+ 25 63 10 ok");
        assert!(changes.0.lock().unwrap().is_empty(), "nothing is written");

        // the channel access, one start for several changes that wait
        let before = generation();
        assert!(say("p p 256 2\n").contains("0 to 255"));
        let change = node::Change::Access { port: 2, item: node::Access::Persistence, value: 127 };
        assert!(over(&line, node::Port(2), &change).unwrap().contains("restarts in 10 s"));
        line.net.advance(SEC * 4);
        let a = say("p w 5 2\n");
        assert!(a.contains("the port restarts in ") && !a.contains("in 10 s"), "{a}");
        assert_eq!(generation(), before);
        line.net.advance(SEC * 11);
        assert_eq!(generation(), before + 1);
        assert_eq!(row(), "+ 25 127 5 ok");
        leave(&line);
        log_in(&line, "DB0NOD");
        assert!(say("commit\n").contains("*** kept"));
        let all = std::mem::take(&mut *changes.0.lock().unwrap());
        assert_eq!(all, [("DG1FAZ".to_string(), vec![(port, tnc(25, 127, 5))])]);
    }

    /// An AXUDP port with the name the settings give it, on a line of its own.
    struct Named(LoopbackPort, PortInfo);

    impl crate::Port for Named {
        fn open(&mut self, sink: crate::PortSink) -> Result<PortInfo, crate::PortError> {
            self.0.open(sink).map(|_| self.1.clone())
        }

        fn send(&mut self, frame: &[u8]) {
            self.0.send(frame);
        }

        fn close(&mut self) {
            self.0.close();
        }
    }

    fn named(kind: &config::DeviceKind) -> Option<PortInfo> {
        let config::DeviceKind::Axudp(a) = kind else { return None };
        Some(PortInfo {
            name: format!("AXUDP {}", a.name),
            id: format!("AXUDP{}", a.local_port),
            ready_text: a.name.clone(),
            ..Default::default()
        })
    }

    /// A device that cannot be opened.
    struct Unplugged;

    impl crate::Port for Unplugged {
        fn open(&mut self, _: crate::PortSink) -> Result<PortInfo, crate::PortError> {
            Err(crate::PortError::Lost)
        }

        fn send(&mut self, _: &[u8]) {}

        fn close(&mut self) {}
    }

    /// The caller's node with its sysop, and the ports it may attach.
    struct Attaching(Line, Arc<Changes>);

    impl Attaching {
        fn new() -> Attaching {
            let (line, changes) = with_sysop();
            line.node.devices().set_info(named);
            Attaching(line, changes)
        }

        fn say(&self, text: &str) -> String {
            typed(&self.0, &self.0.caller, text)
        }

        fn back(&self) {
            leave(&self.0);
            log_in(&self.0, "DB0NOD");
        }

        /// The next start of `port` finds the device with this UDP port and name.
        fn ready(&self, port: PortId, local_port: u32, name: &str) {
            let name = name.into();
            let a = config::AxudpSettings { local_port, name, ..Default::default() };
            let info = named(&config::DeviceKind::Axudp(a)).unwrap();
            let device = Named(LoopbackPort::pair("new", "x").0, info);
            let params = ax25::Params::default();
            let _ = self.0.node.devices().add_port(port, Box::new(device), params, Vec::new());
        }

        /// The port the next one attached gets.
        fn next(&self) -> PortId {
            self.0.node.with_core(|c| c.new_port())
        }

        fn host(&self, port: PortId) -> Option<String> {
            self.0.node.with_core(|c| match c.kinds.get(&port) {
                Some(config::DeviceKind::Axudp(a)) => Some(a.host.clone()),
                _ => None,
            })
        }

        /// The name of the port with the number 16 at the prompt.
        fn row(&self) -> Option<String> {
            let parms = self.say("p\n");
            let row = parms.lines().find(|l| l.starts_with("  16 "))?;
            row.split_whitespace().nth(1).map(str::to_string)
        }

        fn ports_written(&self) -> Vec<crate::PortsChanged> {
            std::mem::take(&mut *self.1.1.lock().unwrap())
        }
    }

    const ON_TRIAL: u32 = 60 * 11;

    /// A new port works at once, is gone after the trial and is written once it is kept.
    #[test]
    fn the_sysop_attaches_a_port() {
        let t = Attaching::new();
        let port = t.next();
        log_in(&t.0, "DB0NOD");
        let before = now(&t.0);
        assert!(t.say("attach 16 axip\n").contains("*** usage: ATTACH port "));
        assert!(t.say("attach 100 axudp 192.0.2.1\n").contains("0 to 99"));
        t.ready(port, 1234, "Berg");
        let a = t.say("attach 16 axudp 192.0.2.1 l1234 d2345 Berg\n");
        assert!(a.contains("*** ok, on trial") && !a.contains("restarts"), "{a}");
        let line = "ATTACH 16 AXUDP 192.0.2.1 L1234 D2345 Berg\n";
        assert!(a.contains(line) && t.say("at\n").contains(line), "{a}");
        assert_eq!(t.row().as_deref(), Some("Berg"));
        assert_eq!(now(&t.0).port_number("AXUDP1234 Berg"), Some(16));
        assert!(t.say("attach 17 axudp 192.0.2.1 l1234 d2345\n").contains("has this address"));
        assert!(t.say("attach 16 axip 192.0.2.1\n").contains("the port is AXUDP now"));

        // not kept
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!((t.host(port), t.row()), (None, None));
        assert_eq!(now(&t.0), before);
        assert!(t.ports_written().is_empty() && t.1.written().is_empty());

        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 d2345 Berg\n");
        t.back();
        t.0.node.take_events();
        assert!(t.say("commit\n").contains("*** kept"));
        // (for a window that has forgotten the state of a port in no settings)
        let works = |e: &Event| matches!(e, Event::PortStatus { port: p, status: DeviceStatus::Ready, .. } if *p == port);
        assert!(t.0.node.take_events().iter().any(works));
        let [kept] = &t.ports_written()[..] else { panic!() };
        assert!(kept.added.len() == 1 && kept.added[0].0 == port, "{kept:?}");
        assert!(kept.changed.is_empty() && kept.removed.is_empty() && kept.renamed.is_empty());
        assert_eq!(t.1.written(), [now(&t.0)]);
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!(t.row().as_deref(), Some("Berg"));
    }

    /// Another partner for a port: after the answer, with its number, its neighbours and its
    /// beacons; the port that is taken away is there again if nobody keeps that.
    #[test]
    fn the_sysop_moves_a_port_and_takes_it_away() {
        let t = Attaching::new();
        let port = t.next();
        log_in(&t.0, "DB0NOD");
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 d2345 Berg\n");
        t.back();
        t.say("l 16 db0abc flexnet\n");
        t.say("commit\n");
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        let channel = "AXUDP1234 Berg".to_string();
        let text = "hello".to_string();
        let beacon = config::BeaconSettings { channel, text, ..Default::default() };
        t.0.node.send(Command::PutBeacon { id: 0, beacon });
        t.0.net.settle();
        t.ports_written();
        t.1.written();
        let beacon_on = || {
            t.0.node.with_core(|c| c.beacons_kept().iter().any(|b| b.channel == "AXUDP1234 Tal"))
        };
        let first = || Some("192.0.2.1".to_string());

        // not kept
        let host = |h: &str| Some(h.to_string());
        t.ready(port, 1234, "Tal");
        let a = t.say("attach 16 axudp 192.0.2.9 Tal\n");
        assert!(a.contains("the port restarts, its links end"), "{a}");
        assert!(a.contains("ATTACH 16 AXUDP 192.0.2.9 L1234 D2345 Tal\n"), "{a}");
        assert_eq!((t.host(port), t.row().as_deref()), (host("192.0.2.9"), Some("Tal")));
        assert!(beacon_on());
        t.ready(port, 1234, "Berg");
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!((t.host(port), t.row().as_deref()), (first(), Some("Berg")));
        assert!(!beacon_on());
        assert!(t.ports_written().is_empty());

        // kept
        t.ready(port, 1234, "Tal");
        t.say("attach 16 axudp 192.0.2.9 Tal\n");
        t.0.net.advance(SEC * 30);
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        let [kept] = &t.ports_written()[..] else { panic!() };
        assert_eq!(kept.changed.len(), 1);
        assert_eq!(kept.renamed, [("AXUDP1234 Berg".to_string(), "AXUDP1234 Tal".to_string())]);
        assert_eq!(now(&t.0).links, ["16 DB0ABC FLEXNET"]);
        assert!(beacon_on());

        // away, not kept
        assert!(t.say("detach 7\n").contains("no such port"));
        let there = t.host(port);
        let a = over(&t.0, node::Port(port.0), &node::Change::Detach(16)).unwrap();
        assert!(a.ends_with("*** the port goes in 10 s, its links end"), "{a}");
        assert!(t.say("mode 16\n").contains("gone in "));
        assert!(t.say("detach 16\n").contains("about to go"));
        assert_eq!(t.host(port), there);
        t.0.net.advance(SEC * 11);
        assert_eq!((t.host(port), t.row()), (None, None));
        t.ready(port, 1234, "Tal");
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!(t.row().as_deref(), Some("Tal"));
        assert!(t.ports_written().is_empty());

        // kept; the ports behind it have their numbers after the next start as well
        assert!(t.say("detach 16\n").contains("*** the port goes, its links end\n"));
        assert_eq!(t.host(port), None);
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        let [kept] = &t.ports_written()[..] else { panic!() };
        assert_eq!(kept.removed, [port]);
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!(t.host(port), None);
        let s = now(&t.0);
        assert_eq!((s.port_number("LOOPnear"), s.port_number("LOOPfar")), (Some(1), Some(2)));
        assert_eq!(t.1.written().last(), Some(&s));
    }

    /// A device switched off in the settings is no port, but its number, its name and its
    /// address are not free; a port that goes does not take its number from it.
    #[test]
    fn a_device_switched_off_keeps_its_number() {
        let t = Attaching::new();
        let off = |local_port, name: &str| {
            let (host, name) = ("192.0.2.7".into(), name.into());
            config::DeviceKind::Axudp(config::AxudpSettings {
                host,
                local_port,
                name,
                ..Default::default()
            })
        };
        let port = t.next();
        t.0.node.disabled(vec![(5, off(4000, "Off")), (6, off(5000, "Other"))]);
        let mut s = now(&t.0);
        s.set_port_number("AXUDP5000 Other", 20);
        add_node(&t.0.node, s);
        log_in(&t.0, "DB0NOD");
        for number in [5, 20] {
            let a = t.say(&format!("attach {number} axudp 192.0.2.1 l1234\n"));
            assert!(a.contains("switched off at the computer"), "{a}");
            assert!(t.say(&format!("detach {number}\n")).contains("switched off"));
        }
        assert!(t.say("attach 16 axudp 192.0.2.7 l4000\n").contains("has this address"));
        assert!(t.say("attach 16 axudp 192.0.2.1 l4000 Off\n").contains("has this name"));
        assert_eq!(t.host(port), None);
        // (its place is none any more: another has its number by then)
        t.ready(port, 1234, "Berg");
        t.say("attach 6 axudp 192.0.2.1 l1234 Berg\n");
        t.say("detach 6\n");
        t.0.net.advance(SEC * 30);
        let s = now(&t.0);
        assert_eq!(s.port_number("AXUDP4000 Off"), Some(5));
        assert_eq!(s.port_number("AXUDP5000 Other"), Some(20));
    }

    /// AXIP and IPKISS ports come, move and go as AXUDP ports do; what is not typed stays.
    #[test]
    fn the_sysop_attaches_axip_and_ipkiss_ports() {
        let t = Attaching::new();
        t.0.node.devices().set_info(|kind| {
            let (name, id, ready_text) = match kind {
                config::DeviceKind::Axip(a) => ("AXIP", format!("AXIP:{}", a.host), &a.name),
                config::DeviceKind::Ipkiss(i) => ("IPKISS", format!("IPKISS:{}", i.host), &i.name),
                _ => return None,
            };
            let name = format!("{name} {ready_text}");
            Some(PortInfo { name, id, ready_text: ready_text.clone(), ..Default::default() })
        });
        let kind = |port| t.0.node.with_core(move |c| c.kinds.get(&port).cloned());
        let ready = |port, id: &str, name: &str| {
            let (id, ready_text) = (id.to_string(), name.to_string());
            let info = PortInfo { name: name.into(), id, ready_text, ..Default::default() };
            let device = Named(LoopbackPort::pair("new", "x").0, info);
            let params = ax25::Params::default();
            let _ = t.0.node.devices().add_port(port, Box::new(device), params, Vec::new());
        };
        log_in(&t.0, "DB0NOD");

        let axip = t.next();
        ready(axip, "AXIP:192.0.2.1", "Berg");
        let a = t.say("attach 16 axip 192.0.2.1 Berg\n");
        assert!(a.contains("on trial") && a.contains("ATTACH 16 AXIP 192.0.2.1 Berg\n"), "{a}");
        let ipkiss = t.next();
        ready(ipkiss, "IPKISS:192.0.2.9", "TNC");
        let a = t.say("attach 17 ipkiss 192.0.2.9 nocrc TNC\n");
        assert!(a.contains("ATTACH 17 IPKISS 192.0.2.9 L93 D93 NOCRC TNC\n"), "{a}");
        assert!(t.say("attach 18 axip 192.0.2.1\n").contains("has this address"));
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        assert_eq!(t.ports_written()[0].added.len(), 2);

        // another TNC; its channel access and the checksum stay
        t.0.node.with_core(move |c| match c.kinds.get_mut(&ipkiss) {
            Some(config::DeviceKind::Ipkiss(i)) => i.tx_delay = 40,
            k => panic!("{k:?}"),
        });
        ready(ipkiss, "IPKISS:192.0.2.10", "TNC");
        assert!(t.say("attach 17 ipkiss 192.0.2.10 axip\n").contains("restarts, its links end"));
        ready(axip, "AXIP:192.0.2.2", "Berg");
        t.say("attach 16 axip 192.0.2.2\n");
        t.0.net.advance(SEC * 30);
        let Some(config::DeviceKind::Ipkiss(i)) = kind(ipkiss) else { panic!() };
        assert_eq!((i.host.as_str(), i.name.as_str()), ("192.0.2.10", "TNC"));
        assert_eq!((i.axip, i.crc, i.tx_delay), (true, false, 40));
        let list = t.say("attach\n");
        let lines =
            ["ATTACH 16 AXIP 192.0.2.2 Berg\n", "ATTACH 17 IPKISS 192.0.2.10 AXIP NOCRC TNC\n"];
        assert!(lines.iter().all(|l| list.contains(l)), "{list}");
        let s = now(&t.0);
        assert_eq!(s.port_number("AXIP:192.0.2.2"), Some(16));
        assert_eq!(s.port_number("IPKISS:192.0.2.10"), Some(17));

        t.say("detach 16\n");
        t.say("detach 17\n");
        t.0.net.advance(SEC * 30);
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        assert_eq!((kind(axip), kind(ipkiss)), (None, None));
        let [kept] = &t.ports_written()[..] else { panic!() };
        assert_eq!(kept.removed, [axip, ipkiss]);
    }

    /// ROLLBACK takes back at once what needs no start of a port, over any connection, also one
    /// through what goes.
    #[test]
    fn the_sysop_takes_back_what_is_on_trial() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        let before = now(&line);
        log_in(&line, "DB0NOD");
        assert!(say("rollback\n").contains("nothing is on trial"));
        say("my db0new\n");
        say("set alias giess\n");
        leave(&line);
        log_in(&line, "DB0NEW");
        let a = say("rollback\n");
        assert!(a.contains("*** taken back\n") && a.contains("=>"), "{a}");
        assert_eq!(now(&line), before);
        assert!(say("commit\n").contains("nothing is on trial"));
        assert!(changes.written().is_empty());
    }

    /// A port that has to start anew or to go does so after the answer, if that may go out over
    /// it; meanwhile nothing is added to what goes, nor kept. What has not applied yet never does.
    #[test]
    fn the_sysop_takes_back_ports() {
        let t = Attaching::new();
        let port = t.next();
        log_in(&t.0, "DB0NOD");
        let before = now(&t.0);
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 Berg\n");
        let a = over(&t.0, node::Port(port.0), &node::Change::Back).unwrap();
        assert!(a.contains("*** taken back in 10 s"), "{a}");
        assert!(t.host(port).is_some(), "the answer may go out over it");
        for line in ["commit\n", "detach 16\n", "set alias x\n", "rollback\n"] {
            assert!(t.say(line).contains("the settings from before apply again in"), "{line}");
        }
        t.0.net.advance(SEC * 30);
        assert_eq!((t.host(port), t.row(), now(&t.0)), (None, None, before));
        assert!(t.say("rollback\n").contains("nothing is on trial"));
        assert!(t.ports_written().is_empty() && t.1.written().is_empty());

        // over another port at once
        let port = t.next();
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 Berg\n");
        assert!(t.say("rollback\n").contains("*** taken back\n"));
        assert_eq!(t.host(port), None);

        // another trial is one of its own
        let port = t.next();
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 Berg\n");
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        t.ports_written();
        t.1.written();
        let on = node::Port(port.0);
        assert!(over(&t.0, on, &node::Change::Detach(16)).unwrap().contains("on trial"));
        assert_eq!(over(&t.0, on, &node::Change::Back), Ok("*** taken back".into()));
        t.0.net.advance(SEC * ON_TRIAL);
        assert_eq!(t.host(port).as_deref(), Some("192.0.2.1"));
        assert_eq!(t.row().as_deref(), Some("Berg"));
        assert!(t.ports_written().is_empty());
    }

    /// PENDING shows each change on trial as it is typed, and the time left.
    #[test]
    fn the_sysop_sees_what_is_on_trial() {
        let t = Attaching::new();
        let port = t.next();
        log_in(&t.0, "DB0NOD");
        assert!(t.say("pending\n").contains("*** nothing is on trial\n"));
        t.say("my db0new 0 3\n");
        t.say("set alias giess\n");
        t.say("set timeout 30\n");
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 Berg\n");
        t.0.net.advance(SEC * 100);
        let a = t.say("pending\n");
        let lines: Vec<&str> = a.lines().skip_while(|l| !l.starts_with("***")).collect();
        assert!(lines[0].starts_with("*** on trial, 00:08:"), "{a}");
        assert_eq!(
            lines[1..5],
            [
                "DG1FAZ    MY DB0NEW 0 3",
                "DG1FAZ    SET ALIAS giess",
                "DG1FAZ    ATTACH 16 AXUDP 192.0.2.1 L1234 D10093 Berg",
                "*** reconnect and enter SYSOP and COMMIT to keep it, or ROLLBACK at once",
            ]
        );
        leave(&t.0);
        log_in(&t.0, "DB0NEW");
        assert!(t.say("pending\n").contains("\n*** COMMIT keeps it, ROLLBACK takes it back\n"));
        // a window sets the node anew: the port that is in no settings goes with it
        add_node(&t.0.node, now(&t.0));
        assert!(t.say("pending\n").contains("*** nothing is on trial\n"));
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234 Berg\n");
        over(&t.0, node::Port(port.0), &node::Change::Back).unwrap();
        let a = t.say("pending\n");
        assert!(a.contains("*** taken back in 00:00:") && a.contains(" ATTACH 16 AXUDP"), "{a}");
        assert!(!a.contains("MY DB0NEW"), "{a}");
    }

    /// TNCs on serial ports, modems on the USB and programs over TCP: what is not typed is as
    /// by default, or as with another port of the same TNC.
    #[test]
    fn the_sysop_attaches_tncs() {
        use config::DeviceKind;
        let t = Attaching::new();
        t.0.node.devices().set_info(|kind| {
            let what = format!("{kind:?}");
            let id = format!("{}:{}", what.split('(').next()?, kind.device_id());
            Some(PortInfo { name: id.clone(), id, ..Default::default() })
        });
        t.0.node.devices().set_hardware(crate::Hardware {
            serial_ports: vec!["/dev/ttyUSB0".into(), "/dev/ttyUSB1".into()],
            ..Default::default()
        });
        let kind = |port| t.0.node.with_core(move |c| c.kinds.get(&port).cloned());
        log_in(&t.0, "DB0NOD");
        let attach = |line: &str, answer: &str| {
            let port = t.next();
            let params = ax25::Params::default();
            let _ = t.0.node.devices().add_port(port, Box::new(Unplugged), params, Vec::new());
            let a = t.say(&format!("attach {line}\n"));
            assert!(a.contains(&format!("\nATTACH {answer}\n")), "{line}: {a}");
            kind(port).unwrap()
        };
        let tnc = attach("10 6pack /dev/ttyUSB0 38400", "10 6PACK /dev/ttyUSB0 38400");
        let DeviceKind::Sixpack(t0) = tnc else { panic!() };
        assert_eq!((t0.baudrate, t0.tx_delay, t0.kiss_port), (38400, 15, 0));
        // the next TNC of the ring is on the same line
        let tnc = attach("11 6pack /dev/ttyUSB0 k1 2m", "11 6PACK /dev/ttyUSB0 38400 K1 2m");
        let DeviceKind::Sixpack(t1) = tnc else { panic!() };
        assert_eq!((t1.baudrate, t1.kiss_port, t1.name.as_str()), (38400, 1, "2m"));
        for (line, error) in [
            ("12 6pack /dev/ttyUSB0", "another port has this address"),
            ("12 kiss /dev/ttyUSB0", "another port has this serial port"),
            ("12 6pack /dev/ttyUSB1 k7", "out of range"),
            ("12 kiss /dev/ttyUSB1 k9 smack", "out of range"),
            ("12 aatis as296 300", "out of range"),
            ("12 tnc7multi /dev/ttyUSB1 r300", "out of range"),
            ("12 soundmodem x", "*** usage: ATTACH"),
            ("10 kiss /dev/ttyUSB1", "the port is 6PACK now"),
        ] {
            assert!(t.say(&format!("attach {line}\n")).contains(error), "{line}");
        }
        let a = t.say("attach ?\n");
        assert!(a.contains("/dev/ttyUSB0         port 10, 11\n/dev/ttyUSB1\n"), "{a}");

        attach("12 kiss com3 smack", "12 KISS COM3 9600 SMACK");
        attach("13 srp com4 k1", "13 SRP COM4 9600 K1");
        attach("14 tnc7multi com5 r19200 70cm", "14 TNC7MULTI COM5 460800 R19200 70cm");
        attach("15 pr430 com6 K5", "15 PR430 COM6 K5");
        attach("16 aatis", "16 AATIS 9600");
        let DeviceKind::Aatis(m) = attach("17 aatis as296(2) 1200", "17 AATIS AS296(2) 1200")
        else {
            panic!()
        };
        assert_eq!(m.port, "AS296 (2)");
        attach("18 direwolf localhost", "18 DIREWOLF localhost D8001");
        attach("19 agwpe 192.0.2.5 k2", "19 AGWPE 192.0.2.5 D8000 K2");
        let list = t.say("attach\n");
        assert_eq!(list.lines().filter(|l| l.starts_with("ATTACH ")).count(), 12, "{list}");
        t.back();
        assert!(t.say("commit\n").contains("*** kept"));
        let [kept] = &t.ports_written()[..] else { panic!() };
        assert_eq!(kept.added.len(), 10);
    }

    /// Settings of a window end the trial: what is not in them goes.
    #[test]
    fn a_window_ends_the_trial_of_a_port() {
        let t = Attaching::new();
        let port = t.next();
        log_in(&t.0, "DB0NOD");
        let before = now(&t.0);
        t.ready(port, 1234, "Berg");
        t.say("attach 16 axudp 192.0.2.1 l1234\n");
        assert!(t.host(port).is_some());
        add_node(&t.0.node, before.clone());
        t.0.net.settle();
        assert_eq!((t.host(port), now(&t.0)), (None, before));
    }

    /// The program's operator: at once and written at once.
    #[test]
    fn the_operator_attaches_and_detaches_at_once() {
        let t = Attaching::new();
        let port = t.next();
        connect(&t.0.node, NODE, "DL1OWN", "DB0NOD");
        t.0.net.advance(SEC * 3);
        t.0.node.take_events();
        let say = |text: &str| typed(&t.0, &t.0.node, text);
        t.ready(port, 1234, "Berg");
        assert!(say("attach 16 axudp 192.0.2.1 l1234 Berg\n").contains("*** ok\n"));
        assert_eq!(t.ports_written()[0].added[0].0, port);
        t.ready(port, 1234, "Berg");
        assert!(say("attach 16 axudp 192.0.2.9\n").contains("*** ok\n"));
        assert_eq!(t.host(port).as_deref(), Some("192.0.2.9"));
        assert_eq!(t.ports_written()[0].changed[0].0, port);
        assert!(say("attach 16 axudp 192.0.2.9\n").contains("as it was"));
        assert!(say("detach 16\n").contains("*** ok\n"));
        assert_eq!(t.host(port), None);
        assert_eq!(t.ports_written()[0].removed, [port]);
        assert_eq!(t.1.written().last(), Some(&now(&t.0)));
    }

    /// A port that notes what it is to calibrate.
    struct Tuned(Box<dyn crate::Port>, Arc<Mutex<Vec<String>>>);

    impl crate::Port for Tuned {
        fn open(&mut self, sink: crate::PortSink) -> Result<PortInfo, crate::PortError> {
            self.0.open(sink)
        }

        fn send(&mut self, frame: &[u8]) {
            self.0.send(frame);
        }

        fn close(&mut self) {
            self.0.close();
        }

        fn calibrate(&mut self, minutes: u32) {
            self.1.lock().unwrap().push(format!("{minutes} min"));
        }

        fn test_signal(&mut self, signal: TestSignal, seconds: u32) {
            self.1.lock().unwrap().push(format!("{signal:?} {seconds} s"));
        }

        fn set_access(&mut self, access: crate::ChannelAccess) {
            self.1.lock().unwrap().push(format!("{} {}", access.tx_delay, access.slot_time));
        }
    }

    /// A KISS TNC takes another channel access while its port runs, from the sysop on trial and
    /// from a window, which ends the trial.
    #[test]
    fn a_tnc_takes_another_tx_delay_at_once() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        let port = PortId(2);
        let kiss = |tx_delay, slot_time| {
            let t = config::TncSettings { tx_delay, slot_time, ..Default::default() };
            config::DeviceKind::Kiss(t)
        };
        let told = Arc::new(Mutex::new(Vec::new()));
        let taken = || std::mem::take(&mut *told.lock().unwrap());
        line.node.with_core(|c| {
            c.kinds.insert(port, kiss(25, 3));
            let f = c.ports.iter_mut().find(|p| p.no == port).unwrap().frame().unwrap();
            f.transport = f.transport.take().map(|t| Box::new(Tuned(t, told.clone())) as _);
        });
        let now_is = || {
            line.node.with_core(|c| {
                let p = c.ports.iter().find(|p| p.no == port).unwrap();
                (c.kinds.get(&port).cloned().unwrap(), p.generation)
            })
        };
        let generation = now_is().1;
        log_in(&line, "DB0NOD");
        let a = say("p t 30 2\n");
        assert!(a.contains("on trial") && !a.contains("restarts"), "{a}");
        assert_eq!((taken(), now_is()), (vec!["30 3".to_string()], (kiss(30, 3), generation)));
        // not kept
        line.net.advance(SEC * 60 * 11);
        assert_eq!((taken(), now_is()), (vec!["25 3".to_string()], (kiss(25, 3), generation)));
        // kept over a new connection
        say("p t 40 2\n");
        line.net.advance(SEC);
        assert!(say("commit\n").contains("reconnect"));
        leave(&line);
        log_in(&line, "DB0NOD");
        assert!(say("commit\n").contains("*** kept"));
        let all = std::mem::take(&mut *changes.0.lock().unwrap());
        assert_eq!(all, [("DG1FAZ".to_string(), vec![(port, kiss(40, 3))])]);
        // a window
        say("p t 50 2\n");
        taken();
        let access = kiss(20, 1).channel_access().unwrap();
        line.node.send(Command::SetChannelAccess { port, access });
        line.net.advance(SEC * 60 * 11);
        assert_eq!((taken(), now_is()), (vec!["20 1".to_string()], (kiss(20, 1), generation)));
        // one that does not run starts anew, as RESET does
        line.node.with_core(|c| {
            c.ports.iter_mut().find(|p| p.no == port).unwrap().running = false;
        });
        assert!(say("p t 30 2\n").contains("restarts"));
    }

    /// PARMS * has what the links on a port had to repeat, and those that failed.
    #[test]
    fn the_links_of_the_ports_are_counted() {
        let line = Line::new();
        line.connect("DB0NOD");
        line.net.advance(SEC * 5);
        let say = |text: &str| typed(&line, &line.caller, text);
        let row = |port: usize| {
            let s = say("p *\n");
            let row = s.lines().find(|l| l.starts_with(&format!("{port:>4} "))).unwrap();
            let words = row[34..].split_whitespace();
            words.map(|w| w.trim_end_matches('%').parse().ok()).collect::<Vec<Option<u32>>>()
        };
        assert_eq!(row(2), [Some(0), Some(0), None, Some(0), Some(0), Some(0)]);
        let near = row(1);
        assert!(near[0] > Some(1) && near[1] == Some(0) && near[2] == Some(100), "{near:?}");
        say("c 2:db0tst\n");
        line.net.advance(SEC * 5);
        line.to_dest.set_down(true);
        say("hello\n");
        line.net.advance(SEC * 1200);
        line.caller.take_events();
        let far = row(2);
        assert!(far[1] >= Some(1) && far[2] < Some(100) && far[5] == Some(1), "{far:?}");
    }

    #[test]
    fn the_sysop_calibrates_a_port() {
        let (line, changes) = with_sysop();
        let say = |text: &str| typed(&line, &line.caller, text);
        let sent = Arc::new(Mutex::new(Vec::new()));
        let now_is = |calibration: Calibration| {
            line.node.with_core(|c| {
                let p = c.ports.iter_mut().find(|p| p.no == PortId(2)).unwrap();
                p.info.as_mut().unwrap().calibration = calibration;
            });
        };
        let taken = || std::mem::take(&mut *sent.lock().unwrap());
        line.node.with_core(|c| {
            let p = c.ports.iter_mut().find(|p| p.no == PortId(2)).unwrap();
            let f = p.frame().unwrap();
            f.transport = f.transport.take().map(|t| Box::new(Tuned(t, sent.clone())) as _);
        });
        line.connect("DB0NOD");
        line.net.advance(SEC * 3);
        assert!(say("cal 2\n").contains("*** sysop only"));
        answer_login(&line, "DB0NOD");
        assert!(say("cal 2\n").contains("*** this port cannot calibrate"));
        now_is(Calibration { tnc: true, ..Default::default() });
        assert!(say("cal 2\n").contains("*** ok, calibrating for 1 min, CAL 2 0 ends it"));
        say("cal 2 60\n");
        assert!(say("cal 2 0\n").contains("*** ok, no more calibration"));
        assert_eq!(taken(), ["1 min", "60 min", "0 min"]);
        assert!(say("cal 2 61\n").contains("*** 0 to 60 minutes"));
        assert!(say("cal 7\n").contains("*** no such port"));
        assert!(say("cal\n").contains("*** usage: CAL port [minutes]"));
        assert!(taken().is_empty());
        // a soundmodem
        let signals = vec![TestSignal::Alternating, TestSignal::BitErrors];
        now_is(Calibration { signals, ..Default::default() });
        say("cal 2 3\ncal 2 0\n");
        assert_eq!(taken(), ["Alternating 180 s", "Alternating 0 s"]);
        // it is none of the settings
        assert!(changes.written().is_empty());
    }

    /// The operator of the program at the prompt: no password, and kept at once.
    #[test]
    fn the_operator_changes_settings_at_the_prompt() {
        let (line, changes) = with_sysop();
        connect(&line.node, NODE, "DL1OWN", "DB0NOD");
        line.net.advance(SEC * 3);
        line.node.take_events();
        assert!(typed(&line, &line.node, "my db0new\n").contains("*** ok\n"));
        assert_eq!(changes.written(), [now(&line)]);
        assert_eq!(now(&line).call, "DB0NEW");
    }
}
