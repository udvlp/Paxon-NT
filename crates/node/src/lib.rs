//! PaxNet, the node (digipeater) of the core, as it names itself to other stations: takes
//! connects to its own calls and through them, on every frame port. No I/O, no clock and no UI:
//! the core hands it what happened on its links as [`Input`]s with the time and does what it
//! asks for in [`Action`]s.
//!
//! A connect through the node becomes two links, each acknowledged on its own: the near one to
//! the caller, under the call of the destination, and the far one to the destination, under the
//! call of the caller. The caller gets its answer only when the destination has given one, so an
//! incoming link waits for [`Action::Accept`] or [`Action::Refuse`] as long as that takes. Both
//! links are coupled then: what comes on one goes out on the other, with its PID, and a link
//! whose partner does not keep up is held (RNR).
//!
//! A connect to a call of the node itself leads to its prompt (`session`), from where a
//! visitor connects onwards; this makes the same pair of links.
//!
//! The program the node runs in is a port as well ([`Port::PROGRAM`]): its operator connects to
//! and through the node over it, and connects through the node to an own call of the program end
//! there.
//!
//! A frame that belongs to no link (UI above all) is repeated on the port where the next
//! station of its path is.

mod commands;
mod config;
mod heard;
mod route;
mod session;

use std::collections::{BTreeMap, VecDeque};

use ax25::{Callsign, Digi, Frame, PID_TEXT, Reason};
use jiff::civil::DateTime;

pub use config::{Beacon, Config, PortConfig, Rule};
use heard::HeardList;
use session::Session;

/// A frame port, by the number the core gives it, or the program itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port(pub u32);

impl Port {
    /// The program the node runs in: its operator, and connects to its own calls.
    pub const PROGRAM: Port = Port(u32::MAX);
}

/// A link of the node on any port ([`Node::new_link`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(u64);

/// The time of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// A clock that only goes forward.
    pub ms: u64,
    /// Date and time of day, for users.
    pub wall: DateTime,
}

/// What happened, from the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A station (`peer`) connects to the node or, with a call as `my` that is not the node's,
    /// to another station through it. `via`: the way back to `peer`, as
    /// [`EventKind::NodeIncoming`](ax25::EventKind::NodeIncoming) has it. Answer with
    /// [`Action::Accept`] or [`Action::Refuse`].
    Incoming { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// A link of [`Action::Connect`] is up.
    Up { link: LinkId },
    /// The link has ended, or could not be set up: its number means nothing any more.
    Down { link: LinkId, reason: Reason },
    /// The link has been set up again (SABM on the link): data may have been lost.
    Reset { link: LinkId },
    /// An I frame.
    Data { link: LinkId, pid: u8, data: Vec<u8> },
    /// The link takes this many I frames now; told when it changes, first when the link is up,
    /// and after every [`Action::Send`].
    Room { link: LinkId, frames: usize },
    /// A frame received on the port, whatever it is.
    Heard { port: Port, frame: Frame },
    /// A frame sent on the port, whoever sent it.
    Sent { port: Port, frame: Frame },
    /// A frame that names the node as the next digipeater and belongs to none of its links:
    /// as received (without FCS), marked as repeated by the node.
    Digipeat { port: Port, frame: Vec<u8> },
}

/// What the core is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sets up a link (`link`: a new one, [`Node::new_link`]) under the call `my`, which may be
    /// another station's; the digipeaters of `via` up to the node are marked as repeated.
    /// [`Input::Up`] or [`Input::Down`] follows.
    Connect { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// Takes an incoming link: the caller gets its UA.
    Accept { link: LinkId },
    /// Turns an incoming link away (DM); its number means nothing any more.
    Refuse { link: LinkId },
    /// One I frame; 256 bytes at most. Text (PID 0xF0) may arrive in shorter frames.
    Send { link: LinkId, pid: u8, data: Vec<u8> },
    /// The I frames the node takes from the link at a time; 0: the station gets an RNR once it
    /// has sent more. Until told the core gives a link the room of a channel.
    SetRoom { link: LinkId, frames: usize },
    /// Ends the link, `after_data`: when everything has been sent. [`Input::Down`] follows; an
    /// incoming link not accepted yet is refused.
    Disconnect { link: LinkId, after_data: bool },
    /// Sends a frame without a link (without FCS): UI, or one to repeat.
    SendFrame { port: Port, frame: Vec<u8> },
}

