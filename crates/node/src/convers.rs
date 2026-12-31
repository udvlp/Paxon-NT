//! The convers of the node ([`::convers::Convers`]): visitors enter it with CONVERS at the prompt,
//! and the settings name the servers of other nodes it is joined with. Those are called over
//! AX.25, over which they may call as well, or over TCP.

use std::collections::BTreeMap;

use ::convers::{Action as Does, Clock as Time, Convers, End, LinkCommand};
use ax25::{Callsign, Digi};

use crate::config::ConversLink;
use crate::{Action, Change, Clock, ConversProfile, LinkId, Neighbour, Node, Port, QUEUE, Role};

/// The first calls go out so long after the start (ms), when there are routes; the partner
/// whose call comes later in the alphabet waits longer, so that not both call at once.
const FIRST: u64 = 15_000;
const SECOND: u64 = 75_000;
/// A call that has failed is made again after this time, doubled each time (ms).
const RETRY: u64 = 75_000;
const RETRY_MOST: u64 = 3_600_000;
/// A partner over which a loop has closed is left alone for so long (ms).
const LOOPED: u64 = 1_800_000;
/// A link that has been up for so long has worked (ms).
const WORKED: u64 = 600_000;
/// Without a way to the partner it is looked for again after (ms).
const NO_WAY: u64 = 60_000;
/// Longer lines of other servers are cut.
const MAX_LINE: usize = 2048;
/// Frames waiting for a user, from which on what others write is lost, and for another server:
/// then the link ends.
const MAX_USER: usize = 100;
const MAX_SERVER: usize = 4000;

/// The convers and the partners of the settings.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Chat {
    pub convers: Convers,
    partners: BTreeMap<String, Partner>,
}

/// A server of the settings, by its line there.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Partner {
    /// The link this side has set up.
    link: Option<LinkId>,
    /// When it is called next (ms).
    next: u64,
    /// The waiting time after the next failure.
    wait: u64,
}

impl Partner {
    /// Called again soon, not as one that has failed.
    fn soon(now: Clock) -> Partner {
        Partner { link: None, next: now.ms + FIRST, wait: RETRY }
    }
}

/// A link to another server.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Relay {
    /// The partner of the settings it was set up for; None: the other side has called.
    partner: Option<String>,
    /// What has come of the next line.
    input: Vec<u8>,
}

/// What the time of day is ahead of UTC (s).
pub(crate) fn offset(now: Clock) -> i64 {
    let local = now.wall.duration_since(jiff::civil::date(1970, 1, 1).at(0, 0, 0, 0)).as_secs();
    // (the two clocks are not read at the same moment)
    const QUARTER: i64 = 900;
    (local - now.unix + QUARTER / 2).div_euclid(QUARTER) * QUARTER
}

pub(crate) fn clock(now: Clock) -> Time {
    Time { ms: now.ms, unix: now.unix, offset: offset(now) }
}

impl Node {
    /// The settings may have changed.
    pub(crate) fn configure_convers(&mut self, now: Clock) {
        let name = self.config.call().map(|c| c.to_string().to_ascii_lowercase());
        // servers show eight characters of it; without the build, as another one has the links to
        // the partners set up anew (`Convers::set_name`)
        let version = &self.config.version;
        let release = version.rsplit_once('.').map_or(version.as_str(), |(r, _)| r);
        let software = format!("pax-{release}");
        self.chat.convers.set_name(clock(now), &name.unwrap_or_default(), &software);
        let me = self.config.call().unwrap_or_default();
        let mut old = std::mem::take(&mut self.chat.partners);
        for l in self.config.convers.iter().filter(|_| self.config.call().is_some()) {
            let later = matches!(l, ConversLink::Station { call, .. } if *call < me);
            let next = now.ms + if later { SECOND } else { FIRST };
            let key = l.to_string();
            let p = old.remove(&key).unwrap_or(Partner { link: None, next, wait: RETRY });
            self.chat.partners.insert(key, p);
        }
        for link in old.into_values().filter_map(|p| p.link) {
            self.drop_relay(now, link);
        }
        // those who have called and are no partners any more
        let strange = |(&id, l): (&LinkId, &crate::Link)| {
            let Role::Relay(Relay { partner: None, .. }) = &l.role else { return None };
            (!self.is_partner(l.peer)).then_some(id)
        };
        for link in self.links.iter().filter_map(strange).collect::<Vec<_>>() {
            self.drop_relay(now, link);
        }
        self.run_convers(now);
    }

