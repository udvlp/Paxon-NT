//! The transmitter of Robust Packet: packets as the samples of a transmission.
//!
//! The carriers are made around 0 Hz at a low sample rate, where the peaks of their sum are cut
//! as well (eight carriers have high ones, which would cost the transmitter most of its power),
//! and then brought up to the sound card's rate and the middle frequency.

use std::f64::consts::PI;
use std::time::Duration;

use super::code::{coded_bits, encode, header_words, preamble, scrambler};
use super::packet::{Packet, pack};
use super::{BAUD, CARRIERS, Complex, FIRST, Links, MIDDLE, ROLL_OFF, SPACING, SPAN, Speed};
use crate::filter::{lowpass, root_raised_cosine};

/// The sample rate at which the carriers are made, and a symbol in its samples.
const RATE: usize = 2400;
const PER_SYMBOL: usize = RATE / BAUD as usize;

/// The reference symbol before the preamble.
const REFERENCE: u8 = 0x3A;
/// The symbols without a signal between two packets of a transmission.
const GAP: usize = 5;
/// The bytes of the scrambler that are sent before the first packet, so that the receiver's
/// gain and a VOX have a signal: none of the preamble's.
const LEAD: std::ops::Range<usize> = 8..60;
/// The symbols before the middle of the first one and after that of the last one.
const EDGE: usize = 3;

/// How the peaks of the sum of the carriers are cut (eight carriers have high ones). What is
/// above `level`, in terms of the RMS level of the sum, is taken off `step` times over, in
/// `turns`, through a filter that keeps it inside the channel. The data are in the phase steps,
/// so a symbol that comes out larger does no harm, and one that comes out smaller or turned
/// does: where a turn would do that to a symbol at its middle, `spared` of it is not taken. So
/// more of what is cut off goes where no receiver looks, and the level can be lower than
/// receivers that decode in one pass would bear otherwise (`rpr.md`). In the end the peaks are
/// `room` times the level at most: 3.5 dB above the mean power with R300, 3.65 dB with R600.
#[derive(Debug, Clone, Copy)]
pub(super) struct Cutting {
    pub(super) level: f32,
    pub(super) turns: usize,
    pub(super) step: f32,
    pub(super) spared: f32,
    pub(super) room: f32,
}

pub(super) const CUTTING: Cutting =
    Cutting { level: 1.25, turns: 16, step: 3.0, spared: 0.8, room: 1.05 };
/// The filter for what is cut off: cutoff in Hz, taps. The outer carriers reach to 240 Hz, the
/// channel to 250 Hz.
const CUT_FILTER: (f32, usize) = (240.0, 361);
/// The filter for the signal itself, which takes away what the pulses leave far beside the
/// channel, being cut off at their ends; and the turns after it, which take off the little it
/// adds to the peaks.
const BAND_FILTER: (f32, usize) = (255.0, 361);
const LAST_CUTS: usize = 4;

/// The phases of the carriers in a symbol, in eighths of a turn; None: no signal.
type Symbol = Option<[u8; CARRIERS]>;

/// The phases of the symbols one after the other.
#[derive(Default)]
struct Symbols {
    symbols: Vec<Symbol>,
    phases: [u8; CARRIERS],
}

impl Symbols {
    /// The next symbol, the phase of each carrier turned back by `steps` eighths.
    fn push(&mut self, steps: impl Fn(usize) -> u8) {
        for (i, p) in self.phases.iter_mut().enumerate() {
            *p = (*p + 8 - steps(i)) % 8;
        }
        self.symbols.push(Some(self.phases));
    }

    /// A symbol with a bit on each carrier, lowest first.
    fn push_byte(&mut self, byte: u8) {
        self.push(|i| if byte >> i & 1 == 1 { 5 } else { 1 });
    }

    fn push_word(&mut self, word: u64) {
        word.to_le_bytes().into_iter().for_each(|b| self.push_byte(b));
    }

    fn push_packet(&mut self, p: Packet) {
        let length = p.data.len();
        self.push_byte(REFERENCE);
        self.push_word(preamble());
        header_words(p.speed, length).into_iter().for_each(|w| self.push_word(w));
        let bits = encode(p.speed, p.data);
        debug_assert_eq!(bits.len(), coded_bits(p.speed, length));
        match p.speed {
            Speed::R300 => {
                for s in bits.chunks(CARRIERS) {
                    self.push(|i| if s[i] { 5 } else { 1 });
                }
            }
            Speed::R600 => {
                for s in bits.chunks(2 * CARRIERS) {
                    self.push(|i| match (s[2 * i], s[2 * i + 1]) {
                        (false, false) => 1,
                        (true, false) => 3,
                        (true, true) => 5,
                        (false, true) => 7,
                    });
                }
            }
        }
    }
}

