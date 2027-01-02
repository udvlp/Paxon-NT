//! The settings of the node as the sysop changes them at the prompt, with the commands of
//! FlexNet where it has one: here the lines are read, the core changes the settings
//! ([`Action::Change`]) and answers ([`Input::Answer`](crate::Input::Answer)).

use ax25::Callsign;

use crate::attach::Attach;
use crate::commands::Command;
use crate::{Action, ConversLink, LinkConfig, LinkId, Node};

/// How ATTACH is written.
const ATTACH: &str = "ATTACH port kind place [options] [name], see HELP ATTACH";

/// The longest text the sysop writes, in bytes.
const MAX_TEXT: usize = 8000;

/// A text of the settings, or a list with a line for each entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Text {
    News,
    Beacons,
    Greeting,
    Help,
    Info,
    /// The sysop's own commands
    Commands,
    /// The ways FIND asks on
    Search,
    /// Ports on one transmitter
    Shared,
    /// Convers servers of other nodes
    Convers,
    Blocked,
    /// The boards of the mailbox
    Boards,
}

impl Text {
    /// Each with its letter of WRITE: FlexNet's, and six more.
    const ALL: [(char, Text); 11] = [
        ('A', Text::News),
        ('B', Text::Beacons),
        ('C', Text::Greeting),
        ('H', Text::Help),
        ('I', Text::Info),
        ('M', Text::Commands),
        ('R', Text::Boards),
        ('S', Text::Search),
        ('T', Text::Shared),
        ('V', Text::Convers),
        ('X', Text::Blocked),
    ];

    fn of(word: &str) -> Option<Text> {
        let is = |(c, _): &&(char, Text)| word.eq_ignore_ascii_case(c.encode_utf8(&mut [0; 4]));
        Text::ALL.iter().find(is).map(|(_, t)| *t)
    }

    fn letter(self) -> char {
        Text::ALL.iter().find(|(_, t)| *t == self).map_or('?', |(c, _)| *c)
    }
}

/// What the node does on a port: all of it, as FlexNet's MODE has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mode {
    pub off: bool,
    /// FlexNet neighbours find each other.
    pub find: bool,
    /// DAMA master.
    pub dama: bool,
    /// NODES broadcasts are sent and taken.
    pub netrom: bool,
    /// Only nodes may connect.
    pub closed: bool,
    /// The program takes no connects there.
    pub only: bool,
}

impl Mode {
    fn parse(letters: &str) -> Option<Mode> {
        let mut m = Mode::default();
        for c in letters.chars() {
            match c.to_ascii_lowercase() {
                '-' => m.off = true,
                '+' => {}
                'a' => m.find = true,
                'm' => m.dama = true,
                'n' => m.netrom = true,
                'k' => m.closed = true,
                'p' => m.only = true,
                _ => return None,
            }
        }
        (!(m.off && letters.contains('+'))).then_some(m)
    }
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.off { "-" } else { "+" })?;
        for (on, c) in [
            (self.find, "a"),
            (self.dama, "m"),
            (self.netrom, "n"),
            (self.closed, "k"),
            (self.only, "p"),
        ] {
            f.write_str(if on { c } else { "" })?;
        }
        Ok(())
    }
}

/// A single value of SET.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Alias,
    Nodes,
    Horizon,
    Connects,
    Timeout,
}

impl Item {
    pub const ALL: [(&str, Item); 5] = [
        ("ALIAS", Item::Alias),
        ("NODES", Item::Nodes),
        ("HORIZON", Item::Horizon),
        ("CONNECTS", Item::Connects),
        ("TIMEOUT", Item::Timeout),
    ];
}

/// How a port gets at its channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// In 10 ms.
    TxDelay,
    /// 0 to 255: the chance of (value + 1) / 256 to send in a slot.
    Persistence,
    /// In 10 ms.
    SlotTime,
}

