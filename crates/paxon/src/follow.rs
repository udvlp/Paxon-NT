//! A connection of others read along: from the frames of the radio channels
//! ([`paxcore::Command::Frames`]) the text of its two stations, each frame once and in the
//! order of its sender's numbers, with a mark where frames were not heard. [`Follower`] sorts
//! the frames, [`Transcript`] words what comes of them.

use std::collections::VecDeque;

use ax25::{Callsign, Control, Frame, PID_TEXT, Supervisory, Unnumbered};
use i18n::form::follow as t;
use i18n::tr;
use paxcore::{OutputKind, PortId, RecordedFrame, text};

/// A missing frame is waited for so long (in milliseconds): its sender may send it again.
const WAIT: i64 = 30_000;
/// Copies of a frame, as digipeaters send them, are looked for among this many frames.
const COPIES: usize = 32;
/// ... and come within this time (in milliseconds).
const COPY_TIME: i64 = 15_000;

/// The frame of a [`RecordedFrame`] that belongs to a connection; None: UI and test frames,
/// and what is no AX.25. An I or S frame is read as of a modulo 8 link, unless `ext` or its
/// bytes tell that its control field has two.
fn decode(data: &[u8], ext: bool) -> Option<Frame> {
    let f = Frame::decode(data)?;
    let long = match f.control {
        // the PID of text comes a byte later
        Control::I { .. } => ext || f.pid != PID_TEXT && f.info.first() == Some(&PID_TEXT),
        Control::S { .. } => ext || !f.info.is_empty(),
        Control::U(u) => {
            use Unnumbered::*;
            return matches!(u, Sabm | Sabme | Disc | Dm | Ua | Frmr).then_some(f);
        }
    };
    if long { Frame::decode_mod(data, true) } else { Some(f) }
}

/// The two stations of a connection on a radio channel.
#[derive(Clone, Debug)]
pub struct Pair {
    pub port: PortId,
    pub radio: u8,
    /// The one that calls, as far as heard; else the one heard first.
    pub from: Callsign,
    pub to: Callsign,
}

impl Pair {
    fn has(&self, port: PortId, radio: u8, a: &Callsign, b: &Callsign) -> bool {
        (self.port, self.radio) == (port, radio) && self.is_of(a, b)
    }

    /// Whether these are its stations, in any order.
    pub fn is_of(&self, a: &Callsign, b: &Callsign) -> bool {
        (&self.from, &self.to) == (a, b) || (&self.to, &self.from) == (a, b)
    }

    /// The same connection (its stations in any order).
    pub fn same(&self, other: &Pair) -> bool {
        self.has(other.port, other.radio, &other.from, &other.to)
    }
}

/// Adds the connection of `frame` to `pairs` (the newest last) if it is not there; whether
/// the list changed.
pub fn note_pair(pairs: &mut Vec<Pair>, frame: &RecordedFrame) -> bool {
    let Some(f) = decode(&frame.data, false) else { return false };
    let calls = matches!(f.control, Control::U(Unnumbered::Sabm | Unnumbered::Sabme));
    // (an answer comes from the station called)
    let answers = matches!(f.control, Control::U(Unnumbered::Ua | Unnumbered::Dm));
    let (from, to) = if answers { (f.dest, f.src) } else { (f.src, f.dest) };
    if let Some(p) = pairs.iter_mut().find(|p| p.has(frame.port, frame.radio, &from, &to)) {
        let turn = calls && p.from != from;
        if turn {
            (p.from, p.to) = (from, to);
        }
        return turn;
    }
    pairs.push(Pair { port: frame.port, radio: frame.radio, from, to });
    true
}

/// What a frame of the connection brought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// When, in milliseconds since 1970 (UTC).
    pub at: i64,
    pub from: Callsign,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// The information field of an I frame and its PID.
    Data {
        pid: u8,
        info: Vec<u8>,
    },
    /// One or more frames of the station were not heard here.
    Missing,
    /// It calls the other one.
    Calls,
    /// It has taken the call.
    Accepts,
    Refuses,
    Disconnects,
}

/// The I frames of one station.
struct Direction {
    call: Callsign,
    /// The number its next frame has; None: none heard yet.
    next: Option<u8>,
    /// How many of the frames before `next` its peer has not acknowledged, as far as heard.
    open: u8,
    /// `open` is known: an acknowledgement was heard.
    known: bool,
    /// The last frame of each number, to tell one sent again.
    shown: Vec<Option<(u8, Vec<u8>)>>,
    /// Frames that came before a missing one: number, time, PID, information.
    waiting: Vec<(u8, i64, u8, Vec<u8>)>,
}

