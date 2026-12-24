//! The DAMA master against the engine as slave and against a TNC without DAMA: one radio channel
//! with air time, TXDELAY and carrier sense, on a virtual clock. A slave sends as soon as it
//! may, without looking at the channel, so that two of them at once would show.

use ax25::{
    AirTime, Callsign, Control, Digi, Engine, EventKind, Frame, FrameKind, PID_TEXT, Params,
    Reason, State, Supervisory, Unnumbered, Window,
};

const NODE: &str = "DB0NOD";
const TXDELAY: u64 = 200;
const STEP: u64 = 10;

fn call(s: &str) -> Callsign {
    Callsign::parse(s).unwrap()
}

fn params(air: AirTime) -> Params {
    Params { max_frame: 4, irtt: 3000, t2: 100, air, ..Params::default() }
}

/// A link of the node or the one of a station.
#[derive(Default)]
struct Conn {
    handle: u32,
    /// The other station.
    peer: String,
    up: bool,
    ended: Option<Reason>,
    /// Takes nothing.
    full: bool,
    received: Vec<u8>,
    to_send: Vec<u8>,
}

struct Station {
    call: String,
    engine: Engine,
    conns: Vec<Conn>,
    /// Handed over to the TNC.
    queue: Vec<Vec<u8>>,
    /// Neither hears nor sends any more.
    gone: bool,
    /// Knows nothing of DAMA: the DAMA bit of what it hears is set.
    no_dama: bool,
}

/// A transmission: who, until when, and its frames with the time each has come.
struct Transmission {
    from: usize,
    until: u64,
    frames: Vec<(u64, Vec<u8>)>,
    lost: bool,
}

/// A frame on the air.
struct Sent {
    at: u64,
    from: usize,
    frame: Frame,
}

struct Net {
    now: u64,
    /// The speed of the channel, and what the engines know of it.
    bps: u64,
    params: Params,
    /// The first one is the node.
    stations: Vec<Station>,
    air: Vec<Transmission>,
    log: Vec<Sent>,
    /// Transmissions of two users at the same time.
    overlaps: u32,
    /// Percent of the frames lost.
    loss: u64,
    rng: u64,
}

impl Net {
    fn new() -> Net {
        Net::on(9600, AirTime::Rate(9600))
    }

    fn on(bps: u64, air: AirTime) -> Net {
        let mut net = Net {
            now: 0,
            bps,
            params: params(air),
            stations: Vec::new(),
            air: Vec::new(),
            log: Vec::new(),
            overlaps: 0,
            loss: 0,
            rng: 4711,
        };
        let node = net.station(NODE);
        net.stations[node].engine.set_dama_master(true);
        net
    }

    fn station(&mut self, call: &str) -> usize {
        let mut engine = Engine::new();
        engine.set_params(self.params);
        engine.set_own_calls(&[call]);
        self.stations.push(Station {
            call: call.to_string(),
            engine,
            conns: Vec::new(),
            queue: Vec::new(),
            gone: false,
            no_dama: false,
        });
        self.stations.len() - 1
    }

    fn random(&mut self, n: u64) -> u64 {
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        (self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) % n
    }

    /// A station that connects to the node.
    fn user(&mut self, call: &str) -> usize {
        let i = self.station(call);
        self.connect(i, NODE);
        i
    }

    fn connect(&mut self, i: usize, to: &str) {
        let s = &mut self.stations[i];
        let handle = s.engine.connect(&s.call.clone(), to).unwrap();
        s.conns.push(Conn { handle, peer: to.to_string(), ..Conn::default() });
    }

    fn step(&mut self) {
        self.now += STEP;
        let now = self.now;
        // what has come
        let mut due = Vec::new();
        for t in &mut self.air {
            let n = t.frames.iter().take_while(|(at, _)| *at <= now).count();
            due.extend(t.frames.drain(..n).map(|(_, f)| (t.from, t.lost, f)));
        }
        self.air.retain(|t| t.until > now);
        for s in &mut self.stations {
            s.engine.advance(STEP as u32);
        }
        for (from, lost, raw) in due {
            if self.stations[from].gone {
                continue;
            }
            self.log.push(Sent { at: now, from, frame: Frame::decode(&raw).unwrap() });
            for i in 0..self.stations.len() {
                let bad = self.random(100) < self.loss;
                let s = &mut self.stations[i];
                if i == from || s.gone || lost || bad {
                    continue;
                }
                let mut raw = raw.clone();
                if s.no_dama {
                    raw[13] |= 0x20;
                }
                s.engine.input(&raw);
            }
        }
        for i in 0..self.stations.len() {
            self.stations[i].work();
            self.transmit(i);
        }
    }

