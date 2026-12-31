//! A software modem for packet radio: the sound card takes the place of the TNC's modem and
//! HDLC, and Paxon runs layer 2 on top of it as for a KISS TNC.
//!
//! Without I/O: [`Demodulator`] takes samples and returns the frames whose FCS fits,
//! [`Modulator`] turns frames into the samples of a transmission. Frames are AX.25 without
//! flags and FCS, as the rest of Paxon has them. The modes ([`Mode`]):
//!
//! - 1200 baud AFSK (Bell 202, mark 1200 Hz, space 2200 Hz): VHF and UHF, APRS;
//! - 9600 baud FSK after G3RUH (scrambled, baseband): the data port of a transceiver;
//! - Robust Packet with 200 or 600 bit/s ([`rpr`]): HF, in packets of its own.
//!
//! In the first two frames go as AX.25, or with forward error correction ([`Fec`]): FX.25, which AX.25
//! receivers still read, or IL2P. The demodulator takes all three at once.
//!
//! Written from the published descriptions of these methods (Bell 202, G3RUH's modem, HDLC as
//! AX.25 2.2 has it); the decision-feedback AGC, the hard limiter and the demodulators side by
//! side of the AFSK demodulator follow the techniques of Ion Todirel, W7ION (libmodem); FX.25
//! after its specification (Stensat Group, 2006), IL2P after its specification (N. Carrillo,
//! KK4HEJ, draft 0.6). How each part works is described in its module.

mod afsk;
mod biterrors;
mod clock;
mod decoders;
mod filter;
mod fx25;
mod g3ruh;
pub mod hdlc;
mod il2p;
mod meter;
mod modulator;
mod pattern;
pub mod rpr;
mod rs;
mod spectrum;

use std::collections::VecDeque;

pub use biterrors::BitErrors;
use decoders::Found;
pub use meter::{Level, Meter};
pub use modulator::Modulator;
pub use pattern::{Pattern, PatternSamples};
pub use spectrum::Spectrum;

/// The modes of the modem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// 1200 baud AFSK, 1200/2200 Hz (Bell 202).
    Afsk1200,
    /// 9600 baud FSK after G3RUH.
    G3ruh9600,
    /// Robust Packet, R300 for frames that belong to no connection (HF).
    Rpr300,
    /// Robust Packet, R600 for frames that belong to no connection (HF).
    Rpr600,
}

/// Forward error correction of the frames sent; received, all of them are understood. Robust
/// Packet has its own and takes no notice of this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Fec {
    /// Plain AX.25.
    #[default]
    None,
    /// FX.25: AX.25 with Reed-Solomon check bytes, still readable by AX.25 receivers; frames
    /// longer than 239 bytes go as plain AX.25.
    Fx25,
    /// IL2P: only IL2P receivers read it.
    Il2p,
    /// IL2P with the trailing CRC, which received IL2P packets must then carry too.
    Il2pCrc,
}

/// The tones of an AFSK mode in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub mark: f32,
    pub space: f32,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Afsk1200, Mode::G3ruh9600, Mode::Rpr300, Mode::Rpr600];

    /// The bits per second, by which the settings store the mode as well: those of the frames,
    /// for Robust Packet without those of its error correction.
    pub fn baud(self) -> u32 {
        match self {
            Mode::Afsk1200 => 1200,
            Mode::G3ruh9600 => 9600,
            Mode::Rpr300 => 200,
            Mode::Rpr600 => 600,
        }
    }

    /// The mode of a baud rate as the settings store it; 1200 baud for one that is no mode.
    pub fn of_baud(baud: u32) -> Mode {
        Mode::ALL.into_iter().find(|m| m.baud() == baud).unwrap_or(Mode::Afsk1200)
    }

    /// The speed of Robust Packet for frames that belong to no connection; None for the others.
    pub fn robust(self) -> Option<rpr::Speed> {
        match self {
            Mode::Rpr300 => Some(rpr::Speed::R300),
            Mode::Rpr600 => Some(rpr::Speed::R600),
            _ => None,
        }
    }

    /// The tones of AFSK; None for the others.
    pub fn tones(self) -> Option<Tones> {
        match self {
            Mode::Afsk1200 => Some(Tones { mark: 1200.0, space: 2200.0 }),
            Mode::G3ruh9600 | Mode::Rpr300 | Mode::Rpr600 => None,
        }
    }

    /// The lowest sample rate of the sound card the mode works with.
    pub fn min_sample_rate(self) -> u32 {
        match self {
            Mode::Afsk1200 | Mode::Rpr300 | Mode::Rpr600 => 8000,
            Mode::G3ruh9600 => 38400,
        }
    }
}

