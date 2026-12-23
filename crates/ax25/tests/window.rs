//! Measures how many I frames a burst should have: a fixed O (TheFirmware) against FlexNet's
//! window that grows from 2 and against one that also shrinks after a burst acknowledged in
//! part. The channel is a half duplex radio channel with air time, TXDELAY, p-persistence,
//! collisions and bit errors. The measurement runs with
//! `cargo test -p ax25 --release --test window -- --ignored --nocapture`; the test that always
//! runs only checks that every transfer arrives.

use std::collections::VecDeque;

use ax25::{AirTime, Engine, EventKind, Params, Window};

const CALL_A: &str = "DG1FAZ-1";
const CALL_B: &str = "DB0TST";

/// A radio channel.
#[derive(Clone, Copy)]
struct Radio {
    /// Bit/s.
    baud: u32,
    /// Ms from keying to the first bit.
    txdelay: u64,
    /// Bit error rate in errors per million bits.
    ber_ppm: u32,
}

impl Radio {
    /// Ms a frame of `len` bytes (without FCS) takes on the air: FCS, flag, ~3 % bit
    /// stuffing.
    fn air(&self, len: usize) -> u64 {
        ((len as u64 + 3) * 8 * 103 / 100 * 1000).div_ceil(self.baud as u64)
    }

    /// Chance that a frame of `len` bytes arrives without a bit error.
    fn survives(&self, len: usize) -> f64 {
        let bits = ((len + 3) * 8) as f64;
        (1.0 - self.ber_ppm as f64 / 1e6).powf(bits)
    }
}

struct Station {
    engine: Engine,
    handle: u32,
    connected: bool,
    /// Frames handed to the radio, waiting for the channel.
    queue: VecDeque<Vec<u8>>,
    /// When the radio looks at the channel again.
    next_try: u64,
    received: usize,
    /// I frames put on the air.
    sent_i: u32,
    resets: u32,
}

impl Station {
    fn new(call: &str, p: Params) -> Station {
        let mut engine = Engine::new();
        engine.set_params(p);
        engine.set_own_calls(&[call]);
        Station {
            engine,
            handle: 0,
            connected: false,
            queue: VecDeque::new(),
            next_try: 0,
            received: 0,
            sent_i: 0,
            resets: 0,
        }
    }

    fn events(&mut self) {
        for e in self.engine.take_events() {
            match e.kind {
                EventKind::Incoming => {
                    self.handle = e.handle;
                    self.engine.accept(e.handle);
                    self.connected = true;
                }
                EventKind::Connected => self.connected = true,
                EventKind::Data(d) => self.received += d.len(),
                EventKind::LinkReset { .. } => self.resets += 1,
                _ => {}
            }
        }
    }
}

/// A frame on the air: when its last bit is out, to whom, and whether it arrives.
struct OnAir {
    end: u64,
    to_b: bool,
    data: Vec<u8>,
    ok: bool,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11
    }

    fn unit(&mut self) -> f64 {
        self.next() as f64 / (1u64 << 53) as f64
    }
}

struct Outcome {
    /// Ms until B had everything; None if not within the limit.
    ms: Option<u64>,
    /// I frames A put on the air.
    sent_i: u32,
}

const PACLEN: usize = 200;
/// p-persistence 63 (a chance of 1/4) and a slot time of 100 ms, the KISS defaults of Paxon.
const PERSISTENCE: f64 = 0.25;
const SLOT: u64 = 100;
const STEP: u64 = 10;

/// A sends `size` bytes to B.
fn transfer(radio: Radio, max_frame: u32, window: Window, size: usize, seed: u64) -> Outcome {
    transfer_air(radio, AirTime::Rate(radio.baud), max_frame, window, size, seed)
}

