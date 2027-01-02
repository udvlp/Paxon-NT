//! Two engines on a simulated channel with a virtual clock, delay and frame loss; single
//! frames put into an engine directly. The UDP scenarios belong to the devices crate.

use ax25::{
    Callsign, Control, Digi, Engine, EventKind, Frame, FrameKind, LinkSnapshot, MAX_INFO, PID_TEXT,
    Params, Reason, State, Supervisory, Unnumbered, Version, parse_path, via_to_string,
};

const CALL_A: &str = "DG1FAZ-1";
const CALL_B: &str = "DB0TST";

struct Side {
    call: &'static str,
    engine: Engine,
    handle: u32,
    /// Connected events and accepted incoming connects.
    connected: u32,
    incoming: u32,
    disconnected: bool,
    reason: Option<Reason>,
    resets: u32,
    rejects_fm: u32,
    rejects_to: u32,
    requests: u32,
    received: Vec<u8>,
    to_send: Vec<u8>,
    send_pos: usize,
    /// Frames the host takes per step.
    room: i64,
    accept: bool,
    /// Frames sent.
    sent: u32,
}

fn new_engine(call: &str, p: Params) -> Engine {
    let mut e = Engine::new();
    e.set_params(p);
    e.set_own_calls(&[call]);
    e
}

impl Side {
    fn new(call: &'static str, p: Params) -> Side {
        Side {
            call,
            engine: new_engine(call, p),
            handle: 0,
            connected: 0,
            incoming: 0,
            disconnected: false,
            reason: None,
            resets: 0,
            rejects_fm: 0,
            rejects_to: 0,
            requests: 0,
            received: Vec::new(),
            to_send: Vec::new(),
            send_pos: 0,
            room: 1000,
            accept: true,
            sent: 0,
        }
    }

    /// The program ends: a new engine without links, as after the next start.
    fn restart(&mut self) {
        self.engine = new_engine(self.call, test_params());
    }

    fn connect(&mut self, path: &str) {
        self.handle = self.engine.connect(self.call, path).unwrap();
    }

    fn send(&mut self, data: &[u8]) {
        self.to_send = data.to_vec();
        self.send_pos = 0;
    }

    fn handle_events(&mut self) {
        for e in self.engine.take_events() {
            match e.kind {
                EventKind::Incoming => {
                    self.incoming += 1;
                    if self.accept {
                        self.handle = e.handle;
                        self.engine.accept(e.handle);
                        self.connected += 1;
                    } else {
                        self.engine.refuse(e.handle, true);
                    }
                }
                EventKind::Connected => self.connected += 1,
                EventKind::Disconnected(r) => {
                    self.disconnected = true;
                    self.reason = Some(r);
                }
                EventKind::LinkReset { .. } => self.resets += 1,
                EventKind::FrameReject { remote: true, .. } => self.rejects_fm += 1,
                EventKind::FrameReject { remote: false, .. } => self.rejects_to += 1,
                EventKind::ConnectRequest => self.requests += 1,
                EventKind::Data(d) => self.received.extend_from_slice(&d),
                EventKind::Monitor { .. } | EventKind::TakesSabme(_) => {}
                EventKind::NodeIncoming { .. }
                | EventKind::NodeData { .. }
                | EventKind::NodeDigipeat(_) => panic!("no node here"),
            }
        }
    }

    fn feed(&mut self) {
        if self.connected == 0 || self.disconnected || self.send_pos >= self.to_send.len() {
            return;
        }
        let Some(info) = self.engine.link_info(self.handle) else { return };
        let mut unack = info.unack;
        while unack < 8 && self.send_pos < self.to_send.len() {
            let end = (self.send_pos + 200).min(self.to_send.len());
            self.engine.send_data(self.handle, &self.to_send[self.send_pos..end]);
            self.send_pos += 200;
            unack += 1;
        }
    }

    fn info(&self) -> Option<ax25::LinkInfo> {
        self.engine.link_info(self.handle)
    }
}

struct Packet {
    due: u64,
    data: Vec<u8>,
    to_b: bool,
}

struct Sim {
    a: Side,
    b: Side,
    channel: Vec<Packet>,
    now: u64,
    /// Percent.
    loss_ab: u32,
    loss_ba: u32,
    /// A's frame with this number from now on (0: the next) gets lost; -1: none.
    drop_a: i32,
    delay: u64,
    /// Every frame comes a second time, so many ms after the first (two ways to the other
    /// station).
    again: Option<u64>,
    /// A's program does not run: frames to A get lost.
    a_down: bool,
    rng: u64,
    /// A is a DAMA master: its frames carry the DAMA bit and it polls B every this many ms
    /// (0: no DAMA).
    dama_poll: u64,
    /// N(R) of A's last frame to B, for its polls.
    a_nr: u8,
    /// A's poll has reached B in this step.
    b_polled: bool,
    /// B's link has heard the master.
    b_dama: bool,
    /// B's frames sent under DAMA without a poll, and B's commands with poll under DAMA.
    b_unpolled: u32,
    b_polls: u32,
}

impl Sim {
    fn new(loss_ab: u32, loss_ba: u32, p: Params) -> Sim {
        Sim {
            a: Side::new(CALL_A, p),
            b: Side::new(CALL_B, p),
            channel: Vec::new(),
            now: 0,
            loss_ab,
            loss_ba,
            drop_a: -1,
            delay: 40,
            again: None,
            a_down: false,
            rng: 4711,
            dama_poll: 0,
            a_nr: 0,
            b_polled: false,
            b_dama: false,
            b_unpolled: 0,
            b_polls: 0,
        }
    }