/// I frames of one link that wait for the other at most: then its station is held.
const QUEUE: usize = 8;
/// Connects the node takes at a time.
const MAX_CONNECTS: usize = 100;
/// The first beacons go out so long after the start, each then in its own time.
const FIRST_BEACON: u64 = 60_000;

/// What a link is to the node.
#[derive(Debug)]
enum Role {
    /// From a caller to another station.
    Near,
    /// To the station somebody connects to through the node.
    Far,
    /// A visitor at the prompt, also while connected onwards from there.
    Session(Session),
}

#[derive(Debug)]
struct Link {
    role: Role,
    port: Port,
    /// The station.
    peer: Callsign,
    /// The digipeaters between the station and the node, from there on.
    way: Vec<Callsign>,
    /// The next station on the way to `peer`: `peer` itself or a digipeater.
    hop: Callsign,
    /// Accepted, or answered by the station.
    up: bool,
    /// What it receives goes to this link, and the other way round.
    partner: Option<LinkId>,
    /// I frames the core takes for it now.
    room: usize,
    /// What waits for room.
    out: VecDeque<(u8, Vec<u8>)>,
    /// The I frames the node takes from it, as told last.
    takes: usize,
    /// Something has been put into `out`, or it is to end.
    touched: bool,
    /// To be ended once `out` is empty.
    ending: bool,
    /// The end has been asked for.
    ended: bool,
    since: u64,
}

impl Link {
    fn session(&mut self) -> Option<&mut Session> {
        match &mut self.role {
            Role::Session(s) => Some(s),
            _ => None,
        }
    }
}

/// What a port has carried.
#[derive(Clone, Copy, Debug, Default)]
struct Traffic {
    received: (u64, u64),
    sent: (u64, u64),
}

/// The node.
#[derive(Debug, Default)]
pub struct Node {
    config: Config,
    numbers: u64,
    links: BTreeMap<LinkId, Link>,
    actions: Vec<Action>,
    heard: HeardList,
    traffic: BTreeMap<Port, Traffic>,
    /// When each beacon of the settings goes out next.
    beacons: Vec<u64>,
    /// The time of the first call.
    start: Option<u64>,
    /// Connects taken and turned away since then.
    taken: u64,
    refused: u64,
}

