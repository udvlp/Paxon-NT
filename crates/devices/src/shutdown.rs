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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;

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
        // a step every 50 ms, each well within the idle limit
        let t = thread::spawn(move || {
            for _ in 0..8 {
                thread::sleep(Duration::from_millis(50));
                seen.alive();
            }
        });
        assert!(join_bounded(t, &p, limits(200, 5000)));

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
