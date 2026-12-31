//! The link to a neighbour: the round trip time, and the right to send records. Only the node
//! that has the right may send them, and the other one asks for it: PC/FlexNet ends the link at
//! any offence.

use std::collections::{BTreeSet, VecDeque};

use ax25::Callsign;

use super::wire::{Item, MAX_RECORDS, Message};
use super::{FlexNet, Neighbour, Out, Peer, PeerState};

/// The highest cost told a neighbour that has not named its own.
pub(super) const LIMIT: u32 = 3000;
/// A round trip time that says: not measured yet.
const UNKNOWN: u32 = 600;
/// The highest round trip time.
const MAX_TIME: u32 = 4095;
/// The round trip times the mean is taken of.
const SAMPLES: usize = 16;
/// So many are kept when the link ends: the next one may be another way.
const KEPT_SAMPLES: usize = 4;
/// So many round trips in a row that take half as long again as those before say that the link
/// has become worse: the mean would follow after most of an hour only. It gets better slowly, or
/// load would move the ways back and forth.
const WORSE: usize = 3;
/// PC/FlexNet takes its mean of so many round trips, the first ones of [`UNKNOWN`].
const FLEXNET_SAMPLES: u32 = 16;
/// The share of I frames sent again counts from so many frames on; older ones fade.
const LOSS_FRAMES: u32 = 20;
const MAX_LOSS_FRAMES: u32 = 100;
/// The round trip counts so many times at most for it.
const MAX_LOSS: u32 = 4;
/// Between two measurements.
const POLL: u64 = 180_000;
/// A neighbour that has not measured yet is asked again so long after its own poll has been
/// answered: (X)NET says 600 to the first poll, and then has a time.
const POLL_AGAIN: u64 = 5000;
/// A measurement waits so long for the link to have nothing under way.
const POLL_LATE: u64 = 60_000;
/// A poll not answered by then is lost.
const POLL_LOST: u64 = 300_000;
/// The link ends when the right to send has not come by then.
const ASK_LOST: u64 = 300_000;
/// The right to send is fetched back so long after it has been handed over: PC/FlexNet keeps
/// back what it has to tell until it is asked.
const FETCH: u64 = 30_000;
/// The same with a neighbour that has kept something back before, or four round trips: a slow link
/// is not to be loaded with it.
const FETCH_SOON: u64 = 5000;
/// The same at the start.
const FIRST_FETCH: u64 = 10_000;
/// The time doubles up to here as long as nothing comes.
const MAX_FETCH: u64 = 600_000;
/// Whoever asks gets the right back after this time, even if there is more to tell.
const GIVE_LATE: u64 = 120_000;
/// ... less two round trips, or the neighbour, who waits for five minutes, hears of it too late.
/// But for so long there may be records.
const GIVE_SOONEST: u64 = 30_000;
/// Records wait while so many frames are under way, and no more go out in a second.
const WINDOW: usize = 5;
/// So many on a link that costs more than this: users do not wait behind a whole table.
const SLOW_WINDOW: usize = 2;
const SLOW: u32 = 20;
const BURST: u64 = 1000;
/// Answers and queries are dropped for a neighbour that takes nothing.
const MAX_WAITING: usize = 32;

/// Who may send records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Token {
    Ours,
    /// The neighbour; the time to fetch it.
    Theirs {
        fetch: u64,
    },
    /// The neighbour, and it has been asked; `records`: some have come since.
    Asked {
        since: u64,
        records: bool,
    },
    /// This node; the neighbour gets it back after `left` records at most. `asked`: the
    /// neighbour has been asked as well.
    Giving {
        since: u64,
        left: usize,
        asked: Option<u64>,
    },
}

/// What a neighbour is told next: bad news first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rank {
    Gone,
    Worse,
    New,
    Better,
}

/// I frames of the link.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Loss {
    /// What the core has counted since the link was made.
    told: (u32, u32),
    /// Those that count, and how many of them have gone out again.
    sent: u32,
    again: u32,
}

