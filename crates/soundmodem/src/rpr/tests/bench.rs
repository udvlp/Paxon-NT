//! Trials of the receiver, which take minutes (all ignored): the packets lost on a channel, and
//! what hours of noise alone give. They make the tables of `rpr.md` that compare the receiver
//! with that of a release: the same packets come when `receive.rs` and `iterate.rs` of that
//! release are put in their place.
//!
//! ```text
//! RPR_POINTS="300,n,-9.5,1000;600,f,3,1000" cargo test -p soundmodem --release -- \
//!     --ignored --nocapture rpr::tests::bench::lost
//! RPR_MINUTES=300 cargo test -p soundmodem --release -- \
//!     --ignored --nocapture rpr::tests::bench::noise_alone
//! ```

use super::super::transmit::{CUTTING, Cutting, cut};
use super::*;
use crate::filter::root_raised_cosine;

/// The cutting of the transmitter as `RPR_TX` says it ("level=1.4,turns=16"); what it does not
/// name is as in the program.
fn cutting() -> Cutting {
    let mut cutting = CUTTING;
    let said = std::env::var("RPR_TX").unwrap_or_default();
    for (name, value) in said.split(',').filter_map(|x| x.split_once('=')) {
        let value: f32 = value.parse().expect("number");
        match name {
            "level" => cutting.level = value,
            "turns" => cutting.turns = value as usize,
            "step" => cutting.step = value,
            "spared" => cutting.spared = value,
            "room" => cutting.room = value,
            _ => panic!("{name}"),
        }
    }
    cutting
}

/// A transmission of `frames` with that cutting.
fn sent_with(mode: Mode, frames: &[Vec<u8>], cutting: &Cutting) -> Vec<f32> {
    let speed = if mode == Mode::Rpr300 { Speed::R300 } else { Speed::R600 };
    cut(FS, speed, &Links::default(), frames, DELAY, TAIL, cutting)
}

/// The highest level of the envelope in the first 40 transmissions of a trial: the transmitter
/// is set so that this is its peak power.
fn peak(mode: Mode, text: usize, cutting: &Cutting) -> f32 {
    let of = |i: usize| {
        let x = sent_with(mode, &[frame(i, text)], cutting);
        analytic(&x).iter().map(|z| z.abs()).fold(0.0, f32::max)
    };
    (0..40).map(of).fold(0.0, f32::max)
}

/// A number of the environment.
fn number(name: &str, default: f64) -> f64 {
    std::env::var(name).ok().map_or(default, |x| x.parse().expect("number"))
}

/// `samples` as the channel hands them on, without its noise; the frequency drifts by `drift`
/// Hz in a second. With fading there are two ways `ways.0` ms apart, each with a spread of
/// `ways.1` Hz.
fn received(
    samples: &[f32],
    ch: Channel,
    (drift, ways): (f64, (f64, f64)),
    rnd: &mut Random,
) -> Vec<f32> {
    let gains = ch.fading.then(|| [fading_by(ways.1, rnd), fading_by(ways.1, rnd)]);
    let z = analytic(samples);
    let late = (ways.0 * f64::from(FS) / 1000.0).round() as usize;
    let sample = |n: usize| {
        let t = n as f64 / f64::from(FS);
        let shift = Complex::turn(((ch.off + 0.5 * drift * t) * t).fract() as f32);
        let x = match &gains {
            None => z[n],
            Some([a, b]) => {
                let mut x = z[n] * a(t);
                x += n.checked_sub(late).map_or(Complex::default(), |i| z[i]) * b(t);
                x * std::f32::consts::FRAC_1_SQRT_2
            }
        };
        (x * shift).re
    };
    (0..z.len()).map(sample).collect()
}

