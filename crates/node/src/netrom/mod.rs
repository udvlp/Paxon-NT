//! NET/ROM: the node knows other nodes and the ways to them, passes their packets on, and has
//! circuits to them, on links with PID 0xCF. No I/O and no clock: the node hands in what comes
//! from its neighbours and does what [`NetRom::take`] returns.
//!
//! Ways come from NODES broadcasts (UI frames with qualities) and, over the link to a neighbour
//! set up for it, with INP3 (measured times). [`table`] says which way wins. A neighbour is one
//! of the settings, or one heard on a port that takes others. INP3 is spoken with neighbours of
//! the settings only, and their links are kept up; every other link is set up when there is
//! something to send and closed when nothing has come for a while.

mod circuit;
mod inp3;
mod table;
mod wire;

use std::collections::{BTreeMap, VecDeque};

use ax25::{Callsign, MAX_INFO};

use crate::{Input, LinkId, Neighbour, Port};
use circuit::{Circuits, Segment};
use inp3::{Back, Change, Inp3, Told};
use table::{Cost, ITSELF, LIFE, Table, Timed};
use wire::{Alias, Hop, MAX_HOPS, Packet, Rip, RoundTrip, UNREACHABLE};

const SECOND: u64 = 1_000;
const MINUTE: u64 = 60 * SECOND;
/// The quality of the link to a neighbour if neither it nor its port has one.
const QUALITY: u8 = 192;
/// The TTL of a new packet at most.
const LIFETIME: u8 = 30;
/// Neighbours that are not of the settings at most.
const MAX_LEARNED: usize = 100;
/// The first broadcast after the start, and the time between the frames of one.
const FIRST_BROADCAST: u64 = MINUTE;
const BROADCAST_GAP: u64 = 3 * SECOND;
/// A neighbour that sets its link up gets a broadcast so much later, once in so long.
const INTRODUCTION: u64 = 10 * SECOND;
const INTRODUCED: u64 = 60 * MINUTE;
/// The ageing step without broadcasts of our own (minutes).
const AGEING: u32 = 60;
/// Frames handed to a link ahead of its acknowledgements, and those that wait behind them.
const AHEAD: usize = 8;
const MAX_QUEUE: usize = 64;
/// With more frames waiting no better times are told, with more than the second no worse ones.
const QUIET: usize = 2;
const LOADED: usize = 15;
/// Better times gather for so long before they are told, worse ones for so long.
const BETTER_DELAY: u64 = 5 * SECOND;
const WORSE_DELAY: u64 = SECOND;
/// A link set up by us is closed when it has carried nothing for so long.
const IDLE: u64 = 15 * MINUTE;
/// A link that has lasted this long was a good one.
const STEADY: u64 = 5 * MINUTE;
/// The way back to a node that nobody has told a way to.
const TRAIL: u64 = 180 * MINUTE;
const MAX_TRAILS: usize = 200;
/// The answer to a recorded way takes no longer.
const RECORD: u64 = MINUTE;
const MAX_RECORDS: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    pub call: Callsign,
    /// Up to six characters.
    pub alias: String,
    /// "PaxNet4048", one word.
    pub program: String,
    /// Between two broadcasts; 0: none.
    pub nodes_minutes: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PortSettings {
    /// Of the links to neighbours found on the port; 0: only neighbours of the settings.
    pub quality: u8,
    /// Broadcasts go out here.
    pub broadcast: bool,
}

/// A neighbour of the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PeerConfig {
    /// None: that of the port.
    pub quality: Option<u8>,
    pub inp3: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Out {
    /// An I frame with PID 0xCF.
    Send { to: Neighbour, data: Vec<u8> },
    /// Set the link up; `up` or `down` follows.
    Open { to: Neighbour },
    /// The link is not needed any more, once what has been sent is through; `down` follows.
    Close { to: Neighbour },
    /// UI to NODES with PID 0xCF.
    Broadcast { port: Port, data: Vec<u8> },
    /// What happened on a circuit, as on any link of the node.
    Circuit(Input),
    /// The answer to [`NetRom::record`]: the nodes on the way there and back, the one where it
    /// turned with a `*`, `?` for some that do not take part. None: none came.
    Route { number: u32, chain: Option<String> },
}

/// Where packets to a node go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub neighbour: Neighbour,
    pub quality: u8,
    /// 100 ms; INP3 ways only.
    pub time: Option<u32>,
    pub hops: u8,
}

