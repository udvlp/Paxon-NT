//! The DAMA master: the port polls its users one after the other, and nothing goes out but a
//! poll with what belongs to it, and other frames between two users.

use super::*;

/// Priorities: a user is polled when the turn has passed it by more often than this.
const PRIORITY_NEW: u8 = 5;
/// After an I frame of the user.
const PRIORITY_DATA: u8 = 2;
const PRIORITY_MAX: u8 = 16;
/// Polls without an I frame of the user until its priority goes one step up.
const EMPTY_POLLS: u8 = 11;
/// The priority of a user with frames waiting for it is divided by this.
const TX_PREFERENCE: u8 = 2;
/// From this priority on a user is polled only every `IDLE_INTERVAL` ms ...
const PRIORITY_IDLE: u8 = 9;
/// ... and so is one that has not answered this many polls.
const SILENT_TRIES: u32 = 3;
const IDLE_INTERVAL: u64 = 10 * 1024;
/// A pause for new connects this often, and how long (ms); frames heard make it longer, up to
/// `CONNECT_PAUSE_MAX`.
const CONNECT_INTERVAL: u64 = 30 * 1024;
const CONNECT_PAUSE: u64 = 1000;
const CONNECT_PAUSE_MAX: u64 = 10_000;
/// An I frame up to this long is sent again as the poll itself.
pub(super) const POLL_INFO: usize = 30;
/// The wait for an answer: the longest frame, at 600 bit/s and less a shorter one, twice the
/// TXDELAY (that of the stations is not known).
const ANSWER_BYTES: usize = 275;
const ANSWER_BYTES_SLOW: usize = 83;
const US_SLOW: u64 = 13_000;
const TXDELAY: u64 = 300;
/// The same without a radio channel: T1 of the link within these limits.
const ANSWER_MIN: u32 = 500;
const ANSWER_MAX: u32 = 10_000;
/// After a frame of a user another one may follow within the time of the longest frame; this
/// long without a radio channel.
const NEXT_FRAME: u64 = 50;
/// Frames of others on the channel make the wait longer, by this at most (ms).
const OTHERS_MAX: u64 = 60_000;
/// Links that go on without DAMA poll one after the other (ms).
const END_INTERVAL: u32 = 1000;

/// What the master knows of a user.
#[derive(Clone, Copy, Debug)]
pub(super) struct Polled {
    /// Turns that have passed the user by.
    wait: u8,
    priority: u8,
    /// Polls since the last I frame or step of the priority.
    empty: u8,
    /// When it was polled last.
    at: Option<u64>,
    /// Until then the user may still send: a poll would not acknowledge what comes.
    sends_until: u64,
    /// The last I frames were not acknowledged whole.
    short_of: bool,
}

impl Default for Polled {
    fn default() -> Polled {
        Polled {
            wait: 0,
            priority: PRIORITY_NEW,
            empty: 0,
            at: None,
            sends_until: 0,
            short_of: false,
        }
    }
}

impl Polled {
    /// The user has sent information (or can again).
    pub(super) fn data(&mut self) {
        self.priority = PRIORITY_DATA;
        self.empty = 0;
    }
}

/// The poll of a user, and the wait for its answer.
#[derive(Clone, Copy, Debug)]
struct Exchange {
    handle: u32,
    /// The state of the link when it was polled.
    state: State,
    /// V(A) at the poll, and the I frames after it the answer should acknowledge.
    va: u8,
    frames: u8,
    /// How long our transmission takes, and the wait for the answer (ms).
    tx: u64,
    answer: u64,
    until: u64,
    limit: u64,
    /// A frame of the user has come.
    heard: bool,
    /// The final has come.
    done: bool,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    /// Between two users; `wake`: when the next one is due.
    Idle {
        wake: Option<u64>,
    },
    Answer(Exchange),
    /// The pause for new connects.
    Connects {
        until: u64,
        limit: u64,
    },
}

pub(super) struct Master {
    /// Frames go out: the master sends itself.
    pub(super) open: bool,
    step: Step,
    /// The link whose turn was last.
    last: u32,
    /// When the next pause for connects is due.
    connects_at: u64,
}

impl Master {
    fn new(now: u64) -> Master {
        let step = Step::Idle { wake: None };
        Master { open: false, step, last: 0, connects_at: now + CONNECT_INTERVAL }
    }

    fn is_idle(&self) -> bool {
        matches!(self.step, Step::Idle { .. })
    }

