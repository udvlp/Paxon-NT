//! Robust Packet end to end: transmissions through a channel with noise, a transceiver off its
//! frequency and fading.

use std::f64::consts::TAU;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;
use crate::tests::{Random, frame};
use crate::{Demodulator, Heard, Mode, Modulator, Pattern};

const MODES: [Mode; 2] = [Mode::Rpr300, Mode::Rpr600];
/// The sample rate of most tests: with a low one they are quick.
const FS: u32 = 8000;

/// What the channel does to a signal.
#[derive(Clone, Copy)]
struct Channel {
    /// Signal to noise in 3 kHz in dB.
    snr: f32,
    /// The receiver is off by so many Hz.
    off: f64,
    /// Two ways, 1 ms apart, each fading by itself with a spread of 1 Hz.
    fading: bool,
}

const CLEAN: Channel = Channel { snr: 60.0, off: 0.0, fading: false };

/// The signal with its imaginary part (a Hilbert filter of 511 taps).
fn analytic(x: &[f32]) -> Vec<Complex> {
    const HALF: usize = 255;
    let taps: Vec<(usize, f32)> = (1..=HALF)
        .step_by(2)
        .map(|i| {
            let w = 0.54 + 0.46 * (std::f32::consts::PI * i as f32 / HALF as f32).cos();
            (i, w * 2.0 / (std::f32::consts::PI * i as f32))
        })
        .collect();
    let at = |i: Option<usize>| i.and_then(|i| x.get(i)).copied().unwrap_or(0.0);
    (0..x.len())
        .map(|n| Complex {
            re: x[n],
            im: taps.iter().map(|&(i, h)| h * (at(n.checked_sub(i)) - at(Some(n + i)))).sum(),
        })
        .collect()
}

/// A gain that fades with a spread of 1 Hz, mean power 1: many weak ways, each a little off.
fn fading(rnd: &mut Random) -> impl Fn(f64) -> Complex + use<> {
    fading_by(1.0, rnd)
}

/// The same with a spread of `spread` Hz: twice the deviation of the ways' frequencies, as
/// ITU-R F.520 and F.1487 give it.
fn fading_by(spread: f64, rnd: &mut Random) -> impl Fn(f64) -> Complex + use<> {
    let ways: Vec<(f64, f64)> =
        (0..24).map(|_| (0.5 * spread * f64::from(rnd.gauss()), rnd.uniform())).collect();
    move |t| {
        let mut sum = Complex::default();
        for (f, phase) in &ways {
            sum += Complex::turn((f * t + phase).fract() as f32);
        }
        sum * (ways.len() as f32).sqrt().recip()
    }
}

/// Sends `samples` through the channel, with noise before and after.
fn through(samples: &[f32], fs: u32, ch: Channel, rnd: &mut Random) -> Vec<f32> {
    let signal: Vec<f32> = samples.iter().copied().filter(|x| *x != 0.0).collect();
    let power = signal.iter().map(|x| x * x).sum::<f32>() / signal.len() as f32;
    let noise = (power / 10f32.powf(ch.snr / 10.0) * (fs as f32 / 2.0) / 3000.0).sqrt();
    let pause = (0.4 * fs as f32) as usize + rnd.next() as usize % 1000;
    let mut out = vec![0.0; pause];
    if ch.off != 0.0 || ch.fading {
        let gains = ch.fading.then(|| [fading(rnd), fading(rnd)]);
        let z = analytic(samples);
        let late = fs as usize / 1000;
        out.extend((0..z.len()).map(|n| {
            let t = n as f64 / f64::from(fs);
            let shift = Complex::turn((ch.off * t).fract() as f32);
            let x = match &gains {
                None => z[n],
                Some([a, b]) => {
                    let mut x = z[n] * a(t);
                    x += n.checked_sub(late).map_or(Complex::default(), |i| z[i]) * b(t);
                    x * std::f32::consts::FRAC_1_SQRT_2
                }
            };
            (x * shift).re
        }));
    } else {
        out.extend_from_slice(samples);
    }
    out.extend(vec![0.0; (0.6 * fs as f32) as usize]);
    out.iter_mut().for_each(|x| *x = 0.3 * (*x + noise * rnd.gauss()));
    out
}

