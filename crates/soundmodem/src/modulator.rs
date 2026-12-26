//! The modulator: the frames of a transmission as samples.

use std::f64::consts::TAU;
use std::time::Duration;

use crate::filter::{Fir, lowpass, odd_taps};
use crate::g3ruh::Scrambler;
use crate::pattern::{G3RUH_PEAK, Pattern, PatternSamples};
use crate::{Fec, Mode, Tones};
use crate::{fx25, hdlc, il2p};

/// The transmit filter of G3RUH: cutoff as a part of the baud rate, length in bits.
const G3RUH_LOWPASS: f32 = 0.55;
const G3RUH_SPAN: f32 = 4.0;

/// Turns frames (AX.25 without FCS) into the samples of a transmission.
#[derive(Debug, Clone)]
pub struct Modulator {
    pub(crate) mode: Mode,
    pub(crate) fs: u32,
    pub(crate) level: f32,
    fec: Fec,
}

impl Modulator {
    /// For `mode` at the sample rate `fs` of the sound card, at full level, plain AX.25.
    pub fn new(mode: Mode, fs: u32) -> Modulator {
        Modulator { mode, fs, level: 1.0, fec: Fec::None }
    }

    /// Frames go with this forward error correction.
    pub fn set_fec(&mut self, fec: Fec) {
        self.fec = fec;
    }

    /// The peak level of the samples, 0..1.
    pub fn set_level(&mut self, level: f32) {
        self.level = level.clamp(0.0, 1.0);
    }

    pub fn sample_rate(&self) -> u32 {
        self.fs
    }

    /// A signal to adjust the transceiver by; None: the mode does not have it.
    pub fn pattern(&self, pattern: Pattern) -> Option<PatternSamples> {
        PatternSamples::new(self, pattern)
    }

    /// The samples of one transmission: flags for `tx_delay` (at least two; the receivers find
    /// the bit clock in them), the frames, flags for `tx_tail` (at least one). With IL2P
    /// alternating bits take the place of the flags.
    pub fn transmission(
        &self,
        frames: &[Vec<u8>],
        tx_delay: Duration,
        tx_tail: Duration,
    ) -> Vec<f32> {
        let baud = f64::from(self.mode.baud());
        let bytes = |d: Duration| (d.as_secs_f64() * baud / 8.0).ceil() as usize;
        let (lead, tail) = (bytes(tx_delay).max(2), bytes(tx_tail).max(1));
        let (line, scramble) = match self.fec {
            Fec::None => (Self::nrzi(&hdlc::encode(frames, lead, tail)), true),
            Fec::Fx25 => {
                let mut bits = hdlc::encode(&[], lead, 0);
                for f in frames {
                    // too long for FX.25: as AX.25, a flag before and after it
                    bits.extend(
                        fx25::encode(f)
                            .unwrap_or_else(|| hdlc::encode(std::slice::from_ref(f), 1, 0)),
                    );
                }
                bits.extend(hdlc::encode(&[], tail, 0));
                (Self::nrzi(&bits), true)
            }
            Fec::Il2p | Fec::Il2pCrc => {
                let crc = self.fec == Fec::Il2pCrc;
                let mut bytes = vec![0x55; lead];
                // IL2P takes up to 1023 bytes of payload; Paxon's frames are shorter
                bytes.extend(frames.iter().filter_map(|f| il2p::encode(f, crc)).flatten());
                bytes.extend(std::iter::repeat_n(0x55, tail));
                let bits = bytes.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1));
                (bits.collect(), false)
            }
        };
        match self.mode.tones() {
            Some(t) => self.afsk(&line, t),
            None => self.g3ruh(&line, scramble),
        }
    }

    /// NRZI for AX.25 and FX.25.
    fn nrzi(bits: &[bool]) -> Vec<bool> {
        hdlc::nrzi_encode(bits, &mut false)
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

    /// The transmit filter of G3RUH.
    pub(crate) fn g3ruh_filter(&self) -> Fir {
        let (fs, baud) = (self.fs as f32, self.mode.baud() as f32);
        Fir::new(lowpass(G3RUH_LOWPASS * baud, fs, odd_taps(G3RUH_SPAN * fs / baud)))
    }

    /// G3RUH: the line scrambled (not for IL2P, which has its own), two levels through a low
    /// pass.
    fn g3ruh(&self, line: &[bool], scramble: bool) -> Vec<f32> {
        let mut s = Scrambler::default();
        let levels: Vec<f32> = line
            .iter()
            .map(|&b| if scramble { s.scramble(b) } else { b })
            .map(|b| if b { 1.0 } else { -1.0 })
            .collect();
        let mut fir = self.g3ruh_filter();
        let delay = fir.delay();
        let n = self.samples(levels.len());
        // the filter's delay: the first outputs are dropped, the last level is held for them
        (0..n + delay)
            .map(|i| fir.push(levels[self.bit_at(i.min(n - 1), levels.len())]))
            .skip(delay)
            .map(|x| self.level * x / G3RUH_PEAK)
            .collect()
    }
}