/// As [`transfer`], with the engines told `air` about the channel.
fn transfer_air(
    radio: Radio,
    air: AirTime,
    max_frame: u32,
    window: Window,
    size: usize,
    seed: u64,
) -> Outcome {
    let p = Params {
        max_frame,
        window,
        // F 300, as a new device has it
        irtt: 3000,
        n2: 0,
        t2: 100,
        air,
        ..Params::default()
    };
    let mut a = Station::new(CALL_A, p);
    let mut b = Station::new(CALL_B, p);
    let mut rng = Rng(seed | 1);
    let mut air: Vec<OnAir> = Vec::new();
    let mut busy_until = 0u64;
    let mut sent = 0usize;
    a.handle = a.engine.connect(CALL_A, CALL_B).unwrap();
    let limit = 4 * 3600 * 1000;
    let mut now = 0u64;
    while now < limit {
        now += STEP;
        a.engine.advance(STEP as u32);
        b.engine.advance(STEP as u32);
        // frames whose last bit is out reach the other station
        let (done, rest): (Vec<OnAir>, Vec<OnAir>) = air.drain(..).partition(|f| f.end <= now);
        air = rest;
        for f in done.into_iter().filter(|f| f.ok) {
            let to = if f.to_b { &mut b } else { &mut a };
            to.engine.input(&f.data);
        }
        a.events();
        b.events();
        if a.connected {
            while sent < size && a.engine.link_info(a.handle).is_some_and(|i| i.unack < 8) {
                let n = PACLEN.min(size - sent);
                if !a.engine.send_data(a.handle, &vec![b'x'; n]) {
                    break;
                }
                sent += n;
            }
        }
        if b.connected {
            b.engine.set_host_room(b.handle, 1000);
        }
        a.engine.process();
        b.engine.process();
        a.events();
        b.events();
        if b.received >= size {
            return Outcome { ms: Some(now), sent_i: a.sent_i };
        }
        a.queue.extend(a.engine.take_outbox());
        b.queue.extend(b.engine.take_outbox());
        // channel access: p-persistence on a free channel, every station that sends in the
        // same slot collides
        if now < busy_until {
            continue;
        }
        let mut keyed = Vec::new();
        for (is_a, s) in [(true, &mut a), (false, &mut b)] {
            if s.queue.is_empty() || now < s.next_try {
                continue;
            }
            if rng.unit() < PERSISTENCE {
                keyed.push(is_a);
            } else {
                s.next_try = now + SLOT;
            }
        }
        let collision = keyed.len() > 1;
        for is_a in keyed {
            let s = if is_a { &mut a } else { &mut b };
            let mut t = now + radio.txdelay;
            for data in s.queue.drain(..) {
                t += radio.air(data.len());
                if is_a && data.len() > 16 && data[14] & 0x01 == 0 {
                    s.sent_i += 1;
                }
                let ok = !collision && rng.unit() < radio.survives(data.len());
                air.push(OnAir { end: t, to_b: is_a, data, ok });
            }
            busy_until = busy_until.max(t);
        }
    }
    Outcome { ms: None, sent_i: a.sent_i }
}

const RADIOS: [(&str, Radio); 2] = [
    ("1200 Bd", Radio { baud: 1200, txdelay: 300, ber_ppm: 0 }),
    ("9600 Bd", Radio { baud: 9600, txdelay: 100, ber_ppm: 0 }),
];

/// Every transfer arrives, whichever window; on a clean channel without a repeat, also with
/// the F of a new device at 1200 bit/s, where a burst of 7 frames takes longer than 2 x F.
#[test]
fn every_window_gets_through() {
    for (_, radio) in RADIOS {
        for ber_ppm in [0, 200] {
            let radio = Radio { ber_ppm, ..radio };
            for window in [Window::Fixed, Window::Grow, Window::Adapt] {
                let o = transfer(radio, 7, window, 4000, 7);
                assert!(o.ms.is_some(), "{} Bd, BER {ber_ppm}, {window:?}", radio.baud);
                if ber_ppm == 0 {
                    // T1 starts once the burst can have gone out: nothing is sent twice
                    assert_eq!(o.sent_i, 20, "{} Bd, {window:?}", radio.baud);
                }
            }
        }
    }
}

