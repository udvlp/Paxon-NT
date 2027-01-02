//! The commands of the prompt that answer with text. A visitor may shorten them; on the air they
//! are English, whatever language the program speaks.

use std::fmt::Write;

use airtext::Word;
use ax25::{Callsign, via_to_string};

use crate::flexnet::PeerKind;
use crate::remote::Change;
use crate::{Clock, LinkId, LinkOption, Node, Port, Role, config};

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
    Convers,
    Parms,
    Ping,
    Users,
    Version,
    Destinations,
    Find,
    Links,
    Nodes,
    Login,
    Sysop,
    Kill,
    Calibrate,
    Reset,
    Attach,
    Detach,
    Mode,
    Monitor,
    Set,
    SetSearch,
    Talk,
    Read,
    Write,
    Keep,
    Back,
    Pending,
    /// Into the mailbox, if the settings have one.
    Mail,
    /// The columns of the visitor's screen.
    Width,
    /// Their character set.
    Charset,
}

impl Command {
    /// For the sysop only.
    pub(crate) fn is_locked(self) -> bool {
        matches!(
            self,
            Command::Ping
                | Command::Kill
                | Command::Calibrate
                | Command::Reset
                | Command::Attach
                | Command::Detach
                | Command::Mode
                | Command::Monitor
                | Command::Set
                | Command::Read
                | Command::Write
                | Command::Keep
                | Command::Back
                | Command::Pending
        )
    }
}