/// What a sysop asks of the settings. Ports are named by their numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// The call without SSID, the lowest and the highest SSID.
    Calls {
        call: String,
        low: u8,
        high: u8,
    },
    /// A neighbour, its line of the settings ([`LinkConfig::parse`]): instead of the one there
    /// with the same call, port and protocol.
    Link(String),
    /// All lines of a neighbour go.
    Unlink {
        port: Option<u32>,
        call: Callsign,
    },
    Number {
        port: u32,
        number: u32,
    },
    /// The channel access of a port.
    Access {
        port: u32,
        item: Access,
        value: u32,
    },
    /// Nothing is changed: the port is closed and opened anew.
    Restart(u32),
    /// A port comes, or the one with this number has another partner or place.
    Attach {
        port: u32,
        device: Attach,
    },
    /// A port goes.
    Detach(u32),
    Mode {
        port: u32,
        mode: Mode,
    },
    Set {
        item: Item,
        value: String,
    },
    /// Its lines, each ending with CR, as they came.
    Write {
        text: Text,
        lines: Vec<u8>,
    },
    /// A partner of the convers: instead of the line there that leads to the same server.
    Partner(ConversLink),
    /// The partner goes, "all": all of them.
    NoPartner(String),
    /// Keeps what is on trial.
    Keep,
    /// Takes back what is on trial.
    Back,
    /// Nothing is changed: the modem of a port calibrates; 0 ends it.
    Calibrate {
        port: u32,
        minutes: u32,
    },
    /// The modes of one port or of all are shown ...
    ShowModes(Option<u32>),
    /// ... the ports as ATTACH takes them ...
    ShowAttached,
    /// ... the serial ports of the computer ...
    ShowSerial,
    /// ... what is on trial ...
    ShowTrial,
    /// ... a text ...
    Read(Text),
    /// ... the values of SET.
    ShowItems,
}

impl Change {
    /// Whether the sysop may be shut out by it: it is on trial until kept. Texts are not.
    pub fn may_shut_out(&self) -> bool {
        match self {
            Change::Set { item, .. } => *item != Item::Timeout,
            Change::Write { text, .. } => matches!(text, Text::Shared | Text::Blocked),
            Change::Partner(_)
            | Change::NoPartner(_)
            | Change::Calibrate { .. }
            | Change::Restart(_) => false,
            _ => true,
        }
    }

    /// The command that asks for the change, of a text that of WRITE alone.
    pub fn typed(&self) -> String {
        match self {
            Change::Calls { call, low, high } => format!("MY {call} {low} {high}"),
            Change::Link(line) => format!("L {line}"),
            Change::Unlink { port: Some(port), call } => format!("L - {port} {call}"),
            Change::Unlink { port: None, call } => format!("L - {call}"),
            Change::Number { port, number } => format!("P N {number} {port}"),
            Change::Access { port, item, value } => {
                let letter = match item {
                    Access::TxDelay => 'T',
                    Access::Persistence => 'P',
                    Access::SlotTime => 'W',
                };
                format!("P {letter} {value} {port}")
            }
            Change::Restart(port) => format!("RESET {port}"),
            // (the core knows the device)
            Change::Attach { port, device } => {
                format!("ATTACH {port} {} {}", device.kind.name(), device.place)
            }
            Change::Detach(port) => format!("DETACH {port}"),
            Change::Mode { port, mode } => format!("MODE {port} {mode}"),
            Change::Set { item, value } => {
                let name = Item::ALL.iter().find(|(_, i)| i == item).map_or("", |(n, _)| n);
                format!("SET {name} {value}").trim_end().to_string()
            }
            Change::Write { text, .. } => format!("WRITE {}", text.letter()),
            Change::Partner(link) => format!("/links + {link}"),
            Change::NoPartner(name) => format!("/links - {name}"),
            Change::Keep => "COMMIT".into(),
            Change::Back => "ROLLBACK".into(),
            Change::Calibrate { port, minutes } => format!("CAL {port} {minutes}"),
            Change::ShowModes(port) => match port {
                Some(port) => format!("MODE {port}"),
                None => "MODE".into(),
            },
            Change::ShowAttached => "ATTACH".into(),
            Change::ShowSerial => "ATTACH ?".into(),
            Change::ShowTrial => "PENDING".into(),
            Change::Read(text) => format!("READ {}", text.letter()),
            Change::ShowItems => "SET".into(),
        }
    }

