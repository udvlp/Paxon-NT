//! LOGIN: ports whose stations log in ([`PortConfig::login`]), as the user access over AXUDP,
//! where nothing else proves a callsign. The sysop has entered who may, with a password each.
//! Until then a station gets to the prompt and reads what the node tells there, no more: it
//! connects to nobody, and nobody is called or repeated for it.
//!
//! The password is asked for as that of the sysop (`sysop`). Who has logged in the core knows
//! ([`crate::Input::Logins`]), as the device there tells when a callsign turns up at another address.
//!
//! [`PortConfig::login`]: crate::PortConfig::login

use std::collections::BTreeSet;

use ax25::Callsign;

use crate::commands::Command;
use crate::sysop::{self, Places};
use crate::{Action, Clock, Link, LinkId, MIN_PASSWORD, Node, Port, Role};

/// Who may log in on a port.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    /// In capitals, without an SSID: it holds for all of them.
    pub call: String,
    /// Shorter than [`MIN_PASSWORD`]: they do not get in.
    pub password: Vec<u8>,
}

impl Command {
    /// Whether a station has to log in for it, where stations do: what reaches others, and what
    /// the node keeps for the callsign.
    fn needs_login(self) -> bool {
        matches!(
            self,
            Command::Connect
                | Command::Convers
                | Command::Mail
                | Command::Talk
                | Command::Find
                | Command::Sysop
                | Command::Width
                | Command::Charset
        )
    }
}

impl Node {
    /// Whether stations log in on the port and `station`, the one next to the node, has not.
    pub(crate) fn is_locked(&self, port: Port, station: Callsign) -> bool {
        let login = self.config.port(port).is_some_and(|p| p.login.is_some());
        login && !self.logins.contains(&(port, station))
    }

    pub(crate) fn is_locked_link(&self, link: LinkId) -> bool {
        self.links.get(&link).is_some_and(|l| self.is_locked(l.port, l.hop))
    }

    /// A link that has more than the prompt, although its station is not logged in (any more).
    pub(crate) fn is_beyond_prompt(&self, link: LinkId) -> bool {
        let beyond = |l: &Link| match &l.role {
            Role::Session(s) => l.partner.is_some() || s.convers || s.mail || s.sysop,
            _ => true,
        };
        self.is_locked_link(link) && self.links.get(&link).is_some_and(beyond)
    }

    /// Whether the visitor has to log in before the command, `None`: one of the sysop's own; they
    /// are told so.
    pub(crate) fn asks_for_login(&mut self, link: LinkId, command: Option<Command>) -> bool {
        let locked = command.is_none_or(Command::needs_login) && self.is_locked_link(link);
        if locked {
            self.say(link, "*** LOGIN first\r");
        }
        locked
    }

    fn user(&self, port: Port, call: Callsign) -> Option<&User> {
        let all = self.config.port(port)?.login.as_ref()?;
        let fits = |u: &&User| u.call == call.call() && u.password.len() >= MIN_PASSWORD;
        all.iter().find(fits)
    }

    /// LOGIN: asks for the password of the callsign.
    pub(crate) fn ask_login(&mut self, now: Clock, link: LinkId) {
        let Some(l) = self.links.get(&link) else { return };
        let (port, peer, direct) = (l.port, l.peer, l.hop == l.peer);
        if self.config.port(port).is_none_or(|p| p.login.is_none()) {
            return self.say(link, "*** nobody logs in on this port\r");
        }
        if !self.is_locked_link(link) {
            return self.say(link, "*** ok\r");
        }
        let Some(len) = self.user(port, peer).map(|u| u.password.len()) else {
            let text = format!("*** {} is not registered, ask the sysop\r", peer.call());
            return self.say(link, &text);
        };
        self.login_wrong.retain(|_, w| !w.is_over(now.ms));
        // (a digipeater cannot log in for others)
        if !direct || self.login_wrong.get(peer.call()).is_some_and(|w| w.is_locked()) {
            return self.say(link, "*** not possible\r");
        }
        let places = match self.login_asked.get(peer.call()) {
            Some(p) => *p,
            None => self.draw(len),
        };
        self.login_asked.insert(peer.call().into(), places);
        self.ask_places(link, places);
        if let Some(s) = self.links.get_mut(&link).and_then(Link::session) {
            s.login = true;
        }
    }

