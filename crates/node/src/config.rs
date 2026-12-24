//! The settings of the node, as the core gives them to it, and the lines a sysop writes for the
//! blocked stations and the beacons.

use ax25::{Callsign, Digi};

use crate::Port;

/// The settings of the node. Texts are bytes as they go on the air, lines ending with CR.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The calls of the node, each with its SSID; the first is the one it names itself with.
    /// Without one the node takes nothing.
    pub calls: Vec<Callsign>,
    /// The version in its greeting ("4.0.4048").
    pub version: String,
    /// The calls of the program the node runs in: connects to them go to [`Port::PROGRAM`].
    pub own: Vec<Callsign>,
    /// The frame ports it works on.
    pub ports: Vec<PortConfig>,
    /// A visitor at the prompt who sends nothing for so many minutes is disconnected; 0: never.
    pub timeout: u32,
    /// Connects one station may have at a time, whatever its SSIDs; 0: any number.
    pub connects: u32,
    pub blocked: Vec<Rule>,
    pub beacons: Vec<Beacon>,
    /// After the line with the name of the node.
    pub greeting: Vec<u8>,
    /// The answer to INFO.
    pub info: Vec<u8>,
    /// The answer to AKTUELL.
    pub news: Vec<u8>,
    /// The answer to HELP.
    pub help: Vec<u8>,
}

impl Config {
    /// The call the node names itself with.
    pub(crate) fn call(&self) -> Option<Callsign> {
        self.calls.first().copied()
    }

    pub(crate) fn port(&self, port: Port) -> Option<&PortConfig> {
        self.ports.iter().find(|p| p.port == port)
    }

    pub(crate) fn by_number(&self, number: u32) -> Option<&PortConfig> {
        self.ports.iter().find(|p| p.number == number)
    }
}

/// A port of the node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortConfig {
    pub port: Port,
    /// The number users know it by.
    pub number: u32,
    pub name: String,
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

/// A text as UI frame again and again: `minutes port destination [digipeaters] :text`, as
/// FlexNet's beacon file has it; port `*`: every port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beacon {
    /// 1 to 1440.
    pub minutes: u32,
    /// Number of the port; None: every port.
    pub port: Option<u32>,
    pub destination: Callsign,
    pub via: Vec<Digi>,
    pub text: Vec<u8>,
}

impl Beacon {
    /// The line as it is on the air (its text need not be ASCII). None: the line is none.
    pub fn parse(line: &[u8]) -> Option<Beacon> {
        let colon = line.iter().position(|&b| b == b':')?;
        let (head, text) = (std::str::from_utf8(&line[..colon]).ok()?, &line[colon + 1..]);
        let mut words = head.split_whitespace();
        let minutes = words.next()?.parse().ok()?;
        let port = match words.next()? {
            "*" => None,
            p => Some(p.parse().ok()?),
        };
        let (destination, via) = ax25::parse_path(&words.collect::<Vec<_>>().join(" "))?;
        let text = text.trim_ascii();
        let fits = (1..=1440).contains(&minutes) && (1..=ax25::MAX_INFO).contains(&text.len());
        fits.then(|| Beacon { minutes, port, destination, via, text: text.to_vec() })
    }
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
