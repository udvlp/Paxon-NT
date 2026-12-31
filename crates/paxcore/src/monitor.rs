//! The monitor: which frames are shown and how.

use ax25::{Frame, FrameKind, PID_TEXT, via_to_string};
use devices::hostmode::{FrameType, MonitorFrame};

use crate::api::monitor as m;
use crate::say::Words;

pub(crate) mod filter;
pub use filter::lists_call;
pub mod layer3;

/// A frame for the monitor channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonitorLine {
    /// "[000: DG1FAZ > DB0ABC v DB0XY* I21^]"
    pub header: String,
    /// The content as bytes (empty if not shown).
    pub text: Vec<u8>,
    pub sent: bool,
}

/// Bytes that make a frame look binary: 0 readable, more for
/// unlikely bytes; four points in the first 24 bytes and it is binary. Code page 1252 and
/// DOS umlauts count as readable.
fn unreadable(b: u8) -> u32 {
    match b {
        0x0D | 0x20..=0x7E | 0x80 => 0,
        0xE4 | 0xF6 | 0xFC | 0xC4 | 0xD6 | 0xDC | 0xDF => 0,
        0x81 | 0x84 | 0x8E | 0x94 | 0x99 | 0x9A | 0xE1 => 0,
        0x00 | 0xC0 => 4,
        0x7F | 0xFE | 0xFF => 3,
        _ => 1,
    }
}

/// Bytes of a frame [`looks_binary`] looks at.
const LOOKED_AT: usize = 24;

/// Whether `s` is text in UTF-8 with characters beyond ASCII and no control characters but line
/// ends and tabs. A character cut at the start (its first bytes were in the frame before) or at
/// the end counts as text.
fn is_utf8_text(s: &[u8]) -> bool {
    let cut = s.iter().take(3).take_while(|b| (0x80..=0xBF).contains(*b)).count();
    let s = &s[cut..];
    let s = &s[..s.len() - crate::text::utf8_tail(s)];
    std::str::from_utf8(s).is_ok_and(|t| {
        !t.is_ascii() && !t.chars().any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    })
}

/// Whether the information field is shown as `BIN<len>` instead of its content.
pub fn looks_binary(pid: u8, info: &[u8]) -> bool {
    if pid != PID_TEXT {
        return true;
    }
    let n = info.len().min(LOOKED_AT);
    if is_utf8_text(&info[..n]) {
        return false;
    }
    let mut sum = 0;
    for &b in info[..n].iter().rev() {
        sum += unreadable(b);
        if sum >= 4 {
            return true;
        }
    }
    false
}

/// The monitor line of a frame of port `device` with the [`m`] flags; None if the flags hide it.
pub fn format(
    frame: &Frame,
    sent: bool,
    device: u32,
    flags: u32,
    say: Words,
) -> Option<MonitorLine> {
    let kind = match frame.kind() {
        FrameKind::I => Some(FrameType::I),
        FrameKind::RR => Some(FrameType::Rr),
        FrameKind::RNR => Some(FrameType::Rnr),
        FrameKind::REJ => Some(FrameType::Rej),
        FrameKind::SABM => Some(FrameType::Sabm),
        FrameKind::DISC => Some(FrameType::Disc),
        FrameKind::DM => Some(FrameType::Dm),
        FrameKind::UA => Some(FrameType::Ua),
        FrameKind::FRMR => Some(FrameType::Frmr),
        FrameKind::UI => Some(FrameType::Ui),
        FrameKind::SABME => Some(FrameType::Sabme),
        FrameKind::SREJ => Some(FrameType::Srej),
        FrameKind::XID => Some(FrameType::Xid),
        FrameKind::TEST => Some(FrameType::Test),
        _ => None,
    };
    let m = MonitorFrame {
        port: 0,
        src: frame.src.to_string(),
        dest: frame.dest.to_string(),
        digis: via_to_string(&frame.via, true),
        pid: frame.pid,
        kind: kind.unwrap_or(FrameType::Ui),
        rx_seq: frame.nr().unwrap_or(0),
        tx_seq: frame.ns().unwrap_or(0),
        command: frame.cmd,
        poll_final: frame.pf,
        dama: frame.dama,
        sent,
        text: frame.info.clone(),
    };
    render(&m, kind, device, flags, say)
}

