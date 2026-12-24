//! The commands of the prompt that answer with text. A visitor may shorten them; on the air they
//! are English, whatever language the program speaks.

use std::fmt::Write;

use ax25::via_to_string;

use crate::{Clock, LinkId, Node, Port, Role, config};

/// A command of the prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    MyCall,
    Heard,
    Help,
    Info,
    News,
    Beacons,
    Stat,
    Quit,
    Connect,
    Parms,
    Users,
    Version,
}

/// The words, in the order in which a shortened one is looked for: "M" is MYCALL, "MH" MHEARD.
/// Users know it from FlexNet.
const WORDS: [(&str, Command); 14] = [
    ("MYCALL", Command::MyCall),
    ("MHEARD", Command::Heard),
    ("HELP", Command::Help),
    ("INFO", Command::Info),
    ("AKTUELL", Command::News),
    ("ACTUAL", Command::News),
    ("BEACONS", Command::Beacons),
    ("BAKEN", Command::Beacons),
    ("STAT", Command::Stat),
    ("QUIT", Command::Quit),
    ("CONNECT", Command::Connect),
    ("PARMS", Command::Parms),
    ("USERS", Command::Users),
    ("VERSION", Command::Version),
];

/// The stations MHEARD shows at most.
const HEARD_LINES: usize = 25;

/// The answer to HELP if the sysop has not written one.
const HELP: &str = "\
Commands (may be shortened):\r\
C [port:]call [digipeaters]  connect\r\
MHEARD [port] [pattern]      stations heard\r\
USERS                        who is connected\r\
PARMS                        ports\r\
STAT                         state of the node\r\
INFO                         about this node\r\
AKTUELL                      news\r\
BEACONS                      beacons of this node\r\
MYCALL                       calls of this node\r\
VERSION                      version\r\
QUIT                         disconnect\r";

impl Command {
    /// The command `word` stands for, shortened or not. "?" is HELP.
    pub fn find(word: &str) -> Option<Command> {
        let word = word.to_ascii_uppercase();
        if word == "?" {
            return Some(Command::Help);
        }
        let found = WORDS.iter().find(|(w, _)| !word.is_empty() && w.starts_with(&word));
        found.map(|&(_, c)| c)
    }
}

/// "3d 04:05:06", the days only if there are any.
fn duration(ms: u64) -> String {
    let s = ms / 1000;
    let clock = format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60);
    match s / 86_400 {
        0 => clock,
        d => format!("{d}d {clock}"),
    }
}

impl Node {
    /// Answers a command that does nothing but that.
    pub(crate) fn answer(&mut self, now: Clock, link: LinkId, command: Command, args: &[&str]) {
        let sysop = match command {
            Command::Info => Some(&self.config.info),
            Command::News => Some(&self.config.news),
            Command::Help if !self.config.help.is_empty() => Some(&self.config.help),
            _ => None,
        };
        if let Some(text) = sysop.cloned() {
            return match text.is_empty() {
                true => self.say(link, "*** no text\r"),
                false => self.text(link, &text),
            };
        }
        let text = match command {
            Command::MyCall => {
                let calls: Vec<String> = self.config.calls.iter().map(|c| c.to_string()).collect();
                format!("{}\r", calls.join(" "))
            }
            Command::Version => format!("{}\r", self.name_line()),
            Command::Heard => self.heard_text(args),
            Command::Beacons => self.beacons_text(),
            Command::Stat => self.stat_text(now),
            Command::Parms => self.parms_text(),
            Command::Users => self.users_text(now),
            _ => HELP.to_string(),
        };
        self.say(link, &text);
    }

    fn port_label(&self, port: Port) -> String {
        match self.config.port(port) {
            _ if port == Port::PROGRAM => "-".into(),
            Some(p) => p.number.to_string(),
            None => "?".into(),
        }
    }

