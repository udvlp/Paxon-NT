//! The iterative decoder of Robust Packet, for a packet that a single pass does not decode.
//!
//! A step of the phase by itself wastes some of the signal: it has the noise of two symbols. So
//! the first decoder follows the phase of each carrier through all symbols of the packet, forth
//! and back, on a circle of [`PHASES`] phases on which it may drift slowly: the steps are a code
//! of their own. What it says about the bits goes to the decoder of the convolutional code, and
//! what that one adds goes back to the first, until both agree (a turbo decoder). Both reckon
//! with probabilities (BCJR). The level of each carrier and the noise are estimated anew in
//! every pass, and in the first ones how fast the phase drifts: hardly at all in noise, fast
//! with fading. What the frequency is still off is taken from the whole packet before.

use super::code::{Decoded, GENERATORS, STATES, convolve, corrected, places, unscramble};
use super::{CARRIERS, Complex, Speed};

/// The most passes.
const PASSES: usize = 12;
/// The phases on the circle.
const PHASES: usize = 16;
/// The probabilities tried for the phase drifting to the next one with a symbol, each way: the
/// one with which the symbols are the most likely is taken, in each of the first [`CHOICES`]
/// passes. In noise the phase stands almost still, and a decoder that lets it move loses there;
/// with fading it moves, and one that holds it loses more.
const DRIFTS: [f32; 6] = [0.005, 0.01, 0.02, 0.04, 0.08, 0.15];
const CHOICES: usize = 4;
/// A phase that moves ([`MOVING`] or more is the most likely) is let drift [`FASTER`] times as
/// fast as that, but no faster than [`MOST_DRIFT`]: measured, fewer packets are lost with
/// fading so, and none more in noise.
const MOVING: f32 = 0.03;
const FASTER: f32 = 3.0;
const MOST_DRIFT: f32 = 0.3;
/// Bytes with so few wrong bits to be expected are taken when they can be read.
const DOUBT: f32 = 0.5;
/// How much of the levels before and after a symbol counts for its own, per symbol.
const KEEP: f32 = 0.88;
/// The most that is said about a bit (the logarithm of how much more likely a 0 is).
const MOST: f32 = 18.0;
/// Added to probabilities, so that none becomes too small to reckon with: a product of two of them
/// must not come below 1e-38, where processors reckon many times slower.
const LEAST: f32 = 1e-12;

type Phases = [f32; PHASES];

/// A state of the convolutional code without its newest bit: two states before a step and two
/// after it share one.
const PAIRS: usize = STATES / 2;

/// The bytes of a packet of `length` bytes before the coding, from the outputs of the matched
/// filter: `symbols` begins with the one before the data, and is turned so that the phase stays
/// with a bit 0 (R300) or two (R600). `noise` is its power in them, estimated. `read` takes the
/// packet out of the bytes when they are whole, and `first` is the one that the decoder of the
/// steps has read, which may be wrong; None: no pass had one that is beyond doubt.
pub(super) fn decode<T: PartialEq>(
    speed: Speed,
    length: usize,
    symbols: &[[Complex; CARRIERS]],
    noise: f32,
    first: Option<T>,
    read: impl Fn(&[u8]) -> Option<T>,
) -> Option<Decoded> {
    let places = places(speed, length);
    let on_air = places.iter().flatten().count();
    if symbols.len() != 1 + on_air / (CARRIERS * per_symbol(speed)) {
        return None;
    }
    let mut carriers = Carriers::new(speed, &straightened(speed, symbols), noise);
    let code = Code::new();
    // what the convolutional code says about the bits on the air
    let mut known = vec![0.0; on_air];
    let mut seen = Vec::from_iter(first);
    // the bits as they came, before the code says anything about them
    let mut came = Vec::new();
    for _ in 0..PASSES {
        let air = carriers.pass(&known);
        // a bit that was not sent says nothing
        let soft: Vec<f32> = places.iter().map(|p| p.map_or(0.0, |p| air[p])).collect();
        let Pass { bytes, doubt, more } = code.pass(&soft);
        if came.is_empty() {
            came = soft;
        }
        // asked in every pass, an FCS fits wrong bytes now and then: the right ones leave no
        // doubt, or come again (or came from the other decoder before)
        let sent = convolve(&bytes);
        let data = unscramble(bytes);
        if let Some(packet) = read(&data) {
            if doubt < DOUBT || seen.contains(&packet) {
                return Some(Decoded { data, corrected: corrected(&came, &sent) });
            }
            seen.push(packet);
        }
        for (place, x) in places.iter().zip(more) {
            if let Some(p) = *place {
                known[p] = x;
            }
        }
    }
    None
}