    fn random(&mut self, n: u32) -> u32 {
        // xorshift64*
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        ((self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % n as u64) as u32
    }

    fn transmit(&mut self, from_a: bool) {
        let frames = if from_a { self.a.engine.take_outbox() } else { self.b.engine.take_outbox() };
        let loss = if from_a { self.loss_ab } else { self.loss_ba };
        for mut f in frames {
            if self.dama_poll != 0 {
                if from_a {
                    f[13] &= !0x20;
                    let g = Frame::decode(&f).unwrap();
                    if matches!(
                        g.kind(),
                        FrameKind::I | FrameKind::RR | FrameKind::RNR | FrameKind::REJ
                    ) {
                        self.a_nr = g.nr().unwrap();
                    }
                } else if self.b_dama {
                    let g = Frame::decode(&f).unwrap();
                    if !self.b_polled {
                        self.b_unpolled += 1;
                    }
                    if g.cmd && g.pf {
                        self.b_polls += 1;
                    }
                }
            }
            if from_a {
                self.a.sent += 1
            } else {
                self.b.sent += 1
            }
            if self.random(100) < loss {
                continue;
            }
            if from_a && self.drop_a >= 0 {
                self.drop_a -= 1;
                if self.drop_a < 0 {
                    continue;
                }
            }
            let due = self.now + self.delay;
            if let Some(later) = self.again {
                self.channel.push(Packet { due: due + later, data: f.clone(), to_b: from_a });
            }
            self.channel.push(Packet { due, data: f, to_b: from_a });
        }
    }

    /// One step of 10 ms.
    fn step(&mut self) {
        self.now += 10;
        self.a.engine.advance(10);
        self.b.engine.advance(10);
        let now = self.now;
        let (due, rest): (Vec<Packet>, Vec<Packet>) =
            self.channel.drain(..).partition(|p| p.due <= now);
        self.channel = rest;
        self.b_polled = false;
        for p in due {
            if p.to_b {
                let f = Frame::decode(&p.data).unwrap();
                self.b_polled |= self.dama_poll != 0 && f.cmd && f.pf;
                self.b.engine.input(&p.data);
            } else if !self.a_down {
                self.a.engine.input(&p.data);
            }
        }
        self.a.handle_events();
        self.b.handle_events();
        self.a.feed();
        self.b.feed();
        for s in [&mut self.a, &mut self.b] {
            if s.handle != 0 {
                s.engine.set_host_room(s.handle, s.room);
            }
        }
        self.a.engine.process();
        self.b.engine.process();
        self.a.handle_events();
        self.b.handle_events();
        self.b_dama |= self.b.info().is_some_and(|i| i.dama);
        self.transmit(true);
        self.transmit(false);
        let connected = self.a.info().is_some_and(|i| i.state >= State::InfoTransfer);
        if self.dama_poll != 0 && connected && self.now.is_multiple_of(self.dama_poll) {
            let poll = Frame {
                control: Control::S { kind: Supervisory::Rr, nr: self.a_nr },
                pf: true,
                dama: true,
                ..frame_a_to_b(0, true)
            };
            self.channel.push(Packet {
                due: self.now + self.delay,
                data: poll.encode(),
                to_b: true,
            });
        }
    }

    fn run_until(&mut self, t: u64) {
        while self.now < t {
            self.step();
        }
    }
}

fn test_params() -> Params {
    Params { max_frame: 4, irtt: 500, t2: 100, ..Params::default() }
}

/// AX.25 2.0 only, as TheFirmware (`@V 0`).
fn v20_params() -> Params {
    Params { version: Some(Version::V20), ..test_params() }
}

fn make_data(size: usize, seed: usize) -> Vec<u8> {
    (1..=size).map(|n| (32 + ((n * 7 + seed * 13 + n / 97) % 90)) as u8).collect()
}

fn transfer(loss_ab: u32, loss_ba: u32, size: usize, max_frame: u32, busy: bool) {
    let p = Params { max_frame, ..test_params() };
    let mut s = Sim::new(loss_ab, loss_ba, p);
    s.a.send(&make_data(size, 1));
    s.b.send(&make_data(size / 2, 2));
    s.a.connect(CALL_B);
    let mut disc_sent = false;
    while s.now < 4 * 3600 * 1000 {
        if busy {
            // B's host takes nothing for 5 s of every 20 s
            s.b.room = if (s.now / 5000) % 4 == 1 { 0 } else { 1000 };
        }
        s.step();
        if !disc_sent && s.a.received == s.b.to_send && s.b.received == s.a.to_send {
            disc_sent = true;
            // the counters: every frame once as new, each received once in sequence
            let (ia, ib) = (s.a.info().unwrap(), s.b.info().unwrap());
            let frames = |bytes: usize| bytes.div_ceil(200) as u32;
            if s.a.resets + s.b.resets == 0 {
                assert_eq!(ia.i_sent - ia.i_resent, frames(size), "new frames of A");
                assert_eq!(ib.i_sent - ib.i_resent, frames(size / 2), "new frames of B");
                assert_eq!(ib.i_received, frames(size), "frames B took");
                assert_eq!(ia.i_received, frames(size / 2), "frames A took");
            }
            // the port has the same, as there is no other link
            let (ca, cb) = (s.a.engine.take_counts(), s.b.engine.take_counts());
            if s.a.resets + s.b.resets == 0 {
                for (c, i) in [(ca, &ia), (cb, &ib)] {
                    let port = (c.i_sent, c.i_resent, c.i_received);
                    let link = (i.i_sent.into(), i.i_resent.into(), i.i_received.into());
                    assert_eq!(port, link);
                }
            }
            if loss_ab + loss_ba == 0 {
                assert_eq!((ca.i_repeated, cb.i_repeated, ca.failures), (0, 0, 0));
            }
            if loss_ab + loss_ba == 0 {
                assert_eq!((ia.i_resent, ia.rejects, ib.i_resent, ib.rejects), (0, 0, 0, 0));
            } else {
                assert!(ia.i_resent > 0 && ib.i_resent > 0, "frames lost are sent again");
            }
            s.a.engine.disconnect(s.a.handle, false);
        }
        if s.a.disconnected && s.b.disconnected {
            break;
        }
    }
    eprintln!(
        "{} s simulated, frames A {}, B {}, link resets {}/{}, FRMR {}/{}",
        s.now / 1000,
        s.a.sent,
        s.b.sent,
        s.a.resets,
        s.b.resets,
        s.a.rejects_to + s.a.rejects_fm,
        s.b.rejects_to + s.b.rejects_fm
    );
    assert_eq!(s.a.connected, 1, "A connected once");
    assert_eq!(s.b.incoming, 1, "B asked once");
    assert!(s.b.received == s.a.to_send, "B received all {} bytes in order", s.a.to_send.len());
    assert!(s.a.received == s.b.to_send, "A received all {} bytes in order", s.b.to_send.len());
    assert!(disc_sent && s.a.disconnected && s.b.disconnected, "both disconnected");
    if loss_ab + loss_ba == 0 {
        assert_eq!(s.a.reason, Some(Reason::Normal));
        assert_eq!(s.b.reason, Some(Reason::Normal));
    }
}

#[test]
fn frames_and_paths() {
    let (d, v) = parse_path("db0abc-3 via dg1faz,DB0XYZ-15").unwrap();
    assert_eq!(d.to_string(), "DB0ABC-3");
    assert_eq!(v.len(), 2);
    assert_eq!(via_to_string(&v, false), "DG1FAZ DB0XYZ-15");
    assert!(parse_path("DB0ABC-16").is_none(), "SSID 16 refused");
    assert!(parse_path("TOOLONG7").is_none(), "call too long refused");
    assert!(parse_path("A 1 2 3 4 5 6 7 8").is_some());
    assert!(parse_path("A 1 2 3 4 5 6 7 8 9").is_none(), "nine digipeaters refused");

    let (_, mut via) = parse_path("CQ DB0AB DB0CD").unwrap();
    via[0].repeated = true;
    let f = Frame {
        src: Callsign::parse("DG1FAZ-1").unwrap(),
        dest: Callsign::parse("CQ").unwrap(),
        via,
        control: Control::U(Unnumbered::Ui),
        cmd: true,
        v2: true,
        pid: PID_TEXT,
        info: b"Test".to_vec(),
        ..Frame::default()
    };
    let s = f.encode();
    assert_eq!(s.len(), 7 * 4 + 2 + 4, "UI frame length");
    let g = Frame::decode(&s).unwrap();
    assert_eq!(g.kind(), FrameKind::UI);
    assert!(g.cmd);
    assert_eq!(g.info, b"Test");
    assert_eq!(g.via.len(), 2);
    assert!(g.via[0].repeated && !g.via[1].repeated);
    assert_eq!(via_to_string(&g.via, true), "DB0AB* DB0CD");
    assert_eq!(g.src.to_string(), "DG1FAZ-1");
    assert_eq!(g.dest.to_string(), "CQ");
}

#[test]
fn transfer_without_loss_maxframe_4() {
    transfer(0, 0, 100_000, 4, false);
}

#[test]
fn transfer_with_10_percent_loss() {
    transfer(10, 10, 100_000, 4, false);
}

#[test]
fn transfer_with_30_percent_loss_maxframe_7() {
    transfer(30, 30, 50_000, 7, false);
}

#[test]
fn transfer_with_20_percent_loss_and_own_busy() {
    transfer(20, 20, 100_000, 3, true);
}

#[test]
fn transfer_without_loss_maxframe_1() {
    transfer(0, 0, 20_000, 1, false);
}

#[test]
fn link_failure() {
    // B stops hearing A after the connect
    let mut s = Sim::new(0, 0, Params { n2: 5, ..test_params() });
    s.a.connect(CALL_B);
    s.run_until(2000);
    assert_eq!(s.a.connected, 1);
    s.a.send(&make_data(1000, 3));
    s.loss_ab = 100;
    while s.now < 600_000 && !s.a.disconnected {
        s.step();
    }
    assert_eq!(s.a.reason, Some(Reason::LinkFailure));
    // N2 tries alone are over after a few seconds: the link holds for @L (90 s)
    assert!(s.now >= 2000 + 90_000, "link failure after {} ms", s.now);
    assert!(s.now < 2000 + 130_000, "link failure after {} ms", s.now);
}

#[test]
fn link_failure_after_n2_without_shortest_outage() {
    // @L 0: as TheFirmware, the link fails after N2 tries
    let mut s = Sim::new(0, 0, Params { n2: 5, min_outage: 0, ..test_params() });
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(&make_data(1000, 3));
    s.loss_ab = 100;
    while s.now < 600_000 && !s.a.disconnected {
        s.step();
    }
    assert_eq!(s.a.reason, Some(Reason::LinkFailure));
    assert!(s.now < 2000 + 30_000, "link failure after {} ms", s.now);
}

#[test]
fn a_fade_shorter_than_the_shortest_outage_keeps_the_link() {
    let mut s = Sim::new(0, 0, Params { n2: 5, ..test_params() });
    s.a.connect(CALL_B);
    s.run_until(2000);
    let data = make_data(3000, 5);
    s.a.send(&data);
    s.run_until(2500);
    s.loss_ab = 100;
    s.loss_ba = 100;
    s.run_until(2500 + 60_000);
    assert!(!s.a.disconnected, "A keeps the link through the fade");
    s.loss_ab = 0;
    s.loss_ba = 0;
    while s.now < 300_000 && s.b.received.len() < data.len() {
        s.step();
    }
    assert!(!s.a.disconnected && !s.b.disconnected);
    assert_eq!(s.b.received, data, "all data after the fade");
}

#[test]
fn connect_without_answer() {
    let mut s = Sim::new(0, 100, Params { n2: 3, ..test_params() });
    s.a.connect(CALL_B);
    while s.now < 600_000 && !s.a.disconnected {
        s.step();
    }
    assert_eq!(s.a.reason, Some(Reason::LinkFailure));
}

#[test]
fn connect_refused() {
    let mut s = Sim::new(0, 0, test_params());
    s.b.accept = false;
    s.a.connect(CALL_B);
    while s.now < 10_000 && !s.a.disconnected {
        s.step();
    }
    assert_eq!(s.a.reason, Some(Reason::Busy), "A reports busy");
    assert_eq!(s.b.incoming, 1, "B was asked");
}

#[test]
fn connect_to_a_call_that_is_not_ours() {
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect("DB0XXX");
    while s.now < 60_000 && !s.a.disconnected {
        s.step();
    }
    assert_eq!(s.a.reason, Some(Reason::LinkFailure), "no answer, link failure");
    assert_eq!(s.b.incoming, 0, "B was not asked");
}

#[test]
fn collision() {
    // both stations connect at the same time
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.b.connect(CALL_A);
    s.run_until(10_000);
    assert_eq!((s.a.connected, s.b.connected), (1, 1), "both connected");
    assert!(!s.a.disconnected && !s.b.disconnected, "none disconnected");
    s.a.send(b"hello");
    s.run_until(20_000);
    assert_eq!(s.b.received, b"hello");
}

#[test]
fn reconnect_is_link_reset() {
    // B restarts and connects A again
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(b"first");
    // LINK RESET is reported only after an I or S frame has been received on the link
    s.b.send(b"reply");
    s.run_until(5000);
    assert_eq!(s.b.received, b"first");
    assert_eq!(s.a.received, b"reply");
    // B forgets the link and connects A (without own calls)
    s.b.engine = Engine::new();
    s.b.engine.set_params(test_params());
    s.b.handle = 0;
    s.b.connect(CALL_A);
    s.run_until(10_000);
    assert_eq!(s.a.resets, 1, "A reports LINK RESET fm");
    assert_eq!(s.b.connected, 2, "B connected");
}

#[test]
fn reconnect_after_only_acknowledging_is_link_reset() {
    // B has only acknowledged A's data and sent no I frame: its SABM is a link reset as well,
    // otherwise A goes on with the old sequence numbers and B's REJ ends in an FRMR
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(b"first");
    s.run_until(5000);
    assert_eq!(s.b.received, b"first");
    assert!(s.a.received.is_empty());
    s.b.engine = Engine::new();
    s.b.engine.set_params(test_params());
    s.b.received.clear();
    s.b.handle = 0;
    s.b.connect(CALL_A);
    s.run_until(8000);
    assert_eq!(s.a.resets, 1, "A reports LINK RESET fm");
    s.a.send(b"after");
    s.run_until(15_000);
    assert_eq!(s.b.received, b"after", "data after the reset arrives");
    assert_eq!(
        (s.a.rejects_to, s.a.rejects_fm, s.b.rejects_to, s.b.rejects_fm),
        (0, 0, 0, 0),
        "no FRMR"
    );
    assert!(!s.a.disconnected && !s.b.disconnected, "link still up");
}

#[test]
fn round_trip_after_repeated_frame() {
    // The first of three I frames gets lost. B keeps the other two, asks for the first again
    // and then acknowledges all three at once, more than the one frame A measures the round
    // trip with. The measurement has to end there and must not go on into the pause.
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    let data = make_data(700, 1);
    s.drop_a = 0;
    s.a.send(&data[..600]);
    s.run_until(10_000);
    assert_eq!(s.b.received, &data[..600], "three frames arrive, the first one repeated");
    assert!(s.a.sent >= 5, "A repeated a frame");
    s.run_until(40_000);
    s.a.to_send = data.clone();
    s.a.send_pos = 600;
    s.run_until(45_000);
    assert_eq!(s.b.received, data, "data after the pause arrives");
    let info = s.a.info().expect("link still exists");
    assert!(info.t1 <= 2 * test_params().irtt, "T1 not lengthened by the pause ({} ms)", info.t1);
}

#[test]
fn restart_during_transfer() {
    // A's program ends during a transfer and starts again: the link leaves A's engine with
    // link_snapshot, A hears nothing for two seconds, then a new engine takes the link over
    // with restore_link. All data has to arrive in order, without a link reset.
    let mut s = Sim::new(20, 20, test_params());
    s.a.send(&make_data(60_000, 6));
    s.b.send(&make_data(30_000, 7));
    s.a.connect(CALL_B);
    let mut v = LinkSnapshot::default();
    let (mut restarts, mut carried, mut next_restart, mut down) = (0, 0, 5000, 0);
    let (mut disc_sent, mut early, mut twice) = (false, false, false);
    while s.now < 3600 * 1000 {
        s.step();
        if s.a_down && s.now >= down {
            s.a_down = false;
            s.a.restart();
            assert!(s.a.engine.restore_link(s.a.handle, &v), "link restored at {} s", s.now / 1000);
            if restarts == 1 {
                twice = !s.a.engine.restore_link(s.a.handle, &v);
            }
        } else if !s.a_down
            && restarts < 4
            && s.now >= next_restart
            && !s.a.disconnected
            && let Some(e) = s.a.engine.link_snapshot(s.a.handle)
        {
            v = e;
            carried += v.send.len();
            s.a.engine.forget(s.a.handle);
            restarts += 1;
            s.a_down = true;
            down = s.now + 2000;
            next_restart = s.now + 7000;
        }
        if (s.a.disconnected || s.b.disconnected) && !disc_sent {
            early = true;
        }
        if !disc_sent && !s.a_down && s.a.received == s.b.to_send && s.b.received == s.a.to_send {
            disc_sent = true;
            s.a.engine.disconnect(s.a.handle, false);
        }
        if s.a.disconnected && s.b.disconnected {
            break;
        }
    }
    assert_eq!(restarts, 4, "four restarts");
    assert!(carried > 0, "I frames waited for an acknowledgement at a restart");
    assert!(twice, "the same link is not restored twice");
    assert!(!early, "no disconnect before the end");
    assert_eq!((s.a.resets, s.b.resets), (0, 0), "no link reset");
    assert!(s.b.received == s.a.to_send, "B received all bytes in order");
    assert!(s.a.received == s.b.to_send, "A received all bytes in order");
    assert!(s.a.disconnected && s.b.disconnected, "both disconnected");
}

#[test]
fn restart_of_both_forgets_link() {
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(b"before");
    s.run_until(4000);
    assert_eq!(s.b.received, b"before");
    let v = s.a.engine.link_snapshot(s.a.handle).expect("link kept");
    s.a.restart();
    s.b.restart();
    s.b.handle = 0;
    assert!(s.a.engine.restore_link(s.a.handle, &v), "link restored");
    while s.now < 10_000 && !s.a.disconnected {
        s.step();
    }
    assert!(s.a.disconnected, "A learns that the link is gone");
    assert_eq!(s.b.incoming, 1, "B was not asked again");
}

#[test]
fn ui_poll_on_connected_link() {
    // the answer is RR or RNR with final, not DM (which would end the link)
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    assert_eq!(s.a.connected, 1);
    s.a.engine.set_params(Params { ui_poll: true, ..test_params() });
    assert!(s.a.engine.send_ui(CALL_A, CALL_B, b"beacon"), "UI frame sent");
    s.run_until(4000);
    assert!(!s.a.disconnected && !s.b.disconnected, "link still up");
    assert_eq!(s.a.info().unwrap().state, State::InfoTransfer);
    s.a.send(b"after");
    s.run_until(6000);
    assert_eq!(s.b.received, b"after");
}

#[test]
fn link_reset_drops_data_of_old_connection() {
    // What A had received goes to A's host before the reset, what A had not got acknowledged
    // belongs to the old connection and is not sent on the new one. A's own busy ends.
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(b"first");
    s.b.send(b"reply");
    s.run_until(5000);
    assert_eq!(s.b.received, b"first");
    assert_eq!(s.a.received, b"reply");
    // A's host takes nothing: B's next data waits in A's layer 2, A reports busy
    s.a.room = 0;
    s.b.send(b"pending");
    s.run_until(7000);
    assert_eq!(s.a.received, b"reply", "A holds received data");
    // A's next data gets lost
    s.loss_ab = 100;
    s.a.send(b"stale");
    s.run_until(7500);
    assert_eq!(s.a.info().unwrap().unack, 1, "A has unacknowledged data");
    s.loss_ab = 0;
    s.b.restart();
    s.b.received.clear();
    s.b.handle = 0;
    s.b.connect(CALL_A);
    s.run_until(8000);
    assert_eq!(s.a.resets, 1, "A reports LINK RESET fm");
    assert_eq!(s.a.received, b"replypending", "received data went to A's host at the reset");
    s.a.room = 1000;
    s.b.send(b"after");
    s.run_until(12_000);
    assert!(s.b.received.is_empty(), "old unacknowledged data not sent after the reset");
    assert_eq!(s.a.received, b"replypendingafter", "data after the reset arrives");
    let info = s.a.info().unwrap();
    assert_eq!((info.state, info.unack), (State::InfoTransfer, 0));
}

/// A link as the Delphi version and earlier versions wrote it ([`LinkSnapshot::from_values`]).
fn old_lines(v: &LinkSnapshot) -> Vec<String> {
    let hex = |d: &Vec<u8>| d.iter().map(|b| format!("{b:02X}")).collect::<String>();
    let mut l = vec![
        format!("My={}", v.my),
        format!("Path={}", v.path),
        format!("VS={}", v.vs),
        format!("VR={}", v.vr),
        format!("VA={}", v.va),
        format!("Srtt={}", v.srtt),
    ];
    if v.modulo_128 {
        l.push("Mod=128".into());
    }
    l.extend(v.send.iter().map(|d| format!("S={}", hex(d))));
    l.extend(v.received.iter().map(|d| format!("R={}", hex(d))));
    l
}

#[test]
fn restore_from_old_lines_with_empty_i_frame() {
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.send(b"before");
    s.run_until(4000);
    let snapshot = s.a.engine.link_snapshot(s.a.handle).expect("link kept");
    // (they do not have what the other station takes)
    let snapshot = LinkSnapshot { window: 0, info: 0, ..snapshot };
    let mut v = old_lines(&snapshot);
    assert_eq!(LinkSnapshot::from_values(&v).as_ref(), Some(&snapshot), "read back");
    s.a.restart();
    v.push("R=4".into());
    assert_eq!(LinkSnapshot::from_values(&v), None, "invalid hex refused");
    v.pop();
    // as the old programs wrote an empty received I frame
    v.push("R=".into());
    let v = LinkSnapshot::from_values(&v).expect("lines read");
    assert_eq!(v.received, [Vec::<u8>::new()]);
    assert!(s.a.engine.restore_link(s.a.handle, &v), "link restored");
    s.a.send(b"after");
    s.run_until(8000);
    assert!(!s.a.disconnected && !s.b.disconnected, "link still up");
    assert_eq!(s.b.received, b"beforeafter");
}

/// After a restart the other station gets no more than it takes (XID), and a data unit it sends
/// in segments goes on.
#[test]
fn a_restart_keeps_what_the_other_station_takes_and_its_segments() {
    let mut s = ext_connected_b();
    // A takes I fields of 128 octets (1024 bits), 2 frames at a time
    let info = vec![0x82, 0x80, 0, 7, 0x06, 0x02, 0x04, 0x00, 0x08, 0x01, 0x02];
    s.b.engine.input(&Frame { info, ..frame_a_to_b(0xBF, true) }.encode());
    let first = Frame { info: b"\x81\xF0one ".to_vec(), ..segment(0) };
    s.b.engine.input(&first.encode());
    s.b.engine.process();
    let limits = |s: &Sim| s.b.info().map(|i| (i.max_frame, i.max_info));
    assert_eq!(limits(&s), Some((2, 128)));
    let kept = s.b.engine.link_snapshot(s.b.handle).unwrap();

    s.b.restart();
    assert!(s.b.engine.restore_link(s.b.handle, &kept));
    assert_eq!(limits(&s), Some((2, 128)));
    let second = Frame { info: b"\x00two".to_vec(), ..segment(1) };
    s.b.engine.input(&second.encode());
    s.b.engine.process();
    s.b.handle_events();
    assert_eq!(s.b.received, b"one two");

    // one kept by a version before has none of it
    let kept = LinkSnapshot { window: 0, info: 0, segments: None, ..kept };
    s.b.restart();
    assert!(s.b.engine.restore_link(s.b.handle, &kept));
    assert_eq!(limits(&s).unwrap().1, MAX_INFO);
}

/// A segment (PID 0x08) from A with this N(S) on a modulo 128 link, without its data.
fn segment(ns: u8) -> Frame {
    let control = Control::I { ns, nr: 0 };
    Frame { control, ext: true, pf: false, pid: 0x08, ..frame_a_to_b(0, true) }
}

/// The other station sends old frames again after the restart, as it has not got their
/// acknowledgement: they are not kept for the numbers they had, which come again later.
#[test]
fn old_frames_after_a_restart_are_no_new_ones() {
    let mut s = Sim::new(0, 0, test_params());
    let kept =
        LinkSnapshot { my: CALL_B.into(), path: CALL_A.into(), vr: 3, ..LinkSnapshot::default() };
    s.b.handle = 1;
    s.b.connected = 1;
    assert!(s.b.engine.restore_link(1, &kept));
    let poll = last_of_b(&mut s).unwrap();
    assert_eq!((poll.kind(), poll.nr(), poll.pf), (FrameKind::RR, Some(3), true));
    let old = Frame { pid: PID_TEXT, info: b"old".to_vec(), ..frame_a_to_b(0x12, true) };
    s.b.engine.input(&old.encode());
    let answer = last_of_b(&mut s).unwrap();
    assert_eq!((answer.kind(), answer.nr(), answer.pf), (FrameKind::RR, Some(3), true));
    // the answer to the poll: from here on the other station knows what has arrived
    input_ctl(&mut s, 0x11, false);
    for ns in [3, 4, 5, 6, 7] {
        input_i(&mut s, ns, PID_TEXT, b"x");
    }
    input_i(&mut s, 0, PID_TEXT, b"0");
    assert_eq!(s.b.received, b"xxxxx0");
    input_i(&mut s, 1, PID_TEXT, b"new");
    assert_eq!(s.b.received, b"xxxxx0new");
    // a gap is one again (after a poll, which has all of them acknowledged)
    input_ctl(&mut s, 0x11, true);
    input_i(&mut s, 3, PID_TEXT, b"3");
    input_i(&mut s, 2, PID_TEXT, b"2");
    assert_eq!(s.b.received, b"xxxxx0new23");
}

// ---------------------------------------------------------------------------------------------
// Single frames from A put into B's engine directly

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

fn input_i(s: &mut Sim, ns: u8, pid: u8, info: &[u8]) {
    let f = Frame { pid, info: info.to_vec(), ..frame_a_to_b(ns << 1, true) };
    s.b.engine.input(&f.encode());
    s.b.engine.set_host_room(s.b.handle, 1000);
    s.b.engine.process();
    s.b.handle_events();
}

fn input_ctl(s: &mut Sim, ctl: u8, cmd: bool) {
    s.b.engine.input(&frame_a_to_b(ctl, cmd).encode());
    s.b.handle_events();
}

/// B's last frame sent since the last call.
fn last_of_b(s: &mut Sim) -> Option<Frame> {
    s.b.engine.take_outbox().last().and_then(|f| Frame::decode(f))
}

#[test]
fn frame_collector_with_another_pid() {
    // V(R) moves past the collected frames in any case, only text reaches the host
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(s.b.connected, 1, "B connected");
    input_i(&mut s, 0, 0xF0, b"a");
    // 1 is lost, 2 goes into the collector; 1 comes again with another PID
    input_i(&mut s, 2, 0xF0, b"c");
    input_i(&mut s, 1, 0xCF, b"b");
    // A repeats 2 (it has not seen an acknowledgement yet): out of sequence now
    input_i(&mut s, 2, 0xF0, b"c");
    input_i(&mut s, 3, 0xF0, b"d");
    assert_eq!(s.b.received, b"acd", "collected frame taken over once");
    // 4 is lost, 5 (another PID) goes into the collector, 4 comes again
    input_i(&mut s, 5, 0xCF, b"x");
    input_i(&mut s, 4, 0xF0, b"e");
    input_i(&mut s, 6, 0xF0, b"f");
    assert_eq!(s.b.received, b"acdef", "collected frame of another PID not passed on");
}

#[test]
fn frame_collector_keeps_several_gaps() {
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    input_i(&mut s, 0, 0xF0, b"a");
    // 1 and 3 are lost, 2, 4 and 5 go into the collector
    input_i(&mut s, 2, 0xF0, b"c");
    input_i(&mut s, 4, 0xF0, b"e");
    input_i(&mut s, 5, 0xF0, b"f");
    assert_eq!(s.b.received, b"a");
    // A repeats from 1 after the REJ: V(R) moves past 2, then past 4 and 5
    input_i(&mut s, 1, 0xF0, b"b");
    assert_eq!(s.b.received, b"abc");
    input_i(&mut s, 2, 0xF0, b"c");
    input_i(&mut s, 3, 0xF0, b"d");
    assert_eq!(s.b.received, b"abcdef", "the second gap closed, collected frames once");
    input_i(&mut s, 4, 0xF0, b"e");
    input_i(&mut s, 5, 0xF0, b"f");
    input_i(&mut s, 6, 0xF0, b"g");
    assert_eq!(s.b.received, b"abcdefg", "repeated frames dropped");
}

#[test]
fn old_frames_that_look_new_are_not_collected() {
    // B has taken 0..5 and acknowledged them; A has not heard the RR and repeats 0. By its
    // number it could be a frame two ahead of V(R) = 6, but it is the old one.
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    for (ns, d) in [b"a", b"b", b"c", b"d", b"e", b"f"].iter().enumerate() {
        input_i(&mut s, ns as u8, 0xF0, *d);
    }
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::RR && f.nr() == Some(6), "RR 6");
    input_i(&mut s, 0, 0xF0, b"a");
    input_i(&mut s, 6, 0xF0, b"g");
    input_i(&mut s, 7, 0xF0, b"h");
    input_i(&mut s, 0, 0xF0, b"i");
    assert_eq!(s.b.received, b"abcdefghi");
}

/// An I frame with poll from A to B.
fn input_i_poll(s: &mut Sim, ns: u8, info: &[u8]) {
    let f = Frame { pid: 0xF0, info: info.to_vec(), ..frame_a_to_b((ns << 1) | 0x10, true) };
    s.b.engine.input(&f.encode());
    s.b.engine.set_host_room(s.b.handle, 1000);
    s.b.engine.process();
    s.b.handle_events();
}

