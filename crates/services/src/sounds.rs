//! Sounds for events (connected, line received, ring, PGP signature, ...). Each event has a
//! global setting and may have one per station: a WAV file, a melody of the PC speaker (here
//! synthesized) or silence. Playback runs in its own thread, one sound after the other; frequent
//! events (line received, channel switch) are dropped while another sound plays.
//!
//! Without the feature `audio` or without an audio device nothing is played.
//!
//! The default sounds were made by `Tools\MakeSounds.py` of the earlier Paxon (Delphi).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use paxtypes::strip_ssid;

pub use paxtypes::{Announcement, DEFAULT_SOUNDS, Signal, SoundEvent, SoundEventInfo};

/// The setting of one event.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct SoundSetting {
    pub signal: Signal,
    pub wav_file: PathBuf,
    pub announcement: Announcement,
}

impl SoundSetting {
    /// Something is to be heard: a signal or an announcement.
    pub fn audible(&self) -> bool {
        self.signal > Signal::Silence || self.announcement > Announcement::Silence
    }
}

/// Where the settings come from: the station database and the global settings.
pub trait SoundSettingsSource {
    /// The setting in the station entry `call` (exactly this name): undefined if the entry has
    /// none for the event, `None` without entry.
    fn station(&self, call: &str, event: SoundEvent) -> Option<SoundSetting>;
    fn global(&self, event: SoundEvent) -> SoundSetting;
}

/// The setting that applies to `event` on a connection with `call` (`None`: no connection).
/// The entry of the callsign with SSID, or without SSID if there is no entry with it; parts
/// that entry leaves undefined come from the global setting (not from the entry without SSID).
pub fn resolve(
    event: SoundEvent,
    call: Option<&str>,
    src: &dyn SoundSettingsSource,
) -> SoundSetting {
    let station = match call {
        Some(c) if !event.info().only_global => {
            src.station(c, event).or_else(|| src.station(strip_ssid(c), event))
        }
        _ => None,
    };
    let mut s = station.unwrap_or_default();
    if s.signal == Signal::Undefined || s.announcement == Announcement::Undefined {
        let g = src.global(event);
        if s.signal == Signal::Undefined {
            s.signal = g.signal;
            s.wav_file = g.wav_file;
        }
        if s.announcement == Announcement::Undefined {
            s.announcement = g.announcement;
        }
    }
    s
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Default sounds

/// The default WAV files, built in (MIT, synthesized by `Tools\MakeSounds.py`).
pub const DEFAULT_WAVS: [(&str, &[u8]); 9] = [
    ("Paxon Channel Switch.wav", include_bytes!("../sounds/Paxon Channel Switch.wav")),
    ("Paxon Connected (incoming).wav", include_bytes!("../sounds/Paxon Connected (incoming).wav")),
    ("Paxon Connected (outgoing).wav", include_bytes!("../sounds/Paxon Connected (outgoing).wav")),
    ("Paxon Disconnected.wav", include_bytes!("../sounds/Paxon Disconnected.wav")),
    (
        "Paxon File Transfer Complete.wav",
        include_bytes!("../sounds/Paxon File Transfer Complete.wav"),
    ),
    (
        "Paxon Line Received (active).wav",
        include_bytes!("../sounds/Paxon Line Received (active).wav"),
    ),
    (
        "Paxon Line Received (inactive).wav",
        include_bytes!("../sounds/Paxon Line Received (inactive).wav"),
    ),
    ("Paxon PGP Signature Valid.wav", include_bytes!("../sounds/Paxon PGP Signature Valid.wav")),
    ("Paxon Ring.wav", include_bytes!("../sounds/Paxon Ring.wav")),
];

pub fn default_wav(file_name: &str) -> Option<&'static [u8]> {
    DEFAULT_WAVS.iter().find(|(n, _)| *n == file_name).map(|(_, b)| *b)
}

/// The sound schemes supplied with Paxon; their paths are relative to the scheme, `Default\…`
/// the default WAV files.
pub const DEFAULT_SCHEMES: [(&str, &[u8]); 3] = [
    ("Default PC-Speaker.pxs", include_bytes!("../sounds/Default PC-Speaker.pxs")),
    ("Default Wave.pxs", include_bytes!("../sounds/Default Wave.pxs")),
    ("Silence.pxs", include_bytes!("../sounds/Silence.pxs")),
];

/// Writes the supplied sound schemes to `folder` (missing ones only); the default WAV files
/// belong into its subfolder `Default`.
pub fn install_default_schemes(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, bytes) in DEFAULT_SCHEMES {
        let p = folder.join(name);
        if !p.exists() {
            std::fs::write(p, bytes)?;
        }
    }
    Ok(())
}

/// Writes the default WAV files to `folder` (missing ones only).
pub fn install_default_wavs(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, bytes) in DEFAULT_WAVS {
        let p = folder.join(name);
        if !p.exists() {
            std::fs::write(p, bytes)?;
        }
    }
    Ok(())
}

/// The global settings of the default scheme with the files in `folder`, for a user without any
/// sound settings.
pub fn default_settings(folder: &Path) -> Vec<(SoundEvent, SoundSetting)> {
    DEFAULT_SOUNDS
        .iter()
        .map(|&(e, f)| {
            (
                e,
                SoundSetting {
                    signal: Signal::Wave,
                    wav_file: folder.join(f),
                    ..Default::default()
                },
            )
        })
        .collect()
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// PC speaker

/// One step of a PC speaker melody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Tone { hz: u32, ms: u32 },
    Pause { ms: u32 },
}

