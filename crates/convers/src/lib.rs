//! The convers of PaxNet: a chat with numbered channels for the visitors of the node, joined
//! with the convers servers of other nodes over the protocol of the ppconvers family (Tampa
//! Ping-Pong conversd, (X)NET's conversd). No I/O, no clock and no UI: the node hands in the
//! lines of the links and does what [`Convers::take_actions`] says.
//!
//! The servers form a tree. Each tells its neighbours what comes from the others: which hosts
//! there are and how far (`DEST`), who is on which channel (`USER`), topics and modes. A text
//! goes only where somebody listens. A host heard of over two links means a loop; the link that
//! says so second is ended.
//!
//! Written from the published description of the protocol (`doc/SPECS` of conversd) and the
//! observed behaviour of servers only: never take code from conversd, which is under no free
//! licence.

mod profile;
mod server;
mod text;
mod user;

use std::collections::{BTreeMap, BTreeSet};

pub use profile::Profile;
use server::Server;
use text::to_bytes;
pub use user::LinkCommand;
use user::Terminal;

/// A link, by the number its owner gives it.
pub type LinkId = u64;

/// The highest channel.
const MAX_CHANNEL: i32 = 32_767;
/// The name under which a server speaks itself.
const SERVER: &str = "conversd";
/// The characters of a name, of a message, of a topic and the like at most.
const MAX_NAME: usize = 63;
const MAX_MESSAGE: usize = 750;
const MAX_TEXT: usize = 511;
/// Stations whose personal text is kept for their next visit.
const MAX_KEPT: usize = 500;
/// What other servers may tell of, far more than there is in a convers net: servers, users, and
/// logins of a user (on several channels, or several times). What is too much is not passed on.
const MAX_HOSTS: usize = 1000;
const MAX_USERS: usize = 5000;
const MAX_LOGINS: usize = 64;

/// The time of a call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Clock {
    /// A clock that only goes forward.
    pub ms: u64,
    /// Seconds since 1970 (UTC), as the servers tell each other.
    pub unix: i64,
    /// What the local time is ahead of UTC, in seconds: for users.
    pub offset: i64,
}

impl Clock {
    /// A time the servers tell, as users read it: "14:05", from another day "24.12.".
    fn show(self, unix: i64) -> String {
        const DAY: i64 = 86_400;
        let local = unix.saturating_add(self.offset);
        let now = self.unix.saturating_add(self.offset);
        let (day, s) = (local.div_euclid(DAY), local.rem_euclid(DAY));
        if day == now.div_euclid(DAY) {
            return format!("{:02}:{:02}", s / 3600, s / 60 % 60);
        }
        // the date of a day since 1970, counted in years that begin in March
        let z = day + 719_468;
        let of_era = z.rem_euclid(146_097);
        let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
        let of_year = of_era - (365 * year + year / 4 - year / 100);
        let month = (5 * of_year + 2) / 153;
        let day = of_year - (153 * month + 2) / 5 + 1;
        format!("{day:02}.{:02}.", if month < 10 { month + 3 } else { month - 9 })
    }

    fn now(self) -> String {
        self.show(self.unix)
    }
}

/// Why the convers ends a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The user wants to leave.
    Quit,
    /// The other server is connected over another link already, or does not answer.
    Closed,
    /// The link would close a loop: not again for a while.
    Loop,
    /// The other server is to learn that this one is another version now: again at once.
    Renewed,
}

/// What the owner is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Send {
        link: LinkId,
        data: Vec<u8>,
    },
    /// The convers has nothing more to do with the link; what was sent before still goes out.
    End {
        link: LinkId,
        why: End,
    },
}

/// Somebody on a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Member {
    channel: i32,
    op: bool,
    /// The time the servers have been told: that of the login, or of the join.
    since: i64,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct User {
    name: String,
    host: String,
    /// The link to the server the user is behind; None: a user of this one.
    via: Option<LinkId>,
    /// The same channel twice: a user of another server who is there twice.
    on: Vec<Member>,
    personal: String,
    away: Option<(String, i64)>,
    /// The login; for a user of another server the oldest one that is left.
    since: i64,
    /// Only listens.
    observer: bool,
    operator: bool,
}

impl User {
    fn is(&self, name: &str, host: &str) -> bool {
        same(&self.name, name) && same(&self.host, host)
    }

    /// The same for every login of a station.
    fn key(&self) -> (String, String) {
        (self.name.to_ascii_lowercase(), self.host.to_ascii_lowercase())
    }

