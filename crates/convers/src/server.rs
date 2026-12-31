//! The links to other servers.
//!
//! A command is `/`, the bytes FF 80, a word of four letters and its fields. The server that
//! has called says its name first (`HOST`), the other one answers with its own; then each tells
//! the other everything it knows.

use crate::text::{cut, from_bytes};
use crate::{
    Action, Clock, Convers, End, Host, LinkId, MAX_CHANNEL, MAX_HOSTS, MAX_LOGINS, MAX_TEXT,
    MAX_USERS, Member, REMOTE, Role, SERVER, User, is_host, is_name, mode_command, same,
};

/// What this server can: away (`A`), destinations, modes, the time of the links, `UDAT`. The
/// ones of (X)NET.
const FACILITIES: &str = "Admpu";
/// So long the other side has for its `HOST` (ms).
const GREETING: u64 = 180_000;
/// The next measurement comes after so many times the measured time, within these (ms).
const PING_FACTOR: u64 = 60;
const PING_LEAST: u64 = 120_000;
const PING_MOST: u64 = 7_200_000;
/// A link whose measurement stays without an answer for so long is dead (ms).
const PING_LOST: u64 = 7_300_000;
/// A longer time (s) is a mistake.
const MAX_TIME: u32 = 20_000;
/// Both sides have called each other if the second link comes so soon after the first (ms).
const CROSSED: u64 = 120_000;
/// The ways a question for the route goes at most.
const MAX_HOPS: u32 = 99;

/// Another server at the end of a link.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Server {
    /// CR over radio, LF over TCP.
    pub line_end: u8,
    /// This side has called.
    pub called: bool,
    /// Its `HOST` has come.
    pub up: bool,
    pub since: u64,
    pub host: String,
    pub software: String,
    pub facilities: String,
    /// The time to it (s) as measured here (doubled, for the average) and there.
    pub own: Option<u32>,
    other: Option<u32>,
    /// When the last measurement has begun, if it has no answer yet, and when the next does.
    asked: Option<u64>,
    next: u64,
}

impl Server {
    pub fn time(&self) -> u32 {
        let own = self.own.unwrap_or(1);
        self.other.map_or(own, |o| own.midpoint(o)).max(1)
    }
}

/// The next word of the fields; the rest goes on without it.
fn word<'a>(rest: &mut &'a str) -> &'a str {
    let s = rest.trim_start_matches(' ');
    let (first, after) = s.split_once(' ').unwrap_or((s, ""));
    *rest = after;
    first
}

fn channel(word: &str) -> Option<i32> {
    word.parse::<i32>().ok().filter(|c| (0..=MAX_CHANNEL).contains(c))
}

/// A sender without the nickname some servers put behind the name.
fn plain(name: &str) -> &str {
    name.split(':').next().unwrap_or(name).trim_start_matches('~')
}

/// The time a server tells; one that cannot be is now.
fn time_told(time: i64, now: Clock) -> i64 {
    if (1..=now.unix).contains(&time) { time } else { now.unix }
}

/// A personal text; "@" stands for none.
fn personal(text: &str) -> String {
    let text = text.trim().trim_start_matches('~');
    cut(if text == "@" { "" } else { text }, MAX_TEXT).to_string()
}

fn or_at(text: &str) -> &str {
    if text.is_empty() { "@" } else { text }
}

impl Convers {
    /// A link to another server is there. `called`: this side has called.
    pub fn connect_server(&mut self, now: Clock, link: LinkId, called: bool, line_end: u8) {
        self.begin(now);
        let server = Server {
            line_end,
            called,
            up: false,
            since: now.ms,
            host: String::new(),
            software: String::new(),
            facilities: String::new(),
            own: None,
            other: None,
            asked: None,
            next: now.ms + GREETING,
        };
        self.links.insert(link, Role::Server(server));
        if called {
            self.command(link, &self.host_command());
        }
    }

