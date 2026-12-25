//! FlexNet's header compression on the links between two nodes: the bytes on the air, who uses
//! it and who does not, loss, restarts and wrong numbers.

use ax25::{
    Callsign, Control, Digi, Engine, Event, EventKind, Frame, FrameKind, PID_TEXT, Params, Reason,
    State, Supervisory, Unnumbered,
};

const NODE_A: &str = "DB0AAA";
const NODE_B: &str = "DB0BBB";
const CALLER: &str = "DG1FAZ-1";
const FAR: &str = "DL1XYZ";

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

/// The digipeaters "A* B* C": each with a star has repeated.
fn via(s: &str) -> Vec<Digi> {
    s.split_whitespace()
        .map(|w| Digi { call: call(w.trim_end_matches('*')), repeated: w.ends_with('*') })
        .collect()
}

fn node(name: &str) -> Engine {
    let mut e = Engine::new();
    e.set_params(Params { max_frame: 4, irtt: 500, t2: 100, ..Params::default() });
    e.set_node_calls(&[call(name)]);
    e.set_monitoring(true);
    e
}

/// A node that compresses towards `to`.
fn compressing(name: &str, to: &str) -> Engine {
    let mut e = node(name);
    e.set_compression(&[call(to)]);
    e
}

fn sent(e: &mut Engine) -> Vec<Vec<u8>> {
    e.process();
    e.take_outbox()
}

fn is_short(f: &[u8]) -> bool {
    f[1] & 1 != 0
}

fn frame(src: &str, dest: &str, path: &str, control: impl Into<Control>, info: &[u8]) -> Frame {
    Frame {
        src: call(src),
        dest: call(dest),
        via: via(path),
        control: control.into(),
        info: info.to_vec(),
        cmd: true,
        pf: true,
        v2: true,
        ..Frame::default()
    }
}

/// Two nodes with a link between them for a caller of `a`.
struct Pair {
    a: Engine,
    b: Engine,
    /// The link at `a` and at `b` (0: none yet).
    ha: u32,
    hb: u32,
    air: Vec<(u64, bool, Vec<u8>)>,
    now: u64,
    /// Percent of the frames lost, and doubled.
    loss: u64,
    twice: u64,
    /// The way loses short headers.
    no_short: bool,
    rng: u64,
    /// Frames sent: from `a`, bytes.
    log: Vec<(bool, Vec<u8>)>,
    events: Vec<(bool, Event)>,
    received: [Vec<u8>; 2],
}

/// The path of the far half at `a`: the caller's own node, `a`, `b`, a digipeater behind it.
const PATH: &str = "DB0ENT* DB0AAA* DB0BBB DB0ZZZ";

impl Pair {
    fn new(a: Engine, b: Engine) -> Pair {
        Pair {
            a,
            b,
            ha: 0,
            hb: 0,
            air: Vec::new(),
            now: 0,
            loss: 0,
            twice: 0,
            no_short: false,
            rng: 4711,
            log: Vec::new(),
            events: Vec::new(),
            received: [Vec::new(), Vec::new()],
        }
    }

    fn both() -> Pair {
        Pair::new(compressing(NODE_A, NODE_B), compressing(NODE_B, NODE_A))
    }

    fn connect(&mut self) {
        self.ha = self.a.connect_as(call(CALLER), call(FAR), via(PATH)).unwrap();
    }

    fn up() -> Pair {
        let mut p = Pair::both();
        p.connect();
        p.run(500);
        assert!(p.is_up());
        p
    }

    fn is_up(&self) -> bool {
        let up = |e: &Engine, h| e.link_info(h).is_some_and(|i| i.state >= State::InfoTransfer);
        up(&self.a, self.ha) && up(&self.b, self.hb)
    }

    fn random(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % n
    }

