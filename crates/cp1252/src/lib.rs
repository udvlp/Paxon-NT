//! Windows-1252 as the WHATWG Encoding Standard defines it (as `encoding_rs::WINDOWS_1252`):
//! the text of the Delphi version, its files and the stations that send Latin-1. A table of
//! 32 characters in place of a library of all encodings.

/// The characters of the bytes 0x80 to 0x9F; the five bytes Windows leaves undefined are the
/// C1 control characters of the same number, as the standard maps them.
const HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// The character of a byte.
pub fn decode_byte(b: u8) -> char {
    match b {
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// Windows-1252 bytes as text; every byte has a character.
pub fn decode(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| decode_byte(b)).collect()
}

/// The byte of a character; None if Windows-1252 has none for it.
pub fn encode_char(c: char) -> Option<u8> {
    match u32::from(c) {
        0..=0x7F | 0xA0..=0xFF => Some(c as u8),
        _ => HIGH.iter().position(|&h| h == c).map(|i| 0x80 + i as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every byte decodes and every character encodes as encoding_rs does.
    #[test]
    fn the_same_as_encoding_rs() {
        let all: Vec<u8> = (0..=255).collect();
        let (theirs, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(&all);
        assert_eq!(decode(&all), theirs);
        for c in (0..0x11_0000).filter_map(char::from_u32) {
            let mut buf = [0; 4];
            let (bytes, _, bad) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
            let theirs = (!bad && bytes.len() == 1).then(|| bytes[0]);
            assert_eq!(encode_char(c), theirs, "{c:?}");
        }
    }
}
