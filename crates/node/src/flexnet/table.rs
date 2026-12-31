//! The destinations: what each neighbour has told, what it has been told, the best way.
//!
//! For each destination a link carries records in one direction at a time: a record replaces
//! what the other node has been told before, on both sides. Other nodes keep one number per
//! neighbour for both, so a node that remembered more would count on ways they have forgotten.

use std::collections::BTreeMap;

use ax25::Callsign;

use super::link::Rank;
use super::wire::Record;
use super::{FlexNet, LinkOption, Neighbour, Peer, overlap};

/// The destinations kept at most, and how many there may be when a table that was full takes
/// them again.
pub(super) const MAX_DESTINATIONS: usize = 4000;
const ROOM_AGAIN: usize = MAX_DESTINATIONS / 8 * 7;
/// Those who found themselves add none beyond so many: the rest is for the neighbours of the
/// settings.
const MAX_FROM_FOUND: usize = MAX_DESTINATIONS / 2;
/// Nothing is nearer than the neighbour itself: less than this part of the cost of the link counts
/// as so much. (Both ends follow what they measure in steps, so an honest neighbour may take the
/// link for cheaper than this node does, by up to three tenths.)
const LEAST: (u32, u32) = (2, 3);
/// Added to every way over a link with [`LinkOption::Dearer`].
const DEARER: u32 = 2000;
/// A way that is gone is replaced only by one that cannot lead back here for so long, and twice
/// the round trip of the slowest link: then the others have heard of it. (X)NET tells its
/// neighbours something every 21 s only.
const WAIT: u64 = 30_000;
const WAIT_LINKS: u64 = 2;
/// The wait starts again while the ways left out get worse, as those that go in circles do, but
/// takes no longer than this in all.
pub(super) const WAIT_MOST: u64 = 300_000;
/// A cost that has risen counts as the one before for so long. At the second rise in that time the
/// way is taken for one in circles, and the wait is no shorter than this.
const RISING: u64 = 120_000;
const RISES: u32 = 2;

/// A destination and a neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Slot {
    /// It is the neighbour.
    Direct { cost: u32, high: u8 },
    /// The neighbour has told it. `told`: it had been told this destination before and may
    /// still count on it. `crossed`: so it does, both have told it at the same time. `least`: it
    /// counts as so much at least.
    Learned {
        cost: u32,
        high: u8,
        told: bool,
        crossed: bool,
        #[serde(default)]
        least: u32,
    },
    /// The neighbour has been told it. `again`: once more, after it took that back.
    Told { cost: u32, high: u8, again: bool },
    /// Told, but the neighbour has taken the destination back since: it is told once more.
    Again,
    /// The neighbour has nothing to tell any more, and may count on what it was told once.
    Lost { high: u8 },
}

/// The way that is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Best {
    /// Not passed on to others.
    pub closed: bool,
    pub cost: u32,
    pub via: Neighbour,
    pub high: u8,
}

/// The way used is gone, and those left may lead over this node: other nodes may count on what
/// they were told before.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Wait {
    since: u64,
    until: u64,
    /// The cost of the way that is gone: nodes behind this one are further away than that.
    below: u32,
    /// Its neighbour, as long as that still has a way, if a worse one.
    stay: Option<Neighbour>,
    /// The cheapest of the ways left out.
    left_out: Option<u32>,
}

/// The way over the same neighbour has become worse.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Rise {
    /// The cost before.
    from: u32,
    times: u32,
    until: u64,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Entry {
    pub slots: BTreeMap<Neighbour, Slot>,
    pub best: Option<Best>,
    #[serde(default)]
    wait: Option<Wait>,
    #[serde(default)]
    rise: Option<Rise>,
    /// A connect has come back over this neighbour's way: it is not used until then.
    #[serde(default)]
    circle: Option<(Neighbour, u64)>,
}

impl Entry {
    /// The cost over a neighbour as this node sees it.
    pub fn cost(&self, n: Neighbour, p: &Peer) -> Option<Best> {
        use LinkOption::*;
        let option = p.option;
        let (cost, high, closed) = match *self.slots.get(&n)? {
            Slot::Direct { cost, high } => (cost, high, matches!(option, OwnHidden)),
            Slot::Learned { cost, high, least, .. } => {
                let cost = cost.max(least);
                (cost, high, matches!(option, SubnetHidden | Silent))
            }
            _ => return None,
        };
        let closed = closed || matches!(option, Hidden | Secret);
        let cost = cost + p.extra + if option == Dearer { DEARER } else { 0 };
        Some(Best { closed, cost, via: n, high })
    }

