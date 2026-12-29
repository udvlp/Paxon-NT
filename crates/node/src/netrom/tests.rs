//! The bytes against captures, one router against hand-made packets, and routers against each
//! other over simulated links.

use std::collections::BTreeSet;

use ax25::{Frame, PID_TEXT, Reason};

use super::table::{MAX_NODES, quality_of, time_of};
use super::*;

const PORT: Port = Port(1);
const USER: &str = "DG1FAZ-1";

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

fn next_to(s: &str) -> Neighbour {
    Neighbour { port: PORT, call: call(s) }
}

fn hex(s: &str) -> Vec<u8> {
    let digits = s.as_bytes().chunks(2).map(|d| std::str::from_utf8(d).unwrap());
    digits.map(|d| u8::from_str_radix(d, 16).unwrap()).collect()
}

/// Numbers that look random and are the same in every run.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n
    }
}

// ---------------------------------------------------------------------------------------------
// Bytes

/// Sent by IW2OHX-14, a UI frame with its FCS.
const BROADCAST: &str = "9c9e888aa640e092ae649e90b07d03cfff424f4c4e45549c6a9a88a840644d445443485492ae649e90b07c009c6a9a88a840684d445442425392ae649e90b07c009c6a9a88a840744d4454524d5392ae649e90b07c009c6a9a88a8407a4d4f4e54545892ae649e90b07a1b9c708cae88406e43425552472092ae649e90b07c009c9e86829898604e45544e445892ae649e90b07c009ca460a240406e534b494e4f4492ae649e90b07a1a9ca6648440406e50454e464c4492ae649e90b07c009ca664844040765041434e455492ae649e90b07c009ca66e9640406055544842425392ae649e90b07c009ca860b240406e474c5642524792ae649e90b07c0024dc";

#[test]
fn a_captured_broadcast() {
    let raw = hex(BROADCAST);
    let frame = Frame::decode(&raw[..raw.len() - 2]).unwrap();
    assert_eq!((frame.dest.to_string(), frame.pid), ("NODES".into(), 0xCF));
    let (alias, entries) = wire::parse_broadcast(&frame.info).unwrap();
    assert_eq!((alias.to_string(), entries.len(), frame.info.len()), ("BOLNET".into(), 11, 238));
    let e = entries[0];
    assert_eq!(
        (e.call.to_string(), e.alias.to_string(), e.via.to_string(), e.quality),
        ("N5MDT-2".into(), "MDTCHT".into(), "IW2OHX-14".into(), 0)
    );
    let qualities: Vec<u8> = entries.iter().map(|e| e.quality).filter(|&q| q > 0).collect();
    assert_eq!(qualities, [0x1B, 0x1A]);
    assert_eq!(wire::broadcast(alias, &entries), frame.info);
}

#[test]
fn a_captured_round_trip_text() {
    let text = "L3RTT:  508149199        215          4   67699920 BOLNET LEVEL3_V2.1 (X)NET139 \
                $M60000 $N\r";
    assert_eq!(text.len(), 91);
    let r = RoundTrip::parse(text.as_bytes()).unwrap();
    let expected = RoundTrip {
        numbers: [508_149_199, 215, 4, 67_699_920],
        alias: "BOLNET".into(),
        program: "(X)NET139".into(),
        horizon: Some(60_000),
        inp3: true,
    };
    assert_eq!(r, expected);
    assert_eq!(r.encode(), text.as_bytes());
    // any order, unknown words, no INP3
    let r = RoundTrip::parse(b"L3RTT: 1 2 3 4 NOD $IX $M5 LEVEL3_V2.1 x").unwrap();
    assert_eq!((r.alias.as_str(), r.horizon, r.inp3), ("NOD", Some(5), false));
    let r = RoundTrip::parse(b"L3RTT: 1 $N").unwrap();
    assert_eq!((r.numbers, r.alias.as_str(), r.inp3), ([1, 0, 0, 0], "", true));
    for none in [&b""[..], b"L3RTT:", b"L3RTT: x", b"BROAD 1 2", b"L3RTT:-1 2 3 4 A \xFF"] {
        assert_eq!(RoundTrip::parse(none), None);
    }
}

#[test]
fn routes_have_the_captured_lengths() {
    let lost = Rip { call: call("HB9ON-11"), hops: 4, time: 60_000, options: vec![] };
    let alias = wire::alias_option(Alias::new(b"EKGHUB"));
    let hub = Rip { call: call("OE1EKG-7"), hops: 10, time: 1870, options: alias };
    let mut one = vec![wire::ROUTES];
    wire::put_rip(&mut one, &lost);
    assert_eq!(one, hex("ff9084 729e9c4076 04ea6000".replace(' ', "").as_str()));
    assert_eq!(one.len(), 12);
    let mut two = vec![wire::ROUTES];
    wire::put_rip(&mut two, &hub);
    assert_eq!(two.len(), 20);
    assert_eq!(&two[8..], b"\x0a\x07\x4e\x08\x00EKGHUB\x00");
    two.extend(&one[1..]);
    assert_eq!(wire::parse_rif(&two), [hub, lost]);
}

#[test]
fn odd_routes() {
    let rip = |options: &[u8]| {
        let mut s = vec![wire::ROUTES];
        wire::put_call(&mut s, call("DB0AAA"));
        s.extend([2, 0, 9]);
        s.extend(options);
        s
    };
    let options = |s: &[u8]| wire::parse_rif(s).into_iter().map(|r| r.options).collect::<Vec<_>>();
    // the last end is missing; an unknown option; cut; an impossible length
    assert_eq!(options(&rip(&[])), [vec![]]);
    assert_eq!(options(&rip(&[4, 16, 1, 2, 0])), [vec![4, 16, 1, 2]]);
    assert_eq!(options(&rip(&[9, 0, b'A'])), Vec::<Vec<u8>>::new());
    assert_eq!(options(&rip(&[1, 0])), Vec::<Vec<u8>>::new());
    // too many options: the first ones are kept
    let many: Vec<u8> = (0..20).flat_map(|n| [10, n, 0, 0, 0, 0, 0, 0, 0, 0]).chain([0]).collect();
    assert_eq!(options(&rip(&many))[0].len(), 60);
    // what is no call does not hide the next node
    let mut s = rip(&[0]);
    s[1] = 0;
    s.extend(&rip(&[0])[1..]);
    assert_eq!(wire::parse_rif(&s).len(), 1);
    assert_eq!(wire::alias_of(&[4, 16, 1, 2, 5, 0, b'A', b'B', b'C']), Some(Alias::new(b"ABC")));
    for none in [&[][..], &[1], &[0, 0], &[9, 0, 1], &[2, 0]] {
        assert_eq!(wire::alias_of(none), None);
    }
}

#[test]
fn packets_of_layer_4() {
    // 37 bytes: with the time field some nodes add
    let mut data = vec![4];
    wire::put_call(&mut data, call("IW7CFD"));
    wire::put_call(&mut data, call("IW2OHX-13"));
    data.extend([60, 0]);
    let p = Packet {
        src: call("IW2OHX-13"),
        dest: call("IR3UHU-2"),
        ttl: 19,
        index: 7,
        id: 9,
        tx: 0,
        rx: 0,
        op: wire::CONNECT,
        data: &data,
    };
    let raw = p.encode();
    assert_eq!(raw.len(), 37);
    assert_eq!(raw[..20], hex("92ae649e90b07a92a466aa90aa64130709000001"));
    assert_eq!(Packet::parse(&raw), Some(p));
    let c = wire::Connect::parse(p.data).unwrap();
    assert_eq!((c.window, c.user), (4, call("IW7CFD")));
    assert_eq!(c.encode(p.src), data[..15]);
    // calls that are none, too short, too long
    for (i, b) in [(0, 0), (3, b'a' << 1), (7, 0x40)] {
        let mut s = raw.clone();
        s[i] = b;
        assert_eq!(Packet::parse(&s), None);
    }
    assert_eq!(Packet::parse(&raw[..19]), None);
    assert_eq!(Packet::parse(&[raw, vec![0; 220]].concat()), None);
}

#[test]
fn qualities_and_times() {
    assert_eq!((time_of(255), time_of(192), time_of(10)), (26, 1756, 60_000));
    for q in 0..=255 {
        assert!(quality_of(time_of(q)) <= q);
        assert!(q == 0 || time_of(q) <= time_of(q - 1));
    }
    for t in (0..60_000).step_by(7) {
        assert!(time_of(quality_of(t)) >= t.min(12_000), "{t}");
    }
}

// ---------------------------------------------------------------------------------------------
// One router