/// The words with what HELP says of each, in the order of its list. Behind a word the letters
/// that are enough for it. "M" is the mailbox, "MY" MYCALL and "MH" MHEARD, also at a node
/// without a mailbox, where "M" is no command.
pub(crate) const WORDS: [Word<Command>; 46] = [
    Word::new(
        "CONNECT",
        1,
        Command::Connect,
        "\
C [port:]call [digipeaters]  connect\r\
C -ssid                      connect to this callsign with another SSID\r",
    ),
    Word::new(
        "CONVERS",
        4,
        Command::Convers,
        "CONVERS [channel]            talk to others, /quit ends it\r",
    ),
    Word::new(
        "DESTINATIONS",
        1,
        Command::Destinations,
        "\
DEST [pattern] [< call]      destinations of FlexNet\r\
DEST call [*]                its costs and route; > call: route with costs\r",
    ),
    Word::new(
        "NODES",
        1,
        Command::Nodes,
        "\
NODES [*] [pattern]          nodes of NET/ROM\r\
NODES node                   the way to one and back\r",
    ),
    Word::new(
        "LINKS",
        1,
        Command::Links,
        "LINKS [*]                    links to other nodes; *: with the last RTTs\r",
    )
    .sysop(
        "\
L port call [digipeaters] [FLEXNET|NETROM|INP3|LOCAL] [number] [option]\r\
L - [port] call              a neighbour less\r",
    ),
    Word::new("FIND", 1, Command::Find, "FIND call [digipeaters]      look for a station\r"),
    Word::new(
        "SETSEARCH",
        4,
        Command::SetSearch,
        "SETSEARCH                    where FIND looks\r",
    ),
    Word::new("MHEARD", 2, Command::Heard, "MHEARD [port] [pattern]      stations heard\r"),
    Word::new("USERS", 1, Command::Users, "USERS                        who is connected\r"),
    Word::new(
        "TALK",
        1,
        Command::Talk,
        "TALK call text               a line for somebody at the prompt\r",
    )
    .sysop("TALK * text                  a line for everybody at the prompt\r"),
    Word::new(
        "PARMS",
        1,
        Command::Parms,
        "PARMS [*]                    ports; *: with repeated frames\r",
    )
    .sysop(
        "\
P I minutes                  idle visitors, 0 never\r\
P N number port              another number for a port\r\
P T|P|W value port           TX delay, persistence, slot time\r",
    ),
    Word::new("STAT", 1, Command::Stat, "STAT                         state of the node\r")
        .sysop("STAT R                       counters of STAT and PARMS begin anew\r"),
    Word::new("INFO", 1, Command::Info, "INFO                         about this node\r"),
    Word::new("AKTUELL", 1, Command::News, "AKTUELL                      news\r"),
    Word::new("ACTUAL", 2, Command::News, ""),
    Word::new(
        "BEACONS",
        1,
        Command::Beacons,
        "BEACONS                      beacons of this node\r",
    ),
    Word::new("BAKEN", 2, Command::Beacons, ""),
    Word::new("MYCALL", 2, Command::MyCall, "MYCALL                       calls of this node\r")
        .sysop("MY call [low [high]]         calls of this node\r"),
    Word::new("VERSION", 1, Command::Version, "VERSION                      version\r"),
    Word::new(
        "WIDTH",
        5,
        Command::Width,
        "WIDTH [n], CHARSET [name]    your screen, for the convers as well\r",
    ),
    Word::new("CHARSET", 7, Command::Charset, ""),
    Word::new(
        "LOGIN",
        2,
        Command::Login,
        "LOGIN                        log in, on ports that ask for it\r",
    ),
    Word::new("SYSOP", 2, Command::Sysop, "SYSOP                        the sysop logs in\r"),
    Word::new("HELP", 1, Command::Help, "HELP command                 more about a command\r"),
    Word::new("QUIT", 1, Command::Quit, "QUIT                         disconnect\r"),
    Word::new("BYE", 3, Command::Quit, ""),
    Word::new("EXIT", 4, Command::Quit, ""),
    Word::new("MSG", 3, Command::Talk, ""),
    Word::new("WHO", 3, Command::Users, ""),
    // (they are no commands without a mailbox)
    Word::new(
        "MAILBOX",
        1,
        Command::Mail,
        "MAILBOX                      the mailbox: messages for others\r",
    ),
    Word::new("BBS", 2, Command::Mail, ""),
    // the sysop's
    Word::new("MODE", 2, Command::Mode, "").sysop(
        "\
MODE [port [letters]]        - off, + on, a find neighbours, m DAMA master,\r\
\x20                            n NODES, k nodes only, p PaxNet only\r",
    ),
    Word::new("MONITOR", 3, Command::Monitor, "")
        .sysop("MONITOR [ports] [pattern]    frames as they come, an empty line ends it\r"),
    Word::new("TRACE", 2, Command::Monitor, ""),
    Word::new("PING", 2, Command::Ping, "")
        .sysop("PING [port:]call [digis]     TEST frames to a station and back\r"),
    // (FlexNet shows the ways of FIND with SETSEARCH: SETS, as SET is a command here)
    Word::new("SET", 2, Command::Set, "")
        .sysop("SET [name value]             ALIAS NODES HORIZON CONNECTS TIMEOUT\r"),
    Word::new("READ", 3, Command::Read, "").sysop(
        "\
READ letter, WRITE letter    a news, b beacons, c greeting, h help, i info,\r\
\x20                            m own commands (name [port:]call),\r\
\x20                            s ways of FIND, t transmitters,\r\
\x20                            v convers servers, x blocked\r\
READ r, WRITE r              boards of the mailbox (name [days] [S] text)\r",
    ),
    Word::new("WRITE", 1, Command::Write, ""),
    Word::new("COMMIT", 3, Command::Keep, "")
        .sysop("COMMIT                       keeps what is on trial\r"),
    Word::new("PENDING", 4, Command::Pending, "")
        .sysop("PENDING                      shows what is on trial, and how long\r"),
    Word::new("ROLLBACK", 4, Command::Back, "")
        .sysop("ROLLBACK                     takes back what is on trial\r"),
    Word::new("KILL", 1, Command::Kill, "")
        .sysop("KILL number                  ends a connection, USERS has the numbers\r"),
    Word::new("RESET", 1, Command::Reset, "")
        .sysop("RESET port [call]            starts a port anew, or the link to a neighbour\r"),
    Word::new("CAL", 2, Command::Calibrate, "")
        .sysop("CAL port [minutes]           calibrates the modem, 0 ends it\r"),
    Word::new("ATTACH", 2, Command::Attach, "")
        .sysop("ATTACH port kind place ...   a port more: AXUDP, 6PACK, KISS and others\r"),
    Word::new("DETACH", 3, Command::Detach, "")
        .sysop("DETACH port                  takes a port away\r"),
];