/// Demodulates in blocks as a sound card hands them over.
fn heard(d: &mut Demodulator, samples: &[f32]) -> Vec<Heard> {
    let mut got = Vec::new();
    samples.chunks(480).for_each(|b| d.process_heard(b, |h| got.push(h)));
    got
}

fn frames_of(h: &[Heard]) -> Vec<Vec<u8>> {
    h.iter().map(|h| h.frame.clone()).collect()
}

const DELAY: Duration = Duration::from_millis(100);
const TAIL: Duration = Duration::from_millis(30);

/// Of `count` frames with 75 bytes sent alone through the channel at any frequency within `off`,
/// those that come; and the quality and speeds of each.
fn count(mode: Mode, count: usize, ch: Channel, seed: u64) -> Vec<Heard> {
    count_with(mode, count, 59, ch, seed)
}

/// As [`count`], with so many bytes of text.
fn count_with(mode: Mode, count: usize, text: usize, ch: Channel, seed: u64) -> Vec<Heard> {
    let mut rnd = Random(0x9E37_79B9_7F4A_7C15 ^ seed << 20);
    let m = Modulator::new(mode, FS);
    let mut d = Demodulator::new(mode, FS);
    let mut all = Vec::new();
    for i in 0..count {
        let f = [frame(i, text)];
        let ch = Channel { off: ch.off * (2.0 * rnd.uniform() - 1.0), ..ch };
        let got = heard(&mut d, &through(&m.transmission(&f, DELAY, TAIL), FS, ch, &mut rnd));
        assert!(got.len() <= 1 && got.iter().all(|h| h.frame == f[0]), "not sent");
        all.extend(got);
    }
    all
}

#[test]
fn both_speeds_at_every_sample_rate() {
    for mode in MODES {
        for fs in [8000, 11025, 44100, 48000, 96000] {
            let frames = [frame(1, 20)];
            let samples = Modulator::new(mode, fs).transmission(&frames, DELAY, TAIL);
            let mut rnd = Random(77);
            let samples = through(&samples, fs, CLEAN, &mut rnd);
            let mut d = Demodulator::new(mode, fs);
            let got = heard(&mut d, &samples);
            assert_eq!(frames_of(&got), frames, "{mode:?} {fs}");
            assert_eq!(d.damaged(), 0);
            assert!(got[0].quality >= 90, "{mode:?} {fs}: {}", got[0].quality);
            assert_eq!(got[0].corrected, 0);
        }
    }
}

#[test]
fn every_receiver_takes_both_speeds() {
    for (sender, receiver) in [(Mode::Rpr300, Mode::Rpr600), (Mode::Rpr600, Mode::Rpr300)] {
        let frames = [frame(1, 20)];
        let samples = Modulator::new(sender, FS).transmission(&frames, DELAY, TAIL);
        let samples = through(&samples, FS, CLEAN, &mut Random(5));
        assert_eq!(frames_of(&heard(&mut Demodulator::new(receiver, FS), &samples)), frames);
    }
}

#[test]
fn off_the_frequency() {
    for mode in MODES {
        for off in [-180.0, -97.0, -7.5, 22.0, 180.0] {
            let frames = [frame(1, 30)];
            let samples = Modulator::new(mode, FS).transmission(&frames, DELAY, TAIL);
            let ch = Channel { snr: 6.0, off, ..CLEAN };
            let samples = through(&samples, FS, ch, &mut Random(5));
            let got = heard(&mut Demodulator::new(mode, FS), &samples);
            assert_eq!(frames_of(&got), frames, "{mode:?} {off}");
        }
    }
}