    /// The login of a user of another server a command means that takes it from a channel: the
    /// one of that time, else the last one.
    fn login_on(&self, channel: i32, time: i64) -> Option<usize> {
        let on = self.on.iter().enumerate().filter(|(_, m)| m.channel == channel);
        on.max_by_key(|(_, m)| (m.since == time, m.since)).map(|(i, _)| i)
    }

    fn is_on(&self, channel: i32) -> bool {
        self.on.iter().any(|m| m.channel == channel)
    }

    fn is_op(&self, channel: i32) -> bool {
        self.operator || self.on.iter().any(|m| m.channel == channel && m.op)
    }
}

/// The flags of a channel, by their letters.
const FLAGS: &str = "sptiml";

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Channel {
    /// Letters of [`FLAGS`], in their order.
    flags: String,
    /// The text, who has set it and when.
    topic: Option<(String, String, i64)>,
}

impl Channel {
    fn has(&self, flag: char) -> bool {
        self.flags.contains(flag)
    }

    /// Changes the flags as a MODE says (`+s-t`). Whether they are others now.
    fn change(&mut self, change: &str) -> bool {
        let mut on = true;
        let before = self.flags.clone();
        for c in change.chars() {
            match c.to_ascii_lowercase() {
                '+' => on = true,
                '-' => on = false,
                f if FLAGS.contains(f) => {
                    let has = |g: &char| if *g == f { on } else { self.has(*g) };
                    self.flags = FLAGS.chars().filter(has).collect();
                }
                _ => {}
            }
        }
        self.flags != before
    }
}

/// Another server.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Host {
    name: String,
    via: LinkId,
    /// The seconds from the neighbour to it, as the neighbour says.
    beyond: u32,
    software: String,
    /// The time the others were told last.
    told: u32,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
enum Role {
    User(Terminal),
    Server(Server),
}

/// The state of a link to another server, for the owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    pub link: LinkId,
    /// Empty: it has not said its name yet.
    pub host: String,
    pub software: String,
    /// The time to it (s), once it has been measured.
    pub time: Option<u32>,
    pub hosts: usize,
    pub users: usize,
}

/// The convers server.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Convers {
    host: String,
    software: String,
    links: BTreeMap<LinkId, Role>,
    /// By a number: the own users have that of their link.
    users: BTreeMap<u64, User>,
    numbers: u64,
    channels: BTreeMap<i32, Channel>,
    /// By the name in lower case.
    hosts: BTreeMap<String, Host>,
    /// What users have set, for their next visit.
    kept: BTreeMap<String, user::Kept>,
    /// ... which has changed since [`Convers::take_profiles`].
    #[serde(skip)]
    kept_changed: bool,
    #[serde(skip)]
    actions: Vec<Action>,
    /// The time of the first call, and of this one.
    start: Option<u64>,
    clock: Clock,
}

/// The numbers of users behind other servers, apart from those of links.
const REMOTE: u64 = 1 << 62;

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Whether it can be the name of a user: other programs would take less for something else.
fn is_name(name: &str) -> bool {
    (3..=MAX_NAME).contains(&name.chars().count()) && name.chars().all(is_graphic)
}

/// Whether it can be the name of a host.
fn is_host(name: &str) -> bool {
    let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    (1..=MAX_NAME).contains(&name.len())
        && name.chars().all(known)
        && name.chars().any(|c| c.is_ascii_alphabetic())
}

fn is_graphic(c: char) -> bool {
    c > ' ' && !matches!(c, '\x7F'..='\u{A0}')
}

impl Convers {
    pub fn new() -> Convers {
        Convers::default()
    }

    /// The name of this server in the net, and its program (eight characters at most). With
    /// another name all links end; with another program those to other servers, which learn it
    /// only when a link is set up (a second `HOST` counts for nobody).
    pub fn set_name(&mut self, now: Clock, host: &str, software: &str) {
        self.begin(now);
        let software: String = software.chars().filter(|c| is_graphic(*c)).take(8).collect();
        let renewed = std::mem::replace(&mut self.software, software) != self.software;
        if self.host == host {
            if renewed {
                self.renew_links(now);
            }
            return;
        }
        for link in self.links.keys().copied().collect::<Vec<_>>() {
            self.gone(now, link);
            self.actions.push(Action::End { link, why: End::Closed });
        }
        self.host = host.to_string();
    }

    /// Ends the links to other servers, to be set up anew.
    fn renew_links(&mut self, now: Clock) {
        let servers = |(&id, r): (&LinkId, &mut Role)| {
            let Role::Server(s) = r else { return None };
            // (they need not hear of each other's end)
            s.up = false;
            Some(id)
        };
        for link in self.links.iter_mut().filter_map(servers).collect::<Vec<_>>() {
            self.gone(now, link);
            self.actions.push(Action::End { link, why: End::Renewed });
        }
    }