/// The symbols without the turn from one to the next that all carriers share: what the frequency
/// was off, and how that changed through the packet with a transmitter that drifts. The steps to
/// the power of their phases have no data; their sums over several distances fit one frequency
/// best. The whole packet tells it far better than its beginning.
fn straightened(speed: Speed, symbols: &[[Complex; CARRIERS]]) -> Vec<[Complex; CARRIERS]> {
    const LAGS: [usize; 5] = [1, 2, 4, 8, 16];
    /// The most turns per symbol with two phases (with four half of it, where the sums over the
    /// longer distances fit the next time), and the distance of those tried.
    const MOST_OFF: f32 = 0.06;
    const TRIED: f32 = 0.001;
    /// The frequency is taken for the same over so many symbols, and from one symbol to the next
    /// it changes by so many turns per symbol at most (0.1 Hz in a second); a packet shorter
    /// than [`LEAST`] symbols does not tell that.
    const PART: usize = 64;
    const MOST_CHANGE: f32 = 4e-5;
    const LEAST: usize = 4 * PART;
    let phases = 2 * per_symbol(speed) as i32;
    let mut sums = vec![[Complex::default(); LAGS.len()]; symbols.len() / PART + 1];
    for (l, &lag) in LAGS.iter().enumerate() {
        for (t, (a, b)) in symbols.iter().zip(symbols.iter().skip(lag)).enumerate() {
            let sum = &mut sums[(t + lag / 2) / PART][l];
            for (&a, &b) in a.iter().zip(b) {
                let step = b * a.conj();
                // its angle so many times over, its length squared
                let length = step.abs();
                if length > 0.0 {
                    let turns = step.turns() * phases as f32;
                    *sum += Complex::turn(turns - turns.round()) * (length * length);
                }
            }
        }
    }
    let middle = symbols.len() as f32 / 2.0;
    // how well a frequency fits that is `off` in the middle and changes by `change` a symbol
    let fit = |off: f32, change: f32| -> f32 {
        let part = |(p, sums): (usize, &[Complex; LAGS.len()])| -> f32 {
            let here = off + change * ((p * PART + PART / 2) as f32 - middle);
            let turned = |(lag, sum): (&usize, &Complex)| {
                (*sum * Complex::turn(-(here * (phases as usize * lag) as f32).fract())).re
            };
            LAGS.iter().zip(sums).map(turned).sum()
        };
        sums.iter().enumerate().map(part).sum()
    };
    let steps = (MOST_OFF / TRIED) as i32 * 2 / phases;
    let mut off = best(steps, TRIED, |off| fit(off, 0.0));
    let mut change = 0.0;
    if symbols.len() >= LEAST {
        // by the change from the first symbol to the last
        let whole = symbols.len() as f32;
        let steps = (MOST_CHANGE * whole / TRIED).ceil() as i32;
        change = best(steps, TRIED, |change| fit(off, change / whole)) / whole;
        off += best(3, TRIED, |more| fit(off + more, change));
    }
    let turn = |t: usize| {
        let t = t as f64 - f64::from(middle);
        Complex::turn(-((f64::from(off) + 0.5 * f64::from(change) * t) * t).fract() as f32)
    };
    symbols.iter().enumerate().map(|(t, s)| s.map(|z| z * turn(t))).collect()
}