    fn step(&mut self) {
        self.now += 10;
        let now = self.now;
        self.a.advance(10);
        self.b.advance(10);
        let (due, rest) = self.air.drain(..).partition(|p| p.0 <= now);
        self.air = rest;
        let due: Vec<(u64, bool, Vec<u8>)> = due;
        for (_, from_a, f) in due {
            if from_a { &mut self.b } else { &mut self.a }.input(&f);
        }
        for from_a in [true, false] {
            let e = if from_a { &mut self.a } else { &mut self.b };
            e.process();
            for ev in e.take_events() {
                match &ev.kind {
                    EventKind::NodeIncoming { .. } => {
                        e.accept(ev.handle);
                        if from_a { self.ha = ev.handle } else { self.hb = ev.handle }
                    }
                    EventKind::NodeData { data, .. } => {
                        self.received[from_a as usize].extend(data);
                    }
                    _ => {}
                }
                self.events.push((from_a, ev));
            }
            e.set_host_room(if from_a { self.ha } else { self.hb }, 100);
            e.process();
            for f in e.take_outbox() {
                self.log.push((from_a, f.clone()));
                if self.random(100) >= self.loss && !(self.no_short && is_short(&f)) {
                    self.air.push((now + 40, from_a, f.clone()));
                }
                if self.random(100) < self.twice {
                    self.air.push((now + 40, from_a, f));
                }
            }
        }
    }

    #[track_caller]
    fn run_until_up(&mut self) {
        while !self.is_up() {
            assert!(self.now < 60_000, "not up");
            self.step();
        }
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / 10 {
            self.step();
        }
    }

    fn short(&self) -> usize {
        self.log.iter().filter(|(_, f)| is_short(f)).count()
    }

    /// Sends both ways until everything has come.
    #[track_caller]
    fn transfer(&mut self, bytes: usize, ms: u64) {
        let data: Vec<u8> = (0..bytes).map(|n| (n * 7 + n / 251) as u8).collect();
        self.received = [Vec::new(), Vec::new()];
        for (e, h) in [(&mut self.a, self.ha), (&mut self.b, self.hb)] {
            for d in data.chunks(200) {
                assert!(e.send_info(h, PID_TEXT, d.to_vec()));
            }
        }
        let end = self.now + ms;
        while self.received.iter().any(|r| r.len() < bytes) {
            assert!(self.now < end, "{} and {} of {bytes} bytes", self.received[0].len(), {
                self.received[1].len()
            });
            self.step();
        }
        assert!(self.received.iter().all(|r| *r == data));
    }
}

/// The information field of the frame.
fn info(raw: &[u8]) -> Vec<u8> {
    Frame::decode(raw).unwrap().info
}

