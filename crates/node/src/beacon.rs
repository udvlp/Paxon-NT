//! The beacons of the settings: their lines, what stands in place of the variables of their
//! texts, and when they go out. A beacon that is due soon goes along with whatever is sent on
//! its port before ([`Node::ride`]): it needs no transmission of its own then.

use ax25::{Callsign, Digi, Frame, PID_TEXT};

use crate::{Action, Clock, Node, Port, commands::duration};

/// The first beacons go out so long after the start, each then in its own time.
const FIRST_BEACON: u64 = 60_000;
/// A beacon goes along with other frames so long before its time at most, and at most this
/// part of its interval.
const MAX_EARLY: u64 = 30_000;
const EARLY_PART: u64 = 10;

/// A text as UI frame again and again: `minutes port destination [digipeaters] :text`, as
/// FlexNet's beacon file has it; port `*`: every port.
///
/// Variables of the text: `%T` and `%D` the time and date of the computer, `%Z` the time in
/// UTC as APRS has it (`241305z`), `%V` the version, `%U` how long the node runs, `%C` its call,
/// `%(name)` the first line of a file, `%%` a percent sign. Other text stays as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beacon {
    /// 1 to 1440.
    pub minutes: u32,
    /// Number of the port; None: every port.
    pub port: Option<u32>,
    pub destination: Callsign,
    pub via: Vec<Digi>,
    /// With its variables.
    pub text: Vec<u8>,
}

/// A part of the text of a beacon as it goes out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(Vec<u8>),
    /// The first line of this file; without it the beacon does not go out.
    File(String),
}

/// A variable of a text.
#[derive(Debug, PartialEq, Eq)]
enum Variable<'a> {
    Letter(u8),
    File(&'a [u8]),
}

/// Whether a beacon may name the file: it lies in the folder for them itself, wherever the
/// program runs. The sysop can change beacons over the air.
fn is_file_name(name: &[u8]) -> bool {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    let stem: Vec<u8> =
        name.iter().take_while(|&&b| b != b'.').map(u8::to_ascii_uppercase).collect();
    // (devices on Windows, whatever follows the point)
    let device = matches!(&stem[..], b"CON" | b"PRN" | b"AUX" | b"NUL")
        || matches!(&stem[..], [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']);
    (1..=64).contains(&name.len())
        && name.iter().all(plain)
        && name[0] != b'.'
        && name.last() != Some(&b'.')
        && !device
}

/// Splits a text at its first variable: what stands before it, the variable, the rest.
fn variable(text: &[u8]) -> Option<(&[u8], Variable<'_>, &[u8])> {
    let mut from = 0;
    while let Some(i) = text[from..].iter().position(|&b| b == b'%').map(|i| from + i) {
        let rest = &text[i + 1..];
        match rest.first() {
            Some(b @ (b'T' | b'D' | b'Z' | b'V' | b'U' | b'C' | b'%')) => {
                return Some((&text[..i], Variable::Letter(*b), &rest[1..]));
            }
            Some(b'(') => {
                if let Some(end) = rest.iter().position(|&b| b == b')') {
                    return Some((&text[..i], Variable::File(&rest[1..end]), &rest[end + 1..]));
                }
            }
            _ => {}
        }
        from = i + 1;
    }
    None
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
        let text = text.trim_ascii().to_vec();
        let mut rest = &text[..];
        while let Some((_, v, after)) = variable(rest) {
            if matches!(v, Variable::File(name) if !is_file_name(name)) {
                return None;
            }
            rest = after;
        }
        let fits = (1..=1440).contains(&minutes) && (1..=ax25::MAX_INFO).contains(&text.len());
        fits.then_some(Beacon { minutes, port, destination, via, text })
    }

    /// The files its text names.
    pub fn files(&self) -> Vec<String> {
        let mut files = Vec::new();
        let mut rest = &self.text[..];
        while let Some((_, v, after)) = variable(rest) {
            if let Variable::File(name) = v {
                files.push(String::from_utf8_lossy(name).into_owned());
            }
            rest = after;
        }
        files
    }

    /// The text at `now`; `up`: how long the node runs (ms).
    fn pieces(&self, now: Clock, up: u64, call: Callsign, version: &str) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut text = Vec::new();
        let mut rest = &self.text[..];
        while let Some((before, v, after)) = variable(rest) {
            text.extend_from_slice(before);
            match v {
                Variable::File(name) => {
                    if !text.is_empty() {
                        pieces.push(Piece::Text(std::mem::take(&mut text)));
                    }
                    pieces.push(Piece::File(String::from_utf8_lossy(name).into_owned()));
                }
                Variable::Letter(b) => {
                    let value = match b {
                        b'T' => now.wall.strftime("%H:%M").to_string(),
                        b'D' => now.wall.strftime("%Y-%m-%d").to_string(),
                        b'Z' => {
                            let (days, s) =
                                (now.unix.div_euclid(86_400), now.unix.rem_euclid(86_400));
                            let day = jiff::civil::date(1970, 1, 1)
                                .checked_add(jiff::Span::new().days(days))
                                .map_or(1, |d| d.day());
                            format!("{day:02}{:02}{:02}z", s / 3600, s / 60 % 60)
                        }
                        b'V' => version.to_string(),
                        b'U' => duration(up),
                        b'C' => call.to_string(),
                        _ => "%".to_string(),
                    };
                    text.extend(value.bytes());
                }
            }
            rest = after;
        }
        text.extend_from_slice(rest);
        if !text.is_empty() {
            pieces.push(Piece::Text(text));
        }
        pieces
    }

    /// How long before its time it may go along with other frames.
    fn early(&self) -> u64 {
        (u64::from(self.minutes) * 60_000 / EARLY_PART).min(MAX_EARLY)
    }

    fn is_for(&self, number: u32) -> bool {
        self.port.is_none_or(|n| n == number)
    }
}