/// The sample rate the AFSK demodulator works at (the sound card's is brought down to about
/// this).
const AFSK_RATE: f32 = 12000.0;

#[derive(Debug, Clone)]
enum Inner {
    Afsk(Box<afsk::Afsk>),
    G3ruh(Box<g3ruh::G3ruh>),
    Rpr(Box<rpr::Receiver>),
}

/// Frames that several slicers decode alike within this many bits are one frame (also the
/// AX.25 frame in an FX.25 block and the frame of the block, dated back to where it ended).
const SAME_FRAME_BITS: u64 = 64;
/// The most bits an FX.25 block delivers its frame after the frame's end.
const MAX_LAG_BITS: u64 = 255 * 8;

/// A frame received, with how it came in.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// AX.25 without flags and FCS.
    pub frame: Vec<u8>,
    /// The level of the recording while the frame came.
    pub level: Level,
    /// How regular the bits of the frame came, in percent: a clean signal has about 100, one
    /// hardly decoded little.
    pub quality: u8,
    /// The bytes the error correction (FX.25, IL2P, Robust Packet) has corrected.
    pub corrected: usize,
    /// Robust Packet: the speeds for [`Modulator::heard`].
    pub speeds: Option<rpr::Speeds>,
}

/// A frame decoded, with the samples between which it came.
#[derive(Debug, Clone)]
struct Recent {
    frame: Vec<u8>,
    start: u64,
    end: u64,
}

/// A frame damaged on the air, by the sample at which it began.
#[derive(Debug, Clone, Copy)]
struct Damaged {
    start: u64,
    /// Counted in [`Demodulator::damaged`].
    counted: bool,
}

/// Takes samples from the sound card and returns the frames in them.
#[derive(Debug, Clone)]
pub struct Demodulator {
    fs: u32,
    inner: Inner,
    /// Samples so far.
    samples: u64,
    /// The last frames, for as long as another slicer may still deliver them.
    recent: Vec<Recent>,
    /// [`SAME_FRAME_BITS`] in samples.
    same: u64,
    meter: Meter,
    /// Frames a slicer found damaged and none whole so far, for as long as another may still
    /// decode them.
    broken: VecDeque<Damaged>,
    damaged: u32,
    /// What the slicers found with the last sample.
    found: Vec<Found>,
}

impl Demodulator {
    /// For `mode`, the samples at `fs` (mono, -1..1).
    pub fn new(mode: Mode, fs: u32) -> Demodulator {
        Self::with_fec(mode, fs, Fec::None)
    }

    /// As [`Demodulator::new`], for a station that sends with `fec`: with [`Fec::Il2pCrc`]
    /// IL2P packets must carry the trailing CRC.
    pub fn with_fec(mode: Mode, fs: u32, fec: Fec) -> Demodulator {
        Self::with_params(mode, fs, &afsk::Params::vhf(), fec)
    }

