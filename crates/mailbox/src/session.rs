//! A visitor of the mailbox: what they type, the message they write, and what goes out to them
//! piece by piece.

use std::collections::VecDeque;

use crate::binary::{Binary, Offer};
use crate::mail::{self, Head, MAX_TITLE};
use crate::text::{clean, from_bytes};
use crate::{Clock, Mailbox, PIECE, ROWS, Task};

/// Longer command lines are cut.
const MAX_LINE: usize = 1024;
/// Ends a message, as the line [`END`] does.
pub(crate) const CTRL_Z: u8 = 0x1A;
pub(crate) const END: &str = "***END";

/// What a visitor is about to do.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) enum Step {
    /// The next line is a command.
    #[default]
    Command,
    /// The next line is the title of the message.
    Title(Draft),
    /// What comes is its text.
    Text(Draft),
    /// It is being written.
    Storing(Head, Vec<u8>),
    /// What comes is a file, with AutoBIN.
    Binary(Binary),
    /// A copy of the message of this number is being written, to take its place.
    Moving(Head, u32),
    /// LIST with this behind it: the texts are being looked through.
    Searching(String),
    /// The password of the sysop is asked for.
    Login,
    /// A line for somebody at the prompt.
    Talk(String),
}

/// A message somebody writes.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Draft {
    pub to: String,
    pub days: Option<u32>,
    pub title: String,
    pub text: Vec<u8>,
    /// Where the last line of it begins.
    pub line: usize,
    /// It has become too long: nothing of it is kept any more.
    pub too_long: bool,
}

/// A message that goes out.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Reading {
    pub id: u32,
    /// With all that is known of it.
    pub full: bool,
    /// The first byte of the text to be sent.
    pub at: usize,
    /// The head has gone out.
    pub begun: bool,
    /// There is a file in it: how far the visitor is with that.
    #[serde(default)]
    pub offer: Offer,
    /// The text has been asked for.
    #[serde(skip)]
    pub asked: bool,
    #[serde(skip)]
    pub text: Option<Vec<u8>>,
}

/// What goes out to a visitor, made when there is room for it.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Item {
    Text(String),
    /// Lines of LIST.
    List(VecDeque<u32>),
    /// Lines of CHECK, with the number in front.
    Check(VecDeque<(usize, u32)>),
    Mail(Reading),
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Session {
    /// The callsign without SSID.
    pub call: String,
    pub sysop: bool,
    pub greeted: bool,
    pub left: bool,
    /// The longest line of a list the visitor's screen takes; 0: as for everybody.
    #[serde(default)]
    pub width: usize,
    /// What the visitor wants of the node on leaving: "CONVERS 5".
    #[serde(default)]
    pub next: Option<String>,
    /// The current board, or callsign; empty: none.
    pub place: String,
    /// The message read last, for REPLY.
    pub last: Option<u32>,
    /// The highest message there was when they looked last.
    pub top: u32,
    /// What has come of the next line.
    input: Vec<u8>,
    /// A message has ended with Ctrl-Z: the CR behind it is no line.
    pub skip: bool,
    /// Commands of the last line that are still to be carried out.
    pub commands: VecDeque<String>,
    pub step: Step,
    pub items: VecDeque<Item>,
    /// The prompt follows once everything is out.
    pub due: bool,
    /// The ends of line at the end of what has gone out, two at most: an empty line is not
    /// followed by another.
    #[serde(default)]
    tail: u8,
    /// The answer before had several lines: an empty line follows it.
    #[serde(default)]
    block: bool,
}

impl Session {
    pub fn new(call: &str, sysop: bool) -> Session {
        Session { call: call.into(), sysop, due: true, tail: 1, ..Session::default() }
    }