    /// The TNC of station `i` sends all it has in one transmission.
    fn transmit(&mut self, i: usize) {
        let polled = self.stations[i].engine.dama();
        let busy = self.air.iter().any(|t| t.from == i || !polled);
        let s = &mut self.stations[i];
        // the device waits for the channel with frames
        s.engine.set_waiting(busy && !s.queue.is_empty());
        if s.queue.is_empty() || s.gone || busy {
            return;
        }
        // those without DAMA wait a random time for their turn, the node does not
        if i != 0 && !polled && self.random(10) != 0 {
            return;
        }
        let mut at = self.now + TXDELAY;
        let bps = self.bps;
        let frames: Vec<_> = std::mem::take(&mut self.stations[i].queue)
            .into_iter()
            .map(|f| {
                at += (f.len() as u64 + 4) * 8000 / bps;
                (at, f)
            })
            .collect();
        let overlap = !self.air.is_empty();
        if overlap {
            self.overlaps += 1;
            self.air.iter_mut().for_each(|t| t.lost = true);
        }
        self.air.push(Transmission { from: i, until: at, frames, lost: overlap });
    }

    fn run(&mut self, ms: u64) {
        let end = self.now + ms;
        while self.now < end {
            self.step();
        }
    }

    /// Until `done`, for at most `ms`.
    #[track_caller]
    fn run_until(&mut self, ms: u64, done: impl Fn(&Net) -> bool) {
        let end = self.now + ms;
        while !done(self) {
            assert!(self.now < end, "not done after {ms} ms");
            self.step();
        }
    }

    /// The node's link to the station `i`.
    fn at_node(&mut self, i: usize) -> &mut Conn {
        let peer = self.stations[i].call.clone();
        self.stations[0].conns.iter_mut().rev().find(|c| c.peer == peer).unwrap()
    }

    /// What the node has got from the station `i`.
    fn from(&self, i: usize) -> &Vec<u8> {
        let c = &self.stations[0].conns;
        &c.iter().find(|c| c.peer == self.stations[i].call).unwrap().received
    }

    fn all_up(&self) -> bool {
        self.stations[1..].iter().all(|s| s.conns.iter().all(|c| c.up))
    }

    /// The polls of the node to the station `i` from the time `from` on.
    fn polls(&self, i: usize, from: u64) -> Vec<u64> {
        let to = call(&self.stations[i].call);
        self.log
            .iter()
            .filter(|s| s.from == 0 && s.at >= from)
            .filter(|s| s.frame.dest == to && s.frame.cmd && s.frame.pf)
            .map(|s| s.at)
            .collect()
    }
}

impl Station {
    /// The host: takes every connect, sends what there is to send.
    fn work(&mut self) {
        self.engine.process();
        for e in self.engine.take_events() {
            let conn = self.conns.iter_mut().find(|c| c.handle == e.handle && e.handle != 0);
            match e.kind {
                EventKind::Incoming | EventKind::NodeIncoming { .. } => {
                    self.engine.accept(e.handle);
                    let peer = e.path.split(' ').next().unwrap().to_string();
                    self.conns.push(Conn { handle: e.handle, peer, up: true, ..Conn::default() });
                }
                EventKind::Connected => conn.unwrap().up = true,
                EventKind::Disconnected(r) => {
                    let c = conn.unwrap();
                    c.up = false;
                    c.ended = Some(r);
                }
                EventKind::Data(d) | EventKind::NodeData { data: d, .. } => {
                    conn.unwrap().received.extend(d)
                }
                EventKind::FrameReject { .. } | EventKind::LinkReset { .. } => {
                    panic!("{}: {e:?}", self.call)
                }
                _ => {}
            }
        }
        for c in &mut self.conns {
            self.engine.set_host_room(c.handle, if c.full { 0 } else { 100 });
            while c.up
                && !c.to_send.is_empty()
                && self.engine.link_info(c.handle).is_some_and(|i| i.unack < 8)
            {
                let n = c.to_send.len().min(200);
                let d: Vec<u8> = c.to_send.drain(..n).collect();
                assert!(self.engine.send_data(c.handle, &d));
            }
        }
        self.engine.process();
        self.queue.extend(self.engine.take_outbox());
    }
}