    /// The line after the question of LOGIN.
    pub(crate) fn login(&mut self, now: Clock, link: LinkId, places: Places, line: &[u8]) {
        let Some((port, peer)) = self.links.get(&link).map(|l| (l.port, l.peer)) else { return };
        let call = peer.call().to_string();
        // answered over another link meanwhile, or the password is another one
        let current = self.login_asked.get(&call) == Some(&places);
        let user = self.user(port, peer);
        let right = current && user.is_some_and(|u| sysop::is_answer(&u.password, &places, line));
        if right {
            self.login_wrong.remove(&call);
            self.login_asked.remove(&call);
            self.logins.insert((port, peer));
            self.actions.push(Action::SetLogin { port, call: peer, on: true });
        } else if current {
            self.login_wrong.entry(call.clone()).or_default().count(now.ms);
        }
        self.actions.push(Action::UserLogin { port, peer, right });
        if right {
            self.say(link, "*** ok\r");
            self.tell_of_mail(link, &call, true);
        }
    }

    /// The stations logged in on the port, as its device knows them. Links of one that is no more
    /// end: somebody else may have its callsign now.
    pub(crate) fn set_logins(&mut self, port: Port, calls: &BTreeSet<Callsign>) {
        let Some(p) = self.config.port(port) else { return };
        let known: Vec<Callsign> = self.logins_on(port);
        if p.login.is_none() {
            return self.logins.retain(|(p, _)| *p != port);
        }
        for &call in calls.iter().filter(|c| !known.contains(c)) {
            // (kept by the device from a time when the sysop let them in)
            if self.user(port, call).is_some() {
                self.logins.insert((port, call));
            } else {
                self.actions.push(Action::SetLogin { port, call, on: false });
            }
        }
        for call in known.into_iter().filter(|c| !calls.contains(c)) {
            self.log_out(port, call);
        }
    }

    fn logins_on(&self, port: Port) -> Vec<Callsign> {
        self.logins.iter().filter(|(p, _)| *p == port).map(|(_, c)| *c).collect()
    }

    fn log_out(&mut self, port: Port, call: Callsign) {
        self.logins.remove(&(port, call));
        let of = |l: &Link| l.port == port && l.hop == call;
        let links: Vec<LinkId> = self.links.iter().filter(|(_, l)| of(l)).map(|i| *i.0).collect();
        for link in links {
            self.end(link, false);
        }
    }

    /// The settings have changed from `before`: who is not registered any more, or with another
    /// password, is logged in no more.
    pub(crate) fn check_logins(&mut self, before: &crate::Config) {
        let was = |port: Port, call: &str| {
            let all = before.port(port)?.login.as_ref()?;
            all.iter().find(|u| u.call == call).map(|u| u.password.clone())
        };
        let ports: Vec<Port> = self.config.ports.iter().map(|p| p.port).collect();
        for port in ports {
            for call in self.logins_on(port) {
                let now = self.user(port, call).map(|u| u.password.clone());
                let login = self.config.port(port).is_some_and(|p| p.login.is_some());
                if login && (now.is_none() || now != was(port, call.call())) {
                    self.log_out(port, call);
                    self.actions.push(Action::SetLogin { port, call, on: false });
                }
            }
        }
        // (the places of a question belong to one password)
        let same = |call: &String| {
            let of = |c: &crate::Config| -> Vec<User> {
                let all = c.ports.iter().filter_map(|p| p.login.as_ref()).flatten();
                all.filter(|u| u.call == *call).cloned().collect()
            };
            of(before) == of(&self.config)
        };
        let other: Vec<String> = self.login_asked.keys().filter(|c| !same(c)).cloned().collect();
        for call in other {
            self.login_asked.remove(&call);
        }
    }
}
