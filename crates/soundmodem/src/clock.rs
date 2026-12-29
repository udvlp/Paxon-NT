//! The bit clock: a digital PLL that takes the transitions of a soft decision (its zero
//! crossings) and decides each bit in its middle, and the DCD that tells whether the
//! transitions keep the rhythm of the baud rate.

/// How far the clock moves towards a transition while it seeks a signal, and while it is
/// locked (DCD), as a part of the phase error.
const GAIN_SEEK: f32 = 0.35;
const GAIN_LOCKED: f32 = 0.12;
/// How far the clock's rate moves towards the transitions (the integral part of the PLL,
/// for a sender whose baud rate is a little off), and how far it may move at most.
const RATE_GAIN: f32 = 0.01;
const RATE_RANGE: f32 = 0.04;

/// A transition this close to where it belongs (in bits) counts for the DCD, one farther than
/// [`DCD_BAD`] against it.
const DCD_GOOD: f32 = 0.16;
const DCD_BAD: f32 = 0.28;
/// The DCD score: what a good and a bad transition and a bit too long without a transition
/// add; the score at which the DCD goes on and off, its highest value.
const SCORE_GOOD: i32 = 2;
const SCORE_BAD: i32 = -3;
const SCORE_NO_TRANSITION: i32 = -2;
const DCD_ON: i32 = 32;
const DCD_OFF: i32 = 12;
const SCORE_MAX: i32 = 64;

/// The mean distance of the transitions from where they belong (in bits) that noise gives,
/// and over how many transitions the mean of a signal goes.
const NOISE_JITTER: f32 = 0.25;
const JITTER_TRANSITIONS: f32 = 96.0;

#[derive(Debug, Clone)]
pub(crate) struct BitClock {
    /// Phase advance per sample: baud rate / sample rate, as set and as followed.
    nominal: f32,
    step: f32,
    /// Phase in bits, 0..1: transitions belong at 0.5, a bit is decided when it passes 1.
    phase: f32,
    /// The last soft value.
    last: f32,
    /// Bits since the last transition.
    run: u32,
    /// More bits than this without a transition do not come from a signal.
    max_run: u32,
    score: i32,
    dcd: bool,
    /// The mean distance of the last transitions from where they belong, in bits, and over how
    /// many it goes: a new signal starts it anew.
    jitter: f32,
    counted: f32,
}

impl BitClock {
    /// For `baud` at the sample rate `fs`; `max_run` bits at most come without a transition
    /// (6 for HDLC with NRZI, more where a scrambler is on top).
    pub(crate) fn new(baud: f32, fs: f32, max_run: u32) -> BitClock {
        BitClock {
            nominal: baud / fs,
            step: baud / fs,
            phase: 0.0,
            last: 0.0,
            run: 0,
            max_run,
            score: 0,
            dcd: false,
            jitter: NOISE_JITTER,
            counted: 0.0,
        }
    }

    /// The next sample of the soft decision (> 0: mark, or the upper level); the level of a
    /// bit when one is decided.
    pub(crate) fn push(&mut self, soft: f32) -> Option<bool> {
        let before = self.phase;
        self.phase += self.step;
        if (soft > 0.0) != (self.last > 0.0) {
            // where between the last sample and this one the soft value crossed zero
            let f = if self.last == soft { 0.5 } else { self.last / (self.last - soft) };
            let at = before + f.clamp(0.0, 1.0) * self.step;
            let error = (at - 0.5).clamp(-0.5, 0.5);
            self.transition(error);
            let gain = if self.dcd { GAIN_LOCKED } else { GAIN_SEEK };
            self.phase = (self.phase - gain * error).max(0.0);
            if self.dcd {
                let range = RATE_RANGE * self.nominal;
                self.step = (self.step - RATE_GAIN * error * self.nominal)
                    .clamp(self.nominal - range, self.nominal + range);
            }
        }
        self.last = soft;
        if self.phase < 1.0 {
            return None;
        }
        self.phase -= 1.0;
        self.run = self.run.saturating_add(1);
        if self.run > self.max_run {
            self.add(SCORE_NO_TRANSITION);
        }
        Some(soft > 0.0)
    }

