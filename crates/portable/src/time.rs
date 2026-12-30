//! `std::time`, in a browser with its clocks.

#[cfg(not(target_family = "wasm"))]
pub use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_family = "wasm")]
pub use web_time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `time` as std has it, for crates that take only that.
pub fn to_std(time: SystemTime) -> std::time::SystemTime {
    #[cfg(not(target_family = "wasm"))]
    return time;
    #[cfg(target_family = "wasm")]
    web_time::web::SystemTimeExt::to_std(time)
}

/// The time `time` of std.
pub fn from_std(time: std::time::SystemTime) -> SystemTime {
    #[cfg(not(target_family = "wasm"))]
    return time;
    #[cfg(target_family = "wasm")]
    <SystemTime as web_time::web::SystemTimeExt>::from_std(time)
}