fn text(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| b'a' + ((i * 7 + seed * 5 + i / 31) % 26) as u8).collect()
}

#[test]
fn several_users_share_the_channel() {
    let mut net = Net::new();
    let users: Vec<usize> =
        ["DG1AAA", "DG1BBB", "DG1CCC", "DG1DDD"].iter().map(|c| net.user(c)).collect();
    net.run_until(120_000, |n| n.all_up());
    net.run(3000);
    net.overlaps = 0;
    let start = net.now;
    // much from the first, a little from the second, much to the third, the last is silent
    let (much, little, down) = (text(12_000, 1), text(300, 2), text(12_000, 3));
    net.stations[users[0]].conns[0].to_send = much.clone();
    net.stations[users[1]].conns[0].to_send = little.clone();
    net.at_node(users[2]).to_send = down.clone();
    net.run_until(120_000, |n| {
        let got = |i: usize| n.stations[0].conns.iter().find(|c| c.peer == n.stations[i].call);
        got(users[0]).unwrap().received == much
            && got(users[1]).unwrap().received == little
            && n.stations[users[2]].conns[0].received == down
    });
    assert_eq!(net.overlaps, 0, "two stations at once");
    assert!(net.stations.iter().flat_map(|s| &s.conns).all(|c| c.ended.is_none()));

    for s in net.log.iter().filter(|s| s.at >= start) {
        let f = &s.frame;
        // the node marks its frames, and speaks only to poll
        assert_eq!(f.dama, s.from == 0, "{f:?}");
        assert!(s.from == 0 || !(f.cmd && f.pf), "a slave polls: {f:?}");
        assert!(s.from != 0 || f.cmd, "an answer to a slave: {f:?}");
    }
    // who sends is polled more often than who is silent; that one not less than it must
    let polls: Vec<usize> = users.iter().map(|&u| net.polls(u, start).len()).collect();
    assert!(polls[0] > 2 * polls[3], "{polls:?}");
    assert!(polls[3] >= 3, "{polls:?}");
    // I frames of the node: the poll in the last one of the window
    let to = call("DG1CCC");
    let i: Vec<_> = net
        .log
        .iter()
        .filter(|s| s.from == 0 && s.frame.dest == to && s.frame.kind() == FrameKind::I)
        .collect();
    assert_eq!(i.len(), 60, "nothing twice");
    let bursts = i.iter().filter(|s| s.frame.pf).count();
    assert!((15..=20).contains(&bursts), "{bursts} bursts of up to 4");
}

#[test]
fn two_senders_get_the_same_share() {
    let mut net = Net::new();
    let (a, b) = (net.user("DG1AAA"), net.user("DG1BBB"));
    net.run_until(60_000, |n| n.all_up());
    for u in [a, b] {
        net.stations[u].conns[0].to_send = text(100_000, u);
    }
    net.run(60_000);
    let (ra, rb) = (net.at_node(a).received.len(), net.at_node(b).received.len());
    assert!(ra > 10_000 && ra.abs_diff(rb) * 10 < ra, "{ra} and {rb} bytes");
}

#[test]
fn a_silent_user_is_polled_every_ten_seconds() {
    let mut net = Net::new();
    let a = net.user("DG1AAA");
    net.run_until(60_000, |n| n.all_up());
    // from 9 on: after 44 polls without an I frame
    net.run(90_000);
    let from = net.now;
    net.run(60_000);
    let polls = net.polls(a, from);
    assert!((5..=6).contains(&polls.len()), "{polls:?}");
    // it is there at once again when there is something for it
    net.at_node(a).to_send = b"hello".to_vec();
    net.run_until(1500, |n| n.stations[1].conns[0].received == b"hello");
    // and after it has sent something
    net.stations[a].conns[0].to_send = b"hi".to_vec();
    net.run_until(12_000, |n| n.stations[0].conns[0].received == b"hi");
    let from = net.now;
    net.run(5000);
    assert!(net.polls(a, from).len() > 5);
}

