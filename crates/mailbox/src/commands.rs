//! The commands of the mailbox, as DieBox has them: the first letters are enough, several stand
//! in a line with `;` between them.

use std::collections::VecDeque;

use airtext::Word;

use crate::mail::{self, Head, is_call};
use crate::session::{Draft, END, Item, Reading, Session, Step};
use crate::text::{clean, has};
use crate::{Clock, DAY, Mailbox, Task, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Bye,
    Check,
    Dir,
    Erase,
    Help,
    Info,
    Kill,
    Lifetime,
    List,
    Msg,
    Name,
    Quit,
    Read,
    Reply,
    Send,
    Sysop,
    Transfer,
    Users,
    Unerase,
    /// What the node says of itself.
    Version,
    /// Straight on into the convers of the node.
    Convers,
    /// The columns of the visitor's screen, kept by the node.
    Width,
    /// Their character set.
    Charset,
    /// Of mailboxes that forward messages.
    Elsewhere,
}

/// The words with what HELP says of each, in the order of its list. Behind a word the letters
/// that are enough for it, as DieBox has them. The words of the prompt of the node and of its
/// convers count only whole, for whoever has them in mind.
pub(crate) const WORDS: [Word<Command>; 31] = [
    Word::new("CHECK", 1, Command::Check, "CHECK [range] [< text]       what is new\r"),
    Word::new(
        "LIST",
        1,
        Command::List,
        "LIST [board] [range]         the messages of a board, also with < text\r",
    ),
    Word::new("READ", 1, Command::Read, "READ [board] [range]         read them\r"),
    Word::new("SEND", 1, Command::Send, "SEND call|board [title]      write one\r"),
    Word::new(
        "REPLY",
        3,
        Command::Reply,
        "REPLY [board number]         answer the one read last, or this one\r",
    ),
    Word::new(
        "ERASE",
        1,
        Command::Erase,
        "ERASE [board] [range]        erase what is from or to you\r",
    ),
    Word::new(
        "UNERASE",
        2,
        Command::Unerase,
        "UNERASE                      bring back what you have erased\r",
    ),
    Word::new("DIR", 1, Command::Dir, "DIR [INFO|ALL]               the boards\r"),
    Word::new("NAME", 1, Command::Name, "NAME [name]                  your name\r"),
    Word::new("TRANSFER", 1, Command::Transfer, "TRANSFER board number > board  move a message\r"),
    Word::new(
        "USERS",
        1,
        Command::Users,
        "USERS [call|*]               who is here; *: at the whole node\r",
    ),
    Word::new("WHO", 3, Command::Users, ""),
    Word::new(
        "MSG",
        1,
        Command::Msg,
        "MSG call text                a line to somebody who is here now\r",
    ),
    Word::new("TALK", 4, Command::Msg, ""),
    Word::new("INFO", 1, Command::Info, "INFO                         about this mailbox\r"),
    Word::new(
        "VERSION",
        7,
        Command::Version,
        "VERSION                      the version of the node\r",
    ),
    Word::new(
        "WIDTH",
        5,
        Command::Width,
        "WIDTH [n], CHARSET [name]    your screen, for the convers as well\r",
    ),
    Word::new("CHARSET", 7, Command::Charset, ""),
    Word::new(
        "CONVERS",
        7,
        Command::Convers,
        "CONVERS [channel]            leave for the convers of the node\r",
    ),
    Word::new("QUIT", 1, Command::Quit, "QUIT                         leave, all is seen\r"),
    Word::new("EXIT", 4, Command::Quit, ""),
    Word::new(
        "BYE",
        1,
        Command::Bye,
        "BYE                          leave, what is new stays new\r",
    ),
    Word::new("HELP", 1, Command::Help, "HELP command                 more about a command\r"),
    Word::new(
        "SYSOP",
        2,
        Command::Sysop,
        "SYSOP                        for the sysop: KILL, SETLIFETIME\r",
    ),
    Word::new("PRIV", 1, Command::Sysop, ""),
    Word::new("KILL", 1, Command::Kill, ""),
    Word::new("SETLIFETIME", 3, Command::Lifetime, ""),
    // (of mailboxes that forward messages)
    Word::new("MYBBS", 2, Command::Elsewhere, ""),
    Word::new("FORWARD", 1, Command::Elsewhere, ""),
    Word::new("FIND", 2, Command::Elsewhere, ""),
    Word::new("TELL", 2, Command::Elsewhere, ""),
];