/// The PC speaker melody of an event.
pub fn pc_speaker_steps(event: SoundEvent) -> Vec<Step> {
    use SoundEvent::*;
    let t = |hz, ms| Step::Tone { hz, ms };
    let p = |ms| Step::Pause { ms };
    match event {
        Connecting => vec![t(698, 20), p(20)],
        ConnectedIn => vec![t(523, 80), t(698, 80), p(160)],
        ConnectedOut => vec![t(698, 80), t(523, 80), p(160)],
        Disconnecting => vec![t(196, 20), p(20)],
        Disconnected => vec![t(196, 160), p(80)],
        LinkFailure => vec![t(131, 160), p(80)],
        Ring => (0..8).flat_map(|_| [t(523, 20), t(659, 20), t(784, 20)]).collect(),
        RxActive => vec![t(1175, 20), p(140)],
        RxInactive => vec![t(1047, 20), p(140)],
        Tx => vec![t(748, 20), p(140)],
        TransferStart => vec![t(523, 80), t(494, 80), t(523, 80), p(80)],
        TransferSuccess => vec![t(494, 80), t(523, 80), t(494, 80), p(80)],
        TransferCancel => vec![t(262, 80), p(80)],
        TransferError => vec![t(196, 80), p(80)],
        PgpValid => vec![t(196, 80), t(784, 80)],
        PgpUnknown => vec![t(262, 40), p(40), t(262, 40), p(40)],
        PgpWrong => (0..4).flat_map(|_| [t(262, 40), p(40)]).collect(),
        ChannelSwitch => vec![t(200, 20), p(20)],
        ProgramStart => vec![p(640), t(262, 160), t(330, 160), t(392, 160), t(523, 320), p(160)],
        ProgramEnd => vec![t(523, 80), t(262, 160)],
    }
}

/// Sample rate of the synthesized tones.
pub const TONE_RATE: u32 = 22050;

/// The melody as mono samples: square waves like the PC speaker, quiet, with 2 ms ramps so
/// that no tone ends with a click.
pub fn synthesize(steps: &[Step], rate: u32) -> Vec<f32> {
    let mut out = Vec::new();
    let ramp = (rate as usize * 2 / 1000).max(1);
    for s in steps {
        match *s {
            Step::Pause { ms } => {
                out.extend(std::iter::repeat_n(0.0, rate as usize * ms as usize / 1000))
            }
            Step::Tone { hz, ms } => {
                let n = rate as usize * ms as usize / 1000;
                for i in 0..n {
                    let phase = (i as u64 * hz as u64 * 2 / rate as u64) % 2;
                    let env = (i.min(n - 1 - i) as f32 / ramp as f32).min(1.0);
                    out.push(if phase == 0 { 0.25 } else { -0.25 } * env);
                }
            }
        }
    }
    out
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Player

/// Asks the sound playing to end early; set from another thread.
#[derive(Clone, Debug, Default)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn set(&self) {
        self.0.store(true, Ordering::SeqCst)
    }

    fn clear(&self) {
        self.0.store(false, Ordering::SeqCst)
    }
}

/// Sound output. The calls block until the sound has played; the `_until` ones end early once
/// `stop` is set (by default they play to the end).
pub trait AudioBackend: Send {
    fn play_wav(&mut self, path: &Path);
    fn play_samples(&mut self, samples: &[f32], rate: u32);

    fn play_wav_until(&mut self, path: &Path, stop: &StopFlag) {
        let _ = stop;
        self.play_wav(path)
    }

    fn play_samples_until(&mut self, samples: &[f32], rate: u32, stop: &StopFlag) {
        let _ = stop;
        self.play_samples(samples, rate)
    }

    /// Whether a sound given to this backend can be heard. False for a backend without
    /// output, or once the output device could not be opened: the player then takes no sounds
    /// and says so (`//ring` must not answer that it rang).
    fn available(&self) -> bool {
        true
    }

    /// Lets go of the output device; the next sound opens the one there is then, also after
    /// one could not be opened.
    fn release(&mut self) {}
}

/// Plays nothing.
#[derive(Debug, Default)]
pub struct NullBackend;

impl AudioBackend for NullBackend {
    fn play_wav(&mut self, _path: &Path) {}
    fn play_samples(&mut self, _samples: &[f32], _rate: u32) {}
    fn available(&self) -> bool {
        false
    }
}

