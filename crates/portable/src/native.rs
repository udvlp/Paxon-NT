//! On a system: std.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::Builder;
use std::time::Duration;

/// `std::fs`, and what a path has as methods there.
pub mod fs {
    use std::path::Path;

    pub use std::fs::*;

    pub fn is_file(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_file()
    }

    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_dir()
    }

    /// Whether there is something at `path` (a path that cannot be looked at: no).
    pub fn is_there(path: impl AsRef<Path>) -> bool {
        path.as_ref().exists()
    }
}

/// The folder for temporary files.
pub fn temp_dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

/// The number of this process.
pub fn process_id() -> u32 {
    std::process::id()
}

/// Runs `job` beside the window, in a thread named `name`.
pub fn work(name: &str, job: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    Builder::new().name(name.into()).spawn(job).map(drop)
}

/// Runs `job` after `time`, in a thread of its own.
pub fn after(time: Duration, job: impl FnOnce() + Send + 'static) {
    let _ = work("after", move || {
        std::thread::sleep(time);
        job();
    });
}

/// Something done again and again until this is dropped.
pub struct Every(Arc<AtomicBool>);

impl Every {
    /// Calls `tick` every `interval`, from a thread named `name`; None if it cannot start.
    pub fn start(
        name: &str,
        interval: Duration,
        tick: impl Fn() + Send + 'static,
    ) -> Option<Every> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let ticks = move || {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(interval);
                tick();
            }
        };
        work(name, ticks).ok()?;
        Some(Every(stop))
    }
}

impl Drop for Every {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
