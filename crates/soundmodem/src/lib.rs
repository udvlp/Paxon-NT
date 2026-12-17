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
//! Frames go as AX.25, or with forward error correction ([`Fec`]): FX.25, which AX.25
//! receivers still read, or IL2P. The demodulator takes all three at once.
//!
//! Written from the published descriptions of these methods (Bell 202, G3RUH's modem, HDLC as
//! AX.25 2.2 has it); the decision-feedback AGC, the hard limiter and the demodulators side by
//! side of the AFSK demodulator follow the techniques of Ion Todirel, W7ION (libmodem); FX.25
//! after its specification (Stensat Group, 2006), IL2P after its specification (N. Carrillo,
//! KK4HEJ, draft 0.6). How each part works is described in its module.

mod afsk;
mod clock;
mod decoders;
mod filter;
mod fx25;
mod g3ruh;
pub mod hdlc;
mod il2p;
mod modulator;
mod rs;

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

/// Forward error correction of the frames sent; received, all of them are understood.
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
    G3ruh(Box<g3ruh::G3ruh>),
}

/// Frames that several slicers decode alike within this many bits are one frame (also the
/// AX.25 frame in an FX.25 block and the frame of the block, dated back to where it ended).
const SAME_FRAME_BITS: u64 = 64;
/// The most bits an FX.25 block delivers its frame after the frame's end.
const MAX_LAG_BITS: u64 = 255 * 8;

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
        Self::with_fec(mode, fs, Fec::None)
    }

    /// As [`Demodulator::new`], for a station that sends with `fec`: with [`Fec::Il2pCrc`]
    /// IL2P packets must carry the trailing CRC.
    pub fn with_fec(mode: Mode, fs: u32, fec: Fec) -> Demodulator {
        Self::with_params(mode, fs, &afsk::Params::for_baud(mode.baud() as f32), fec)
    }

    fn with_params(mode: Mode, fs: u32, params: &afsk::Params, fec: Fec) -> Demodulator {
        let rate = fs as f32;
        let baud = mode.baud() as f32;
        let crc = fec == Fec::Il2pCrc;
        let inner = match mode.tones() {
            Some(t) => Inner::Afsk(Box::new(afsk::Afsk::new(
                t.mark,
                t.space,
                baud,
                (rate, mode.work_rate()),
                params,
                crc,
            ))),
            None => Inner::G3ruh(Box::new(g3ruh::G3ruh::new(baud, rate, crc))),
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
            let mut take = |f: Vec<u8>, lag: u32| {
                let at = now.saturating_sub(u64::from(lag) * *same / SAME_FRAME_BITS);
                recent.retain(|(_, t)| now - t <= *same * (1 + MAX_LAG_BITS / SAME_FRAME_BITS));
                if !recent.iter().any(|(r, t)| *r == f && t.abs_diff(at) <= *same) {
                    recent.push((f.clone(), at));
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
