//! The time as the core gets it: the core reads no clock itself. Whoever drives it (the core
//! thread, a test) says what time it is with every call.

use std::time::{Duration, Instant};

use jiff::civil::DateTime;

/// One moment: on the monotonic clock for the timers, and as date and time of day for the
/// timestamp lines.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Now {
    pub at: Instant,
    pub wall: DateTime,
    /// The time in UTC (the times of the console lines).
    pub utc: jiff::Timestamp,
}

impl Now {
    /// The clocks of the system.
    pub fn system() -> Now {
        let z = jiff::ZonedDateTime::now();
        Now { at: Instant::now(), wall: z.datetime(), utc: z.timestamp() }
    }

    /// The moment `d` later on both clocks (a virtual clock that is moved by hand).
    pub fn after(self, d: Duration) -> Now {
        Now {
            at: self.at + d,
            wall: self.wall.checked_add(d).unwrap_or(self.wall),
            utc: self.utc.checked_add(d).unwrap_or(self.utc),
        }
    }
}
