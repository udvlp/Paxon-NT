//! The links to other nodes: one AX.25 link per neighbour carries what the protocols between
//! nodes have to say to each other, FlexNet with PID CE, NET/ROM with PID CF. The protocols say
//! when they need a link; here it is set up, taken and told to them.

use std::collections::{BTreeMap, BTreeSet};

use ax25::{Callsign, Digi, Frame, PID_TEXT};

use crate::config::LinkKind;
use crate::flexnet::{self, FlexNet, PeerKind};
use crate::session::Session;
use crate::{
    Action, Clock, Config, Input, Link, LinkId, Neighbour, Node, Port, QUEUE, Role, netrom,
};

/// The PIDs of the protocols between nodes.
pub(crate) const PID_FLEXNET: u8 = 0xCE;
pub(crate) const PID_NETROM: u8 = 0xCF;

/// The cost of a Local neighbour, in 100 ms.
pub(crate) const LOCAL_COST: u32 = 20;
/// The quality of a port for the neighbours NODES broadcasts tell of.
const QUALITY: u8 = 192;
/// A caller that has announced itself as a FlexNet node and says nothing for so long gets the
/// prompt: a node sends its init at once, and one that comes later makes the link a node's again.
pub(crate) const SILENT: u64 = 30_000;
/// Times the protocols and the links may have something for each other in one call.
const MAX_ROUNDS: usize = 1000;

/// The link to a neighbour.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Trunk {
    pub link: LinkId,
    /// The protocols that have been told that it is up.
    pub flexnet: bool,
    pub netrom: bool,
    /// Set up by this node, and not anew by the neighbour since.
    #[serde(default)]
    pub ours: bool,
}

impl Trunk {
    fn new(link: LinkId, ours: bool) -> Trunk {
        Trunk { link, flexnet: false, netrom: false, ours }
    }
}

impl Node {
    /// Gives the protocols their part of the settings.
    pub(crate) fn configure_protocols(&mut self, now: u64) {
        let c = &self.config;
        let Some(call) = c.call() else {
            self.flexnet.configure(now, flexnet::Settings::default(), BTreeMap::new(), &[]);
            return self.netrom.configure(now, None, BTreeMap::new(), BTreeMap::new());
        };
        // (without layer 2 of its own a port has only stations)
        let place = |l: &crate::config::Link| {
            let p = c.by_number(l.port).filter(|p| !p.access || l.kind == LinkKind::Local)?;
            Some(Neighbour { port: p.port, call: l.call })
        };
        let (mut peers, mut partners) = (BTreeMap::new(), BTreeMap::new());
        for l in &c.links {
            let own = c.calls.contains(&l.call);
            // (a station behind one of the node's calls is only shown: others know the node)
            let shown = !own || l.kind == LinkKind::Local && c.station(l.call).is_some();
            let Some(n) = place(l).filter(|_| shown) else { continue };
            let kind = match l.kind {
                LinkKind::FlexNet => PeerKind::FlexNet,
                LinkKind::Local => PeerKind::Local { cost: self.local_cost(n) },
                LinkKind::NetRom | LinkKind::Inp3 => {
                    let inp3 = l.kind == LinkKind::Inp3;
                    partners.insert(n, netrom::PeerConfig { quality: l.number, inp3 });
                    continue;
                }
            };
            let high = l.number.unwrap_or(l.call.ssid());
            peers.insert(n, flexnet::PeerConfig { kind, high, option: l.option });
        }
        let on_air = || c.ports.iter().filter(|p| !p.access);
        let find: Vec<Port> = on_air().filter(|p| p.find).map(|p| p.port).collect();
        let s = flexnet::Settings {
            call,
            low: call.ssid(),
            high: c.calls.iter().map(|c| c.ssid()).fold(c.ssid_high, u8::max),
            horizon: c.horizon,
            compression: true,
        };
        self.flexnet.configure(now, s, peers, &find);
        let s = (!c.alias.is_empty()).then(|| netrom::Settings {
            call,
            alias: c.alias.clone(),
            program: c.program.clone(),
            nodes_minutes: c.nodes_minutes,
        });
        let port = |p: &crate::PortConfig| {
            let quality = if p.netrom { QUALITY } else { 0 };
            // a neighbour of the settings hears of the others by broadcasts, too
            let partner =
                |l: &crate::config::Link| l.kind == LinkKind::NetRom && l.port == p.number;
            let broadcast = p.netrom || c.links.iter().any(partner);
            (p.port, netrom::PortSettings { quality, broadcast })
        };
        self.netrom.configure(now, s, on_air().map(port).collect(), partners);
    }

