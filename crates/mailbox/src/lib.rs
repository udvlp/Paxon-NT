//! The mailbox of PaxNet: messages the visitors of the node leave for each other, personal ones
//! and those on boards. It is a local one, nothing goes on to other mailboxes. It is used as
//! DieBox is: its commands with their short forms, ranges of numbers, the current board in the
//! prompt, the lines of its lists.
//!
//! No I/O and no clock, and nothing of the node: that hands in what the visitors type
//! ([`Mailbox::input`]) and takes what they get when there is room for it ([`Mailbox::next`]).
//! Only the heads of the messages are in memory; what is to be read and written outside are
//! [`Task`]s.
//!
//! Written from the documentation of DieBox and the observed behaviour of mailboxes only: never
//! take code or texts from one.

mod binary;
mod clean;
mod commands;
mod help;
mod mail;
mod session;
mod store;
#[cfg(test)]
mod tests;
pub mod text;

use std::collections::{BTreeMap, BTreeSet};

pub use mail::{Board, Head, is_board, is_call, is_place};
use session::{Item, Session, Step};
pub use store::{Done, Memory, Store, Task, User, Users, text_has};

/// Visitors that are remembered at most; then the one goes who has not been here longest.
const MAX_USERS: usize = 5000;
/// Bytes of a piece of output at most.
const PIECE: usize = 512;
/// The lines of a list in one.
const ROWS: usize = 6;
/// Seconds of a day.
const DAY: i64 = 86_400;

/// The time of a call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Seconds since 1970 (UTC).
    pub unix: i64,
    /// What the local time is ahead of UTC, in seconds: for the dates visitors read.
    pub offset: i64,
}

/// The settings of the mailbox. Texts have one character for each byte ([`text`]), lines end
/// with CR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub on: bool,
    /// The callsign it names itself with, that of the node.
    pub call: String,
    /// Follows the greeting.
    pub greeting: String,
    /// The answer to INFO.
    pub info: String,
    pub boards: Vec<Board>,
    /// Bytes of a message at most.
    pub max_size: usize,
    /// Messages a visitor may send in 24 hours, 0: any number.
    pub max_day: usize,
    /// Bytes of all messages at most, 0: any number.
    pub max_total: u64,
    /// Days a personal message lives after it has been read, and one that has not been; 0: for
    /// ever.
    pub read_days: u32,
    pub unread_days: u32,
    /// The hour of the day (local time) from which on it is tidied up.
    pub hour: u32,
}

impl Config {
    fn board(&self, name: &str) -> Option<&Board> {
        self.boards.iter().find(|b| b.name == name)
    }
}

/// Whether the mailbox knows its messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Unknown,
    Asked,
    Loaded,
}

/// What a visitor wants that is not the mailbox's business.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// To be the sysop: [`Mailbox::login`] is to follow.
    Login,
    /// A line the node is to carry out as at its prompt: `MSG call text` as typed, `USERS`,
    /// `VERSION`, `WIDTH [n]`, `CHARSET [name]`. [`Mailbox::answered`] is to follow.
    Talk(Vec<u8>),
}

/// What there is, for the operator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// The messages that are not erased.
    pub messages: u32,
    /// Those to a callsign that have not been read.
    pub unread: u32,
    /// Bytes of all, with those erased.
    pub bytes: u64,
}

/// The mailbox. It is serializable with its visitors only, for a short restart: the messages are
/// read again.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Mailbox {
    #[serde(skip)]
    config: Config,
    #[serde(skip)]
    state: State,
    #[serde(skip)]
    heads: BTreeMap<u32, Head>,
    /// The messages of each board and each callsign: their places there are the numbers visitors
    /// see. One that has been erased keeps its place.
    #[serde(skip)]
    places: BTreeMap<String, BTreeSet<u32>>,
    #[serde(skip)]
    users: Users,
    #[serde(skip)]
    next: u32,
    /// Those being written.
    #[serde(skip)]
    storing: BTreeMap<u32, Head>,
    #[serde(skip)]
    tasks: Vec<Task>,
    /// Whom a message has come for since they were asked for.
    #[serde(skip)]
    arrived: Vec<String>,
    /// The day it has been tidied up last.
    #[serde(skip)]
    cleaned: Option<i64>,
    /// By the number the node gives the visitor.
    sessions: BTreeMap<u64, Session>,
}

