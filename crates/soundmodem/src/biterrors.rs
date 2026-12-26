//! The bit errors of a test signal of 9600 baud ([`crate::Pattern::Ones`]): behind the
//! descrambler its bits are all alike, a bit that arrived wrong turns three of them. Such a
//! signal is known by that; frames and the flags between them never look like it (HDLC has a
//! transition after six bits at the latest), and neither does noise.

use std::collections::VecDeque;

/// Bits looked at together.
const WINDOW: u32 = 2000;
/// The most bits of a window that may differ from the others, as a part of them: flags have
/// an eighth, noise half.
const MOST: u32 = WINDOW / 10;
/// The windows of [`BitErrors::last_bits`]: about a second.
const LAST: usize = 5;
/// Bits that differ behind the descrambler for each wrong one before it.
const TURNED: u32 = 3;

/// The bit errors of a test signal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BitErrors {
    /// The bits since the test signal came, and how many of them were wrong.
    pub bits: u32,
    pub errors: u32,
    /// Those of about the last second.
    pub last_bits: u32,
    pub last_errors: u32,
}

/// Counts them; the signal may begin and end within a window, so one counts only between two
/// others of the signal.
#[derive(Debug, Clone, Default)]
pub(crate) struct Counter {
    /// The bits of this window so far, and the ones among them.
    n: u32,
    ones: u32,
    /// The window before this one was of a test signal.
    there: bool,
    /// The bits that differed in that window, unless it was the first.
    waiting: Option<u32>,
    windows: u32,
    turned: u32,
    last: VecDeque<u32>,
}

impl Counter {
    /// A bit behind the descrambler.
    pub(crate) fn push(&mut self, bit: bool) {
        self.n += 1;
        self.ones += u32::from(bit);
        if self.n < WINDOW {
            return;
        }
        let differ = self.ones.min(WINDOW - self.ones);
        (self.n, self.ones) = (0, 0);
        if differ > MOST {
            (self.there, self.waiting) = (false, None);
            return;
        }
        if !self.there {
            // another test: the figures of the last one go
            self.there = true;
            (self.windows, self.turned) = (0, 0);
            self.last.clear();
            return;
        }
        if let Some(turned) = self.waiting.replace(differ) {
            self.windows = self.windows.saturating_add(1);
            self.turned = self.turned.saturating_add(turned);
            self.last.push_back(turned);
            if self.last.len() > LAST {
                self.last.pop_front();
            }
        }
    }

    /// The figures of the test signal that is or was last on the channel.
    pub(crate) fn errors(&self) -> Option<BitErrors> {
        let wrong = |turned: u32| turned.div_ceil(TURNED);
        (self.windows > 0).then(|| BitErrors {
            bits: self.windows.saturating_mul(WINDOW),
            errors: wrong(self.turned),
            last_bits: self.last.len() as u32 * WINDOW,
            last_errors: wrong(self.last.iter().sum()),
        })
    }

    /// The receiver starts afresh; the figures stay.
    pub(crate) fn interrupt(&mut self) {
        (self.n, self.ones, self.there, self.waiting) = (0, 0, false, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Demodulator, Mode, Modulator, Pattern};

    fn signal(seconds: usize) -> Vec<f32> {
        let m = Modulator::new(Mode::G3ruh9600, 48000);
        m.pattern(Pattern::Ones).unwrap().take(48000 * seconds)
    }

    fn heard(samples: &[f32]) -> Option<BitErrors> {
        let mut d = Demodulator::new(Mode::G3ruh9600, 48000);
        d.process(samples, |_| panic!("no frame"));
        d.bit_errors()
    }

    #[test]
    fn a_clean_signal_has_none() {
        let samples = signal(3);
        let e = heard(&samples).unwrap();
        assert!((20_000..29_000).contains(&e.bits), "{e:?}");
        assert_eq!((e.errors, e.last_bits, e.last_errors), (0, 10_000, 0));
        // the other polarity
        let turned: Vec<f32> = samples.iter().map(|x| -x).collect();
        assert_eq!(heard(&turned).unwrap().errors, 0);
    }

    #[test]
    fn wrong_bits_are_counted() {
        let mut samples = signal(5);
        // 40 bits of 5 samples each the other way round, one every 50 ms, from 1 s on
        for i in 0..40 {
            let at = 48000 + i * 2400;
            samples[at..at + 5].iter_mut().for_each(|x| *x = -*x);
        }
        let e = heard(&samples).unwrap();
        assert!((35..=45).contains(&e.errors), "{e:?}");
        // the last of them were two seconds before the end
        assert_eq!(e.last_errors, 0);
    }

    /// Frames, flags and noise are no test signal.
    #[test]
    fn what_is_no_test() {
        let m = Modulator::new(Mode::G3ruh9600, 48000);
        let second = std::time::Duration::from_secs(1);
        let frames: Vec<Vec<u8>> = [0x00u8, 0xFF, 0x55].map(|b| vec![b; 300]).to_vec();
        let samples = m.transmission(&frames, second, second);
        let mut d = Demodulator::new(Mode::G3ruh9600, 48000);
        d.process(&samples, |_| {});
        assert_eq!(d.bit_errors(), None);
        let mut x = 1u32;
        let noise: Vec<f32> = (0..96000)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 16) as f32 / 65536.0 - 0.5
            })
            .collect();
        assert_eq!(heard(&noise), None);
    }

    /// The figures stay once the signal has gone, and go with the next.
    #[test]
    fn two_tests() {
        let mut c = Counter::default();
        let bits = |c: &mut Counter, windows: u32, differ: u32| {
            for _ in 0..windows {
                (0..WINDOW).for_each(|i| c.push(i >= differ));
            }
        };
        bits(&mut c, 2, 0);
        assert_eq!(c.errors(), None);
        bits(&mut c, 2, 30);
        // (the first window and the one still waiting are left out)
        bits(&mut c, 1, 0);
        assert_eq!(c.errors().map(|e| e.bits), Some(6000));
        assert_eq!(c.errors().map(|e| e.errors), Some(20));
        bits(&mut c, 3, 1000);
        assert_eq!(c.errors().map(|e| e.errors), Some(20));
        c.interrupt();
        assert_eq!(c.errors().map(|e| e.errors), Some(20));
        bits(&mut c, 3, 0);
        assert_eq!(c.errors().map(|e| (e.bits, e.errors)), Some((2000, 0)));
    }
}
