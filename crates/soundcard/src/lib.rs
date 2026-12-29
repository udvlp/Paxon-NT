//! The sound card for the soundmodem: recording from one device and playing on another
//! (or the same), raw samples, mono, -1..1.
//!
//! [`open`] gives the two halves, [`Capture`] and [`Playback`]. Several modems can use one
//! device: it is opened once, each hears its channel and plays on its channels ([`Side`]), what
//! they play at the same time is put together. A thread for each device holds its stream (a
//! stream must stay on the thread that made it on some systems) until the last one lets go. The
//! recording comes in blocks as the system hands them over; silence is played while nothing
//! waits. Without the feature `audio` (Linux without the ALSA development package) there are no
//! devices and [`open`] says so ([`SoundError::NotBuilt`]).

pub mod resample;
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
mod share;

use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

/// A channel of a stereo device: two transceivers can use one sound card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    /// The first channel, of a device with one channel too.
    #[default]
    Left,
    /// The second.
    Right,
}

/// The rate asked of a device whose own is lower (G3RUH needs 38400 at least).
pub const PREFERRED_RATE: u32 = 48000;

/// How long [`open`] waits for the streams.
#[cfg(feature = "audio")]
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);

/// A running stream calls back every few milliseconds; one that has not for this long has
/// stopped. (Far more than a busy computer holds a callback up.)
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
const STALLED: Duration = Duration::from_secs(3);

/// When a stream last called back.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
struct Pulse(Mutex<Instant>);

impl Default for Pulse {
    fn default() -> Self {
        Pulse(Mutex::new(Instant::now()))
    }
}

#[cfg_attr(not(feature = "audio"), allow(dead_code))]
impl Pulse {
    fn beat(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
    }

    fn stopped(&self, now: Instant) -> bool {
        let last = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        now.saturating_duration_since(last) >= STALLED
    }
}

pub use imp::{Capture, Playback, input_devices, open, output_devices};

/// ALSA devices that are neither a sound card nor a sound server: not offered.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
const NOT_OFFERED: [&str; 8] =
    ["null", "lavrate", "samplerate", "speexrate", "speex", "upmix", "vdownmix", "oss"];

/// How well a device stands for the others of its name, lower is better. ALSA lists a card many
/// times, all under the card's name (`sysdefault`, `front`, `surround51`, `dsnoop`, `hw`,
/// `plughw`, ...): the system's way to the card with conversions comes first, the bare hardware
/// without any last. Devices of other systems have no such names and keep their order.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
fn rank(id: &str) -> u8 {
    match id.split_once(':') {
        None => 0,
        Some(("sysdefault", _)) => 1,
        Some(("plughw", _)) => 2,
        Some(("front", _)) => 3,
        Some(("hw", _)) => 5,
        Some(_) => 4,
    }
}

/// Of devices (id, name) as the system lists them, the ones to offer: one per name, the best
/// by [`rank`] (the first of equal ones), in the order of the names' first appearance; the
/// indices into `devices`. A device is chosen by its name, so the list and the choice agree.
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
fn offered(devices: &[(String, String)]) -> Vec<usize> {
    let mut best: Vec<usize> = Vec::new();
    for (i, (id, name)) in devices.iter().enumerate() {
        if NOT_OFFERED.contains(&id.as_str()) {
            continue;
        }
        match best.iter_mut().find(|j| devices[**j].1 == *name) {
            Some(j) if rank(id) < rank(&devices[*j].0) => *j = i,
            Some(_) => {}
            None => best.push(i),
        }
    }
    best
}

#[cfg(feature = "audio")]
mod imp {
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use rodio::cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use rodio::cpal::{
        self, Device, ErrorKind, FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream,
        SupportedStreamConfig,
    };

    use super::share::{Mixer, Pool, Taps, lock};
    use super::{OPEN_TIMEOUT, PREFERRED_RATE, Pulse, Side, SoundError};

    /// The devices to offer ([`super::offered`]) with their names.
    fn offered(devices: impl Iterator<Item = Device>) -> Vec<(String, Device)> {
        let mut keys = Vec::new();
        let mut all: Vec<Option<Device>> = Vec::new();
        for d in devices {
            let Ok(desc) = d.description() else { continue };
            let id = d.id().map(|i| i.id().to_string()).unwrap_or_default();
            keys.push((id, desc.name().to_string()));
            all.push(Some(d));
        }
        super::offered(&keys)
            .into_iter()
            .filter_map(|i| Some((keys[i].1.clone(), all[i].take()?)))
            .collect()
    }

