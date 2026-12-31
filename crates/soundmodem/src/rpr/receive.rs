//! The receiver of Robust Packet.
//!
//! The signal is brought down to 0 Hz and [`RATE`] samples per second. Eight times per symbol
//! the matched filter of the pulses is computed at every frequency a carrier can have, as far as
//! the transceivers may be apart. The preamble is looked for there: its bits fit the phase steps
//! of the eight carriers best at the right time and frequency, and the angle by which all steps
//! are turned gives the frequency exactly. From then on each symbol is taken once, at that time
//! and frequency, which follows the signal. What looks like a preamble without a header after it
//! is forgotten; several receptions may go on at once, so that a false one hides nothing.
//! A packet that is damaged when it is decoded by its phase steps goes to the iterative decoder.

use super::code::{
    Decoded, Header, WORD_BITS, best_word, coded_bits, decode, encode, first_header, preamble,
    second_header,
};
use super::iterate;
use super::packet::unpack;
use super::{BAUD, CARRIERS, Complex, FIRST, MIDDLE, ROLL_OFF, SPACING, SPAN, Speed, Speeds};
use crate::decoders::Found;
use crate::filter::{Oscillator, odd_taps, root_raised_cosine};

/// The sample rate the receiver works at, and a symbol in its samples.
pub(crate) const RATE: u32 = 1200;
const PER_SYMBOL: usize = (RATE / BAUD) as usize;
/// The preamble is looked for at so many times per symbol.
const TIMES: usize = 8;
const STEP: usize = PER_SYMBOL / TIMES;
/// Half the length of the matched filter in samples.
const HALF: usize = SPAN * PER_SYMBOL / 2;

/// The distance of the frequencies at which the preamble is looked for, in Hz, and how many of
/// them there are on either side of the right one: 180 Hz.
const GRID: f32 = 15.0;
const AWAY: usize = 12;
const OFFSETS: usize = 2 * AWAY + 1;
/// The carriers in terms of the grid: the first one's distance from the middle, and between two.
const GRID_FIRST: usize = (-FIRST / GRID) as usize;
const GRID_SPACING: usize = (SPACING / GRID) as usize;
/// The frequencies of the grid, the middle one at 0 Hz.
const GRID_MIDDLE: usize = GRID_FIRST + AWAY;
const FREQUENCIES: usize = 2 * GRID_MIDDLE + 1;
/// The frequencies of the grid repeat after so many samples.
const ROUND: usize = (RATE as f32 / GRID) as usize;
/// So far the phase steps may be turned when the frequency of the grid is the nearest one, in
/// turns: half a step of the grid for a symbol, and some more for the noise.
const MOST_TURNED: f32 = 0.18;

/// How well the steps must fit the preamble (1: all of them; noise alone comes to about 0.1).
const PREAMBLE_FIT: f32 = 0.38;
/// The steps of each carrier must not be all alike, as with an unmodulated carrier: with the
/// preamble they come to 0.3.
const MOST_STEADY: f32 = 0.65;
/// How well the best word must fit the header, and both together.
const HEADER_FIT: f32 = 0.40;
const BOTH_FIT: f32 = 0.92;
/// A preamble that fits so well is a signal before its header has come.
const SURE: f32 = 0.6;
/// So many receptions go on at once.
const RECEPTIONS: usize = 3;
/// The channel is taken for busy so many symbols after a packet: another one of the same
/// transmission may follow.
const HOLD: usize = 20;

/// How the frequency follows the signal: how long the steps are averaged, and how much of what
/// they are off is made good, per symbol.
const TRACK_KEEP: f32 = 0.9;
const TRACK_GAIN: f32 = 0.02;

/// A packet is given up when its steps, averaged over so many symbols, are hardly nearer to the
/// phases of the bits than those of noise (0.64 at the slow speed, 0.90 at the fast one): the
/// signal has gone, or it never was a packet. A fade does not last so long. A higher limit gives
/// up long packets that the iterative decoder reads (`rpr.md`).
const LOST_AFTER: f32 = 64.0;
const LOST: [f32; 2] = [0.65, 0.90];

/// How regular the steps are with a signal that is hardly decoded, and with a clean one.
const POOR: f32 = 0.50;
const CLEAN: f32 = 0.97;
/// With steps so regular the fast speed comes through with something in reserve: in noise from
/// about -1 dB on, 1.5 dB more than it needs. With fading at 0 dB, where it is no gain yet, this
/// recommends it after a sixth of the packets, at 3 dB after nearly all (`rpr.md`).
const FAST: f32 = 0.895;