/// The stations MHEARD shows at most.
const HEARD_LINES: usize = 25;
/// The destinations and nodes shown at most, to a visitor.
const MOST_SHOWN: usize = 1000;
/// The round trips in a line of LINKS *.
const TIMES: usize = 8;
/// Questions for a route under way at a time.
const MAX_QUESTIONS: usize = 100;

impl Command {
    /// The command `word` stands for, shortened or not. "?" is HELP; a slash before it, as in
    /// the convers, means nothing.
    pub fn find(word: &str) -> Option<Command> {
        let word = word.strip_prefix('/').unwrap_or(word).to_ascii_uppercase();
        if word == "?" {
            return Some(Command::Help);
        }
        airtext::find(&WORDS, &word).map(|w| w.command)
    }

    /// Whether no command of the sysop's own may have the name `word` (in capitals): the whole
    /// words, and the short ones nobody can do without. Those for the mailbox are free: they may
    /// lead to one at another station, and did so before the node had its own.
    pub fn is_taken(word: &str) -> bool {
        matches!(word, "C" | "H" | "Q" | "SY")
            || WORDS.iter().any(|w| w.word == word && !w.is_whole() && w.command != Command::Mail)
    }
}

/// How long something has lasted, as the tables show it: "5m", "4h05m", "3d04h".
fn span(ms: u64) -> String {
    airtext::span(ms / 1000)
}

/// "3d 04:05:06", the days only if there are any: the uptime in a beacon.
pub fn duration(ms: u64) -> String {
    let s = ms / 1000;
    let clock = format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60);
    match s / 86_400 {
        0 => clock,
        d => format!("{d}d {clock}"),
    }
}

/// "ALIAS:CALL", the call alone for a node without one.
pub(crate) fn node_name(n: &crate::netrom::NodeInfo) -> String {
    match n.alias.as_str() {
        "" => n.call.to_string(),
        a => format!("{a}:{}", n.call),
    }
}

/// Cells of one width beside each other.
fn columns(cells: impl Iterator<Item = String>, count: usize, things: &str) -> String {
    let mut s = String::new();
    for (i, c) in cells.enumerate() {
        s.push_str(match i {
            0 => "",
            _ if i % count == 0 => "\r",
            _ => "  ",
        });
        s.push_str(&c);
    }
    match s.is_empty() {
        true => format!("*** no {things}\r"),
        false => s + "\r",
    }
}

impl Node {
    /// What the sysop alone may: settings changed or shown. True: the prompt comes later.
    pub(crate) fn sysop_command(&mut self, link: LinkId, command: Command, args: &[&str]) -> bool {
        let change = Change::of(command, args);
        if (change.is_some() || command.is_locked()) && !self.is_sysop(link) {
            self.say(link, "*** sysop only\r");
            return false;
        }
        match change {
            Some(Ok(change)) => {
                self.ask_change(link, change);
                true
            }
            Some(Err(usage)) => {
                self.say(link, &airtext::usage(usage));
                false
            }
            None => self.begin_text(link, args),
        }
    }

    /// Whether [`Node::sysop_command`] is to take it.
    pub(crate) fn is_for_sysop(command: Command, args: &[&str]) -> bool {
        command == Command::Write || Change::of(command, args).is_some()
    }