/// Polls `busy` every 10 ms until it is false. Ends early, with false, once `stop` is set or
/// `limit` has passed.
#[cfg(any(feature = "audio", test))]
fn wait_while(busy: impl Fn() -> bool, stop: &StopFlag, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while busy() {
        if stop.is_set() || Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

/// How long a sound of `length` may take to play before it is given up: an output device that
/// went away may never report the end, and the player thread must not wait for it for ever.
/// Generous, because a busy device plays slower than the length says.
#[cfg(any(feature = "audio", test))]
fn play_limit(length: Option<Duration>) -> Duration {
    /// For a sound that does not tell its length.
    const UNKNOWN: Duration = Duration::from_secs(600);
    match length {
        Some(d) => d + d / 4 + Duration::from_secs(5),
        None => UNKNOWN,
    }
}

#[cfg(feature = "audio")]
mod rodio_backend {
    use std::io::{BufReader, Write as _};
    use std::num::NonZero;
    use std::path::Path;
    use std::time::Duration;

    use rodio::Source;

    use super::{AudioBackend, StopFlag, play_limit, wait_while};

    /// The decoder of a WAV file (PCM, A-law, µ-law, IEEE float, IMA and Microsoft ADPCM).
    pub fn decode(path: &Path) -> Option<rodio::Decoder<BufReader<std::fs::File>>> {
        rodio::Decoder::try_from(std::fs::File::open(path).ok()?).ok()
    }

    /// Waits until the player has played everything; stops it once `stop` is set or the sound
    /// of `length` takes far longer than that (the device may be gone).
    fn wait(player: &rodio::Player, stop: &StopFlag, length: Option<Duration>) {
        if !wait_while(|| !player.empty(), stop, play_limit(length)) {
            player.stop();
        }
    }

    /// Output through rodio on the default device, opened on the first sound. Without a device
    /// (or if it fails) nothing is played.
    #[derive(Default)]
    pub struct RodioBackend {
        sink: Option<rodio::MixerDeviceSink>,
        failed: bool,
    }

    /// Errors of the open output stream. Buffer under- and overruns are not reported: macOS
    /// signals every processor overload of the device (also one caused by another program) as
    /// such, and rodio's default callback would print each of them to stderr.
    fn stream_error(err: rodio::CpalError) {
        if err.kind() != rodio::CpalErrorKind::Xrun {
            // (`eprintln!` panics when the terminal has been closed)
            let _ = writeln!(std::io::stderr(), "audio stream error: {err}");
        }
    }

    /// The default output device with [`stream_error`]; if that cannot be opened, the device
    /// that is the default now, else rodio's own search through the other devices.
    fn open_sink() -> Result<rodio::MixerDeviceSink, rodio::DeviceSinkError> {
        rodio::DeviceSinkBuilder::from_default_device()
            .and_then(open_device)
            .or_else(|e| present_default().ok_or(e))
            .or_else(|_| rodio::DeviceSinkBuilder::open_default_sink())
    }

    fn open_device(
        b: rodio::DeviceSinkBuilder,
    ) -> Result<rodio::MixerDeviceSink, rodio::DeviceSinkError> {
        b.with_error_callback(stream_error as fn(rodio::CpalError)).open_sink_or_fallback()
    }

    /// The device that is the default output now, opened as that device. Windows: the default
    /// device that follows the system's choice needs `ActivateAudioInterfaceAsync` (Windows 8
    /// and later), which a build for Windows 7 does not have.
    fn present_default() -> Option<rodio::MixerDeviceSink> {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let host = rodio::cpal::default_host();
        let id = host.default_output_device()?.id().ok()?;
        let device = host.output_devices().ok()?.find(|d| d.id().ok().as_ref() == Some(&id))?;
        open_device(rodio::DeviceSinkBuilder::from_device(device).ok()?).ok()
    }

    impl RodioBackend {
        fn mixer(&mut self) -> Option<&rodio::MixerDeviceSink> {
            if self.sink.is_none() && !self.failed {
                match open_sink() {
                    Ok(mut s) => {
                        s.log_on_drop(false);
                        self.sink = Some(s);
                    }
                    Err(_) => self.failed = true,
                }
            }
            self.sink.as_ref()
        }
    }

    impl AudioBackend for RodioBackend {
        fn play_wav(&mut self, path: &Path) {
            self.play_wav_until(path, &StopFlag::default())
        }

        fn play_samples(&mut self, samples: &[f32], rate: u32) {
            self.play_samples_until(samples, rate, &StopFlag::default())
        }

        fn play_wav_until(&mut self, path: &Path, stop: &StopFlag) {
            let Some(sink) = self.mixer() else { return };
            let Some(source) = decode(path) else { return };
            let length = source.total_duration();
            let player = rodio::Player::connect_new(sink.mixer());
            player.append(source);
            wait(&player, stop, length);
        }

        fn available(&self) -> bool {
            !self.failed
        }

        fn release(&mut self) {
            *self = RodioBackend::default();
        }

        fn play_samples_until(&mut self, samples: &[f32], rate: u32, stop: &StopFlag) {
            let Some(sink) = self.mixer() else { return };
            let (Some(ch), Some(rate)) = (NonZero::new(1), NonZero::new(rate)) else {
                return;
            };
            let data: Vec<rodio::Sample> = samples.iter().map(|&s| s as rodio::Sample).collect();
            let length = Duration::from_secs_f64(data.len() as f64 / f64::from(rate.get()));
            let player = rodio::Player::connect_new(sink.mixer());
            player.append(rodio::buffer::SamplesBuffer::new(ch, rate, data));
            wait(&player, stop, Some(length));
        }
    }
}

#[cfg(feature = "audio")]
pub use rodio_backend::RodioBackend;

/// The backend for this build: rodio with the feature `audio`, otherwise silence.
pub fn default_backend() -> Box<dyn AudioBackend> {
    #[cfg(feature = "audio")]
    return Box::new(RodioBackend::default());
    #[cfg(not(feature = "audio"))]
    Box::new(NullBackend)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Playing {
    None,
    LowPriority,
    HighPriority,
}

struct Entry {
    event: SoundEvent,
    setting: SoundSetting,
}

/// How long the end of the program waits for the sounds still queued (the program-end sound
/// among them); then the sound playing is stopped and the rest dropped.
pub const SHUTDOWN_WAIT: Duration = Duration::from_secs(8);

/// How long a stopped sound may take to end before the player thread is left behind.
const STOP_GRACE: Duration = Duration::from_millis(500);

/// How long after the last sound the output device is let go: an open one plays silence all the
/// time and keeps the computer from going to sleep. One that could not be opened is tried again
/// after that, it may be there by then (a headset plugged in).
const REST: Duration = Duration::from_secs(30);

/// Sounds that may wait behind the one playing; further ones are dropped. Events can come much
/// faster than sounds play (a remote station can cause one per received line).
pub const MAX_QUEUE: usize = 8;

/// What the caller and the player thread share.
struct State {
    queue: VecDeque<Entry>,
    /// A WAV file to play at once, before the queue (the test play of the settings).
    now: Option<PathBuf>,
    playing: Playing,
    /// No more sounds are taken; the thread ends once the queue is empty.
    closing: bool,
    /// The thread has ended.
    ended: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    stop: StopFlag,
    /// [`AudioBackend::available`], as of the start and after each sound and rest.
    available: AtomicBool,
    /// [`REST`]
    rest: Duration,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait_until<'a>(&self, s: MutexGuard<'a, State>, deadline: Instant) -> MutexGuard<'a, State> {
        let left = deadline.saturating_duration_since(Instant::now());
        self.changed.wait_timeout(s, left).map(|(s, _)| s).unwrap_or_else(|e| e.into_inner().0)
    }
}

/// The player: a queue and a thread that plays one sound after the other.
pub struct Sounds {
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl std::fmt::Debug for Sounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sounds").finish_non_exhaustive()
    }
}

