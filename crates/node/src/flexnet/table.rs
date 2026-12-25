//! The destinations: what each neighbour has told, what it has been told, the best way.
//!
//! For each destination a link carries records in one direction at a time: a record replaces
//! what the other node has been told before, on both sides. Other nodes keep one number per
//! neighbour for both, so a node that remembered more would count on ways they have forgotten.

use std::collections::BTreeMap;

use ax25::Callsign;

use super::wire::Record;
use super::{FlexNet, LinkOption, Neighbour, Peer, overlap};

/// The destinations kept at most, and how many there may be when a table that was full takes
/// them again.
pub(super) const MAX_DESTINATIONS: usize = 4000;
const ROOM_AGAIN: usize = MAX_DESTINATIONS / 8 * 7;
/// Those who found themselves add none beyond so many: the rest is for the neighbours of the
/// settings.
const MAX_FROM_FOUND: usize = MAX_DESTINATIONS / 2;
/// Added to every way over a link with [`LinkOption::Dearer`].
const DEARER: u32 = 2000;
/// After a way has become worse no improvement is told for so long, and twice its new cost.
const HOLD: u64 = 60_000;
/// The latter for a way that is gone, and at most.
const HOLD_GONE: u64 = 120_000;

/// A destination and a neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Slot {
    /// It is the neighbour.
    Direct { cost: u32, high: u8 },
    /// The neighbour has told it. `told`: it had been told this destination before and may
    /// still count on it. `crossed`: so it does, both have told it at the same time.
    Learned { cost: u32, high: u8, told: bool, crossed: bool },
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

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Entry {
    pub slots: BTreeMap<Neighbour, Slot>,
    pub best: Option<Best>,
    /// No improvement is told before.
    hold: u64,
}

impl Entry {
    /// The cost over a neighbour as this node sees it.
    pub fn cost(&self, n: Neighbour, option: LinkOption) -> Option<Best> {
        use LinkOption::*;
        let (cost, high, closed) = match *self.slots.get(&n)? {
            Slot::Direct { cost, high } => (cost, high, matches!(option, OwnHidden)),
            Slot::Learned { cost, high, .. } => {
                (cost, high, matches!(option, SubnetHidden | Silent))
            }
            _ => return None,
        };
        let closed = closed || matches!(option, Hidden | Secret);
        let cost = cost + if option == Dearer { DEARER } else { 0 };
        Some(Best { closed, cost, via: n, high })
    }

    /// Ways that may be passed on first, so that others come the way they have been told.
    fn find_best(&self, peers: &BTreeMap<Neighbour, Peer>) -> Option<Best> {
        let ways = self.slots.keys().filter_map(|n| self.cost(*n, peers.get(n)?.option));
        ways.min_by_key(|b| (b.closed, b.cost, b.via))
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
    pub fn change(&self, now: u64, call: Callsign, n: Neighbour, p: &Peer) -> Option<Record> {
        let link = p.link.cost()?;
        let offer = self.offer(call, n, p);
        let gone = |high| Some(Record { call, high, cost: 0 });
        let better = now >= self.hold;
        let new = offer.filter(|_| better && !p.link.choked);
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
                let tell = cost > told || high != old || better && cost * 5 < told * 4;
                tell.then_some(Record { call, high, cost })
            }
        }
    }

    /// The neighbour has been sent the record.
    pub fn told(&mut self, n: Neighbour, r: &Record) {
        let old = self.slots.get(&n).copied();
        let slot = match old {
            Some(Slot::Learned { cost, high, .. }) if r.cost == 0 => {
                Slot::Learned { cost, high, told: false, crossed: false }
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
            Some(Slot::Learned { cost: r.cost, high: r.high, told, crossed })
        };
        match slot {
            Some(s) => e.slots.insert(from, s),
            None => e.slots.remove(&from),
        };
        self.refresh(now, r.call);
    }

    /// The cost of the way to a neighbour itself.
    pub(super) fn set_direct(&mut self, now: u64, n: Neighbour, cost: u32, high: u8) {
        self.table.entry(n.call).or_default().slots.insert(n, Slot::Direct { cost, high });
        self.refresh(now, n.call);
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
        let Some(e) = self.table.get_mut(&call) else { return };
        let best = e.find_best(&self.peers);
        let hold = match (e.best, best) {
            (Some(old), Some(new)) if new.cost > old.cost => {
                Some(HOLD + (u64::from(new.cost) * 200).min(HOLD_GONE))
            }
            (Some(_), None) => Some(HOLD + HOLD_GONE),
            _ => None,
        };
        if let Some(ms) = hold {
            self.held.remove(&(e.hold, call));
            e.hold = now + ms;
            self.held.insert((e.hold, call));
        }
        e.best = best;
        if best.is_none() {
            e.slots.retain(|_, s| *s != Slot::Again);
        }
        for (n, p) in &mut self.peers {
            match e.change(now, call, *n, p) {
                Some(_) => p.link.due.insert(call),
                None => p.link.due.remove(&call),
            };
        }
        if e.slots.is_empty() && e.hold <= now {
            self.held.remove(&(e.hold, call));
            self.table.remove(&call);
        }
    }

    pub(super) fn refresh_all(&mut self, now: u64) {
        for call in self.table.keys().copied().collect::<Vec<_>>() {
            self.refresh(now, call);
        }
    }

    /// What the neighbour is to hear, after a change of its link.
    pub(super) fn review(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n) else { return };
        let due = self.table.iter().filter(|(c, e)| e.change(now, **c, n, p).is_some());
        p.link.due = due.map(|(c, _)| *c).collect();
    }

    /// Improvements held back that may be told now.
    pub(super) fn end_holds(&mut self, now: u64) {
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
        if self.is_own(to, to.ssid()) {
            return None;
        }
        let first = Callsign::parse(&format!("{}-0", to.call())).filter(|f| *f <= to)?;
        let entries = self.table.range(first..=to).filter_map(|(c, e)| Some((c, e, e.best?)));
        let fits = entries.filter(|(_, _, b)| b.high >= to.ssid());
        fits.min_by_key(|(c, _, b)| (b.high - c.ssid(), b.cost)).map(|(_, e, b)| (e, b))
    }
}