/// A transmission with frames of two connections and an UI frame between them, and one that is
/// as long as can be.
#[test]
fn several_packets_in_a_transmission() {
    let link = |i: usize, to: &str| {
        let mut f = frame(i, 40);
        for (k, c) in format!("{to:6}").bytes().enumerate() {
            f[k] = c << 1;
        }
        f[6] |= 0x80;
        f[14] = (i as u8 % 8) << 1;
        f
    };
    let mut frames: Vec<Vec<u8>> = (0..4).map(|i| link(i, "DL1ABC")).collect();
    frames.push(frame(9, 40));
    frames.extend((0..3).map(|i| link(i, "DL2ABC")));
    frames.push(frame(10, 330));
    for mode in MODES {
        let m = Modulator::new(mode, FS);
        let samples = m.transmission(&frames, DELAY, TAIL);
        let mut d = Demodulator::new(mode, FS);
        let samples = through(&samples, FS, Channel { snr: 10.0, ..CLEAN }, &mut Random(3));
        // the channel is busy from the first preamble to the end
        let mut busy = Vec::new();
        let mut got = Vec::new();
        for b in samples.chunks(80) {
            d.process_heard(b, |h| got.push(h));
            busy.push(d.dcd());
        }
        assert_eq!(frames_of(&got), frames, "{mode:?}");
        let first = busy.iter().position(|b| *b).expect("busy");
        let last = busy.iter().rposition(|b| *b).expect("busy");
        let gaps: Vec<usize> = (first..last).filter(|&i| !busy[i]).collect();
        assert!(gaps.is_empty(), "{mode:?}: {gaps:?} in {first}..{last}");
        assert!(first < 100 && last + 5 < busy.len(), "{mode:?}: {first}, {last}");
    }
}

/// With the iterative decoder, and time and frequency taken from the symbols of preamble and
/// header, R300 comes through at -8.5 dB, R600 at -3 dB; without the decoder hardly a packet
/// did at -7.5 and -2.5 dB.
#[test]
fn through_noise() {
    let n = |mode, snr| count(mode, 20, Channel { snr, off: 100.0, ..CLEAN }, 1).len();
    let got = [n(Mode::Rpr300, -8.5), n(Mode::Rpr600, -3.0)];
    println!("{got:?}");
    assert!(got[0] >= 18 && got[1] >= 18, "{got:?}");
}

/// Long packets are not given up before their end.
#[test]
fn long_packets_through_noise() {
    let n = |mode, count, snr| {
        count_with(mode, count, 540, Channel { snr, off: 50.0, ..CLEAN }, 4).len()
    };
    let got = [n(Mode::Rpr300, 10, -8.5), n(Mode::Rpr600, 20, -3.0)];
    println!("{got:?}");
    assert!(got[0] >= 9 && got[1] >= 18, "{got:?}");
}

/// The samples of a sender whose clock is fast by `ppm`.
fn resampled(x: &[f32], ppm: f64) -> Vec<f32> {
    const HALF: isize = 12;
    let ratio = 1.0 + ppm * 1e-6;
    let n = (x.len() as f64 / ratio) as usize;
    let sample = |i: usize| {
        let at = i as f64 * ratio;
        let (whole, part) = (at.floor() as isize, at.fract());
        let mut sum = 0.0;
        for j in -HALF + 1..=HALF {
            let t = std::f64::consts::PI * (j as f64 - part);
            let sinc = if t.abs() < 1e-9 { 1.0 } else { t.sin() / t };
            let window = 0.5 + 0.5 * (t / HALF as f64).cos();
            let s = usize::try_from(whole + j).ok().and_then(|k| x.get(k)).copied();
            sum += sinc * window * f64::from(s.unwrap_or(0.0));
        }
        sum as f32
    };
    (0..n).map(sample).collect()
}

/// The clock of the other station's sound card is not this one's: through a long packet the
/// time follows the symbols. Without that R300 lost a third of these packets.
#[test]
fn a_clock_that_is_off() {
    for ppm in [-200.0, 200.0] {
        let mut rnd = Random(77);
        let m = Modulator::new(Mode::Rpr300, FS);
        let mut d = Demodulator::new(Mode::Rpr300, FS);
        let ch = Channel { snr: -8.5, off: 30.0, ..CLEAN };
        let mut came = |i: usize| {
            let f = frame(i, 540);
            let sent = resampled(&m.transmission(std::slice::from_ref(&f), DELAY, TAIL), ppm);
            frames_of(&heard(&mut d, &through(&sent, FS, ch, &mut rnd))) == [f]
        };
        let got = (0..6).filter(|&i| came(i)).count();
        assert_eq!(got, 6, "{ppm} ppm");
    }
}

