//! Several nodes with what is between them: links that lose nothing but take their time, and
//! stations that take every connect.

use std::collections::{BTreeMap, VecDeque};

use ax25::{Control, Unnumbered};

use super::*;

use crate::config::Way;

mod abuse;
mod convers;
mod flexnet_connects;
mod mail;
mod resume;
mod session;

/// How long a frame takes (ms).
const DELAY: u64 = 200;
/// I frames on their way on one link at most.
const WINDOW: usize = 8;

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

fn node_config(name: &str, ports: u32) -> Config {
    let port = |n| PortConfig {
        port: Port(n),
        number: n,
        name: format!("port {n}"),
        users: true,
        ..PortConfig::default()
    };
    Config {
        calls: vec![call(name)],
        version: "4.0.1".into(),
        greeting: format!("- {name}").into_bytes(),
        program: "PaxNet1".into(),
        horizon: 3000,
        nodes_minutes: 5,
        ports: (1..=ports).map(port).collect(),
        ..Config::default()
    }
}

/// The end of a link: of a node, or of a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Node(usize, LinkId),
    Station(usize),
}

enum Way2 {
    /// Hands the node something.
    Input(usize, Input),
    Data(End, u8, Vec<u8>),
    /// The frame has arrived: room for another.
    Acked(End),
    Down(End, Reason),
}

/// A station with one link: its call, how it was called, and what it has received.
#[derive(Debug, Default)]
struct Station {
    call: Callsign,
    /// Who has connected, with the path.
    from: String,
    text: String,
    link: Option<End>,
}

/// A port of a node, the port of another it leads to, and whether it works.
type Wire = ((usize, u32), (usize, u32), bool);

struct Net {
    ms: u64,
    nodes: Vec<Node>,
    /// When each node wants to be polled.
    due: Vec<Option<u64>>,
    stations: Vec<Station>,
    wires: Vec<Wire>,
    /// A station on a port of a node.
    at: Vec<(usize, u32, usize)>,
    /// The other end of each.
    links: BTreeMap<End, End>,
    under_way: BTreeMap<End, usize>,
    ending: Vec<End>,
    /// Links whose room is to be told.
    rooms: VecDeque<End>,
    queue: VecDeque<(u64, Way2)>,
    actions: Vec<(usize, Action)>,
    /// The messages of the mailbox of each node.
    mail: Vec<::mailbox::Memory>,
    /// The frames without a link the nodes have sent.
    frames: Vec<(Port, Frame)>,
    /// The program of a node starts again each time the node is polled.
    restarting: bool,
}

impl Net {
    fn new(configs: Vec<Config>) -> Net {
        let nodes: Vec<Node> =
            configs.into_iter().enumerate().map(|(i, c)| Node::new(c, i as u64)).collect();
        Net {
            ms: 0,
            due: vec![Some(0); nodes.len()],
            mail: vec![Default::default(); nodes.len()],
            nodes,
            stations: Vec::new(),
            wires: Vec::new(),
            at: Vec::new(),
            links: BTreeMap::new(),
            under_way: BTreeMap::new(),
            ending: Vec::new(),
            rooms: VecDeque::new(),
            queue: VecDeque::new(),
            actions: Vec::new(),
            frames: Vec::new(),
            restarting: false,
        }
    }

    fn wire(&mut self, a: (usize, u32), b: (usize, u32)) {
        self.wires.push((a, b, true));
    }

    /// A station on port `port` of node `n`, which has heard it.
    fn station(&mut self, n: usize, port: u32, name: &str) -> usize {
        let s = self.stations.len();
        self.stations.push(Station { call: call(name), ..Station::default() });
        self.at.push((n, port, s));
        s
    }

