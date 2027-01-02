//! The settings of the node, as the core gives them to it, and the lines a sysop writes for the
//! blocked stations.

use ax25::Callsign;

use crate::commands::Command;
use crate::flexnet::LinkOption;
use crate::login::User;
use crate::{Beacon, Neighbour, Port};

/// The settings of the node. Texts are bytes as they go on the air, lines ending with CR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The calls of the node, each with its SSID; the first is the one it names itself with.
    /// Without one the node takes nothing.
    pub calls: Vec<Callsign>,
    /// The highest SSID the settings give the node. The program may have taken it for itself (then
    /// it is not among the calls): neighbours hear of it all the same, the way to it is the node.
    pub ssid_high: u8,
    /// The version in its greeting ("4.0.4048").
    pub version: String,
    /// What VERSION says after "PaxNet", as sent; empty: the version.
    pub about: Vec<u8>,
    /// The calls of the program the node runs in: connects to them go to [`Port::PROGRAM`].
    pub own: Vec<Callsign>,
    /// The ports it works on.
    pub ports: Vec<PortConfig>,
    /// A visitor at the prompt who sends nothing for so many minutes is disconnected; 0: never.
    pub timeout: u32,
    /// Connects one station may have at a time, whatever its SSIDs; 0: any number.
    pub connects: u32,
    pub blocked: Vec<Rule>,
    /// For the command `BEACONS`; the core sends them.
    pub beacons: Vec<Beacon>,
    /// Follows "PaxNet 4.0.4048 " on the same line.
    pub greeting: Vec<u8>,
    /// The answer to INFO.
    pub info: Vec<u8>,
    /// The answer to AKTUELL.
    pub news: Vec<u8>,
    /// The answer to HELP.
    pub help: Vec<u8>,
    /// Commands of the prompt that connect to a certain station.
    pub commands: Vec<OwnCommand>,
    /// The neighbours; several lines may name one (FlexNet and NET/ROM over one link).
    pub links: Vec<Link>,
    /// The highest cost of a FlexNet destination that is taken.
    pub horizon: u32,
    /// The alias in NET/ROM; empty: the node speaks no NET/ROM.
    pub alias: String,
    /// The program as INP3 has it, one word ("PaxNet4048").
    pub program: String,
    /// Minutes between NODES broadcasts; 0: none.
    pub nodes_minutes: u32,
    /// The convers servers of other nodes this one is joined with.
    pub convers: Vec<ConversLink>,
    /// The mailbox; `call` is the node's business.
    pub mailbox: ::mailbox::Config,
    /// The call of the node that leads straight into it.
    pub mailbox_call: Option<Callsign>,
    /// The ways FIND looks for a station; none: every port with users, direct.
    pub search: Vec<Way>,
    /// The password of the sysop; empty: nobody is let in.
    pub sysop_password: Vec<u8>,
}

impl Config {
    /// The call the node names itself with.
    pub fn call(&self) -> Option<Callsign> {
        self.calls.first().copied()
    }

    /// The station the settings put behind one of the node's own calls, as a Local (a mailbox
    /// DB0XYZ-8 of the node DB0XYZ-0 to -15). The node keeps one call at least.
    pub fn station(&self, call: Callsign) -> Option<&Link> {
        let of = |c: Callsign| {
            self.links
                .iter()
                .find(|l| l.kind == LinkKind::Local && l.has(c) && self.by_number(l.port).is_some())
        };
        let own = |c: &&Callsign| of(**c).is_none();
        of(call).filter(|_| self.calls.contains(&call) && self.calls.iter().any(|c| own(&c)))
    }

    /// Whether a connect to this call of the node leads into the mailbox. A station the settings
    /// put behind it goes before.
    pub(crate) fn is_mailbox(&self, call: Callsign) -> bool {
        let on = self.mailbox.on && self.mailbox_call == Some(call);
        on && self.calls.contains(&call) && self.station(call).is_none()
    }