struct Bed {
    r: NetRom,
    now: u64,
}

fn settings(name: &str) -> Settings {
    let alias = name.replace("DB0", "N");
    Settings { call: call(name), alias, program: "PaxNet4048".into(), nodes_minutes: 60 }
}

fn quality(q: u8) -> PeerConfig {
    PeerConfig { quality: Some(q), inp3: false }
}

const INP3: PeerConfig = PeerConfig { quality: None, inp3: true };
const OPEN: PortSettings = PortSettings { quality: 200, broadcast: true };

/// A packet to layer 4 of DB0ME.
fn to_me(src: &str, op: u8, numbers: [u8; 4], data: &[u8]) -> Vec<u8> {
    let [index, id, tx, rx] = numbers;
    let p = Packet { src: call(src), dest: call("DB0ME"), ttl: 9, index, id, tx, rx, op, data };
    p.encode()
}

impl Bed {
    /// DB0ME with these neighbours.
    fn new(port: PortSettings, peers: &[(&str, PeerConfig)]) -> Bed {
        let mut b = Bed { r: NetRom::default(), now: 5_000 };
        b.configure(port, peers);
        b
    }

    fn configure(&mut self, port: PortSettings, peers: &[(&str, PeerConfig)]) {
        let peers = peers.iter().map(|&(n, c)| (next_to(n), c)).collect();
        self.r.configure(self.now, Some(settings("DB0ME")), [(PORT, port)].into(), peers);
    }

    fn wait(&mut self, ms: u64) -> Vec<Out> {
        let until = self.now + ms;
        let mut calls = 0;
        while let Some(t) = self.r.poll(self.now).filter(|&t| t <= until) {
            assert!(t > self.now);
            self.now = t;
            calls += 1;
            assert!(calls < 10_000, "something is due for ever");
        }
        self.now = until;
        self.r.take()
    }

    fn up(&mut self, n: &str) -> Vec<Out> {
        self.r.up(self.now, next_to(n));
        self.r.take()
    }

    fn receive(&mut self, from: &str, data: &[u8]) -> Vec<Out> {
        self.r.received(self.now, next_to(from), data);
        let out = self.r.take();
        self.r.waiting(self.now, next_to(from), 0);
        out.into_iter().chain(self.r.take()).collect()
    }

    /// A broadcast with entries "call alias neighbour quality".
    fn hear(&mut self, from: &str, entries: &[(&str, &str, &str, u8)]) {
        let entries: Vec<_> = entries
            .iter()
            .map(|&(c, alias, via, quality)| wire::Entry {
                call: call(c),
                alias: Alias::new(alias.as_bytes()),
                via: call(via),
                quality,
            })
            .collect();
        let data = wire::broadcast(Alias::new(b"NEAR"), &entries);
        self.r.broadcast(self.now, next_to(from), &data);
    }

    /// INP3 with a neighbour: its answer and its own text.
    fn speak(&mut self, n: &str) -> Vec<Out> {
        let out = self.up(n);
        let mut echo = sent(&out)[0].clone();
        echo[14] -= 1;
        self.now += 40;
        let mut out = self.receive(n, &echo);
        out.extend(self.receive(n, &round_trip(n, "$M60000 $N")));
        out
    }

    fn via(&self, node: &str) -> Option<(String, u8)> {
        self.r.route(call(node)).map(|r| (r.neighbour.call.to_string(), r.quality))
    }
}

fn round_trip(src: &str, end: &str) -> Vec<u8> {
    let text =
        format!("L3RTT:       1234          3          2          0 NEAR LEVEL3_V2.1 x {end}\r");
    let dest = call("L3RTT");
    let (src, data) = (call(src), text.as_bytes());
    Packet { src, dest, ttl: 2, index: 0, id: 0, tx: 0, rx: 0, op: 5, data }.encode()
}

fn rif(nodes: &[(&str, u8, u16, &[u8])]) -> Vec<u8> {
    let mut s = vec![wire::ROUTES];
    for &(c, hops, time, options) in nodes {
        wire::put_rip(&mut s, &Rip { call: call(c), hops, time, options: options.to_vec() });
    }
    s
}

fn sent(out: &[Out]) -> Vec<Vec<u8>> {
    let data = |o: &Out| match o {
        Out::Send { data, .. } => Some(data.clone()),
        _ => None,
    };
    out.iter().filter_map(data).collect()
}

fn events(out: &[Out]) -> Vec<Input> {
    let event = |o: &Out| match o {
        Out::Circuit(i) => Some(i.clone()),
        _ => None,
    };
    out.iter().filter_map(event).collect()
}

/// The nodes told in RIFs to `n`: "call hops time".
fn told(out: &[Out], n: &str) -> Vec<String> {
    let to_n = out.iter().filter(|o| matches!(o, Out::Send { to, .. } if *to == next_to(n)));
    let frames = sent(&to_n.cloned().collect::<Vec<_>>());
    let rips = frames.iter().flat_map(|f| wire::parse_rif(f));
    rips.map(|r| format!("{} {} {}", r.call, r.hops, r.time)).collect()
}

#[test]
fn broadcasts_teach_ways() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(255))]);
    // two hops: both qualities count
    b.hear("DB0AA", &[("DB0XX", "XXX", "DB0YY", 192), ("DB0ME", "ME", "DB0AA", 200)]);
    b.hear("DB0BB", &[("DB0XX", "XXX", "DB0YY", 254)]);
    assert_eq!(b.via("DB0XX"), Some(("DB0BB".into(), 198)));
    assert_eq!(b.via("DB0AA"), Some(("DB0AA".into(), 255)));
    assert_eq!(b.via("DB0BB"), Some(("DB0BB".into(), 200)));
    assert_eq!(b.via("DB0ME"), None);
    assert_eq!(b.r.by_alias(" xxx "), Some(call("DB0XX")));
    assert_eq!(b.r.by_alias(""), None);
    // a way back to us is none, one of no use neither
    b.hear("DB0BB", &[("DB0XX", "XXX", "DB0ME", 254), ("DB0ZZ", "ZZZ", "DB0YY", 12)]);
    assert_eq!(b.via("DB0XX"), Some(("DB0AA".into(), 191)));
    assert_eq!(b.via("DB0ZZ"), None);
    // the best three stay
    for (n, q) in [("DB0B1", 100), ("DB0B2", 90), ("DB0B3", 80), ("DB0B4", 110)] {
        b.hear(n, &[("DB0XX", "XXX", "DB0YY", q)]);
    }
    for n in ["DB0AA", "DB0B4", "DB0B1"] {
        assert_eq!(b.via("DB0XX").unwrap().0, n);
        b.hear(n, &[("DB0XX", "XXX", "DB0YY", 0)]);
    }
    assert_eq!(b.via("DB0XX"), None);
}

#[test]
fn a_port_takes_others_only_if_it_may() {
    let closed = PortSettings { quality: 0, broadcast: true };
    let mut b = Bed::new(closed, &[("DB0AA", quality(200))]);
    b.hear("DB0BB", &[("DB0XX", "XXX", "DB0YY", 200)]);
    b.hear("DB0AA", &[("DB0ZZ", "ZZZ", "DB0YY", 200)]);
    assert!(b.r.knows(next_to("DB0AA")) && !b.r.knows(next_to("DB0BB")));
    assert_eq!((b.via("DB0XX"), b.via("DB0ZZ").is_some()), (None, true));
    assert!(b.receive("DB0BB", &to_me("DB0BB", 1, [1, 1, 0, 0], &[4])).is_empty());
    // nor does it take itself
    b.configure(OPEN, &[]);
    b.hear("DB0ME", &[]);
    assert_eq!(b.r.neighbours().count(), 0);
}

#[test]
fn ways_by_quality_age() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.hear("DB0AA", &[("DB0XX", "XXX", "DB0YY", 200)]);
    b.hear("DB0BB", &[]);
    let told = |out: &[Out]| {
        let of = |o: &Out| match o {
            Out::Broadcast { data, .. } => wire::parse_broadcast(data),
            _ => None,
        };
        let entries = out.iter().filter_map(of).flat_map(|(_, e)| e);
        entries.map(|e| e.call.to_string()).collect::<Vec<_>>()
    };
    let hour = 60 * MINUTE;
    assert_eq!(told(&b.wait(hour / 2)), ["DB0AA", "DB0BB", "DB0XX"]);
    b.wait(2 * hour);
    // no news of it: it is not told any more, then forgotten
    assert_eq!(told(&b.wait(hour)), ["DB0AA"]);
    assert!(b.via("DB0XX").is_some());
    b.wait(3 * hour);
    assert_eq!((b.via("DB0XX"), b.via("DB0BB")), (None, None));
    assert!(b.via("DB0AA").is_some() && !b.r.knows(next_to("DB0BB")));
}