/// The header of `line` with the time of day `at` in front, to the millisecond:
/// "[14:05:33.120 000: DG1FAZ > DB0ABC RR1-]" (the setting Timestamp).
pub fn stamp(line: &mut MonitorLine, at: jiff::civil::DateTime) {
    let time =
        format!("{:02}:{:02}:{:02}.{:03}", at.hour(), at.minute(), at.second(), at.millisecond());
    line.header = match line.header.strip_prefix('[') {
        Some(rest) => format!("[{time} {rest}"),
        None => format!("{time} {}", line.header),
    };
}

/// The frame as the prompt of the node shows it to its sysop, on the port with the number
/// `number`: "[14: DG1FAZ > DB0ABC I21^]", then its content, lines ending with CR. The words are
/// English like all texts of the node; APRS therefore stays as it was sent. The lines of the
/// content are indented: at the start of a line the program of the sysop would take it for a
/// remote command or for the begin of a transfer.
pub(crate) fn plain(frame: &Frame, sent: bool, number: u32) -> Vec<u8> {
    let flags = m::STATUS | m::INFORMATION | m::INFORMATION_CONTENT | m::UNPROTO;
    // (only APRS has words)
    let Some(mut line) = format(frame, sent, 0, flags, &|_| String::new()) else {
        return Vec::new();
    };
    if frame.kind() == FrameKind::UI && frame.pid == PID_TEXT {
        line.text.clone_from(&frame.info);
    }
    let mut out = match line.header.strip_prefix('[') {
        Some(rest) => format!("[{number}: {rest}\r"),
        None => format!("{number}: {}\r", line.header),
    }
    .into_bytes();
    for l in line.text.split(|b| matches!(b, b'\r' | b'\n')).filter(|l| !l.is_empty()) {
        out.extend(b"  ");
        out.extend(l.iter().map(|&b| if b < 0x20 || b == 0x7F { b'.' } else { b }));
        out.push(b'\r');
    }
    out
}

/// The monitor line of a frame a link port (hostmode TNC, FlexNet) reports.
pub fn format_link(
    frame: &MonitorFrame,
    device: u32,
    flags: u32,
    say: Words,
) -> Option<MonitorLine> {
    render(frame, Some(frame.kind), device, flags, say)
}