    /// The call the node digipeats under between `a` and `b`: its name, unless that is the one
    /// of a station of its own among them.
    pub(crate) fn call_between(&self, a: Callsign, b: Callsign) -> Option<Callsign> {
        let free = |c: &Callsign| *c != a && *c != b && self.station(*c).is_none();
        let name = self.call()?;
        let other = || self.calls.iter().copied().find(free);
        Some(if name == a || name == b { other().unwrap_or(name) } else { name })
    }

    /// The call `caller` has for the station `to` on `port`: its own. With layer 2 in the device
    /// the node cannot be a digipeater on the way: there the SSID is turned round, as with
    /// NET/ROM, or the TNC of the caller would answer the station on the same frequency.
    pub(crate) fn call_on(&self, port: Port, caller: Callsign, to: Callsign) -> Callsign {
        if !self.is_access(port) {
            return caller;
        }
        let turned = caller.with_ssid(15 - caller.ssid());
        if turned == to { self.call().unwrap_or(turned) } else { turned }
    }

    /// Whether layer 2 of the port is in the device.
    pub(crate) fn is_access(&self, port: Port) -> bool {
        self.port(port).is_some_and(|p| p.access)
    }

    /// The ports with users the node can send frames of its own on.
    pub(crate) fn open(&self) -> impl Iterator<Item = &PortConfig> {
        self.ports.iter().filter(|p| p.users && !p.access)
    }

    /// The sysop's own command `word`, whole; `short`: also shortened.
    pub(crate) fn command(&self, word: &str, short: bool) -> Option<&OwnCommand> {
        let word = word.to_ascii_uppercase();
        let whole = self.commands.iter().find(|c| c.name == word);
        let begins = |c: &&OwnCommand| short && !word.is_empty() && c.name.starts_with(&word);
        whole.or_else(|| self.commands.iter().find(begins))
    }

    pub fn port(&self, port: Port) -> Option<&PortConfig> {
        self.ports.iter().find(|p| p.port == port)
    }

    /// Where a neighbour stands in a list: by the number of its port, then by its callsign.
    pub(crate) fn place(&self, n: Neighbour) -> (u32, Callsign) {
        (self.port(n.port).map_or(u32::MAX, |p| p.number), n.call)
    }

    pub(crate) fn by_number(&self, number: u32) -> Option<&PortConfig> {
        self.ports.iter().find(|p| p.number == number)
    }
}

/// The two columns of a table that name a port, with their heading: `HAMNET: OE9XXX  AXUDP`.
pub fn port_columns(name: &str, kind: &str) -> String {
    format!("{:<20} {:<8}", plain(name, 20), plain(kind, 8))
}

/// At most `len` characters of `text` that every terminal shows.
fn plain(text: &str, len: usize) -> String {
    let mut s = String::new();
    for c in text.chars() {
        match c {
            'ä' => s.push_str("ae"),
            'ö' => s.push_str("oe"),
            'ü' => s.push_str("ue"),
            'Ä' => s.push_str("Ae"),
            'Ö' => s.push_str("Oe"),
            'Ü' => s.push_str("Ue"),
            'ß' => s.push_str("ss"),
            ' '..='~' => s.push(c),
            _ => s.push('?'),
        }
    }
    s.truncate(len);
    s
}

/// A port of the node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortConfig {
    pub port: Port,
    /// The number users know it by.
    pub number: u32,
    /// The kind of its device ("AXUDP"), and its name or address.
    pub kind: String,
    pub name: String,
    /// Other stations than neighbours may connect.
    pub users: bool,
    /// FlexNet neighbours find each other here.
    pub find: bool,
    /// NODES broadcasts are sent and taken.
    pub netrom: bool,
    /// Layer 2 is in the device: the port is a way to the prompt, and from there to stations,
    /// with text only. It has no neighbours but Locals, the node sends no frames there itself,
    /// and nobody comes over it to another station but over the prompt.
    pub access: bool,
    /// Who may log in there; before that a station has the prompt alone (`crate::login`).
    /// None: nobody has to.
    pub login: Option<Vec<User>>,
}

/// The protocol with a neighbour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkKind {
    #[default]
    FlexNet,
    NetRom,
    /// NET/ROM with measured times
    Inp3,
    /// None: a station that is a destination for others (mailbox)
    Local,
}