/// The commands the answer to an empty line names.
const MAIN: [&str; 10] =
    ["HELP", "CHECK", "LIST", "READ", "SEND", "ERASE", "DIR", "NAME", "USERS", "QUIT"];

/// The answer to an empty line: "(H)elp (C)heck ...", in brackets the letters that are enough.
fn main_commands() -> String {
    let shown = MAIN.map(|word| {
        let n = crate::help::enough(word).unwrap_or(word.len());
        format!("({}){}", &word[..n], word[n..].to_ascii_lowercase())
    });
    shown.join(" ") + "\r"
}
/// The lines of CHECK at most.
const MOST: usize = 50;
/// Characters of a name at most.
const MAX_NAME: usize = 20;
/// Shorter words CHECK looks for among the senders only.
const SHORT: usize = 3;
/// Stands for who has erased a message that is somewhere else now.
const TRANSFERRED: &str = "-";

impl Command {
    /// The command `word` stands for, shortened or not. "?" is HELP; a slash before it, as in
    /// the convers, means nothing.
    pub fn find(word: &str) -> Option<Command> {
        let word = word.strip_prefix('/').unwrap_or(word).to_ascii_uppercase();
        if word == "?" {
            return Some(Command::Help);
        }
        airtext::find(&WORDS, &word).map(|w| w.command)
    }

    /// Whether what follows it is text, in which a `;` means nothing.
    fn takes_text(self) -> bool {
        matches!(self, Command::Send | Command::Name | Command::Msg)
    }

    /// Whether the current board stays.
    fn keeps_place(self) -> bool {
        use Command::*;
        matches!(
            self,
            List | Read
                | Erase
                | Reply
                | Unerase
                | Help
                | Transfer
                | Lifetime
                | Msg
                | Sysop
                | Version
        )
    }
}

/// Numbers from one up to another one, both meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Range {
    pub from: usize,
    pub to: usize,
}

impl Range {
    const ALL: Range = Range { from: 1, to: usize::MAX };

    /// `7`, `3-9`, `20-`, `-5`; `last`: a number alone means all up to it, as with CHECK.
    pub fn parse(word: &str, last: bool) -> Option<Range> {
        let number = |s: &str| s.parse::<usize>().ok().filter(|_| !s.starts_with('+'));
        let (from, to) = match word.split_once('-') {
            None if last => (1, number(word)?),
            None => (number(word)?, number(word)?),
            Some(("", to)) => (1, number(to)?),
            Some((from, "")) => (number(from)?, usize::MAX),
            Some((from, to)) => (number(from)?, number(to)?),
        };
        Some(Range { from, to })
    }

    fn has(self, n: usize) -> bool {
        (self.from..=self.to).contains(&n)
    }
}

/// What LIST, READ and ERASE are to work on.
struct Choice {
    place: String,
    range: Option<Range>,
    /// READ with the whole head.
    full: bool,
    /// READ from this byte on.
    at: usize,
}

/// "1 message", "2 messages".
pub(crate) fn messages(n: usize) -> String {
    format!("{n} message{}", if n == 1 { "" } else { "s" })
}

/// "1 new message", "2 new messages".
fn new_messages(n: usize) -> String {
    format!("{n} new message{}", if n == 1 { "" } else { "s" })
}

impl Mailbox {
    pub(crate) fn greet(&mut self, now: Clock, s: &mut Session) {
        let user = self.users.entry(s.call.clone()).or_default();
        user.logins = user.logins.saturating_add(1);
        let User { name, last, seen, logins } = user.clone();
        user.last = now.unix;
        s.top = self.heads.keys().next_back().copied().unwrap_or(0);
        // (Paxon knows a mailbox by this line)
        s.say(&format!("{} Mailbox  Logins: {logins}\r", self.config.call));
        s.say(&match (logins, name.is_empty()) {
            (1, _) => "Hello, you are new here: N sets your name, H is help.\r".into(),
            (_, true) => format!("Hello, last login {}\r", mail::date(last, now.offset)),
            (_, false) => format!("Hello {name}, last login {}\r", mail::date(last, now.offset)),
        });
        let greeting = self.config.greeting.clone();
        s.say(&greeting);
        if !greeting.is_empty() && !greeting.ends_with('\r') {
            s.say("\r");
        }
        // for the visitor: what they have not read, as the node counts it; on boards: what has
        // come since they looked last
        let new = self.seen_by(s).filter(|h| h.id > seen && h.from != s.call && h.to != s.call);
        let (own, others) = (self.unread(&s.call), new.count());
        s.say(&match (own, others) {
            (0, 0) => "Nothing new.\r".into(),
            (0, others) => format!("{}\r", new_messages(others)),
            (own, 0) => format!("{} for you\r", new_messages(own)),
            (own, others) => format!("{} for you, {others} on boards\r", new_messages(own)),
        });
        self.keep_users();
    }