#[test]
fn a_user_that_vanishes_ends_as_a_link_failure() {
    let mut net = Net::new();
    let (a, b) = (net.user("DG1AAA"), net.user("DG1BBB"));
    net.run_until(60_000, |n| n.all_up());
    net.at_node(a).to_send = b"lost".to_vec();
    net.stations[a].gone = true;
    let from = net.now;
    net.stations[b].conns[0].to_send = text(200_000, 1);
    net.run_until(150_000, |n| n.stations[0].conns.iter().any(|c| c.ended.is_some()));
    // 90 s without an answer, as without DAMA
    assert_eq!(net.at_node(a).ended, Some(Reason::LinkFailure));
    assert!((90_000..115_000).contains(&(net.now - from)), "after {} ms", net.now - from);
    // three polls in the round, then one every 10 s: the others hardly notice
    let polls = net.polls(a, from).len();
    assert!((10..=13).contains(&polls), "{polls}");
    assert!(net.at_node(b).received.len() > 40_000, "{}", net.at_node(b).received.len());
    // a DISC without poll says goodbye
    net.run(5000);
    let last = net.log.iter().rfind(|s| s.frame.dest == call("DG1AAA")).unwrap();
    assert_eq!((last.frame.kind(), last.frame.pf), (FrameKind::DISC, false));
}

#[test]
fn new_users_connect_while_others_are_polled() {
    let mut net = Net::new();
    for c in ["DG1AAA", "DG1BBB"] {
        let u = net.user(c);
        net.run_until(60_000, |n| n.all_up());
        net.stations[u].conns[0].to_send = text(500_000, u);
    }
    for c in ["DG2AAA", "DG2BBB", "DG2CCC"] {
        net.user(c);
        net.run_until(60_000, |n| n.all_up());
        net.run(500);
    }
    // the pause for connects: every 30 s a second in which the node polls no one
    let from = net.now;
    net.run(100_000);
    // (otherwise the channel is quiet for the longest frame and a TXDELAY)
    let times: Vec<u64> = net.log.iter().map(|s| s.at).filter(|at| *at >= from).collect();
    let pauses = times.windows(2).filter(|w| w[1] - w[0] > 1000).count();
    assert!((3..=4).contains(&pauses), "{pauses} pauses");
}

#[test]
fn the_node_connects_and_disconnects_in_its_turn() {
    let mut net = Net::new();
    let a = net.user("DG1AAA");
    net.run_until(60_000, |n| n.all_up());
    net.stations[a].conns[0].to_send = text(500_000, 1);
    let b = net.station("DG1BBB");
    net.connect(0, "DG1BBB");
    net.run_until(10_000, |n| n.stations[0].conns.iter().all(|c| c.up));
    assert!(net.stations[b].conns[0].up);
    // SABM with poll and the mark
    let sabm = net.log.iter().find(|s| s.from == 0 && s.frame.kind() == FrameKind::SABM).unwrap();
    assert!(sabm.frame.pf && sabm.frame.dama);
    assert_eq!(net.at_node(b).peer, "DG1BBB");

    let h = net.at_node(b).handle;
    net.stations[0].engine.disconnect(h, false);
    net.run_until(10_000, |n| n.stations[b].conns[0].ended.is_some());
    net.run(2000);
    assert_eq!(net.at_node(b).ended, Some(Reason::Normal));

    // the user disconnects: its DISC comes with a poll, the UA between two users
    net.stations[a].conns[0].to_send.clear();
    let h = net.stations[a].conns[0].handle;
    net.stations[a].engine.disconnect(h, true);
    net.run_until(20_000, |n| n.stations[a].conns[0].ended.is_some());
    assert_eq!(net.at_node(a).ended, Some(Reason::Normal));
    // no one left: the node is silent
    net.run(1000);
    let from = net.now;
    net.run(60_000);
    assert!(net.log.iter().all(|s| s.at < from));
    assert_eq!(net.stations[0].engine.next_timeout(), None);

    // a station that is not there
    net.connect(0, "DG1XYZ");
    net.run_until(150_000, |n| n.stations[0].conns.iter().all(|c| c.ended.is_some()));
    assert_eq!(net.stations[0].conns.last().unwrap().ended, Some(Reason::LinkFailure));
}

