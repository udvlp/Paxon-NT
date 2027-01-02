//! The record of a session: what visitors and a sysop type at the prompt, in the convers and in
//! the mailbox, and what they get, every command once and every refusal. It is read to see
//! whether the three look alike, and a change of an answer shows as a change of the record.

use std::collections::BTreeMap;

use super::*;
use crate::beacon::Beacon;
use crate::session::PROMPT;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/net_tests/session.txt");

const PASSWORD: &str = "abcdefghijklmnopqrst";

/// What the stations get, as lines of a file:
///
/// ```text
/// ## a part of the session
/// DL2BBB-7> what the station types
/// | a line it gets
/// : the rest without an end of line (a prompt)
/// DL1AAA: | a line another station gets meanwhile
/// ```
///
/// A control character is `<07>`, a blank at the end of a line `<20>`.
#[derive(Default)]
struct Record {
    text: String,
}

fn shown(line: &str) -> String {
    let mut s = String::new();
    for c in line.chars() {
        match c {
            '\0'..='\x1F' | '\x7F' => s.push_str(&format!("<{:02X}>", c as u32)),
            c => s.push(c),
        }
    }
    if s.ends_with(' ') {
        s.pop();
        s.push_str("<20>");
    }
    s
}

impl Record {
    fn part(&mut self, title: &str) {
        self.text.push_str(&format!("\n## {title}\n"));
    }

    /// What `s` has got since the last time, with `before` in front of each line.
    fn got(&mut self, net: &mut Net, s: usize, before: &str) {
        let text = std::mem::take(&mut net.stations[s].text);
        let mut lines: Vec<&str> = text.split('\r').collect();
        let rest = lines.pop().unwrap_or_default();
        for l in lines {
            self.text.push_str(format!("{before}| {}", shown(l)).trim_end());
            self.text.push('\n');
        }
        if !rest.is_empty() {
            self.text.push_str(&format!("{before}: {}\n", shown(rest)));
        }
    }

    /// The station connects to the node.
    fn comes(&mut self, net: &mut Net, s: usize, to: &str) {
        net.call(s, to, "");
        self.text.push_str(&format!("{} connects to {to}\n", net.stations[s].call));
        self.got(net, s, "");
    }

    /// The station types the lines, one after the other.
    fn types(&mut self, net: &mut Net, s: usize, lines: &[&str]) {
        for line in lines {
            self.wait(net, s, line, 20_000);
        }
    }

    /// The station types a line; what it and the others get within `ms`.
    fn wait(&mut self, net: &mut Net, s: usize, line: &str, ms: u64) -> String {
        let others: Vec<usize> = (0..net.stations.len()).filter(|o| *o != s).collect();
        for &o in &others {
            net.stations[o].text.clear();
        }
        net.line(s, line, ms);
        // what the core would answer to the sysop is not part of the node
        let changes = |(n, a): &(usize, Action)| match a {
            Action::Change { link, .. } => Some((*n, *link)),
            _ => None,
        };
        let asked: Vec<(usize, LinkId)> = net.actions.iter().filter_map(changes).collect();
        net.actions.clear();
        for (n, link) in asked {
            let text = b"(the answer of the core)\r".to_vec();
            net.input(n, Input::Answer { link, text });
            net.run(2000);
        }
        let text = net.stations[s].text.replace('\r', "\n");
        self.text.push_str(format!("{}> {}", net.stations[s].call, shown(line)).trim_end());
        self.text.push('\n');
        self.got(net, s, "");
        for o in others {
            let before = format!("{}: ", net.stations[o].call);
            self.got(net, o, &before);
        }
        text
    }

    /// The station answers the question for the password.
    fn logs_in(&mut self, net: &mut Net, s: usize, node: &str) {
        let asked = self.wait(net, s, "sysop", 20_000);
        let (_, places) = asked.split_once(&format!("{node}> ")).expect("no question");
        let places = places.lines().next().unwrap().split(' ');
        let answer: String = places
            .map(|p| char::from(PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1]))
            .collect();
        net.line(s, &answer, 20_000);
        self.text.push_str(&format!("{}> (the answer)\n", net.stations[s].call));
        self.got(net, s, "");
    }
}

