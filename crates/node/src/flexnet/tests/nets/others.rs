//! Nodes of others, as far as the ways through a net depend on them: (X)NET, which does its
//! work for a neighbour every 21 seconds and knows no hold, and PC/FlexNet, which keeps back
//! what it has to tell until its buffer is full or it is asked, holds improvements, and ends
//! the link at any offence against the right to send.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Xnet,
    Flex,
}

/// Who may send records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Mine,
    Theirs,
    Asked,
}

#[derive(Debug)]
struct Partner {
    up: bool,
    /// Its init has come.
    ready: bool,
    turn: Turn,
    /// ms; PC/FlexNet begins with 600 (100 ms) in all places.
    samples: VecDeque<u64>,
    /// 100 ms.
    other: Option<u32>,
    polled: Option<u64>,
    /// The next poll, while the link is down the next attempt to set it up.
    next_poll: u64,
    /// The next visit of (X)NET.
    visit: u64,
    queued: usize,
    limit: u32,
    /// What PC/FlexNet keeps back.
    buffer: Vec<Record>,
}

#[derive(Debug, Default)]
struct Dest {
    high: u8,
    /// For each neighbour the cost it has told, or below 0 what it has been told.
    values: BTreeMap<Neighbour, i64>,
    best: Option<u32>,
    hold: u64,
}

impl Dest {
    fn best(&self) -> Option<(u32, Neighbour)> {
        let ways = self.values.iter().filter(|(_, v)| **v > 0);
        ways.map(|(n, v)| (*v as u32, *n)).min()
    }
}

#[derive(Debug)]
pub(super) struct Other {
    kind: Kind,
    call: Callsign,
    high: u8,
    partners: BTreeMap<Neighbour, Partner>,
    table: BTreeMap<Callsign, Dest>,
    out: Vec<Out>,
}

/// (X)NET takes every destination of this cost for gone.
const GONE: i64 = 5000;

impl Other {
    pub fn new(
        kind: Kind,
        call: Callsign,
        high: u8,
        peers: &BTreeMap<Neighbour, PeerConfig>,
    ) -> Other {
        let mut o = Other {
            kind,
            call,
            high,
            partners: BTreeMap::new(),
            table: BTreeMap::new(),
            out: Vec::new(),
        };
        for (i, (&n, c)) in peers.iter().enumerate() {
            match c.kind {
                PeerKind::Local { cost } => {
                    let d = o.table.entry(n.call).or_default();
                    d.values.insert(n, i64::from(cost));
                    d.best = Some(cost);
                }
                PeerKind::FlexNet => {
                    let p = Partner {
                        up: false,
                        ready: false,
                        turn: Turn::Theirs,
                        samples: VecDeque::new(),
                        other: None,
                        polled: None,
                        next_poll: 0,
                        visit: 1000 * (i as u64 + 1),
                        queued: 0,
                        limit: 3000,
                        buffer: Vec::new(),
                    };
                    o.partners.insert(n, p);
                }
            }
        }
        o
    }

    pub fn route(&self, to: Callsign) -> Option<(Neighbour, u32)> {
        let first = call(&format!("{}-0", to.call()));
        let mut all =
            self.table.range(first..=to).filter(|(_, d)| d.high.max(to.ssid()) >= to.ssid());
        all.find_map(|(_, d)| d.best()).map(|(cost, n)| (n, cost))
    }

    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    fn send(&mut self, to: Neighbour, m: &Message) {
        self.partners.get_mut(&to).unwrap().queued += 1;
        self.out.push(Out::Send { to, data: m.write() });
    }

    pub fn up(&mut self, now: u64, n: Neighbour) {
        self.forget(now, n);
        let (first, kind, high) = (self.call < n.call, self.kind, self.high);
        let p = self.partners.get_mut(&n).unwrap();
        let samples = match kind {
            Kind::Xnet => VecDeque::new(),
            Kind::Flex => VecDeque::from([60_000; 16]),
        };
        *p = Partner {
            up: true,
            ready: false,
            turn: if first { Turn::Mine } else { Turn::Theirs },
            samples,
            other: None,
            polled: None,
            next_poll: now,
            visit: p.visit.max(now),
            queued: 0,
            limit: 3000,
            buffer: Vec::new(),
        };
        self.send(n, &Message::Init { high, compression: false });
    }

    pub fn down(&mut self, now: u64, n: Neighbour) {
        let wait = if self.kind == Kind::Xnet { 180_000 } else { 60_000 };
        let p = self.partners.get_mut(&n).unwrap();
        (p.up, p.next_poll) = (false, now + wait);
        self.forget(now, n);
        self.tell_all(now);
    }

    pub fn waiting(&mut self, now: u64, n: Neighbour, queued: usize) {
        self.partners.get_mut(&n).unwrap().queued = queued;
        if self.kind == Kind::Flex {
            self.tell(now, n);
        }
    }

    fn forget(&mut self, now: u64, n: Neighbour) {
        for d in self.table.values_mut() {
            if d.values.remove(&n).is_some() {
                d.changed(now);
            }
        }
    }