/// B with 0..2 taken from A and acknowledged (V(R) = 3).
fn b_has_taken_three() -> Sim {
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    for (ns, d) in [b"a", b"b", b"c"].iter().enumerate() {
        input_i(&mut s, ns as u8, 0xF0, *d);
    }
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::RR && f.nr() == Some(3), "RR 3");
    s
}

#[test]
fn an_old_frame_repeated_with_poll_gets_an_rr() {
    // A has not heard the RR 3 and polls with frame 2 again: an RR with final, not a REJ,
    // which would have A repeat what it has sent since
    let mut s = b_has_taken_three();
    input_i_poll(&mut s, 2, b"c");
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.nr(), f.pf, f.cmd), (FrameKind::RR, Some(3), true, false));
    // nothing after T2, and the next frame in sequence is taken as usual
    s.b.engine.advance(1000);
    assert!(s.b.engine.take_outbox().is_empty());
    input_i(&mut s, 3, 0xF0, b"d");
    assert_eq!(s.b.received, b"abcd");
    // a gap with poll still gets the REJ
    input_i_poll(&mut s, 5, b"f");
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.nr(), f.pf), (FrameKind::REJ, Some(4), true));
}

#[test]
fn an_old_frame_repeated_without_poll_gets_an_rr_after_t2() {
    let mut s = b_has_taken_three();
    input_i(&mut s, 1, 0xF0, b"b");
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.nr()), (FrameKind::RR, Some(3)));
    // a REJ waiting for T2 is not replaced by the RR of an old frame
    input_i(&mut s, 4, 0xF0, b"e");
    input_i(&mut s, 2, 0xF0, b"c");
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.nr()), (FrameKind::REJ, Some(3)));
    input_i(&mut s, 3, 0xF0, b"d");
    assert_eq!(s.b.received, b"abcde", "the collected frame follows");
}

/// After an I frame: ms until B sends its acknowledgement (at most `limit`).
fn ack_delay(s: &mut Sim, limit: u32) -> Option<u32> {
    s.b.engine.take_outbox();
    for t in (10..=limit).step_by(10) {
        s.b.engine.advance(10);
        if !s.b.engine.take_outbox().is_empty() {
            return Some(t);
        }
    }
    None
}

fn connected_b(air: ax25::AirTime) -> Sim {
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_params(Params { air, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.take_outbox();
    s
}

#[test]
fn t2_without_air_time_is_as_set() {
    let mut s = connected_b(ax25::AirTime::Off);
    input_i(&mut s, 0, 0xF0, &[b'x'; 200]);
    assert_eq!(ack_delay(&mut s, 5000), Some(100));
}

#[test]
fn t2_follows_a_known_speed() {
    // 1200 bit/s: 200 bytes of info are 220 bytes on the air, 1.47 s; T2 = 1.25 x that + 50 ms
    let mut s = connected_b(ax25::AirTime::Rate(1200));
    input_i(&mut s, 0, 0xF0, &[b'x'; 200]);
    assert_eq!(ack_delay(&mut s, 5000), Some(1890));
    // a short frame after a long one: still long enough for a long next one
    input_i(&mut s, 1, 0xF0, b"short");
    assert_eq!(ack_delay(&mut s, 5000), Some(1890));
    input_i(&mut s, 2, 0xF0, b"short");
    assert_eq!(ack_delay(&mut s, 5000), Some(260));
}

#[test]
fn t2_learns_the_air_time_from_a_burst() {
    let mut s = connected_b(ax25::AirTime::Learn);
    // unknown speed: long enough for 256 bytes at 1200 bit/s
    input_i(&mut s, 0, 0xF0, &[b'x'; 200]);
    assert_eq!(ack_delay(&mut s, 5000), Some(2200));
    // a burst at 8000 bit/s: 220 bytes on the air take 220 ms, nothing sent in between
    for ns in 1..=4 {
        s.b.engine.advance(220);
        input_i(&mut s, ns, 0xF0, &[b'x'; 200]);
    }
    assert_eq!(ack_delay(&mut s, 5000), Some(330), "1.25 x 220 ms + 50 ms");
}

#[test]
fn t2_learns_nothing_from_frames_with_an_acknowledgement_between() {
    // one frame per transmission: the time between them includes B's own answer and is no
    // air time, so T2 does not grow with it
    let mut s = connected_b(ax25::AirTime::Learn);
    for ns in 0..6 {
        input_i(&mut s, ns, 0xF0, &[b'x'; 200]);
        assert_eq!(ack_delay(&mut s, 5000), Some(2200));
        s.b.engine.advance(500);
    }
}

#[test]
fn answers_to_single_frames() {
    let mut s = Sim::new(0, 0, test_params());
    // regression 0647ddd: DISC in the disconnected state is always answered with DM
    input_ctl(&mut s, 0x43, true);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::DM && !f.pf, "DISC without link and poll: DM");
    input_ctl(&mut s, 0x53, true);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::DM && f.pf, "DISC without link with poll: DM with final");

    input_ctl(&mut s, 0x3F, true);
    assert_eq!(s.b.connected, 1);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::UA);
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::UA);
    assert_eq!(s.b.resets, 0, "repeated SABM: UA, no link reset");
    // regression 0647ddd: an RR response from A: A has the UA, its next SABM is a link reset
    input_ctl(&mut s, 0x01, false);
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::UA);
    assert_eq!(s.b.resets, 1, "SABM after an RR from A: link reset");

    // regression 0647ddd: I field too long gets FRMR with Y
    input_i(&mut s, 0, 0xF0, &vec![b'x'; MAX_INFO + 1]);
    let f = last_of_b(&mut s).unwrap();
    assert_eq!(f.kind(), FrameKind::FRMR);
    assert_eq!(f.info.len(), 3);
    assert_eq!(f.info[2], 0x04);
    assert_eq!(s.b.rejects_to, 1);
}

#[test]
fn sabme_gets_frmr_with_version_2_0() {
    let mut s = Sim::new(0, 0, v20_params());
    input_ctl(&mut s, 0x7F, true);
    let f = last_of_b(&mut s).unwrap();
    assert_eq!(f.kind(), FrameKind::FRMR);
    assert_eq!(f.info, [0x7F, 0x00, 0x01]);
    assert_eq!(s.b.incoming, 0);
}

#[test]
fn sabm_to_link_call_that_is_not_own() {
    // a SABM to a call that has a link but is not an own call: DM and CONNECT REQUEST
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_own_calls(&[] as &[&str]);
    s.b.connect("DL1XYZ");
    s.b.engine.take_outbox();
    s.b.engine.input(
        &Frame {
            src: Callsign::parse("DL9ABC").unwrap(),
            dest: Callsign::parse(CALL_B).unwrap(),
            control: Control::U(Unnumbered::Sabm),
            pf: true,
            cmd: true,
            v2: true,
            ..Frame::default()
        }
        .encode(),
    );
    s.b.handle_events();
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::DM && f.pf);
    assert_eq!(f.dest.to_string(), "DL9ABC");
    assert_eq!(s.b.requests, 1);
}

/// Other parameters apply to a link that is up: the window, T3 (also where it was off) and the
/// tries. What the other station takes at most still limits the window.
#[test]
fn a_link_takes_other_parameters_over() {
    let quiet = Params { max_frame: 1, t3: 0, ..test_params() };
    let mut s = Sim::new(0, 0, quiet);
    s.a.connect(CALL_B);
    s.run_until(1_000);
    assert_eq!(s.a.info().unwrap().max_frame, 1);
    assert_eq!(s.a.engine.next_timeout(), None);

    s.a.engine.set_params(Params { max_frame: 5, t3: 20_000, ..quiet });
    assert_eq!(s.a.info().unwrap().max_frame, 5);
    assert_eq!(s.a.engine.next_timeout(), Some(20_000));
    let sent = s.a.sent;
    s.run_until(s.now + 21_000);
    assert!(s.a.sent > sent, "T3 asks");
    s.a.send(&make_data(3_000, 1));
    s.run_until(s.now + 20_000);
    assert!(s.b.received == make_data(3_000, 1));

    // one try is enough from now on
    s.a.engine.set_params(Params { n2: 1, min_outage: 0, ..quiet });
    assert_eq!(s.a.info().unwrap().max_frame, 1);
    s.loss_ab = 100;
    s.a.send(b"lost");
    s.run_until(s.now + 5_000);
    assert_eq!(s.a.reason, Some(Reason::LinkFailure));
}

#[test]
fn timers_and_next_timeout() {
    let mut e = new_engine(CALL_A, test_params());
    assert_eq!(e.next_timeout(), None);
    let h = e.connect(CALL_A, CALL_B).unwrap();
    // SABM, T1 = 2 x SRTT = 2 x 500 ms
    assert_eq!(e.take_outbox().len(), 1);
    assert_eq!(e.next_timeout(), Some(1000));
    e.tick(5_000);
    e.tick(5_999);
    assert!(e.take_outbox().is_empty());
    e.tick(6_000);
    let out = e.take_outbox();
    assert_eq!(Frame::decode(&out[0]).unwrap().kind(), FrameKind::SABM, "SABM again after T1");
    assert_eq!(e.link_info(h).unwrap().tries, 1);
    assert_eq!(e.connect(CALL_A, CALL_B), Err(ax25::ConnectError::Exists));
    assert_eq!(e.connect(CALL_A, "DG1FAZ-1"), Err(ax25::ConnectError::BadCall));
}

#[test]
fn digipeated_path() {
    // A connects B via the digipeater D; every frame is heard by the other two stations
    let p = test_params();
    let mut a = new_engine(CALL_A, p);
    let mut d = new_engine("DB0DIG", Params { digipeat: true, ..p });
    let mut b = new_engine(CALL_B, p);
    a.set_monitoring(true);
    let ha = a.connect(CALL_A, "DB0TST via DB0DIG").unwrap();
    let mut hb = 0;
    let mut got = Vec::new();
    let mut b_via = String::new();
    let mut a_sent = false;
    for _ in 0..1000 {
        for e in [&mut a, &mut d, &mut b] {
            e.advance(10);
        }
        let frames: Vec<(usize, Vec<u8>)> = [&mut a, &mut d, &mut b]
            .into_iter()
            .enumerate()
            .flat_map(|(i, e)| e.take_outbox().into_iter().map(move |f| (i, f)))
            .collect();
        for (from, f) in frames {
            for (i, e) in [&mut a, &mut d, &mut b].into_iter().enumerate() {
                if i != from {
                    e.input(&f);
                }
            }
        }
        for ev in b.take_events() {
            match ev.kind {
                EventKind::Incoming => {
                    hb = ev.handle;
                    b_via = ev.path.clone();
                    b.accept(hb);
                }
                EventKind::Data(x) => got.extend_from_slice(&x),
                _ => {}
            }
        }
        let a_events = a.take_events();
        if a_events.iter().any(|e| e.kind == EventKind::Connected) && !a_sent {
            a_sent = true;
            a.send_data(ha, b"via the digipeater");
        }
        for e in &a_events {
            if let EventKind::Monitor { frame, sent: false } = &e.kind {
                // frames from B reach A only after D has repeated them
                if frame.src.to_string() == CALL_B && frame.via.iter().all(|v| v.repeated) {
                    assert_eq!(via_to_string(&frame.via, true), "DB0DIG*");
                }
            }
        }
        for e in [&mut a, &mut d, &mut b] {
            e.process();
        }
        d.take_events();
    }
    assert_ne!(hb, 0, "B was asked");
    assert_eq!(b_via, "DG1FAZ-1 DB0DIG", "B answers on the reversed path");
    assert_eq!(got, b"via the digipeater");
    assert_eq!(a.link_info(ha).unwrap().state, State::InfoTransfer);
    assert!(d.link_info(1).is_none(), "the digipeater has no link");
}

#[test]
fn out_of_sequence_gets_rej_and_own_busy_rnr() {
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    last_of_b(&mut s);
    input_i(&mut s, 0, 0xF0, b"a");
    // 1 is lost: 2 is out of sequence, REJ response after T2
    input_i(&mut s, 2, 0xF0, b"c");
    assert!(s.b.engine.take_outbox().is_empty(), "no answer before T2");
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::REJ && !f.cmd && f.nr() == Some(1), "REJ 1 after T2");
    assert_eq!(s.b.info().unwrap().state, State::RejSent);
    // 1 comes again: V(R) moves past the collected 2
    input_i(&mut s, 1, 0xF0, b"b");
    assert_eq!(s.b.received, b"abc");
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::RR && f.nr() == Some(3), "RR 3 after T2");
    // the host takes nothing: own busy, the acknowledgement is RNR
    s.b.engine.set_host_room(s.b.handle, 0);
    s.b.engine.input(
        &Frame { pid: PID_TEXT, info: b"d".to_vec(), ..frame_a_to_b(3 << 1, true) }.encode(),
    );
    s.b.engine.process();
    assert_eq!(s.b.info().unwrap().state, State::DeviceBusy);
    s.b.engine.advance(100);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::RNR && f.nr() == Some(4), "RNR 4 in own busy");
    // the host takes the data: busy ends with an RR command with poll
    s.b.engine.set_host_room(s.b.handle, 10);
    s.b.engine.process();
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::RR && f.cmd && f.pf, "RR command with poll after busy");
    assert_eq!(s.b.info().unwrap().state, State::WaitAck, "waits for the final");
    s.b.handle_events();
    assert_eq!(s.b.received, b"abcd");
}

#[test]
fn own_busy_bounds_the_received_frames() {
    // the host takes nothing and A ignores the RNR: B keeps a bounded number of frames, the
    // rest is not acknowledged
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    last_of_b(&mut s);
    s.b.engine.set_host_room(s.b.handle, 0);
    let mut ns = 0;
    let mut acknowledged = 0usize;
    for n in 0..200u32 {
        let f = Frame { pid: PID_TEXT, info: vec![n as u8], ..frame_a_to_b(ns << 1, true) };
        s.b.engine.input(&f.encode());
        s.b.engine.process();
        s.b.engine.advance(100);
        let f = last_of_b(&mut s).unwrap();
        assert!(f.kind() == FrameKind::RNR && !f.cmd, "RNR response after T2");
        // A goes on with what B expects next
        if f.nr() != Some(ns) {
            acknowledged += 1;
        }
        ns = f.nr().unwrap();
    }
    s.b.handle_events();
    assert_eq!(s.b.rejects_to, 0, "no FRMR");
    assert!(s.b.received.is_empty());
    assert_eq!(acknowledged, 64, "frames taken in own busy");
    // the host takes the data: what was acknowledged, in order
    s.b.engine.set_host_room(s.b.handle, 1000);
    s.b.engine.process();
    s.b.handle_events();
    assert_eq!(s.b.received, (0..64).collect::<Vec<u8>>());
    let f = last_of_b(&mut s).unwrap();
    assert!(
        f.kind() == FrameKind::RR && f.cmd && f.pf && f.nr() == Some(ns),
        "RR command after busy"
    );
    assert_eq!(s.b.info().unwrap().state, State::WaitAck, "waits for the final");
    input_i(&mut s, ns, PID_TEXT, b"z");
    assert_eq!(s.b.received.len(), 65);
    assert_eq!(s.b.received.last(), Some(&b'z'));
}

#[test]
fn send_after_disc_is_refused() {
    // data handed over after the DISC would vanish when the UA comes
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.disconnect(s.b.handle, true);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::DISC);
    assert_eq!(s.b.info().unwrap().state, State::DisconnectRequest);
    assert!(!s.b.engine.send_data(s.b.handle, b"b"), "no data while disconnecting");
    assert_eq!(s.b.info().unwrap().unack, 0);
}

/// B's frames sent since the last call.
fn kinds_of_b(s: &mut Sim) -> Vec<FrameKind> {
    s.b.engine.take_outbox().iter().filter_map(|f| Frame::decode(f)).map(|f| f.kind()).collect()
}

#[test]
fn disconnect_request_survives_link_reset() {
    // B wants to disconnect after its data, A is busy and resets the link: nothing was
    // outstanding, so the data goes out on the link set up again (AX.25 2.2, C4.4), the
    // disconnect request stays and B sends the DISC once the data is acknowledged
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    input_i(&mut s, 0, PID_TEXT, b"a");
    // RNR response: A is busy, B's data waits
    input_ctl(&mut s, 0x05 | (1 << 5), false);
    assert!(s.b.engine.send_data(s.b.handle, b"waits"));
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    let sent: Vec<FrameKind> =
        s.b.engine
            .take_outbox()
            .iter()
            .filter_map(|f| Frame::decode(f))
            .map(|f| f.kind())
            .collect();
    assert!(!sent.contains(&FrameKind::DISC), "no DISC while data waits: {sent:?}");
    assert_eq!(s.b.info().unwrap().unack, 1);
    // A resets the link
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(s.b.resets, 1, "B reports LINK RESET fm");
    s.b.engine.process();
    s.b.handle_events();
    assert_eq!(kinds_of_b(&mut s), [FrameKind::UA, FrameKind::I], "UA to the reset, then data");
    // A acknowledges the data (RR response, N(R) 1)
    input_ctl(&mut s, 0x21, false);
    s.b.engine.process();
    assert_eq!(kinds_of_b(&mut s), [FrameKind::DISC], "the DISC follows the data");
    assert_eq!(s.b.info().unwrap().state, State::DisconnectRequest);
    input_ctl(&mut s, 0x73, false);
    assert!(s.b.disconnected, "link cleared after the UA");
    assert_eq!(s.b.reason, Some(Reason::Normal));
}

#[test]
fn disconnect_request_survives_an_frmr() {
    // as above, but A answers with FRMR, and B sets the link up again itself
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    input_i(&mut s, 0, PID_TEXT, b"a");
    input_ctl(&mut s, 0x05 | (1 << 5), false);
    assert!(s.b.engine.send_data(s.b.handle, b"waits"));
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    s.b.engine.take_outbox();
    s.b.engine.input(&Frame { info: vec![0, 0, 1], ..frame_a_to_b(0x97, false) }.encode());
    assert_eq!(kinds_of_b(&mut s), [FrameKind::SABM]);
    input_ctl(&mut s, 0x73, false);
    s.b.engine.process();
    assert_eq!(kinds_of_b(&mut s), [FrameKind::I], "the data");
    input_ctl(&mut s, 0x21, false);
    s.b.engine.process();
    assert_eq!(kinds_of_b(&mut s), [FrameKind::DISC], "the DISC follows the data");
}