    /// Answers a command that does nothing but that.
    pub(crate) fn answer(&mut self, now: Clock, link: LinkId, command: Command, args: &[&str]) {
        if command.is_locked() && !self.is_sysop(link) {
            return self.say(link, "*** sysop only\r");
        }
        match command {
            Command::Width | Command::Charset => return self.screen(now, link, command, args),
            Command::Help => return self.help(link, args),
            Command::Destinations => return self.dest(now, link, args),
            Command::Find => return self.find(now, link, args),
            Command::Nodes if args.first().is_some_and(|a| !a.contains('*')) => {
                return self.node(now, link, args[0]);
            }
            Command::Login => return self.ask_login(now, link),
            Command::Sysop => return self.ask_password(now, link),
            Command::Kill => return self.kill(link, args),
            Command::Reset => return self.reset_link(now, link, args),
            Command::Stat if args.first().is_some_and(|a| a.eq_ignore_ascii_case("R")) => {
                return self.reset_counts(now, link);
            }
            Command::Version => {
                self.say(link, "PaxNet ");
                let about = match self.config.about.is_empty() {
                    true => self.config.version.clone().into_bytes(),
                    false => self.config.about.clone(),
                };
                return self.text(link, &about);
            }
            _ => {}
        }
        let sysop = match command {
            Command::Info => Some(&self.config.info),
            Command::News => Some(&self.config.news),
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
            Command::Heard => self.heard_text(args),
            Command::Beacons => self.beacons_text(),
            Command::SetSearch => self.search_text(),
            Command::Stat => self.stat_text(now),
            Command::Parms if args == ["*"] => self.port_links_text(),
            Command::Parms => self.parms_text(),
            Command::Users => self.users_text(now, self.is_sysop(link)),
            Command::Links if args == ["*"] => self.times_text(now, self.is_sysop(link)),
            Command::Links => {
                let sysop = self.is_sysop(link);
                let convers = sysop && !self.config.convers.is_empty();
                let more =
                    if convers { format!("\r{}", self.convers_text()) } else { String::new() };
                self.links_text(sysop) + &more
            }
            Command::Nodes => self.nodes_text(args),
            _ => return,
        };
        self.say(link, &text);
    }

    /// `DEST [pattern] [< call]`, `DEST call [*]`, `DEST > call`
    fn dest(&mut self, now: Clock, link: LinkId, args: &[&str]) {
        let all = self.is_sysop(link);
        let words: Vec<String> = args.iter().map(|a| a.to_ascii_uppercase()).collect();
        let mut words: Vec<&str> = words.iter().map(String::as_str).collect();
        let costs = words.first() == Some(&">");
        if costs {
            words.remove(0);
        }
        let over = words.iter().position(|w| *w == "<");
        let via = over.and_then(|i| words.get(i + 1)).and_then(|c| Callsign::parse(c));
        if let Some(i) = over {
            if via.is_none() {
                return self.say(link, &airtext::usage("DEST < call"));
            }
            words.truncate(i);
        }
        let call = words.first().filter(|_| via.is_none()).and_then(|c| Callsign::parse(c));
        let Some(call) = call else {
            let pattern = words.first().copied().unwrap_or("*");
            let text = self.dest_text(pattern, via, all);
            return self.say(link, &text);
        };
        // one station: with no SSID given every entry of the call is shown
        let whole = words[0].contains('-');
        let fits = |d: &crate::flexnet::Destination| {
            d.call.call() == call.call()
                && (!whole || (d.call.ssid()..=d.high).contains(&call.ssid()))
                && (all || !d.hidden)
        };
        let found: Vec<_> = self.flexnet.destinations().filter(fits).collect();
        if found.is_empty() {
            return self.say(link, "*** no such destination\r");
        }
        let mut s = String::new();
        for d in &found {
            let _ =
                write!(s, "*** {} ({}-{}) T={}\r", d.call.call(), d.call.ssid(), d.high, d.cost);
            if words.get(1) == Some(&"*") {
                for (n, cost) in self.flexnet.costs(d.call) {
                    let _ = write!(s, "  {}:{} {cost}\r", self.port_label(n.port), n.call);
                }
            }
        }
        self.say(link, &s);
        let to = if whole { call } else { found[0].call };
        self.ask(link, |n, number| n.flexnet.ask(now.ms, number, to, costs));
    }

    /// Asks a protocol for a route; the answer comes to the visitor later.
    fn ask(&mut self, link: LinkId, ask: impl FnOnce(&mut Node, u32) -> bool) {
        self.question = self.question.wrapping_add(1);
        let number = self.question;
        self.questions.retain(|_, l| self.links.contains_key(l));
        if self.questions.len() < MAX_QUESTIONS && ask(self, number) {
            self.questions.insert(number, link);
        }
    }

