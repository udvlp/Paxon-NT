//! AX.25 frames: callsigns, digipeater paths, encoding and decoding (modulo 8 and 128, without
//! FCS).

use std::fmt;

use paxtypes::parse_ssid;

/// Digipeaters in a path at most.
pub const MAX_DIGIS: usize = 8;
/// Length of an information field at most.
pub const MAX_INFO: usize = 256;
/// PID "no layer 3": text.
pub const PID_TEXT: u8 = 0xF0;
/// PID of a segment of a longer data unit (AX.25 2.2, 6.6).
pub const PID_SEGMENT: u8 = 0x08;

pub(crate) const CTL_XID: u8 = 0xAF;
pub(crate) const CTL_PF: u8 = 0x10;

/// The kind of an S frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Supervisory {
    Rr,
    Rnr,
    Rej,
    /// Selective reject (AX.25 2.2).
    Srej,
}

impl Supervisory {
    /// The format bits of the control field.
    fn bits(self) -> u8 {
        match self {
            Supervisory::Rr => 0x01,
            Supervisory::Rnr => 0x05,
            Supervisory::Rej => 0x09,
            Supervisory::Srej => 0x0D,
        }
    }

    fn from_bits(ctl: u8) -> Supervisory {
        match (ctl >> 2) & 0x03 {
            0 => Supervisory::Rr,
            1 => Supervisory::Rnr,
            2 => Supervisory::Rej,
            _ => Supervisory::Srej,
        }
    }
}

/// The kind of a U frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unnumbered {
    Sabm,
    /// SABM extended: modulo 128 (AX.25 2.2).
    Sabme,
    Disc,
    Dm,
    Ua,
    Frmr,
    Ui,
    /// Exchange identification (AX.25 2.2).
    Xid,
    /// Test (AX.25 2.2).
    Test,
    /// No kind AX.25 knows: the control field without P/F.
    Other(u8),
}

impl Unnumbered {
    /// The control field without P/F.
    fn code(self) -> u8 {
        match self {
            Unnumbered::Sabm => 0x2F,
            Unnumbered::Sabme => 0x6F,
            Unnumbered::Disc => 0x43,
            Unnumbered::Dm => 0x0F,
            Unnumbered::Ua => 0x63,
            Unnumbered::Frmr => 0x87,
            Unnumbered::Ui => 0x03,
            Unnumbered::Xid => CTL_XID,
            Unnumbered::Test => 0xE3,
            Unnumbered::Other(c) => c,
        }
    }

    fn from_code(c: u8) -> Unnumbered {
        [
            Unnumbered::Sabm,
            Unnumbered::Sabme,
            Unnumbered::Disc,
            Unnumbered::Dm,
            Unnumbered::Ua,
            Unnumbered::Frmr,
            Unnumbered::Ui,
            Unnumbered::Xid,
            Unnumbered::Test,
        ]
        .into_iter()
        .find(|u| u.code() == c)
        .unwrap_or(Unnumbered::Other(c))
    }
}

/// The control field of a frame without its P/F bit ([`Frame::pf`]): the frame's kind and
/// sequence numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    I { ns: u8, nr: u8 },
    S { kind: Supervisory, nr: u8 },
    U(Unnumbered),
}

impl From<Unnumbered> for Control {
    fn from(u: Unnumbered) -> Control {
        Control::U(u)
    }
}

impl Default for Control {
    fn default() -> Control {
        Control::U(Unnumbered::Other(0))
    }
}

impl Control {
    /// The control field of a modulo 8 frame, its P/F bit ignored.
    pub fn from_byte(ctl: u8) -> Control {
        if ctl & 0x01 == 0 {
            Control::I { ns: (ctl >> 1) & 0x07, nr: ctl >> 5 }
        } else if ctl & 0x03 == 0x01 {
            Control::S { kind: Supervisory::from_bits(ctl), nr: ctl >> 5 }
        } else {
            Control::U(Unnumbered::from_code(ctl & !CTL_PF))
        }
    }

    /// The control field of a modulo 8 frame without P/F.
    fn byte(self) -> u8 {
        match self {
            Control::I { ns, nr } => (nr << 5) | (ns << 1),
            Control::S { kind, nr } => (nr << 5) | kind.bits(),
            Control::U(u) => u.code(),
        }
    }