    /// The ways there are, without those that may lead back here (`left_out`: only those).
    fn ways<'a>(
        &'a self,
        peers: &'a BTreeMap<Neighbour, Peer>,
        left_out: bool,
    ) -> impl Iterator<Item = Best> + 'a {
        let ways = self.slots.keys().filter_map(|n| self.cost(*n, peers.get(n)?));
        ways.filter(move |b| {
            let fits = |w: Wait| w.stay == Some(b.via) || self.is_nearer(peers, b.via, w.below);
            let back = self.circle.is_some_and(|(n, _)| n == b.via);
            (!back && self.wait.is_none_or(fits)) != left_out
        })
    }

    /// Ways that may be passed on first, so that others come the way they have been told.
    fn find_best(&self, peers: &BTreeMap<Neighbour, Peer>) -> Option<Best> {
        self.ways(peers, false).min_by_key(|b| (b.closed, b.cost, b.via))
    }

    /// Whether the neighbour is nearer to the destination than `below`, so that its way cannot
    /// lead over a node that was `below` away. What it has told is its own cost, one eighth and
    /// the link.
    fn is_nearer(&self, peers: &BTreeMap<Neighbour, Peer>, n: Neighbour, below: u32) -> bool {
        let Some(Slot::Learned { cost, least, .. }) = self.slots.get(&n) else { return true };
        let link = peers.get(&n).and_then(|p| p.link.cost()).unwrap_or(0);
        u64::from(cost.max(least).saturating_sub(link)) * 8 < u64::from(below) * 9
    }

    /// Finds the best way again. One that may lead back here does not follow at once, but after
    /// a wait of `ms`.
    fn choose(&mut self, now: u64, peers: &BTreeMap<Neighbour, Peer>, ms: u64) {
        let is_told = |slots: &BTreeMap<Neighbour, Slot>, n: &Neighbour| {
            matches!(slots.get(n), Some(Slot::Learned { .. }))
        };
        self.rise = self.rise.filter(|r| now < r.until);
        self.wait = self.wait.filter(|w| now < w.until);
        self.circle = self.circle.filter(|(n, t)| now < *t && is_told(&self.slots, n));
        if let Some(mut w) = self.wait {
            // (it has none any more, whatever it finds next)
            w.stay = w.stay.filter(|n| is_told(&self.slots, n));
            self.wait = Some(w);
            let left_out = self.ways(peers, true).map(|b| b.cost).min();
            if w.left_out.is_some_and(|old| left_out.is_none_or(|new| new > old)) {
                w.until = w.until.max((now + ms).min(w.since + WAIT_MOST));
            }
            self.wait = Some(Wait { left_out, ..w });
        }
        let best = self.find_best(peers);
        let old = std::mem::replace(&mut self.best, best);
        // (nobody has been told of a closed one)
        let Some(old) = old.filter(|b| !b.closed) else { return };
        if self.best.is_some_and(|b| b.via == old.via && b.cost > old.cost) {
            let r = self.rise.unwrap_or(Rise { from: old.cost, times: 0, until: 0 });
            let from = r.from.min(old.cost);
            self.rise = Some(Rise { from, times: r.times + 1, until: now + RISING });
        }
        let below = self.wait.map_or(old.cost, |w| w.below.min(old.cost));
        let below = self.rise.map_or(below, |r| r.from.min(below));
        let in_circles = self.rise.is_some_and(|r| r.times >= RISES);
        let is_sure =
            |b: Best| b.via == old.via && !in_circles || self.is_nearer(peers, b.via, below);
        if self.best.is_some_and(is_sure) {
            return;
        }
        let since = self.wait.map_or(now, |w| w.since);
        let stay = Some(old.via).filter(|n| !in_circles && is_told(&self.slots, n));
        // (after the wait any way will do, also the one that has risen)
        self.rise = self.rise.filter(|_| !in_circles);
        let ms = if in_circles { ms.max(RISING) } else { ms };
        let until = (now + ms).min(since + WAIT_MOST);
        self.wait = Some(Wait { since, until, below, stay, left_out: None });
        let left_out = self.ways(peers, true).map(|b| b.cost).min();
        self.wait = self.wait.map(|w| Wait { left_out, ..w });
        self.best = self.find_best(peers);
    }

    /// When the ways left out are to be looked at again.
    fn until(&self) -> Option<u64> {
        let ends = [self.wait.map(|w| w.until), self.circle.map(|(_, t)| t)];
        ends.into_iter().flatten().min()
    }

    /// How urgent the record is for the neighbour.
    pub fn rank(&self, n: Neighbour, r: &Record) -> Rank {
        match self.slots.get(&n) {
            _ if r.cost == 0 => Rank::Gone,
            Some(Slot::Told { cost, .. }) if r.cost > *cost => Rank::Worse,
            Some(Slot::Told { .. } | Slot::Learned { .. }) => Rank::Better,
            // (it may count on something better still)
            Some(Slot::Lost { .. }) => Rank::Worse,
            _ => Rank::New,
        }
    }

    /// The cost to tell the neighbour, whatever it knows; None: this destination is not for it.
    fn offer(&self, call: Callsign, n: Neighbour, p: &Peer) -> Option<(u32, u8)> {
        let b = self.best.filter(|b| !b.closed && b.via != n)?;
        let mute = matches!(p.option, LinkOption::Silent | LinkOption::ListenOnly);
        if mute || overlap(call, b.high, n.call, p.link.high(n)) {
            return None;
        }
        let cost = b.cost + b.cost / 8 + p.link.cost()?;
        (cost < p.link.limit).then_some((cost, b.high))
    }

    /// The record the neighbour is to get now, if any.
    pub fn change(&self, call: Callsign, n: Neighbour, p: &Peer) -> Option<Record> {
        let link = p.link.cost()?;
        let offer = self.offer(call, n, p);
        let gone = |high| Some(Record { call, high, cost: 0 });
        let new = offer.filter(|_| !p.link.choked);
        let new = new.map(|(cost, high)| Record { call, high, cost });
        match *self.slots.get(&n).unwrap_or(&Slot::Again) {
            Slot::Direct { .. } => None,
            Slot::Again => new,
            Slot::Lost { high } if offer.is_none() => gone(high),
            Slot::Lost { .. } => new,
            Slot::Learned { cost, high, crossed, .. } => {
                let much = new.filter(|r| r.cost + 2 * link <= cost);
                much.or_else(|| gone(high).filter(|_| crossed))
            }
            Slot::Told { cost: told, high: old, .. } => {
                let Some((cost, high)) = offer else { return gone(old) };
                // worse only once the eighth is used up: until then nobody nearer than this
                // node takes its way for a better one
                let worse = self.best.is_some_and(|b| b.cost + link > told);
                let tell = worse || high != old || cost * 5 < told * 4;
                tell.then_some(Record { call, high, cost })
            }
        }
    }

    /// The neighbour has been sent the record.
    pub fn told(&mut self, n: Neighbour, r: &Record) {
        let old = self.slots.get(&n).copied();
        let slot = match old {
            Some(Slot::Learned { cost, high, least, .. }) if r.cost == 0 => {
                Slot::Learned { cost, high, least, told: false, crossed: false }
            }
            _ if r.cost == 0 => {
                self.slots.remove(&n);
                return;
            }
            old => {
                let again = matches!(old, Some(Slot::Again | Slot::Told { again: true, .. }));
                Slot::Told { cost: r.cost, high: r.high, again }
            }
        };
        self.slots.insert(n, slot);
    }
}