/// What is known of a link while it is up.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Link {
    /// The highest SSID of the neighbour, from its init.
    pub high: Option<u8>,
    /// It offers header compression.
    pub compression: bool,
    /// The own init was sent.
    pub init: u64,
    /// The own init has answered another one last.
    pub answered: Option<u64>,
    /// Frames under way.
    pub queued: usize,
    /// ms.
    samples: VecDeque<u32>,
    /// What the neighbour has measured, in 100 ms.
    pub other: Option<u32>,
    /// The neighbour has said that it has not measured yet.
    unmeasured: bool,
    /// The cost in use: it follows the measured one in steps, or every record would have to be
    /// told again at each change.
    cost: Option<u32>,
    /// The open poll.
    polled: Option<u64>,
    /// The neighbour has polled since, and has been answered.
    overtaken: bool,
    next_poll: u64,
    /// The neighbour wants no destination of this cost.
    pub limit: u32,
    /// Everything has been told again last on its demand.
    pub repeated: Option<u64>,
    /// It wants no new destinations for now.
    pub choked: bool,
    pub token: Token,
    /// Both have sent records at a time: what the neighbour tells may cross what it was told.
    crossing: bool,
    /// Between handing over the right to send and fetching it.
    gap: u64,
    /// The neighbour had something to tell and has waited to be asked.
    holds_back: bool,
    /// The destinations it is to hear of.
    pub due: BTreeSet<Callsign>,
    /// The last one it was told.
    last: Option<Callsign>,
    /// Frames with records since a time.
    burst: (u64, usize),
    /// The answers to polls of the neighbour since its init, and how many of them it had when the
    /// own poll went out.
    #[serde(default)]
    answers: (u32, u32),
    #[serde(default)]
    loss: Loss,
}

impl Link {
    pub fn new(now: u64) -> Link {
        Link {
            high: None,
            compression: false,
            init: now,
            answered: None,
            queued: 0,
            samples: VecDeque::new(),
            other: None,
            unmeasured: false,
            cost: None,
            polled: None,
            overtaken: false,
            next_poll: now,
            limit: LIMIT,
            repeated: None,
            choked: false,
            token: Token::Theirs { fetch: now },
            crossing: false,
            gap: FETCH,
            holds_back: false,
            due: BTreeSet::new(),
            last: None,
            burst: (now, 0),
            answers: (0, 0),
            loss: Loss::default(),
        }
    }

    /// After the link has ended: the last round trips are the best guess for the next ones.
    pub fn again(&self, now: u64) -> Link {
        let old = self.samples.len().saturating_sub(KEPT_SAMPLES);
        let samples = self.samples.iter().skip(old).copied().collect();
        Link { samples, loss: Loss { told: (0, 0), ..self.loss }, ..Link::new(now) }
    }

    /// The neighbour's init: the exchange starts. What has been measured stays.
    pub fn start(&mut self, now: u64, first: bool, high: u8, compression: bool) {
        self.high = Some(high);
        self.compression = compression;
        self.polled = None;
        self.next_poll = now;
        self.limit = LIMIT;
        self.choked = false;
        self.crossing = false;
        self.gap = FETCH;
        self.holds_back = false;
        self.answers = (0, 0);
        self.token = if first { Token::Ours } else { Token::Theirs { fetch: now + FIRST_FETCH } };
    }

    pub fn high(&self, n: Neighbour) -> u8 {
        self.high.unwrap_or(0).max(n.call.ssid())
    }

    /// The own round trip time, in 100 ms: longer for each frame that has to go out again.
    pub fn own(&self) -> Option<u32> {
        let sum: u32 = self.samples.iter().sum();
        let mean = sum.checked_div(self.samples.len() as u32)?;
        let Loss { sent, again, .. } = self.loss;
        let mean = match sent.saturating_sub(again) {
            _ if sent < LOSS_FRAMES => mean,
            once => (mean * sent / once.max(1)).min(mean * MAX_LOSS),
        };
        Some(((mean + 50) / 100).clamp(1, MAX_TIME))
    }

    /// I frames sent since the link was made, and how many of them were repetitions.
    pub fn carried(&mut self, sent: u32, again: u32) {
        let l = &mut self.loss;
        let new = |now: u32, old: u32| now.checked_sub(old).unwrap_or(now);
        l.sent = l.sent.saturating_add(new(sent, l.told.0));
        l.again = l.again.saturating_add(new(again, l.told.1));
        l.told = (sent, again);
        while l.sent > MAX_LOSS_FRAMES {
            (l.sent, l.again) = (l.sent / 2, l.again / 2);
        }
    }