    /// The names of the devices that record, one per name.
    pub fn input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices()
            .map(|d| offered(d).into_iter().map(|(n, _)| n).collect())
            .unwrap_or_default()
    }

    /// The names of the devices that play, one per name.
    pub fn output_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.output_devices()
            .map(|d| offered(d).into_iter().map(|(n, _)| n).collect())
            .unwrap_or_default()
    }

    /// The state of a stream.
    #[derive(Default)]
    struct Health {
        /// The error that has ended it.
        failure: Mutex<Option<String>>,
        /// When the device last brought samples or asked for some.
        pulse: Pulse,
    }

    impl Health {
        /// The error that has ended the stream. A device that calls back no more without an
        /// error (a USB sound card after a disturbance) counts as gone as well.
        fn failure(&self) -> Option<String> {
            let mut failure = lock(&self.failure);
            if failure.is_none() && self.pulse.stopped(Instant::now()) {
                *failure = Some("the sound card no longer answers".into());
            }
            failure.clone()
        }
    }

    /// What the modems on a device share with its stream.
    type Shared<T> = Arc<(Health, Mutex<T>)>;

    /// An open device: `T` goes between the modems and the stream.
    struct Open<T> {
        shared: Shared<T>,
        rate: u32,
        channels: u16,
        /// Dropped, it ends the thread of the stream.
        _stop: Sender<()>,
    }

    impl<T> Open<T> {
        fn failure(&self) -> Option<String> {
            self.shared.0.failure()
        }

        /// Err: the device `name` has no such channel.
        fn has(&self, side: Option<Side>, name: &str) -> Result<(), SoundError> {
            if side == Some(Side::Right) && self.channels < 2 {
                return Err(SoundError::Failed(shown(name), "has no right channel".into()));
            }
            Ok(())
        }
    }

    type Recording = Open<Taps>;
    type Playing = Open<Mixer>;

    static RECORDING: Pool<Recording> = Pool::new();
    static PLAYING: Pool<Playing> = Pool::new();

    /// The recording half.
    pub struct Capture {
        device: Arc<Recording>,
        id: u64,
        rx: Receiver<Vec<f32>>,
        name: String,
    }

    impl Capture {
        pub fn sample_rate(&self) -> u32 {
            self.device.rate
        }

        /// The device's name, also of the default one.
        pub fn name(&self) -> &str {
            &self.name
        }

        /// The next block of samples; None when none came within `timeout`; Err when the
        /// stream has failed (the device is gone).
        pub fn read(&self, timeout: Duration) -> Result<Option<Vec<f32>>, String> {
            if let Some(e) = self.device.failure() {
                return Err(e);
            }
            match self.rx.recv_timeout(timeout) {
                Ok(b) => Ok(Some(b)),
                Err(RecvTimeoutError::Timeout) => Ok(None),
                Err(RecvTimeoutError::Disconnected) => Err("the recording has ended".into()),
            }
        }
    }

    impl Drop for Capture {
        fn drop(&mut self) {
            lock(&self.device.shared.1).leave(self.id);
        }
    }

    /// The playing half.
    pub struct Playback {
        device: Arc<Playing>,
        id: u64,
        name: String,
    }

    impl Playback {
        pub fn sample_rate(&self) -> u32 {
            self.device.rate
        }

        /// The device's name, also of the default one.
        pub fn name(&self) -> &str {
            &self.name
        }

        /// Plays `samples` after those still waiting. Err when the stream has failed.
        pub fn play(&self, samples: &[f32]) -> Result<(), String> {
            if let Some(e) = self.device.failure() {
                return Err(e);
            }
            lock(&self.device.shared.1).play(self.id, samples);
            Ok(())
        }

        /// Samples are waiting or not yet out of the device.
        pub fn playing(&self) -> bool {
            lock(&self.device.shared.1).playing(self.id, Instant::now())
        }

        /// Why the stream has ended (the device is gone).
        pub fn failure(&self) -> Option<String> {
            self.device.failure()
        }
    }

    impl Drop for Playback {
        fn drop(&mut self) {
            lock(&self.device.shared.1).leave(self.id);
        }
    }

    /// A device name for errors.
    fn shown(name: &str) -> String {
        if name.is_empty() { "default" } else { name }.to_string()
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
        let devices = devices.map_err(|e| SoundError::Failed(name.to_string(), e.to_string()))?;
        offered(devices)
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d)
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
    fn on_error<T: Send + 'static>(
        shared: &Shared<T>,
        device: &str,
    ) -> impl FnMut(cpal::Error) + Send + 'static {
        let shared = Arc::clone(shared);
        let device = device.to_string();
        move |e| {
            if !matches!(
                e.kind(),
                ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
            ) {
                lock(&shared.0.failure).get_or_insert_with(|| format!("{device}: {e}"));
            }
        }
    }

    fn input_stream<T>(
        device: &Device,
        config: &SupportedStreamConfig,
        shared: &Shared<Taps>,
        name: &str,
    ) -> Result<Stream, cpal::Error>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let channels = usize::from(config.channels()).max(1);
        let s = Arc::clone(shared);
        device.build_input_stream::<T, _, _>(
            config.config(),
            move |data: &[T], _| {
                s.0.pulse.beat();
                lock(&s.1).hand_out(data, channels, |x| x.to_sample::<f32>());
            },
            on_error(shared, name),
            None,
        )
    }

    fn output_stream<T>(
        device: &Device,
        config: &SupportedStreamConfig,
        shared: &Shared<Mixer>,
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
                s.0.pulse.beat();
                let t = info.timestamp();
                let latency = t.playback.checked_duration_since(t.callback).unwrap_or_default();
                lock(&s.1).fill(data, channels, rate, Instant::now() + latency, T::from_sample);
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

    /// A stream that runs, and its configuration.
    type Made = (Stream, SupportedStreamConfig);

    /// Starts the thread that makes a stream with `build` and holds it until the device is let
    /// go.
    fn start<T: Default + Send + 'static>(
        name: &str,
        build: fn(&str, &Shared<T>) -> Result<Made, SoundError>,
    ) -> Result<Open<T>, SoundError> {
        let shared = Arc::new((Health::default(), Mutex::new(T::default())));
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop, stop_rx) = mpsc::channel::<()>();
        let (n, s) = (name.to_string(), Arc::clone(&shared));
        std::thread::Builder::new()
            .name("soundcard".into())
            .spawn(move || match build(&n, &s) {
                Ok((stream, config)) => {
                    let _ = ready_tx.send(Ok((config.sample_rate(), config.channels())));
                    let _ = stop_rx.recv();
                    drop(stream);
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                }
            })
            .map_err(|e| SoundError::Failed(shown(name), e.to_string()))?;
        let (rate, channels) = ready_rx
            .recv_timeout(OPEN_TIMEOUT)
            .map_err(|_| SoundError::Failed(shown(name), "no answer".into()))??;
        // the stream has run from here on, however long the opening took
        shared.0.pulse.beat();
        Ok(Open { shared, rate, channels, _stop: stop })
    }

    /// An error of the system with the device `name`.
    fn failed(name: &str) -> impl Fn(cpal::Error) -> SoundError + use<> {
        let name = shown(name);
        move |e| SoundError::Failed(name.clone(), e.to_string())
    }

    fn record(name: &str, shared: &Shared<Taps>) -> Result<Made, SoundError> {
        let (host, failed) = (cpal::default_host(), failed(name));
        let device = find(name, host.input_devices(), host.default_input_device())?;
        let config = config(
            device.default_input_config().map_err(&failed)?,
            device.supported_input_configs().ok().map(Iterator::collect),
        );
        let stream = by_format!(config, input_stream(&device, &config, shared, name));
        let stream = stream.map_err(&failed)?;
        stream.play().map_err(&failed)?;
        Ok((stream, config))
    }

    fn play(name: &str, shared: &Shared<Mixer>) -> Result<Made, SoundError> {
        let (host, failed) = (cpal::default_host(), failed(name));
        let device = find(name, host.output_devices(), host.default_output_device())?;
        let config = config(
            device.default_output_config().map_err(&failed)?,
            device.supported_output_configs().ok().map(Iterator::collect),
        );
        let stream = by_format!(config, output_stream(&device, &config, shared, name));
        let stream = stream.map_err(&failed)?;
        stream.play().map_err(&failed)?;
        Ok((stream, config))
    }

    /// The name a device is open under: that of the default device for an empty one, which may
    /// be chosen by its name for another modem.
    fn open_as(name: &str, default: Option<Device>) -> String {
        if !name.is_empty() {
            return name.to_string();
        }
        default.and_then(|d| Some(d.description().ok()?.name().to_string())).unwrap_or_default()
    }

    /// Opens the device `input` for recording its channel `hear` and `output` for playing on its
    /// channel `on` (None: on all); an empty name: the default device. Joins a device that
    /// another modem has open.
    pub fn open(
        input: &str,
        hear: Side,
        output: &str,
        on: Option<Side>,
    ) -> Result<(Capture, Playback), SoundError> {
        let host = cpal::default_host();
        let default = || host.default_input_device();
        let name = open_as(input, input.is_empty().then(default).flatten());
        let device = RECORDING.join(&name, |d| d.failure().is_some(), || start(input, record))?;
        device.has(Some(hear), input)?;
        let (id, rx) = lock(&device.shared.1).join(hear);
        let capture = Capture { device, id, rx, name };
        let default = || host.default_output_device();
        let name = open_as(output, output.is_empty().then(default).flatten());
        let device = PLAYING.join(&name, |d| d.failure().is_some(), || start(output, play))?;
        device.has(on, output)?;
        let id = lock(&device.shared.1).join(on);
        Ok((capture, Playback { device, id, name }))
    }
}

