//! The users of this server: what they type and what they read. Their commands are those of
//! ppconvers and may be shortened; on the air they are English.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use airtext::Word;

use crate::text::{Charset, MESSAGE_INDENT, cut, wrapped};
use crate::{
    Action, Clock, Convers, End, FLAGS, LinkId, MAX_CHANNEL, MAX_MESSAGE, MAX_NAME, MAX_TEXT,
    Member, Role, SERVER, User, is_name, same,
};

const WIDTH: usize = 80;
pub(crate) const MAX_WIDTH: usize = 255;
/// Stations on the lists of a user (ignored, watched) at most.
const MAX_LISTED: usize = 50;
/// Channels a user is on at most.
const MAX_JOINED: usize = 20;

/// What a user has set, kept for the next visit.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Kept {
    pub personal: String,
    pub width: usize,
    pub charset: Charset,
    /// Shows who comes and goes.
    pub verbose: bool,
    /// The last visit (s since 1970).
    #[serde(default)]
    pub seen: i64,
}

impl Default for Kept {
    fn default() -> Kept {
        let (personal, charset) = (String::new(), Charset::default());
        Kept { personal, width: WIDTH, charset, verbose: true, seen: 0 }
    }
}

impl Kept {
    /// Whether the same is set, whenever that was.
    pub fn sets_as(&self, other: &Kept) -> bool {
        *self == Kept { seen: self.seen, ..other.clone() }
    }
}

/// The state of a user besides what the net knows.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Terminal {
    pub current: i32,
    pub set: Kept,
    /// The private channel the user has been invited to.
    invited: Option<i32>,
    /// Everything goes to this user.
    query: Option<String>,
    ignored: Vec<String>,
    watched: Vec<String>,
    /// When the user has written last (ms).
    spoke: u64,
    /// The words for the others when leaving.
    farewell: String,
    /// The ends of line at the end of what the user has got, two at most.
    #[serde(default)]
    tail: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Help,
    Away,
    Me,
    All,
    Beep,
    Quit,
    Channel,
    Charset,
    Links,
    Hosts,
    Filter,
    Invite,
    Leave,
    List,
    Msg,
    Mode,
    Personal,
    Notify,
    Online,
    Query,
    Real,
    SysInfo,
    Topic,
    Time,
    Uptime,
    Verbose,
    Version,
    Who,
    Whois,
    Width,
}

/// The words with what `/help` says of each, in the order of its list: no line longer than 78
/// characters, the explanations in column 30. Behind a word the letters that are enough for it.
const WORDS: [Word<Command>; 43] = [
    Word::new(
        "channel",
        1,
        Command::Channel,
        "/channel [n]                 join channel n or make it the current one\r",
    ),
    Word::new("join", 1, Command::Channel, ""),
    Word::new("leave", 2, Command::Leave, "/leave [n]                   leave a channel\r"),
    Word::new(
        "msg",
        1,
        Command::Msg,
        "/msg user text               a private message; /msg #n text: to channel n\r",
    ),
    Word::new("send", 1, Command::Msg, ""),
    // ("/w" is WHO)
    Word::new("write", 2, Command::Msg, ""),
    Word::new(
        "query",
        3,
        Command::Query,
        "/query [user]                everything goes to this user; without: no more\r",
    ),
    Word::new("me", 2, Command::Me, "/me text                     says what you do\r"),
    Word::new("action", 2, Command::Me, ""),
    Word::new("all", 2, Command::All, "/all text                    to all channels you are on\r"),
    Word::new(
        "invite",
        1,
        Command::Invite,
        "/invite user [n]             invite somebody to a channel\r",
    ),
    Word::new(
        "who",
        1,
        Command::Who,
        "/who [*|n|a|@host|user]      who is there: channel, long, away, host\r",
    ),
    Word::new("users", 1, Command::Who, ""),
    Word::new(
        "list",
        3,
        Command::List,
        "/list                        channels with topics and users\r",
    ),
    Word::new(
        "online",
        1,
        Command::Online,
        "/online                      all users in one line each\r",
    ),
    Word::new("realnames", 1, Command::Real, ""),
    Word::new("whois", 4, Command::Whois, "/whois user                  about a user\r"),
    Word::new(
        "topic",
        1,
        Command::Topic,
        "/topic [#n] [text]           show or set the topic; @ removes it\r",
    ),
    Word::new(
        "mode",
        2,
        Command::Mode,
        "\
/mode [n] +-flags            s secret, p private, t topic by operators only,\r\
\x20                            i invisible, m moderated, l local\r\
/mode [n] o user             makes somebody an operator\r",
    ),
    Word::new(
        "personal",
        1,
        Command::Personal,
        "/personal [text]             your name and town; @ removes it\r",
    ),
    Word::new("note", 4, Command::Personal, ""),
    Word::new(
        "away",
        1,
        Command::Away,
        "/away [text]                 you are away; without: back again\r",
    ),
    Word::new(
        "notify",
        1,
        Command::Notify,
        "/notify [+-user]             tells you when somebody signs on\r",
    ),
    Word::new(
        "filter",
        1,
        Command::Filter,
        "/filter [+-user]             hide what somebody writes\r",
    ),
    Word::new("ignore", 2, Command::Filter, ""),
    Word::new(
        "hosts",
        2,
        Command::Hosts,
        "/hosts [host]                servers; with a name the way to it\r",
    ),
    Word::new("destinations", 1, Command::Hosts, ""),
    Word::new(
        "links",
        1,
        Command::Links,
        "\
/links [host]                links of this server or another\r\
/links + | - call            sysop: a link to another server, or no more\r",
    ),
    Word::new("cstat", 2, Command::Links, ""),
    Word::new("sysinfo", 2, Command::SysInfo, "/sysinfo [host]              about a server\r"),
    Word::new(
        "verbose",
        1,
        Command::Verbose,
        "/verbose                     show who comes and goes, or not\r",
    ),
    Word::new(
        "width",
        2,
        Command::Width,
        "/width [n]                   columns of your screen, 0: no line breaks\r",
    ),
    Word::new(
        "charset",
        4,
        Command::Charset,
        "/charset [name]              iso, ibm, utf8, ascii; both for the whole node\r",
    ),
    Word::new("beep", 1, Command::Beep, "/beep                        rings your bell\r"),
    Word::new("bell", 3, Command::Beep, ""),
    Word::new("time", 2, Command::Time, "/time                        the time here\r"),
    Word::new(
        "uptime",
        2,
        Command::Uptime,
        "/uptime                      how long this server runs\r",
    ),
    Word::new("version", 4, Command::Version, "/version                     its version\r"),
    Word::new(
        "help",
        1,
        Command::Help,
        "/help [command]              this list, or the lines about a command\r",
    ),
    Word::new("?", 1, Command::Help, ""),
    Word::new("quit", 1, Command::Quit, "/quit [text]                 leave the convers\r"),
    Word::new("bye", 2, Command::Quit, ""),
    Word::new("exit", 1, Command::Quit, ""),
];

