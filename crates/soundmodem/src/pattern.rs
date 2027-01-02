//! Signals to adjust a transceiver by, without frames and without an end: a tone, bits that
//! alternate, and for 9600 baud the scrambled signal of a test of the bit errors, which the
//! receiver counts (`crate::biterrors`).

use crate::filter::Fir;
use crate::g3ruh::Scrambler;
use crate::modulator::TwoTones;
use crate::{Modulator, rpr};

/// What [`Modulator::pattern`] sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// The mark tone (AFSK).
    Mark,
    /// The space tone (AFSK).
    Space,
    /// Mark and space bit by bit; G3RUH: without the scrambler, a tone of half the baud rate;
    /// Robust Packet: all carriers with data that say nothing, as loud as with packets.
    Alternating,
    /// G3RUH: ones through the scrambler, a sequence of 131071 bits. An error on the way shows
    /// as zeros at the receiver, whatever the polarity.
    Ones,
}

#[derive(Debug, Clone)]
enum Line {
    Afsk(TwoTones),
    /// Two levels through the transmit filter.
    G3ruh(Fir),
    /// Samples that begin again at their end, and the next one of them.
    Rpr(Vec<f32>, usize),
}

/// The samples of a pattern, block after block without a break.
#[derive(Debug, Clone)]
pub struct PatternSamples {
    pattern: Pattern,
    line: Line,
    scrambler: Scrambler,
    /// The bit being sent, and how far it is (0..1).
    bit: bool,
    at: f64,
    /// Bits per sample.
    step: f64,
    level: f32,
}

impl PatternSamples {
    /// None: the mode does not have the pattern.
    pub(crate) fn new(m: &Modulator, pattern: Pattern) -> Option<PatternSamples> {
        let line = match (m.mode.tones(), pattern) {
            (Some(tones), Pattern::Mark | Pattern::Space | Pattern::Alternating) => {
                Line::Afsk(TwoTones::new(m, tones))
            }
            (None, Pattern::Alternating) if m.mode.robust().is_some() => {
                Line::Rpr(rpr::steady(m.fs), 0)
            }
            (None, _) if m.mode.robust().is_some() => return None,
            (None, Pattern::Alternating | Pattern::Ones) => Line::G3ruh(m.g3ruh_filter()),
            _ => return None,
        };
        let mut p = PatternSamples {
            pattern,
            line,
            scrambler: Scrambler::default(),
            bit: false,
            at: 0.0,
            step: f64::from(m.mode.baud()) / f64::from(m.fs),
            level: m.level,
        };
        p.next_bit();
        Some(p)
    }

    fn next_bit(&mut self) {
        self.bit = match self.pattern {
            Pattern::Mark => true,
            Pattern::Space => false,
            Pattern::Alternating => !self.bit,
            Pattern::Ones => self.scrambler.scramble(true),
        };
    }

    /// Another level, as [`Modulator::set_level`], in the signal that goes on.
    pub fn set_level(&mut self, level: f32) {
        self.level = level.clamp(0.0, 1.0);
    }

    /// The next `n` samples.
    pub fn take(&mut self, n: usize) -> Vec<f32> {
        (0..n).map(|_| self.sample()).collect()
    }

    fn sample(&mut self) -> f32 {
        let x = match &mut self.line {
            Line::Afsk(tones) => tones.next(self.bit),
            Line::G3ruh(fir) => fir.push(if self.bit { 1.0 } else { -1.0 }) / G3RUH_PEAK,
            Line::Rpr(samples, at) => {
                let x = samples.get(*at).copied().unwrap_or_default();
                *at = (*at + 1) % samples.len().max(1);
                x
            }
        };
        self.at += self.step;
        if self.at >= 1.0 {
            self.at -= 1.0;
            self.next_bit();
        }
        self.level * x
    }
}