#[test]
fn a_long_broadcast_goes_out_in_turn() {
    let mut b = Bed::new(OPEN, &[]);
    for i in 0..30 {
        let (c, hidden) = (format!("DB0X{i}"), if i == 7 { "#HID" } else { "ALI" });
        b.hear("DB0AA", &[(&c, hidden, "DB0YY", 200)]);
    }
    let out = b.wait(61_000);
    assert_eq!(out.len(), 1);
    let out = [out, b.wait(10_000)].concat();
    let counts: Vec<usize> = out
        .iter()
        .map(|o| match o {
            Out::Broadcast { port: PORT, data } if data.len() <= 238 => {
                wire::parse_broadcast(data).unwrap().1.len()
            }
            o => panic!("{o:?}"),
        })
        .collect();
    assert_eq!(counts, [11, 11, 8]);
}

/// (X)NET sets a link up on hearing a broadcast, and takes ways only over a link that is up: it
/// gets another one soon, but not each time its link comes up again.
#[test]
fn a_neighbour_that_comes_gets_a_broadcast() {
    let mut b = Bed::new(OPEN, &[]);
    let is_one = |o: &Out| matches!(o, Out::Broadcast { .. });
    let count = |out: Vec<Out>| out.iter().filter(|o| is_one(o)).count();
    assert_eq!(count(b.wait(61_000)), 1);
    b.up("DB0AA");
    assert_eq!(count(b.wait(9_000)), 0);
    assert_eq!(count(b.wait(2_000)), 1);
    b.r.down(b.now, next_to("DB0AA"));
    b.up("DB0AA");
    assert_eq!(count(b.wait(60_000)), 0);
}

#[test]
fn packets_are_passed_on() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200)), ("DB0BB", quality(200))]);
    let packet = |dest: &str, ttl| {
        let (src, dest) = (call("DB0XX"), call(dest));
        // a kind nobody knows, and data
        let p = Packet { src, dest, ttl, index: 1, id: 2, tx: 3, rx: 4, op: 0x1E, data: b"abc" };
        p.encode()
    };
    // the link is set up for it
    let out = b.receive("DB0AA", &packet("DB0BB", 9));
    assert_eq!(out, [Out::Open { to: next_to("DB0BB") }]);
    let data = packet("DB0BB", 8);
    assert_eq!(b.up("DB0BB"), [Out::Send { to: next_to("DB0BB"), data }]);
    // the lifetime is over; not where it comes from; no way
    assert!(b.receive("DB0AA", &packet("DB0BB", 1)).is_empty());
    assert!(b.receive("DB0AA", &packet("DB0BB", 0)).is_empty());
    assert!(b.receive("DB0BB", &packet("DB0BB", 9)).is_empty());
    assert!(b.receive("DB0AA", &packet("DB0ZZ", 9)).is_empty());
    // the way back to a node nobody has told of: where it came from
    assert_eq!(b.via("DB0XX"), None);
    assert_eq!(b.receive("DB0AA", &packet("DB0XX", 9)), []);
    let back = to_me("DB0BB", 0x1E, [0; 4], b"");
    let mut back = Packet::parse(&back).unwrap();
    back.dest = call("DB0XX");
    b.receive("DB0AA", &packet("DB0BB", 9));
    let out = b.receive("DB0BB", &back.encode());
    assert!(matches!(&out[..], [Out::Send { to, .. }] if *to == next_to("DB0AA")), "{out:?}");
}

#[test]
fn links_close_when_idle_and_fail() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200)), ("DB0BB", quality(100))]);
    b.hear("DB0BB", &[("DB0AA", "AAA", "DB0AA", 200)]);
    let link = LinkId(1);
    b.r.connect(b.now, link, call(USER), call("DB0AA"));
    assert_eq!(b.r.take(), [Out::Open { to: next_to("DB0AA") }]);
    // the neighbour does not answer: the packet takes the other way
    b.r.down(b.now, next_to("DB0AA"));
    assert_eq!(b.r.take(), [Out::Open { to: next_to("DB0BB") }]);
    assert_eq!(b.via("DB0AA").unwrap().0, "DB0BB");
    // that one neither: the connect has failed
    b.r.down(b.now, next_to("DB0BB"));
    let down = Input::Down { link, reason: Reason::LinkFailure };
    assert_eq!(b.r.take(), [Out::Circuit(down.clone())]);
    // the user may try again at once
    b.r.connect(b.now, link, call(USER), call("DB0AA"));
    assert_eq!(b.r.take(), [Out::Open { to: next_to("DB0AA") }]);
    assert_eq!(sent(&b.up("DB0AA")).len(), 1);
    b.r.waiting(b.now, next_to("DB0AA"), 0);
    // no answer at all: three connects, then the end
    let out = b.wait(4 * MINUTE);
    assert_eq!((sent(&out).len(), events(&out)), (2, vec![down]));
    assert_eq!(b.wait(15 * MINUTE), [Out::Close { to: next_to("DB0AA") }]);
    b.r.down(b.now, next_to("DB0AA"));
    // one the neighbour has set up is his to close
    b.up("DB0BB");
    assert_eq!(b.wait(30 * MINUTE).iter().filter(|o| matches!(o, Out::Close { .. })).count(), 0);
    // no way
    b.r.connect(b.now, link, call(USER), call("DB0ZZ"));
    b.r.connect(b.now, link, call(USER), call("DB0ME"));
    assert_eq!(events(&b.r.take()).len(), 2);
}

#[test]
fn we_begin_with_inp3() {
    let mut b = Bed::new(OPEN, &[("DB0AA", INP3), ("DB0BB", quality(200))]);
    assert_eq!(b.wait(1), [Out::Open { to: next_to("DB0AA") }]);
    b.hear("DB0BB", &[]);
    let out = b.up("DB0AA");
    let text = b"L3RTT:       5001          0          0          0 NME    LEVEL3_V2.1 PaxNet4048 \
                 $M60000 $N\r";
    let mut expected = hex("8884609a8a406098668aa8a840600200000000 05".replace(' ', "").as_str());
    expected[7..14].copy_from_slice(&hex("9866a4a8a84060"));
    expected.extend(text);
    assert_eq!(sent(&out), [expected.clone()]);
    // its own text goes back as it is, but for the TTL
    b.now += 100;
    let theirs = round_trip("DB0AA", "$M500 $N $X");
    let mut back = theirs.clone();
    back[14] = 1;
    assert_eq!(sent(&b.receive("DB0AA", &theirs)), [back]);
    // routes only once ours is back
    expected[14] = 1;
    let out = b.receive("DB0AA", &expected);
    assert_eq!(told(&out, "DB0AA"), ["DB0ME 1 1"]);
    let rips = wire::parse_rif(&sent(&out)[0]);
    assert_eq!(wire::alias_of(&rips[0].options), Some(Alias::new(b"NME")));
    // half the round trip
    let n = b.r.neighbours().find(|n| n.inp3).unwrap();
    assert_eq!((n.state, n.time, n.own, n.other), (LinkState::Up, Some(1), Some(1), Some(1)));
    // DB0BB is known by its quality, 17 s away: more than DB0AA wants to know
    b.wait(6_000);
    b.receive("DB0AA", &round_trip("DB0AA", "$M60000 $N"));
    let (time, mut b2) = (time_of(200), Vec::new());
    b2.extend(b.wait(6_000));
    b2.extend(b.receive("DB0AA", &round_trip("DB0AA", "$M59999 $N")));
    assert_eq!(told(&b2, "DB0AA").first(), None);
    assert!(b.r.peers[&next_to("DB0AA")].inp3.told[&call("DB0BB")].time == time + 1);
}

#[test]
fn a_neighbour_without_inp3_keeps_its_qualities() {
    let mut b = Bed::new(OPEN, &[("DB0AA", INP3)]);
    b.wait(1);
    b.up("DB0AA");
    assert_eq!(b.via("DB0AA").unwrap().0, "DB0AA");
    b.hear("DB0AA", &[("DB0XX", "XXX", "DB0YY", 200)]);
    assert!(b.via("DB0XX").is_some());
    let out = b.wait(20 * MINUTE);
    assert!(!out.iter().any(|o| matches!(o, Out::Close { .. })));
    // it comes up later, for example with another program
    let probe = sent(&out).pop().unwrap();
    b.receive("DB0AA", &probe);
    assert!(b.via("DB0XX").is_some());
    b.receive("DB0AA", &round_trip("DB0AA", "$N"));
    assert_eq!(b.via("DB0XX"), None);
    assert!(b.r.route(call("DB0AA")).unwrap().time.is_some());
    // a neighbour with INP3 that sends nothing back any more is set up anew
    b.wait(1);
    let out = b.wait(9 * MINUTE);
    assert!(out.contains(&Out::Close { to: next_to("DB0AA") }), "{out:?}");
    b.r.down(b.now, next_to("DB0AA"));
    assert_eq!(b.via("DB0AA"), None);
    assert_eq!(b.wait(11_000), [Out::Open { to: next_to("DB0AA") }]);
}