/// The text of a monitor line; `kind` None: a frame type without a name ("???").
fn render(
    frame: &MonitorFrame,
    kind: Option<FrameType>,
    device: u32,
    flags: u32,
    say: Words,
) -> Option<MonitorLine> {
    let (show, content) = match kind {
        Some(FrameType::I) => (flags & m::INFORMATION != 0, flags & m::INFORMATION_CONTENT != 0),
        Some(FrameType::Ui) => (flags & m::UNPROTO != 0, true),
        _ => (flags & m::STATUS != 0, false),
    };
    if !show || frame.src.is_empty() {
        return None;
    }
    let u = if frame.digis.is_empty() { String::new() } else { format!(" v {}", frame.digis) };
    let (nr, ns) = (frame.rx_seq, frame.tx_seq);
    let t = match kind {
        Some(FrameType::I) => format!("I{nr}{ns}"),
        Some(FrameType::Rr) => format!("RR{nr}"),
        Some(FrameType::Rnr) => format!("RNR{nr}"),
        Some(FrameType::Rej) => format!("REJ{nr}"),
        Some(FrameType::Sabm) => "SABM".into(),
        Some(FrameType::Disc) => "DISC".into(),
        Some(FrameType::Dm) => "DM".into(),
        Some(FrameType::Ua) => "UA".into(),
        Some(FrameType::Frmr) => "FRMR".into(),
        Some(FrameType::Ui) => "UI".into(),
        Some(FrameType::Sabme) => "SABME".into(),
        Some(FrameType::Srej) => format!("SREJ{nr}"),
        Some(FrameType::Xid) => "XID".into(),
        Some(FrameType::Test) => "TEST".into(),
        None => "???".into(),
    };
    let v = match (frame.poll_final, frame.command) {
        (true, true) => "+",
        (true, false) => "-",
        (false, true) => "^",
        (false, false) => "v",
    };
    let is_i = kind == Some(FrameType::I);
    // another protocol than text (a hostmode TNC may not tell the PID of a UI frame: 0)
    let other = frame.pid != PID_TEXT && (is_i || kind == Some(FrameType::Ui) && frame.pid != 0);
    let x = if other { format!(" {}", layer3::pid_name(frame.pid)) } else { String::new() };
    let w = if frame.dama { " DAMA" } else { "" };
    let mut text = if content { frame.text.clone() } else { Vec::new() };
    // an APRS frame: one readable line in place of its text
    if kind == Some(FrameType::Ui)
        && frame.pid == PID_TEXT
        && let Some(line) = crate::aprs::decode(say, &frame.dest, &text)
    {
        text = line;
    }
    let mut b = String::new();
    let binary = flags & m::INFORMATION_BINARY != 0;
    if other
        && content
        && let Some(t) = layer3::describe(frame.pid, !is_i, &text, binary)
    {
        text = t;
    } else if (is_i || other) && content && !binary && looks_binary(frame.pid, &text) {
        b = format!(" BIN{}", text.len());
        text.clear();
    }
    let p =
        if flags & m::PORT != 0 { format!("{device}{:02}: ", frame.port) } else { String::new() };
    let header = format!("[{p}{} > {}{u} {t}{v}{w}{b}{x}]", frame.src, frame.dest);
    Some(MonitorLine { header, text, sent: frame.sent })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::say::german;
    use ax25::{Callsign, Control, Digi, Supervisory, Unnumbered};

    const I: Control = Control::I { ns: 1, nr: 2 };
    const RR: Control = Control::S { kind: Supervisory::Rr, nr: 2 };
    const UI: Control = Control::U(Unnumbered::Ui);

    fn frame(control: Control) -> Frame {
        Frame {
            dest: Callsign::parse("DB0ABC").unwrap(),
            src: Callsign::parse("DG1FAZ-1").unwrap(),
            via: vec![Digi { call: Callsign::parse("DB0XY").unwrap(), repeated: true }],
            control,
            cmd: true,
            v2: true,
            pid: PID_TEXT,
            info: b"Hallo\r".to_vec(),
            ..Frame::default()
        }
    }

    #[test]
    fn headers() {
        let l = format(&frame(I), true, 0, m::DEFAULT, &german).unwrap();
        assert_eq!(l.header, "[000: DG1FAZ-1 > DB0ABC v DB0XY* I21^]");
        assert_eq!(l.text, b"Hallo\r");
        let mut f = frame(RR);
        f.pf = true;
        f.cmd = false;
        f.via.clear();
        let l = format(&f, false, 1, m::STATUS, &german).unwrap();
        assert_eq!(l.header, "[DG1FAZ-1 > DB0ABC RR2-]");
        assert!(l.text.is_empty());
        assert!(format(&f, false, 1, m::INFORMATION, &german).is_none());
        let mut f = frame(I);
        f.info = vec![0, 1, 2, 3];
        let l = format(&f, false, 0, m::DEFAULT & !m::PORT, &german).unwrap();
        assert_eq!(l.header, "[DG1FAZ-1 > DB0ABC v DB0XY* I21^ BIN4]");
        f.pid = 0xCF;
        f.info = b"x".to_vec();
        let l = format(&f, false, 0, m::DEFAULT & !m::PORT, &german).unwrap();
        assert_eq!(l.header, "[DG1FAZ-1 > DB0ABC v DB0XY* I21^ BIN1 NET/ROM]");
    }

    /// An APRS UI frame shows one readable line in place of its text; other UI frames and the
    /// same text in an I frame show as they came.
    #[test]
    fn aprs_frames_are_read() {
        let mut f = frame(UI);
        f.dest = Callsign::parse("APDR15").unwrap();
        f.info = b"=5006.12N/00840.50E-Paxon".to_vec();
        let l = format(&f, false, 0, m::DEFAULT & !m::PORT, &german).unwrap();
        assert_eq!(l.header, "[DG1FAZ-1 > APDR15 v DB0XY* UI^]");
        assert_eq!(
            String::from_utf8(l.text).unwrap(),
            "Position 50°06.12'N 8°40.50'E (JO40IC), Haus \u{2013} Paxon"
        );
        f.info = b"Bake DB0ABC".to_vec();
        assert_eq!(format(&f, false, 0, m::DEFAULT, &german).unwrap().text, b"Bake DB0ABC");
        let mut i = frame(I);
        i.info = b"=5006.12N/00840.50E-Paxon".to_vec();
        assert_eq!(format(&i, false, 0, m::DEFAULT, &german).unwrap().text, i.info);
    }

    /// Frames of other protocols name it, UI frames too; those of nodes are to read, the
    /// others count their bytes unless binary data shows.
    #[test]
    fn frames_of_other_protocols() {
        let show = |control, pid, info: &[u8], flags| {
            let mut f = frame(control);
            f.via.clear();
            (f.pid, f.info) = (pid, info.to_vec());
            let l = format(&f, false, 0, flags & !m::PORT, &german).unwrap();
            let header = l.header.strip_prefix("[DG1FAZ-1 > DB0ABC ").unwrap().to_string();
            (header, String::from_utf8_lossy(&l.text).to_string())
        };
        let is = |header: &str, text: &str| (header.to_string(), text.to_string());
        assert_eq!(show(UI, 0xCC, b"E123", m::DEFAULT), is("UI^ BIN4 IP]", ""));
        let binary = m::DEFAULT | m::INFORMATION_BINARY;
        assert_eq!(show(UI, 0xCC, b"E123", binary), is("UI^ IP]", "E123"));
        assert_eq!(show(UI, 0xCF, b"\xFFNODE  ", m::DEFAULT), is("UI^ NET/ROM]", "NODES NODE"));
        assert_eq!(show(I, 0xCE, b"3+\r", m::DEFAULT), is("I21^ FLEXNET]", "TOKEN REQUEST"));
        assert_eq!(show(I, 0xC5, b"x", m::DEFAULT), is("I21^ BIN1 $C5]", ""));
        // the content of I frames hidden
        let hidden = m::DEFAULT & !m::INFORMATION_CONTENT;
        assert_eq!(show(I, 0xCE, b"3+\r", hidden), is("I21^ FLEXNET]", ""));
        // a TNC that does not tell the PID
        assert_eq!(show(UI, 0, b"Bake", m::DEFAULT), is("UI^]", "Bake"));
    }

    #[test]
    fn frames_of_ax25_2_2() {
        let name = |control: Control| {
            let mut f = frame(control);
            f.via.clear();
            f.ext = true;
            format(&f, false, 0, m::STATUS | m::INFORMATION, &german).unwrap().header
        };
        assert_eq!(name(Control::U(Unnumbered::Sabme)), "[DG1FAZ-1 > DB0ABC SABME^]");
        let srej = Control::S { kind: Supervisory::Srej, nr: 100 };
        assert_eq!(name(srej), "[DG1FAZ-1 > DB0ABC SREJ100^]");
        assert_eq!(name(Control::U(Unnumbered::Xid)), "[DG1FAZ-1 > DB0ABC XID^]");
        assert_eq!(name(Control::U(Unnumbered::Test)), "[DG1FAZ-1 > DB0ABC TEST^]");
        assert_eq!(name(Control::I { ns: 1, nr: 100 }), "[DG1FAZ-1 > DB0ABC I1001^]");
    }

    #[test]
    fn link_headers() {
        let f = MonitorFrame {
            port: 2,
            src: "DG1FAZ".into(),
            dest: "DB0ABC".into(),
            digis: "DB0XY*".into(),
            kind: FrameType::Sabm,
            command: true,
            poll_final: true,
            dama: true,
            ..MonitorFrame::default()
        };
        let l = format_link(&f, 1, m::DEFAULT, &german).unwrap();
        assert_eq!(l.header, "[102: DG1FAZ > DB0ABC v DB0XY* SABM+ DAMA]");
        assert!(format_link(&f, 1, m::INFORMATION, &german).is_none());
        let f = MonitorFrame {
            kind: FrameType::I,
            pid: PID_TEXT,
            rx_seq: 3,
            tx_seq: 4,
            text: b"Hallo\r".to_vec(),
            sent: true,
            digis: String::new(),
            dama: false,
            ..f
        };
        let l = format_link(&f, 1, m::DEFAULT & !m::PORT, &german).unwrap();
        assert_eq!(l.header, "[DG1FAZ > DB0ABC I34+]");
        assert_eq!(l.text, b"Hallo\r");
        assert!(l.sent);
    }

    #[test]
    fn the_time_goes_in_front_of_the_header() {
        let at = jiff::civil::date(2026, 12, 13).at(9, 5, 3, 7_000_000);
        let mut l = format(&frame(I), true, 0, m::DEFAULT, &german).unwrap();
        stamp(&mut l, at);
        assert_eq!(l.header, "[09:05:03.007 000: DG1FAZ-1 > DB0ABC v DB0XY* I21^]");
        assert_eq!(l.text, b"Hallo\r");
        let mut l = format(&frame(RR), false, 0, m::STATUS, &german).unwrap();
        stamp(&mut l, at.checked_add(jiff::SignedDuration::from_millis(14_993)).unwrap());
        assert_eq!(l.header, "[09:05:18.000 DG1FAZ-1 > DB0ABC v DB0XY* RR2^]");
    }

    #[test]
    fn binary() {
        assert!(!looks_binary(PID_TEXT, b"Gr\xFC\xDFe\r"));
        assert!(!looks_binary(PID_TEXT, &[0x84, 0x94, 0x81, b'a']));
        assert!(looks_binary(PID_TEXT, &[0x01, 0x02, 0x03, 0x04]));
        assert!(looks_binary(PID_TEXT, &[0x00]));
        assert!(!looks_binary(PID_TEXT, &[0x01, 0x02, 0x03]));
        // UTF-8, also cut at the ends of the frame and of what is looked at
        let text = "Grüße aus Köln, schöne Übertragung äöü\r".as_bytes();
        let cyrillic = "Привет из Москвы, как дела сегодня?\r".as_bytes();
        for s in [text, cyrillic] {
            for from in 0..s.len() - 24 {
                for to in from + 24..=s.len() {
                    assert!(!looks_binary(PID_TEXT, &s[from..to]), "{from}..{to}");
                }
            }
        }
        assert!(looks_binary(PID_TEXT, "\u{1}\u{2}Grüße, Grüße".as_bytes()));
    }

    /// Compressed data stays binary: of random blocks hardly one is taken for text.
    #[test]
    fn random_blocks_are_binary() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut taken_for_text = 0;
        for _ in 0..10_000 {
            let block: Vec<u8> = (0..32)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    (x >> 32) as u8
                })
                .collect();
            taken_for_text += u32::from(!looks_binary(PID_TEXT, &block));
        }
        assert_eq!(taken_for_text, 0);
    }
}