/// What a trial sends, besides the speed and the channel.
#[derive(Clone, Copy)]
struct Sent {
    /// The bytes of text in a frame, and the frames of a transmission: each is a packet, one
    /// right after the other.
    text: usize,
    frames: usize,
    /// The receiver is off by so many Hz at most, the clock of the sender is fast by so many
    /// ppm, and its frequency drifts by so many Hz in a second.
    off: f64,
    ppm: f64,
    drift: f64,
    /// With fading: the two ways are so many ms apart, and each has a spread of so many Hz.
    ways: (f64, f64),
    /// Another station sends a packet so many dB stronger, at a frequency of its own, which
    /// begins while the first packet of the transmission goes on.
    other: Option<f32>,
    /// How the transmitter cuts, and the level of its peaks when the signal to noise is that
    /// of the peak power; None: of the mean power.
    cutting: Cutting,
    peak: Option<f32>,
}

/// What came of the transmissions of a trial: the frames sent and those that came, the frames
/// nobody sent, those that came twice, those after which the fast speed was recommended, the
/// other station's that came, and the seconds the receiver took.
#[derive(Clone, Copy, Default)]
struct Came {
    sent: usize,
    good: usize,
    wrong: usize,
    twice: usize,
    fast: usize,
    other: usize,
    seconds: f64,
}

/// One transmission through the channel.
fn transmission(
    (mode, d): (Mode, &mut Demodulator),
    number: usize,
    sent: Sent,
    ch: Channel,
    rnd: &mut Random,
    came: &mut Came,
) {
    let frames: Vec<Vec<u8>> =
        (0..sent.frames).map(|i| frame(number + 1000 * i, sent.text)).collect();
    let ch = Channel { off: sent.off * (2.0 * rnd.uniform() - 1.0), ..ch };
    let mut samples = sent_with(mode, &frames, &sent.cutting);
    if sent.ppm != 0.0 {
        samples = resampled(&samples, sent.ppm);
    }
    let mean = samples.iter().filter(|x| **x != 0.0).map(|x| x * x).sum::<f32>()
        / samples.iter().filter(|x| **x != 0.0).count() as f32;
    let power = sent.peak.map_or(mean, |peak| 0.5 * peak * peak);
    let noise = (power / 10f32.powf(ch.snr / 10.0) * (FS as f32 / 2.0) / 3000.0).sqrt();
    let pause = (0.4 * FS as f32) as usize + rnd.next() as usize % 1000;
    let mut air = vec![0.0; pause];
    air.extend(received(&samples, ch, (sent.drift, sent.ways), rnd));
    air.extend(vec![0.0; (0.6 * FS as f32) as usize]);
    let other = frame(number + 500_000, sent.text);
    if let Some(stronger) = sent.other {
        let ch = Channel { off: sent.off * (2.0 * rnd.uniform() - 1.0), ..ch };
        // within the first packet
        let start = pause + (rnd.uniform() * samples.len() as f64 / sent.frames as f64) as usize;
        let samples = sent_with(mode, std::slice::from_ref(&other), &sent.cutting);
        let gain = 10f32.powf(stronger / 20.0);
        let samples = received(&samples, ch, (0.0, sent.ways), rnd);
        air.resize(air.len().max(start + samples.len() + FS as usize / 2), 0.0);
        air[start..].iter_mut().zip(&samples).for_each(|(x, s)| *x += gain * s);
    }
    air.iter_mut().for_each(|x| *x = 0.3 * (*x + noise * rnd.gauss()));
    let start = std::time::Instant::now();
    let got = heard(d, &air);
    came.seconds += start.elapsed().as_secs_f64();
    came.sent += frames.len();
    for f in &frames {
        let same: Vec<&Heard> = got.iter().filter(|h| h.frame == *f).collect();
        came.good += same.len().min(1);
        came.twice += same.len().saturating_sub(1);
        let fast = |h: &&Heard| h.speeds.is_some_and(|s| s.advised == Speed::R600);
        came.fast += usize::from(same.first().is_some_and(fast));
    }
    came.other += usize::from(got.iter().any(|h| h.frame == other));
    came.wrong += got.iter().filter(|h| h.frame != other && !frames.contains(&h.frame)).count();
}

