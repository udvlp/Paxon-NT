//! The texts of a hostmode TNC: version, link status messages, monitor headers, the path of a
//! link, the "L" status line. A monitor header is read only when it has all its parts ("fm",
//! "to", "ctl", "via" before " ctl "); a damaged one is passed over.

use super::{FrameType, MonitorFrame};

/// What the answer to "V" says about the TNC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firmware {
    /// "TNC2", "TNC3", "PTC-II" or "Hostmode"
    pub name: &'static str,
    /// FRACK is given in milliseconds.
    pub millisec: bool,
    pub ptc: bool,
}

pub fn firmware(version: &str) -> Firmware {
    let v = version.to_uppercase();
    let (name, millisec, ptc) = if v.contains("TNC2") {
        ("TNC2", false, false)
    } else if v.contains("TURBO-FIRMWARE") {
        ("TNC3", true, false)
    } else if v.contains("PTC-II") {
        ("PTC-II", true, true)
    } else {
        ("Hostmode", false, false)
    };
    Firmware { name, millisec, ptc }
}

/// Whether the answer to "V" is that of an SCS modem, which tells its type in terminal mode
/// ([`modem_type`]). The Tracker and the DSP TNC do not know that question.
pub fn is_scs(version: &str) -> bool {
    let v = version.to_uppercase();
    ["PTC", "SCS", "DRAGON", "DR-"].iter().any(|s| v.contains(s))
        && !["TRACKER", "TNC"].iter().any(|s| v.contains(s))
}

/// The type of an SCS modem in its answer to "V #" ("#0:H#1:1.23#2:..."): the letter of the
/// property 0.
pub fn modem_type(answer: &str) -> Option<char> {
    let (_, rest) = answer.split_once("#0:")?;
    let mut rest = rest.chars();
    let letter = rest.next().filter(char::is_ascii_uppercase)?;
    rest.next().is_some_and(|c| c == '#' || c.is_whitespace()).then_some(letter)
}

/// The name of a modem of the DR series, which has one packet port and the Pactor port, from its
/// type ([`modem_type`]) or, without one, its version; None for another modem (a PTC). As
/// delivered these modems call themselves PTC-IIpro ("PTCC 1"), so the type goes first.
pub fn dr_modem(kind: Option<char>, version: &str) -> Option<&'static str> {
    match kind {
        Some('H') => return Some("DR-7800"),
        // ("V #" of a DR-9400 gives this one too, "V ###" its own)
        Some('I') => return Some("DR-7400"),
        Some('K') => return Some("DR-7000"),
        Some('U') => return Some("DR-9400"),
        _ => {}
    }
    let v = version.to_uppercase();
    let names = ["DR-7000", "DR-7400", "DR-7800", "DR-9400"];
    names.into_iter().find(|n| v.contains(n)).or_else(|| {
        let families = ["P4dragon", "PXdragon"];
        families.into_iter().find(|n| v.contains(&n.to_uppercase()))
    })
}

/// FRACK in seconds from the answer to "F" (`Status.Frack`).
pub fn frack_seconds(value: u32, millisec: bool) -> u32 {
    let q = if millisec { value / 10 } else { value };
    if q <= 10 { 1 } else { q.saturating_add(5) / 10 }
}

/// The answer to "L" on a link channel: link status messages, receive frames, send frames,
/// unacknowledged frames, tries, link state. None when it is no status line.
pub fn tnc_status(text: &str) -> Option<[u32; 6]> {
    let mut st = [0u32; 6];
    let mut k = 0;
    for c in text.chars() {
        if c == ' ' {
            k += 1;
            if k >= st.len() {
                break;
            }
        } else {
            // not a status line: no half-read values
            let d = c.to_digit(10)?;
            st[k] = st[k].saturating_mul(10).saturating_add(d);
        }
    }
    Some(st)
}

/// Frames of a link the TNC still holds: to send and unacknowledged (of [`tnc_status`]).
pub fn tnc_frames(st: &[u32; 6]) -> u32 {
    st[2].saturating_add(st[3])
}