    /// A round trip, in ms.
    fn measured(&mut self, ms: u32) {
        self.samples.push_back(ms);
        if self.samples.len() > SAMPLES {
            self.samples.pop_front();
        }
        let old = self.samples.len().saturating_sub(WORSE);
        let sum: u32 = self.samples.iter().take(old).sum();
        let Some(mean) = sum.checked_div(old as u32) else { return };
        // (nothing that changes the cost of a fast link)
        let worse = |&t: &u32| t > mean + mean / 2 && t > mean + 100;
        if self.samples.iter().skip(old).all(worse) {
            self.samples.drain(..old - 1);
        }
    }

    /// What the neighbour has measured, as it says. A mean of PC/FlexNet may begin with round trips
    /// of 60 s, all 16 (as captured) or one (FlexNet32 after the link has failed), and a new link
    /// would be dear for up to an hour. Both ends measure the same link: of what the time may
    /// mean, that nearest to the own round trip counts.
    fn told_time(&self, time: u32) -> u32 {
        let time = time.clamp(1, MAX_TIME);
        let (_, k) = self.answers;
        let Some(own) = self.own().filter(|_| (1..FLEXNET_SAMPLES).contains(&k)) else {
            return time;
        };
        // `first` of `all` round trips are such ones; None: the time is too short for that
        let without = |first: u32, all: u32| {
            let (sum, first) = (time * all, UNKNOWN * first);
            (sum + all / 2 >= first).then(|| (sum.saturating_sub(first) / k).clamp(1, time))
        };
        let means = [without(FLEXNET_SAMPLES - k, FLEXNET_SAMPLES), without(1, k + 1)];
        let means = means.into_iter().flatten().chain([time]);
        means.min_by_key(|t| t.abs_diff(own)).unwrap_or(time)
    }

    /// The round trips measured last, in ms.
    pub fn times(&self) -> impl Iterator<Item = u32> {
        self.samples.iter().copied()
    }

    /// The cost of the link, once it has been measured.
    pub fn cost(&self) -> Option<u32> {
        self.cost
    }

    /// Whether the cost in use has changed.
    fn settle_cost(&mut self) -> bool {
        let Some(own) = self.own() else { return false };
        let new = (own + self.other.unwrap_or(own)).div_ceil(2);
        let changed = self.cost.is_none_or(|old| new > old + old / 8 || new * 5 < old * 4);
        if changed {
            self.cost = Some(new);
        }
        changed
    }

    /// The answer to a poll. Before the first measurement it is the time since the own init,
    /// which the poll has followed.
    fn time(&self, now: u64) -> u32 {
        let since = (now.saturating_sub(self.init) / 100).clamp(1, u64::from(UNKNOWN)) as u32;
        self.own().unwrap_or(since)
    }

    pub fn takes_more(&self) -> bool {
        self.queued < MAX_WAITING
    }

    /// Whether records may go out now.
    fn has_room(&mut self, now: u64) -> bool {
        if now >= self.burst.0 + BURST {
            self.burst = (now, 0);
        }
        self.queued < self.window() && self.burst.1 < WINDOW
    }

    fn window(&self) -> usize {
        if self.cost.is_some_and(|c| c > SLOW) { SLOW_WINDOW } else { WINDOW }
    }

    /// So long after the neighbour has asked the right to send is handed over at the latest.
    fn give_late(&self) -> u64 {
        let trips = 200 * u64::from(self.cost.unwrap_or(0));
        GIVE_LATE.saturating_sub(trips).max(GIVE_SOONEST)
    }

    /// The time to the next fetch after there was something to fetch.
    fn soon(&self) -> u64 {
        let trips = 400 * u64::from(self.cost.unwrap_or(0));
        if self.holds_back { trips.clamp(FETCH_SOON, FETCH) } else { FETCH }
    }