    /// The messages the visitor may know of, the newest first.
    fn seen_by<'a>(&'a self, s: &'a Session) -> impl Iterator<Item = &'a Head> {
        self.heads.values().rev().filter(|h| self.is_visible(s, h))
    }

    /// A line at the prompt.
    pub(crate) fn line(&mut self, s: &mut Session, line: &str) {
        s.due = true;
        if line.trim().is_empty() {
            return s.say(&main_commands());
        }
        // (programs that send a file say so also behind it)
        if line.trim().eq_ignore_ascii_case(END) || line.trim() == "\u{1A}" {
            return;
        }
        let mut rest = line;
        while !rest.trim().is_empty() {
            let word = rest.trim_start().split([' ', ';']).next().unwrap_or_default();
            let whole = Command::find(word).is_some_and(Command::takes_text);
            let (command, more) = match rest.split_once(';') {
                Some(parts) if !whole => parts,
                _ => (rest, ""),
            };
            if !command.trim().is_empty() {
                s.commands.push_back(command.trim().into());
            }
            rest = more;
        }
    }

    pub(crate) fn command(&mut self, now: Clock, s: &mut Session, who: u64, line: &str) {
        let (word, args) = line.split_once(' ').unwrap_or((line, ""));
        // "R12", "L5-9", "E3": the number may follow the letters at once
        let glued = word.find(|c: char| c.is_ascii_digit() || c == '-').filter(|i| *i > 0);
        let numbered =
            |c| matches!(c, Command::Read | Command::List | Command::Erase | Command::Check);
        let glued = glued.filter(|i| {
            Command::find(word).is_none() && Command::find(&word[..*i]).is_some_and(numbered)
        });
        let (word, args) = match glued {
            Some(i) => (&word[..i], format!("{} {args}", &word[i..])),
            None => (word, args.to_string()),
        };
        let args = args.trim();
        let Some(command) = Command::find(word) else {
            return s.say(&airtext::unknown(&word.to_ascii_uppercase(), "H"));
        };
        if !command.keeps_place() {
            s.place.clear();
        }
        match command {
            Command::Quit => {
                // what has come since they looked last stays new
                if let Some(u) = self.users.get_mut(&s.call) {
                    u.seen = u.seen.max(s.top);
                }
                self.keep_users();
                s.close(&format!("73 de {}\r", self.config.call));
            }
            Command::Bye => {
                s.close(&format!("73 de {}, what is new stays new.\r", self.config.call));
            }
            Command::Convers => {
                if let Some(u) = self.users.get_mut(&s.call) {
                    u.seen = u.seen.max(s.top);
                }
                self.keep_users();
                s.close(&format!("73 de {}\r", self.config.call));
                s.next = Some(format!("CONVERS {args}"));
            }
            Command::Version => s.ask("VERSION".into()),
            Command::Width => s.ask(format!("WIDTH {args}")),
            Command::Charset => s.ask(format!("CHARSET {args}")),
            Command::Users if args == "*" => s.ask("USERS".into()),
            Command::Check => self.check(s, args),
            Command::Dir => self.dir(s, args),
            Command::Help => s.say(&crate::help::text(args)),
            Command::Info => match self.config.info.is_empty() {
                true => s.say("*** no information\r"),
                false => {
                    let end = if self.config.info.ends_with('\r') { "" } else { "\r" };
                    s.say(&format!("{}{end}", self.config.info));
                }
            },
            Command::Kill => self.kill(now, s, args),
            Command::Lifetime => self.set_lifetime(s, args),
            Command::List => self.list(s, who, args),
            Command::Msg => {
                if args.split_once(' ').is_none_or(|(_, text)| text.trim().is_empty()) {
                    return s.say(&airtext::usage("MSG call text"));
                }
                s.ask(format!("MSG {args}"));
            }
            Command::Sysop => {
                s.step = Step::Login;
                s.due = false;
            }
            Command::Transfer => self.transfer(s, args),
            Command::Read => self.read(s, args),
            Command::Erase => self.erase(now, s, args),
            Command::Unerase => self.unerase(s),
            Command::Name => self.name(s, args),
            Command::Reply => self.reply(now, s, args),
            Command::Send => self.send(now, s, args),
            Command::Users => self.who(now, s, args),
            Command::Elsewhere => {
                s.say("*** this is a local mailbox: messages stay here, S sends one\r");
            }
        }
    }

