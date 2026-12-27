//! Whatever a TNC, the network or a hostmode firmware sends, the decoders take it: random
//! bytes and nearly valid ones into KISS, 6PACK, SRP, PR430, AGWPE, AXUDP, AXIP, IPKISS and the hostmode readers
//! and text parsers, with fixed seeds (std only). Held: nothing panics, a frame is no longer than the
//! protocol allows, the pieces the bytes arrive in do not change what is decoded, queues
//! stay bounded.

use devices::hostmode::frame::{HostReader, MAX_DATA, Read, ResponseReader};
use devices::hostmode::{latin1, text};
use devices::tnc::{Output, Protocol, TncParams};
use devices::{agwpe, axip, axudp, fcs, ipkiss, kiss, pr430, sixpack, srp, tnc7multi};
use std::time::{Duration, Instant};

/// xorshift64*.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    /// `n` bytes, `percent` of them from `special` (the control bytes of a protocol).
    fn stream(&mut self, n: usize, special: &[u8], percent: usize) -> Vec<u8> {
        (0..n)
            .map(|_| if self.chance(percent) { self.pick(special) } else { self.next() as u8 })
            .collect()
    }

    /// The stream cut into pieces of 1 to 64 bytes.
    fn pieces<'a>(&mut self, data: &'a [u8]) -> Vec<&'a [u8]> {
        let mut out = Vec::new();
        let mut rest = data;
        while !rest.is_empty() {
            let n = (1 + self.below(64)).min(rest.len());
            out.push(&rest[..n]);
            rest = &rest[n..];
        }
        out
    }
}

const RUNS: u64 = 200;
const STREAM: usize = 4096;

/// The streams of a decoder: random ones, and ones with 30 % control bytes.
fn streams(special: &[u8]) -> impl Iterator<Item = (u64, Rng, Vec<u8>)> + '_ {
    (1..=RUNS).map(move |seed| {
        let mut rng = Rng::new(seed);
        let data = rng.stream(STREAM, special, if seed % 2 == 0 { 30 } else { 0 });
        (seed, rng, data)
    })
}

#[test]
fn kiss_decoder_takes_any_bytes() {
    let special = [kiss::FEND, kiss::FESC, kiss::TFEND, kiss::TFESC, 0x00, 0x10];
    let mut frames_seen = 0;
    for (seed, mut rng, data) in streams(&special) {
        let port = (seed % 2) as u8;
        let mut whole = Vec::new();
        kiss::Decoder::new(port).input(&data, |f| whole.push(f));
        let mut pieced = Vec::new();
        let mut decoder = kiss::Decoder::new(port);
        for piece in rng.pieces(&data) {
            decoder.input(piece, |f| pieced.push(f));
        }
        assert_eq!(whole, pieced, "seed {seed}: the pieces change the frames");
        for f in &whole {
            assert!(!f.is_empty() && f.len() <= kiss::MAX_FRAME, "seed {seed}: {} bytes", f.len());
        }
        frames_seen += whole.len();

        // the protocol of the device thread on the same bytes
        let params = TncParams { kiss_port: port, ..TncParams::default() };
        let mut k = kiss::Kiss::new(&params);
        let mut out = Output::default();
        let now = Instant::now();
        k.start(now, &mut out);
        k.input(&data, now, &mut out);
        k.service(now, &mut out);
        let long: Vec<Vec<u8>> = whole.into_iter().filter(|f| ax25::is_long_enough(f)).collect();
        assert_eq!(out.frames, long, "seed {seed}");
    }
    assert!(frames_seen > 1000, "the streams hold frames ({frames_seen})");
}

/// A frame in noise comes out as it went in.
#[test]
fn kiss_frames_survive_noise() {
    for seed in 1..=RUNS {
        let mut rng = Rng::new(seed);
        let port = rng.below(16) as u8;
        let n = 1 + rng.below(kiss::MAX_FRAME);
        let frame = rng.stream(n, &[kiss::FEND, kiss::FESC, kiss::TFEND, kiss::TFESC], 20);
        // noise that ends no frame of our port by itself: the FEND closes it
        let noise = rng.below(600);
        let mut data = rng.stream(noise, &[kiss::FESC], 5);
        data.push(kiss::FEND);
        data.extend(kiss::encode(port, kiss::CMD_DATA, &frame));
        let mut got = Vec::new();
        let mut decoder = kiss::Decoder::new(port);
        for piece in rng.pieces(&data) {
            decoder.input(piece, |f| got.push(f));
        }
        assert_eq!(got.last(), Some(&frame), "seed {seed}");
    }
}