    /// When something is due next, after everything due has been done.
    pub fn next(&self) -> u64 {
        let poll = match self.polled {
            Some(t) => t + POLL_LOST,
            None if self.queued > 1 => self.next_poll + POLL_LATE,
            None => self.next_poll,
        };
        let more = !self.due.is_empty() && self.queued < self.window();
        let records = self.burst.0 + if more { BURST } else { u64::MAX / 2 };
        let token = match self.token {
            Token::Ours => records,
            Token::Theirs { fetch } if self.due.is_empty() => fetch,
            Token::Theirs { .. } => self.burst.0 + BURST,
            Token::Asked { since, .. } => since + ASK_LOST,
            Token::Giving { since, .. } => records.min(since + self.give_late()),
        };
        poll.min(token)
    }
}

impl FlexNet {
    /// A poll of the neighbour: exactly one answer, at once.
    ///
    /// If it polls again it has the answer to its last one, and so had the own poll before it:
    /// that one it has passed over (the FlexNet extension of LinBPQ answers one in 320 s only),
    /// and the time until its next answer is none of the link.
    pub(super) fn polled(&mut self, now: u64, from: Neighbour) {
        let Some(p) = self.peers.get_mut(&from) else { return };
        if p.link.takes_more() {
            if p.link.overtaken && p.link.cost.is_some() {
                p.link.polled = None;
            }
            p.link.overtaken = true;
            if std::mem::take(&mut p.link.unmeasured) {
                p.link.next_poll = p.link.next_poll.min(now + POLL_AGAIN);
            }
            p.link.answers.0 = p.link.answers.0.saturating_add(1);
            let time = p.link.time(now);
            self.send(from, &Message::Time(time));
        }
    }

    /// The answer to the open poll. Without one only the neighbour's own time counts.
    pub(super) fn timed(&mut self, now: u64, from: Neighbour, time: u32) {
        let Some(p) = self.peers.get_mut(&from) else { return };
        if let Some(t) = p.link.polled.take() {
            p.link.measured((now - t).min(u64::from(MAX_TIME) * 100) as u32);
        }
        p.link.other = (time != UNKNOWN).then(|| p.link.told_time(time));
        p.link.unmeasured = time == UNKNOWN;
        let extra = p.weigh(now);
        if p.link.settle_cost()
            && let Some(cost) = p.link.cost()
        {
            let high = p.link.high(from);
            self.set_direct(now, from, cost, high);
            self.review(from);
        }
        if extra {
            self.refresh_all(now);
        }
    }

    pub(super) fn routes(&mut self, now: u64, from: Neighbour, items: &[Item]) {
        let choked = self.peers.get(&from).is_some_and(|p| p.link.choked);
        for item in items {
            let Some(p) = self.peers.get_mut(&from) else { return };
            let link = &mut p.link;
            match item {
                Item::Record(r) => {
                    match &mut link.token {
                        // the neighbour takes itself to have the right: so be it
                        t @ Token::Ours => {
                            *t = Token::Theirs { fetch: now + link.gap };
                            link.crossing = true;
                        }
                        Token::Asked { records, .. } => *records = true,
                        _ => {}
                    }
                    let crossing = link.crossing;
                    self.learn(now, from, r, crossing);
                }
                Item::Ask => {
                    let asked = match link.token {
                        Token::Giving { .. } => continue,
                        Token::Asked { since, .. } => Some(since),
                        _ => None,
                    };
                    // it has something to tell, but will not do so by itself
                    if link.holds_back {
                        link.gap = link.soon();
                    }
                    // everything there is now; what comes meanwhile may have to wait
                    let left = link.due.len();
                    link.token = Token::Giving { since: now, left, asked };
                }
                Item::Give => {
                    link.crossing = false;
                    match &mut link.token {
                        Token::Giving { asked, .. } => *asked = None,
                        Token::Asked { records, .. } => {
                            link.holds_back = *records;
                            let more = (link.gap * 2).min(MAX_FETCH);
                            link.gap = if link.holds_back { link.soon() } else { more };
                            link.token = Token::Ours;
                        }
                        t => *t = Token::Ours,
                    }
                }
                Item::Choke(on) => link.choked = *on,
            }
        }
        if self.peers.get(&from).is_some_and(|p| p.link.choked != choked) {
            self.review(from);
        }
    }