/// The link status messages of code 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMessage {
    Busy,
    Connected,
    LinkResetFm,
    LinkResetTo,
    Disconnected,
    LinkFailure,
    ConnectRequest,
    FrameReject,
}

const LINK_MESSAGES: [(&str, LinkMessage); 8] = [
    ("BUSY fm", LinkMessage::Busy),
    ("CONNECTED to", LinkMessage::Connected),
    ("LINK RESET fm", LinkMessage::LinkResetFm),
    ("LINK RESET to", LinkMessage::LinkResetTo),
    ("DISCONNECTED fm", LinkMessage::Disconnected),
    ("LINK FAILURE with", LinkMessage::LinkFailure),
    ("CONNECT REQUEST fm", LinkMessage::ConnectRequest),
    ("FRAME REJECT", LinkMessage::FrameReject),
];

/// Whether `s` starts with `prefix`, case ignored.
pub fn starts_text(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// "1:(3) CONNECTED to DB0ABC via DB0XYZ": the message and what follows it
/// ("DB0ABC via DB0XYZ"). The port and the channel in front are skipped.
pub fn link_message(text: &str) -> Option<(LinkMessage, String)> {
    let mut s: Vec<char> = text.chars().collect();
    // the port ("1:") within the first six characters
    if let Some(i) = s.iter().take(6).position(|&c| c == ':') {
        s.drain(..=i);
    }
    if s.first() == Some(&' ') {
        s.remove(0);
    }
    if s.first() == Some(&'(')
        && let Some(i) = s.iter().position(|&c| c == ')')
    {
        s.drain(..=i);
        while s.first().is_some_and(|c| c.is_whitespace() || (*c as u32) < 32) {
            s.remove(0);
        }
    }
    let s: String = s.into_iter().collect();
    for (prefix, m) in LINK_MESSAGES {
        if starts_text(&s, prefix) {
            let rest: String = s.chars().skip(prefix.chars().count() + 1).collect();
            return Some((m, rest));
        }
    }
    None
}

/// The radio port in front of the station in a link status message: "1:DB0ABC" gives 1.
pub fn connect_port(s: &str) -> Option<u8> {
    let (port, _) = s.split_once(':').filter(|(p, _)| p.len() == 1)?;
    port.parse().ok()
}

/// The station from a link status message: "1:DB0ABC via DB0XYZ - 12.03.26" gives
/// "DB0ABC DB0XYZ".
pub fn connect_path(s: &str) -> String {
    let mut s = s.to_string();
    if s.len() >= 3 && s.as_bytes()[1] == b':' {
        s.drain(..2);
    }
    if let Some(i) = s.find(" -") {
        s.truncate(i);
    }
    if let Some(i) = s.find(" via ") {
        s.replace_range(i..i + 4, "");
    }
    s.trim().to_string()
}

/// The answer (code 1) to "C" without arguments on a link channel: the path of the link
/// ("DB0ABC DB0XYZ"), or None when the channel has no link.
pub fn command_c_path(text: &str) -> Option<String> {
    let mut s = text.to_string();
    if let Some(i) = s.find(':')
        && i < 8
    {
        s.drain(..=i);
    }
    if s.starts_with(' ') {
        s.remove(0);
    }
    if starts_text(&s, "CHANNEL NO") || starts_text(&s, "***") {
        return None;
    }
    if let Some(i) = s.find(" via ") {
        s.replace_range(i..i + 4, "");
    }
    Some(s)
}

/// A path as entered compared with the TNC's: case, "VIA"/"V", "-0" and repeated blanks do
/// not count.
pub fn normalize_path(path: &str) -> String {
    path.to_uppercase()
        .split(' ')
        .filter(|s| !s.is_empty() && *s != "VIA" && *s != "V")
        .map(|s| if s.len() > 2 && s.ends_with("-0") { &s[..s.len() - 2] } else { s })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn same_path(a: &str, b: &str) -> bool {
    normalize_path(a) == normalize_path(b)
}

/// The modem of a PTC port from the answer to "%B" ("Current port settings: SCS - 1200/2400
/// Bd AFSK MODEM at 1200 baud."); None for "NO MODEM".
pub fn ptc_port_name(text: &str) -> Option<String> {
    let mut u: String = text.chars().filter(|&c| c != '\r').collect();
    if let Some(i) = u.find("settings: ") {
        u.drain(..i + 10);
    }
    if starts_text(&u, "SCS - ") {
        u.drain(..6);
    }
    if starts_text(&u, "NO MODEM") { None } else { Some(u) }
}

/// The value of a digit; 0 for anything else.
fn digit(c: char) -> u8 {
    c.to_digit(10).unwrap_or(0) as u8
}

/// The frame types as TheFirmware names them, with the count of sequence numbers behind.
const CONTROLS: [(&str, FrameType, u8); 10] = [
    ("I", FrameType::I, 2),
    ("RR", FrameType::Rr, 1),
    ("RNR", FrameType::Rnr, 1),
    ("REJ", FrameType::Rej, 1),
    ("SABM", FrameType::Sabm, 0),
    ("DISC", FrameType::Disc, 0),
    ("DM", FrameType::Dm, 0),
    ("UA", FrameType::Ua, 0),
    ("FRMR", FrameType::Frmr, 0),
    ("UI", FrameType::Ui, 0),
];

/// A monitor header ("1:fm DG1FAZ to DB0DAR-8 via DB0AIS ctl RR4-"); `None` when it is none.
pub fn monitor_header(text: &str) -> Option<MonitorFrame> {
    if text.chars().count() < 9 {
        return None;
    }
    let mut f = MonitorFrame::default();
    let mut start = text.chars();
    if let (Some(n), Some(':')) = (start.next(), start.next())
        && n.is_ascii_digit()
    {
        f.port = digit(n);
    }
    let rest = &text[text.find("fm ")? + 3..];
    let (src, rest) = rest.split_once(' ')?;
    let rest = &rest[rest.find("to ")? + 3..];
    let (dest, rest) = rest.split_once(' ')?;
    (f.src, f.dest) = (src.to_string(), dest.to_string());
    let rest = match rest.find("via ") {
        Some(i) => {
            let digis = &rest[i + 4..];
            let end = digis.find(" ctl ")?;
            f.digis = digis[..end].to_string();
            &digis[end..]
        }
        None => rest,
    };
    // "I32^", "RR4-", "RNR3v", "SABM+", "UI^", "FRMR870001-": the kind, the sequence numbers
    // (of an FRMR its bytes in hex), the marker of command and poll/final. A frame of AX.25
    // version 1 has no marker without poll or final ("RR4", "UA") and '!' with it
    let ctl = &rest[rest.find("ctl ")? + 4..];
    let (kind, numbers) =
        CONTROLS.iter().find(|(name, ..)| ctl.starts_with(name)).map(|c| (c.1, c.2))?;
    f.kind = kind;
    let mut tail = ctl.trim_start_matches(|c: char| c.is_ascii_uppercase()).chars();
    if numbers > 0 {
        f.rx_seq = digit(tail.next()?);
    }
    if numbers > 1 {
        f.tx_seq = digit(tail.next()?);
    }
    let tail = tail.as_str();
    let tail = if kind == FrameType::Frmr {
        tail.trim_start_matches(|c: char| c.is_ascii_hexdigit())
    } else {
        tail
    };
    (f.command, f.poll_final) = match tail.chars().next() {
        Some('+') => (true, true),
        Some('-' | '!') => (false, true),
        Some('^') => (true, false),
        _ => (false, false),
    };
    if let Some(i) = tail.find("pid ") {
        let pid: String = tail[i + 4..].chars().take(2).collect();
        f.pid = u8::from_str_radix(&pid, 16).unwrap_or(0);
    }
    f.dama = tail.contains("[DAMA]");
    Some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(text: &str) -> MonitorFrame {
        monitor_header(text).unwrap_or_else(|| panic!("{text:?} is a monitor header"))
    }

    #[test]
    fn firmwares() {
        assert_eq!(firmware("TNC2 TheFirmware V2.7").name, "TNC2");
        let t3 = firmware("Turbo-Firmware 1.0");
        assert_eq!((t3.name, t3.millisec, t3.ptc), ("TNC3", true, false));
        assert!(firmware("SCS PTC-IIpro").ptc);
        assert_eq!(firmware("whatever").name, "Hostmode");
        assert_eq!(frack_seconds(40, false), 4);
        assert_eq!(frack_seconds(8, false), 1);
        assert_eq!(frack_seconds(3000, true), 30);
        assert_eq!(frack_seconds(u32::MAX, false), u32::MAX / 10);
    }

    #[test]
    fn status_lines() {
        assert_eq!(tnc_status("0 1 2 3 4 14"), Some([0, 1, 2, 3, 4, 14]));
        assert_eq!(tnc_status("0 0"), Some([0, 0, 0, 0, 0, 0]));
        assert_eq!(tnc_status("INVALID CHANNEL"), None);
        assert_eq!(tnc_status("1 2 3 4 5 6 7"), Some([1, 2, 3, 4, 5, 6]));
    }

    #[test]
    fn status_line_with_huge_numbers() {
        let st = tnc_status("0 0 4294967295 1 0 99999999999").unwrap();
        assert_eq!(st, [0, 0, u32::MAX, 1, 0, u32::MAX]);
        assert_eq!(tnc_frames(&st), u32::MAX);
        assert_eq!(tnc_frames(&[0, 0, 2, 3, 0, 0]), 5);
    }

    #[test]
    fn monitor_header_without_sequence_numbers() {
        let f = header("fm DL1XYZ to DB0ABC ctl RRx-");
        assert_eq!((f.kind, f.rx_seq), (FrameType::Rr, 0));
        let f = header("fm DL1XYZ to DB0ABC ctl Iäö^ pid F0");
        assert_eq!((f.kind, f.rx_seq, f.tx_seq), (FrameType::I, 0, 0));
    }

    #[test]
    fn link_messages() {
        assert_eq!(
            link_message("(3) CONNECTED to DB0ABC via DB0XYZ"),
            Some((LinkMessage::Connected, "DB0ABC via DB0XYZ".into()))
        );
        assert_eq!(
            link_message("1:(12) disconnected fm DL1XYZ"),
            Some((LinkMessage::Disconnected, "DL1XYZ".into()))
        );
        assert_eq!(
            link_message("(2) LINK RESET to DB0ABC"),
            Some((LinkMessage::LinkResetTo, "DB0ABC".into()))
        );
        assert_eq!(
            link_message("(2) FRAME REJECT 87 00 01"),
            Some((LinkMessage::FrameReject, "87 00 01".into()))
        );
        assert_eq!(link_message("(2) something else"), None);
    }

    #[test]
    fn paths() {
        assert_eq!(connect_path("DB0ABC via DB0XYZ"), "DB0ABC DB0XYZ");
        assert_eq!(connect_path("1:DB0ABC - 12.03.26 10:00"), "DB0ABC");
        assert_eq!(connect_port("1:DB0ABC - 12.03.26 10:00"), Some(1));
        assert_eq!(connect_port("DB0ABC - 12.03.26 10:00"), None);
        assert_eq!(command_c_path("1:DB0ABC via DB0XYZ"), Some("DB0ABC DB0XYZ".into()));
        assert_eq!(command_c_path("DL1XYZ-3"), Some("DL1XYZ-3".into()));
        assert_eq!(command_c_path("CHANNEL NOT CONNECTED"), None);
        assert_eq!(command_c_path("1: CHANNEL NOT CONNECTED"), None);
        assert_eq!(command_c_path("*** SIMULTANEOUS"), None);
        assert!(same_path("db0abc-0 via  DB0XYZ", "DB0ABC DB0XYZ"));
        assert!(same_path("DB0ABC v DB0XYZ", "DB0ABC DB0XYZ"));
        assert!(!same_path("DB0ABC", "DB0ABC DB0XYZ"));
    }

    #[test]
    fn ptc_ports() {
        assert_eq!(
            ptc_port_name("Current port settings: SCS - 1200/2400 Bd AFSK MODEM\r"),
            Some("1200/2400 Bd AFSK MODEM".into())
        );
        assert_eq!(ptc_port_name("Current port settings: NO MODEM"), None);
    }

    #[test]
    fn monitor_headers() {
        let f = header("1:fm DG1FAZ to DB0DAR-8 via DB0AIS ctl RR4-");
        assert_eq!(f.port, 1);
        assert_eq!(f.src, "DG1FAZ");
        assert_eq!(f.dest, "DB0DAR-8");
        assert_eq!(f.digis, "DB0AIS");
        assert_eq!(f.kind, FrameType::Rr);
        assert_eq!(f.rx_seq, 4);
        assert!(!f.command && f.poll_final);

        let f = header("fm DL1XYZ to DB0ABC ctl I32^ pid F0 [DAMA]");
        assert_eq!((f.port, f.digis.as_str()), (0, ""));
        assert_eq!(f.kind, FrameType::I);
        assert_eq!((f.rx_seq, f.tx_seq), (3, 2));
        assert!(f.command && !f.poll_final);
        assert_eq!(f.pid, 0xF0);
        assert!(f.dama);

        let f = header("fm DL1XYZ to CQ ctl UI^ pid F0");
        assert_eq!(f.kind, FrameType::Ui);
        assert!(!f.dama);

        let f = header("fm DL1XYZ to DB0ABC ctl RNR3v");
        assert_eq!((f.kind, f.rx_seq), (FrameType::Rnr, 3));
        assert!(!f.command && !f.poll_final);

        let f = header("fm DL1XYZ to DB0ABC ctl SABM+");
        assert_eq!(f.kind, FrameType::Sabm);
        assert!(f.command && f.poll_final);

        assert_eq!(monitor_header("short"), None);
        assert_eq!(monitor_header("fm DL1XYZ to DB0ABC ctl XX+"), None);
        // damaged: the name of the frame or its numbers cut off
        assert_eq!(monitor_header("fm DL1XYZ to DB0ABC ctl SAB"), None);
        assert_eq!(monitor_header("fm DL1XYZ to DB0ABC ctl RR"), None);
        assert_eq!(monitor_header("fm DL1XYZ to DB0ABC ctl I3"), None);
    }

    /// Frames of AX.25 version 1: no marker without poll or final, '!' with it. An FRMR has
    /// its bytes in front of the marker.
    #[test]
    fn monitor_headers_of_version_1_and_frmr() {
        let short = |text: &str| {
            let f = header(&format!("fm DL1XYZ to DB0ABC ctl {text}"));
            (f.kind, f.rx_seq, f.tx_seq, f.command, f.poll_final)
        };
        assert_eq!(short("UA"), (FrameType::Ua, 0, 0, false, false));
        assert_eq!(short("RR4"), (FrameType::Rr, 4, 0, false, false));
        assert_eq!(short("RR4!"), (FrameType::Rr, 4, 0, false, true));
        assert_eq!(short("SABM!"), (FrameType::Sabm, 0, 0, false, true));
        assert_eq!(short("I32 pid F0"), (FrameType::I, 3, 2, false, false));
        assert_eq!(short("FRMR870001-"), (FrameType::Frmr, 0, 0, false, true));
        assert_eq!(short("FRMR87A00Cv"), (FrameType::Frmr, 0, 0, false, false));
        assert_eq!(short("DM - 23.12.26 17:00:00"), (FrameType::Dm, 0, 0, false, false));
        assert!(header("fm DL1XYZ to DB0ABC ctl UA [DAMA]").dama);
    }
}
