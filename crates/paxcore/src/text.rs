//! Text on the air: Paxon sends and receives bytes in the Windows ANSI code page (1252); newer
//! stations write UTF-8. Received text is read character by character (UTF-8 where the bytes
//! form a sequence, else 1252); a station that writes UTF-8 gets UTF-8 back. Line ends on the
//! air are CR. Here: conversion between those bytes and Rust strings, control characters in
//! input lines, line wrapping and the prompt of the program.

/// Characters of 0x80..0x9F in code page 1252; the five undefined ones stay C1 controls.
const CP1252_80: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// One byte as code page 1252.
pub fn decode_byte(b: u8) -> char {
    match b {
        0x80..=0x9F => CP1252_80[(b - 0x80) as usize],
        _ => char::from(b),
    }
}

/// The length of the UTF-8 sequence whose lead byte is `b` (2..4); None for ASCII, a
/// continuation byte or a byte no sequence starts with.
fn utf8_len(b: u8) -> Option<usize> {
    match b {
        0xC2..=0xDF => Some(2),
        0xE0..=0xEF => Some(3),
        0xF0..=0xF4 => Some(4),
        _ => None,
    }
}

/// The character of a whole, valid UTF-8 sequence of two or more bytes at the start of
/// `bytes`, and its length.
fn utf8_char(bytes: &[u8]) -> Option<(char, usize)> {
    let n = utf8_len(*bytes.first()?)?;
    let s = std::str::from_utf8(bytes.get(..n)?).ok()?;
    Some((s.chars().next()?, n))
}

/// Whether `bytes` hold a character in UTF-8 (a valid sequence of two or more bytes).
pub fn has_utf8(bytes: &[u8]) -> bool {
    (0..bytes.len()).any(|i| bytes[i] >= 0xC2 && utf8_char(&bytes[i..]).is_some())
}

/// How many bytes at the end of `bytes` begin a UTF-8 sequence that is not complete yet: the
/// rest of the character may come with the next packet.
pub fn utf8_tail(bytes: &[u8]) -> usize {
    let from = bytes.len().saturating_sub(3);
    for i in (from..bytes.len()).rev() {
        if let Some(n) = utf8_len(bytes[i]) {
            let tail = &bytes[i..];
            let open =
                tail.len() < n && std::str::from_utf8(tail).is_err_and(|e| e.error_len().is_none());
            return if open { tail.len() } else { 0 };
        }
        if !(0x80..=0xBF).contains(&bytes[i]) {
            return 0;
        }
    }
    0
}

/// Bytes from the air as text, character by character: a valid UTF-8 sequence as UTF-8, any
/// other byte as code page 1252. Latin-1 text never holds such a sequence in practice (it
/// would be "Ã¤" and the like). All bytes kept, line ends untouched.
pub fn decode(bytes: &[u8]) -> String {
    decode_with(bytes, true, |c, s| s.push(c))
}

/// As [`decode`]; without `utf8` every byte as code page 1252.
fn decode_with(bytes: &[u8], utf8: bool, mut push: impl FnMut(char, &mut String)) -> String {
    let mut s = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if utf8
            && b >= 0xC2
            && let Some((c, n)) = utf8_char(&bytes[i..])
        {
            push(c, &mut s);
            i += n;
        } else {
            push(decode_byte(b), &mut s);
            i += 1;
        }
    }
    s
}

/// Text from the air for the console: CR is the line break ("\n"), LF is dropped, the rest as
/// [`decode`].
pub fn decode_for_console(bytes: &[u8]) -> String {
    decode_for_console_in(bytes, true)
}

/// As [`decode_for_console`]; without `utf8` every byte as code page 1252 (Latin-1 set for the
/// connection).
pub fn decode_for_console_in(bytes: &[u8], utf8: bool) -> String {
    decode_with(bytes, utf8, |c, s| match c {
        '\r' => s.push('\n'),
        '\n' => {}
        _ => s.push(c),
    })
}

/// `data` in pieces of at most `max` bytes that do not cut a UTF-8 sequence.
pub fn chunks(data: &[u8], max: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        let mut n = rest.len().min(max.max(4));
        if n < rest.len() {
            n -= utf8_tail(&rest[..n]);
        }
        out.push(&rest[..n]);
        rest = &rest[n..];
    }
    out
}

/// A character in code page 1252; None if it has none.
pub fn encode_char_1252(c: char) -> Option<u8> {
    let u = c as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    CP1252_80.iter().position(|&x| x == c).map(|i| 0x80 + i as u8)
}