/// Both ways with this loss (percent), as fast as `ms`.
#[track_caller]
fn lossy(mut net: Net, loss: u64, seed: u64, ms: u64) {
    net.rng = seed;
    let (a, b) = (net.user("DG1AAA"), net.user("DG1BBB"));
    net.run_until(120_000, |n| n.all_up());
    net.overlaps = 0;
    net.loss = loss;
    let data = [text(8000, 1), text(8000, 2), text(8000, 3)];
    net.stations[a].conns[0].to_send = data[0].clone();
    net.at_node(a).to_send = data[1].clone();
    net.at_node(b).to_send = data[2].clone();
    net.run_until(ms, |n| {
        *n.from(1) == data[0]
            && n.stations[1].conns[0].received == data[1]
            && n.stations[2].conns[0].received == data[2]
    });
    assert_eq!(net.overlaps, 0, "two stations at once");
}

#[test]
fn master_and_slaves_lose_frames() {
    for seed in 1..=20 {
        lossy(Net::new(), 5 + seed, seed, 400_000);
    }
}

#[test]
fn slower_channels_of_known_and_unknown_speed() {
    lossy(Net::on(1200, AirTime::Rate(1200)), 0, 1, 330_000);
    lossy(Net::on(1200, AirTime::Rate(1200)), 10, 1, 700_000);
    lossy(Net::on(1200, AirTime::Learn), 10, 2, 700_000);
    lossy(Net::on(9600, AirTime::Learn), 0, 3, 100_000);
}

#[test]
fn a_tnc_without_dama_gets_along() {
    let mut net = Net::new();
    let old = net.station("DG1OLD");
    net.stations[old].no_dama = true;
    net.connect(old, NODE);
    let a = net.user("DG1AAA");
    net.run_until(60_000, |n| n.all_up());
    let (up, down, other) = (text(6000, 1), text(6000, 2), text(6000, 3));
    net.stations[old].conns[0].to_send = up.clone();
    net.at_node(old).to_send = down.clone();
    net.stations[a].conns[0].to_send = other.clone();
    net.run_until(300_000, |n| {
        let c = &n.stations[0].conns;
        let got = |s: &str| &c.iter().find(|c| c.peer == s).unwrap().received;
        *got("DG1OLD") == up && *got("DG1AAA") == other && n.stations[old].conns[0].received == down
    });
    // it stays connected with nothing to do, and its own polls are answered
    net.run(400_000);
    assert!(net.stations.iter().flat_map(|s| &s.conns).all(|c| c.ended.is_none()));
    let h = net.stations[old].conns[0].handle;
    assert_eq!(net.stations[old].engine.link_info(h).unwrap().state, State::InfoTransfer);
}

#[test]
fn dama_begins_and_ends_with_links_up() {
    let mut net = Net::new();
    net.stations[0].engine.set_dama_master(false);
    let users: Vec<usize> = ["DG1AAA", "DG1BBB", "DG1CCC"].iter().map(|c| net.user(c)).collect();
    net.run_until(120_000, |n| n.all_up());
    let data: Vec<Vec<u8>> = users.iter().map(|&u| text(40_000, u)).collect();
    for &u in &users {
        net.stations[u].conns[0].to_send = data[u - 1].clone();
        net.at_node(u).to_send = data[u - 1].clone();
    }
    for on in [true, false, true, false] {
        net.run(15_000);
        net.stations[0].engine.set_dama_master(on);
        assert_eq!(net.stations[0].engine.is_dama_master(), on);
        net.run(15_000);
        // the slaves follow
        for &u in &users {
            let e = &net.stations[u].engine;
            let i = e.link_info(net.stations[u].conns[0].handle).unwrap();
            assert_eq!(i.dama, on, "{}", net.stations[u].call);
            assert_eq!(e.dama(), on);
        }
        assert!(!net.stations[0].engine.dama(), "the node is no slave");
    }
    net.run_until(1_800_000, |n| {
        users.iter().all(|&u| {
            let node = n.stations[0].conns.iter().find(|c| c.peer == n.stations[u].call).unwrap();
            node.received == data[u - 1] && n.stations[u].conns[0].received == data[u - 1]
        })
    });
}

