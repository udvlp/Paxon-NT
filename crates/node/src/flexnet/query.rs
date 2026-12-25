//! The search for the way to a station (types 6 and 7). Each node puts the next one into the
//! chain before the station wanted and sends it on; the last one before the station sends it
//! back the way it has come, where nobody needs to remember it.

use ax25::Callsign;

use super::wire::{FIRST_HOP, LAST_HOP, MAX_QUERY, Message, Query, call_of};
use super::{FlexNet, Neighbour, Out, PeerState};

/// No answer comes any more.
const LOST: u64 = 30_000;
/// (X)NET answers a search with costs from every node on the way: the last one counts.
const MORE: u64 = 3000;
/// Searches at a time.
const MAX_ASKS: usize = 100;
/// The highest number: (X)NET reads four digits.
const MAX_NUMBER: u32 = 9999;
/// In place of the station wanted: a node knows no way.
const NO_WAY: &str = "???";

/// A search of the own node.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Ask {
    /// Of the visitor.
    number: u32,
    costs: bool,
    until: u64,
    chain: Option<Vec<String>>,
}

/// The calls of a chain with their places, without the costs.
fn calls(chain: &[String]) -> impl DoubleEndedIterator<Item = (usize, Callsign)> {
    chain.iter().enumerate().filter_map(|(i, w)| Some((i, call_of(w)?)))
}

impl FlexNet {
    /// Looks for the way to `to` for the visitor `number`; false: no way known. The answer is
    /// [`Out::Route`].
    pub fn ask(&mut self, now: u64, number: u32, to: Callsign, costs: bool) -> bool {
        if self.route(to).is_none() {
            return false;
        }
        let chain = vec![self.settings.call.to_string(), to.to_string()];
        let mut q = Query { answer: false, hop: FIRST_HOP, number: 0, costs, chain };
        let Some((to, complete)) = self.extend(&mut q, to) else { return false };
        if complete {
            self.out.push(Out::Route { number, chain: Some(q.chain.join(" ")) });
            return true;
        }
        if self.asks.len() >= MAX_ASKS
            && let Some((_, a)) = self.asks.pop_first()
        {
            self.out.push(Out::Route { number: a.number, chain: a.chain.map(|c| c.join(" ")) });
        }
        // at most MAX_ASKS of them are taken
        loop {
            self.asked = self.asked % MAX_NUMBER + 1;
            if !self.asks.contains_key(&self.asked) {
                break;
            }
        }
        q.number = self.asked;
        self.asks.insert(self.asked, Ask { number, costs, until: now + LOST, chain: None });
        self.pass(to, q);
        self.run(now);
        true
    }

    /// Puts the next node on the way to `to` into the chain. True: the chain is complete, the
    /// station is next to that node or is it.
    fn extend(&self, q: &mut Query, to: Callsign) -> Option<(Neighbour, bool)> {
        let (_, best) = self.lookup(to)?;
        let via = self.peers.get(&best.via)?;
        q.chain.pop();
        if q.costs {
            q.chain.push(format!("({})", via.link.cost().unwrap_or(best.cost)));
        }
        let high = if via.is_node() { via.link.high(best.via) } else { via.high };
        let next = best.via.call;
        let of_next = next.call() == to.call() && (next.ssid()..=high).contains(&to.ssid());
        if via.is_node() && next != to {
            q.chain.push(next.to_string());
        }
        q.chain.push(to.to_string());
        Some((best.via, of_next || !via.is_node()))
    }

    /// Sends a query or an answer one node further, unless it is too long or on the way for
    /// ever. There is no more than one frame for each that has come.
    fn pass(&mut self, to: Neighbour, mut q: Query) {
        q.hop = q.hop.saturating_add(1);
        let up = |p: &super::Peer| p.is_node() && p.state() == PeerState::Up && p.link.takes_more();
        let data = Message::Query(q);
        if self.peers.get(&to).is_some_and(up) && data.write().len() <= MAX_QUERY {
            self.send(to, &data);
        }
    }

    pub(super) fn query(&mut self, now: u64, from: Neighbour, mut q: Query) {
        if q.hop > LAST_HOP {
            return;
        }
        if q.answer {
            return self.answered(now, from, q);
        }
        let own = self.settings.call;
        let last = q.chain.len() - 1;
        let Some(to) = call_of(&q.chain[last]) else { return };
        let here: Vec<usize> =
            calls(&q.chain[..last]).filter(|(_, c)| *c == own).map(|(i, _)| i).collect();
        let before = calls(&q.chain[..last]).next_back().map(|(i, _)| i);
        match here[..] {
            // the sender has left it to this node to name itself
            [] if !self.is_own(to, to.ssid()) => q.chain.insert(last, own.to_string()),
            [] => {}
            [i] if i > 0 && before == Some(i) => {}
            // it has been here before
            _ => return,
        }
        q.answer = true;
        if self.is_own(to, to.ssid()) {
            return self.pass(from, q);
        }
        let seen = |n: Neighbour| calls(&q.chain[..last]).any(|(_, c)| c == n.call);
        let way = self.route(to).filter(|(n, _)| *n != from && !seen(*n));
        match way.and_then(|_| self.extend(&mut q, to)) {
            Some((_, true)) => self.pass(from, q),
            Some((next, false)) => {
                q.answer = false;
                self.pass(next, q);
            }
            None => {
                q.chain.pop();
                q.chain.push(NO_WAY.into());
                self.pass(from, q);
            }
        }
    }

    /// An answer: of an own search, or to be passed on.
    fn answered(&mut self, now: u64, from: Neighbour, q: Query) {
        let own = self.settings.call;
        let Some((0, first)) = calls(&q.chain).next() else { return };
        if first != own {
            let here = calls(&q.chain).position(|(_, c)| c == own);
            let back = here.and_then(|i| calls(&q.chain).nth(i.checked_sub(1)?));
            let up = |n: &Neighbour, call| n.call == call && self.route_is_up(*n);
            let back = back.and_then(|(_, c)| self.peers.keys().find(|n| up(n, c)).copied());
            let to = back.or_else(|| self.route(first).map(|(n, _)| n));
            if let Some(to) = to.filter(|n| *n != from) {
                self.pass(to, q);
            }
            return;
        }
        let Some(a) = self.asks.get_mut(&q.number) else { return };
        let len = |c: &Vec<String>| calls(c).count();
        if a.chain.as_ref().is_none_or(|old| len(old) <= len(&q.chain)) {
            a.chain = Some(q.chain);
        }
        a.until = a.until.min(if a.costs { now + MORE } else { now });
    }

    fn route_is_up(&self, n: Neighbour) -> bool {
        self.peers.get(&n).is_some_and(|p| p.is_node() && p.state() == PeerState::Up)
    }

    /// Hands over the answers that are complete, and none where none has come.
    pub(super) fn end_asks(&mut self, now: u64) {
        while let Some((&n, _)) = self.asks.iter().find(|(_, a)| a.until <= now)
            && let Some(a) = self.asks.remove(&n)
        {
            self.out.push(Out::Route { number: a.number, chain: a.chain.map(|c| c.join(" ")) });
        }
    }

    /// No answer can come any more.
    pub(super) fn give_up_asks(&mut self) {
        self.asks.values_mut().for_each(|a| a.until = 0);
        self.end_asks(0);
    }

    pub(super) fn next_ask(&self) -> Option<u64> {
        self.asks.values().map(|a| a.until).min()
    }
}
