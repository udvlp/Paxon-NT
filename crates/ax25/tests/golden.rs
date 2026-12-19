//! Golden test of the air interface: the frames the engines send in representative exchanges
//! (those of `scenarios.rs`, at sizes that keep the list readable), byte for byte, compared
//! with the checked-in list `tests/golden_frames.txt`. A rebuild of the engine or of what
//! drives it must leave every frame and the time it is sent at as they are.
//!
//! `PAXON_BLESS=1 cargo test -p ax25 --test golden` rewrites the list; a change of it is a
//! change of what Paxon sends and belongs into the commit that means it.
//!
//! A line of the list: time in ms, station, `tx` (sent), `tx-lost` (sent and lost on the
//! channel) or `rx` (a frame of the test put into the engine), the frame in hex.

use ax25::{
    Callsign, Control, Engine, EventKind, Frame, MAX_INFO, PID_TEXT, Params, Reason, Version,
};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const CALL_A: &str = "DG1FAZ-1";
const CALL_B: &str = "DB0TST";
const CALL_D: &str = "DB0DIG";

const A: usize = 0;
const B: usize = 1;

struct Station {
    name: char,
    call: &'static str,
    engine: Engine,
    handle: u32,
    accept: bool,
    connected: u32,
    reason: Option<Reason>,
    resets: u32,
    received: Vec<u8>,
    to_send: Vec<u8>,
    send_pos: usize,
    /// Frames the host takes per step.
    room: i64,
    /// Frames sent.
    sent: u32,
    /// Loss of its frames in percent.
    loss: u32,
    /// Its frames with these numbers (from 0) get lost.
    drop: Vec<u32>,
    /// Hears nothing.
    deaf: bool,
}

fn new_engine(call: &str, p: Params) -> Engine {
    let mut e = Engine::new();
    e.set_params(p);
    e.set_own_calls(&[call]);
    e
}

fn params() -> Params {
    Params { max_frame: 4, irtt: 500, t2: 100, min_outage: 0, ..Params::default() }
}

fn data(size: usize, seed: usize) -> Vec<u8> {
    (1..=size).map(|n| (32 + ((n * 7 + seed * 13 + n / 97) % 90)) as u8).collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
        write!(s, "{b:02X}").unwrap();
        s
    })
}

/// Stations on one channel: every frame reaches all others after `delay`.
struct Net {
    stations: Vec<Station>,
    /// Due time, sender, frame.
    channel: Vec<(u64, usize, Vec<u8>)>,
    now: u64,
    delay: u64,
    rng: u64,
    log: String,
}