#[test]
fn through_fading() {
    let n = |mode, snr| count(mode, 20, Channel { snr, off: 50.0, fading: true }, 2).len();
    let got = [n(Mode::Rpr300, 0.0), n(Mode::Rpr600, 9.0)];
    println!("{got:?}");
    assert!(got[0] >= 18 && got[1] >= 17, "{got:?}");
}

/// The fast speed is recommended where it comes through, not where it does not.
#[test]
fn the_speed_recommended() {
    for mode in MODES {
        let fast = |snr| {
            let got = count(mode, 10, Channel { snr, off: 20.0, ..CLEAN }, 3);
            let n = got.iter().filter(|h| h.speeds.is_some_and(|s| s.advised == Speed::R600));
            (n.count(), got.len())
        };
        assert_eq!(fast(12.0), (10, 10), "{mode:?}");
        // (at 0 dB one of a hundred short packets does not recommend it)
        let (n, of) = fast(1.0);
        assert!(n >= 9 && of == 10, "{mode:?}: {n} of {of}");
        let (n, of) = fast(-3.0);
        assert!(n <= 1, "{mode:?}: {n} of {of}");
    }
}

/// Two stations: the answer goes with the speed the other one asks for.
#[test]
fn a_connection_gets_faster() {
    let there = frame(1, 100);
    let mut there = [there];
    there[0][14] = 0x00;
    let mut back = [there[0].clone()];
    back[0].copy_within(7..14, 0);
    back[0][7..14].copy_from_slice(&there[0][..7]);
    back[0][6] &= !1;
    back[0][13] |= 1;
    there[0][6] |= 0x80;
    back[0][6] |= 0x80;
    let mut stations = [Modulator::new(Mode::Rpr300, FS), Modulator::new(Mode::Rpr300, FS)];
    let mut rnd = Random(9);
    let mut lengths = Vec::new();
    for _ in 0..3 {
        for (from, frames) in [&there, &back].into_iter().enumerate() {
            let samples = stations[from].transmission(frames, DELAY, TAIL);
            stations[from].sent(frames);
            lengths.push(samples.len() as f32 / FS as f32);
            let samples = through(&samples, FS, Channel { snr: 15.0, ..CLEAN }, &mut rnd);
            let got = heard(&mut Demodulator::new(Mode::Rpr300, FS), &samples);
            assert_eq!(frames_of(&got), *frames);
            got.iter().for_each(|h| stations[1 - from].heard(h));
        }
    }
    println!("{lengths:?}");
    // the first one has heard nothing of the other yet, and tells it so
    assert!(lengths[1] > 4.0 && lengths[2] < 3.0 && lengths[3] < 3.0, "{lengths:?}");
}

