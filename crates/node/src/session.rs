//! A visitor at the prompt of the node: its input lines, connecting onwards and coming back.

use ax25::{Callsign, Reason};

use crate::commands::Command;
use crate::monitor::Monitor;
use crate::remote::Writing;
use crate::sysop::Places;
use crate::{Clock, Link, LinkId, Node, Port, QUEUE, Role};

/// The prompt.
pub(crate) const PROMPT: &str = "=>";
/// Longer input lines are cut.
const MAX_LINE: usize = 1024;
/// What a visitor types ahead at most; the link is held long before.
const MAX_AHEAD: usize = 65_536;

/// The state of a visitor besides its links.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Session {
    /// What has come of the next input line.
    input: Vec<u8>,
    /// What has come and is not read yet, because answers wait for room; while a connect
    /// onwards is under way what came together with its line, for the station once it is up.
    pub ahead: Vec<u8>,
    /// When something came last, from the visitor or for it (ms).
    pub active: u64,
    /// The places of the password asked for; the next line is the answer.
    pub asked: Option<Places>,
    /// ... that of the visitor (LOGIN), not of the sysop.
    #[serde(default)]
    pub login: bool,
    pub sysop: bool,
    /// The text of WRITE; the lines are for it.
    pub writing: Option<Writing>,
    /// The core is to answer the last line; the next one waits for that.
    pub waits: bool,
    /// The lines go to the convers.
    pub convers: bool,
    /// ... or to the mailbox.
    #[serde(default)]
    pub mail: bool,
    /// The visitor has connected to the mailbox itself: there is no prompt behind it.
    #[serde(default)]
    pub straight: bool,
    /// The frames the sysop reads until the next line.
    #[serde(skip)]
    pub monitor: Option<Box<Monitor>>,
}

impl Session {
    /// Whether nothing of a line has come yet.
    pub(crate) fn has_no_input(&self) -> bool {
        self.input.is_empty()
    }

    /// Whether the next line is a command: only then there is a prompt.
    pub(crate) fn takes_command(&self) -> bool {
        let elsewhere = self.convers || self.mail;
        let other = self.waits || self.asked.is_some() || self.writing.is_some();
        !elsewhere && !other && self.monitor.is_none()
    }

    pub fn new(now: u64) -> Session {
        Session {
            input: Vec::new(),
            ahead: Vec::new(),
            active: now,
            asked: None,
            login: false,
            sysop: false,
            writing: None,
            waits: false,
            convers: false,
            mail: false,
            straight: false,
            monitor: None,
        }
    }
}

impl Node {
    /// The first text of a visitor: "PaxNet 4.0.4048 " (other programs know the node by it), on
    /// the same line the text of the sysop, then the prompt.
    pub(crate) fn greet(&mut self, link: LinkId) {
        let mut text = format!("PaxNet {} ", self.config.version).into_bytes();
        text.extend(&self.config.greeting);
        self.text(link, &text);
        let call = self.links.get(&link).map(|l| l.peer.call().to_string()).unwrap_or_default();
        if self.is_locked_link(link) {
            self.say(link, "*** LOGIN opens the way from here\r");
        } else {
            self.tell_of_mail(link, &call, true);
        }
        self.prompt(link);
    }

    /// "PaxNet 4.0.4048 - DB0ABC": how the node names itself in STAT.
    pub(crate) fn name_line(&self) -> String {
        let call = self.config.call().map(|c| c.to_string()).unwrap_or_default();
        format!("PaxNet {} - {call}", self.config.version)
    }

    /// A text of the sysop, ending with CR.
    pub(crate) fn text(&mut self, link: LinkId, text: &[u8]) {
        self.send_text(link, text);
        if text.last() != Some(&b'\r') {
            self.say(link, "\r");
        }
        if text.ends_with(b"\r\r") {
            self.own_end = Some(link);
        }
    }

    /// The answer to a command that took its time, for a visitor who is not connected onwards.
    pub(crate) fn later(&mut self, link: LinkId, text: &str) {
        if self.links.get(&link).is_none_or(|l| l.partner.is_some()) {
            return;
        }
        self.unasked(link, text.as_bytes());
    }