#[test]
#[ignore = "measurement, see the module comment"]
fn measure_windows() {
    const SEEDS: u64 = 20;
    let size = 20_000;
    println!("{size} bytes A -> B, {PACLEN}-byte frames, mean of {SEEDS} runs");
    println!("channel  BER/1e6  loss%   O  window   time s  I frames");
    for (name, radio) in RADIOS {
        for ber_ppm in [0, 50, 100, 200, 400] {
            let radio = Radio { ber_ppm, ..radio };
            let loss = 100.0 * (1.0 - radio.survives(PACLEN + 17));
            for max_frame in [4, 7] {
                for window in [Window::Fixed, Window::Grow, Window::Adapt] {
                    let (mut ms, mut frames, mut failed) = (0, 0, 0);
                    for seed in 1..=SEEDS {
                        let o = transfer(radio, max_frame, window, size, seed * 7919);
                        match o.ms {
                            Some(t) => ms += t,
                            None => failed += 1,
                        }
                        frames += o.sent_i;
                    }
                    let runs = SEEDS - failed;
                    let secs = if runs > 0 { ms as f64 / runs as f64 / 1000.0 } else { f64::NAN };
                    println!(
                        "{name}  {ber_ppm:7}  {loss:5.1}  {max_frame:2}  {:7}  {secs:7.1}  {:8}{}",
                        format!("{window:?}"),
                        frames / SEEDS as u32,
                        if failed > 0 { format!("  ({failed} failed)") } else { String::new() }
                    );
                }
            }
        }
    }
}

/// A KISS TNC of unknown speed: until the engine has measured the channel it takes it for
/// 1200 bit/s, T1 is then longer than needed at 9600 bit/s.
#[test]
#[ignore = "measurement, see the module comment"]
fn measure_unknown_speed() {
    const SEEDS: u64 = 20;
    let size = 20_000;
    println!("{size} bytes A -> B, O 7, mean of {SEEDS} runs");
    println!("channel  BER/1e6  speed     time s  I frames");
    for (name, radio) in RADIOS {
        for ber_ppm in [0, 100, 400] {
            let radio = Radio { ber_ppm, ..radio };
            for (what, air) in [("known  ", AirTime::Rate(radio.baud)), ("learned", AirTime::Learn)]
            {
                let (mut ms, mut frames, mut runs) = (0, 0, 0);
                for seed in 1..=SEEDS {
                    let o = transfer_air(radio, air, 7, Window::Fixed, size, seed * 7919);
                    if let Some(t) = o.ms {
                        ms += t;
                        runs += 1;
                    }
                    frames += o.sent_i;
                }
                let secs = ms as f64 / runs.max(1) as f64 / 1000.0;
                let failed = SEEDS - runs;
                println!(
                    "{name}  {ber_ppm:7}  {what}  {secs:7.1}  {:8}{}",
                    frames / SEEDS as u32,
                    if failed > 0 { format!("  ({failed} failed)") } else { String::new() }
                );
            }
        }
    }
}

/// What A and B do on a channel they share with a third station both hear.
#[derive(Clone, Copy)]
struct Traffic {
    /// The third station takes this share of the time with bursts of 1 to 7 frames.
    share: f64,
    /// B sends as much as A.
    both: bool,
    /// Every other frame is short.
    mixed: bool,
    /// Bytes to send.
    size: usize,
}

/// What it took; frames of A and B put on the air.
#[derive(Default, Clone, Copy)]
struct Load {
    /// None: not done within an hour (a link reset takes data with it).
    ms: Option<u64>,
    i: u32,
    s: u32,
    polls: u32,
    resets: u32,
}