    pub fn kind(self) -> FrameKind {
        match self {
            Control::I { .. } => FrameKind::I,
            Control::S { kind: Supervisory::Rr, .. } => FrameKind::RR,
            Control::S { kind: Supervisory::Rnr, .. } => FrameKind::RNR,
            Control::S { kind: Supervisory::Rej, .. } => FrameKind::REJ,
            Control::S { kind: Supervisory::Srej, .. } => FrameKind::SREJ,
            Control::U(Unnumbered::Sabm) => FrameKind::SABM,
            Control::U(Unnumbered::Sabme) => FrameKind::SABME,
            Control::U(Unnumbered::Disc) => FrameKind::DISC,
            Control::U(Unnumbered::Dm) => FrameKind::DM,
            Control::U(Unnumbered::Ua) => FrameKind::UA,
            Control::U(Unnumbered::Frmr) => FrameKind::FRMR,
            Control::U(Unnumbered::Ui) => FrameKind::UI,
            Control::U(Unnumbered::Xid) => FrameKind::XID,
            Control::U(Unnumbered::Test) => FrameKind::TEST,
            Control::U(Unnumbered::Other(_)) => FrameKind::Other,
        }
    }

    /// N(R) of an I or S frame.
    pub fn nr(self) -> Option<u8> {
        match self {
            Control::I { nr, .. } | Control::S { nr, .. } => Some(nr),
            Control::U(_) => None,
        }
    }

    /// N(S) of an I frame.
    pub fn ns(self) -> Option<u8> {
        match self {
            Control::I { ns, .. } => Some(ns),
            _ => None,
        }
    }
}

/// A station: call (1 to 6 letters and digits) and SSID 0..15.
#[derive(
    Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Callsign {
    /// The characters of the call, filled up with 0 (a call received ends with a character
    /// above the blank).
    call: [u8; 6],
    ssid: u8,
}

impl fmt::Debug for Callsign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Callsign").field("call", &self.call()).field("ssid", &self.ssid).finish()
    }
}

impl Callsign {
    /// Parses "DG1FAZ-3" as [`paxtypes::Callsign::parse`] does; no SSID is SSID 0. None if
    /// invalid.
    pub fn parse(s: &str) -> Option<Callsign> {
        paxtypes::Callsign::parse(s).map(Callsign::from)
    }

    /// Whether the call has 1 to 6 letters `A`-`Z` and digits. [`Frame::decode`] takes the
    /// address fields as they come; the engine ignores frames with an invalid call.
    pub fn is_valid(&self) -> bool {
        let c = self.call();
        !c.is_empty() && c.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    }

    /// The call without SSID.
    pub fn call(&self) -> &str {
        let len = self.call.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
        // ASCII: letters and digits, or 7-bit characters of an address field received
        std::str::from_utf8(&self.call[..len]).unwrap_or_default()
    }

    pub fn ssid(&self) -> u8 {
        self.ssid
    }

    /// The same call with the SSID `ssid` (0 to 15).
    pub fn with_ssid(self, ssid: u8) -> Callsign {
        Callsign { ssid: ssid & 15, ..self }
    }
}

/// The callsign as text knows it; no SSID is SSID 0.
impl From<paxtypes::Callsign> for Callsign {
    fn from(c: paxtypes::Callsign) -> Callsign {
        let mut call = [0; 6];
        for (to, from) in call.iter_mut().zip(c.base().bytes()) {
            *to = from;
        }
        Callsign { call, ssid: c.ssid().unwrap_or(0) }
    }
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
            f.write_str(self.call())?;
        } else {
            let safe: String = self
                .call()
                .chars()
                .map(|c| if ('!'..='~').contains(&c) { c } else { '?' })
                .collect();
            f.write_str(&safe)?;
        }
        if self.ssid != 0 { write!(f, "-{}", self.ssid) } else { Ok(()) }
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
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

/// The path reversed (towards the sender). A digipeater the frame has passed still has to
/// repeat the answer; one it has not reached yet counts as passed: the answer starts at the
/// digipeater whose turn it was (a node, see [`Engine::set_node_calls`]).
///
/// [`Engine::set_node_calls`]: crate::Engine::set_node_calls
pub(crate) fn reverse_path(via: &[Digi]) -> Vec<Digi> {
    via.iter().rev().map(|d| Digi { call: d.call, repeated: !d.repeated }).collect()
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
    /// The kind a control field of a modulo 8 frame means.
    pub fn from_ctl(ctl: u8) -> FrameKind {
        Control::from_byte(ctl).kind()
    }
}

/// A frame without FCS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub dest: Callsign,
    pub src: Callsign,
    pub via: Vec<Digi>,
    /// Kind and sequence numbers; I and UI frames carry a PID.
    pub control: Control,
    /// Modulo 128 (AX.25 2.2): the control field of I and S frames has two bytes.
    pub ext: bool,
    /// Command (V2 only; V1 frames count as responses).
    pub cmd: bool,
    /// Poll/final (V2 only).
    pub pf: bool,
    pub v2: bool,
    /// DAMA master marker: bit 0x20 of the source's SSID byte is clear.
    pub dama: bool,
    /// I and UI only.
    pub pid: u8,
    pub info: Vec<u8>,
}