#[test]
fn link_reset_keeps_unsent_data_when_all_is_acknowledged() {
    // A is busy, B's data waits unsent; A's SABM resets the link (AX.25 2.2, C4.4: the I frame
    // queue is discarded only when V(S) != V(A))
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    input_ctl(&mut s, 0x05, false);
    assert!(s.b.engine.send_data(s.b.handle, b"waits"));
    s.b.engine.process();
    assert!(!kinds_of_b(&mut s).contains(&FrameKind::I), "A is busy: nothing sent");
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(s.b.resets, 1);
    s.b.engine.process();
    let out: Vec<Frame> =
        s.b.engine.take_outbox().iter().filter_map(|f| Frame::decode(f)).collect();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].kind(), FrameKind::UA);
    assert_eq!(
        (out[1].kind(), out[1].ns(), out[1].info.as_slice()),
        (FrameKind::I, Some(0), &b"waits"[..])
    );
}

#[test]
fn sabm_while_disconnecting_gets_dm() {
    // B's DISC and A's SABM cross: both end the link, B answers with DM (AX.25 2.2, 6.3.6.2),
    // not with UA, after which A would think it is connected
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.disconnect(s.b.handle, true);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::DISC);
    input_ctl(&mut s, 0x3F, true);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::DM && f.pf && !f.cmd, "DM with final: {f:?}");
    assert!(s.b.disconnected);
    assert_eq!(s.b.reason, Some(Reason::Normal));
    assert!(s.b.info().is_none(), "link gone");
    // both stations disconnecting at the same time still end with UA
    let mut s = Sim::new(0, 0, test_params());
    s.a.connect(CALL_B);
    s.run_until(2000);
    s.a.engine.disconnect(s.a.handle, true);
    s.b.engine.disconnect(s.b.handle, true);
    s.run_until(5000);
    assert_eq!((s.a.reason, s.b.reason), (Some(Reason::Normal), Some(Reason::Normal)));
}

#[test]
fn dm_without_final_does_not_refuse_the_connect() {
    // after a SABM with poll only a DM with final refuses (AX.25 2.2, 6.3.6.3)
    let mut s = Sim::new(0, 0, test_params());
    s.b.connect(CALL_A);
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::SABM && f.pf);
    input_ctl(&mut s, 0x0F, false);
    assert!(!s.b.disconnected, "unsolicited DM ignored");
    assert_eq!(s.b.info().unwrap().state, State::LinkSetup);
    input_ctl(&mut s, 0x1F, false);
    assert!(s.b.disconnected, "DM with final refuses");
    assert_eq!(s.b.reason, Some(Reason::Busy));
    // a V1 station sets no final: its DM refuses
    let mut s = Sim::new(0, 0, test_params());
    s.b.connect(CALL_A);
    s.b.engine.input(&Frame { v2: false, ..frame_a_to_b(0x0F, false) }.encode());
    s.b.handle_events();
    assert_eq!(s.b.reason, Some(Reason::Busy));
}

#[test]
fn test_frames_are_answered() {
    // AX.25 2.2, 4.3.3.8: a TEST command gets a TEST response with its information field
    let mut s = Sim::new(0, 0, test_params());
    let test =
        |ctl: u8, cmd: bool, info: &[u8]| Frame { info: info.to_vec(), ..frame_a_to_b(ctl, cmd) };
    s.b.engine.input(&test(0xF3, true, b"ping").encode());
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.cmd, f.pf), (FrameKind::TEST, false, true), "without link");
    assert_eq!((f.dest.to_string().as_str(), f.info.as_slice()), (CALL_A, &b"ping"[..]));
    assert_eq!(s.b.incoming, 0);
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.take_outbox();
    s.b.engine.input(&test(0xE3, true, b"on link").encode());
    s.b.handle_events();
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.pf, f.info.as_slice()), (FrameKind::TEST, false, &b"on link"[..]));
    // too long to return: a response without information field
    s.b.engine.input(&test(0xE3, true, &[b'x'; MAX_INFO + 1]).encode());
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::TEST && f.info.is_empty());
    // a response gets no answer
    s.b.engine.input(&test(0xF3, false, b"pong").encode());
    assert!(s.b.engine.take_outbox().is_empty());
    s.b.handle_events();
    assert_eq!(s.b.rejects_to, 0);
    assert_eq!(s.b.info().unwrap().state, State::InfoTransfer, "link unchanged");
}

#[test]
fn a_test_frame_comes_back() {
    let mut s = Sim::new(0, 0, test_params());
    assert!(s.a.engine.send_test("no call", CALL_B, b"").is_none());
    let mark = s.a.engine.send_test(CALL_A, CALL_B, b"ping 1").unwrap();
    assert!(!s.a.engine.is_out(mark));
    let sent = s.a.engine.take_outbox().pop().unwrap();
    let f = Frame::decode(&sent).unwrap();
    assert_eq!((f.kind(), f.cmd, f.pf), (FrameKind::TEST, true, true));
    s.b.engine.input(&sent);
    let back = last_of_b(&mut s).unwrap();
    assert_eq!((back.kind(), back.cmd, back.pf), (FrameKind::TEST, false, true));
    assert_eq!((back.dest, back.src, back.info.as_slice()), (f.src, f.dest, &b"ping 1"[..]));
    // the answer gets none, though there is no link
    s.a.engine.input(&back.encode());
    assert!(s.a.engine.take_outbox().is_empty());
}

#[test]
fn xid_gets_frmr_and_the_link_stays_with_version_2_0() {
    // AX.25 2.2, 6.3.2: a station before 2.2 answers XID with FRMR, the other station then uses
    // the 2.0 parameters; the link must not wait in the frame reject state
    let mut s = Sim::new(0, 0, v20_params());
    let xid = |ctl: u8| Frame { info: vec![0x82, 0x80, 0x00, 0x00], ..frame_a_to_b(ctl, true) };
    // without link: DM to a poll, nothing otherwise
    s.b.engine.input(&xid(0xBF).encode());
    let f = last_of_b(&mut s).unwrap();
    assert!(f.kind() == FrameKind::DM && f.pf);
    s.b.engine.input(&xid(0xAF).encode());
    assert!(s.b.engine.take_outbox().is_empty());
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.take_outbox();
    s.b.engine.input(&xid(0xBF).encode());
    s.b.handle_events();
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.cmd, f.pf), (FrameKind::FRMR, false, true));
    assert_eq!(f.info, [0xBF, 0x00, 0x01]);
    assert_eq!(s.b.rejects_to, 0, "no FRAME REJECT reported");
    assert_eq!(s.b.info().unwrap().state, State::InfoTransfer);
    input_i(&mut s, 0, PID_TEXT, b"data");
    assert_eq!(s.b.received, b"data", "I frames still taken");
}

/// A SABM from A to B with the call bytes of `src` and `dest` (6 characters each, as on the
/// air) put in unchecked.
fn raw_sabm(src: &[u8; 6], dest: &[u8; 6]) -> Vec<u8> {
    let mut raw = frame_a_to_b(0x3F, true).encode();
    for n in 0..6 {
        raw[n] = dest[n] << 1;
        raw[7 + n] = src[n] << 1;
    }
    raw
}

#[test]
fn frames_with_invalid_calls_are_only_monitored() {
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_monitoring(true);
    let odd: [(&[u8; 6], &[u8; 6]); 4] = [
        // a blank inside: "A B" would be call A via B
        (b"A B   ", b"DB0TST"),
        // lower case: another link than DG1FAZ for the engine
        (b"dg1faz", b"DB0TST"),
        // a line break forges a monitor line
        (b"DG\nFAZ", b"DB0TST"),
        (b"DG1FAZ", b"DB0T\x01T"),
    ];
    for (src, dest) in odd {
        s.b.engine.input(&raw_sabm(src, dest));
        s.b.engine.process();
        assert!(s.b.engine.take_outbox().is_empty(), "no answer to {src:?} > {dest:?}");
        let events = s.b.engine.take_events();
        assert_eq!(events.len(), 1, "only the monitor: {events:?}");
        let EventKind::Monitor { frame, sent: false } = &events[0].kind else {
            panic!("{events:?}")
        };
        assert!(!frame.src.is_valid() || !frame.dest.is_valid());
        let shown = format!("{} > {}", frame.src, frame.dest);
        assert!(shown.chars().all(|c| (' '..='~').contains(&c)), "{shown:?}");
    }
    // the same frame with valid calls connects
    s.b.engine.input(&raw_sabm(b"DG1FAZ", b"DB0TST"));
    s.b.handle_events();
    assert_eq!(s.b.incoming, 1);
}

// ---------------------------------------------------------------------------------------------
// DAMA: A is the master (its frames carry the DAMA bit), B the slave under test

/// A frame of the master A to B.
fn dama_to_b(s: &mut Sim, ctl: u8, cmd: bool, info: &[u8]) {
    let f = Frame { pid: 0xF0, info: info.to_vec(), dama: true, ..frame_a_to_b(ctl, cmd) };
    s.b.engine.input(&f.encode());
    s.b.engine.process();
    s.b.handle_events();
}

/// B's frames since the last call.
fn out_of_b(s: &mut Sim) -> Vec<Frame> {
    s.b.engine.take_outbox().iter().filter_map(|f| Frame::decode(f)).collect()
}

/// B connected by the master's SABM, with data of its own waiting.
fn dama_slave() -> Sim {
    let mut s = Sim::new(0, 0, test_params());
    dama_to_b(&mut s, 0x3F, true, b"");
    assert_eq!(s.b.connected, 1, "B connected");
    assert_eq!(out_of_b(&mut s).len(), 1, "UA at once");
    assert!(s.b.info().unwrap().dama, "B is a DAMA slave");
    s
}

fn quiet(s: &mut Sim, ms: u32) -> usize {
    let mut n = 0;
    for _ in 0..ms / 10 {
        s.b.engine.advance(10);
        s.b.engine.process();
        n += s.b.engine.take_outbox().len();
    }
    n
}

#[test]
fn dama_slave_sends_only_when_polled() {
    let mut s = dama_slave();
    for d in [b"one", b"two", b"thr"] {
        s.b.engine.send_data(s.b.handle, d);
    }
    s.b.engine.process();
    assert_eq!(quiet(&mut s, 60_000), 0, "no frame, no poll of its own within a minute");
    // the master polls: RR with final first, then the I frames without poll
    dama_to_b(&mut s, 0x11, true, b"");
    let out = out_of_b(&mut s);
    assert_eq!(out.len(), 4);
    assert!(out[0].kind() == FrameKind::RR && !out[0].cmd && out[0].pf, "RR F first");
    for (n, f) in out[1..].iter().enumerate() {
        assert!(
            f.kind() == FrameKind::I && f.cmd && !f.pf && f.ns() == Some(n as u8),
            "I {n} without P"
        );
        assert!(!f.dama, "a slave does not mark its frames");
    }
    // nothing more until the next poll, even without an acknowledgement
    assert_eq!(quiet(&mut s, 60_000), 0);
}

#[test]
fn dama_slave_acknowledges_in_the_answer_to_the_poll() {
    let mut s = dama_slave();
    dama_to_b(&mut s, 0x00, true, b"a");
    dama_to_b(&mut s, 0x02, true, b"b");
    assert_eq!(s.b.received, b"ab");
    assert_eq!(quiet(&mut s, 10_000), 0, "no RR after T2");
    dama_to_b(&mut s, 0x11, true, b"");
    let out = out_of_b(&mut s);
    assert_eq!(out.len(), 1);
    assert!(out[0].kind() == FrameKind::RR && out[0].pf && out[0].nr() == Some(2), "RR F 2");
}

#[test]
fn dama_master_poll_repeats_what_it_has_not_got() {
    let mut s = dama_slave();
    for d in [b"one", b"two", b"thr"] {
        s.b.engine.send_data(s.b.handle, d);
    }
    dama_to_b(&mut s, 0x11, true, b"");
    assert_eq!(out_of_b(&mut s).len(), 4);
    // the master got only "one": its next poll acknowledges 1, B sends 1 and 2 again
    dama_to_b(&mut s, 0x31, true, b"");
    let out = out_of_b(&mut s);
    assert!(out[0].kind() == FrameKind::RR && out[0].pf);
    let ns: Vec<u8> = out[1..].iter().map(|f| f.ns().unwrap()).collect();
    assert_eq!(ns, [1, 2]);
    assert_eq!(s.b.info().unwrap().unack, 2);
}

#[test]
fn dama_master_poll_with_an_i_frame_repeats_what_it_has_not_got() {
    let mut s = dama_slave();
    for d in [b"one", b"two", b"thr"] {
        s.b.engine.send_data(s.b.handle, d);
    }
    dama_to_b(&mut s, 0x11, true, b"");
    assert_eq!(out_of_b(&mut s).len(), 4);
    // the master got only "one" and polls with an I frame of its own: N(S) 0, N(R) 1, P
    dama_to_b(&mut s, 0x30, true, b"x");
    assert_eq!(s.b.received, b"x");
    let out = out_of_b(&mut s);
    assert!(out[0].kind() == FrameKind::RR && !out[0].cmd && out[0].pf && out[0].nr() == Some(1));
    let ns: Vec<u8> = out[1..].iter().map(|f| f.ns().unwrap()).collect();
    assert_eq!(ns, [1, 2], "{out:?}");
    assert_eq!(s.b.info().unwrap().unack, 2);
}

#[test]
fn dama_ends_when_the_master_is_silent() {
    let mut s = dama_slave();
    s.b.engine.send_data(s.b.handle, b"one");
    s.b.engine.process();
    assert_eq!(quiet(&mut s, 179_000), 0, "held while the master may still poll");
    // after 3 minutes: plain AX.25 again, T1 expires at once; the port stays held 2 s more
    let mut out = Vec::new();
    for _ in 0..300 {
        s.b.engine.advance(10);
        s.b.engine.process();
        out.extend(out_of_b(&mut s));
    }
    assert!(!s.b.info().unwrap().dama);
    assert!(!out.is_empty() && out[0].cmd && out[0].pf, "own poll after DAMA ended");
}

#[test]
fn a_frame_without_the_dama_bit_ends_dama() {
    let mut s = dama_slave();
    s.b.engine.send_data(s.b.handle, b"one");
    s.b.engine.process();
    assert!(out_of_b(&mut s).is_empty());
    // a plain RR: B is no slave any more, the port is free 2 s after the last DAMA frame
    input_ctl(&mut s, 0x01, false);
    assert!(!s.b.info().unwrap().dama);
    assert!(s.b.engine.dama(), "the port is still held");
    assert!(out_of_b(&mut s).is_empty(), "still held");
    assert_eq!(s.b.engine.next_timeout(), Some(2000), "until the hold ends");
    let mut out = Vec::new();
    for _ in 0..250 {
        s.b.engine.advance(10);
        s.b.engine.process();
        out.extend(out_of_b(&mut s));
    }
    assert!(out.iter().any(|f| f.kind() == FrameKind::I), "sent without a poll");
    assert!(!s.b.engine.dama());
}

#[test]
fn dama_slave_connects_and_disconnects() {
    // B connects to the master: SABM with poll as long as it knows of no DAMA
    let mut s = Sim::new(0, 0, test_params());
    s.b.connect(CALL_A);
    s.b.engine.process();
    let out = out_of_b(&mut s);
    assert!(out[0].kind() == FrameKind::SABM && out[0].pf);
    dama_to_b(&mut s, 0x73, false, b"");
    assert_eq!(s.b.connected, 1);
    assert!(s.b.info().unwrap().dama, "UA of the master makes B a slave");
    // DISC without poll, sent when polled
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    assert!(out_of_b(&mut s).is_empty(), "DISC waits for the poll");
    dama_to_b(&mut s, 0x11, true, b"");
    let out = out_of_b(&mut s);
    let disc = out.iter().find(|f| f.kind() == FrameKind::DISC).expect("DISC");
    assert!(!disc.pf, "DISC without poll");
    dama_to_b(&mut s, 0x63, false, b"");
    assert!(s.b.disconnected);
}

fn dama_transfer(loss: u32) {
    let mut s = Sim::new(loss, loss, test_params());
    s.dama_poll = 1000;
    s.a.send(&make_data(6000, 1));
    s.b.send(&make_data(6000, 2));
    s.b.connect(CALL_A);
    let mut disc_sent = false;
    while s.now < 3600 * 1000 {
        s.step();
        if !disc_sent && s.a.received == s.b.to_send && s.b.received == s.a.to_send {
            disc_sent = true;
            s.b.engine.disconnect(s.b.handle, false);
        }
        if s.a.disconnected && s.b.disconnected {
            break;
        }
    }
    eprintln!("{} s simulated, frames A {}, B {}", s.now / 1000, s.a.sent, s.b.sent);
    assert!(s.b_dama, "B was a slave");
    assert!(s.b.received == s.a.to_send, "B received all");
    assert!(s.a.received == s.b.to_send, "A received all");
    assert!(s.a.disconnected && s.b.disconnected, "both disconnected");
    assert_eq!(s.b_unpolled, 0, "B sent only when polled");
    assert_eq!(s.b_polls, 0, "B never polled");
}

#[test]
fn dama_transfer_clean() {
    dama_transfer(0);
}

#[test]
fn dama_transfer_lossy() {
    dama_transfer(15);
}

/// The frames B sends since the last call.
fn sent_by_b(s: &mut Sim) -> Vec<Frame> {
    s.b.engine.take_outbox().iter().filter_map(|f| Frame::decode(f)).collect()
}