/// The packets lost at the points of `RPR_POINTS`: for each the speed, `n` for noise or `f` for
/// fading, the signal to noise in dB and the transmissions. `RPR_TEXT`, `RPR_FRAMES`, `RPR_OFF`,
/// `RPR_PPM`, `RPR_DRIFT` and `RPR_OTHER` say what is sent ([`Sent`]), `RPR_DELAY` (ms) and
/// `RPR_SPREAD` (Hz) how it fades: 1 and 1 unless given; the channels of ITU-R F.520 are 0.5
/// and 0.1 (good), 1 and 0.5 (moderate), 2 and 1 (poor). `RPR_TX` is the cutting of the
/// transmitter, and with `RPR_PEP=1` the signal to noise is that of its peak power.
/// `RPR_SEED` says which packets and which noise, `RPR_THREADS` on how many threads (all; few
/// for the time a packet takes).
#[test]
#[ignore]
fn lost() {
    const PART: usize = 20;
    let sent = Sent {
        text: number("RPR_TEXT", 150.0) as usize,
        frames: number("RPR_FRAMES", 1.0) as usize,
        off: number("RPR_OFF", 100.0),
        ppm: number("RPR_PPM", 0.0),
        drift: number("RPR_DRIFT", 0.0),
        ways: (number("RPR_DELAY", 1.0), number("RPR_SPREAD", 1.0)),
        other: std::env::var("RPR_OTHER").ok().map(|x| x.parse().expect("dB")),
        cutting: cutting(),
        peak: None,
    };
    let at_peak = number("RPR_PEP", 0.0) != 0.0;
    let peaks = MODES.map(|mode| at_peak.then(|| peak(mode, sent.text, &sent.cutting)));
    let seed = number("RPR_SEED", 1.0) as u64;
    let points: Vec<(Mode, bool, f32, usize)> = std::env::var("RPR_POINTS")
        .expect("RPR_POINTS")
        .split(';')
        .map(|p| {
            let p: Vec<&str> = p.split(',').collect();
            let mode = if p[0] == "300" { Mode::Rpr300 } else { Mode::Rpr600 };
            (mode, p[1] == "f", p[2].parse().expect("dB"), p[3].parse().expect("count"))
        })
        .collect();
    let jobs: Vec<(usize, usize)> = points
        .iter()
        .enumerate()
        .flat_map(|(i, p)| (0..p.3.div_ceil(PART)).map(move |j| (i, j)))
        .collect();
    let next = AtomicUsize::new(0);
    let sums = Mutex::new(vec![Came::default(); points.len()]);
    let threads = match number("RPR_THREADS", 0.0) as usize {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    };
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(point, part)) = jobs.get(n) else { break };
                    let (mode, fading, snr, _) = points[point];
                    // the same packets and noise at every point, whatever the order
                    let mut rnd = Random(0x9E37_79B9_7F4A_7C15 ^ (seed + part as u64) << 20);
                    let mut d = Demodulator::new(mode, FS);
                    let mut came = Came::default();
                    let sent = Sent { peak: peaks[usize::from(mode == Mode::Rpr600)], ..sent };
                    for i in 0..PART {
                        let number = part * PART + i + seed as usize;
                        let ch = Channel { snr, off: 0.0, fading };
                        transmission((mode, &mut d), number, sent, ch, &mut rnd, &mut came);
                    }
                    let mut sums = sums.lock().expect("sums");
                    let sum = &mut sums[point];
                    sum.sent += came.sent;
                    sum.good += came.good;
                    sum.wrong += came.wrong;
                    sum.twice += came.twice;
                    sum.fast += came.fast;
                    sum.other += came.other;
                    sum.seconds += came.seconds;
                }
            });
        }
    });
    for ((mode, fading, snr, _), came) in points.iter().zip(sums.into_inner().expect("sums")) {
        let channel = if *fading { "fading" } else { "noise" };
        let of = |n: usize, all: usize| 100.0 * n as f32 / all.max(1) as f32;
        let transmissions = came.sent / sent.frames;
        print!(
            "{mode:?} {channel} {snr:+.1}: sent {} lost {:.1} % wrong {} twice {} R600 {:.0} %",
            came.sent,
            100.0 - of(came.good, came.sent),
            came.wrong,
            came.twice,
            of(came.fast, came.good),
        );
        if sent.other.is_some() {
            print!(" other lost {:.1} %", 100.0 - of(came.other, transmissions));
        }
        println!(" | {:.1} ms a transmission", 1e3 * came.seconds / transmissions as f64);
    }
}