#[test]
fn routes_go_from_neighbour_to_neighbour() {
    let mut b = Bed::new(OPEN, &[("DB0AA", INP3), ("DB0BB", INP3)]);
    b.wait(1);
    b.speak("DB0AA");
    b.speak("DB0BB");
    b.wait(10_000);
    let release = |b: &mut Bed| {
        for n in ["DB0AA", "DB0BB"] {
            b.r.waiting(b.now, next_to(n), 0);
        }
    };
    release(&mut b);
    // an option nobody knows, and the alias
    let options = [4, 16, 1, 2, 5, 0, b'X', b'X', b'X'];
    b.receive("DB0AA", &rif(&[("DB0XX", 3, 500, &options)]));
    let out = b.wait(6_000);
    assert_eq!(told(&out, "DB0AA"), Vec::<String>::new());
    assert_eq!(told(&out, "DB0BB"), ["DB0XX 4 503"]);
    assert_eq!(wire::parse_rif(&sent(&out)[0])[0].options, options);
    assert_eq!(b.r.by_alias("xxx"), Some(call("DB0XX")));
    release(&mut b);
    // a little better is not worth it; worse is told soon, without the options
    b.receive("DB0AA", &rif(&[("DB0XX", 3, 450, &[])]));
    assert_eq!(b.wait(20_000), []);
    b.receive("DB0AA", &rif(&[("DB0XX", 3, 501, &[])]));
    let out = b.wait(1_000);
    assert_eq!(told(&out, "DB0BB"), ["DB0XX 4 504"]);
    assert_eq!(sent(&out)[0].len(), 12);
    release(&mut b);
    // the better way over the other neighbour: that one is told it is none, the first gets it
    let out = b.receive("DB0BB", &rif(&[("DB0XX", 1, 5, &[])]));
    let out = [out, b.wait(6_000)].concat();
    assert_eq!(told(&out, "DB0BB"), ["DB0XX 30 60000"]);
    assert_eq!(told(&out, "DB0AA"), ["DB0XX 2 8"]);
    release(&mut b);
    // lost at once, by a time, by the hops, by the end of the link
    let out = b.receive("DB0AA", &rif(&[("DB0XX", 30, 501, &[])]));
    assert_eq!(told(&out, "DB0BB"), Vec::<String>::new());
    b.r.down(b.now, next_to("DB0BB"));
    let out = b.r.take();
    let mut lost = told(&out, "DB0AA");
    lost.sort();
    assert_eq!(lost, ["DB0BB 30 60000", "DB0XX 30 60000"]);
    assert_eq!(b.via("DB0XX"), None);
}

#[test]
fn many_routes_wait_for_the_link() {
    let mut b = Bed::new(OPEN, &[("DB0AA", INP3), ("DB0BB", INP3)]);
    b.wait(1);
    b.speak("DB0AA");
    b.speak("DB0BB");
    let calls: Vec<String> = (0..600).map(|n| format!("DB{n}X")).collect();
    for c in calls.chunks(20) {
        let nodes: Vec<_> = c.iter().map(|c| (c.as_str(), 2, 100, &[][..])).collect();
        b.receive("DB0AA", &rif(&nodes));
    }
    let mut seen = BTreeSet::new();
    for _ in 0..60 {
        let out = b.wait(6_000);
        assert!(sent(&out).iter().all(|f| f.len() <= 256));
        assert!(sent(&out).len() <= 4);
        seen.extend(
            told(&out, "DB0BB").into_iter().filter(|t| t.starts_with("DB") && t.contains("X ")),
        );
        b.r.waiting(b.now, next_to("DB0BB"), 0);
        b.r.waiting(b.now, next_to("DB0AA"), 0);
        for o in b.r.take() {
            seen.extend(told(&[o], "DB0BB").into_iter().filter(|t| t.contains("X ")));
        }
    }
    assert_eq!(seen.len(), 600);
}

#[test]
fn an_incoming_circuit() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.up("DB0AA");
    let connect = wire::Connect { window: 4, user: call(USER) }.encode(call("DB0AA"));
    let creq = to_me("DB0AA", 1, [7, 9, 0, 0], &connect);
    let out = events(&b.receive("DB0AA", &creq));
    let Input::Incoming { link, port, my, peer, ref via } = out[0] else { panic!("{out:?}") };
    assert_eq!((port, my, peer), (Port::NETROM, call("DB0ME"), call(USER)));
    assert!(via.is_empty() && out.len() == 1);
    // repeated before the answer: nothing; after it: the same answer
    assert!(b.receive("DB0AA", &creq).is_empty());
    b.r.accept(b.now, link);
    let out = b.r.take();
    let cack = sent(&out)[0].clone();
    let p = Packet::parse(&cack).unwrap();
    assert_eq!((p.index, p.id, p.op, p.data, cack.len()), (7, 9, 2, &[4][..], 21));
    let (index, id) = (p.tx, p.rx);
    assert!(matches!(events(&out)[..], [Input::Room { frames: 5, .. }]));
    assert_eq!(sent(&b.receive("DB0AA", &creq)), [cack]);
    // two fragments; the acknowledgement comes with the answer
    b.receive("DB0AA", &to_me("DB0AA", 0x25, [index, id, 0, 0], b"ab"));
    b.r.set_room(b.now, link, 1);
    let out = b.receive("DB0AA", &to_me("DB0AA", 5, [index, id, 1, 0], b"cd"));
    let data = Input::Data { link, pid: PID_TEXT, data: b"abcd".to_vec() };
    assert_eq!(events(&out), [data]);
    // (half the window: at once)
    let ack = sent(&out).pop().unwrap();
    assert_eq!(ack[14..], [30, 7, 9, 0, 2, 6]);
    b.r.send(b.now, link, &[b'x'; 256]);
    let out = b.r.take();
    let parts: Vec<_> = sent(&out).iter().map(|s| (s.len(), s[17], s[18], s[19])).collect();
    assert_eq!(parts, [(148, 0, 2, 0x25), (148, 1, 2, 5)]);
    assert!(matches!(events(&out)[..], [Input::Room { frames: 4, .. }]));
    // unknown circuits get no answer
    for numbers in [[index, id ^ 1, 0, 0], [index ^ 1, id, 0, 0], [0; 4]] {
        for op in 2..=15 {
            assert!(b.receive("DB0AA", &to_me("DB0AA", op, numbers, b"x")).is_empty());
        }
    }
    let other = b.receive("DB0AA", &to_me("DB0XX", 3, [index, id, 0, 0], b""));
    assert!(other.is_empty());
    // the end, also when it is asked for twice
    let dreq = to_me("DB0AA", 3, [index, id, 0, 0], b"");
    let out = b.receive("DB0AA", &dreq);
    assert_eq!(sent(&out)[0][15..], [7, 9, 0, 0, 4]);
    assert_eq!(events(&out), [Input::Down { link, reason: Reason::Normal }]);
    let out = b.receive("DB0AA", &dreq);
    assert_eq!((sent(&out).len(), events(&out).len()), (1, 0));
    b.wait(4 * MINUTE);
    assert!(b.receive("DB0AA", &dreq).is_empty());
}

#[test]
fn a_refusal_has_a_window_too() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.up("DB0AA");
    for window in [0, 1, 200] {
        let connect = wire::Connect { window, user: call(USER) }.encode(call("DB0AA"));
        for refuse in [true, false] {
            let creq = to_me("DB0AA", 1, [window, u8::from(refuse), 0, 0], &connect);
            let out = events(&b.receive("DB0AA", &creq));
            let Input::Incoming { link, .. } = out[0] else { panic!() };
            if refuse {
                b.r.refuse(b.now, link);
            } else {
                b.r.disconnect(b.now, link, true);
            }
            let out = b.r.take();
            let p = sent(&out).pop().unwrap();
            assert_eq!(p[19], 0x82);
            assert!((1..=15).contains(&p[20]), "{p:?}");
            assert_eq!(events(&out).len(), usize::from(!refuse));
        }
    }
    // no user, no circuit
    assert!(b.receive("DB0AA", &to_me("DB0AA", 1, [1, 1, 0, 0], &[4, 0, 0])).is_empty());
    // too many: refused without asking
    for n in 0..=255 {
        let connect = wire::Connect { window: 3, user: call(USER) }.encode(call("DB0AA"));
        b.receive("DB0AA", &to_me("DB0AA", 1, [n, 77, 0, 0], &connect));
    }
    assert_eq!(b.r.circuits.links().len(), 200);
}