impl Direction {
    fn new(call: Callsign) -> Direction {
        let shown = vec![None; 128];
        Direction { call, next: None, open: 0, known: false, shown, waiting: Vec::new() }
    }

    /// A new connection: its frames count from 0.
    fn begin(&mut self) {
        *self = Direction { next: Some(0), known: true, ..Direction::new(self.call) };
    }

    fn entry(&self, at: i64, what: What) -> Entry {
        Entry { at, from: self.call, what }
    }

    /// The frame with the number `next`.
    fn show(&mut self, m: u8, at: i64, pid: u8, info: Vec<u8>, out: &mut Vec<Entry>) {
        let Some(n) = self.next else { return };
        self.shown[n as usize] = Some((pid, info.clone()));
        out.push(self.entry(at, What::Data { pid, info }));
        self.next = Some((n + 1) % m);
        self.one_open(m);
    }

    /// One more before `next`.
    fn one_open(&mut self, m: u8) {
        if self.open < m - 1 {
            self.open += 1;
        } else {
            // (no more can be open: earlier ones were acknowledged unheard)
            self.known = false;
        }
    }

    /// Those that waited for the frames before them.
    fn show_waiting(&mut self, m: u8, out: &mut Vec<Entry>) {
        while let Some(i) = self.waiting.iter().position(|w| Some(w.0) == self.next) {
            let (_, at, pid, info) = self.waiting.remove(i);
            self.show(m, at, pid, info, out);
        }
    }

    /// The frames before number `to` will not come any more.
    fn go_on_at(&mut self, m: u8, to: u8, at: i64, out: &mut Vec<Entry>) {
        let mut marked = false;
        while let Some(n) = self.next.filter(|&n| n != to) {
            if self.waiting.iter().any(|w| w.0 == n) {
                marked = false;
                self.show_waiting(m, out);
                // (it may have shown more than those before `to`)
                if self.next.is_some_and(|x| (x + m - n) % m > (to + m - n) % m) {
                    break;
                }
                continue;
            }
            if !marked {
                out.push(self.entry(at, What::Missing));
                marked = true;
            }
            self.shown[n as usize] = None;
            self.next = Some((n + 1) % m);
            self.one_open(m);
        }
        self.show_waiting(m, out);
    }

    /// The first one waiting after `next`.
    fn first_waiting(&self, m: u8) -> Option<u8> {
        let next = self.next?;
        self.waiting.iter().map(|w| w.0).min_by_key(|n| (n + m - next) % m)
    }

    /// All that wait: the missing ones will not come any more.
    fn give_up(&mut self, m: u8, at: i64, out: &mut Vec<Entry>) {
        while let Some(n) = self.first_waiting(m) {
            self.go_on_at(m, n, at, out);
        }
    }

    /// Time has passed: the missing ones that were waited for long enough.
    fn passed(&mut self, m: u8, now: i64, out: &mut Vec<Entry>) {
        while let Some(n) = self.first_waiting(m)
            && self.waiting.iter().any(|w| now - w.1 > WAIT)
        {
            self.go_on_at(m, n, now, out);
        }
    }

    /// An I frame of the station.
    fn frame(&mut self, m: u8, ns: u8, at: i64, f: Frame, out: &mut Vec<Entry>) {
        let next = *self.next.get_or_insert(ns);
        let ahead = (ns + m - next) % m;
        let (pid, info) = (f.pid, f.info);
        if ahead == 0 {
            self.show(m, at, pid, info, out);
            self.show_waiting(m, out);
            return;
        }
        match &self.shown[ns as usize] {
            // sent again
            Some((p, i)) if (*p, i) == (pid, &info) => return,
            // sent again, but not heard before: from the time before the first frame heard,
            // or missing and marked so
            None if self.known && m - ahead <= self.open || !self.known && ahead == m - 1 => {
                return;
            }
            _ => {}
        }
        if self.waiting.iter().any(|w| w.0 == ns) {
            return;
        }
        self.waiting.push((ns, at, pid, info));
        // so far ahead it can only be if the missing one was acknowledged
        if ahead == m - 1 {
            self.give_up(m, at, out);
        }
    }

    /// The peer has all frames of the station before number `nr`.
    fn acknowledged(&mut self, m: u8, nr: u8, at: i64, out: &mut Vec<Entry>) {
        let Some(next) = self.next else {
            (self.next, self.known) = (Some(nr), true);
            return;
        };
        let (behind, ahead) = ((next + m - nr) % m, (nr + m - next) % m);
        // (before the first one it is not told how many are open: rather one behind than many
        // missing)
        if behind <= self.open || !self.known && behind < ahead {
            self.open = behind;
        } else {
            self.go_on_at(m, nr, at, out);
            self.open = self.next.map_or(0, |n| (n + m - nr) % m);
        }
        self.known = self.open < m - 1;
    }
}