impl Mailbox {
    pub fn set_config(&mut self, config: Config) {
        self.config = config;
        if self.config.on || !self.sessions.is_empty() {
            self.load();
        }
    }

    /// What is to be done outside, in this order.
    pub fn take_tasks(&mut self) -> Vec<Task> {
        std::mem::take(&mut self.tasks)
    }

    fn load(&mut self) {
        if self.state == State::Unknown {
            self.state = State::Asked;
            self.tasks.push(Task::Load);
        }
    }

    /// A visitor comes in. `call`: without SSID, in capitals; `sysop`: may do everything.
    pub fn enter(&mut self, who: u64, call: &str, sysop: bool) {
        self.sessions.insert(who, Session::new(call, sysop));
        self.load();
    }

    /// The visitor has gone without a word: what is new stays new, and a text not finished is
    /// lost.
    pub fn leave(&mut self, who: u64) {
        self.sessions.remove(&who);
    }

    /// Whom messages have come for since the last call.
    pub fn take_arrived(&mut self) -> Vec<String> {
        std::mem::take(&mut self.arrived)
    }

    /// The messages the station `call` (without SSID) has not read yet, from others.
    pub fn unread(&self, call: &str) -> usize {
        let ids = self.places.get(call).into_iter().flatten().filter_map(|id| self.heads.get(id));
        ids.filter(|h| self.is_unread(h) && h.from != call).count()
    }

    /// The stations with messages they have not read yet.
    pub fn waiting(&self) -> Vec<&str> {
        let calls = self.places.keys().map(String::as_str);
        calls.filter(|c| self.unread(c) > 0).collect()
    }

    /// None: it does not know its messages.
    pub fn numbers(&self) -> Option<Numbers> {
        let there = || self.heads.values().filter(|h| h.erased.is_none());
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        (self.state == State::Loaded).then(|| Numbers {
            messages: count(there().count()),
            unread: count(there().filter(|h| self.is_unread(h)).count()),
            bytes: self.bytes(),
        })
    }

    /// Of all messages.
    fn bytes(&self) -> u64 {
        self.heads.values().map(|h| u64::from(h.size)).sum()
    }

    fn is_unread(&self, h: &Head) -> bool {
        h.read.is_none()
            && h.erased.is_none()
            && self.config.board(&h.to).is_none()
            && is_call(&h.to)
    }

    /// The visitors that are here.
    pub fn visitors(&self) -> impl Iterator<Item = u64> {
        self.sessions.keys().copied()
    }

    /// Whether the visitor has ended the session; there is nothing more to say.
    pub fn has_left(&self, who: u64) -> bool {
        self.sessions.get(&who).is_none_or(|s| s.left && s.items.is_empty())
    }

    /// Whether the next line of the visitor is read now: the answers to the last one are out.
    pub fn takes(&self, who: u64) -> bool {
        let loaded = self.state == State::Loaded;
        self.sessions.get(&who).is_some_and(|s| loaded && s.greeted && s.takes())
    }

    /// Whether the visitor writes a message: what comes is for it, also an empty line.
    pub fn is_writing(&self, who: u64) -> bool {
        let writes = |s: &Session| matches!(s.step, Step::Title(_) | Step::Text(_));
        self.sessions.get(&who).is_some_and(|s| writes(s) || matches!(s.step, Step::Binary(_)))
    }

    /// Whether a file goes out to the visitor, who may end that with `#ABORT#`.
    pub fn sends_file(&self, who: u64) -> bool {
        self.sessions.get(&who).is_some_and(Session::sends_file)
    }

    /// What is to be done for the visitor now, all the answers before being out.
    pub fn wants(&self, who: u64) -> Option<Want> {
        let s = self.sessions.get(&who).filter(|s| s.items.is_empty())?;
        match &s.step {
            Step::Login => Some(Want::Login),
            Step::Talk(line) => Some(Want::Talk(text::to_bytes(line))),
            _ => None,
        }
    }

    /// The longest line of a list the screen of a visitor takes (`airtext::fit`).
    pub fn set_width(&mut self, who: u64, width: usize) {
        if let Some(s) = self.sessions.get_mut(&who) {
            s.width = width;
        }
    }