    /// The digipeaters on the way to a neighbour, as the settings have them.
    pub(crate) fn way_to(&self, n: Neighbour) -> &[Callsign] {
        let at = |c: &Config, l: &crate::config::Link| {
            l.call == n.call && c.by_number(l.port).is_some_and(|p| p.port == n.port)
        };
        self.config.links.iter().find(|l| at(&self.config, l)).map_or(&[], |l| &l.via)
    }

    /// Whether the settings name the neighbour.
    pub(crate) fn in_settings(&self, n: Neighbour) -> bool {
        let number = self.config.port(n.port).map(|p| p.number);
        self.config.links.iter().any(|l| l.call == n.call && Some(l.port) == number)
    }

    /// Whether what comes from `src` over the stations `way`, the last one next to the node, is
    /// brought by a neighbour (or its own).
    pub(crate) fn is_brought(&self, port: Port, src: Callsign, way: &[Callsign]) -> bool {
        let number = self.config.port(port).map(|p| p.number);
        let last = way.last().copied().unwrap_or(src);
        // over the digipeaters the settings name: those are not neighbours themselves
        let over = |l: &&crate::config::Link| {
            let mut back = way.iter().rev().chain([&src]);
            Some(l.port) == number
                && l.via.iter().all(|v| back.next() == Some(v))
                && back.next() == Some(&l.call)
        };
        let n = Neighbour { port, call: last };
        self.is_neighbour(n) && !self.is_unconfirmed(n)
            || self.config.links.iter().any(|l| over(&l))
    }

    /// Whether a connect to the node from here is that of a neighbour.
    pub(crate) fn is_neighbour(&self, n: Neighbour) -> bool {
        self.flexnet.knows(n) || self.netrom.knows(n)
    }

    /// Whether the neighbour has only said that it is a FlexNet node: any station can.
    pub(crate) fn is_unconfirmed(&self, n: Neighbour) -> bool {
        self.flexnet.is_unconfirmed(n) && !self.netrom.knows(n)
    }

    /// Does what the protocols and the links have for each other, until nothing is left. Whether
    /// there was anything.
    pub(crate) fn settle(&mut self, now: Clock) -> bool {
        self.reroute();
        let mut busy = false;
        for _ in 0..MAX_ROUNDS {
            self.flush(now);
            let mut any = false;
            for a in std::mem::take(&mut self.actions) {
                any |= self.act(now, a);
            }
            for o in self.flexnet.take() {
                any = true;
                self.flexnet_out(now, o);
            }
            for o in self.netrom.take() {
                any = true;
                self.netrom_out(now, o);
            }
            if !any {
                break;
            }
            busy = true;
        }
        self.tell_compression();
        busy
    }

    /// Hands an action to the circuits if it is about one, else to the core. Whether it was.
    fn act(&mut self, now: Clock, a: Action) -> bool {
        let link = match &a {
            Action::Connect { link, port: Port::NETROM, .. } => {
                self.circuits.insert(*link);
                *link
            }
            Action::Accept { link }
            | Action::Refuse { link }
            | Action::Send { link, .. }
            | Action::SetRoom { link, .. }
            | Action::Disconnect { link, .. } => *link,
            _ => {
                self.out.push(a);
                return false;
            }
        };
        if !self.circuits.contains(&link) {
            self.out.push(a);
            return false;
        }
        match a {
            Action::Connect { link, my, peer, .. } => self.netrom.connect(now.ms, link, my, peer),
            Action::Accept { link } => self.netrom.accept(now.ms, link),
            Action::Refuse { link } => {
                self.circuits.remove(&link);
                self.netrom.refuse(now.ms, link);
            }
            Action::Send { link, pid, data } => {
                // (a circuit carries text only)
                let text = if pid == PID_TEXT { &data[..] } else { &[] };
                self.netrom.send(now.ms, link, text);
            }
            Action::SetRoom { link, frames } => self.netrom.set_room(now.ms, link, frames),
            Action::Disconnect { link, after_data } => {
                self.netrom.disconnect(now.ms, link, after_data)
            }
            Action::Dial { .. }
            | Action::SendFrame { .. }
            | Action::Compression { .. }
            | Action::Login { .. }
            | Action::UserLogin { .. }
            | Action::SetLogin { .. }
            | Action::Change { .. }
            | Action::Trace { .. }
            | Action::Mail(_) => {}
        }
        true
    }