#[test]
fn the_bytes_of_the_short_header() {
    let mut a = compressing(NODE_A, NODE_B);
    let h = a.connect_as(call(CALLER), call(FAR), via("DB0AAA* DB0BBB")).unwrap();
    let sabm = &sent(&mut a)[0];
    assert_eq!(sabm.len(), 14 + 2 * 7 + 1 + 2);
    let own = u16::from_be_bytes(info(sabm)[..].try_into().unwrap());
    assert!((1..=1000).contains(&own));

    // the other end has the number 5
    let mut ua = frame(FAR, CALLER, "DB0BBB* DB0AAA", Unnumbered::Ua, &[0, 5]);
    ua.cmd = false;
    a.input(&ua.encode());
    assert!(a.send_info(h, PID_TEXT, b"hi".to_vec()));
    // 5 x 4 + command x 2 + 1 = 0x17; D B 0 B B B in 6 bits each (24 22 10 22 22 22), SSID 0:
    // 100100 100010 010000 100010 100010 100010 0000
    let to_b = [0x92, 0x24, 0x22, 0x8A, 0x20];
    let expected = [&[0x00, 0x17], &to_b[..], &[0x00, 0xF0, b'h', b'i']].concat();
    assert_eq!(sent(&mut a), [expected]);

    // an I frame of the other end with poll: our number, a command, DB0AAA (21 for 22)
    let head = |cmd: u16| {
        [&(own * 4 + cmd * 2 + 1).to_be_bytes()[..], &[0x92, 0x24, 0x21, 0x86, 0x10]].concat()
    };
    a.take_events();
    a.input(&[&head(1)[..], &[0x30, 0xCF, b'y']].concat());
    // answer: a response, RR with final and N(R) 1
    assert_eq!(sent(&mut a), [[&[0x00, 0x15], &to_b[..], &[0x31]].concat()]);
    // the monitor has the frames written out in full, both ways
    let ev: Vec<EventKind> = a.take_events().into_iter().map(|e| e.kind).collect();
    let mut i = frame(FAR, CALLER, "DB0BBB* DB0AAA", Control::I { ns: 0, nr: 1 }, b"y");
    i.pid = 0xCF;
    let rr = Control::S { kind: Supervisory::Rr, nr: 1 };
    let mut rr = frame(CALLER, FAR, "DB0AAA* DB0BBB", rr, b"");
    rr.cmd = false;
    assert_eq!(
        ev,
        [
            EventKind::Monitor { frame: i, sent: false },
            EventKind::Monitor { frame: rr, sent: true },
            EventKind::NodeData { pid: 0xCF, data: b"y".to_vec() },
        ]
    );

    // DISC short, its UA in either form
    a.disconnect(h, true);
    assert_eq!(sent(&mut a), [[&[0x00, 0x17], &to_b[..], &[0x53]].concat()]);
    a.input(&[&head(0)[..], &[0x73]].concat());
    assert!(a.link_info(h).is_none());
}

#[test]
fn both_ways_with_short_headers() {
    let mut p = Pair::up();
    // SABM and UA with full header and number
    let kinds: Vec<_> = p.log.iter().map(|(_, f)| Frame::decode(f).unwrap()).collect();
    assert_eq!(kinds.len(), 2);
    assert_eq!((kinds[0].kind(), kinds[0].info.len()), (FrameKind::SABM, 2));
    assert_eq!((kinds[1].kind(), kinds[1].info.len()), (FrameKind::UA, 2));
    p.log.clear();
    p.transfer(5000, 60_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)), "all of them are short");
    // the monitor of the receiving node knows the way
    let shown = p.events.iter().rev().find_map(|(at_a, e)| match &e.kind {
        EventKind::Monitor { frame, sent: false } if !at_a => Some(frame.clone()),
        _ => None,
    });
    let f = shown.unwrap();
    assert_eq!((f.src, f.dest, f.via), (call(CALLER), call(FAR), via(PATH)));

    let h = p.hb;
    p.b.disconnect(h, true);
    p.run(500);
    assert!(p.events.iter().any(|(_, e)| e.kind == EventKind::Disconnected(Reason::Normal)));
    assert!(p.a.link_info(p.ha).is_none() && p.b.link_info(p.hb).is_none());
}

#[test]
fn lost_and_doubled_frames() {
    let mut compressed = 0;
    for seed in 1..=20 {
        let mut p = Pair::both();
        (p.rng, p.loss, p.twice) = (seed, 15, 15);
        p.connect();
        p.run_until_up();
        p.transfer(8000, 600_000);
        // a SABM lost twice goes out without the number, and its link stays without
        let ua = |f: &&(bool, Vec<u8>)| {
            !is_short(&f.1) && Frame::decode(&f.1).unwrap().kind() == FrameKind::UA
        };
        if info(&p.log.iter().rfind(ua).unwrap().1).is_empty() {
            assert_eq!(p.short(), 0, "seed {seed}");
        } else {
            compressed += 1;
            assert!(p.log.len() - p.short() < 8, "seed {seed}");
        }
        let bad = |e: &Event| {
            matches!(e.kind, EventKind::FrameReject { .. } | EventKind::Disconnected(_))
        };
        assert!(!p.events.iter().any(|(_, e)| bad(e)), "seed {seed}");
    }
    assert!(compressed > 15, "{compressed}");
}

