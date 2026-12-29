//! The relay's limits against abuse: its settings, the throttle of a session and the counts per
//! address.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::protocol::MAX_FRAME;

/// The limits of the relay; every value is a setting (`[limits]` of the settings file).
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Sessions of one core at a time (waiting ones included).
    pub sessions_per_core: usize,
    /// The longest binary message, in bytes.
    pub max_frame: usize,
    /// Bytes per second a session passes in each direction (0: no limit); 32000 is 256 kbit/s.
    /// Here and for the day a message counts 64 bytes more than it has.
    pub session_bytes_per_second: u64,
    /// Bytes per core and day (UTC), both directions of all its sessions (0: no limit).
    pub core_bytes_per_day: u64,
    /// Notifications per core and day (UTC); more are dropped.
    pub core_pushes_per_day: u32,
    /// A session ends when nothing passed for this long.
    pub session_idle_ms: u64,
    /// A control connection ends when nothing (pings included) came for this long.
    pub core_idle_ms: u64,
    /// The time for the first message on a new connection, and for a peer to take what the
    /// relay says to it.
    pub handshake_ms: u64,
    /// The time the core has to open the data connection for a waiting client.
    pub pairing_ms: u64,
    /// The window of the counts per address.
    pub window_ms: u64,
    /// Failed attempts per address and window, of cores (wrong signature, unknown session)
    /// and apart of clients (unknown ticket; a core offline is none); then the cores or the
    /// clients of the address are refused until the window ends.
    pub failures_per_ip: u32,
    /// Logins of cores per address and window.
    pub logins_per_ip: u32,
    /// Cores logged in from one address at a time.
    pub cores_per_ip: usize,
    /// Ticket hashes one core may name.
    pub tickets_per_core: usize,
    /// Connections at a time, all kinds.
    pub connections: usize,
    /// Connections of one address at a time that have not yet said what they want (their
    /// first message).
    pub opening_per_ip: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            sessions_per_core: 8,
            max_frame: MAX_FRAME,
            session_bytes_per_second: 32_000,
            core_bytes_per_day: 200_000_000,
            core_pushes_per_day: 500,
            session_idle_ms: 600_000,
            core_idle_ms: 90_000,
            handshake_ms: 10_000,
            pairing_ms: 10_000,
            window_ms: 600_000,
            failures_per_ip: 20,
            logins_per_ip: 30,
            cores_per_ip: 16,
            tickets_per_core: 256,
            connections: 10_000,
            opening_per_ip: 32,
        }
    }
}

/// An address as the limits count it: IPv6 by its /64 network (one host usually has all of
/// it), IPv4 (also mapped into IPv6) as it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct IpKey(IpAddr);

impl IpKey {
    pub fn of(ip: IpAddr) -> IpKey {
        match ip {
            IpAddr::V4(_) => IpKey(ip),
            IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
                Some(v4) => IpKey(IpAddr::V4(v4)),
                None => {
                    let s = v6.segments();
                    IpKey(IpAddr::V6([s[0], s[1], s[2], s[3], 0, 0, 0, 0].into()))
                }
            },
        }
    }
}

/// The counts of one address. Kept only in memory and dropped once its window has passed
/// and no core of it is logged in.
#[derive(Debug)]
pub struct IpEntry {
    since: Instant,
    /// Failed proofs of cores (logins, sessions taken).
    pub failures: u32,
    /// Tickets of clients not known; counted apart, so that a client does not block the
    /// core of its household (CC-12).
    pub client_failures: u32,
    pub logins: u32,
    pub cores: usize,
}

impl IpEntry {
    pub fn new(now: Instant) -> IpEntry {
        IpEntry { since: now, failures: 0, client_failures: 0, logins: 0, cores: 0 }
    }

    /// Starts a new window when the last one has passed.
    pub fn refresh(&mut self, now: Instant, window: Duration) {
        if now.duration_since(self.since) >= window {
            self.since = now;
            self.failures = 0;
            self.client_failures = 0;
            self.logins = 0;
        }
    }

    /// Whether the entry can go.
    pub fn stale(&self, now: Instant, window: Duration) -> bool {
        self.cores == 0 && now.duration_since(self.since) >= window
    }
}

/// A token bucket: how long to wait before passing a message on.
#[derive(Debug)]
pub struct Throttle {
    rate: f64,
    burst: f64,
    tokens: f64,
    at: Instant,
}

impl Throttle {
    /// `rate` bytes per second (0: no limit); a full bucket holds one second or one
    /// message of `max_frame`, whichever is more.
    pub fn new(rate: u64, max_frame: usize, now: Instant) -> Throttle {
        let burst = (rate as f64).max(max_frame as f64);
        Throttle { rate: rate as f64, burst, tokens: burst, at: now }
    }

    /// Takes `bytes` and says how long to wait before they may go.
    pub fn take(&mut self, bytes: usize, now: Instant) -> Duration {
        if self.rate <= 0.0 {
            return Duration::ZERO;
        }
        let refill = now.duration_since(self.at).as_secs_f64() * self.rate;
        self.at = now;
        self.tokens = (self.tokens + refill).min(self.burst) - bytes as f64;
        if self.tokens >= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(-self.tokens / self.rate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv6_counts_by_network() {
        let a: IpAddr = "2001:db8:1:2:3:4:5:6".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:ffff::1".parse().unwrap();
        let c: IpAddr = "2001:db8:1:3::1".parse().unwrap();
        assert_eq!(IpKey::of(a), IpKey::of(b));
        assert_ne!(IpKey::of(a), IpKey::of(c));
        let mapped: IpAddr = "::ffff:192.0.2.1".parse().unwrap();
        assert_eq!(IpKey::of(mapped), IpKey::of("192.0.2.1".parse().unwrap()));
    }

    #[test]
    fn throttle_waits_after_the_burst() {
        let t0 = Instant::now();
        let mut t = Throttle::new(1000, 100, t0);
        assert_eq!(t.take(1000, t0), Duration::ZERO);
        assert_eq!(t.take(500, t0), Duration::from_millis(500));
        // half a second later the debt is paid
        assert_eq!(t.take(0, t0 + Duration::from_millis(500)), Duration::ZERO);
        let mut free = Throttle::new(0, 100, t0);
        assert_eq!(free.take(1 << 30, t0), Duration::ZERO);
    }

    #[test]
    fn windows_restart() {
        let t0 = Instant::now();
        let w = Duration::from_secs(10);
        let mut e = IpEntry::new(t0);
        e.failures = 5;
        e.refresh(t0 + Duration::from_secs(5), w);
        assert_eq!(e.failures, 5);
        assert!(!e.stale(t0 + Duration::from_secs(5), w));
        e.refresh(t0 + w, w);
        assert_eq!(e.failures, 0);
        assert!(e.stale(t0 + 2 * w, w));
    }
}