fn mailbox(boards: &[&str], info: &str) -> ::mailbox::Config {
    ::mailbox::Config {
        on: true,
        boards: boards.iter().map(|b| ::mailbox::Board::parse(b.as_bytes()).unwrap()).collect(),
        info: info.into(),
        max_size: 65_536,
        unread_days: 180,
        ..::mailbox::Config::default()
    }
}

/// Three nodes in a row, the first with everything a visitor can use.
fn full() -> Net {
    row(&ROW[..3], |i, c| {
        if i == 0 {
            c.sysop_password = PASSWORD.into();
            c.info = b"DB0AAA, JN48XX, 600 m\rSysop: Tom, DL1AAA\r".to_vec();
            c.news = b"The link to DB0BBB works again.\r".to_vec();
            c.beacons = vec![Beacon::parse(b"30 3 QST DB0AAA :PaxNet in Ulm").unwrap()];
            c.mailbox = mailbox(
                &["ALL 90 Everything for everybody", "NEWS 0 S From the sysop"],
                "The mailbox of DB0AAA, for the hams around Ulm.",
            );
        }
    })
}

/// Everything, with a full node and with one where nothing is.
fn record() -> String {
    let mut r = Record::default();
    let mut net = full();
    let sysop = net.station(0, 3, "DL1AAA");
    let tom = net.station(0, 3, "DL2BBB-7");
    net.station(2, 3, "DL3CCC");
    net.run(30 * 60_000);
    for (from, to, via) in [("DL4DDD-15", "QST", None), ("DL5EEE", "DB0AAA", Some("DB0ZZR"))] {
        let via = via.iter().map(|v| Digi { call: call(v), repeated: true }).collect();
        let frame = Frame { src: call(from), dest: call(to), via, ..Frame::default() };
        net.input(0, Input::Heard { port: Port(3), frame });
    }

    r.part("the prompt, a visitor");
    r.comes(&mut net, tom, "DB0AAA");
    r.types(
        &mut net,
        tom,
        &[
            "",
            "h",
            "help connect",
            "h xyz",
            "my",
            "v",
            "i",
            "a",
            "b",
            "s",
            "u",
            "mh",
            "mh 9",
            "d",
            "d db0ccc",
            "d dl9zzz",
            "d <",
            "n",
            "n *",
            "n xyz",
            "l",
            "l *",
            "p",
            "p *",
            "sets",
            "xyz",
            "kill 1",
            "c",
            "c 9:dl9zzz",
            "c x:dl9zzz",
            "conv x",
            "f",
            "talk",
            "talk dl9zzz hello",
            "ping dl1aaa",
        ],
    );
    r.wait(&mut net, tom, "f dl3ccc", 120_000);
    r.wait(&mut net, tom, "f dl9zzz", 120_000);
    r.wait(&mut net, tom, "c db0ccc", 60_000);
    r.types(&mut net, tom, &["u", "q"]);
    // the words of the convers and of the mailbox
    r.types(&mut net, tom, &["/who", "/help talk", "msg dl9zzz hello", "/xyz", "e 3"]);
    // the screen: narrow, and as it was
    r.types(
        &mut net,
        tom,
        &["set", "width 40", "h find", "charset utf8", "width 80", "charset iso"],
    );
    r.types(&mut net, tom, &["h width"]);

    r.part("the prompt, the sysop");
    r.comes(&mut net, sysop, "DB0AAA");
    r.logs_in(&mut net, sysop, "DB0AAA");
    r.types(
        &mut net,
        sysop,
        &[
            "h",
            "h commit",
            "h attach",
            "h pending",
            "u",
            "talk dl2bbb are you there?",
            "talk * the node goes down at eight",
            "set",
            "set xyz",
            "read",
            "read i",
            "write",
            "mode",
            "cal",
            "reset",
            "kill",
            "kill 99",
            "l 9",
            "l -",
            "p x",
            "my x",
            "commit",
            "mon 9",
            "ping",
            "ping 9:dl9zzz",
        ],
    );
    r.wait(&mut net, sysop, "ping 3:dl2bbb-7", 120_000);
    r.types(&mut net, sysop, &["mon", ""]);

    r.part("the convers");
    r.types(
        &mut net,
        tom,
        &[
            "convers 5",
            "/help",
            "/who",
            "/who *",
            "/list",
            "/online",
            "/links",
            "/hosts",
            "/personal",
            "/personal Tom, Ulm",
            "/topic",
            "/topic 73 & 55",
            "/mode",
            "/mode +t",
            "/mode x",
            "/time",
            "/uptime",
            "/version",
            "/sysinfo",
            "/width",
            "/width 60",
            "/charset",
            "/width 80",
            "/verbose",
            "/verbose",
            "/beep",
            "/away",
            "/away essen",
            "/away",
            "/notify dl1aaa",
            "/filter",
            "/whois",
            "/whois dl9zzz",
            "/msg",
            "/msg dl9zzz hello",
            "/invite",
            "/query",
            "/leave 9",
            "/leave",
            "/channel 99999",
            "/xyz",
            "is anybody here?",
        ],
    );
    r.types(&mut net, sysop, &["conv 5", "hello Tom", "/msg dl2bbb only for you", "/me waves"]);
    r.types(&mut net, tom, &["/who", "/whois dl1aaa", "/channel 7", "/channel"]);
    r.types(&mut net, sysop, &["/links", "/quit see you"]);
    r.types(
        &mut net,
        tom,
        &["help", "quit", "/help who", "/help xyz", "/mail", "convers 5", "/quit"],
    );

    r.part("the mailbox");
    r.types(
        &mut net,
        tom,
        &[
            "mail",
            "",
            "h",
            "h read",
            "c",
            "l",
            "d",
            "d info",
            "d all",
            "u",
            "i",
            "n",
            "n Tom",
            "s dl1aaa Treffen",
            "Freitag um acht",
            "***end",
            "s all",
            "Neue Antenne",
            "Sie steht.",
            "***end",
            "s news Closed",
            "s",
            "c",
            "c < Ant",
            "l all",
            "r all 1",
            "r all 1 +",
            "r all 9",
            "l xyz",
            "e all 1",
            "un",
            "rep",
            "Sehr gut.",
            "***end",
            "t",
            "setl",
            "kill",
            "msg",
            "msg dl1aaa mail for you",
            "xyz",
        ],
    );
    r.types(&mut net, sysop, &["mail", "c", "r 1", "rep", "Ich komme.", "***end", "e", "u", "q"]);
    r.types(&mut net, tom, &["c", "r1", "l all 1-", "/who", "u *", "version", "talk dl9zzz hello"]);
    r.types(&mut net, tom, &["width 50", "l all", "/width 80", "charset", "h width"]);
    r.types(&mut net, tom, &["h convers", "bye", "q"]);

    let config = Config { mailbox: mailbox(&[], ""), ..node_config("DB0EEE", 1) };
    let mut net = Net::new(vec![config]);
    let tom = net.station(0, 1, "DL2BBB");

    r.part("a node where nothing is");
    r.comes(&mut net, tom, "DB0EEE");
    r.types(&mut net, tom, &["d", "n", "n *", "l", "mh 1", "mh dl9*", "b", "i", "a", "sets"]);
    r.types(&mut net, tom, &["conv", "/who", "/who *", "/links", "/hosts", "/quit"]);
    r.types(&mut net, tom, &["mail", "c", "l", "d", "i", "u", "q"]);
    r.text
}

