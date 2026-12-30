//! The stations without a network of their own (Locals of the settings) that may be away: those
//! behind one of the node's own calls, whose place the node takes while they do not answer, and
//! those whose link is tested (FlexNet's `@`). The test is a connect of the node's own that ends
//! as soon as it has been answered, with UA or DM: the time it takes is the cost of the link, and
//! callers need not wait for a station that is known not to be there.

use std::collections::{BTreeMap, VecDeque};

use ax25::{Callsign, Digi, Frame, FrameKind, Reason};

use crate::config::{Link as Entry, LinkKind};
use crate::flexnet::{LinkOption, PeerKind, PeerState};
use crate::neighbours::LOCAL_COST;
use crate::route::Route;
use crate::{Action, Clock, LinkId, Neighbour, Node, Port, Role};

/// A station that has not answered so many SABMs, or none for so long, is away: the node takes
/// the caller itself, who gives up soon after (over AXUDP the links try every second, ten times).
const TRIES: u32 = 4;
const ANSWERS: u64 = 20_000;
/// So does a caller who has gone before, after so many SABMs, tell that it is away.
const TRIES_OF_CALLER: u32 = 2;
/// Those who come so long after that get the node at once, unless the station is heard again.
const AWAY: u64 = 180_000;
/// The first test after the start, and the time between two.
const FIRST_TEST: u64 = 3000;
const TEST: u64 = 180_000;
/// After one that has failed.
const TEST_AGAIN: u64 = 60_000;
/// After the station has been heard again.
const TEST_HEARD: u64 = 2000;
/// The measurements kept to be shown, as many as those of FlexNet.
const TIMES: usize = 16;
/// A measurement counts one part in so many of the time shown.
const SHARE: u64 = 4;

/// The test of the link to a station.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Test {
    /// None: not known yet.
    there: Option<bool>,
    /// The time from the SABM to the answer (ms).
    time: Option<u64>,
    /// The last ones measured, [`TIMES`] at most.
    #[serde(default)]
    times: VecDeque<u32>,
    /// The next one.
    due: u64,
    /// The link of the one that runs.
    link: Option<LinkId>,
    /// It has been heard since it is away: that brings the test forward once.
    heard: bool,
}

impl Test {
    fn new(now: u64) -> Test {
        Test {
            there: None,
            time: None,
            times: VecDeque::new(),
            due: now + FIRST_TEST,
            link: None,
            heard: false,
        }
    }

    /// In 100 ms, as FlexNet has it.
    pub fn time(&self) -> Option<u32> {
        self.time.map(|t| u32::try_from(t.div_ceil(100)).unwrap_or(u32::MAX).max(1))
    }

    /// The times measured last, in ms.
    pub fn times(&self) -> Vec<u32> {
        self.times.iter().copied().collect()
    }

    /// 0: it is not there.
    fn cost(&self) -> u32 {
        if self.there == Some(true) { self.time().unwrap_or(LOCAL_COST) } else { 0 }
    }

    pub fn state(&self) -> PeerState {
        match self.there {
            Some(true) => PeerState::Up,
            Some(false) => PeerState::Down,
            None => PeerState::Connecting,
        }
    }
}

impl Node {
    /// Whether the call is that of a station behind one of the node's own calls, on this port.
    pub(crate) fn is_station_of(&self, call: Callsign, port: Port) -> bool {
        self.station_way(call).is_some_and(|r| r.port == port)
    }

    /// Whether the station behind this call of the node has not answered lately.
    pub(crate) fn is_away(&self, call: Callsign) -> bool {
        self.config.station(call).is_some_and(|l| {
            let test = self.neighbour_of(l).and_then(|n| self.tests.get(&n));
            self.away.contains_key(&l.call) || test.is_some_and(|t| t.there == Some(false))
        })
    }

    /// Whether the last test of the station `to` has failed, if the way leads to one that is
    /// tested.
    pub(crate) fn is_absent(&self, to: Callsign, way: &Route) -> bool {
        self.tests.iter().filter(|(_, t)| t.there == Some(false)).any(|(n, _)| {
            n.port == way.port && self.entry(*n).is_some_and(|l| l.has(to) && l.via == way.via)
        })
    }

    fn neighbour_of(&self, l: &Entry) -> Option<Neighbour> {
        Some(Neighbour { port: self.config.by_number(l.port)?.port, call: l.call })
    }

    /// The line of the settings for a Local.
    fn entry(&self, n: Neighbour) -> Option<&Entry> {
        let of = |l: &&Entry| l.kind == LinkKind::Local && self.neighbour_of(l) == Some(n);
        self.config.links.iter().find(of)
    }

    /// The test of the link to a neighbour, if it is tested.
    pub(crate) fn test_of(&self, n: Neighbour) -> Option<&Test> {
        self.tests.get(&n)
    }