/// AGWPE: random bytes, and messages of the interface with some bytes and lengths changed.
#[test]
fn agwpe_takes_any_bytes() {
    let mut frames_seen = 0;
    for (seed, mut rng, random) in streams(&[0, 1, 4, b'K', b'G']) {
        let mut data = Vec::new();
        for _ in 0..rng.below(40) {
            let kind = rng.pick(&[agwpe::RAW_FRAME, agwpe::RAW_FRAME, agwpe::PORTS, b'U']);
            let n = rng.below(500);
            let port = rng.below(2) as u8;
            let mut m = agwpe::encode(port, kind, &rng.stream(n, b"Port1;", 50));
            if rng.chance(10) {
                let at = rng.below(m.len());
                m[at] ^= 1 << rng.below(8);
            }
            data.extend(m);
        }
        data.extend(random);
        let now = Instant::now();
        let run = |pieces: &[&[u8]]| {
            let mut a = agwpe::Agwpe::new(&TncParams::default());
            let mut out = Output::default();
            a.start(now, &mut out);
            for piece in pieces {
                a.input(piece, now, &mut out);
            }
            a.service(now, &mut out);
            out
        };
        let whole = run(&[&data]);
        assert_eq!(whole, run(&rng.pieces(&data)), "seed {seed}: the pieces change the result");
        for f in &whole.frames {
            assert!(f.len() <= kiss::MAX_FRAME, "seed {seed}: frame of {} bytes", f.len());
        }
        frames_seen += whole.frames.len();
    }
    assert!(frames_seen > 100, "the streams hold frames ({frames_seen})");
}

#[test]
fn sixpack_takes_any_bytes() {
    // priority and standard bytes of the protocol, and data characters
    let special = [0x40, 0x48, 0x50, 0x58, 0xE8, 0xE9, 0x88, 0x98, 0x80, 0xA0, 0x60, 0x3F, 0x00];
    for (seed, mut rng, data) in streams(&special) {
        let now = Instant::now();
        let run = |pieces: &[&[u8]]| {
            let mut s = sixpack::Sixpack::new(&TncParams::default()).with_seed(seed as u32);
            let mut out = Output::default();
            s.start(now, &mut out);
            for piece in pieces {
                s.input(piece, now, &mut out);
            }
            (out.frames, out.write, s.in_sync())
        };
        let whole = run(&[&data]);
        let pieced = run(&rng.pieces(&data));
        assert_eq!(whole, pieced, "seed {seed}: the pieces change the result");
        for f in &whole.0 {
            assert!(f.len() <= kiss::MAX_FRAME, "seed {seed}: frame of {} bytes", f.len());
        }
        // an answer per priority byte at most, and the frames to send
        assert!(whole.1.len() <= data.len() + 1, "seed {seed}: {} bytes written", whole.1.len());
    }
}

#[test]
fn srp_takes_any_bytes() {
    // the framing, the state of the ring, port 0 with and without a CRC, a reset
    let special = [0xC0, 0xDB, 0xDC, 0xDD, 0xFF, 0x10, 0x02, 0x80, 0x00, 0x0C];
    let mut frames_seen = 0;
    for (seed, mut rng, data) in streams(&special) {
        let now = Instant::now();
        let run = |pieces: &[&[u8]]| {
            let mut s = srp::Srp::new(&TncParams::default());
            let mut out = Output::default();
            s.start(now, &mut out);
            s.input(&srp::encode_state(1), now, &mut out);
            for piece in pieces {
                s.input(piece, now, &mut out);
            }
            s.service(now, &mut out);
            out
        };
        let whole = run(&[&data]);
        assert_eq!(whole, run(&rng.pieces(&data)), "seed {seed}: the pieces change the result");
        for f in &whole.frames {
            assert!(f.len() <= kiss::MAX_FRAME, "seed {seed}: frame of {} bytes", f.len());
        }
        frames_seen += whole.frames.len();
    }
    assert!(frames_seen > 0, "the streams hold frames");
}

