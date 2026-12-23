//! The modem end to end: frames modulated, sent through a channel with noise, level
//! differences between the tones and a sound card running at another rate, and demodulated.

use std::f64::consts::TAU;
use std::time::Duration;

use super::*;

/// Random numbers (xorshift), the same in every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform in 0..1.
    fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Normal distribution, deviation 1 (Box-Muller).
    fn gauss(&mut self) -> f32 {
        let u = self.uniform().max(1e-12);
        let v = self.uniform();
        ((-2.0 * u.ln()).sqrt() * (TAU * v).cos()) as f32
    }
}

/// A UI frame with `n` bytes of text that differ from frame to frame.
fn frame(i: usize, n: usize) -> Vec<u8> {
    let mut f = Vec::new();
    for (call, last) in [("APRS", false), ("DG1FAZ", true)] {
        let mut a = [b' ' << 1; 7];
        for (k, c) in call.bytes().enumerate() {
            a[k] = c << 1;
        }
        a[6] = 0x60 | u8::from(last);
        f.extend_from_slice(&a);
    }
    f.extend_from_slice(&[0x03, 0xF0]);
    f.extend((0..n).map(|k| b' ' + ((i * 31 + k * 7) % 95) as u8));
    f
}

/// What the channel does to the signal.
#[derive(Clone, Copy)]
struct Channel {
    /// The deviation of the noise relative to the peak of the signal.
    noise: f32,
    /// The space tone's level relative to the mark tone's (AFSK only).
    twist: f32,
    /// The sender's clock relative to the receiver's (1.01: 1% fast).
    clock: f64,
}

const CLEAN: Channel = Channel { noise: 0.0, twist: 1.0, clock: 1.0 };

/// AFSK with the tones at different levels and the sender's clock off.
fn afsk(line: &[bool], mode: Mode, fs: u32, ch: Channel) -> Vec<f32> {
    let t = mode.tones().expect("AFSK");
    let rate = f64::from(fs) / ch.clock;
    let spb = rate / f64::from(mode.baud());
    let n = (line.len() as f64 * spb) as usize;
    let mut phase = 0.0f64;
    (0..n)
        .map(|i| {
            let mark = line[((i as f64 / spb) as usize).min(line.len() - 1)];
            let (f, a) = if mark { (t.mark, 1.0) } else { (t.space, ch.twist) };
            let x = a * (TAU * phase).sin() as f32;
            phase = (phase + f64::from(f) / rate).fract();
            x / ch.twist.max(1.0)
        })
        .collect()
}

/// The samples of `count` transmissions of one frame each, with pauses between them, through
/// the channel.
fn signal(mode: Mode, fs: u32, count: usize, len: usize, ch: Channel) -> (Vec<Vec<u8>>, Vec<f32>) {
    let mut rnd = Random(0x9E37_79B9_7F4A_7C15);
    let pause = vec![0.0f32; fs as usize / 5];
    let frames: Vec<Vec<u8>> = (0..count).map(|i| frame(i, len)).collect();
    let mut samples = pause.clone();
    let modulator = Modulator::new(mode, fs);
    for f in &frames {
        let delay = Duration::from_millis(if mode == Mode::G3ruh9600 { 20 } else { 120 });
        if mode.tones().is_some() && (ch.twist != 1.0 || ch.clock != 1.0) {
            let bits = hdlc::encode(std::slice::from_ref(f), 18, 2);
            let line = hdlc::nrzi_encode(&bits, &mut false);
            samples.extend(afsk(&line, mode, fs, ch));
        } else {
            samples.extend(modulator.transmission(
                std::slice::from_ref(f),
                delay,
                Duration::from_millis(10),
            ));
        }
        samples.extend_from_slice(&pause);
    }
    for x in &mut samples {
        *x = 0.5 * *x + 0.5 * ch.noise * rnd.gauss();
    }
    (frames, samples)
}