    /// `MHEARD [port] [pattern]`
    fn heard_text(&self, args: &[&str]) -> String {
        let mut port = None;
        let mut pattern = String::from("*");
        for a in args {
            match a.parse::<u32>() {
                Ok(n) => match self.config.by_number(n) {
                    Some(p) => port = Some(p.port),
                    None => return "*** no such port\r".into(),
                },
                Err(_) => pattern = a.to_ascii_uppercase(),
            }
        }
        // with an SSID in the pattern the whole call is meant
        let whole = pattern.contains('-');
        let fits = |c: &ax25::Callsign| match whole {
            true => config::matches(&pattern, &c.to_string()),
            false => config::matches(&pattern, c.call()),
        };
        let mut s = String::from("Port Call      Via       Last heard     Frames   Bytes\r");
        let all = self.heard.iter().filter(|h| port.is_none_or(|p| h.port == p) && fits(&h.call));
        for h in all.take(HEARD_LINES) {
            let _ = write!(
                s,
                "{:>4} {:<9} {:<9} {} {:>6} {:>7}\r",
                self.port_label(h.port),
                h.call.to_string(),
                h.via.map(|c| c.to_string()).unwrap_or_default(),
                h.last.wall.strftime("%d.%m. %H:%M:%S"),
                h.frames,
                h.bytes,
            );
        }
        s
    }

    fn beacons_text(&self) -> String {
        if self.config.beacons.is_empty() {
            return "*** no beacons\r".into();
        }
        let mut s = String::from("Port  Min To\r");
        for b in &self.config.beacons {
            let port = b.port.map_or("*".into(), |p| p.to_string());
            let via = via_to_string(&b.via, false);
            let text = String::from_utf8_lossy(&b.text).replace(['\r', '\n'], " ");
            let to = format!("{} {via}", b.destination);
            let _ = write!(s, "{port:>4} {:>4} {}: {text}\r", b.minutes, to.trim_end());
        }
        s
    }

    fn stat_text(&self, now: Clock) -> String {
        let up = now.ms.saturating_sub(self.start.unwrap_or(now.ms));
        let count = |f: fn(&Role) -> bool| self.links.values().filter(|l| f(&l.role)).count();
        format!(
            "{}\rUptime {}\r{} at the prompt, {} passing through, {} connects taken, \
             {} turned away\r{} stations heard\r",
            self.name_line(),
            duration(up),
            count(|r| matches!(r, Role::Session(_))),
            count(|r| matches!(r, Role::Near)),
            self.taken,
            self.refused,
            self.heard.iter().count(),
        )
    }

    fn parms_text(&self) -> String {
        let mut s =
            String::from("Port Name            Links  RX frames  kBytes  TX frames  kBytes\r");
        for p in &self.config.ports {
            let t = self.traffic.get(&p.port).copied().unwrap_or_default();
            let name: String = p.name.chars().filter(char::is_ascii).take(15).collect();
            let _ = write!(
                s,
                "{:>4} {name:<15} {:>5} {:>10} {:>7} {:>10} {:>7}\r",
                p.number,
                self.links.values().filter(|l| l.port == p.port).count(),
                t.received.0,
                t.received.1 / 1024,
                t.sent.0,
                t.sent.1 / 1024,
            );
        }
        s
    }

    fn users_text(&self, now: Clock) -> String {
        let mut s = String::from("Port Call      Since      To\r");
        for l in self.links.values().filter(|l| !matches!(l.role, Role::Far)) {
            let since = duration(now.ms.saturating_sub(l.since));
            let to = match l.partner.and_then(|p| self.links.get(&p)) {
                Some(p) => {
                    let mark = if p.up { "" } else { " (setup)" };
                    format!("{}:{}{mark}", self.port_label(p.port), p.peer)
                }
                None => "prompt".into(),
            };
            let port = self.port_label(l.port);
            let _ = write!(s, "{port:>4} {:<9} {since:<10} {to}\r", l.peer.to_string());
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortened_commands() {
        for (word, command) in [
            ("m", Command::MyCall),
            ("mh", Command::Heard),
            ("h", Command::Help),
            ("?", Command::Help),
            ("a", Command::News),
            ("ac", Command::News),
            ("b", Command::Beacons),
            ("ba", Command::Beacons),
            ("s", Command::Stat),
            ("q", Command::Quit),
            ("c", Command::Connect),
            ("Connect", Command::Connect),
            ("p", Command::Parms),
            ("u", Command::Users),
            ("v", Command::Version),
        ] {
            assert_eq!(Command::find(word), Some(command), "{word}");
        }
        for none in ["", "connects", "x", "mm"] {
            assert_eq!(Command::find(none), None, "{none}");
        }
    }

    #[test]
    fn durations() {
        assert_eq!(duration(3_723_000), "01:02:03");
        assert_eq!(duration(90_061_000), "1d 01:01:01");
    }
}