    fn flexnet_out(&mut self, now: Clock, o: flexnet::Out) {
        match o {
            flexnet::Out::Send { to, data } => self.send_trunk(to, PID_FLEXNET, data),
            flexnet::Out::Open { to } => self.open_trunk(now, to),
            flexnet::Out::Close { to } => {
                if !self.close_trunk(to, false) {
                    self.flexnet.down(now.ms, to);
                }
            }
            flexnet::Out::Announce { port } => self.ui(port, "FLXNET", PID_FLEXNET, Vec::new()),
            flexnet::Out::Route { number, chain } => self.route_found(number, chain),
        }
    }

    fn netrom_out(&mut self, now: Clock, o: netrom::Out) {
        match o {
            netrom::Out::Send { to, data } => self.send_trunk(to, PID_NETROM, data),
            netrom::Out::Open { to } => self.open_trunk(now, to),
            netrom::Out::Close { to } => {
                // FlexNet keeps its links
                if self.flexnet.knows(to) || !self.close_trunk(to, true) {
                    if let Some(t) = self.trunks.get_mut(&to) {
                        t.netrom = false;
                    }
                    self.netrom.down(now.ms, to);
                }
            }
            netrom::Out::Broadcast { port, data } => self.ui(port, "NODES", PID_NETROM, data),
            netrom::Out::Route { number, chain } => self.route_found(number, chain),
            netrom::Out::Circuit(i) => {
                match i {
                    Input::Incoming { link, .. } => {
                        self.circuits.insert(link);
                    }
                    Input::Down { link, .. } => {
                        self.circuits.remove(&link);
                    }
                    _ => {}
                }
                self.happened(now, i);
            }
        }
    }

    fn send_trunk(&mut self, to: Neighbour, pid: u8, data: Vec<u8>) {
        if let Some(t) = self.trunks.get(&to) {
            self.push(t.link, pid, data);
        }
    }

    /// A frame without a link from the node itself.
    pub(crate) fn ui(&mut self, port: Port, to: &str, pid: u8, info: Vec<u8>) {
        let (Some(src), Some(dest)) = (self.config.call(), Callsign::parse(to)) else { return };
        let control = ax25::Unnumbered::Ui.into();
        let f = Frame { src, dest, control, v2: true, cmd: true, pid, info, ..Frame::default() };
        self.actions.push(Action::SendFrame { port, frame: f.encode() });
    }

    pub(crate) fn open_trunk(&mut self, now: Clock, to: Neighbour) {
        if let Some(t) = self.trunks.get(&to) {
            if self.links.get(&t.link).is_some_and(|l| l.up) {
                self.trunk_up(now, to);
            }
            // else: both are told once it is up, or cannot be set up
            return;
        }
        let (Some(my), true) = (self.config.call(), self.config.port(to.port).is_some()) else {
            self.flexnet.down(now.ms, to);
            return self.netrom.down(now.ms, to);
        };
        let link = self.new_link();
        let digi = |&call: &Callsign| Digi { call, repeated: false };
        let via = self.way_to(to).iter().map(digi).collect();
        let l = self.link(now, to.port, to.call, Role::Trunk(to));
        self.links.insert(link, l);
        self.trunks.insert(to, Trunk::new(link, true));
        self.actions.push(Action::Connect { link, port: to.port, my, peer: to.call, via });
    }

