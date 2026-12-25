//! Bounded wait for a device thread that has been asked to end.
//!
//! The owner waits as long as the thread shows progress: up to [`CloseLimits::idle`] after the
//! last sign of it, [`CloseLimits::total`] at most. A thread that does not end in time is left
//! running (a thread cannot be killed): the owner goes on, the thread drops what it holds when
//! it ends on its own. Its later events are stale; the receivers tell them apart (the core by
//! the generation of the port).
//!
//! Signs of progress are the steps of the teardown: every link disconnected, every deinit
//! command sent. A teardown that disconnects many links one after the other may thus take
//! longer than the idle limit, but not one that hangs.

use std::fmt;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long the owner waits for a device thread to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloseLimits {
    /// Without a sign of progress.
    pub idle: Duration,
    /// In total.
    pub total: Duration,
}

impl Default for CloseLimits {
    fn default() -> Self {
        CloseLimits { idle: Duration::from_secs(8), total: Duration::from_secs(60) }
    }
}

/// Set by the owner of the thread to end the loop; the thread reports the progress of its
/// teardown back ([`Progress`]).
#[derive(Debug, Default)]
pub struct StopFlags {
    stop: AtomicBool,
    keep_links: AtomicBool,
    /// When the stop came first.
    stopped_at: OnceLock<Instant>,
    progress: Progress,
}

impl StopFlags {
    pub fn stop(&self, keep_links: bool) {
        self.keep_links.store(keep_links, Ordering::SeqCst);
        let _ = self.stopped_at.set(Instant::now());
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// When the thread was asked to end; None while it runs on.
    pub fn stopped_at(&self) -> Option<Instant> {
        self.stopped_at.get().copied()
    }

    pub fn keep_links(&self) -> bool {
        self.keep_links.load(Ordering::SeqCst)
    }

    /// Stops the thread and waits for it within `limits`; false when it was left running.
    pub fn stop_and_join(
        &self,
        thread: JoinHandle<()>,
        keep_links: bool,
        limits: CloseLimits,
    ) -> bool {
        self.stop(keep_links);
        join_bounded(thread, &self.progress, limits)
    }

    /// A step of the teardown is done.
    pub fn alive(&self) {
        self.progress.alive();
    }

    /// The owner has stopped waiting: skip the rest of the teardown.
    pub fn abandoned(&self) -> bool {
        self.progress.abandoned()
    }
}

/// The last sign of progress of a device thread, and whether its owner has stopped waiting.
pub struct Progress {
    base: Instant,
    /// Milliseconds after `base`.
    last: AtomicU64,
    abandoned: AtomicBool,
}

impl Default for Progress {
    fn default() -> Self {
        Progress {
            base: Instant::now(),
            last: AtomicU64::new(0),
            abandoned: AtomicBool::new(false),
        }
    }
}

impl fmt::Debug for Progress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Progress")
            .field("idle", &self.idle())
            .field("abandoned", &self.abandoned())
            .finish()
    }
}

impl Progress {
    /// The thread has done a step of its teardown.
    pub fn alive(&self) {
        let ms = u64::try_from(self.base.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.last.store(ms, Ordering::SeqCst);
    }

    /// Time since the last sign of progress.
    pub fn idle(&self) -> Duration {
        self.base.elapsed().saturating_sub(Duration::from_millis(self.last.load(Ordering::SeqCst)))
    }

    /// The owner has stopped waiting: the thread should skip what is left of its teardown,
    /// so that it ends soon and frees the port.
    pub fn abandoned(&self) -> bool {
        self.abandoned.load(Ordering::SeqCst)
    }

    fn abandon(&self) {
        self.abandoned.store(true, Ordering::SeqCst);
    }
}

/// Waits for `thread` to end within `limits`; true when it has ended. Otherwise the thread is
/// left running and marked abandoned in `progress`.
pub fn join_bounded(thread: JoinHandle<()>, progress: &Progress, limits: CloseLimits) -> bool {
    let start = Instant::now();
    progress.alive();
    let mut pause = Duration::from_millis(1);
    loop {
        if thread.is_finished() {
            let _ = thread.join();
            return true;
        }
        if progress.idle() >= limits.idle || start.elapsed() >= limits.total {
            progress.abandon();
            return false;
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    }
}

/// The owner's side of a device thread: the channel of its commands, its stop flags and the
/// bounded wait for its end. Dropping it closes the thread (without keeping links).
pub struct Handle<C> {
    /// The thread's name, for the log ([`crate::trace`]).
    name: String,
    tx: Sender<C>,
    flags: Arc<StopFlags>,
    thread: Option<JoinHandle<()>>,
    limits: CloseLimits,
}

impl<C: Send + 'static> Handle<C> {
    /// Starts the thread `name`; `run` gets `sink` (where the device reports), the commands
    /// and the stop flags. When the system starts no thread, `failed` gets `sink` back with
    /// the error, to report it as the device would, and the handle has no thread.
    pub fn spawn<S: Send + 'static>(
        name: String,
        sink: S,
        run: impl FnOnce(S, Receiver<C>, Arc<StopFlags>) + Send + 'static,
        failed: impl FnOnce(S, io::Error),
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        Self::spawn_on(tx, rx, name, sink, run, failed)
    }