impl Net {
    fn new(calls: &[(&'static str, Params)]) -> Net {
        let stations = calls
            .iter()
            .enumerate()
            .map(|(i, &(call, p))| Station {
                name: (b'A' + i as u8) as char,
                call,
                engine: new_engine(call, p),
                handle: 0,
                accept: true,
                connected: 0,
                reason: None,
                resets: 0,
                received: Vec::new(),
                to_send: Vec::new(),
                send_pos: 0,
                room: 1000,
                sent: 0,
                loss: 0,
                drop: Vec::new(),
                deaf: false,
            })
            .collect();
        Net { stations, channel: Vec::new(), now: 0, delay: 40, rng: 4711, log: String::new() }
    }

    /// A and B with the parameters `p`.
    fn pair(p: Params) -> Net {
        Net::new(&[(CALL_A, p), (CALL_B, p)])
    }

    fn random(&mut self, n: u32) -> u32 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        ((self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % n as u64) as u32
    }

    fn connect(&mut self, from: usize, path: &str) {
        let s = &mut self.stations[from];
        s.handle = s.engine.connect(s.call, path).unwrap();
    }

    fn send(&mut self, from: usize, bytes: &[u8]) {
        let s = &mut self.stations[from];
        s.to_send = bytes.to_vec();
        s.send_pos = 0;
    }

    fn handle_events(&mut self) {
        for s in &mut self.stations {
            for e in s.engine.take_events() {
                match e.kind {
                    EventKind::Incoming => {
                        if s.accept {
                            s.handle = e.handle;
                            s.engine.accept(e.handle);
                            s.connected += 1;
                        } else {
                            s.engine.refuse(e.handle, true);
                        }
                    }
                    EventKind::Connected => s.connected += 1,
                    EventKind::Disconnected(r) => s.reason = Some(r),
                    EventKind::LinkReset { .. } => s.resets += 1,
                    EventKind::Data(d) => s.received.extend_from_slice(&d),
                    _ => {}
                }
            }
        }
    }

    /// Hands data to the engines as a program does: in pieces of 200 bytes, up to 8 ahead.
    fn feed(&mut self) {
        for s in &mut self.stations {
            if s.connected == 0 || s.reason.is_some() || s.send_pos >= s.to_send.len() {
                continue;
            }
            let Some(info) = s.engine.link_info(s.handle) else { continue };
            let mut unack = info.unack;
            while unack < 8 && s.send_pos < s.to_send.len() {
                let end = (s.send_pos + 200).min(s.to_send.len());
                s.engine.send_data(s.handle, &s.to_send[s.send_pos..end]);
                s.send_pos += 200;
                unack += 1;
            }
        }
    }

    /// What the engines want to send goes onto the channel and into the list.
    fn transmit(&mut self) {
        for i in 0..self.stations.len() {
            for f in self.stations[i].engine.take_outbox() {
                let loss = self.stations[i].loss;
                let mut lost = loss > 0 && self.random(100) < loss;
                let s = &mut self.stations[i];
                lost |= s.drop.contains(&s.sent);
                s.sent += 1;
                let what = if lost { "tx-lost" } else { "tx" };
                writeln!(self.log, "{:>7} {} {what} {}", self.now, s.name, hex(&f)).unwrap();
                if !lost {
                    self.channel.push((self.now + self.delay, i, f));
                }
            }
        }
    }

    /// One step of 10 ms.
    fn step(&mut self) {
        self.now += 10;
        for s in &mut self.stations {
            s.engine.advance(10);
        }
        let now = self.now;
        let (due, rest): (Vec<_>, Vec<_>) = self.channel.drain(..).partition(|p| p.0 <= now);
        self.channel = rest;
        for (_, from, f) in due {
            for (i, s) in self.stations.iter_mut().enumerate() {
                if i != from && !s.deaf {
                    s.engine.input(&f);
                }
            }
        }
        self.handle_events();
        self.feed();
        for s in &mut self.stations {
            if s.handle != 0 {
                s.engine.set_host_room(s.handle, s.room);
            }
            s.engine.process();
        }
        self.handle_events();
        self.transmit();
    }

    fn run_until(&mut self, t: u64) {
        while self.now < t {
            self.step();
        }
    }

    /// Steps until `done` or the time `limit`; whether `done`.
    fn run_while(&mut self, limit: u64, done: impl Fn(&Net) -> bool) -> bool {
        while self.now < limit && !done(self) {
            self.step();
        }
        done(self)
    }

    /// A frame of the test into the engine of `to`, as received.
    fn inject(&mut self, to: usize, f: &Frame) {
        let raw = f.encode();
        let s = &mut self.stations[to];
        writeln!(self.log, "{:>7} {} rx {}", self.now, s.name, hex(&raw)).unwrap();
        s.engine.input(&raw);
        if s.handle != 0 {
            s.engine.set_host_room(s.handle, s.room);
        }
        s.engine.process();
        self.handle_events();
        self.transmit();
    }

    /// Time passes without the channel being used (single frame scenarios).
    fn wait(&mut self, ms: u32) {
        self.now += ms as u64;
        for s in &mut self.stations {
            s.engine.advance(ms);
            s.engine.process();
        }
        self.handle_events();
        self.transmit();
    }

    /// A new engine without links, as after the next start of the program.
    fn restart(&mut self, i: usize) {
        let s = &mut self.stations[i];
        s.engine = new_engine(s.call, params());
        s.handle = 0;
        s.received.clear();
    }

    fn received(&self, i: usize) -> &[u8] {
        &self.stations[i].received
    }

    fn reason(&self, i: usize) -> Option<Reason> {
        self.stations[i].reason
    }
}

fn frame_a_to_b(ctl: u8, cmd: bool) -> Frame {
    Frame {
        src: Callsign::parse(CALL_A).unwrap(),
        dest: Callsign::parse(CALL_B).unwrap(),
        control: Control::from_byte(ctl),
        pf: ctl & 0x10 != 0,
        cmd,
        v2: true,
        ..Frame::default()
    }
}

fn i_frame(ns: u8, info: &[u8]) -> Frame {
    Frame { pid: PID_TEXT, info: info.to_vec(), ..frame_a_to_b(ns << 1, true) }
}

// ---------------------------------------------------------------------------------------------
// The exchanges

/// Connect, data both ways, disconnect.
fn connect_data_disconnect(n: &mut Net) {
    let (to_b, to_a) = (data(1500, 1), data(700, 2));
    n.send(A, &to_b);
    n.send(B, &to_a);
    n.connect(A, CALL_B);
    assert!(n.run_while(60_000, |n| n.received(B) == to_b && n.received(A) == to_a));
    let h = n.stations[A].handle;
    n.stations[A].engine.disconnect(h, false);
    assert!(n.run_while(120_000, |n| n.reason(A).is_some() && n.reason(B).is_some()));
    assert_eq!((n.reason(A), n.reason(B)), (Some(Reason::Normal), Some(Reason::Normal)));
}

/// MAXFRAME 1 and data only one way: every frame acknowledged on its own.
fn maxframe_1(n: &mut Net) {
    let to_b = data(900, 3);
    n.send(A, &to_b);
    n.connect(A, CALL_B);
    assert!(n.run_while(120_000, |n| n.received(B) == to_b));
    n.run_until(n.now + 3000);
}

/// The first of three I frames gets lost: REJ, repetition, one acknowledgement for all.
fn lost_i_frame(n: &mut Net) {
    n.connect(A, CALL_B);
    n.run_until(2000);
    // A has sent the SABM (frame 0); its next frame is the first I frame
    n.stations[A].drop = vec![n.stations[A].sent];
    let to_b = data(600, 1);
    n.send(A, &to_b);
    n.run_until(10_000);
    assert_eq!(n.received(B), to_b);
}

/// Loss both ways, B's host busy for a time: timeouts, polls, RNR.
fn loss_and_own_busy(n: &mut Net) {
    let (to_b, to_a) = (data(3000, 4), data(1200, 5));
    n.stations[A].loss = 20;
    n.stations[B].loss = 20;
    n.send(A, &to_b);
    n.send(B, &to_a);
    n.connect(A, CALL_B);
    let mut disc_sent = false;
    while n.now < 3_600_000 && !(n.reason(A).is_some() && n.reason(B).is_some()) {
        // B's host takes nothing for 5 s of every 20 s
        n.stations[B].room = if (n.now / 5000) % 4 == 1 { 0 } else { 1000 };
        n.step();
        if !disc_sent && n.received(B) == to_b && n.received(A) == to_a {
            disc_sent = true;
            let h = n.stations[A].handle;
            n.stations[A].engine.disconnect(h, false);
        }
    }
    assert!(disc_sent && n.reason(A).is_some() && n.reason(B).is_some());
}

/// B refuses the connect: DM.
fn connect_refused(n: &mut Net) {
    n.stations[B].accept = false;
    n.connect(A, CALL_B);
    assert!(n.run_while(10_000, |n| n.reason(A).is_some()));
    assert_eq!(n.reason(A), Some(Reason::Busy));
}

/// Nobody answers: SABM until N2.
fn connect_without_answer(n: &mut Net) {
    n.stations[B].deaf = true;
    n.connect(A, CALL_B);
    assert!(n.run_while(600_000, |n| n.reason(A).is_some()));
    assert_eq!(n.reason(A), Some(Reason::LinkFailure));
}

/// Both connect at the same time.
fn collision(n: &mut Net) {
    n.connect(A, CALL_B);
    n.connect(B, CALL_A);
    n.run_until(10_000);
    n.send(A, b"hello");
    n.run_until(20_000);
    assert_eq!(n.received(B), b"hello");
}

/// B stops hearing A during a transfer: repetitions and polls until N2.
fn link_failure(n: &mut Net) {
    n.connect(A, CALL_B);
    n.run_until(2000);
    n.stations[B].deaf = true;
    n.send(A, &data(500, 3));
    assert!(n.run_while(600_000, |n| n.reason(A).is_some()));
    assert_eq!(n.reason(A), Some(Reason::LinkFailure));
}

/// B's program starts again and connects anew: a link reset for A, data of the new link.
fn link_reset(n: &mut Net) {
    n.connect(A, CALL_B);
    n.run_until(2000);
    n.send(A, b"first");
    n.send(B, b"reply");
    n.run_until(5000);
    n.restart(B);
    n.connect(B, CALL_A);
    n.run_until(8000);
    assert_eq!(n.stations[A].resets, 1);
    n.send(A, b"after");
    n.run_until(15_000);
    assert_eq!(n.received(B), b"after");
}

/// Nothing to send for longer than T3: the link check, then the disconnect at once.
fn idle_link_check(n: &mut Net) {
    n.connect(A, CALL_B);
    n.run_until(2000);
    n.send(A, b"hello");
    n.run_until(30_000);
    let h = n.stations[A].handle;
    n.stations[A].engine.disconnect(h, true);
    n.run_until(40_000);
}

/// A UI frame with poll on a connected link, and one to nobody.
fn ui_frames(n: &mut Net) {
    n.connect(A, CALL_B);
    n.run_until(2000);
    assert!(n.stations[A].engine.send_ui(CALL_A, "CQ via DB0AB DB0CD", b"beacon"));
    n.stations[A].engine.set_params(Params { ui_poll: true, ..params() });
    assert!(n.stations[A].engine.send_ui(CALL_A, CALL_B, b"poll"));
    n.run_until(4000);
    assert!(n.reason(A).is_none() && n.reason(B).is_none());
}

/// A connects C via the digipeater B; all three hear each other.
fn digipeated(n: &mut Net) {
    n.connect(A, &format!("{CALL_B} via {CALL_D}"));
    n.run_until(3000);
    n.send(A, b"via the digipeater");
    n.send(2, b"and back");
    n.run_until(10_000);
    assert_eq!(n.received(2), b"via the digipeater");
    assert_eq!(n.received(A), b"and back");
    let h = n.stations[A].handle;
    n.stations[A].engine.disconnect(h, false);
    n.run_until(15_000);
}

/// Single frames put into B's engine: the answers of the state machine.
fn single_frames(n: &mut Net) {
    // DISC without a link, without and with poll: DM
    n.inject(B, &frame_a_to_b(0x43, true));
    n.inject(B, &frame_a_to_b(0x53, true));
    // SABME: FRMR
    n.inject(B, &frame_a_to_b(0x7F, true));
    // SABM: UA; again: UA
    n.inject(B, &frame_a_to_b(0x3F, true));
    n.inject(B, &frame_a_to_b(0x3F, true));
    // I 0, then 2 out of sequence: REJ after T2; 1 again: RR 3 after T2
    n.inject(B, &i_frame(0, b"a"));
    n.inject(B, &i_frame(2, b"c"));
    n.wait(100);
    n.inject(B, &i_frame(1, b"b"));
    n.wait(100);
    assert_eq!(n.received(B), b"abc");
    // RR command with poll: RR response with final
    n.inject(B, &frame_a_to_b(0x11, true));
    // the host takes nothing: RNR; it takes again: RR command with poll
    n.stations[B].room = 0;
    n.inject(B, &i_frame(3, b"d"));
    n.wait(100);
    n.stations[B].room = 10;
    n.inject(B, &frame_a_to_b(0x01, false));
    n.wait(100);
    // an I field that is too long: FRMR
    n.inject(B, &i_frame(4, &vec![b'x'; MAX_INFO + 1]));
    n.wait(100);
    // DISC: UA
    n.inject(B, &frame_a_to_b(0x53, true));
    n.wait(100);
}

/// AX.25 2.2: SABME and XID, data both ways with modulo 128 and lost I frames, disconnect.
fn v22_data_and_loss(n: &mut Net) {
    let (to_b, to_a) = (data(6000, 5), data(700, 6));
    n.send(A, &to_b);
    n.send(B, &to_a);
    n.stations[A].drop = vec![6, 11, 12];
    n.connect(A, CALL_B);
    assert!(n.run_while(120_000, |n| n.received(B) == to_b && n.received(A) == to_a));
    let h = n.stations[A].handle;
    n.stations[A].engine.disconnect(h, false);
    assert!(n.run_while(180_000, |n| n.reason(A).is_some() && n.reason(B).is_some()));
}

/// A station before AX.25 2.2 answers the SABME with FRMR: SABM, then as with 2.0.
fn v22_fallback(n: &mut Net) {
    let to_b = data(500, 7);
    n.send(A, &to_b);
    n.connect(A, CALL_B);
    assert!(n.run_while(60_000, |n| n.received(B) == to_b));
    let h = n.stations[A].handle;
    n.stations[A].engine.disconnect(h, false);
    assert!(n.run_while(120_000, |n| n.reason(A).is_some() && n.reason(B).is_some()));
}

type Exchange = (&'static str, fn() -> Net, fn(&mut Net));

const EXCHANGES: &[Exchange] = &[
    ("connect_data_disconnect", || Net::pair(params()), connect_data_disconnect),
    ("maxframe_1", || Net::pair(Params { max_frame: 1, ..params() }), maxframe_1),
    ("lost_i_frame", || Net::pair(params()), lost_i_frame),
    ("loss_and_own_busy", || Net::pair(Params { max_frame: 3, ..params() }), loss_and_own_busy),
    ("connect_refused", || Net::pair(params()), connect_refused),
    ("connect_without_answer", || Net::pair(Params { n2: 3, ..params() }), connect_without_answer),
    ("collision", || Net::pair(params()), collision),
    ("link_failure", || Net::pair(Params { n2: 5, ..params() }), link_failure),
    ("link_reset", || Net::pair(params()), link_reset),
    ("idle_link_check", || Net::pair(Params { t3: 10_000, ..params() }), idle_link_check),
    ("ui_frames", || Net::pair(params()), ui_frames),
    (
        "digipeated",
        || {
            let p = params();
            Net::new(&[(CALL_A, p), (CALL_D, Params { digipeat: true, ..p }), (CALL_B, p)])
        },
        digipeated,
    ),
    (
        "single_frames",
        || Net::pair(Params { version: Some(Version::V20), ..params() }),
        single_frames,
    ),
    (
        "v22_data_and_loss",
        || {
            Net::new(&[
                (CALL_A, Params { version: Some(Version::Connect), ..params() }),
                (CALL_B, params()),
            ])
        },
        v22_data_and_loss,
    ),
    (
        "v22_fallback",
        || {
            let v20 = Params { version: Some(Version::V20), ..params() };
            Net::new(&[
                (CALL_A, Params { version: Some(Version::Connect), ..params() }),
                (CALL_B, v20),
            ])
        },
        v22_fallback,
    ),
];

fn list_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden_frames.txt")
}

const HEADER: &str = "\
# Frames of the exchanges of crates/ax25/tests/golden.rs: time in ms, station, tx (sent),
# tx-lost (sent and lost) or rx (put into the engine by the test), the frame in hex.
# Rewritten by: PAXON_BLESS=1 cargo test -p ax25 --test golden
";

fn record() -> String {
    let mut out = HEADER.to_string();
    for (name, net, run) in EXCHANGES {
        let mut n = net();
        run(&mut n);
        assert!(!n.log.is_empty(), "{name}: no frames");
        writeln!(out, "\n[{name}]").unwrap();
        out.push_str(&n.log);
    }
    out
}

#[test]
fn the_frames_sent_are_the_recorded_ones() {
    let now = record();
    assert_eq!(now, record(), "the exchanges are deterministic");
    if std::env::var_os("PAXON_BLESS").is_some() {
        std::fs::write(list_file(), &now).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(list_file()).expect("tests/golden_frames.txt");
    // (a checkout with CRLF compares as well)
    let recorded = recorded.replace("\r\n", "\n");
    if recorded == now {
        return;
    }
    // the first line that differs, with its exchange
    let mut section = "";
    let (mut a, mut b) = (recorded.lines(), now.lines());
    let mut line_no = 0;
    loop {
        line_no += 1;
        let (old, new) = (a.next(), b.next());
        if old != new {
            panic!(
                "the frames differ from tests/golden_frames.txt, first in {section} (line \
                 {line_no}):\n  recorded: {}\n  now:      {}\n\
                 If the air interface is meant to change, PAXON_BLESS=1 records it.",
                old.unwrap_or("(end)"),
                new.unwrap_or("(end)")
            );
        }
        if let Some(l) = new.filter(|l| l.starts_with('[')) {
            section = l;
        }
    }
}