    fn clock(&self) -> Clock {
        let start = jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0);
        let wall = start + jiff::SignedDuration::from_millis(self.ms as i64);
        Clock { ms: self.ms, wall, unix: UNIX + (self.ms / 1000) as i64 }
    }

    fn input(&mut self, n: usize, i: Input) {
        let now = self.clock();
        self.nodes[n].input(now, i);
        self.due[n] = Some(self.ms);
        self.act_all(n);
    }

    /// Does what the node wants, and tells it the room of its links then.
    fn act_all(&mut self, n: usize) {
        for a in self.nodes[n].take_actions() {
            self.act(n, a);
        }
        while let Some(link) = self.rooms.pop_front() {
            let End::Node(n, id) = link else { continue };
            let frames = WINDOW - self.under_way.get(&link).copied().unwrap_or(0);
            self.input(n, Input::Room { link: id, frames, most: WINDOW });
        }
    }

    fn later(&mut self, w: Way2) {
        self.queue.push_back((self.ms + DELAY, w));
    }

    /// Lets time pass.
    fn run(&mut self, ms: u64) {
        let end = self.ms + ms;
        loop {
            // everything that is due now
            for n in 0..self.nodes.len() {
                if self.due[n].is_some_and(|d| d <= self.ms) {
                    if self.restarting {
                        self.restart(n, &[]);
                    }
                    let now = self.clock();
                    self.due[n] = self.nodes[n].poll(now);
                    assert!(self.due[n].is_none_or(|d| d > self.ms), "{:?}", self.due[n]);
                }
                self.act_all(n);
            }
            if let Some((at, _)) = self.queue.front()
                && *at <= self.ms
            {
                let (_, w) = self.queue.pop_front().unwrap();
                self.arrive(w);
                continue;
            }
            let next = self.queue.front().map(|q| q.0);
            let next = next.into_iter().chain(self.due.iter().flatten().copied()).min();
            match next {
                Some(t) if t <= self.ms => {}
                Some(t) if t <= end => self.ms = t,
                _ => break,
            }
        }
        self.ms = end;
    }

    fn arrive(&mut self, w: Way2) {
        match w {
            Way2::Input(n, i) => self.input(n, i),
            Way2::Data(to, pid, data) => {
                if !self.links.contains_key(&to) {
                    return;
                }
                match to {
                    End::Node(n, link) => self.input(n, Input::Data { link, pid, data }),
                    End::Station(s) => {
                        self.stations[s].text.push_str(&String::from_utf8_lossy(&data));
                    }
                }
                let from = self.links[&to];
                self.later(Way2::Acked(from));
            }
            Way2::Acked(End::Node(n, link)) => {
                let end = End::Node(n, link);
                let Some(u) = self.under_way.get_mut(&end) else { return };
                *u -= 1;
                let frames = WINDOW - *u;
                self.input(n, Input::Room { link, frames, most: WINDOW });
                if frames == WINDOW && self.ending.contains(&end) {
                    self.cut(end, Reason::Normal);
                }
            }
            Way2::Acked(End::Station(_)) => {}
            Way2::Down(end, reason) => {
                self.links.remove(&end);
                self.under_way.remove(&end);
                self.ending.retain(|e| *e != end);
                match end {
                    End::Node(n, link) => self.input(n, Input::Down { link, reason }),
                    End::Station(s) => self.stations[s].link = None,
                }
            }
        }
    }

    /// Ends a link at both ends.
    fn cut(&mut self, end: End, reason: Reason) {
        let Some(&other) = self.links.get(&end) else { return };
        for e in [end, other] {
            self.later(Way2::Down(e, reason));
        }
    }

    /// Switches a wire on or off; off its links end.
    fn switch(&mut self, wire: usize, on: bool) {
        self.wires[wire].2 = on;
        let (a, b, _) = self.wires[wire];
        if !on {
            let ends: Vec<End> = self.links.keys().copied().collect();
            for e in ends {
                let on_wire = |(n, p): (usize, u32)| {
                    matches!(e, End::Node(m, l) if m == n
                        && self.nodes[n].links.get(&l).is_some_and(|l| l.port == Port(p)))
                };
                if on_wire(a) || on_wire(b) {
                    self.later(Way2::Down(e, Reason::LinkFailure));
                }
            }
        }
    }

    fn act(&mut self, n: usize, a: Action) {
        match a {
            Action::Connect { link, port, my, peer, via } => {
                self.connect(n, link, port, my, peer, via)
            }
            Action::Accept { link } => {
                let end = End::Node(n, link);
                let Some(&other) = self.links.get(&end) else { return };
                self.rooms.push_back(end);
                if let End::Node(m, l) = other {
                    self.later(Way2::Input(m, Input::Up { link: l }));
                    self.later(Way2::Input(
                        m,
                        Input::Room { link: l, frames: WINDOW, most: WINDOW },
                    ));
                }
            }
            Action::Refuse { link } => {
                let end = End::Node(n, link);
                if let Some(other) = self.links.remove(&end) {
                    self.later(Way2::Down(other, Reason::Busy));
                }
            }
            Action::Send { link, pid, data } => {
                let end = End::Node(n, link);
                assert!(data.len() <= ax25::MAX_INFO);
                let Some(&to) = self.links.get(&end) else { return };
                let u = self.under_way.entry(end).or_default();
                *u += 1;
                assert!(*u <= WINDOW, "more than there is room for");
                self.rooms.push_back(end);
                self.later(Way2::Data(to, pid, data));
            }
            Action::Disconnect { link, after_data } => {
                let end = End::Node(n, link);
                if after_data && self.under_way.get(&end).is_some_and(|u| *u > 0) {
                    self.ending.push(end);
                } else if self.links.contains_key(&end) {
                    self.cut(end, Reason::Normal);
                } else {
                    self.later(Way2::Down(end, Reason::Normal));
                }
            }
            Action::SendFrame { port, frame } => {
                self.frames.extend(Frame::decode(&frame).map(|f| (port, f)));
                self.frame(n, port, frame)
            }
            Action::Trace { link, number, frame, .. } => {
                let text = format!("[{number}: {} > {}]\r", frame.src, frame.dest).into_bytes();
                self.input(n, Input::Traced { link, text });
            }
            Action::Mail(task) => {
                if let Some(done) = ::mailbox::Store::perform(&mut self.mail[n], task) {
                    self.later(Way2::Input(n, Input::Mail(done)));
                }
            }
            a => self.actions.push((n, a)),
        }
    }

    /// The node at the other end of a port.
    fn other(&self, n: usize, port: Port) -> Option<(usize, u32)> {
        let here = (n, port.0);
        self.wires.iter().filter(|w| w.2).find_map(|&(a, b, _)| match () {
            _ if a == here => Some(b),
            _ if b == here => Some(a),
            _ => None,
        })
    }

    fn connect(
        &mut self,
        n: usize,
        link: LinkId,
        port: Port,
        my: Callsign,
        peer: Callsign,
        via: Vec<Digi>,
    ) {
        let end = End::Node(n, link);
        let next = via.iter().position(|d| !d.repeated);
        let to = next.map_or(peer, |i| via[i].call);
        let other = self.other(n, port);
        if let Some((m, p)) = other.filter(|(m, _)| self.nodes[*m].config.calls.contains(&to)) {
            // both call each other at the same time: that is one link
            let crossing = self.queue.iter().position(|(_, w)| {
                matches!(w, Way2::Input(to, Input::Incoming { my: a, peer: b, .. })
                    if *to == n && (*a, *b) == (my, peer))
            });
            if let Some(i) = crossing {
                let Some((_, Way2::Input(_, Input::Incoming { link: not, .. }))) =
                    self.queue.remove(i)
                else {
                    unreachable!()
                };
                let other = self.links.remove(&End::Node(n, not)).unwrap();
                self.links.insert(end, other);
                self.links.insert(other, end);
                for e in [end, other] {
                    let End::Node(n, link) = e else { unreachable!() };
                    self.later(Way2::Input(n, Input::Up { link }));
                    self.later(Way2::Input(n, Input::Room { link, frames: WINDOW, most: WINDOW }));
                }
                return;
            }
            // backwards: marked up to the node there
            let count = via.len();
            let back = via.iter().rev().enumerate().map(|(i, d)| {
                let marked = next.is_some_and(|x| i < count - x);
                Digi { call: d.call, repeated: marked }
            });
            let link = self.nodes[m].new_link();
            self.links.insert(end, End::Node(m, link));
            self.links.insert(End::Node(m, link), end);
            let via = back.collect();
            let i = Input::Incoming { link, port: Port(p), my: peer, peer: my, via };
            return self.later(Way2::Input(m, i));
        }
        let at = |s: &&(usize, u32, usize)| {
            s.0 == n && Port(s.1) == port && self.stations[s.2].call == to
        };
        let Some(&(_, _, s)) = self.at.iter().find(at) else {
            return self.later(Way2::Down(end, Reason::LinkFailure));
        };
        self.links.insert(end, End::Station(s));
        self.links.insert(End::Station(s), end);
        self.stations[s].link = Some(end);
        self.stations[s].from = format!("{my} {}", ax25::via_to_string(&via, true));
        self.later(Way2::Input(n, Input::Up { link }));
        self.later(Way2::Input(n, Input::Room { link, frames: WINDOW, most: WINDOW }));
    }

    fn frame(&mut self, n: usize, port: Port, raw: Vec<u8>) {
        let mut f = Frame::decode(&raw).unwrap();
        let next = f.via.iter_mut().find(|d| !d.repeated);
        let to = next.as_ref().map_or(f.dest, |d| d.call);
        if let Some((m, p)) = self.other(n, port) {
            self.later(Way2::Input(m, Input::Heard { port: Port(p), frame: f.clone() }));
            let next = f.via.iter_mut().find(|d| !d.repeated);
            if let Some(d) = next.filter(|_| self.nodes[m].config.calls.contains(&to)) {
                d.repeated = true;
                let frame = f.encode();
                self.later(Way2::Input(m, Input::Digipeat { port: Port(p), frame }));
            }
            return;
        }
        // a station answers what asks for it
        if self.at.iter().any(|s| (s.0, Port(s.1)) == (n, port) && self.stations[s.2].call == to)
            && f.pf
        {
            let via = f.via.iter().rev().map(|d| Digi { call: d.call, repeated: false }).collect();
            let control = Unnumbered::Dm.into();
            let mut dm =
                Frame { src: f.dest, dest: f.src, via, control, v2: true, ..Frame::default() };
            self.later(Way2::Input(n, Input::Heard { port, frame: dm.clone() }));
            let calls = &self.nodes[n].config.calls;
            if let Some(d) = dm.via.first_mut().filter(|d| calls.contains(&d.call)) {
                d.repeated = true;
                self.later(Way2::Input(n, Input::Digipeat { port, frame: dm.encode() }));
            }
        }
    }

    /// The station connects to `to` over the port it is on.
    fn call(&mut self, s: usize, to: &str, path: &str) {
        self.call_for(s, to, path, 5000);
    }

    fn call_for(&mut self, s: usize, to: &str, path: &str, ms: u64) {
        let &(n, port, _) = self.at.iter().find(|a| a.2 == s).unwrap();
        let link = self.nodes[n].new_link();
        let (end, station) = (End::Node(n, link), End::Station(s));
        self.links.insert(end, station);
        self.links.insert(station, end);
        self.stations[s].link = Some(end);
        let via = path.split_whitespace().rev();
        let via =
            via.map(|w| Digi { call: call(w.trim_end_matches('*')), repeated: w.ends_with('*') });
        let (my, peer) = (call(to), self.stations[s].call);
        let i = Input::Incoming { link, port: Port(port), my, peer, via: via.collect() };
        self.input(n, i);
        self.run(ms);
    }

    /// The station sends a line and gets this within `ms`.
    fn line(&mut self, s: usize, line: &str, ms: u64) -> String {
        self.stations[s].text.clear();
        let Some(end) = self.stations[s].link else { panic!("not connected") };
        for part in format!("{line}\r").as_bytes().chunks(ax25::MAX_INFO) {
            self.later(Way2::Data(end, PID_TEXT, part.to_vec()));
        }
        self.run(ms);
        self.stations[s].text.replace('\r', "\n")
    }
}