/// An I frame from A that the host of B does not take (no room).
fn input_i_no_room(s: &mut Sim, ns: u8, info: &[u8]) {
    let f = Frame { pid: PID_TEXT, info: info.to_vec(), ..frame_a_to_b(ns << 1, true) };
    s.b.engine.input(&f.encode());
    s.b.engine.set_host_room(s.b.handle, 0);
}

#[test]
fn a_waiting_rej_goes_out_before_i_frames() {
    // 0 is lost: the REJ waits for T2; data to send must not replace it by an I frame
    let mut s = connected_b(ax25::AirTime::Off);
    input_i(&mut s, 1, PID_TEXT, b"b");
    assert!(s.b.engine.send_data(s.b.handle, b"data"));
    s.b.engine.process();
    let f = sent_by_b(&mut s);
    assert_eq!(f.len(), 2, "REJ and I frame: {f:?}");
    assert!(
        f[0].kind() == FrameKind::REJ && !f[0].cmd && !f[0].pf && f[0].nr() == Some(0),
        "REJ 0 first"
    );
    assert!(f[1].kind() == FrameKind::I && f[1].ns() == Some(0));
}

#[test]
fn own_busy_is_announced_with_rnr() {
    // the acknowledgement went with an I frame, then the host takes nothing: RNR after T2
    let mut s = connected_b(ax25::AirTime::Off);
    input_i_no_room(&mut s, 0, b"a");
    assert!(s.b.engine.send_data(s.b.handle, b"data"));
    s.b.engine.process();
    let f = sent_by_b(&mut s);
    assert!(
        f.len() == 1 && f[0].kind() == FrameKind::I && f[0].nr() == Some(1),
        "I frame acknowledges"
    );
    assert_eq!(s.b.info().unwrap().state, State::DeviceBusy);
    s.b.engine.advance(100);
    let f = sent_by_b(&mut s);
    assert!(
        f.len() == 1 && f[0].kind() == FrameKind::RNR && !f[0].cmd && f[0].nr() == Some(1),
        "{f:?}"
    );
}

#[test]
fn data_before_a_dm_reaches_the_host() {
    // I frame and DM in one batch, before the host has been given anything
    let mut s = connected_b(ax25::AirTime::Off);
    let i = Frame { pid: PID_TEXT, info: b"last".to_vec(), ..frame_a_to_b(0, true) };
    s.b.engine.input(&i.encode());
    s.b.engine.input(&frame_a_to_b(0x0F, false).encode());
    s.b.handle_events();
    assert!(s.b.disconnected);
    assert_eq!(s.b.received, b"last");
}