#[test]
fn a_neighbour_that_gives_no_number_gets_full_headers() {
    // (X)NET takes the SABM and passes over its number; the engine without the list does not
    // take it, and gets one without
    let mut p = Pair::new(compressing(NODE_A, NODE_B), node(NODE_B));
    p.b.set_compression(&[]);
    p.connect();
    p.run(500);
    assert!(p.is_up());
    assert!(info(&p.log[1].1).is_empty(), "no number in the UA");
    p.transfer(2000, 60_000);
    assert_eq!(p.short(), 0);

    let mut p = Pair::new(compressing(NODE_A, NODE_B), node(NODE_B));
    p.connect();
    p.run_until_up();
    let sabm: Vec<usize> =
        p.log.iter().filter(|(a, _)| *a).map(|(_, f)| info(f).len()).take(3).collect();
    assert_eq!(sabm, [2, 2, 0]);
    p.transfer(2000, 60_000);
    assert_eq!(p.short(), 0);

    // the other way round: its SABM has no number, and the UA has none
    let mut p = Pair::new(node(NODE_A), compressing(NODE_B, NODE_A));
    p.connect();
    p.run(500);
    assert!(info(&p.log[1].1).is_empty());
    p.transfer(2000, 60_000);
    assert_eq!(p.short(), 0);
}

#[test]
fn an_frmr_to_the_sabm_brings_one_without_number() {
    let mut a = compressing(NODE_A, NODE_B);
    a.connect_as(call(CALLER), call(FAR), via("DB0AAA* DB0BBB")).unwrap();
    sent(&mut a);
    let mut f = frame(FAR, CALLER, "DB0BBB* DB0AAA", Unnumbered::Frmr, &[0x3F, 0, 3]);
    f.cmd = false;
    a.input(&f.encode());
    let out = sent(&mut a);
    let f = Frame::decode(&out[0]).unwrap();
    assert_eq!((out.len(), f.kind(), f.info.len()), (1, FrameKind::SABM, 0));
}

#[test]
fn only_connects_through_the_node_have_numbers() {
    let mut a = compressing(NODE_A, NODE_B);
    // the link between the nodes, a visitor who goes on without the node in the path, and
    // someone who is reached over another station
    a.connect_as(call(NODE_A), call(NODE_B), Vec::new()).unwrap();
    a.connect_as(call(CALLER), call(NODE_B), Vec::new()).unwrap();
    a.connect_as(call(CALLER), call(FAR), via("DB0AAA* DB0CCC DB0BBB")).unwrap();
    for f in sent(&mut a) {
        assert!(info(&f).is_empty());
    }
    // the node B as a visitor, and one behind it: taken, but without a number
    for (src, path) in [(NODE_B, ""), (CALLER, "DB0BBB*")] {
        let mut a = compressing(NODE_A, NODE_B);
        a.input(&frame(src, NODE_A, path, Unnumbered::Sabm, &[0, 7]).encode());
        let ev = a.take_events();
        let h =
            ev.iter().find(|e| matches!(e.kind, EventKind::NodeIncoming { .. })).unwrap().handle;
        a.accept(h);
        let out = sent(&mut a);
        assert_eq!(Frame::decode(&out[0]).unwrap().kind(), FrameKind::UA);
        assert!(info(&out[0]).is_empty());
        assert!(a.send_info(h, PID_TEXT, b"PaxNet".to_vec()));
        assert!(!is_short(&sent(&mut a)[0]));
    }
    // the neighbour as the destination of a connect through us is one like any other
    a.connect_as(call(CALLER), call(NODE_B), via("DB0AAA*")).unwrap();
    assert_eq!(info(&sent(&mut a)[0]).len(), 2);
}