/// Brings the samples of the sound card down to 0 Hz and [`RATE`].
#[derive(Debug, Clone)]
struct Down {
    oscillator: Oscillator,
    /// The low pass for so many places between two samples of the sound card.
    filters: Vec<Vec<f32>>,
    /// The last samples twice over, as in [`crate::filter::Fir`].
    samples: Vec<Complex>,
    at: usize,
    /// The samples of the sound card per sample of the receiver.
    ratio: f64,
    /// The samples of the sound card until the next one of the receiver.
    wait: f64,
}

impl Down {
    const PLACES: usize = 32;

    fn new(fs: u32) -> Down {
        let rate = fs as f32;
        let ratio = f64::from(fs) / f64::from(RATE);
        // passes the carriers wherever they are, stops what would fall onto them
        let pass = -FIRST + GRID * AWAY as f32 + BAUD as f32;
        let stop = RATE as f32 - pass;
        let cutoff = (pass + stop) / 2.0;
        let n = odd_taps(5.5 * rate / (stop - pass));
        let half = n as f32 / 2.0;
        let filter = |place: usize| -> Vec<f32> {
            let part = place as f32 / Self::PLACES as f32;
            let mut h: Vec<f32> = (0..n)
                .map(|i| {
                    // (the oldest sample first)
                    let t = (n - 1 - i) as f32 - part - (n - 1) as f32 / 2.0;
                    let x = std::f32::consts::PI * t;
                    let y = 2.0 * cutoff / rate * x;
                    let sinc = if y.abs() < 1e-6 { 1.0 } else { y.sin() / y };
                    let w = (x / half).clamp(-std::f32::consts::PI, std::f32::consts::PI);
                    sinc * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
                })
                .collect();
            let sum: f32 = h.iter().sum();
            h.iter_mut().for_each(|x| *x /= sum);
            h
        };
        Down {
            oscillator: Oscillator::new(MIDDLE, rate),
            filters: (0..=Self::PLACES).map(filter).collect(),
            samples: vec![Complex::default(); 2 * n],
            at: 0,
            ratio,
            wait: 0.0,
        }
    }

    fn push(&mut self, x: f32) -> Option<Complex> {
        let n = self.samples.len() / 2;
        let (c, s) = self.oscillator.next();
        let z = Complex { re: x * c, im: -x * s };
        self.samples[self.at] = z;
        self.samples[self.at + n] = z;
        self.at = (self.at + 1) % n;
        self.wait -= 1.0;
        if self.wait > 0.0 {
            return None;
        }
        let place = (-self.wait * Self::PLACES as f64).round() as usize;
        self.wait += self.ratio;
        let mut out = Complex::default();
        let window = &self.samples[self.at..self.at + n];
        for (&z, &h) in window.iter().zip(&self.filters[place.min(Self::PLACES)]) {
            out += z * h;
        }
        Some(out)
    }
}

/// The phase steps at all frequencies of the grid at one time, turned so that a 0 points to the
/// right, with their lengths.
#[derive(Debug, Clone)]
struct Steps {
    steps: [Complex; FREQUENCIES],
    lengths: [f32; FREQUENCIES],
}

/// A place that looks like the end of a preamble.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    fit: f32,
    /// The sample in the middle of its last symbol.
    at: u64,
    offset: usize,
    /// How far its steps are turned, in turns.
    turned: f32,
    /// How well it fits one step of time before and after.
    around: [f32; 2],
}

/// Looks for preambles.
#[derive(Debug, Clone)]
struct Search {
    /// The matched filter.
    pulse: Vec<f32>,
    /// The frequencies of the grid over a round, and how far each turns in a symbol, with the 45
    /// degrees that every step has.
    waves: Vec<[Complex; ROUND]>,
    turns: Vec<Complex>,
    /// The bits of the preamble by symbol and carrier: 1 or -1.
    preamble: [[f32; CARRIERS]; 8],
    /// The filter's outputs of the last symbol, and the steps of the last eight, by time.
    outputs: Vec<[Complex; FREQUENCIES]>,
    steps: Vec<Steps>,
    /// The times so far.
    count: usize,
    fits: [f32; OFFSETS],
    best: Option<Candidate>,
}

