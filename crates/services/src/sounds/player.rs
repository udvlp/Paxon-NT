//! The player: a queue and a thread that plays one sound after the other.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

use portable::time::{Duration, Instant};

use super::{
    AudioBackend, Signal, SoundEvent, SoundSetting, SoundSettingsSource, StopFlag, TONE_RATE,
    default_backend, pc_speaker_steps, resolve, synthesize,
};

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

pub(super) struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    stop: StopFlag,
    /// [`AudioBackend::available`], as of the start and after each sound and rest.
    pub(super) available: AtomicBool,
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
    pub(super) shared: Arc<Shared>,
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

    pub(super) fn start(backend: Box<dyn AudioBackend>, rest: Duration) -> Self {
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