/// Text for the air: line ends ("\r\n", "\n", "\r") become CR, characters go to code page 1252;
/// '?' where there is none.
pub fn encode(text: &str) -> Vec<u8> {
    encode_with(text, |c, out| out.push(encode_char_1252(c).unwrap_or(b'?')))
}

/// Text for the air in UTF-8 (to a station that writes UTF-8): line ends as [`encode`].
pub fn encode_utf8(text: &str) -> Vec<u8> {
    encode_with(text, |c, out| out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()))
}

/// Line ends as CR, every other character through `put`.
fn encode_with(text: &str, mut put: impl FnMut(char, &mut Vec<u8>)) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut cr = false;
    for c in text.chars() {
        match c {
            '\r' => {
                out.push(b'\r');
                cr = true;
                continue;
            }
            '\n' if cr => {}
            '\n' => out.push(b'\r'),
            _ => put(c, &mut out),
        }
        cr = false;
    }
    out
}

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

/// Breaks lines longer than `max_col`
/// at CR, LF or blank; the blanks at the break are dropped and a CR inserted.
pub fn wrap(line: &[u8], max_col: usize) -> Vec<u8> {
    let is_break = |b: u8| matches!(b, b'\r' | b'\n' | b' ');
    let len = line.len();
    // 1-based positions
    let mut col = 1usize;
    let mut pos = 1usize;
    let mut line_pos = 1usize;
    let mut break_pos = 0usize;
    let mut out = Vec::with_capacity(len + len / max_col.max(1) + 1);
    while pos <= len {
        if is_break(line[pos - 1]) {
            break_pos = pos;
        }
        pos += 1;
        col += 1;
        if col > max_col && break_pos > line_pos {
            col = pos - break_pos;
            out.extend_from_slice(&line[line_pos - 1..break_pos]);
            while pos <= len && is_break(line[pos - 1]) {
                pos += 1;
            }
            if pos < len {
                out.push(b'\r');
            }
            break_pos += 1;
            line_pos = break_pos;
        }
    }
    if line_pos <= len {
        out.extend_from_slice(&line[line_pos - 1..]);
    }
    out
}

/// The prompt of the program in front of its own messages.
pub const REMOTE_PROMPT: &str = "<Paxon>: ";