impl FlexNet {
    /// A record of the neighbour; `crossed`: it came although this node had the right to send.
    pub(super) fn learn(&mut self, now: u64, from: Neighbour, r: &Record, crossed: bool) {
        // the way to the neighbour itself is measured
        if self.is_own(r.call, r.high) || r.call == from.call {
            return;
        }
        let gone = r.cost == 0 || r.cost >= self.horizon();
        if !self.table.contains_key(&r.call) {
            if gone {
                return;
            }
            let found = self.peers.get(&from).is_some_and(|p| p.found.is_some());
            if found && self.table.len() >= MAX_FROM_FOUND {
                return;
            }
            if self.table.len() >= MAX_DESTINATIONS {
                self.full = true;
                return;
            }
        }
        let e = self.table.entry(r.call).or_default();
        let old = e.slots.get(&from).copied();
        let slot = if gone {
            match old {
                Some(Slot::Learned { told: true, high, .. }) => Some(Slot::Lost { high }),
                Some(Slot::Told { again: false, .. }) => Some(Slot::Again),
                Some(Slot::Learned { .. }) => None,
                old => old,
            }
        } else {
            let (told, before) = match old {
                Some(Slot::Learned { told, crossed, .. }) => (told, crossed),
                Some(Slot::Told { .. } | Slot::Lost { .. }) => (true, false),
                _ => (false, false),
            };
            let crossed = before || told && crossed;
            let link = self.peers.get(&from).and_then(|p| p.link.cost()).unwrap_or(0);
            let least = link * LEAST.0 / LEAST.1;
            Some(Slot::Learned { cost: r.cost, high: r.high, told, crossed, least })
        };
        match slot {
            Some(s) => e.slots.insert(from, s),
            None => e.slots.remove(&from),
        };
        self.refresh(now, r.call);
    }