/// How many of the frames come through, demodulated in blocks as a sound card hands them over.
fn decoded(mut d: Demodulator, frames: &[Vec<u8>], samples: &[f32]) -> usize {
    let mut got = Vec::new();
    for block in samples.chunks(480) {
        d.process(block, |f| got.push(f));
    }
    if let Some(f) = got.iter().find(|f| !frames.contains(f)) {
        let diff: Vec<usize> = frames
            .iter()
            .filter(|s| s.len() == f.len())
            .map(|s| (0..f.len()).filter(|&i| s[i] != f[i]).collect::<Vec<_>>())
            .min_by_key(Vec::len)
            .unwrap_or_default();
        panic!("a frame came that was not sent: {} bytes, differs at {diff:?}", f.len());
    }
    let mut unique = got.clone();
    unique.dedup();
    assert_eq!(unique.len(), got.len(), "a frame came twice");
    got.len()
}

fn through(mode: Mode, fs: u32, ch: Channel) -> usize {
    let (frames, samples) = signal(mode, fs, 50, 60, ch);
    decoded(Demodulator::new(mode, fs), &frames, &samples)
}

#[test]
fn every_mode_at_the_usual_rates_without_noise() {
    for mode in Mode::ALL {
        for fs in [44100, 48000, 96000] {
            assert_eq!(through(mode, fs, CLEAN), 50, "{mode:?} at {fs} Hz");
        }
    }
    for fs in [8000, 11025, 22050] {
        assert_eq!(through(Mode::Afsk1200, fs, CLEAN), 50, "1200 baud at {fs} Hz");
    }
}

#[test]
fn afsk_1200_with_noise() {
    let n = |noise| through(Mode::Afsk1200, 48000, Channel { noise, ..CLEAN });
    assert_eq!(n(0.1), 50);
    assert!(n(0.3) >= 48);
    assert!(n(0.5) >= 30);
}

#[test]
fn afsk_1200_with_twist() {
    for twist in [0.4, 0.6, 1.6, 2.5] {
        let ch = Channel { noise: 0.2, twist, ..CLEAN };
        assert!(through(Mode::Afsk1200, 48000, ch) >= 49, "twist {twist}");
    }
}

#[test]
fn afsk_1200_with_the_sender_off_its_baud_rate() {
    for clock in [0.98, 1.02] {
        let ch = Channel { noise: 0.1, clock, ..CLEAN };
        assert_eq!(through(Mode::Afsk1200, 44100, ch), 50, "clock {clock}");
    }
}

#[test]
fn afsk_300_with_noise() {
    let ch = Channel { noise: 0.2, ..CLEAN };
    assert!(through(Mode::Afsk300, 48000, ch) >= 49);
}

#[test]
fn g3ruh_with_noise() {
    let ch = Channel { noise: 0.15, ..CLEAN };
    assert!(through(Mode::G3ruh9600, 48000, ch) >= 49);
}

#[test]
fn several_frames_in_one_transmission() {
    for mode in Mode::ALL {
        let fs = 48000;
        let frames: Vec<Vec<u8>> = (0..7).map(|i| frame(i, 200)).collect();
        let m = Modulator::new(mode, fs);
        let mut samples = m.transmission(&frames, Duration::from_millis(50), Duration::ZERO);
        samples.extend(vec![0.0; 4800]);
        assert_eq!(decoded(Demodulator::new(mode, fs), &frames, &samples), 7, "{mode:?}");
    }
}

/// Of `count` frames sent with `fec`, one per transmission, through noise: those that come.
fn through_fec(mode: Mode, fec: Fec, noise: f32, count: usize) -> usize {
    let fs = 48000;
    let mut rnd = Random(0x1234_5678_9ABC_DEF1);
    let mut m = Modulator::new(mode, fs);
    m.set_fec(fec);
    let pause = vec![0.0f32; fs as usize / 5];
    let frames: Vec<Vec<u8>> = (0..count).map(|i| frame(i, 120)).collect();
    let delay = Duration::from_millis(if mode == Mode::G3ruh9600 { 20 } else { 120 });
    let mut samples = pause.clone();
    for f in &frames {
        samples.extend(m.transmission(std::slice::from_ref(f), delay, Duration::from_millis(10)));
        samples.extend_from_slice(&pause);
    }
    for x in &mut samples {
        *x = 0.5 * *x + 0.5 * noise * rnd.gauss();
    }
    decoded(Demodulator::with_fec(mode, fs, fec), &frames, &samples)
}