impl Node {
    pub fn new(config: Config) -> Node {
        Node { config, ..Node::default() }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Other settings; the links stay.
    pub fn set_config(&mut self, config: Config) {
        if config.beacons != self.config.beacons {
            self.beacons.clear();
        }
        self.config = config;
        let Node { config, heard, .. } = self;
        heard.retain(|p| config.port(p).is_some());
    }

    /// The number for a new link: of the core for an incoming one, of the node for its own.
    pub fn new_link(&mut self) -> LinkId {
        self.numbers += 1;
        LinkId(self.numbers)
    }

    /// Takes what happened at `now`.
    pub fn input(&mut self, now: Clock, input: Input) {
        self.start.get_or_insert(now.ms);
        match input {
            Input::Incoming { link, port, my, peer, via } => {
                self.incoming(now, link, port, my, peer, &via)
            }
            Input::Up { link } => self.link_up(link),
            Input::Down { link, reason } => self.link_down(link, reason),
            Input::Reset { link } => self.link_reset(now, link),
            Input::Data { link, pid, data } => self.data(now, link, pid, data),
            Input::Room { link, frames } => {
                if let Some(l) = self.links.get_mut(&link) {
                    l.room = frames;
                    l.touched = true;
                }
            }
            Input::Heard { port, frame } => {
                let echo = self.config.calls.contains(&frame.src);
                if self.config.port(port).is_some() {
                    let t = &mut self.traffic.entry(port).or_default().received;
                    *t = (t.0 + 1, t.1 + heard::length(&frame) as u64);
                    if !echo {
                        self.heard.take(port, &frame, now);
                    }
                }
            }
            Input::Sent { port, frame } => {
                let t = &mut self.traffic.entry(port).or_default().sent;
                *t = (t.0 + 1, t.1 + heard::length(&frame) as u64);
            }
            Input::Digipeat { port, frame } => self.repeat(port, frame),
        }
        self.flush();
    }

    /// Does what is due at `now`. Returns when it wants to be called again at the latest (in
    /// the ms of the clock).
    pub fn poll(&mut self, now: Clock) -> Option<u64> {
        self.start.get_or_insert(now.ms);
        let beacon = self.run_beacons(now.ms);
        let idle = self.end_idle(now.ms);
        self.flush();
        [beacon, idle].into_iter().flatten().min()
    }

    /// What the core is to do, in order.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    // -----------------------------------------------------------------------------------------
    // Links

    fn incoming(
        &mut self,
        now: Clock,
        link: LinkId,
        port: Port,
        my: Callsign,
        peer: Callsign,
        via: &[Digi],
    ) {
        // backwards, behind the node: what is left of the way to `my`; before it: how the
        // caller has come here
        let node = via.iter().rposition(|d| d.repeated);
        let (rest, way) = via.split_at(node.map_or(0, |i| i + 1));
        let calls = |d: &[Digi]| d.iter().rev().map(|d| d.call).collect::<Vec<_>>();
        let rest = calls(&rest[..rest.len().saturating_sub(1)]);
        let way = calls(way);
        // a frame that has been here before goes round in circles
        let ours = |c: &Callsign| self.config.calls.contains(c);
        let looped = way.iter().any(ours) || ours(&peer) || my == peer;
        if looped || !self.admits(port, peer) {
            return self.refuse(link);
        }
        let mut l = self.link(now, port, peer, Role::Near);
        l.hop = way.last().copied().unwrap_or(peer);
        l.way = way;
        if ours(&my) {
            l.role = Role::Session(Session::new(now.ms));
            l.up = true;
            self.links.insert(link, l);
            self.taken += 1;
            self.actions.push(Action::Accept { link });
            self.greet(link);
            return;
        }
        let Some(to) = self.route(my, &rest) else { return self.refuse(link) };
        // back to the station it comes from
        if to.port == port && to.hop(my) == l.hop {
            return self.refuse(link);
        }
        self.links.insert(link, l);
        self.connect_far(now, link, my, to);
    }

    fn link(&self, now: Clock, port: Port, peer: Callsign, role: Role) -> Link {
        Link {
            role,
            port,
            peer,
            way: Vec::new(),
            hop: peer,
            up: false,
            partner: None,
            room: 0,
            out: VecDeque::new(),
            takes: usize::MAX,
            touched: false,
            ending: false,
            ended: false,
            since: now.ms,
        }
    }

    fn refuse(&mut self, link: LinkId) {
        self.refused += 1;
        self.links.remove(&link);
        self.actions.push(Action::Refuse { link });
    }

    /// Whether the node takes a connect of `peer` on `port`. The program's operator may always.
    fn admits(&self, port: Port, peer: Callsign) -> bool {
        if port == Port::PROGRAM || self.config.call().is_none() {
            return self.config.call().is_some();
        }
        let Some(p) = self.config.port(port) else { return false };
        let incoming = || self.links.values().filter(|l| !matches!(l.role, Role::Far));
        let of_peer = incoming().filter(|l| l.peer.call() == peer.call()).count();
        let rule = self.config.blocked.iter().find(|r| {
            r.port.is_none_or(|n| n == p.number) && config::matches(&r.pattern, peer.call())
        });
        let limit = match rule {
            Some(r) => r.connects.unwrap_or(0) as usize,
            None if self.config.connects == 0 => usize::MAX,
            None => self.config.connects as usize,
        };
        of_peer < limit && incoming().count() < MAX_CONNECTS
    }

    /// Sets up the far link for the caller on `near`.
    fn connect_far(&mut self, now: Clock, near: LinkId, to: Callsign, route: route::Route) {
        let Some(node) = self.config.call() else { return };
        let far = self.new_link();
        let Some(n) = self.links.get_mut(&near) else { return };
        n.partner = Some(far);
        let (caller, entry) = (n.peer, n.way.first().copied());
        // the station sees where the caller has come into the net, and this node
        let digi = |call, repeated| Digi { call, repeated };
        let mut via: Vec<Digi> = entry.map(|c| digi(c, true)).into_iter().collect();
        via.push(digi(node, true));
        via.extend(route.via.iter().map(|&c| digi(c, false)));
        let mut l = self.link(now, route.port, to, Role::Far);
        l.hop = route.hop(to);
        l.partner = Some(near);
        self.links.insert(far, l);
        let port = route.port;
        self.actions.push(Action::Connect { link: far, port, my: caller, peer: to, via });
        self.update_room(near);
    }

    fn link_up(&mut self, link: LinkId) {
        let Some(l) = self.links.get_mut(&link) else { return };
        l.up = true;
        let (peer, partner) = (l.peer, l.partner);
        // the caller has gone meanwhile
        let Some((id, near)) = partner.and_then(|p| Some((p, self.links.get_mut(&p)?))) else {
            return self.end(link, false);
        };
        match near.role {
            Role::Session(_) => self.connected(id, peer),
            _ => {
                near.up = true;
                self.taken += 1;
                self.actions.push(Action::Accept { link: id });
            }
        }
    }

    fn link_down(&mut self, link: LinkId, reason: Reason) {
        let Some(l) = self.links.remove(&link) else { return };
        let Some(id) = l.partner else { return };
        let Some(p) = self.links.get_mut(&id) else { return };
        p.partner = None;
        // the caller has gone: the other station gets what has come for it so far
        if !matches!(l.role, Role::Far) {
            let up = p.up;
            return self.end(id, up);
        }
        let failed = (reason == Reason::LinkFailure).then_some(l.hop);
        match &p.role {
            Role::Session(_) => self.back(id, &l, reason),
            _ if !p.up => self.refuse(id),
            _ => {
                if let (Some(hop), Some(node)) = (failed, self.config.call()) {
                    self.say(id, &format!("\r*** {node}: Link failure with {hop}\r"));
                }
                self.end(id, true);
            }
        }
    }

    /// The station has set the link up again and what was under way may be lost: a pair ends, a
    /// visitor starts at the prompt again.
    fn link_reset(&mut self, now: Clock, link: LinkId) {
        let Some(l) = self.links.get_mut(&link) else { return };
        l.out.clear();
        l.since = now.ms;
        let partner = l.partner.take();
        let session = l.session().map(|s| *s = Session::new(now.ms)).is_some();
        if let Some(p) = partner {
            if let Some(p) = self.links.get_mut(&p) {
                p.partner = None;
            }
            self.end(p, false);
        }
        if session {
            self.greet(link);
        } else {
            self.end(link, false);
        }
    }

    /// Ends a link, `after_data`: with what waits for it. It takes nothing more.
    fn end(&mut self, link: LinkId, after_data: bool) {
        let Some(l) = self.links.get_mut(&link) else { return };
        if l.ended {
            return;
        }
        if after_data {
            l.ending = true;
            l.touched = true;
        } else {
            l.ended = true;
            l.out.clear();
            self.actions.push(Action::Disconnect { link, after_data: false });
        }
    }

    fn data(&mut self, now: Clock, link: LinkId, pid: u8, data: Vec<u8>) {
        let Some(l) = self.links.get_mut(&link) else { return };
        if let Some(s) = l.session() {
            s.active = now.ms;
        }
        let partner = l.partner;
        match partner {
            Some(p) if self.links.get(&p).is_some_and(|p| p.up) => {
                self.touch(now, p);
                self.push(p, pid, data);
            }
            // nothing has been promised to the caller of a pair before it is up; a visitor
            // types ahead
            _ => self.typed(now, link, pid, data),
        }
    }

    /// What goes to a visitor keeps the link from being idle, too.
    fn touch(&mut self, now: Clock, link: LinkId) {
        if let Some(s) = self.links.get_mut(&link).and_then(Link::session) {
            s.active = now.ms;
        }
    }

    /// Text for a link.
    fn say(&mut self, link: LinkId, text: &str) {
        self.send_text(link, text.as_bytes());
    }

    fn send_text(&mut self, link: LinkId, text: &[u8]) {
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ending && !l.ended) else { return };
        let mut text = text;
        // the lines of an answer go out together
        if let Some((PID_TEXT, last)) = l.out.back_mut() {
            let (first, rest) =
                text.split_at(text.len().min(ax25::MAX_INFO.saturating_sub(last.len())));
            last.extend_from_slice(first);
            text = rest;
        }
        l.out.extend(text.chunks(ax25::MAX_INFO).map(|t| (PID_TEXT, t.to_vec())));
        l.touched = true;
    }