/// How far the connection is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Nothing heard that tells.
    Unknown,
    /// Called by the station of this index.
    Called(usize),
    Up,
    Closed,
}

/// A connection read along.
pub struct Follower {
    pub pair: Pair,
    /// Modulo 128.
    ext: bool,
    phase: Phase,
    /// `pair.from`, `pair.to`.
    sides: [Direction; 2],
    /// The last frames, how many digipeaters had sent each and when.
    last: VecDeque<(Frame, usize, i64)>,
}

impl Follower {
    pub fn new(pair: Pair) -> Follower {
        let sides = [Direction::new(pair.from), Direction::new(pair.to)];
        Follower { pair, ext: false, phase: Phase::Unknown, sides, last: VecDeque::new() }
    }

    fn modulo(&self) -> u8 {
        if self.ext { 128 } else { 8 }
    }

    /// The next frame of the radio channels, of this connection or not.
    pub fn frame(&mut self, r: &RecordedFrame) -> Vec<Entry> {
        let mut out = Vec::new();
        let Some(f) = decode(&r.data, self.ext) else { return out };
        if !self.pair.has(r.port, r.radio, &f.src, &f.dest) || self.is_copy(&f, r.at) {
            return out;
        }
        self.passed(r.at, &mut out);
        // the sender's index
        let i = usize::from(f.src != self.pair.from);
        let entry = |what| Entry { at: r.at, from: f.src, what };
        match f.control {
            Control::U(u @ (Unnumbered::Sabm | Unnumbered::Sabme)) => {
                // called again: no answer yet
                if self.phase != Phase::Called(i) {
                    self.give_up(r.at, &mut out);
                    out.push(entry(What::Calls));
                }
                self.phase = Phase::Called(i);
                self.ext = u == Unnumbered::Sabme;
                self.sides.iter_mut().for_each(Direction::begin);
            }
            Control::U(Unnumbered::Ua) => {
                if self.phase == Phase::Called(1 - i) {
                    out.push(entry(What::Accepts));
                    self.phase = Phase::Up;
                }
            }
            Control::U(Unnumbered::Dm) => match self.phase {
                Phase::Called(_) => self.close(r.at, entry(What::Refuses), &mut out),
                Phase::Up => self.close(r.at, entry(What::Disconnects), &mut out),
                Phase::Unknown | Phase::Closed => {}
            },
            Control::U(Unnumbered::Disc) => {
                if self.phase != Phase::Closed {
                    self.close(r.at, entry(What::Disconnects), &mut out);
                }
            }
            Control::I { ns, nr } => {
                self.ext = f.ext;
                self.phase = Phase::Up;
                let m = self.modulo();
                self.sides[1 - i].acknowledged(m, nr, r.at, &mut out);
                self.sides[i].frame(m, ns, r.at, f, &mut out);
            }
            // (one that asks for a single frame need not acknowledge those before it)
            Control::S { kind, nr } if kind != Supervisory::Srej => {
                self.ext = f.ext;
                let m = self.modulo();
                self.sides[1 - i].acknowledged(m, nr, r.at, &mut out);
            }
            _ => {}
        }
        out
    }

    /// It is `now` (in milliseconds since 1970) without another frame.
    pub fn passed(&mut self, now: i64, out: &mut Vec<Entry>) {
        let m = self.modulo();
        self.sides.iter_mut().for_each(|d| d.passed(m, now, out));
    }

    fn give_up(&mut self, at: i64, out: &mut Vec<Entry>) {
        let m = self.modulo();
        self.sides.iter_mut().for_each(|d| d.give_up(m, at, out));
    }

    fn close(&mut self, at: i64, entry: Entry, out: &mut Vec<Entry>) {
        self.give_up(at, out);
        out.push(entry);
        self.phase = Phase::Closed;
        // the next one counts anew
        self.sides = [Direction::new(self.pair.from), Direction::new(self.pair.to)];
    }

    /// Whether a digipeater has sent `f` on, a frame heard already.
    fn is_copy(&mut self, f: &Frame, at: i64) -> bool {
        let repeated = f.via.iter().filter(|d| d.repeated).count();
        let mut plain = f.clone();
        plain.via.iter_mut().for_each(|d| d.repeated = false);
        self.last.retain(|(_, _, t)| at - t <= COPY_TIME);
        if let Some(l) = self.last.iter_mut().rev().find(|l| l.0 == plain) {
            let copy = l.1 < repeated;
            (l.1, l.2) = (repeated, at);
            return copy;
        }
        if self.last.len() == COPIES {
            self.last.pop_front();
        }
        self.last.push_back((plain, repeated, at));
        false
    }
}

