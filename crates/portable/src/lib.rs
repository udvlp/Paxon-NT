//! What the window needs of the system and a browser does not have, under the names of std:
//! [`time`], [`fs`], and work beside the window ([`work`], [`after`], [`Every`]).
//!
//! On a system these are std's own. In a browser (`wasm32-unknown-unknown`) std compiles, but
//! `Instant::now` panics, files do not open and threads do not start. There the time is the
//! browser's, the files are in memory (those of the settings in its local storage), and work
//! runs in the page's only thread once the event at hand is over.

pub mod time;

#[cfg(not(target_family = "wasm"))]
mod native;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
pub use native::{Every, after, fs, process_id, temp_dir, work};
#[cfg(target_family = "wasm")]
pub use web::{Every, after, fs, on_gesture, process_id, spawn, take_in, temp_dir, was_used, work};

/// Files in memory, as the browser has them; without a browser for the tests.
#[cfg(any(test, target_family = "wasm"))]
mod memory;
