//! Layer 2 parameters. Stored as text in the notation of TheFirmware, one per
//! line, times in 10 ms ("O 7"), so settings of earlier versions stay valid.

use crate::frame::{MAX_INFO, parse_int};

/// The stored text of a new device.
pub const DEFAULT_PARAMS_TEXT: &str =
    "O 7\nF 300\nN 10\n@T2 10\n@T3 18000\n@I 60\nR 0\nY 10\n@U 0\n@L 9000";

/// How T2 follows the air time of the channel (not part of the stored text; the device sets
/// it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AirTime {
    /// No radio channel (AXUDP): T2 as set.
    #[default]
    Off,
    /// A radio channel of this many bit/s.
    Rate(u32),
    /// A radio channel of unknown speed: measured from the I frames of a burst.
    Learn,
}

/// How many I frames a burst has (not part of the stored text; for measurements).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Window {
    /// Always O (TheFirmware).
    #[default]
    Fixed,
    /// From 2, one more after each burst acknowledged whole, up to O (FlexNet).
    Grow,
    /// As `Grow`, and after a burst acknowledged in part the frames acknowledged + 1 (FlexNet
    /// under DAMA).
    Adapt,
}

/// Which AX.25 version links speak.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Version {
    /// 2.0 only, as TheFirmware: SABME and XID get an FRMR (`@V 0`).
    V20,
    /// A station that connects with SABME gets AX.25 2.2 (modulo 128, XID, selective reject);
    /// own connects use SABM (`@V 1`).
    Accept,
    /// As `Accept`, and own connects try SABME first; FRMR, DM or no answer fall back to SABM
    /// (`@V 2`).
    Connect,
}

/// Parameters of an [`Engine`](crate::Engine); times in ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Params {
    /// O: I frames per burst, 1..7.
    pub max_frame: u32,
    /// How the burst follows O.
    pub window: Window,
    /// F: initial round trip time.
    pub irtt: u32,
    /// N: tries, 0 = unlimited.
    pub n2: u32,
    /// @L: in information transfer a link fails only after N2 tries and when the other station
    /// has not answered for this long (from the first unanswered poll); 0 = after N2 tries.
    pub min_outage: u32,
    /// @T2: delay of the acknowledgement; with [`AirTime`] at least this.
    pub t2: u32,
    /// T2 from the air time of the channel.
    pub air: AirTime,
    /// @T3: link check, 0 = off.
    pub t3: u32,
    /// @I: poll with an I frame shorter than this (bytes).
    pub ipoll: usize,
    /// R: digipeater.
    pub digipeat: bool,
    /// Y: links at most; incoming SABMs above are refused.
    pub max_links: usize,
    /// @U: UI frames with poll bit.
    pub ui_poll: bool,
    /// @V: AX.25 version; None (not in the text): `Accept`.
    pub version: Option<Version>,
    /// @K: I frames per burst on a modulo 128 link, 1..127.
    pub max_frame_ext: u32,
}

/// @K when not set.
pub const MAX_FRAME_EXT: u32 = 32;

impl Default for Params {
    /// The default parameters.
    fn default() -> Self {
        Params {
            max_frame: 2,
            window: Window::Fixed,
            irtt: 5000,
            n2: 10,
            min_outage: 90_000,
            t2: 1500,
            air: AirTime::Off,
            t3: 180_000,
            ipoll: 60,
            digipeat: false,
            max_links: 10,
            ui_poll: false,
            version: None,
            max_frame_ext: MAX_FRAME_EXT,
        }
    }
}

impl Params {
    /// Reads the text notation: O maxframe, F initial round trip time (below 16: x 50), N tries,
    /// @T2, @T3, @I, R digipeater (0/1), Y links at most, @U UI with poll (0/1), @L shortest
    /// outage before a link failure, @V AX.25 version (0 = 2.0, 1 = 2.2 accepted, 2 = 2.2 tried
    /// on connect), @K maxframe on modulo 128 links. Lines that cannot be read are ignored;
    /// missing values keep the defaults.
    pub fn parse(text: &str) -> Params {
        let mut p = Params::default();
        for line in text.lines() {
            let mut s = line.trim().to_ascii_uppercase();
            if let Some(i) = s.find(';') {
                s = s[..i].trim().to_string();
            }
            let Some(i) = s.find(' ') else { continue };
            let k = &s[..i];
            let v = parse_int(&s[i + 1..]).unwrap_or(-1);
            if v < 0 {
                continue;
            }
            match k {
                "O" if (1..=7).contains(&v) => p.max_frame = v as u32,
                "F" => {
                    let v = if v > 0 && v < 16 { v * 50 } else { v };
                    if (10..=30000).contains(&v) {
                        p.irtt = v as u32 * 10;
                    }
                }
                "N" if v <= 127 => p.n2 = v as u32,
                "@T2" if (1..=30000).contains(&v) => p.t2 = v as u32 * 10,
                "@T3" if v <= 3_000_000 => p.t3 = v as u32 * 10,
                "@I" if v <= MAX_INFO as i64 + 1 => p.ipoll = v as usize,
                "R" => p.digipeat = v != 0,
                "Y" if (1..=100).contains(&v) => p.max_links = v as usize,
                "@U" => p.ui_poll = v != 0,
                "@L" if v <= 360_000 => p.min_outage = v as u32 * 10,
                "@V" => {
                    p.version = match v {
                        0 => Some(Version::V20),
                        1 => Some(Version::Accept),
                        2 => Some(Version::Connect),
                        _ => p.version,
                    }
                }
                "@K" if (1..=127).contains(&v) => p.max_frame_ext = v as u32,
                _ => {}
            }
        }
        p
    }