    /// The cost of the way to a neighbour itself. What lies behind it may be as much nearer.
    pub(super) fn set_direct(&mut self, now: u64, n: Neighbour, cost: u32, high: u8) {
        self.table.entry(n.call).or_default().slots.insert(n, Slot::Direct { cost, high });
        self.refresh(now, n.call);
        let new = cost * LEAST.0 / LEAST.1;
        let mut nearer = Vec::new();
        for (call, e) in &mut self.table {
            if let Some(Slot::Learned { cost, least, .. }) = e.slots.get_mut(&n)
                && *least > new
            {
                if *cost < *least {
                    nearer.push(*call);
                }
                *least = new;
            }
        }
        for call in nearer {
            self.refresh(now, call);
        }
    }

    /// Forgets everything told by the neighbour and to it, `all`: also the way to itself.
    pub(super) fn forget(&mut self, now: u64, n: Neighbour, all: bool) {
        let mut calls = Vec::new();
        for (call, e) in &mut self.table {
            let old = e.slots.get(&n);
            if old.is_some_and(|s| all || !matches!(s, Slot::Direct { .. })) {
                e.slots.remove(&n);
                calls.push(*call);
            }
        }
        for call in calls {
            self.refresh(now, call);
        }
    }

    /// Finds the best way to the destination again, and who is to hear of it.
    pub(super) fn refresh(&mut self, now: u64, call: Callsign) {
        let slowest = self.peers.values().filter_map(|p| p.link.cost()).max().unwrap_or(0);
        let wait = WAIT + WAIT_LINKS * 100 * u64::from(slowest);
        let Some(e) = self.table.get_mut(&call) else { return };
        let before = e.until();
        e.choose(now, &self.peers, wait);
        let after = e.until();
        if before != after {
            before.map(|t| self.held.remove(&(t, call)));
            after.map(|t| self.held.insert((t, call)));
        }
        if e.best.is_none() {
            e.slots.retain(|_, s| *s != Slot::Again);
        }
        for (n, p) in &mut self.peers {
            match e.change(call, *n, p) {
                Some(_) => p.link.due.insert(call),
                None => p.link.due.remove(&call),
            };
        }
        if e.slots.is_empty() && e.wait.is_none() {
            self.table.remove(&call);
        }
    }

    /// A connect to `to` has come back here on the way over `n`: other ways only for a while.
    pub fn leads_back(&mut self, now: u64, to: Callsign, n: Neighbour) {
        let Some((call, _, _)) = self.find(to) else { return };
        let Some(e) = self.table.get_mut(&call) else { return };
        let before = e.until();
        e.circle = Some((n, now + RISING));
        // (`refresh` puts in what holds then)
        before.map(|t| self.held.remove(&(t, call)));
        e.until().map(|t| self.held.insert((t, call)));
        self.refresh(now, call);
    }

    pub(super) fn refresh_all(&mut self, now: u64) {
        for call in self.table.keys().copied().collect::<Vec<_>>() {
            self.refresh(now, call);
        }
    }

    /// What the neighbour is to hear, after a change of its link.
    pub(super) fn review(&mut self, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n) else { return };
        let due = self.table.iter().filter(|(c, e)| e.change(**c, n, p).is_some());
        p.link.due = due.map(|(c, _)| *c).collect();
    }

    /// The destinations whose wait is over: any way will do now.
    pub(super) fn end_waits(&mut self, now: u64) {
        while let Some(&(at, call)) = self.held.first().filter(|(at, _)| *at <= now) {
            self.held.remove(&(at, call));
            self.refresh(now, call);
        }
    }

    /// Whether destinations have been turned away and there is room for them now; told once.
    pub(super) fn has_room_again(&mut self) -> bool {
        let room = self.full && self.table.len() <= ROOM_AGAIN;
        self.full &= !room;
        room
    }

    /// The destination `to` belongs to, with its way: the one with the fewest SSIDs, then the
    /// nearest.
    pub(super) fn lookup(&self, to: Callsign) -> Option<(&Entry, Best)> {
        self.find(to).map(|(_, e, b)| (e, b))
    }

    fn find(&self, to: Callsign) -> Option<(Callsign, &Entry, Best)> {
        if self.is_own(to, to.ssid()) {
            return None;
        }
        let first = Callsign::parse(&format!("{}-0", to.call())).filter(|f| *f <= to)?;
        let entries = self.table.range(first..=to).filter_map(|(c, e)| Some((c, e, e.best?)));
        let fits = entries.filter(|(_, _, b)| b.high >= to.ssid());
        fits.min_by_key(|(c, _, b)| (b.high - c.ssid(), b.cost)).map(|(c, e, b)| (*c, e, b))
    }
}