/// Alternating between FlexNet nodes in a row: DB0AAA, DB0BBB, ...; port 1 leads on, port 2
/// back, port 3 is for stations.
fn row(names: &[&str], change: impl Fn(usize, &mut Config)) -> Net {
    let mut configs = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let mut c = node_config(n, 3);
        let mut link = |port, to: &str| {
            c.links.push(LinkConfig::parse(&format!("{port} {to}")).unwrap());
        };
        if let Some(next) = names.get(i + 1) {
            link(1, next);
        }
        if i > 0 {
            link(2, names[i - 1]);
        }
        change(i, &mut c);
        configs.push(c);
    }
    let mut net = Net::new(configs);
    for i in 1..names.len() {
        net.wire((i - 1, 1), (i, 2));
    }
    net
}

const ROW: [&str; 4] = ["DB0AAA", "DB0BBB", "DB0CCC", "DB0DDD"];

/// The neighbour takes fewer I frames than the link had room for at first (its XID): none waits
/// for that, so that it still hears of new destinations.
#[test]
fn a_link_that_takes_fewer_frames_than_at_first() {
    let mut net = row(&ROW[..3], |_, _| ());
    net.wires[1].2 = false;
    net.run(10 * 60_000);
    let to_first =
        |(_, l): &(&LinkId, &Link)| matches!(l.role, Role::Trunk(n) if n.port == Port(2));
    let link = *net.nodes[1].links.iter().find(to_first).unwrap().0;
    net.input(1, Input::Room { link, frames: 33, most: 33 });
    net.input(1, Input::Room { link, frames: WINDOW, most: WINDOW });
    let known = |net: &Net| net.nodes[0].route(call(ROW[2]), &[]).is_some();
    assert!(!known(&net));
    net.wires[1].2 = true;
    net.run(30 * 60_000);
    assert!(known(&net));
}

/// The nodes answer to SSIDs 0 to 7: connects to one of the higher ones and through it, at the
/// prompt and straight through, over the neighbour's own link and one node further.
#[test]
fn a_connect_through_a_higher_ssid() {
    let calls = |n: &str| (0..8).map(|s| call(&format!("{n}-{s}"))).collect();
    let mut net = row(&ROW[..3], |i, c| c.calls = calls(ROW[i]));
    let caller = net.station(0, 3, "DL1AAA");
    let near = net.station(1, 3, "DL2BBB");
    let far = net.station(2, 3, "DL3CCC");
    net.run(30 * 60_000);
    let end = |net: &mut Net| {
        let end = net.stations[caller].link.unwrap();
        net.cut(end, Reason::Normal);
        net.run(10_000);
    };
    for (to, over) in [("DB0BBB-5", None), ("DB0CCC-5", None)]
        .into_iter()
        .chain([("DL2BBB", Some("DB0BBB-5 3")), ("DL3CCC", Some("DB0CCC-5 3"))])
    {
        net.call(caller, "DB0AAA", "");
        let line = format!("c {to} {}", over.unwrap_or_default());
        let a = net.line(caller, line.trim_end(), 10_000);
        assert!(a.contains(&format!("*** connected to {to}")), "{line}: {a}");
        end(&mut net);
    }
    // straight through, also over the neighbour's main call before the other (as 4.0.4051 did)
    for path in ["DB0AAA* DB0BBB-5 3", "DB0AAA* DB0BBB DB0BBB-5 3", "DB0AAA-3* DB0CCC-7 3"] {
        let s = if path.contains("CCC") { far } else { near };
        let to = net.stations[s].call.to_string();
        net.call(caller, &to, path);
        net.run(10_000);
        assert!(net.stations[s].link.is_some(), "{path}");
        end(&mut net);
        assert!(net.stations[s].link.is_none(), "{path}");
    }
}

