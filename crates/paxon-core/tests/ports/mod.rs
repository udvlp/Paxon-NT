//! UDP ports for the cores of the tests.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicU32, Ordering};

/// A port nobody has, and that no other test gets: not one the system gives away (macOS picks
/// them at random), for it could go to somebody else until the core opens it.
pub fn free_port() -> u16 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    // below the ports of all systems for that; another range for each test program
    let first = 10_000 + std::process::id() % 200 * 100;
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        assert!(n < 100, "no free port");
        let port = (first + n) as u16;
        if UdpSocket::bind(("0.0.0.0", port)).is_ok() {
            return port;
        }
    }
}