#[test]
fn data_kept_in_own_busy_reaches_the_host_on_link_failure() {
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_params(Params { n2: 2, min_outage: 0, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    input_i_no_room(&mut s, 0, b"kept");
    s.b.engine.process();
    s.b.handle_events();
    assert!(s.b.received.is_empty());
    // T3 polls, T1 repeats until N2
    for _ in 0..300 {
        s.b.engine.advance(1000);
        s.b.engine.process();
    }
    s.b.handle_events();
    assert_eq!(s.b.reason, Some(Reason::LinkFailure));
    assert_eq!(s.b.received, b"kept");
}

#[test]
fn own_busy_ending_with_a_poll_waits_for_its_final() {
    // the RR poll at the end of own busy: I frames only after the final, and only once
    let mut s = connected_b(ax25::AirTime::Off);
    input_i_no_room(&mut s, 0, b"a");
    s.b.engine.process();
    s.b.engine.advance(200);
    sent_by_b(&mut s);
    s.b.engine.set_host_room(s.b.handle, 10);
    s.b.engine.process();
    let mut f = sent_by_b(&mut s);
    assert!(f.len() == 1 && f[0].kind() == FrameKind::RR && f[0].cmd && f[0].pf, "{f:?}");
    // data before the final, which does not acknowledge it
    assert!(s.b.engine.send_data(s.b.handle, b"data"));
    s.b.engine.process();
    f.extend(sent_by_b(&mut s));
    input_ctl(&mut s, 0x11, false);
    s.b.engine.process();
    f.extend(sent_by_b(&mut s));
    let i: Vec<u8> =
        f.iter().filter(|f| f.kind() == FrameKind::I).map(|f| f.ns().unwrap()).collect();
    assert_eq!(i, [0], "{f:?}");
}

/// B with a burst of four frames of 200 bytes outstanding.
fn b_with_a_burst() -> Sim {
    let mut s = Sim::new(0, 0, Params { max_frame: 4, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    for _ in 0..4 {
        assert!(s.b.engine.send_data(s.b.handle, &[b'x'; 200]));
    }
    assert_eq!(i_frames_of_b(&mut s), [0, 1, 2, 3]);
    s
}

/// The N(S) of the I frames B sends now.
fn i_frames_of_b(s: &mut Sim) -> Vec<u8> {
    s.b.engine.process();
    out_of_b(s).iter().filter(|f| f.kind() == FrameKind::I).map(|f| f.ns().unwrap()).collect()
}

/// Lets T1 of B expire: it polls.
fn poll_of_b(s: &mut Sim) {
    let mut f = Vec::new();
    for _ in 0..600 {
        s.b.engine.advance(100);
        f = out_of_b(s);
        if !f.is_empty() {
            break;
        }
    }
    assert!(f.len() == 1 && f[0].kind() == FrameKind::RR && f[0].cmd && f[0].pf, "{f:?}");
}

#[test]
fn a_second_final_sends_nothing_again() {
    // the other station got the channel only after two polls and answers both
    let mut s = b_with_a_burst();
    poll_of_b(&mut s);
    poll_of_b(&mut s);
    input_ctl(&mut s, 0x11, false);
    assert_eq!(i_frames_of_b(&mut s), [0, 1, 2, 3]);
    input_ctl(&mut s, 0x11, false);
    assert!(i_frames_of_b(&mut s).is_empty(), "sent again by the second final");
    // its N(R) still counts, and T1 still runs for the rest
    input_ctl(&mut s, 0x51, false);
    assert!(i_frames_of_b(&mut s).is_empty());
    assert_eq!(s.b.info().unwrap().unack, 2);
    poll_of_b(&mut s);
    input_ctl(&mut s, 0x51, false);
    assert_eq!(i_frames_of_b(&mut s), [2, 3]);
    input_ctl(&mut s, 0x81, false);
    assert_eq!((s.b.info().unwrap().unack, s.b.rejects_to), (0, 0));
}

#[test]
fn a_rej_with_final_without_a_poll_sends_the_first_frame_again() {
    let mut s = b_with_a_burst();
    input_ctl(&mut s, 0x39, false);
    assert_eq!(i_frames_of_b(&mut s), [1]);
}

#[test]
fn an_i_frame_poll_with_nothing_outstanding_is_acknowledged() {
    // T3 poll, then data while waiting; T1 polls with the I frame, the final acknowledges it
    let mut s = connected_b(ax25::AirTime::Off);
    s.b.engine.advance(180_000);
    let f = sent_by_b(&mut s);
    assert!(f.len() == 1 && f[0].kind() == FrameKind::RR && f[0].pf, "{f:?}");
    assert!(s.b.engine.send_data(s.b.handle, b"hi"));
    s.b.engine.process();
    assert!(sent_by_b(&mut s).is_empty(), "nothing while the poll waits");
    s.b.engine.advance(1000);
    let f = sent_by_b(&mut s);
    assert!(
        f.len() == 1 && f[0].kind() == FrameKind::I && f[0].pf && f[0].ns() == Some(0),
        "{f:?}"
    );
    input_ctl(&mut s, 0x31, false);
    s.b.engine.process();
    assert!(sent_by_b(&mut s).is_empty(), "not sent again");
    assert_eq!(s.b.info().unwrap().unack, 0);
}

#[test]
fn an_i_frame_polls_only_if_it_is_the_last_one() {
    // LinBPQ would keep the older one and take it for a new one eight frames later
    let mut s = connected_b(ax25::AirTime::Off);
    for text in [b"one", b"two"] {
        assert!(s.b.engine.send_data(s.b.handle, text));
    }
    assert_eq!(i_frames_of_b(&mut s), [0, 1]);
    poll_of_b(&mut s);
    // the final acknowledges the first: the second is the last one
    input_ctl(&mut s, 0x31, false);
    assert_eq!(i_frames_of_b(&mut s), [1]);
    s.b.engine.advance(1000);
    let f = sent_by_b(&mut s);
    assert!(
        f.len() == 1 && f[0].kind() == FrameKind::I && f[0].pf && f[0].ns() == Some(1),
        "{f:?}"
    );
}

#[test]
fn a_ui_poll_in_frame_reject_gets_the_frmr() {
    let mut s = connected_b(ax25::AirTime::Off);
    // an unknown U frame (not XID, which leaves the link as it is)
    input_ctl(&mut s, 0x27, true);
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::FRMR);
    let ui = Frame { pid: PID_TEXT, ..frame_a_to_b(0x13, true) };
    s.b.engine.input(&ui.encode());
    let f = last_of_b(&mut s).unwrap();
    assert_eq!(f.kind(), FrameKind::FRMR, "{f:?}");
    assert_eq!(s.b.info().unwrap().state, State::FrameReject);
}

#[test]
fn no_acknowledgement_after_an_frmr() {
    // an I frame waits for its RR (T2); then an S frame with info: FRMR, and no RR after it
    let mut s = connected_b(ax25::AirTime::Off);
    input_i(&mut s, 0, PID_TEXT, b"a");
    let bad = Frame { info: b"x".to_vec(), ..frame_a_to_b(0x01, true) };
    s.b.engine.input(&bad.encode());
    assert_eq!(last_of_b(&mut s).unwrap().kind(), FrameKind::FRMR);
    s.b.engine.advance(500);
    let f = sent_by_b(&mut s);
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn the_round_trip_over_digipeaters_survives_the_ua() {
    // T1 of a link over 3 digipeaters starts at 4 x F and stays near it after the UA
    let mut s = Sim::new(0, 0, test_params());
    s.b.connect("DG1FAZ-1 DIGI1 DIGI2 DIGI3");
    let t1 = s.b.info().unwrap().t1;
    assert_eq!(t1, 2 * 4 * 500);
    s.b.engine.take_outbox();
    input_ctl(&mut s, 0x73, false);
    assert_eq!(s.b.connected, 1);
    assert!(s.b.engine.send_data(s.b.handle, b"x"));
    s.b.engine.process();
    s.b.engine.take_outbox();
    s.b.engine.advance(1000);
    input_ctl(&mut s, 0x21, false);
    let t1 = s.b.info().unwrap().t1;
    assert!(t1 > 3000, "T1 {t1} ms");
}

#[test]
fn a_disc_without_answer_ends_the_link_after_n2_tries() {
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_params(Params { n2: 3, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.take_outbox();
    s.b.engine.disconnect(s.b.handle, true);
    let mut discs = 0;
    for _ in 0..3000 {
        s.b.engine.advance(10);
        s.b.engine.process();
        discs += sent_by_b(&mut s).iter().filter(|f| f.kind() == FrameKind::DISC).count();
    }
    s.b.handle_events();
    assert_eq!(discs, 3, "N2 DISCs");
    assert_eq!(s.b.reason, Some(Reason::Normal));
    assert!(s.b.info().is_none());
}

#[test]
fn a_disc_before_the_host_answers_the_connect() {
    let mut e = new_engine(CALL_B, test_params());
    e.input(&frame_a_to_b(0x3F, true).encode());
    e.input(&frame_a_to_b(0x53, true).encode());
    let f = decoded(&mut e);
    assert!(f.len() == 1 && f[0].kind() == FrameKind::DM && f[0].pf, "{f:?}");
    let ev: Vec<EventKind> = e.take_events().into_iter().map(|ev| ev.kind).collect();
    assert_eq!(ev, [EventKind::Incoming, EventKind::Disconnected(Reason::Normal)]);
    // the host answers late: no UA to a station that has gone
    e.accept(1);
    assert!(e.take_outbox().is_empty());
    assert!(e.link_info(1).is_none());
}

#[test]
fn t1_follows_a_round_trip_longer_than_t1() {
    // every burst is acknowledged after 3 s (the final of a poll comes after that), T1 starts
    // at 1 s: T1 grows until the bursts go without a poll
    let mut s = connected_b(ax25::AirTime::Off);
    let mut polls = Vec::new();
    for n in 0..10u8 {
        assert!(s.b.engine.send_data(s.b.handle, b"data"));
        s.b.engine.process();
        s.b.engine.take_outbox();
        let mut polled = false;
        for _ in 0..300 {
            s.b.engine.advance(10);
            polled |= sent_by_b(&mut s).iter().any(|f| f.cmd && f.pf);
        }
        let nr = (n + 1) & 7;
        input_ctl(&mut s, (nr << 5) | 0x01, false);
        if polled {
            input_ctl(&mut s, (nr << 5) | 0x11, false);
        }
        s.b.engine.process();
        s.b.engine.take_outbox();
        polls.push(polled);
    }
    assert!(polls[0], "the first burst is polled");
    assert!(polls[6..].iter().all(|p| !p), "{polls:?}");
    assert!(s.b.info().unwrap().t1 > 3000);
}

#[test]
fn own_busy_ending_during_a_poll_does_not_poll_again() {
    let mut s = connected_b(ax25::AirTime::Off);
    input_i_no_room(&mut s, 0, b"a");
    assert!(s.b.engine.send_data(s.b.handle, b"data"));
    s.b.engine.process();
    // T1 expires: RNR command with poll
    s.b.engine.advance(20_000);
    let f = sent_by_b(&mut s);
    let poll = f.last().unwrap();
    assert!(poll.kind() == FrameKind::RNR && poll.cmd && poll.pf, "{f:?}");
    assert_eq!(s.b.info().unwrap().state, State::WaitAckDeviceBusy);
    // busy ends while the poll is outstanding: RR response, no second poll
    s.b.engine.set_host_room(s.b.handle, 10);
    s.b.engine.process();
    let f = sent_by_b(&mut s);
    assert!(f.len() == 1 && f[0].kind() == FrameKind::RR && !f[0].cmd && !f[0].pf, "{f:?}");
    assert_eq!(s.b.info().unwrap().state, State::WaitAck);
}

#[test]
fn a_waiting_rej_is_the_poll() {
    // T2 longer than T1: T1 expires while the REJ waits; the RR poll must not replace it, the
    // poll is the REJ command
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_params(Params { t2: 5000, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    // long enough for a poll with RR, not with the I frame
    assert!(s.b.engine.send_data(s.b.handle, &[b'x'; 100]));
    s.b.engine.process();
    s.b.engine.take_outbox();
    input_i(&mut s, 1, PID_TEXT, b"b");
    s.b.engine.take_outbox();
    s.b.engine.advance(1000);
    let f = sent_by_b(&mut s);
    assert_eq!(f.len(), 1, "one frame: {f:?}");
    assert!(
        f[0].kind() == FrameKind::REJ && f[0].cmd && f[0].pf && f[0].nr() == Some(0),
        "REJ 0 with P"
    );
}

/// B has a normal link to A and a slave link to a DAMA master; the frame 0 from A is lost and
/// the REJ waits for T2. T1 of the link to A expires `expiries` times while the master holds
/// the port (a link keeps only its latest frame then); `missing_arrives`: 0 comes before the
/// master's poll releases the port. The frames B sends to A then.
fn rej_on_a_port_held_by_dama(expiries: u32, missing_arrives: bool) -> Vec<Frame> {
    let mut e = Engine::new();
    e.set_params(Params { t2: 5000, ..test_params() });
    e.set_own_calls(&[CALL_B]);
    let from = |src: &str, ctl: u8, dama: bool| Frame {
        src: Callsign::parse(src).unwrap(),
        dest: Callsign::parse(CALL_B).unwrap(),
        control: Control::from_byte(ctl),
        pf: ctl & 0x10 != 0,
        cmd: true,
        v2: true,
        dama,
        ..Frame::default()
    };
    let i_frame =
        |ns: u8| Frame { pid: PID_TEXT, info: vec![b'a' + ns], ..from(CALL_A, ns << 1, false) };
    let accept = |e: &mut Engine, f: Frame| {
        e.input(&f.encode());
        let ev = e.take_events();
        let h = ev.iter().find(|ev| ev.kind == EventKind::Incoming).unwrap().handle;
        e.accept(h);
        e.take_outbox();
        h
    };
    let a = accept(&mut e, from(CALL_A, 0x3F, false));
    assert!(e.send_data(a, &[b'x'; 100]));
    e.process();
    e.take_outbox();
    e.input(&i_frame(1).encode());
    e.process();
    assert!(e.take_outbox().is_empty());
    accept(&mut e, from("DB0MST", 0x3F, true));
    assert!(e.dama(), "the master holds the port");
    for _ in 0..expiries {
        e.advance(1000);
        e.process();
    }
    if missing_arrives {
        e.input(&i_frame(0).encode());
        e.process();
    }
    assert!(e.take_outbox().is_empty(), "nothing while the port is held");
    // the master's poll releases the port
    e.input(&from("DB0MST", 0x11, true).encode());
    e.process();
    e.take_outbox()
        .iter()
        .filter_map(|r| Frame::decode(r))
        .filter(|f| f.dest == Callsign::parse(CALL_A).unwrap())
        .collect()
}

#[test]
fn a_waiting_rej_survives_a_port_held_by_dama() {
    for expiries in [1, 5] {
        let f = rej_on_a_port_held_by_dama(expiries, false);
        assert_eq!(f.len(), 1, "{expiries} x T1: {f:?}");
        assert!(
            f[0].kind() == FrameKind::REJ && f[0].cmd && f[0].pf && f[0].nr() == Some(0),
            "{f:?}"
        );
    }
}

#[test]
fn a_held_rej_is_dropped_when_the_frame_has_come() {
    // 0 came while the port was held: V(R) is past 1 (collected), the poll is RR
    let f = rej_on_a_port_held_by_dama(1, true);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].kind() == FrameKind::RR && f[0].cmd && f[0].pf && f[0].nr() == Some(2), "{f:?}");
}

#[test]
fn a_waiting_rej_goes_out_before_a_poll_with_an_i_frame() {
    // as above, with a short frame: the poll is that I frame with P
    let mut s = Sim::new(0, 0, test_params());
    s.b.engine.set_params(Params { t2: 5000, ..test_params() });
    input_ctl(&mut s, 0x3F, true);
    assert!(s.b.engine.send_data(s.b.handle, b"short"));
    s.b.engine.process();
    s.b.engine.take_outbox();
    input_i(&mut s, 1, PID_TEXT, b"b");
    s.b.engine.take_outbox();
    s.b.engine.advance(1000);
    let f = sent_by_b(&mut s);
    assert_eq!(f.len(), 2, "REJ and poll: {f:?}");
    assert!(
        f[0].kind() == FrameKind::REJ && !f[0].cmd && !f[0].pf && f[0].nr() == Some(0),
        "REJ 0 first"
    );
    assert!(
        f[1].kind() == FrameKind::I && f[1].cmd && f[1].pf && f[1].ns() == Some(0),
        "then the I poll"
    );
}

// ---------------------------------------------------------------------------------------------
// DAMA and the air time: a port with a normal link to A and a slave link to the master DB0MST

/// A frame to B from `src`, with the DAMA bit if `dama`.
fn to_b_from(src: &str, ctl: u8, dama: bool) -> Frame {
    Frame {
        src: Callsign::parse(src).unwrap(),
        dest: Callsign::parse(CALL_B).unwrap(),
        control: Control::from_byte(ctl),
        pf: ctl & 0x10 != 0,
        cmd: true,
        v2: true,
        dama,
        ..Frame::default()
    }
}

/// Takes the connect of `f` (a SABM) and returns the link.
fn accept_from(e: &mut Engine, f: Frame) -> u32 {
    e.input(&f.encode());
    let ev = e.take_events();
    let h = ev.iter().find(|ev| ev.kind == EventKind::Incoming).unwrap().handle;
    e.accept(h);
    e.take_outbox();
    h
}

fn decoded(e: &mut Engine) -> Vec<Frame> {
    e.take_outbox().iter().filter_map(|r| Frame::decode(r)).collect()
}

const MASTER: &str = "DB0MST";

#[test]
fn a_long_advance_keeps_the_port_held_for_the_other_links() {
    // T2 of the link to A runs out within one advance longer than the hold of 2 s
    let mut e = Engine::new();
    e.set_params(Params { t2: 5000, ..test_params() });
    e.set_own_calls(&[CALL_B]);
    accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    assert!(!e.take_outbox().is_empty(), "the answer to the poll");
    let i0 = Frame { pid: PID_TEXT, info: b"a".to_vec(), ..to_b_from(CALL_A, 0, false) };
    e.input(&i0.encode());
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    e.advance(5000);
    e.process();
    assert!(e.dama());
    assert!(decoded(&mut e).is_empty(), "nothing goes out without the master's poll");
}

#[test]
fn a_poll_that_brings_no_frame_releases_nothing_later() {
    let mut s = dama_slave();
    // a second master connects; the host ignores it: no frame answers its SABM with poll
    s.b.engine.input(&to_b_from("DB0MS2", 0x3F, true).encode());
    let ev = s.b.engine.take_events();
    let h = ev.iter().find(|ev| ev.kind == EventKind::Incoming).unwrap().handle;
    s.b.engine.refuse(h, false);
    s.b.engine.process();
    assert!(out_of_b(&mut s).is_empty());
    s.b.engine.advance(100);
    s.b.engine.send_data(s.b.handle, b"data");
    s.b.engine.process();
    assert!(out_of_b(&mut s).is_empty(), "the data waits for the master's poll");
}

#[test]
fn a_held_rej_response_survives_a_poll_after_t1() {
    // T2 (100 ms) sends the REJ while the port is held, T1 expires later: the poll is the REJ
    let mut e = Engine::new();
    e.set_params(test_params());
    e.set_own_calls(&[CALL_B]);
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    assert!(e.send_data(a, &[b'x'; 100]));
    e.process();
    e.take_outbox();
    let i1 = Frame { pid: PID_TEXT, info: b"b".to_vec(), ..to_b_from(CALL_A, 1 << 1, false) };
    e.input(&i1.encode());
    e.process();
    assert!(e.take_outbox().is_empty());
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    e.advance(200);
    e.process();
    e.advance(1000);
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let a_call = Callsign::parse(CALL_A).unwrap();
    let f: Vec<Frame> = decoded(&mut e).into_iter().filter(|f| f.dest == a_call).collect();
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(f[0].kind() == FrameKind::REJ && f[0].cmd && f[0].pf && f[0].nr() == Some(0), "{f:?}");
}

#[test]
fn a_dama_slave_repeats_a_lost_disc() {
    let mut s = dama_slave();
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    // the master's poll: the DISC answers it, no DM before it
    dama_to_b(&mut s, 0x11, true, b"");
    let out = out_of_b(&mut s);
    assert_eq!(out.iter().map(|f| f.kind()).collect::<Vec<_>>(), [FrameKind::DISC]);
    // the UA is lost and the master polls no more: T1 repeats the DISC until N2
    let mut discs = 0;
    for _ in 0..60_000 / 10 {
        s.b.engine.advance(10);
        s.b.engine.process();
        let out = out_of_b(&mut s);
        assert!(out.iter().all(|f| f.kind() == FrameKind::DISC), "{out:?}");
        discs += out.len();
    }
    assert!(discs > 0, "the DISC again");
    assert!(s.b.info().is_none(), "the link has ended");
}

#[test]
fn the_disc_of_a_dama_slave_waits_for_a_late_poll() {
    // a master with many users, or with an idle link, polls every 10 s or later
    let mut s = dama_slave();
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    assert_eq!(quiet(&mut s, 60_000), 0, "nothing goes out without the master's poll");
    assert!(s.b.engine.dama(), "the port is still held");
    dama_to_b(&mut s, 0x11, true, b"");
    let out = out_of_b(&mut s);
    assert_eq!(out.iter().map(|f| f.kind()).collect::<Vec<_>>(), [FrameKind::DISC]);
    // its repetition held by T1 waits for no poll: the master may have cleared the link
    assert!(quiet(&mut s, 30_000) > 0, "the DISC again");
}

#[test]
fn the_disc_of_a_dama_slave_goes_out_when_the_master_is_silent() {
    let mut s = dama_slave();
    s.b.engine.disconnect(s.b.handle, false);
    s.b.engine.process();
    assert_eq!(quiet(&mut s, 179_000), 0, "held while the master may still poll");
    assert!(quiet(&mut s, 30_000) > 0, "without DAMA again");
    quiet(&mut s, 200_000);
    assert!(s.b.info().is_none(), "the link has ended");
}

#[test]
fn a_dama_slave_does_not_measure_round_trips() {
    let mut s = dama_slave();
    let t1 = s.b.info().unwrap().t1;
    let mut nr = 0u8;
    for _ in 0..30 {
        s.b.engine.send_data(s.b.handle, b"data");
        dama_to_b(&mut s, (nr << 5) | 0x11, true, b"");
        out_of_b(&mut s);
        quiet(&mut s, 3000);
        nr = (nr + 1) & 7;
    }
    dama_to_b(&mut s, (nr << 5) | 0x11, true, b"");
    assert_eq!(s.b.info().unwrap().t1, t1, "T1 as before");
}

#[test]
fn an_unknown_speed_does_not_shrink_t1() {
    // B sends only (no samples from received bursts): T1 as without a radio channel
    let t1 = |air| {
        let mut s = Sim::new(0, 0, Params { t2: 1500, irtt: 3000, ..test_params() });
        s.b.engine.set_params(Params { air, irtt: 3000, max_frame: 2, ..test_params() });
        s.b.send(&make_data(30000, 3));
        s.b.connect(CALL_A);
        while s.now < 1_200_000 && s.a.received.len() < 30000 {
            s.step();
        }
        assert_eq!(s.a.received.len(), 30000);
        s.b.info().unwrap().t1
    };
    let (off, learn) = (t1(ax25::AirTime::Off), t1(ax25::AirTime::Learn));
    assert!(learn * 2 >= off, "T1 {learn} ms, without a radio channel {off} ms");
}

#[test]
fn frames_handed_over_together_are_no_air_time_sample() {
    // four frames of 200 bytes from A, read from the device at one time or 300 ms apart; then
    // B sends four of its own: T1 covers their air time in both cases
    let next = |gap: u32| {
        let mut s = connected_b(ax25::AirTime::Learn);
        for ns in 0..4u8 {
            let f = Frame { pid: PID_TEXT, info: vec![b'x'; 200], ..frame_a_to_b(ns << 1, true) };
            s.b.engine.input(&f.encode());
            s.b.engine.advance(gap);
        }
        s.b.engine.set_host_room(s.b.handle, 1000);
        s.b.engine.process();
        s.b.engine.take_outbox();
        s.b.engine.advance(5000);
        s.b.engine.take_outbox();
        for _ in 0..4 {
            s.b.engine.send_data(s.b.handle, &[b'y'; 200]);
        }
        s.b.engine.process();
        assert_eq!(s.b.engine.take_outbox().len(), 4);
        s.b.engine.next_timeout().unwrap()
    };
    let (together, apart) = (next(0), next(300));
    assert!(together >= apart, "T1 {together} ms, from samples {apart} ms");
}

#[test]
fn answers_of_links_that_end_while_the_port_is_held_go_out_when_released() {
    // A clears its link while the master holds the port: the UA goes out with the next
    // release, and so does the DM to A's DISC repeated for the link that is gone
    let mut e = Engine::new();
    e.set_params(test_params());
    e.set_own_calls(&[CALL_B]);
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    e.input(&to_b_from(CALL_A, 0x53, false).encode());
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    assert!(e.link_info(a).is_none(), "the link has ended");
    e.input(&to_b_from(CALL_A, 0x53, false).encode());
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let a_call = Callsign::parse(CALL_A).unwrap();
    let f: Vec<FrameKind> =
        decoded(&mut e).into_iter().filter(|f| f.dest == a_call).map(|f| f.kind()).collect();
    assert_eq!(f, [FrameKind::UA, FrameKind::DM]);
    // a link killed while the port is held: its DISC goes out with the next release
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    e.take_outbox();
    e.kill(a);
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let f: Vec<FrameKind> =
        decoded(&mut e).into_iter().filter(|f| f.dest == a_call).map(|f| f.kind()).collect();
    assert_eq!(f, [FrameKind::DISC]);
}

#[test]
fn t1_counts_no_tries_for_a_poll_held_by_dama() {
    // the I frame to A is not acknowledged; the master holds the port for 20 s, longer than
    // N2 x T1: the link to A waits for the release instead of failing
    let mut e = Engine::new();
    e.set_params(Params { n2: 3, min_outage: 0, ..test_params() });
    e.set_own_calls(&[CALL_B]);
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    assert!(e.send_data(a, &[b'x'; 100]));
    e.process();
    assert_eq!(e.take_outbox().len(), 1);
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    let mut events = Vec::new();
    for _ in 0..2000 {
        e.advance(10);
        e.process();
        assert!(e.take_outbox().is_empty(), "held");
        events.extend(e.take_events());
    }
    assert!(!events.iter().any(|ev| matches!(ev.kind, EventKind::Disconnected(_))), "{events:?}");
    assert_eq!(e.link_info(a).unwrap().tries, 1, "one poll waits");
    // released: the poll goes out and T1 starts now
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let a_call = Callsign::parse(CALL_A).unwrap();
    let f: Vec<Frame> = decoded(&mut e).into_iter().filter(|f| f.dest == a_call).collect();
    assert!(f.len() == 1 && f[0].cmd && f[0].pf, "{f:?}");
    let t1 = e.link_info(a).unwrap().t1;
    assert_eq!(e.next_timeout(), Some(t1), "T1 from the release");
}

#[test]
fn a_poll_whose_place_an_answer_takes_while_held_is_sent_again() {
    // T1 of the link to A runs out while the master holds the port; an I frame from A comes
    // then, and its acknowledgement waits in place of the poll
    let mut e = Engine::new();
    e.set_params(test_params());
    e.set_own_calls(&[CALL_B]);
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    assert!(e.send_data(a, &[b'x'; 100]));
    e.process();
    assert_eq!(e.take_outbox().len(), 1);
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    let t1 = e.link_info(a).unwrap().t1;
    let hold = |e: &mut Engine, ms: u32| {
        for _ in 0..ms / 10 {
            e.advance(10);
            e.process();
        }
        assert!(e.take_outbox().is_empty(), "held");
    };
    hold(&mut e, t1 + 100);
    assert_eq!(e.link_info(a).unwrap().tries, 1, "the poll waits");
    let i0 = Frame { pid: PID_TEXT, info: b"a".to_vec(), ..to_b_from(CALL_A, 0, false) };
    e.input(&i0.encode());
    hold(&mut e, 1000);
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let a_call = Callsign::parse(CALL_A).unwrap();
    let to_a = |e: &mut Engine| -> Vec<Frame> {
        decoded(e).into_iter().filter(|f| f.dest == a_call).collect()
    };
    let f = to_a(&mut e);
    assert!(f.len() == 1 && !f[0].cmd && f[0].nr() == Some(1), "{f:?}");
    // the master is gone: the link has to ask again
    e.input(&to_b_from(MASTER, 0x53, false).encode());
    e.take_outbox();
    let mut out = Vec::new();
    for _ in 0..1000 {
        e.advance(10);
        e.process();
        out.extend(to_a(&mut e));
    }
    assert!(out.iter().any(|f| f.kind() == FrameKind::RR && f.cmd && f.pf), "{out:?}");
}

#[test]
fn after_a_rej_the_next_frame_waits_for_a_held_port() {
    // after a REJ the I frames go out one at a time; the acknowledgement that calls for the
    // next one comes while the master holds the port
    let mut e = Engine::new();
    e.set_params(Params { max_frame: 4, ..test_params() });
    e.set_own_calls(&[CALL_B]);
    let a = accept_from(&mut e, to_b_from(CALL_A, 0x3F, false));
    for _ in 0..4 {
        assert!(e.send_data(a, b"x"));
    }
    e.process();
    assert_eq!(e.take_outbox().len(), 4);
    e.input(&Frame { cmd: false, ..to_b_from(CALL_A, 0x29, false) }.encode());
    e.process();
    assert_eq!(e.take_outbox().len(), 1, "the second again");
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    e.input(&Frame { cmd: false, ..to_b_from(CALL_A, 0x41, false) }.encode());
    e.process();
    assert!(e.take_outbox().is_empty(), "held");
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let a_call = Callsign::parse(CALL_A).unwrap();
    let sent = decoded(&mut e).into_iter().filter(|f| f.dest == a_call);
    let sent: Vec<_> = sent.map(|f| (f.kind(), f.ns())).collect();
    assert_eq!(sent, [(FrameKind::I, Some(2))]);
}

// ---------------------------------------------------------------------------------------------
// DAMA and the digipeater: B has a slave link to the master and repeats for DL1XXX, which
// does not hear the master and connects it via B

const USER: &str = "DL1XXX";

/// A frame from `src` to `dest` via B, not repeated yet.
fn via_b(src: &str, dest: &str, ctl: u8, cmd: bool, dama: bool) -> Frame {
    Frame {
        src: Callsign::parse(src).unwrap(),
        dest: Callsign::parse(dest).unwrap(),
        via: vec![Digi { call: Callsign::parse(CALL_B).unwrap(), repeated: false }],
        control: Control::from_byte(ctl),
        pf: ctl & 0x10 != 0,
        cmd,
        v2: true,
        dama,
        ..Frame::default()
    }
}

/// B's frames repeated for others (not those of its own links).
fn repeated(e: &mut Engine) -> Vec<Frame> {
    let out = decoded(e);
    assert!(out.iter().all(|f| f.via.iter().all(|d| d.repeated)), "{out:?}");
    out.into_iter().filter(|f| !f.via.is_empty()).collect()
}

/// B as digipeater with a slave link to the master: the port is held.
fn dama_digipeater() -> Engine {
    let mut e = Engine::new();
    e.set_params(Params { digipeat: true, ..test_params() });
    e.set_own_calls(&[CALL_B]);
    accept_from(&mut e, to_b_from(MASTER, 0x3F, true));
    assert!(e.dama(), "the master holds the port");
    e
}

fn digi_input(e: &mut Engine, f: Frame) -> Vec<Frame> {
    e.input(&f.encode());
    e.process();
    repeated(e)
}

#[test]
fn dama_digipeater_repeats_the_master_and_the_answer_to_its_poll_at_once() {
    let mut e = dama_digipeater();
    // the user's SABM is no answer to a poll: it waits for B's release
    assert!(digi_input(&mut e, via_b(USER, MASTER, 0x3F, true, false)).is_empty());
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let out = repeated(&mut e);
    assert!(out.len() == 1 && out[0].src.to_string() == USER, "SABM with the release: {out:?}");
    // the master's frames go out in the transmission it has given them
    let ua = digi_input(&mut e, via_b(MASTER, USER, 0x73, false, true));
    assert!(ua.len() == 1 && ua[0].dama, "UA at once: {ua:?}");
    let poll = digi_input(&mut e, via_b(MASTER, USER, 0x11, true, true));
    assert_eq!(poll.len(), 1, "the master's poll at once");
    // the user's answer to the poll: the RR with final and the I frame after it
    e.advance(500);
    assert_eq!(digi_input(&mut e, via_b(USER, MASTER, 0x11, false, false)).len(), 1, "RR F");
    e.advance(2500);
    let i =
        Frame { pid: PID_TEXT, info: b"hello".to_vec(), ..via_b(USER, MASTER, 0x00, true, false) };
    assert_eq!(digi_input(&mut e, i).len(), 1, "the answer goes on: the I frame at once");
    // a frame of another station to the master is no answer
    assert!(digi_input(&mut e, via_b("DL2ZZZ", MASTER, 0x3F, true, false)).is_empty());
    // the answer is over: the user's own poll waits for the release
    e.advance(3100);
    e.process();
    assert!(e.dama(), "still held");
    assert!(digi_input(&mut e, via_b(USER, MASTER, 0x11, true, false)).is_empty(), "held");
    e.input(&to_b_from(MASTER, 0x11, true).encode());
    e.process();
    let calls: Vec<String> = repeated(&mut e).iter().map(|f| f.src.to_string()).collect();
    assert_eq!(calls, ["DL2ZZZ", USER], "with the release");
}

#[test]
fn dama_digipeater_lets_no_station_answer_without_a_poll_of_the_master() {
    let mut e = dama_digipeater();
    // an I frame of the master without poll opens no window for the user
    let i =
        Frame { pid: PID_TEXT, info: b"data".to_vec(), ..via_b(MASTER, USER, 0x00, true, true) };
    assert_eq!(digi_input(&mut e, i).len(), 1, "the master's I frame at once");
    assert!(digi_input(&mut e, via_b(USER, MASTER, 0x21, false, false)).is_empty(), "held");
    // a poll of the master to another station opens none either
    assert_eq!(digi_input(&mut e, via_b(MASTER, "DL2ZZZ", 0x11, true, true)).len(), 1);
    assert!(digi_input(&mut e, via_b(USER, MASTER, 0x31, false, false)).is_empty(), "held");
}

// ---------------------------------------------------------------------------------------------
// AX.25 2.2

/// A frame from A to B on a modulo 128 link.
fn ext_a_to_b(kind: FrameKind, format: u8, ns: u8, nr: u8, pf: bool, cmd: bool) -> Frame {
    let control = match Control::from_byte(format) {
        Control::I { .. } => Control::I { ns, nr },
        Control::S { kind, .. } => Control::S { kind, nr },
        u => u,
    };
    assert_eq!(control.kind(), kind);
    Frame { control, ext: true, pf, ..frame_a_to_b(0, cmd) }
}

fn input_ext(s: &mut Sim, f: Frame) {
    s.b.engine.input(&f.encode());
    s.b.engine.set_host_room(s.b.handle, 1000);
    s.b.engine.process();
    s.b.handle_events();
}

fn input_ext_i(s: &mut Sim, ns: u8, pid: u8, info: &[u8]) {
    let f = ext_a_to_b(FrameKind::I, 0, ns, 0, false, true);
    input_ext(s, Frame { pid, info: info.to_vec(), ..f });
}

/// B's frames sent since the last call, as on a modulo 128 link.
fn ext_out_of_b(s: &mut Sim) -> Vec<Frame> {
    s.b.engine.take_outbox().iter().filter_map(|f| Frame::decode_mod(f, true)).collect()
}

/// B with a link that A has set up with SABME.
fn ext_connected_b() -> Sim {
    let mut s = Sim::new(0, 0, test_params());
    input_ctl(&mut s, 0x7F, true);
    s
}

fn connect_params() -> Params {
    Params { version: Some(Version::Connect), ..test_params() }
}

fn is_ext(side: &Side) -> bool {
    side.engine.link_snapshot(side.handle).unwrap().modulo_128
}

#[test]
fn sabme_sets_up_a_modulo_128_link() {
    let mut s = ext_connected_b();
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.pf), (FrameKind::UA, true));
    assert_eq!((s.b.incoming, s.b.connected), (1, 1));
    assert!(is_ext(&s.b));
    // N(S) beyond 7, two-byte control fields both ways
    for ns in 0..10 {
        input_ext_i(&mut s, ns, PID_TEXT, &[b'a' + ns]);
    }
    assert_eq!(s.b.received, b"abcdefghij");
    s.b.engine.advance(1000);
    let f = ext_out_of_b(&mut s).pop().unwrap();
    assert_eq!((f.kind(), f.nr(), f.cmd), (FrameKind::RR, Some(10), false));
    // 10 frames in one burst (@K 32), acknowledged by N(R) 10
    for n in 0..10u8 {
        s.b.engine.send_data(s.b.handle, &[n]);
    }
    s.b.engine.process();
    let out = ext_out_of_b(&mut s);
    assert_eq!(
        out.iter().map(|f| f.ns().unwrap()).collect::<Vec<_>>(),
        (0..10).collect::<Vec<_>>()
    );
    assert!(out.iter().all(|f| f.kind() == FrameKind::I && f.nr() == Some(10)));
    input_ext(&mut s, ext_a_to_b(FrameKind::RR, 0x01, 0, 10, false, false));
    assert_eq!(s.b.info().unwrap().unack, 0);
    // a SABM sets the link up again with modulo 8
    input_ctl(&mut s, 0x3F, true);
    assert_eq!(s.b.resets, 1);
    assert!(!is_ext(&s.b));
}

#[test]
fn transfer_with_modulo_128_and_loss() {
    let mut s = Sim::new(15, 15, test_params());
    s.a.engine.set_params(connect_params());
    let (to_b, to_a) = (make_data(30_000, 3), make_data(8_000, 4));
    s.a.send(&to_b);
    s.b.send(&to_a);
    s.a.connect(CALL_B);
    while s.now < 900_000 && !(s.b.received == to_b && s.a.received == to_a) {
        s.step();
    }
    assert!(s.b.received == to_b && s.a.received == to_a, "all data arrived");
    assert!(is_ext(&s.a) && is_ext(&s.b));
    assert_eq!((s.a.resets, s.b.resets, s.a.rejects_fm, s.b.rejects_fm), (0, 0, 0, 0));
    let h = s.a.handle;
    s.a.engine.disconnect(h, false);
    s.run_until(s.now + 60_000);
    assert_eq!((s.a.reason, s.b.reason), (Some(Reason::Normal), Some(Reason::Normal)));
}

#[test]
fn sabme_falls_back_to_sabm() {
    // FRMR (TheFirmware, Paxon before 2.2): SABM, then as with 2.0
    let mut s = Sim::new(0, 0, v20_params());
    s.a.engine.set_params(connect_params());
    s.a.send(b"hello");
    s.a.connect(CALL_B);
    s.run_until(3000);
    assert_eq!(s.b.received, b"hello");
    assert!(!is_ext(&s.a));
    assert_eq!((s.a.connected, s.b.incoming), (1, 1));
    // DM: SABM too, whose DM refuses the connect
    let mut s = Sim::new(0, 0, test_params());
    s.a.engine.set_params(connect_params());
    s.b.accept = false;
    s.a.connect(CALL_B);
    s.run_until(3000);
    assert_eq!(s.b.incoming, 2, "SABME and SABM");
    assert_eq!(s.a.reason, Some(Reason::Busy));
    // DISC, as (X)NET answers while it connects itself: DM, then SABM
    let mut a = new_engine(CALL_A, connect_params());
    a.connect(CALL_A, CALL_B).unwrap();
    a.take_outbox();
    let from_b = |ctl| Frame {
        src: Callsign::parse(CALL_B).unwrap(),
        dest: Callsign::parse(CALL_A).unwrap(),
        ..frame_a_to_b(ctl, true)
    };
    for expected in [vec![FrameKind::DM, FrameKind::SABM], vec![FrameKind::DM]] {
        a.input(&from_b(0x53).encode());
        a.process();
        let kinds: Vec<_> =
            a.take_outbox().iter().map(|f| Frame::decode(f).unwrap().kind()).collect();
        assert_eq!(kinds, expected);
    }
    // no answer: SABME twice, then SABM
    let mut a = new_engine(CALL_A, connect_params());
    a.connect(CALL_A, CALL_B).unwrap();
    let mut kinds = Vec::new();
    for _ in 0..4 {
        kinds.extend(a.take_outbox().iter().map(|f| Frame::decode(f).unwrap().kind()));
        a.advance(1100);
    }
    use FrameKind::{SABM, SABME};
    assert_eq!(kinds, [SABME, SABME, SABM, SABM]);
}

#[test]
fn xid_is_answered_and_its_parameters_apply() {
    let mut s = Sim::new(0, 0, test_params());
    // A takes I fields of 128 octets (1024 bits), 2 frames at a time, N2 20
    let params = [0x06, 0x02, 0x04, 0x00, 0x08, 0x01, 0x02, 0x0A, 0x01, 0x14];
    let mut info = vec![0x82, 0x80, 0x00, params.len() as u8];
    info.extend_from_slice(&params);
    let xid = Frame { info, ..frame_a_to_b(0xBF, true) };
    // without a link: the own parameters
    s.b.engine.input(&xid.encode());
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.cmd, f.pf), (FrameKind::XID, false, true));
    assert_eq!(&f.info[..2], &[0x82, 0x80]);
    assert_eq!(u16::from_be_bytes([f.info[2], f.info[3]]) as usize, f.info.len() - 4);
    assert!(f.info.windows(5).any(|w| w == [0x03, 0x03, 0x82, 0xA4, 0x02]), "REJ, modulo 8");
    assert!(f.info.windows(4).any(|w| w == [0x06, 0x02, 0x08, 0x00]), "N1 2048 bits");
    assert_eq!(s.b.incoming, 0);
    // on a modulo 128 link
    input_ctl(&mut s, 0x7F, true);
    s.b.engine.take_outbox();
    s.b.engine.input(&xid.encode());
    let f = last_of_b(&mut s).unwrap();
    assert!(f.info.windows(5).any(|w| w == [0x03, 0x03, 0x82, 0xA8, 0x02]), "REJ, modulo 128");
    assert!(f.info.windows(3).any(|w| w == [0x08, 0x01, 0x7F]), "window 127");
    // 600 bytes: I fields of 128 octets, 2 at a time
    s.b.engine.send_data(s.b.handle, &[b'x'; 600]);
    s.b.engine.process();
    let out = ext_out_of_b(&mut s);
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|f| f.kind() == FrameKind::I && f.info.len() == 128));
    assert_eq!(s.b.info().unwrap().unack, 5);
}