/// A neighbour: `port call [digipeaters] [FLEXNET|NETROM|INP3|LOCAL] [number] [option]`.
/// As with FlexNet `$`, `#` and `@` at the end make it a Local without the word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Number of the port.
    pub port: u32,
    pub call: Callsign,
    pub via: Vec<Callsign>,
    pub kind: LinkKind,
    /// NET/ROM: the quality; Local: the upper SSID.
    pub number: Option<u8>,
    pub option: LinkOption,
}

impl Link {
    /// Whether the call is the station's (a Local's), with one of its SSIDs.
    pub(crate) fn has(&self, call: Callsign) -> bool {
        let high = self.number.unwrap_or(self.call.ssid());
        self.call.call() == call.call() && (self.call.ssid()..=high).contains(&call.ssid())
    }

    /// None: the line is none.
    pub fn parse(line: &str) -> Option<Link> {
        let mut words = line.split_whitespace();
        let port = words.next()?.parse().ok()?;
        let mut path = Vec::new();
        let mut link = Link {
            port,
            call: Callsign::default(),
            via: Vec::new(),
            kind: LinkKind::default(),
            number: None,
            option: LinkOption::default(),
        };
        // the path, the kind, the number, the option: each may be missing, none comes twice
        let mut stage = 0;
        let mut named = false;
        for w in words {
            let w = w.to_ascii_uppercase();
            let kind = match w.as_str() {
                "FLEXNET" => Some(LinkKind::FlexNet),
                "NETROM" => Some(LinkKind::NetRom),
                "INP3" => Some(LinkKind::Inp3),
                "LOCAL" => Some(LinkKind::Local),
                _ => None,
            };
            let (now, fits) = if let Some(kind) = kind {
                (link.kind, named) = (kind, true);
                (1, stage < 1)
            } else if matches!(&w[..], "$" | "#" | "@") {
                let local = !named || link.kind == LinkKind::Local;
                link.kind = LinkKind::Local;
                link.option = LinkOption::parse(&w).unwrap_or_default();
                (3, stage < 3 && local)
            } else if let Some(option) = LinkOption::parse(&w) {
                link.option = option;
                (3, stage < 3)
            } else if let Ok(n) = w.parse() {
                link.number = Some(n);
                (2, stage < 2)
            } else {
                path.push(w);
                (0, stage < 1)
            };
            if !fits {
                return None;
            }
            stage = now;
        }
        let (call, via) = ax25::parse_path(&path.join(" "))?;
        link.call = call;
        link.via = via.iter().map(|d| d.call).collect();
        let fits = match link.kind {
            LinkKind::FlexNet => link.number.is_none(),
            LinkKind::Local => link.number.is_none_or(|n| (call.ssid()..=15).contains(&n)),
            _ => link.option == LinkOption::Normal && link.number != Some(0),
        };
        // the node itself is a digipeater, too
        (fits && link.via.len() < ax25::MAX_DIGIS).then_some(link)
    }
}

/// The convers server of another node: `[port:]call [digipeaters]` over AX.25, also with a
/// blank after the port as in [`Link`], or `host[:port]` over TCP.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversLink {
    Station {
        /// Number of the port; None: as the node finds it.
        port: Option<u32>,
        call: Callsign,
        via: Vec<Callsign>,
    },
    /// `host:port`
    Internet(String),
}

/// The TCP port of convers servers.
const CONVERS_PORT: u16 = 3600;

impl ConversLink {
    /// None: the line is none.
    pub fn parse(line: &str) -> Option<ConversLink> {
        let line = line.trim();
        let host = |h: &str| {
            let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
            !h.is_empty() && h.len() <= 253 && h.chars().all(fits)
        };
        if let Some((h, p)) = line.rsplit_once(':')
            && !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
        {
            let port = p.parse::<u16>().ok().filter(|p| *p != 0 && host(h))?;
            return Some(ConversLink::Internet(format!("{h}:{port}")));
        }
        if line.contains('.') {
            return host(line).then(|| ConversLink::Internet(format!("{line}:{CONVERS_PORT}")));
        }
        let number = |w: &str| w.bytes().all(|b| b.is_ascii_digit());
        let (port, path) = match line.split_once(':') {
            Some((p, rest)) => (Some(p.trim().parse().ok()?), rest),
            None => match line.split_once(char::is_whitespace) {
                Some((p, rest)) if number(p) => (Some(p.parse().ok()?), rest),
                _ => (None, line),
            },
        };
        let (call, via) = ax25::parse_path(path)?;
        let via: Vec<Callsign> = via.iter().map(|d| d.call).collect();
        // (a number is a port in the wrong place, no station)
        let stations = !via.iter().chain([&call]).any(|c| number(c.call()));
        let fits = stations && via.len() < ax25::MAX_DIGIS;
        fits.then_some(ConversLink::Station { port, call, via })
    }