/// The record is as it was. `PAXON_BLESS=1 cargo test -p node the_record_of_a_session` writes it
/// anew: then look at what has changed.
#[test]
fn the_record_of_a_session() {
    let text = record();
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(FILE, &text).unwrap();
    }
    let was = std::fs::read_to_string(FILE).unwrap_or_default();
    let (mut a, mut b) = (was.lines(), text.lines());
    let mut number = 1;
    loop {
        match (a.next(), b.next()) {
            (None, None) => break,
            (was, now) => assert_eq!(was, now, "line {number} of {FILE}"),
        }
        number += 1;
    }
}

/// Whether a line a station got is a prompt: that of the node or of the mailbox.
fn is_prompt(rest: &str) -> bool {
    rest == PROMPT || rest.starts_with('(') && rest.ends_with('>') && rest.contains(" de ")
}

/// "24.12." without a year behind it.
fn date_without_year(line: &str) -> bool {
    let b = line.as_bytes();
    let digits = |i: usize| b[i].is_ascii_digit() && b[i + 1].is_ascii_digit();
    (0..b.len().saturating_sub(5)).any(|i| {
        let date = digits(i) && b[i + 2] == b'.' && digits(i + 3) && b[i + 5] == b'.';
        let no_number_before = i == 0 || !b[i - 1].is_ascii_digit() && b[i - 1] != b'.';
        let year = b.len() >= i + 8 && digits(i + 6);
        date && no_number_before && !year
    })
}