/// Two nodes under one callsign, SSIDs 12 to 13 and 0 to 7: a connect to one of the neighbour's
/// goes to it directly, without its main call among the digipeaters (as reported from the net).
#[test]
fn a_connect_to_an_ssid_of_a_neighbour_with_the_same_callsign() {
    let calls =
        [12..=13, 0..=7].map(|r| r.map(|s| call(&format!("OE9MKV-{s}"))).collect::<Vec<_>>());
    let mut net = row(&["OE9MKV-12", "OE9MKV"], |i, c| c.calls = calls[i].clone());
    let caller = net.station(0, 3, "OE9MKV-14");
    net.run(30 * 60_000);
    for ssid in 0..8 {
        let to = call(&format!("OE9MKV-{ssid}"));
        let way = net.nodes[0].route(to, &[]).unwrap();
        assert_eq!((way.port, way.via), (Port(1), Vec::new()), "{to}");
        net.call(caller, &to.to_string(), "OE9MKV-12*");
        net.run(10_000);
        assert!(net.stations[caller].text.contains("PaxNet 4.0.1 - OE9MKV"), "{to}");
        let end = net.stations[caller].link.unwrap();
        net.cut(end, Reason::Normal);
        net.stations[caller].text.clear();
        net.run(10_000);
    }
}

/// The program has the highest SSID of a node for itself: the neighbour and the node behind it
/// hear of all of them all the same (as reported from the net: "12-12" instead of "12-13").
#[test]
fn the_neighbours_hear_of_an_ssid_the_program_has() {
    let mut net = row(&["OE9MKV-12", "OE9MKV", "DB0CCC"], |i, c| {
        if i == 0 {
            (c.own, c.ssid_high) = (vec![call("OE9MKV-13")], 13);
        }
    });
    net.run(30 * 60_000);
    for node in &net.nodes[1..] {
        let known = node.flexnet.destinations().find(|d| d.call == call("OE9MKV-12"));
        assert_eq!(known.map(|d| d.high), Some(13));
    }
    let to = call("OE9MKV-13");
    assert_eq!(net.nodes[1].route(to, &[]).unwrap().via, Vec::new());
    assert_eq!(net.nodes[0].route(to, &[]).unwrap().port, Port::PROGRAM);
}

/// A mailbox under a call of the last node: the others know the node only, with all its SSIDs,
/// and a connect to the mailbox gets there from everywhere; without it, to the node.
#[test]
fn a_mailbox_under_a_call_of_a_node_far_away() {
    for mailbox in ["DB0CCC-8", "DB0CCC"] {
        let mut net = row(&ROW[..3], |i, c| {
            c.calls = (0..16).map(|s| call(&format!("{}-{s}", ROW[i]))).collect();
            if i == 2 {
                c.links.push(LinkConfig::parse(&format!("3 {mailbox} LOCAL")).unwrap());
            }
        });
        let caller = net.station(0, 3, "DL1AAA");
        let there = net.station(2, 3, mailbox);
        net.run(30 * 60_000);
        let known: Vec<String> =
            net.nodes[0].flexnet.destinations().map(|d| format!("{} {}", d.call, d.high)).collect();
        assert_eq!(known, ["DB0BBB 15", "DB0CCC 15"]);
        net.call(caller, mailbox, "");
        net.run(10_000);
        assert!(net.stations[there].from.starts_with("DL1AAA "), "{mailbox}");
        assert_eq!(net.stations[caller].text, "");
        net.cut(End::Station(there), Reason::Normal);
        net.run(10_000);
        assert!(net.stations[caller].link.is_none());

        // the mailbox is switched off
        net.at.retain(|a| a.2 != there);
        net.call(caller, mailbox, "");
        net.run(30_000);
        let text = &net.stations[caller].text;
        assert!(text.contains("PaxNet 4.0.1 - DB0CCC"), "{mailbox}: {text}");
    }
}

#[test]
fn a_connect_through_flexnet() {
    through_flexnet(false);
}

/// ... with the programs of the nodes starting again all the time.
#[test]
fn a_connect_through_flexnet_across_restarts() {
    through_flexnet(true);
}

fn through_flexnet(restarting: bool) {
    let mut net = row(&ROW, |_, _| {});
    net.restarting = restarting;
    let caller = net.station(0, 3, "DL1AAA");
    let far = net.station(3, 3, "DL2BBB");
    // (measured, then told on)
    net.run(30 * 60_000);
    net.call(caller, "DB0AAA", "");
    let dest = net.line(caller, "d", 5000);
    for n in &ROW[1..] {
        assert!(dest.contains(n), "{dest}");
    }
    let route = net.line(caller, "d db0ddd", 10_000);
    assert!(route.starts_with("*** DB0DDD (0-0) T="), "{route}");
    assert!(route.contains("*** route: DB0AAA DB0BBB DB0CCC DB0DDD"), "{route}");

    // the station is behind the last node, which has not heard it
    let a = net.line(caller, "c dl2bbb db0ddd 3", 10_000);
    assert!(a.contains("*** connected to DL2BBB"), "{a}");
    // the entry into the net and the last node
    assert_eq!(net.stations[far].from, "DL1AAA DB0AAA DB0DDD*");
    net.line(caller, "hello", 5000);
    assert_eq!(net.stations[far].text, "hello\r");
    let long = "0123456789 ".repeat(500);
    net.stations[caller].text.clear();
    assert!(net.line(far, &long, 60_000).is_empty());
    assert!(net.stations[caller].text == format!("{long}\r"));

    // straight through, without the prompt
    let end = net.stations[caller].link.unwrap();
    net.cut(end, Reason::Normal);
    net.run(10_000);
    assert_eq!((net.stations[far].link, net.links.len()), (None, 6), "only those between nodes");
    net.call(caller, "DB0DDD", "DB0AAA*");
    net.run(5000);
    assert!(net.stations[caller].text.contains("PaxNet 4.0.1 - DB0DDD"));
}

#[test]
fn a_wire_that_fails() {
    let mut net = row(&ROW, |_, _| {});
    let caller = net.station(0, 3, "DL1AAA");
    net.run(30 * 60_000);
    net.call(caller, "DB0AAA", "");
    assert!(net.line(caller, "c db0ddd", 10_000).contains("*** connected to DB0DDD"));
    net.stations[caller].text.clear();
    net.switch(2, false);
    net.run(10_000);
    let text = &net.stations[caller].text;
    assert!(text.contains("*** DB0CCC: Link failure with DB0DDD"), "{text}");
    assert!(text.contains("*** reconnected to DB0AAA"), "{text}");
    net.run(5 * 60_000);
    assert!(!net.line(caller, "d", 5000).contains("DB0DDD"));
    assert!(net.line(caller, "c db0ddd", 5000).contains("*** can't route"));
    net.switch(2, true);
    net.run(30 * 60_000);
    assert!(net.line(caller, "d", 5000).contains("DB0DDD"));
}