/// The connection as text for a console: that of the calling station as text sent, that of the
/// other one as received, each with its call and the time in a line before it when the
/// speaker changes.
pub struct Transcript {
    pair: Pair,
    /// Whose text came last.
    speaker: Option<Callsign>,
    /// The start of a UTF-8 character whose rest comes with the speaker's next frame.
    tail: Vec<u8>,
    /// The output is at the start of a line.
    at_start: bool,
    /// The last remark (binary data, another protocol), said once for frames in a row.
    remark: String,
}

impl Transcript {
    pub fn new(pair: Pair) -> Transcript {
        Transcript { pair, speaker: None, tail: Vec::new(), at_start: true, remark: String::new() }
    }

    /// The text of `entry`, its line breaks "\n"; `time` words a time of day.
    pub fn write(
        &mut self,
        entry: &Entry,
        time: impl Fn(i64) -> String,
    ) -> Vec<(OutputKind, String)> {
        let mut out = Vec::new();
        let from = entry.from.to_string();
        let other = if entry.from == self.pair.from { self.pair.to } else { self.pair.from };
        let (kind, s) = match &entry.what {
            What::Data { pid, info } => {
                self.data(entry, *pid, info, &time, &mut out);
                return out;
            }
            What::Missing => (OutputKind::Info, tr!(t::MISSING, from)),
            What::Calls => (OutputKind::Status, tr!(t::CALLS, from, other.to_string())),
            What::Accepts => (OutputKind::Status, tr!(t::ACCEPTS, from)),
            What::Refuses => (OutputKind::Status, tr!(t::REFUSES, from)),
            What::Disconnects => (OutputKind::Status, tr!(t::DISCONNECTS, from)),
        };
        self.new_line(&mut out);
        self.speaker = None;
        out.push((kind, format!("[{} {s}]\n", time(entry.at))));
        out
    }

    fn data(
        &mut self,
        entry: &Entry,
        pid: u8,
        info: &[u8],
        time: &impl Fn(i64) -> String,
        out: &mut Vec<(OutputKind, String)>,
    ) {
        if self.speaker.as_ref() != Some(&entry.from) {
            self.new_line(out);
            self.speaker = Some(entry.from);
            out.push((OutputKind::Info, format!("[{} {}]\n", time(entry.at), entry.from)));
        }
        let described = (pid != PID_TEXT).then(|| {
            let name = paxcore::monitor::layer3::pid_name(pid);
            (paxcore::monitor::layer3::describe(pid, false, info, false), name)
        });
        let (bytes, whole) = match described {
            Some((Some(t), name)) => {
                // a message is a line of its own, and says whose it is: nodes speak several
                // protocols on one link
                if !self.at_start {
                    self.new_line(out);
                }
                ([name.as_bytes(), b": ", &t].concat(), true)
            }
            Some((None, name)) => return self.remark(&name, out),
            None if paxcore::monitor::looks_binary(pid, info) => {
                return self.remark(t::BINARY.text(), out);
            }
            None => (info.to_vec(), false),
        };
        self.remark.clear();
        let mut all = std::mem::take(&mut self.tail);
        all.extend(bytes);
        if whole {
            all.push(b'\r');
        } else {
            self.tail = all.split_off(all.len() - text::utf8_tail(&all));
        }
        let mut s = text::decode_for_console(&all).replace('\t', " ");
        s.retain(|c| c == '\n' || !c.is_control());
        if let Some(c) = s.chars().last() {
            self.at_start = c == '\n';
            let kind =
                if entry.from == self.pair.from { OutputKind::Sent } else { OutputKind::Received };
            out.push((kind, s));
        }
    }

    fn remark(&mut self, what: &str, out: &mut Vec<(OutputKind, String)>) {
        if self.remark != what {
            self.new_line(out);
            self.remark = what.to_string();
            out.push((OutputKind::Info, format!("[{what}]\n")));
        }
    }

    /// What follows begins a line.
    fn new_line(&mut self, out: &mut Vec<(OutputKind, String)>) {
        self.tail.clear();
        self.remark.clear();
        if !std::mem::replace(&mut self.at_start, true) {
            out.push((OutputKind::Info, "\n".into()));
        }
    }
}

#[cfg(test)]
mod tests;
