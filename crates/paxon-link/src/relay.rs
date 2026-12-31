//! The way through a relay (`paxon-relay`): a client's ([`client`]) and the key pair the core is
//! known by there ([`key`]), the name of the program for it
//! ([`program`]), waiting for a socket ([`wait`]). The core's own link to it is in `paxon-core`.

#[cfg(not(target_family = "wasm"))]
pub mod client;
pub mod key;
pub mod program;
#[cfg(not(target_family = "wasm"))]
pub mod wait;

/// Whether a Noise message passes the relay (`max_frame`: its largest message).
pub fn fits(max_frame: u32) -> Result<(), String> {
    if (max_frame as usize) < proto::noise::NOISE_MAX {
        return Err(format!("the relay passes messages of at most {max_frame} bytes"));
    }
    Ok(())
}

/// The parts of a relay address: TLS, host, port, path before the relay's own.
#[derive(Debug, PartialEq, Eq)]
pub struct RelayUrl {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub prefix: String,
}

/// Reads a relay address (`wss://relay.example.org`, `ws://192.0.2.1:9454/paxon`).
pub fn parse_url(url: &str) -> Result<RelayUrl, String> {
    let url = url.trim();
    let (tls, rest) = if let Some(r) = url.strip_prefix("wss://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("ws://") {
        (false, r)
    } else {
        return Err(format!("\"{url}\": not ws:// or wss://"));
    };
    let (authority, prefix) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6.split_once(']').ok_or_else(|| format!("\"{url}\": no host"))?;
        (h.to_string(), after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        }
    };
    if host.is_empty() {
        return Err(format!("\"{url}\": no host"));
    }
    let port = match port {
        Some(p) => p.parse().map_err(|_| format!("\"{url}\": port"))?,
        None if tls => 443,
        None => 80,
    };
    let prefix = prefix.trim_end_matches('/');
    let prefix = if prefix.is_empty() { String::new() } else { format!("/{prefix}") };
    Ok(RelayUrl { tls, host, port, prefix })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_addresses_read() {
        let u = parse_url("wss://relay.example.org").unwrap();
        assert_eq!(
            u,
            RelayUrl {
                tls: true,
                host: "relay.example.org".into(),
                port: 443,
                prefix: String::new()
            }
        );
        let u = parse_url(" ws://192.0.2.1:9454/paxon/ ").unwrap();
        assert_eq!((u.tls, u.port, u.prefix.as_str()), (false, 9454, "/paxon"));
        assert_eq!(parse_url("ws://[::1]:9454").unwrap().host, "::1");
        assert!(parse_url("http://x").is_err());
        assert!(parse_url("wss://").is_err());
        assert!(parse_url("ws://x:port").is_err());
    }
}