impl Search {
    fn new() -> Search {
        let wave = |m: usize| m as f32 - GRID_MIDDLE as f32;
        let word = preamble();
        Search {
            pulse: root_raised_cosine(ROLL_OFF, PER_SYMBOL as f32, 2 * HALF + 1),
            waves: (0..FREQUENCIES)
                .map(|m| {
                    std::array::from_fn(|i| Complex::turn(-(wave(m) * i as f32) / ROUND as f32))
                })
                .collect(),
            turns: (0..FREQUENCIES)
                .map(|m| Complex::turn(0.125 - wave(m) * GRID / BAUD as f32))
                .collect(),
            preamble: std::array::from_fn(|s| {
                std::array::from_fn(|k| if word >> (8 * s + k) & 1 == 1 { -1.0 } else { 1.0 })
            }),
            outputs: vec![[Complex::default(); FREQUENCIES]; TIMES],
            steps: vec![
                Steps {
                    steps: [Complex::default(); FREQUENCIES],
                    lengths: [0.0; FREQUENCIES]
                };
                8 * TIMES
            ],
            count: 0,
            fits: [0.0; OFFSETS],
            best: None,
        }
    }

    /// Takes the samples around `at`; a preamble once nothing fits better for a symbol.
    fn push(&mut self, window: &[Complex], at: u64) -> Option<Candidate> {
        // the filter at all frequencies: weighted, laid over each other, transformed
        let mut round = [Complex::default(); ROUND];
        for (i, (&z, &h)) in window.iter().zip(&self.pulse).enumerate() {
            round[i % ROUND] += z * h;
        }
        let output: [Complex; FREQUENCIES] = std::array::from_fn(|m| {
            let mut sum = Complex::default();
            for (&z, &w) in round.iter().zip(&self.waves[m]) {
                sum += z * w;
            }
            sum
        });
        let before = std::mem::replace(&mut self.outputs[self.count % TIMES], output);
        let rows = self.steps.len();
        let row = &mut self.steps[self.count % rows];
        for m in 0..FREQUENCIES {
            let (step, length) = compressed(output[m] * before[m].conj() * self.turns[m]);
            row.steps[m] = step;
            row.lengths[m] = length;
        }
        let mut fits = [0.0; OFFSETS];
        let mut now: Option<Candidate> = None;
        for (o, fit) in fits.iter_mut().enumerate() {
            let mut sum = Complex::default();
            // the steps of each carrier without the bits, the lengths of each symbol
            let mut steady = [Complex::default(); CARRIERS];
            let mut lengths = [0.0f32; 8];
            for (s, bits) in self.preamble.iter().enumerate() {
                let row = &self.steps[(self.count + rows - (7 - s) * TIMES) % rows];
                for (k, &bit) in bits.iter().enumerate() {
                    let step = row.steps[o + GRID_SPACING * k];
                    sum += step * bit;
                    steady[k] += step;
                    lengths[s] += row.lengths[o + GRID_SPACING * k];
                }
            }
            // after silence a few symbols must not fit by themselves
            let least = 0.5 * lengths.iter().copied().fold(0.0, f32::max);
            let length: f32 = lengths.iter().map(|l| l.max(least)).sum();
            let length = length.max(f32::MIN_POSITIVE);
            *fit = sum.abs() / length;
            let steady = steady.iter().map(|z| z.abs()).sum::<f32>() / length;
            if steady > MOST_STEADY {
                *fit = 0.0;
            }
            let turned = sum.turns();
            if *fit > now.map_or(PREAMBLE_FIT, |c| c.fit) && turned.abs() < MOST_TURNED {
                now = Some(Candidate {
                    fit: *fit,
                    at,
                    offset: o,
                    turned,
                    around: [self.fits[o], 0.0],
                });
            }
        }
        self.fits = fits;
        self.count += 1;
        if let Some(b) = &mut self.best
            && at - b.at == STEP as u64
        {
            b.around[1] = fits[b.offset];
        }
        match (now, self.best) {
            (Some(n), b) if b.is_none_or(|b| n.fit > b.fit) => {
                self.best = now;
                None
            }
            (_, Some(b)) if at - b.at >= PER_SYMBOL as u64 => self.best.take(),
            _ => None,
        }
    }
}

/// A number with the root of its length, which limits what strong ones do, and that root.
fn compressed(z: Complex) -> (Complex, f32) {
    let length = z.abs();
    let root = length.sqrt();
    if length > 0.0 { (z * root.recip(), root) } else { (Complex::default(), 0.0) }
}