    /// Something has been heard on the channel that is not from the user polled: it held up
    /// the poll or the answer.
    pub(super) fn heard_other(&mut self, now: u64) {
        match &mut self.step {
            Step::Idle { .. } => {}
            Step::Answer(x) => x.until = x.until.max((now + x.tx + x.answer).min(x.limit)),
            Step::Connects { until, limit } => {
                *until = (*until).max((now + CONNECT_PAUSE).min(*limit))
            }
        }
    }

    /// A frame of the link has come; `last`: it answers a poll.
    pub(super) fn heard(&mut self, handle: u32, now: u64, last: bool) {
        match &mut self.step {
            Step::Answer(x) if x.handle == handle => {
                x.heard = true;
                x.done |= last;
                x.until = x.until.max(now + x.answer);
            }
            _ => self.heard_other(now),
        }
    }

    /// The device has waited for the channel with our frames.
    pub(super) fn rest(&mut self, ms: u64) {
        match &mut self.step {
            Step::Idle { .. } => {}
            Step::Answer(Exchange { until, limit, .. }) | Step::Connects { until, limit } => {
                *until += ms;
                *limit += ms;
            }
        }
    }
}

/// A link the master polls: not one that waits for the host.
fn is_user(l: &Link) -> bool {
    !l.incoming() && l.state != State::Disconnected
}

/// The other station is busy.
fn takes_nothing(s: State) -> bool {
    use State::*;
    matches!(
        s,
        RemoteBusy
            | BothBusy
            | WaitAckRemoteBusy
            | WaitAckBothBusy
            | RejSentRemoteBusy
            | RejSentBothBusy
    )
}

/// The link is being set up or ended, and stays so until the other station answers.
fn is_command(s: State) -> bool {
    matches!(s, State::LinkSetup | State::FrameReject | State::DisconnectRequest)
}

impl Core {
    /// How long the user may take from the end of our transmission until its first frame has
    /// come, or from one of its frames to the next.
    fn answer_time(&self, l: &Link) -> u64 {
        let one = match self.send_byte_time() {
            Some(us) => {
                let bytes = if us >= US_SLOW { ANSWER_BYTES_SLOW } else { ANSWER_BYTES };
                let hops = l.via.iter().filter(|d| !d.repeated).count() as u64 + 1;
                let frame = (bytes + 14 + 7 * l.via.len()) as u64 * us * 7 / 6 / 1000;
                (frame + 2 * TXDELAY) * hops
            }
            None => l.it1.clamp(ANSWER_MIN, ANSWER_MAX) as u64,
        };
        // it may be slower than thought
        one + one / 2 * l.tries.min(2) as u64
    }

    /// A frame of the link has come: more may follow, unless it waits for us, or has sent all
    /// it can without an acknowledgement.
    pub(super) fn more_to_come(&self, l: &mut Link) {
        let waits = self.rx.cmd && self.rx.pf
            || matches!(self.rx.kind(), FrameKind::UA | FrameKind::DM)
            || l.vr.wrapping_sub(l.ltxd_nr) & l.m() == l.m();
        let ms = match self.send_byte_time() {
            _ if waits => 0,
            Some(us) => (ANSWER_BYTES + 7 * l.via.len()) as u64 * us / 1000,
            None => NEXT_FRAME,
        };
        l.poll.sends_until = self.now + ms;
    }

    fn set_open(&mut self, on: bool) {
        if let Some(m) = &mut self.master {
            m.open = on;
        }
    }

    /// Sends what is held without a link, whosever turn it is.
    pub(super) fn send_now(&mut self) {
        self.set_open(true);
        self.send_held();
        self.set_open(false);
    }

    /// Sends the poll of the link whose turn it is, with the frames for it. Returns how many I
    /// frames the answer should acknowledge.
    fn poll_user(&mut self, l: &mut Link) -> u8 {
        let mut frames = 0;
        // a command held is built anew, with poll
        let answer = l.pending_ctl.take().filter(|f| !f.cmd);
        match l.state {
            State::LinkSetup => self.do_action(l, Action::Sabm),
            State::DisconnectRequest => self.do_action(l, Action::Disc),
            State::FrameReject => {
                // a response: a slave sends its SABM only when polled
                self.send_frmr(l);
                self.send_s(l, Supervisory::Rr, true);
            }
            _ => {
                if let Some(f) = answer {
                    let f = up_to_date(l, f);
                    self.put_link(l, f);
                }
                let before = l.i_sent;
                self.poll_transfer(l);
                frames = match l.i_sent.wrapping_sub(before) {
                    0 => l.vs.wrapping_sub(l.va) & l.m(),
                    n => n as u8,
                };
                l.state = STBL23S[l.state as usize];
            }
        }
        // the master's polls stand for all timers
        l.t1 = Timer::STOPPED;
        l.t2 = Timer::STOPPED;
        l.t3 = Timer::STOPPED;
        l.rtt = 0;
        frames
    }

