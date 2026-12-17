//! The sound card for the soundmodem: recording from one device and playing on another
//! (or the same), raw samples, mono, -1..1.
//!
//! [`open`] starts a thread that holds the two streams (a stream must stay on the thread that
//! made it on some systems) until both halves, [`Capture`] and [`Playback`], are dropped. The
//! recording comes in blocks as the system hands them over (the first channel of the device);
//! what is played goes to every channel, silence while nothing waits. Without the feature
//! `audio` (Linux without the ALSA development package) there are no devices and [`open`]
//! says so ([`SoundError::NotBuilt`]).

use std::fmt;

/// Why the sound card cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundError {
    /// The program was built without sound.
    NotBuilt,
    /// There is no device of this name (empty: no default device).
    NotFound(String),
    /// The system's error with the device (its name, the error).
    Failed(String, String),
}

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundError::NotBuilt => f.write_str("built without sound"),
            SoundError::NotFound(d) if d.is_empty() => f.write_str("no default sound device"),
            SoundError::NotFound(d) => write!(f, "sound device {d} not found"),
            SoundError::Failed(d, e) => write!(f, "{d}: {e}"),
        }
    }
}

impl std::error::Error for SoundError {}

/// The rate asked of a device whose own is lower (G3RUH needs 38400 at least).
pub const PREFERRED_RATE: u32 = 48000;

/// How long [`open`] waits for the streams.
#[cfg(feature = "audio")]
const OPEN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

pub use imp::{Capture, Playback, input_devices, open, output_devices};

#[cfg(feature = "audio")]
mod imp {
    use std::collections::VecDeque;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use rodio::cpal::{
        self, Device, ErrorKind, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream,
        SupportedStreamConfig,
    };