#[test]
fn own_busy_is_told_with_the_poll() {
    let mut net = Net::new();
    let a = net.user("DG1AAA");
    net.run_until(60_000, |n| n.all_up());
    let data = text(9000, 1);
    net.stations[a].conns[0].to_send = data.clone();
    net.run(1000);
    net.at_node(a).full = true;
    net.run(20_000);
    let last = net.log.iter().rfind(|s| s.from == 0).unwrap();
    assert_eq!((last.frame.kind(), last.frame.pf), (FrameKind::RNR, true));
    // the node has data for it nevertheless
    net.at_node(a).to_send = b"wait".to_vec();
    net.run_until(3000, |n| n.stations[a].conns[0].received == b"wait");
    net.at_node(a).full = false;
    net.run_until(30_000, |n| n.stations[0].conns[0].received == data);
}

// ---------------------------------------------------------------------------------------------
// Single frames

fn frame(src: &str, dest: &str, control: impl Into<Control>, cmd: bool, pf: bool) -> Frame {
    Frame {
        src: call(src),
        dest: call(dest),
        control: control.into(),
        cmd,
        pf,
        v2: true,
        ..Frame::default()
    }
}

/// A master without a radio channel, connected to these stations and not polling yet.
fn master(users: &[&str]) -> Engine {
    let mut e = Engine::new();
    e.set_params(Params { max_frame: 7, irtt: 1000, ..Params::default() });
    e.set_own_calls(&[NODE]);
    e.set_node_calls(&[call("DB0NET")]);
    e.set_dama_master(true);
    for u in users {
        e.input(&frame(u, NODE, Unnumbered::Sabm, true, true).encode());
        let h = e.take_events()[0].handle;
        e.accept(h);
    }
    e
}

fn sent(e: &mut Engine) -> Vec<Frame> {
    e.process();
    e.take_outbox().iter().map(|f| Frame::decode(f).unwrap()).collect()
}

/// The user answers with this frame and says no more.
fn answered(e: &mut Engine, f: &Frame) -> Vec<Frame> {
    e.input(&f.encode());
    let mut out = sent(e);
    e.advance(50);
    out.extend(sent(e));
    out
}

fn rr(nr: u8) -> Control {
    Control::S { kind: Supervisory::Rr, nr }
}

#[test]
fn other_frames_go_out_between_two_users() {
    let mut e = master(&["DG1AAA", "DG1BBB"]);
    assert!(e.has_output(), "the UA wait for the next round");
    let out = sent(&mut e);
    let kinds: Vec<_> = out.iter().map(|f| (f.kind(), f.dest.to_string())).collect();
    let to = |k, c: &str| (k, c.to_string());
    assert_eq!(
        kinds,
        [to(FrameKind::UA, "DG1AAA"), to(FrameKind::UA, "DG1BBB"), to(FrameKind::RR, "DG1AAA")]
    );
    assert!(out.iter().all(|f| f.dama && f.pf));

    // meanwhile: a beacon, a frame of another station to repeat, one of the node, a DM
    assert!(e.send_ui(NODE, "QST", b"beacon"));
    let mut other = frame("DG9ZZZ", "DG1BBB", Unnumbered::Ui, true, false);
    other.via = vec![Digi { call: call("DB0NET"), repeated: true }];
    other.pid = PID_TEXT;
    assert!(e.send_frame(other.encode()));
    let mut own = frame("DB0NET", "FLXNET", Unnumbered::Ui, true, false);
    own.pid = 0xCE;
    assert!(e.send_frame(own.encode()));
    e.input(&frame("DG1CCC", NODE, Unnumbered::Disc, true, true).encode());
    assert!(sent(&mut e).is_empty(), "the first user has not answered yet");

    e.input(&frame("DG1AAA", NODE, rr(0), false, true).encode());
    let out = sent(&mut e);
    let kinds: Vec<_> = out.iter().map(Frame::kind).collect();
    use FrameKind::{DM, RR, UI};
    assert_eq!(kinds, [UI, UI, UI, DM, RR]);
    // the mark: on all of our own, not on the one of another station
    let marks: Vec<bool> = out.iter().map(|f| f.dama).collect();
    assert_eq!(marks, [true, false, true, true, true]);
    assert_eq!(out[1], other);
    assert_eq!(out[4].dest, call("DG1BBB"));
}