#[test]
fn xid_response_of_a_2_0_station_is_ignored() {
    // A connects with SABME and offers its parameters; B answers the XID with FRMR (a station
    // that knows SABME but not XID): the link stays
    let mut a = new_engine(CALL_A, connect_params());
    let h = a.connect(CALL_A, CALL_B).unwrap();
    a.take_outbox();
    let ua = Frame {
        dest: Callsign::parse(CALL_A).unwrap(),
        src: Callsign::parse(CALL_B).unwrap(),
        ..frame_a_to_b(0x73, false)
    };
    a.input(&ua.encode());
    let out: Vec<Frame> = a.take_outbox().iter().filter_map(|f| Frame::decode(f)).collect();
    assert!(out.iter().any(|f| f.kind() == FrameKind::XID && f.cmd && f.pf), "XID after the UA");
    let frmr = Frame {
        info: vec![0xBF, 0x00, 0x01],
        ..Frame { control: Control::U(Unnumbered::Frmr), pf: true, ..ua }
    };
    a.input(&frmr.encode());
    a.take_events();
    assert!(a.take_outbox().is_empty());
    assert_eq!(a.link_info(h).unwrap().state, State::InfoTransfer);
}

#[test]
fn srej_sends_one_frame_again() {
    let mut s = ext_connected_b();
    s.b.engine.take_outbox();
    for c in [b"a", b"b", b"c", b"d"] {
        s.b.engine.send_data(s.b.handle, c);
    }
    s.b.engine.process();
    assert_eq!(ext_out_of_b(&mut s).len(), 4);
    // without final: N(R) 1 acknowledges nothing, only frame 1 goes again
    input_ext(&mut s, ext_a_to_b(FrameKind::SREJ, 0x0D, 0, 1, false, false));
    s.b.engine.process();
    let out = ext_out_of_b(&mut s);
    assert_eq!(
        out.iter().map(|f| (f.kind(), f.ns(), f.info.clone())).collect::<Vec<_>>(),
        [(FrameKind::I, Some(1), b"b".to_vec())]
    );
    assert_eq!(s.b.info().unwrap().unack, 4);
    // a frame not outstanding (a SREJ repeated late): nothing
    input_ext(&mut s, ext_a_to_b(FrameKind::SREJ, 0x0D, 0, 9, false, false));
    assert!(s.b.engine.take_outbox().is_empty());
    assert_eq!((s.b.resets, s.b.info().unwrap().unack), (0, 4));
}

#[test]
fn srej_with_final_acknowledges_up_to_its_n_r() {
    let mut s = ext_connected_b();
    s.b.engine.take_outbox();
    for c in [b"a", b"b", b"c", b"d"] {
        s.b.engine.send_data(s.b.handle, c);
    }
    s.b.engine.process();
    s.b.engine.take_outbox();
    input_ext(&mut s, ext_a_to_b(FrameKind::SREJ, 0x0D, 0, 2, true, false));
    assert_eq!(s.b.info().unwrap().unack, 2, "0 and 1 acknowledged");
    s.b.engine.process();
    let out = ext_out_of_b(&mut s);
    assert_eq!(out.iter().map(|f| f.ns().unwrap()).collect::<Vec<_>>(), [2, 3]);
}

#[test]
fn segments_are_put_together() {
    let mut s = ext_connected_b();
    input_ext_i(&mut s, 0, 0x08, b"\x82\xF0abc");
    input_ext_i(&mut s, 1, 0x08, b"\x01def");
    assert!(s.b.received.is_empty());
    input_ext_i(&mut s, 2, 0x08, b"\x00ghi");
    assert_eq!(s.b.received, b"abcdefghi");
    // a segment missing: the whole is lost
    input_ext_i(&mut s, 3, 0x08, b"\x82\xF0abc");
    input_ext_i(&mut s, 4, 0x08, b"\x00ghi");
    input_ext_i(&mut s, 5, PID_TEXT, b"!");
    // another PID: nothing for the host
    input_ext_i(&mut s, 6, 0x08, b"\x81\xCFxyz");
    input_ext_i(&mut s, 7, 0x08, b"\x00xyz");
    assert_eq!(s.b.received, b"abcdefghi!");
}

#[test]
fn an_error_resets_a_modulo_128_link_instead_of_an_frmr() {
    let mut s = ext_connected_b();
    s.b.engine.take_outbox();
    input_ext_i(&mut s, 0, PID_TEXT, &[b'x'; MAX_INFO + 1]);
    let f = last_of_b(&mut s).unwrap();
    assert_eq!((f.kind(), f.cmd, f.pf), (FrameKind::SABME, true, true));
    assert_eq!((s.b.resets, s.b.rejects_to), (1, 0));
    assert_eq!(s.b.info().unwrap().state, State::LinkSetup);
    input_ctl(&mut s, 0x73, false);
    assert_eq!(s.b.info().unwrap().state, State::InfoTransfer);
    assert_eq!(s.b.connected, 1, "no CONNECTED after the own reset");
    assert!(is_ext(&s.b));
    input_ext_i(&mut s, 0, PID_TEXT, b"ok");
    assert_eq!(s.b.received, b"ok");
}

/// While the device waits for a free channel with the SABM, T1 rests: it would be repeated
/// before it has been sent once. A channel that never gets free does not hold it for ever.
#[test]
fn t1_rests_while_the_device_waits_for_the_channel() {
    let mut e = new_engine(CALL_A, test_params());
    let h = e.connect(CALL_A, CALL_B).unwrap();
    assert_eq!(e.take_outbox().len(), 1);
    let t1 = e.link_info(h).unwrap().t1;
    e.set_waiting(true);
    e.advance(19_000);
    e.set_waiting(true);
    assert!(e.take_outbox().is_empty(), "nothing has been sent yet");
    assert_eq!(e.next_timeout(), Some(1000 + t1));
    e.set_waiting(false);
    e.advance(t1 - 1);
    assert!(e.take_outbox().is_empty());
    e.advance(1);
    assert_eq!(e.take_outbox().len(), 1, "T1 since the SABM went out");

    let t1 = e.next_timeout().unwrap();
    e.set_waiting(true);
    e.advance(20_000 + t1 - 1);
    assert!(e.take_outbox().is_empty());
    e.advance(1);
    assert_eq!(e.take_outbox().len(), 1, "20 s at most");
}

/// What `e` has learnt of SABME since the last call ([`EventKind::TakesSabme`]).
fn learnt(e: &mut Engine) -> Vec<bool> {
    let events = e.take_events().into_iter();
    events
        .filter_map(|e| match e.kind {
            EventKind::TakesSabme(takes) => {
                assert_eq!(e.path, CALL_B);
                Some(takes)
            }
            _ => None,
        })
        .collect()
}

fn kinds(e: &mut Engine) -> Vec<FrameKind> {
    e.take_outbox().iter().map(|f| Frame::decode(f).unwrap().kind()).collect()
}

/// A frame of B without a sequence number, for a connect of A.
fn b_answers(e: &mut Engine, ctl: u8) {
    let from_b = Frame {
        src: Callsign::parse(CALL_B).unwrap(),
        dest: Callsign::parse(CALL_A).unwrap(),
        ..frame_a_to_b(ctl, matches!(ctl, DISC | SABM | SABME))
    };
    e.input(&from_b.encode());
    e.process();
}

const UA: u8 = 0x73;
const DM: u8 = 0x1F;
const DISC: u8 = 0x53;
const SABM: u8 = 0x3F;
const SABME: u8 = 0x7F;