    /// What a visitor who has left wants next of the node, as typed at its prompt: "CONVERS 5".
    pub fn leaves_for(&self, who: u64) -> Option<Vec<u8>> {
        let s = self.sessions.get(&who).filter(|s| s.left)?;
        s.next.as_deref().map(text::to_bytes)
    }

    /// Whether the visitor is the sysop now.
    pub fn login(&mut self, who: u64, sysop: bool) {
        if let Some(s) = self.sessions.get_mut(&who) {
            s.sysop = sysop;
        }
        self.answered(who);
    }

    /// The visitor has got the answer to what they wanted.
    pub fn answered(&mut self, who: u64) {
        if let Some(s) = self.sessions.get_mut(&who)
            && matches!(s.step, Step::Login | Step::Talk(_))
        {
            s.step = Step::Command;
            s.due = true;
            s.said();
        }
    }

    /// Something has been said to the visitor: the prompt comes again, if it stood there.
    pub fn again(&mut self, who: u64) {
        if let Some(s) = self.sessions.get_mut(&who)
            && matches!(s.step, Step::Command)
            && s.greeted
            && s.takes()
        {
            s.due = true;
            s.said();
        }
    }

    /// How much of `ahead`, which the visitor has typed, [`Mailbox::input`] takes next: up to the
    /// end of a line, or of a message.
    pub fn portion(&self, who: u64, ahead: &[u8]) -> usize {
        if let Some(Step::Binary(b)) = self.sessions.get(&who).map(|s| &s.step) {
            return ahead.len().min(b.left);
        }
        let text = self.sessions.get(&who).is_some_and(|s| matches!(s.step, Step::Text(_)));
        let end = |b: &u8| *b == b'\r' || text && *b == session::CTRL_Z;
        ahead.iter().position(end).map_or(ahead.len(), |i| i + 1)
    }

    /// What the visitor has typed, while [`Mailbox::takes`]; no more than [`Mailbox::portion`].
    pub fn input(&mut self, now: Clock, who: u64, data: &[u8]) {
        self.with(who, |m, s| m.typed(now, s, data));
    }

    /// An empty line while something goes out: the visitor wants no more of it. False: there is
    /// nothing to give up now, the line is one like others.
    pub fn abort(&mut self, who: u64) -> bool {
        let there = self.sessions.get_mut(&who).filter(|s| s.greeted && !s.left);
        let Some(s) = there.filter(|s| matches!(s.step, Step::Command)) else { return false };
        s.items.clear();
        s.commands.clear();
        s.say("\r");
        s.due = true;
        true
    }

    /// The next piece of what the visitor gets; None: that was all for now.
    pub fn next(&mut self, now: Clock, who: u64) -> Option<Vec<u8>> {
        // (who has left is told why, also without the messages)
        let left = self.sessions.get(&who).is_some_and(|s| s.left);
        if self.state != State::Loaded && !left {
            return None;
        }
        self.with(who, |m, s| m.piece(now, s, who)).flatten().map(|t| text::to_bytes(&t))
    }

    /// Calls `f` with a visitor taken out of the list.
    fn with<R>(&mut self, who: u64, f: impl FnOnce(&mut Mailbox, &mut Session) -> R) -> Option<R> {
        let mut s = self.sessions.remove(&who)?;
        let r = f(self, &mut s);
        self.sessions.insert(who, s);
        Some(r)
    }

