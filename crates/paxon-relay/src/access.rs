//! The access line: everything a new client needs to reach its core, as one line to paste or a
//! QR code to scan (made by the core when it gives a client a key):
//!
//! `paxon://connect?name=laptop&key=<key>&relay=wss%3A%2F%2Frelay.example.org&core=<core ID>&address=ws%3A%2F%2F192.0.2.1%3A7040%2F`
//!
//! The key is its 25 characters a–z0–9 without l and o (or the 64 hex digits of a key made
//! before), without the dashes of its groups.
//!
//! `name` and `key` are always there; `relay` and `core` when the core is reached through a
//! relay, `address` (its WebSocket, `ws://computer:port/` or `wss://...`; a plain
//! `computer:port` is read as `ws://computer:port/`) when it is reached directly. Values are
//! percent-encoded; parameters a
//! reader does not know are skipped, so later versions may add some.

use std::fmt;

use crate::protocol::CoreId;

/// The start of every access line.
pub const PREFIX: &str = "paxon://connect?";

/// What an access line says.
#[derive(Clone, PartialEq, Eq)]
pub struct Access {
    /// The name of the client's key at the core.
    pub name: String,
    /// The client's key (`proto::Key`) as its text without separators, in lower case: 25
    /// characters a–z0–9 without l and o, or 64 hex digits.
    pub key: String,
    /// The relay and the core's ID there.
    pub relay: Option<(String, CoreId)>,
    /// The core's WebSocket for a direct connection (`ws://computer:port/`).
    pub address: Option<String>,
}

impl fmt::Debug for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Access")
            .field("name", &self.name)
            .field("relay", &self.relay)
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

/// Why a line is no access line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadAccess {
    /// It does not start with [`PREFIX`].
    Prefix,
    /// `name` is missing or empty.
    Name,
    /// `key` is missing or neither 25 characters a–z0–9 nor 64 hex digits.
    Key,
    /// `relay` without a valid `core`, or the other way round.
    Relay,
    /// A value is not percent-encoded UTF-8.
    Encoding,
}

impl fmt::Display for BadAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BadAccess::Prefix => "not an access line (paxon://connect?...)",
            BadAccess::Name => "no key name",
            BadAccess::Key => "no valid key",
            BadAccess::Relay => "relay and core ID go together",
            BadAccess::Encoding => "a value is not encoded right",
        })
    }
}

/// Percent-encodes everything but the unreserved characters of RFC 3986.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(text: &str) -> Result<String, BadAccess> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = text.get(i + 1..i + 3).ok_or(BadAccess::Encoding)?;
                out.push(u8::from_str_radix(hex, 16).map_err(|_| BadAccess::Encoding)?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| BadAccess::Encoding)
}

/// A key's text without spaces and dashes, in lower case, if it is one: 25 characters
/// a–z0–9 (l and o read as 1 and 0) or 64 hex digits (`proto::Key::from_text` reads the
/// same).
pub fn compact_key(text: &str) -> Option<String> {
    let key: String = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '\t'))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match key.len() {
        25 if key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) => {
            Some(key.replace('l', "1").replace('o', "0"))
        }
        64 if key.bytes().all(|b| b.is_ascii_hexdigit()) => Some(key),
        _ => None,
    }
}

impl Access {
    /// The line.
    pub fn to_line(&self) -> String {
        let mut line = format!("{PREFIX}name={}&key={}", encode(&self.name), encode(&self.key));
        if let Some((relay, core)) = &self.relay {
            line.push_str(&format!("&relay={}&core={core}", encode(relay)));
        }
        if let Some(a) = &self.address {
            line.push_str(&format!("&address={}", encode(a)));
        }
        line
    }

    /// Reads a line (spaces around it are left out).
    pub fn parse(line: &str) -> Result<Access, BadAccess> {
        let query = line.trim().strip_prefix(PREFIX).ok_or(BadAccess::Prefix)?;
        let (mut name, mut key, mut relay, mut core, mut address) = (None, None, None, None, None);
        for part in query.split('&').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            let v = decode(v)?;
            match k {
                "name" => name = Some(v),
                "key" => key = Some(compact_key(&v).ok_or(BadAccess::Key)?),
                "relay" => relay = Some(v),
                "core" => core = Some(v.parse::<CoreId>().map_err(|()| BadAccess::Relay)?),
                "address" => address = Some(v),
                _ => {}
            }
        }
        let name = name.filter(|n| !n.is_empty()).ok_or(BadAccess::Name)?;
        let key = key.ok_or(BadAccess::Key)?;
        let relay = match (relay.filter(|r| !r.is_empty()), core) {
            (Some(r), Some(c)) => Some((r, c)),
            (None, None) => None,
            _ => return Err(BadAccess::Relay),
        };
        let address = address.filter(|a| !a.is_empty());
        Ok(Access { name, key, relay, address })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Identity;

    #[test]
    fn lines_read_back() {
        let core = Identity::from_seed([3; 32]).core_id();
        let a = Access {
            name: "Ulf's Laptop & Co".into(),
            key: "ab".repeat(32),
            relay: Some(("wss://relay.example.org/paxon".into(), core)),
            address: Some("ws://[2001:db8::1]:9453/".into()),
        };
        let line = a.to_line();
        assert!(line.starts_with("paxon://connect?name=Ulf%27s%20Laptop%20%26%20Co&key=abab"));
        assert!(line.contains("&relay=wss%3A%2F%2Frelay.example.org%2Fpaxon&core="));
        assert!(!line.contains(' '));
        assert_eq!(Access::parse(&format!("  {line}\n")), Ok(a));
        let plain = Access { name: "x".into(), key: "0".repeat(64), relay: None, address: None };
        assert_eq!(Access::parse(&plain.to_line()), Ok(plain));
        // a short key, given with its groups and in upper case, is read without them
        let short = "abcde-fghij-k1mn0-pqrst-uvwx9";
        let line = format!("{PREFIX}name=x&key={}", short.to_uppercase());
        assert_eq!(Access::parse(&line).map(|a| a.key), Ok(short.replace('-', "")));
        // l and o for 1 and 0
        let line = format!("{PREFIX}name=x&key=abcde-fghij-klmno-pqrst-uvwx9");
        assert_eq!(Access::parse(&line).map(|a| a.key), Ok(short.replace('-', "")));
    }

    #[test]
    fn bad_lines_say_why() {
        let key = "00".repeat(32);
        let p = |q: &str| Access::parse(&format!("{PREFIX}{q}"));
        assert_eq!(Access::parse("https://x"), Err(BadAccess::Prefix));
        assert_eq!(p(&format!("key={key}")), Err(BadAccess::Name));
        assert_eq!(p("name=a&key=12"), Err(BadAccess::Key));
        assert_eq!(p(&format!("name=a&key={}", "g".repeat(64))), Err(BadAccess::Key));
        assert_eq!(p(&format!("name=a&key={}", "a".repeat(24))), Err(BadAccess::Key));
        assert_eq!(p("name=a&key=abcde_fghij_klmno_pqrst_uvwxy"), Err(BadAccess::Key));
        assert_eq!(p(&format!("name=a&key={key}&relay=wss%3A%2F%2Fx")), Err(BadAccess::Relay));
        assert_eq!(p(&format!("name=a&key={key}&core=nope")), Err(BadAccess::Relay));
        assert_eq!(p(&format!("name=%zz&key={key}")), Err(BadAccess::Encoding));
        // what a reader does not know is skipped
        assert!(p(&format!("name=a&key={key}&later=1")).is_ok());
    }
}
