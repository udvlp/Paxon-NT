//! UDP ports for the tests of this crate, also those inside it, and of `paxon-core`.

use std::net::UdpSocket;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, Ordering};

/// Ports for one test program.
const EACH: u16 = 100;
/// The ranges start here: below the ports all systems give away by themselves.
const FIRST: u16 = 10_000;
const RANGES: u16 = 200;

/// A port nobody has, and that no other test gets: not one the system gives away, for it could
/// give it to somebody else as well until it is opened, or after it is closed.
pub fn free_port() -> u16 {
    // (the first port of a range is held as long as the program runs: the range is taken)
    static RANGE: OnceLock<(UdpSocket, u16)> = OnceLock::new();
    static NEXT: AtomicU16 = AtomicU16::new(1);
    let (_, first) = RANGE.get_or_init(|| {
        let begin = (std::process::id() % u32::from(RANGES)) as u16;
        let mut ranges = (0..RANGES).map(|i| FIRST + (begin + i) % RANGES * EACH);
        let taken = ranges.find_map(|p| Some((UdpSocket::bind(("0.0.0.0", p)).ok()?, p)));
        taken.expect("no free range of ports")
    });
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        assert!(n < EACH, "no free port");
        // (Windows gives a port out on all addresses although a program has it on 127.0.0.1,
        // and that one gets the datagrams then)
        let free = |ip: &str| UdpSocket::bind((ip, first + n)).is_ok();
        if free("0.0.0.0") && free("127.0.0.1") {
            return first + n;
        }
    }
}