/// How far the transmit filter of G3RUH goes beyond the levels.
pub(crate) const G3RUH_PEAK: f32 = 1.1;

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;
    use std::time::Duration;

    use super::*;
    use crate::{Demodulator, Mode};

    /// The strength of `f` Hz in the samples: 1 for a full tone.
    fn strength(samples: &[f32], f: f64, fs: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &x) in samples.iter().enumerate() {
            let a = TAU * f * i as f64 / fs;
            re += f64::from(x) * a.cos();
            im += f64::from(x) * a.sin();
        }
        2.0 * (re * re + im * im).sqrt() / samples.len() as f64
    }

    #[test]
    fn tones() {
        for (mode, pattern, f) in [
            (Mode::Afsk1200, Pattern::Mark, 1200.0),
            (Mode::Afsk1200, Pattern::Space, 2200.0),
            (Mode::G3ruh9600, Pattern::Alternating, 4800.0),
        ] {
            let mut m = Modulator::new(mode, 48000);
            m.set_level(0.5);
            let mut p = m.pattern(pattern).unwrap();
            // in blocks as in one
            let samples: Vec<f32> = [p.take(1111), p.take(8489)].concat();
            let s = strength(&samples, f, 48000.0);
            assert!((0.3..=0.55).contains(&s), "{mode:?} {pattern:?}: {s}");
            assert!(samples.iter().all(|x| x.abs() <= 0.51), "{mode:?} {pattern:?}");
        }
    }

    /// The louder tone keeps the level, the other one goes down.
    #[test]
    fn emphasis_makes_one_tone_quieter() {
        let of = |db: f32, pattern, f| {
            let mut m = Modulator::new(Mode::Afsk1200, 48000);
            m.set_level(0.8);
            m.set_emphasis(db);
            strength(&m.pattern(pattern).unwrap().take(9600), f, 48000.0)
        };
        for (db, mark, space) in [(0.0, 0.8, 0.8), (6.0, 0.401, 0.8), (-12.0, 0.8, 0.201)] {
            let got = (of(db, Pattern::Mark, 1200.0), of(db, Pattern::Space, 2200.0));
            assert!((got.0 - mark).abs() < 0.01 && (got.1 - space).abs() < 0.01, "{db}: {got:?}");
        }
    }

    /// Frames arrive with every emphasis, never louder than the level; the other modes do not
    /// have it.
    #[test]
    fn frames_with_emphasis() {
        let frame: Vec<u8> = (0..60).collect();
        let send = |mode, db: f32| {
            let mut m = Modulator::new(mode, 48000);
            m.set_level(0.5);
            m.set_emphasis(db);
            let (delay, tail) = (Duration::from_millis(200), Duration::from_millis(30));
            m.transmission(std::slice::from_ref(&frame), delay, tail)
        };
        for db in [-12.0, -6.0, 3.0, 6.0, 12.0] {
            let samples = send(Mode::Afsk1200, db);
            assert!(samples.iter().all(|x| x.abs() <= 0.5), "{db}");
            let mut heard = Vec::new();
            Demodulator::new(Mode::Afsk1200, 48000).process(&samples, |f| heard.push(f));
            assert_eq!(heard, std::slice::from_ref(&frame), "{db}");
        }
        assert!(send(Mode::G3ruh9600, 6.0) == send(Mode::G3ruh9600, 0.0));
    }

    #[test]
    fn patterns_of_the_modes() {
        for mode in [Mode::Rpr300, Mode::Rpr600] {
            let has = |p| Modulator::new(mode, 48000).pattern(p).is_some();
            assert!(has(Pattern::Alternating) && !has(Pattern::Ones) && !has(Pattern::Mark));
        }
        let has = |mode, p| Modulator::new(mode, 48000).pattern(p).is_some();
        assert!(has(Mode::Afsk1200, Pattern::Alternating) && !has(Mode::Afsk1200, Pattern::Ones));
        assert!(has(Mode::G3ruh9600, Pattern::Ones));
        assert!(!has(Mode::G3ruh9600, Pattern::Mark) && !has(Mode::G3ruh9600, Pattern::Space));
    }

    /// The bits alternate in the rhythm of the baud rate: the receiver's DCD comes on.
    #[test]
    fn alternating_bits_are_a_signal() {
        for mode in [Mode::Afsk1200, Mode::G3ruh9600] {
            let samples =
                Modulator::new(mode, 48000).pattern(Pattern::Alternating).unwrap().take(48000);
            let mut d = Demodulator::new(mode, 48000);
            d.process(&samples, |_| panic!("no frame"));
            assert!(d.dcd(), "{mode:?}");
            assert_eq!(d.bit_errors(), None);
        }
    }
}