impl Default for Sounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Sounds {
    pub fn new() -> Self {
        Self::with_backend(default_backend())
    }

    pub fn with_backend(backend: Box<dyn AudioBackend>) -> Self {
        Self::start(backend, REST)
    }

    fn start(backend: Box<dyn AudioBackend>, rest: Duration) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                queue: VecDeque::new(),
                now: None,
                playing: Playing::None,
                closing: false,
                ended: false,
            }),
            changed: Condvar::new(),
            stop: StopFlag::default(),
            available: AtomicBool::new(backend.available()),
            rest,
        });
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("sounds".into())
            .spawn(move || play_thread(&s, backend));
        let thread = match thread {
            Ok(t) => Some(t),
            Err(_) => {
                let mut s = shared.lock();
                s.closing = true;
                s.ended = true;
                None
            }
        };
        Self { shared, thread: Mutex::new(thread) }
    }

    /// Plays `event` for a connection with `call` (`None`: no connection). False if nothing is
    /// set up for it, there is no sound output, or it was dropped because another sound plays
    /// or too many wait (the answer of `//ring`).
    pub fn play_event(
        &self,
        event: SoundEvent,
        call: Option<&str>,
        src: &dyn SoundSettingsSource,
    ) -> bool {
        self.play(event, resolve(event, call, src))
    }

    /// Plays `event` with this setting.
    pub fn play(&self, event: SoundEvent, setting: SoundSetting) -> bool {
        if !setting.audible() {
            return false;
        }
        if !self.shared.available.load(Ordering::SeqCst) {
            return false;
        }
        let info = event.info();
        let mut s = self.shared.lock();
        if s.closing || s.queue.len() >= MAX_QUEUE {
            return false;
        }
        if info.parallel {
            let pl = s.playing;
            if !(pl == Playing::None || (pl == Playing::LowPriority && !info.low_priority)) {
                return false;
            }
        }
        s.queue.push_back(Entry { event, setting });
        self.shared.changed.notify_all();
        true
    }

    /// Plays the WAV file `path` at once: the sound playing now is cut off, the queued ones
    /// follow afterwards (the test play of the settings).
    pub fn play_now(&self, path: &Path) {
        let mut s = self.shared.lock();
        if s.closing {
            return;
        }
        s.now = Some(path.to_path_buf());
        self.shared.stop.set();
        self.shared.changed.notify_all();
    }

    /// Ends the player: the sounds still queued are played, for at most `limit` in all; then
    /// the sound playing is stopped and the others are dropped. Returns when the player thread
    /// has ended, or shortly after the limit if the sound does not stop (the thread is then
    /// left to end with the process). No sound is taken afterwards.
    pub fn shutdown(&self, limit: Duration) {
        let mut thread = self.thread.lock().unwrap_or_else(|e| e.into_inner());
        if thread.is_none() {
            // ended already, or left behind
            return;
        }
        let deadline = Instant::now() + limit;
        let mut s = self.shared.lock();
        s.closing = true;
        s.now = None;
        self.shared.changed.notify_all();
        while !s.ended && Instant::now() < deadline {
            s = self.shared.wait_until(s, deadline);
        }
        if !s.ended {
            s.queue.clear();
            self.shared.stop.set();
            let grace = Instant::now() + STOP_GRACE;
            while !s.ended && Instant::now() < grace {
                s = self.shared.wait_until(s, grace);
            }
        }
        let ended = s.ended;
        drop(s);
        if let Some(t) = thread.take().filter(|_| ended) {
            let _ = t.join();
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        self.shutdown(SHUTDOWN_WAIT);
    }
}

/// What the player thread plays next.
enum Job {
    Now(PathBuf),
    Queued(Entry),
}