    /// The I frames of the window, the last one with poll. An S frame polls if there are none,
    /// after a poll without an answer (unless the first I frame is short), and if it has more
    /// to say: own busy, a frame missing.
    fn poll_transfer(&mut self, l: &mut Link) {
        let ready = matches!(
            l.state,
            State::InfoTransfer | State::RejSent | State::DeviceBusy | State::RejSentDeviceBusy
        );
        // the user has sent frames after one that has not come
        let gap = l.coll.iter().any(Option::is_some);
        if ready && l.vs == l.va && !l.send_list.is_empty() {
            l.rs_type = None;
            let poll = !gap && !l.flags.busy;
            let k = l.k as usize;
            self.sdi(l, k, poll);
            // with fewer frames than before (a smaller window) the user may have the others: it
            // may acknowledge them as well
            l.vs = l.va.wrapping_add(l.sent_once as u8) & l.m();
            if poll {
                return;
            }
        } else if l.state == State::WaitAck {
            self.sdi_poll(l);
            return;
        }
        let kind = match l.flags.busy {
            true => Supervisory::Rnr,
            false if gap => Supervisory::Rej,
            false => Supervisory::Rr,
        };
        self.send_s(l, kind, true);
    }
}

impl Engine {
    /// The port polls its users (DAMA master): every link on it, whoever's it is. The links
    /// that are up take part at once, and go on without DAMA when it ends.
    pub fn set_dama_master(&mut self, on: bool) {
        if on == self.is_dama_master() {
            return;
        }
        let c = &mut self.core;
        c.dama_until = 0;
        c.released = false;
        c.digi_answer = None;
        c.master = on.then(|| Master::new(c.now));
        let mut at = 1;
        for l in &mut self.links {
            l.dama = false;
            l.dama_t = Timer::STOPPED;
            l.poll = Polled::default();
            l.t1 = Timer::STOPPED;
            l.t2 = Timer::STOPPED;
            l.t3 = Timer::STOPPED;
            l.rtt = 0;
            l.tries = 0;
            l.outage = 0;
            l.flags.dirty = false;
            l.flags.one_by_one = false;
            // full headers tell the other station
            l.short.tell = true;
            l.short.told = false;
            if on || !is_user(l) {
                continue;
            }
            c.start_window(l);
            // T1 as if expired: a slave learns that the master has gone, and what waited for a
            // poll goes on; one link after the other, as each of them answers
            if l.pending_ctl.as_ref().is_none_or(|f| !f.cmd) {
                l.t1 = Timer::ms(at);
                l.t2 = Timer::ms(at);
                at = at.saturating_add(END_INTERVAL);
            }
        }
    }

    pub fn is_dama_master(&self) -> bool {
        self.core.master.is_some()
    }

    /// Between two users with something to do.
    pub(super) fn master_due(&self) -> bool {
        self.core.master.as_ref().is_some_and(Master::is_idle)
            && (!self.core.held.is_empty() || self.links.iter().any(|l| self.answers_now(l)))
    }

    /// The link has a frame to send, and its user does not send any more.
    fn answers_now(&self, l: &Link) -> bool {
        l.pending_ctl.is_some() && l.poll.sends_until <= self.core.now
    }

    /// Ms until the master goes on.
    pub(super) fn master_timeout(&self) -> Option<u32> {
        let c = &self.core;
        let m = c.master.as_ref()?;
        let rest = if c.waiting || c.holds_frames() { WAIT_MAX - c.waited } else { 0 };
        let at = match m.step {
            _ if self.master_due() => c.now,
            Step::Idle { wake } => wake.filter(|_| self.links.iter().any(is_user))?,
            Step::Answer(x) if x.done => c.now,
            Step::Answer(Exchange { until, .. }) | Step::Connects { until, .. } => {
                until + rest as u64
            }
        };
        Some(at.saturating_sub(c.now).clamp(1, u32::MAX as u64) as u32)
    }