#[test]
fn a_neighbour_that_has_started_again() {
    // its links are gone: it does not know the number, the polls get full headers
    let mut p = Pair::up();
    p.transfer(1000, 30_000);
    p.b = compressing(NODE_B, NODE_A);
    p.log.clear();
    assert!(p.a.send_info(p.ha, PID_TEXT, b"anyone?".to_vec()));
    p.run(20_000);
    let of_a: Vec<bool> = p.log.iter().filter(|(a, _)| *a).map(|(_, f)| is_short(f)).collect();
    assert_eq!(of_a[..4], [true, true, true, false]);
    // (which the node gets to repeat, as without compression)
    assert!(p.events.iter().any(|(_, e)| matches!(e.kind, EventKind::NodeDigipeat(_))));

    // the caller's node starts again and connects under the same calls: a link reset
    let mut p = Pair::up();
    p.transfer(1000, 30_000);
    p.a = compressing(NODE_A, NODE_B);
    p.connect();
    p.run(500);
    assert!(p.is_up());
    assert!(p.events.iter().any(|(_, e)| e.kind == EventKind::LinkReset { remote: true }));
    p.log.clear();
    p.transfer(1000, 30_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)));
}

#[test]
fn full_headers_after_a_break_and_short_ones_again() {
    let mut p = Pair::up();
    p.transfer(1000, 30_000);
    // both send without an answer for a while
    p.loss = 100;
    let (ha, hb) = (p.ha, p.hb);
    assert!(
        p.a.send_info(ha, PID_TEXT, b"a".to_vec()) && p.b.send_info(hb, PID_TEXT, b"b".to_vec())
    );
    p.run(30_000);
    p.loss = 0;
    assert!(p.log[p.log.len() - 2..].iter().all(|(_, f)| !is_short(f)));
    p.run(60_000);
    p.log.clear();
    p.transfer(1000, 30_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)));
}

/// A way that loses the short headers: they are not tried for ever.
#[test]
fn short_headers_that_never_arrive() {
    let mut p = Pair::up();
    p.no_short = true;
    p.transfer(20_000, 600_000);
    let last = p.log.iter().rposition(|(_, f)| is_short(f)).unwrap();
    assert!(last < p.log.len() / 2, "{last} of {}", p.log.len());
}

#[test]
fn a_repeated_sabm_brings_the_number_again() {
    let mut b = compressing(NODE_B, NODE_A);
    let sabm = |n: u8| frame(CALLER, FAR, "DB0AAA* DB0BBB", Unnumbered::Sabm, &[0, n]).encode();
    b.input(&sabm(7));
    // before the answer: the caller has started again meanwhile
    b.input(&sabm(8));
    let ev = b.take_events();
    let incoming: Vec<u32> = ev
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NodeIncoming { .. }))
        .map(|e| e.handle)
        .collect();
    assert_eq!(incoming.len(), 1);
    b.accept(incoming[0]);
    let first = info(&sent(&mut b)[0]);
    assert!(b.send_info(incoming[0], PID_TEXT, b"x".to_vec()));
    assert_eq!(sent(&mut b)[0][..2], [0, 8 * 4 + 3]);
    // the UA was lost: the same number, and the link stays
    b.input(&sabm(8));
    let out = sent(&mut b);
    assert_eq!((out.len(), info(&out[0])), (1, first));
    // without a number: no short headers from now on
    b.input(&frame(CALLER, FAR, "DB0AAA* DB0BBB", Unnumbered::Sabm, &[]).encode());
    let out = sent(&mut b);
    assert!(info(&out[0]).is_empty());
    b.advance(1500);
    assert!(sent(&mut b).iter().all(|f| !is_short(f)));
}

#[test]
fn connects_that_cross() {
    let mut p = Pair::both();
    p.connect();
    p.hb = p.b.connect_as(call(FAR), call(CALLER), via("DB0ZZZ* DB0BBB* DB0AAA DB0ENT")).unwrap();
    p.run(500);
    assert!(p.is_up());
    p.log.clear();
    p.transfer(2000, 30_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)));
}