/// Noise alone, `RPR_MINUTES` of it on every thread: the frames it gives, and how long the
/// channel is taken for busy.
#[test]
#[ignore]
fn noise_alone() {
    let minutes = number("RPR_MINUTES", 10.0) as usize;
    let seed = number("RPR_SEED", 0.0) as u64;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let sums = Mutex::new((0usize, 0usize, 0usize, 0u32));
    std::thread::scope(|s| {
        for t in 0..threads {
            let sums = &sums;
            s.spawn(move || {
                let mut rnd = Random(0x1357_9BDF_2468_ACE0 ^ (seed * 100 + t as u64 + 1) << 24);
                let mut d = Demodulator::new(Mode::Rpr300, FS);
                let (mut frames, mut busy, mut blocks) = (0, 0, 0);
                for _ in 0..minutes * 60 * 100 {
                    let b: Vec<f32> = (0..FS / 100).map(|_| 0.3 * rnd.gauss()).collect();
                    d.process(&b, |_| frames += 1);
                    busy += usize::from(d.dcd());
                    blocks += 1;
                }
                let mut sums = sums.lock().expect("sums");
                sums.0 += frames;
                sums.1 += busy;
                sums.2 += blocks;
                sums.3 += d.damaged();
            });
        }
    });
    let (frames, busy, blocks, damaged) = sums.into_inner().expect("sums");
    println!(
        "{:.2} h of noise: {frames} frames, busy {:.1} s ({:.3} %), {damaged} packets damaged",
        blocks as f64 / 360000.0,
        busy as f64 / 100.0,
        busy as f64 / blocks as f64 * 100.0,
    );
}

/// A transmitter after the sound card, roughly: the high pass of its audio path (300 Hz) and a
/// sideband filter from 300 to 2700 Hz with 1 dB of ripple, eight poles at each edge.
fn transmitter(x: &[f32]) -> Vec<f32> {
    use std::f64::consts::PI;
    let fs = f64::from(FS);
    // a section of an analog filter (b2 s^2 + b0) / (s^2 + a1 s + a0), made digital
    let section = |[b2, b0]: [f64; 2], [a1, a0]: [f64; 2]| -> [f64; 5] {
        let k = 2.0 * fs;
        let d = k * k + a1 * k + a0;
        [
            (b2 * k * k + b0) / d,
            (2.0 * b0 - 2.0 * b2 * k * k) / d,
            (b2 * k * k + b0) / d,
            (2.0 * a0 - 2.0 * k * k) / d,
            (k * k - a1 * k + a0) / d,
        ]
    };
    let warped = |f: f64| 2.0 * fs * (PI * f / fs).tan();
    // the poles of a Chebyshev low pass with its edge at 1
    let poles = |n: usize, ripple: f64| -> Vec<(f64, f64)> {
        let a = (1.0 / (10f64.powf(ripple / 10.0) - 1.0).sqrt()).asinh() / n as f64;
        (1..=n / 2)
            .map(|k| {
                let t = (2 * k - 1) as f64 * PI / (2 * n) as f64;
                (-a.sinh() * t.sin(), a.cosh() * t.cos())
            })
            .collect()
    };
    let mut sections = Vec::new();
    let (low, high) = (warped(2700.0), warped(300.0));
    for (re, im) in poles(8, 1.0) {
        let size = re * re + im * im;
        sections.push(section([0.0, low * low * size], [-2.0 * re * low, low * low * size]));
        // the high pass has the poles at the edge over those
        let (re, im) = (high * re / size, high * im / size);
        sections.push(section([1.0, 0.0], [-2.0 * re, re * re + im * im]));
    }
    let audio = warped(300.0);
    sections.push(section([1.0, 0.0], [std::f64::consts::SQRT_2 * audio, audio * audio]));
    let mut out: Vec<f64> = x.iter().map(|x| f64::from(*x)).collect();
    for [b0, b1, b2, a1, a2] in sections {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for x in &mut out {
            let y = b0 * *x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            (x2, x1, y2, y1) = (x1, *x, y1, y);
            *x = y;
        }
    }
    out.iter().map(|x| *x as f32).collect()
}