    /// The cost of a link, 100 ms.
    fn link(&self, n: Neighbour) -> i64 {
        let p = &self.partners[&n];
        let own = p.own();
        (i64::from(own) + i64::from(p.other.unwrap_or(own)) + 1).max(2) / 2
    }

    pub fn received(&mut self, now: u64, n: Neighbour, data: &[u8]) {
        let kind = self.kind;
        let p = self.partners.get_mut(&n).unwrap();
        match Message::read(data).unwrap() {
            Message::Init { high, .. } => {
                p.ready = true;
                for d in self.table.values_mut() {
                    if d.values.get(&n).is_some_and(|v| *v > 0) {
                        d.values.remove(&n);
                        d.changed(now);
                    }
                }
                self.table.entry(n.call).or_default().high = high;
            }
            Message::Time(t) => {
                p.other = Some(t);
                if let Some(at) = p.polled.take() {
                    p.samples.push_back(now - at);
                    if p.samples.len() > 16 {
                        p.samples.pop_front();
                    }
                }
                let cost = self.link(n);
                let d = self.table.entry(n.call).or_default();
                d.values.insert(n, cost);
                d.changed(now);
            }
            Message::Poll => {
                let own = p.own();
                self.send(n, &Message::Time(own));
                if kind == Kind::Xnet {
                    self.visit(now, n);
                }
            }
            Message::Limit { cost, .. } => p.limit = cost,
            Message::Routes(items) => {
                for i in items {
                    self.item(now, n, i);
                }
            }
            Message::Query(_) => {}
        }
        if kind == Kind::Flex {
            self.tell_all(now);
        }
    }

    fn item(&mut self, now: u64, n: Neighbour, i: Item) {
        let (own, kind) = (self.call, self.kind);
        let p = self.partners.get_mut(&n).unwrap();
        match i {
            Item::Record(r) => {
                assert!(kind == Kind::Xnet || p.turn != Turn::Mine, "{own}: records of {}", n.call);
                if r.call == own || r.call == n.call {
                    return;
                }
                let limit = if kind == Kind::Xnet { 5000 } else { 3000 };
                let d = self.table.entry(r.call).or_default();
                if r.cost == 0 || r.cost >= limit {
                    d.values.remove(&n);
                } else {
                    d.high = r.high;
                    d.values.insert(n, i64::from(r.cost));
                }
                d.changed(now);
            }
            Item::Ask => {
                assert!(kind == Kind::Xnet || p.turn == Turn::Mine, "{own}: asked by {}", n.call);
                let more = kind == Kind::Flex || p.queued == 0;
                let mut all = std::mem::take(&mut p.buffer);
                if more {
                    all.extend(self.due(now, n, if kind == Kind::Xnet { 3 * 21 } else { 2000 }));
                }
                let mut items: Vec<Item> = all.into_iter().map(Item::Record).collect();
                items.push(Item::Give);
                for part in items.chunks(18) {
                    self.send(n, &Message::Routes(part.to_vec()));
                }
                self.partners.get_mut(&n).unwrap().turn = Turn::Theirs;
            }
            Item::Give => {
                assert!(kind == Kind::Xnet || p.turn == Turn::Asked, "{own}: given by {}", n.call);
                p.turn = Turn::Mine;
            }
            Item::Choke(_) => {}
        }
    }

    /// The records the neighbour is to get now; they count as told.
    fn due(&mut self, now: u64, n: Neighbour, most: usize) -> Vec<Record> {
        let link = self.link(n);
        let (kind, p) = (self.kind, &self.partners[&n]);
        let quiet = p.queued == 0;
        let mut all = Vec::new();
        for (&call, d) in &mut self.table {
            if all.len() == most {
                break;
            }
            let best = d.best();
            if call == n.call || best.is_some_and(|(_, via)| via == n) {
                continue;
            }
            let best = best.map(|(c, _)| i64::from(c));
            let value = d.values.get(&n).copied().unwrap_or(0);
            let new = match kind {
                Kind::Xnet => {
                    let limit = i64::from(p.limit);
                    let new = best.map(|m| m + m / 8 + link).filter(|a| *a < limit);
                    let new = new.unwrap_or(GONE);
                    let tell = match value {
                        0 => new < GONE,
                        t if t < 0 && new > -t => (new + t) * 100 / new >= 1,
                        t if t < 0 => (-t - new) * 100 / new >= 21,
                        r => r - new >= 2 * link,
                    };
                    tell.then_some(new)
                }
                Kind::Flex => {
                    let new = best.map(|m| (m + link + 1) * 9 / 8);
                    let new = new.filter(|a| *a < i64::from(p.limit));
                    let free = now >= d.hold;
                    match (value, new) {
                        (t, None) => (t < 0).then_some(GONE),
                        (0, Some(a)) => (free && quiet).then_some(a),
                        (t, Some(a)) if t < 0 && a > -t => Some(a),
                        (v, Some(a)) => (free && a * 5 / 4 < v.abs()).then_some(a),
                    }
                }
            };
            let Some(new) = new else { continue };
            if new >= GONE && kind == Kind::Flex {
                d.values.remove(&n);
            } else {
                d.values.insert(n, -new);
            }
            all.push(Record { call, high: d.high, cost: if new >= GONE { 0 } else { new as u32 } });
        }
        all
    }