/// A sentence behind the mark: it begins with a capital that is no callsign, or ends with a full
/// stop.
fn is_sentence(said: &str) -> bool {
    // the time in front of what happens in the convers
    let said = match said.split_once(") ") {
        Some((time, rest)) if time.starts_with('(') && time.len() == 6 => rest,
        _ => said,
    };
    let mut letters = said.chars();
    let capital = letters.next().is_some_and(|c| c.is_ascii_uppercase())
        && letters.next().is_some_and(|c| c.is_ascii_lowercase());
    capital || said.ends_with('.') && !said.ends_with("...")
}

/// Where the record does not yet follow the rules of `docs/plan-paxnet-bedienung.md`, counted by
/// rule.
fn against_the_rules(record: &str) -> BTreeMap<&'static str, usize> {
    let mut found: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut count = |rule| *found.entry(rule).or_default() += 1;
    let mut before = false;
    for line in record.lines() {
        // what another station gets meanwhile is a line like those of the one that types
        let is_got = |l: &str| l == "|" || l.starts_with("| ") || l.starts_with(": ");
        let got = match line.split_once(": ") {
            _ if is_got(line) => Some(line),
            Some((who, rest)) if !who.contains([' ', '>']) && is_got(rest) => Some(rest),
            _ => None,
        };
        let empty = got == Some("|");
        if let Some(got) = got {
            let (kind, text) = (&got[..1], got.get(2..).unwrap_or_default());
            if text.chars().count() > airtext::WIDTH {
                count("longer than 78 characters");
            }
            if text.starts_with("* ") {
                count("a mark of one star");
            }
            if text.strip_prefix("*** ").is_some_and(is_sentence) {
                count("a sentence behind the mark");
            }
            if date_without_year(text) {
                count("a date without the year");
            }
            if kind == ":" && is_prompt(text) && !before {
                count("a prompt without an empty line before it");
            }
            if text.starts_with("TALK from ") {
                count("something unasked without the mark");
            }
        }
        before = empty;
    }
    found
}

/// How often the record breaks each rule today. A stage of the plan lowers these numbers, and
/// none may rise; a rule kept everywhere leaves the list.
const NOT_YET: [(&str, usize); 0] = [];

#[test]
fn the_session_follows_the_rules() {
    let found = against_the_rules(&record());
    let allowed: BTreeMap<&str, usize> = NOT_YET.into_iter().collect();
    assert_eq!(found, allowed);
}

#[test]
fn the_rules_find_what_breaks_them() {
    let record = "## part\n\
                  DL1AAA> u\n\
                  | *** Good bye.\n\
                  : =>\n\
                  | *** (14:05) You are away\n\
                  | *** (14:05) dl1aaa@db0aaa left channel 5\n\
                  | *** DB0ABC (0-7) T=12\n\
                  | * Type /help\n\
                  | heard 24.12. 14:05\n\
                  | heard 24.12.26 14:05\n\
                  | PaxNet 4.0.1\n\
                  |\n\
                  : (ALL) DL1AAA de DB0AAA>\n\
                  DL2BBB: | TALK from DL1AAA: hello\n\
                  DL2BBB: |\n\
                  DL2BBB: : =>\n";
    let found = against_the_rules(record);
    let expected = [
        ("a date without the year", 1),
        ("a mark of one star", 1),
        ("a prompt without an empty line before it", 1),
        ("a sentence behind the mark", 2),
        ("something unasked without the mark", 1),
    ];
    assert_eq!(found, expected.into_iter().collect());
}