/// The samples at `fs` of one transmission with `frames`, peak 1: something to adjust to for
/// `tx_delay`, the packets, silence for `tx_tail`.
pub(crate) fn transmission(
    fs: u32,
    ui: Speed,
    links: &Links,
    frames: &[Vec<u8>],
    tx_delay: Duration,
    tx_tail: Duration,
) -> Vec<f32> {
    cut(fs, ui, links, frames, tx_delay, tx_tail, &CUTTING)
}

/// The same with a cutting of its own.
pub(super) fn cut(
    fs: u32,
    ui: Speed,
    links: &Links,
    frames: &[Vec<u8>],
    tx_delay: Duration,
    tx_tail: Duration,
    cutting: &Cutting,
) -> Vec<f32> {
    let mut s = Symbols::default();
    let lead = (tx_delay.as_secs_f64() * f64::from(BAUD)).ceil() as usize;
    let filler: Vec<u8> = scrambler().take(LEAD.end).skip(LEAD.start).collect();
    filler.iter().cycle().take(lead).for_each(|&b| s.push_byte(b));
    for (i, p) in pack(frames, links, ui).into_iter().enumerate() {
        if i > 0 {
            s.symbols.extend([None; GAP]);
        }
        s.push_packet(p);
    }
    let mut samples =
        to_rate(&baseband(&s.symbols, cutting), fs, 0..s.symbols.len() + 2 * EDGE - 1);
    // the pulses are cut off at the ends
    let fade = samples.len().min((fs / BAUD) as usize);
    let n = samples.len();
    for i in 0..fade {
        let x = i as f32 / fade as f32;
        samples[i] *= x;
        samples[n - 1 - i] *= x;
    }
    samples.extend(std::iter::repeat_n(0.0, (tx_tail.as_secs_f64() * f64::from(fs)) as usize));
    samples
}

/// All carriers with data that say nothing, peak 1: samples at `fs` that can be repeated without
/// a break.
pub(crate) fn steady(fs: u32) -> Vec<f32> {
    // two seconds: every carrier and every usual sample rate comes out even
    const N: usize = 2 * BAUD as usize;
    let mut s = Symbols::default();
    scrambler().skip(LEAD.start).take(N).for_each(|b| s.push_byte(b));
    let once = s.symbols.iter().cycle();
    let around: Vec<Symbol> = once.skip(N - SPAN).take(N + 2 * SPAN).copied().collect();
    to_rate(&baseband(&around, &CUTTING), fs, SPAN..SPAN + N)
}