#[test]
fn a_connect_given_up_ends_at_the_other_node_too() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.up("DB0AA");
    b.r.connect(b.now, LinkId(1), call(USER), call("DB0AA"));
    let creq = sent(&b.r.take())[0].clone();
    assert_eq!(creq.len(), 35);
    b.r.disconnect(b.now, LinkId(1), true);
    assert_eq!(events(&b.r.take()), [Input::Down { link: LinkId(1), reason: Reason::Normal }]);
    let out = b.receive("DB0AA", &to_me("DB0AA", 2, [creq[15], creq[16], 5, 6], &[4]));
    assert_eq!(sent(&out)[0][15..], [5, 6, 0, 0, 3]);
    // a window that is none, and one that is missing
    for window in [&[0][..], &[99], &[]] {
        b.r.connect(b.now, LinkId(2), call(USER), call("DB0AA"));
        let creq = sent(&b.r.take()).pop().unwrap();
        let out = b.receive("DB0AA", &to_me("DB0AA", 2, [creq[15], creq[16], 5, 6], window));
        assert_eq!(events(&out)[0], Input::Up { link: LinkId(2) });
        b.r.disconnect(b.now, LinkId(2), false);
        b.receive("DB0AA", &to_me("DB0AA", 4, [creq[15], creq[16], 0, 0], &[]));
        assert_eq!(b.r.circuits.links().len(), 0);
    }
}

#[test]
fn a_partner_that_holds_on() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.up("DB0AA");
    let link = LinkId(1);
    b.r.connect(b.now, link, call(USER), call("DB0AA"));
    let c = sent(&b.r.take())[0].clone();
    let packet = |op, rx| to_me("DB0AA", op, [c[15], c[16], 0, rx], &[]);
    b.receive("DB0AA", &to_me("DB0AA", 2, [c[15], c[16], 5, 6], &[2]));
    b.receive("DB0AA", &packet(0x86, 0));
    b.r.send(b.now, link, b"one");
    b.r.send(b.now, link, b"two");
    assert!(sent(&b.r.take()).is_empty());
    // one packet asks again; the answer says no, later yes
    assert!(sent(&b.wait(179_000)).is_empty());
    assert_eq!(sent(&b.wait(2_000)).len(), 1);
    assert!(sent(&b.receive("DB0AA", &packet(0x86, 0))).is_empty());
    let out = b.receive("DB0AA", &packet(6, 1));
    assert_eq!(sent(&out)[0][17..], *b"\x01\x00\x05two");
    // the packet is missing at the other side: sent again; a wrong number says nothing
    assert_eq!(sent(&b.receive("DB0AA", &packet(0x46, 1))).len(), 1);
    assert!(b.receive("DB0AA", &packet(0x46, 9)).is_empty());
    // never acknowledged
    let out = b.wait(20 * MINUTE);
    assert_eq!(events(&out), [Input::Down { link, reason: Reason::LinkFailure }]);
    assert_eq!(sent(&out).pop().unwrap()[19], 3);
}

#[test]
fn settings_change_and_go() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200)), ("DB0BB", INP3)]);
    b.wait(1);
    b.up("DB0AA");
    b.speak("DB0BB");
    b.r.connect(b.now, LinkId(1), call(USER), call("DB0AA"));
    b.r.take();
    // another quality; INP3 off: the link stays
    b.configure(OPEN, &[("DB0AA", quality(100)), ("DB0BB", quality(90))]);
    assert_eq!(b.r.take(), []);
    assert_eq!((b.via("DB0AA").unwrap().1, b.via("DB0BB").unwrap().1), (100, 90));
    // and on again: we begin
    b.configure(OPEN, &[("DB0AA", quality(100)), ("DB0BB", INP3)]);
    assert_eq!(sent(&b.r.take()).len(), 1);
    b.configure(OPEN, &[("DB0AA", quality(100))]);
    assert_eq!(b.r.take(), [Out::Close { to: next_to("DB0BB") }]);
    assert_eq!(b.via("DB0BB"), None);
    b.r.configure(b.now, None, BTreeMap::new(), BTreeMap::new());
    let out = b.r.take();
    assert_eq!(events(&out).len(), 1);
    assert!(out.contains(&Out::Close { to: next_to("DB0AA") }));
    assert_eq!((b.r.poll(b.now), b.r.nodes().count()), (None, 0));
    // off: nothing happens, but a connect gets its answer
    b.up("DB0AA");
    assert!(b.receive("DB0AA", &round_trip("DB0AA", "$N")).is_empty());
    b.r.connect(b.now, LinkId(2), call(USER), call("DB0AA"));
    assert_eq!(events(&b.r.take()).len(), 1);
}

#[test]
fn anything_may_come() {
    let mut rnd = Random(0x1234_5678_9ABC_DEF1);
    let names = ["DB0AA", "DB0BB", "DB0CC", "DB0DD", "DB0XX", "DB0ME"];
    let mut b = Bed::new(OPEN, &[("DB0AA", INP3), ("DB0BB", quality(200)), ("DB0CC", INP3)]);
    let nodes = hex(BROADCAST)[16..].to_vec();
    let link = |r: &NetRom, n: usize| {
        let all: Vec<LinkId> = r.circuits.links();
        all.get(n % all.len().max(1)).copied().unwrap_or(LinkId(n as u64))
    };
    let mut active = 0;
    for round in 0..20_000u64 {
        let name = names[rnd.below(names.len())];
        let from = next_to(name);
        let mut data = match rnd.below(8) {
            0 => (0..rnd.below(300)).map(|_| rnd.below(256) as u8).collect(),
            1 => nodes.clone(),
            2 => round_trip(name, "$M900 $N"),
            3 => {
                let c = format!("DL{}", rnd.below(3000));
                rif(&[(&c, rnd.below(33) as u8, rnd.below(65536) as u16, &[4, 0, 65, 66])])
            }
            4 => {
                let connect = wire::Connect { window: 3, user: call(USER) }.encode(call(name));
                to_me(name, 1, [rnd.below(9) as u8, 1, 0, 0], &connect)
            }
            _ => {
                let numbers = [rnd.below(12) as u8, rnd.below(30) as u8, rnd.below(5) as u8, 0];
                let op = [2, 3, 4, 5, 6, 0x25, 0x45, 0x86, 0x82, 0][rnd.below(10)];
                to_me(name, op, numbers, &nodes[..rnd.below(237)])
            }
        };
        if rnd.below(3) == 0 && !data.is_empty() {
            let i = rnd.below(data.len());
            data[i] = rnd.below(256) as u8;
        }
        let now = b.now;
        match rnd.below(16) {
            0 => b.r.down(now, from),
            1 => b.r.up(now, from),
            2 => b.r.restarted(now, from),
            3 => b.r.broadcast(now, from, &data),
            4 => b.r.waiting(now, from, rnd.below(20)),
            5 => b.r.connect(now, LinkId(round), call(USER), call(names[rnd.below(6)])),
            6 => b.r.accept(now, link(&b.r, rnd.below(300))),
            7 => b.r.set_room(now, link(&b.r, rnd.below(300)), rnd.below(3)),
            8 => b.r.send(now, link(&b.r, rnd.below(300)), &data[..data.len().min(256)]),
            9 => b.r.disconnect(now, link(&b.r, rnd.below(300)), rnd.below(2) == 0),
            10 => {
                b.now += rnd.below(100_000) as u64;
                b.r.poll(b.now);
            }
            11 => {
                b.r.record(now, 1, call(names[rnd.below(6)]));
            }
            _ => b.r.received(now, from, &data),
        }
        for o in b.r.take() {
            match o {
                Out::Send { to, data } => {
                    assert!((7..=MAX_INFO).contains(&data.len()));
                    // texts mostly come back, so that INP3 is at work
                    if data.get(20..).is_some_and(|d| d.starts_with(b"L3RTT:")) && rnd.below(4) > 0
                    {
                        b.r.received(b.now, to, &data);
                        active += usize::from(b.r.table.time(to).is_some());
                    }
                }
                Out::Broadcast { data, .. } => assert!((7..=238).contains(&data.len())),
                _ => {}
            }
        }
    }
    let r = &b.r;
    assert!(active > 100, "{active}");
    assert!(
        r.table.calls().count() <= MAX_NODES && r.trails.len() <= MAX_TRAILS && r.peers.len() < 9
    );
    assert!(r.peers.values().all(|p| p.out.len() <= MAX_QUEUE && p.inp3.told.len() <= MAX_NODES));
    assert!(r.nodes().count() > 0 && r.neighbours().count() > 0);
}

