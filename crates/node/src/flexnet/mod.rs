//! The FlexNet side of the node: links to the neighbours, the destinations these reach, what
//! they are told about others, and the search for the way to a station. No I/O: links and
//! frames are asked for with [`Out`].
//!
//! Strict in what it sends, generous in what it takes. The neighbours tell each other costs
//! (100 ms) that hold as they are: the sender has added its link to the receiver and one eighth.
//! A destination stays until it is withdrawn (cost 0) or the link ends; nothing is repeated.
//! Bad news travels at once, but for what the eighth covers, good news only if it is better by a
//! fifth.
//!
//! The messages do not say which nodes a way leads over, so a way that is gone could come back in
//! circles. What a neighbour tells shows how far it is itself from the destination, though: one that is
//! nearer than this node was cannot have its way from here, and is taken at once. Others are taken
//! after a wait only, in which this node takes back what it has told. So is a way whose cost rises
//! and rises, as it does in circles through nodes that take any way at once.

mod link;
mod query;
mod table;
mod wire;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ax25::Callsign;

use crate::{Neighbour, Port};
use link::{LIMIT, Link};
use query::Ask;
use table::{Entry, Slot};
use wire::Message;

/// A link that could not be set up is tried again after the first time, then after the other.
const RETRY: [u64; 2] = [60_000, 180_000];
/// One that has been up for so long comes back sooner.
const STABLE: u64 = 60_000;
/// Then the node with the lower call is first, so that the two do not meet halfway.
const RETURN: [u64; 2] = [5000, 15_000];
/// A link that has failed more often than this in the time before costs so much more for each
/// further one: a steadier way is better, even if it is slower.
const OUTAGES: usize = 3;
const OUTAGES_TIME: u64 = 3_600_000;
const OUTAGE_COST: u32 = 20;
/// So many count at most.
const MAX_OUTAGES: usize = 8;
/// A neighbour that has sent no init by then is no FlexNet node.
const INIT_LOST: u64 = 180_000;
/// An init on a link that is up is answered at most so often: two nodes that answer each other
/// would never end. The same goes for telling everything again.
const AGAIN: u64 = 60_000;
/// Neighbours find each other: the first call, and the time between two.
const FIRST_ANNOUNCE: u64 = 10_000;
const ANNOUNCE: u64 = 300_000;
/// A neighbour found is called so long after the node has announced itself to it: FlexNet takes
/// the connect of a node it does not know yet for that of a user.
const FIRST_CALL: u64 = 5000;
/// A neighbour found is forgotten after so many attempts to reach it, or so long after it has
/// been heard.
const FOUND_TRIES: u32 = 3;
const FOUND_KEPT: u64 = 3_600_000;
const MAX_FOUND: usize = 20;
/// When there are so many, one that has not shown itself to be a node makes room for another
/// once nothing has been heard of it for so long.
const FOUND_PLACE: u64 = 60_000;
/// The highest cost of a way that is the settings' to say.
const MAX_LOCAL: u32 = 10_000;

/// The settings of the FlexNet side.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    pub call: Callsign,
    /// The SSIDs the node answers for.
    pub low: u8,
    pub high: u8,
    /// Destinations of this cost and above count as not reached.
    pub horizon: u32,
    /// Header compression offered in the init.
    pub compression: bool,
}

/// What a link of the settings may do, with FlexNet's characters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LinkOption {
    #[default]
    Normal,
    /// `-`: the neighbour itself is not passed on to others.
    OwnHidden,
    /// `!`: what it reaches is not passed on.
    SubnetHidden,
    /// `>`: neither.
    Hidden,
    /// `)`: neither, and users do not see it.
    Secret,
    /// `#`: passed on, but the users of this node do not see it (a Local only).
    Unseen,
    /// `@`: the link is tested, by a connect that ends once it is answered (a Local only).
    Tested,
    /// `+`: every way over it costs more.
    Dearer,
    /// `=`: it is told nothing, and what it reaches is not passed on.
    Silent,
    /// `<`: it is told nothing.
    ListenOnly,
}

