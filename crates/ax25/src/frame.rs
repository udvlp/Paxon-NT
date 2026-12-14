//! AX.25 frames: callsigns, digipeater paths, encoding and decoding (modulo 8 and 128, without
//! FCS).

use std::fmt;
use std::str::FromStr;

/// Digipeaters in a path at most.
pub const MAX_DIGIS: usize = 8;
/// Length of an information field at most.
pub const MAX_INFO: usize = 256;
/// PID "no layer 3": text.
pub const PID_TEXT: u8 = 0xF0;
/// PID of a segment of a longer data unit (AX.25 2.2, 6.6).
pub const PID_SEGMENT: u8 = 0x08;

pub(crate) const CTL_RR: u8 = 0x01;
pub(crate) const CTL_RNR: u8 = 0x05;
pub(crate) const CTL_REJ: u8 = 0x09;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const CTL_SREJ: u8 = 0x0D;
pub(crate) const CTL_SABM: u8 = 0x2F;
pub(crate) const CTL_SABME: u8 = 0x6F;
pub(crate) const CTL_DISC: u8 = 0x43;
pub(crate) const CTL_DM: u8 = 0x0F;
pub(crate) const CTL_UA: u8 = 0x63;
pub(crate) const CTL_FRMR: u8 = 0x87;
pub(crate) const CTL_UI: u8 = 0x03;
pub(crate) const CTL_XID: u8 = 0xAF;
pub(crate) const CTL_TEST: u8 = 0xE3;
pub(crate) const CTL_PF: u8 = 0x10;

/// A station: call (1 to 6 letters and digits) and SSID 0..15.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Callsign {
    call: String,
    ssid: u8,
}

impl Callsign {
    /// Parses "DG1FAZ-3" (case and surrounding blanks ignored). The SSID is written `-0` ..
    /// `-15` in decimal without leading zeros. None if invalid.
    pub fn parse(s: &str) -> Option<Callsign> {
        let t = s.trim().to_ascii_uppercase();
        let (call, ssid) = match t.find('-') {
            Some(n) => (&t[..n], parse_ssid(&t[n + 1..])?),
            None => (&t[..], 0),
        };
        let c = Callsign { call: call.to_string(), ssid };
        c.is_valid().then_some(c)
    }

    /// Whether the call has 1 to 6 letters `A`-`Z` and digits. [`Frame::decode`] takes the
    /// address fields as they come; the engine ignores frames with an invalid call.
    pub fn is_valid(&self) -> bool {
        (1..=6).contains(&self.call.len())
            && self.call.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    }

    /// The call without SSID.
    pub fn call(&self) -> &str {
        &self.call
    }

    pub fn ssid(&self) -> u8 {
        self.ssid
    }
}

/// An SSID as [`Callsign::parse`] takes it: "0" to "15".
fn parse_ssid(s: &str) -> Option<u8> {
    let ok = matches!(s.len(), 1 | 2)
        && s.bytes().all(|b| b.is_ascii_digit())
        && !(s.len() == 2 && s.starts_with('0'));
    s.parse().ok().filter(|&n| ok && n <= 15)
}

/// A callsign written with an SSID the old program took (Delphi `Val`: `-$F`, `-+3`, `--0`,
/// `-03`) in the form [`Callsign::parse`] takes (`-15`, `-3`, `-0`). Every other text, valid or
/// not, stays as it is. For settings and databases written by the old program.
pub fn normalize_legacy_ssid(s: &str) -> String {
    let Some((call, ssid)) = s.split_once('-') else { return s.to_string() };
    if call.is_empty() || parse_ssid(ssid).is_some() {
        return s.to_string();
    }
    match parse_int(ssid) {
        Some(n @ 0..=15) => format!("{call}-{n}"),
        _ => s.to_string(),
    }
}

impl fmt::Display for Callsign {
    /// "DG1FAZ-3"; without "-0". Characters outside `!` .. `~` (of an invalid call received)
    /// are shown as `?`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_valid() {
            f.write_str(&self.call)?;
        } else {
            let safe: String =
                self.call.chars().map(|c| if ('!'..='~').contains(&c) { c } else { '?' }).collect();
            f.write_str(&safe)?;
        }
        if self.ssid != 0 { write!(f, "-{}", self.ssid) } else { Ok(()) }
    }
}

impl FromStr for Callsign {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        Callsign::parse(s).ok_or(())
    }
}

/// An integer: decimal or "$" hex, optional sign.
pub(crate) fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, s) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let v = if let Some(h) = s.strip_prefix('$') {
        if h.is_empty() || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        i64::from_str_radix(h, 16).ok()?
    } else {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()?
    };
    Some(if neg { -v } else { v })
}