/// Any frame for a port of the ring comes back as it was sent, from this port only.
#[test]
fn srp_frames_come_back() {
    for seed in 1..=RUNS * 10 {
        let mut rng = Rng::new(seed);
        let port = rng.below(srp::MAX_PORTS as usize) as u8;
        let n = 15 + rng.below(300);
        let frame = rng.stream(n, &[0xC0, 0xDB], 20);
        let now = Instant::now();
        let received = |device: u8, pieces: &[&[u8]]| {
            let params = TncParams { kiss_port: device, ..TncParams::default() };
            let mut s = srp::Srp::new(&params);
            let mut out = Output::default();
            s.input(&srp::encode_state(srp::MAX_PORTS), now, &mut out);
            pieces.iter().for_each(|p| s.input(p, now, &mut out));
            out.frames
        };
        let wire = srp::encode_data(port, &frame);
        assert_eq!(received(port, &rng.pieces(&wire)), vec![frame], "seed {seed}");
        assert!(received((port + 1) % srp::MAX_PORTS, &[&wire]).is_empty(), "seed {seed}");
    }
}

#[test]
fn tnc7multi_takes_any_bytes() {
    let special = [0xC0, 0xDB, 0xDC, 0xDD, 0x80, 0x82, 0x84, 0x88];
    for (seed, mut rng, data) in streams(&special) {
        let now = Instant::now();
        let run = |pieces: &[&[u8]]| {
            let modem = tnc7multi::Modem::default();
            let mut p = tnc7multi::Tnc7multi::new(&TncParams::default(), modem);
            let mut out = Output::default();
            pieces.iter().for_each(|piece| p.input(piece, now, &mut out));
            (out.frames, p.started())
        };
        let whole = run(&[&data]);
        assert_eq!(whole, run(&rng.pieces(&data)), "seed {seed}: the pieces change the result");
        // what the TNC gets is read as what it sends
        let frame = rng.stream(300, &special, 50);
        let wire = tnc7multi::encode(seed as u8, 150, &frame);
        assert_eq!(run(&rng.pieces(&wire)).0, vec![frame], "seed {seed}");
    }
}

/// Input, frames to send and timers mixed, the clock running: the queue stays bounded.
#[test]
fn tnc7multi_with_sending_and_timers_stays_bounded() {
    /// `MAX_QUEUE` of the module.
    const MAX_QUEUE: usize = 8192;
    let states = [0u8, 0x80, 0x84, 0x82, 0x88, 0x8E];
    for seed in 1..=RUNS {
        let mut rng = Rng::new(seed);
        let params = TncParams {
            persistence: rng.pick(&[0, 63, 255]),
            slot_time: rng.pick(&[0, 1, 10, 255]),
            tx_delay: rng.next() as u8,
            full_duplex: rng.pick(&[false, true]),
            ..TncParams::default()
        };
        let modem = tnc7multi::Modem::default();
        let mut p = tnc7multi::Tnc7multi::new(&params, modem).with_seed(seed as u32);
        let mut now = Instant::now();
        let mut out = Output::default();
        p.start(now, &mut out);
        for _ in 0..300 {
            match rng.below(10) {
                0..3 => {
                    let n = rng.below(65);
                    let data = rng.stream(n, &[0xC0, 0xDB, 0x80], 30);
                    p.input(&data, now, &mut out);
                }
                3..5 => {
                    let bits = rng.pick(&states);
                    p.input(&[0xC0, 0x80, 0, bits, 0x80 ^ bits ^ 4, 0xC0], now, &mut out);
                }
                5..7 => {
                    let frames: Vec<Vec<u8>> = (0..rng.below(4))
                        .map(|_| {
                            let n = rng.below(600);
                            rng.stream(n, &[], 0)
                        })
                        .collect();
                    p.send(&frames, now, &mut out);
                }
                7 => now += Duration::from_millis(rng.pick(&[0, 1, 10, 110, 1500, 6000])),
                _ => now += p.service(now, &mut out).unwrap_or(Duration::from_millis(100)),
            }
            assert!(p.queued() <= MAX_QUEUE, "seed {seed}: {} bytes queued", p.queued());
            out = Output::default();
        }
    }
}