    /// Something the visitor has not asked for: an empty line, the line, an empty line, and the
    /// prompt of where they are (in the convers there is none).
    pub(crate) fn unasked(&mut self, link: LinkId, text: &[u8]) {
        self.empty_line(link);
        let text = self.fitted(link, text.to_vec());
        self.send_text(link, &text);
        self.say(link, "\r");
        let session = self.links.get_mut(&link).and_then(Link::session);
        let Some((mail, command)) = session.map(|s| (s.mail, s.takes_command())) else { return };
        match () {
            _ if command => self.prompt(link),
            _ if mail => self.mailbox.again(link.0),
            _ => self.empty_line(link),
        }
    }

    /// An empty line, unless there is one; a line that has not ended yet (a prompt) ends first.
    pub(crate) fn empty_line(&mut self, link: LinkId) {
        let ends = self.links.get(&link).map_or(2, |l| l.tail);
        let own = self.own_end.take_if(|l| *l == link).is_some();
        let ends = if own { ends.min(1) } else { ends.min(2) };
        self.send_text(link, &b"\r\r"[usize::from(ends)..]);
    }

    /// The answer to a command has been given: an empty line, and the prompt.
    pub(crate) fn prompt(&mut self, link: LinkId) {
        self.give_answer(link);
        self.empty_line(link);
        self.say(link, PROMPT);
    }