    /// `NODES node`: one node by its call or alias, with the way there and back.
    fn node(&mut self, now: Clock, link: LinkId, name: &str) {
        let call = self.alias(name).or_else(|| {
            let call = Callsign::parse(name)?;
            let exact = self.netrom.route(call).map(|_| call);
            exact.or_else(|| {
                self.netrom.nodes().find(|n| n.call.call() == call.call()).map(|n| n.call)
            })
        });
        let Some(call) = call else { return self.say(link, "*** no such node\r") };
        let text = self.node_lines(|n| n.call == call);
        self.say(link, &text);
        self.ask(link, |n, number| n.netrom.record(now.ms, number, call));
    }

    /// The answer to a question for a route.
    pub(crate) fn route_found(&mut self, number: u32, chain: Option<String>) {
        let Some(link) = self.questions.remove(&number) else { return };
        if let Some(c) = chain {
            // (from other nodes)
            let c: String = c.chars().filter(|c| matches!(c, ' '..='~')).collect();
            self.later(link, &format!("*** route: {c}"));
        }
    }

    fn dest_text(&self, pattern: &str, via: Option<Callsign>, all: bool) -> String {
        let fits = |d: &crate::flexnet::Destination| {
            config::matches(pattern, d.call.call())
                && via.is_none_or(|v| d.via.call == v)
                && (all || !d.hidden)
        };
        let shown = self.flexnet.destinations().filter(fits).take(MOST_SHOWN);
        let cell = |d: crate::flexnet::Destination| {
            let range = format!("{}-{}", d.call.ssid(), d.high);
            format!("{:<6} {range:>5} {:>5}", d.call.call(), d.cost)
        };
        columns(shown.map(cell), 4, "destinations")
    }

    /// `NODES [*] [pattern]`; `*`: with the way and its quality or time
    fn nodes_text(&self, args: &[&str]) -> String {
        let long = args.first() == Some(&"*");
        let pattern = args.get(usize::from(long)).map_or("*".into(), |p| p.to_ascii_uppercase());
        let fits = |n: &crate::netrom::NodeInfo| {
            config::matches(&pattern, n.call.call()) || config::matches(&pattern, &n.alias)
        };
        // those with a # are for the nodes themselves
        let shown = self.netrom.nodes().filter(|n| fits(n) && (long || !n.alias.starts_with('#')));
        match long {
            true => self.node_lines(fits),
            false => columns(
                shown.take(MOST_SHOWN).map(|n| format!("{:<17}", node_name(&n))),
                4,
                "nodes",
            ),
        }
    }

    fn node_lines(&self, fits: impl Fn(&crate::netrom::NodeInfo) -> bool) -> String {
        const HEAD: &str = "Node              Via         Quality  Hops  Time\r";
        let mut s = String::from(HEAD);
        for n in self.netrom.nodes().filter(fits).take(MOST_SHOWN) {
            let via = format!("{}:{}", self.port_label(n.via.port), n.via.call);
            let time = n.time.map_or("-".into(), |t| format!("{}.{}", t / 10, t % 10));
            let (name, quality, hops) = (node_name(&n), n.quality, n.hops);
            let _ = write!(s, "{name:<17} {via:<11} {quality:>7} {hops:>5} {time:>5}\r");
        }
        if s == HEAD { "*** no nodes\r".into() } else { s }
    }