    /// A neighbour connects to the node.
    pub(crate) fn take_trunk(&mut self, now: Clock, link: LinkId, from: Neighbour, mut l: Link) {
        // the link before has gone without the node having heard of it
        if let Some(old) = self.trunks.get(&from).map(|t| t.link) {
            self.end(old, false);
            self.renewed.remove(&from);
            self.trunk_down(now, from);
            if let Some(l) = self.links.get_mut(&old) {
                l.role = Role::Gone;
            }
        }
        l.role = Role::Trunk(from);
        l.up = true;
        self.links.insert(link, l);
        self.trunks.insert(from, Trunk::new(link, false));
        self.actions.push(Action::Accept { link });
        // (given up with the link before)
        if !self.is_neighbour(from) {
            self.flexnet.announced(now.ms, from);
        }
        if self.is_neighbour(from) {
            self.trunk_up(now, from);
        } else {
            self.trunk_is_visitor(now, from);
        }
    }

    /// The link a neighbour has set up and on which it has not shown itself to be a node yet,
    /// though it has said so: it may be a user's. With the time since when it waits.
    fn doubtful(&self, n: Neighbour) -> Option<u64> {
        let t = self.trunks.get(&n).filter(|t| !t.ours)?;
        let runs = self.links.get(&t.link).is_some_and(|l| !l.ending && !l.ended);
        self.flexnet.unconfirmed_since(n).filter(|_| runs && !self.netrom.knows(n))
    }

    /// Callers that have announced themselves as nodes and say nothing get the prompt. Returns
    /// when the next one does.
    pub(crate) fn greet_silent(&mut self, now: Clock) -> Option<u64> {
        let all = self.trunks.keys().filter_map(|n| Some((self.doubtful(*n)? + SILENT, *n)));
        let (due, later): (Vec<_>, Vec<_>) = all.partition(|(t, _)| *t <= now.ms);
        for (_, n) in due {
            self.trunk_is_visitor(now, n);
        }
        later.into_iter().map(|(t, _)| t).min()
    }

    /// A caller that has announced itself as a node is a user, and gets the prompt if it may
    /// have it.
    fn trunk_is_visitor(&mut self, now: Clock, n: Neighbour) {
        let Some(link) = self.trunks.remove(&n).map(|t| t.link) else { return };
        self.renewed.remove(&n);
        self.flexnet.is_no_node(now.ms, n);
        let Some(l) = self.links.get_mut(&link) else { return };
        l.out.clear();
        l.role = Role::Gone;
        let way = l.way.clone();
        if !self.admits(n.port, n.call, &way) {
            self.refused += 1;
            return self.end(link, false);
        }
        if let Some(l) = self.links.get_mut(&link) {
            l.role = Role::Session(Session::new(now.ms));
        }
        self.taken += 1;
        self.greet(link);
    }

    /// Tells the protocols that have not heard of it that the link is up.
    pub(crate) fn trunk_up(&mut self, now: Clock, n: Neighbour) {
        let (flexnet, netrom) = (self.flexnet.knows(n), self.netrom.knows(n));
        let Some(t) = self.trunks.get_mut(&n) else { return };
        let (flexnet, netrom) = (flexnet && !t.flexnet, netrom && !t.netrom);
        t.flexnet |= flexnet;
        t.netrom |= netrom;
        if flexnet {
            self.flexnet.up(now.ms, n);
        }
        if netrom {
            self.netrom.up(now.ms, n);
        }
    }

    /// The link to a neighbour has ended, or could not be set up.
    pub(crate) fn trunk_down(&mut self, now: Clock, n: Neighbour) {
        self.trunks.remove(&n);
        self.flexnet.down(now.ms, n);
        self.netrom.down(now.ms, n);
        if self.renewed.remove(&n) {
            self.open_trunk(now, n);
        }
    }

    /// A visitor turns out to be a node the settings do not name.
    pub(crate) fn visitor_is_node(&mut self, now: Clock, link: LinkId, pid: u8, data: &[u8]) {
        let Some(l) = self.links.get_mut(&link) else { return };
        // (the convers would keep the user for ever, the mailbox as well)
        if l.session().is_some_and(|s| s.convers || s.mail) {
            return;
        }
        let n = Neighbour { port: l.port, call: l.peer };
        let open = self.config.port(n.port).is_some_and(|p| match pid {
            PID_FLEXNET => p.find,
            _ => p.netrom && !self.config.alias.is_empty(),
        });
        // (one that comes over digipeaters is none)
        if !open || !l.way.is_empty() || self.trunks.contains_key(&n) {
            return;
        }
        if pid == PID_FLEXNET {
            // as if it had said so before
            self.flexnet.announced(now.ms, n);
            if !self.flexnet.knows(n) {
                return;
            }
        }
        l.role = Role::Trunk(n);
        l.out.clear();
        // (the visitor may have been held)
        self.actions.push(Action::SetRoom { link, frames: QUEUE });
        self.trunks.insert(n, Trunk::new(link, false));
        self.trunk_up(now, n);
        self.trunk_data(now, n, pid, data);
    }