    /// The answer to a command begins at `from` of what waits to go out: one of several lines
    /// has an empty line before it, and so has what follows one.
    fn space(&mut self, from: usize) {
        let text_lines = |i: &Item| match i {
            Item::Text(t) => t.split('\r').filter(|l| !l.is_empty()).count(),
            _ => 2,
        };
        let lines: usize = self.items.iter().skip(from).map(text_lines).sum();
        if lines == 0 {
            return;
        }
        let apart = lines > 1 || self.block;
        self.block = lines > 1;
        // (a message brings its own)
        let begins = match self.items.get(from) {
            Some(Item::Text(t)) => t.starts_with('\r'),
            Some(Item::Mail(_)) => true,
            _ => false,
        };
        if apart && !begins && self.tail < 2 {
            self.items.insert(from, Item::Text("\r".into()));
        }
    }

    /// The longest line of a list.
    pub(crate) fn row_width(&self) -> usize {
        if self.width == 0 { airtext::WIDTH } else { self.width }
    }

    /// The node is to do this line, which the mailbox cannot.
    pub(crate) fn ask(&mut self, line: String) {
        self.step = Step::Talk(line);
        self.due = false;
    }

    /// The node has said something, a line that has ended.
    pub(crate) fn said(&mut self) {
        self.tail = 1;
    }

    /// What goes out next.
    fn out(&mut self, text: String) -> String {
        let ends = text.chars().rev().take_while(|c| *c == '\r').count();
        let before = if ends == text.len() { usize::from(self.tail) } else { 0 };
        self.tail = (ends + before).min(2) as u8;
        text
    }

    /// Whether a line of the visitor says if they take the file offered.
    pub fn is_offered(&self) -> bool {
        matches!(self.items.front(), Some(Item::Mail(r)) if r.offer == Offer::Made)
    }

    pub fn sends_file(&self) -> bool {
        matches!(self.items.front(), Some(Item::Mail(r)) if r.offer != Offer::None)
    }

    pub fn takes(&self) -> bool {
        if self.is_offered() {
            return true;
        }
        let ready = match self.step {
            Step::Command => self.commands.is_empty(),
            // (commands behind it in the line wait until the message is written)
            Step::Title(_) | Step::Text(_) | Step::Binary(_) => true,
            Step::Storing(..) | Step::Moving(..) | Step::Searching(_) => false,
            Step::Login | Step::Talk(_) => false,
        };
        ready && self.items.is_empty() && !self.due && !self.left
    }

    /// Whether the message is from or to them.
    pub fn has(&self, head: &Head) -> bool {
        head.from == self.call || head.to == self.call
    }

    pub fn say(&mut self, text: &str) {
        if let Some(Item::Text(last)) = self.items.back_mut() {
            last.push_str(text);
        } else if !text.is_empty() {
            self.items.push_back(Item::Text(text.into()));
        }
    }

    /// Ends the session with `text`.
    pub fn close(&mut self, text: &str) {
        self.items.clear();
        self.commands.clear();
        self.step = Step::Command;
        self.due = false;
        self.greeted = true;
        self.left = true;
        self.say(text);
    }
}

impl Mailbox {
    pub(crate) fn typed(&mut self, now: Clock, s: &mut Session, data: &[u8]) {
        let data = match data.first() {
            Some(b'\r') if std::mem::take(&mut s.skip) => &data[1..],
            None => return,
            _ => data,
        };
        s.skip = false;
        if matches!(s.step, Step::Binary(_)) {
            return self.takes_file(now, s, data);
        }
        if matches!(s.step, Step::Text(_)) {
            return self.writes(now, s, data);
        }
        let left = MAX_LINE.saturating_sub(s.input.len());
        s.input.extend(data.iter().filter(|b| !matches!(b, b'\r' | b'\n')).take(left));
        if !data.contains(&b'\r') {
            return;
        }
        let line = from_bytes(&std::mem::take(&mut s.input));
        // (their end of line stands on their screen)
        s.tail = s.tail.max(1);
        if s.is_offered() {
            return s.offer_answered(&line);
        }
        match std::mem::take(&mut s.step) {
            Step::Title(mut draft) => {
                draft.title = clean(&line, MAX_TITLE);
                if draft.title.is_empty() {
                    s.say("*** no title, nothing stored\r");
                    s.due = true;
                } else {
                    s.write(draft);
                }
            }
            _ => self.line(s, &line),
        }
    }