/// What a connect with SABME tells of the other station, and that a station known to take none
/// gets a SABM at once.
#[test]
fn a_connect_tells_whether_the_station_takes_sabme() {
    let connect = || {
        let mut e = new_engine(CALL_A, connect_params());
        e.connect(CALL_A, CALL_B).unwrap();
        assert_eq!(kinds(&mut e), [FrameKind::SABME]);
        e
    };
    let mut e = connect();
    b_answers(&mut e, UA);
    assert_eq!(learnt(&mut e), [true]);

    // refused, then the SABM answered; its DM as well says no
    let mut e = connect();
    b_answers(&mut e, DM);
    assert_eq!(learnt(&mut e), [], "not before the SABM has an answer");
    b_answers(&mut e, UA);
    assert_eq!(learnt(&mut e), [false]);

    // the station is not there, or is busy
    let mut e = connect();
    b_answers(&mut e, DM);
    b_answers(&mut e, DM);
    assert_eq!(learnt(&mut e), []);
    let mut e = connect();
    e.advance(3_600_000);
    assert_eq!(learnt(&mut e), []);

    // two SABME without an answer
    let mut e = connect();
    while !kinds(&mut e).contains(&FrameKind::SABM) {
        e.advance(e.next_timeout().unwrap());
        assert_eq!(learnt(&mut e), []);
    }
    b_answers(&mut e, UA);
    assert_eq!(learnt(&mut e), [false]);

    // (X)NET connects itself: that tells nothing
    let mut e = connect();
    b_answers(&mut e, DISC);
    b_answers(&mut e, UA);
    assert_eq!(learnt(&mut e), []);

    // it sends a SABME itself: at the same time, or to connect
    let mut e = connect();
    b_answers(&mut e, SABME);
    assert_eq!(learnt(&mut e), [true]);
    let mut e = new_engine(CALL_A, test_params());
    b_answers(&mut e, SABME);
    assert_eq!(learnt(&mut e), [true]);

    let mut e = new_engine(CALL_A, connect_params());
    e.set_old_stations(vec![CALL_B.into()]);
    e.connect(CALL_A, CALL_B).unwrap();
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);
    b_answers(&mut e, UA);
    assert_eq!(learnt(&mut e), [], "nothing new");
    // over a digipeater it is another way
    let mut e = new_engine(CALL_A, connect_params());
    e.set_old_stations(vec![CALL_B.into()]);
    e.connect(CALL_A, &format!("{CALL_B} DB0DIG")).unwrap();
    assert_eq!(kinds(&mut e), [FrameKind::SABME]);
}

/// A device that tells when a frame has gone out (KISS with ACKMODE): T1 counts from then, and
/// rests until then once the estimate has run out, though not for ever.
#[test]
fn t1_starts_when_the_device_has_sent_the_frame() {
    let air = ax25::AirTime::Rate(1200);
    let p = Params { air, ..test_params() };
    let mut e = new_engine(CALL_A, p);
    e.set_tells_out(true);
    let h = e.connect(CALL_A, CALL_B).unwrap();
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);
    let t1 = e.link_info(h).unwrap().t1;
    // the channel is taken for longer than T1 and the air time
    e.advance(15_000);
    assert!(kinds(&mut e).is_empty(), "it has not been sent yet");
    e.frames_out(1);
    assert_eq!(e.next_timeout(), Some(t1));
    e.advance(t1 - 1);
    assert!(kinds(&mut e).is_empty());
    e.advance(1);
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);

    // sent sooner than estimated
    e.advance(10);
    e.frames_out(1);
    assert_eq!(e.next_timeout(), Some(t1));

    // the device never tells: 20 s at most
    e.advance(t1);
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);
    let all = e.next_timeout().unwrap();
    assert!(all > t1 + 20_000, "{all}");
    e.advance(all - 1);
    assert!(kinds(&mut e).is_empty());
    e.advance(1);
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);

    // it tells no more: the estimate again
    e.set_tells_out(false);
    assert!(e.next_timeout().unwrap() < t1 + 1000);
}

/// The frames of one link do not hold up T1 of another whose own have gone out, and the round
/// trip is measured from when the frame has gone out.
#[test]
fn each_link_waits_for_its_own_frames() {
    let mut e = new_engine(CALL_A, test_params());
    e.set_tells_out(true);
    let h = e.connect(CALL_A, CALL_B).unwrap();
    e.frames_out(1);
    b_answers(&mut e, UA);
    e.take_outbox();
    let (srtt, t1) = (e.link_info(h).unwrap().srtt, e.link_info(h).unwrap().t1);
    e.send_data(h, b"hello");
    e.process();
    assert_eq!(kinds(&mut e), [FrameKind::I]);
    // another link's SABM waits behind it
    e.connect(CALL_A, "DB0XYZ").unwrap();
    assert_eq!(kinds(&mut e), [FrameKind::SABM]);
    e.advance(10_000);
    e.frames_out(1);
    e.advance(300);
    let rr = Frame {
        src: Callsign::parse(CALL_B).unwrap(),
        dest: Callsign::parse(CALL_A).unwrap(),
        control: Control::S { kind: Supervisory::Rr, nr: 1 },
        cmd: false,
        ..frame_a_to_b(0, false)
    };
    e.input(&rr.encode());
    let now = e.link_info(h).unwrap().srtt;
    assert!(now < srtt, "{srtt} -> {now} ms: 300 ms measured, not ten seconds");
    // the next I frame: its T1 runs out while the SABM is still in the device
    e.send_data(h, b"again");
    e.process();
    assert_eq!(kinds(&mut e), [FrameKind::I]);
    e.frames_out(2);
    e.advance(t1);
    assert_eq!(kinds(&mut e).len(), 2, "both links ask again");
}

/// Both stations connect at the same time, each with the version it is set to: one link, with
/// the same modulo on both sides.
#[test]
fn connects_that_cross() {
    for (a, b) in [
        (test_params(), test_params()),
        (connect_params(), connect_params()),
        (connect_params(), test_params()),
        (test_params(), connect_params()),
        (connect_params(), v20_params()),
        (v20_params(), connect_params()),
    ] {
        for lead in [0, 20, 40, 60, 90] {
            let what = format!("{:?} and {:?}, {lead} ms", a.version, b.version);
            let mut s = Sim::new(0, 0, a);
            s.b.engine.set_params(b);
            s.a.connect(CALL_B);
            s.run_until(lead);
            // (B's link may be there by then: A's connect has come)
            if s.b.handle == 0 {
                s.b.connect(CALL_A);
            }
            s.run_until(30_000);
            assert!(s.a.info().is_some() && s.b.info().is_some(), "{what}");
            assert!(!s.a.disconnected && !s.b.disconnected, "{what}");
            assert_eq!(is_ext(&s.a), is_ext(&s.b), "{what}");
            let (x, y) = (make_data(2000, 1), make_data(2000, 2));
            s.a.send(&x);
            s.b.send(&y);
            s.run_until(60_000);
            assert!(s.b.received == x && s.a.received == y, "{what}");
            assert_eq!((s.a.resets, s.b.resets), (0, 0), "{what}");
        }
    }
}

/// Every frame comes twice, as over two ways to the other station: SABM and UA, I frames,
/// polls, DISC. Nothing is lost or received twice, no link is reset, and it ends once. (A copy
/// that comes a whole window later cannot be told from a new frame.)
#[test]
fn frames_that_come_twice() {
    for p in [test_params(), connect_params(), v20_params()] {
        for later in [0, 10, 50] {
            let what = format!("{:?}, {later} ms", p.version);
            let mut s = Sim::new(0, 0, p);
            s.again = Some(later);
            let (x, y) = (make_data(6000, 1), make_data(3000, 2));
            s.a.send(&x);
            s.b.send(&y);
            s.a.connect(CALL_B);
            s.run_until(300_000);
            assert!(s.b.received == x && s.a.received == y, "{what}");
            ends_once(&mut s, &what);
        }
        // seconds later, on a quiet link
        for later in [300, 700, 2000, 5000] {
            let what = format!("{:?}, {later} ms", p.version);
            let mut s = Sim::new(0, 0, p);
            s.again = Some(later);
            s.a.connect(CALL_B);
            s.run_until(20_000);
            s.a.send(b"hello");
            s.run_until(40_000);
            assert_eq!(s.b.received, b"hello", "{what}");
            ends_once(&mut s, &what);
        }
    }
}

/// A ends the link: once on both sides, after no reset, and no link comes of a late copy.
fn ends_once(s: &mut Sim, what: &str) {
    assert_eq!((s.a.resets, s.b.resets), (0, 0), "{what}");
    assert_eq!((s.a.rejects_to, s.a.rejects_fm), (0, 0), "{what}");
    let h = s.a.handle;
    s.a.engine.disconnect(h, false);
    s.run_until(s.now + 60_000);
    let normal = Some(Reason::Normal);
    assert_eq!((s.a.reason, s.b.reason), (normal, normal), "{what}");
    assert_eq!((s.a.connected, s.b.connected, s.b.incoming), (1, 1, 1), "{what}");
}

/// A SREJ that asks for the frame that comes next anyway (LinBPQ answers a poll so): nothing
/// goes out for it. With final it acknowledges all before it, and the next frame follows;
/// without it the link waits for the acknowledgement as before.
#[test]
fn srej_for_the_next_frame() {
    for pf in [true, false] {
        let mut s = ext_connected_b();
        s.b.engine.take_outbox();
        for c in [b"a", b"b"] {
            s.b.engine.send_data(s.b.handle, c);
        }
        s.b.engine.process();
        assert_eq!(ext_out_of_b(&mut s).len(), 2);
        input_ext(&mut s, ext_a_to_b(FrameKind::SREJ, 0x0D, 0, 2, pf, false));
        s.b.engine.process();
        assert!(ext_out_of_b(&mut s).is_empty(), "nothing to send again");
        assert_eq!((s.b.resets, s.b.rejects_to), (0, 0));
        assert_eq!(s.b.info().unwrap().unack, if pf { 0 } else { 2 });
        s.b.engine.send_data(s.b.handle, b"c");
        s.b.engine.process();
        let next = |s: &mut Sim| ext_out_of_b(s).iter().map(|f| f.ns()).collect::<Vec<_>>();
        if !pf {
            assert!(next(&mut s).is_empty(), "a and b are not acknowledged yet");
            input_ext(&mut s, ext_a_to_b(FrameKind::RR, 0x01, 0, 2, false, false));
            s.b.engine.process();
        }
        assert_eq!(next(&mut s), [Some(2)]);
    }
}

/// T2 runs from the last frame of a burst, also if that is an old one sent again: no RR goes
/// out in the middle of the burst.
#[test]
fn an_old_frame_starts_t2_again() {
    let params = Params { air: ax25::AirTime::Rate(1200), ..test_params() };
    let mut s = Sim::new(0, 0, params);
    input_ctl(&mut s, 0x3F, true);
    // I0, then after a gap I2 and I3: collected
    let frame = |s: &mut Sim, ns: u8| input_i(s, ns, PID_TEXT, &[b'a' + ns; 200]);
    for ns in [0, 2, 3] {
        frame(&mut s, ns);
    }
    s.b.engine.advance(20_000);
    s.b.engine.take_outbox();
    // the burst again, a frame every 1.5 s: one RR, after its end
    for ns in 1..=3 {
        frame(&mut s, ns);
        s.b.engine.advance(1500);
        assert!(s.b.engine.take_outbox().is_empty(), "nothing in the burst");
    }
    s.b.engine.advance(1500);
    let out = s.b.engine.take_outbox();
    let out: Vec<_> = out.iter().map(|f| Frame::decode(f).unwrap()).collect();
    let out: Vec<_> = out.iter().map(|f| (f.kind(), f.nr())).collect();
    assert_eq!(out, [(FrameKind::RR, Some(4))]);
}

/// A frame lost in a burst: a station that ends its bursts with a poll (LinBPQ) gets the final
/// alone, no RR of T2 before it; one that does not is acknowledged as soon as before, and so is
/// the first again once its polls stay out.
#[test]
fn t2_waits_for_the_poll_of_a_station_that_polls() {
    let params = Params { air: ax25::AirTime::Rate(1200), ..test_params() };
    let mut s = Sim::new(0, 0, params);
    input_ctl(&mut s, 0x3F, true);
    s.b.engine.take_outbox();
    // a frame every 1.5 s; returns what B sends until the next one
    let frame = |s: &mut Sim, ns: u8, poll: bool| {
        let ctl = (ns % 8) << 1 | if poll { 0x10 } else { 0 };
        let info = [b'a' + ns; 200].to_vec();
        s.b.engine.input(&Frame { pid: PID_TEXT, info, ..frame_a_to_b(ctl, true) }.encode());
        s.b.engine.set_host_room(s.b.handle, 1000);
        sent_in(s, 1500)
    };
    fn sent_in(s: &mut Sim, ms: u32) -> Vec<(FrameKind, Option<u8>, bool)> {
        let mut out = Vec::new();
        for _ in 0..ms / 100 {
            s.b.engine.process();
            s.b.engine.advance(100);
            out.extend(s.b.engine.take_outbox());
        }
        out.iter().map(|f| Frame::decode(f).unwrap()).map(|f| (f.kind(), f.nr(), f.pf)).collect()
    }
    // no polls so far: I1 is lost, T2 expires in the gap
    assert!(frame(&mut s, 0, false).is_empty());
    assert_eq!(sent_in(&mut s, 1500), [(FrameKind::RR, Some(1), false)]);
    // two bursts with poll at the end
    assert_eq!(frame(&mut s, 1, true), [(FrameKind::RR, Some(2), true)]);
    assert!(frame(&mut s, 2, false).is_empty());
    assert_eq!(frame(&mut s, 3, true), [(FrameKind::RR, Some(4), true)]);
    // I5 is lost: only the final goes out
    assert!(frame(&mut s, 4, false).is_empty());
    assert!(sent_in(&mut s, 1500).is_empty(), "nothing in the gap");
    assert_eq!(frame(&mut s, 6, true), [(FrameKind::REJ, Some(5), true)]);
    // the frame with the poll is lost each time: T2 acknowledges, later at first
    for (ns, late) in [(5, true), (7, true), (8, false)] {
        assert!(frame(&mut s, ns, false).is_empty());
        let out = sent_in(&mut s, 1500);
        assert_eq!(out.is_empty(), late, "{ns}: {out:?}");
        assert_eq!(out.len() + sent_in(&mut s, 2000).len(), 1, "{ns}");
    }
}

/// Lets `ms` pass; the times at which B polls with an RR, each answered with `answer`.
fn busy_polls(s: &mut Sim, ms: u32, answer: Option<u8>) -> Vec<u32> {
    let mut polls = Vec::new();
    for t in 1..=ms / 100 {
        s.b.engine.advance(100);
        s.b.engine.process();
        for f in sent_by_b(s) {
            assert!(f.kind() == FrameKind::RR && f.cmd && f.pf, "{f:?}");
            polls.push(t * 100);
            if let Some(ctl) = answer {
                input_ctl(s, ctl, false);
                s.b.engine.process();
            }
        }
    }
    polls
}

/// B has data, A has acknowledged all before and is not ready to receive.
fn waits_for_a(p: Params) -> Sim {
    let mut s = connected_b(ax25::AirTime::Off);
    s.b.engine.set_params(p);
    assert!(s.b.engine.send_data(s.b.handle, b"one"));
    s.b.engine.process();
    assert_eq!(sent_by_b(&mut s).len(), 1);
    input_ctl(&mut s, 0x25, false);
    assert_eq!(s.b.info().unwrap().state, State::RemoteBusy);
    s
}

#[test]
fn a_busy_station_is_asked_while_data_waits() {
    for t3 in [0, 180_000] {
        let p = Params { t3, ..test_params() };
        // nothing waits: T3 only
        let mut s = waits_for_a(p);
        assert_eq!(busy_polls(&mut s, 170_000, Some(0x35)), []);
        // less and less often as long as it is busy
        assert!(s.b.engine.send_data(s.b.handle, b"two"));
        s.b.engine.process();
        assert_eq!(s.b.engine.next_timeout(), Some(10_000));
        let polls = busy_polls(&mut s, 200_000, Some(0x35));
        assert_eq!(polls, [10_000, 30_000, 70_000, 130_000, 190_000], "T3 {t3}");
        // its RR has been lost: the answer to the next poll lets the data go
        s.b.engine.advance(50_000);
        let f = sent_by_b(&mut s);
        assert!(f.len() == 1 && f[0].cmd && f[0].pf, "{f:?}");
        input_ctl(&mut s, 0x31, false);
        s.b.engine.process();
        let f = sent_by_b(&mut s);
        assert!(f.len() == 1 && f[0].kind() == FrameKind::I && f[0].info == b"two", "{f:?}");
        // the next time it starts again
        input_ctl(&mut s, 0x45, false);
        assert!(s.b.engine.send_data(s.b.handle, b"three"));
        s.b.engine.process();
        assert_eq!(busy_polls(&mut s, 12_000, Some(0x55)), [10_000]);
    }
}

#[test]
fn a_busy_station_that_has_gone_is_noticed() {
    let mut s = waits_for_a(Params { t3: 0, ..test_params() });
    assert!(s.b.engine.send_data(s.b.handle, b"two"));
    s.b.engine.process();
    for _ in 0..4000 {
        s.b.engine.advance(100);
        s.b.engine.process();
        s.b.handle_events();
    }
    assert_eq!(s.b.reason, Some(Reason::LinkFailure));
}

#[test]
fn a_busy_station_that_says_it_is_ready_is_not_asked() {
    let mut s = waits_for_a(test_params());
    assert!(s.b.engine.send_data(s.b.handle, b"two"));
    assert_eq!(busy_polls(&mut s, 5000, None), []);
    input_ctl(&mut s, 0x21, false);
    s.b.engine.process();
    assert_eq!(sent_by_b(&mut s).len(), 1);
    input_ctl(&mut s, 0x41, false);
    assert_eq!(busy_polls(&mut s, 100_000, None), []);
}

/// The disconnect after the data waits for the station; a second one does not.
#[test]
fn a_busy_station_is_left_without_the_data() {
    let mut s = waits_for_a(test_params());
    assert!(s.b.engine.send_data(s.b.handle, b"two"));
    s.b.engine.disconnect(s.b.handle, false);
    let polls = busy_polls(&mut s, 80_000, Some(0x35));
    assert_eq!(polls.len(), 3, "still there: {polls:?}");
    s.b.engine.disconnect(s.b.handle, true);
    let f = sent_by_b(&mut s);
    assert!(f.len() == 1 && f[0].kind() == FrameKind::DISC, "{f:?}");
    input_ctl(&mut s, 0x73, false);
    assert_eq!(s.b.reason, Some(Reason::Normal));
}
