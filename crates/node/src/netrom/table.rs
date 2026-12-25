//! The nodes and the ways to them.
//!
//! A neighbour tells what it reaches in one of two ways: by quality (NODES broadcasts, repeated
//! again and again) or by time (INP3, each change once). Ways of both kinds stand side by side:
//! a quality is worth a time ([`time_of`]), and **the faster way wins**, on equal terms the
//! measured one ([`Table::best`]). Both get worse with every node on the way, so what goes over
//! from one kind to the other cannot go round for ever.

use std::collections::{BTreeMap, BTreeSet};

use ax25::Callsign;

use super::wire::{self, Alias, MAX_HOPS, UNREACHABLE};
use crate::Neighbour;

/// The nodes kept at most.
pub(super) const MAX_NODES: usize = 1000;
/// Ways by quality kept for a node. (Those by time are told only once, so all are kept.)
const MAX_HEARD: usize = 3;
/// How many ageing steps a way by quality lasts without being heard of again.
pub(super) const LIFE: u8 = 6;
/// The steps it has left at least to be told to others.
const FRESH: u8 = 4;
/// What a neighbour tells of itself: the quality of the way is that of its link.
pub(super) const ITSELF: u16 = 256;

const ZERO_TIME: u32 = 13_107;
const SCALE: u32 = 671_089;

/// The time (10 ms) a quality is worth, as (X)NET counts it.
pub(super) fn time_of(quality: u8) -> u16 {
    match quality {
        0..=10 => UNREACHABLE,
        q => (ZERO_TIME - (u32::from(q) * SCALE).isqrt()) as u16,
    }
}

/// The quality of a time; never better than one that is worth the time.
pub(super) fn quality_of(time: u16) -> u8 {
    let rest = ZERO_TIME.saturating_sub(u32::from(time));
    (rest * rest / SCALE).min(255) as u8
}

/// The quality `told` by a neighbour behind the link to it. Always less than told, or a loop
/// would keep itself alive.
fn over_link(told: u16, link: u8) -> u8 {
    ((told * u16::from(link)) >> 8) as u8
}

/// What the link to a neighbour costs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Cost {
    pub quality: u8,
    /// Measured (10 ms); None: the link has no INP3.
    pub time: Option<u16>,
    /// It could not be set up lately.
    pub failing: bool,
}

/// By quality.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Heard {
    via: Neighbour,
    /// As the neighbour told it, or [`ITSELF`].
    told: u16,
    /// Ageing steps left; None: does not age.
    left: Option<u8>,
}

/// By time, as the neighbour told it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Timed {
    pub time: u16,
    pub hops: u8,
    pub options: Vec<u8>,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Node {
    alias: Alias,
    heard: Vec<Heard>,
    timed: BTreeMap<Neighbour, Timed>,
}

/// A way to a node, with the link to the neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub via: Neighbour,
    /// In 10 ms, below [`UNREACHABLE`].
    pub time: u16,
    pub quality: u8,
    /// Of a way by quality an estimate.
    pub hops: u8,
    pub measured: bool,
    /// Good enough to be told to others.
    pub fresh: bool,
    pub failing: bool,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Table {
    nodes: BTreeMap<Callsign, Node>,
    costs: BTreeMap<Neighbour, Cost>,
    /// Nodes whose best way may be another one now.
    pub changed: BTreeSet<Callsign>,
}