/// Which part of a packet comes.
#[derive(Debug, Clone)]
enum Part {
    /// The header, and with None the one that has the length.
    Header(Option<Speed>),
    Data {
        speed: Speed,
        length: usize,
    },
}

/// A packet being received.
#[derive(Debug, Clone)]
struct Reception {
    /// The samples at which it began and in the middle of the symbol to come.
    start: u64,
    next: u64,
    /// The frequency off the middle in Hz.
    frequency: f32,
    /// The filter's outputs of the last symbol; None: that symbol is still to be taken.
    last: Option<[Complex; CARRIERS]>,
    track: Complex,
    /// How near the steps are to the phases of the bits, averaged.
    near: f32,
    part: Part,
    /// How well the preamble fitted.
    fit: f32,
    /// The steps of the header.
    steps: Vec<Complex>,
    /// The bits of the data (positive: 0), and how long their steps were in all.
    bits: Vec<f32>,
    length: f32,
    /// The filter's outputs since the preamble, once the header has come since its last symbol,
    /// for the iterative decoder: each carrier `turned` so that its phase stays with a 0.
    symbols: Vec<[Complex; CARRIERS]>,
    turned: [Complex; CARRIERS],
    /// The power of the noise in the header's.
    noise: f32,
}

/// What became of a reception with a symbol.
enum Progress {
    More,
    /// It was none.
    False,
    Whole,
}

impl Reception {
    fn new(c: Candidate) -> Reception {
        // the time between the steps, from the parabola through the three fits
        let [before, after] = c.around;
        let bend = before - 2.0 * c.fit + after;
        let part = if bend < 0.0 { 0.5 * (before - after) / bend } else { 0.0 };
        let at = c.at.saturating_add_signed((part.clamp(-0.5, 0.5) * STEP as f32).round() as i64);
        Reception {
            start: at.saturating_sub(9 * PER_SYMBOL as u64),
            next: at,
            frequency: (c.offset as f32 - AWAY as f32) * GRID + c.turned * BAUD as f32,
            last: None,
            track: Complex::default(),
            near: 1.0,
            part: Part::Header(None),
            fit: c.fit,
            steps: Vec::new(),
            bits: Vec::new(),
            length: 0.0,
            symbols: Vec::new(),
            turned: [Complex::turn(0.0); CARRIERS],
            noise: 0.0,
        }
    }

    /// It has a header, or its preamble leaves no doubt.
    fn sure(&self) -> bool {
        self.fit >= SURE || matches!(self.part, Part::Header(Some(_)) | Part::Data { .. })
    }

    /// Takes the next symbol from the samples around it.
    fn push(&mut self, window: &[Complex], pulse: &[f32]) -> Progress {
        self.next += PER_SYMBOL as u64;
        // the first carrier brought to 0 Hz, the others follow as in the search
        const ROUND: usize = (RATE as f32 / SPACING) as usize;
        let first = FIRST + self.frequency;
        let mut round = [Complex::default(); ROUND];
        for (i, (&z, &h)) in window.iter().zip(pulse).enumerate() {
            let t = i as f32 - HALF as f32;
            round[(i + ROUND - HALF % ROUND) % ROUND] +=
                z * Complex::turn((-first * t / RATE as f32).fract()) * h;
        }
        let outputs: [Complex; CARRIERS] = std::array::from_fn(|k| {
            let mut sum = Complex::default();
            for (i, &z) in round.iter().enumerate() {
                sum += z * Complex::turn(-((k * i % ROUND) as f32) / ROUND as f32);
            }
            sum
        });
        let Some(before) = self.last.replace(outputs) else {
            self.symbols.push(outputs);
            return Progress::More;
        };
        // turned so that 0 points to the right
        let turns: [Complex; CARRIERS] = std::array::from_fn(|k| {
            Complex::turn(0.125 - (first + SPACING * k as f32) / BAUD as f32)
        });
        let steps: [Complex; CARRIERS] =
            std::array::from_fn(|k| compressed(outputs[k] * before[k].conj() * turns[k]).0);
        for (turned, turn) in self.turned.iter_mut().zip(turns) {
            *turned = *turned * turn;
            *turned = *turned * turned.abs().recip();
        }
        self.symbols.push(std::array::from_fn(|k| outputs[k] * self.turned[k]));
        match self.part {
            Part::Header(_) => {
                self.steps.extend(steps);
                if self.steps.len() == WORD_BITS { self.header() } else { Progress::More }
            }
            Part::Data { speed, length } => {
                self.data(speed, &steps);
                if self.bits.len() >= coded_bits(speed, length) {
                    Progress::Whole
                } else if self.near < LOST[usize::from(speed == Speed::R600)] {
                    Progress::False
                } else {
                    Progress::More
                }
            }
        }
    }