impl LinkOption {
    /// Only the sysop sees the neighbour and what it reaches.
    pub(crate) fn is_hidden(self) -> bool {
        matches!(self, LinkOption::Secret | LinkOption::Unseen)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum PeerKind {
    FlexNet,
    /// A station without the protocol (a mailbox): a destination of the cost the node gives it,
    /// 0 while it is not there.
    Local {
        cost: u32,
    },
}

/// A neighbour of the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PeerConfig {
    pub kind: PeerKind,
    /// Its upper SSID, of a [`PeerKind::Local`] only: a node names its own.
    pub high: u8,
    pub option: LinkOption,
}

/// What the node is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Out {
    /// An I frame with PID 0xCE on the link to the neighbour.
    Send { to: Neighbour, data: Vec<u8> },
    /// Set the link up; `up` or `down` follows (also when it cannot be set up).
    Open { to: Neighbour },
    /// End the link (broken protocol, neighbour removed); `down` follows.
    Close { to: Neighbour },
    /// UI, PID 0xCE, to FLXNET on the port (neighbours find each other).
    Announce { port: Port },
    /// The answer to `ask`: the chain ("DB0AAA DB0BBB"), None: none came.
    Route { number: u32, chain: Option<String> },
}

/// A destination: `call` with its SSID up to `high`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Destination {
    pub call: Callsign,
    pub high: u8,
    pub cost: u32,
    pub via: Neighbour,
    /// Not for ordinary users.
    pub hidden: bool,
}

/// A neighbour and its link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PeerInfo {
    pub neighbour: Neighbour,
    pub kind: PeerKind,
    pub option: LinkOption,
    /// Not of the settings.
    pub found: bool,
    pub state: PeerState,
    pub high: u8,
    /// The round trip times measured here and there, in 100 ms.
    pub own: Option<u32>,
    pub other: Option<u32>,
    /// The cost of the link as the ways count it.
    pub cost: Option<u32>,
    /// What the neighbour reaches, as it says.
    pub destinations: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PeerState {
    Down,
    Connecting,
    /// For the neighbour's init.
    Waiting,
    Up,
}

/// Where a link stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum State {
    /// To be set up at a time, or by the neighbour.
    Down {
        open: Option<u64>,
    },
    Connecting,
    Waiting {
        since: u64,
    },
    Up {
        since: u64,
    },
    /// `renew`: to be set up again at once.
    Closing {
        renew: bool,
    },
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Peer {
    kind: PeerKind,
    high: u8,
    option: LinkOption,
    /// When a neighbour that is not of the settings has been heard last.
    found: Option<u64>,
    /// An init has come from it: it is a node. Until then one that is found has only said so.
    #[serde(default)]
    confirmed: bool,
    state: State,
    /// Attempts in a row that have come to nothing.
    failures: u32,
    /// When the link has failed.
    #[serde(default)]
    outages: VecDeque<u64>,
    /// What they add to the cost of every way over it.
    #[serde(default)]
    extra: u32,
    link: Link,
}

impl Peer {
    /// A link that was up has ended by itself.
    fn failed(&mut self, now: u64) {
        self.outages.push_back(now);
        if self.outages.len() > MAX_OUTAGES {
            self.outages.pop_front();
        }
        self.weigh(now);
    }

    /// What the outages add to the cost now; true: something else than before.
    fn weigh(&mut self, now: u64) -> bool {
        self.outages.retain(|t| now < t + OUTAGES_TIME);
        let extra = self.outages.len().saturating_sub(OUTAGES) as u32 * OUTAGE_COST;
        std::mem::replace(&mut self.extra, extra) != extra
    }

    fn state(&self) -> PeerState {
        match (self.kind, self.state) {
            (PeerKind::Local { cost: 0 }, _) => PeerState::Down,
            (PeerKind::Local { .. }, _) | (_, State::Up { .. }) => PeerState::Up,
            (_, State::Waiting { .. }) => PeerState::Waiting,
            (_, State::Connecting) => PeerState::Connecting,
            _ => PeerState::Down,
        }
    }