/// Noise is no signal, nor is a carrier; what may be taken for one, a signal of another mode or
/// a packet that breaks off, does not keep the channel busy for long.
#[test]
fn what_is_no_signal() {
    let mut rnd = Random(0xDEAD_BEEF_0BAD_CAFE);
    let run = |name: &str, samples: Vec<f32>| {
        let mut d = Demodulator::new(Mode::Rpr300, FS);
        let blocks = samples.chunks(FS as usize / 100);
        let mut busy = 0;
        for b in blocks {
            d.process(b, |_| panic!("{name}: a frame"));
            busy += usize::from(d.dcd());
        }
        println!(
            "{name}: {busy} of {}, {} damaged",
            samples.len() * 100 / FS as usize,
            d.damaged()
        );
        assert!(!d.dcd(), "{name}: DCD at the end");
        if ["AFSK", "broken off", "test signal"].contains(&name) {
            return;
        }
        // (where a carrier begins it may look like a preamble for a moment)
        assert!(busy <= 60, "{name}: DCD in {busy} blocks");
        assert_eq!(d.damaged(), 0, "{name}");
    };
    let seconds = |n: u32| 0..n * FS;
    run("noise", seconds(300).map(|_| 0.3 * rnd.gauss()).collect());
    run("silence", vec![0.0; 10 * FS as usize]);
    let tone = |i: u32| (TAU * 1480.0 * f64::from(i) / f64::from(FS)).sin() as f32;
    run("carrier", seconds(20).map(|i| 0.5 * tone(i) + 0.05 * rnd.gauss()).collect());
    // AFSK as others send it on HF: 300 baud, 1600 and 1800 Hz
    let bits: Vec<bool> = (0..2100).map(|_| rnd.uniform() < 0.5).collect();
    let mut phase = 0.0;
    let tones = seconds(7).map(|i| {
        let mark = bits[(i * 300 / FS) as usize];
        phase += TAU * if mark { 1600.0 } else { 1800.0 } / f64::from(FS);
        phase.sin() as f32
    });
    let afsk: Vec<f32> = tones.collect();
    let mut then_noise = |signal: &[f32]| {
        let pause = vec![0.0; 5 * FS as usize];
        signal.iter().chain(&pause).map(|x| 0.5 * x + 0.02 * rnd.gauss()).collect()
    };
    run("AFSK", then_noise(&afsk));
    for mode in MODES {
        let sent = Modulator::new(mode, FS).transmission(&[frame(1, 300)], DELAY, TAIL);
        run("broken off", then_noise(&sent[..2 * FS as usize]));
    }
    let steady = Modulator::new(Mode::Rpr300, FS).pattern(Pattern::Alternating);
    run("test signal", then_noise(&steady.expect("signal").take(20 * FS as usize)));
}

