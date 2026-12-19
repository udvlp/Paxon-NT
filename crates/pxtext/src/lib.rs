//! Text as Paxon sends it: Windows-1252, the control characters of input lines (`^A`), line
//! wrapping and the prompt of its own messages. Used by the core, the transfers and the
//! services alike.

/// The prompt in front of the program's own messages to the other station.
pub const REMOTE_PROMPT: &str = "<Paxon>: ";

/// Control characters in input lines: "^@" and "^A".."^Z" (also lower case letters) are the
/// control codes 0..26, "^^" is "^", "^$hh" the byte with the hex value hh. Anything else stays
/// as it is, "^[" .. "^_" too (as in Paxon).
pub fn expand_control_chars(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut n = 0;
    while n < s.len() {
        let b = s[n];
        if b != b'^' {
            out.push(b);
            n += 1;
            continue;
        }
        // past the end counts as NUL
        let c = s.get(n + 1).copied().unwrap_or(0);
        if c == b'^' {
            out.push(b'^');
            n += 2;
        } else if c == b'$' {
            // the next three characters as a hex number ("$hh"), at least "$h"
            let v = if n + 2 < s.len() {
                let t = &s[n + 1..(n + 4).min(s.len())];
                let h = &t[1..];
                if !h.is_empty() && h.iter().all(u8::is_ascii_hexdigit) {
                    u8::from_str_radix(std::str::from_utf8(h).unwrap_or(""), 16).ok()
                } else {
                    None
                }
            } else {
                None
            };
            match v {
                Some(v) => {
                    out.push(v);
                    n += 4;
                }
                None => {
                    out.push(b'^');
                    n += 1;
                }
            }
        } else {
            let c = c.to_ascii_uppercase();
            if (b'@'..=b'Z').contains(&c) {
                out.push(c - 64);
                n += 2;
            } else {
                out.push(b'^');
                n += 1;
            }
        }
    }
    out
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
    s.chars().map(|c| cp1252::encode_char(c).unwrap_or(b'?')).collect()
}

/// UTF-8 if the bytes are valid UTF-8, otherwise Windows-1252 (old keys with Latin-1 user IDs).
pub fn decode_utf8_or_ansi(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => cp1252::decode(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_chars() {
        assert_eq!(expand_control_chars(b"a^Gb^^c^z^$41^$4^"), b"a\x07b^c\x1AA^$4^");
        assert_eq!(expand_control_chars(b"x^$4"), b"x\x04");
        assert_eq!(expand_control_chars(b"^1^$x"), b"^1^$x");
        assert_eq!(expand_control_chars(b"^[^@"), b"^[\x00");
        // "^$" and the next two characters are read as hex ("$0D").
        assert_eq!(expand_control_chars(b"a^Zb^^c^$0Dd^z"), b"a\x1Ab^c\rd\x1A");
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