#[test]
fn wrong_numbers_are_passed_over() {
    let mut p = Pair::up();
    p.a.take_events();
    assert!(p.b.send_info(p.hb, PID_TEXT, b"data".to_vec()));
    let good = sent(&mut p.b).remove(0);
    assert!(is_short(&good));
    let mut bad = Vec::new();
    // another number, none, another station's call, another SSID, cut off, a SABM
    for (i, x) in [(1, 0x04), (0, 0x10), (3, 0x01), (6, 0x10)] {
        let mut f = good.clone();
        f[i] ^= x;
        bad.push(f);
    }
    bad.push([&[0, 3], &good[2..]].concat());
    bad.push(good[..7].to_vec());
    bad.push(good[..8].to_vec());
    bad.push([&good[..7], &[0x3F, 0, 9]].concat());
    for f in bad {
        p.a.input(&f);
        assert!(sent(&mut p.a).is_empty(), "{f:02X?}");
        assert!(p.a.take_events().is_empty(), "{f:02X?}");
    }
    p.a.input(&good);
    p.a.process();
    let data = EventKind::NodeData { pid: PID_TEXT, data: b"data".to_vec() };
    assert!(p.a.take_events().iter().any(|e| e.kind == data));
}

#[test]
fn links_side_by_side_do_not_mix() {
    let mut a = compressing(NODE_A, NODE_B);
    let mut b = compressing(NODE_B, NODE_A);
    let mut links = Vec::new();
    for n in 0..60 {
        let far = format!("DL{}XYZ-{}", n / 16, n % 16);
        let ha = a.connect_as(call(CALLER), call(&far), via("DB0AAA* DB0BBB")).unwrap();
        let sabm = sent(&mut a).remove(0);
        b.input(&sabm);
        let ev = b.take_events();
        let hb = ev.iter().find(|e| matches!(e.kind, EventKind::NodeIncoming { .. })).unwrap();
        b.accept(hb.handle);
        let ua = sent(&mut b).remove(0);
        a.input(&ua);
        links.push((ha, hb.handle, info(&sabm), info(&ua)));
    }
    let mut numbers: Vec<_> = links.iter().map(|l| l.2.clone()).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), links.len());
    for (n, l) in links.iter().enumerate() {
        assert!(a.send_info(l.0, PID_TEXT, vec![n as u8]));
    }
    for f in sent(&mut a) {
        assert!(is_short(&f));
        b.input(&f);
    }
    b.process();
    let got: Vec<_> = b
        .take_events()
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::NodeData { data, .. } => Some((e.handle, data)),
            _ => None,
        })
        .collect();
    let expected: Vec<_> = links.iter().enumerate().map(|(n, l)| (l.1, vec![n as u8])).collect();
    assert_eq!(got, expected);
}

#[test]
fn a_neighbour_no_longer_in_the_list() {
    let mut p = Pair::up();
    p.a.set_compression(&[]);
    p.log.clear();
    p.transfer(1000, 30_000);
    // B goes on with short headers, which A still knows
    assert!(p.log.iter().all(|(from_a, f)| is_short(f) != *from_a));
}

#[test]
fn a_dama_master_compresses() {
    let mut p = Pair::up();
    p.a.set_dama_master(true);
    p.run(1000);
    // the first poll has the full header with the mark, which makes a slave
    assert!(p.b.link_info(p.hb).unwrap().dama);
    p.log.clear();
    p.transfer(3000, 60_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)));
    assert!(p.b.link_info(p.hb).unwrap().dama, "the short header leaves it as it is");
    p.a.set_dama_master(false);
    p.run(1000);
    assert!(!p.b.link_info(p.hb).unwrap().dama);
    p.run(3000);
    p.transfer(3000, 60_000);
}

/// The end of DAMA is told until it has been heard: short headers do not tell it.
#[test]
fn the_end_of_dama_gets_lost() {
    let mut p = Pair::up();
    p.a.set_dama_master(true);
    p.run(1000);
    assert!(p.b.link_info(p.hb).unwrap().dama);
    p.a.set_dama_master(false);
    p.loss = 100;
    p.run(1000);
    p.loss = 0;
    p.run(5000);
    assert!(!p.b.link_info(p.hb).unwrap().dama);
    p.log.clear();
    p.transfer(3000, 60_000);
    assert!(p.log.iter().all(|(_, f)| is_short(f)));
}