    /// The board or callsign `word` names; Err: what to say.
    fn place(&self, s: &Session, word: &str) -> Result<String, String> {
        let word = word.to_ascii_uppercase();
        let word = word.split('@').next().unwrap_or_default();
        if self.config.board(word).is_some() {
            return Ok(word.into());
        }
        let call = paxtypes::Callsign::parse(word).map(|c| c.base().to_string());
        match call.filter(|c| is_call(c) || *c == s.call) {
            Some(c) => Ok(c),
            None => Err(format!("*** no such board {}, D shows them\r", clean(word, 20))),
        }
    }

    /// `[board] [range] [+] [&byte]`: the words in any order, without a board the current one,
    /// without one the visitor's own callsign. The board becomes the current one.
    fn choice(&self, s: &mut Session, args: &str) -> Result<Choice, String> {
        let (mut place, mut range, mut full, mut at) = (None, None, false, 0);
        let mut words = args.split_whitespace();
        while let Some(word) = words.next() {
            if word == "+" {
                full = true;
            } else if let Some(byte) = word.strip_prefix(['&', '$']) {
                let byte = if byte.is_empty() { words.next().unwrap_or_default() } else { byte };
                at = byte.parse().map_err(|_| "*** & and the number of the first byte\r")?;
            } else if let Some(r) = Range::parse(word, false).filter(|_| range.is_none()) {
                range = Some(r);
            } else if place.is_none() {
                place = Some(self.place(s, word)?);
            } else {
                return Err(format!("*** one word too many: {}\r", clean(word, 20)));
            }
        }
        let own = || if s.place.is_empty() { s.call.clone() } else { s.place.clone() };
        let place = place.unwrap_or_else(own);
        s.place.clone_from(&place);
        Ok(Choice { place, range, full, at })
    }

    /// The messages of a choice the visitor may know of, with their numbers.
    fn chosen(&self, s: &Session, c: &Choice) -> Vec<&Head> {
        let range = c.range.unwrap_or(Range::ALL);
        let ids = self.places.get(&c.place).into_iter().flatten().zip(1..);
        let heads = ids.filter(|(_, n)| range.has(*n)).filter_map(|(id, _)| self.heads.get(id));
        heads.filter(|h| self.is_visible(s, h)).collect()
    }

    /// `[board] [range] [[+] < text]`: with `+` the text is looked for in the messages
    /// themselves, else as with CHECK.
    fn list(&mut self, s: &mut Session, who: u64, args: &str) {
        let (what, part) = match args.split_once('<') {
            Some((what, part)) => (what, Some(part.trim())),
            None => (args, None),
        };
        if part == Some("") {
            return s.say(&airtext::usage("LIST [board] [range] [+] < text"));
        }
        let c = match self.choice(s, what) {
            Ok(c) => c,
            Err(text) => return s.say(&text),
        };
        let mut heads = self.chosen(s, &c);
        if heads.is_empty() {
            return s.say(&none(&c));
        }
        if let Some(part) = part.filter(|_| c.full) {
            let among = heads.iter().map(|h| (h.id, h.to.clone())).collect();
            self.tasks.push(Task::Search { who, among, part: part.into() });
            s.step = Step::Searching(args.into());
            s.due = false;
            return;
        }
        heads.retain(|h| part.is_none_or(|p| fits(h, p)));
        let ids: Vec<u32> = heads.iter().map(|h| h.id).collect();
        list_of(s, &c.place, ids);
    }

    /// The texts have been looked through.
    pub(crate) fn found(&self, s: &mut Session, ids: &[u32]) {
        if !matches!(s.step, Step::Searching(_)) {
            return;
        }
        s.step = Step::Command;
        s.due = true;
        let seen = |id: &&u32| self.heads.get(id).is_some_and(|h| self.is_visible(s, h));
        let ids: Vec<u32> = ids.iter().filter(seen).copied().collect();
        list_of(s, &s.place.clone(), ids);
    }

    pub(crate) fn list_line(&self, now: Clock, width: usize, id: u32) -> Option<String> {
        let h = self.heads.get(&id)?;
        let (n, date) = (self.number(h), mail::date(h.date, now.offset));
        let line = format!("{n:>3} {:<6} {date} {:>6}  {}", h.from, h.size, h.title);
        Some(airtext::row_at(&line, width))
    }