    fn tell_all(&mut self, now: u64) {
        if self.kind == Kind::Flex {
            for n in self.partners.keys().copied().collect::<Vec<_>>() {
                self.tell(now, n);
            }
        }
    }

    /// PC/FlexNet: at once, but only a full buffer goes out by itself.
    fn tell(&mut self, now: u64, n: Neighbour) {
        let p = &self.partners[&n];
        if !p.up || !p.ready || p.queued > 5 {
            return;
        }
        match p.turn {
            Turn::Mine => {
                let due = self.due(now, n, 2000);
                let p = self.partners.get_mut(&n).unwrap();
                p.buffer.extend(due);
                while self.partners[&n].buffer.len() >= 18 {
                    let part = self.partners.get_mut(&n).unwrap().buffer.drain(..18);
                    let items = part.map(Item::Record).collect();
                    self.send(n, &Message::Routes(items));
                }
            }
            Turn::Theirs => {
                // (looks only)
                let before: Vec<_> =
                    self.table.values().map(|d| d.values.get(&n).copied()).collect();
                if self.due(now, n, 1).is_empty() {
                    return;
                }
                for (d, v) in self.table.values_mut().zip(before) {
                    match v {
                        Some(v) => d.values.insert(n, v),
                        None => d.values.remove(&n),
                    };
                }
                self.partners.get_mut(&n).unwrap().turn = Turn::Asked;
                self.send(n, &Message::Routes(vec![Item::Ask]));
            }
            Turn::Asked => {}
        }
    }

    /// (X)NET: what is due for a neighbour, every 21 s and after some of its messages.
    fn visit(&mut self, now: u64, n: Neighbour) {
        let p = &self.partners[&n];
        if !p.up || !p.ready || p.queued > 0 || p.turn == Turn::Asked {
            return;
        }
        let before: Vec<_> = self.table.values().map(|d| d.values.get(&n).copied()).collect();
        let due = self.due(now, n, 3 * 21);
        if due.is_empty() {
            return;
        }
        if self.partners[&n].turn == Turn::Mine {
            for part in due.chunks(21) {
                let items = part.iter().map(|r| Item::Record(*r)).collect();
                self.send(n, &Message::Routes(items));
            }
            return;
        }
        for (d, v) in self.table.values_mut().zip(before) {
            match v {
                Some(v) => d.values.insert(n, v),
                None => d.values.remove(&n),
            };
        }
        self.partners.get_mut(&n).unwrap().turn = Turn::Asked;
        self.send(n, &Message::Routes(vec![Item::Ask]));
    }

    /// The next time it wants to be called.
    pub fn poll(&mut self, now: u64) -> Option<u64> {
        for n in self.partners.keys().copied().collect::<Vec<_>>() {
            let cost = self.link(n) as u64;
            let kind = self.kind;
            let p = self.partners.get_mut(&n).unwrap();
            let visit = now >= p.visit;
            if visit {
                p.visit = now + 21_000;
            }
            if !p.up && now >= p.next_poll && (kind == Kind::Flex || visit) {
                p.next_poll = now + 180_000;
                self.out.push(Out::Open { to: n });
                continue;
            }
            if !p.up || !p.ready {
                continue;
            }
            if now >= p.next_poll && (kind == Kind::Flex || visit) && p.polled.is_none() {
                p.polled = Some(now);
                p.next_poll = now
                    + match kind {
                        Kind::Xnet => 180_000,
                        Kind::Flex if cost < 96 => (cost + 4) * 3200,
                        Kind::Flex => 320_000,
                    };
                self.send(n, &Message::Poll);
            }
            match kind {
                Kind::Xnet if visit => self.visit(now, n),
                Kind::Xnet => {}
                Kind::Flex => self.tell(now, n),
            }
        }
        let next: Option<u64> = match self.kind {
            Kind::Xnet => self.partners.values().map(|p| p.visit).min(),
            Kind::Flex => {
                let due = |p: &&Partner| !p.up || p.ready && p.polled.is_none();
                let polls = self.partners.values().filter(due).map(|p| p.next_poll);
                let holds = self.table.values().map(|d| d.hold).filter(|t| *t > now);
                polls.chain(holds).min()
            }
        };
        next.map(|t| t.max(now + 1))
    }
}

impl Partner {
    /// The round trip time as it tells it, 100 ms.
    fn own(&self) -> u32 {
        let sum: u64 = self.samples.iter().sum();
        let mean = sum.checked_div(self.samples.len() as u64).unwrap_or(60_000);
        (mean / 100).max(1) as u32
    }
}

impl Dest {
    fn changed(&mut self, now: u64) {
        let new = self.best().map(|(c, _)| c);
        let ms = match (self.best, new) {
            (Some(old), Some(new)) if new > old => {
                60_000 + if new > 600 { 120_000 } else { 200 * u64::from(new) }
            }
            (Some(_), None) => 180_000,
            _ => 0,
        };
        if ms > 0 {
            self.hold = now + ms;
        }
        self.best = new;
    }
}
