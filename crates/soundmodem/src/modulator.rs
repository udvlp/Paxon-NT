//! The modulator: the frames of a transmission as samples.

use std::f64::consts::TAU;
use std::time::Duration;

use crate::filter::{Fir, lowpass, odd_taps};
use crate::g3ruh::Scrambler;
use crate::hdlc;
use crate::{Mode, Tones};

/// The transmit filter of G3RUH: cutoff as a part of the baud rate, length in bits.
const G3RUH_LOWPASS: f32 = 0.55;
const G3RUH_SPAN: f32 = 4.0;

/// Turns frames (AX.25 without FCS) into the samples of a transmission.
#[derive(Debug, Clone)]
pub struct Modulator {
    mode: Mode,
    fs: u32,
    level: f32,
}

impl Modulator {
    /// For `mode` at the sample rate `fs` of the sound card, at full level.
    pub fn new(mode: Mode, fs: u32) -> Modulator {
        Modulator { mode, fs, level: 1.0 }
    }

    /// The peak level of the samples, 0..1.
    pub fn set_level(&mut self, level: f32) {
        self.level = level.clamp(0.0, 1.0);
    }

    pub fn sample_rate(&self) -> u32 {
        self.fs
    }

    /// The samples of one transmission: flags for `tx_delay` (at least two; the receivers find
    /// the bit clock in them), the frames, flags for `tx_tail` (at least one).
    pub fn transmission(
        &self,
        frames: &[Vec<u8>],
        tx_delay: Duration,
        tx_tail: Duration,
    ) -> Vec<f32> {
        let baud = f64::from(self.mode.baud());
        let flags = |d: Duration| (d.as_secs_f64() * baud / 8.0).ceil() as usize;
        let bits = hdlc::encode(frames, flags(tx_delay).max(2), flags(tx_tail).max(1));
        let mut level = false;
        let line = hdlc::nrzi_encode(&bits, &mut level);
        match self.mode.tones() {
            Some(t) => self.afsk(&line, t),
            None => self.g3ruh(&line),
        }
    }

    /// The bit sent at sample `i` of `n` bits.
    fn bit_at(&self, i: usize, n: usize) -> usize {
        ((i as f64 * f64::from(self.mode.baud()) / f64::from(self.fs)) as usize).min(n - 1)
    }

    fn samples(&self, bits: usize) -> usize {
        (bits as f64 * f64::from(self.fs) / f64::from(self.mode.baud())).ceil() as usize
    }

    /// Phase-continuous AFSK: mark for the upper level.
    fn afsk(&self, line: &[bool], tones: Tones) -> Vec<f32> {
        let fs = f64::from(self.fs);
        let mut phase = 0.0f64;
        (0..self.samples(line.len()))
            .map(|i| {
                let f = if line[self.bit_at(i, line.len())] { tones.mark } else { tones.space };
                let x = self.level * (TAU * phase).sin() as f32;
                phase = (phase + f64::from(f) / fs).fract();
                x
            })
            .collect()
    }

    /// G3RUH: the line scrambled, two levels through a low pass.
    fn g3ruh(&self, line: &[bool]) -> Vec<f32> {
        let mut s = Scrambler::default();
        let levels: Vec<f32> =
            line.iter().map(|&b| if s.scramble(b) { 1.0 } else { -1.0 }).collect();
        let fs = self.fs as f32;
        let baud = self.mode.baud() as f32;
        let mut fir = Fir::new(lowpass(G3RUH_LOWPASS * baud, fs, odd_taps(G3RUH_SPAN * fs / baud)));
        let delay = fir.delay();
        let n = self.samples(levels.len());
        // the filter's delay: the first outputs are dropped, the last level is held for them
        (0..n + delay)
            .map(|i| fir.push(levels[self.bit_at(i.min(n - 1), levels.len())]))
            .skip(delay)
            .map(|x| self.level * x / 1.1)
            .collect()
    }
}
