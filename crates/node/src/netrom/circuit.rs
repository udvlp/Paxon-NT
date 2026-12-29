//! Layer 4: circuits between this node and others, end to end over whatever lies between.
//! Knows no ways: it hands over [`Segment`]s for a node and takes those that arrive.

use std::collections::{BTreeMap, VecDeque};

use ax25::{Callsign, MAX_INFO, PID_TEXT, Reason};

use super::wire::{self, CHOKE, Connect, MAX_DATA, MORE, NAK, Packet};
use crate::{Input, LinkId, Port};

/// The window offered; the smaller one of both sides counts.
const WINDOW: u8 = 10;
/// The largest window there is.
const MAX_WINDOW: u8 = 15;
/// Circuits at a time.
const MAX_CIRCUITS: usize = 200;
/// The time to repeat before a round trip has been measured, and its limits.
const FIRST_RETRY: u64 = 60_000;
const MIN_RETRY: u64 = 8_000;
const MAX_RETRY: u64 = 120_000;
/// Repeats before a circuit is given up: of connects and disconnects, of data.
const SETUP_TRIES: u8 = 2;
const DATA_TRIES: u8 = 4;
/// What has arrived is acknowledged after so long at the latest.
const ACK_DELAY: u64 = 3_000;
/// A partner that takes nothing is asked again after this time.
const BUSY: u64 = 180_000;
/// A circuit without data ends.
const IDLE: u64 = 2 * 3_600_000;
/// An ended circuit still answers for so long.
const LINGER: u64 = 180_000;