    /// More of the text of a message, no more than up to its end.
    fn writes(&mut self, now: Clock, s: &mut Session, data: &[u8]) {
        let Step::Text(draft) = &mut s.step else { return };
        draft.text.extend(data);
        if data.last() == Some(&b'\r') && draft.text[draft.line..].starts_with(b"#BIN#") {
            return self.begin_file(s);
        }
        let ended = match data.last() {
            Some(&CTRL_Z) => {
                draft.text.pop();
                s.skip = true;
                true
            }
            Some(b'\r') => {
                let line = draft.text[draft.line..].trim_ascii();
                let ended = line.eq_ignore_ascii_case(END.as_bytes());
                draft.text.truncate(if ended { draft.line } else { draft.text.len() });
                draft.line = draft.text.len();
                ended
            }
            _ => false,
        };
        if draft.text.len() > self.config.max_size || draft.too_long {
            draft.too_long = true;
            // (the line under way may be the last one; one so long is not)
            draft.text.drain(..draft.line);
            draft.line = 0;
            draft.text.truncate(MAX_LINE);
        }
        if !ended {
            return;
        }
        let Step::Text(draft) = std::mem::take(&mut s.step) else { return };
        let refused = if draft.too_long {
            Some(format!("*** more than {} bytes, not stored\r", self.config.max_size))
        } else if draft.text.trim_ascii().is_empty() {
            Some("*** no text, nothing stored\r".into())
        } else {
            None
        };
        if let Some(text) = refused {
            s.say(&text);
            s.due = true;
            return;
        }
        self.finish(now, s, draft);
    }

    /// The message is whole.
    pub(crate) fn finish(&mut self, now: Clock, s: &mut Session, draft: Draft) {
        let Draft { to, days, title, text, .. } = draft;
        let size = u32::try_from(text.len()).unwrap_or(u32::MAX);
        let head = Head { from: s.call.clone(), to, days, title, size, ..Head::default() };
        self.store(s, Head { date: now.unix, ..head }, text);
    }

    /// Has the message written; the visitor waits for that.
    pub(crate) fn store(&mut self, s: &mut Session, head: Head, text: Vec<u8>) {
        let head = Head { id: self.next, ..head };
        self.next += 1;
        self.storing.insert(head.id, head.clone());
        self.tasks.push(Task::Store { head: head.clone(), text: text.clone() });
        s.step = Step::Storing(head, text);
    }

    /// Has a copy of the message `of` written, which then goes.
    pub(crate) fn copy(&mut self, s: &mut Session, head: Head, of: u32) {
        let Some(to) = self.heads.get(&of).map(|h| h.to.clone()) else {
            s.step = Step::Command;
            s.due = true;
            return s.say("*** no such message\r");
        };
        let head = Head { id: self.next, ..head };
        self.next += 1;
        self.storing.insert(head.id, head.clone());
        self.tasks.push(Task::Copy { head: head.clone(), of, to });
        s.step = Step::Moving(head, of);
    }

    /// The message of the visitor has been written, or not.
    pub(crate) fn stored(&mut self, s: &mut Session, id: u32, stored: bool) {
        let step = std::mem::take(&mut s.step);
        s.due = true;
        if let Step::Moving(_, of) = step {
            return self.moved(s, id, of, stored);
        }
        match self.heads.get(&id).filter(|_| stored) {
            Some(h) => {
                let (to, number, size) = (&h.to, self.number(h), h.size);
                s.say(&format!("Message stored: {to} {number}, {size} bytes.\r"));
            }
            None => s.say("*** the message could not be stored\r"),
        }
    }