/// What the transmitter makes with the cutting of `RPR_TX`: the peak power over the mean one,
/// also behind a transmitter's filters, what is beside the channel, how far the symbols are
/// from those of a signal that is not cut (as the receiver's filter of `RPR_WINDOW` and
/// `RPR_EARLY` sees them), and the time a packet takes.
#[test]
#[ignore]
fn shape_of_the_signal() {
    const PACKETS: usize = 30;
    let cutting = cutting();
    let text = number("RPR_TEXT", 150.0) as usize;
    let db = |x: f32| 10.0 * x.log10();
    let per = (FS / BAUD) as usize;
    // the receiver's filter: that of the transmitter, or with `RPR_WINDOW` so many ms of the
    // samples as they are (in 1/60 s the carriers do not disturb each other either); and it
    // takes the symbols `RPR_EARLY` samples before their middles
    let pulse = match number("RPR_WINDOW", 0.0) {
        0.0 => root_raised_cosine(ROLL_OFF, per as f32, SPAN * per + 1),
        ms => vec![1.0; (ms * f64::from(FS) / 2000.0).round() as usize * 2 + 1],
    };
    let early = number("RPR_EARLY", 0.0) as usize;
    // what each symbol of each carrier is in the samples; the first one's middle is three
    // symbols after the start
    let symbols = |x: &[f32]| -> Vec<Complex> {
        let count = x.len() / per - 8;
        let mut all = Vec::with_capacity(count * CARRIERS);
        for k in 0..CARRIERS {
            let f = f64::from(MIDDLE + FIRST + SPACING * k as f32);
            let down: Vec<Complex> = x
                .iter()
                .enumerate()
                .map(|(n, x)| Complex::turn(-(f * n as f64 / f64::from(FS)).fract() as f32) * *x)
                .collect();
            for s in 0..count {
                let middle = (s + 3) * per - early;
                let mut sum = Complex::default();
                for (j, &p) in pulse.iter().enumerate() {
                    if let Some(z) =
                        (middle + j).checked_sub(pulse.len() / 2).and_then(|i| down.get(i))
                    {
                        sum += *z * p;
                    }
                }
                all.push(sum);
            }
        }
        all
    };
    for mode in MODES {
        // (with room for its peaks)
        let none = Cutting { turns: 0, room: 3.0, ..CUTTING };
        let (mut peak, mut filtered_peak, mut power, mut filtered_power) =
            (0.0f32, 0.0f32, 0.0, 0.0);
        let (mut count, mut clipped) = (0, 0);
        // of the symbols: the power of the clean ones, the products with the cut ones, the
        // power of the cut ones; of the steps: what is in the direction of the clean step, and
        // their lengths
        let (mut clean_power, mut product, mut cut_power) = (0.0, 0.0, 0.0);
        let (mut smaller, mut turned) = (0.0, 0.0);
        let (mut along, mut lengths) = (0.0, 0.0);
        let mut all = Vec::new();
        let mut seconds = 0.0;
        for i in 0..PACKETS {
            let frames = [frame(i + 7000, text)];
            let start = std::time::Instant::now();
            let x = sent_with(mode, &frames, &cutting);
            seconds += start.elapsed().as_secs_f64();
            let signal = &x[..x.len() - (TAIL.as_secs_f64() * f64::from(FS)) as usize];
            peak = analytic(signal).iter().map(|z| z.abs()).fold(peak, f32::max);
            power += signal.iter().map(|x| x * x).sum::<f32>();
            count += signal.len();
            clipped += signal.iter().filter(|x| x.abs() >= 0.9999).count();
            let y = transmitter(&x);
            filtered_peak = analytic(&y).iter().map(|z| z.abs()).fold(filtered_peak, f32::max);
            filtered_power += y.iter().map(|x| x * x).sum::<f32>();
            let clean = symbols(&sent_with(mode, &frames, &none)[..signal.len()]);
            let cut = symbols(signal);
            let n = cut.len() / CARRIERS;
            for (j, (a, d)) in clean.iter().zip(&cut).enumerate() {
                clean_power += a.power();
                cut_power += d.power();
                product += (*d * a.conj()).re;
                if j % n > 0 {
                    let (a, d) = (*a * clean[j - 1].conj(), *d * cut[j - 1].conj());
                    along += (d * a.conj()).re / a.abs().max(f32::MIN_POSITIVE);
                    lengths += d.abs();
                }
            }
            all.push((clean, cut));
            if i == 0 {
                // beside the channel, in steps of 5 Hz
                let band = |from: u32, to: u32| -> f64 {
                    let n = 4 * FS as usize / 10;
                    let power = |f: f64| -> f64 {
                        let mut all = 0.0;
                        for block in signal.chunks_exact(n) {
                            let (mut re, mut im) = (0.0, 0.0);
                            for (i, &x) in block.iter().enumerate() {
                                let a = TAU * f * i as f64 / f64::from(FS);
                                let w = 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
                                re += w * f64::from(x) * a.cos();
                                im += w * f64::from(x) * a.sin();
                            }
                            all += re * re + im * im;
                        }
                        all
                    };
                    (from..to).step_by(5).map(|f| power(f.into())).sum()
                };
                let inside = band(1255, 1750);
                let beside =
                    [band(1000, 1250), band(1755, 2005)].map(|p| 10.0 * (p / inside).log10());
                println!("{mode:?}: beside the channel {:.1} and {:.1} dB", beside[0], beside[1]);
                // and by 50 Hz from the channel's edge outwards, below and above it
                let by = |from: u32| 10.0 * (band(from, from + 50) / inside).log10();
                let below: Vec<String> =
                    (0..8).map(|i| format!("{:.0}", by(1200 - 50 * i))).collect();
                let above: Vec<String> =
                    (0..8).map(|i| format!("{:.0}", by(1755 + 50 * i))).collect();
                println!(
                    "{mode:?}: by 50 Hz outwards {} and {} dB",
                    below.join(" "),
                    above.join(" ")
                );
            }
        }
        // with the cut symbols as large as the clean ones
        let gain = product / cut_power;
        for (clean, cut) in &all {
            for (a, d) in clean.iter().zip(cut) {
                let length = a.abs().max(f32::MIN_POSITIVE);
                let off = *d * gain * a.conj() * length.recip();
                smaller += (off.re - length).min(0.0).powi(2);
                turned += off.im * off.im;
            }
        }
        let mean = power / count as f32;
        println!(
            "{mode:?}: crest {:.2} dB, behind a transmitter {:.2} dB, {clipped} samples at the limit, peak {peak:.3}",
            db(0.5 * peak * peak / mean),
            db(0.5 * filtered_peak * filtered_peak / (filtered_power / count as f32)),
        );
        println!(
            "{mode:?}: symbols off by {:.1} % (smaller {:.1} %, turned {:.1} %), steps regular to {:.4}, useful at the same peak {:+.2} dB",
            100.0 * (1.0 - product * product / (clean_power * cut_power)).max(0.0).sqrt(),
            100.0 * (smaller / clean_power).sqrt(),
            100.0 * (turned / clean_power).sqrt(),
            along / lengths,
            db(along / (peak * peak)),
        );
        println!("{mode:?}: {:.1} ms a packet", 1e3 * seconds / PACKETS as f64);
    }
}