#[test]
fn frames_go_the_way_of_the_connects() {
    let mut net = row(&ROW, |_, _| {});
    net.run(30 * 60_000);
    let f = Frame {
        src: call("DL1AAA"),
        dest: call("DB0DDD"),
        via: vec![Digi { call: call("DB0AAA"), repeated: true }],
        control: Unnumbered::Ui.into(),
        v2: true,
        cmd: true,
        ..Frame::default()
    };
    net.input(0, Input::Digipeat { port: Port(3), frame: f.encode() });
    net.run(5000);
    // heard at the end, with every node on the way
    let heard = net.nodes[3].heard.iter().find(|h| h.call == call("DL1AAA"));
    assert_eq!(heard.unwrap().via, Some(call("DB0CCC")));
}

/// The row with NET/ROM instead.
fn netrom_row(kind: &str) -> Net {
    row(&ROW, |i, c| {
        c.alias = format!("NODE{}", i + 1);
        for l in &mut c.links {
            let line = format!("{} {} {kind}", l.port, l.call);
            *l = LinkConfig::parse(&line).unwrap();
        }
        for p in &mut c.ports[..2] {
            p.netrom = true;
        }
    })
}

#[test]
fn a_connect_through_netrom() {
    for (kind, restarting) in [("NETROM", false), ("INP3", false), ("NETROM", true), ("INP3", true)]
    {
        let mut net = netrom_row(kind);
        net.restarting = restarting;
        let caller = net.station(0, 3, "DL1AAA");
        let far = net.station(3, 3, "DL2BBB");
        net.run(60 * 60_000);
        net.call(caller, "DB0AAA", "");
        let nodes = net.line(caller, "n", 5000);
        for n in ["NODE2:DB0BBB", "NODE3:DB0CCC", "NODE4:DB0DDD"] {
            assert!(nodes.contains(n), "{kind}: {nodes}");
        }
        let a = net.line(caller, "c node4", 20_000);
        assert!(a.contains("PaxNet 4.0.1 - DB0DDD"), "{kind}: {a}");
        let a = net.line(caller, "c 3:dl2bbb", 20_000);
        assert!(a.contains("*** connected to DL2BBB"), "{kind}: {a}");
        let long = "0123456789 ".repeat(1000);
        net.stations[caller].text.clear();
        net.line(far, &long, 600_000);
        assert!(net.stations[caller].text == format!("{long}\r"), "{kind}");
        net.line(caller, "hello", 30_000);
        assert_eq!(net.stations[far].text, "hello\r");
        // the far station goes: back at the last prompt, and from there to the first
        let end = net.stations[far].link.unwrap();
        net.stations[caller].text.clear();
        net.cut(end, Reason::Normal);
        net.run(30_000);
        assert!(net.stations[caller].text.contains("*** reconnected to DB0DDD"));
        let a = net.line(caller, "q", 30_000);
        assert!(a.contains("73 de DB0DDD") && a.contains("*** reconnected to DB0AAA"), "{a}");
        assert!(net.nodes.iter().all(|n| n.circuits.is_empty()));
        // the neighbour as well: LinBPQ would not hear the station itself
        let a = net.line(caller, "c db0bbb", 20_000);
        assert!(a.contains("PaxNet 4.0.1 - DB0BBB"), "{kind}: {a}");
        assert!(!net.nodes[0].circuits.is_empty());
    }
}

/// How long the links are up and the round trips measured, 16 at most.
#[test]
fn the_times_of_the_links() {
    for (kind, times) in [("FLEXNET", 16), ("INP3", 16), ("NETROM", 0)] {
        let mut net = netrom_row(kind);
        let caller = net.station(1, 3, "DL1AAA");
        net.run(3 * 60 * 60_000);
        net.call(caller, "DB0BBB", "");
        let t = net.line(caller, "l *", 5000);
        let rows: Vec<&str> = t.lines().collect();
        assert!(rows.iter().all(|r| r.len() <= 78), "{t}");
        let first = rows.iter().position(|r| r.starts_with("   1 DB0CCC ")).unwrap();
        let next = rows.iter().position(|r| r.starts_with("   2 DB0AAA ")).unwrap();
        // (NET/ROM alone sets a link up when there is something to carry)
        let up = if times == 0 { "     - " } else { " 3h00m " };
        let since = &rows[first][11..];
        assert!(since.contains(up) || times > 0 && since.contains(" 2h5"), "{kind}: {t}");
        let count = |r: &str| r[22..].split_whitespace().filter(|w| *w != "-").count();
        let shown: usize = rows[first..next].iter().map(|r| count(r)).sum();
        assert_eq!(shown, times, "{kind}: {t}");
    }
}

#[test]
fn both_over_one_link() {
    let mut net = netrom_row("FLEXNET");
    // the same neighbours for NET/ROM as well
    for n in &mut net.nodes {
        let mut c = n.config().clone();
        for l in c.links.clone() {
            let line = format!("{} {} NETROM", l.port, l.call);
            c.links.push(LinkConfig::parse(&line).unwrap());
        }
        n.set_config(c);
    }
    let caller = net.station(0, 3, "DL1AAA");
    net.run(60 * 60_000);
    assert_eq!(net.links.len(), 6, "one link between two nodes");
    net.call(caller, "DB0AAA", "");
    assert!(net.line(caller, "d", 5000).contains("DB0DDD"));
    assert!(net.line(caller, "n", 5000).contains("NODE4:DB0DDD"));
    let links = net.line(caller, "l", 5000);
    assert!(links.contains("FlexNet") && links.contains("NET/ROM"), "{links}");
    // FlexNet goes first
    let a = net.line(caller, "c db0ddd", 20_000);
    assert!(a.contains("DB0DDD"), "{a}");
    assert!(net.nodes.iter().all(|n| n.circuits.is_empty()));
}