    /// The links by port number, however they stand in the settings.
    fn links_text(&self, all: bool) -> String {
        let time = |t: Option<u32>| t.map_or("-".into(), |t| t.to_string());
        let mut lines = Vec::new();
        let shown = |o: LinkOption| all || !o.is_hidden();
        for p in self.flexnet.peers().filter(|p| shown(p.option)) {
            let n = p.neighbour;
            let net = match p.kind {
                PeerKind::FlexNet => "FlexNet",
                PeerKind::Local { .. } => "Local",
            };
            let range = format!("{}-{}", n.call.ssid(), p.high);
            let (state, own) = self.seen(&p);
            let rtt = format!("{}/{}", time(own), time(p.other));
            let mark = if p.found { "a" } else { p.option.sign() };
            let state = format!("{state:?}").to_ascii_lowercase();
            let line = format!(
                "{:>4} {:<9}{mark:<1} {range:<6} {net:<8} {:>4} {:>5}  {rtt:<7} {state}\r",
                self.port_label(n.port),
                n.call.to_string(),
                p.destinations,
                time(p.cost),
            );
            lines.push((self.config.place(n), line));
        }
        for p in self.netrom.neighbours() {
            let n = p.neighbour;
            let net = if p.inp3 { "INP3" } else { "NET/ROM" };
            let state = format!("{:?}", p.state).to_ascii_lowercase();
            let rtt = format!("{}/{}", time(p.own), time(p.other));
            let line = format!(
                "{:>4} {:<9}  {:<6} {net:<8} {:>4} {:>5}  {:<7} {}\r",
                self.port_label(n.port),
                n.call.to_string(),
                n.call.ssid(),
                p.nodes,
                p.time.unwrap_or(u32::from(p.quality)),
                rtt,
                state,
            );
            lines.push((self.config.place(n), line));
        }
        lines.sort_by_key(|(place, _)| *place);
        if lines.is_empty() {
            return "*** no links\r".into();
        }
        let head = "Port Link to    SSID   Net      Dest  Cost  RTT     State\r".to_string();
        lines.into_iter().fold(head, |s, (_, line)| s + &line)
    }

    /// `LINKS *`: how long the links are up, and the round trips measured last.
    fn times_text(&self, now: Clock, all: bool) -> String {
        let shown = |o: LinkOption| all || !o.is_hidden();
        let flexnet = self.flexnet.peers().filter(|p| shown(p.option)).map(|p| {
            let n = p.neighbour;
            let test = self.test_of(n).filter(|_| matches!(p.kind, PeerKind::Local { .. }));
            (n, test.map_or_else(|| self.flexnet.times(n), |t| t.times()))
        });
        let netrom = self.netrom.neighbours();
        let netrom = netrom.map(|p| (p.neighbour, self.netrom.times(p.neighbour)));
        let mut lines: Vec<_> = flexnet.chain(netrom).collect();
        lines.sort_by_key(|(n, _)| self.config.place(*n));
        if lines.is_empty() {
            return "*** no links\r".into();
        }
        let mut s = String::from("Port Link to       Up   RTT in 1/10 s, the newest first\r");
        for (n, times) in lines {
            let link = self.trunks.get(&n).and_then(|t| self.links.get(&t.link));
            let up = link.filter(|l| l.up).map(|l| span(now.ms.saturating_sub(l.since)));
            let up = up.unwrap_or_else(|| "-".into());
            let _ = write!(s, "{:>4} {:<9} {up:>6} ", self.port_label(n.port), n.call.to_string());
            for (i, ms) in times.iter().rev().enumerate() {
                if i > 0 && i % TIMES == 0 {
                    let _ = write!(s, "\r{:22}", "");
                }
                let _ = write!(s, " {:>4}", ((ms + 50) / 100).max(1));
            }
            s.push_str(if times.is_empty() { "    -\r" } else { "\r" });
        }
        s
    }