    /// As [`Handle::spawn`], on a channel of the caller's: threads of the device (a reader)
    /// may feed it as well.
    pub fn spawn_on<S: Send + 'static>(
        tx: Sender<C>,
        rx: Receiver<C>,
        name: String,
        sink: S,
        run: impl FnOnce(S, Receiver<C>, Arc<StopFlags>) + Send + 'static,
        failed: impl FnOnce(S, io::Error),
    ) -> Self {
        let flags = Arc::new(StopFlags::default());
        let thread_flags = Arc::clone(&flags);
        // the sink follows once the thread runs: a thread that does not start gives it back
        let (sink_tx, sink_rx) = mpsc::channel();
        let started = thread::Builder::new().name(name.clone()).spawn(move || {
            if let Ok(sink) = sink_rx.recv() {
                run(sink, rx, thread_flags);
            }
        });
        let thread = match started {
            Ok(thread) => {
                let _ = sink_tx.send(sink);
                Some(thread)
            }
            Err(e) => {
                failed(sink, e);
                None
            }
        };
        Handle { name, tx, flags, thread, limits: CloseLimits::default() }
    }

    /// Hands a command to the thread; false when it has ended.
    pub fn send(&self, command: C) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished()) && self.tx.send(command).is_ok()
    }

    /// How long [`Handle::close`] waits for the thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.limits = limits;
    }

    /// Stops the thread and waits for it within the limits; false when it was left running.
    pub fn close(&mut self, keep_links: bool) -> bool {
        match self.thread.take() {
            Some(t) => self.stop_and_join(t, keep_links),
            None => true,
        }
    }

    /// As [`Handle::close`] for a thread that waits for commands: `wake` follows the commands
    /// handed over before, so that the thread sees the stop once it has done them.
    pub fn close_waking(&mut self, wake: C) -> bool {
        if self.thread.is_some() {
            self.flags.stop(false);
            let _ = self.tx.send(wake);
        }
        self.close(false)
    }
}

impl<C> Handle<C> {
    /// [`StopFlags::stop_and_join`] with its start and its end in the log ([`crate::trace`]).
    fn stop_and_join(&self, thread: JoinHandle<()>, keep_links: bool) -> bool {
        let begun = Instant::now();
        crate::trace::step(&format!("{}: wird beendet", self.name));
        let ended = self.flags.stop_and_join(thread, keep_links, self.limits);
        let ms = begun.elapsed().as_millis();
        crate::trace::step(&if ended {
            format!("{}: beendet nach {ms} ms", self.name)
        } else {
            format!("{}: nach {ms} ms aufgegeben, der Thread läuft weiter", self.name)
        });
        ended
    }
}

impl<C> Drop for Handle<C> {
    fn drop(&mut self) {
        if let Some(t) = self.thread.take() {
            self.stop_and_join(t, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(idle: u64, total: u64) -> CloseLimits {
        CloseLimits { idle: Duration::from_millis(idle), total: Duration::from_millis(total) }
    }

    #[test]
    fn ended_thread_is_joined() {
        let p = Progress::default();
        let t = thread::spawn(|| thread::sleep(Duration::from_millis(30)));
        assert!(join_bounded(t, &p, limits(1000, 2000)));
        assert!(!p.abandoned());
    }

    #[test]
    fn hanging_thread_is_left_after_idle_limit() {
        let p = Arc::new(Progress::default());
        let seen = Arc::clone(&p);
        let t = thread::spawn(move || {
            while !seen.abandoned() {
                thread::sleep(Duration::from_millis(5));
            }
        });
        let begun = Instant::now();
        assert!(!join_bounded(t, &p, limits(150, 5000)));
        let waited = begun.elapsed();
        assert!(waited >= Duration::from_millis(150) && waited < Duration::from_secs(2));
        assert!(p.abandoned());
    }

    #[test]
    fn progress_extends_the_wait_up_to_the_total() {
        let p = Arc::new(Progress::default());
        let seen = Arc::clone(&p);
        // a step every 50 ms, each well within the idle limit (also on a busy computer), all
        // together beyond it
        let t = thread::spawn(move || {
            for _ in 0..30 {
                thread::sleep(Duration::from_millis(50));
                seen.alive();
            }
        });
        assert!(join_bounded(t, &p, limits(1000, 20_000)));

        let seen = Arc::clone(&p);
        let t = thread::spawn(move || {
            while !seen.abandoned() {
                thread::sleep(Duration::from_millis(20));
                seen.alive();
            }
        });
        let begun = Instant::now();
        assert!(!join_bounded(t, &p, limits(200, 400)));
        assert!(begun.elapsed() >= Duration::from_millis(400));
    }
}
