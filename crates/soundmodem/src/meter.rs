//! The level of the recording: the highest amplitude, and whether the sound card clipped.

use std::collections::VecDeque;

/// An amplitude from here on is the end of the sound card's range.
const FULL_SCALE: f32 = 0.998;
/// So many samples at the end of the range are clipping, fewer a peak that just fits.
const CLIPPED_SAMPLES: u32 = 3;
/// The pieces the levels are kept in, per second.
const PIECES: u32 = 100;
/// How many pieces are kept: the longest frame at 300 baud and more.
const KEPT: usize = 30 * PIECES as usize;

/// The level of some time of the recording.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Level {
    /// The highest amplitude, 0..1.
    pub peak: f32,
    /// Samples at the end of the sound card's range.
    full: u32,
}

impl Level {
    pub fn push(&mut self, x: f32) {
        self.peak = self.peak.max(x.abs());
        self.full += u32::from(x.abs() >= FULL_SCALE);
    }

    /// The signal was too strong for the sound card.
    pub fn clipped(&self) -> bool {
        self.full >= CLIPPED_SAMPLES
    }

    /// The peak in dB below the end of the range: 0 at most, -99 for silence.
    pub fn db(&self) -> i8 {
        (20.0 * self.peak.max(1e-5).log10()).round().clamp(-99.0, 0.0) as i8
    }

    fn add(&mut self, other: &Level) {
        self.peak = self.peak.max(other.peak);
        self.full += other.full;
    }
}

/// Keeps the levels of the last seconds.
#[derive(Debug, Clone)]
pub struct Meter {
    /// Samples of a piece.
    size: u32,
    /// Samples of the piece being filled, the last of `pieces`.
    filled: u32,
    pieces: VecDeque<Level>,
}

impl Meter {
    /// For samples at `fs`.
    pub fn new(fs: u32) -> Meter {
        Meter { size: (fs / PIECES).max(1), filled: 0, pieces: VecDeque::from([Level::default()]) }
    }

    pub fn push(&mut self, x: f32) {
        if self.filled == self.size {
            self.filled = 0;
            if self.pieces.len() == KEPT {
                self.pieces.pop_front();
            }
            self.pieces.push_back(Level::default());
        }
        self.filled += 1;
        if let Some(l) = self.pieces.back_mut() {
            l.push(x);
        }
    }

    /// The level of the last `samples`.
    pub fn since(&self, samples: u64) -> Level {
        let n = (samples / u64::from(self.size)) as usize + 1;
        let mut level = Level::default();
        for l in self.pieces.iter().rev().take(n) {
            level.add(l);
        }
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_in_db() {
        let of = |x: f32| {
            let mut l = Level::default();
            l.push(-x);
            l.db()
        };
        assert_eq!([of(1.0), of(0.5), of(0.1), of(0.0)], [0, -6, -20, -99]);
    }

    #[test]
    fn a_meter_forgets_what_was_before() {
        let mut m = Meter::new(1000);
        (0..100).for_each(|_| m.push(1.0));
        (0..100).for_each(|_| m.push(0.1));
        assert_eq!(m.since(80).db(), -20);
        assert!(!m.since(80).clipped());
        assert_eq!(m.since(150).db(), 0);
        assert!(m.since(150).clipped());
        // one sample at the end of the range fits just so
        let mut m = Meter::new(1000);
        m.push(1.0);
        assert!(!m.since(1).clipped());
    }
}