impl Table {
    fn ways<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = Way> + 'a {
        let heard = node.heard.iter().filter_map(|h| {
            let cost = self.costs.get(&h.via)?;
            let quality = over_link(h.told, cost.quality);
            let direct = h.told == ITSELF;
            Some(Way {
                via: h.via,
                time: time_of(quality),
                quality,
                hops: if direct { 1 } else { ((272 - u16::from(quality)) / 8).min(29) as u8 },
                measured: false,
                fresh: h.left.is_none_or(|n| n >= FRESH),
                failing: cost.failing,
            })
        });
        let timed = node.timed.iter().filter_map(|(&via, t)| {
            let cost = self.costs.get(&via)?;
            let time = t.time.saturating_add(cost.time?);
            Some(Way {
                via,
                time,
                quality: quality_of(time),
                hops: t.hops,
                measured: true,
                fresh: true,
                failing: cost.failing,
            })
        });
        heard.chain(timed).filter(|w| w.time < UNREACHABLE && w.hops < MAX_HOPS)
    }

    /// The way packets to `call` take, `not` over this neighbour. This is the only place where
    /// ways are compared.
    pub fn best(&self, call: Callsign, not: Option<Neighbour>) -> Option<Way> {
        self.best_of(self.nodes.get(&call)?, not).filter(|w| !w.failing)
    }

    /// As [`Table::best`], but with none left also one whose link could not be set up.
    pub fn any(&self, call: Callsign) -> Option<Way> {
        self.best_of(self.nodes.get(&call)?, None)
    }

    fn best_of(&self, node: &Node, not: Option<Neighbour>) -> Option<Way> {
        self.ways(node)
            .filter(|w| Some(w.via) != not)
            .min_by_key(|w| (w.failing, w.time, !w.measured, w.hops, w.via))
    }

    /// All nodes that are reached, with their best way.
    pub fn iter(&self) -> impl Iterator<Item = (Callsign, Way)> {
        self.nodes
            .iter()
            .filter_map(|(&call, n)| Some((call, self.best_of(n, None).filter(|w| !w.failing)?)))
    }

    /// The measured time of the link to a neighbour.
    pub fn time(&self, n: Neighbour) -> Option<u16> {
        self.costs.get(&n)?.time
    }

    pub fn quality(&self, n: Neighbour) -> u8 {
        self.costs.get(&n).map_or(0, |c| c.quality)
    }

    /// Whether `via` has told a time for `call`.
    pub fn is_told(&self, via: Neighbour, call: Callsign) -> bool {
        self.nodes.get(&call).is_some_and(|n| n.timed.contains_key(&via))
    }

    pub fn calls(&self) -> impl Iterator<Item = Callsign> {
        self.nodes.keys().copied()
    }

    /// The options that go with a node: of its best way, else of any that has some, else its
    /// alias.
    pub fn options(&self, call: Callsign) -> Vec<u8> {
        let Some(n) = self.nodes.get(&call) else { return Vec::new() };
        let best = self.best_of(n, None).and_then(|w| n.timed.get(&w.via));
        let mut some = best.into_iter().chain(n.timed.values()).map(|t| &t.options);
        match some.find(|o| !o.is_empty()) {
            Some(o) => o.clone(),
            None => wire::alias_option(n.alias),
        }
    }

    pub fn alias(&self, call: Callsign) -> Alias {
        let told = wire::alias_of(&self.options(call));
        told.or_else(|| Some(self.nodes.get(&call)?.alias)).unwrap_or_default()
    }

    /// The node for a new way, if there is room or it is better than the worst.
    fn node(&mut self, call: Callsign, time: u16) -> Option<&mut Node> {
        if !self.nodes.contains_key(&call) && self.nodes.len() >= MAX_NODES {
            let time_to = |n: &Node| self.best_of(n, None).map_or(UNREACHABLE, |w| w.time);
            let worst = self.nodes.iter().map(|(&c, n)| (time_to(n), c)).max();
            let (_, worst) = worst.filter(|(t, _)| *t > time)?;
            self.nodes.remove(&worst);
            self.changed.insert(worst);
        }
        self.changed.insert(call);
        Some(self.nodes.entry(call).or_default())
    }

    /// `via` has told a quality for `call`. One that is of no use takes the way away.
    pub fn hear(&mut self, via: Neighbour, call: Callsign, alias: Alias, told: u16, ages: bool) {
        let time = time_of(over_link(told, self.quality(via)));
        if time >= UNREACHABLE {
            return self.forget(via, call);
        }
        let Some(node) = self.node(call, time) else { return };
        if !alias.is_empty() {
            node.alias = alias;
        }
        let new = Heard { via, told, left: ages.then_some(LIFE) };
        if let Some(h) = node.heard.iter_mut().find(|h| h.via == via) {
            *h = new;
            return;
        }
        node.heard.push(new);
        let Table { nodes, costs, .. } = self;
        let Some(node) = nodes.get_mut(&call).filter(|n| n.heard.len() > MAX_HEARD) else { return };
        // a way straight to a neighbour stays
        let value = |h: &Heard| {
            let link = costs.get(&h.via).map_or(0, |c| c.quality);
            (h.told == ITSELF, over_link(h.told, link))
        };
        if let Some(i) = (0..node.heard.len()).min_by_key(|&i| value(&node.heard[i])) {
            node.heard.swap_remove(i);
        }
    }

    /// `via` does not reach `call` by quality any more.
    pub fn forget(&mut self, via: Neighbour, call: Callsign) {
        self.edit(call, |n| n.heard.retain(|h| h.via != via));
    }

    /// `via` has told a time for `call`, None: that it does not reach it.
    pub fn tell(&mut self, via: Neighbour, call: Callsign, told: Option<Timed>) {
        let Some(mut told) = told.filter(|t| t.time < UNREACHABLE && t.hops < MAX_HOPS) else {
            return self.edit(call, |n| drop(n.timed.remove(&via)));
        };
        let link = self.costs.get(&via).and_then(|c| c.time).unwrap_or(0);
        let Some(node) = self.node(call, told.time.saturating_add(link)) else { return };
        // options come once
        if let Some(old) = node.timed.remove(&via).filter(|_| told.options.is_empty()) {
            told.options = old.options;
        }
        node.timed.insert(via, told);
    }

    fn edit(&mut self, call: Callsign, f: impl FnOnce(&mut Node)) {
        let Some(n) = self.nodes.get_mut(&call) else { return };
        f(n);
        if n.heard.is_empty() && n.timed.is_empty() {
            self.nodes.remove(&call);
        }
        self.changed.insert(call);
    }

    /// Takes the ways over a neighbour away: those by quality, those by time.
    pub fn drop_ways(&mut self, via: Neighbour, heard: bool, timed: bool) {
        for call in self.over(via) {
            self.edit(call, |n| {
                n.heard.retain(|h| !heard || h.via != via);
                if timed {
                    n.timed.remove(&via);
                }
            });
        }
    }

    fn over(&self, via: Neighbour) -> Vec<Callsign> {
        let over = |n: &Node| n.timed.contains_key(&via) || n.heard.iter().any(|h| h.via == via);
        self.nodes.iter().filter(|(_, n)| over(n)).map(|(&c, _)| c).collect()
    }

    /// None: the neighbour is none any more; its ways go.
    pub fn set_cost(&mut self, via: Neighbour, cost: Option<Cost>) {
        if self.costs.get(&via).copied() == cost {
            return;
        }
        match cost {
            Some(c) => {
                self.costs.insert(via, c);
                let over = self.over(via);
                self.changed.extend(over);
            }
            None => {
                self.drop_ways(via, true, true);
                self.costs.remove(&via);
            }
        }
    }

    /// One ageing step for the ways by quality.
    pub fn age(&mut self) {
        for call in self.nodes.keys().copied().collect::<Vec<_>>() {
            let old =
                self.nodes.get(&call).is_some_and(|n| n.heard.iter().any(|h| h.left.is_some()));
            if old {
                self.edit(call, |n| {
                    n.heard.retain_mut(|h| match &mut h.left {
                        Some(left) => {
                            *left = left.saturating_sub(1);
                            *left > 0
                        }
                        None => true,
                    });
                });
            }
        }
    }
}