#[cfg(not(feature = "audio"))]
mod imp {
    use std::time::Duration;

    use super::{Side, SoundError};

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

        pub fn name(&self) -> &str {
            ""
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

        pub fn name(&self) -> &str {
            ""
        }

        pub fn play(&self, _samples: &[f32]) -> Result<(), String> {
            Err(SoundError::NotBuilt.to_string())
        }

        pub fn playing(&self) -> bool {
            false
        }

        pub fn failure(&self) -> Option<String> {
            None
        }
    }

    pub fn open(
        _input: &str,
        _hear: Side,
        _output: &str,
        _on: Option<Side>,
    ) -> Result<(Capture, Playback), SoundError> {
        Err(SoundError::NotBuilt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(devices: &[(&str, &str)]) -> Vec<&'static str> {
        let d: Vec<(String, String)> =
            devices.iter().map(|(i, n)| (i.to_string(), n.to_string())).collect();
        offered(&d).into_iter().map(|i| devices[i].0.to_string().leak() as &str).collect()
    }

    /// Two modems on the system's sound card (it plays silence): both hear, each is asked for its
    /// samples, and one goes on after the other has let go. Needs a sound card.
    #[cfg(feature = "audio")]
    #[test]
    #[ignore = "needs a sound card"]
    fn the_sound_card_is_shared() {
        let wait = Duration::from_secs(2);
        let (hear, play) = open("", Side::Left, "", Some(Side::Left)).expect("open");
        // the second one by the name of the device, on the other channel if there is one
        let (hear2, play2) = open("", Side::Right, "", Some(Side::Right))
            .or_else(|_| open("", Side::Left, "", None))
            .expect("open again");
        for h in [&hear, &hear2] {
            assert!(h.read(wait).expect("recording").is_some_and(|b| !b.is_empty()));
        }
        let begun = Instant::now();
        let silence = vec![0.0; play.sample_rate() as usize / 2];
        play.play(&silence).expect("play");
        play2.play(&silence[..silence.len() / 2]).expect("play");
        assert!(play.playing() && play2.playing());
        while play2.playing() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(play.playing(), "each knows the end of its own");
        while play.playing() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let took = begun.elapsed();
        assert!(
            took > Duration::from_millis(450) && took < Duration::from_millis(1500),
            "{took:?}"
        );
        drop((hear, play));
        assert!(hear2.read(wait).expect("recording").is_some());
        assert_eq!(play2.failure(), None);
    }

    /// A stream counts as stopped once it has not called back for [`STALLED`].
    #[test]
    fn a_stream_without_callbacks_has_stopped() {
        let p = Pulse::default();
        let now = Instant::now();
        assert!(!p.stopped(now));
        assert!(!p.stopped(now + STALLED / 2));
        assert!(p.stopped(now + STALLED));
    }

    /// A USB sound card (CM108) and the onboard sound as ALSA lists them: one entry each, the
    /// card by its `sysdefault`, the hardware numbers by `plughw`; the plugins are left out.
    #[test]
    fn a_card_listed_many_times_is_offered_once() {
        let alsa = [
            ("null", "Discard all samples (playback) or generate zero samples (capture)"),
            ("pipewire", "PipeWire Sound Server"),
            ("default", "Default ALSA Output (currently PipeWire Media Server)"),
            ("front:CARD=PCH,DEV=0", "HDA Intel PCH, ALC3246 Analog"),
            ("sysdefault:CARD=PCH", "HDA Intel PCH, ALC3246 Analog"),
            ("surround51:CARD=PCH,DEV=0", "HDA Intel PCH, ALC3246 Analog"),
            ("front:CARD=Device,DEV=0", "USB Audio Device"),
            ("sysdefault:CARD=Device", "USB Audio Device"),
            ("surround40:CARD=Device,DEV=0", "USB Audio Device"),
            ("dsnoop:CARD=Device,DEV=0", "USB Audio Device"),
            ("lavrate", "Rate Converter Plugin Using Libav/FFmpeg Library"),
            ("hw:CARD=1,DEV=0", "USB Audio Device, USB Audio"),
            ("plughw:CARD=1,DEV=0", "USB Audio Device, USB Audio"),
        ];
        assert_eq!(
            list(&alsa),
            [
                "pipewire",
                "default",
                "sysdefault:CARD=PCH",
                "sysdefault:CARD=Device",
                "plughw:CARD=1,DEV=0"
            ]
        );
        // other systems: every name once, the first of equal ones
        let wasapi = [("{0.0.1}.{a}", "Mikrofon (USB Audio Device)"), ("{0.0.1}.{b}", "Line")];
        assert_eq!(list(&wasapi), ["{0.0.1}.{a}", "{0.0.1}.{b}"]);
        assert_eq!(list(&[("a", "X"), ("b", "X")]), ["a"]);
    }
}
