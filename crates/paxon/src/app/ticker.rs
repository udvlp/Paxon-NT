//! A thread that wakes the event loop at intervals, for what the core is asked for again and
//! again while a window shows it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The thread; it ends when this is dropped.
pub(super) struct Ticker(Arc<AtomicBool>);

impl Ticker {
    /// Calls `wake` every `interval`; None if the thread cannot start.
    pub(super) fn start(
        name: &str,
        interval: Duration,
        wake: impl Fn() + Send + 'static,
    ) -> Option<Ticker> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let ticks = move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(interval);
                wake();
            }
        };
        std::thread::Builder::new().name(name.into()).spawn(ticks).ok()?;
        Some(Ticker(stop))
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