impl Node {
    /// Beacon `b` on `ports`.
    fn beacon(&self, now: Clock, b: &Beacon, ports: &[Port]) -> Vec<Action> {
        let Some(src) = self.config.call() else { return Vec::new() };
        let mut frame = Frame {
            src,
            dest: b.destination,
            via: b.via.clone(),
            control: ax25::Unnumbered::Ui.into(),
            cmd: true,
            v2: true,
            pid: PID_TEXT,
            ..Frame::default()
        };
        let up = now.ms.saturating_sub(self.start.unwrap_or(now.ms));
        let text = b.pieces(now, up, src, &self.config.version);
        if let [Piece::Text(t)] = &text[..] {
            frame.info = t.clone();
            frame.info.truncate(ax25::MAX_INFO);
            let frame = frame.encode();
            let send = |&port: &Port| Action::SendFrame { port, frame: frame.clone() };
            return ports.iter().map(send).collect();
        }
        let send = |&port: &Port| Action::SendBeacon {
            port,
            frame: Box::new(frame.clone()),
            text: text.clone(),
        };
        ports.iter().map(send).collect()
    }

    /// Sends the beacons that are due; the time of the next one.
    pub(crate) fn run_beacons(&mut self, now: Clock) -> Option<u64> {
        self.config.call()?;
        self.beacons.resize(self.config.beacons.len(), now.ms + FIRST_BEACON);
        for i in 0..self.config.beacons.len() {
            if self.beacons[i] > now.ms {
                continue;
            }
            let b = &self.config.beacons[i];
            self.beacons[i] = now.ms + u64::from(b.minutes) * 60_000;
            let ports = self.config.ports.iter().filter(|p| b.is_for(p.number)).map(|p| p.port);
            let ports: Vec<Port> =
                ports.filter(|p| !self.beacons_early.contains(&(i, *p))).collect();
            let actions = self.beacon(now, b, &ports);
            self.beacons_early.retain(|(n, _)| *n != i);
            self.actions.extend(actions);
        }
        self.beacons.iter().min().copied()
    }

    /// The beacons that may go out on the port now, before their time.
    fn riders(&self, now: Clock, port: Port) -> impl Iterator<Item = usize> + '_ {
        let number = self.config.port(port).map(|p| p.number);
        let all = self.config.beacons.iter().zip(&self.beacons).enumerate();
        all.filter(move |(i, (b, next))| {
            number.is_some_and(|n| b.is_for(n))
                && now.ms < **next
                && now.ms + b.early() >= **next
                && !self.beacons_early.contains(&(*i, port))
        })
        .map(|(i, _)| i)
    }

    /// Whether [`Node::ride`] has something for the port.
    pub fn rides(&self, now: Clock, port: Port) -> bool {
        self.config.call().is_some() && self.riders(now, port).next().is_some()
    }

    /// Frames are about to be sent on `port`: the beacons that go along with them, though their
    /// time has not come yet. They do not go out there again when it comes.
    pub fn ride(&mut self, now: Clock, port: Port) -> Vec<Action> {
        let riders: Vec<usize> = self.riders(now, port).collect();
        let send = |&i: &usize| self.beacon(now, &self.config.beacons[i], &[port]);
        let actions = riders.iter().flat_map(send).collect();
        self.beacons_early.extend(riders.into_iter().map(|i| (i, port)));
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beacon(text: &str) -> Option<Beacon> {
        Beacon::parse(format!("10 1 QST :{text}").as_bytes())
    }

    fn at() -> Clock {
        let wall = jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0);
        Clock { ms: 0, wall, unix: crate::UNIX }
    }

    fn pieces(text: &str) -> Vec<Piece> {
        let call = Callsign::parse("DB0NOD-2").unwrap();
        beacon(text).unwrap().pieces(at(), 90_061_000, call, "4.0.1")
    }

    #[test]
    fn variables() {
        let text = |t: &str| vec![Piece::Text(t.into())];
        for (line, sent) in [
            ("%C %D %T", "DB0NOD-2 2026-12-24 14:05"),
            ("%Z PaxNet %V, up %U", "241305z PaxNet 4.0.1, up 1d 01:01:01"),
            ("100%% of 5% %x %", "100% of 5% %x %"),
            ("%%T %(open", "%T %(open"),
        ] {
            assert_eq!(pieces(line), text(sent), "{line}");
        }
    }

    #[test]
    fn files() {
        let (text, file) = (|t: &str| Piece::Text(t.into()), |f: &str| Piece::File(f.into()));
        assert_eq!(pieces("%(wx.txt)"), [file("wx.txt")]);
        assert_eq!(
            pieces("%T: %(a)%(b-1_x.dat) C"),
            [text("14:05: "), file("a"), file("b-1_x.dat"), text(" C")]
        );
        assert_eq!(beacon("%(a) %T %(b)").unwrap().files(), ["a", "b"]);
        for name in [
            "",
            "..",
            ".x",
            "../a",
            "/etc/passwd",
            "a/b",
            r"a\b",
            "C:x",
            "a b",
            "a.",
            "nul",
            "Com1.txt",
            "lpt9",
        ] {
            assert_eq!(beacon(&format!("x %({name})")), None, "{name}");
        }
        assert!(beacon("%(console.txt)").is_some());
    }
}