    /// As a sysop writes it in the convers: also `call port [digipeaters]`, the way of (X)NET,
    /// and `name group quality address`, that of conversd, with `ax25:` before a callsign.
    pub(crate) fn typed(line: &str) -> Option<ConversLink> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |w: &str| w.bytes().all(|b| b.is_ascii_digit());
        let line = match words[..] {
            [_, group, quality, address] if number(group) && number(quality) => address.into(),
            // (the first name again: a link that stands in for no other one)
            [name, group, quality, address, first]
                if number(group) && number(quality) && first.eq_ignore_ascii_case(name) =>
            {
                address.into()
            }
            [call, port, ref via @ ..] if number(port) => {
                format!("{port}:{call} {}", via.join(" "))
            }
            _ => words.join(" "),
        };
        let ax25 = line.get(..5).is_some_and(|w| w.eq_ignore_ascii_case("ax25:"));
        ConversLink::parse(if ax25 { &line[5..] } else { &line })
    }

    /// Whether both lead to the same server, whatever the way.
    pub fn is_same(&self, other: &ConversLink) -> bool {
        match (self, other) {
            (ConversLink::Station { call: a, .. }, ConversLink::Station { call: b, .. }) => a == b,
            (ConversLink::Internet(a), ConversLink::Internet(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        }
    }
}

impl std::fmt::Display for ConversLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConversLink::Internet(a) => f.write_str(a),
            ConversLink::Station { port, call, via } => {
                if let Some(p) = port {
                    write!(f, "{p}:")?;
                }
                write!(f, "{call}")?;
                via.iter().try_for_each(|v| write!(f, " {v}"))
            }
        }
    }
}

/// A command of the sysop's own, which connects to a station: `name [port:]call [digipeaters]`,
/// the station as CONNECT has it, also `-ssid` for one of the node's callsign and an alias of
/// NET/ROM.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnCommand {
    /// In capitals.
    pub name: String,
    /// Number of the port, if the line names one.
    pub port: Option<u32>,
    /// What follows CONNECT.
    pub station: String,
}

/// The longest name of a command of the sysop's own.
const MAX_NAME: usize = 12;

impl OwnCommand {
    /// None: the line is none, or its name is that of a command of the node.
    pub fn parse(line: &str) -> Option<OwnCommand> {
        let (name, station) = line.trim().split_once(char::is_whitespace)?;
        let name = name.to_ascii_uppercase();
        let fits = name.len() <= MAX_NAME && name.bytes().all(|b| b.is_ascii_alphanumeric());
        if !fits || Command::is_taken(&name) {
            return None;
        }
        let station = station.trim().to_ascii_uppercase();
        let (port, path) = match station.split_once(':') {
            Some((p, rest)) => (Some(p.trim().parse().ok()?), rest.trim_start()),
            None => (None, &station[..]),
        };
        // (the node's callsign comes in front of an SSID alone)
        let path = if path.starts_with('-') { format!("NODE{path}") } else { path.to_string() };
        let (call, via) = ax25::parse_path(&path)?;
        // (a number is a port in the wrong place, no station)
        let number = |c: &Callsign| c.call().bytes().all(|b| b.is_ascii_digit());
        let stations = !via.iter().map(|d| &d.call).chain([&call]).any(number);
        // two digipeaters go in front, as with CONNECT
        let fits = stations && via.len() + 2 <= ax25::MAX_DIGIS;
        fits.then_some(OwnCommand { name, port, station })
    }
}