#[test]
fn a_flood_of_nodes_is_bounded() {
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(255))]);
    for n in 0..MAX_NODES + 200 {
        b.hear("DB0AA", &[(&format!("D{n}"), "X", "DB0YY", 100)]);
    }
    assert_eq!(b.r.table.calls().count(), MAX_NODES);
    // a nearer node still finds room
    b.hear("DB0AA", &[("DB0NEW", "NEW", "DB0YY", 220)]);
    assert!(b.via("DB0NEW").is_some() && b.via("DB0AA").is_some());
    assert_eq!(b.r.table.calls().count(), MAX_NODES);
    for n in 0..200 {
        b.hear(&format!("DL{n}"), &[]);
    }
    assert_eq!(b.r.neighbours().count(), 1 + MAX_LEARNED);
}

// ---------------------------------------------------------------------------------------------
// Several routers

/// How long a frame takes over a link.
const LATENCY: u64 = 50;

#[derive(Debug)]
enum Event {
    Frame { from: usize, to: usize, data: Vec<u8>, epoch: u64 },
    Acked { from: usize, to: usize, epoch: u64 },
    Up { a: usize, b: usize },
    Failed { a: usize, b: usize },
}

type Loss = Box<dyn FnMut(usize, usize, &[u8]) -> bool>;

/// Routers and the links between them.
struct Net {
    now: u64,
    names: Vec<String>,
    routers: Vec<NetRom>,
    polls: Vec<Option<u64>>,
    /// Links that work, and those that are up with the number of their set-up.
    works: BTreeSet<(usize, usize)>,
    up: BTreeMap<(usize, usize), u64>,
    epoch: u64,
    waiting: BTreeMap<(usize, usize), usize>,
    queue: BTreeMap<(u64, u64), Event>,
    count: u64,
    lose: Loss,
    /// RIF frames that went over links.
    rifs: usize,
    seen: Vec<Vec<Input>>,
    recorded: Vec<Out>,
}

fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

impl Net {
    fn new(nodes: usize, links: &[(usize, usize)], peer: PeerConfig) -> Net {
        let names: Vec<String> = (0..nodes).map(|n| format!("DB0R{n}")).collect();
        let mut net = Net {
            now: 1_000,
            routers: (0..nodes).map(|_| NetRom::default()).collect(),
            polls: vec![Some(0); nodes],
            works: links.iter().map(|&(a, b)| pair(a, b)).collect(),
            up: BTreeMap::new(),
            epoch: 0,
            waiting: BTreeMap::new(),
            queue: BTreeMap::new(),
            count: 0,
            lose: Box::new(|_, _, _| false),
            rifs: 0,
            seen: vec![Vec::new(); nodes],
            recorded: Vec::new(),
            names,
        };
        for n in 0..nodes {
            let near = links.iter().filter_map(|&(a, b)| match n {
                _ if n == a => Some(b),
                _ if n == b => Some(a),
                _ => None,
            });
            let peers = near.map(|m| (next_to(&net.names[m]), peer)).collect();
            let port = PortSettings { quality: 0, broadcast: true };
            let s = settings(&net.names[n]);
            net.routers[n].configure(net.now, Some(s), [(PORT, port)].into(), peers);
        }
        net
    }

    fn put(&mut self, after: u64, e: Event) {
        self.count += 1;
        self.queue.insert((self.now + after, self.count), e);
    }

    fn index(&self, n: Neighbour) -> usize {
        self.names.iter().position(|s| call(s) == n.call).unwrap()
    }

    fn near(&self, n: usize) -> Neighbour {
        next_to(&self.names[n])
    }

    /// Something has happened to a router: does what it asks for, and polls it next.
    fn collect(&mut self, n: usize) {
        self.polls[n] = Some(self.now);
        for o in self.routers[n].take() {
            match o {
                Out::Send { to, data } => {
                    let to = self.index(to);
                    assert!(data.len() <= MAX_INFO);
                    if let Some(&epoch) = self.up.get(&pair(n, to)) {
                        *self.waiting.entry((n, to)).or_default() += 1;
                        self.put(LATENCY, Event::Frame { from: n, to, data, epoch });
                    }
                }
                Out::Open { to } => {
                    let b = self.index(to);
                    if self.works.contains(&pair(n, b)) {
                        self.put(2 * LATENCY, Event::Up { a: n, b });
                    } else {
                        self.put(5_000, Event::Failed { a: n, b });
                    }
                }
                Out::Close { to } => {
                    let to = self.index(to);
                    self.end(n, to);
                }
                Out::Broadcast { data, .. } => {
                    for m in 0..self.names.len() {
                        if self.works.contains(&pair(n, m)) {
                            let from = self.near(n);
                            self.routers[m].broadcast(self.now, from, &data);
                            self.collect(m);
                        }
                    }
                }
                Out::Circuit(i) => self.seen[n].push(i),
                o => self.recorded.push(o),
            }
        }
    }

    /// The link is up no more, whatever was on it.
    fn end(&mut self, a: usize, b: usize) {
        if self.up.remove(&pair(a, b)).is_some() {
            self.waiting.remove(&(a, b));
            self.waiting.remove(&(b, a));
            for (x, y) in [(a, b), (b, a)] {
                let near = self.near(y);
                self.routers[x].down(self.now, near);
                self.collect(x);
            }
        }
    }

    fn cut(&mut self, a: usize, b: usize) {
        self.works.remove(&pair(a, b));
        self.end(a, b);
    }

    fn mend(&mut self, a: usize, b: usize) {
        self.works.insert(pair(a, b));
    }

    fn event(&mut self, e: Event) {
        match e {
            Event::Frame { from, to, data, epoch } => {
                if self.up.get(&pair(from, to)) != Some(&epoch) {
                    return;
                }
                self.put(LATENCY, Event::Acked { from, to, epoch });
                self.rifs += usize::from(data[0] == wire::ROUTES);
                if !(self.lose)(from, to, &data) {
                    let near = self.near(from);
                    self.routers[to].received(self.now, near, &data);
                    self.collect(to);
                }
            }
            Event::Acked { from, to, epoch } => {
                if self.up.get(&pair(from, to)) == Some(&epoch) {
                    let left = self.waiting.entry((from, to)).or_default();
                    *left = left.saturating_sub(1);
                    let left = *left;
                    let near = self.near(to);
                    self.routers[from].waiting(self.now, near, left);
                    self.collect(from);
                }
            }
            Event::Up { a, b } if self.works.contains(&pair(a, b)) => {
                if !self.up.contains_key(&pair(a, b)) {
                    self.epoch += 1;
                    self.up.insert(pair(a, b), self.epoch);
                    for (x, y) in [(b, a), (a, b)] {
                        let near = self.near(y);
                        self.routers[x].up(self.now, near);
                        self.collect(x);
                    }
                }
            }
            Event::Up { a, b } | Event::Failed { a, b } => {
                if !self.up.contains_key(&pair(a, b)) {
                    let near = self.near(b);
                    self.routers[a].down(self.now, near);
                    self.collect(a);
                }
            }
        }
    }

    fn run(&mut self, ms: u64) {
        let until = self.now + ms;
        loop {
            let due = self.polls.iter().flatten().min().copied().unwrap_or(u64::MAX);
            let event = self.queue.first_key_value().map_or(u64::MAX, |(k, _)| k.0);
            let t = due.min(event).max(self.now);
            if t > until {
                break;
            }
            self.now = t;
            if event <= t {
                let (_, e) = self.queue.pop_first().unwrap();
                self.event(e);
                continue;
            }
            let n = self.polls.iter().position(|p| p.is_some_and(|p| p <= t)).unwrap();
            self.polls[n] = self.routers[n].poll(t);
            let next = self.polls[n];
            self.collect(n);
            // (a call without anything new makes no work)
            self.polls[n] = next;
        }
        self.now = until;
    }

    fn reaches(&self, a: usize, b: usize) -> bool {
        self.routers[a].nodes().any(|n| n.call == call(&self.names[b]))
    }