/// The peaks keep the level, the mean power is what the cutting makes possible; little of the
/// signal is outside of its channel.
#[test]
fn level_and_band() {
    for (mode, fs) in [(Mode::Rpr300, 48000), (Mode::Rpr600, 44100)] {
        let mut m = Modulator::new(mode, fs);
        m.set_level(0.5);
        let sent = m.transmission(&[frame(1, 200)], DELAY, Duration::ZERO);
        let steady = m.pattern(Pattern::Alternating).expect("signal").take(3 * fs as usize);
        for samples in [&sent, &steady] {
            let peak = samples.iter().fold(0.0f32, |p, x| p.max(x.abs()));
            let cut = samples.iter().filter(|x| x.abs() >= 0.4999).count();
            let mean = (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
            println!("{mode:?}: peak {peak}, mean {mean}, {cut} cut of {}", samples.len());
            assert!((0.4..=0.5).contains(&peak), "{peak}");
            assert!(mean > 0.21 && cut * 2000 < samples.len(), "{mean} {cut}");
        }
        // the power by frequency, in steps of 10 Hz
        let power = |f: f64| {
            let n = 4 * fs as usize / 10;
            let mut all = 0.0;
            for block in sent.chunks_exact(n) {
                let (mut re, mut im) = (0.0, 0.0);
                for (i, &x) in block.iter().enumerate() {
                    let a = TAU * f * i as f64 / f64::from(fs);
                    let w = 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
                    re += w * f64::from(x) * a.cos();
                    im += w * f64::from(x) * a.sin();
                }
                all += re * re + im * im;
            }
            all
        };
        let band = |from: u32, to: u32| (from..to).step_by(5).map(|f| power(f.into())).sum::<f64>();
        let inside = band(1250, 1750);
        let outside = [band(900, 1225), band(1775, 2100)];
        println!("{mode:?}: outside {:?} dB", outside.map(|p| 10.0 * (p / inside).log10()));
        assert!(outside.iter().all(|p| p / inside < 1e-4), "{mode:?}");
    }
}

/// The test signal begins again without a break.
#[test]
fn the_test_signal_has_no_seam() {
    let once = steady(FS);
    assert_eq!(once.len(), 2 * FS as usize);
    let step = |a: f32, b: f32| (a - b).abs();
    let most = once.windows(2).map(|w| step(w[0], w[1])).fold(0.0, f32::max);
    assert!(step(once[once.len() - 1], once[0]) <= most);
}

/// How much faster than the sound card the receiver is.
/// `cargo test -p soundmodem --release -- --ignored --nocapture rpr::tests::how_fast`
#[test]
#[ignore]
fn how_fast() {
    let mut rnd = Random(1);
    let noise: Vec<f32> = (0..30 * 48000).map(|_| 0.3 * rnd.gauss()).collect();
    let mut d = Demodulator::new(Mode::Rpr300, 48000);
    let start = std::time::Instant::now();
    d.process(&noise, |_| {});
    println!("{:.0} x real time", 30.0 / start.elapsed().as_secs_f64());
}

/// The highest power of the envelope to the mean one, in dB: the mean of 40 packets.
fn peak_power(mode: Mode) -> f32 {
    let m = Modulator::new(mode, FS);
    let of = |i| {
        let x = m.transmission(&[frame(i, 150)], DELAY, Duration::ZERO);
        let mean = x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32;
        let peak = analytic(&x).iter().map(|z| z.abs()).fold(0.0, f32::max);
        10.0 * (peak * peak / 2.0 / mean).log10()
    };
    (0..40).map(of).sum::<f32>() / 40.0
}

/// The figures by signal to noise as `rpr.md` has them: 1000 packets each with 150 bytes of
/// text, 200 with 540.
/// `cargo test -p soundmodem --release -- --ignored --nocapture rpr::tests::figures`
#[test]
#[ignore]
fn figures() {
    const PARTS: usize = 20;
    /// The bytes of text, and the packets of a part with them.
    const SHORT: (usize, usize) = (150, 50);
    const LONG: (usize, usize) = (540, 10);
    let half = |from: i32, to: i32| (from..=to).map(|x| x as f32 / 2.0).collect::<Vec<_>>();
    let runs = [
        (Mode::Rpr300, false, SHORT, half(-20, -12)),
        (Mode::Rpr600, false, SHORT, half(-10, 1)),
        (Mode::Rpr300, true, SHORT, vec![-9.0, -6.0, -3.0, 0.0, 3.0, 6.0]),
        (Mode::Rpr600, true, SHORT, vec![-3.0, 0.0, 3.0, 6.0, 9.0, 12.0]),
        (Mode::Rpr300, false, LONG, half(-19, -15)),
        (Mode::Rpr600, false, LONG, half(-8, -4)),
    ];
    let points: Vec<(Mode, bool, (usize, usize), f32)> = runs
        .into_iter()
        .flat_map(|(mode, fading, size, snrs)| {
            snrs.into_iter().map(move |snr| (mode, fading, size, snr))
        })
        .collect();
    let next = AtomicUsize::new(0);
    let sums = Mutex::new(vec![(0, 0.0, 0); points.len()]);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(mode, fading, (text, count), snr)) = points.get(n / PARTS) else {
                        break;
                    };
                    let ch = Channel { snr, off: 100.0, fading };
                    let got = count_with(mode, count, text, ch, n as u64 + 1);
                    let fast = |h: &&Heard| h.speeds.is_some_and(|s| s.advised == Speed::R600);
                    let mut sums = sums.lock().expect("sums");
                    let sum = &mut sums[n / PARTS];
                    sum.0 += got.len();
                    sum.1 += got.iter().map(|h| f32::from(h.quality)).sum::<f32>();
                    sum.2 += got.iter().filter(fast).count();
                }
            });
        }
    });
    for mode in MODES {
        println!("{mode:?}: peak power {:.1} dB above the mean one", peak_power(mode));
    }
    println!(
        "| Speed | Bytes | Channel | SNR in dB | Lost in % | Quality | R600 recommended in % |"
    );
    for ((mode, fading, (text, count), snr), (n, quality, fast)) in
        points.iter().zip(sums.into_inner().expect("sums"))
    {
        let channel = if *fading { "fading" } else { "noise" };
        let lost = 100.0 - 100.0 * n as f32 / (PARTS * count) as f32;
        let of = n.max(1) as f32;
        let fast = 100.0 * fast as f32 / of;
        println!(
            "| {mode:?} | {text} | {channel} | {snr:+.1} | {lost:.1} | {:.0} | {fast:.0} |",
            quality / of
        );
    }
}

mod bench;