/// A packet for a node, without the head of layer 3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Segment {
    pub to: Callsign,
    pub index: u8,
    pub id: u8,
    pub tx: u8,
    pub rx: u8,
    pub op: u8,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum State {
    /// The connect is out.
    Connecting,
    /// Come in, waits for the node.
    Waiting,
    Up,
    /// The disconnect is out.
    Ending,
    /// Ended, told as such; answers what is still under way.
    Gone,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Piece {
    more: bool,
    data: Vec<u8>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Circuit {
    link: LinkId,
    user: Callsign,
    node: Callsign,
    outgoing: bool,
    since: u64,
    index: u8,
    id: u8,
    /// The circuit as the partner numbers it.
    peer: Option<(u8, u8)>,
    state: State,
    window: u8,

    /// Not sent yet.
    queue: VecDeque<Piece>,
    /// Sent and not acknowledged, the first with the number `first`.
    sent: VecDeque<Piece>,
    first: u8,
    /// To be ended when everything has been acknowledged.
    closing: bool,
    /// The partner takes nothing.
    held: bool,
    /// Something sent is repeated then.
    retry: Option<u64>,
    tries: u8,
    /// The packet whose round trip is measured (sent once only).
    timed: Option<(u8, u64)>,
    /// Smoothed round trip and its mean deviation (ms).
    round_trip: Option<(u64, u64)>,
    /// As told last.
    #[serde(with = "crate::room")]
    room: usize,

    /// The number expected next.
    next: u8,
    /// Arrived before that one.
    early: BTreeMap<u8, Piece>,
    /// The message so far.
    part: Vec<u8>,
    /// Messages the node does not take yet.
    ready: VecDeque<Vec<u8>>,
    /// Messages the node takes; 0: none.
    #[serde(with = "crate::room")]
    takes: usize,
    /// Arrived and not acknowledged.
    owed: u8,
    ack: Option<u64>,
    /// The partner has been told: something is missing; to hold on.
    nak: bool,
    choke: bool,
    /// Data last came or went, or the circuit ended.
    active: u64,
}

/// What a circuit does to the world.
#[derive(Debug, Default)]
pub(super) struct Out {
    pub segments: Vec<Segment>,
    pub events: Vec<Input>,
}

impl Circuit {
    fn new(link: LinkId, user: Callsign, node: Callsign, now: u64) -> Circuit {
        Circuit {
            link,
            user,
            node,
            outgoing: true,
            since: now,
            index: 0,
            id: 0,
            peer: None,
            state: State::Connecting,
            window: WINDOW,
            queue: VecDeque::new(),
            sent: VecDeque::new(),
            first: 0,
            closing: false,
            held: false,
            retry: None,
            tries: 0,
            timed: None,
            round_trip: None,
            room: 0,
            next: 0,
            early: BTreeMap::new(),
            part: Vec::new(),
            ready: VecDeque::new(),
            takes: usize::MAX,
            owed: 0,
            ack: None,
            nak: false,
            choke: false,
            active: now,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Out

    fn put(&self, out: &mut Out, tx: u8, rx: u8, op: u8, data: Vec<u8>) {
        let (index, id) = self.peer.unwrap_or_default();
        out.segments.push(Segment { to: self.node, index, id, tx, rx, op, data });
    }

    fn put_connect(&self, out: &mut Out, own: Callsign) {
        let data = Connect { window: self.window, user: self.user }.encode(own);
        let (index, id) = (self.index, self.id);
        out.segments.push(Segment {
            to: self.node,
            index,
            id,
            tx: 0,
            rx: 0,
            op: wire::CONNECT,
            data,
        });
    }

    /// The answer to a connect. The window goes along in any case: others do not check.
    fn put_answer(&self, out: &mut Out, refused: bool) {
        let op = wire::CONNECT_ACK | if refused { CHOKE } else { 0 };
        self.put(out, self.index, self.id, op, vec![self.window]);
    }

    fn put_info(&mut self, out: &mut Out, n: usize) {
        let Some(p) = self.sent.get(n) else { return };
        let more = if p.more { MORE } else { 0 };
        let op = wire::INFO | more | self.flags();
        self.put(out, self.first.wrapping_add(n as u8), self.next, op, p.data.clone());
        self.acknowledged();
    }

    fn put_ack(&mut self, out: &mut Out, nak: bool) {
        let op = wire::INFO_ACK | self.flags() | if nak { NAK } else { 0 };
        self.put(out, 0, self.next, op, Vec::new());
        self.acknowledged();
    }

    fn flags(&self) -> u8 {
        if self.choke { CHOKE } else { 0 }
    }

    fn acknowledged(&mut self) {
        self.owed = 0;
        self.ack = None;
    }

    /// Sends what the window allows and tells the room, `always` or when it is another one.
    fn pump(&mut self, now: u64, out: &mut Out, always: bool) {
        if self.state != State::Up {
            return;
        }
        while !self.held && self.sent.len() < usize::from(self.window) {
            let Some(p) = self.queue.pop_front() else { break };
            self.sent.push_back(p);
            let n = self.sent.len() - 1;
            self.timed.get_or_insert((self.first.wrapping_add(n as u8), now));
            self.put_info(out, n);
            if self.retry.is_none() {
                self.retry = Some(now + self.timeout());
            }
        }
        if self.closing && self.queue.is_empty() && self.sent.is_empty() {
            return self.finish(now, out);
        }
        // a message takes two packets at most
        let limit = 2 * usize::from(self.window) + 2;
        let room = limit.saturating_sub(self.queue.len() + self.sent.len()) / 2;
        if (always || room != self.room) && !self.closing {
            self.room = room;
            let most = limit / 2;
            out.events.push(Input::Room { link: self.link, frames: room, most });
        }
    }

    // -----------------------------------------------------------------------------------------
    // The end

    /// Asks the partner to end the circuit.
    fn finish(&mut self, now: u64, out: &mut Out) {
        self.state = State::Ending;
        self.queue.clear();
        self.sent.clear();
        self.ready.clear();
        self.early.clear();
        self.ack = None;
        self.tries = 0;
        self.retry = Some(now + self.timeout());
        self.put(out, 0, 0, wire::DISCONNECT, Vec::new());
    }

    /// The circuit has ended for the node.
    fn end(&mut self, now: u64, out: &mut Out, reason: Reason) {
        out.events.push(Input::Down { link: self.link, reason });
        self.gone(now);
    }

    fn gone(&mut self, now: u64) {
        self.state = State::Gone;
        self.queue = VecDeque::new();
        self.sent = VecDeque::new();
        self.ready = VecDeque::new();
        self.early.clear();
        self.part = Vec::new();
        (self.retry, self.ack) = (None, None);
        self.active = now;
    }

    // -----------------------------------------------------------------------------------------
    // In

    fn timeout(&self) -> u64 {
        let first = match self.round_trip {
            None => FIRST_RETRY,
            Some((mean, deviation)) => (mean + 4 * deviation).max(MIN_RETRY),
        };
        (first << self.tries.min(4)).min(MAX_RETRY)
    }

    fn measured(&mut self, time: u64) {
        self.round_trip = Some(match self.round_trip {
            None => (time, time / 2),
            Some((mean, dev)) => ((7 * mean + time) / 8, (3 * dev + mean.abs_diff(time)) / 4),
        });
    }

    fn connected(&mut self, now: u64, out: &mut Out, p: &Packet) {
        match self.state {
            State::Connecting if p.op & CHOKE != 0 => self.end(now, out, Reason::Busy),
            State::Connecting => {
                self.peer = Some((p.tx, p.rx));
                let window = p.data.first().copied().unwrap_or(WINDOW);
                self.window = window.clamp(1, self.window);
                self.state = State::Up;
                if self.tries == 0 {
                    self.measured(now - self.since);
                }
                (self.tries, self.retry, self.active) = (0, None, now);
                out.events.push(Input::Up { link: self.link });
                self.pump(now, out, true);
            }
            // given up meanwhile
            State::Gone if p.op & CHOKE == 0 && self.outgoing => {
                self.peer = Some((p.tx, p.rx));
                self.put(out, 0, 0, wire::DISCONNECT, Vec::new());
            }
            _ => {}
        }
    }

    fn disconnected(&mut self, now: u64, out: &mut Out) {
        if self.peer.is_some() {
            self.put(out, 0, 0, wire::DISCONNECT_ACK, Vec::new());
        }
        match self.state {
            State::Gone => {}
            State::Connecting => self.end(now, out, Reason::Busy),
            _ => {
                self.takes = usize::MAX;
                self.deliver(out);
                self.end(now, out, Reason::Normal);
            }
        }
    }

    /// The acknowledgement in a packet of data or for itself.
    fn acks(&mut self, now: u64, out: &mut Out, rx: u8, op: u8) {
        let n = rx.wrapping_sub(self.first);
        if usize::from(n) > self.sent.len() {
            return;
        }
        if n > 0 {
            self.sent.drain(..usize::from(n));
            if let Some((seq, at)) = self.timed
                && seq.wrapping_sub(self.first) < n
            {
                self.measured(now - at);
                self.timed = None;
            }
            self.first = rx;
        }
        let held = op & CHOKE != 0;
        if n > 0 || held || self.held {
            // the partner is there
            self.tries = 0;
            self.retry = match held {
                true => Some(now + BUSY),
                false => (!self.sent.is_empty()).then(|| now + self.timeout()),
            };
        }
        self.held = held;
        if op & NAK != 0 && !held && !self.sent.is_empty() {
            self.timed = None;
            self.retry = Some(now + self.timeout());
            self.put_info(out, 0);
        }
        self.pump(now, out, false);
    }

    fn info(&mut self, now: u64, out: &mut Out, p: &Packet) {
        self.active = now;
        let ahead = p.tx.wrapping_sub(self.next);
        // seen before, or more than has been allowed
        if ahead >= self.window || self.ready.len() >= 2 * usize::from(self.window) {
            return self.put_ack(out, false);
        }
        let piece = Piece { more: p.op & MORE != 0, data: p.data[..].to_vec() };
        if ahead > 0 {
            self.early.insert(p.tx, piece);
            if !self.nak {
                self.nak = true;
                self.put_ack(out, true);
            }
            return;
        }
        let mut piece = Some(piece);
        while let Some(p) = piece {
            self.join(p);
            self.next = self.next.wrapping_add(1);
            self.owed = self.owed.saturating_add(1);
            piece = self.early.remove(&self.next);
        }
        self.nak = !self.early.is_empty();
        self.deliver(out);
        let choke = !self.ready.is_empty();
        let now_or_never = choke != self.choke || self.nak || self.owed >= self.window.div_ceil(2);
        self.choke = choke;
        if now_or_never {
            self.put_ack(out, self.nak);
        } else {
            self.ack.get_or_insert(now + ACK_DELAY);
        }
    }

    /// Puts a message together from its packets; one that is too long comes in parts.
    fn join(&mut self, p: Piece) {
        if self.closing || self.state != State::Up {
            return;
        }
        if self.part.len() + p.data.len() > MAX_INFO {
            self.ready.push_back(std::mem::take(&mut self.part));
        }
        self.part.extend(p.data);
        if !p.more && !self.part.is_empty() {
            self.ready.push_back(std::mem::take(&mut self.part));
        }
    }

    fn deliver(&mut self, out: &mut Out) {
        while self.takes > 0
            && let Some(data) = self.ready.pop_front()
        {
            out.events.push(Input::Data { link: self.link, pid: PID_TEXT, data });
        }
    }

    // -----------------------------------------------------------------------------------------
    // Time

    fn next_due(&self) -> u64 {
        let end = self.active + if self.state == State::Gone { LINGER } else { IDLE };
        [self.retry, self.ack].into_iter().flatten().fold(end, u64::min)
    }

    /// Does what is due; false: nothing is left of the circuit.
    fn run(&mut self, now: u64, out: &mut Out, own: Callsign) -> bool {
        if self.state == State::Gone {
            return self.active + LINGER > now;
        }
        if self.active + IDLE <= now {
            self.active = now;
            match self.state {
                State::Up => self.finish(now, out),
                State::Waiting => {
                    self.put_answer(out, true);
                    self.end(now, out, Reason::Normal);
                }
                _ => self.end(now, out, Reason::LinkFailure),
            }
            return true;
        }
        if self.ack.is_some_and(|t| t <= now) {
            self.put_ack(out, self.nak);
        }
        if self.retry.is_some_and(|t| t <= now) {
            self.repeat(now, out, own);
        }
        true
    }

    fn repeat(&mut self, now: u64, out: &mut Out, own: Callsign) {
        let limit = if self.state == State::Up { DATA_TRIES } else { SETUP_TRIES };
        self.retry = None;
        // nothing is lost by a partner that holds on while there is nothing for it
        if self.state == State::Up && self.sent.is_empty() && self.queue.is_empty() {
            self.held = false;
            return;
        }
        if self.tries >= limit {
            let reason = match self.state {
                State::Ending => Reason::Normal,
                _ => Reason::LinkFailure,
            };
            if self.state == State::Up {
                self.put(out, 0, 0, wire::DISCONNECT, Vec::new());
            }
            return self.end(now, out, reason);
        }
        self.tries += 1;
        self.timed = None;
        let wait = match self.state {
            State::Connecting => FIRST_RETRY,
            _ if self.held => BUSY,
            _ => self.timeout(),
        };
        self.retry = Some(now + wait);
        match self.state {
            State::Connecting => self.put_connect(out, own),
            State::Ending => self.put(out, 0, 0, wire::DISCONNECT, Vec::new()),
            // one packet asks whether the partner takes something again
            State::Up if self.held => {
                if self.sent.is_empty() {
                    self.sent.extend(self.queue.pop_front());
                }
                self.put_info(out, 0);
            }
            State::Up => (0..self.sent.len()).for_each(|n| self.put_info(out, n)),
            State::Waiting | State::Gone => {}
        }
    }
}

/// All circuits of the node, by their index.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Circuits {
    all: BTreeMap<u8, Circuit>,
    /// The id of the last one.
    id: u8,
    /// Incoming circuits so far.
    count: u64,
    #[serde(skip)]
    pub out: Out,
    /// The window offered.
    pub window: u8,
}

impl Default for Circuits {
    fn default() -> Circuits {
        let out = Out::default();
        Circuits { all: BTreeMap::new(), id: 0, count: 0, out, window: WINDOW }
    }
}

impl Circuits {
    /// The numbers should not begin where they did before the last start.
    pub fn start(&mut self, now: u64) {
        self.id = (now / 1000) as u8;
    }

    fn find(&mut self, link: LinkId) -> Option<(&mut Circuit, &mut Out)> {
        let c = self.all.values_mut().find(|c| c.link == link && c.state != State::Gone)?;
        Some((c, &mut self.out))
    }

    /// Gives a new circuit its numbers; None: there are too many.
    fn add(&mut self, mut c: Circuit) -> Option<&mut Circuit> {
        if self.all.values().filter(|c| c.state != State::Gone).count() >= MAX_CIRCUITS {
            return None;
        }
        let free = (1..=u8::MAX).find(|i| !self.all.contains_key(i));
        let index = free.or_else(|| {
            let gone = self.all.iter().filter(|(_, c)| c.state == State::Gone);
            gone.min_by_key(|(_, c)| c.active).map(|(&i, _)| i)
        })?;
        self.id = self.id.wrapping_add(1).max(1);
        (c.index, c.id, c.window) = (index, self.id, self.window);
        self.all.insert(index, c);
        self.all.get_mut(&index)
    }

    /// Connects `user` to the node `to`.
    pub fn connect(&mut self, now: u64, link: LinkId, user: Callsign, to: Callsign, own: Callsign) {
        if self.add(Circuit::new(link, user, to, now)).is_none() {
            return self.fail(link);
        }
        if let Some((c, out)) = self.find(link) {
            c.retry = Some(now + FIRST_RETRY);
            c.put_connect(out, own);
        }
    }

    /// The connect cannot even be tried.
    pub fn fail(&mut self, link: LinkId) {
        self.out.events.push(Input::Down { link, reason: Reason::LinkFailure });
    }

    pub fn accept(&mut self, now: u64, link: LinkId) {
        let Some((c, out)) = self.find(link) else { return };
        if c.state == State::Waiting {
            c.state = State::Up;
            c.active = now;
            c.put_answer(out, false);
            c.pump(now, out, true);
        }
    }

    pub fn refuse(&mut self, now: u64, link: LinkId) {
        let Some((c, out)) = self.find(link) else { return };
        if c.state == State::Waiting {
            c.put_answer(out, true);
            c.gone(now);
        }
    }

    pub fn send(&mut self, now: u64, link: LinkId, data: &[u8]) {
        let Some((c, out)) = self.find(link) else { return };
        if c.closing || !matches!(c.state, State::Connecting | State::Up) {
            return;
        }
        if data.is_empty() {
            // nothing goes out, but it has taken room
            return c.pump(now, out, true);
        }
        c.active = now;
        // in equal parts
        let parts = data.len().div_ceil(MAX_DATA);
        let mut parts = data.chunks(data.len().div_ceil(parts)).peekable();
        while let Some(p) = parts.next() {
            c.queue.push_back(Piece { more: parts.peek().is_some(), data: p.to_vec() });
        }
        c.pump(now, out, true);
    }

    pub fn set_room(&mut self, now: u64, link: LinkId, frames: usize) {
        let Some((c, out)) = self.find(link) else { return };
        c.takes = frames;
        c.deliver(out);
        if c.choke && c.ready.is_empty() && c.state == State::Up {
            c.active = now;
            c.choke = false;
            c.put_ack(out, c.nak);
        }
    }

    pub fn disconnect(&mut self, now: u64, link: LinkId, after_data: bool) {
        let Some((c, out)) = self.find(link) else { return };
        match c.state {
            State::Connecting => c.end(now, out, Reason::Normal),
            State::Waiting => {
                c.put_answer(out, true);
                c.end(now, out, Reason::Normal);
            }
            State::Up => {
                c.closing = true;
                c.ready.clear();
                if after_data { c.pump(now, out, false) } else { c.finish(now, out) }
            }
            State::Ending | State::Gone => {}
        }
    }

    /// A packet for this node (`own`).
    pub fn received(&mut self, now: u64, own: Callsign, p: &Packet) {
        if p.kind() == wire::CONNECT {
            return self.incoming(now, own, p);
        }
        // what fits no circuit gets no answer; nobody expects one
        let Some(c) = self.all.get_mut(&p.index).filter(|c| c.id == p.id && c.node == p.src) else {
            return;
        };
        let out = &mut self.out;
        match p.kind() {
            wire::CONNECT_ACK => c.connected(now, out, p),
            wire::DISCONNECT => c.disconnected(now, out),
            wire::DISCONNECT_ACK if c.state == State::Ending => c.end(now, out, Reason::Normal),
            // the partner does not know yet that the circuit has ended
            wire::INFO if c.state == State::Gone && c.peer.is_some() => {
                c.put(out, 0, 0, wire::DISCONNECT, Vec::new())
            }
            wire::INFO if c.state == State::Up => {
                c.info(now, out, p);
                c.acks(now, out, p.rx, p.op & CHOKE);
            }
            wire::INFO_ACK if c.state == State::Up => c.acks(now, out, p.rx, p.op),
            _ => {}
        }
    }

    fn incoming(&mut self, now: u64, own: Callsign, p: &Packet) {
        let Some(connect) = Connect::parse(p.data) else { return };
        let peer = Some((p.index, p.id));
        let old = self.all.values_mut().find(|c| !c.outgoing && c.node == p.src && c.peer == peer);
        if let Some(c) = old {
            if c.user == connect.user {
                // repeated: so is the answer, if there has been one
                match c.state {
                    State::Up => c.put_answer(&mut self.out, false),
                    State::Gone => c.put_answer(&mut self.out, true),
                    _ => {}
                }
                return;
            }
            // the other node has begun anew
            if c.state != State::Gone {
                c.end(now, &mut self.out, Reason::LinkFailure);
            }
            let index = c.index;
            self.all.remove(&index);
        }
        let link = LinkId(1 << 63 | self.count);
        let mut c = Circuit::new(link, connect.user, p.src, now);
        (c.outgoing, c.peer, c.state) = (false, peer, State::Waiting);
        c.window = self.window;
        let Some(c) = self.add(c) else {
            let (index, id) = (p.index, p.id);
            let op = wire::CONNECT_ACK | CHOKE;
            let data = vec![self.window];
            let segment = Segment { to: p.src, index, id, tx: 0, rx: 0, op, data };
            return self.out.segments.push(segment);
        };
        c.window = connect.window.clamp(1, c.window.min(MAX_WINDOW));
        self.count += 1;
        self.out.events.push(Input::Incoming {
            link,
            port: Port::NETROM,
            my: own,
            peer: connect.user,
            via: Vec::new(),
        });
    }

    /// Connects to nodes that are not reached any more fail at once.
    pub fn unreachable(&mut self, now: u64, reached: impl Fn(Callsign) -> bool) {
        for c in self.all.values_mut() {
            if c.state == State::Connecting && !reached(c.node) {
                c.end(now, &mut self.out, Reason::LinkFailure);
            }
        }
    }

    /// Ends everything.
    pub fn stop(&mut self) {
        for c in std::mem::take(&mut self.all).into_values() {
            match c.state {
                State::Up => c.put(&mut self.out, 0, 0, wire::DISCONNECT, Vec::new()),
                State::Waiting => c.put_answer(&mut self.out, true),
                _ => {}
            }
            if c.state != State::Gone {
                self.out.events.push(Input::Down { link: c.link, reason: Reason::Normal });
            }
        }
    }

    /// Does what is due.
    pub fn poll(&mut self, now: u64, own: Callsign) {
        let Circuits { all, out, .. } = self;
        all.retain(|_, c| c.next_due() > now || c.run(now, out, own));
    }

    /// When something is due.
    pub fn next(&self) -> Option<u64> {
        self.all.values().map(Circuit::next_due).min()
    }

    /// The links of the circuits that are there.
    #[cfg(test)]
    pub fn links(&self) -> Vec<LinkId> {
        self.all.values().filter(|c| c.state != State::Gone).map(|c| c.link).collect()
    }
}