    fn read(&self, s: &mut Session, args: &str) {
        let c = match self.choice(s, args) {
            Ok(c) => c,
            Err(text) => return s.say(&text),
        };
        let ids: Vec<u32> = self.chosen(s, &c).iter().map(|h| h.id).collect();
        if ids.is_empty() {
            return s.say(&none(&c));
        }
        let mut at = c.at;
        for id in ids {
            let at = std::mem::take(&mut at);
            s.items.push_back(Item::Mail(Reading { id, full: c.full, at, ..Reading::default() }));
        }
    }

    /// `[board] number > board|call`: for those who may erase the message, which gets a new
    /// number there: those of the others stay.
    fn transfer(&mut self, s: &mut Session, args: &str) {
        const HOW: &str = "TRANSFER [board] number > board|call";
        let Some((what, to)) = args.split_once('>') else {
            return s.say(&airtext::usage(HOW));
        };
        let c = match self.choice(s, what) {
            Ok(c) if c.range.is_some_and(|r| r.from == r.to) => c,
            Ok(_) => return s.say(&airtext::usage(HOW)),
            Err(text) => return s.say(&text),
        };
        let to = match self.place(s, to.trim()) {
            Ok(to) => to,
            Err(text) => return s.say(&text),
        };
        let Some(head) = self.chosen(s, &c).first().map(|h| Head::clone(h)) else {
            return s.say(&none(&c));
        };
        let board = self.config.board(&to);
        let refused = if !s.has(&head) && !s.sysop {
            Some("*** it is neither from nor to you\r".into())
        } else if head.to == to {
            Some(format!("*** it is there already: {to}\r"))
        } else if board.is_none() && !is_call(&to) {
            Some(format!("*** no message can go to {to}\r"))
        } else if board.is_some() && self.config.board(&head.to).is_none() && is_call(&head.to) {
            Some("*** a personal message does not go to a board\r".into())
        } else if board.is_some_and(|b| b.locked) && !s.sysop {
            Some(format!("*** only the sysop writes to {to}\r"))
        } else {
            None
        };
        if let Some(text) = refused {
            return s.say(&text);
        }
        let of = head.id;
        s.due = false;
        self.copy(s, Head { to, read: None, erased: None, ..head }, of);
    }

    /// The copy `id` of the message `of` has been written, or not.
    pub(crate) fn moved(&mut self, s: &mut Session, id: u32, of: u32, stored: bool) {
        let Some(h) = self.heads.get(&id).filter(|_| stored) else {
            return s.say("*** the message could not be stored\r");
        };
        let (to, number, date) = (h.to.clone(), self.number(h), h.date);
        // (nobody has erased it: it does not come back with UNERASE)
        self.change(&[of], |h| h.erased = Some((date, TRANSFERRED.into())));
        s.say(&format!("Message is {to} {number} now.\r"));
    }

    /// `[board] range #days`, 0: for ever.
    fn set_lifetime(&mut self, s: &mut Session, args: &str) {
        if !s.sysop {
            return s.say("*** sysop only\r");
        }
        let how = airtext::usage("SETLIFETIME [board] range #days");
        let Some((what, days)) = args.split_once('#') else { return s.say(&how) };
        let days = days.trim().parse::<u32>().ok().filter(|d| *d <= mail::MAX_DAYS);
        let Some(days) = days else { return s.say(&how) };
        let c = match self.choice(s, what) {
            Ok(c) if c.range.is_some() => c,
            Ok(_) => return s.say(&how),
            Err(text) => return s.say(&text),
        };
        let ids: Vec<u32> = self.chosen(s, &c).iter().map(|h| h.id).collect();
        if ids.is_empty() {
            return s.say(&none(&c));
        }
        self.change(&ids, |h| (h.days, h.fixed) = (Some(days), true));
        let days = if days == 0 { "for ever".into() } else { format!("{days} days") };
        let live = if ids.len() == 1 { "lives" } else { "live" };
        s.say(&format!("{} {live} {days}.\r", messages(ids.len())));
    }

    /// A station goes, with all messages from and to it.
    fn kill(&mut self, now: Clock, s: &mut Session, args: &str) {
        if !s.sysop {
            return s.say("*** sysop only\r");
        }
        let call = paxtypes::Callsign::parse(args).map(|c| c.base().to_string());
        let Some(call) = call.filter(|_| !args.is_empty()) else {
            return s.say(&airtext::usage("KILL call"));
        };
        let of = |h: &&Head| h.erased.is_none() && (h.from == call || h.to == call);
        let ids: Vec<u32> = self.heads.values().filter(of).map(|h| h.id).collect();
        let known = self.users.remove(&call).is_some();
        if !known && ids.is_empty() {
            return s.say(&format!("*** {call} has not been here\r"));
        }
        let erased = Some((now.unix, s.call.clone()));
        self.change(&ids, |h| h.erased.clone_from(&erased));
        self.keep_users();
        s.say(&format!("{call} is gone, {} erased.\r", messages(ids.len())));
    }