    /// Before anything else in a call.
    fn begin(&mut self, now: Clock) {
        self.start.get_or_insert(now.ms);
        self.clock = now;
    }

    /// What the owner is to do, in order.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    pub fn has(&self, link: LinkId) -> bool {
        self.links.contains_key(&link)
    }

    /// Whether the link is one to another server.
    pub fn is_server(&self, link: LinkId) -> bool {
        matches!(self.links.get(&link), Some(Role::Server(_)))
    }

    /// The channel a user of this server is on.
    pub fn channel_of(&self, link: LinkId) -> Option<i32> {
        match self.links.get(&link) {
            Some(Role::User(t)) => Some(t.current),
            _ => None,
        }
    }

    pub fn servers(&self) -> Vec<ServerInfo> {
        let info = |(&link, r): (&LinkId, &Role)| {
            let Role::Server(s) = r else { return None };
            Some(ServerInfo {
                link,
                host: s.host.clone(),
                software: s.software.clone(),
                time: s.own.map(|_| s.time()),
                hosts: self.hosts.values().filter(|h| h.via == link).count(),
                users: self.users.values().filter(|u| u.via == Some(link)).count(),
            })
        };
        self.links.iter().filter_map(info).collect()
    }

    /// A line of a link, without its end.
    pub fn line(&mut self, now: Clock, link: LinkId, line: &[u8]) {
        self.begin(now);
        match self.links.get(&link) {
            Some(Role::User(_)) => self.user_line(now, link, line),
            Some(Role::Server(_)) => self.server_line(now, link, line),
            None => {}
        }
    }

    /// The server a user of the call `call` (without SSID) is at.
    pub fn host_of(&self, call: &str) -> Option<&str> {
        let is = |u: &&User| u.name.split('-').next().is_some_and(|n| same(n, call));
        self.users.values().find(is).map(|u| u.host.as_str())
    }

    /// Whether a server of this name is there, this one or behind a link.
    pub fn knows_host(&self, host: &str) -> bool {
        host.eq_ignore_ascii_case(&self.host) || self.hosts.contains_key(&host.to_ascii_lowercase())
    }

    /// The link has ended, or its owner takes it away.
    pub fn gone(&mut self, now: Clock, link: LinkId) {
        self.begin(now);
        match self.links.remove(&link) {
            Some(Role::User(t)) => self.user_gone(now, link, t),
            Some(Role::Server(s)) => self.server_gone(now, link, &s),
            None => {}
        }
    }

    // -----------------------------------------------------------------------------------------
    // What both sides need

    fn send(&mut self, link: LinkId, data: Vec<u8>) {
        self.actions.push(Action::Send { link, data });
    }

    /// The links to other servers that are up, but `not` this one.
    fn neighbours(&self, not: Option<LinkId>) -> Vec<LinkId> {
        let up = |(&id, r): (&LinkId, &Role)| match r {
            Role::Server(s) if s.up && Some(id) != not => Some(id),
            _ => None,
        };
        self.links.iter().filter_map(up).collect()
    }

    /// A command for another server.
    fn command(&mut self, link: LinkId, command: &str) {
        let Some(Role::Server(s)) = self.links.get(&link) else { return };
        let mut data = b"/\xFF\x80".to_vec();
        data.extend(to_bytes(command));
        data.push(s.line_end);
        self.send(link, data);
    }

    /// ... for all of them, but not back to where it comes from.
    fn pass_on(&mut self, not: Option<LinkId>, command: &str) {
        for link in self.neighbours(not) {
            self.command(link, command);
        }
    }

    /// ... for those that know the facility `flag`.
    fn pass_on_to(&mut self, not: Option<LinkId>, flag: char, command: &str) {
        for link in self.neighbours(not) {
            if self.knows(link, flag) {
                self.command(link, command);
            }
        }
    }

    fn knows(&self, link: LinkId, flag: char) -> bool {
        matches!(self.links.get(&link), Some(Role::Server(s)) if s.facilities.contains(flag))
    }

    /// The stations on a channel; one that is there twice counts once.
    fn channel_users(&self, channel: i32) -> usize {
        let on = self.users.values().filter(|u| u.is_on(channel));
        on.map(User::key).collect::<BTreeSet<_>>().len()
    }

    /// The own users on a channel.
    fn listeners(&self, channel: i32) -> Vec<LinkId> {
        let on = |(id, u): (&u64, &User)| (u.via.is_none() && u.is_on(channel)).then_some(*id);
        self.users.iter().filter_map(on).collect()
    }

    /// A channel nobody is on any more is forgotten.
    fn sweep(&mut self, channel: i32) {
        if self.channel_users(channel) == 0 {
            self.channels.remove(&channel);
        }
    }

    /// A text of `from` for a channel, that has come over `source`.
    fn say_channel(&mut self, source: Option<LinkId>, from: &str, channel: i32, text: &str) {
        for link in self.listeners(channel) {
            if Some(link) != source {
                self.show_message(link, from, channel, text);
            }
        }
        // (a user of this server is no neighbour)
        if self.channels.get(&channel).is_some_and(|c| c.has('l')) {
            return;
        }
        for link in self.neighbours(source) {
            if self.users.values().any(|u| u.via == Some(link) && u.is_on(channel)) {
                self.command(link, &format!("CMSG {from} {channel} {text}"));
            }
        }
    }

    /// A text for one station, wherever it is.
    fn say_user(&mut self, now: Clock, source: Option<LinkId>, from: &str, to: &str, text: &str) {
        let of = |u: &&User| same(&u.name, to);
        let mut links: Vec<LinkId> = self.users.values().filter(of).filter_map(|u| u.via).collect();
        links.sort_unstable();
        links.dedup();
        for link in links.into_iter().filter(|l| Some(*l) != source) {
            self.command(link, &format!("UMSG {from} {to} {text}"));
        }
        let own = |(id, u): (&u64, &User)| (u.via.is_none() && same(&u.name, to)).then_some(*id);
        for link in self.users.iter().filter_map(own).collect::<Vec<_>>() {
            self.show_private(now, link, from, text);
        }
    }

    /// Somebody has set or removed a topic. Older ones than that of the channel do not count.
    fn set_topic(
        &mut self,
        now: Clock,
        source: Option<LinkId>,
        (user, host): (&str, &str),
        channel: i32,
        text: &str,
        time: i64,
    ) {
        if self.channel_users(channel) == 0 {
            return;
        }
        let c = self.channels.entry(channel).or_default();
        let text = text::cut(if text == "@" { "" } else { text }, MAX_TEXT);
        if let Some((old, _, since)) = &c.topic
            && (time < *since || (old == text && source.is_some()))
        {
            return;
        }
        // (kept without text, so that nobody brings back the old one)
        c.topic = Some((text.into(), user.into(), time));
        let command = format!("TOPI {user} {host} {time} {channel} {text}");
        self.pass_on(source, command.trim_end());
        let head = format!("*** ({}) {user}@{host}", now.show(time));
        let text = match text {
            "" => format!("{head} removed the topic of channel {channel}.\r"),
            t => format!("{head} set the topic of channel {channel}:\r    {t}\r"),
        };
        for link in self.listeners(channel) {
            self.notice(link, &text);
        }
    }

    /// Somebody (`from`) has made `user` operator of a channel; -1: of the servers.
    fn set_op(&mut self, now: Clock, source: Option<LinkId>, from: &str, channel: i32, user: &str) {
        let mut new = false;
        for u in self.users.values_mut().filter(|u| same(&u.name, user)) {
            if channel < 0 {
                new |= !std::mem::replace(&mut u.operator, true);
            }
            for m in u.on.iter_mut().filter(|m| m.channel == channel) {
                new |= !std::mem::replace(&mut m.op, true);
            }
        }
        if !new {
            return;
        }
        self.pass_on(source, &format!("OPER {from} {channel} {user}"));
        if channel >= 0 && !same(from, SERVER) {
            let text = format!(
                "*** ({}) {from} made {user} an operator of channel {channel}.\r",
                now.now()
            );
            for link in self.listeners(channel) {
                self.notice(link, &text);
            }
        }
    }

    /// The flags of a channel become others.
    fn set_mode(&mut self, now: Clock, source: Option<LinkId>, by: &str, channel: i32, mode: &str) {
        if channel <= 0 || self.channel_users(channel) == 0 {
            return;
        }
        let c = self.channels.entry(channel).or_default();
        if !c.change(mode) {
            return;
        }
        let flags = c.flags.clone();
        self.pass_on_to(source, 'm', &mode_command(channel, &flags));
        let shown = if flags.is_empty() { "none".into() } else { format!("+{flags}") };
        let text =
            format!("*** ({}) {by} set the modes of channel {channel}: {shown}\r", now.now());
        for link in self.listeners(channel) {
            self.notice(link, &text);
        }
    }
}

fn mode_command(channel: i32, flags: &str) -> String {
    let off: String = FLAGS.chars().filter(|f| !flags.contains(*f)).collect();
    let off = if off.is_empty() { off } else { format!("-{off}") };
    let on = if flags.is_empty() { String::new() } else { format!("+{flags}") };
    format!("MODE {channel} {off}{on}")
}

#[cfg(test)]
mod tests;