    use super::{OPEN_TIMEOUT, PREFERRED_RATE, SoundError};

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The names of the devices that record, as the system lists them.
    pub fn input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default()
    }

    /// The names of the devices that play.
    pub fn output_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.output_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default()
    }

    /// What the two halves share with the stream thread.
    #[derive(Default)]
    struct Shared {
        /// Samples waiting to be played.
        queue: Mutex<VecDeque<f32>>,
        /// When the last sample handed to the device will have been played.
        ends: Mutex<Option<Instant>>,
        /// The error that has ended a stream.
        failure: Mutex<Option<String>>,
    }

    /// Ends the stream thread when the last half is dropped.
    struct Keep {
        _stop: Sender<()>,
    }

    /// The recording half.
    pub struct Capture {
        rx: Receiver<Vec<f32>>,
        shared: Arc<Shared>,
        rate: u32,
        _keep: Arc<Keep>,
    }

    impl Capture {
        pub fn sample_rate(&self) -> u32 {
            self.rate
        }

        /// The next block of samples; None when none came within `timeout`; Err when the
        /// stream has failed (the device is gone).
        pub fn read(&self, timeout: Duration) -> Result<Option<Vec<f32>>, String> {
            if let Some(e) = lock(&self.shared.failure).clone() {
                return Err(e);
            }
            match self.rx.recv_timeout(timeout) {
                Ok(b) => Ok(Some(b)),
                Err(RecvTimeoutError::Timeout) => Ok(None),
                Err(RecvTimeoutError::Disconnected) => Err("the recording has ended".into()),
            }
        }
    }

    /// The playing half.
    pub struct Playback {
        shared: Arc<Shared>,
        rate: u32,
        _keep: Arc<Keep>,
    }

    impl Playback {
        pub fn sample_rate(&self) -> u32 {
            self.rate
        }

        /// Plays `samples` after those still waiting. Err when the stream has failed.
        pub fn play(&self, samples: &[f32]) -> Result<(), String> {
            if let Some(e) = lock(&self.shared.failure).clone() {
                return Err(e);
            }
            lock(&self.shared.queue).extend(samples);
            Ok(())
        }

        /// Samples are waiting or not yet out of the device.
        pub fn playing(&self) -> bool {
            !lock(&self.shared.queue).is_empty()
                || lock(&self.shared.ends).is_some_and(|t| Instant::now() < t)
        }
    }

    /// The device `name` of `devices` (empty: the default device, `default`).
    fn find(
        name: &str,
        devices: Result<impl Iterator<Item = Device>, cpal::Error>,
        default: Option<Device>,
    ) -> Result<Device, SoundError> {
        if name.is_empty() {
            // the default device as such, found in the list: a build for Windows 7 cannot
            // open the device that follows the system's choice
            let default = default.ok_or(SoundError::NotFound(String::new()))?;
            let Ok(list) = devices else { return Ok(default) };
            let list: Vec<Device> = list.collect();
            // macOS names a device that is none (kAudioObjectUnknown) when there is nothing to
            // record from (a Mac mini, a MacBook with its lid closed)
            if list.is_empty() {
                return Err(SoundError::NotFound(String::new()));
            }
            let id = default.id().ok();
            let listed = list.into_iter().find(|d| id.is_some() && d.id().ok() == id);
            return Ok(listed.unwrap_or(default));
        }
        devices
            .map_err(|e| SoundError::Failed(name.to_string(), e.to_string()))?
            .find(|d| d.to_string() == name)
            .ok_or_else(|| SoundError::NotFound(name.to_string()))
    }

    /// The device's own configuration, at [`PREFERRED_RATE`] where its own rate is lower.
    fn config(
        default: SupportedStreamConfig,
        ranges: Option<Vec<cpal::SupportedStreamConfigRange>>,
    ) -> SupportedStreamConfig {
        if default.sample_rate() >= 44100 {
            return default;
        }
        let ranges = ranges.unwrap_or_default();
        let fits = |r: &&cpal::SupportedStreamConfigRange| {
            (r.min_sample_rate()..=r.max_sample_rate()).contains(&PREFERRED_RATE)
        };
        ranges
            .iter()
            .filter(fits)
            .find(|r| r.sample_format() == default.sample_format())
            .or_else(|| ranges.iter().find(fits))
            .map(|r| r.with_sample_rate(PREFERRED_RATE))
            .unwrap_or(default)
    }

    /// Errors that end a stream; under- and overruns and a change of the default device do
    /// not.
    fn on_error(shared: &Arc<Shared>, device: &str) -> impl FnMut(cpal::Error) + Send + 'static {
        let shared = Arc::clone(shared);
        let device = device.to_string();
        move |e| {
            if !matches!(
                e.kind(),
                ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
            ) {
                lock(&shared.failure).get_or_insert_with(|| format!("{device}: {e}"));
            }
        }
    }

    fn input_stream<T>(
        device: &Device,
        config: &SupportedStreamConfig,
        tx: Sender<Vec<f32>>,
        shared: &Arc<Shared>,
        name: &str,
    ) -> Result<Stream, cpal::Error>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let channels = usize::from(config.channels()).max(1);
        device.build_input_stream::<T, _, _>(
            config.config(),
            move |data: &[T], _| {
                let block: Vec<f32> =
                    data.iter().step_by(channels).map(|&x| x.to_sample::<f32>()).collect();
                let _ = tx.send(block);
            },
            on_error(shared, name),
            None,
        )
    }

    fn output_stream<T>(
        device: &Device,
        config: &SupportedStreamConfig,
        shared: &Arc<Shared>,
        name: &str,
    ) -> Result<Stream, cpal::Error>
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = usize::from(config.channels()).max(1);
        let rate = f64::from(config.sample_rate());
        let s = Arc::clone(shared);
        device.build_output_stream::<T, _, _>(
            config.config(),
            move |data: &mut [T], info: &OutputCallbackInfo| {
                let mut queue = lock(&s.queue);
                let waiting = queue.len();
                for frame in data.chunks_mut(channels) {
                    let x = T::from_sample(queue.pop_front().unwrap_or(0.0));
                    frame.fill(x);
                }
                drop(queue);
                if waiting > 0 {
                    let t = info.timestamp();
                    let latency = t.playback.checked_duration_since(t.callback).unwrap_or_default();
                    let frames = (data.len() / channels).min(waiting);
                    let played = Duration::from_secs_f64(frames as f64 / rate);
                    *lock(&s.ends) = Some(Instant::now() + latency + played);
                }
            },
            on_error(shared, name),
            None,
        )
    }

    /// Builds a stream for the sample format of `config` with `build::<T>`.
    macro_rules! by_format {
        ($config:expr, $build:ident ( $($arg:expr),* )) => {
            match $config.sample_format() {
                SampleFormat::F32 => $build::<f32>($($arg),*),
                SampleFormat::F64 => $build::<f64>($($arg),*),
                SampleFormat::I16 => $build::<i16>($($arg),*),
                SampleFormat::I32 => $build::<i32>($($arg),*),
                SampleFormat::I8 => $build::<i8>($($arg),*),
                SampleFormat::U16 => $build::<u16>($($arg),*),
                SampleFormat::U8 => $build::<u8>($($arg),*),
                SampleFormat::U32 => $build::<u32>($($arg),*),
                f => Err(cpal::Error::with_message(
                    ErrorKind::UnsupportedConfig,
                    format!("sample format {f}"),
                )),
            }
        };
    }

    /// Both streams, playing; the rates of recording and playing.
    fn streams(
        input: &str,
        output: &str,
        tx: Sender<Vec<f32>>,
        shared: &Arc<Shared>,
    ) -> Result<(Stream, Stream, u32, u32), SoundError> {
        let host = cpal::default_host();
        let failed = |name: &str| {
            let name = if name.is_empty() { "default" } else { name }.to_string();
            move |e: cpal::Error| SoundError::Failed(name.clone(), e.to_string())
        };
        let inp = find(input, host.input_devices(), host.default_input_device())?;
        let in_config = config(
            inp.default_input_config().map_err(failed(input))?,
            inp.supported_input_configs().ok().map(Iterator::collect),
        );
        let out = find(output, host.output_devices(), host.default_output_device())?;
        let out_config = config(
            out.default_output_config().map_err(failed(output))?,
            out.supported_output_configs().ok().map(Iterator::collect),
        );
        let capture = by_format!(in_config, input_stream(&inp, &in_config, tx, shared, input))
            .map_err(failed(input))?;
        let playback = by_format!(out_config, output_stream(&out, &out_config, shared, output))
            .map_err(failed(output))?;
        capture.play().map_err(failed(input))?;
        playback.play().map_err(failed(output))?;
        Ok((capture, playback, in_config.sample_rate(), out_config.sample_rate()))
    }

    /// Opens the device `input` for recording and `output` for playing (empty: the default
    /// device).
    pub fn open(input: &str, output: &str) -> Result<(Capture, Playback), SoundError> {
        let shared = Arc::new(Shared::default());
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (i, o, s) = (input.to_string(), output.to_string(), Arc::clone(&shared));
        std::thread::Builder::new()
            .name("soundcard".into())
            .spawn(move || match streams(&i, &o, tx, &s) {
                Ok((capture, playback, ri, ro)) => {
                    let _ = ready_tx.send(Ok((ri, ro)));
                    // until both halves are dropped
                    let _ = stop_rx.recv();
                    drop(capture);
                    drop(playback);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .map_err(|e| SoundError::Failed(input.to_string(), e.to_string()))?;
        let (ri, ro) = ready_rx
            .recv_timeout(OPEN_TIMEOUT)
            .map_err(|_| SoundError::Failed(input.to_string(), "no answer".into()))??;
        let keep = Arc::new(Keep { _stop: stop_tx });
        Ok((
            Capture { rx, shared: Arc::clone(&shared), rate: ri, _keep: Arc::clone(&keep) },
            Playback { shared, rate: ro, _keep: keep },
        ))
    }
}

#[cfg(not(feature = "audio"))]
mod imp {
    use std::time::Duration;

    use super::SoundError;

    pub fn input_devices() -> Vec<String> {
        Vec::new()
    }

    pub fn output_devices() -> Vec<String> {
        Vec::new()
    }

    /// Never made: [`open`] fails.
    pub struct Capture(());

    impl Capture {
        pub fn sample_rate(&self) -> u32 {
            0
        }

        pub fn read(&self, _timeout: Duration) -> Result<Option<Vec<f32>>, String> {
            Err(SoundError::NotBuilt.to_string())
        }
    }

    /// Never made: [`open`] fails.
    pub struct Playback(());

    impl Playback {
        pub fn sample_rate(&self) -> u32 {
            0
        }

        pub fn play(&self, _samples: &[f32]) -> Result<(), String> {
            Err(SoundError::NotBuilt.to_string())
        }

        pub fn playing(&self) -> bool {
            false
        }
    }

    pub fn open(_input: &str, _output: &str) -> Result<(Capture, Playback), SoundError> {
        Err(SoundError::NotBuilt)
    }
}