    fn erase(&mut self, now: Clock, s: &mut Session, args: &str) {
        let c = match self.choice(s, args) {
            Ok(c) => c,
            Err(text) => return s.say(&text),
        };
        // (the sysop names the numbers of what is not their own)
        let may = |h: &&Head| s.has(h) || s.sysop && c.range.is_some();
        let ids: Vec<u32> = self.chosen(s, &c).into_iter().filter(may).map(|h| h.id).collect();
        if ids.is_empty() {
            return s.say("*** nothing there that is from or to you\r");
        }
        let erased = Some((now.unix, s.call.clone()));
        self.change(&ids, |h| h.erased.clone_from(&erased));
        let them = if ids.len() == 1 { "it" } else { "them" };
        s.say(&format!("{} erased, UN brings {them} back.\r", messages(ids.len())));
    }

    fn unerase(&mut self, s: &mut Session) {
        let mine = |h: &&Head| h.erased.as_ref().is_some_and(|(_, by)| *by == s.call);
        let ids: Vec<u32> = self.heads.values().filter(mine).map(|h| h.id).collect();
        if ids.is_empty() {
            return s.say("*** you have erased nothing that could come back\r");
        }
        self.change(&ids, |h| h.erased = None);
        s.say(&format!("{} back again.\r", messages(ids.len())));
    }

    pub(crate) fn change(&mut self, ids: &[u32], f: impl Fn(&mut Head)) {
        let mut changed = Vec::new();
        for id in ids {
            if let Some(h) = self.heads.get_mut(id) {
                f(h);
                changed.push(h.clone());
            }
        }
        self.tasks.push(Task::Change(changed));
    }

    /// `[range] [< text]`, counted from the newest message.
    fn check(&mut self, s: &mut Session, args: &str) {
        let (range, part) = match args.split_once('<') {
            Some((range, part)) => (range.trim(), Some(part.trim())),
            None => (args, None),
        };
        let range = match range {
            "" => None,
            r => match Range::parse(r, true) {
                Some(r) => Some(r),
                None => return s.say(&airtext::usage("CHECK [range] [< text]")),
            },
        };
        let seen = self.users.get(&s.call).map_or(0, |u| u.seen);
        let all = (1..).zip(self.seen_by(s));
        let fitting = all
            .filter(|(_, h)| part.is_none_or(|p| fits(h, p)))
            .map(|(n, h)| (n, h.id, h.from != s.call));
        // (one more than there is room for)
        let mut rows: VecDeque<(usize, u32)> = match (range, part) {
            (None, None) => {
                let all: Vec<_> = fitting.collect();
                let new = all.iter().filter(|(_, id, other)| *id > seen && *other);
                let new: VecDeque<_> = new.take(MOST + 1).map(|&(n, id, _)| (n, id)).collect();
                match new.is_empty() {
                    true => all.first().map(|&(n, id, _)| (n, id)).into_iter().collect(),
                    false => new,
                }
            }
            (range, _) => {
                let range = range.unwrap_or(Range::ALL);
                let rows = fitting.filter(|(n, ..)| range.has(*n)).take(MOST + 1);
                rows.map(|(n, id, _)| (n, id)).collect()
            }
        };
        if (range, part) == (None, None) {
            s.top = self.heads.keys().next_back().copied().unwrap_or(0);
        }
        if rows.is_empty() {
            return s.say("*** no messages\r");
        }
        let next = if rows.len() > MOST { rows.pop_back() } else { None };
        s.say("    #  Call   File    Nr. Date     @MBX   Bytes #LT Title\r");
        s.items.push_back(Item::Check(rows));
        if let Some((n, _)) = next {
            let part = part.map(|p| format!(" < {}", clean(p, 40))).unwrap_or_default();
            s.say(&format!("More with C {n}-{part}\r"));
        }
    }

