//! The beacons as the sysop reads and writes them at the prompt, a line for each. The core
//! keeps them with those of the program and sends them.

use ax25::{Callsign, Digi};

/// A text as UI frame again and again: `minutes port destination [digipeaters] :text`, as
/// FlexNet's beacon file has it; port `*`: every port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beacon {
    /// 1 to 1440.
    pub minutes: u32,
    /// Number of the port; None: every port.
    pub port: Option<u32>,
    pub destination: Callsign,
    pub via: Vec<Digi>,
    /// With its variables.
    pub text: Vec<u8>,
}

impl Beacon {
    /// The line as it is on the air (its text need not be ASCII). None: the line is none.
    pub fn parse(line: &[u8]) -> Option<Beacon> {
        let colon = line.iter().position(|&b| b == b':')?;
        let (head, text) = (std::str::from_utf8(&line[..colon]).ok()?, &line[colon + 1..]);
        let mut words = head.split_whitespace();
        let minutes = words.next()?.parse().ok()?;
        let port = match words.next()? {
            "*" => None,
            p => Some(p.parse().ok()?),
        };
        let (destination, via) = ax25::parse_path(&words.collect::<Vec<_>>().join(" "))?;
        let text = text.trim_ascii().to_vec();
        let fits = (1..=1440).contains(&minutes) && (1..=ax25::MAX_INFO).contains(&text.len());
        fits.then_some(Beacon { minutes, port, destination, via, text })
    }
}
