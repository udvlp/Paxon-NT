//! A software modem for packet radio: the sound card takes the place of the TNC's modem and
//! HDLC, and Paxon runs layer 2 on top of it as for a KISS TNC.
//!
//! Without I/O: [`Demodulator`] takes samples and returns the frames whose FCS fits,
//! [`Modulator`] turns frames into the samples of a transmission. Frames are AX.25 without
//! flags and FCS, as the rest of Paxon has them. The modes ([`Mode`]):
//!
//! - 1200 baud AFSK (Bell 202, mark 1200 Hz, space 2200 Hz): VHF and UHF, APRS;
//! - 300 baud AFSK (mark 1600 Hz, space 1800 Hz): HF;
//! - 9600 baud FSK after G3RUH (scrambled, baseband): the data port of a transceiver.
//!
//! Written from the published descriptions of these methods (Bell 202, G3RUH's modem, HDLC as
//! AX.25 2.2 has it); the decision-feedback AGC, the hard limiter and the demodulators side by
//! side of the AFSK demodulator follow the techniques of Ion Todirel, W7ION (libmodem). How
//! each part works is described in its module.

mod afsk;
mod clock;
mod filter;
mod g3ruh;
pub mod hdlc;
mod modulator;

pub use modulator::Modulator;

/// The modes of the modem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// 300 baud AFSK, 1600/1800 Hz (HF).
    Afsk300,
    /// 1200 baud AFSK, 1200/2200 Hz (Bell 202).
    Afsk1200,
    /// 9600 baud FSK after G3RUH.
    G3ruh9600,
}

/// The tones of an AFSK mode in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tones {
    pub mark: f32,
    pub space: f32,
}

impl Mode {
    /// The modes, slowest first.
    pub const ALL: [Mode; 3] = [Mode::Afsk300, Mode::Afsk1200, Mode::G3ruh9600];

    pub fn baud(self) -> u32 {
        match self {
            Mode::Afsk300 => 300,
            Mode::Afsk1200 => 1200,
            Mode::G3ruh9600 => 9600,
        }
    }

    /// The mode of a baud rate as the settings store it; 1200 baud for one that is no mode.
    pub fn of_baud(baud: u32) -> Mode {
        Mode::ALL.into_iter().find(|m| m.baud() == baud).unwrap_or(Mode::Afsk1200)
    }

    /// The tones of AFSK; None for G3RUH.
    pub fn tones(self) -> Option<Tones> {
        match self {
            Mode::Afsk300 => Some(Tones { mark: 1600.0, space: 1800.0 }),
            Mode::Afsk1200 => Some(Tones { mark: 1200.0, space: 2200.0 }),
            Mode::G3ruh9600 => None,
        }
    }

    /// The lowest sample rate of the sound card the mode works with.
    pub fn min_sample_rate(self) -> u32 {
        match self {
            Mode::Afsk300 | Mode::Afsk1200 => 8000,
            Mode::G3ruh9600 => 38400,
        }
    }

    /// The sample rate the AFSK demodulator works at (the sound card's is brought down to
    /// about this).
    fn work_rate(self) -> f32 {
        match self {
            Mode::Afsk300 => 6000.0,
            _ => 12000.0,
        }
    }
}

#[derive(Debug, Clone)]
enum Inner {
    Afsk(Box<afsk::Afsk>),
    G3ruh(g3ruh::G3ruh),
}

/// Frames that several slicers decode alike within this many bits are one frame.
const SAME_FRAME_BITS: u64 = 64;

/// Takes samples from the sound card and returns the frames in them.
#[derive(Debug, Clone)]
pub struct Demodulator {
    mode: Mode,
    fs: u32,
    inner: Inner,
    /// Samples so far.
    samples: u64,
    /// The frames of the last [`SAME_FRAME_BITS`] with the sample at which each came.
    recent: Vec<(Vec<u8>, u64)>,
    /// [`SAME_FRAME_BITS`] in samples.
    same: u64,
}

impl Demodulator {
    /// For `mode`, the samples at `fs` (mono, -1..1).
    pub fn new(mode: Mode, fs: u32) -> Demodulator {
        Self::with_params(mode, fs, &afsk::Params::for_baud(mode.baud() as f32))
    }

    fn with_params(mode: Mode, fs: u32, params: &afsk::Params) -> Demodulator {
        let rate = fs as f32;
        let baud = mode.baud() as f32;
        let inner = match mode.tones() {
            Some(t) => Inner::Afsk(Box::new(afsk::Afsk::new(
                t.mark,
                t.space,
                baud,
                rate,
                mode.work_rate(),
                params,
            ))),
            None => Inner::G3ruh(g3ruh::G3ruh::new(baud, rate)),
        };
        let same = SAME_FRAME_BITS * u64::from(fs) / u64::from(mode.baud());
        Demodulator { mode, fs, inner, samples: 0, recent: Vec::new(), same }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn sample_rate(&self) -> u32 {
        self.fs
    }

    /// Takes `samples`; each frame decoded goes to `frame` (once, also when several slicers
    /// decode it).
    pub fn process(&mut self, samples: &[f32], mut frame: impl FnMut(Vec<u8>)) {
        let Demodulator { inner, samples: count, recent, same, .. } = self;
        for &x in samples {
            *count += 1;
            let now = *count;
            let mut take = |f: Vec<u8>| {
                recent.retain(|(_, at)| now - at <= *same);
                if !recent.iter().any(|(r, _)| *r == f) {
                    recent.push((f.clone(), now));
                    frame(f);
                }
            };
            match inner {
                Inner::Afsk(a) => a.push(x, &mut take),
                Inner::G3ruh(g) => g.push(x, &mut take),
            }
        }
    }

    /// A signal of the mode is on the channel (data carrier detect).
    pub fn dcd(&self) -> bool {
        match &self.inner {
            Inner::Afsk(a) => a.dcd(),
            Inner::G3ruh(g) => g.dcd(),
        }
    }

    /// Forgets the signal so far (after a transmission of our own in half duplex).
    pub fn reset(&mut self) {
        match &mut self.inner {
            Inner::Afsk(a) => a.reset(),
            Inner::G3ruh(g) => g.reset(),
        }
        self.recent.clear();
    }
}

#[cfg(test)]
mod tests;
