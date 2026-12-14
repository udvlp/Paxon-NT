//! The steps of closing a device, for the program's log. A serial driver that hangs in the
//! kernel while a port is closed keeps the process alive (it cannot be ended, not even in the
//! Task Manager) and the port taken until Windows restarts; the last step in the log tells
//! where it stopped. The program sets the writer once ([`set_writer`]); without it the steps
//! go nowhere.

use std::sync::OnceLock;

static WRITER: OnceLock<fn(&str)> = OnceLock::new();

/// From now on the steps go to `writer` (the program's log).
pub fn set_writer(writer: fn(&str)) {
    let _ = WRITER.set(writer);
}

/// A step of closing a device.
pub fn step(text: &str) {
    if let Some(w) = WRITER.get() {
        w(text);
    }
}