    /// The answer to a task. The visitors that have something to read now.
    pub fn done(&mut self, done: Done) -> Vec<u64> {
        match done {
            Done::Loaded { heads, users, next } => {
                self.loaded(heads, users, next);
                self.visitors().collect()
            }
            Done::NotLoaded => {
                self.state = State::Unknown;
                for s in self.sessions.values_mut() {
                    s.close("*** the mailbox does not work now\r");
                }
                // (they get that without knowing the messages)
                let all: Vec<u64> = self.visitors().collect();
                self.heads.clear();
                self.places.clear();
                all
            }
            // (of tasks from before a restart: what has become of them the messages show)
            Done::Stored { .. } | Done::Text { .. } | Done::Found { .. }
                if self.state != State::Loaded =>
            {
                Vec::new()
            }
            Done::Stored { id, stored } => {
                let head = self.storing.remove(&id);
                if let Some(head) = head.filter(|_| stored) {
                    if is_call(&head.to) && head.from != head.to {
                        self.arrived.push(head.to.clone());
                    }
                    self.insert(head);
                }
                let waits = |s: &Session| match &s.step {
                    Step::Storing(h, _) | Step::Moving(h, _) => h.id == id,
                    _ => false,
                };
                let who = self.sessions.iter().find(|(_, s)| waits(s)).map(|(&who, _)| who);
                if let Some(who) = who {
                    self.with(who, |m, s| m.stored(s, id, stored));
                }
                who.into_iter().collect()
            }
            Done::Text { who, id, text } => {
                if let Some(s) = self.sessions.get_mut(&who)
                    && let Some(Item::Mail(r)) = s.items.front_mut()
                    && r.id == id
                {
                    r.asked = false;
                    match text {
                        Some(t) => r.text = Some(t),
                        None => {
                            s.items[0] = Item::Text("*** this message cannot be read now\r".into())
                        }
                    }
                }
                vec![who]
            }
            Done::Found { who, ids } => {
                self.with(who, |m, s| m.found(s, &ids));
                vec![who]
            }
        }
    }

    fn loaded(&mut self, heads: Vec<Head>, users: Users, next: u32) {
        self.state = State::Loaded;
        (self.heads, self.places) = Default::default();
        heads.into_iter().for_each(|h| self.insert(h));
        self.users = users;
        let last = self.heads.keys().next_back().copied().unwrap_or(0);
        self.next = next.max(last + 1).max(self.next);
        // after a restart: what was being written may have been stored, or not
        for who in self.visitors().collect::<Vec<_>>() {
            let there = |head: &Head| {
                let h = self.heads.get(&head.id);
                h.is_some_and(|h| (&h.from, &h.to, h.date) == (&head.from, &head.to, head.date))
            };
            match self.sessions.get(&who).map(|s| &s.step) {
                Some(Step::Storing(head, _) | Step::Moving(head, _)) if there(head) => {
                    let id = head.id;
                    self.with(who, |m, s| m.stored(s, id, true));
                }
                Some(Step::Storing(head, text)) => {
                    let (head, text) = (head.clone(), text.clone());
                    self.with(who, |m, s| m.store(s, head, text));
                }
                Some(Step::Moving(head, of)) => {
                    let (head, of) = (head.clone(), *of);
                    self.with(who, |m, s| m.copy(s, head, of));
                }
                Some(Step::Searching(args)) => {
                    let line = format!("LIST {args}");
                    self.with(who, |_, s| {
                        s.commands.push_front(line);
                        s.step = Step::Command;
                    });
                }
                _ => {}
            }
        }
    }

    fn insert(&mut self, head: Head) {
        self.places.entry(head.to.clone()).or_default().insert(head.id);
        self.heads.insert(head.id, head);
    }

    /// The number of the message on its board, from 1.
    fn number(&self, head: &Head) -> usize {
        self.places.get(&head.to).map_or(0, |p| p.range(..=head.id).count())
    }

    /// The days messages like this one live; those of a board that is no more: for ever.
    fn days(&self, head: &Head) -> u32 {
        match self.config.board(&head.to) {
            Some(b) => b.days,
            None if !is_call(&head.to) => 0,
            None if head.read.is_some() => self.config.read_days,
            None => self.config.unread_days,
        }
    }

    /// The days a message lives.
    fn life(&self, head: &Head) -> u32 {
        head.life(self.days(head))
    }

    /// Whether the visitor may know of the message.
    fn is_visible(&self, s: &Session, head: &Head) -> bool {
        head.erased.is_none() && (self.config.board(&head.to).is_some() || s.has(head) || s.sysop)
    }

    /// The visitors are to be written.
    fn keep_users(&mut self) {
        while self.users.len() > MAX_USERS {
            let oldest = self.users.iter().min_by_key(|(_, u)| u.last).map(|(c, _)| c.clone());
            let Some(oldest) = oldest else { break };
            self.users.remove(&oldest);
        }
        self.tasks.push(Task::Users { next: self.next, users: self.users.clone() });
    }
}