    fn is_node(&self) -> bool {
        self.kind == PeerKind::FlexNet
    }

    fn is_unconfirmed(&self) -> bool {
        let up = matches!(self.state, State::Up { .. });
        self.is_node() && self.found.is_some() && !self.confirmed && !up
    }

    fn high(&self, n: Neighbour) -> u8 {
        if self.is_node() { self.link.high(n) } else { self.high.max(n.call.ssid()) }
    }

    /// When something is due next.
    fn next(&self) -> Option<u64> {
        match self.state {
            State::Down { open } => open.or(self.found.map(|t| t + FOUND_KEPT)),
            State::Waiting { since } => Some(since + INIT_LOST),
            State::Up { .. } => Some(self.link.next()),
            State::Connecting | State::Closing { .. } => None,
        }
    }
}

/// Whether two ranges of SSIDs have a station in common.
fn overlap(a: Callsign, a_high: u8, b: Callsign, b_high: u8) -> bool {
    a.call() == b.call() && a.ssid() <= b_high && b.ssid() <= a_high
}

/// The FlexNet side of the node.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct FlexNet {
    settings: Settings,
    peers: BTreeMap<Neighbour, Peer>,
    /// By the call with the lowest SSID.
    table: BTreeMap<Callsign, Entry>,
    /// The destinations that wait for the ways that lead back here to go, by the end of that.
    held: BTreeSet<(u64, Callsign)>,
    /// Destinations have been turned away.
    full: bool,
    /// The ports neighbours find each other on, with the time of the next call.
    find: Vec<(Port, u64)>,
    asks: BTreeMap<u32, Ask>,
    /// The number of the last query.
    asked: u32,
    #[serde(skip)]
    out: Vec<Out>,
}

impl FlexNet {
    /// Settings may change while links are up. `find`: ports where neighbours find each other.
    /// Without a valid call everything ends.
    pub fn configure(
        &mut self,
        now: u64,
        s: Settings,
        mut peers: BTreeMap<Neighbour, PeerConfig>,
        find: &[Port],
    ) {
        let on = s.call.is_valid();
        let old = std::mem::replace(&mut self.settings, s);
        let renew = Settings { horizon: old.horizon, ..self.settings.clone() } != old;
        peers.retain(|n, c| {
            let node = c.kind == PeerKind::FlexNet;
            on && n.call.is_valid() && !(node && self.is_own(n.call, n.call.ssid()))
        });
        let find = if on { find } else { &[] };
        let next = |p: Port| self.find.iter().find(|(q, _)| *q == p).map(|(_, t)| *t);
        self.find = find
            .iter()
            .map(|&p| (p, next(p).unwrap_or(now.saturating_add(FIRST_ANNOUNCE))))
            .collect();

        for n in self.peers.keys().copied().collect::<Vec<_>>() {
            let p = &self.peers[&n];
            let keep = match peers.get(&n) {
                Some(c) => p.is_node() == (c.kind == PeerKind::FlexNet),
                None => {
                    let own = self.is_own(n.call, n.call.ssid());
                    p.found.is_some() && find.contains(&n.port) && !own
                }
            };
            if !keep {
                self.remove(now, n);
            } else if renew && self.peers[&n].is_node() {
                self.close(now, n, true);
            }
        }
        for (n, c) in peers {
            let p = self.peers.entry(n).or_insert_with(|| Peer {
                kind: c.kind,
                high: c.high,
                option: c.option,
                found: None,
                confirmed: false,
                state: State::Down { open: Some(now) },
                failures: 0,
                outages: VecDeque::new(),
                extra: 0,
                link: Link::new(now),
            });
            if p.found.take().is_some() && matches!(p.state, State::Down { .. }) {
                p.state = State::Down { open: Some(now) };
            }
            (p.kind, p.high, p.option) = (c.kind, c.high.min(15), c.option);
            if !p.is_node() {
                p.state = State::Down { open: None };
                self.local(now, n);
            }
        }
        if !on {
            self.table.clear();
            self.held.clear();
            self.full = false;
            self.give_up_asks();
        }
        if old.horizon != self.settings.horizon {
            self.new_horizon(now);
        }
        // the options may be others
        self.refresh_all(now);
        self.run(now);
    }

