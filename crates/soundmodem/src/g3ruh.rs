//! 9600 baud FSK after G3RUH: the NRZI bits scrambled with the polynomial 1 + x^12 + x^17,
//! sent as two levels through a low pass straight to the modulator of the transceiver
//! (baseband). The receiver filters, takes the mean level away, decides each bit with the bit
//! clock and descrambles. IL2P goes without this scrambler and NRZI (it has a scrambler of its
//! own): the receiver hands it the bits as decided.

use crate::biterrors::Counter;
use crate::clock::BitClock;
use crate::decoders::{Decoders, Found};
use crate::filter::{Fir, lowpass, odd_taps};

/// The cutoff of the receive filter as a part of the baud rate, its length in bits.
const LOWPASS: f32 = 0.6;
const SPAN: f32 = 2.0;
/// The time constant of the mean level in bits.
const MEAN_BITS: f32 = 64.0;
/// Bits without a transition that a scrambled signal still has now and then.
const MAX_RUN: u32 = 24;

/// The scrambler of G3RUH, self-synchronizing: the receiver needs 17 bits to follow.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scrambler {
    reg: u32,
}

impl Scrambler {
    fn taps(&self) -> bool {
        (self.reg >> 11 ^ self.reg >> 16) & 1 == 1
    }

    pub(crate) fn scramble(&mut self, bit: bool) -> bool {
        let out = bit ^ self.taps();
        self.reg = self.reg << 1 | u32::from(out);
        out
    }

    pub(crate) fn descramble(&mut self, bit: bool) -> bool {
        let out = bit ^ self.taps();
        self.reg = self.reg << 1 | u32::from(bit);
        out
    }
}

#[derive(Debug, Clone)]
pub(crate) struct G3ruh {
    filter: Fir,
    mean: f32,
    alpha: f32,
    clock: BitClock,
    scrambler: Scrambler,
    decoders: Decoders,
    /// The errors of a test signal.
    pub(crate) errors: Counter,
}

impl G3ruh {
    /// `il2p_crc`: IL2P packets must carry the trailing CRC.
    pub(crate) fn new(baud: f32, fs: f32, il2p_crc: bool) -> G3ruh {
        let spb = fs / baud;
        G3ruh {
            filter: Fir::new(lowpass(LOWPASS * baud, fs, odd_taps(SPAN * spb))),
            mean: 0.0,
            alpha: 1.0 - (-1.0 / (MEAN_BITS * spb)).exp(),
            clock: BitClock::new(baud, fs, MAX_RUN),
            scrambler: Scrambler::default(),
            decoders: Decoders::new(il2p_crc),
            errors: Counter::default(),
        }
    }

    pub(crate) fn push(&mut self, x: f32, found: &mut Vec<Found>) {
        let y = self.filter.push(x);
        self.mean += self.alpha * (y - self.mean);
        let Some(level) = self.clock.push(y - self.mean) else { return };
        // IL2P has its own scrambler and goes without G3RUH's
        let line = self.scrambler.descramble(level);
        self.errors.push(line);
        self.decoders.push(level, line, found);
    }

    pub(crate) fn dcd(&self) -> bool {
        self.clock.dcd()
    }

    pub(crate) fn regularity(&self) -> f32 {
        self.clock.regularity()
    }

    pub(crate) fn reset(&mut self) {
        self.filter.reset();
        self.mean = 0.0;
        self.clock.reset();
        self.scrambler = Scrambler::default();
        self.decoders.reset();
        self.errors.interrupt();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descrambler_follows_the_scrambler_after_17_bits() {
        let bits: Vec<bool> = (0..500).map(|i| (i * 7 + i / 3) % 5 == 0).collect();
        let mut s = Scrambler::default();
        let line: Vec<bool> = bits.iter().map(|&b| s.scramble(b)).collect();
        // a receiver that starts in another state
        let mut d = Scrambler { reg: 0x1_5A5A };
        let back: Vec<bool> = line.iter().map(|&b| d.descramble(b)).collect();
        assert_eq!(back[17..], bits[17..]);
        // an inverted line gives inverted bits, which NRZI does not mind
        let mut d = Scrambler::default();
        let inv: Vec<bool> = line.iter().map(|&b| d.descramble(!b)).collect();
        assert!(inv[17..].iter().zip(&bits[17..]).all(|(a, b)| a != b));
    }
}