/// The first byte of the control field is that of an I or S frame (with sequence numbers).
fn is_numbered(ctl: u8) -> bool {
    ctl & 0x01 == 0 || ctl & 0x03 == 0x01
}

/// Whether a frame received (without FCS) may be one by its length: two addresses and the
/// control byte, or the short header of a node's link ([`crate::Engine::set_compression`]),
/// which has bit 0 of its second byte set, and the control byte.
pub fn is_long_enough(raw: &[u8]) -> bool {
    let short = raw.get(1).is_some_and(|b| b & 1 != 0);
    raw.len() >= if short { 8 } else { 15 }
}

fn put_id(out: &mut Vec<u8>, a: &Callsign, bit7: bool, last: bool) {
    let c = a.call().as_bytes();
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
    let mut call = [0; 6];
    // trailing control characters and blanks dropped
    let len = s[..6].iter().rposition(|&b| b >> 1 > b' ').map_or(0, |i| i + 1);
    for (c, &b) in call.iter_mut().zip(&s[..len]) {
        *c = b >> 1;
    }
    Callsign { call, ssid: (s[6] >> 1) & 0x0F }
}

impl Frame {
    pub fn kind(&self) -> FrameKind {
        self.control.kind()
    }

    /// N(R) of an I or S frame.
    pub fn nr(&self) -> Option<u8> {
        self.control.nr()
    }

    /// N(S) of an I frame.
    pub fn ns(&self) -> Option<u8> {
        self.control.ns()
    }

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
        let pf = u8::from(self.pf);
        match self.control {
            Control::I { ns, nr } if self.ext => s.extend([ns << 1, (nr << 1) | pf]),
            Control::S { kind, nr } if self.ext => s.extend([kind.bits(), (nr << 1) | pf]),
            c => s.push(c.byte() | (pf << 4)),
        }
        if matches!(self.kind(), FrameKind::I | FrameKind::UI) {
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
        let ctl = s[p];
        p += 1;
        f.v2 = cd != cs;
        f.cmd = f.v2 && cd;
        let pf_bit = if ext && is_numbered(ctl) {
            let b = *s.get(p)?;
            p += 1;
            f.ext = true;
            f.control = if ctl & 0x01 == 0 {
                Control::I { ns: (ctl >> 1) & 0x7F, nr: b >> 1 }
            } else {
                Control::S { kind: Supervisory::from_bits(ctl), nr: b >> 1 }
            };
            b & 0x01 != 0
        } else {
            f.control = Control::from_byte(ctl);
            ctl & CTL_PF != 0
        };
        f.pf = f.v2 && pf_bit;
        if matches!(f.kind(), FrameKind::I | FrameKind::UI) {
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
        let mut f = Frame { control: Control::U(Unnumbered::Ui), ..Frame::default() };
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
            control: Control::I { ns: 100, nr: 77 },
            pf: true,
            pid: PID_TEXT,
            info: b"x".to_vec(),
            ..base.clone()
        };
        let s = i.encode();
        assert_eq!(&s[14..17], &[200, 155, PID_TEXT]);
        let d = Frame::decode_mod(&s, true).unwrap();
        assert_eq!(
            (d.kind(), d.ns(), d.nr(), d.pf, d.info.as_slice()),
            (FrameKind::I, Some(100), Some(77), true, &b"x"[..])
        );
        assert_eq!(d, i);
        // SREJ response N(R) 127 without final
        let srej = Frame {
            control: Control::S { kind: Supervisory::Srej, nr: 127 },
            cmd: false,
            ..base.clone()
        };
        let s = srej.encode();
        assert_eq!(&s[14..], &[0x0D, 0xFE]);
        let d = Frame::decode_mod(&s, true).unwrap();
        assert_eq!((d.kind(), d.nr(), d.pf, d.cmd), (FrameKind::SREJ, Some(127), false, false));
        // U frames keep one byte
        let ua = Frame { control: Control::U(Unnumbered::Ua), pf: true, cmd: false, ..base };
        let s = ua.encode();
        assert_eq!(s.len(), 15);
        assert_eq!(s[14], 0x73);
        assert_eq!(Frame::decode_mod(&s, true).unwrap().kind(), FrameKind::UA);
        // a two-byte control field cut short
        assert!(Frame::decode_mod(&srej.encode()[..15], true).is_none());
    }

    #[test]
    fn decode_rejects_short_and_unterminated() {
        assert!(Frame::decode(&[0x40; 14]).is_none());
        let mut f = Frame { control: Control::U(Unnumbered::Ui), ..Frame::default() };
        f.dest = Callsign::parse("A").unwrap();
        f.src = Callsign::parse("B").unwrap();
        let s = f.encode();
        // without PID
        assert!(Frame::decode(&s[..15]).is_none());
        assert!(Frame::decode(&s).is_some());
    }
}