    /// The nodes a packet from `a` to `b` passes; None: it goes round, or nowhere.
    fn walk(&self, a: usize, b: usize) -> Option<usize> {
        let (mut at, mut steps) = (a, 0);
        while at != b {
            let r = self.routers[at].route(call(&self.names[b]))?;
            at = self.index(r.neighbour);
            steps += 1;
            if steps > self.names.len() {
                return None;
            }
        }
        Some(steps)
    }

    fn connect(&mut self, a: usize, b: usize) -> LinkId {
        let link = LinkId(self.count + 1000);
        self.count += 1;
        let to = call(&self.names[b]);
        self.routers[a].connect(self.now, link, call(USER), to);
        self.collect(a);
        link
    }

    fn incoming(&self, n: usize) -> Option<LinkId> {
        self.seen[n].iter().rev().find_map(|i| match i {
            Input::Incoming { link, .. } => Some(*link),
            _ => None,
        })
    }

    /// A circuit from `a` to `b` that is up.
    fn circuit(&mut self, a: usize, b: usize) -> (LinkId, LinkId) {
        let near = self.connect(a, b);
        self.run(5_000);
        let far = self.incoming(b).expect("the connect has not arrived");
        self.routers[b].accept(self.now, far);
        self.collect(b);
        self.run(5_000);
        assert!(self.seen[a].contains(&Input::Up { link: near }));
        (near, far)
    }

    fn room(&self, n: usize, link: LinkId) -> usize {
        let room = self.seen[n].iter().rev().find_map(|i| match i {
            Input::Room { link: l, frames, .. } if *l == link => Some(*frames),
            _ => None,
        });
        room.unwrap_or(0)
    }

    fn data(&self, n: usize, link: LinkId) -> Vec<u8> {
        let data = self.seen[n].iter().filter_map(|i| match i {
            Input::Data { link: l, data, .. } if *l == link => Some(&data[..]),
            _ => None,
        });
        data.flatten().copied().collect()
    }

    fn downs(&self, n: usize, link: LinkId) -> Vec<Reason> {
        let down = |i: &Input| match i {
            Input::Down { link: l, reason } if *l == link => Some(*reason),
            _ => None,
        };
        self.seen[n].iter().filter_map(down).collect()
    }

    /// Sends the texts both ways as the room allows; the time it took.
    fn exchange(&mut self, ends: [(usize, LinkId); 2], texts: [&[u8]; 2], size: usize) -> u64 {
        let start = self.now;
        let mut left = texts;
        let had = [self.data(ends[1].0, ends[1].1).len(), self.data(ends[0].0, ends[0].1).len()];
        while self.now < start + 60 * MINUTE {
            for ((n, link), left) in ends.into_iter().zip(&mut left) {
                while self.room(n, link) > 0 && !left.is_empty() {
                    let (now, rest) = left.split_at(left.len().min(size));
                    *left = rest;
                    self.routers[n].send(self.now, link, now);
                    self.collect(n);
                }
            }
            self.run(200);
            let got = [ends[1], ends[0]].map(|(n, l)| self.data(n, l).len());
            if (0..2).all(|i| got[i] >= had[i] + texts[i].len()) {
                break;
            }
        }
        for (i, (n, link)) in [ends[1], ends[0]].into_iter().enumerate() {
            let data = self.data(n, link);
            assert!(data[had[i]..] == *texts[i], "{} of {}", data.len() - had[i], texts[i].len());
        }
        self.now - start
    }
}

fn text(len: usize, seed: u64) -> Vec<u8> {
    let mut rnd = Random(seed);
    (0..len).map(|_| rnd.below(256) as u8).collect()
}

/// Three nodes in a row that know each other by broadcasts.
fn row() -> Net {
    let mut net = Net::new(3, &[(0, 1), (1, 2)], quality(200));
    net.run(3 * 60 * MINUTE);
    assert!(net.reaches(0, 2) && net.reaches(2, 0));
    net
}

#[test]
fn a_circuit_through_a_node_between() {
    let mut net = row();
    let (near, far) = net.circuit(0, 2);
    let ends = [(0, near), (2, far)];
    net.exchange(ends, [b"hello", b"PaxNet =>"], 256);
    let (a, b) = (text(30_000, 7), text(21_111, 9));
    let took = net.exchange(ends, [&a, &b], 256);
    assert!(took < 60_000, "{took}");
    // the end, with everything that was said before it
    net.routers[0].send(net.now, near, b"bye");
    net.routers[0].disconnect(net.now, near, true);
    net.collect(0);
    net.run(10_000);
    assert!(net.data(2, far).ends_with(b"bye"));
    assert_eq!(net.downs(0, near), [Reason::Normal]);
    assert_eq!(net.downs(2, far), [Reason::Normal]);
    assert_eq!(net.routers.iter().map(|r| r.circuits.links().len()).sum::<usize>(), 0);
}

#[test]
fn small_windows_and_a_slow_reader() {
    for window in [1, 2, 15] {
        let mut net = row();
        net.routers[2].circuits.window = window;
        let (near, far) = net.circuit(0, 2);
        let ends = [(0, near), (2, far)];
        net.exchange(ends, [&text(5_000, 3), &text(4_000, 4)], 199);
        // the reader stops: the sender is held, nothing is lost
        net.routers[2].set_room(net.now, far, 0);
        net.collect(2);
        let (long, had) = (text(9_000, 5), net.data(2, far).len());
        let mut left = &long[..];
        for _ in 0..200 {
            while net.room(0, near) > 0 && !left.is_empty() {
                let (now, rest) = left.split_at(left.len().min(256));
                left = rest;
                net.routers[0].send(net.now, near, now);
                net.collect(0);
            }
            net.run(1_000);
        }
        assert!(!left.is_empty() && net.room(0, near) == 0);
        assert_eq!(net.data(2, far).len(), had);
        net.routers[2].set_room(net.now, far, 8);
        net.collect(2);
        while !left.is_empty() || net.data(2, far).len() < had + long.len() {
            net.run(100);
            while net.room(0, near) > 0 && !left.is_empty() {
                let (now, rest) = left.split_at(left.len().min(256));
                left = rest;
                net.routers[0].send(net.now, near, now);
                net.collect(0);
            }
        }
        assert!(net.data(2, far)[had..] == long);
    }
}

#[test]
fn lost_packets_come_again() {
    for seed in 1..=6 {
        let mut net = row();
        let (near, far) = net.circuit(0, 2);
        let mut rnd = Random(seed * 0x9E37_79B9);
        net.lose = Box::new(move |_, _, _| rnd.below(100) < 8);
        let (a, b) = (text(8_000, seed), text(6_000, seed + 50));
        net.exchange([(0, near), (2, far)], [&a, &b], 256);
        assert!(net.downs(0, near).is_empty());
    }
}

#[test]
fn a_connect_and_an_end_with_losses() {
    let mut net = row();
    // the first of each kind is lost
    let mut seen = BTreeSet::new();
    net.lose = Box::new(move |_, _, data| seen.insert(data[19] & 0x0F));
    let near = net.connect(0, 2);
    net.run(70_000);
    let far = net.incoming(2).unwrap();
    net.routers[2].accept(net.now, far);
    net.collect(2);
    net.run(200_000);
    assert!(net.seen[0].contains(&Input::Up { link: near }));
    assert_eq!(net.seen[2].iter().filter(|i| matches!(i, Input::Incoming { .. })).count(), 1);
    net.exchange([(0, near), (2, far)], [b"one", b"two"], 256);
    net.routers[0].disconnect(net.now, near, false);
    net.collect(0);
    net.run(400_000);
    assert_eq!((net.downs(0, near).len(), net.downs(2, far).len()), (1, 1));
}

#[test]
fn both_end_at_once() {
    let mut net = row();
    let (near, far) = net.circuit(0, 2);
    net.routers[0].disconnect(net.now, near, true);
    net.routers[2].disconnect(net.now, far, true);
    net.collect(0);
    net.collect(2);
    net.run(MINUTE);
    assert_eq!(
        (net.downs(0, near), net.downs(2, far)),
        (vec![Reason::Normal], vec![Reason::Normal])
    );
}

#[test]
fn refused_and_never_answered() {
    let mut net = row();
    let near = net.connect(0, 2);
    net.run(1_000);
    let far = net.incoming(2).unwrap();
    net.routers[2].refuse(net.now, far);
    net.collect(2);
    net.run(1_000);
    assert_eq!(net.downs(0, near), [Reason::Busy]);
    assert!(net.downs(2, far).is_empty());
    // the far link takes nothing any more, which the first node cannot know
    net.lose = Box::new(|_, to, _| to == 2);
    let near = net.connect(0, 2);
    net.run(MINUTE);
    assert!(net.downs(0, near).is_empty());
    net.run(3 * MINUTE);
    assert_eq!(net.downs(0, near), [Reason::LinkFailure]);
}