    /// A header has come.
    fn header(&mut self) -> Progress {
        let steps = std::mem::take(&mut self.steps);
        let soft: [f32; WORD_BITS] = std::array::from_fn(|i| steps[i].re);
        let (word, fit) = best_word(&soft);
        if fit < HEADER_FIT || fit + self.fit < BOTH_FIT {
            return Progress::False;
        }
        let part = match self.part {
            Part::Header(Some(speed)) => {
                second_header(word).map(|length| Part::Data { speed, length })
            }
            _ => first_header(word).map(|Header { speed, length }| match length {
                Some(length) => Part::Data { speed, length },
                None => Part::Header(Some(speed)),
            }),
        };
        let Some(part) = part else { return Progress::False };
        self.part = part;
        // its bits are known now: they say more about the frequency
        let mut sum = Complex::default();
        for (i, &s) in steps.iter().enumerate() {
            sum += if super::code::word_bit(word, i) { s * -1.0 } else { s };
        }
        self.frequency += 0.5 * sum.turns() * BAUD as f32;
        // the noise is what the steps do not have of the symbols' power
        let bit = |i: usize| if super::code::word_bit(word, i) { -1.0 } else { 1.0 };
        let steps = self.symbols.windows(2).flat_map(|s| {
            std::array::from_fn::<f32, CARRIERS, _>(|k| (s[1][k] * s[0][k].conj()).re)
        });
        let signal = steps.enumerate().map(|(i, x)| bit(i) * x).sum::<f32>() / WORD_BITS as f32;
        let powers = self.symbols.iter().flatten().map(|z| z.power());
        let power = powers.sum::<f32>() / (self.symbols.len() * CARRIERS) as f32;
        self.noise = power - signal;
        self.symbols.drain(..self.symbols.len() - 1);
        Progress::More
    }

    fn data(&mut self, speed: Speed, steps: &[Complex; CARRIERS]) {
        const ROOT: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let mut off = Complex::default();
        let (bits, before) = (self.bits.len(), self.length);
        for &s in steps {
            match speed {
                Speed::R300 => {
                    self.bits.push(s.re);
                    self.length += s.abs();
                    off += if s.re < 0.0 { s * -1.0 } else { s };
                }
                Speed::R600 => {
                    // the four phases in the middles of the quadrants
                    let q = s * Complex { re: ROOT, im: -ROOT };
                    let (a, b) = (q.re, -q.im);
                    self.bits.extend([a, b]);
                    self.length += s.abs() / ROOT;
                    off += q * Complex { re: ROOT.copysign(a), im: ROOT.copysign(b) };
                }
            }
        }
        let near = self.bits[bits..].iter().map(|x| x.abs()).sum::<f32>();
        let near = near / (self.length - before).max(f32::MIN_POSITIVE);
        self.near += (near - self.near) / LOST_AFTER;
        self.track = self.track * TRACK_KEEP;
        self.track += off;
        self.frequency += TRACK_GAIN * self.track.turns() * BAUD as f32;
    }

    /// How regular the steps were, 0..1: by the bits that were sent.
    fn regularity(&self, speed: Speed, data: &[u8]) -> f32 {
        let sent = encode(speed, data.to_vec());
        let sum: f32 = sent.iter().zip(&self.bits).map(|(&b, &x)| if b { -x } else { x }).sum();
        sum / self.length.max(f32::MIN_POSITIVE)
    }
}

/// Takes the samples of the sound card and returns the frames in them.
#[derive(Debug, Clone)]
pub(crate) struct Receiver {
    down: Down,
    /// The last samples at [`RATE`], and the number of the first of them.
    samples: Vec<Complex>,
    first: u64,
    search: Search,
    receptions: Vec<Reception>,
    /// The channel is busy until this sample.
    busy: u64,
    regularity: f32,
    speeds: Option<Speeds>,
}

/// The samples kept: those of the matched filter around a symbol, and the symbols since a
/// preamble until it is known to be the best one.
const KEPT: usize = 2 * HALF + 4 * PER_SYMBOL;