    fn transition(&mut self, error: f32) {
        self.run = 0;
        let e = error.abs();
        self.counted = (self.counted + 1.0).min(JITTER_TRANSITIONS);
        self.jitter += (e - self.jitter) / self.counted;
        if e < DCD_GOOD {
            self.add(SCORE_GOOD);
        } else if e > DCD_BAD {
            self.add(SCORE_BAD);
        }
    }

    fn add(&mut self, n: i32) {
        self.score = (self.score + n).clamp(0, SCORE_MAX);
        if self.score >= DCD_ON {
            if !self.dcd {
                self.counted = 0.0;
            }
            self.dcd = true;
        } else if self.score < DCD_OFF && self.dcd {
            // the next signal comes from another sender with a clock of its own
            self.dcd = false;
            self.step = self.nominal;
        }
    }

    /// The transitions come in the rhythm of the baud rate: a signal is on the channel.
    pub(crate) fn dcd(&self) -> bool {
        self.dcd
    }

    /// How well the transitions of the last bits kept the rhythm: 1 all of them where they
    /// belong, 0 as noise.
    pub(crate) fn regularity(&self) -> f32 {
        (1.0 - self.jitter / NOISE_JITTER).clamp(0.0, 1.0)
    }

    pub(crate) fn reset(&mut self) {
        (self.jitter, self.counted) = (NOISE_JITTER, 0.0);
        self.step = self.nominal;
        self.phase = 0.0;
        self.last = 0.0;
        self.run = 0;
        self.score = 0;
        self.dcd = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square wave of alternating bits, `spb` samples per bit, starting at `offset` samples.
    fn alternating(spb: f32, n: usize, offset: f32) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let bit = ((i as f32 + offset) / spb).floor() as i64;
                if bit % 2 == 0 { 1.0 } else { -1.0 }
            })
            .collect()
    }

    /// Digital silence has no transition for days: the count of bits without one stops.
    #[test]
    fn silence_without_end() {
        let mut c = BitClock::new(1200.0, 12000.0, 6);
        c.run = u32::MAX - 1;
        assert_eq!((0..40).filter_map(|_| c.push(0.0)).count(), 4);
        assert!(!c.dcd());
    }

    #[test]
    fn locks_onto_alternating_bits_and_decides_them_in_the_middle() {
        for offset in [0.0, 3.3, 7.9, 12.5] {
            let mut c = BitClock::new(1200.0, 12000.0, 6);
            let bits: Vec<bool> =
                alternating(10.0, 2000, offset).into_iter().filter_map(|s| c.push(s)).collect();
            assert!(c.dcd(), "offset {offset}");
            // after locking each bit is the opposite of the one before
            assert!(bits[40..].windows(2).all(|w| w[0] != w[1]), "offset {offset}");
            assert!((bits.len() as i32 - 200).abs() <= 1);
        }
    }

    #[test]
    fn follows_a_baud_rate_somewhat_off() {
        let mut c = BitClock::new(1200.0, 12000.0, 6);
        // 1% faster than expected
        let bits: Vec<bool> =
            alternating(9.9, 20000, 0.0).into_iter().filter_map(|s| c.push(s)).collect();
        assert!(c.dcd());
        assert!(bits[100..].windows(2).all(|w| w[0] != w[1]));
    }

    #[test]
    fn noise_gives_no_dcd() {
        let mut c = BitClock::new(1200.0, 12000.0, 6);
        let mut x: u32 = 12345;
        let mut on = 0;
        for _ in 0..120_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            c.push(if x & 0x100 != 0 { 1.0 } else { -1.0 });
            on += usize::from(c.dcd());
        }
        assert!(on < 1200, "{on}");
    }
}