#[test]
fn pr430_takes_any_bytes() {
    // as 6PACK, with the channel 7 mark and the first bytes of commands and answers
    let special = [0x40, 0x47, 0x48, 0x50, 0x58, 0xE0, 0xE8, 0x88, 0x98, 0x80, 0xA0, 0x3F, 0x3E];
    for (seed, mut rng, data) in streams(&special) {
        let now = Instant::now();
        let radio = pr430::Radio { frequency: 438_300_000, ..pr430::Radio::default() };
        let run = |pieces: &[&[u8]]| {
            let mut p = pr430::Pr430::new(&TncParams::default(), radio).with_seed(seed as u32);
            let mut out = Output::default();
            p.start(now, &mut out);
            for piece in pieces {
                p.input(piece, now, &mut out);
            }
            // the LED bytes (0x60..0x7F) follow the frame being received, piece by piece
            out.write.retain(|b| !(0x60..0x80).contains(b));
            (out.frames, out.write, p.radio(), p.info(), p.receiver(), p.pending())
        };
        let whole = run(&[&data]);
        let pieced = run(&rng.pieces(&data));
        assert_eq!(whole, pieced, "seed {seed}: the pieces change the result");
        for f in &whole.0 {
            assert!(f.len() <= 400, "seed {seed}: frame of {} bytes", f.len());
        }
    }
}

/// Input, frames to send and timers mixed, the clock running: the queue stays bounded.
#[test]
fn pr430_with_sending_and_timers_stays_bounded() {
    /// `MAX_QUEUE` of the module.
    const MAX_QUEUE: usize = 8192;
    let special = [0x40, 0x48, 0x50, 0x58, 0xE8, 0x88, 0x98, 0x80, 0xA0];
    for seed in 1..=RUNS {
        let mut rng = Rng::new(seed);
        let params = TncParams {
            persistence: rng.pick(&[0, 63, 255]),
            slot_time: rng.pick(&[0, 1, 10, 255]),
            tx_delay: rng.next() as u8,
            ..TncParams::default()
        };
        let radio = pr430::Radio {
            frequency: rng.pick(&[0, 438_300_000, 439_000_000]),
            shift: rng.pick(&[0, -7_600_000, 1_600_000]),
            mode: rng.pick(&[None, Some(pr430::Mode::Fsk), Some(pr430::Mode::Afsk)]),
            power: rng.pick(&[0, 1, 3]),
        };
        let mut p = pr430::Pr430::new(&params, radio).with_seed(seed as u32);
        let mut now = Instant::now();
        let mut out = Output::default();
        p.start(now, &mut out);
        for _ in 0..300 {
            match rng.below(10) {
                0..5 => {
                    let n = rng.below(65);
                    let data = rng.stream(n, &special, 30);
                    p.input(&data, now, &mut out);
                }
                5..7 => {
                    let frames: Vec<Vec<u8>> = (0..rng.below(4))
                        .map(|_| {
                            let n = rng.below(600);
                            rng.stream(n, &[], 0)
                        })
                        .collect();
                    p.send(&frames, now, &mut out);
                }
                7 => now += Duration::from_millis(rng.pick(&[0, 1, 10, 110, 1500, 6000])),
                _ => {
                    let wait = p.service(now, &mut out).expect("a timer");
                    assert!(wait <= Duration::from_millis(100), "seed {seed}: wait {wait:?}");
                    now += wait;
                }
            }
            assert!(p.queued() <= MAX_QUEUE, "seed {seed}: {} bytes queued", p.queued());
            out = Output::default();
        }
    }
}

/// Input, frames to send and timers mixed, the clock running: the queue stays bounded.
#[test]
fn sixpack_with_sending_and_timers_stays_bounded() {
    /// `MAX_QUEUE` of the module.
    const MAX_QUEUE: usize = 8192;
    let special = [0x40, 0x48, 0x50, 0x58, 0xE8, 0xE9, 0x88, 0x98, 0x80, 0xA0];
    for seed in 1..=RUNS {
        let mut rng = Rng::new(seed);
        let params = TncParams {
            full_duplex: seed % 5 == 0,
            persistence: rng.pick(&[0, 63, 255]),
            slot_time: rng.pick(&[0, 1, 10, 255]),
            tx_delay: rng.next() as u8,
            ..TncParams::default()
        };
        let mut s = sixpack::Sixpack::new(&params).with_seed(seed as u32);
        let mut now = Instant::now();
        let mut out = Output::default();
        s.start(now, &mut out);
        for _ in 0..300 {
            match rng.below(10) {
                0..5 => {
                    let n = rng.below(65);
                    let data = rng.stream(n, &special, 30);
                    s.input(&data, now, &mut out);
                }
                5..7 => {
                    let frames: Vec<Vec<u8>> = (0..rng.below(4))
                        .map(|_| {
                            let n = rng.below(600);
                            rng.stream(n, &[], 0)
                        })
                        .collect();
                    s.send(&frames, now, &mut out);
                }
                7 => now += Duration::from_millis(rng.pick(&[0, 1, 10, 110, 1500, 6000])),
                _ => {
                    if let Some(wait) = s.service(now, &mut out) {
                        now += wait.min(Duration::from_secs(10));
                    }
                }
            }
            assert!(s.queued() <= MAX_QUEUE, "seed {seed}: {} bytes queued", s.queued());
            for f in out.frames.drain(..) {
                assert!(f.len() <= kiss::MAX_FRAME, "seed {seed}: frame of {} bytes", f.len());
            }
            out.write.clear();
            out.debug.clear();
        }
    }
}