impl Receiver {
    pub(crate) fn new(fs: u32) -> Receiver {
        Receiver {
            down: Down::new(fs),
            samples: Vec::with_capacity(8 * KEPT),
            first: 0,
            search: Search::new(),
            receptions: Vec::new(),
            busy: 0,
            regularity: 0.0,
            speeds: None,
        }
    }

    /// Takes a sample; what a packet it completes had goes to `found`, its times in samples at
    /// [`RATE`].
    pub(crate) fn push(&mut self, x: f32, found: &mut Vec<Found>) {
        let Some(z) = self.down.push(x) else { return };
        if self.samples.len() == 8 * KEPT {
            self.samples.drain(..7 * KEPT);
            self.first += 7 * KEPT as u64;
        }
        self.samples.push(z);
        let end = self.first + self.samples.len() as u64;
        // the middle of the newest matched filter
        let Some(middle) = end.checked_sub(HALF as u64 + 1).filter(|&m| m >= HALF as u64) else {
            return;
        };
        let first = self.first;
        let around = |at: u64| -> Option<&[Complex]> {
            let from = usize::try_from(at.checked_sub(HALF as u64 + first)?).ok()?;
            self.samples.get(from..from + 2 * HALF + 1)
        };
        if middle.is_multiple_of(STEP as u64)
            && let Some(window) = around(middle)
            && let Some(c) = self.search.push(window, middle)
        {
            if self.receptions.len() == RECEPTIONS {
                let fit = |r: &Reception| r.fit + if r.sure() { 1.0 } else { 0.0 };
                let worst = (0..RECEPTIONS)
                    .min_by(|&a, &b| fit(&self.receptions[a]).total_cmp(&fit(&self.receptions[b])))
                    .unwrap_or_default();
                self.receptions.remove(worst);
            }
            self.receptions.push(Reception::new(c));
        }
        let mut whole = Vec::new();
        self.receptions.retain_mut(|r| {
            while r.next <= middle {
                let Some(window) = around(r.next) else { return false };
                match r.push(window, &self.search.pulse) {
                    Progress::More => {}
                    Progress::False => return false,
                    Progress::Whole => {
                        whole.push(r.clone());
                        return false;
                    }
                }
            }
            true
        });
        for r in whole {
            self.finish(r, end, found);
        }
        if self.receptions.iter().any(Reception::sure) {
            self.busy = end + (HOLD * PER_SYMBOL) as u64;
        }
    }

    /// Decodes a packet that has come to its end.
    fn finish(&mut self, r: Reception, now: u64, found: &mut Vec<Found>) {
        let Part::Data { speed, length } = r.part else { return };
        let mut decoded = decode(speed, length, &r.bits);
        if unpack(&decoded.data).is_none()
            && let Some(better) = iterate::decode(speed, length, &r.symbols, r.noise, unpack)
        {
            decoded = better;
        }
        let Decoded { data, corrected } = decoded;
        let last = r.next - PER_SYMBOL as u64;
        let bits = |from: u64, to: u64| u32::try_from(to.saturating_sub(from)).unwrap_or(u32::MAX);
        let Some((frames, wanted)) = unpack(&data) else {
            found.push(Found::Damaged { bits: bits(r.start, now) });
            return;
        };
        self.regularity = r.regularity(speed, &data);
        let advised = if self.regularity >= FAST { Speed::R600 } else { Speed::R300 };
        self.speeds = Some(Speeds { wanted, advised });
        // whatever else seemed to come meanwhile was this one
        self.receptions.retain(|o| o.fit > r.fit);
        found.extend(frames.into_iter().map(|frame| Found::Frame {
            frame,
            corrected,
            bits: bits(r.start, last),
            lag: bits(last, now),
        }));
    }

    /// The quality of the last packet, 0..1.
    pub(crate) fn quality(&self) -> f32 {
        ((self.regularity - POOR) / (CLEAN - POOR)).clamp(0.0, 1.0)
    }

    /// The speeds of the last packet.
    pub(crate) fn speeds(&self) -> Option<Speeds> {
        self.speeds
    }

    /// A packet comes, or another one may follow it.
    pub(crate) fn dcd(&self) -> bool {
        self.first + (self.samples.len() as u64) < self.busy
    }

    pub(crate) fn reset(&mut self) {
        // (the filters forget the signal by themselves; nothing goes on from it)
        self.receptions.clear();
        self.search = Search::new();
        self.busy = 0;
    }
}