/// A node that is reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NodeInfo {
    pub alias: String,
    pub call: Callsign,
    pub via: Neighbour,
    pub quality: u8,
    pub hops: u8,
    /// 100 ms; INP3 ways only.
    pub time: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkState {
    Down,
    Connecting,
    /// Up, INP3 not yet.
    Waiting,
    Up,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NeighbourInfo {
    pub neighbour: Neighbour,
    pub alias: String,
    pub state: LinkState,
    /// Set up for INP3.
    pub inp3: bool,
    pub quality: u8,
    /// The time of the link once INP3 has measured it (100 ms).
    pub time: Option<u32>,
    /// The round trip as each side has measured it (100 ms).
    pub own: Option<u32>,
    pub other: Option<u32>,
    /// Nodes whose best way goes over it.
    pub nodes: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Link {
    #[default]
    Down,
    Opening,
    Up,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Peer {
    /// None: found by itself.
    config: Option<PeerConfig>,
    alias: Alias,
    link: Link,
    /// We have set the link up.
    ours: bool,
    /// When it came up, and carried a packet last.
    since: u64,
    active: u64,
    /// I frames of the link not acknowledged yet.
    waiting: usize,
    out: VecDeque<Vec<u8>>,
    /// The link could not be set up: until then its ways do not count.
    failing: Option<u64>,
    /// When it has got a broadcast of its own last.
    introduced: Option<u64>,
    /// How often in a row it has failed, and when the next try is due (INP3).
    failures: u32,
    retry: u64,
    /// Ageing steps left to one found by itself.
    left: u8,
    inp3: Inp3,
}

impl Peer {
    fn inp3(&self) -> bool {
        self.config.is_some_and(|c| c.inp3)
    }

    /// Frames that have not reached the neighbour yet.
    fn load(&self) -> usize {
        self.waiting + self.out.len()
    }
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct NetRom {
    /// None: switched off.
    settings: Option<Settings>,
    alias: Alias,
    ports: BTreeMap<Port, PortSettings>,
    peers: BTreeMap<Neighbour, Peer>,
    table: Table,
    circuits: Circuits,
    /// Where packets of nodes have come from that nobody has told a way to, and until when
    /// this counts.
    trails: BTreeMap<Callsign, (Neighbour, u64)>,
    next_age: u64,
    next_broadcast: Option<u64>,
    /// The rest of the broadcast going out, and when its next frame is due.
    broadcasts: VecDeque<Vec<u8>>,
    next_frame: u64,
    /// Recorded ways asked for: by their number on the air, that of the caller, until when.
    records: BTreeMap<u16, (u32, u64)>,
    record: u16,
    #[serde(skip)]
    out: Vec<Out>,
}

/// The destination of round trip texts.
fn round_trip_call() -> Option<Callsign> {
    Callsign::parse("L3RTT")
}

/// 10 ms to 100 ms.
fn tenths(time: impl Into<u32>) -> u32 {
    time.into().div_ceil(10)
}

impl NetRom {
    // -----------------------------------------------------------------------------------------
    // Settings

    /// Other settings; links and circuits stay as far as they can. None: off.
    pub fn configure(
        &mut self,
        now: u64,
        s: Option<Settings>,
        ports: BTreeMap<Port, PortSettings>,
        peers: BTreeMap<Neighbour, PeerConfig>,
    ) {
        let old = self.settings.take();
        if let Some(old) = &old
            && s.as_ref().is_none_or(|s| s.call != old.call)
        {
            self.stop(now, old.call);
        }
        let Some(mut s) = s.filter(|s| s.call.is_valid()) else { return };
        // one word each: the text that measures the round trip is split at blanks
        let word = s.alias.split_whitespace().next().unwrap_or(s.call.call());
        let alias = Alias::new(word.as_bytes());
        s.alias = alias.to_string();
        s.program = s.program.split_whitespace().collect();
        let own = s.call;
        let ageing = u64::from(if s.nodes_minutes > 0 { s.nodes_minutes } else { AGEING }) * MINUTE;
        let every = (s.nodes_minutes > 0).then_some(u64::from(s.nodes_minutes) * MINUTE);
        if old.is_none_or(|o| o.call != own) {
            self.circuits.start(now);
            self.next_age = now + ageing;
            self.next_broadcast = every.map(|_| now + FIRST_BROADCAST);
        } else {
            self.next_age = self.next_age.min(now + ageing);
            self.next_broadcast =
                every.map(|t| self.next_broadcast.unwrap_or(u64::MAX).min(now + t));
        }
        if self.alias != alias {
            self.alias = alias;
            for p in self.peers.values_mut() {
                p.inp3.told.remove(&own);
            }
            self.table.changed.insert(own);
        }
        self.settings = Some(s);
        self.ports = ports;
        if every.is_none() {
            self.broadcasts.clear();
        }
        let stays = |n: &Neighbour, p: &Peer| {
            peers.contains_key(n) || (p.config.is_none() && self.takes_others(n.port))
        };
        let gone = self.peers.iter().filter(|(n, p)| !stays(n, p));
        for (to, link) in gone.map(|(&n, p)| (n, p.link)).collect::<Vec<_>>() {
            self.out.extend((link != Link::Down).then_some(Out::Close { to }));
            self.remove(to);
        }
        for (n, c) in peers {
            if !n.call.is_valid() || n.call == own {
                continue;
            }
            let p = self.peers.entry(n).or_default();
            let was = p.inp3();
            p.config = Some(c);
            if was != c.inp3 {
                let up = p.link == Link::Up;
                self.table.drop_ways(n, true, true);
                if up {
                    self.begin(now, n);
                }
            }
        }
        for n in self.peers.keys().copied().collect::<Vec<_>>() {
            self.update(now, n);
            self.hear_itself(n);
        }
        self.settle(now);
    }

    fn stop(&mut self, now: u64, own: Callsign) {
        self.circuits.stop();
        self.send_segments(now, own);
        for (&to, p) in &self.peers {
            self.out.extend((p.link != Link::Down).then_some(Out::Close { to }));
        }
        for (_, (number, _)) in std::mem::take(&mut self.records) {
            self.out.push(Out::Route { number, chain: None });
        }
        self.peers.clear();
        self.trails.clear();
        self.broadcasts.clear();
        self.table = Table::default();
    }

    fn own(&self) -> Option<Callsign> {
        self.settings.as_ref().map(|s| s.call)
    }

    fn takes_others(&self, port: Port) -> bool {
        self.ports.get(&port).is_some_and(|p| p.quality > 0)
    }

    // -----------------------------------------------------------------------------------------
    // Neighbours

    /// Takes a neighbour that is not of the settings, if the port allows it. False: it is none.
    fn learn(&mut self, now: u64, n: Neighbour) -> bool {
        if self.peers.contains_key(&n) {
            return true;
        }
        let learned = self.peers.values().filter(|p| p.config.is_none()).count();
        let ok = self.own().is_some_and(|own| own != n.call) && n.call.is_valid();
        if !ok || !self.takes_others(n.port) || learned >= MAX_LEARNED {
            return false;
        }
        self.peers.insert(n, Peer { left: LIFE, ..Peer::default() });
        self.update(now, n);
        true
    }

    fn remove(&mut self, n: Neighbour) {
        self.peers.remove(&n);
        self.table.set_cost(n, None);
        self.trails.retain(|_, t| t.0 != n);
    }

    /// The link to the neighbour is up, whoever has set it up.
    pub fn up(&mut self, now: u64, from: Neighbour) {
        if self.learn(now, from) {
            self.begin(now, from);
            self.settle(now);
        }
    }

    /// The link starts, or starts anew.
    fn begin(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n) else { return };
        match p.link {
            Link::Up if !p.inp3() => {}
            // what the neighbour told and was told is void
            Link::Up => self.table.drop_ways(n, true, true),
            _ => {
                p.ours = p.link == Link::Opening;
                (p.link, p.since, p.active) = (Link::Up, now, now);
                // (X)NET sets the link up on hearing a broadcast, and takes ways only from
                // one that comes after that
                let due = p.introduced.is_none_or(|t| t + INTRODUCED <= now);
                if !p.ours && !p.inp3() && due {
                    p.introduced = Some(now);
                    if let Some(next) = &mut self.next_broadcast {
                        *next = (*next).min(now + INTRODUCTION);
                    }
                }
            }
        }
        (p.waiting, p.failing, p.inp3) = (0, None, Inp3::default());
        self.update(now, n);
        self.hear_itself(n);
        self.probe(now, n);
        self.pump(n);
    }

    /// The neighbour has set the link up again (SABM on the link).
    pub fn restarted(&mut self, now: u64, from: Neighbour) {
        // (one FlexNet has a link with is no neighbour here yet)
        if self.knows(from) {
            self.up(now, from);
        }
    }

    /// The link has ended, or could not be set up.
    pub fn down(&mut self, now: u64, from: Neighbour) {
        let Some(p) = self.peers.get_mut(&from) else { return };
        let failed = p.link == Link::Opening;
        match p.link {
            Link::Down => return,
            Link::Up if now - p.since >= STEADY => p.failures = 0,
            _ => p.failures += 1,
        }
        let wait = match p.failures {
            0 => 10 * SECOND,
            1 => MINUTE,
            _ => 3 * MINUTE,
        };
        (p.link, p.ours, p.waiting, p.retry) = (Link::Down, false, 0, now + wait);
        // its ways do not count for a while, unless it is heard
        p.failing = failed.then_some(p.retry);
        p.inp3 = Inp3::default();
        let queue = std::mem::take(&mut p.out);
        let (inp3, forgotten) = (p.inp3(), p.config.is_none() && p.left == 0);
        self.update(now, from);
        if inp3 {
            self.table.drop_ways(from, true, true);
        }
        if forgotten {
            self.remove(from);
        }
        // the packets take another way, if there is one
        for s in queue {
            if let Some(dest) = Packet::parse(&s).map(|p| p.dest)
                && Some(dest) != round_trip_call()
                && let Some((via, _)) = self.way(dest, None)
            {
                self.transmit(now, via, s);
            }
        }
        self.settle(now);
        // nobody has to wait for a connect that leads nowhere
        let mut circuits = std::mem::take(&mut self.circuits);
        circuits.unreachable(now, |c| self.way(c, None).is_some());
        self.circuits = circuits;
        self.settle(now);
    }

    /// I frames of the link not acknowledged yet.
    pub fn waiting(&mut self, now: u64, to: Neighbour, frames: usize) {
        let Some(p) = self.peers.get_mut(&to) else { return };
        p.waiting = frames;
        if std::mem::take(&mut p.inp3.blocked) {
            p.inp3.due = Some(now);
        }
        self.pump(to);
        self.settle(now);
    }

    /// Whether this is a neighbour: of the settings, or found by itself.
    pub fn knows(&self, n: Neighbour) -> bool {
        self.peers.contains_key(&n)
    }

    /// Brings what the table knows of a link up to date, and what INP3 begins or ends with.
    fn update(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get(&n) else { return };
        let port = self.ports.get(&n.port).map(|p| p.quality).filter(|&q| q > 0);
        let quality = p.config.and_then(|c| c.quality).or(port).unwrap_or(QUALITY);
        let time = p.inp3.time();
        let had = self.table.time(n).is_some();
        self.table.set_cost(n, Some(Cost { quality, time, failing: p.failing.is_some() }));
        if time.is_some() == had {
            return;
        }
        let (alias, own) = (p.alias, self.own());
        let Some(p) = self.peers.get_mut(&n) else { return };
        (p.inp3.due, p.inp3.blocked) = (None, false);
        p.inp3.told.clear();
        p.inp3.pending.clear();
        if time.is_some() {
            self.table.drop_ways(n, true, false);
            if !self.table.is_told(n, n.call) {
                let itself = Timed { time: 0, hops: 1, options: wire::alias_option(alias) };
                self.table.tell(n, n.call, Some(itself));
            }
            for call in self.table.calls().chain(own) {
                p.inp3.look(call, now);
            }
        } else {
            self.table.drop_ways(n, false, true);
            self.hear_itself(n);
        }
    }

    /// A neighbour of the settings is a node itself, whether it says so or not. With INP3 only
    /// while the link is up, until the time of the link is known.
    fn hear_itself(&mut self, n: Neighbour) {
        let Some(p) = self.peers.get(&n).filter(|p| p.config.is_some()) else { return };
        if !p.inp3() || (p.link == Link::Up && p.inp3.time().is_none()) {
            self.table.hear(n, n.call, p.alias, ITSELF, false);
        }
    }

    // -----------------------------------------------------------------------------------------
    // Links

    /// Hands a frame to the link, or keeps it until there is one that takes it.
    fn transmit(&mut self, now: u64, to: Neighbour, data: Vec<u8>) {
        let Some(p) = self.peers.get_mut(&to) else { return };
        p.active = now;
        // too much waits already: the packet is lost, the circuit it belongs to will notice
        if p.out.len() < MAX_QUEUE {
            p.out.push_back(data);
        }
        if p.link == Link::Down {
            p.link = Link::Opening;
            self.out.push(Out::Open { to });
        }
        self.pump(to);
    }

    fn pump(&mut self, to: Neighbour) {
        let Some(p) = self.peers.get_mut(&to).filter(|p| p.link == Link::Up) else { return };
        while p.waiting < AHEAD
            && let Some(data) = p.out.pop_front()
        {
            p.waiting += 1;
            self.out.push(Out::Send { to, data });
        }
    }

    /// Hands a frame of INP3 to the link, ahead of the packets.
    fn urgent(&mut self, to: Neighbour, data: Vec<u8>) {
        let Some(p) = self.peers.get_mut(&to).filter(|p| p.link == Link::Up) else { return };
        if p.waiting < MAX_QUEUE {
            p.waiting += 1;
            self.out.push(Out::Send { to, data });
        }
    }

    /// The next neighbour for packets to a node, and the hops there if they are known.
    fn way(&self, dest: Callsign, not: Option<Neighbour>) -> Option<(Neighbour, Option<u8>)> {
        if let Some(w) = self.table.best(dest, not) {
            return Some((w.via, w.measured.then_some(w.hops)));
        }
        let (via, _) = self.trails.get(&dest)?;
        let works = self.peers.get(via).is_some_and(|p| p.failing.is_none());
        (works && Some(*via) != not).then_some((*via, None))
    }

    /// Packets of our own.
    fn send_segments(&mut self, now: u64, own: Callsign) {
        for s in std::mem::take(&mut self.circuits.out.segments) {
            let Some((via, hops)) = self.way(s.to, None) else { continue };
            let Segment { to: dest, index, id, tx, rx, op, data } = s;
            let ttl = hops.map_or(LIFETIME, |h| (2 * h + 8).min(LIFETIME));
            let p = Packet { src: own, dest, ttl, index, id, tx, rx, op, data: &data };
            self.transmit(now, via, p.encode());
        }
        self.pass_events();
    }

    fn pass_events(&mut self) {
        let events = std::mem::take(&mut self.circuits.out.events);
        self.out.extend(events.into_iter().map(Out::Circuit));
    }

    // -----------------------------------------------------------------------------------------
    // What comes in

    /// An I frame with PID 0xCF.
    pub fn received(&mut self, now: u64, from: Neighbour, data: &[u8]) {
        if !self.learn(now, from) {
            return;
        }
        if self.peers.get(&from).is_some_and(|p| p.link != Link::Up) {
            self.begin(now, from);
        }
        if data.first() == Some(&wire::ROUTES) {
            self.routes(now, from, data);
        } else {
            self.packet(now, from, data);
        }
        self.settle(now);
    }

    fn packet(&mut self, now: u64, from: Neighbour, data: &[u8]) {
        let (Some(own), Some(p)) = (self.own(), Packet::parse(data)) else { return };
        if p.ttl == 0 {
            return;
        }
        if Some(p.dest) == round_trip_call() {
            return self.round_trip(now, from, own, &p, data);
        }
        // one of our own that has gone round in a circle
        if p.src == own {
            return;
        }
        if let Some(n) = self.peers.get_mut(&from) {
            n.active = now;
        }
        if self.table.best(p.src, None).is_none() {
            self.trail(now, p.src, from);
        }
        if p.is_record() {
            self.recorded(now, from, own, &p);
        } else if p.dest == own {
            self.circuits.received(now, own, &p);
        } else if p.ttl > 1
            && let Some((via, _)) = self.way(p.dest, Some(from))
        {
            self.transmit(now, via, wire::with_ttl(data, p.ttl - 1));
        }
    }

    /// Notes the way back to a node nobody has told a way to.
    fn trail(&mut self, now: u64, src: Callsign, from: Neighbour) {
        if self.trails.len() >= MAX_TRAILS && !self.trails.contains_key(&src) {
            let oldest = self.trails.iter().min_by_key(|(_, t)| t.1).map(|(&c, _)| c);
            oldest.map(|c| self.trails.remove(&c));
        }
        self.trails.insert(src, (from, now + TRAIL));
    }

    /// A NODES broadcast.
    pub fn broadcast(&mut self, now: u64, from: Neighbour, data: &[u8]) {
        let Some((alias, entries)) = wire::parse_broadcast(data) else { return };
        let Some(own) = self.own().filter(|_| self.learn(now, from)) else { return };
        let Some(p) = self.peers.get_mut(&from) else { return };
        // it is there
        (p.alias, p.left, p.failing) = (alias, LIFE, None);
        let (inp3, up, ages) = (p.inp3(), p.link == Link::Up, p.config.is_none());
        let measured = p.inp3.time().is_some();
        if inp3 && p.link == Link::Down {
            p.retry = now;
        }
        self.update(now, from);
        // INP3 says more; a link that is down reaches nothing
        if !measured && (up || !inp3) {
            self.table.hear(from, from.call, alias, ITSELF, ages);
            for e in entries.iter().filter(|e| e.call != own && e.call != from.call) {
                // a way back to us is none
                let told = if e.via == own { 0 } else { e.quality };
                self.table.hear(from, e.call, e.alias, told.into(), true);
            }
        }
        self.settle(now);
    }

    // -----------------------------------------------------------------------------------------
    // INP3

    /// Sends the text that measures the round trip, if it is time.
    fn probe(&mut self, now: u64, n: Neighbour) {
        let (Some(s), Some(p)) = (&self.settings, self.peers.get_mut(&n)) else { return };
        let Some(dest) = round_trip_call().filter(|_| p.inp3() && p.link == Link::Up) else {
            return;
        };
        if let Some(text) = p.inp3.probe(now, &s.alias, &s.program) {
            let (src, op, data) = (s.call, wire::INFO, &text.encode()[..]);
            let packet = Packet { src, dest, ttl: 2, index: 0, id: 0, tx: 0, rx: 0, op, data };
            self.urgent(n, packet.encode());
        }
    }

    /// A text that measures the round trip: the own one back, or one of the neighbour.
    fn round_trip(&mut self, now: u64, from: Neighbour, own: Callsign, p: &Packet, raw: &[u8]) {
        let Some(text) = RoundTrip::parse(p.data) else { return };
        if p.src != own {
            self.urgent(from, wire::with_ttl(raw, p.ttl - 1));
        }
        let Some(peer) = self.peers.get_mut(&from).filter(|p| p.inp3()) else { return };
        let mut horizon = false;
        if p.src == own {
            if peer.inp3.back(now, &text) == Back::Unknown {
                return;
            }
        } else {
            if !text.alias.is_empty() {
                peer.alias = Alias::new(text.alias.as_bytes());
            }
            horizon = peer.inp3.heard(&text);
        }
        self.update(now, from);
        if horizon && let Some(p) = self.peers.get_mut(&from).filter(|p| p.inp3.time().is_some()) {
            self.table.calls().for_each(|c| p.inp3.look(c, now));
        }
    }

    /// A RIF.
    fn routes(&mut self, now: u64, from: Neighbour, data: &[u8]) {
        let Some(own) = self.own() else { return };
        let Some(p) = self.peers.get_mut(&from).filter(|p| p.inp3()) else { return };
        p.inp3.speaks();
        for Rip { call, hops, time, options } in wire::parse_rif(data) {
            if call != own {
                self.table.tell(from, call, Some(Timed { time, hops, options }));
            }
        }
        self.update(now, from);
    }

    /// What the neighbour is told of a node; None: that it is not reached from here.
    fn offer(&self, to: Neighbour, call: Callsign) -> Option<(u16, u8)> {
        if self.own() == Some(call) {
            return Some((1, 1));
        }
        let w = self.table.best(call, None).filter(|w| w.fresh)?;
        // not back to where the way goes, and not beyond what the neighbour wants to know
        let (time, hops) = (w.time + 1, w.hops + 1);
        let link = self.table.time(to)?;
        let limit = self.peers.get(&to)?.inp3.horizon().min(UNREACHABLE - 1);
        let ok = w.via != to && call != to.call && hops < MAX_HOPS;
        (ok && time.saturating_add(link) <= limit).then_some((time, hops))
    }

    /// Marks the nodes that have changed for all neighbours with INP3.
    fn spread(&mut self, now: u64) {
        let changed = std::mem::take(&mut self.table.changed);
        if changed.is_empty() {
            return;
        }
        let speakers = self.speakers();
        for call in changed {
            let options = !speakers.is_empty() && !self.options(call).is_empty();
            for &n in &speakers {
                let offer = self.offer(n, call).map(|o| o.0);
                let Some(p) = self.peers.get_mut(&n) else { continue };
                let wait = match p.inp3.compare(call, offer, options) {
                    Change::None => continue,
                    Change::Lost => 0,
                    Change::Worse => WORSE_DELAY,
                    Change::Better => BETTER_DELAY,
                };
                p.inp3.look(call, now + wait);
            }
        }
    }

    fn speakers(&self) -> Vec<Neighbour> {
        let ready = |p: &Peer| p.link == Link::Up && p.inp3.time().is_some();
        self.peers.iter().filter(|(_, p)| ready(p)).map(|(&n, _)| n).collect()
    }

    fn options(&self, call: Callsign) -> Vec<u8> {
        match self.own() == Some(call) {
            true => wire::alias_option(self.alias),
            false => self.table.options(call),
        }
    }

    /// Tells the neighbour what has changed: first what is lost or worse.
    fn tell(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n).filter(|p| p.inp3.due.is_some_and(|t| t <= now))
        else {
            return;
        };
        p.inp3.due = None;
        let pending = std::mem::take(&mut p.inp3.pending);
        let (mut bad, mut good) = (VecDeque::new(), VecDeque::new());
        for call in pending {
            let offer = self.offer(n, call);
            let options = self.options(call);
            let Some(p) = self.peers.get(&n) else { return };
            let change = p.inp3.compare(call, offer.map(|o| o.0), !options.is_empty());
            let (time, hops) = offer.unwrap_or((UNREACHABLE, MAX_HOPS));
            // options go along once, with the first time told
            let known = p.inp3.told.get(&call).is_some_and(|t| t.options) || offer.is_none();
            let options = if known { Vec::new() } else { options };
            let rip = Rip { call, hops, time, options };
            match change {
                Change::None => {}
                Change::Lost | Change::Worse => bad.push_back(rip),
                Change::Better => good.push_back(rip),
            }
        }
        loop {
            let Some(p) = self.peers.get_mut(&n) else { return };
            let load = p.load();
            let mut frame = vec![wire::ROUTES];
            loop {
                let from = match bad.is_empty() {
                    false if load < LOADED => &mut bad,
                    true if load <= QUIET => &mut good,
                    _ => break,
                };
                let fits = |r: &mut Rip| frame.len() + r.options.len() + 11 <= MAX_INFO;
                let Some(rip) = from.pop_front_if(fits) else { break };
                if rip.time == UNREACHABLE {
                    p.inp3.told.remove(&rip.call);
                } else {
                    let old = p.inp3.told.get(&rip.call).is_some_and(|t| t.options);
                    let told = Told { time: rip.time, options: old || !rip.options.is_empty() };
                    p.inp3.told.insert(rip.call, told);
                }
                wire::put_rip(&mut frame, &rip);
            }
            if frame.len() == 1 {
                break;
            }
            self.urgent(n, frame);
        }
        // the rest when the link has carried this
        if let Some(p) = self.peers.get_mut(&n) {
            p.inp3.blocked = !bad.is_empty() || !good.is_empty();
            p.inp3.pending.extend(bad.into_iter().chain(good).map(|r| r.call));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Recorded ways

    /// Has the way to a node recorded; [`Out::Route`] with `number` follows. False: no way is
    /// known.
    pub fn record(&mut self, now: u64, number: u32, to: Callsign) -> bool {
        let Some(own) = self.own().filter(|&own| own != to) else { return false };
        let Some((via, hops)) = self.way(to, None) else { return false };
        if self.records.len() >= MAX_RECORDS {
            return false;
        }
        self.record = self.record.wrapping_add(1);
        self.records.insert(self.record, (number, now + RECORD));
        // there and back; each writes down the TTL it has got the packet with
        let ttl = 2 * hops.map_or(LIFETIME, |h| (2 * h + 8).min(LIFETIME));
        let mut data = Vec::new();
        wire::put_hop(&mut data, Hop { call: own, ttl, turned: false });
        let [tx, rx] = self.record.to_le_bytes();
        let op = wire::EXTENSION;
        let (src, dest, ttl) = (own, to, ttl - 1);
        let p = Packet { src, dest, ttl, index: 0, id: 1, tx, rx, op, data: &data };
        self.transmit(now, via, p.encode());
        self.settle(now);
        true
    }

    /// A packet that records its way: we add ourselves; it turns at its destination, or where
    /// the way ends.
    fn recorded(&mut self, now: u64, from: Neighbour, own: Callsign, p: &Packet) {
        let Some(hops) = wire::parse_hops(p.data) else { return };
        let turned = hops.iter().any(|h| h.turned);
        if p.dest == own && turned {
            let number = u16::from_le_bytes([p.tx, p.rx]);
            if hops.first().is_some_and(|h| h.call == own)
                && let Some((number, _)) = self.records.remove(&number)
            {
                self.out.push(Out::Route { number, chain: Some(chain(&hops)) });
            }
            return;
        }
        if p.ttl <= 1 || p.data.len() + wire::HOP > wire::MAX_DATA {
            return;
        }
        let onwards = (p.dest != own).then(|| self.way(p.dest, Some(from))).flatten();
        let (src, dest, via) = match onwards {
            Some((via, _)) => (p.src, p.dest, via),
            None if !turned => (p.dest, p.src, from),
            None => return,
        };
        let mut data = p.data.to_vec();
        wire::put_hop(&mut data, Hop { call: own, ttl: p.ttl, turned: onwards.is_none() });
        self.transmit(now, via, Packet { src, dest, ttl: p.ttl - 1, data: &data, ..*p }.encode());
    }

    // -----------------------------------------------------------------------------------------
    // Circuits

    /// Connects `user` to the node `to`.
    pub fn connect(&mut self, now: u64, link: LinkId, user: Callsign, to: Callsign) {
        // a user may try a neighbour that did not answer lately
        if self.way(to, None).is_none()
            && let Some(w) = self.table.any(to)
            && let Some(p) = self.peers.get_mut(&w.via)
        {
            p.failing = None;
            self.update(now, w.via);
        }
        match self.own().filter(|&own| own != to && self.way(to, None).is_some()) {
            Some(own) => self.circuits.connect(now, link, user, to, own),
            None => self.circuits.fail(link),
        }
        self.settle(now);
    }

    /// Takes an incoming circuit.
    pub fn accept(&mut self, now: u64, link: LinkId) {
        self.circuits.accept(now, link);
        self.settle(now);
    }

    /// Turns an incoming circuit away; its number means nothing any more.
    pub fn refuse(&mut self, now: u64, link: LinkId) {
        self.circuits.refuse(now, link);
        self.settle(now);
    }

    /// A message, 256 bytes at most.
    pub fn send(&mut self, now: u64, link: LinkId, data: &[u8]) {
        self.circuits.send(now, link, data);
        self.settle(now);
    }

    /// Whether the node takes messages from the circuit; with 0 the other node is held once it
    /// has sent more.
    pub fn set_room(&mut self, now: u64, link: LinkId, frames: usize) {
        self.circuits.set_room(now, link, frames);
        self.settle(now);
    }

    /// Ends a circuit, `after_data`: when everything has arrived. An incoming one not accepted
    /// yet is refused.
    pub fn disconnect(&mut self, now: u64, link: LinkId, after_data: bool) {
        self.circuits.disconnect(now, link, after_data);
        self.settle(now);
    }

    // -----------------------------------------------------------------------------------------
    // What is known

    /// The way to a node; one whose link could not be set up lately if there is no other.
    pub fn route(&self, to: Callsign) -> Option<Route> {
        let w = self.table.any(to)?;
        let time = w.measured.then(|| tenths(w.time));
        Some(Route { neighbour: w.via, quality: w.quality, time, hops: w.hops })
    }

    /// The node with this alias; of several the nearest.
    pub fn by_alias(&self, alias: &str) -> Option<Callsign> {
        let alias = alias.trim();
        let named = |c: &Callsign| {
            let a = self.table.alias(*c);
            !a.is_empty() && a.bytes().eq_ignore_ascii_case(alias.as_bytes())
        };
        let nodes = self.table.calls().filter(named);
        nodes.filter_map(|c| Some((self.table.any(c)?.time, c))).min().map(|(_, c)| c)
    }

    pub fn nodes(&self) -> impl Iterator<Item = NodeInfo> {
        self.table.iter().map(|(call, w)| NodeInfo {
            alias: self.table.alias(call).to_string(),
            call,
            via: w.via,
            quality: w.quality,
            hops: w.hops,
            time: w.measured.then(|| tenths(w.time)),
        })
    }

    pub fn neighbours(&self) -> impl Iterator<Item = NeighbourInfo> {
        let mut nodes = BTreeMap::new();
        for (_, w) in self.table.iter() {
            *nodes.entry(w.via).or_insert(0) += 1;
        }
        self.peers.iter().map(move |(&n, p)| NeighbourInfo {
            neighbour: n,
            alias: p.alias.to_string(),
            state: match p.link {
                Link::Down => LinkState::Down,
                Link::Opening => LinkState::Connecting,
                Link::Up if p.inp3() && p.inp3.time().is_none() => LinkState::Waiting,
                Link::Up => LinkState::Up,
            },
            inp3: p.inp3(),
            quality: self.table.quality(n),
            time: p.inp3.time().map(tenths),
            own: p.inp3.own().map(tenths),
            other: p.inp3.other.map(tenths),
            nodes: nodes.get(&n).copied().unwrap_or(0),
        })
    }

    /// The round trips to a neighbour measured last (INP3), in ms.
    pub fn times(&self, n: Neighbour) -> Vec<u32> {
        self.peers.get(&n).map_or_else(Vec::new, |p| p.inp3.times.iter().copied().collect())
    }

    // -----------------------------------------------------------------------------------------
    // Time

    /// Does what is due; the next time it wants to be called. To be called after every other
    /// call as well: what that has brought about may be due sooner.
    pub fn poll(&mut self, now: u64) -> Option<u64> {
        let s = self.settings.as_ref()?;
        let (own, minutes) = (s.call, s.nodes_minutes);
        self.circuits.poll(now, own);
        if self.next_age <= now {
            self.next_age = now + u64::from(if minutes > 0 { minutes } else { AGEING }) * MINUTE;
            self.age();
        }
        if self.next_broadcast.is_some_and(|t| t <= now) {
            self.next_broadcast = Some(now + u64::from(minutes.max(1)) * MINUTE);
            self.broadcasts = self.build_broadcast().into();
            self.next_frame = now;
        }
        if self.next_frame <= now
            && let Some(data) = self.broadcasts.pop_front()
        {
            self.next_frame = now + BROADCAST_GAP;
            for (&port, _) in self.ports.iter().filter(|(_, p)| p.broadcast) {
                self.out.push(Out::Broadcast { port, data: data.clone() });
            }
        }
        self.trails.retain(|_, t| t.1 > now);
        let NetRom { records, out, .. } = self;
        records.retain(|_, &mut (number, until)| {
            if until <= now {
                out.push(Out::Route { number, chain: None });
            }
            until > now
        });
        for n in self.peers.keys().copied().collect::<Vec<_>>() {
            self.run_peer(now, n);
        }
        self.settle(now);

        let peers = self.peers.values().filter_map(|p| p.next());
        let frame = (!self.broadcasts.is_empty()).then_some(self.next_frame);
        let times = [self.circuits.next(), Some(self.next_age), self.next_broadcast, frame];
        let until = self.trails.values().map(|t| t.1).chain(self.records.values().map(|r| r.1));
        // (what is due again at once is not: a call makes no work by itself)
        times.into_iter().flatten().chain(peers).chain(until).min().map(|t| t.max(now + 1))
    }

    fn run_peer(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n) else { return };
        if p.failing.is_some_and(|t| t <= now) {
            p.failing = None;
            self.update(now, n);
        }
        let Some(p) = self.peers.get_mut(&n) else { return };
        match p.link {
            Link::Down if p.inp3() && p.retry <= now => {
                p.link = Link::Opening;
                self.out.push(Out::Open { to: n });
            }
            // one that has never sent a text back does not have INP3; one that did is broken
            Link::Up if p.inp3() => {
                if p.inp3.lost(now) {
                    self.out.push(Out::Close { to: n });
                }
                self.probe(now, n);
            }
            Link::Up if p.ours && p.active + IDLE <= now => {
                p.active = now;
                self.out.push(Out::Close { to: n });
            }
            _ => {}
        }
    }

    /// One ageing step: what has not been heard of for long is forgotten.
    fn age(&mut self) {
        self.table.age();
        let mut gone = Vec::new();
        for (&n, p) in self.peers.iter_mut().filter(|(_, p)| p.config.is_none()) {
            p.left = p.left.saturating_sub(1);
            if p.left == 0 && p.link == Link::Down {
                gone.push(n);
            }
        }
        gone.into_iter().for_each(|n| self.remove(n));
    }

    /// The frames of a broadcast: the nodes that are reached, 11 in each.
    fn build_broadcast(&self) -> Vec<Vec<u8>> {
        let entry = |(call, w): (Callsign, table::Way)| {
            let alias = self.table.alias(call);
            let ok = w.fresh && !alias.is_hidden() && table::time_of(w.quality) < UNREACHABLE;
            ok.then_some(wire::Entry { call, alias, via: w.via.call, quality: w.quality })
        };
        let entries: Vec<_> = self.table.iter().filter_map(entry).collect();
        if entries.is_empty() {
            return vec![wire::broadcast(self.alias, &[])];
        }
        entries.chunks(wire::BROADCAST_ENTRIES).map(|e| wire::broadcast(self.alias, e)).collect()
    }

    /// Passes on what the last call has brought about.
    fn settle(&mut self, now: u64) {
        if let Some(own) = self.own() {
            self.send_segments(now, own);
            self.spread(now);
            for n in self.speakers() {
                self.tell(now, n);
            }
        }
        self.pass_events();
    }

    /// What is to be done, in order.
    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }
}

impl Peer {
    /// When something is due.
    fn next(&self) -> Option<u64> {
        let own = match self.link {
            Link::Down => self.inp3().then_some(self.retry),
            Link::Opening => None,
            Link::Up if self.inp3() => Some(self.inp3.next()),
            Link::Up => self.ours.then_some(self.active + IDLE),
        };
        [own, self.failing, self.inp3.due].into_iter().flatten().min()
    }
}

/// "DB0AAA DB0BBB ? DB0CCC* DB0BBB".
fn chain(hops: &[Hop]) -> String {
    let mut s = String::new();
    let mut last: Option<u8> = None;
    for h in hops {
        if last.is_some_and(|t| t.wrapping_sub(h.ttl) != 1) {
            s += " ?";
        }
        last = Some(h.ttl);
        let mark = if h.turned { "*" } else { "" };
        s += &format!(" {}{mark}", h.call);
    }
    s.trim_start().to_string()
}

#[cfg(test)]
mod tests;
