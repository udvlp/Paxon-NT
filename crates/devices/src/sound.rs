//! The sound card with the PTT for modems that take their samples at a rate of their own.

use std::time::Duration;

use soundcard::resample::{MIN_RATE, Resampler};
use soundcard::{Capture, Side, SoundError};

use crate::OpenError;
use crate::air::Place;
use crate::ptt::{Ptt, PttParams};
use crate::transmitter::{Health, Keyer, Transmitter, no_thread};

/// The sound card and the PTT of a modem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundParams {
    /// The recording device (empty: the system's default).
    pub input: String,
    pub input_side: Side,
    /// The playing device (empty: the system's default).
    pub output: String,
    /// The channel of the playing device that is used; None: all.
    pub output_side: Option<Side>,
    pub ptt: PttParams,
}

fn device_name(name: &str) -> &str {
    if name.is_empty() { "default" } else { name }
}

impl SoundParams {
    /// The recording device with its channel, for stored names: "USB:R".
    pub fn id(&self) -> String {
        format!("{}{}", self.input, if self.input_side == Side::Right { ":R" } else { "" })
    }

    /// The same for the status: "USB (R)".
    pub fn text(&self) -> String {
        let side = if self.input_side == Side::Right { " (R)" } else { "" };
        format!("{}{side}", device_name(&self.input))
    }

    pub(crate) fn place(&self) -> Place {
        Place {
            input: (self.input.clone(), self.input_side),
            output: (self.output.clone(), self.output_side),
            ptt: self.ptt.clone(),
        }
    }
}

/// The sound card as a modem uses it.
pub(crate) trait Sound {
    /// The next samples recorded; None: none came within `timeout`.
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, String>;
    /// Keys the transmitter and plays the samples.
    fn send(&mut self, samples: &[f32]) -> Result<(), String>;
    /// Whether the transmitter is keyed.
    fn sends(&self) -> bool;
    /// The names of the devices that are open, for recording and playing.
    fn devices(&self) -> Option<(String, String)> {
        None
    }
}

pub(crate) struct Card {
    capture: Capture,
    transmitter: Transmitter,
    health: Health,
    resampler: Resampler,
    /// Samples per second of the modem, and of the playing device.
    rates: (u32, u32),
    output: String,
}

impl Card {
    /// For a modem with `rate` samples per second.
    pub(crate) fn open(p: &SoundParams, rate: u32) -> Result<Card, OpenError> {
        let (capture, playback) = soundcard::open(&p.input, p.input_side, &p.output, p.output_side)
            .map_err(OpenError::Sound)?;
        let (from, to) = (capture.sample_rate(), playback.sample_rate());
        for (name, rate) in [(&p.input, from), (&p.output, to)] {
            if rate < MIN_RATE {
                let error = format!("{rate} Hz is too low");
                let name = device_name(name).to_string();
                return Err(OpenError::Sound(SoundError::Failed(name, error)));
            }
        }
        let output = playback.name().to_string();
        let mut ptt = Ptt::open(&p.ptt)?;
        let keyer = Keyer::new(Box::new(playback), Box::new(move |on| ptt.set(on)));
        let transmitter =
            Transmitter::new(keyer, to).map_err(|e| no_thread(device_name(&p.output), &e))?;
        let health = transmitter.health();
        let resampler = Resampler::new(from, rate);
        Ok(Card { capture, transmitter, health, resampler, rates: (rate, to), output })
    }
}

impl Sound for Card {
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, String> {
        if let Some(e) = self.health.failure() {
            return Err(e);
        }
        let Some(block) = self.capture.read(timeout)? else { return Ok(None) };
        let mut samples = Vec::with_capacity(block.len() * 2);
        self.resampler.push(&block, &mut samples);
        Ok(Some(samples))
    }

    fn send(&mut self, samples: &[f32]) -> Result<(), String> {
        let samples = Resampler::whole(self.rates.0, self.rates.1, samples);
        self.transmitter.send(&samples).map_err(|e| e.to_string())
    }

    fn sends(&self) -> bool {
        self.transmitter.is_on()
    }

    fn devices(&self) -> Option<(String, String)> {
        Some((self.capture.name().to_string(), self.output.clone()))
    }
}