/// Links and ports are listed by port number, not in the order of the devices or the settings.
#[test]
fn lists_go_by_port_number() {
    let mut net = row(&ROW[..1], |_, c| {
        for (p, number) in c.ports.iter_mut().zip([15, 14, 3]) {
            p.number = number;
            p.netrom = true;
        }
        c.alias = "NODE1".into();
        let links = ["15 DB0XFR-10", "14 DB0MKV", "14 DB0AAB NETROM", "3 DB0ZZZ"];
        c.links = links.map(|l| LinkConfig::parse(l).unwrap()).into();
    });
    let caller = net.station(0, 3, "DL1AAA");
    net.call(caller, "DB0AAA", "");
    let first = |text: String, n: usize| -> Vec<String> {
        let words = |l: &str| l.split_whitespace().take(n).collect::<Vec<_>>().join(" ");
        text.lines().map(words).filter(|l| l.starts_with(|c: char| c.is_ascii_digit())).collect()
    };
    let links = ["3 DB0ZZZ", "14 DB0AAB", "14 DB0MKV", "15 DB0XFR-10"];
    assert_eq!(first(net.line(caller, "l", 5000), 2), links);
    assert_eq!(first(net.line(caller, "p", 5000), 1), ["3", "14", "15"]);
    let calls: Vec<_> = net.nodes[0].neighbours().iter().map(|n| n.call.to_string()).collect();
    assert_eq!(calls, ["DB0ZZZ", "DB0AAB", "DB0MKV", "DB0XFR-10"]);
}

#[test]
fn a_station_is_looked_for() {
    let mut net = row(&ROW[..1], |_, c| {
        c.search = vec![Way::parse("2").unwrap(), Way::parse("3").unwrap()];
    });
    let caller = net.station(0, 3, "DL1AAA");
    net.station(0, 3, "DL2BBB");
    net.call(caller, "DB0AAA", "");
    let a = net.line(caller, "f dl2bbb", 5000);
    assert!(a.contains("searching on ports 2 3...\n"), "{a}");
    assert!(a.contains("*** DL2BBB found on port 3\n\n=>"), "{a}");
    let a = net.line(caller, "f dl3ccc", 60_000);
    assert!(a.contains("*** DL3CCC not found\n"), "{a}");
    assert!(net.nodes[0].finds.is_empty());
    // an empty line ends the search, another command does not
    net.line(caller, "f dl3ccc", 5000);
    assert!(net.line(caller, "my", 5000).starts_with("DB0AAA\n"));
    assert_eq!(net.nodes[0].finds.len(), 1);
    assert_eq!(net.line(caller, "", 60_000), "*** search for DL3CCC ended\n\n=>");
    assert!(net.nodes[0].finds.is_empty());
    assert_eq!(net.line(caller, "", 5000), "\n=>");
    // away by now
    net.at.retain(|s| s.2 == caller);
    let a = net.line(caller, "f dl2bbb", 60_000);
    assert!(a.contains("*** DL2BBB not found, last heard on port 3, 24.12.26 14:05\n"), "{a}");
}

/// The search goes through a neighbour, which has never heard the station either.
#[test]
fn a_station_is_looked_for_through_a_neighbour() {
    let mut net = row(&ROW[..2], |i, c| {
        if i == 0 {
            c.search = vec![Way::parse("1 DB0BBB").unwrap()];
        }
    });
    let caller = net.station(0, 3, "DL1AAA");
    net.station(1, 3, "DL2BBB");
    net.run(20 * 60_000);
    net.call(caller, "DB0AAA", "");
    let a = net.line(caller, "f dl2bbb", 5000);
    assert!(a.contains("*** DL2BBB found on port 1 via DB0BBB\n"), "{a}");
    let a = net.line(caller, "f dl3ccc", 60_000);
    assert!(a.contains("*** DL3CCC not found\n"), "{a}");
}

/// A way to a node further away goes over the nodes in between, whatever port it names, and so
/// does a search over digipeaters given with the call; a digipeater heard on the port is called
/// there.
#[test]
fn a_station_is_looked_for_at_a_node_further_away() {
    let mut net = row(&ROW[..3], |i, c| {
        if i == 0 {
            c.search = vec![Way::parse("3 DB0CCC").unwrap()];
        }
    });
    let caller = net.station(0, 3, "DL1AAA");
    net.station(2, 3, "DL2BBB");
    net.run(30 * 60_000);
    net.call(caller, "DB0AAA", "");
    let found = "*** DL2BBB found on port 1 via DB0CCC\n";
    for find in ["f dl2bbb", "f dl2bbb db0ccc", "f dl2bbb v db0ccc"] {
        let a = net.line(caller, find, 5000);
        assert!(a.starts_with("searching on port 1...\n") && a.contains(found), "{find}: {a}");
    }
    // only there: it is not at the node in between
    let a = net.line(caller, "f dl2bbb db0bbb", 60_000);
    assert!(a.contains("*** DL2BBB not found, last heard on port 1"), "{a}");
    for (find, answer) in [
        ("f dl2bbb db0zzz", "*** can't route\n"),
        ("f dl2bbb db0aaa", "*** loop detected\n"),
        ("f", "*** usage: FIND call [digipeaters]\n"),
    ] {
        assert!(net.line(caller, find, 5000).starts_with(answer), "{find}");
    }
    // heard on the port the way names
    let frame = Frame { src: call("DB0CCC-3"), dest: call("QST"), ..Frame::default() };
    net.input(0, Input::Heard { port: Port(3), frame });
    let a = net.line(caller, "f dl2bbb", 5000);
    assert!(a.starts_with("searching on port 3...\n"), "{a}");
}

/// Those at the node, in the convers and among the destinations are found without a call by
/// radio.
#[test]
fn a_station_the_node_knows_is_not_looked_for() {
    let mut net = row(&ROW[..3], |i, c| {
        if i == 0 {
            c.links.push(LinkConfig::parse("1 DB0ZZZ >").unwrap());
            c.links.push(LinkConfig::parse("1 DB0YYY").unwrap());
        }
    });
    let caller = net.station(0, 3, "DL1AAA");
    let other = net.station(0, 3, "DL2BBB-7");
    net.run(30 * 60_000);
    net.call(caller, "DB0AAA", "");
    net.call(other, "DB0AAA", "");
    for (find, answer) in [
        ("dl2bbb", "DL2BBB-7 is connected on port 3"),
        ("db0ccc", "DB0CCC is a destination, T="),
        ("db0aaa", "DB0AAA is this node"),
        ("db0yyy", "DB0YYY is a neighbour on port 1, not connected"),
    ] {
        let a = net.line(caller, &format!("f {find}"), 5000);
        assert!(a.starts_with(&format!("*** {answer}")) && a.ends_with("\n=>"), "{a}");
    }
    // another SSID is another station
    let a = net.line(caller, "f dl2bbb-3", 60_000);
    assert!(a.starts_with("searching on ports 1 2 3..."), "{a}");

    let mut net = netrom_row("NETROM");
    let caller = net.station(0, 3, "DL1AAA");
    net.run(60 * 60_000);
    net.call(caller, "DB0AAA", "");
    let a = net.line(caller, "f db0ddd", 5000);
    assert!(a.starts_with("*** NODE4:DB0DDD is a node of NET/ROM\n"), "{a}");
}

