//! Callsigns.

use std::fmt;
use std::str::FromStr;

/// A callsign as AX.25 carries it: 1 to 6 letters `A`-`Z` and digits, and an SSID 0 to 15 if
/// one is written. The station database tells `DG1FAZ` (every SSID) from `DG1FAZ-0`, so the
/// SSID written is kept apart from none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Callsign {
    /// The characters, filled up with 0.
    base: [u8; 6],
    ssid: Option<u8>,
}

impl Callsign {
    /// Reads "DG1FAZ-3": case and surrounding blanks ignored, the SSID `-0` .. `-15` in decimal
    /// without leading zeros. None if it is no callsign.
    pub fn parse(s: &str) -> Option<Callsign> {
        let t = s.trim();
        let (base, ssid) = match t.split_once('-') {
            Some((base, ssid)) => (base, Some(parse_ssid(ssid)?)),
            None => (t, None),
        };
        let valid = (1..=6).contains(&base.len())
            && base.bytes().all(|b| b.is_ascii_alphabetic() || b.is_ascii_digit());
        if !valid {
            return None;
        }
        let mut c = Callsign { base: [0; 6], ssid };
        for (to, from) in c.base.iter_mut().zip(base.bytes()) {
            *to = from.to_ascii_uppercase();
        }
        Some(c)
    }

    /// The call without SSID ("DG1FAZ").
    pub fn base(&self) -> &str {
        let len = self.base.iter().position(|&b| b == 0).unwrap_or(6);
        // letters and digits only
        std::str::from_utf8(&self.base[..len]).unwrap_or_default()
    }

    /// The SSID as written; None if none is.
    pub fn ssid(&self) -> Option<u8> {
        self.ssid
    }
}

/// "DG1FAZ-3", "DG1FAZ-0" when the SSID 0 is written, else "DG1FAZ".
impl fmt::Display for Callsign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.base())?;
        match self.ssid {
            Some(n) => write!(f, "-{n}"),
            None => Ok(()),
        }
    }
}

/// No callsign ([`Callsign::parse`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoCallsign;

impl fmt::Display for NoCallsign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no valid callsign")
    }
}

impl std::error::Error for NoCallsign {}

impl FromStr for Callsign {
    type Err = NoCallsign;

    fn from_str(s: &str) -> Result<Callsign, NoCallsign> {
        Callsign::parse(s).ok_or(NoCallsign)
    }
}

/// An SSID as a callsign has it: "0" to "15" in decimal without leading zeros.
pub fn parse_ssid(s: &str) -> Option<u8> {
    let ok = matches!(s.len(), 1 | 2)
        && s.bytes().all(|b| b.is_ascii_digit())
        && !(s.len() == 2 && s.starts_with('0'));
    s.parse().ok().filter(|&n| ok && n <= 15)
}

/// The callsign without SSID: everything before the first '-'.
pub fn strip_ssid(call: &str) -> &str {
    call.split_once('-').map_or(call, |(base, _)| base)
}
