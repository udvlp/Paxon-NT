//! The protocol between host and a TNC that sends frames, without I/O: what each step
//! produced ([`Output`]) and the steps ([`Protocol`]), implemented by KISS, 6PACK, SRP, the TNC7multi, the PR430,
//! the AATiS modems, AGWPE and the soundmodem. The device thread of [`super`] drives it.

use std::time::{Duration, Instant};

use crate::line::Peers;
use crate::{
    AgwpeFault, ChannelAccess, Detail, DeviceStatus, FramesOut, RadioSetting, RadioState,
    SignalStats, TestSignal, Waterfall,
};

/// What a protocol step produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    /// Bytes for the TNC.
    pub write: Vec<u8>,
    /// Received frames (AX.25 without FCS).
    pub frames: Vec<Vec<u8>>,
    /// A new device status.
    pub status: Option<(DeviceStatus, Detail)>,
    /// How the modem receives (the soundmodem).
    pub signal: Option<SignalStats>,
    /// New lines of the spectrum of the recording (the soundmodem).
    pub waterfall: Option<Waterfall>,
    /// Which of the frames sent have gone out (KISS with ACKMODE).
    pub frames_out: Vec<FramesOut>,
    /// How the transceiver stands (the PR430).
    pub radio: Option<RadioState>,
    /// Notes for the debug log.
    pub debug: Vec<String>,
    /// The connection is of no use: the device thread closes it and opens it again (AGWPE).
    pub failed: Option<AgwpeFault>,
}

impl Output {
    /// A received frame, if it is long enough to be one; layer 2 checks the rest.
    pub fn received(&mut self, frame: Vec<u8>) {
        if ax25::is_long_enough(&frame) {
            self.frames.push(frame);
        }
    }

    pub fn debug(&mut self, text: impl Into<String>) {
        self.debug.push(text.into());
    }
}

/// The protocol between host and TNC, without I/O. `now` is the time of the call.
pub trait Protocol: Send {
    /// After the port has been opened.
    fn start(&mut self, now: Instant, out: &mut Output);
    /// How long the device thread waits for [`Self::started`] after the start (reading
    /// meanwhile) before it opens the device for layer 2.
    fn start_wait(&self) -> Duration {
        Duration::ZERO
    }
    /// The TNC has answered. The device thread reports ready only then; a protocol that is
    /// not started after [`Self::start_wait`] sets the status itself in [`Self::service`].
    fn started(&self) -> bool {
        true
    }
    /// Timers before the device is open, as [`Self::service`] once it is.
    fn prepare(&mut self, _now: Instant, _out: &mut Output) -> Option<Duration> {
        None
    }
    /// Bytes from the TNC.
    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output);
    /// Frames from layer 2 (AX.25 without FCS).
    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output);
    /// Timers; returns how long until it wants to be called again (`None`: no timer).
    fn service(&mut self, _now: Instant, _out: &mut Output) -> Option<Duration> {
        None
    }
    /// The device closes, after the frames handed over before; what this leaves to do keeps it
    /// open while [`Self::pending`] says so.
    fn close(&mut self, _now: Instant, _out: &mut Output) {}
    /// What is left to send when the device closes; only for a modem whose queue is here. A TNC
    /// has the frames as soon as they are written.
    fn pending(&self, _now: Instant) -> Pending {
        Pending::Nothing
    }
    /// Frames handed over wait here for a free channel ([`crate::DeviceEvent::Waiting`]).
    fn waiting(&self, now: Instant) -> bool {
        self.pending(now) == Pending::Waiting
    }
    /// Calibrates the TNC for `minutes` (6PACK, SRP); 0 starts no more calibrations.
    fn calibrate(&mut self, _minutes: u32, _now: Instant, _out: &mut Output) {}
    /// Sends a test signal for `seconds` (the soundmodem); 0 ends it.
    fn test_signal(&mut self, _signal: TestSignal, _seconds: u32, _now: Instant) {}
    /// Under DAMA (see [`crate::Device::set_dama`]) the channel access sends at once, without
    /// looking at the DCD; also called after the start when DAMA is on.
    fn set_dama(&mut self, _on: bool, _out: &mut Output) {}
    /// What is set on the transceiver from now on (the PR430); also called after the start when it
    /// was changed before.
    fn set_radio(&mut self, _radio: RadioSetting) {}
    /// The channel access from now on (KISS, 6PACK, SRP); also called before the start when it was
    /// changed before.
    fn set_access(&mut self, _access: ChannelAccess, _out: &mut Output) {}
    /// The port is shared with other devices ([`crate::line`]); called before the start.
    fn set_peers(&mut self, _peers: Peers) {}
    /// The stream carries samples of a sound card at these rates (the soundmodem); called
    /// before the start.
    fn set_sample_rates(&mut self, _rates: SampleRates) {}

    /// The names of the sound devices opened, recording and playing: also of the system's
    /// default ones.
    fn set_sound_devices(&mut self, _input: &str, _output: &str) {}
}

/// [`Protocol::pending`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Nothing,
    /// Frames wait for a free channel.
    Waiting,
    /// A transmission is on the air; no frames wait.
    Sending,
}

/// The sample rates of a sound card: recording, playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRates {
    pub input: u32,
    pub output: u32,
}