    /// What a Local costs now, 0: it is not there.
    pub fn set_local(&mut self, now: u64, n: Neighbour, cost: u32) {
        let kind = PeerKind::Local { cost };
        let Some(p) = self.peers.get_mut(&n).filter(|p| !p.is_node() && p.kind != kind) else {
            return;
        };
        p.kind = kind;
        self.local(now, n);
        self.run(now);
    }

    /// Makes a destination of a Local that is there.
    fn local(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get(&n) else { return };
        let PeerKind::Local { cost } = p.kind else { return };
        // (under a call of the node no destination of its own: what is told is the node with all
        // its SSIDs)
        if cost == 0 || self.is_own(n.call, n.call.ssid()) {
            self.forget(now, n, true);
        } else {
            let high = p.high.max(n.call.ssid());
            self.set_direct(now, n, cost.min(MAX_LOCAL), high);
        }
    }

    fn new_horizon(&mut self, now: u64) {
        let horizon = self.horizon();
        let mut calls = Vec::new();
        for (call, e) in &mut self.table {
            let old = e.slots.len();
            e.slots.retain(|_, s| !matches!(s, Slot::Learned { cost, .. } if *cost >= horizon));
            if e.slots.len() != old {
                calls.push(*call);
            }
        }
        for call in calls {
            self.refresh(now, call);
        }
        self.tell_limit(false);
    }

    /// Tells every neighbour the highest cost wanted; `lost`: and to tell everything again.
    fn tell_limit(&mut self, lost: bool) {
        let limit = Message::Limit { cost: self.horizon(), lost };
        let up = self.peers.iter().filter(|(_, p)| matches!(p.state, State::Up { .. }));
        for n in up.map(|(n, _)| *n).collect::<Vec<_>>() {
            self.send(n, &limit);
        }
    }

    fn horizon(&self) -> u32 {
        self.settings.horizon.clamp(16, 5000)
    }

    /// Whether stations of the range are the node itself.
    fn is_own(&self, call: Callsign, high: u8) -> bool {
        let s = &self.settings;
        let (low, top) = (s.low.min(s.call.ssid()), s.high.max(s.call.ssid()));
        call.call() == s.call.call() && call.ssid() <= top && low <= high
    }

    /// The link is up, whoever has set it up.
    pub fn up(&mut self, now: u64, from: Neighbour) {
        let Some(p) = self.peers.get_mut(&from).filter(|p| p.is_node()) else { return };
        if matches!(p.state, State::Up { .. }) {
            p.failed(now);
        }
        p.state = State::Waiting { since: now };
        p.link = p.link.again(now);
        self.forget(now, from, true);
        self.send_init(from);
        self.run(now);
    }

    pub fn down(&mut self, now: u64, from: Neighbour) {
        let Some(p) = self.peers.get_mut(&from).filter(|p| p.is_node()) else { return };
        let lower = self.settings.call < from.call;
        if matches!(p.state, State::Up { .. }) {
            p.failed(now);
        }
        let wait = match p.state {
            State::Down { .. } => return,
            State::Closing { renew: true } => 0,
            State::Up { since } if now >= since + STABLE => {
                p.failures = 0;
                RETURN[usize::from(!lower)]
            }
            _ => {
                p.failures += 1;
                RETRY[usize::from(p.failures > 1)]
            }
        };
        // a neighbour found is called by the node with the lower call only
        let calls = p.found.is_none() || lower;
        p.state = State::Down { open: calls.then_some(now + wait) };
        p.link = p.link.again(now);
        let given_up = p.found.is_some() && p.failures >= FOUND_TRIES;
        self.forget(now, from, true);
        if given_up {
            self.peers.remove(&from);
        }
        self.run(now);
    }