/// The answer to `/help` begins with it.
const HEAD: &str = "Commands, the capitals are enough; anything else goes to your channel:\r";

/// The letters of `word` that are enough for its command.
fn enough(word: &str) -> Option<usize> {
    let command = Command::find(word)?;
    (1..=word.len()).find(|n| Command::find(&word[..*n]) == Some(command))
}

/// The answer to `/help [command]`.
fn help(word: &str) -> String {
    let written = |w: &str| w.bytes().all(|b| b.is_ascii_lowercase());
    let list = HEAD.to_string() + &airtext::help(&WORDS, |_| true);
    let all = airtext::capitals(&list, |w| enough(w).filter(|_| written(w)));
    let word = word.trim_start_matches('/');
    if word.is_empty() {
        return all;
    }
    // (`/realnames` is `/online`)
    let command = Command::find(word).map(|c| if c == Command::Real { Command::Online } else { c });
    let lines = airtext::about(&all, |w| command.is_some() && Command::find(w) == command);
    if lines.is_empty() { airtext::unknown(&format!("/{word}"), "/help") } else { lines }
}

impl Command {
    fn find(word: &str) -> Option<Command> {
        airtext::find(&WORDS, &word.to_ascii_lowercase()).map(|w| w.command)
    }
}

/// What a user asks of the links of the server besides those of others. Its owner does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkCommand {
    /// `/links`
    Show,
    /// `/links name`: the links of this server, or a new one as with (X)NET
    Named(String),
    /// `/links + place`, `/links add place`, also without the word if it cannot be the name of
    /// a server
    Add(String),
    /// `/links - place`, `/links drop place`
    Remove(String),
}

impl LinkCommand {
    /// None: the line is something else.
    pub fn of(line: &[u8]) -> Option<LinkCommand> {
        let line = String::from_utf8_lossy(line);
        let (word, rest) = split(line.trim().strip_prefix('/')?.trim_start_matches('/'));
        if Command::find(word) != Some(Command::Links) {
            return None;
        }
        let (first, more) = split(rest);
        Some(match first.to_ascii_lowercase().as_str() {
            "" => LinkCommand::Show,
            "+" | "add" => LinkCommand::Add(more.into()),
            "-" | "drop" | "del" => LinkCommand::Remove(more.into()),
            _ if !more.is_empty() || first.contains(':') => LinkCommand::Add(rest.into()),
            _ => LinkCommand::Named(first.into()),
        })
    }
}

/// The first word and what follows it.
fn split(text: &str) -> (&str, &str) {
    let text = text.trim();
    let (a, b) = text.split_once(' ').unwrap_or((text, ""));
    (a, b.trim())
}

fn number(word: &str) -> Option<i32> {
    let n = word.strip_prefix('#').unwrap_or(word).parse::<i32>().ok()?;
    (0..=MAX_CHANNEL).contains(&n).then_some(n)
}

/// "1 user", "2 users"
fn users(count: usize) -> String {
    format!("{count} user{}", if count == 1 { "" } else { "s" })
}

/// Text of others without control characters (but the bell).
fn clean(text: &str) -> String {
    let ok = |c: &char| !matches!(c, '\0'..='\x06' | '\x08'..='\x1F' | '\x7F');
    text.chars().filter(ok).collect()
}

/// The time since then: "3d04h", "4h05m", "5m".
fn since(seconds: i64) -> String {
    airtext::span(u64::try_from(seconds).unwrap_or(0))
}

impl Convers {
    /// A visitor comes in. `name`: the callsign without SSID; no other link has the number.
    pub fn login(&mut self, now: Clock, link: LinkId, name: &str, channel: i32) {
        self.begin(now);
        let name = name.to_ascii_lowercase();
        let set = self.kept.get(&name).cloned().unwrap_or_default();
        let personal = set.personal.clone();
        let t = Terminal { set, current: channel, spoke: now.ms, ..Terminal::default() };
        self.links.insert(link, Role::User(t));
        let u =
            User { name, host: self.host.clone(), personal, since: now.unix, ..User::default() };
        self.users.insert(link, u);
        // (the line that brought them here has ended)
        if let Some(t) = self.terminal(link) {
            t.tail = 1;
        }
        self.space(link);
        let text = format!(
            "*** starting convers at {}, {}\r*** /help shows the commands, /quit leaves\r",
            self.host, self.software
        );
        self.notice(link, &text);
        let channels: BTreeSet<i32> =
            self.users.values().flat_map(|u| &u.on).map(|m| m.channel).collect();
        let count = self.users.len();
        let text = match channels.len() {
            0 => String::new(),
            1 => format!("*** {} on 1 channel\r", users(count - 1)),
            n => format!("*** {} on {n} channels\r", users(count - 1)),
        };
        self.notice(link, &text);
        let private = |c: i32| self.channels.get(&c).is_some_and(|c| c.has('p'));
        let channel = if private(channel) { 0 } else { channel };
        self.join(now, link, channel);
        if self.users.get(&link).is_some_and(|u| u.personal.is_empty()) {
            self.notice(link, "*** tell the others your name and town: /personal Tom, Ulm\r");
        }
        self.space(link);
    }

    pub(crate) fn user_gone(&mut self, now: Clock, link: LinkId, t: Terminal) {
        let Some(u) = self.users.get(&link) else { return };
        let (name, on) = (u.name.clone(), u.on.clone());
        // (another login of the station may have set something else since)
        self.visited(now, &name);
        let why = if t.farewell.is_empty() { "/quit" } else { &t.farewell };
        for m in on {
            self.part(now, link, m.channel, why);
        }
        self.users.remove(&link);
    }