    pub(crate) fn check_line(&self, now: Clock, width: usize, n: usize, id: u32) -> Option<String> {
        let h = self.heads.get(&id)?;
        let number = self.number(h).to_string();
        // (a point at least between the board and the number)
        let points = 9usize.saturating_sub(h.to.len() + number.len()).max(1);
        let date = mail::date(h.date, now.offset);
        let day = date.split(' ').next().unwrap_or_default();
        let file = format!("{}{}{number}", h.to, ".".repeat(points));
        let (from, call, life) = (&h.from, &self.config.call, self.life(h));
        let title = &h.title;
        let line =
            format!("{n:>5}  {from:<6} > {file} {day} {call:<6} {:>5} {life:03} {title}", h.size);
        Some(airtext::row_at(&line, width))
    }

    fn dir(&self, s: &mut Session, args: &str) {
        let what = args.to_ascii_uppercase();
        let is = |word: &str| !what.is_empty() && word.starts_with(&what);
        if is("USERS") {
            if !s.sysop {
                return s.say("*** sysop only\r");
            }
            let users =
                self.users.iter().map(|(c, u)| format!("{c:<6} {:>5}  {}\r", u.logins, u.name));
            let users: String = users.collect();
            return s.say(&format!("Call  Logins  Name\r{users}"));
        }
        if self.config.boards.is_empty() {
            return s.say("*** no boards, only messages to a callsign\r");
        }
        let count = |name: &str| {
            let ids = self.places.get(name).into_iter().flatten();
            ids.filter(|id| self.heads.get(id).is_some_and(|h| h.erased.is_none())).count()
        };
        let mut text = String::from(match () {
            () if what.is_empty() => "Boards with the days a message lives there, 0: for ever\r",
            () if is("INFO") => "Board    Days  About\r",
            () if is("ALL") => "Board    Days  Messages\r",
            () => return s.say(&airtext::usage("DIR [INFO|ALL|USERS]")),
        });
        for (i, b) in self.config.boards.iter().enumerate() {
            if what.is_empty() {
                text.push_str(&format!("{:<8} {:>4}", b.name, b.days));
                let last = i + 1 == self.config.boards.len();
                text.push_str(if i % 5 == 4 || last { "\r" } else { "  " });
            } else if is("INFO") {
                let locked = if b.locked { " (written by the sysop)" } else { "" };
                text.push_str(&format!("{:<8} {:>4}  {}{locked}\r", b.name, b.days, b.about));
            } else {
                text.push_str(&format!("{:<8} {:>4}  {:>8}\r", b.name, b.days, count(&b.name)));
            }
        }
        s.say(&text);
    }

    fn name(&mut self, s: &mut Session, args: &str) {
        let name = clean(args, MAX_NAME);
        let Some(u) = self.users.get_mut(&s.call) else { return };
        if !name.is_empty() {
            u.name = name;
            s.say(&format!("Hello {}.\r", u.name));
            return self.keep_users();
        }
        s.say(&match u.name.as_str() {
            "" => airtext::usage("NAME name"),
            name => format!("Your name here is {name}.\r"),
        });
    }

    fn who(&self, now: Clock, s: &mut Session, args: &str) {
        let line = |call: &str| {
            let u = self.users.get(call)?;
            let last = mail::date(u.last, now.offset);
            Some(format!("{call:<6} {last}  {:>6}  {}\r", u.logins, u.name))
        };
        let mut text = String::from("Call   Last login      Logins  Name\r");
        if args.is_empty() {
            // (the visitor who asks is not among them now)
            let others = self.sessions.values().map(|o| o.call.as_str());
            let mut calls: Vec<&str> = others.chain([s.call.as_str()]).collect();
            calls.sort_unstable();
            calls.dedup();
            text.extend(calls.into_iter().filter_map(line));
            return s.say(&text);
        }
        let call = paxtypes::Callsign::parse(args).map(|c| c.base().to_string());
        match call.and_then(|c| line(&c)) {
            Some(user) => s.say(&(text + &user)),
            None => s.say(&format!("*** {} has not been here\r", clean(args, 20))),
        }
    }