    /// The cost of the way to a Local; 0: it is not there.
    pub(crate) fn local_cost(&self, n: Neighbour) -> u32 {
        self.tests.get(&n).map_or(LOCAL_COST, Test::cost)
    }

    /// The settings may be others: the stations that are to be tested.
    pub(crate) fn configure_tests(&mut self, now: u64) {
        // (without a call the node can connect nobody)
        let on = self.config.call().is_some();
        // (a device with layer 2 of its own is no place to try who answers)
        let can = |l: &&Entry| self.config.by_number(l.port).is_some_and(|p| !p.access);
        let tested = self.config.links.iter().filter(|l| on && l.option == LinkOption::Tested);
        let tested = tested.filter(can);
        let tested: Vec<Neighbour> = tested.filter_map(|l| self.neighbour_of(l)).collect();
        let mut old = std::mem::take(&mut self.tests);
        let test = |n: Neighbour| (n, old.remove(&n).unwrap_or_else(|| Test::new(now)));
        self.tests = tested.into_iter().map(test).collect::<BTreeMap<_, _>>();
        for t in old.into_values() {
            if let Some(link) = t.link {
                self.end(link, false);
            }
        }
    }

    /// A frame of `src` has been heard: it is there again.
    pub(crate) fn station_heard(&mut self, now: Clock, src: Callsign, port: Port) {
        let Node { config, away, tests, .. } = self;
        if let Some(l) = config.station(src)
            && config.by_number(l.port).is_some_and(|p| p.port == port)
        {
            away.remove(&l.call);
        }
        for (n, t) in tests.iter_mut().filter(|(n, t)| n.port == port && t.there == Some(false)) {
            let mut lines = config.links.iter();
            if !t.heard && lines.any(|l| l.call == n.call && l.has(src)) {
                (t.there, t.heard) = (None, true);
                t.due = t.due.min(now.ms + TEST_HEARD);
            }
        }
    }

    /// The station behind the node's call `to` does not answer: the node takes its place, for
    /// the caller on `near` and those who come next.
    pub(crate) fn take_place(&mut self, now: Clock, near: LinkId, to: Callsign) {
        self.station_away(now, to);
        self.take_visitor(now, near, to);
    }

    /// The station behind the node's call `to`, if there is one, does not answer.
    pub(crate) fn station_away(&mut self, now: Clock, to: Callsign) {
        if let Some(l) = self.config.station(to) {
            let n = self.neighbour_of(l);
            self.away.insert(l.call, now.ms + AWAY);
            // (one that has only refused the caller is found there again)
            if let Some(t) = n.and_then(|n| self.tests.get_mut(&n)) {
                t.due = t.due.min(now.ms + TEST_HEARD);
            }
        }
    }

    /// The tests whose links have got lost with a restart of the program are made again.
    pub(crate) fn test_again(&mut self, now: Clock, lost: &[LinkId]) {
        for t in self.tests.values_mut().filter(|t| t.link.is_some_and(|l| lost.contains(&l))) {
            (t.link, t.due) = (None, now.ms + FIRST_TEST);
        }
    }

    /// The caller of the link `far`, which has not come about, has gone.
    pub(crate) fn caller_gone(&mut self, now: Clock, far: LinkId) {
        if let Some(l) = self.links.get(&far).filter(|l| !l.up && l.tries >= TRIES_OF_CALLER) {
            self.station_away(now, l.peer);
        }
    }

    /// Counts the SABMs of the links that have not come about.
    pub(crate) fn tried(&mut self, port: Port, f: &Frame) {
        if !matches!(f.kind(), FrameKind::SABM | FrameKind::SABME) {
            return;
        }
        let of = |l: &crate::Link| match l.role {
            Role::Test(_) => self.config.calls.contains(&f.src),
            Role::Far => {
                let caller = l.partner.and_then(|p| self.links.get(&p));
                caller.is_some_and(|p| self.config.call_on(port, p.peer, l.peer) == f.src)
            }
            _ => false,
        };
        let mut links = self.links.iter();
        let link = links.find(|(_, l)| !l.up && l.port == port && l.peer == f.dest && of(l));
        if let Some(l) = link.map(|(id, _)| *id).and_then(|id| self.links.get_mut(&id)) {
            l.tries += 1;
        }
    }