/// Any frame a TNC of the ring sends, after the priority byte that announces it, comes back
/// as it was sent, whatever its TXDELAY.
#[test]
fn sixpack_frames_come_back() {
    for seed in 1..=RUNS * 10 {
        let mut rng = Rng::new(seed);
        let tnc = rng.below(sixpack::MAX_TNCS as usize) as u8;
        let n = 15 + rng.below(300);
        let frame = rng.stream(n, &[], 0);
        let tx_delay = rng.next() as u8;
        let mut s = sixpack::Sixpack::new(&TncParams { kiss_port: tnc, ..TncParams::default() });
        let now = Instant::now();
        let mut out = Output::default();
        s.start(now, &mut out);
        let mut wire = vec![sixpack::RESYNC + tnc + 1, 0x98 | tnc];
        wire.extend_from_slice(&sixpack::encode(tnc, tx_delay, &frame)[1..]);
        for piece in rng.pieces(&wire) {
            s.input(piece, now, &mut out);
        }
        assert_eq!(out.frames, vec![frame], "seed {seed}");
        assert!(out.debug.is_empty(), "seed {seed}: {:?}", out.debug);
    }
}

/// Whatever comes as an IP packet: what is taken out of it is its end, behind a whole header.
#[test]
fn axip_takes_only_what_follows_an_ip_header() {
    let mut taken = 0;
    for seed in 1..=RUNS * 100 {
        let mut rng = Rng::new(seed);
        let n = rng.below(120);
        let mut packet = rng.stream(n, &[], 0);
        if n > 9 && rng.chance(70) {
            packet[0] = 0x40 | (packet[0] & 0x0F);
            packet[9] = axip::IP_PROTOCOL;
        }
        if let Some(payload) = axip::payload(&packet) {
            assert!(packet.ends_with(payload), "seed {seed}");
            let header = packet.len() - payload.len();
            assert!(
                (20..=60).contains(&header) && header.is_multiple_of(4),
                "seed {seed}: {header}"
            );
            taken += 1;
        }
    }
    assert!(taken > 0);
}

/// A packet of a TNC with IPKISS is a report or not, and no frame is taken for one: AX.25
/// addresses and the short headers of FlexNet, with and without FCS.
#[test]
fn ipkiss_takes_any_packet_and_no_frame_for_a_report() {
    let mut reports = 0;
    for seed in 1..=RUNS * 100 {
        let mut rng = Rng::new(seed);
        let n = rng.below(40);
        let packet = rng.stream(n, &[0x00, 0x01, 0x07, 0x0C, 0x40, 0x80, 0x81], 60);
        if let Some(r) = ipkiss::report(&packet) {
            reports += 1;
            if let ipkiss::Report::Version(v) = r {
                assert!(!v.is_empty() && v.len() <= 40, "seed {seed}: {v}");
            }
        }
        // a whole frame: the bytes of the addresses are letters and digits, shifted
        let n = 15 + rng.below(40);
        let mut frame = rng.stream(n, &[], 0);
        for b in &mut frame[..14] {
            *b = rng.pick(b"ABCXYZ0189 ") << 1;
        }
        assert_eq!(ipkiss::report(&frame), None, "seed {seed}");
        assert_eq!(ipkiss::report(&axudp::encode(&frame)), None, "seed {seed} with FCS");
        // a short header: bit 0 of the second byte
        let n = 7 + rng.below(40);
        let mut short = rng.stream(n, &[], 0);
        short[1] |= 1;
        short[2] |= 1;
        let with_fcs = axudp::encode(&short);
        if with_fcs.len() > 10 {
            assert_eq!(ipkiss::report(&with_fcs), None, "seed {seed} short");
        }
    }
    assert!(reports > 0);
}