    /// `call|board [@ mailbox] [#days] [title]`.
    fn send(&mut self, now: Clock, s: &mut Session, args: &str) {
        let (to, rest) = args.split_once(' ').unwrap_or((args, ""));
        let mut rest = rest.trim_start();
        let (to, mut at) = to.split_once('@').map_or((to, None), |(to, at)| (to, Some(at)));
        if let Some(r) = rest.strip_prefix('@').filter(|_| at.is_none()) {
            let r = r.trim_start();
            let (a, r) = r.split_once(' ').unwrap_or((r, ""));
            (at, rest) = (Some(a), r.trim_start());
        }
        if to.is_empty() {
            return s.say(&airtext::usage("SEND call|board [#days] [title]"));
        }
        let base = |c: &str| c.split(['-', '.']).next().unwrap_or_default().to_ascii_uppercase();
        if let Some(at) = at.filter(|at| base(at) != base(&self.config.call)) {
            let at = clean(at, 20);
            return s
                .say(&format!("*** a local mailbox: nothing goes on to {at}, nothing stored\r"));
        }
        let mut days = None;
        if let Some(r) = rest.strip_prefix('#') {
            let (d, r) = r.split_once(' ').unwrap_or((r, ""));
            days = d.parse::<u32>().ok().filter(|d| (1..=9999).contains(d));
            if days.is_none() {
                return s.say("*** # and the days it is to live\r");
            }
            rest = r.trim_start();
        }
        let to = match self.place(s, to) {
            Ok(to) => to,
            Err(text) => return s.say(&text),
        };
        if self.config.board(&to).is_none() && !is_call(&to) {
            return s.say(&format!("*** no message can go to {to}\r"));
        }
        let title = clean(rest, mail::MAX_TITLE);
        self.begin(now, s, Draft { to, days, title, ..Draft::default() });
    }

    /// `[board] [number]`: answers the sender of the message, without one that read last.
    fn reply(&mut self, now: Clock, s: &mut Session, args: &str) {
        let id = if args.is_empty() {
            s.last
        } else {
            match self.choice(s, args) {
                Ok(c) if c.range.is_some_and(|r| r.from == r.to) => {
                    self.chosen(s, &c).first().map(|h| h.id)
                }
                Ok(_) => return s.say(&airtext::usage("REPLY [board number]")),
                Err(text) => return s.say(&text),
            }
        };
        let head = id.and_then(|id| self.heads.get(&id)).filter(|h| self.is_visible(s, h));
        let Some(h) = head else { return s.say("*** no message to answer\r") };
        if !is_call(&h.from) {
            let text = format!("*** no message can go to {}\r", h.from);
            return s.say(&text);
        }
        let again = h.title.get(..3).is_some_and(|t| t.eq_ignore_ascii_case("RE:"));
        let title = if again { h.title.clone() } else { format!("RE: {}", h.title) };
        let draft =
            Draft { to: h.from.clone(), title: clean(&title, mail::MAX_TITLE), ..Draft::default() };
        s.say(&format!("To {}: {}\r", draft.to, draft.title));
        self.begin(now, s, draft);
    }

    /// The visitor may write the message, or is told why not.
    fn begin(&mut self, now: Clock, s: &mut Session, draft: Draft) {
        let c = &self.config;
        if c.board(&draft.to).is_some_and(|b| b.locked) && !s.sysop {
            return s.say(&format!("*** only the sysop writes to {}\r", draft.to));
        }
        let today = |h: &&Head| h.from == s.call && h.date > now.unix - DAY;
        if c.max_day > 0 && !s.sysop && self.heads.values().filter(today).count() >= c.max_day {
            return s.say(&format!("*** no more than {} in 24 hours\r", messages(c.max_day)));
        }
        if c.max_total > 0 && self.bytes() >= c.max_total {
            return s.say("*** the mailbox is full\r");
        }
        if draft.title.is_empty() {
            s.say("Title:\r");
            s.step = Step::Title(draft);
            s.due = false;
        } else {
            s.write(draft);
        }
    }
}

impl Session {
    /// The text of the message follows.
    pub(crate) fn write(&mut self, draft: Draft) {
        self.say("Text, end it with Ctrl-Z or ***END:\r");
        self.step = Step::Text(draft);
        self.due = false;
    }
}

/// Whether CHECK and LIST with `< part` show the message.
fn fits(h: &Head, part: &str) -> bool {
    let all = part.len() >= SHORT;
    has(&h.from, part) || all && (has(&h.to, part) || has(&h.title, part))
}

/// The answer to LIST with these messages.
fn list_of(s: &mut Session, place: &str, ids: Vec<u32>) {
    if ids.is_empty() {
        return s.say(&format!("*** no such message for {place}\r"));
    }
    // (Paxon takes the last word of the line for the board, or of the one before unless it is
    // empty)
    s.say(&format!("\rMessages for {place}\r"));
    s.say(" Nr Call   Date     Time   Bytes  Title\r");
    s.items.push_back(Item::List(ids.into()));
}

fn none(c: &Choice) -> String {
    match c.range {
        Some(_) => format!("*** no such message for {}\r", c.place),
        None => format!("*** no messages for {}\r", c.place),
    }
}