/// A transfer on a shared channel. `tells`: the device does what the soundmodem does with its
/// queue, it tells the engine that frames wait ([`Engine::set_waiting`]) and drops what is out
/// of date ([`ax25::drop_outdated`]); otherwise it is a KISS TNC.
fn shared(radio: Radio, traffic: Traffic, tells: bool, seed: u64) -> Load {
    let Traffic { share, both, mixed, size } = traffic;
    let p = Params {
        max_frame: 4,
        irtt: 3000,
        n2: 0,
        t2: 100,
        air: AirTime::Rate(radio.baud),
        ..Params::default()
    };
    let mut stations = [Station::new(CALL_A, p), Station::new(CALL_B, p)];
    let mut rng = Rng(seed | 1);
    let mut air: Vec<OnAir> = Vec::new();
    let (mut busy_until, mut third_next) = (0u64, 0u64);
    let mut sent = [0usize; 2];
    let mut load = Load::default();
    stations[0].handle = stations[0].engine.connect(CALL_A, CALL_B).unwrap();
    let mut now = 0u64;
    while now < 3600 * 1000 {
        now += STEP;
        for s in &mut stations {
            s.engine.set_waiting(tells && !s.queue.is_empty());
            s.engine.advance(STEP as u32);
        }
        let (done, rest): (Vec<OnAir>, Vec<OnAir>) = air.drain(..).partition(|f| f.end <= now);
        air = rest;
        for f in done.into_iter().filter(|f| f.ok) {
            stations[f.to_b as usize].engine.input(&f.data);
        }
        for (k, s) in stations.iter_mut().enumerate() {
            s.events();
            if s.connected {
                let want = if k == 0 || both { size } else { 0 };
                while sent[k] < want && s.engine.link_info(s.handle).is_some_and(|i| i.unack < 8) {
                    let len = if mixed && rng.unit() < 0.5 { 20 } else { PACLEN };
                    let n = len.min(want - sent[k]);
                    if !s.engine.send_data(s.handle, &vec![b'x'; n]) {
                        break;
                    }
                    sent[k] += n;
                }
                s.engine.set_host_room(s.handle, 1000);
            }
            s.engine.process();
            s.events();
            s.queue.extend(s.engine.take_outbox());
            if tells {
                ax25::drop_outdated(&mut s.queue);
            }
        }
        load.resets = stations.iter().map(|s| s.resets).sum();
        if stations[1].received >= size && (!both || stations[0].received >= size) {
            load.ms = Some(now);
            return load;
        }
        if now < busy_until {
            continue;
        }
        let mut keyed = [false; 3];
        for (k, s) in stations.iter_mut().enumerate() {
            if s.queue.is_empty() || now < s.next_try {
                continue;
            }
            keyed[k] = rng.unit() < PERSISTENCE;
            if !keyed[k] {
                s.next_try = now + SLOT;
            }
        }
        if share > 0.0 && now >= third_next {
            keyed[2] = rng.unit() < PERSISTENCE;
            if !keyed[2] {
                third_next = now + SLOT;
            }
        }
        let collision = keyed.iter().filter(|k| **k).count() > 1;
        if keyed[2] {
            let len = radio.txdelay + (1 + rng.next() % 7) * radio.air(256);
            busy_until = now + len;
            let pause = len as f64 * (1.0 - share) / share * 2.0 * rng.unit();
            third_next = busy_until + pause as u64;
        }
        for (k, s) in stations.iter_mut().enumerate().filter(|(k, _)| keyed[*k]) {
            let mut t = now + radio.txdelay;
            for data in s.queue.drain(..) {
                t += radio.air(data.len());
                let control = data[14];
                load.i += (control & 0x01 == 0) as u32;
                load.s += (control & 0x03 == 0x01) as u32;
                // a command (C bit of the destination) with P, but no U frame
                let poll = control & 0x03 != 0x03 && control & 0x10 != 0 && data[6] & 0x80 != 0;
                load.polls += poll as u32;
                let ok = !collision && rng.unit() < radio.survives(data.len());
                air.push(OnAir { end: t, to_b: k == 0, data, ok });
            }
            busy_until = busy_until.max(t);
        }
    }
    load
}

