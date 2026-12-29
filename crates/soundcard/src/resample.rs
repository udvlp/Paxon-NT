//! From the sample rate of a sound card to that of a modem and back.

use std::f64::consts::PI;

/// So many samples of what comes in make one that goes out.
const LENGTH: usize = 32;
/// The shape of the window (Kaiser): what lies beyond the edge is about 80 dB down.
const SHAPE: f64 = 7.9;
/// Up to so many Hz a signal goes through unchanged, if both rates have room for it.
const BAND: f64 = 6000.0;
/// The lowest rate that has room for it, samples per second.
pub const MIN_RATE: u32 = 16000;

/// Takes samples at one rate and gives them at another. Only the band of a modem's signal goes
/// through unchanged.
pub struct Resampler {
    /// A filter for each place between two samples of what comes in.
    filters: Vec<[f32; LENGTH]>,
    /// The way from one sample out to the next, in the parts `filters` divides a sample in.
    step: usize,
    /// The next sample out: its place in `held`, and between two samples.
    place: usize,
    part: usize,
    held: Vec<f32>,
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        let (from, to) = (from.max(1), to.max(1));
        let common = greatest_divisor(from, to);
        let parts = (to / common) as usize;
        let filters = if from == to { vec![] } else { filters(from, to, parts) };
        Resampler {
            filters,
            step: (from / common) as usize,
            place: 0,
            part: 0,
            held: vec![0.0; LENGTH / 2 - 1],
        }
    }

    pub fn push(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        if self.filters.is_empty() {
            out.extend_from_slice(samples);
            return;
        }
        self.held.extend_from_slice(samples);
        while let Some(held) = self.held.get(self.place..self.place + LENGTH) {
            let filter = &self.filters[self.part];
            out.push(held.iter().zip(filter).map(|(x, f)| x * f).sum());
            self.part += self.step;
            self.place += self.part / self.filters.len();
            self.part %= self.filters.len();
        }
        let done = self.place.min(self.held.len());
        self.held.drain(..done);
        self.place -= done;
    }

    /// `samples` as a whole, with its end.
    pub fn whole(from: u32, to: u32, samples: &[f32]) -> Vec<f32> {
        let mut r = Resampler::new(from, to);
        let mut out = Vec::new();
        r.push(samples, &mut out);
        if !r.filters.is_empty() {
            r.push(&[0.0; LENGTH], &mut out);
        }
        out
    }
}

fn greatest_divisor(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { greatest_divisor(b, a % b) }
}

fn filters(from: u32, to: u32, parts: usize) -> Vec<[f32; LENGTH]> {
    // half way between the signal and the first of its images
    let lower = f64::from(from.min(to));
    let edge = (lower / 2.0).max(BAND) / f64::from(from);
    let half = LENGTH as f64 / 2.0;
    let filter = |part: usize| {
        let mut filter = [0.0; LENGTH];
        for (i, f) in filter.iter_mut().enumerate() {
            let t = i as f64 + 1.0 - half - part as f64 / parts as f64;
            let x = 2.0 * PI * edge * t;
            let sinc = if x == 0.0 { 1.0 } else { x.sin() / x };
            let window = bessel(SHAPE * (1.0 - (t / half).powi(2)).max(0.0).sqrt());
            *f = sinc * window;
        }
        let sum: f64 = filter.iter().sum();
        filter.map(|f| (f / sum) as f32)
    };
    (0..parts).map(filter).collect()
}

/// The modified Bessel function of order 0.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * f64::from(k))).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frequency: f64) -> Vec<f32> {
        let step = 2.0 * PI * frequency / f64::from(rate);
        (0..rate).map(|i| (step * f64::from(i)).sin() as f32).collect()
    }

    /// The band of the signal comes through as it is, in blocks of any length.
    #[test]
    fn tones_keep_their_shape() {
        for (from, to) in [(44100, 48000), (48000, 44100), (96000, 48000), (16000, 48000)] {
            for frequency in [300.0, 3000.0, 5700.0] {
                let mut r = Resampler::new(from, to);
                let mut out = Vec::new();
                for block in tone(from, frequency).chunks(441) {
                    r.push(block, &mut out);
                }
                let wanted = tone(to, frequency);
                assert!(out.len() + 100 > wanted.len(), "{from} {to}: {}", out.len());
                let middle = 1000..out.len() - 100;
                let error: f32 = middle.clone().map(|i| (out[i] - wanted[i]).powi(2)).sum::<f32>();
                let db = 10.0 * (error / middle.len() as f32 * 2.0).log10();
                assert!(db < -60.0, "{from} to {to}, {frequency} Hz: {db:.0} dB");
            }
        }
    }

    #[test]
    fn the_same_rate_changes_nothing() {
        let x = tone(48000, 1000.0);
        assert_eq!(Resampler::whole(48000, 48000, &x), x);
        assert!(Resampler::whole(48000, 44100, &x).len() >= 44100);
    }
}