    /// The call of the node in the settings.
    pub fn call(&self) -> Callsign {
        self.settings.call
    }

    /// The neighbour has set the link up again (SABM on the link).
    pub fn restarted(&mut self, now: u64, from: Neighbour) {
        self.up(now, from);
    }

    /// An I frame; whatever is in it. PID 0xF0 on such a link comes here too (`plain`).
    pub fn received(&mut self, now: u64, from: Neighbour, plain: bool, data: &[u8]) {
        let Some(p) = self.peers.get(&from).filter(|p| p.is_node()) else { return };
        let state = p.state;
        match (Message::read(data), state) {
            // nothing else counts before
            (Some(Message::Init { high, compression }), _) => {
                // text that begins like one
                if !plain || FlexNet::is_init(data) {
                    self.started(now, from, high, compression);
                }
            }
            (Some(m), State::Up { .. }) => match m {
                Message::Init { .. } => {}
                Message::Time(t) => self.timed(now, from, t),
                Message::Poll => self.polled(now, from),
                Message::Routes(items) => self.routes(now, from, &items),
                Message::Limit { cost, lost } => self.limited(now, from, cost, lost),
                Message::Query(q) => self.query(now, from, q),
            },
            _ => {}
        }
        self.run(now);
    }

    /// The init of a neighbour. On a link that is up it starts the exchange again.
    fn started(&mut self, now: u64, from: Neighbour, high: u8, compression: bool) {
        let first = self.settings.call < from.call;
        let Some(p) = self.peers.get_mut(&from) else { return };
        let answer = match p.state {
            State::Waiting { .. } => {
                (p.state, p.confirmed) = (State::Up { since: now }, true);
                false
            }
            State::Up { .. } => p.link.answered.is_none_or(|t| now >= t + AGAIN),
            _ => return,
        };
        p.link.start(now, first, high, compression);
        if answer {
            p.link.answered = Some(now);
            p.link.init = now;
        }
        let (cost, high) = (p.link.cost(), p.link.high(from));
        self.forget(now, from, false);
        if answer {
            self.send_init(from);
        }
        if self.horizon() != LIMIT {
            self.send(from, &Message::Limit { cost: self.horizon(), lost: false });
        }
        if let Some(cost) = cost {
            self.set_direct(now, from, cost, high);
            self.review(from);
        }
    }

    fn send_init(&mut self, to: Neighbour) {
        let s = &self.settings;
        let high = s.high.max(s.call.ssid()).min(15);
        self.send(to, &Message::Init { high, compression: s.compression });
    }

    fn limited(&mut self, now: u64, from: Neighbour, cost: u32, lost: bool) {
        let Some(p) = self.peers.get_mut(&from) else { return };
        p.link.limit = cost;
        if lost && p.link.repeated.is_none_or(|t| now >= t + AGAIN) {
            p.link.repeated = Some(now);
            for e in self.table.values_mut() {
                if let Some(Slot::Told { cost, .. }) = e.slots.get_mut(&from) {
                    // worse than that is every cost
                    *cost = 0;
                }
            }
        }
        self.review(from);
    }

    /// A UI frame to FLXNET with PID 0xCE has been heard.
    pub fn announced(&mut self, now: u64, from: Neighbour) {
        let own = self.is_own(from.call, from.call.ssid());
        if own || !from.call.is_valid() || !self.find.iter().any(|(p, _)| *p == from.port) {
            return;
        }
        if !self.peers.contains_key(&from) {
            self.make_place(now);
        }
        let found = self.peers.values().filter(|p| p.found.is_some()).count();
        match self.peers.get_mut(&from) {
            Some(p) => p.found = p.found.map(|_| now),
            None if found < MAX_FOUND => {
                let first = self.settings.call < from.call;
                let p = Peer {
                    kind: PeerKind::FlexNet,
                    high: 0,
                    option: LinkOption::Normal,
                    found: Some(now),
                    confirmed: false,
                    state: State::Down { open: first.then_some(now + FIRST_CALL) },
                    failures: 0,
                    outages: VecDeque::new(),
                    extra: 0,
                    link: Link::new(now),
                };
                self.peers.insert(from, p);
                // it may not know this node yet
                for (_, at) in self.find.iter_mut().filter(|(p, _)| *p == from.port) {
                    *at = now;
                }
            }
            None => {}
        }
        self.run(now);
    }