    pub(crate) fn uptime(&self, now: Clock) -> u64 {
        now.ms.saturating_sub(self.start.unwrap_or(now.ms)) / 1000
    }

    fn terminal(&mut self, link: LinkId) -> Option<&mut Terminal> {
        match self.links.get_mut(&link) {
            Some(Role::User(t)) => Some(t),
            _ => None,
        }
    }

    // -----------------------------------------------------------------------------------------
    // What users read

    /// Text for a user; its lines end with CR.
    pub(crate) fn notice(&mut self, link: LinkId, text: &str) {
        let Some(t) = self.terminal(link) else { return };
        if !text.is_empty() {
            let ends = text.chars().rev().take_while(|c| *c == '\r').count();
            let before = if ends == text.len() { usize::from(t.tail) } else { 0 };
            t.tail = (ends + before).min(2) as u8;
            let data = t.set.charset.write(text);
            self.send(link, data);
        }
    }

    /// An empty line, unless there is one.
    fn space(&mut self, link: LinkId) {
        let Some(t) = self.terminal(link) else { return };
        let missing = 2usize.saturating_sub(usize::from(t.tail));
        self.notice(link, &"\r".repeat(missing));
    }

    /// The answer to a command: one of several lines stands free.
    fn answer(&mut self, link: LinkId, text: &str) {
        let block = text.trim_end_matches('\r').contains('\r');
        if block {
            self.space(link);
        }
        self.notice(link, text);
        if block {
            self.space(link);
        }
    }

    /// `head` and the words of `text`, broken at the width of the user's screen.
    pub(crate) fn wrapped_notice(&mut self, link: LinkId, head: &str, text: &str) {
        self.wrapped_to(link, head, text, 4);
    }

    /// What somebody wrote: the text begins in the same column whatever the length of the
    /// call in `head`, and so do the lines after the first.
    fn wrapped_message(&mut self, link: LinkId, head: &str, text: &str) {
        let head = format!("{head:<0$}", MESSAGE_INDENT - 1);
        self.wrapped_to(link, &head, text, MESSAGE_INDENT);
    }

    fn wrapped_to(&mut self, link: LinkId, head: &str, text: &str, indent: usize) {
        let Some(t) = self.terminal(link) else { return };
        // (only the last line of the head counts)
        let at = head.rfind('\r').map_or(0, |i| i + 1);
        let text = wrapped(&head[at..], &clean(text), indent, t.set.width);
        self.notice(link, &format!("{}{text}", &head[..at]));
    }

    pub(crate) fn show_message(&mut self, link: LinkId, from: &str, channel: i32, text: &str) {
        let Some(t) = self.terminal(link) else { return };
        if t.ignored.iter().any(|i| same(i, from)) {
            return;
        }
        if same(from, SERVER) {
            return self.notice(link, &format!("{}\r", clean(text)));
        }
        let head = match t.current == channel {
            true => format!("<{from}>:"),
            false => format!("<{channel}:{from}>:"),
        };
        self.wrapped_message(link, &head, text);
    }

    pub(crate) fn show_private(&mut self, now: Clock, link: LinkId, from: &str, text: &str) {
        let Some(t) = self.terminal(link) else { return };
        if t.ignored.iter().any(|i| same(i, from)) {
            return;
        }
        if same(from, SERVER) {
            return self.notice(link, &format!("{}\r", clean(text)));
        }
        let away = self.users.get(&link).is_some_and(|u| u.away.is_some());
        // who comes back wants to know when that was
        let head = match away {
            true => format!("<*{from}*> ({}):", now.now()),
            false => format!("<*{from}*>:"),
        };
        self.wrapped_message(link, &head, text);
    }

    /// The users on a channel who want to know who comes and goes. `source`: the link it comes
    /// over; the login itself is not told, but other logins of the same station are.
    fn watchers(&self, channel: i32, source: LinkId) -> Vec<LinkId> {
        let mut all = self.listeners(channel);
        all.retain(|l| {
            let shows = matches!(self.links.get(l), Some(Role::User(t)) if t.set.verbose);
            shows && *l != source
        });
        all
    }

    pub(crate) fn show_join(
        &mut self,
        now: Clock,
        source: LinkId,
        time: i64,
        who: (&str, &str),
        channel: i32,
        personal: &str,
    ) {
        let head = format!("*** ({}) {}@{} joined channel {channel}", now.show(time), who.0, who.1);
        let text = match personal {
            "" => format!("{head}\r"),
            p => format!("{head}:\r    {}\r", clean(p)),
        };
        let told = self.watchers(channel, source);
        for &link in &told {
            self.notice(link, &text);
        }
        // the first channel: a sign-on
        let new = self.users.values().filter(|u| u.is(who.0, who.1)).all(|u| u.on.len() < 2);
        let watched = |(l, r): (&LinkId, &Role)| match r {
            Role::User(t) if t.watched.iter().any(|w| same(w, who.0)) => Some(*l),
            _ => None,
        };
        let watched: Vec<LinkId> = self.links.iter().filter_map(watched).collect();
        for link in watched.into_iter().filter(|l| new && !told.contains(l)) {
            let text = format!("*** ({}) {}@{} signed on\r", now.show(time), who.0, who.1);
            self.notice(link, &text);
        }
    }

    pub(crate) fn show_leave(
        &mut self,
        now: Clock,
        source: LinkId,
        time: i64,
        who: (&str, &str),
        channel: i32,
        why: &str,
    ) {
        // (the time of a leave is that of the sign-on with some servers)
        let time = if now.unix - time > 60 { now.unix } else { time };
        let why = match why {
            "" | "@" | "/leave" | "/quit" => String::new(),
            w => format!(" ({})", clean(w)),
        };
        let text =
            format!("*** ({}) {}@{} left channel {channel}{why}\r", now.show(time), who.0, who.1);
        for link in self.watchers(channel, source) {
            self.notice(link, &text);
        }
    }

    /// `channel`: one the user is on; the line comes only there.
    pub(crate) fn show_personal(
        &mut self,
        now: Clock,
        source: LinkId,
        who: (&str, &str),
        channel: i32,
        text: &str,
    ) {
        let head = format!("*** ({}) {}@{}", now.now(), who.0, who.1);
        let text = match text {
            "" => format!("{head} removed the personal text\r"),
            t => format!("{head} set the personal text:\r    {}\r", clean(t)),
        };
        for link in self.watchers(channel, source) {
            self.notice(link, &text);
        }
    }