#[test]
fn every_fec_in_every_mode() {
    for mode in Mode::ALL {
        for fec in [Fec::Fx25, Fec::Il2p, Fec::Il2pCrc] {
            assert_eq!(through_fec(mode, fec, 0.0, 10), 10, "{mode:?} {fec:?}");
            // several frames in one transmission, one too long for FX.25
            let fs = 48000;
            let frames: Vec<Vec<u8>> = [30, 200, 250].iter().map(|&n| frame(n, n)).collect();
            let mut m = Modulator::new(mode, fs);
            m.set_fec(fec);
            let mut samples = m.transmission(&frames, Duration::from_millis(50), Duration::ZERO);
            samples.extend(vec![0.0; 4800]);
            let d = Demodulator::with_fec(mode, fs, fec);
            assert_eq!(decoded(d, &frames, &samples), 3, "{mode:?} {fec:?} together");
        }
    }
}

#[test]
fn fec_gets_more_frames_through_noise() {
    let n = |fec| through_fec(Mode::Afsk1200, fec, 1.0, 100);
    let (ax25, fx25, il2p) = (n(Fec::None), n(Fec::Fx25), n(Fec::Il2pCrc));
    println!("AX.25 {ax25}, FX.25 {fx25}, IL2P {il2p}");
    // 64, 100 and 100 when tuned
    assert!(ax25 < 80 && fx25 >= 95 && il2p >= 95, "AX.25 {ax25}, FX.25 {fx25}, IL2P {il2p}");
}

#[test]
fn dcd_with_a_signal_and_not_with_noise() {
    let mut rnd = Random(77);
    let mut on_in_noise = Vec::new();
    for mode in Mode::ALL {
        let fs = 48000;
        let mut d = Demodulator::new(mode, fs);
        let mut on = 0;
        for level in [0.05, 0.3, 1.0] {
            let noise: Vec<f32> = (0..fs * 10).map(|_| level * rnd.gauss()).collect();
            for block in noise.chunks(480) {
                d.process(block, |_| {});
                on += usize::from(d.dcd());
            }
        }
        on_in_noise.push((mode, on));
        let flags =
            Modulator::new(mode, fs).transmission(&[], Duration::from_millis(500), Duration::ZERO);
        d.process(&flags, |_| {});
        assert!(d.dcd(), "{mode:?}: no DCD with flags");
    }
    // in 3000 blocks of 10 ms
    assert!(on_in_noise.iter().all(|&(_, on)| on <= 15), "DCD in noise: {on_in_noise:?}");
}

#[test]
fn transmission_length_follows_tx_delay_and_tail() {
    let m = Modulator::new(Mode::Afsk1200, 48000);
    let f = frame(0, 100);
    let short = m.transmission(std::slice::from_ref(&f), Duration::ZERO, Duration::ZERO);
    let long = m.transmission(
        std::slice::from_ref(&f),
        Duration::from_millis(300),
        Duration::from_millis(100),
    );
    // 300 ms and 100 ms of flags at 1200 baud: 45 and 15 flags instead of 2 and 1
    let extra = (long.len() - short.len()) as f32 / 48000.0;
    assert!((extra - 0.383).abs() < 0.01, "{extra}");
    let mut m = m;
    m.set_level(0.25);
    let quiet = m.transmission(&[f], Duration::ZERO, Duration::ZERO);
    let peak = quiet.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    assert!((peak - 0.25).abs() < 0.01);
}

/// The tracks of the WA8LMF TNC Test CD (BIN/CUE image, 44.1 kHz stereo) whose path
/// `PAXON_TNC_CD` names: start and end of tracks 1 to 4 in sectors of 1/75 s.
const CD_TRACKS: [(&str, u64, u64); 4] = [
    ("1", 0, ((25 * 60 + 47) * 75 + 24)),
    ("2", ((25 * 60 + 49) * 75 + 24), ((51 * 60 + 37) * 75 + 18)),
    ("3", ((51 * 60 + 39) * 75 + 18), ((56 * 60 + 44) * 75 + 42)),
    ("4", ((56 * 60 + 46) * 75 + 42), ((66 * 60 + 45) * 75 + 21)),
];

