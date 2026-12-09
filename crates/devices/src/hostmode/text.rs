//! The texts of a hostmode TNC: version, link status messages, monitor headers, the path of a
//! link, the "L" status line. The monitor header is taken apart step by step, so that odd
//! headers give a predictable result.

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

/// FRACK in seconds from the answer to "F" (`Status.Frack`).
pub fn frack_seconds(value: u32, millisec: bool) -> u32 {
    let q = if millisec { value / 10 } else { value };
    if q <= 10 { 1 } else { (q + 5) / 10 }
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

fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// Whether `s` starts with `prefix`, case ignored.
pub fn starts_text(s: &str, prefix: &str) -> bool {
    starts_with_ci(s, prefix)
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
        if starts_with_ci(&s, prefix) {
            let rest: String = s.chars().skip(prefix.chars().count() + 1).collect();
            return Some((m, rest));
        }
    }
    None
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
    if starts_with_ci(&s, "CHANNEL NO") || starts_with_ci(&s, "***") {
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
    if starts_with_ci(&u, "SCS - ") {
        u.drain(..6);
    }
    if starts_with_ci(&u, "NO MODEM") { None } else { Some(u) }
}

// String helpers on characters, positions 1-based.

fn pos(h: &[char], pat: &str) -> usize {
    let p: Vec<char> = pat.chars().collect();
    if p.is_empty() || p.len() > h.len() {
        return 0;
    }
    (0..=h.len() - p.len()).find(|&i| h[i..i + p.len()] == p[..]).map_or(0, |i| i + 1)
}

fn copy(h: &[char], index: usize, count: isize) -> String {
    if count <= 0 || index == 0 || index > h.len() {
        return String::new();
    }
    let end = (index - 1 + count as usize).min(h.len());
    h[index - 1..end].iter().collect()
}

fn delete(h: &mut Vec<char>, index: usize, count: usize) {
    if index == 0 || index > h.len() || count == 0 {
        return;
    }
    let end = (index - 1 + count).min(h.len());
    h.drain(index - 1..end);
}

/// The value of a digit; 0 for anything else.
fn digit(c: char) -> u8 {
    c.to_digit(10).unwrap_or(0) as u8
}

/// Reads a monitor header ("1:fm DG1FAZ to DB0DAR-8 via DB0AIS ctl RR4-") into `f`; false
/// when it is none. Fields not in the header keep their values.
pub fn monitor_header(text: &str, f: &mut MonitorFrame) -> bool {
    let mut h: Vec<char> = text.chars().collect();
    if h.len() < 9 {
        return false;
    }
    f.sent = false;
    f.port = if h[1] == ':' && h[0].is_ascii_digit() { digit(h[0]) } else { 0 };

    let i = pos(&h, "fm ");
    delete(&mut h, 1, i + 2);
    let i = pos(&h, " ");
    f.src = copy(&h, 1, i as isize - 1);
    delete(&mut h, 1, i);

    let i = pos(&h, "to ");
    delete(&mut h, 1, i + 2);
    let i = pos(&h, " ");
    f.dest = copy(&h, 1, i as isize - 1);
    delete(&mut h, 1, i);

    let i = pos(&h, "via ");
    if i > 0 {
        delete(&mut h, 1, i + 3);
        let i = pos(&h, " ctl ");
        f.digis = copy(&h, 1, i as isize - 1);
        delete(&mut h, 1, i);
    } else {
        f.digis.clear();
    }

    let i = pos(&h, "ctl ");
    delete(&mut h, 1, i + 3);
    if h.len() < 2 {
        return false;
    }
    let s = copy(&h, 1, 2);
    f.rx_seq = 0;
    f.tx_seq = 0;
    if s.starts_with('I') {
        f.kind = FrameType::I;
        if h.len() >= 3 {
            f.rx_seq = digit(h[1]);
            f.tx_seq = digit(h[2]);
        }
        delete(&mut h, 1, 3);
    } else {
        let (kind, skip, seq_at) = match s.as_str() {
            "RR" => (FrameType::Rr, 3, Some(3)),
            // "RNR3v": the sequence number follows the third letter, as with REJ
            "RN" => (FrameType::Rnr, 4, Some(4)),
            "RE" => (FrameType::Rej, 4, Some(4)),
            "SA" => (FrameType::Sabm, 4, None),
            "DI" => (FrameType::Disc, 4, None),
            "DM" => (FrameType::Dm, 2, None),
            "UA" => (FrameType::Ua, 2, None),
            "FR" => (FrameType::Frmr, 4, None),
            "UI" => (FrameType::Ui, 2, None),
            _ => return false,
        };
        f.kind = kind;
        if let Some(n) = seq_at
            && h.len() >= n
        {
            f.rx_seq = digit(h[n - 1]);
        }
        delete(&mut h, 1, skip);
    }

    let Some(&mark) = h.first() else {
        return false;
    };
    // not from the previous frame if the marker is missing
    (f.command, f.poll_final) = match mark {
        '+' => (true, true),
        '-' => (false, true),
        '^' => (true, false),
        _ => (false, false),
    };
    delete(&mut h, 1, 1);

    let i = pos(&h, "pid ");
    f.pid = if i > 0 {
        delete(&mut h, 1, i + 3);
        let p = copy(&h, 1, 2);
        if p.is_empty() { 0 } else { u8::from_str_radix(&p, 16).unwrap_or(0) }
    } else {
        0
    };
    f.dama = pos(&h, "[DAMA]") > 0;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut f = MonitorFrame::default();
        assert!(monitor_header("fm DL1XYZ to DB0ABC ctl RRx-", &mut f));
        assert_eq!((f.kind, f.rx_seq), (FrameType::Rr, 0));
        assert!(monitor_header("fm DL1XYZ to DB0ABC ctl Iäö^ pid F0", &mut f));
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
        let mut f = MonitorFrame::default();
        assert!(monitor_header("1:fm DG1FAZ to DB0DAR-8 via DB0AIS ctl RR4-", &mut f));
        assert_eq!(f.port, 1);
        assert_eq!(f.src, "DG1FAZ");
        assert_eq!(f.dest, "DB0DAR-8");
        assert_eq!(f.digis, "DB0AIS");
        assert_eq!(f.kind, FrameType::Rr);
        assert_eq!(f.rx_seq, 4);
        assert!(!f.command && f.poll_final);

        assert!(monitor_header("fm DL1XYZ to DB0ABC ctl I32^ pid F0 [DAMA]", &mut f));
        assert_eq!((f.port, f.digis.as_str()), (0, ""));
        assert_eq!(f.kind, FrameType::I);
        assert_eq!((f.rx_seq, f.tx_seq), (3, 2));
        assert!(f.command && !f.poll_final);
        assert_eq!(f.pid, 0xF0);
        assert!(f.dama);

        assert!(monitor_header("fm DL1XYZ to CQ ctl UI^ pid F0", &mut f));
        assert_eq!(f.kind, FrameType::Ui);
        assert!(!f.dama);

        assert!(monitor_header("fm DL1XYZ to DB0ABC ctl RNR3v", &mut f));
        assert_eq!((f.kind, f.rx_seq), (FrameType::Rnr, 3));
        assert!(!f.command && !f.poll_final);

        assert!(monitor_header("fm DL1XYZ to DB0ABC ctl SABM+", &mut f));
        assert_eq!(f.kind, FrameType::Sabm);
        assert!(f.command && f.poll_final);

        assert!(!monitor_header("short", &mut f));
        assert!(!monitor_header("fm DL1XYZ to DB0ABC ctl XX+", &mut f));
        assert!(!monitor_header("fm DL1XYZ to DB0ABC ctl UA", &mut f));
    }
}