    /// Forgets a neighbour that has only said it is one, if there are too many to find another.
    fn make_place(&mut self, now: u64) {
        if self.peers.values().filter(|p| p.found.is_some()).count() < MAX_FOUND {
            return;
        }
        let gives_way = |p: &Peer| p.is_unconfirmed() && matches!(p.state, State::Down { .. });
        let all = self.peers.iter().filter(|(_, p)| gives_way(p));
        let oldest = all.filter_map(|(n, p)| Some((p.found?, *n))).min();
        if let Some((_, n)) = oldest.filter(|(t, _)| now >= t + FOUND_PLACE) {
            self.peers.remove(&n);
        }
    }

    /// Whether the neighbour is one that has been found and has only said so far that it is a
    /// node.
    pub fn is_unconfirmed(&self, n: Neighbour) -> bool {
        self.peers.get(&n).is_some_and(Peer::is_unconfirmed)
    }

    /// Since when the link to such a neighbour waits for its init.
    pub fn unconfirmed_since(&self, n: Neighbour) -> Option<u64> {
        match self.peers.get(&n).filter(|p| p.is_unconfirmed())?.state {
            State::Waiting { since } => Some(since),
            _ => None,
        }
    }

    /// Whether text is the init of a node that sends it with the PID of text.
    pub fn is_init(data: &[u8]) -> bool {
        (4..=6).contains(&data.len()) && matches!(Message::read(data), Some(Message::Init { .. }))
    }

    /// Such a neighbour is none: its link is a user's.
    pub fn is_no_node(&mut self, now: u64, n: Neighbour) {
        if self.is_unconfirmed(n) {
            self.peers.remove(&n);
            self.forget(now, n, true);
        }
    }

    /// I frames of the link not acknowledged yet, told after every change.
    pub fn waiting(&mut self, now: u64, to: Neighbour, frames: usize) {
        if let Some(p) = self.peers.get_mut(&to) {
            p.link.queued = frames;
            self.run(now);
        }
    }

    /// The I frames of the link since it was made, and how many of them were repetitions.
    pub fn carried(&mut self, n: Neighbour, sent: u32, again: u32) {
        if let Some(p) = self.peers.get_mut(&n) {
            p.link.carried(sent, again);
        }
    }

    /// Whether the neighbour is a node, of the settings or found: then a connect of it to the
    /// node's call is a link between nodes and gets no greeting.
    pub fn knows(&self, n: Neighbour) -> bool {
        self.peers.get(&n).is_some_and(Peer::is_node)
    }

    /// The neighbour a connect to `to` leaves through, with the cost of the way.
    pub fn route(&self, to: Callsign) -> Option<(Neighbour, u32)> {
        self.lookup(to).map(|(_, b)| (b.via, b.cost))
    }

    pub fn destinations(&self) -> impl Iterator<Item = Destination> {
        self.table.iter().filter_map(|(&call, e)| {
            let b = e.best?;
            let hidden = self.peers.get(&b.via)?.option.is_hidden();
            Some(Destination { call, high: b.high, cost: b.cost, via: b.via, hidden })
        })
    }

    /// The cost of the way to `to` over each neighbour.
    pub fn costs(&self, to: Callsign) -> Vec<(Neighbour, u32)> {
        let Some((e, _)) = self.lookup(to) else { return Vec::new() };
        let cost = |(n, p): (&Neighbour, &Peer)| Some((*n, e.cost(*n, p)?.cost));
        self.peers.iter().filter_map(cost).collect()
    }

