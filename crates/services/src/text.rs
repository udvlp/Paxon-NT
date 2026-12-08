//! Small text helpers shared by the services.

/// The callsign without SSID: everything before the first '-'.
pub fn strip_ssid(call: &str) -> &str {
    match call.find('-') {
        Some(i) => &call[..i],
        None => call,
    }
}

/// Wraps `line` before column `max_col` at one of `break_chars` (kept at the end of the line) and
/// inserts `break_str` there. A word longer than a line is not split.
pub fn wrap_text(line: &str, break_str: &str, break_chars: &[char], max_col: usize) -> String {
    let default = [' ', '.', ',', '-', '\r', '\n'];
    let break_chars = if break_chars.is_empty() { &default[..] } else { break_chars };
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    // 1-based positions as in the original
    let mut col = 1usize;
    let mut pos = 1usize;
    let mut line_pos = 1usize;
    let mut break_pos = 0usize;
    let mut out = String::new();
    while pos <= len {
        if break_chars.contains(&chars[pos - 1]) {
            break_pos = pos;
        }
        pos += 1;
        col += 1;
        if col > max_col && break_pos > line_pos {
            col = pos - break_pos;
            out.extend(&chars[line_pos - 1..break_pos]);
            while pos <= len && break_chars.contains(&chars[pos - 1]) {
                pos += 1;
            }
            if pos < len {
                out.push_str(break_str);
            }
            break_pos += 1;
            line_pos = break_pos;
        }
    }
    if line_pos <= len {
        out.extend(&chars[line_pos - 1..]);
    }
    out
}

/// Text in Windows-1252 as Paxon sends it (unmappable characters become '?').
pub fn to_ansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| {
            let mut buf = [0u8; 4];
            let (bytes, _, bad) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
            if bad || bytes.len() != 1 { b'?' } else { bytes[0] }
        })
        .collect()
}

/// UTF-8 if the bytes are valid UTF-8, otherwise Windows-1252 (old keys with Latin-1 user IDs).
pub fn decode_utf8_or_ansi(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ssid() {
        assert_eq!(strip_ssid("DL1ABC-7"), "DL1ABC");
        assert_eq!(strip_ssid("DL1ABC"), "DL1ABC");
    }

    #[test]
    fn wraps_at_break_chars() {
        let s = wrap_text("aaa bbb ccc ddd", "\r", &[' '], 9);
        assert_eq!(s, "aaa bbb \rccc ddd");
        assert_eq!(wrap_text("short", "\r", &[' '], 72), "short");
        // no break char: not split
        assert_eq!(wrap_text("abcdefghijkl", "\r", &[' '], 5), "abcdefghijkl");
    }

    #[test]
    fn ansi_round_trip() {
        assert_eq!(to_ansi("Grüße€"), b"Gr\xfc\xdfe\x80");
        assert_eq!(to_ansi("日"), b"?");
        assert_eq!(decode_utf8_or_ansi(b"M\xfcller"), "Müller");
        assert_eq!(decode_utf8_or_ansi("Müller".as_bytes()), "Müller");
    }
}