/// A digipeater of a path; `repeated` is the H bit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Digi {
    pub call: Callsign,
    pub repeated: bool,
}

/// Parses "CALL DIGI DIGI", also with commas, "VIA" or "V". Returns the destination and the
/// digipeaters (at most [`MAX_DIGIS`]).
pub fn parse_path(s: &str) -> Option<(Callsign, Vec<Digi>)> {
    let t = s.to_ascii_uppercase().replace([',', '\t'], " ");
    let mut dest = None;
    let mut via = Vec::new();
    for w in t.split_whitespace() {
        if w == "VIA" || w == "V" {
            continue;
        }
        let c = Callsign::parse(w)?;
        if dest.is_none() {
            dest = Some(c);
        } else {
            if via.len() >= MAX_DIGIS {
                return None;
            }
            via.push(Digi { call: c, repeated: false });
        }
    }
    dest.map(|d| (d, via))
}

/// The digipeaters separated by blanks; `marks`: a star after the last one that has repeated.
pub fn via_to_string(via: &[Digi], marks: bool) -> String {
    let m = if marks { via.iter().rposition(|d| d.repeated) } else { None };
    let mut s = String::new();
    for (n, d) in via.iter().enumerate() {
        if n > 0 {
            s.push(' ');
        }
        s.push_str(&d.call.to_string());
        if Some(n) == m {
            s.push('*');
        }
    }
    s
}

/// The path reversed (towards the sender), H bits cleared.
pub(crate) fn reverse_path(via: &[Digi]) -> Vec<Digi> {
    via.iter().rev().map(|d| Digi { call: d.call.clone(), repeated: false }).collect()
}

/// Same digipeaters in the same order (H bits ignored).
pub(crate) fn same_path(a: &[Digi], b: &[Digi]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.call == y.call)
}

/// Frame kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrameKind {
    I,
    RR,
    RNR,
    REJ,
    SABM,
    DISC,
    DM,
    UA,
    FRMR,
    UI,
    SREJ,
    SABME,
    /// Exchange identification (AX.25 2.2).
    XID,
    /// Test (AX.25 2.2).
    TEST,
    #[default]
    Other,
}

impl FrameKind {
    /// The kind a control field means.
    pub fn from_ctl(ctl: u8) -> FrameKind {
        if ctl & 0x01 == 0 {
            FrameKind::I
        } else if ctl & 0x03 == 0x01 {
            match (ctl >> 2) & 0x03 {
                0 => FrameKind::RR,
                1 => FrameKind::RNR,
                2 => FrameKind::REJ,
                _ => FrameKind::SREJ,
            }
        } else {
            match ctl & !CTL_PF {
                CTL_SABM => FrameKind::SABM,
                CTL_SABME => FrameKind::SABME,
                CTL_DISC => FrameKind::DISC,
                CTL_DM => FrameKind::DM,
                CTL_UA => FrameKind::UA,
                CTL_FRMR => FrameKind::FRMR,
                CTL_UI => FrameKind::UI,
                CTL_XID => FrameKind::XID,
                CTL_TEST => FrameKind::TEST,
                _ => FrameKind::Other,
            }
        }
    }

    /// The number of the kind (I = 1 .. other = 13, XID 14, TEST 15); 1..10 are the frame types
    /// of the monitor.
    pub fn code(self) -> u8 {
        match self {
            FrameKind::I => 1,
            FrameKind::RR => 2,
            FrameKind::RNR => 3,
            FrameKind::REJ => 4,
            FrameKind::SABM => 5,
            FrameKind::DISC => 6,
            FrameKind::DM => 7,
            FrameKind::UA => 8,
            FrameKind::FRMR => 9,
            FrameKind::UI => 10,
            FrameKind::SREJ => 11,
            FrameKind::SABME => 12,
            FrameKind::Other => 13,
            FrameKind::XID => 14,
            FrameKind::TEST => 15,
        }
    }
}

/// A frame without FCS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub dest: Callsign,
    pub src: Callsign,
    pub via: Vec<Digi>,
    /// Decides whether a PID is encoded (I and UI); `decode` sets it from the control field.
    pub kind: FrameKind,
    /// Control field including the P/F bit. With `ext` the I and S frames keep only their
    /// format bits and P/F here (N(S) and N(R) are in `ns` and `nr`).
    pub ctl: u8,
    /// Modulo 128 (AX.25 2.2): the control field of I and S frames has two bytes.
    pub ext: bool,
    /// Command (V2 only; V1 frames count as responses).
    pub cmd: bool,
    /// Poll/final (V2 only).
    pub pf: bool,
    pub v2: bool,
    /// DAMA master marker: bit 0x20 of the source's SSID byte is clear.
    pub dama: bool,
    pub nr: u8,
    pub ns: u8,
    /// I and UI only.
    pub pid: u8,
    pub info: Vec<u8>,
}