/// The sum of the carriers around 0 Hz at [`RATE`], peak about 1; the middle of the first symbol
/// is [`EDGE`] symbols after the start.
fn baseband(symbols: &[Symbol], cutting: &Cutting) -> Vec<Complex> {
    let half = SPAN * PER_SYMBOL / 2;
    let pulse = root_raised_cosine(ROLL_OFF, PER_SYMBOL as f32, 2 * half + 1);
    // the mean level of the sum
    let energy: f32 = pulse.iter().map(|x| x * x).sum();
    let mean = (CARRIERS as f32 * energy / PER_SYMBOL as f32).sqrt();
    // the carriers repeat after so many samples
    const ROUND: usize = 80;
    let carriers: [[Complex; ROUND]; CARRIERS] = std::array::from_fn(|k| {
        let f = FIRST + SPACING * k as f32;
        std::array::from_fn(|i| Complex::turn(f * i as f32 / RATE as f32))
    });
    let mut out = vec![Complex::default(); (symbols.len() + 2 * EDGE) * PER_SYMBOL];
    for (s, phases) in symbols.iter().enumerate() {
        let Some(phases) = phases else { continue };
        let middle = (s + EDGE) * PER_SYMBOL;
        for (k, &phase) in phases.iter().enumerate() {
            let turned = Complex::turn(f32::from(phase) / 8.0) * mean.recip();
            for i in middle.saturating_sub(half)..(middle + half + 1).min(out.len()) {
                out[i] += carriers[k][i % ROUND] * turned * pulse[i + half - middle];
            }
        }
    }
    let filter = lowpass(CUT_FILTER.0, RATE as f32, CUT_FILTER.1);
    let reach = filter.len() / 2;
    let zero = Complex::default();
    // each symbol of each carrier by now, in terms of what it was: 1 is the same, the real
    // part its length and the imaginary one how far it is turned
    let mut now = vec![[Complex { re: 1.0, im: 0.0 }; CARRIERS]; symbols.len()];
    for turn in 0..cutting.turns {
        if turn + LAST_CUTS == cutting.turns {
            out = filtered(&out, &lowpass(BAND_FILTER.0, RATE as f32, BAND_FILTER.1));
        }
        // what is above the level, through the filter: most samples are below it
        let mut off = vec![zero; out.len()];
        for (i, x) in out.iter().enumerate() {
            let level = x.abs();
            if level > cutting.level {
                let x = *x * ((cutting.level / level - 1.0) * cutting.step);
                let from = i.saturating_sub(reach);
                let taps = &filter[from + reach - i..];
                off[from..].iter_mut().zip(taps).for_each(|(sum, tap)| *sum += x * *tap);
            }
        }
        for (s, phases) in symbols.iter().enumerate() {
            let Some(phases) = phases else { continue };
            let middle = (s + EDGE) * PER_SYMBOL;
            let span = middle.saturating_sub(half)..(middle + half + 1).min(out.len());
            // what that does to the symbols (the carriers repeat: the sums over a round first,
            // then each carrier's)
            let mut round = [zero; ROUND];
            for i in span.clone() {
                round[i % ROUND] += off[i] * pulse[i + half - middle];
            }
            if round.iter().all(|x| *x == zero) {
                continue;
            }
            let mut back = [zero; ROUND];
            for (k, &phase) in phases.iter().enumerate() {
                let was = Complex::turn(f32::from(phase) / 8.0);
                let mut by = zero;
                for (sum, carrier) in round.iter().zip(&carriers[k]) {
                    by += *sum * carrier.conj();
                }
                let by = by * was.conj() * (mean / energy);
                let before = now[s][k];
                let smaller = ((before.re + by.re).min(1.0) - before.re.min(1.0)).min(0.0);
                let turned = before.im + by.im;
                let turned = turned - turned.clamp(-before.im.abs(), before.im.abs());
                let give = Complex { re: -smaller, im: -turned } * cutting.spared;
                now[s][k] += by;
                now[s][k] += give;
                let give = give * was * mean.recip();
                for (sum, carrier) in back.iter_mut().zip(&carriers[k]) {
                    *sum += *carrier * give;
                }
            }
            for i in span {
                off[i] += back[i % ROUND] * pulse[i + half - middle];
            }
        }
        out.iter_mut().zip(&off).for_each(|(x, e)| *x += *e);
    }
    out.iter_mut().for_each(|x| *x = *x * (cutting.level * cutting.room).recip());
    out
}

/// The samples through a filter, without its delay.
fn filtered(samples: &[Complex], taps: &[f32]) -> Vec<Complex> {
    let half = taps.len() / 2;
    (0..samples.len())
        .map(|i| {
            let mut sum = Complex::default();
            let from = i.saturating_sub(half);
            for (j, &x) in samples.iter().enumerate().take(i + half + 1).skip(from) {
                sum += x * taps[j + half - i];
            }
            sum
        })
        .collect()
}

/// The `symbols` of the carriers' sum at the sample rate `fs`, around the middle frequency.
fn to_rate(sum: &[Complex], fs: u32, symbols: std::ops::Range<usize>) -> Vec<f32> {
    // a windowed sinc between the samples, for so many places between two of them
    const PLACES: usize = 256;
    const HALF: usize = 8;
    let kernel: Vec<[f32; 2 * HALF]> = (0..=PLACES)
        .map(|p| {
            std::array::from_fn(|j| {
                let t = j as f64 - (HALF - 1) as f64 - p as f64 / PLACES as f64;
                let sinc = if t.abs() < 1e-9 { 1.0 } else { (PI * t).sin() / (PI * t) };
                let x = PI * t / HALF as f64;
                (sinc * (0.42 + 0.5 * x.cos() + 0.08 * (2.0 * x).cos())) as f32
            })
        })
        .collect();
    let start = symbols.start * PER_SYMBOL;
    let n = (symbols.len() as u64 * u64::from(fs) / u64::from(BAUD)) as usize;
    (0..n)
        .map(|i| {
            let time = i as f64 / f64::from(fs);
            let at = start as f64 + time * RATE as f64;
            let (whole, part) = (at as usize, at.fract());
            let taps = &kernel[(part * PLACES as f64).round() as usize];
            let mut x = Complex::default();
            for (j, &tap) in taps.iter().enumerate() {
                let s = (whole + j).checked_sub(HALF - 1).and_then(|i| sum.get(i));
                x += s.copied().unwrap_or_default() * tap;
            }
            let turns = (f64::from(MIDDLE) * time).fract() as f32;
            (x * Complex::turn(turns)).re.clamp(-1.0, 1.0)
        })
        .collect()
}