    pub(crate) fn show_away(
        &mut self,
        now: Clock,
        source: LinkId,
        who: (&str, &str),
        time: i64,
        text: &str,
    ) {
        let head = format!("*** ({}) {}@{}", now.show(time), who.0, who.1);
        let text = match text {
            "" => format!("{head} is back again\r"),
            t => format!("{head} has gone away:\r    {}\r", clean(t)),
        };
        let mut told = Vec::new();
        let on: Vec<Member> = self
            .users
            .values()
            .filter(|u| u.is(who.0, who.1))
            .flat_map(|u| u.on.iter().copied())
            .collect();
        for m in on {
            told.extend(self.watchers(m.channel, source));
        }
        told.sort_unstable();
        told.dedup();
        for link in told {
            self.notice(link, &text);
        }
    }

    /// `from` invites `to` to a channel.
    pub(crate) fn invite(
        &mut self,
        now: Clock,
        source: Option<LinkId>,
        from: &str,
        to: &str,
        channel: i32,
    ) {
        let own = |(id, u): (&LinkId, &User)| (u.via.is_none() && same(&u.name, to)).then_some(*id);
        let own: Vec<LinkId> = self.users.iter().filter_map(own).collect();
        for &link in &own {
            if self.users[&link].is_on(channel) {
                continue;
            }
            let Some(t) = self.terminal(link) else { continue };
            if t.ignored.iter().any(|i| same(i, from)) {
                continue;
            }
            t.invited = Some(channel);
            let text = format!(
                "\x07*** ({}) {from} invites you to channel {channel}: /channel {channel}\r",
                now.now()
            );
            self.notice(link, &text);
        }
        if !own.is_empty() {
            let text = format!("*** ({}) {to} has got your invitation", now.now());
            return self.say_user(now, None, SERVER, from, &text);
        }
        let of = |u: &&User| same(&u.name, to);
        let mut links: Vec<LinkId> = self.users.values().filter(of).filter_map(|u| u.via).collect();
        links.sort_unstable();
        links.dedup();
        for link in links.into_iter().filter(|l| Some(*l) != source) {
            self.command(link, &format!("INVI {from} {to} {channel}"));
        }
    }

    // -----------------------------------------------------------------------------------------
    // What users do

    fn join(&mut self, now: Clock, link: LinkId, channel: i32) {
        let new = self.channel_users(channel) == 0;
        let Some(u) = self.users.get_mut(&link) else { return };
        let first = u.on.is_empty();
        let time = if first { u.since } else { now.unix };
        u.on.push(Member { channel, op: new && channel > 0, since: time });
        let (name, host, personal) = (u.name.clone(), u.host.clone(), u.personal.clone());
        let away = u.away.clone();
        self.channels.entry(channel).or_default();
        if let Some(t) = self.terminal(link) {
            t.current = channel;
            t.query = None;
        }
        let text = if personal.is_empty() { "@" } else { &personal };
        self.pass_on(None, &format!("USER {name} {host} {time} -1 {channel} {text}"));
        if new && channel > 0 {
            self.pass_on(None, &format!("OPER {SERVER} {channel} {name}"));
        }
        if let Some((text, time)) = away.filter(|_| first) {
            self.spread_away(now, link, (&name, &host), time, &text);
        }
        self.show_join(now, link, now.unix, (&name, &host), channel, &personal);
        self.show_channel(link, channel);
    }

    /// Where the user is now.
    fn show_channel(&mut self, link: LinkId, channel: i32) {
        let text = match self.channel_users(channel) {
            1 => format!("*** you are on channel {channel}, alone\r"),
            n => format!("*** you are on channel {channel} with {}\r", users(n - 1)),
        };

        self.notice(link, &text);
        let topic = self.channels.get(&channel).and_then(|c| c.topic.clone());
        if let Some((text, by, _)) = topic.filter(|t| !t.0.is_empty()) {
            self.notice(link, &format!("*** topic, set by {by}:\r    {}\r", clean(&text)));
        }
    }

    /// The user leaves a channel.
    fn part(&mut self, now: Clock, link: LinkId, channel: i32, why: &str) {
        let Some(u) = self.users.get_mut(&link) else { return };
        u.on.retain(|m| m.channel != channel);
        let (name, host) = (u.name.clone(), u.host.clone());
        self.pass_on(None, &format!("USER {name} {host} {} {channel} -1 {why}", now.unix));
        self.show_leave(now, link, now.unix, (&name, &host), channel, why);
        self.sweep(channel);
    }

    pub(crate) fn user_line(&mut self, now: Clock, link: LinkId, line: &[u8]) {
        let Some(t) = self.terminal(link) else { return };
        t.spoke = now.ms;
        t.tail = t.tail.max(1);
        let text = t.set.charset.read(line);
        let text = cut(text.trim_end(), MAX_MESSAGE);
        if text.trim().is_empty() {
            return;
        }
        let Some(command) = text.trim_start().strip_prefix('/') else {
            // a word of the prompt or the mailbox alone is hardly meant for the others
            let hint = match text.trim().to_ascii_lowercase().as_str() {
                "quit" | "bye" | "exit" => Some("*** /quit leaves the convers\r"),
                "help" | "?" => Some("*** /help shows the commands\r"),
                _ => None,
            };
            if let Some(hint) = hint {
                return self.notice(link, hint);
            }
            return match t.query.clone() {
                Some(to) => self.message(now, link, &to, text),
                None => {
                    let channel = t.current;
                    self.speak(link, channel, text);
                }
            };
        };
        // (two of them, as the node or the station behind it wants it)
        let command = command.trim_start_matches('/');
        let (word, rest) = split(command);
        match Command::find(word) {
            Some(c) => self.run(now, link, c, rest),
            None => {
                self.notice(link, &airtext::unknown(&format!("/{word}"), "/help"));
            }
        }
    }

    /// The user says something on a channel.
    fn speak(&mut self, link: LinkId, channel: i32, text: &str) {
        let Some(u) = self.users.get(&link) else { return };
        let (name, op) = (u.name.clone(), u.is_op(channel));
        if !op && self.channels.get(&channel).is_some_and(|c| c.has('m')) {
            return self.notice(link, "*** only operators write on this channel\r");
        }
        self.say_channel(Some(link), &name, channel, text);
    }