    /// The change a command line asks for; None: it only wants to see what everybody may.
    /// Err: how it is written.
    pub(crate) fn of(command: Command, args: &[&str]) -> Option<Result<Change, &'static str>> {
        let number = |w: Option<&&str>| w.and_then(|w| w.parse::<u32>().ok());
        let first = args.first().map(|a| a.to_ascii_uppercase()).unwrap_or_default();
        Some(match command {
            Command::MyCall if !args.is_empty() => {
                Change::calls(args).ok_or("MY call [low [high]]")
            }
            Command::Links if first == "-" => Change::unlink(args).ok_or("L - [port] call"),
            Command::Links if args.len() > 1 => {
                let line = separate(args).join(" ").to_ascii_uppercase();
                let known = LinkConfig::parse(&line).map(|_| Change::Link(line));
                known.ok_or("L port call [digipeaters] [kind] [number] [option]")
            }
            Command::Parms if matches!(first.as_str(), "I" | "N" | "P" | "T" | "W") => {
                let (a, b) = (number(args.get(1)), number(args.get(2)));
                match (first.as_str(), a, b, args.len()) {
                    ("I", Some(m), None, 2) => {
                        Ok(Change::Set { item: Item::Timeout, value: m.to_string() })
                    }
                    ("N", Some(number), Some(port), 3) => Ok(Change::Number { port, number }),
                    ("T", Some(value), Some(port), 3) => {
                        Ok(Change::Access { port, item: Access::TxDelay, value })
                    }
                    ("P", Some(value), Some(port), 3) => {
                        Ok(Change::Access { port, item: Access::Persistence, value })
                    }
                    ("W", Some(value), Some(port), 3) => {
                        Ok(Change::Access { port, item: Access::SlotTime, value })
                    }
                    _ => Err("P I minutes, P N number port, P T|P|W value port"),
                }
            }
            Command::Mode => match (args.len(), number(args.first())) {
                (0, _) => Ok(Change::ShowModes(None)),
                (1, Some(port)) => Ok(Change::ShowModes(Some(port))),
                (_, Some(port)) => {
                    let mode = Mode::parse(&args[1..].concat());
                    mode.map(|mode| Change::Mode { port, mode }).ok_or("MODE port [-+amnkp]")
                }
                _ => Err("MODE port [-+amnkp]"),
            },
            Command::Set if args.is_empty() => Ok(Change::ShowItems),
            Command::Set => {
                let item = Item::ALL.iter().find(|(name, _)| *name == first);
                match (item, args.len()) {
                    // (no value: no alias)
                    (Some(&(_, item)), 1) if item == Item::Alias => {
                        Ok(Change::Set { item, value: String::new() })
                    }
                    (Some(&(_, item)), 2) => Ok(Change::Set { item, value: args[1].into() }),
                    _ => Err("SET ALIAS|NODES|HORIZON|CONNECTS|TIMEOUT value"),
                }
            }
            Command::Read => match (args.len(), Text::of(&first)) {
                (1, Some(t)) => Ok(Change::Read(t)),
                _ => Err("READ a|b|c|h|i|m|r|s|t|v|x"),
            },
            Command::Keep => Ok(Change::Keep),
            Command::Back => Ok(Change::Back),
            Command::Pending => Ok(Change::ShowTrial),
            Command::Attach if args.is_empty() => Ok(Change::ShowAttached),
            Command::Attach if args == ["?"] => Ok(Change::ShowSerial),
            Command::Attach => {
                let device = Attach::parse(&args[1..]);
                let change = |(port, device)| Change::Attach { port, device };
                number(args.first()).zip(device).map(change).ok_or(ATTACH)
            }
            Command::Detach => match (number(args.first()), args.len()) {
                (Some(port), 1) => Ok(Change::Detach(port)),
                _ => Err("DETACH port"),
            },
            // (with a call it is the link to a neighbour)
            Command::Reset if args.len() < 2 && !first.contains(':') => {
                number(args.first()).map(Change::Restart).ok_or("RESET port [call]")
            }
            Command::Calibrate => {
                let minutes = args.get(1).map_or(Some(1), |m| m.parse().ok());
                match (number(args.first()), minutes, args.len()) {
                    (Some(port), Some(minutes), 1 | 2) => Ok(Change::Calibrate { port, minutes }),
                    _ => Err("CAL port [minutes]"),
                }
            }
            _ => return None,
        })
    }

    /// `MY call [low [high]]`, also `MY call-low [high]`
    fn calls(args: &[&str]) -> Option<Change> {
        // (a number alone is one that was forgotten)
        let c = Callsign::parse(args[0]).filter(|c| {
            let has = |f: fn(&char) -> bool| c.call().chars().any(|c| f(&c));
            has(char::is_ascii_alphabetic) && has(char::is_ascii_digit)
        })?;
        let mut ssids = args[1..].iter().map(|a| a.parse::<u8>().ok().filter(|s| *s <= 15));
        let low = match args[0].contains('-') {
            true => c.ssid(),
            false => ssids.next().unwrap_or(Some(0))?,
        };
        let high = ssids.next().unwrap_or(Some(low))?;
        (low <= high && ssids.next().is_none()).then(|| Change::Calls {
            call: c.call().to_string(),
            low,
            high,
        })
    }

    fn unlink(args: &[&str]) -> Option<Change> {
        let (port, call) = match separate(&args[1..])[..] {
            [call] => (None, call),
            [port, call] => (Some(port.parse().ok()?), call),
            _ => return None,
        };
        Some(Change::Unlink { port, call: Callsign::parse(call)? })
    }
}