#[test]
fn an_answer_that_does_not_come() {
    let mut e = master(&["DG1AAA"]);
    let h = {
        sent(&mut e);
        1
    };
    // T1 of the link: 2 s
    assert_eq!(e.next_timeout(), Some(2000));
    // its frames without final keep it waiting
    e.advance(1500);
    let mut i = frame("DG1AAA", NODE, Control::I { ns: 0, nr: 0 }, true, false);
    i.pid = PID_TEXT;
    e.input(&i.encode());
    assert!(sent(&mut e).is_empty());
    assert_eq!(e.next_timeout(), Some(2000));
    // a user heard has answered, even if the final is lost
    e.advance(2000);
    let out = sent(&mut e);
    assert_eq!((out.len(), out[0].kind(), out[0].nr()), (1, FrameKind::RR, Some(1)));
    assert_eq!(e.link_info(h).unwrap().tries, 0);
    e.advance(2000);
    assert_eq!(sent(&mut e).len(), 1);
    assert_eq!(e.link_info(h).unwrap().tries, 1);

    // I frames: the poll in the last one; not answered: a short one polls again, a long one
    // does not
    let answer = |nr| frame("DG1AAA", NODE, rr(nr), false, true);
    for (len, again) in [(30, FrameKind::I), (31, FrameKind::RR)] {
        e.send_data(h, &vec![b'x'; len]);
        e.send_data(h, b"y");
        let out = answered(&mut e, &answer(0));
        let polls: Vec<_> = out.iter().map(|f| (f.kind(), f.ns(), f.pf)).collect();
        assert_eq!(polls, [(FrameKind::I, Some(0), false), (FrameKind::I, Some(1), true)]);
        e.advance(5000);
        let out = sent(&mut e);
        assert_eq!((out.len(), out[0].kind(), out[0].pf), (1, again, true));
        // both lost: they go out again
        assert_eq!(answered(&mut e, &answer(0)).len(), 2);
        assert_eq!(answered(&mut e, &answer(2))[0].kind(), FrameKind::RR);
        assert_eq!(e.link_info(h).unwrap().unack, 0);
        // the next round starts at 0 again
        answered(&mut e, &answer(2));
        e.input(&frame("DG1AAA", NODE, Unnumbered::Sabm, true, true).encode());
        e.advance(5000);
        assert_eq!(sent(&mut e).len(), 2, "UA and poll");
    }
}

#[test]
fn both_halves_of_a_connect_through_the_node_are_polled() {
    let mut e = master(&[]);
    let mut sabm = frame("DG1AAA", "DB0TST", Unnumbered::Sabm, true, true);
    sabm.via = vec![Digi { call: call("DB0NET"), repeated: false }];
    e.input(&sabm.encode());
    let near = e.take_events()[0].handle;
    let via = vec![Digi { call: call("DB0NET"), repeated: true }];
    e.connect_as(call("DG1AAA"), call("DG1BBB"), via.clone()).unwrap();
    // the SABM polls; the caller, not answered yet, is no user
    let out = sent(&mut e);
    assert_eq!((out.len(), out[0].kind(), out[0].src), (1, FrameKind::SABM, call("DG1AAA")));
    assert!(out[0].pf && out[0].dama && out[0].via == via);
    let ua = Frame { via: sabm.via.clone(), ..frame("DG1BBB", "DG1AAA", rr(0), false, true) };
    e.input(&Frame { control: Unnumbered::Ua.into(), ..ua.clone() }.encode());
    e.accept(near);
    let out = sent(&mut e);
    let kinds: Vec<_> = out.iter().map(|f| (f.dest, f.kind(), f.dama)).collect();
    let (a, b) = (call("DG1AAA"), call("DG1BBB"));
    assert_eq!(kinds, [(a, FrameKind::UA, true), (a, FrameKind::RR, true)]);
    let f = Frame { via: sabm.via.clone(), ..frame("DG1AAA", "DB0TST", rr(0), false, true) };
    assert_eq!(answered(&mut e, &f)[0].dest, b);
    assert_eq!(answered(&mut e, &ua)[0].dest, a);
}