    fn host_command(&self) -> String {
        format!("HOST {} {} {FACILITIES}", self.host, self.software)
    }

    /// Whether the line is one of a server that says its name.
    pub fn is_greeting(line: &[u8]) -> bool {
        const HOST: &[u8] = b"/\xFF\x80HOST ";
        line.windows(HOST.len()).any(|w| w.eq_ignore_ascii_case(HOST))
    }

    fn server(&mut self, link: LinkId) -> Option<&mut Server> {
        match self.links.get_mut(&link) {
            Some(Role::Server(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn server_line(&mut self, now: Clock, link: LinkId, line: &[u8]) {
        // (behind the prompt of a node the first one is not at the start)
        let Some(at) = line.windows(3).position(|w| w == b"/\xFF\x80") else { return };
        let up = self.server(link).is_some_and(|s| s.up);
        if at > 0 && up {
            return;
        }
        let line = from_bytes(&line[at + 3..]);
        let mut rest = line.as_str();
        let command = word(&mut rest).to_ascii_uppercase();
        if !up {
            if command == "HOST" {
                self.host(now, link, rest);
            }
            return;
        }
        match command.as_str() {
            "HOST" => {}
            "DEST" => self.dest(now, link, rest),
            "USER" => self.user(now, link, rest, false),
            "OBSV" => self.user(now, link, rest, true),
            "UDAT" => self.udat(now, link, rest),
            "AWAY" => self.away(now, link, rest),
            "CMSG" => {
                let from = plain(word(&mut rest));
                if let Some(c) = channel(word(&mut rest)).filter(|_| is_name(from)) {
                    self.say_channel(Some(link), from, c, rest);
                }
            }
            "UMSG" => {
                let (from, to) = (plain(word(&mut rest)), plain(word(&mut rest)));
                if is_name(from) && is_name(to) {
                    self.say_user(now, Some(link), from, to, rest);
                }
            }
            "INVI" => {
                let (from, to) = (plain(word(&mut rest)), plain(word(&mut rest)));
                if let Some(c) = channel(word(&mut rest)).filter(|_| is_name(from) && is_name(to)) {
                    self.invite(now, Some(link), from, to, c);
                }
            }
            "TOPI" => {
                let (user, host) = (plain(word(&mut rest)), word(&mut rest));
                let time = time_told(word(&mut rest).parse().unwrap_or(0), now);
                if let Some(c) = channel(word(&mut rest)).filter(|_| is_name(user) && is_host(host))
                {
                    self.set_topic(now, Some(link), (user, host), c, rest.trim(), time);
                }
            }
            "MODE" => {
                if let Some(c) = channel(word(&mut rest)) {
                    let by = self.server(link).map(|s| s.host.clone()).unwrap_or_default();
                    self.set_mode(now, Some(link), &by, c, rest);
                }
            }
            "OPER" => {
                let from = plain(word(&mut rest));
                let c = word(&mut rest).parse::<i32>().ok();
                let user = plain(word(&mut rest));
                if let Some(c) = c.filter(|c| (-1..=MAX_CHANNEL).contains(c) && is_name(user)) {
                    self.set_op(
                        now,
                        Some(link),
                        if from.is_empty() { SERVER } else { from },
                        c,
                        user,
                    );
                }
            }
            "PING" => {
                let own = self.server(link).and_then(|s| s.own).unwrap_or(0);
                self.command(link, &format!("PONG {own}"));
            }
            "PONG" => self.pong(now, link, rest),
            "ROUT" => {
                let (dest, user) = (word(&mut rest), plain(word(&mut rest)));
                let hops = word(&mut rest).parse::<u32>().unwrap_or(0).min(MAX_HOPS);
                self.route(now, dest, user, hops);
            }
            "SYSI" => {
                let (user, host) = (plain(word(&mut rest)), word(&mut rest));
                self.system_info(now, Some(link), user, host);
            }
            "LINK" => {
                let (user, host) = (plain(word(&mut rest)), word(&mut rest));
                self.link_info(now, Some(link), user, host);
            }
            "LOOP" => self.close(link, End::Loop),
            // new commands get through servers that do not know them
            _ => {
                let line = format!("{command} {rest}");
                self.pass_on(Some(link), line.trim_end());
            }
        }
    }

    /// Ends the link from this side.
    fn close(&mut self, link: LinkId, why: End) {
        self.gone(self.clock, link);
        self.actions.push(Action::End { link, why });
    }

    fn looped(&mut self, link: LinkId, host: &str) {
        self.command(link, &format!("LOOP {host}"));
        self.close(link, End::Loop);
    }

    /// `HOST name [software [facilities]]`
    fn host(&mut self, now: Clock, link: LinkId, mut rest: &str) {
        let (name, software, facilities) =
            (word(&mut rest).to_string(), word(&mut rest).to_string(), word(&mut rest).to_string());
        if !is_host(&name) {
            return self.close(link, End::Closed);
        }
        if same(&name, &self.host) {
            return self.looped(link, &name);
        }
        // the same server a second time: the link from before is dead, unless both have called
        // each other; then the call of the one whose name comes first counts, on both sides
        let old = self.links.iter().find_map(|(&id, r)| match r {
            Role::Server(s) if s.up && same(&s.host, &name) => Some((id, s.called, s.since)),
            _ => None,
        });
        let called = self.server(link).is_some_and(|s| s.called);
        if let Some((id, old_called, since)) = old {
            let crossed = called != old_called && now.ms < since + CROSSED;
            let first = self.host.to_ascii_lowercase() < name.to_ascii_lowercase();
            if crossed && called != first {
                return self.close(link, End::Closed);
            }
            self.close(id, End::Closed);
        }
        // it is there over another server: this link would close a loop, but may be needed once
        // that way has ended
        if self.hosts.contains_key(&name.to_ascii_lowercase()) {
            return self.close(link, End::Closed);
        }
        if !called {
            self.command(link, &self.host_command());
        }
        self.tell_all(link, &facilities);
        let Some(s) = self.server(link) else { return };
        (s.up, s.since, s.next) = (true, now.ms, now.ms);
        s.host.clone_from(&name);
        s.software.clone_from(&software);
        s.facilities = facilities;
        self.add_host(link, &name, 0, &software);
    }

    /// Everything a server that has just come gets to know.
    fn tell_all(&mut self, link: LinkId, facilities: &str) {
        let knows = |f: char| facilities.contains(f);
        let mut lines = Vec::new();
        if knows('d') {
            let mut hosts: Vec<(u32, &Host)> =
                self.hosts.values().map(|h| (self.time_to(h), h)).collect();
            hosts.sort_by_key(|(t, _)| *t);
            lines.extend(hosts.iter().map(|(t, h)| format!("DEST {} {t} {}", h.name, h.software)));
        }
        for u in self.users.values() {
            let word = if u.observer { "OBSV" } else { "USER" };
            for m in &u.on {
                lines.push(format!(
                    "{word} {} {} {} -1 {} {}",
                    u.name,
                    u.host,
                    m.since,
                    m.channel,
                    or_at(&u.personal)
                ));
                if m.op {
                    lines.push(format!("OPER {SERVER} {} {}", m.channel, u.name));
                }
            }
            if u.operator {
                lines.push(format!("OPER {SERVER} -1 {}", u.name));
            }
            if let Some((text, since)) = &u.away {
                lines.extend(away_command(facilities, &u.name, &u.host, *since, text));
            }
        }
        for (&number, c) in &self.channels {
            if !c.flags.is_empty() && knows('m') {
                lines.push(mode_command(number, &c.flags));
            }
            if let Some((text, by, time)) = &c.topic
                && !text.is_empty()
            {
                lines.push(format!("TOPI {by} {} {time} {number} {text}", self.host));
            }
        }
        for l in lines {
            self.command(link, &l);
        }
    }

    // -----------------------------------------------------------------------------------------
    // The other servers

    /// The time to a server (s).
    pub(crate) fn time_to(&self, h: &Host) -> u32 {
        let link = match self.links.get(&h.via) {
            Some(Role::Server(s)) => s.time(),
            _ => 1,
        };
        h.beyond.saturating_add(link).min(MAX_TIME)
    }

    fn add_host(&mut self, link: LinkId, name: &str, beyond: u32, software: &str) {
        let key = name.to_ascii_lowercase();
        let software: String = software.chars().take(8).collect();
        let h = Host { name: name.into(), via: link, beyond, software, told: 0 };
        let old = self.hosts.insert(key.clone(), h);
        if let (Some(old), Some(h)) = (old, self.hosts.get_mut(&key)) {
            h.told = old.told;
            if h.software.is_empty() {
                h.software = old.software;
            }
        }
        self.tell_time(&key);
    }

    /// Tells the others the time to a server if it has changed by more than an eighth.
    fn tell_time(&mut self, key: &str) {
        let Some(h) = self.hosts.get(key) else { return };
        let time = self.time_to(h);
        if h.told != 0 && time.abs_diff(h.told) <= h.told / 8 {
            return;
        }
        let command = format!("DEST {} {time} {}", h.name, h.software);
        let via = h.via;
        if let Some(h) = self.hosts.get_mut(key) {
            h.told = time;
        }
        self.pass_on_to(Some(via), 'd', command.trim_end());
    }

    /// Whether the link may tell of the host; if not it has been ended.
    fn is_behind(&mut self, link: LinkId, host: &str) -> bool {
        let elsewhere = |h: &Host| h.via != link;
        let known = self.hosts.get(&host.to_ascii_lowercase());
        if same(host, &self.host) || known.is_some_and(elsewhere) {
            self.looped(link, host);
            return false;
        }
        true
    }

    /// Whether there is room for the host; it may be known already.
    fn takes_host(&self, host: &str) -> bool {
        self.hosts.len() < MAX_HOSTS || self.hosts.contains_key(&host.to_ascii_lowercase())
    }

    /// `DEST host time [software]`; time 0: it is gone.
    fn dest(&mut self, now: Clock, link: LinkId, mut rest: &str) {
        let (host, time) = (word(&mut rest), word(&mut rest));
        let (Ok(time), software) = (time.parse::<u32>(), word(&mut rest)) else { return };
        if !is_host(host) {
            return;
        }
        if time == 0 {
            // (a loop is none if both go: the way from before has ended there, too)
            let neighbour = self.server(link).is_some_and(|s| same(&s.host, host));
            let key = host.to_ascii_lowercase();
            if !neighbour && self.hosts.get(&key).is_some_and(|h| h.via == link) {
                let me = self.server(link).map(|s| s.host.clone()).unwrap_or_default();
                self.lose(now, vec![key], &format!("{me}<>{host}"));
            }
            return;
        }
        if self.is_behind(link, host) && self.takes_host(host) {
            self.add_host(link, host, time.min(MAX_TIME), software);
        }
    }

    /// Hosts can no longer be reached: their users have left.
    fn lose(&mut self, now: Clock, keys: Vec<String>, why: &str) {
        let mut left = Vec::new();
        for key in keys {
            let Some(h) = self.hosts.remove(&key) else { continue };
            let of = |u: &User| u.via == Some(h.via) && same(&u.host, &h.name);
            let ids: Vec<u64> =
                self.users.iter().filter(|(_, u)| of(u)).map(|(id, _)| *id).collect();
            for id in ids {
                let Some(u) = self.users.remove(&id) else { continue };
                for m in &u.on {
                    self.pass_on(
                        Some(h.via),
                        &format!("USER {} {} {} {} -1 {why}", u.name, u.host, now.unix, m.channel),
                    );
                    left.push((m.channel, u.name.clone()));
                }
            }
            self.pass_on_to(Some(h.via), 'd', &format!("DEST {} 0", h.name));
        }
        left.sort();
        left.dedup();
        for of_channel in left.chunk_by(|a, b| a.0 == b.0) {
            let channel = of_channel[0].0;
            let names: Vec<&str> = of_channel.iter().map(|(_, n)| n.as_str()).collect();
            let head = format!("*** ({}) {why}, gone from channel {channel}:\r   ", now.now());
            for link in self.listeners(channel) {
                self.wrapped_notice(link, &head, &names.join(" "));
            }
            self.sweep(channel);
        }
    }

    pub(crate) fn server_gone(&mut self, now: Clock, link: LinkId, s: &Server) {
        let mut keys: Vec<String> =
            self.hosts.iter().filter(|(_, h)| h.via == link).map(|(k, _)| k.clone()).collect();
        // the farthest first, as a tree falls
        keys.sort_by_key(|k| *k == s.host.to_ascii_lowercase());
        self.lose(now, keys, &format!("{}<>{}", self.host, s.host));
        self.users.retain(|_, u| u.via != Some(link));
    }

    // -----------------------------------------------------------------------------------------
    // Users of other servers

    /// `USER user host time from to [text]`
    fn user(&mut self, now: Clock, link: LinkId, mut rest: &str, observer: bool) {
        let (name, host) = (plain(word(&mut rest)), word(&mut rest));
        let time = time_told(word(&mut rest).parse().unwrap_or(0), now);
        let (from, to) = (channel(word(&mut rest)), channel(word(&mut rest)));
        if !is_name(name) || !is_host(host) || (from, to) == (None, None) {
            return;
        }
        if from.is_none() {
            if !self.is_behind(link, host) || !self.takes_host(host) {
                return;
            }
            if !self.hosts.contains_key(&host.to_ascii_lowercase()) {
                let beyond = self.server(link).map_or(1, |s| s.time());
                self.add_host(link, host, beyond, "");
            }
        }
        let id = self.users.iter().find(|(_, u)| u.via == Some(link) && u.is(name, host));
        let id = id.map(|(id, _)| *id);
        let text = rest.trim();
        let word = if observer { "OBSV" } else { "USER" };
        let shown = |c: Option<i32>| c.unwrap_or(-1);
        let command = format!("{word} {name} {host} {time} {} {} {text}", shown(from), shown(to));
        match (from, to) {
            (None, Some(to)) => {
                let full = match id.and_then(|id| self.users.get(&id)) {
                    Some(u) => u.on.len() >= MAX_LOGINS,
                    None => self.users.len() >= MAX_USERS,
                };
                if full {
                    return;
                }
                let id = id.unwrap_or_else(|| {
                    self.numbers += 1;
                    REMOTE | self.numbers
                });
                let u = self.users.entry(id).or_default();
                (u.name, u.host, u.via) = (name.into(), host.into(), Some(link));
                u.since = if u.on.is_empty() { time } else { u.since.min(time) };
                u.observer = observer;
                u.on.push(Member { channel: to, op: false, since: time });
                if !text.is_empty() {
                    u.personal = personal(text);
                }
                let text = u.personal.clone();
                self.channels.entry(to).or_default();
                self.show_join(now, link, time, (name, host), to, &text);
            }
            (Some(from), None) => {
                let Some(u) = id.and_then(|id| self.users.get_mut(&id)) else { return };
                let Some(i) = u.login_on(from, time) else { return };
                u.on.remove(i);
                match u.on.iter().map(|m| m.since).min() {
                    Some(oldest) => u.since = oldest,
                    None => self.users.retain(|i, _| Some(*i) != id),
                }
                self.show_leave(now, link, time, (name, host), from, text);
                self.sweep(from);
            }
            (Some(from), Some(to)) => {
                let Some(u) = id.and_then(|id| self.users.get_mut(&id)) else { return };
                let new = personal(text);
                let moved = from != to;
                if !moved && u.personal == new {
                    return;
                }
                if !text.is_empty() || !moved {
                    u.personal.clone_from(&new);
                }
                if !moved {
                    self.show_personal(now, link, (name, host), from, &new);
                } else {
                    let Some(i) = u.login_on(from, time) else { return };
                    (u.on[i].channel, u.on[i].op) = (to, false);
                    let text = u.personal.clone();
                    self.channels.entry(to).or_default();
                    self.show_leave(
                        now,
                        link,
                        time,
                        (name, host),
                        from,
                        &format!("to channel {to}"),
                    );
                    self.show_join(now, link, time, (name, host), to, &text);
                    self.sweep(from);
                }
            }
            (None, None) => {}
        }
        self.pass_on(Some(link), command.trim_end());
    }

    /// `UDAT user host [text]`
    fn udat(&mut self, now: Clock, link: LinkId, mut rest: &str) {
        let (name, host, text) = (plain(word(&mut rest)), word(&mut rest), rest.trim());
        let mut found = None;
        for u in self.users.values_mut().filter(|u| u.via == Some(link) && u.is(name, host)) {
            let new = personal(text);
            if u.personal != new {
                found = u.on.first().map(|m| m.channel);
                u.personal = new;
            }
        }
        if let Some(c) = found {
            self.show_personal(now, link, (name, host), c, &personal(text));
            self.pass_on_to(Some(link), 'u', &format!("UDAT {name} {host} {}", or_at(text)));
        }
    }

    /// `AWAY user host [channel] time [text]`
    fn away(&mut self, now: Clock, link: LinkId, mut rest: &str) {
        let (name, host) = (plain(word(&mut rest)), word(&mut rest));
        let mut time = word(&mut rest).parse::<i64>().unwrap_or(0);
        if (1..=i64::from(MAX_CHANNEL)).contains(&time) {
            time = word(&mut rest).parse().unwrap_or(0);
        }
        let time = time_told(time, now);
        let text = cut(rest.trim(), MAX_TEXT);
        let mut found = false;
        for u in self.users.values_mut().filter(|u| u.via == Some(link) && u.is(name, host)) {
            let new = (!text.is_empty()).then(|| (text.to_string(), time));
            found |= u.away.as_ref().map(|a| &a.0) != new.as_ref().map(|a| &a.0);
            u.away = new;
        }
        if found {
            self.spread_away(now, link, (name, host), time, text);
        }
    }

    /// Somebody is away or back again.
    pub(crate) fn spread_away(
        &mut self,
        now: Clock,
        source: LinkId,
        (name, host): (&str, &str),
        time: i64,
        text: &str,
    ) {
        for link in self.neighbours(Some(source)) {
            let facilities = self.server(link).map(|s| s.facilities.clone()).unwrap_or_default();
            if let Some(c) = away_command(&facilities, name, host, time, text) {
                self.command(link, &c);
            }
        }
        self.show_away(now, source, (name, host), time, text);
    }

    // -----------------------------------------------------------------------------------------
    // The time of the links, questions

    fn pong(&mut self, now: Clock, link: LinkId, mut rest: &str) {
        let other = word(&mut rest).parse::<i64>().unwrap_or(-1);
        let Some(s) = self.server(link) else { return };
        let Some(asked) = s.asked.take() else { return };
        let measured = (now.ms.saturating_sub(asked)).div_ceil(1000).max(1);
        let measured = u32::try_from(measured).unwrap_or(MAX_TIME).min(MAX_TIME);
        s.own = Some(s.own.map_or(measured, |o| (3 * o + measured).div_ceil(4)));
        s.other = u32::try_from(other).ok().filter(|t| (1..=MAX_TIME).contains(t));
        s.next = now.ms + (u64::from(s.time()) * PING_FACTOR * 1000).clamp(PING_LEAST, PING_MOST);
        let keys: Vec<String> =
            self.hosts.iter().filter(|(_, h)| h.via == link).map(|(k, _)| k.clone()).collect();
        for k in keys {
            self.tell_time(&k);
        }
    }

    /// Does what is due. Returns when it wants to be called again at the latest (ms).
    pub fn poll(&mut self, now: Clock) -> Option<u64> {
        self.begin(now);
        let mut next: Option<u64> = None;
        for link in self.links.keys().copied().collect::<Vec<_>>() {
            let Some(s) = self.server(link) else { continue };
            if s.next <= now.ms {
                if !s.up || s.asked.is_some() {
                    self.close(link, End::Closed);
                    continue;
                }
                if !s.facilities.contains('p') {
                    s.next = now.ms + PING_MOST;
                } else {
                    s.asked = Some(now.ms);
                    s.next = now.ms + PING_LOST;
                    self.command(link, "PING");
                }
            }
            let due = self.server(link).map(|s| s.next);
            next = next.into_iter().chain(due).min();
        }
        next
    }

    /// The way to a server, told to `user` by each one on it.
    pub(crate) fn route(&mut self, now: Clock, dest: &str, user: &str, hops: u32) {
        let me = self.host.clone();
        let found = self.hosts.get(&dest.to_ascii_lowercase()).map(|h| (h.name.clone(), h.via));
        let text = match &found {
            _ if same(dest, &me) => format!("*** route: {me}"),
            None => format!("*** route: {me} -> {dest}: unknown"),
            Some((name, via)) => {
                let next = self.server(*via).map(|s| s.host.clone()).unwrap_or_default();
                match same(&next, name) {
                    true => format!("*** route: {me} -> {name}"),
                    false => format!("*** route: {me} -> {next} -> {name}"),
                }
            }
        };
        self.say_user(now, None, SERVER, user, &text);
        if let Some((name, via)) = found
            && hops > 0
        {
            self.command(via, &format!("ROUT {name} {user} {}", hops - 1));
        }
    }

    pub(crate) fn system_info(
        &mut self,
        now: Clock,
        source: Option<LinkId>,
        user: &str,
        host: &str,
    ) {
        let all = same(host, "all");
        if all || same(host, &self.host) {
            let up = airtext::span(self.uptime(now));
            let text = format!("*** {}: {}, up {up}", self.host, self.software);
            self.say_user(now, None, SERVER, user, &text);
        }
        let command = format!("SYSI {user} {host}");
        if all {
            self.pass_on(source, &command);
        } else {
            self.pass_towards(source, host, &command);
        }
    }

    /// The links of a server, told to `user`.
    pub(crate) fn link_info(&mut self, now: Clock, source: Option<LinkId>, user: &str, host: &str) {
        if same(host, &self.host) {
            for l in self.links_text(now).split('\r').filter(|l| !l.is_empty()) {
                self.say_user(now, None, SERVER, user, l);
            }
        } else {
            self.pass_towards(source, host, &format!("LINK {user} {host}"));
        }
    }

    fn pass_towards(&mut self, source: Option<LinkId>, host: &str, command: &str) {
        let via = self.hosts.get(&host.to_ascii_lowercase()).map(|h| h.via);
        if let Some(via) = via.filter(|v| Some(*v) != source) {
            self.command(via, command);
        }
    }
}

/// `AWAY` in the form the other server reads: older ones expect a channel, which none uses.
fn away_command(facilities: &str, name: &str, host: &str, time: i64, text: &str) -> Option<String> {
    let old = match (facilities.contains('A'), facilities.contains('a')) {
        (true, _) => "",
        (false, true) => "69 ",
        _ => return None,
    };
    Some(format!("AWAY {name} {host} {old}{time} {text}").trim_end().to_string())
}