    /// A private message, with what the sender should know.
    fn message(&mut self, now: Clock, link: LinkId, to: &str, text: &str) {
        let Some(from) = self.users.get(&link).map(|u| u.name.clone()) else { return };
        let to = to.trim_start_matches('~');
        let of = |u: &&User| same(&u.name, to);
        let Some(there) = self.users.values().find(of) else {
            return self.notice(link, &format!("*** no such user {}\r", cut(to, 20)));
        };
        let away = there.away.clone();
        self.say_user(now, None, &from, to, text);
        if let Some((text, since)) = away {
            let text = format!("*** {to} is away ({}): {}\r", now.show(since), clean(&text));
            self.notice(link, &text);
        }
    }

    fn run(&mut self, now: Clock, link: LinkId, command: Command, rest: &str) {
        let Some(t) = self.terminal(link) else { return };
        let current = t.current;
        let (first, more) = split(rest);
        match command {
            Command::Help => self.answer(link, &help(first)),
            Command::Quit => {
                if !rest.is_empty() {
                    t.farewell = format!("\"{}\"", cut(rest, MAX_TEXT));
                }
                let text = format!("*** 73 de {}\r", self.host);
                self.notice(link, &text);
                self.gone(now, link);
                self.actions.push(Action::End { link, why: End::Quit });
            }
            Command::Away => {
                let Some(u) = self.users.get_mut(&link) else { return };
                let text = cut(rest, MAX_TEXT);
                if text.is_empty() && u.away.is_none() {
                    return self.notice(link, "*** you are not away, usage: /away text\r");
                }
                u.away = (!text.is_empty()).then(|| (text.to_string(), now.unix));
                let (name, host) = (u.name.clone(), u.host.clone());
                self.spread_away(now, link, (&name, &host), now.unix, text);
                let done = if text.is_empty() { "you are back again" } else { "you are away" };
                self.notice(link, &format!("*** {done}\r"));
            }
            Command::Me => {
                if rest.is_empty() {
                    return self.notice(link, "*** usage: /me text\r");
                }
                let Some(u) = self.users.get(&link) else { return };
                if !u.is_op(current) && self.channels.get(&current).is_some_and(|c| c.has('m')) {
                    return self.notice(link, "*** only operators write on this channel\r");
                }
                let text = format!("*** {}@{} {rest}", u.name, u.host);
                self.say_channel(Some(link), SERVER, current, &text);
            }
            Command::All => {
                if rest.is_empty() {
                    return self.notice(link, "*** usage: /all text\r");
                }
                let on = self.users.get(&link).map(|u| u.on.clone()).unwrap_or_default();
                for m in on {
                    self.speak(link, m.channel, rest);
                }
            }
            Command::Beep => self.notice(link, "\x07*** beep\r"),
            Command::Channel => self.channel_command(now, link, first),
            Command::Leave => {
                let Some(channel) = (if first.is_empty() { Some(current) } else { number(first) })
                else {
                    return self.notice(link, "*** usage: /leave [channel]\r");
                };
                let Some(u) = self.users.get(&link) else { return };
                if !u.is_on(channel) {
                    let text = format!("*** you are not on channel {channel}\r");
                    return self.notice(link, &text);
                }
                if u.on.len() == 1 {
                    return self.notice(link, "*** this is your only channel, /quit leaves\r");
                }
                self.part(now, link, channel, "/leave");
                let next = self.users.get(&link).and_then(|u| u.on.last()).map(|m| m.channel);
                if channel == current
                    && let (Some(t), Some(next)) = (self.terminal(link), next)
                {
                    t.current = next;
                }
                let current = self.channel_of(link).unwrap_or_default();
                let text = format!("*** you have left channel {channel}, now on {current}\r");
                self.notice(link, &text);
            }
            Command::Msg => {
                if first.is_empty() || more.is_empty() {
                    return self.notice(link, "*** usage: /msg user text\r");
                }
                if !first.starts_with('#') {
                    return self.message(now, link, first, more);
                }
                let on =
                    number(first).filter(|c| self.users.get(&link).is_some_and(|u| u.is_on(*c)));
                match on {
                    Some(c) => self.speak(link, c, more),
                    None => self.notice(link, "*** you are not on this channel\r"),
                }
            }
            Command::Query => {
                let text = if first.is_empty() {
                    let text = match t.query.take() {
                        Some(_) => "what you write goes to the channel again",
                        None => "usage: /query user",
                    };
                    format!("*** {text}\r")
                } else if self.users.values().any(|u| same(&u.name, first)) {
                    if let Some(t) = self.terminal(link) {
                        t.query = Some(first.to_string());
                    }
                    format!("*** what you write goes to {first} only, until /query\r")
                } else {
                    format!("*** no such user {}\r", cut(first, 20))
                };
                self.notice(link, &text);
            }
            Command::Invite => {
                let channel = if more.is_empty() { Some(current) } else { number(more) };
                let Some(channel) = channel.filter(|_| !first.is_empty()) else {
                    return self.notice(link, "*** usage: /invite user [channel]\r");
                };
                if !self.users.values().any(|u| same(&u.name, first)) {
                    let text = format!("*** no such user {}\r", cut(first, 20));
                    return self.notice(link, &text);
                }
                let Some(u) = self.users.get(&link) else { return };
                if !u.is_on(channel) {
                    return self.notice(link, "*** you are not on this channel\r");
                }
                let private = self.channels.get(&channel).is_some_and(|c| c.has('p'));
                if private && !u.is_op(channel) {
                    return self.notice(link, "*** only operators invite to a private channel\r");
                }
                let name = u.name.clone();
                self.invite(now, None, &name, first, channel);
            }
            Command::Personal => {
                let Some(u) = self.users.get_mut(&link) else { return };
                if rest.is_empty() {
                    let text = match u.personal.as_str() {
                        "" => "*** no personal text, usage: /personal text\r".into(),
                        p => format!("*** your personal text: {p}\r"),
                    };
                    return self.notice(link, &text);
                }
                u.personal = cut(if rest == "@" { "" } else { rest }, MAX_TEXT).to_string();
                let (name, host, text) = (u.name.clone(), u.host.clone(), u.personal.clone());
                let sent = if text.is_empty() { "@" } else { &text };
                let time = now.unix;
                self.pass_on(
                    None,
                    &format!("USER {name} {host} {time} {current} {current} {sent}"),
                );
                self.show_personal(now, link, (&name, &host), current, &text);
                if let Some(t) = self.terminal(link) {
                    t.set.personal = text;
                }
                self.keep_of(now, link);
                self.notice(link, "*** ok\r");
            }
            Command::Topic => self.topic_command(now, link, current, rest),
            Command::Mode => self.mode_command(now, link, current, rest),
            Command::Notify | Command::Filter => {
                let list = if command == Command::Notify { &mut t.watched } else { &mut t.ignored };
                for word in rest.split([' ', ',']).filter(|w| !w.is_empty()) {
                    let name = cut(word.trim_start_matches(['+', '-']), MAX_NAME).to_string();
                    list.retain(|n| !same(n, &name));
                    if !word.starts_with('-') && is_name(&name) && list.len() < MAX_LISTED {
                        list.push(name);
                    }
                }
                let what = if command == Command::Notify { "watched" } else { "hidden" };
                let list = if list.is_empty() { "nobody".into() } else { list.join(" ") };
                self.wrapped_notice(link, &format!("*** {what}:"), &list);
            }
            Command::Verbose => {
                t.set.verbose = !t.set.verbose;
                let on = if t.set.verbose { "" } else { "not " };
                let text = format!("*** who comes and goes is {on}shown\r");
                self.keep_of(now, link);
                self.notice(link, &text);
            }
            Command::Width => {
                if let Some(n) = first.parse::<usize>().ok().filter(|n| *n <= MAX_WIDTH) {
                    t.set.width = n;
                }
                let text = crate::profile::width_text(t.set.width);
                self.keep_of(now, link);
                self.notice(link, &text);
            }
            Command::Charset => {
                if let Some(c) = Charset::find(first) {
                    t.set.charset = c;
                }
                let text = crate::profile::charset_text(t.set.charset);
                self.keep_of(now, link);
                self.notice(link, &text);
            }
            Command::Links if !first.is_empty() && !same(first, &self.host) => {
                self.ask(link, first, |c, user| c.link_info(now, None, user, first));
            }
            Command::Links => {
                let text = self.links_text(now);
                self.answer(link, &text);
            }
            Command::Hosts if !first.is_empty() => {
                self.ask(link, first, |c, user| c.route(now, first, user, 99));
            }
            Command::Hosts => {
                let text = self.hosts_text();
                self.answer(link, &text);
            }
            Command::SysInfo => {
                let host = if first.is_empty() { self.host.clone() } else { first.to_string() };
                self.ask(link, &host, |c, user| c.system_info(now, None, user, &host));
            }
            Command::Time => {
                let text = format!("*** it is {}\r", now.now());
                self.notice(link, &text);
            }
            Command::Uptime => {
                let up = since(i64::try_from(self.uptime(now)).unwrap_or(0));
                self.notice(link, &format!("*** {} is up {up}\r", self.host));
            }
            Command::Version => {
                let text = format!("*** {}: {}, a convers of its own\r", self.host, self.software);
                self.notice(link, &text);
            }
            Command::List => {
                let text = self.list_text(link, None);
                self.answer(link, &text);
            }
            Command::Online | Command::Real => {
                let text = self.users_text(now, link, |_| true);
                self.answer(link, &text);
            }
            Command::Whois if first.is_empty() => self.notice(link, "*** usage: /whois user\r"),
            Command::Whois => {
                let text = self.whois_text(now, link, first);
                self.answer(link, &text);
            }
            Command::Who => self.who_command(now, link, current, first, more),
        }
    }