    fn with_params(mode: Mode, fs: u32, params: &afsk::Params, fec: Fec) -> Demodulator {
        let rate = fs as f32;
        let baud = mode.baud() as f32;
        let crc = fec == Fec::Il2pCrc;
        // what the slicers find is told in bits, by Robust Packet in samples of its receiver
        let unit = if mode.robust().is_some() { rpr::RATE } else { mode.baud() };
        let inner = match mode.tones() {
            None if mode.robust().is_some() => Inner::Rpr(Box::new(rpr::Receiver::new(fs))),
            Some(t) => Inner::Afsk(Box::new(afsk::Afsk::new(
                t.mark,
                t.space,
                baud,
                (rate, AFSK_RATE),
                params,
                crc,
            ))),
            None => Inner::G3ruh(Box::new(g3ruh::G3ruh::new(baud, rate, crc))),
        };
        let same = SAME_FRAME_BITS * u64::from(fs) / u64::from(unit);
        Demodulator {
            fs,
            inner,
            samples: 0,
            recent: Vec::new(),
            same,
            meter: Meter::new(fs),
            broken: VecDeque::new(),
            damaged: 0,
            found: Vec::new(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.fs
    }

    /// Takes `samples`; each frame decoded goes to `frame` (once, also when several slicers
    /// decode it).
    pub fn process(&mut self, samples: &[f32], mut frame: impl FnMut(Vec<u8>)) {
        self.process_heard(samples, |h| frame(h.frame));
    }

    /// As [`Demodulator::process`], with how each frame came in.
    pub fn process_heard(&mut self, samples: &[f32], mut frame: impl FnMut(Heard)) {
        for &x in samples {
            self.samples += 1;
            self.meter.push(x);
            let mut found = std::mem::take(&mut self.found);
            match &mut self.inner {
                Inner::Afsk(a) => a.push(x, &mut found),
                Inner::G3ruh(g) => g.push(x, &mut found),
                Inner::Rpr(r) => r.push(x, &mut found),
            }
            for f in found.drain(..) {
                if let Some(h) = self.take(f) {
                    frame(h);
                }
            }
            self.found = found;
        }
        self.count_damaged();
    }

    /// `bits` at the baud rate in samples.
    fn length(&self, bits: u32) -> u64 {
        u64::from(bits) * self.same / SAME_FRAME_BITS
    }

    /// What a slicer has found: a frame none has had yet.
    fn take(&mut self, found: Found) -> Option<Heard> {
        let now = self.samples;
        let same = self.same;
        match found {
            Found::Damaged { bits } => {
                let start = now.saturating_sub(self.length(bits));
                // (a frame that another slicer has decoded began where `recent` says)
                let known = self.broken.iter().any(|d| d.start.abs_diff(start) <= same)
                    || self.recent.iter().any(|r| r.start.abs_diff(start) <= same);
                if !known {
                    self.broken.push_back(Damaged { start, counted: false });
                }
                None
            }
            Found::Frame { frame, corrected, bits, lag } => {
                let end = now.saturating_sub(self.length(lag));
                let start = end.saturating_sub(self.length(bits));
                // decoded all the same
                if let Some(i) = self.broken.iter().position(|d| d.start.abs_diff(start) <= same) {
                    let was = self.broken.remove(i);
                    self.damaged -= u32::from(was.is_some_and(|d| d.counted));
                }
                let kept = same * (1 + MAX_LAG_BITS / SAME_FRAME_BITS);
                self.recent.retain(|r| now - r.end <= kept);
                if self.recent.iter().any(|r| r.frame == frame && r.end.abs_diff(end) <= same) {
                    return None;
                }
                self.recent.push(Recent { frame: frame.clone(), start, end });
                // from the regularity at which hardly a frame comes whole to that of a signal
                // without noise (the figures of the tests)
                let (regularity, none, clean) = match &self.inner {
                    Inner::Afsk(a) => (a.regularity(), 0.5, 0.92),
                    Inner::G3ruh(g) => (g.regularity(), 0.45, 0.82),
                    Inner::Rpr(r) => (r.quality(), 0.0, 1.0),
                };
                let speeds = match &self.inner {
                    Inner::Rpr(r) => r.speeds(),
                    _ => None,
                };
                let part = ((regularity - none) / (clean - none)).clamp(0.0, 1.0);
                let quality = (100.0 * part).round() as u8;
                let level = self.meter.since(now - start);
                Some(Heard { frame, level, quality, corrected, speeds })
            }
        }
    }

    /// Counts the damaged frames once the signal is over: until then another slicer may
    /// still come to the end of them.
    fn count_damaged(&mut self) {
        let over = !self.dcd();
        let kept = self.length((hdlc::MAX_FRAME as u32 + 255) * 10);
        for d in &mut self.broken {
            if !d.counted && (over || self.samples - d.start > kept) {
                d.counted = true;
                self.damaged += 1;
            }
        }
        self.broken.retain(|d| self.samples - d.start <= kept);
    }

    /// Frames damaged on the air so far: known by their addresses, but no slicer and no error
    /// correction got them whole.
    pub fn damaged(&self) -> u32 {
        self.damaged
    }

    /// The bit errors of the test signal ([`Pattern::Ones`]) that is or was last on the
    /// channel; None: there was none.
    pub fn bit_errors(&self) -> Option<BitErrors> {
        match &self.inner {
            Inner::Afsk(_) | Inner::Rpr(_) => None,
            Inner::G3ruh(g) => g.errors.errors(),
        }
    }

    /// A signal of the mode is on the channel (data carrier detect).
    pub fn dcd(&self) -> bool {
        match &self.inner {
            Inner::Afsk(a) => a.dcd(),
            Inner::G3ruh(g) => g.dcd(),
            Inner::Rpr(r) => r.dcd(),
        }
    }

    /// Forgets the signal so far (after a transmission of our own in half duplex).
    pub fn reset(&mut self) {
        match &mut self.inner {
            Inner::Afsk(a) => a.reset(),
            Inner::G3ruh(g) => g.reset(),
            Inner::Rpr(r) => r.reset(),
        }
        self.recent.clear();
        self.broken.clear();
    }
}

#[cfg(test)]
mod tests;