#[test]
fn a_users_own_poll_is_answered_in_its_turn() {
    let mut e = master(&["DG1AAA", "DG1BBB"]);
    sent(&mut e);
    // the second one polls while the first is asked
    e.input(&frame("DG1BBB", NODE, rr(0), true, true).encode());
    assert!(sent(&mut e).is_empty());
    e.input(&frame("DG1AAA", NODE, rr(0), false, true).encode());
    let out = sent(&mut e);
    let kinds: Vec<_> = out.iter().map(|f| (f.dest, f.kind(), f.cmd, f.pf)).collect();
    let b = call("DG1BBB");
    assert_eq!(kinds, [(b, FrameKind::RR, false, true), (b, FrameKind::RR, true, true)]);
}

#[test]
fn a_frame_missing_is_asked_for_with_the_poll() {
    let mut e = master(&["DG1AAA"]);
    sent(&mut e);
    for (ns, pf) in [(0, false), (2, false)] {
        let mut i = frame("DG1AAA", NODE, Control::I { ns, nr: 0 }, true, pf);
        i.pid = PID_TEXT;
        e.input(&i.encode());
    }
    let out = answered(&mut e, &frame("DG1AAA", NODE, rr(0), false, true));
    assert_eq!((out.len(), out[0].kind()), (1, FrameKind::REJ));
    assert!(out[0].cmd && out[0].pf && out[0].nr() == Some(1));
}

/// The answer to a user that may still be sending waits, and the engine sleeps meanwhile.
#[test]
fn a_frame_for_a_user_that_still_sends_waits_asleep() {
    let mut e = master(&["DG1AAA"]);
    e.set_params(Params { air: AirTime::Rate(1200), ..Params::default() });
    sent(&mut e);
    e.advance(1500);
    e.input(&frame("DG1AAA", NODE, rr(0), false, true).encode());
    sent(&mut e);
    let mut i = frame("DG1AAA", NODE, Control::I { ns: 0, nr: 0 }, true, false);
    (i.pid, i.info) = (PID_TEXT, b"quit\r".to_vec());
    e.input(&i.encode());
    e.process();
    let handle = e.take_events()[0].handle;
    e.disconnect(handle, true);
    let mut wakes = 0;
    while sent(&mut e).is_empty() {
        assert!(!e.has_output());
        let ms = e.next_timeout().unwrap();
        e.advance(ms);
        wakes += 1;
    }
    assert!(wakes < 5, "{wakes}");
}

/// The window grows by one frame per turn.
#[test]
fn the_window_of_a_user() {
    let mut e = Engine::new();
    e.set_params(Params { max_frame: 7, window: Window::Grow, ..Params::default() });
    e.set_own_calls(&[NODE]);
    e.set_dama_master(true);
    e.input(&frame("DG1AAA", NODE, Unnumbered::Sabm, true, true).encode());
    let h = e.take_events()[0].handle;
    e.accept(h);
    for _ in 0..40 {
        e.send_data(h, &[b'x'; 200]);
    }
    let (mut turns, mut nr) = (Vec::new(), 0);
    for _ in 0..4 {
        let mut out = sent(&mut e);
        e.advance(100);
        out.extend(sent(&mut e));
        let n = out.iter().filter(|f| f.kind() == FrameKind::I).count() as u8;
        turns.push(n);
        nr = (nr + n) & 7;
        e.advance(100);
        e.input(&frame("DG1AAA", NODE, rr(nr), false, true).encode());
    }
    assert!(turns.windows(2).all(|t| t[1] == t[0] + 1), "{turns:?}");
}

#[test]
fn a_device_that_waits_for_the_channel_stops_the_clock() {
    let mut e = master(&["DG1AAA"]);
    sent(&mut e);
    e.set_waiting(true);
    e.advance(5000);
    assert!(sent(&mut e).is_empty());
    e.set_waiting(false);
    assert_eq!(e.next_timeout(), Some(2000));
}

#[test]
fn the_links_say_goodbye_when_the_port_closes() {
    let mut e = master(&["DG1AAA", "DG1BBB"]);
    sent(&mut e);
    e.kill_all();
    let out: Vec<_> = e.take_outbox().iter().map(|f| Frame::decode(f).unwrap()).collect();
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|f| f.kind() == FrameKind::DISC));
}

#[test]
fn a_master_is_no_ones_slave() {
    let mut e = master(&["DG1AAA"]);
    sent(&mut e);
    let poll = Frame { dama: true, ..frame("DG1AAA", NODE, rr(0), true, true) };
    e.input(&poll.encode());
    assert!(!e.dama() && !e.link_info(1).unwrap().dama);
}