    fn channel_command(&mut self, now: Clock, link: LinkId, word: &str) {
        let Some(u) = self.users.get(&link) else { return };
        let Some(channel) = number(word) else {
            if !word.is_empty() {
                let text = format!("*** channels are the numbers 0 to {MAX_CHANNEL}\r");
                return self.notice(link, &text);
            }
            let current = self.channel_of(link).unwrap_or_default();
            let others = u.on.iter().map(|m| m.channel).filter(|c| *c != current);
            let others: Vec<String> = others.map(|c| c.to_string()).collect();
            self.show_channel(link, current);
            if !others.is_empty() {
                self.notice(link, &format!("*** you are also on {}\r", others.join(", ")));
            }
            return;
        };
        if u.is_on(channel) {
            if let Some(t) = self.terminal(link) {
                t.current = channel;
                t.query = None;
            }
            return self.show_channel(link, channel);
        }
        if u.on.len() >= MAX_JOINED {
            return self.notice(link, "*** you are on too many channels\r");
        }
        let (name, host, operator) = (u.name.clone(), u.host.clone(), u.operator);
        let private = self.channels.get(&channel).is_some_and(|c| c.has('p'));
        let Some(t) = self.terminal(link) else { return };
        if private && !operator && t.invited != Some(channel) {
            self.notice(link, &format!("*** channel {channel} is private: only by invitation\r"));
            let text = format!("*** ({}) {name}@{host} wants to join this channel", now.now());
            return self.say_channel(None, SERVER, channel, &text);
        }
        t.invited = t.invited.filter(|c| *c != channel);
        self.join(now, link, channel);
    }

    /// `[#channel] [text]`
    fn topic_command(&mut self, now: Clock, link: LinkId, current: i32, rest: &str) {
        let (first, more) = split(rest);
        let (channel, text) = match number(first).filter(|_| first.starts_with('#')) {
            Some(c) => (c, more),
            None => (current, rest),
        };
        let Some(u) = self.users.get(&link) else { return };
        if !u.is_on(channel) {
            return self.notice(link, "*** you are not on this channel\r");
        }
        if text.is_empty() {
            let topic = self.channels.get(&channel).and_then(|c| c.topic.clone());
            let text = match topic.filter(|t| !t.0.is_empty()) {
                Some((text, by, since)) => {
                    format!("*** topic, set by {by} ({}):\r    {}\r", now.show(since), clean(&text))
                }
                None => format!("*** channel {channel} has no topic\r"),
            };
            return self.notice(link, &text);
        }
        if !u.is_op(channel) && self.channels.get(&channel).is_some_and(|c| c.has('t')) {
            return self.notice(link, "*** only operators set the topic of this channel\r");
        }
        let (name, host) = (u.name.clone(), u.host.clone());
        // (after the one before, also if that server's clock is fast)
        let before = self.channels.get(&channel).and_then(|c| c.topic.as_ref()).map_or(0, |t| t.2);
        let time = now.unix.max(before);
        self.set_topic(now, None, (&name, &host), channel, text, time);
    }