    /// The AX.25 version links speak. `Accept` when @V is not set: FlexNet drops a SABME to
    /// another station without a word, so that a connect through it waits for the SABM.
    pub fn ax25_version(&self) -> Version {
        self.version.unwrap_or(Version::Accept)
    }

    /// The text notation of these parameters (lines separated by LF). @V and @K only when set,
    /// so that the text of earlier versions stays as it is.
    pub fn to_text(&self) -> String {
        let mut s = format!(
            "O {}\nF {}\nN {}\n@T2 {}\n@T3 {}\n@I {}\nR {}\nY {}\n@U {}\n@L {}",
            self.max_frame,
            self.irtt / 10,
            self.n2,
            self.t2 / 10,
            self.t3 / 10,
            self.ipoll,
            u8::from(self.digipeat),
            self.max_links,
            u8::from(self.ui_poll),
            self.min_outage / 10
        );
        if let Some(v) = self.version {
            let n = match v {
                Version::V20 => 0,
                Version::Accept => 1,
                Version::Connect => 2,
            };
            s.push_str(&format!("\n@V {n}"));
        }
        if self.max_frame_ext != MAX_FRAME_EXT {
            s.push_str(&format!("\n@K {}", self.max_frame_ext));
        }
        s
    }

    /// The limits the engine applies.
    pub(crate) fn clamped(mut self) -> Params {
        self.max_frame = self.max_frame.clamp(1, 7);
        self.irtt = self.irtt.max(100);
        self.t2 = self.t2.max(10);
        self.max_links = self.max_links.max(1);
        self.max_frame_ext = self.max_frame_ext.clamp(1, 127);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_text() {
        let p = Params::parse(DEFAULT_PARAMS_TEXT);
        assert_eq!(p.max_frame, 7);
        assert_eq!(p.irtt, 3000);
        assert_eq!(p.t2, 100);
        assert_eq!(p.t3, 180_000);
        assert_eq!(p.min_outage, 90_000);
        assert_eq!(p.to_text(), DEFAULT_PARAMS_TEXT);
        // settings of earlier versions have no @L: 90 s as well
        assert_eq!(Params::parse("O 7\nN 10").min_outage, 90_000);
        assert_eq!(Params::parse("@L 0").min_outage, 0);
    }

    #[test]
    fn parse_rules() {
        let p = Params::parse(
            "o 9\r\nF 6 ; x 50\r\nN 200\r\n@T2 0\r\nR 1\r\nY 0\r\nbad\r\n@U 2\r\n@I 300",
        );
        assert_eq!(p.max_frame, 2);
        assert_eq!(p.irtt, 3000);
        assert_eq!(p.n2, 10);
        assert_eq!(p.t2, 1500);
        assert!(p.digipeat);
        assert_eq!(p.max_links, 10);
        assert!(p.ui_poll);
        assert_eq!(p.ipoll, 60);
        assert_eq!(Params::parse("@T3 0").t3, 0);
    }

    #[test]
    fn version_and_window_of_modulo_128() {
        let p = Params::parse(DEFAULT_PARAMS_TEXT);
        assert_eq!((p.version, p.max_frame_ext), (None, MAX_FRAME_EXT));
        for (text, v) in
            [("@V 0", Version::V20), ("@V 1", Version::Accept), ("@V 2", Version::Connect)]
        {
            let p = Params::parse(&format!("{DEFAULT_PARAMS_TEXT}\n{text}"));
            assert_eq!(p.version, Some(v));
            assert_eq!(p.to_text(), format!("{DEFAULT_PARAMS_TEXT}\n{text}"));
        }
        assert_eq!(Params::parse("@V 3").version, None);
        let p = Params::parse(&format!("{DEFAULT_PARAMS_TEXT}\n@K 100\n@K 128"));
        assert_eq!(p.max_frame_ext, 100);
        assert_eq!(p.to_text(), format!("{DEFAULT_PARAMS_TEXT}\n@K 100"));
    }
}