/// The frames decoded on a track of the CD image (its left channel).
fn cd_count(bin: &[u8], from: u64, to: u64, params: &afsk::Params) -> usize {
    let bytes = &bin[(from * 2352) as usize..((to * 2352) as usize).min(bin.len())];
    let mut d = Demodulator::with_params(Mode::Afsk1200, 44100, params, Fec::None);
    let mut n = 0;
    let mut block = Vec::with_capacity(4410);
    for chunk in bytes.chunks(4410 * 4) {
        block.clear();
        block.extend(
            chunk
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.0),
        );
        d.process(&block, |_| n += 1);
    }
    n
}

/// The frames of each track of the CD for each variant, on all cores; the best variants last.
fn run_cd(variants: &[(String, afsk::Params)]) {
    let Ok(path) = std::env::var("PAXON_TNC_CD") else {
        println!("PAXON_TNC_CD not set");
        return;
    };
    let bin = std::fs::read(path).expect("CD image");
    let jobs: Vec<(usize, usize)> =
        (0..variants.len()).flat_map(|v| (0..CD_TRACKS.len()).map(move |t| (v, t))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![([0usize; 4], 0.0f64); variants.len()]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&(v, t)) = jobs.get(i) else { break };
                    let (_, from, to) = CD_TRACKS[t];
                    let start = std::time::Instant::now();
                    let n = cd_count(&bin, from, to, &variants[v].1);
                    let mut r = results.lock().expect("results");
                    r[v].0[t] = n;
                    r[v].1 += start.elapsed().as_secs_f64();
                }
            });
        }
    });
    let results = results.into_inner().expect("results");
    let mut order: Vec<usize> = (0..variants.len()).collect();
    order.sort_by_key(|&v| results[v].0.iter().sum::<usize>());
    let audio: u64 = CD_TRACKS.iter().map(|(_, from, to)| to - from).sum();
    for v in order {
        let (r, secs) = results[v];
        let total: usize = r.iter().sum();
        let speed = audio as f64 / 75.0 / secs;
        println!("{total:5} {r:?} {speed:5.0}x real time  {}", variants[v].0);
    }
}

/// Variants of the 1200 baud demodulator to compare: the one Paxon uses, it without one of
/// its paths, the single path it had before.
fn tune_variants() -> Vec<(String, afsk::Params)> {
    let vhf = afsk::Params::vhf();
    // the paths: tones, limited, tones detuned down and up
    let without = |remove: &[usize]| {
        let mut p = vhf.clone();
        for &i in remove.iter().rev() {
            p.paths.remove(i);
        }
        p
    };
    let with_gains = |paths: &[usize], g: Vec<f32>| {
        let mut p = vhf.clone();
        for &i in paths {
            p.paths[i].gains = g.clone();
        }
        p
    };
    vec![
        ("paxon".into(), vhf.clone()),
        ("without limiter".into(), without(&[1])),
        ("without detuned".into(), without(&[2, 3])),
        ("5 gains everywhere".into(), with_gains(&[0, 1, 2, 3], afsk::gains(5, 0.33, 3.0))),
        ("tones only".into(), afsk::Params { paths: vec![vhf.paths[0].clone()], ..vhf.clone() }),
        ("before (as 300 baud)".into(), afsk::Params::hf()),
    ]
}

/// The frames decoded on each track of the WA8LMF TNC Test CD with the variants, and the
/// time a variant took for the CD on one core.
/// `PAXON_TNC_CD=<bin> cargo test -p soundmodem --release -- --ignored --nocapture tune_cd`
#[test]
#[ignore]
fn tune_cd() {
    run_cd(&tune_variants());
}