    /// `[channel] flags`, `[channel] o user`
    fn mode_command(&mut self, now: Clock, link: LinkId, current: i32, rest: &str) {
        let (first, more) = split(rest);
        let (channel, mode) = match number(first) {
            Some(c) => (c, more),
            None if first == "*" => (current, more),
            None => (current, rest),
        };
        let Some(u) = self.users.get(&link) else { return };
        if mode.is_empty() {
            let flags = self.channels.get(&channel).map(|c| c.flags.clone()).unwrap_or_default();
            let hidden = !u.is_on(channel) && !u.operator && flags.contains(['s', 'i']);
            let shown =
                if flags.is_empty() || hidden { "none".into() } else { format!("+{flags}") };
            return self.notice(link, &format!("*** modes of channel {channel}: {shown}\r"));
        }
        if channel == 0 {
            return self.notice(link, "*** channel 0 has no modes\r");
        }
        if !u.is_op(channel) {
            return self.notice(link, "*** you are no operator of this channel\r");
        }
        let name = u.name.clone();
        let (word, user) = split(mode);
        if word.trim_start_matches('+').eq_ignore_ascii_case("o") {
            if !self.users.values().any(|u| same(&u.name, user) && u.is_on(channel)) {
                return self.notice(link, "*** no such user on this channel\r");
            }
            return self.set_op(now, None, &name, channel, user);
        }
        let known = |c: char| "+-".contains(c) || FLAGS.contains(c.to_ascii_lowercase());
        if !mode.chars().all(known) {
            return self
                .notice(link, "*** usage: /mode [channel] +-flags (s p t i m l) | o user\r");
        }
        self.set_mode(now, None, &name, channel, mode);
    }

    /// Asks a server something; the answer comes as a message for the user.
    fn ask(&mut self, link: LinkId, host: &str, ask: impl FnOnce(&mut Convers, &str)) {
        let known = self.hosts.contains_key(&host.to_ascii_lowercase());
        if !known && !same(host, &self.host) && !same(host, "all") {
            return self.notice(link, &format!("*** no such server {}\r", cut(host, 20)));
        }
        if let Some(name) = self.users.get(&link).map(|u| u.name.clone()) {
            ask(self, &name);
        }
    }

    fn who_command(&mut self, now: Clock, link: LinkId, current: i32, first: &str, more: &str) {
        let is = |options: &[&str]| options.iter().any(|o| same(o, first));
        let on = |c: i32| move |u: &User| u.is_on(c);
        let text = if is(&["", "q", "quick", "s"]) {
            self.list_text(link, None)
        } else if is(&["*", "c"]) {
            let channel = number(more).unwrap_or(current);
            self.users_text(now, link, on(channel))
        } else if let Some(c) = number(first) {
            self.users_text(now, link, on(c))
        } else if is(&["a", "away"]) {
            self.users_text(now, link, |u| u.away.is_some())
        } else if is(&["l", "long", "n", "r"]) {
            self.users_text(now, link, |_| true)
        } else if let Some(host) = first.strip_prefix('@') {
            let host = if host.is_empty() { more } else { host };
            let host = if host.is_empty() { self.host.clone() } else { host.to_string() };
            self.users_text(now, link, |u| same(&u.host, &host))
        } else {
            let name = if is(&["u"]) { more } else { first };
            self.whois_text(now, link, name)
        };
        self.answer(link, &text);
    }

    // -----------------------------------------------------------------------------------------
    // Tables

    /// How the user behind `link` sees a channel: its number, "-" if it is secret, None if
    /// there is nothing to see.
    fn seen(&self, link: LinkId, channel: i32) -> Option<String> {
        let member = self.users.get(&link).is_some_and(|u| u.is_on(channel) || u.operator);
        match self.channels.get(&channel) {
            Some(c) if !member && c.has('i') => None,
            Some(c) if !member && c.has('s') => Some("-".into()),
            _ => Some(channel.to_string()),
        }
    }

    fn list_text(&self, link: LinkId, only: Option<i32>) -> String {
        let width = match self.links.get(&link) {
            Some(Role::User(t)) => t.set.width,
            _ => WIDTH,
        };
        let mut s = String::from("Channel Modes  Topic / users\r");
        for (&number, c) in &self.channels {
            let Some(shown) = self.seen(link, number).filter(|_| only.is_none_or(|o| o == number))
            else {
                continue;
            };
            let topic = c.topic.as_ref().map(|t| clean(&t.0)).unwrap_or_default();
            let line = format!("{shown:>7} {:<6} {topic}", c.flags);
            let _ = write!(s, "{}\r", line.trim_end());
            // a station that is there twice stands there once
            let mut there: BTreeMap<_, Vec<&User>> = BTreeMap::new();
            for u in self.users.values().filter(|u| u.is_on(number)) {
                there.entry(u.key()).or_default().push(u);
            }
            let mut names = Vec::new();
            for logins in there.values() {
                let mut marks = String::new();
                if logins.iter().any(|u| u.operator) {
                    marks.push('!');
                } else if logins.iter().any(|u| u.is_op(number)) {
                    marks.push('@');
                }
                if logins.iter().all(|u| u.away.is_some()) {
                    marks.push('G');
                }
                if logins.iter().all(|u| u.observer) {
                    marks.push('O');
                }
                let marks = if marks.is_empty() { marks } else { format!("({marks})") };
                names.push(format!("{}{marks}", logins[0].name));
            }
            names.sort();
            s += &wrapped("       ", &names.join(" "), 4, width);
        }
        s
    }

    /// The channels of all these logins as the user behind `link` sees them, each once.
    fn channels_seen(&self, link: LinkId, logins: &[&User]) -> Vec<String> {
        let on = logins.iter().flat_map(|u| &u.on).map(|m| m.channel);
        let on: BTreeSet<i32> = on.collect();
        let mut on: Vec<String> = on.into_iter().filter_map(|c| self.seen(link, c)).collect();
        // (secret ones are all the same)
        on.dedup();
        on
    }