/// A message of the program, each line behind [`REMOTE_PROMPT`] (later lines
/// indented), wrapped at 72 columns, with an empty line before and after. Lines end in "\n".
pub fn format_prompt(text: &str) -> String {
    let mut out = String::from("\n");
    let mut prefix = REMOTE_PROMPT.to_string();
    let mut first = true;
    let width = 72 - prefix.chars().count();
    for line in text.trim_end_matches(['\r', '\n']).split(['\r', '\n']) {
        let mut v: Vec<char> = line.chars().collect();
        loop {
            let w: String;
            if v.len() > width {
                match (0..width).rev().find(|&i| matches!(v[i], ' ' | '@' | '.' | ',' | ':')) {
                    Some(i) => {
                        w = v[..=i].iter().collect::<String>().trim().to_string();
                        v.drain(..=i);
                    }
                    None => {
                        w = v.iter().collect();
                        v.clear();
                    }
                }
            } else {
                w = v.iter().collect();
                v.clear();
            }
            out.push_str(&prefix);
            out.push_str(&w);
            out.push('\n');
            if first {
                first = false;
                prefix = " ".repeat(prefix.len());
            }
            if v.is_empty() {
                break;
            }
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_pages() {
        let s = "Grüße ÄÖÜ € x\n";
        let b = encode(s);
        assert_eq!(b, b"Gr\xFC\xDFe \xC4\xD6\xDC \x80 x\r");
        assert_eq!(decode_for_console(&b), s);
        assert_eq!(encode("a\r\nb\rc\nd"), b"a\rb\rc\rd");
        assert_eq!(encode("\u{263A}"), b"?");
        // every byte survives decoding and encoding
        let all: Vec<u8> = (0..=255).collect();
        let t = decode(&all);
        assert_eq!(t.chars().map(|c| encode_char_1252(c).unwrap()).collect::<Vec<u8>>(), all);
        assert_eq!(decode_for_console(b"a\r\nb\n"), "a\nb");
        assert_eq!(decode_for_console_in("ä".as_bytes(), false), "Ã¤");
    }

    #[test]
    fn utf8_and_latin1_side_by_side() {
        // Latin-1, UTF-8 and both in one line
        assert_eq!(decode(b"Gr\xFC\xDFe"), "Grüße");
        assert_eq!(decode("Grüße € ☺".as_bytes()), "Grüße € ☺");
        assert_eq!(decode(b"\xC4rger \xC3\xA4rger"), "Ärger ärger");
        // a lone lead byte, a cut sequence, an overlong one: code page 1252
        assert_eq!(decode(b"\xC3 \xE2\x82 \xC0\xA4"), "Ã â\u{201A} À¤");
        assert_eq!(decode_for_console("ä\r\nö".as_bytes()), "ä\nö");
        assert!(has_utf8("ä".as_bytes()));
        assert!(!has_utf8(b"\xE4 abc \xC3"));
        assert_eq!(encode_utf8("ä\r\nö\nü"), "ä\rö\rü".as_bytes());
    }

    #[test]
    fn a_character_cut_by_the_packet_waits() {
        assert_eq!(utf8_tail(b"ab\xC3"), 1);
        assert_eq!(utf8_tail(b"ab\xE2\x82"), 2);
        assert_eq!(utf8_tail(b"ab\xF0\x9F\x98"), 3);
        assert_eq!(utf8_tail("abä".as_bytes()), 0);
        // a Latin-1 ä at the end may be the start of a character too: it waits as well
        assert_eq!(utf8_tail(b"ab\xE4"), 1);
        assert_eq!(utf8_tail(b"ab\xE4x"), 0);
        assert_eq!(utf8_tail(b"ab\xC3x"), 0);
        assert_eq!(utf8_tail(b"\xA4\xA4"), 0);
        // pieces never cut a character
        let s = "ääääää".as_bytes();
        let pieces = chunks(s, 5);
        assert_eq!(pieces, [&s[..4], &s[4..8], &s[8..]]);
        assert_eq!(chunks(b"abcdef", 4), [&b"abcd"[..], b"ef"]);
        assert!(chunks(b"", 4).is_empty());
    }

    #[test]
    fn control_chars() {
        assert_eq!(expand_control_chars(b"a^Gb^^c^z^$41^$4^"), b"a\x07b^c\x1AA^$4^");
        assert_eq!(expand_control_chars(b"x^$4"), b"x\x04");
        assert_eq!(expand_control_chars(b"^1^$x"), b"^1^$x");
        assert_eq!(expand_control_chars(b"^[^@"), b"^[\x00");
    }

    #[test]
    fn wrapping() {
        let s = b"aaaa bbbb cccc";
        assert_eq!(wrap(s, 10), b"aaaa bbbb \rcccc");
        assert_eq!(wrap(b"short", 78), b"short");
        let long = [b'x'; 100];
        assert_eq!(wrap(&long, 78), long.to_vec());
    }

    /// Lines as the connection hands them over: with their CR, at 78 columns. As in Delphi
    /// (WrapTextUlf): 78 characters and the CR stay on a line, the blank at the break stays at
    /// its end.
    #[test]
    fn wrapping_at_the_line_end() {
        // a line of `n` characters with a blank before the last word of 7
        let line = |n: usize| {
            let mut v = vec![b'a'; n - 8];
            v.push(b' ');
            v.extend_from_slice(b"bbbbbbb\r");
            v
        };
        let broken = |n: usize| {
            let mut v = vec![b'a'; n - 8];
            v.extend_from_slice(b" \rbbbbbbb\r");
            v
        };
        assert_eq!(wrap(&line(77), 78), line(77));
        assert_eq!(wrap(&line(78), 78), line(78));
        for n in [79, 80] {
            assert_eq!(wrap(&line(n), 78), broken(n), "{n}");
        }
        // no blank to break at: the line stays as it is
        for n in [77, 78, 79, 80] {
            let mut v = vec![b'x'; n];
            v.push(b'\r');
            assert_eq!(wrap(&v, 78), v, "{n}");
        }
        // several blanks: the break is at the last one within the columns, the blanks after
        // it start the next line (as in Delphi)
        let mut v = vec![b'a'; 76];
        v.extend_from_slice(b"   b\r");
        let mut want = vec![b'a'; 76];
        want.extend_from_slice(b"  \r b\r");
        assert_eq!(wrap(&v, 78), want);
        // without a CR at the end (the last piece of a text) alike
        let mut v = vec![b'a'; 70];
        v.extend_from_slice(b" bbbbbbbbb");
        let mut want = vec![b'a'; 70];
        want.extend_from_slice(b" \rbbbbbbbbb");
        assert_eq!(wrap(&v, 78), want);
    }

    #[test]
    fn prompt() {
        assert_eq!(
            format_prompt("Frame Reject (87 00 01)"),
            "\n<Paxon>: Frame Reject (87 00 01)\n\n"
        );
        let p = format_prompt(&"word ".repeat(20));
        let lines: Vec<&str> = p.lines().collect();
        assert!(lines[1].starts_with("<Paxon>: word"));
        assert!(lines[2].starts_with("         word"));
        assert!(lines.iter().all(|l| l.len() <= 72));
    }
}