    fn push(&mut self, link: LinkId, pid: u8, data: Vec<u8>) {
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ending && !l.ended) else { return };
        l.out.push_back((pid, data));
        l.touched = true;
    }

    /// Hands the core what has been put into the queues of the links.
    fn flush(&mut self) {
        let touched = self
            .links
            .iter_mut()
            .filter_map(|(&id, l)| std::mem::take(&mut l.touched).then_some(id));
        for link in touched.collect::<Vec<_>>() {
            self.flush_link(link);
        }
    }

    /// Hands the core what it takes for the link, and ends the link once nothing is left.
    fn flush_link(&mut self, link: LinkId) {
        let Some(l) = self.links.get_mut(&link).filter(|l| l.up && !l.ended) else { return };
        while l.room > 0
            && let Some((pid, data)) = l.out.pop_front()
        {
            l.room -= 1;
            self.actions.push(Action::Send { link, pid, data });
        }
        if l.ending && l.out.is_empty() {
            l.ended = true;
            self.actions.push(Action::Disconnect { link, after_data: true });
        }
        match l.partner {
            Some(p) => self.update_room(p),
            None => self.update_room(link),
        }
    }

    /// Tells the core how much the node takes from a link: as much as the link has room that
    /// its data goes to; a visitor at the prompt is held while answers wait for it.
    fn update_room(&mut self, link: LinkId) {
        let Some(l) = self.links.get(&link).filter(|l| l.up && !l.ending && !l.ended) else {
            return;
        };
        let to = l.partner.and_then(|p| self.links.get(&p)).unwrap_or(l);
        let takes = QUEUE.saturating_sub(to.out.len());
        if l.takes != takes
            && let Some(l) = self.links.get_mut(&link)
        {
            l.takes = takes;
            self.actions.push(Action::SetRoom { link, frames: takes });
        }
    }

    // -----------------------------------------------------------------------------------------
    // Beacons

    /// Sends the beacons that are due; the time of the next one.
    fn run_beacons(&mut self, now: u64) -> Option<u64> {
        let node = self.config.call()?;
        let Node { config, beacons, actions, .. } = self;
        beacons.resize(config.beacons.len(), now + FIRST_BEACON);
        for (b, next) in config.beacons.iter().zip(beacons.iter_mut()) {
            if *next > now {
                continue;
            }
            *next = now + u64::from(b.minutes) * 60_000;
            let frame = Frame {
                src: node,
                dest: b.destination,
                via: b.via.clone(),
                control: ax25::Unnumbered::Ui.into(),
                cmd: true,
                v2: true,
                pid: PID_TEXT,
                info: b.text.clone(),
                ..Frame::default()
            }
            .encode();
            for p in config.ports.iter().filter(|p| b.port.is_none_or(|n| n == p.number)) {
                actions.push(Action::SendFrame { port: p.port, frame: frame.clone() });
            }
        }
        beacons.iter().min().copied()
    }
}

#[cfg(test)]
mod tests;