    /// A line for each station: every channel once, the time since its oldest login, the text
    /// of the last one.
    fn users_text(&self, now: Clock, link: LinkId, fits: impl Fn(&User) -> bool) -> String {
        let mut stations: BTreeMap<_, Vec<&User>> = BTreeMap::new();
        for u in self.users.values() {
            stations.entry(u.key()).or_default().push(u);
        }
        let mut lines = Vec::new();
        for logins in stations.values().filter(|l| l.iter().any(|u| fits(u))) {
            let on = self.channels_seen(link, logins);
            let Some(u) = logins.iter().max_by_key(|u| u.since).filter(|_| !on.is_empty()) else {
                continue;
            };
            let oldest = logins.iter().map(|u| u.since).min().unwrap_or(u.since);
            let mut text = clean(&u.personal);
            if let Some((away, _)) = &u.away {
                text = format!("(away: {}) {text}", clean(away));
            }
            let (on, since) = (on.join(","), since(now.unix - oldest));
            let line = format!("{:<9} {:<10} {on:>7} {since:>6} {text}", u.name, u.host);
            lines.push(line.trim_end().to_string());
        }
        lines.sort();
        if lines.is_empty() {
            return "*** no users\r".into();
        }
        format!("User      Host       Channel   Time Personal\r{}\r", lines.join("\r"))
    }

    fn whois_text(&self, now: Clock, link: LinkId, name: &str) -> String {
        let mut s = String::new();
        for (id, u) in self.users.iter().filter(|(_, u)| same(&u.name, name)) {
            let on = self.channels_seen(link, &[u]);
            let on = if on.is_empty() { "-".into() } else { on.join(", ") };
            let time = since(now.unix - u.since);
            let _ = write!(s, "*** {}@{}, on channel {on}, for {time}\r", u.name, u.host);
            if !u.personal.is_empty() {
                let _ = write!(s, "    {}\r", clean(&u.personal));
            }
            if let Some((text, since)) = &u.away {
                let _ = write!(s, "    away since {}: {}\r", now.show(*since), clean(text));
            }
            if let Some(Role::User(t)) = self.links.get(id) {
                let idle = now.ms.saturating_sub(t.spoke) / 1000;
                let _ = write!(s, "    idle for {}\r", since_idle(idle));
            }
        }
        if s.is_empty() { format!("*** no such user {}\r", cut(name, 20)) } else { s }
    }

    fn hosts_text(&self) -> String {
        let mut all: Vec<_> = self.hosts.values().map(|h| (self.time_to(h), h)).collect();
        all.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
        let count = |host: &str| self.users.values().filter(|u| same(&u.host, host)).count();
        let mut s = String::from("Host        Time Users Software Over\r");
        let line = |host: &str, time: &str, software: &str, via: &str| {
            let line = format!("{host:<11} {time:>4} {:>5} {software:<8} {via}", count(host));
            format!("{}\r", line.trim_end())
        };
        s += &line(&self.host, "-", &self.software, "");
        for (time, h) in all {
            let via = match self.links.get(&h.via) {
                Some(Role::Server(v)) if !same(&v.host, &h.name) => v.host.as_str(),
                _ => "",
            };
            s += &line(&h.name, &time.to_string(), &h.software, via);
        }
        s
    }

    pub(crate) fn links_text(&self, now: Clock) -> String {
        let mut s = String::from("Host        State      Time Software Since\r");
        let mut any = false;
        for r in self.links.values() {
            let Role::Server(l) = r else { continue };
            any = true;
            let (state, host) = if l.up { ("up", l.host.as_str()) } else { ("waiting", "?") };
            let time = l.own.map_or("-".into(), |_| l.time().to_string());
            let since = since_idle(now.ms.saturating_sub(l.since) / 1000);
            let _ = write!(s, "{host:<11} {state:<9} {time:>5} {:<8} {since}\r", l.software);
        }
        if any { s } else { "*** no links\r".into() }
    }
}

fn since_idle(seconds: u64) -> String {
    since(i64::try_from(seconds).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The words the tables of a page of the handbook begin their rows with, those below
    /// one of `heads` only.
    fn commands_of(page: &str, heads: &[&str]) -> Vec<String> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook").join(page);
        let text = std::fs::read_to_string(file).unwrap();
        let (mut words, mut listed, mut before) = (Vec::new(), false, "");
        for line in text.lines() {
            let cell = line.strip_prefix("| ").and_then(|l| l.split(" | ").next());
            match cell {
                Some(cell) if !before.starts_with('|') => listed = heads.contains(&cell),
                Some(cell) if listed => {
                    let codes = cell.split('`').skip(1).step_by(2);
                    words.extend(codes.map(|c| c.split(' ').next().unwrap().to_string()));
                }
                _ => {}
            }
            before = line;
        }
        words
    }

    /// `/help` has every command, each line fits, and the capitals are what is enough.
    #[test]
    fn the_help_has_every_command() {
        let all = help("");
        for line in all.split_terminator('\r') {
            assert!(line.len() <= 78 && line.is_ascii(), "{line}");
        }
        assert_eq!(airtext::faults(&WORDS), Vec::<String>::new());
        for Word { word, command, .. } in WORDS.into_iter().filter(|w| w.word != "?") {
            let lines = help(word);
            assert!(!lines.starts_with("***"), "{word}");
            let first = lines.split(' ').next().unwrap().trim_start_matches('/');
            let short: String = first.chars().take_while(char::is_ascii_uppercase).collect();
            let same = command == Command::Real || Command::find(&short) == Some(command);
            assert!(same, "{word}: {lines}");
        }
        assert!(help("xyz").starts_with("*** unknown command /xyz, /help for help"));
        assert!(all.contains(&format!("\r{}i invisible", " ".repeat(29))));
    }

    /// The handbook has every command there is, and no other.
    #[test]
    fn the_handbook_has_the_commands() {
        for lang in ["de", "en", "fr", "es", "it", "pt", "nl"] {
            let page = format!("{lang}/convers.md");
            // (these stand in the text)
            let text =
                commands_of(&page, &["Befehl", "Command", "Commande", "Comando", "Commando"]);
            let mut listed = vec![Command::Quit, Command::Personal, Command::Mode];
            for word in text {
                let command = word.strip_prefix('/').and_then(Command::find);
                listed.push(command.unwrap_or_else(|| panic!("{page}: {word}")));
            }
            // (`/realnames` is `/online`)
            for Word { word, command, .. } in WORDS.into_iter().filter(|w| w.word != "realnames") {
                assert!(listed.contains(&command), "{lang}: no /{word}");
            }
        }
    }
}