/// An I or S frame (with sequence numbers).
pub(crate) fn is_numbered(ctl: u8) -> bool {
    ctl & 0x01 == 0 || ctl & 0x03 == 0x01
}

fn put_id(out: &mut Vec<u8>, a: &Callsign, bit7: bool, last: bool) {
    let c = a.call.as_bytes();
    for n in 0..6 {
        out.push(c.get(n).copied().unwrap_or(b' ') << 1);
    }
    let mut b = 0x60 | ((a.ssid & 0x0F) << 1);
    if bit7 {
        b |= 0x80;
    }
    if last {
        b |= 0x01;
    }
    out.push(b);
}

fn get_id(s: &[u8]) -> Callsign {
    let mut call: String = s[..6].iter().map(|&b| char::from(b >> 1)).collect();
    // trailing control characters and blanks dropped
    let len = call.trim_end_matches(|c: char| c <= ' ').len();
    call.truncate(len);
    Callsign { call, ssid: (s[6] >> 1) & 0x0F }
}

impl Frame {
    /// The frame as sent on the air (without flags and FCS).
    pub fn encode(&self) -> Vec<u8> {
        let mut s = Vec::with_capacity(16 + 7 * self.via.len() + self.info.len());
        put_id(&mut s, &self.dest, self.v2 && self.cmd, false);
        put_id(&mut s, &self.src, self.v2 && !self.cmd, self.via.is_empty());
        if self.dama {
            s[13] &= !0x20;
        }
        for (n, d) in self.via.iter().enumerate() {
            put_id(&mut s, &d.call, d.repeated, n == self.via.len() - 1);
        }
        if self.ext && is_numbered(self.ctl) {
            let pf = u8::from(self.ctl & CTL_PF != 0);
            s.push(if self.ctl & 0x01 == 0 { self.ns << 1 } else { self.ctl & 0x0F });
            s.push((self.nr << 1) | pf);
        } else {
            s.push(self.ctl);
        }
        if matches!(self.kind, FrameKind::I | FrameKind::UI) {
            s.push(self.pid);
        }
        s.extend_from_slice(&self.info);
        s
    }

    /// Decodes a received frame (without FCS) of a modulo 8 link or of no link. None if it is
    /// too short or has too many digipeaters.
    pub fn decode(s: &[u8]) -> Option<Frame> {
        Frame::decode_mod(s, false)
    }