    /// The next piece for the visitor; None: there is nothing now.
    pub(crate) fn piece(&mut self, now: Clock, s: &mut Session, who: u64) -> Option<String> {
        loop {
            if !std::mem::replace(&mut s.greeted, true) {
                self.greet(now, s);
            }
            if let Some(item) = s.items.front_mut() {
                let (text, all) = match item {
                    Item::Text(t) => {
                        let end = t.char_indices().nth(PIECE).map_or(t.len(), |(i, _)| i);
                        (t.drain(..end).collect(), t.is_empty())
                    }
                    Item::List(ids) => {
                        let ids: Vec<u32> = ids.drain(..ids.len().min(ROWS)).collect();
                        let width = s.row_width();
                        let rows =
                            ids.iter().filter_map(|id| self.list_line(now, width, *id)).collect();
                        (rows, ids.is_empty())
                    }
                    Item::Check(ids) => {
                        let ids: Vec<_> = ids.drain(..ids.len().min(ROWS)).collect();
                        let width = s.row_width();
                        let row = |&(n, id): &(usize, u32)| self.check_line(now, width, n, id);
                        (ids.iter().filter_map(row).collect(), ids.is_empty())
                    }
                    Item::Mail(r) => self.mail_piece(now, r, who)?,
                };
                if all && let Some(Item::Mail(r)) = s.items.pop_front() {
                    self.has_read(now, s, r.id);
                }
                let text = s.out(text);
                if text.is_empty() {
                    continue;
                }
                return Some(text);
            }
            if s.left || !matches!(s.step, Step::Command) {
                return None;
            }
            if let Some(command) = s.commands.pop_front() {
                let from = s.items.len();
                self.command(now, s, who, &command);
                s.space(from);
                continue;
            }
            if std::mem::take(&mut s.due) {
                s.block = false;
                let prompt = format!("\r\r({}) {} de {}>", s.place, s.call, self.config.call);
                let empty_line = usize::from(s.tail.min(2));
                return Some(s.out(prompt[empty_line..].into()));
            }
            return None;
        }
    }

    /// The next piece of a message, and whether it was the last one; None: its text has to be
    /// read first.
    fn mail_piece(&mut self, now: Clock, r: &mut Reading, who: u64) -> Option<(String, bool)> {
        let Some(head) = self.heads.get(&r.id).filter(|h| h.erased.is_none()) else {
            return Some((String::new(), true));
        };
        let Some(text) = &r.text else {
            if !std::mem::replace(&mut r.asked, true) {
                self.tasks.push(Task::Text { who, id: r.id, to: head.to.clone() });
            }
            return None;
        };
        if !std::mem::replace(&mut r.begun, true) {
            return Some((self.mail_head(now, head, r.full), false));
        }
        if r.offer == Offer::Made {
            return None;
        }
        let mut rest = &text[r.at.min(text.len())..];
        if r.offer == Offer::None
            && let Some((start, end)) = crate::binary::file_in(text)
            && r.at <= start
        {
            // the file waits until the visitor says that they take it; what is before it does not
            if r.at == start {
                r.offer = Offer::Made;
            }
            let up_to = if r.at < start { start } else { end };
            rest = &rest[..(up_to - r.at).min(PIECE)];
            r.at += rest.len();
            return Some((from_bytes(rest), false));
        }
        let piece = &rest[..rest.len().min(PIECE)];
        let all = piece.len() == rest.len();
        r.at += piece.len();
        let mut piece = from_bytes(piece);
        if all && text.last() != Some(&b'\r') {
            piece.push('\r');
        }
        Some((piece, all))
    }

    /// The head of a message, before its text.
    fn mail_head(&self, now: Clock, h: &Head, full: bool) -> String {
        let (number, date) = (self.number(h), mail::date(h.date, now.offset));
        let mut t = format!("\r{} > {} {number}   {date}   {} bytes\r", h.from, h.to, h.size);
        if full {
            let days = match self.life(h) {
                0 => "for ever".into(),
                d => format!("{d} days"),
            };
            let utc = mail::date(h.date, 0);
            t.push_str(&format!("Message {}, {utc} UTC, lives {days}\r", h.id));
            if let Some(read) = h.read {
                t.push_str(&format!("Read {}\r", mail::date(read, now.offset)));
            }
        }
        t + &format!("Title: {}\r\r", h.title)
    }

    /// A message has gone out to its end.
    fn has_read(&mut self, now: Clock, s: &mut Session, id: u32) {
        s.last = Some(id);
        let Some(h) = self.heads.get_mut(&id) else { return };
        if h.to == s.call && self.config.board(&h.to).is_none() && h.read.is_none() {
            h.read = Some(now.unix);
            self.tasks.push(Task::Change(vec![h.clone()]));
        }
    }
}