    /// Goes on with the next user once the one polled has answered (or not), after what waits
    /// for a gap between two users.
    pub(super) fn master_turn(&mut self) {
        let now = self.core.now;
        let Some(m) = &self.core.master else { return };
        match m.step {
            Step::Answer(x) => {
                if !x.done && now < x.until && self.link_index(x.handle).is_some() {
                    return;
                }
                self.end_exchange(x);
            }
            Step::Connects { until, .. } if now < until && self.links.iter().any(is_user) => return,
            _ => {}
        }
        self.core.send_now();
        self.core.set_open(true);
        let step = if !self.links.iter().any(is_user) {
            self.set_connects(now + CONNECT_INTERVAL);
            Step::Idle { wake: None }
        } else if self.core.master.as_ref().is_some_and(|m| now >= m.connects_at) {
            let from = now + self.core.send_left() as u64;
            self.set_connects(from + CONNECT_PAUSE + CONNECT_INTERVAL);
            Step::Connects { until: from + CONNECT_PAUSE, limit: from + CONNECT_PAUSE_MAX }
        } else {
            match self.next_user() {
                Ok(i) => Step::Answer(self.poll(i)),
                Err(wake) => Step::Idle { wake: Some(wake) },
            }
        };
        self.core.set_open(false);
        if let Some(m) = &mut self.core.master {
            m.step = step;
        }
    }

    fn set_connects(&mut self, at: u64) {
        if let Some(m) = &mut self.core.master {
            m.connects_at = at;
        }
    }

    /// The link whose turn it is, or when the next one is due (ms).
    fn next_user(&mut self) -> Result<usize, u64> {
        let now = self.core.now;
        let last = self.core.master.as_ref().map_or(0, |m| m.last);
        let n = self.links.len();
        let first = self
            .links
            .iter()
            .position(|l| l.handle == last)
            .map(|i| i + 1)
            .or_else(|| self.links.iter().position(|l| l.handle > last))
            .unwrap_or(0);
        let mut wake = u64::MAX;
        for _ in 0..=PRIORITY_MAX + 1 {
            // everyone would be polled but for the time
            let mut all = true;
            // the next one still sends
            let mut sending = false;
            for i in (first..n).chain(0..first.min(n)) {
                let l = &mut self.links[i];
                if !is_user(l) {
                    continue;
                }
                let urgent = l.pending_ctl.is_some();
                let priority = match l.poll.priority {
                    _ if urgent => 0,
                    p if !l.send_list.is_empty() && !takes_nothing(l.state) => p / TX_PREFERENCE,
                    p => p,
                };
                let slow = !urgent && (priority >= PRIORITY_IDLE || l.tries >= SILENT_TRIES);
                let due = match l.poll.at {
                    Some(at) if slow => at + IDLE_INTERVAL,
                    _ => now,
                };
                l.poll.wait = l.poll.wait.saturating_add(1);
                if l.poll.wait <= priority {
                    all = false;
                } else if due > now {
                    wake = wake.min(due);
                } else if l.poll.sends_until > now {
                    wake = wake.min(l.poll.sends_until);
                    sending = true;
                } else {
                    return Ok(i);
                }
            }
            if all || sending {
                break;
            }
        }
        Err(wake)
    }

    /// Polls the link `i`.
    fn poll(&mut self, i: usize) -> Exchange {
        let (l, c) = (&mut self.links[i], &mut self.core);
        let state = l.state;
        let frames = c.poll_user(l);
        let p = &mut l.poll;
        p.wait = 0;
        p.at = Some(c.now);
        if p.empty >= EMPTY_POLLS {
            p.empty = 0;
            p.priority = (p.priority + 1).min(PRIORITY_MAX);
        }
        p.empty += 1;
        if let Some(m) = &mut c.master {
            m.last = l.handle;
        }
        let (tx, answer) = (c.send_left() as u64, c.answer_time(l));
        let until = c.now + tx + answer;
        Exchange {
            handle: l.handle,
            state,
            va: l.va,
            frames,
            tx,
            answer,
            until,
            limit: until + OTHERS_MAX,
            heard: false,
            done: false,
        }
    }

    /// The user has answered, or the wait for it is over.
    fn end_exchange(&mut self, x: Exchange) {
        let Some(i) = self.link_index(x.handle) else { return };
        let (l, c) = (&mut self.links[i], &mut self.core);
        let transfer = l.state >= State::InfoTransfer && x.state >= State::InfoTransfer;
        // the window (it grows with the acknowledgements): half of it when it happens again
        // that not all of the I frames are acknowledged
        if transfer && x.frames > 0 {
            if l.va.wrapping_sub(x.va) & l.m() >= x.frames {
                l.poll.short_of = false;
            } else if std::mem::replace(&mut l.poll.short_of, true)
                && c.params.window != Window::Fixed
            {
                l.k = (l.k / 2).max(1);
            }
        }
        // the answer to a SABM, DISC or FRMR changes the state
        if is_command(x.state) && l.state == x.state || transfer && !x.heard {
            if c.unanswered(l) {
                c.short_unanswered(l);
            }
        } else if x.heard {
            l.tries = 0;
            l.outage = 0;
        }
        self.purge();
    }
}