/// A neighbour as it is named in a command: `port call`, as in its line of the settings, or
/// `port:call`, as in a connect. The words, port and callsign apart.
pub(crate) fn separate<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let Some((first, rest)) = args.split_first() else { return Vec::new() };
    let first = first.split_once(':').map_or(vec![*first], |(port, call)| vec![port, call]);
    first.into_iter().chain(rest.iter().copied()).collect()
}

/// A text the sysop is writing.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Writing {
    text: Text,
    lines: Vec<u8>,
}

impl Node {
    /// Hands the core what the sysop asks for. The prompt comes with the answer.
    pub(crate) fn ask_change(&mut self, link: LinkId, change: Change) {
        let Some(l) = self.links.get_mut(&link) else { return };
        let (port, peer, since) = (l.port, l.peer, l.since);
        let Some(s) = l.session() else { return };
        s.waits = true;
        self.actions.push(Action::Change { link, port, peer, since, change });
    }

    /// The answer of the core.
    pub(crate) fn answered(&mut self, link: LinkId, text: &[u8]) {
        let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) else { return };
        if std::mem::take(&mut s.waits) {
            let convers = s.convers;
            self.text(link, text);
            if !convers {
                self.prompt(link);
            }
        }
    }

    /// WRITE: the lines that follow are the text.
    pub(crate) fn begin_text(&mut self, link: LinkId, args: &[&str]) -> bool {
        let text = args.first().filter(|_| args.len() == 1).and_then(|a| Text::of(a));
        let Some(text) = text else {
            self.say(link, &airtext::usage("WRITE a|b|c|h|i|m|r|s|t|v|x"));
            return false;
        };
        if let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) {
            s.writing = Some(Writing { text, lines: Vec::new() });
        }
        self.say(link, "*** the new text, /EX ends it, /AB leaves the old one\r");
        true
    }

    /// A line for the text being written; ends it at `/EX` or Ctrl-Z.
    pub(crate) fn text_line(&mut self, link: LinkId, mut w: Writing, line: &[u8]) {
        if line.eq_ignore_ascii_case(b"/AB") {
            self.say(link, "*** nothing changed\r");
            return self.prompt(link);
        }
        let ctrl_z = line.iter().position(|&b| b == 0x1A);
        let line = &line[..ctrl_z.unwrap_or(line.len())];
        let end = ctrl_z.is_some() || line.eq_ignore_ascii_case(b"/EX");
        let last = end && (ctrl_z.is_none() || line.is_empty());
        if !last && w.lines.len() <= MAX_TEXT {
            w.lines.extend_from_slice(line);
            w.lines.push(b'\r');
        }
        if !end {
            if let Some(s) = self.links.get_mut(&link).and_then(|l| l.session()) {
                s.writing = Some(w);
            }
            return;
        }
        if w.lines.len() > MAX_TEXT {
            self.say(link, "*** too long, nothing changed\r");
            return self.prompt(link);
        }
        self.ask_change(link, Change::Write { text: w.text, lines: w.lines });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(line: &str) -> Option<Result<Change, &'static str>> {
        let mut words = line.split_whitespace();
        let command = Command::find(words.next().unwrap()).unwrap();
        Change::of(command, &words.collect::<Vec<_>>())
    }

    #[test]
    fn what_a_sysop_types() {
        let calls = |call: &str, low, high| Change::Calls { call: call.into(), low, high };
        let link = |l: &str| Change::Link(l.into());
        let set = |item, value: &str| Change::Set { item, value: value.into() };
        let mode = |port, mode| Change::Mode { port, mode };
        let db0abc = Callsign::parse("DB0ABC-1").unwrap();
        for (line, change) in [
            ("my db0nod", calls("DB0NOD", 0, 0)),
            ("my db0nod 2 9", calls("DB0NOD", 2, 9)),
            ("my db0nod-3 5", calls("DB0NOD", 3, 5)),
            ("l 2 db0abc-1 >", link("2 DB0ABC-1 >")),
            ("l - db0abc-1", Change::Unlink { port: None, call: db0abc }),
            ("l - 2 db0abc-1", Change::Unlink { port: Some(2), call: db0abc }),
            ("l - 2:db0abc-1", Change::Unlink { port: Some(2), call: db0abc }),
            ("l 14:oe9mkv )", Change::Link("14 OE9MKV )".into())),
            ("l 1 db0abc-8 9 $", Change::Link("1 DB0ABC-8 9 $".into())),
            ("l 1:db0abc-8 #", Change::Link("1 DB0ABC-8 #".into())),
            ("p i 90", set(Item::Timeout, "90")),
            ("p n 7 1", Change::Number { port: 1, number: 7 }),
            ("p t 25 1", Change::Access { port: 1, item: Access::TxDelay, value: 25 }),
            ("p p 63 1", Change::Access { port: 1, item: Access::Persistence, value: 63 }),
            ("p w 10 2", Change::Access { port: 2, item: Access::SlotTime, value: 10 }),
            ("reset 2", Change::Restart(2)),
            ("mode", Change::ShowModes(None)),
            ("mode 1", Change::ShowModes(Some(1))),
            ("mode 1 -", mode(1, Mode { off: true, ..Mode::default() })),
            ("mode 1 +", mode(1, Mode::default())),
            ("mode 1 am", mode(1, Mode { find: true, dama: true, ..Mode::default() })),
            ("set", Change::ShowItems),
            ("set alias giess", set(Item::Alias, "giess")),
            ("set alias", set(Item::Alias, "")),
            ("read x", Change::Read(Text::Blocked)),
            ("read m", Change::Read(Text::Commands)),
            ("read r", Change::Read(Text::Boards)),
            ("commit", Change::Keep),
            ("com", Change::Keep),
            ("rollback", Change::Back),
            ("roll", Change::Back),
            ("cal 2", Change::Calibrate { port: 2, minutes: 1 }),
            ("cal 2 5", Change::Calibrate { port: 2, minutes: 5 }),
            ("ca 2 0", Change::Calibrate { port: 2, minutes: 0 }),
            ("attach", Change::ShowAttached),
            ("attach ?", Change::ShowSerial),
            ("pending", Change::ShowTrial),
            ("pend", Change::ShowTrial),
            ("det 16", Change::Detach(16)),
            ("at 16 axudp 192.0.2.1 l1234 Berg", {
                let device = Attach::parse(&["AXUDP", "192.0.2.1", "L1234", "Berg"]).unwrap();
                Change::Attach { port: 16, device }
            }),
        ] {
            let typed = change.typed();
            // (of a device the core knows more, and adds it)
            if !matches!(change, Change::Attach { .. }) {
                assert_eq!(of(&typed), Some(Ok(change.clone())), "{typed}");
            }
            assert_eq!(of(line), Some(Ok(change)), "{line}");
        }
        for wrong in [
            "my db0nod 5 2",
            "cal",
            "cal x",
            "cal 2 x",
            "cal 2 1 1",
            "attach 16",
            "attach axudp 192.0.2.1",
            "attach 16 kiss x",
            "detach",
            "detach x",
            "detach 1 2",
            "my db0nod 16",
            "my db0nod 1 2 3",
            "my ?",
            "l 2 db0abc ?",
            "my 5",
            "l -",
            "l - :db0abc",
            "l - 2: db0abc",
            "p t 25",
            "p n x 1",
            "p i",
            "mode x",
            "mode 1 z",
            "mode 1 -+",
            "set x 1",
            "set nodes",
            "read",
            "read y",
        ] {
            assert!(matches!(of(wrong), Some(Err(_))), "{wrong}");
        }
        // as everybody
        for line in ["my", "l", "l *", "p", "p *", "u", "h"] {
            assert_eq!(of(line), None, "{line}");
        }
    }

    #[test]
    fn a_mode_reads_as_it_is_written() {
        for m in ["+", "-", "+amnkp", "-n"] {
            assert_eq!(Mode::parse(m).unwrap().to_string(), m);
        }
    }
}