#[test]
fn axudp_decodes_only_what_has_its_fcs() {
    let mut accepted = 0;
    for seed in 1..=RUNS * 100 {
        let mut rng = Rng::new(seed);
        let n = rng.below(300);
        let mut datagram = rng.stream(n, &[], 0);
        match rng.below(4) {
            // a frame as sent
            0 => datagram = axudp::encode(&datagram),
            // one with a bit turned over, or cut off
            1 => {
                datagram = axudp::encode(&datagram);
                let i = rng.below(datagram.len());
                datagram[i] ^= 1 << rng.below(8);
            }
            2 => {
                datagram = axudp::encode(&datagram);
                datagram.truncate(rng.below(datagram.len() + 1));
            }
            _ => {}
        }
        match axudp::decode(&datagram) {
            Ok(frame) => {
                assert!(fcs::check_fcs(&datagram), "seed {seed}: accepted without FCS");
                assert_eq!(frame, &datagram[..datagram.len() - 2], "seed {seed}");
                assert_eq!(axudp::encode(frame), datagram, "seed {seed}");
                accepted += 1;
            }
            Err(axudp::Discard::TooShort) => assert!(datagram.len() < 17, "seed {seed}"),
            Err(axudp::Discard::BadFcs) => assert!(!fcs::check_fcs(&datagram), "seed {seed}"),
            Err(other) => panic!("seed {seed}: {other:?}"),
        }
    }
    assert!(accepted > 1000, "valid datagrams among them ({accepted})");
}

/// A turned bit is always seen (CRC-16), so a frame never arrives changed.
#[test]
fn axudp_refuses_a_turned_bit() {
    for seed in 1..=RUNS * 20 {
        let mut rng = Rng::new(seed);
        let n = 15 + rng.below(300);
        let frame = rng.stream(n, &[], 0);
        let mut datagram = axudp::encode(&frame);
        assert_eq!(axudp::decode(&datagram), Ok(&frame[..]), "seed {seed}");
        let i = rng.below(datagram.len());
        datagram[i] ^= 1 << rng.below(8);
        assert_eq!(axudp::decode(&datagram), Err(axudp::Discard::BadFcs), "seed {seed}");
    }
}

#[test]
fn hostmode_readers_end_within_a_frame() {
    // channel, code, length, 256 bytes
    const LONGEST: usize = 3 + MAX_DATA;
    let (mut done, mut bad) = (0, 0);
    for (seed, mut rng, data) in streams(&[0, 1, 2, 3, 4, 5, 6, 7, 255]) {
        let mut rest = &data[..];
        while !rest.is_empty() {
            // mostly the channel the answer is waited for on
            let channel = if rng.chance(80) { rest[0] } else { rng.next() as u8 };
            let mut reader = ResponseReader::new(channel);
            let mut used = 0;
            let mut end = None;
            for &b in rest {
                used += 1;
                match reader.push(b) {
                    Read::More => {}
                    other => {
                        end = Some(other);
                        break;
                    }
                }
            }
            rest = &rest[used..];
            match end {
                Some(Read::Done(r)) => {
                    assert!(used <= LONGEST, "seed {seed}: done after {used} bytes");
                    assert!(r.data.len() <= MAX_DATA, "seed {seed}: {} bytes", r.data.len());
                    assert_eq!(r.channel, channel);
                    // as text and coded again without panic
                    let _ = (r.text(), r.encode());
                    done += 1;
                }
                Some(Read::Bad(_)) => {
                    assert!(used <= LONGEST, "seed {seed}: bad after {used} bytes");
                    bad += 1;
                }
                // the stream ended in an answer
                _ => assert!(used < LONGEST, "seed {seed}: no end after {used} bytes"),
            }
        }

        // the TNC's side of the line
        let mut host = HostReader::default();
        for &b in &data {
            if let Some(f) = host.push(b) {
                assert!((1..=MAX_DATA).contains(&f.data.len()), "seed {seed}");
            }
        }
    }
    assert!(done > 1000 && bad > 1000, "answers and wrong bytes among them ({done}, {bad})");
}