#[test]
fn a_circuit_lasts_while_a_link_is_down() {
    let mut net = row();
    let (near, far) = net.circuit(0, 2);
    let ends = [(0, near), (2, far)];
    net.exchange(ends, [&text(1_000, 1), b""], 256);
    net.cut(1, 2);
    net.routers[0].send(net.now, near, b"are you there");
    net.collect(0);
    net.run(20_000);
    net.mend(1, 2);
    net.run(5 * MINUTE);
    assert!(net.data(2, far).ends_with(b"are you there"));
    // with a detour nothing is lost
    let mut net = Net::new(4, &[(0, 1), (1, 3), (0, 2), (2, 3)], INP3);
    net.run(MINUTE);
    let (near, far) = net.circuit(0, 3);
    let ends = [(0, near), (3, far)];
    for n in 0..6 {
        let (a, b) = if n % 2 == 0 { (1, 3) } else { (2, 3) };
        net.cut(a, b);
        net.exchange(ends, [&[n; 200], &text(3_000, 77 + u64::from(n))], 256);
        net.mend(a, b);
        net.run(4 * MINUTE);
    }
    assert_eq!(net.data(3, far).len(), 1_200);
}

#[test]
fn a_way_is_recorded() {
    let mut net = row();
    assert!(net.routers[0].record(net.now, 42, call("DB0R2")));
    net.collect(0);
    net.run(1_000);
    let chain = Some("DB0R0 DB0R1 DB0R2* DB0R1".into());
    assert_eq!(net.recorded, [Out::Route { number: 42, chain }]);
    let mut b = Bed::new(OPEN, &[("DB0AA", quality(200))]);
    b.up("DB0AA");
    assert!(b.r.record(b.now, 42, call("DB0AA")));
    let mut p = sent(&b.r.take())[0].clone();
    assert_eq!((p[14], p[15], p[16], p[19], p.len()), (59, 0, 1, 0, 28));
    // DB0AA turns it round, over a node that does not take part
    let (src, dest) = (p[..7].to_vec(), p[7..14].to_vec());
    p[..7].copy_from_slice(&dest);
    p[7..14].copy_from_slice(&src);
    p[14] = 57;
    wire::put_hop(&mut p, Hop { call: call("DB0AA"), ttl: 58, turned: true });
    let out = b.receive("DB0AA", &p);
    assert_eq!(out, [Out::Route { number: 42, chain: Some("DB0ME ? DB0AA*".into()) }]);
    // once only; and no answer at all
    assert!(b.receive("DB0AA", &p).is_empty());
    assert!(b.r.record(b.now, 43, call("DB0AA")));
    assert!(b.wait(61_000).contains(&Out::Route { number: 43, chain: None }));
    // for another node: to it, or back where the way ends
    let request = |dest: &str| {
        let mut data = Vec::new();
        wire::put_hop(&mut data, Hop { call: call("DB0XX"), ttl: 21, turned: false });
        let (src, dest) = (call("DB0XX"), call(dest));
        Packet { src, dest, ttl: 20, index: 0, id: 1, tx: 1, rx: 0, op: 0, data: &data }.encode()
    };
    for dest in ["DB0ME", "DB0ZZ"] {
        let out = sent(&b.receive("DB0AA", &request(dest)));
        let p = Packet::parse(&out[0]).unwrap();
        assert_eq!((p.src, p.dest, p.ttl), (call(dest), call("DB0XX"), 19));
        let me = Hop { call: call("DB0ME"), ttl: 20, turned: true };
        assert_eq!(wire::parse_hops(p.data).unwrap()[1], me);
    }
}

#[test]
fn inp3_between_routers() {
    // a ring of five with a tail
    let links = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (2, 5)];
    let mut net = Net::new(6, &links, INP3);
    net.run(MINUTE);
    let all = |net: &Net| (0..6).all(|a| (0..6).all(|b| a == b || net.walk(a, b).is_some()));
    assert!(all(&net));
    assert_eq!((net.walk(0, 2), net.walk(0, 3), net.walk(0, 5)), (Some(2), Some(2), Some(3)));
    assert_eq!(net.routers[0].by_alias("NR5"), Some(call("DB0R5")));
    // nothing changes: nothing is said
    let quiet = net.rifs;
    net.run(30 * MINUTE);
    assert_eq!(net.rifs, quiet);
    // the ring opens: the long way round
    net.cut(0, 1);
    net.run(MINUTE);
    assert!(all(&net));
    assert_eq!((net.walk(0, 1), net.walk(0, 5)), (Some(4), Some(4)));
    // the tail goes: soon nobody reaches it, and nobody tells of it for ever
    net.cut(2, 5);
    net.run(MINUTE);
    assert!((0..5).all(|n| !net.reaches(n, 5)));
    let quiet = net.rifs;
    net.run(10 * MINUTE);
    assert_eq!(net.rifs, quiet);
    // and comes back
    net.mend(2, 5);
    net.mend(0, 1);
    net.run(10 * MINUTE);
    assert!(all(&net));
    assert_eq!(net.walk(0, 5), Some(3));
}

#[test]
fn a_node_that_vanishes_from_a_mesh() {
    // everybody knows several ways, all of them over others
    let mut links = Vec::new();
    for a in 0..7 {
        for b in a + 1..7 {
            if (a + b) % 3 != 0 {
                links.push((a, b));
            }
        }
    }
    links.push((0, 7));
    links.push((3, 7));
    let mut net = Net::new(8, &links, INP3);
    net.run(MINUTE);
    assert!((0..7).all(|n| net.walk(n, 7).is_some()));
    let before = net.rifs;
    net.cut(0, 7);
    net.cut(3, 7);
    net.run(4 * MINUTE);
    assert!((0..7).all(|n| !net.reaches(n, 7)), "it haunts the net");
    assert!(net.rifs - before < 4_000, "{}", net.rifs - before);
}

#[test]
fn links_that_come_and_go() {
    let links = [(0, 1), (1, 2), (2, 3), (3, 0), (1, 3), (3, 4), (4, 5), (5, 2)];
    let mut net = Net::new(6, &links, INP3);
    let mut rnd = Random(0xABCD_EF01);
    for _ in 0..40 {
        let (a, b) = links[rnd.below(links.len())];
        if net.works.contains(&pair(a, b)) {
            net.cut(a, b);
        } else {
            net.mend(a, b);
        }
        net.run(rnd.below(60_000) as u64);
    }
    // what is connected is reached without circles, the rest is not
    net.cut(3, 4);
    net.cut(5, 2);
    for &(a, b) in &links[..5] {
        net.mend(a, b);
    }
    net.mend(4, 5);
    net.run(15 * MINUTE);
    for a in 0..6 {
        for b in (0..6).filter(|&b| b != a) {
            let together = (a < 4) == (b < 4);
            assert_eq!(net.reaches(a, b), together, "{a} {b}");
            assert_eq!(net.walk(a, b).is_some(), together, "{a} {b}");
        }
    }
}

#[test]
fn qualities_and_times_in_one_net() {
    // 0 and 1 speak INP3, the others broadcast, in a circle
    let mut net = Net::new(4, &[(0, 1), (1, 2), (2, 3), (3, 0)], quality(200));
    for (n, m) in [(0, 1), (1, 0)] {
        let others = [(0, 3), (1, 2)].into_iter().filter(|p| p.0 == n).map(|p| p.1);
        let mut peers: BTreeMap<_, _> = others.map(|o| (net.near(o), quality(200))).collect();
        peers.insert(net.near(m), INP3);
        let port = PortSettings { quality: 0, broadcast: true };
        let s = settings(&net.names[n]);
        net.routers[n].configure(net.now, Some(s), [(PORT, port)].into(), peers);
    }
    net.run(5 * 60 * MINUTE);
    for a in 0..4 {
        for b in (0..4).filter(|&b| b != a) {
            assert!(net.walk(a, b).is_some(), "{a} {b}");
        }
    }
    // the node behind both kinds of ways goes: no way to it goes round in a circle
    net.cut(1, 2);
    net.cut(2, 3);
    net.run(40 * 60 * MINUTE);
    for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (3, 1), (3, 2)] {
        assert!(!net.reaches(a, b) || net.walk(a, b).is_some(), "{a} {b}");
    }
    assert!(net.walk(1, 3).is_some() && net.walk(3, 1).is_some());
}