    /// Takes over what visitors have set in the convers ([`Node::take_convers_profiles`]), as
    /// kept by the last program.
    pub fn restore_convers_profiles(&mut self, now: Clock, profiles: Vec<ConversProfile>) {
        self.chat.convers.restore_profiles(clock(now), profiles);
    }

    /// What visitors have set in the convers, for the next time, if it has changed since.
    pub fn take_convers_profiles(&mut self) -> Option<Vec<ConversProfile>> {
        self.chat.convers.take_profiles()
    }

    /// Whether [`Node::take_convers_profiles`] has something.
    pub fn convers_profiles_changed(&self) -> bool {
        self.chat.convers.profiles_changed()
    }

    /// Whether the settings have the convers of this station as a partner.
    pub(crate) fn is_partner(&self, peer: Callsign) -> bool {
        self.config
            .convers
            .iter()
            .any(|l| matches!(l, ConversLink::Station { call, .. } if call.call() == peer.call()))
    }

    fn drop_relay(&mut self, now: Clock, link: LinkId) {
        self.chat.convers.gone(clock(now), link.0);
        self.end(link, false);
    }

    /// `CONVERS [channel]`, or a server that says its name: the visitor on `link` goes into the
    /// convers.
    pub(crate) fn enter_convers(&mut self, now: Clock, link: LinkId, channel: i32) {
        let Some(peer) = self.links.get(&link).map(|l| l.peer) else { return };
        if self.is_partner(peer) {
            // its first line is not to stand behind the prompt
            self.say(link, "\r");
            let Some(l) = self.links.get_mut(&link) else { return };
            let ahead = l.session().map(|s| std::mem::take(&mut s.ahead)).unwrap_or_default();
            l.role = Role::Relay(Relay::default());
            // (the visitor may have been held)
            self.actions.push(Action::SetRoom { link, frames: QUEUE });
            self.chat.convers.connect_server(clock(now), link.0, false, b'\r');
            return self.relayed(now, link, &ahead);
        }
        if let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) {
            s.convers = true;
        }
        self.chat.convers.login(clock(now), link.0, peer.call(), channel);
        self.run_convers(now);
    }

    /// A line of a visitor in the convers. The links belong to the settings: a sysop changes
    /// them here as well.
    pub(crate) fn convers_line(&mut self, now: Clock, link: LinkId, line: &[u8]) {
        // straight on into the mailbox
        let word = String::from_utf8_lossy(line).trim().to_ascii_lowercase();
        if self.has_mailbox() && matches!(word.as_str(), "/mail" | "/bbs") {
            self.to_mail = Some(link);
            self.chat.convers.line(clock(now), link.0, b"/quit");
            return self.run_convers(now);
        }
        let command = LinkCommand::of(line);
        let sysop = self.is_sysop(link);
        let new = match &command {
            Some(LinkCommand::Named(name)) if sysop => self.new_partner(name),
            _ => None,
        };
        let change = match &command {
            Some(LinkCommand::Named(_)) if new.is_some() => new.map(Change::Partner),
            None | Some(LinkCommand::Show | LinkCommand::Named(_)) => {
                self.chat.convers.line(clock(now), link.0, line);
                self.run_convers(now);
                if command == Some(LinkCommand::Show) && sysop && !self.config.convers.is_empty() {
                    let text = self.convers_text();
                    self.say(link, &text);
                    self.empty_line(link);
                }
                return;
            }
            Some(_) if !sysop => {
                return self.say(link, "*** sysop only: /quit, SYSOP, and CONVERS again\r");
            }
            Some(LinkCommand::Add(place)) => ConversLink::typed(place).map(Change::Partner),
            Some(LinkCommand::Remove(place)) => {
                let all = place == "-" || place.eq_ignore_ascii_case("all");
                let place = if all { "all" } else { place };
                (!place.is_empty()).then(|| Change::NoPartner(place.into()))
            }
        };
        match change {
            Some(change) => self.ask_change(link, change),
            None => self.say(link, "*** usage: /links + [port:]call [digipeaters] | host[:port]\r"),
        }
    }

    /// The station a sysop names alone, if it can be nothing but a new partner: no server that
    /// is there, whose links are asked for, and none of the settings, whose way would be lost.
    fn new_partner(&self, name: &str) -> Option<ConversLink> {
        let new = ConversLink::typed(name)?;
        let ConversLink::Station { call, .. } = &new else { return None };
        let has = |f: fn(&char) -> bool| call.call().chars().any(|c| f(&c));
        let is_call = has(char::is_ascii_digit) && has(char::is_ascii_alphabetic);
        (is_call && !self.chat.convers.knows_host(name) && !self.is_partner(*call)).then_some(new)
    }

    /// What has come over a link to another server.
    pub(crate) fn relayed(&mut self, now: Clock, link: LinkId, data: &[u8]) {
        for &b in data {
            let Some(Role::Relay(r)) = self.links.get_mut(&link).map(|l| &mut l.role) else {
                return;
            };
            if matches!(b, b'\r' | b'\n') {
                let line = std::mem::take(&mut r.input);
                if !line.is_empty() {
                    self.chat.convers.line(clock(now), link.0, &line);
                }
            } else if r.input.len() < MAX_LINE {
                r.input.push(b);
            }
        }
        self.run_convers(now);
    }

    /// The link to a partner is up.
    pub(crate) fn relay_up(&mut self, now: Clock, link: LinkId) {
        let tcp = self.links.get(&link).is_some_and(|l| l.port == Port::INTERNET);
        if !tcp {
            // for the node there; the server behind it does not know the word
            self.say(link, "convers\r");
        }
        let line_end = if tcp { b'\n' } else { b'\r' };
        self.chat.convers.connect_server(clock(now), link.0, true, line_end);
        self.run_convers(now);
    }

    /// The link of a visitor in the convers or to another server has ended.
    pub(crate) fn convers_gone(&mut self, now: Clock, link: LinkId) {
        self.chat.convers.gone(clock(now), link.0);
        self.run_convers(now);
    }

    /// ... it was one to another server.
    pub(crate) fn relay_down(&mut self, now: Clock, link: LinkId, l: &crate::Link) {
        let Role::Relay(r) = &l.role else { return };
        self.convers_gone(now, link);
        let partner = r.partner.as_ref().and_then(|p| self.chat.partners.get_mut(p));
        if let Some(p) = partner.filter(|p| p.link == Some(link)) {
            p.link = None;
            if l.up && now.ms > l.since + WORKED {
                p.wait = RETRY;
            }
            p.next = p.next.max(now.ms + p.wait);
            p.wait = (p.wait * 2).min(RETRY_MOST);
        }
    }

    /// The partners whose links have got lost with a restart of the program are called again
    /// soon, not as those that have failed.
    pub(crate) fn call_again(&mut self, now: Clock, lost: &[LinkId]) {
        for p in self.chat.partners.values_mut() {
            if p.link.is_some_and(|l| lost.contains(&l)) {
                *p = Partner::soon(now);
            }
        }
    }

    /// Does what the convers wants.
    fn run_convers(&mut self, now: Clock) {
        for a in self.chat.convers.take_actions() {
            match a {
                Does::Send { link, data } => {
                    let id = LinkId(link);
                    let Some(l) = self.links.get(&id) else { continue };
                    let relay = matches!(l.role, Role::Relay(_));
                    match l.out.len() {
                        n if relay && n > MAX_SERVER => {
                            self.chat.convers.gone(clock(now), link);
                            self.end(id, false);
                        }
                        n if !relay && n > MAX_USER => {}
                        _ => self.send_text(id, &data),
                    }
                }
                Does::End { link, why } => {
                    let id = LinkId(link);
                    let Some(l) = self.links.get_mut(&id) else { continue };
                    if let Role::Relay(r) = &l.role {
                        let partner = r.partner.as_ref();
                        if let Some(p) = partner.and_then(|p| self.chat.partners.get_mut(p)) {
                            match why {
                                End::Loop => p.next = now.ms + LOOPED,
                                End::Renewed => *p = Partner::soon(now),
                                End::Quit | End::Closed => {}
                            }
                        }
                        self.end(id, true);
                    } else if let Some(s) = l.session() {
                        s.convers = false;
                        match self.to_mail.take_if(|l| *l == id) {
                            Some(_) => self.enter_mailbox(id, false),
                            None => self.prompt(id),
                        }
                    }
                }
            }
        }
    }

    /// Calls the partners that are due, and lets the convers do what is; when to look again.
    pub(crate) fn poll_convers(&mut self, now: Clock) -> Option<u64> {
        let mut next = self.chat.convers.poll(clock(now));
        self.run_convers(now);
        for l in self.config.convers.clone() {
            let key = l.to_string();
            let there = self.has_called(&l);
            let Some(p) = self.chat.partners.get_mut(&key).filter(|p| p.link.is_none()) else {
                continue;
            };
            if p.next <= now.ms {
                p.next = now.ms + NO_WAY;
                if !there {
                    self.call_partner(now, &l);
                }
            }
            let due = self.chat.partners.get(&key).filter(|p| p.link.is_none()).map(|p| p.next);
            next = next.into_iter().chain(due).min();
        }
        next
    }

    /// Whether the partner has called itself.
    fn has_called(&self, partner: &ConversLink) -> bool {
        let ConversLink::Station { call, .. } = partner else { return false };
        self.links.values().any(|l| {
            matches!(&l.role, Role::Relay(r) if r.partner.is_none())
                && l.peer.call() == call.call()
                && !l.ended
        })
    }

    fn call_partner(&mut self, now: Clock, partner: &ConversLink) {
        let relay =
            || Role::Relay(Relay { partner: Some(partner.to_string()), ..Relay::default() });
        let link = match partner {
            ConversLink::Internet(address) => {
                let link = self.new_link();
                let l = self.link(now, Port::INTERNET, Callsign::default(), relay());
                self.links.insert(link, l);
                self.actions.push(Action::Dial { link, address: address.clone() });
                link
            }
            ConversLink::Station { port, call, via } => {
                let route = match port {
                    Some(n) => self
                        .config
                        .by_number(*n)
                        .map(|p| crate::route::Route { port: p.port, via: via.clone() }),
                    None => self.route(*call, via),
                };
                let (Some(route), Some(node)) = (route, self.config.call()) else { return };
                // under the node's own call the link to the neighbour is there already
                let calls = &self.config.calls;
                let free = |c: &&Callsign| self.config.station(**c).is_none();
                let my = calls.iter().rev().find(free).copied().unwrap_or(node);
                let trunk = Neighbour { port: route.port, call: *call };
                if my == node && self.is_neighbour(trunk) || calls.contains(call) {
                    return;
                }
                let mut path: Vec<Digi> = Vec::new();
                if my != node {
                    path.push(Digi { call: node, repeated: true });
                }
                path.extend(route.via.iter().map(|&call| Digi { call, repeated: false }));
                if path.len() > ax25::MAX_DIGIS {
                    return;
                }
                let link = self.new_link();
                let mut l = self.link(now, route.port, *call, relay());
                l.hop = route.hop(*call);
                self.links.insert(link, l);
                let port = route.port;
                self.actions.push(Action::Connect { link, port, my, peer: *call, via: path });
                link
            }
        };
        if let Some(p) = self.chat.partners.get_mut(&partner.to_string()) {
            p.link = Some(link);
        }
    }

    /// The links to other servers and the partners without one, for the sysop: name, state,
    /// time. The port and the name stand in the columns of LINKS, which this follows.
    pub(crate) fn convers_text(&self) -> String {
        let mut s = String::from("Convers links\r");
        let up = self.chat.convers.servers();
        let name = |link: u64| up.iter().find(|i| i.link == link).filter(|i| !i.host.is_empty());
        let mut line = |port: Option<u32>, label: &str, link: Option<LinkId>| {
            let state = match link.map(|l| name(l.0)) {
                None => "down".to_string(),
                Some(None) => "connecting".to_string(),
                Some(Some(i)) => {
                    let time = i.time.map_or("-".into(), |t| t.to_string());
                    format!("up, {} {}, {time} s, {} hosts", i.host, i.software, i.hosts)
                }
            };
            let port = port.map(|p| p.to_string()).unwrap_or_default();
            s.push_str(&format!("{port:>4} {label:<10} {state}\r"));
        };
        let incoming: Vec<(LinkId, Callsign)> = self
            .links
            .iter()
            .filter(|(_, l)| matches!(&l.role, Role::Relay(r) if r.partner.is_none()))
            .map(|(id, l)| (*id, l.peer))
            .collect();
        for l in &self.config.convers {
            let label = l.to_string();
            let own = self.chat.partners.get(&label).and_then(|p| p.link);
            let called = || match l {
                ConversLink::Station { call, .. } => {
                    incoming.iter().find(|(_, p)| p.call() == call.call()).map(|i| i.0)
                }
                ConversLink::Internet(_) => None,
            };
            let port = match l {
                ConversLink::Station { port, .. } => *port,
                ConversLink::Internet(_) => None,
            };
            let name = port.and_then(|p| label.strip_prefix(&format!("{p}:"))).unwrap_or(&label);
            line(port, name, own.or_else(called));
        }
        s
    }

    /// The channel of a visitor who is in the convers.
    /// The convers server a station is at, by its call without SSID.
    pub(crate) fn convers_host_of(&self, call: &str) -> Option<&str> {
        self.chat.convers.host_of(call)
    }

    pub(crate) fn convers_channel(&self, link: LinkId) -> Option<i32> {
        self.chat.convers.channel_of(link.0)
    }
}