    /// Does what is due on a link that is up.
    pub(super) fn serve(&mut self, now: u64, n: Neighbour) {
        let Some(p) = self.peers.get_mut(&n).filter(|p| p.state() == PeerState::Up) else { return };
        let link = &mut p.link;
        if link.polled.is_some_and(|t| now >= t + POLL_LOST) {
            link.polled = None;
        }
        let quiet = link.queued <= 1 || now >= link.next_poll + POLL_LATE;
        if link.polled.is_none() && now >= link.next_poll && quiet {
            link.polled = Some(now);
            link.overtaken = false;
            link.next_poll = now + POLL;
            link.answers.1 = link.answers.0;
            self.send(n, &Message::Poll);
        }
        let Some(p) = self.peers.get_mut(&n) else { return };
        match p.link.token {
            Token::Theirs { fetch } if now >= fetch || !p.link.due.is_empty() => {
                p.link.token = Token::Asked { since: now, records: false };
                self.send(n, &Message::Routes(vec![Item::Ask]));
            }
            Token::Asked { since, .. } if now >= since + ASK_LOST => self.close(now, n, false),
            Token::Ours | Token::Giving { .. } => self.tell(now, n),
            _ => {}
        }
    }

    /// Sends records as far as the link takes them, and hands over the right to send if asked.
    fn tell(&mut self, now: u64, n: Neighbour) {
        loop {
            let Some(p) = self.peers.get_mut(&n) else { return };
            let link = &mut p.link;
            let mut items = Vec::new();
            let giving = match link.token {
                Token::Giving { since, left, asked } => Some((since, left, asked)),
                _ => None,
            };
            let late = giving.is_some_and(|(t, left, _)| left == 0 || now >= t + link.give_late());
            if !link.due.is_empty() && !late {
                if !link.has_room(now) {
                    return;
                }
                link.burst.1 += 1;
                items = self.records(now, n, giving.map(|(_, left, _)| left));
            }
            let Some(p) = self.peers.get_mut(&n) else { return };
            if let Some((since, left, asked)) = giving {
                let left = left.saturating_sub(items.len());
                p.link.token = Token::Giving { since, left, asked };
                if left == 0 || p.link.due.is_empty() || late {
                    items.push(Item::Give);
                    p.link.token = match asked {
                        Some(since) => Token::Asked { since, records: false },
                        None => Token::Theirs { fetch: now + p.link.gap },
                    };
                }
            }
            if items.is_empty() {
                return;
            }
            let done = items.last() == Some(&Item::Give);
            self.send(n, &Message::Routes(items));
            if done {
                return;
            }
        }
    }

    /// The records of one frame: those that say that something is gone first, then what is worse,
    /// what is new and what is better, each from where the last frame has ended.
    fn records(&mut self, now: u64, n: Neighbour, left: Option<usize>) -> Vec<Item> {
        let mut items = Vec::new();
        let Some(p) = self.peers.get_mut(&n) else { return items };
        let Peer { link, .. } = &*p;
        let mut due = Vec::with_capacity(link.due.len());
        for &call in &link.due {
            let e = self.table.get(&call);
            if let Some((e, r)) = e.and_then(|e| Some((e, e.change(call, n, p)?))) {
                due.push(((e.rank(n, &r), link.last >= Some(call), call), r));
            }
        }
        if due.len() < link.due.len() {
            p.link.due = due.iter().map(|((_, _, call), _)| *call).collect();
        }
        due.sort_unstable_by_key(|(key, _)| *key);
        // the digit, `-` and the CR
        let mut len = 3;
        for ((_, _, call), r) in due.into_iter().take(left.unwrap_or(usize::MAX)) {
            len += r.len();
            if len > MAX_RECORDS {
                break;
            }
            let Some(e) = self.table.get_mut(&call) else { continue };
            e.told(n, &r);
            if let Some(p) = self.peers.get_mut(&n) {
                p.link.last = Some(call);
            }
            items.push(Item::Record(r));
            self.refresh(now, call);
        }
        items
    }

    /// One I frame.
    pub(super) fn send(&mut self, to: Neighbour, m: &Message) {
        if let Some(p) = self.peers.get_mut(&to) {
            p.link.queued += 1;
            self.out.push(Out::Send { to, data: m.write() });
        }
    }
}