impl LinkOption {
    fn parse(word: &str) -> Option<LinkOption> {
        Some(match word {
            "-" => LinkOption::OwnHidden,
            "!" => LinkOption::SubnetHidden,
            ">" => LinkOption::Hidden,
            ")" => LinkOption::Secret,
            "#" => LinkOption::Unseen,
            "@" => LinkOption::Tested,
            "+" => LinkOption::Dearer,
            "=" => LinkOption::Silent,
            "<" => LinkOption::ListenOnly,
            _ => return None,
        })
    }

    /// The character of the settings.
    pub(crate) fn sign(self) -> &'static str {
        match self {
            LinkOption::Normal => "",
            LinkOption::OwnHidden => "-",
            LinkOption::SubnetHidden => "!",
            LinkOption::Hidden => ">",
            LinkOption::Secret => ")",
            LinkOption::Unseen => "#",
            LinkOption::Tested => "@",
            LinkOption::Dearer => "+",
            LinkOption::Silent => "=",
            LinkOption::ListenOnly => "<",
        }
    }
}

/// A way to look for stations: `port [digipeaters]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    /// Number of the port.
    pub port: u32,
    pub via: Vec<Callsign>,
}

impl Way {
    /// None: the line is none.
    pub fn parse(line: &str) -> Option<Way> {
        let (port, path) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
        let port = port.parse().ok()?;
        let via = match path.trim() {
            "" => Vec::new(),
            p => {
                let (first, rest) = ax25::parse_path(p)?;
                std::iter::once(first).chain(rest.iter().map(|d| d.call)).collect()
            }
        };
        (via.len() <= ax25::MAX_DIGIS).then_some(Way { port, via })
    }
}

impl std::fmt::Display for Way {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.port)?;
        self.via.iter().try_for_each(|c| write!(f, " {c}"))
    }
}

/// A station that may not connect, or only so often: `[port:]pattern [connects]`. The pattern
/// is a call without SSID with `*` (any characters) and `?` (one); without a number of
/// connects the stations are turned away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// Number of the port; None: every port.
    pub port: Option<u32>,
    pub pattern: String,
    pub connects: Option<u32>,
}

impl Rule {
    /// None: the line is none.
    pub fn parse(line: &str) -> Option<Rule> {
        let mut words = line.split_whitespace();
        let first = words.next()?.to_ascii_uppercase();
        let (port, pattern) = match first.split_once(':') {
            Some((p, rest)) => (Some(p.parse().ok()?), rest.to_string()),
            None => (None, first),
        };
        let valid = |c: char| c.is_ascii_alphanumeric() || c == '*' || c == '?';
        if pattern.is_empty() || !pattern.chars().all(valid) {
            return None;
        }
        let connects = words.next().map(|w| w.parse()).transpose().ok()?;
        words.next().is_none().then_some(Rule { port, pattern, connects })
    }
}

/// Whether `call` is as `pattern` says. With an SSID in the pattern the whole call is meant.
pub(crate) fn call_matches(pattern: &str, call: &Callsign) -> bool {
    match pattern.contains('-') {
        true => matches(pattern, &call.to_string()),
        false => matches(pattern, call.call()),
    }
}