fn play_thread(shared: &Shared, mut backend: Box<dyn AudioBackend>) {
    // a sound has played since the output was let go
    let mut used = false;
    loop {
        let job = {
            let mut s = shared.lock();
            let job = loop {
                if let Some(p) = s.now.take() {
                    break Job::Now(p);
                }
                if let Some(e) = s.queue.pop_front() {
                    break Job::Queued(e);
                }
                if s.closing {
                    s.ended = true;
                    s.playing = Playing::None;
                    shared.changed.notify_all();
                    return;
                }
                if !used {
                    s = shared.changed.wait(s).unwrap_or_else(|e| e.into_inner());
                    continue;
                }
                let (now, waited) =
                    shared.changed.wait_timeout(s, shared.rest).unwrap_or_else(|e| e.into_inner());
                s = now;
                if waited.timed_out() {
                    drop(s);
                    used = false;
                    backend.release();
                    shared.available.store(backend.available(), Ordering::SeqCst);
                    s = shared.lock();
                }
            };
            s.playing = match &job {
                Job::Queued(e) if e.event.info().low_priority => Playing::LowPriority,
                _ => Playing::HighPriority,
            };
            // a stop asked for before this sound was taken was meant for the one before
            shared.stop.clear();
            job
        };
        let stop = &shared.stop;
        match job {
            Job::Now(path) => {
                // (the user wants to hear it: tried again at once)
                if !backend.available() {
                    backend.release();
                }
                backend.play_wav_until(&path, stop)
            }
            Job::Queued(e) => match e.setting.signal {
                Signal::Wave
                    if !e.setting.wav_file.as_os_str().is_empty()
                        && e.setting.wav_file.exists() =>
                {
                    backend.play_wav_until(&e.setting.wav_file, stop)
                }
                Signal::PcSpeaker => backend.play_samples_until(
                    &synthesize(&pc_speaker_steps(e.event), TONE_RATE),
                    TONE_RATE,
                    stop,
                ),
                _ => {}
            },
        }
        shared.available.store(backend.available(), Ordering::SeqCst);
        used = true;
        shared.lock().playing = Playing::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::mpsc::{Receiver, Sender, SyncSender, channel};

    #[test]
    fn event_table() {
        for (i, e) in SoundEvent::ALL.iter().enumerate() {
            assert_eq!(e.id() as usize, i);
            assert_eq!(SoundEvent::from_id(i as u8), Some(*e));
        }
        assert_eq!(SoundEvent::from_id(20), None);
        assert!(SoundEvent::Ring.info().parallel);
        assert!(!SoundEvent::Ring.info().low_priority);
        assert!(SoundEvent::PgpValid.info().only_global);
        assert_eq!(Signal::from_number(3), Signal::Wave);
        assert_eq!(Signal::from_number(7), Signal::Undefined);
        assert_eq!(Announcement::from_number(-1), Announcement::Undefined);
    }

    #[test]
    fn defaults_are_built_in() {
        for (_, f) in DEFAULT_SOUNDS {
            let wav = default_wav(f).unwrap();
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
        }
        let d = default_settings(Path::new("snd"));
        assert_eq!(d.len(), 10);
        assert_eq!(d[0].0.id(), 1);
        assert_eq!(d[0].1.wav_file, Path::new("snd").join("Paxon Connected (outgoing).wav"));
        let ids: Vec<u8> = d.iter().map(|(e, _)| e.id()).collect();
        assert_eq!(ids, [1, 2, 4, 5, 6, 7, 8, 11, 14, 17]);
    }

    #[test]
    fn melodies() {
        assert_eq!(pc_speaker_steps(SoundEvent::Ring).len(), 24);
        assert_eq!(pc_speaker_steps(SoundEvent::PgpWrong).len(), 8);
        let s = synthesize(&[Step::Tone { hz: 1000, ms: 10 }, Step::Pause { ms: 10 }], 10000);
        assert_eq!(s.len(), 200);
        assert!(s[..100].iter().any(|&x| x > 0.2) && s[..100].iter().any(|&x| x < -0.2));
        assert!(s[100..].iter().all(|&x| x == 0.0));
        assert_eq!(s[0], 0.0);
    }

    struct Src {
        stations: HashMap<String, SoundSetting>,
        global: SoundSetting,
    }

    impl SoundSettingsSource for Src {
        fn station(&self, call: &str, _event: SoundEvent) -> Option<SoundSetting> {
            self.stations.get(call).cloned()
        }
        fn global(&self, _event: SoundEvent) -> SoundSetting {
            self.global.clone()
        }
    }

    fn wave(f: &str) -> SoundSetting {
        SoundSetting {
            signal: Signal::Wave,
            wav_file: f.into(),
            announcement: Announcement::Silence,
        }
    }

    #[test]
    fn station_settings_before_global() {
        let mut src = Src { stations: HashMap::new(), global: wave("global.wav") };
        assert_eq!(resolve(SoundEvent::ConnectedIn, Some("DL1ABC-3"), &src), wave("global.wav"));
        src.stations.insert("DL1ABC".into(), wave("base.wav"));
        assert_eq!(resolve(SoundEvent::ConnectedIn, Some("DL1ABC-3"), &src), wave("base.wav"));
        src.stations.insert("DL1ABC-3".into(), wave("ssid.wav"));
        assert_eq!(resolve(SoundEvent::ConnectedIn, Some("DL1ABC-3"), &src), wave("ssid.wav"));
        // only global events and calls without connection
        assert_eq!(resolve(SoundEvent::PgpValid, Some("DL1ABC-3"), &src), wave("global.wav"));
        assert_eq!(resolve(SoundEvent::ConnectedIn, None, &src), wave("global.wav"));
        // an undefined part comes from the global setting
        src.stations.insert(
            "DL1ABC-3".into(),
            SoundSetting {
                signal: Signal::Undefined,
                wav_file: "x".into(),
                announcement: Announcement::Cw,
            },
        );
        let s = resolve(SoundEvent::ConnectedIn, Some("DL1ABC-3"), &src);
        assert_eq!(
            (s.signal, s.wav_file.to_str(), s.announcement),
            (Signal::Wave, Some("global.wav"), Announcement::Cw)
        );
    }

    /// Backend that reports each sound and waits until the test lets it go on.
    struct Gate {
        started: SyncSender<String>,
        go: Arc<Mutex<Receiver<()>>>,
    }

    impl AudioBackend for Gate {
        fn play_wav(&mut self, path: &Path) {
            let _ = self.started.send(path.display().to_string());
            let _ = self.go.lock().unwrap().recv();
        }
        fn play_samples(&mut self, samples: &[f32], _rate: u32) {
            let _ = self.started.send(format!("pcspk {}", samples.len()));
            let _ = self.go.lock().unwrap().recv();
        }
    }

    #[test]
    fn frequent_events_are_dropped_while_playing() {
        let dir = std::env::temp_dir().join(format!("paxon-sounds-{}", std::process::id()));
        install_default_wavs(&dir).unwrap();
        let ring = dir.join("Paxon Ring.wav");
        let rx_wav = dir.join("Paxon Line Received (active).wav");
        let (started_tx, started) = std::sync::mpsc::sync_channel(10);
        let (go, go_rx) = channel();
        let sounds = Sounds::with_backend(Box::new(Gate {
            started: started_tx,
            go: Arc::new(Mutex::new(go_rx)),
        }));
        let w = |p: &Path| SoundSetting {
            signal: Signal::Wave,
            wav_file: p.into(),
            ..Default::default()
        };

        // silence and undefined play nothing
        assert!(!sounds.play(SoundEvent::Ring, SoundSetting::default()));
        // a low-priority sound plays
        assert!(sounds.play(SoundEvent::RxActive, w(&rx_wav)));
        assert!(started.recv().unwrap().ends_with("(active).wav"));
        // meanwhile: another low-priority parallel event is dropped, a high-priority one queued
        assert!(!sounds.play(SoundEvent::RxInactive, w(&rx_wav)));
        assert!(sounds.play(SoundEvent::Ring, w(&ring)));
        go.send(()).unwrap();
        assert!(started.recv().unwrap().ends_with("Ring.wav"));
        // while a high-priority sound plays, parallel events are dropped, others queued
        assert!(!sounds.play(SoundEvent::Ring, w(&ring)));
        assert!(sounds.play(
            SoundEvent::ConnectedIn,
            SoundSetting { signal: Signal::PcSpeaker, ..Default::default() }
        ));
        go.send(()).unwrap();
        assert_eq!(
            started.recv().unwrap(),
            format!("pcspk {}", TONE_RATE as usize * 160 / 1000 + TONE_RATE as usize * 160 / 1000)
        );
        go.send(()).unwrap();
        drop(sounds);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Backend whose sounds last until the test lets them end or they are stopped; reports the
    /// start and how each one ended.
    struct Endless {
        log: SyncSender<String>,
        go: Arc<Mutex<Receiver<()>>>,
    }

    impl Endless {
        fn run(&mut self, name: String, stop: &StopFlag) {
            let _ = self.log.send(format!("start {name}"));
            loop {
                if stop.is_set() {
                    let _ = self.log.send(format!("stopped {name}"));
                    return;
                }
                if self.go.lock().unwrap().try_recv().is_ok() {
                    let _ = self.log.send(format!("ended {name}"));
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    impl AudioBackend for Endless {
        fn play_wav(&mut self, _path: &Path) {
            unreachable!("the player stops its sounds")
        }
        fn play_samples(&mut self, _samples: &[f32], _rate: u32) {
            unreachable!("the player stops its sounds")
        }
        fn play_wav_until(&mut self, path: &Path, stop: &StopFlag) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            self.run(name, stop)
        }
        fn play_samples_until(&mut self, _samples: &[f32], _rate: u32, stop: &StopFlag) {
            self.run("pcspk".into(), stop)
        }
    }

    fn endless() -> (Sounds, Receiver<String>, Sender<()>) {
        let (log_tx, log) = std::sync::mpsc::sync_channel(20);
        let (go, go_rx) = channel();
        let sounds = Sounds::with_backend(Box::new(Endless {
            log: log_tx,
            go: Arc::new(Mutex::new(go_rx)),
        }));
        (sounds, log, go)
    }

    fn tone() -> SoundSetting {
        SoundSetting { signal: Signal::PcSpeaker, ..Default::default() }
    }

    #[test]
    fn play_now_cuts_off_the_sound_playing() {
        let (sounds, log, go) = endless();
        assert!(sounds.play(SoundEvent::ConnectedIn, tone()));
        assert_eq!(log.recv().unwrap(), "start pcspk");
        assert!(sounds.play(SoundEvent::Disconnected, tone()));
        // the test sound plays at once, before the one queued; that one follows
        sounds.play_now(Path::new("test.wav"));
        assert_eq!(log.recv().unwrap(), "stopped pcspk");
        assert_eq!(log.recv().unwrap(), "start test.wav");
        // a second test play cuts off the first one
        sounds.play_now(Path::new("other.wav"));
        assert_eq!(log.recv().unwrap(), "stopped test.wav");
        assert_eq!(log.recv().unwrap(), "start other.wav");
        go.send(()).unwrap();
        assert_eq!(log.recv().unwrap(), "ended other.wav");
        assert_eq!(log.recv().unwrap(), "start pcspk");
        go.send(()).unwrap();
        assert_eq!(log.recv().unwrap(), "ended pcspk");
        drop(sounds);
    }

    #[test]
    fn shutdown_plays_what_is_queued_within_the_limit() {
        // the queued sounds play to their end within the limit, the program-end sound last
        let (sounds, log, go) = endless();
        assert!(sounds.play(SoundEvent::Disconnected, tone()));
        assert!(sounds.play(SoundEvent::ProgramEnd, tone()));
        go.send(()).unwrap();
        go.send(()).unwrap();
        sounds.shutdown(Duration::from_secs(20));
        let played: Vec<String> = log.try_iter().collect();
        assert_eq!(played, ["start pcspk", "ended pcspk", "start pcspk", "ended pcspk"]);
        // afterwards nothing is taken
        assert!(!sounds.play(SoundEvent::Ring, tone()));
        sounds.play_now(Path::new("test.wav"));
        assert!(log.try_recv().is_err());
        drop(sounds);

        // when the limit runs out the sound playing is stopped and the others are dropped
        let (sounds, log, _go) = endless();
        assert!(sounds.play(SoundEvent::Disconnected, tone()));
        assert!(sounds.play(SoundEvent::ProgramEnd, tone()));
        assert_eq!(log.recv().unwrap(), "start pcspk");
        let t = Instant::now();
        sounds.shutdown(Duration::from_millis(50));
        assert!(t.elapsed() < Duration::from_secs(5));
        let played: Vec<String> = log.try_iter().collect();
        assert_eq!(played, ["stopped pcspk"]);
        // the second call (and the drop) return at once
        sounds.shutdown(SHUTDOWN_WAIT);
        drop(sounds);
    }

    #[test]
    fn shutdown_leaves_a_sound_behind_that_does_not_stop() {
        let (started_tx, started) = std::sync::mpsc::sync_channel(10);
        let (go, go_rx) = channel();
        let sounds = Sounds::with_backend(Box::new(Gate {
            started: started_tx,
            go: Arc::new(Mutex::new(go_rx)),
        }));
        assert!(sounds.play(SoundEvent::Ring, tone()));
        assert!(started.recv().unwrap().starts_with("pcspk"));
        let t = Instant::now();
        sounds.shutdown(Duration::from_millis(20));
        assert!(t.elapsed() < Duration::from_secs(5));
        drop(sounds);
        // the thread left behind ends once its sound does
        go.send(()).unwrap();
    }

    /// A WAV file of `format` (fmt chunk without the RIFF framing) and `data`.
    #[cfg(feature = "audio")]
    fn wav_file(fmt: &[u8], data: &[u8]) -> Vec<u8> {
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&((4 + 8 + fmt.len() + 8 + data.len()) as u32).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        w.extend_from_slice(fmt);
        w.extend_from_slice(b"data");
        w.extend_from_slice(&(data.len() as u32).to_le_bytes());
        w.extend_from_slice(data);
        w
    }

    /// fmt chunk: tag, channels, rate, bytes per second, block align, bits, extra bytes.
    #[cfg(feature = "audio")]
    fn fmt_chunk(tag: u16, rate: u32, block: u16, extra: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend_from_slice(&tag.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&rate.to_le_bytes());
        f.extend_from_slice(&(rate / 2).to_le_bytes());
        f.extend_from_slice(&block.to_le_bytes());
        f.extend_from_slice(&4u16.to_le_bytes());
        f.extend_from_slice(&(extra.len() as u16).to_le_bytes());
        f.extend_from_slice(extra);
        f
    }

    /// The samples of a WAV file as the player decodes it (no audio device needed).
    #[cfg(feature = "audio")]
    fn decoded(name: &str, bytes: &[u8]) -> Vec<rodio::Sample> {
        let dir = std::env::temp_dir().join(format!("paxon-adpcm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        let samples: Vec<rodio::Sample> =
            rodio_backend::decode(&path).expect("decodable").collect();
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
        samples
    }

    #[cfg(feature = "audio")]
    #[test]
    fn adpcm_wav_files_are_decoded() {
        // IMA ADPCM: 256-byte blocks of a 4-byte header and 505 samples
        let per_block = (256 - 4) * 2 + 1;
        let fmt = fmt_chunk(0x11, 8000, 256, &(per_block as u16).to_le_bytes());
        let mut data = Vec::new();
        for _ in 0..2 {
            data.extend_from_slice(&[0, 0, 40, 0]);
            data.extend((0..252).map(|i| if i % 8 < 4 { 0x77 } else { 0xFF }));
        }
        let ima = decoded("ima.wav", &wav_file(&fmt, &data));
        assert_eq!(ima.len(), 2 * per_block);
        assert!(ima.iter().any(|&s| s > 0.01) && ima.iter().any(|&s| s < -0.01));

        // Microsoft ADPCM: 7-byte block header, two samples in it and 2 per byte after it
        let per_block = (256 - 7) * 2 + 2;
        let coefs: [(i16, i16); 7] =
            [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
        let mut extra = Vec::new();
        extra.extend_from_slice(&(per_block as u16).to_le_bytes());
        extra.extend_from_slice(&7u16.to_le_bytes());
        for (a, b) in coefs {
            extra.extend_from_slice(&a.to_le_bytes());
            extra.extend_from_slice(&b.to_le_bytes());
        }
        let fmt = fmt_chunk(0x02, 8000, 256, &extra);
        let mut data = Vec::new();
        for _ in 0..2 {
            data.push(0);
            data.extend_from_slice(&256i16.to_le_bytes());
            data.extend_from_slice(&(-1600i16).to_le_bytes());
            data.extend_from_slice(&(-1600i16).to_le_bytes());
            // steps of +4 and -4 deltas with the delta kept about the same
            data.extend((0..249).map(|i| [0x40, 0x40, 0x40, 0x00, 0xC0, 0xC0, 0xC0, 0x00][i % 8]));
        }
        let ms = decoded("ms.wav", &wav_file(&fmt, &data));
        assert_eq!(ms.len(), 2 * per_block);
        assert!(ms.iter().any(|&s| s > 0.01) && ms.iter().any(|&s| s < -0.01));
    }

    /// TR-13 (a): events that come faster than sounds play do not pile up.
    #[test]
    fn the_queue_is_limited() {
        let (sounds, log, go) = endless();
        assert!(sounds.play(SoundEvent::TransferError, tone()));
        assert_eq!(log.recv().unwrap(), "start pcspk");
        let taken = (0..1000).filter(|_| sounds.play(SoundEvent::TransferError, tone())).count();
        assert_eq!(taken, MAX_QUEUE);
        // once one has played there is room for one more
        go.send(()).unwrap();
        assert_eq!(log.recv().unwrap(), "ended pcspk");
        assert_eq!(log.recv().unwrap(), "start pcspk");
        assert!(sounds.play(SoundEvent::TransferError, tone()));
        assert!(!sounds.play(SoundEvent::TransferError, tone()));
        sounds.shutdown(Duration::from_millis(20));
    }

    /// Backend that loses its device with the first sound.
    struct Failing(Arc<AtomicBool>);

    impl AudioBackend for Failing {
        fn play_wav(&mut self, _path: &Path) {}
        fn play_samples(&mut self, _samples: &[f32], _rate: u32) {
            self.0.store(true, Ordering::SeqCst);
        }
        fn available(&self) -> bool {
            !self.0.load(Ordering::SeqCst)
        }
    }

    /// TR-13 (b): without sound output nothing is taken, so `//ring` does not claim to ring.
    #[test]
    fn play_tells_when_there_is_no_output() {
        let sounds = Sounds::with_backend(Box::new(NullBackend));
        assert!(!sounds.play(SoundEvent::Ring, tone()));
        drop(sounds);

        // an output that fails with the first sound: that one was taken, later ones are not
        let failed = Arc::new(AtomicBool::new(false));
        let sounds = Sounds::with_backend(Box::new(Failing(failed.clone())));
        assert!(sounds.play(SoundEvent::ConnectedIn, tone()));
        let t = Instant::now();
        while sounds.shared.available.load(Ordering::SeqCst) {
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!sounds.play(SoundEvent::ConnectedIn, tone()));
    }

    /// Backend whose device may be missing; once it was, it stays without output until
    /// released. Tells what it plays.
    struct Pluggable {
        plugged: Arc<AtomicBool>,
        failed: bool,
        log: Sender<&'static str>,
    }

    impl Pluggable {
        fn sounds(rest: Duration) -> (Sounds, Arc<AtomicBool>, Receiver<&'static str>) {
            let plugged = Arc::new(AtomicBool::new(false));
            let (log, played) = channel();
            let backend = Pluggable { plugged: plugged.clone(), failed: false, log };
            (Sounds::start(Box::new(backend), rest), plugged, played)
        }

        fn output(&mut self, what: &'static str) {
            self.failed |= !self.plugged.load(Ordering::SeqCst);
            let _ = self.log.send(if self.failed { "nothing" } else { what });
        }
    }

    impl AudioBackend for Pluggable {
        fn play_wav(&mut self, _path: &Path) {
            self.output("wav");
        }
        fn play_samples(&mut self, _samples: &[f32], _rate: u32) {
            self.output("samples");
        }
        fn available(&self) -> bool {
            !self.failed
        }
        fn release(&mut self) {
            self.failed = false;
        }
    }

    const SOON: Duration = Duration::from_secs(10);

    /// A device plugged in after a sound found none is used: after a rest, for the test play
    /// of the settings at once.
    #[test]
    fn an_output_that_was_missing_is_tried_again() {
        let (sounds, plugged, played) = Pluggable::sounds(Duration::from_millis(20));
        assert!(sounds.play(SoundEvent::ConnectedIn, tone()));
        assert_eq!(played.recv_timeout(SOON), Ok("nothing"));
        plugged.store(true, Ordering::SeqCst);
        let t = Instant::now();
        loop {
            sounds.play(SoundEvent::ConnectedIn, tone());
            if played.recv_timeout(Duration::from_millis(100)) == Ok("samples") {
                break;
            }
            assert!(t.elapsed() < SOON, "no sound");
        }

        let (sounds, plugged, played) = Pluggable::sounds(Duration::from_secs(3600));
        sounds.play_now(Path::new("test.wav"));
        assert_eq!(played.recv_timeout(SOON), Ok("nothing"));
        plugged.store(true, Ordering::SeqCst);
        sounds.play_now(Path::new("test.wav"));
        assert_eq!(played.recv_timeout(SOON), Ok("wav"));
    }

    /// Backend that tells its sounds and when its device is let go.
    struct Releasing(Sender<&'static str>);

    impl AudioBackend for Releasing {
        fn play_wav(&mut self, _path: &Path) {}
        fn play_samples(&mut self, _samples: &[f32], _rate: u32) {
            let _ = self.0.send("sound");
        }
        fn release(&mut self) {
            let _ = self.0.send("released");
        }
    }

    /// The output device is let go once when nothing has played for a while.
    #[test]
    fn the_output_is_let_go_after_the_last_sound() {
        let (log, told) = channel();
        let sounds = Sounds::start(Box::new(Releasing(log)), Duration::from_millis(20));
        for _ in 0..2 {
            assert!(sounds.play(SoundEvent::ConnectedIn, tone()));
            assert_eq!(told.recv_timeout(SOON), Ok("sound"));
            assert_eq!(told.recv_timeout(SOON), Ok("released"));
            assert!(told.recv_timeout(Duration::from_millis(100)).is_err());
        }
    }

    /// TR-13 (c): waiting for the end of a sound has a deadline.
    #[test]
    fn waiting_for_a_sound_ends() {
        let stop = StopFlag::default();
        let t = Instant::now();
        assert!(!wait_while(|| true, &stop, Duration::from_millis(30)));
        assert!(t.elapsed() >= Duration::from_millis(30));
        assert!(wait_while(|| false, &stop, Duration::ZERO));
        stop.set();
        assert!(!wait_while(|| true, &stop, Duration::from_secs(3600)));
        assert_eq!(play_limit(Some(Duration::from_secs(4))), Duration::from_secs(10));
        assert!(play_limit(None) >= Duration::from_secs(60));
    }

    #[test]
    fn default_backend_never_fails() {
        // without a device (CI) or without the feature the player starts as well; nothing is
        // played, so the tests stay silent
        let sounds = Sounds::new();
        drop(sounds);
    }
}