    /// Ends the link to a neighbour, `after_data`: once what waits has been sent. False: there is none.
    pub(crate) fn close_trunk(&mut self, n: Neighbour, after_data: bool) -> bool {
        let Some(link) = self.trunks.get(&n).map(|t| t.link) else { return false };
        self.end(link, after_data);
        true
    }

    pub(crate) fn trunk_data(&mut self, now: Clock, n: Neighbour, pid: u8, data: &[u8]) {
        match pid {
            PID_NETROM => {
                // the first NET/ROM frame of a neighbour known by FlexNet only so far
                if self.trunks.get(&n).is_some_and(|t| !t.netrom) {
                    self.netrom.up(now.ms, n);
                    let knows = self.netrom.knows(n);
                    if let Some(t) = self.trunks.get_mut(&n) {
                        t.netrom = knows;
                    }
                }
                self.netrom.received(now.ms, n, data);
            }
            // the line of a user
            PID_TEXT
                if !data.is_empty() && !FlexNet::is_init(data) && self.doubtful(n).is_some() =>
            {
                let Some(link) = self.trunks.get(&n).map(|t| t.link) else { return };
                self.trunk_is_visitor(now, n);
                self.data(now, link, pid, data.to_vec());
            }
            PID_FLEXNET | PID_TEXT => {
                self.flexnet.received(now.ms, n, pid == PID_TEXT, data);
            }
            _ => {}
        }
    }

    /// The I frames of a link between nodes that wait: those of the node, and those the core
    /// has and the neighbour has not acknowledged.
    pub(crate) fn trunk_room(&mut self, now: Clock, link: LinkId) {
        let Some(l) = self.links.get(&link) else { return };
        let Role::Trunk(n) = l.role else { return };
        let waiting = l.out.len() + l.most.saturating_sub(l.room);
        self.flexnet.waiting(now.ms, n, waiting);
        self.netrom.waiting(now.ms, n, waiting);
    }

    /// What another node tells everybody on a port.
    pub(crate) fn overheard(&mut self, now: Clock, port: Port, f: &Frame) {
        // (only from a direct neighbour)
        let access = self.config.is_access(port);
        let locked = self.is_locked(port, f.src);
        if f.kind() != ax25::FrameKind::UI || !f.via.is_empty() || access || locked {
            return;
        }
        let from = Neighbour { port, call: f.src };
        if self.is_blocked(port, f.src) && !self.in_settings(from) {
            return;
        }
        match (f.pid, f.dest.call()) {
            (PID_FLEXNET, "FLXNET") if self.config.port(port).is_some_and(|p| p.find) => {
                self.flexnet.announced(now.ms, from);
            }
            // (X)NET sends its broadcast to a neighbour of its list alone
            (PID_NETROM, dest) if dest == "NODES" || self.config.calls.contains(&f.dest) => {
                self.netrom.broadcast(now.ms, from, &f.info);
            }
            _ => {}
        }
    }

    /// Tells the core with which neighbours header compression is agreed.
    fn tell_compression(&mut self) {
        let mut all: BTreeMap<Port, BTreeSet<Callsign>> = BTreeMap::new();
        for n in self.flexnet.compressed() {
            all.entry(n.port).or_default().insert(n.call);
        }
        if all == self.compressed {
            return;
        }
        let ports: BTreeSet<Port> = all.keys().chain(self.compressed.keys()).copied().collect();
        for port in ports {
            let calls = all.get(&port);
            if calls != self.compressed.get(&port) {
                let calls = calls.into_iter().flatten().copied().collect();
                self.out.push(Action::Compression { port, calls });
            }
        }
        self.compressed = all;
    }
}