/// The variants on frames through noise and twist.
/// `cargo test -p soundmodem --release -- --ignored --nocapture tune`
#[test]
#[ignore]
fn tune() {
    let mode = Mode::Afsk1200;
    let fs = 48000;
    let channels: Vec<Channel> = [0.5, 0.6, 0.7, 0.8]
        .into_iter()
        .flat_map(|noise| [1.0, 0.5, 2.0].map(|twist| Channel { noise, twist, clock: 1.0 }))
        .collect();
    let signals: Vec<_> = channels.iter().map(|&ch| signal(mode, fs, 300, 60, ch)).collect();
    let variants = tune_variants();
    std::thread::scope(|s| {
        let handles: Vec<_> = variants
            .iter()
            .map(|(name, p)| {
                let signals = &signals;
                s.spawn(move || {
                    let (mut good, mut wrong) = (0, 0);
                    for (frames, samples) in signals {
                        let mut d = Demodulator::with_params(mode, fs, p, Fec::None);
                        d.process(samples, |f| {
                            if frames.contains(&f) {
                                good += 1;
                            } else {
                                wrong += 1;
                            }
                        });
                    }
                    format!("{good:5} frames, {wrong} not sent: {name}")
                })
            })
            .collect();
        for h in handles {
            println!("{}", h.join().expect("variant"));
        }
    });
}

/// How the frames of [`signal`] come in: those heard, and how many are damaged.
fn heard(mode: Mode, noise: f32, fec: Fec) -> (Vec<Heard>, u32) {
    let fs = 48000;
    let mut rnd = Random(0x1234_5678_9ABC_DEF1);
    let mut m = Modulator::new(mode, fs);
    m.set_fec(fec);
    let mut d = Demodulator::with_fec(mode, fs, fec);
    let mut got = Vec::new();
    for i in 0..40 {
        let mut s = m.transmission(&[frame(i, 60)], Duration::from_millis(100), Duration::ZERO);
        s.extend(vec![0.0; fs as usize / 5]);
        s.iter_mut().for_each(|x| *x = 0.5 * *x + 0.5 * noise * rnd.gauss());
        s.chunks(480).for_each(|b| d.process_heard(b, |h| got.push(h)));
    }
    (got, d.damaged())
}

/// The level is that of the signal, the quality falls with the noise, and every frame not
/// decoded is counted as damaged while its addresses still come through.
#[test]
fn how_frames_come_in() {
    let mean = |h: &[Heard]| h.iter().map(|h| u32::from(h.quality)).sum::<u32>() / h.len() as u32;
    for (mode, some, much) in
        [(Mode::Afsk300, 0.4, 1.2), (Mode::Afsk1200, 0.5, 0.8), (Mode::G3ruh9600, 0.15, 0.25)]
    {
        let (clean, damaged) = heard(mode, 0.0, Fec::None);
        assert_eq!((clean.len(), damaged), (40, 0), "{mode:?}");
        assert!(clean.iter().all(|h| h.level.db() == -6 && !h.level.clipped() && h.corrected == 0));
        let quality = [mean(&clean), mean(&heard(mode, some, Fec::None).0)];
        let last = mean(&heard(mode, much, Fec::None).0);
        println!("{mode:?}: quality {quality:?}, {last}");
        assert!(quality[0] >= 90 && quality[0] > quality[1] && quality[1] > last, "{mode:?}");
        assert!(last > 10, "{mode:?}");
    }
    let (some, damaged) = heard(Mode::Afsk1200, 1.2, Fec::None);
    println!("{} heard, {damaged} damaged, quality {}", some.len(), mean(&some));
    assert!(damaged >= 20 && some.len() + damaged as usize <= 40);
    // what the error correction saves is not damaged
    for fec in [Fec::Fx25, Fec::Il2p] {
        let (got, damaged) = heard(Mode::Afsk1200, 1.2, fec);
        assert!(got.len() >= 38 && got.len() + damaged as usize <= 40, "{fec:?}");
        assert!(got.iter().filter(|h| h.corrected > 0).count() >= 20, "{fec:?}");
    }
}

/// Noise alone has no damaged frames.
#[test]
fn noise_has_no_damaged_frames() {
    let mut rnd = Random(0xDEAD_BEEF_0BAD_CAFE);
    for mode in Mode::ALL {
        let mut d = Demodulator::new(mode, 48000);
        for _ in 0..30 {
            let noise: Vec<f32> = (0..48000).map(|_| 0.3 * rnd.gauss()).collect();
            d.process(&noise, |_| {});
        }
        assert_eq!(d.damaged(), 0, "{mode:?}");
    }
}