    /// What a visitor types: command lines at the prompt. During a connect it gives the connect
    /// up, whatever it is, and is not read further, as with FlexNet and (X)NET.
    pub(crate) fn typed(&mut self, link: LinkId, pid: u8, data: Vec<u8>) {
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ending) else { return };
        let connects = l.partner.is_some();
        let Some(s) = l.session().filter(|_| pid == ax25::PID_TEXT) else { return };
        if connects {
            s.ahead.clear();
            self.leave(link);
            if let Some(node) = self.config.call() {
                if let Some(l) = self.links.get_mut(&link) {
                    l.tail = 1;
                }
                self.empty_line(link);
                self.say(link, &format!("*** reconnected to {node}\r"));
            }
            return self.prompt(link);
        }
        let left = MAX_AHEAD.saturating_sub(s.ahead.len());
        s.ahead.extend(data.into_iter().take(left));
        l.touched = true;
    }

    /// Reads the lines of a visitor at the prompt as long as there is room for the answers.
    /// Whether there was any.
    pub(crate) fn next_lines(&mut self, now: Clock, link: LinkId) -> bool {
        let mut any = false;
        loop {
            if self.links.get(&link).is_some_and(|l| self.is_in_mailbox(l)) {
                return self.mail_lines(now, link) || any;
            }
            if self.stops_output(now, link) {
                any = true;
                continue;
            }
            let l = self.links.get_mut(&link);
            // (what follows a connect is for the station)
            let ready = |l: &&mut Link| {
                l.up && !l.ending && !l.ended && l.partner.is_none() && l.out.len() < QUEUE
            };
            let Some(s) = l.filter(ready).and_then(Link::session) else { return any };
            if s.ahead.is_empty() || s.waits {
                return any;
            }
            any = true;
            let end = s.ahead.iter().position(|&b| b == b'\r');
            let part: Vec<u8> = s.ahead.drain(..end.map_or(s.ahead.len(), |i| i + 1)).collect();
            let left = MAX_LINE.saturating_sub(s.input.len());
            s.input.extend(part.iter().filter(|b| !matches!(b, b'\r' | b'\n')).take(left));
            if end.is_some() {
                let line = std::mem::take(&mut s.input);
                // (the convers says what is its own)
                if !s.convers {
                    self.answer = Some((link, Vec::new()));
                }
                // (their end of line stands on their screen)
                if let Some(l) = self.links.get_mut(&link) {
                    l.tail = l.tail.max(1);
                }
                self.line(now, link, &line);
                self.give_answer(link);
            }
        }
    }

    pub(crate) fn line(&mut self, now: Clock, link: LinkId, line: &[u8]) {
        let session = self.links.get_mut(&link).and_then(Link::session);
        if session.as_ref().is_some_and(|s| s.convers) {
            return self.convers_line(now, link, line);
        }
        // a server that says its name without the word before it
        if ::convers::Convers::is_greeting(line)
            && !self.is_locked_link(link)
            && self.links.get(&link).is_some_and(|l| self.is_partner(l.peer))
        {
            self.enter_convers(now, link, 0);
            let mut line = line.to_vec();
            line.push(b'\r');
            return self.relayed(now, link, &line);
        }
        let session = self.links.get_mut(&link).and_then(Link::session);
        // (any line ends the monitor, a command is carried out besides)
        let (asked, login, writing, read) = session.map_or((None, false, None, false), |s| {
            (s.asked.take(), s.login, s.writing.take(), s.monitor.take().is_some())
        });
        if let Some(w) = writing {
            return self.text_line(link, w, line);
        }
        if let Some(places) = asked {
            match login {
                true => self.login(now, link, places, line),
                false => self.password(now, link, places, line),
            }
            return self.prompt(link);
        }
        self.end_ping(link);
        let typed = line;
        let line = String::from_utf8_lossy(line);
        let line = line.trim();
        if line.is_empty() {
            if !read {
                self.end_find(link);
            }
            return self.prompt(link);
        }
        let mut words = line.split_whitespace();
        let word = words.next().unwrap_or_default();
        let args: Vec<&str> = words.collect();
        // the sysop's own commands go before shortened ones, shortened themselves behind them
        let command = self.find_command(word);
        if let Some(own) = self.config.command(word, command.is_none()) {
            let station = own.station.clone();
            if self.asks_for_login(link, None) {
                return self.prompt(link);
            }
            let station: Vec<&str> = station.split_whitespace().collect();
            if !self.connect_onwards(now, link, &station) {
                self.prompt(link);
            }
            return;
        }
        if command.is_some() && self.asks_for_login(link, command) {
            return self.prompt(link);
        }
        match command {
            Some(Command::Quit) => {
                let node = self.config.call().map(|c| c.to_string()).unwrap_or_default();
                self.say(link, &format!("73 de {node}\r"));
                return self.end(link, true);
            }
            Some(Command::Connect) => {
                if self.connect_onwards(now, link, &args) {
                    return;
                }
            }
            Some(Command::Convers) => {
                let channel = args.first().map_or(Some(0), |a| a.parse::<u16>().ok());
                match channel.map(i32::from).filter(|c| *c < 32_768) {
                    Some(c) => return self.enter_convers(now, link, c),
                    None => self.say(link, &airtext::usage("CONVERS [channel]")),
                }
            }
            Some(Command::Mail) => return self.enter_mailbox(link, false),
            Some(Command::Talk) => self.talk(link, typed),
            Some(Command::Monitor) if self.is_sysop(link) => {
                if self.begin_monitor(link, &args) {
                    return;
                }
            }
            Some(Command::Ping) if self.is_sysop(link) => {
                if self.begin_ping(now, link, &args) {
                    return;
                }
            }
            // (for the sysop it shows what the node has set)
            Some(Command::Set) if args.is_empty() && !self.is_sysop(link) => {
                self.screen(now, link, Command::Width, &[]);
                self.screen(now, link, Command::Charset, &[]);
            }
            Some(c) if Node::is_for_sysop(c, &args) => {
                if self.sysop_command(link, c, &args) {
                    return;
                }
            }
            Some(c) => self.answer(now, link, c, &args),
            None => self.say(link, &airtext::unknown(&word.to_ascii_uppercase(), "H")),
        }
        self.prompt(link);
    }

    /// [`Command::find`], but for those of what the node does not have.
    pub(crate) fn find_command(&self, word: &str) -> Option<Command> {
        Command::find(word).filter(|c| *c != Command::Mail || self.has_mailbox())
    }

    /// `C [port:]call [digipeaters]`, `C -ssid`. True: under way.
    fn connect_onwards(&mut self, now: Clock, link: LinkId, args: &[&str]) -> bool {
        let Some((peer, came, hop)) = self.links.get(&link).map(|l| (l.peer, l.port, l.hop)) else {
            return true;
        };
        let mut path = args.join(" ");
        let mut port = None;
        if let Some((p, rest)) = path.split_once(':') {
            port = p.trim().parse::<u32>().ok();
            if port.is_none() {
                self.say(link, "*** no such port\r");
                return false;
            }
            path = rest.to_string();
        }
        if path.trim().is_empty() {
            self.say(link, &airtext::usage("CONNECT [port:]call [digipeaters]"));
            return false;
        }
        // an SSID alone is one of the node's callsign, as with FlexNet
        if let Some(node) = self.config.call().filter(|_| path.trim_start().starts_with('-')) {
            path = format!("{}{}", node.call(), path.trim_start());
        }
        let alias = port.is_none().then(|| self.alias(path.trim())).flatten();
        let Some((to, via)) = alias.map(|c| (c, Vec::new())).or_else(|| ax25::parse_path(&path))
        else {
            self.say(link, "*** invalid callsign or too many digis\r");
            return false;
        };
        let via: Vec<Callsign> = via.iter().map(|d| d.call).collect();
        if port.is_none() && via.is_empty() && self.config.is_mailbox(to) {
            self.enter_mailbox(link, false);
            return true;
        }
        let ours = |c: &Callsign| self.config.calls.contains(c);
        let node = ours(&to) && self.config.station(to).is_none();
        if to == peer || node || via.iter().any(ours) {
            self.say(link, "*** loop detected\r");
            return false;
        }
        let route = match port {
            Some(n) => self
                .config
                .by_number(n)
                .map(|p| crate::route::Route { port: p.port, via: via.clone() }),
            None => self.route(to, &via),
        };
        let Some(route) = route else {
            self.say(link, "*** can't route\r");
            return false;
        };
        // two digipeaters go in front: the entry into the net and this node
        if route.via.len() + 2 > ax25::MAX_DIGIS {
            self.say(link, "*** too many digis\r");
            return false;
        }
        // back to where the visitor comes from
        if route.port == came && route.port != Port::PROGRAM && route.hop(to) == hop {
            self.say(link, "*** loop detected\r");
            return false;
        }
        if self.is_locked(route.port, route.hop(to)) || port.is_none() && self.is_absent(to, &route)
        {
            self.say(link, &format!("*** failure with {to}\r"));
            return false;
        }
        self.say(link, "link setup...\r");
        self.connect_far(now, link, to, route);
        true
    }

    /// The station of a connect onwards has answered: from now on the visitor speaks with it.
    pub(crate) fn connected(&mut self, link: LinkId, to: Callsign) {
        self.say(link, &format!("*** connected to {to}\r"));
        let Some(l) = self.links.get_mut(&link) else { return };
        let partner = l.partner;
        let ahead = l.session().map(|s| std::mem::take(&mut s.ahead)).unwrap_or_default();
        if let Some(p) = partner {
            self.send_text(p, &ahead);
        }
    }

    /// The link `far` to the station of a connect onwards has ended, or did not come about.
    pub(crate) fn back(&mut self, link: LinkId, far: &Link, reason: Reason) {
        if let Some(s) = self.links.get_mut(&link).and_then(Link::session) {
            s.ahead.clear();
        }
        let (Some(node), to, hop) = (self.config.call(), far.peer, far.hop) else { return };
        let text = match (far.up, reason) {
            (true, Reason::LinkFailure) => {
                format!("*** {node}: Link failure with {hop}\r*** reconnected to {node}\r")
            }
            (true, _) => format!("*** reconnected to {node}\r"),
            (false, Reason::Busy) => format!("*** busy from {to}\r"),
            (false, _) => format!("*** failure with {to}\r"),
        };
        // (what the station said last may have no end of line)
        if far.up {
            if let Some(l) = self.links.get_mut(&link) {
                l.tail = 1;
            }
            self.empty_line(link);
        }
        self.say(link, &text);
        self.prompt(link);
    }

    /// Disconnects the visitors that have been idle for too long; when to look again.
    pub(crate) fn end_idle(&mut self, now: u64) -> Option<u64> {
        let limit = u64::from(self.config.timeout) * 60_000;
        if limit == 0 {
            return None;
        }
        let mut next = None;
        let mut idle = Vec::new();
        for (&id, l) in &self.links {
            // (not the program's operator)
            let Role::Session(s) = &l.role else { continue };
            if l.port == Port::PROGRAM || s.convers || s.monitor.is_some() || l.ending || l.ended {
                continue;
            }
            let until = s.active + limit;
            if until <= now {
                idle.push(id);
            } else {
                next = Some(next.map_or(until, |n: u64| n.min(until)));
            }
        }
        for id in idle {
            self.leave(id);
            self.empty_line(id);
            if self.mailbox.is_writing(id.0) {
                self.say(id, "*** the message is not stored\r");
            }
            self.say(id, "*** timeout\r");
            self.end(id, true);
        }
        next
    }

    /// Ends the connect onwards of a visitor.
    fn leave(&mut self, link: LinkId) {
        let far = self.links.get_mut(&link).and_then(|l| l.partner.take());
        if let Some(far) = far {
            if let Some(f) = self.links.get_mut(&far) {
                f.partner = None;
            }
            self.end(far, false);
        }
    }
}