#[test]
fn without_the_list_nothing_changes() {
    let mut p = Pair::up();
    assert!(p.b.send_info(p.hb, PID_TEXT, b"data".to_vec()));
    let short = sent(&mut p.b).remove(0);
    let mut e = node(NODE_A);
    e.input(&short);
    // a SABM with an information field is none
    e.input(&frame(FAR, CALLER, "DB0BBB* DB0AAA", Unnumbered::Sabm, &[0, 1]).encode());
    assert!(sent(&mut e).is_empty());
    let ev = e.take_events();
    assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::NodeIncoming { .. })));
    assert_eq!(e.compression(), None);
}

/// Any bytes, and frames of a link with some of them changed: nothing panics, and what the
/// engine keeps stays small.
#[test]
fn any_bytes_at_all() {
    let mut p = Pair::up();
    p.a.set_own_calls(&["DG9OWN"]);
    p.a.set_params(Params { digipeat: true, ..*p.a.params() });
    p.run(100);
    let mut known: Vec<Vec<u8>> = Vec::new();
    for from_a in [true, false] {
        let e = if from_a { &mut p.a } else { &mut p.b };
        assert!(e.send_info(if from_a { p.ha } else { p.hb }, PID_TEXT, b"some data".to_vec()));
        known.extend(sent(e));
    }
    known.extend(p.log.iter().map(|(_, f)| f.clone()));
    for master in [false, true] {
        p.a.set_dama_master(master);
        for n in 0..60_000u32 {
            let mut f = if p.random(3) == 0 {
                let len = p.random(40);
                (0..len).map(|_| p.random(256) as u8).collect()
            } else {
                let i = p.random(known.len() as u64) as usize;
                known[i].clone()
            };
            for _ in 0..p.random(4) {
                if !f.is_empty() {
                    let i = p.random(f.len() as u64) as usize;
                    f[i] = p.random(256) as u8;
                }
            }
            // the control byte of a short header
            if f.len() > 7 && is_short(&f) && p.random(2) == 0 {
                f[7] = p.random(256) as u8;
            }
            let cut = p.random(f.len() as u64 + 8) as usize;
            f.truncate(cut.max(1));
            p.a.input(&f);
            if n % 7 == 0 {
                p.a.advance((n % 900) + 1);
            }
            p.a.process();
            let out = p.a.take_outbox();
            assert!(out.len() < 600, "{} frames at once", out.len());
            for ev in p.a.take_events() {
                match ev.kind {
                    EventKind::NodeIncoming { .. } | EventKind::Incoming => p.a.accept(ev.handle),
                    EventKind::Disconnected(_) if ev.handle == p.ha => p.connect(),
                    _ => {}
                }
            }
        }
    }
}

/// A node starts again and keeps the link: its number stays, and so do the short headers.
#[test]
fn a_kept_link_goes_on_with_short_headers() {
    let mut p = Pair::up();
    p.a.send_data(p.ha, b"before");
    p.run(3000);
    let kept = p.a.node_link_snapshot(p.ha).unwrap();
    p.a = compressing(NODE_A, NODE_B);
    assert!(p.a.restore_node_link(p.ha, &kept));
    p.log.clear();
    p.a.send_data(p.ha, b" after");
    p.b.send_data(p.hb, b"back");
    p.run(5000);
    assert_eq!(p.received, [b"before after".to_vec(), b"back".to_vec()]);
    assert!(p.log.len() > 4 && p.log.iter().all(|(_, f)| is_short(f)), "{:?}", p.log);
    // no compression with the neighbour any more
    p.a = node(NODE_A);
    assert!(p.a.restore_node_link(p.ha, &kept));
    assert!(sent(&mut p.a).iter().all(|f| !is_short(f)));
}