    /// Decodes a received frame; `ext`: of a modulo 128 link, whose I and S frames have a
    /// control field of two bytes.
    pub fn decode_mod(s: &[u8], ext: bool) -> Option<Frame> {
        if s.len() < 15 || s[6] & 0x01 != 0 {
            return None;
        }
        let mut f = Frame { dest: get_id(&s[0..7]), src: get_id(&s[7..14]), ..Frame::default() };
        let cd = s[6] & 0x80 != 0;
        let b = s[13];
        let cs = b & 0x80 != 0;
        f.dama = b & 0x20 == 0;
        let mut last = b & 0x01 != 0;
        let mut p = 14;
        while !last {
            if f.via.len() >= MAX_DIGIS || p + 8 > s.len() {
                return None;
            }
            let b = s[p + 6];
            f.via.push(Digi { call: get_id(&s[p..p + 7]), repeated: b & 0x80 != 0 });
            last = b & 0x01 != 0;
            p += 7;
        }
        if p >= s.len() {
            return None;
        }
        f.ctl = s[p];
        p += 1;
        f.v2 = cd != cs;
        f.cmd = f.v2 && cd;
        if ext && is_numbered(f.ctl) {
            let b = *s.get(p)?;
            p += 1;
            f.ext = true;
            f.ns = (f.ctl >> 1) & 0x7F;
            f.nr = b >> 1;
            let format = if f.ctl & 0x01 == 0 { 0 } else { f.ctl & 0x0F };
            f.ctl = format | if b & 0x01 != 0 { CTL_PF } else { 0 };
        } else {
            f.nr = f.ctl >> 5;
            f.ns = (f.ctl >> 1) & 0x07;
        }
        f.pf = f.v2 && f.ctl & CTL_PF != 0;
        f.kind = FrameKind::from_ctl(f.ctl);
        if matches!(f.kind, FrameKind::I | FrameKind::UI) {
            if p >= s.len() {
                return None;
            }
            f.pid = s[p];
            p += 1;
        }
        f.info = s[p..].to_vec();
        Some(f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callsigns() {
        let c = Callsign::parse(" dg1faz-3 ").unwrap();
        assert_eq!(c.to_string(), "DG1FAZ-3");
        assert_eq!(Callsign::parse("DB0ABC-0").unwrap().to_string(), "DB0ABC");
        assert!(Callsign::parse("DB0ABC-16").is_none());
        assert!(Callsign::parse("TOOLONG").is_none());
        assert!(Callsign::parse("DB-0").is_some());
        assert!(Callsign::parse("D/B").is_none());
        assert!(Callsign::parse("").is_none());
        assert!(Callsign::parse("DB0-").is_none());
        assert_eq!(Callsign::parse("DB0ABC-15").unwrap().ssid(), 15);
        for odd in ["DB0ABC-$F", "DB0ABC-+3", "DB0ABC--0", "DB0ABC-03", "DB0ABC- 3", "DB0ABC-3 4"] {
            assert!(Callsign::parse(odd).is_none(), "{odd}");
        }
    }

    #[test]
    fn legacy_ssids_normalized() {
        for (old, new) in [
            ("DB0ABC-$F", "DB0ABC-15"),
            ("db0abc-$a", "db0abc-10"),
            ("DB0ABC-+3", "DB0ABC-3"),
            ("DB0ABC--0", "DB0ABC-0"),
            ("DB0ABC-03", "DB0ABC-3"),
            // unchanged: canonical, without SSID, or not valid before either
            ("DB0ABC-3", "DB0ABC-3"),
            ("DB0ABC", "DB0ABC"),
            ("DB0ABC-16", "DB0ABC-16"),
            ("DB0ABC-$10", "DB0ABC-$10"),
            ("DB0ABC-", "DB0ABC-"),
            ("-3", "-3"),
        ] {
            assert_eq!(normalize_legacy_ssid(old), new, "{old}");
        }
    }

    #[test]
    fn decode_keeps_odd_calls_and_display_masks_them() {
        let mut f = Frame { kind: FrameKind::UI, ctl: CTL_UI, ..Frame::default() };
        f.dest = Callsign::parse("A").unwrap();
        f.src = Callsign::parse("B").unwrap();
        let mut s = f.encode();
        s[7..13].copy_from_slice(&[b'a' << 1, b'\n' << 1, b' ' << 1, b'B' << 1, 0x40, 0x40]);
        let d = Frame::decode(&s).unwrap();
        assert_eq!(d.src.call(), "a\n B");
        assert!(!d.src.is_valid() && d.dest.is_valid());
        assert_eq!(d.src.to_string(), "a??B");
    }

    #[test]
    fn modulo_128_control_fields() {
        let base = Frame {
            dest: Callsign::parse("A").unwrap(),
            src: Callsign::parse("B").unwrap(),
            v2: true,
            cmd: true,
            ext: true,
            ..Frame::default()
        };
        // I frame N(S) 100, N(R) 77, poll
        let i = Frame {
            kind: FrameKind::I,
            ctl: CTL_PF,
            ns: 100,
            nr: 77,
            pid: PID_TEXT,
            info: b"x".to_vec(),
            ..base.clone()
        };
        let s = i.encode();
        assert_eq!(&s[14..17], &[200, 155, PID_TEXT]);
        let d = Frame::decode_mod(&s, true).unwrap();
        assert_eq!(
            (d.kind, d.ns, d.nr, d.pf, d.info.as_slice()),
            (FrameKind::I, 100, 77, true, &b"x"[..])
        );
        assert_eq!(d, Frame { pf: true, ..i });
        // SREJ response N(R) 127 without final
        let srej =
            Frame { kind: FrameKind::SREJ, ctl: CTL_SREJ, nr: 127, cmd: false, ..base.clone() };
        let s = srej.encode();
        assert_eq!(&s[14..], &[0x0D, 0xFE]);
        let d = Frame::decode_mod(&s, true).unwrap();
        assert_eq!((d.kind, d.nr, d.pf, d.cmd), (FrameKind::SREJ, 127, false, false));
        // U frames keep one byte
        let ua = Frame { kind: FrameKind::UA, ctl: CTL_UA | CTL_PF, cmd: false, ..base };
        let s = ua.encode();
        assert_eq!(s.len(), 15);
        assert_eq!(Frame::decode_mod(&s, true).unwrap().kind, FrameKind::UA);
        // a two-byte control field cut short
        assert!(Frame::decode_mod(&srej.encode()[..15], true).is_none());
    }

    #[test]
    fn decode_rejects_short_and_unterminated() {
        assert!(Frame::decode(&[0x40; 14]).is_none());
        let mut f = Frame { kind: FrameKind::UI, ctl: CTL_UI, ..Frame::default() };
        f.dest = Callsign::parse("A").unwrap();
        f.src = Callsign::parse("B").unwrap();
        let s = f.encode();
        // without PID
        assert!(Frame::decode(&s[..15]).is_none());
        assert!(Frame::decode(&s).is_some());
    }
}