/// Whether `text` is as `pattern` says: `*` for any characters, `?` for one.
pub(crate) fn matches(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut i, mut j) = (0, 0);
    // where to go on if it does not fit: behind the last star, one character further
    let mut star: Option<(usize, usize)> = None;
    while j < t.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some((i + 1, j));
            i += 1;
        } else if i < p.len() && (p[i] == b'?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if let Some((after, from)) = star {
            star = Some((after, from + 1));
            i = after;
            j = from + 1;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        let rule =
            |port, pattern: &str, connects| Some(Rule { port, pattern: pattern.into(), connects });
        assert_eq!(Rule::parse("dl1abc"), rule(None, "DL1ABC", None));
        assert_eq!(Rule::parse(" 2:DB0* 3 "), rule(Some(2), "DB0*", Some(3)));
        for none in ["", "x:DL1ABC", "DL1ABC-3", "DL1ABC x", "DL1ABC 1 2", "2:"] {
            assert_eq!(Rule::parse(none), None, "{none}");
        }
    }

    #[test]
    fn patterns() {
        for (pattern, text, fits) in [
            ("DL1ABC", "DL1ABC", true),
            ("DL1ABC", "DL1ABCD", false),
            ("DL1*", "DL1", true),
            ("*ABC", "DL1ABABC", true),
            ("*ABC", "DL1ABD", false),
            ("D?1*C", "DL1ABC", true),
            ("?", "", false),
            ("*", "", true),
        ] {
            assert_eq!(matches(pattern, text), fits, "{pattern} {text}");
        }
    }

    #[test]
    fn links() {
        let link = |s| Link::parse(s);
        let l = link("2 db0abc-1").unwrap();
        assert_eq!((l.port, l.call.to_string(), l.kind), (2, "DB0ABC-1".into(), LinkKind::FlexNet));
        let l = link("2 DB0ABC DB0XYZ DB0QRV flexnet >").unwrap();
        assert_eq!((l.via.len(), l.option, l.option.sign()), (2, LinkOption::Hidden, ">"));
        let l = link("1 DB0ABC NETROM 192").unwrap();
        assert_eq!((l.kind, l.number), (LinkKind::NetRom, Some(192)));
        assert_eq!(link("1 DB0ABC-8 LOCAL 9 -").unwrap().number, Some(9));
        assert_eq!(link("1 DB0ABC INP3").unwrap().kind, LinkKind::Inp3);
        // FlexNet's signs of a station that is no node
        for (line, number, option) in [
            ("1 DB0ABC-8 $", None, LinkOption::Normal),
            ("1 DB0ABC-8 DB0DIG 9 $", Some(9), LinkOption::Normal),
            ("1 DB0ABC-8 #", None, LinkOption::Unseen),
            ("1 DB0ABC-8 9 #", Some(9), LinkOption::Unseen),
            ("1 DB0ABC-8 @", None, LinkOption::Tested),
            ("1 DB0ABC-8 LOCAL 9 @", Some(9), LinkOption::Tested),
            ("1 DB0ABC-8 LOCAL $", None, LinkOption::Normal),
            ("1 DB0ABC-8 local 9 #", Some(9), LinkOption::Unseen),
        ] {
            let l = link(line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!((l.kind, l.number, l.option), (LinkKind::Local, number, option), "{line}");
        }
        for none in [
            "",
            "2",
            "DB0ABC",
            "2 FLEXNET",
            "2 DB0ABC FLEXNET 5",
            "2 DB0ABC > FLEXNET",
            "2 DB0ABC NETROM 300",
            "2 DB0ABC NETROM 0",
            "2 DB0ABC NETROM >",
            "2 DB0ABC NETROM INP3",
            "2 DB0ABC-8 LOCAL 7",
            "2 DB0ABC-8 LOCAL 16",
            "2 DB0ABC ?",
            "2 DB0ABC-8 7 $",
            "2 DB0ABC-8 $ 9",
            "2 DB0ABC-8 $ #",
            "2 DB0ABC-8 # )",
            "2 DB0ABC-8 $ LOCAL",
            "2 DB0ABC FLEXNET $",
            "2 DB0ABC FLEXNET #",
            "2 DB0ABC FLEXNET @",
            "2 DB0ABC NETROM 192 #",
            "2 $",
            "2 A B1 B2 B3 B4 B5 B6 B7 B8",
        ] {
            assert_eq!(link(none), None, "{none}");
        }
    }

    #[test]
    fn convers_links() {
        for (line, read) in [
            ("db0abc-1", "DB0ABC-1"),
            (" 2:DB0ABC DB0XYZ ", "2:DB0ABC DB0XYZ"),
            ("4 oe9mkv-5", "4:OE9MKV-5"),
            ("2  DB0ABC DB0XYZ", "2:DB0ABC DB0XYZ"),
            ("convers.example.org", "convers.example.org:3600"),
            ("localhost:3601", "localhost:3601"),
            ("44.1.2.3:3600", "44.1.2.3:3600"),
        ] {
            let l = ConversLink::parse(line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(l.to_string(), read);
            assert_eq!(matches!(l, ConversLink::Internet(_)), read.contains(":36"));
        }
        for none in ["", "x:DB0ABC", "host:0", "host:70000", "a b.c", ":3600", "DB0ABC-77"] {
            assert_eq!(ConversLink::parse(none), None, "{none}");
        }
        for none in ["4", "4 ", "4 5", "DB0ABC 4", "4 DB0ABC 5", "99999999999 DB0ABC"] {
            assert_eq!(ConversLink::parse(none), None, "{none}");
        }
    }

    /// Also as sysops of conversd write them.
    #[test]
    fn convers_links_typed() {
        for (line, read) in [
            ("7:db0abc-1", "7:DB0ABC-1"),
            ("db0abc  db0xyz", "DB0ABC DB0XYZ"),
            ("db0abc 2", "2:DB0ABC"),
            ("db0abc-7 2 db0xyz db0dig", "2:DB0ABC-7 DB0XYZ DB0DIG"),
            ("AX25:db0abc-10", "DB0ABC-10"),
            ("db0abc 1 1 convers.example.org:3600", "convers.example.org:3600"),
            ("db0abc 1 1 ax25:db0abc-10 DB0ABC", "DB0ABC-10"),
        ] {
            assert_eq!(ConversLink::typed(line).map(|l| l.to_string()).as_deref(), Some(read));
        }
        for none in ["", "db0abc 1 1 unix:/tcp/x", "db0abc 1 1 ax25:db0abc-10 db0xyz"] {
            assert_eq!(ConversLink::typed(none), None, "{none}");
        }
    }

    #[test]
    fn own_commands() {
        for (line, name, port, station) in [
            ("dx db0abc-6", "DX", None, "DB0ABC-6"),
            (" M  2:DB0ABC DB0XYZ ", "M", Some(2), "2:DB0ABC DB0XYZ"),
            ("BOX -8", "BOX", None, "-8"),
            ("NET GIESS", "NET", None, "GIESS"),
            // (shortened ones are free)
            ("MY DB0ABC", "MY", None, "DB0ABC"),
        ] {
            let read = OwnCommand { name: name.into(), port, station: station.into() };
            assert_eq!(OwnCommand::parse(line), Some(read), "{line}");
        }
        for none in [
            "",
            "DX",
            "DX ?",
            "DX 2 DB0ABC",
            "DX x:DB0ABC",
            "DX DB0ABC-77",
            "DX -77",
            "D-X DB0ABC",
            "ABCDEFGHIJKLM DB0ABC",
            "DX A B1 B2 B3 B4 B5 B6 B7",
            "mycall DB0ABC",
            "c DB0ABC",
            "H DB0ABC",
            "? DB0ABC",
            "Q DB0ABC",
            "sy DB0ABC",
            "COMMIT DB0ABC",
        ] {
            assert_eq!(OwnCommand::parse(none), None, "{none}");
        }
    }

    #[test]
    fn ways() {
        assert_eq!(Way::parse(" 2 ").unwrap(), Way { port: 2, via: Vec::new() });
        assert_eq!(Way::parse("2 DB0ABC DB0XYZ-1").unwrap().via.len(), 2);
        for none in ["", "DB0ABC", "2 DB0ABC-77"] {
            assert_eq!(Way::parse(none), None, "{none}");
        }
    }

    #[test]
    fn beacons() {
        let b = Beacon::parse(b"30 2 beacon DB0XYZ : PaxNet in Gie\xDFen: JO40 ").unwrap();
        assert_eq!((b.minutes, b.port, b.destination.to_string()), (30, Some(2), "BEACON".into()));
        assert_eq!(ax25::via_to_string(&b.via, false), "DB0XYZ");
        assert_eq!(b.text, b"PaxNet in Gie\xDFen: JO40");
        assert_eq!(Beacon::parse(b"10 * QST :x").unwrap().port, None);
        for none in [&b"10 * QST x"[..], b"0 * QST :x", b"10 QST :x", b"10 * QST :", b"10 * - :x"] {
            assert_eq!(Beacon::parse(none), None, "{}", String::from_utf8_lossy(none));
        }
    }
}