/// Where `fit` is the largest: of `steps` values each way, `tried` apart, and between those by
/// the parabola through three.
fn best(steps: i32, tried: f32, fit: impl Fn(f32) -> f32) -> f32 {
    let at = |i: i32| fit(i as f32 * tried);
    let best = (-steps..=steps).max_by(|&a, &b| at(a).total_cmp(&at(b))).unwrap_or_default();
    let [before, here, after] = [-1, 0, 1].map(|i| at(best + i));
    let bend = before - 2.0 * here + after;
    let part = if bend < 0.0 { (0.5 * (before - after) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    (best as f32 + part) * tried
}

/// The bits of a carrier in a symbol.
fn per_symbol(speed: Speed) -> usize {
    match speed {
        Speed::R300 => 1,
        Speed::R600 => 2,
    }
}

/// The probabilities of a 0 and a 1.
fn odds(x: f32) -> [f32; 2] {
    let zero = 1.0 / (1.0 + (-x).exp());
    [zero, 1.0 - zero]
}

/// The logarithm of how much more likely a 0 is.
fn log_odds(zero: f32, one: f32) -> f32 {
    ((zero + LEAST) / (one + LEAST)).ln().clamp(-MOST, MOST)
}

/// Makes the probabilities 1 in all.
fn normalize(p: &mut [f32]) {
    let sum: f32 = p.iter().sum();
    let by = if sum > 0.0 { sum.recip() } else { 0.0 };
    p.iter_mut().for_each(|x| *x = *x * by + LEAST);
}

/// Each value averaged with those around it.
fn smoothed(x: &[f32]) -> Vec<f32> {
    // the sum and the weight of those before
    let run = |(sum, weight): (f32, f32), x: f32| ((sum + x) * KEEP, (weight + 1.0) * KEEP);
    let mut before = (0.0, 0.0);
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(x.len());
    for &x in x {
        out.push((before.0 + x, before.1 + 1.0));
        before = run(before, x);
    }
    let mut after = (0.0, 0.0);
    for (out, &x) in out.iter_mut().zip(x).rev() {
        *out = (out.0 + after.0, out.1 + after.1);
        after = run(after, x);
    }
    out.into_iter().map(|(sum, weight)| sum / weight).collect()
}

/// The decoder of the phases.
struct Carriers {
    speed: Speed,
    /// The symbols and their levels, by carrier.
    symbols: Vec<Vec<Complex>>,
    levels: Vec<Vec<f32>>,
    /// The mean power of all, and that of the noise in it.
    power: f32,
    noise: f32,
    /// Turns each phase back to 0.
    back: [Complex; PHASES],
    /// The probability that the phase drifts to the next one with a symbol, each way, and in
    /// how many passes it was chosen.
    drift: f32,
    chosen: usize,
}

impl Carriers {
    fn new(speed: Speed, symbols: &[[Complex; CARRIERS]], noise: f32) -> Carriers {
        let symbols: Vec<Vec<Complex>> =
            (0..CARRIERS).map(|k| symbols.iter().map(|s| s[k]).collect()).collect();
        let all = symbols.iter().flatten();
        let power = all.clone().map(|z| z.power()).sum::<f32>() / all.count() as f32;
        let power = power.max(f32::MIN_POSITIVE);
        let noise = noise.clamp(0.02 * power, 0.95 * power);
        let level = |p: f32| (p - noise).max(0.03 * power).sqrt();
        let levels = symbols.iter().map(|s| {
            let powers: Vec<f32> = s.iter().map(|z| z.power()).collect();
            smoothed(&powers).into_iter().map(level).collect()
        });
        Carriers {
            speed,
            levels: levels.collect(),
            symbols,
            power,
            noise,
            back: std::array::from_fn(|i| Complex::turn(-(i as f32) / PHASES as f32)),
            drift: DRIFTS[0],
            chosen: 0,
        }
    }

    /// What the phases say about the bits on the air beyond what is `known` about each.
    fn pass(&mut self, known: &[f32]) -> Vec<f32> {
        let alone: Vec<Vec<Phases>> = (0..CARRIERS).map(|k| self.alone(k)).collect();
        if self.chosen < CHOICES {
            self.chosen += 1;
            // the drift with which the symbols are the most likely
            let likely = |drift: f32| -> f32 {
                (0..CARRIERS).map(|k| self.forth(k, known, &alone[k], drift).1).sum()
            };
            let tried = DRIFTS.map(|d| (d, likely(d)));
            let best = tried.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let best = best.map_or(DRIFTS[0], |(d, _)| d);
            self.drift = if best < MOVING { best } else { (FASTER * best).min(MOST_DRIFT) };
        }
        let mut air = vec![0.0; known.len()];
        let mut noise = 0.0;
        for k in 0..CARRIERS {
            let forth = self.forth(k, known, &alone[k], self.drift).0;
            let near = self.back(k, known, &alone[k], &forth, &mut air);
            let levels = smoothed(&near);
            for ((level, near), z) in levels.iter().zip(near).zip(&self.symbols[k]) {
                noise += z.power() - 2.0 * level * near + level * level;
            }
            let least = 0.05 * self.power.sqrt();
            self.levels[k] = levels.into_iter().map(|l| l.max(least)).collect();
        }
        let count = CARRIERS * self.symbols[0].len();
        self.noise = (noise / count as f32).clamp(0.02 * self.power, self.power);
        air
    }

    /// Where the bits of the step to the symbol `t` of the carrier `k` are.
    fn place(&self, k: usize, t: usize) -> usize {
        ((t - 1) * CARRIERS + k) * per_symbol(self.speed)
    }

    /// What is `known` about the bits of that step: the probabilities of a 0 and a 1.
    fn bits(&self, k: usize, t: usize, known: &[f32]) -> [[f32; 2]; 2] {
        let at = self.place(k, t);
        match self.speed {
            Speed::R300 => [odds(known[at]), [1.0, 0.0]],
            Speed::R600 => [odds(known[at]), odds(known[at + 1])],
        }
    }

    /// How likely each step is by them, in quarters of a turn.
    fn quarters(&self, k: usize, t: usize, known: &[f32]) -> [f32; 4] {
        match (self.speed, self.bits(k, t, known)) {
            (Speed::R300, [a, _]) => [a[0], 0.0, a[1], 0.0],
            (Speed::R600, [a, b]) => [a[0] * b[0], a[0] * b[1], a[1] * b[1], a[1] * b[0]],
        }
    }

    /// How likely each phase of the carrier `k` is by each symbol alone.
    fn alone(&self, k: usize) -> Vec<Phases> {
        let symbols = self.symbols[k].iter().zip(&self.levels[k]);
        symbols
            .map(|(&z, level)| {
                let fit = self.back.map(|b| 2.0 * level / self.noise * (z * b).re);
                let best = fit.iter().copied().fold(f32::MIN, f32::max);
                fit.map(|f| (f - best).exp())
            })
            .collect()
    }

    /// Forth: how likely each phase is by all symbols up to each one, and by those before it
    /// without the step to it; and the logarithm of how likely the symbols are with this
    /// `drift`.
    fn forth(
        &self,
        k: usize,
        known: &[f32],
        alone: &[Phases],
        drift: f32,
    ) -> (Vec<(Phases, Phases)>, f32) {
        let mut forth = Vec::with_capacity(alone.len());
        let mut first = alone[0];
        normalize(&mut first);
        forth.push((first, first));
        let mut likely = 0.0;
        for (t, alone) in alone.iter().enumerate().skip(1) {
            let before = drifted(&forth[t - 1].0, drift);
            let quarters = self.quarters(k, t, known);
            let mut now: Phases = std::array::from_fn(|i| {
                let from = |(q, p): (usize, &f32)| p * before[turned_back(i, q)];
                alone[i] * quarters.iter().enumerate().map(from).sum::<f32>()
            });
            likely += now.iter().sum::<f32>().max(f32::MIN_POSITIVE).ln();
            normalize(&mut now);
            forth.push((now, before));
        }
        (forth, likely)
    }

    /// And back: the bits of one carrier; returns the part of each symbol in the direction of
    /// its phase.
    fn back(
        &self,
        k: usize,
        known: &[f32],
        alone: &[Phases],
        forth: &[(Phases, Phases)],
        air: &mut [f32],
    ) -> Vec<f32> {
        let symbols = &self.symbols[k];
        let mut later: Phases = [1.0; PHASES];
        let mut near = vec![0.0; symbols.len()];
        for t in (0..symbols.len()).rev() {
            let (now, before) = &forth[t];
            let mut all: Phases = std::array::from_fn(|i| now[i] * later[i]);
            normalize(&mut all);
            near[t] = all.iter().zip(&self.back).map(|(p, &b)| p * (symbols[t] * b).re).sum();
            if t == 0 {
                break;
            }
            let mut here: Phases = std::array::from_fn(|i| alone[t][i] * later[i]);
            normalize(&mut here);
            // each step by the symbols alone
            let s: [f32; 4] = std::array::from_fn(|q| {
                here.iter().enumerate().map(|(i, p)| p * before[turned_back(i, q)]).sum()
            });
            let at = self.place(k, t);
            match (self.speed, self.bits(k, t, known)) {
                (Speed::R300, _) => air[at] = log_odds(s[0], s[2]),
                (Speed::R600, [a, b]) => {
                    air[at] = log_odds(s[0] * b[0] + s[1] * b[1], s[3] * b[0] + s[2] * b[1]);
                    air[at + 1] = log_odds(s[0] * a[0] + s[3] * a[1], s[1] * a[0] + s[2] * a[1]);
                }
            }
            let quarters = self.quarters(k, t, known);
            let from: Phases = std::array::from_fn(|i| {
                let to = |(q, p): (usize, &f32)| p * here[(i + q * PHASES / 4) % PHASES];
                quarters.iter().enumerate().map(to).sum()
            });
            later = drifted(&from, self.drift);
            normalize(&mut later);
        }
        near
    }
}

/// The phase so many quarters of a turn before `phase`.
fn turned_back(phase: usize, quarters: usize) -> usize {
    (phase + PHASES - quarters * PHASES / 4) % PHASES
}

fn drifted(p: &Phases, drift: f32) -> Phases {
    std::array::from_fn(|i| {
        let beside = p[(i + 1) % PHASES] + p[(i + PHASES - 1) % PHASES];
        (1.0 - 2.0 * drift) * p[i] + drift * beside
    })
}

/// The decoder of the convolutional code.
///
/// Both generators take the newest and the oldest bit. So the steps from the states `j` and
/// `j + 128` to the states `2 j` and `2 j + 1` have two pairs of bits only: one and its opposite.
struct Code {
    /// The bits of the step from `j` to `2 j`: 1 for a 0, -1 for a 1.
    signs: [[f32; PAIRS]; 2],
    /// The same as a number, the first bit lowest.
    numbers: [u8; PAIRS],
}

impl Code {
    fn new() -> Code {
        let bit = |j: usize, g: u16| ((j as u16) << 1 & g).count_ones() as u8 & 1;
        Code {
            signs: GENERATORS.map(|g| std::array::from_fn(|j| 1.0 - 2.0 * f32::from(bit(j, g)))),
            numbers: std::array::from_fn(|j| bit(j, GENERATORS[0]) | bit(j, GENERATORS[1]) << 1),
        }
    }

    /// How likely the steps from `j` to `2 j` are by their bits, and those to `2 j + 1`.
    fn steps(&self, [a, b]: [[f32; 2]; 2]) -> [[f32; PAIRS]; 2] {
        let half = |x: [f32; 2]| (0.5 * (x[0] + x[1]), 0.5 * (x[0] - x[1]));
        let ((am, ad), (bm, bd)) = (half(a), half(b));
        let [first, second] = &self.signs;
        [1.0, -1.0].map(|side| {
            std::array::from_fn(|j| (am + side * ad * first[j]) * (bm + side * bd * second[j]))
        })
    }

    fn pass(&self, soft: &[f32]) -> Pass {
        let bits: Vec<[[f32; 2]; 2]> =
            soft.as_chunks::<2>().0.iter().map(|&[a, b]| [odds(a), odds(b)]).collect();
        // the code begins and ends in the state 0
        let mut end = [LEAST; STATES];
        end[0] = 1.0;
        let mut forth = Vec::with_capacity(bits.len() + 1);
        forth.push(end);
        for (t, &b) in bits.iter().enumerate() {
            let [same, other] = self.steps(b);
            let (low, high) = halves(&forth[t]);
            let mut next = [0.0; STATES];
            for (j, to) in next.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                to[0] = low[j] * same[j] + high[j] * other[j];
                to[1] = low[j] * other[j] + high[j] * same[j];
            }
            normalize(&mut next);
            forth.push(next);
        }
        let mut later = end;
        let mut bytes = vec![0u8; bits.len() / 8];
        let mut more = vec![0.0; soft.len()];
        let mut doubt = 0.0;
        for (t, &[a, b]) in bits.iter().enumerate().rev() {
            // the newest bit
            let mut newest = [0.0f32; 2];
            for (now, later) in forth[t + 1].as_chunks::<2>().0.iter().zip(later.as_chunks().0) {
                let later: &[f32; 2] = later;
                newest[0] += now[0] * later[0];
                newest[1] += now[1] * later[1];
            }
            doubt += newest[0].min(newest[1]) / (newest[0] + newest[1]).max(f32::MIN_POSITIVE);
            if let Some(byte) = bytes.get_mut(t / 8) {
                *byte |= u8::from(newest[1] > newest[0]) << (t % 8);
            }
            // each pair of bits by all others
            let (low, high) = halves(&forth[t]);
            let mut pairs = [0.0f32; 4];
            for (j, to) in later.as_chunks::<2>().0.iter().enumerate() {
                let number = usize::from(self.numbers[j]);
                pairs[number] += low[j] * to[0] + high[j] * to[1];
                pairs[number ^ 3] += low[j] * to[1] + high[j] * to[0];
            }
            let p = pairs;
            more[2 * t] = log_odds(p[0] * b[0] + p[2] * b[1], p[1] * b[0] + p[3] * b[1]);
            more[2 * t + 1] = log_odds(p[0] * a[0] + p[1] * a[1], p[2] * a[0] + p[3] * a[1]);
            let [same, other] = self.steps([a, b]);
            let mut before = [0.0; STATES];
            let (low, high) = before.split_at_mut(PAIRS);
            for (j, to) in later.as_chunks::<2>().0.iter().enumerate() {
                low[j] = to[0] * same[j] + to[1] * other[j];
                high[j] = to[0] * other[j] + to[1] * same[j];
            }
            normalize(&mut before);
            later = before;
        }
        Pass { bytes, doubt, more }
    }
}

/// What the decoder of the convolutional code comes to.
struct Pass {
    /// The most likely bytes, still scrambled, and how many of their bits are to be expected
    /// wrong.
    bytes: Vec<u8>,
    doubt: f32,
    /// What the code says about each of its bits beyond what was known about it.
    more: Vec<f32>,
}

/// The states whose oldest bit is 0, and those whose is 1.
fn halves(states: &[f32; STATES]) -> (&[f32], &[f32]) {
    states.split_at(PAIRS)
}

#[cfg(test)]
mod tests {
    use super::super::code::{encode, fitting_length};
    use super::*;
    use crate::tests::Random;

    const SPEEDS: [Speed; 2] = [Speed::R300, Speed::R600];

    fn bytes(length: usize) -> Vec<u8> {
        let mut data: Vec<u8> = (0..length).map(|i| (i * 37 + 11) as u8).collect();
        data[length - 1] = 0;
        data
    }

    /// The symbols of a packet, each carrier with a phase of its own that drifts by `drift`
    /// turns per symbol, and with noise of the power `noise`.
    fn symbols(speed: Speed, data: &[u8], drift: f32, noise: f32) -> Vec<[Complex; CARRIERS]> {
        let mut rnd = Random(0x1234_5678_9ABC);
        let mut phases: [f32; CARRIERS] = std::array::from_fn(|k| 0.13 * k as f32);
        let mut symbol = |steps: [f32; CARRIERS]| {
            std::array::from_fn(|k| {
                phases[k] += steps[k] + drift;
                let mut z = Complex::turn(phases[k]);
                let by = (noise / 2.0).sqrt();
                z += Complex { re: by * rnd.gauss(), im: by * rnd.gauss() };
                z
            })
        };
        let mut out = vec![symbol([0.0; CARRIERS])];
        let per = per_symbol(speed);
        for bits in encode(speed, data.to_vec()).chunks(per * CARRIERS) {
            out.push(symbol(std::array::from_fn(|k| match bits[k * per..(k + 1) * per] {
                [false] | [false, false] => 0.0,
                [true] | [true, true] => 0.5,
                [false, _] => 0.25,
                _ => 0.75,
            })));
        }
        out
    }

    #[test]
    fn packets_of_every_length() {
        for speed in SPEEDS {
            for n in [1, 40, 170, 312, 500, 825] {
                let data = bytes(fitting_length(n).expect("length"));
                let symbols = symbols(speed, &data, 0.0, 0.02);
                let got =
                    decode(speed, data.len(), &symbols, 0.02, None, |d| (d == data).then_some(()));
                assert_eq!(got, Some(Decoded { data, corrected: 0 }), "{speed:?} {n}");
            }
        }
    }

    /// Noise nearly as strong as the signal (R300) or a quarter as strong (R600), and a
    /// frequency that is not quite right; the noise need not be known well.
    #[test]
    fn noise_and_drift() {
        for (speed, noise) in [(Speed::R300, 0.8), (Speed::R600, 0.25)] {
            for (drift, estimated) in [(0.0, 1.0), (0.003, 0.6), (-0.003, 1.5)] {
                let data = bytes(168);
                let symbols = symbols(speed, &data, drift, noise);
                let got = decode(speed, 168, &symbols, estimated * noise, None, |d| {
                    (d == data).then_some(())
                });
                let got = got.unwrap_or_else(|| panic!("{speed:?} {drift}"));
                assert_eq!(got.data, data);
                assert!(got.corrected > 20, "{speed:?} {drift}: {}", got.corrected);
            }
        }
    }

    /// What the frequency is off is found from all symbols of a packet, whatever its bits.
    #[test]
    fn the_frequency_of_a_packet() {
        for (speed, noise) in [(Speed::R300, 0.8), (Speed::R600, 0.25)] {
            for off in [0.0, 0.004, -0.011] {
                let symbols = symbols(speed, &bytes(168), off, noise);
                let straight = straightened(speed, &symbols);
                // by how much the symbols around the middle were turned back, one more than
                // the one before it
                let back = |t: usize| straight[t][0] * symbols[t][0].conj();
                let middle = symbols.len() / 2;
                let found = -(back(middle + 5) * back(middle - 5).conj()).turns() / 10.0;
                assert!((found - off).abs() < 0.001, "{speed:?} {off}: {found}");
            }
        }
    }

    /// What cannot be read, or is doubtful and not twice the same, is None.
    #[test]
    fn noise_alone_is_no_packet() {
        let nothing = |n: usize| symbols(Speed::R300, &bytes(n), 0.0, 1e4);
        let asked = std::cell::Cell::new(0);
        let another = |_: &[u8]| {
            asked.set(asked.get() + 1);
            Some(asked.get())
        };
        assert_eq!(decode(Speed::R300, 168, &nothing(168), 1e4, None, another), None);
        assert_eq!(asked.get(), PASSES);
        // what the other decoder has read before needs to come once only
        asked.set(0);
        let same = |_: &[u8]| {
            asked.set(asked.get() + 1);
            Some(0)
        };
        assert!(decode(Speed::R300, 168, &nothing(168), 1e4, Some(0), same).is_some());
        assert_eq!(asked.get(), 1);
        // not as many symbols as the length says, and none at all
        assert_eq!(decode(Speed::R300, 189, &nothing(168), 1.0, None, |_| Some(())), None);
        assert_eq!(decode(Speed::R300, 168, &[], 1.0, None, |_| Some(())), None);
        let silence = vec![[Complex::default(); CARRIERS]; 337];
        assert_eq!(decode(Speed::R300, 168, &silence, 0.0, None, |_| None::<()>), None);
    }
}