/// Texts a firmware sends, to be cut and changed.
const TEXTS: [&str; 24] = [
    "1:fm DG1FAZ to DB0DAR-8 via DB0AIS ctl RR4-",
    "fm DL1XYZ to DB0ABC ctl I32^ pid F0 [DAMA]",
    "fm DL1XYZ to DB0ABC via DB0AA* DB0BB DB0CC-15 ctl I07+ pid CF",
    "fm DL1XYZ to CQ ctl UI^ pid F0",
    "fm DL1XYZ to DB0ABC ctl RNR3v",
    "fm DL1XYZ to DB0ABC ctl SABM+",
    "fm DL1XYZ to DB0ABC ctl FRMR-",
    "fm DL1XYZ to DB0ABC ctl I\u{e4}\u{f6}^ pid F0",
    "1:(3) CONNECTED to DB0ABC via DB0XYZ",
    "(12) DISCONNECTED fm DL1XYZ",
    "(2) LINK RESET to DB0ABC",
    "(2) LINK RESET fm DB0ABC",
    "(2) FRAME REJECT 87 00 01",
    "(1) BUSY fm DB0ABC via DB0XYZ",
    "(1) LINK FAILURE with DB0ABC",
    "1:DB0ABC via DB0XYZ - 12.03.26 12:00:00",
    "DB0ABC-0 V DB0XYZ-15  db0aa",
    "CHANNEL NOT CONNECTED",
    "1: CHANNEL NOT CONNECTED",
    "0 0 1 2 0 4",
    "4294967295 99999999999999999999 -1 0 0 0",
    "Current port settings: SCS - 1200/2400 Bd AFSK MODEM at 1200 baud.",
    "Current port settings: NO MODEM",
    "TheFirmware Version 2.7b DAMA/SMACK TNC2 (10 Channel) TURBO-FIRMWARE PTC-II",
];

/// A text of the list, cut, with characters put in or replaced; or bytes as Latin-1.
fn changed_text(rng: &mut Rng) -> String {
    if rng.chance(15) {
        let n = rng.below(120);
        return latin1(&rng.stream(n, b" :()-*0123456789fmtoviactlpid", 40));
    }
    let mut chars: Vec<char> = rng.pick(&TEXTS).chars().collect();
    let odd = [
        '\0',
        ' ',
        ':',
        '(',
        ')',
        '-',
        '*',
        '^',
        '+',
        '9',
        '\u{80}',
        '\u{e4}',
        '\u{ff}',
        '\u{df}',
        '\u{130}',
        '\u{1f600}',
        '\u{fb03}',
    ];
    for _ in 0..rng.below(4) {
        let at = rng.below(chars.len() + 1);
        match rng.below(4) {
            0 => chars.truncate(at),
            1 => chars.insert(at, rng.pick(&odd)),
            2 if at < chars.len() => chars[at] = rng.pick(&odd),
            3 if at < chars.len() => {
                chars.remove(at);
            }
            _ => {}
        }
    }
    chars.into_iter().collect()
}

#[test]
fn hostmode_text_parsers_take_any_text() {
    let (mut headers, mut messages, mut statuses) = (0, 0, 0);
    for seed in 1..=RUNS * 250 {
        let mut rng = Rng::new(seed);
        let s = changed_text(&mut rng);
        let other = changed_text(&mut rng);
        let fw = text::firmware(&s);
        assert!(!fw.name.is_empty());
        if let Some(st) = text::tnc_status(&s) {
            let _ = text::tnc_frames(&st);
            statuses += 1;
        }
        let _ = text::frack_seconds(rng.next() as u32, fw.millisec);
        let _ = text::starts_text(&s, &other);
        if let Some((_, rest)) = text::link_message(&s) {
            let _ = text::connect_path(&rest);
            messages += 1;
        }
        let _ = text::connect_path(&s);
        let _ = text::command_c_path(&s);
        let normal = text::normalize_path(&s);
        assert_eq!(text::normalize_path(&normal), normal, "seed {seed}: {s:?}");
        assert!(text::same_path(&s, &s), "seed {seed}: {s:?}");
        let _ = text::same_path(&s, &other);
        let _ = text::ptc_port_name(&s);
        if text::monitor_header(&s).is_some() {
            headers += 1;
        }
    }
    assert!(
        headers > 1000 && messages > 1000 && statuses > 100,
        "texts that are understood among them ({headers}, {messages}, {statuses})"
    );
}
