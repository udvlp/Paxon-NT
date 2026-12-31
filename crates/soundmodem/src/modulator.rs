//! The modulator: the frames of a transmission as samples.

use std::f64::consts::TAU;
use std::time::Duration;

use crate::filter::{Fir, lowpass, odd_taps};
use crate::g3ruh::Scrambler;
use crate::pattern::{G3RUH_PEAK, Pattern, PatternSamples};
use crate::{Fec, Heard, Mode, Tones};
use crate::{fx25, hdlc, il2p, rpr};

/// The transmit filter of G3RUH: cutoff as a part of the baud rate, length in bits.
const G3RUH_LOWPASS: f32 = 0.55;
const G3RUH_SPAN: f32 = 4.0;
/// Where the tones of AFSK are not alike: the level goes from one to the other in this part of
/// a bit (a step would click).
const FADE: f32 = 0.15;

/// Turns frames (AX.25 without FCS) into the samples of a transmission.
#[derive(Debug, Clone)]
pub struct Modulator {
    pub(crate) mode: Mode,
    pub(crate) fs: u32,
    pub(crate) level: f32,
    /// dB by which 2200 Hz are louder than 1200 Hz.
    emphasis: f32,
    fec: Fec,
    /// The speeds of the connections with Robust Packet.
    links: rpr::Links,
}

/// The oscillator of AFSK, without jumps of the phase, each tone with a level of its own.
#[derive(Debug, Clone)]
pub(crate) struct TwoTones {
    tones: Tones,
    /// The levels of mark and space, the louder one at 1.
    levels: (f32, f32),
    /// The level of the last sample.
    level: Option<f32>,
    /// How far the level goes per sample at most.
    fade: f32,
    phase: f64,
    fs: f64,
}

impl TwoTones {
    pub(crate) fn new(m: &Modulator, tones: Tones) -> TwoTones {
        let db = m.emphasis;
        let quiet = 10.0f32.powf(-db.abs() / 20.0);
        TwoTones {
            tones,
            levels: if db > 0.0 { (quiet, 1.0) } else { (1.0, quiet) },
            level: None,
            fade: (1.0 - quiet) * m.mode.baud() as f32 / (FADE * m.fs as f32),
            phase: 0.0,
            fs: f64::from(m.fs),
        }
    }

    /// The next sample, -1..1, of the mark or the space tone.
    pub(crate) fn next(&mut self, mark: bool) -> f32 {
        let (f, to) = match mark {
            true => (self.tones.mark, self.levels.0),
            false => (self.tones.space, self.levels.1),
        };
        let level = self.level.map_or(to, |l| l + (to - l).clamp(-self.fade, self.fade));
        self.level = Some(level);
        let x = level * (TAU * self.phase).sin() as f32;
        self.phase = (self.phase + f64::from(f) / self.fs).fract();
        x
    }
}

impl Modulator {
    /// For `mode` at the sample rate `fs` of the sound card, at full level, plain AX.25.
    pub fn new(mode: Mode, fs: u32) -> Modulator {
        let links = rpr::Links::default();
        Modulator { mode, fs, level: 1.0, emphasis: 0.0, fec: Fec::None, links }
    }

    /// Frames go with this forward error correction.
    pub fn set_fec(&mut self, fec: Fec) {
        self.fec = fec;
    }

    /// The peak level of the samples, 0..1.
    pub fn set_level(&mut self, level: f32) {
        self.level = level.clamp(0.0, 1.0);
    }

    /// At 1200 baud 2200 Hz go out louder than 1200 Hz by `db` (negative: quieter), for a
    /// transceiver whose filter in the microphone's path does not treat them alike. The louder
    /// tone has the level of [`Modulator::set_level`], the other one less.
    pub fn set_emphasis(&mut self, db: f32) {
        self.emphasis = db;
    }

    pub fn sample_rate(&self) -> u32 {
        self.fs
    }

    /// A frame has come in: with Robust Packet it says how fast to send to its station.
    pub fn heard(&mut self, h: &Heard) {
        if let Some(speeds) = h.speeds {
            self.links.heard(&h.frame, speeds);
        }
    }

    /// The transmission with these frames is on the air: with Robust Packet the next one to the
    /// same stations goes slower unless they are heard before.
    pub fn sent(&mut self, frames: &[Vec<u8>]) {
        self.links.sent(frames);
    }

    /// A signal to adjust the transceiver by; None: the mode does not have it.
    pub fn pattern(&self, pattern: Pattern) -> Option<PatternSamples> {
        PatternSamples::new(self, pattern)
    }

    /// The samples of one transmission: flags for `tx_delay` (at least two; the receivers find
    /// the bit clock in them), the frames, flags for `tx_tail` (at least one). With IL2P
    /// alternating bits take the place of the flags, with Robust Packet carriers with data that
    /// say nothing; there frames of a connection share packets, those whose addresses are no
    /// callsigns are left out, and after the last packet there is silence.
    pub fn transmission(
        &self,
        frames: &[Vec<u8>],
        tx_delay: Duration,
        tx_tail: Duration,
    ) -> Vec<f32> {
        if let Some(ui) = self.mode.robust() {
            let mut samples =
                rpr::transmission(self.fs, ui, &self.links, frames, tx_delay, tx_tail);
            samples.iter_mut().for_each(|x| *x *= self.level);
            return samples;
        }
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
        let mut tones = TwoTones::new(self, tones);
        (0..self.samples(line.len()))
            .map(|i| self.level * tones.next(line[self.bit_at(i, line.len())]))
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