#[test]
fn the_sysop() {
    const PASSWORD: &str = "the quick brown fox jumps";
    let mut net = row(&ROW[..2], |_, c| c.sysop_password = PASSWORD.into());
    let sysop = net.station(0, 3, "DL1AAA");
    let other = net.station(0, 3, "DL2BBB");
    net.run(20 * 60_000);
    net.call(other, "DB0AAA", "");
    net.call(sysop, "DB0AAA", "");
    assert!(net.line(sysop, "kill 1", 5000).contains("*** sysop only"));
    let answer = |q: &str| -> String {
        let places = q.lines().find_map(|l| l.strip_prefix("DB0AAA>")).unwrap();
        let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
        places.split_whitespace().map(char).collect()
    };
    let q = net.line(sysop, "sys", 5000);
    let right = format!("xyz{}more", answer(&q));
    assert!(net.line(sysop, &right, 5000).contains("*** ok"));
    let users = net.line(sysop, "u", 5000);
    let number = users.lines().find(|l| l.contains("DL2BBB")).unwrap();
    let number = number.split_whitespace().next().unwrap().to_string();
    assert!(net.line(sysop, &format!("kill {number}"), 5000).contains("*** ok"));
    assert_eq!(net.stations[other].link, None);
    // a link between nodes set up again
    let before: Vec<LinkId> = net.nodes[0].trunks.values().map(|t| t.link).collect();
    assert!(net.line(sysop, "reset 1 db0bbb", 5000).contains("*** ok"));
    let after: Vec<LinkId> = net.nodes[0].trunks.values().map(|t| t.link).collect();
    assert!(after.len() == 1 && before != after, "{before:?} {after:?}");

    // who does not know it
    net.call(other, "DB0AAA", "");
    for _ in 0..3 {
        net.line(other, "sys", 5000);
        assert!(!net.line(other, "wrong", 5000).contains("ok"));
    }
    assert!(net.line(other, "sys", 5000).contains("*** not possible"));
    let logins: Vec<bool> = net
        .actions
        .iter()
        .filter_map(|(_, a)| match a {
            Action::Login { right, .. } => Some(*right),
            _ => None,
        })
        .collect();
    assert_eq!(logins, [true, false, false, false]);
}

#[test]
fn the_sysop_pings_a_station() {
    const PASSWORD: &str = "the quick brown fox jumps";
    let mut net = row(&["DB0AAA"], |_, c| c.sysop_password = PASSWORD.into());
    let sysop = net.station(0, 3, "DL1AAA");
    net.call(sysop, "DB0AAA", "");
    assert!(net.line(sysop, "ping db0xyz", 5000).contains("*** sysop only"));
    let q = net.line(sysop, "sys", 5000);
    let places = q.lines().find_map(|l| l.strip_prefix("DB0AAA>")).unwrap();
    let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
    let answer: String = places.split_whitespace().map(char).collect();
    net.line(sysop, &answer, 5000);
    for (line, error) in [
        ("ping", "usage: PING [port:]call [digipeaters]"),
        ("ping 9:db0xyz", "no such port"),
        ("ping 1:db0xyz db0aaa", "loop detected"),
        ("ping db0aaa", "loop detected"),
        ("ping 1:db0-xyz", "invalid callsign or too many digis"),
    ] {
        let got = net.line(sysop, line, 5000);
        assert!(got.ends_with(&format!("*** {error}\n\n=>")), "{line}: {got}");
    }

    // the frame under way
    let sent = |net: &mut Net| {
        let is_test = |f: &Frame| f.kind() == ax25::FrameKind::TEST;
        let frames = std::mem::take(&mut net.frames).into_iter();
        let mut frames: Vec<(Port, Frame)> = frames.filter(|(_, f)| is_test(f)).collect();
        assert_eq!(frames.len(), 1);
        frames.pop().unwrap()
    };
    let back = |f: &Frame| Frame {
        src: f.dest,
        dest: f.src,
        via: f.via.iter().rev().map(|d| Digi { repeated: true, ..*d }).collect(),
        cmd: false,
        ..f.clone()
    };
    net.frames.clear();
    let text = net.line(sysop, "ping 1:db0xyz-3 db0bbb", 1000);
    assert_eq!(text, "pinging DB0XYZ-3 on port 1...\n");
    let (port, f) = sent(&mut net);
    assert_eq!((port, f.cmd, f.pf, f.src), (Port(1), true, true, call("DB0AAA")));
    // on another port, or not yet through the digipeater: not the answer
    net.input(0, Input::Heard { port: Port(2), frame: back(&f) });
    let mut early = back(&f);
    early.via[0].repeated = false;
    net.input(0, Input::Heard { port: Port(1), frame: early });
    assert!(net.frames.is_empty());
    net.input(0, Input::Heard { port: Port(1), frame: back(&f) });
    let (_, second) = sent(&mut net);
    assert_ne!(second.info, f.info);
    // the first once more; the second is lost; one without its text
    net.input(0, Input::Heard { port: Port(1), frame: back(&f) });
    assert!(net.frames.is_empty());
    net.run(26_000);
    let (_, third) = sent(&mut net);
    net.input(0, Input::Heard { port: Port(1), frame: Frame { info: vec![], ..back(&third) } });
    for _ in 0..2 {
        let (_, f) = sent(&mut net);
        net.input(0, Input::Heard { port: Port(1), frame: back(&f) });
    }
    net.run(5000);
    let text = net.stations[sysop].text.replace('\r', "\n");
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[1].starts_with("1: ") && lines[1].ends_with(" ms"), "{text}");
    assert_eq!((lines[2], lines.len()), ("2: no answer", 9), "{text}");
    assert!(lines[6].starts_with("*** 5 sent, 4 answered, ") && text.ends_with("\n\n=>"), "{text}");
    assert!(net.frames.is_empty() && net.nodes[0].pings.is_empty());

    // ended by a line, which is carried out
    net.line(sysop, "ping 1:db0xyz", 16_000);
    let text = net.line(sysop, "my", 1000);
    assert_eq!(text, "\n*** 1 sent, none answered (not every station knows TEST)\nDB0AAA\n\n=>");
    assert_eq!(net.line(sysop, "", 60_000), "\n=>");
}