/// While the device waits for a busy channel the engine repeats nothing: several SABMs in one
/// transmission would reset the link and take data with them.
#[test]
fn a_device_that_tells_of_its_wait_gets_fewer_repeats() {
    let radio = Radio { baud: 300, txdelay: 300, ber_ppm: 0 };
    let traffic = Traffic { share: 0.6, both: true, mixed: true, size: 1000 };
    let sum = |tells| {
        (1..=10)
            .map(|seed| shared(radio, traffic, tells, seed * 7919))
            .fold((0, 0, 0), |n, l| (n.0 + l.polls, n.1 + l.resets, n.2 + l.ms.is_none() as u32))
    };
    let (told, kiss) = (sum(true), sum(false));
    assert!(told.0 * 2 < kiss.0, "polls {told:?} {kiss:?}");
    assert!(told.1 * 2 < kiss.1, "resets {told:?} {kiss:?}");
    assert!(told.2 < kiss.2, "transfers not done {told:?} {kiss:?}");
}

/// Resting T1 while the channel is busy for any reason, not only while frames of our own wait,
/// has been measured as well: with bit errors it is slower by a quarter to a third.
#[test]
#[ignore = "measurement, see the module comment"]
fn measure_shared_channel() {
    const SEEDS: u64 = 120;
    const THREADS: u64 = 4;
    let radios = [
        (Radio { baud: 300, txdelay: 300, ber_ppm: 0 }, 3000),
        (Radio { baud: 1200, txdelay: 300, ber_ppm: 0 }, 10_000),
        (Radio { baud: 9600, txdelay: 100, ber_ppm: 0 }, 20_000),
    ];
    println!("mean of {SEEDS} runs (those that got done), third: share of a third station");
    println!(
        "  Bd  third  both  mixed  BER/1e6  tells  time s   +-  I frames  S  polls  resets  not done"
    );
    for (radio, size) in radios {
        for (share, both, mixed, ber_ppm) in [
            (0.0, true, true, 0),
            (0.0, true, true, 200),
            (0.3, false, false, 0),
            (0.3, false, false, 200),
            (0.6, false, true, 0),
            (0.6, true, true, 0),
        ] {
            let radio = Radio { ber_ppm, ..radio };
            let traffic = Traffic { share, both, mixed, size };
            for tells in [false, true] {
                let part = |t| {
                    (1..=SEEDS)
                        .filter(|s| s % THREADS == t)
                        .map(|s| shared(radio, traffic, tells, s * 7919))
                        .collect::<Vec<Load>>()
                };
                let runs: Vec<Load> = std::thread::scope(|scope| {
                    let threads: Vec<_> =
                        (0..THREADS).map(|t| scope.spawn(move || part(t))).collect();
                    threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
                });
                let done: Vec<(f64, Load)> =
                    runs.iter().filter_map(|l| Some((l.ms? as f64 / 1000.0, *l))).collect();
                let n = done.len() as f64;
                let mean = |f: fn(&(f64, Load)) -> f64| done.iter().map(f).sum::<f64>() / n;
                let secs = mean(|d| d.0);
                let error = ((mean(|d| d.0 * d.0) - secs * secs) / n).sqrt();
                println!(
                    "{:4}  {share:5.1}  {both:5} {mixed:5}  {ber_ppm:7}  {tells:5}  {secs:6.1} {error:4.1}  {:8.1} {:5.1} {:5.1} {:5.2}  {}",
                    radio.baud,
                    mean(|d| d.1.i as f64),
                    mean(|d| d.1.s as f64),
                    mean(|d| d.1.polls as f64),
                    mean(|d| d.1.resets as f64),
                    runs.len() - done.len(),
                );
            }
        }
    }
}