    /// The kind of a neighbour and its upper SSID.
    pub fn peer(&self, n: Neighbour) -> Option<(PeerKind, u8)> {
        self.peers.get(&n).map(|p| (p.kind, p.high(n)))
    }

    pub fn peers(&self) -> impl Iterator<Item = PeerInfo> {
        let mut destinations: BTreeMap<Neighbour, usize> = BTreeMap::new();
        for (&n, s) in self.table.values().flat_map(|e| &e.slots) {
            if matches!(s, Slot::Learned { .. }) {
                *destinations.entry(n).or_default() += 1;
            }
        }
        self.peers.iter().map(move |(&n, p)| {
            let local = match p.kind {
                PeerKind::Local { cost } => Some(cost.min(MAX_LOCAL)).filter(|c| *c > 0),
                PeerKind::FlexNet => None,
            };
            PeerInfo {
                neighbour: n,
                kind: p.kind,
                option: p.option,
                found: p.found.is_some(),
                state: p.state(),
                high: p.high(n),
                own: p.link.own(),
                other: p.link.other,
                cost: local.or(p.link.cost()),
                destinations: destinations.get(&n).copied().unwrap_or(0),
            }
        })
    }

    /// The round trips to a neighbour measured last, in ms.
    pub fn times(&self, n: Neighbour) -> Vec<u32> {
        self.peers.get(&n).map_or_else(Vec::new, |p| p.link.times().collect())
    }

    /// Neighbours header compression is agreed with.
    pub fn compressed(&self) -> impl Iterator<Item = Neighbour> {
        let both = |p: &Peer| self.settings.compression && p.link.compression;
        self.peers.iter().filter(move |(_, p)| both(p)).map(|(n, _)| *n)
    }

    /// Does what is due; the next time it wants to be called.
    pub fn poll(&mut self, now: u64) -> Option<u64> {
        self.run(now);
        let peers = self.peers.values().filter_map(Peer::next);
        let held = self.held.first().map(|(t, _)| *t);
        let find = self.find.iter().map(|(_, t)| *t);
        let next = peers.chain(held).chain(find).chain(self.next_ask()).min();
        next.map(|t| t.max(now + 1))
    }

    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    fn run(&mut self, now: u64) {
        self.end_waits(now);
        self.end_asks(now);
        for i in 0..self.find.len() {
            let (port, at) = &mut self.find[i];
            if *at <= now {
                *at = now + ANNOUNCE;
                self.out.push(Out::Announce { port: *port });
            }
        }
        for n in self.peers.keys().copied().collect::<Vec<_>>() {
            let Some(p) = self.peers.get_mut(&n) else { continue };
            match p.state {
                State::Down { open: Some(t) } if t <= now => {
                    p.state = State::Connecting;
                    self.out.push(Out::Open { to: n });
                }
                State::Down { open: None } if p.found.is_some_and(|t| now >= t + FOUND_KEPT) => {
                    self.peers.remove(&n);
                }
                State::Waiting { since } if now >= since + INIT_LOST => self.close(now, n, false),
                State::Up { .. } => self.serve(now, n),
                _ => {}
            }
        }
        if self.has_room_again() {
            self.tell_limit(true);
        }
    }

    /// Ends a link. `renew`: only to start again with other settings.
    fn close(&mut self, now: u64, n: Neighbour, renew: bool) {
        let Some(p) = self.peers.get_mut(&n) else { return };
        if matches!(p.state, State::Down { .. } | State::Closing { .. }) {
            return;
        }
        p.state = State::Closing { renew };
        p.link = p.link.again(now);
        self.out.push(Out::Close { to: n });
        self.forget(now, n, true);
    }

    /// Forgets a neighbour, with its link.
    fn remove(&mut self, now: u64, n: Neighbour) {
        self.close(now, n, false);
        self.peers.remove(&n);
        self.forget(now, n, true);
    }
}

#[cfg(test)]
mod tests;