#[test]
fn the_sysop_reads_the_frames() {
    const PASSWORD: &str = "the quick brown fox jumps";
    let mut net = row(&["DB0AAA"], |_, c| {
        c.sysop_password = PASSWORD.into();
        c.timeout = 10;
    });
    let sysop = net.station(0, 3, "DL1AAA");
    net.call(sysop, "DB0AAA", "");
    for word in ["monitor", "mon 1", "tr"] {
        assert!(net.line(sysop, word, 5000).contains("*** sysop only"), "{word}");
    }
    let q = net.line(sysop, "sys", 5000);
    let places = q.lines().find_map(|l| l.strip_prefix("DB0AAA>")).unwrap();
    let char = |p: &str| PASSWORD.as_bytes()[p.parse::<usize>().unwrap() - 1] as char;
    let answer: String = places.split_whitespace().map(char).collect();
    net.line(sysop, &answer, 5000);
    let frame = |src: &str, dest: &str, control: Control| Frame {
        src: call(src),
        dest: call(dest),
        control,
        v2: true,
        cmd: true,
        pid: PID_TEXT,
        ..Frame::default()
    };
    let rr = Control::S { kind: ax25::Supervisory::Rr, nr: 1 };
    let ui = Control::from(Unnumbered::Ui);
    let shown = |net: &mut Net| {
        net.run(5000);
        std::mem::take(&mut net.stations[sysop].text).replace('\r', "\n")
    };
    let hear = |net: &mut Net, port, frame: Frame| {
        net.stations[sysop].text.clear();
        net.input(0, Input::Heard { port: Port(port), frame });
        shown(net)
    };

    // wrong lines leave him at the prompt
    assert!(net.line(sysop, "mon 9", 5000).ends_with("*** no such port\n\n=>"));
    assert!(
        net.line(sysop, "mon dl* db*", 5000).contains("*** usage: MONITOR [ports] [call]\n\n=>")
    );
    // all ports, received and sent; his own connection only if it is no link of it
    let a = net.line(sysop, "mon", 5000);
    assert_eq!(a, "*** monitoring, an empty line ends it\n");
    assert_eq!(hear(&mut net, 1, frame("DL2BBB", "DB0AAA", rr)), "[1: DL2BBB > DB0AAA]\n");
    net.stations[sysop].text.clear();
    let sent = Input::Sent { port: Port(2), frame: frame("DB0AAA", "DL2BBB", rr) };
    net.input(0, sent);
    assert_eq!(shown(&mut net), "[2: DB0AAA > DL2BBB]\n");
    for (src, dest) in [("DL1AAA", "DB0AAA"), ("DB0AAA", "DL1AAA"), ("DL1AAA-14", "DB0BBB")] {
        for port in 1..=3 {
            assert_eq!(hear(&mut net, port, frame(src, dest, rr)), "", "{src} {dest}");
        }
    }
    assert_eq!(hear(&mut net, 1, frame("DL1AAA", "APRS", ui)), "[1: DL1AAA > APRS]\n");
    // nobody is idle who reads
    net.run(3_600_000);
    assert!(net.stations[sysop].link.is_some());
    assert_eq!(net.line(sysop, "", 5000), "\n=>");
    assert_eq!(hear(&mut net, 1, frame("DL2BBB", "DB0AAA", rr)), "");

    // ports and calls; a command ends it as well
    net.line(sysop, "trace 1 2 dl*", 5000);
    assert_eq!(hear(&mut net, 3, frame("DL2BBB", "DB0AAA", rr)), "");
    assert_eq!(hear(&mut net, 2, frame("DB0AAA", "DL2BBB-7", rr)), "[2: DB0AAA > DL2BBB-7]\n");
    assert_eq!(hear(&mut net, 2, frame("OE1AAA", "DB0BBB", rr)), "");
    assert_eq!(net.line(sysop, "my", 5000), "DB0AAA\n\n=>");
    assert_eq!(hear(&mut net, 1, frame("DL2BBB", "DB0AAA", rr)), "");

    // more than the link takes
    net.line(sysop, "mon", 5000);
    let long = || frame("DL2BBB", "DB0AAA", ui);
    net.stations[sysop].text.clear();
    for _ in 0..500 {
        net.input(0, Input::Heard { port: Port(1), frame: long() });
        net.act_all(0);
    }
    let got = shown(&mut net);
    let (lines, end) = got.split_once("*** ").unwrap();
    let lost: usize = end.strip_suffix(" frames lost\n").unwrap().parse().unwrap();
    assert_eq!(lines.lines().count() + lost, 500);
    assert!(lost > 200, "{lost}");
    assert_eq!(hear(&mut net, 1, long()), "[1: DL2BBB > DB0AAA]\n");

    // a restart ends it, the sysop is at the prompt
    net.restart(0, &[]);
    assert_eq!(hear(&mut net, 1, long()), "");
    assert_eq!(net.line(sysop, "my", 5000), "DB0AAA\n\n=>");
}

#[test]
fn a_port_for_nodes_only() {
    let mut net = row(&ROW[..2], |_, c| c.ports[2].users = false);
    let caller = net.station(0, 3, "DL1AAA");
    net.run(20 * 60_000);
    net.call(caller, "DB0AAA", "");
    assert_eq!(net.stations[caller].link, None);
    assert_eq!(net.nodes[1].trunks.len(), 1);
}

#[test]
fn a_link_set_up_anew_by_the_operator() {
    for kind in ["FLEXNET", "INP3"] {
        let mut net = row(&ROW[..2], |i, c| {
            c.alias = format!("NODE{}", i + 1);
            for l in &mut c.links {
                *l = LinkConfig::parse(&format!("{} {} {kind}", l.port, l.call)).unwrap();
            }
        });
        net.run(10 * 60_000);
        let state = |net: &Net| net.nodes[0].neighbours()[0].state;
        assert_eq!(state(&net), TrunkState::Up);
        let n = *net.nodes[0].trunks.keys().next().unwrap();
        let now = net.clock();
        assert!(net.nodes[0].reconnect(now, n));
        net.act_all(0);
        net.due[0] = Some(net.ms);
        net.run(DELAY);
        assert_ne!(state(&net), TrunkState::Up, "{kind}");
        net.run(10 * 60_000);
        assert_eq!(state(&net), TrunkState::Up, "{kind}");
        assert!(!net.nodes[0].reconnect(now, Neighbour { call: call("DB0XXX"), ..n }));
    }
}