    /// Gives up the stations that do not answer and tests those that are to be tested; when to
    /// look again.
    pub(crate) fn run_stations(&mut self, now: Clock) -> Option<u64> {
        self.away.retain(|_, until| *until > now.ms);
        let waits = |(&id, l): (&LinkId, &crate::Link)| {
            let until = if l.tries > TRIES { now.ms } else { l.since + ANSWERS };
            if l.up || l.ended {
                return None;
            }
            if matches!(l.role, Role::Test(_)) {
                return Some((id, None, l.peer, until));
            }
            let near = l.partner.filter(|_| matches!(l.role, Role::Far))?;
            self.config.station(l.peer)?;
            let caller = matches!(self.links.get(&near)?.role, Role::Near);
            caller.then_some((id, Some(near), l.peer, until))
        };
        let mut next = self.away.values().min().copied();
        let mut later = |t: u64| next = Some(next.map_or(t, |n| n.min(t)));
        for (link, near, to, until) in self.links.iter().filter_map(waits).collect::<Vec<_>>() {
            if until > now.ms {
                later(until);
                continue;
            }
            let Some(near) = near else {
                self.tested(now, link, false);
                continue;
            };
            for l in [link, near] {
                if let Some(l) = self.links.get_mut(&l) {
                    l.partner = None;
                }
            }
            self.end(link, false);
            self.take_place(now, near, to);
        }
        for n in self.tests.keys().copied().collect::<Vec<_>>() {
            let Some(t) = self.tests.get(&n).filter(|t| t.link.is_none()) else { continue };
            if t.due > now.ms {
                later(t.due);
            } else {
                self.test(now, n);
                later(now.ms + 1);
            }
        }
        next
    }

    /// Begins the test of a station.
    fn test(&mut self, now: Clock, n: Neighbour) {
        let Some(l) = self.entry(n) else { return };
        let digi = |&call: &Callsign| Digi { call, repeated: false };
        let via: Vec<Digi> = l.via.iter().map(digi).collect();
        // (not under the station's own call)
        let free = |c: &&Callsign| self.config.station(**c).is_none();
        let Some(my) = self.config.calls.iter().find(free).copied() else { return };
        // it is connected with the node: another link between the two cannot be, and it is there
        let there = |l: &crate::Link| l.up && !l.ended && l.port == n.port && l.peer == n.call;
        if self.links.values().any(there) {
            return self.judge(now, n, Some(None));
        }
        let link = self.new_link();
        let l = self.link(now, n.port, n.call, Role::Test(n));
        self.links.insert(link, l);
        if let Some(t) = self.tests.get_mut(&n) {
            t.link = Some(link);
        }
        self.actions.push(Action::Connect { link, port: n.port, my, peer: n.call, via });
    }

    /// The test on `link` has been answered, or not. The link ends.
    pub(crate) fn tested(&mut self, now: Clock, link: LinkId, there: bool) {
        let Some(l) = self.links.get(&link).filter(|l| !l.ended) else { return };
        let Role::Test(n) = l.role else { return };
        let time = now.ms.saturating_sub(l.since);
        self.end(link, false);
        if self.tests.get(&n).is_some_and(|t| t.link == Some(link)) {
            self.judge(now, n, there.then_some(Some(time)));
        }
    }

    /// The link of a test has ended by itself: with DM the station is there, too.
    pub(crate) fn test_down(&mut self, now: Clock, link: LinkId, l: &crate::Link, reason: Reason) {
        let Role::Test(n) = l.role else { return };
        if l.up || l.ended || self.tests.get(&n).is_none_or(|t| t.link != Some(link)) {
            return;
        }
        let time = now.ms.saturating_sub(l.since);
        self.judge(now, n, (reason == Reason::Busy).then_some(Some(time)));
    }

    /// `answer`: the station is there, with the time it has taken if that was measured.
    fn judge(&mut self, now: Clock, n: Neighbour, answer: Option<Option<u64>>) {
        let Some(t) = self.tests.get_mut(&n) else { return };
        t.link = None;
        t.there = Some(answer.is_some());
        t.due = now.ms + if answer.is_some() { TEST } else { TEST_AGAIN };
        match answer {
            Some(time) => {
                t.heard = false;
                let mean = |new| t.time.map_or(new, |old| (old * (SHARE - 1) + new) / SHARE);
                t.time = time.map(mean).or(t.time);
                t.times.extend(time.map(|t| u32::try_from(t).unwrap_or(u32::MAX)));
                if t.times.len() > TIMES {
                    t.times.pop_front();
                }
            }
            // what it was before tells nothing about the time after
            None => t.time = None,
        }
        let cost = t.cost();
        if answer.is_some() {
            self.away.remove(&n.call);
        }
        self.flexnet.set_local(now.ms, n, cost);
    }

    /// The state of a FlexNet neighbour or Local, and the time measured, as LINKS shows them.
    pub(crate) fn seen(&self, p: &crate::flexnet::PeerInfo) -> (PeerState, Option<u32>) {
        let local = matches!(p.kind, PeerKind::Local { .. });
        let test = self.test_of(p.neighbour).filter(|_| local);
        let state = test.map_or(p.state, Test::state);
        let away = local && self.is_away(p.neighbour.call);
        (if away { PeerState::Down } else { state }, test.map_or(p.own, Test::time))
    }
}