    pub(crate) fn port_label(&self, port: Port) -> String {
        match self.config.port(port) {
            _ if port == Port::PROGRAM => "-".into(),
            _ if port == Port::NETROM => "N".into(),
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
        let fits = |c: &ax25::Callsign| config::call_matches(&pattern, c);
        const HEAD: &str = "Port Call      Via       Last heard     Frames   Bytes\r";
        let mut s = String::from(HEAD);
        let all = self.heard.iter().filter(|h| port.is_none_or(|p| h.port == p) && fits(&h.call));
        for h in all.take(HEARD_LINES) {
            let _ = write!(
                s,
                "{:>4} {:<9} {:<9} {} {:>6} {:>7}\r",
                self.port_label(h.port),
                h.call.to_string(),
                h.via.map(|c| c.to_string()).unwrap_or_default(),
                h.last.wall.strftime("%d.%m.%y %H:%M"),
                h.frames,
                h.bytes,
            );
        }
        if s == HEAD { "*** no stations heard\r".into() } else { s }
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
        let since =
            self.counted.map(|t| format!("Counted since {}\r", t.strftime("%d.%m.%y %H:%M")));
        format!(
            "{}\rUp {}\r{} at the prompt, {} passing through, {} connects taken, \
             {} turned away\r{} stations heard, {} destinations, {} NET/ROM nodes\r{}",
            self.name_line(),
            span(up),
            count(|r| matches!(r, Role::Session(_))),
            count(|r| matches!(r, Role::Near)),
            self.taken,
            self.refused,
            self.heard.iter().count(),
            self.flexnet.destinations().filter(|d| !d.hidden).count(),
            self.netrom.nodes().count(),
            since.unwrap_or_default(),
        )
    }

    /// `STAT R`: the counters of STAT and PARMS begin anew.
    fn reset_counts(&mut self, now: Clock, link: LinkId) {
        if !self.is_sysop(link) {
            return self.say(link, "*** sysop only\r");
        }
        self.traffic.clear();
        (self.taken, self.refused) = (0, 0);
        self.counted = Some(now.wall);
        self.say(link, "*** ok\r");
    }

    /// `PARMS *`: how well the links of each port run.
    fn port_links_text(&self) -> String {
        let head = config::port_columns("Name", "Type");
        let mut s = format!("Port {head}     TX I  Again   OK     RX I  Again  Lost\r");
        let mut ports: Vec<_> = self.config.ports.iter().collect();
        ports.sort_by_key(|p| p.number);
        for p in ports {
            if p.access {
                let name = config::port_columns(&p.name, &p.kind);
                let _ = write!(s, "{:>4} {name}  access, layer 2 in the device\r", p.number);
                continue;
            }
            let c = self.traffic.get(&p.port).copied().unwrap_or_default().links;
            let new = c.i_sent.saturating_sub(c.i_resent) * 100;
            let ok = new.checked_div(c.i_sent).map_or("-".into(), |q| format!("{q}%"));
            let _ = write!(
                s,
                "{:>4} {} {:>8} {:>6} {ok:>4} {:>8} {:>6} {:>5}\r",
                p.number,
                config::port_columns(&p.name, &p.kind),
                c.i_sent,
                c.i_resent,
                c.i_received,
                c.i_repeated,
                c.failures,
            );
        }
        s
    }

    fn parms_text(&self) -> String {
        let head = config::port_columns("Name", "Type");
        let mut s = format!("Port {head} Links  RX frames  kBytes  TX frames  kBytes\r");
        let mut ports: Vec<_> = self.config.ports.iter().collect();
        ports.sort_by_key(|p| p.number);
        for p in ports {
            let t = self.traffic.get(&p.port).copied().unwrap_or_default();
            let links = match self.down.contains(&p.port) {
                true => "down".into(),
                false => self.links.values().filter(|l| l.port == p.port).count().to_string(),
            };
            let _ = write!(
                s,
                "{:>4} {} {links:>5} {:>10} {:>7} {:>10} {:>7}\r",
                p.number,
                config::port_columns(&p.name, &p.kind),
                t.received.0,
                t.received.1 / 1024,
                t.sent.0,
                t.sent.1 / 1024,
            );
        }
        s
    }

    /// With `numbers` for KILL.
    fn users_text(&self, now: Clock, numbers: bool) -> String {
        let mut s = String::from(if numbers { "    No " } else { "" });
        s.push_str("Port Call       Since  To\r");
        for (&id, l) in self.links.iter().filter(|(_, l)| l.role.is_incoming()) {
            if numbers {
                let _ = write!(s, "{:>6} ", Node::label(id));
            }
            let since = span(now.ms.saturating_sub(l.since));
            let to = match l.partner.and_then(|p| self.links.get(&p)) {
                Some(p) => {
                    let mark = if p.up { "" } else { " (setup)" };
                    format!("{}:{}{mark}", self.port_label(p.port), p.peer)
                }
                None => match self.convers_channel(id) {
                    Some(c) => format!("convers {c}"),
                    None if self.is_in_mailbox(l) => "mailbox".into(),
                    None => "prompt".into(),
                },
            };
            let port = self.port_label(l.port);
            let _ = write!(s, "{port:>4} {:<9} {since:>6}  {to}\r", l.peer.to_string());
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn shortened_commands() {
        for (word, command) in [
            ("m", Command::Mail),
            ("ma", Command::Mail),
            ("mail", Command::Mail),
            ("mailbox", Command::Mail),
            ("my", Command::MyCall),
            ("myc", Command::MyCall),
            ("mh", Command::Heard),
            ("mhe", Command::Heard),
            ("h", Command::Help),
            ("?", Command::Help),
            ("a", Command::News),
            ("ac", Command::News),
            ("b", Command::Beacons),
            ("ba", Command::Beacons),
            ("s", Command::Stat),
            ("sy", Command::Sysop),
            ("d", Command::Destinations),
            ("f", Command::Find),
            ("l", Command::Links),
            ("n", Command::Nodes),
            ("k", Command::Kill),
            ("r", Command::Reset),
            ("q", Command::Quit),
            ("c", Command::Connect),
            ("Connect", Command::Connect),
            ("con", Command::Connect),
            ("conv", Command::Convers),
            ("ca", Command::Calibrate),
            ("at", Command::Attach),
            ("de", Command::Destinations),
            ("det", Command::Detach),
            ("p", Command::Parms),
            ("pi", Command::Ping),
            ("u", Command::Users),
            ("v", Command::Version),
            ("mo", Command::Mode),
            ("t", Command::Talk),
            ("tr", Command::Monitor),
            ("se", Command::Set),
            ("w", Command::Write),
            ("com", Command::Keep),
            ("roll", Command::Back),
            ("pend", Command::Pending),
        ] {
            assert_eq!(Command::find(word), Some(command), "{word}");
        }
        for none in ["", "connects", "x", "mm", "ok", "rol"] {
            assert_eq!(Command::find(none), None, "{none}");
        }
        assert_eq!(airtext::faults(&WORDS), Vec::<String>::new());
    }

    /// The words the tables of a page of the handbook begin their rows with, those below
    /// one of `heads` only.
    fn commands_of(page: &str, heads: &[&str]) -> Vec<String> {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook").join(page);
        let text = std::fs::read_to_string(file).unwrap();
        let (mut words, mut listed, mut before) = (Vec::new(), false, "");
        for line in text.lines() {
            let cell = line.strip_prefix("| ").and_then(|l| l.split(" | ").next());
            match cell {
                Some(cell) if !before.starts_with('|') => listed = heads.contains(&cell),
                Some(cell) if listed => {
                    let codes = cell.split('`').skip(1).step_by(2);
                    words.extend(codes.map(|c| c.split(' ').next().unwrap().to_string()));
                }
                _ => {}
            }
            before = line;
        }
        words
    }

    /// The handbook has every command there is, and no other.
    #[test]
    fn the_handbook_has_the_commands() {
        let command = ["Befehl", "Command", "Commande", "Comando", "Commando"];
        let input = ["Eingabe", "Input", "Saisie", "Entrada", "Immissione", "Invoer"];
        let heads = [&command[..], &input[..]].concat();
        for lang in ["de", "en", "fr", "es", "it", "pt", "nl"] {
            let mut listed = Vec::new();
            for (page, sysop) in [("paxnet-visitor", false), ("paxnet-sysop", true)] {
                let page = format!("{lang}/{page}.md");
                for word in commands_of(&page, &heads) {
                    let command = Command::find(&word);
                    listed.push(command.unwrap_or_else(|| panic!("{page}: {word}")));
                    assert!(sysop || !listed.last().unwrap().is_locked(), "{page}: {word}");
                }
            }
            for Word { word, command, .. } in WORDS {
                assert!(listed.contains(&command), "{lang}: no {word}");
            }
        }
    }

    #[test]
    fn durations() {
        assert_eq!(duration(3_723_000), "01:02:03");
        assert_eq!(duration(90_061_000), "1d 01:01:01");
    }
}
