//! The address of a core: `computer:port`, the port 7040 when none is given.

use std::net::Ipv6Addr;

/// The port a core listens at and a client connects to when the address names none
/// (`'P' * 'X'` in ASCII).
pub const DEFAULT_PORT: u16 = 7040;

/// `address` ("computer", "computer:port", "1.2.3.4", "\[::1\]:5", "::1") with a port:
/// [`DEFAULT_PORT`] added when it has none. A bare IPv6 address is put in brackets.
pub fn with_port(address: &str) -> String {
    let a = address.trim();
    if a.is_empty() {
        return String::new();
    }
    if let Some(rest) = a.strip_prefix('[') {
        // "[v6]" or "[v6]:port"
        return match rest.split_once(']') {
            Some((_, "")) => format!("{a}:{DEFAULT_PORT}"),
            _ => a.to_string(),
        };
    }
    if a.parse::<Ipv6Addr>().is_ok() {
        return format!("[{a}]:{DEFAULT_PORT}");
    }
    if a.contains(':') { a.to_string() } else { format!("{a}:{DEFAULT_PORT}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_without_port_gets_the_default_one() {
        assert_eq!(with_port("pi"), "pi:7040");
        assert_eq!(with_port(" 192.168.1.20 "), "192.168.1.20:7040");
        assert_eq!(with_port("0.0.0.0"), "0.0.0.0:7040");
        assert_eq!(with_port("::"), "[::]:7040");
        assert_eq!(with_port("fe80::1"), "[fe80::1]:7040");
        assert_eq!(with_port("[::1]"), "[::1]:7040");
        assert_eq!(with_port(""), "");
    }

    #[test]
    fn an_address_with_port_stays() {
        assert_eq!(with_port("pi:40259"), "pi:40259");
        assert_eq!(with_port("127.0.0.1:0"), "127.0.0.1:0");
        assert_eq!(with_port("[::1]:5"), "[::1]:5");
        assert_eq!(with_port("0.0.0.0:9453"), "0.0.0.0:9453");
    }
}
