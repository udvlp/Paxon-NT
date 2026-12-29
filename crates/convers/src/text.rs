//! Text on its way. Between servers it is bytes that nobody converts; inside, a string holds
//! one character (U+0000 to U+00FF) for each byte, which goes both ways without loss.

/// The bytes as a string of this crate.
pub(crate) fn from_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

pub(crate) fn to_bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect()
}

/// At most `most` characters of it.
pub(crate) fn cut(text: &str, most: usize) -> &str {
    text.char_indices().nth(most).map_or(text, |(i, _)| &text[..i])
}

/// The characters a terminal of a user has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Charset {
    /// ISO 8859-1, as it goes between the servers.
    #[default]
    Iso,
    /// Code page 437.
    Ibm,
    Utf8,
    /// ASCII: umlauts as two letters.
    Ascii,
}

/// Code page 437 from 0x80, as far as ISO 8859-1 has the characters.
const IBM: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥\0\0áíóúñÑªº¿\0¬½¼¡«»";
/// ... and further up.
const IBM_REST: [(u8, char); 9] = [
    (0xE1, 'ß'),
    (0xE6, 'µ'),
    (0xF1, '±'),
    (0xF6, '÷'),
    (0xF8, '°'),
    (0xFA, '·'),
    (0xFD, '²'),
    (0xFF, '\u{A0}'),
    (0xED, 'ø'),
];

fn ibm() -> impl Iterator<Item = (u8, char)> {
    (0x80..=0xFF).zip(IBM.chars()).filter(|(_, c)| *c != '\0').chain(IBM_REST)
}

impl Charset {
    pub const ALL: [(&'static str, Charset); 4] = [
        ("iso", Charset::Iso),
        ("ibm", Charset::Ibm),
        ("utf8", Charset::Utf8),
        ("ascii", Charset::Ascii),
    ];

    pub fn name(self) -> &'static str {
        Charset::ALL.iter().find(|(_, c)| *c == self).map_or("", |(n, _)| n)
    }

    pub fn find(name: &str) -> Option<Charset> {
        let name = name.to_ascii_lowercase();
        let name = match name.as_str() {
            "ansi" | "latin1" => "iso",
            "pc" | "cp437" => "ibm",
            "utf-8" => "utf8",
            "dumb" => "ascii",
            n => n,
        };
        Charset::ALL.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
    }

    /// What the user has typed. Of the control characters only the tab counts, as a space.
    pub fn read(self, line: &[u8]) -> String {
        let text = match self {
            Charset::Iso | Charset::Ascii => from_bytes(line),
            Charset::Ibm => {
                let read = |&b: &u8| match b {
                    0..=0x7F => char::from(b),
                    b => ibm().find(|(i, _)| *i == b).map_or('?', |(_, c)| c),
                };
                line.iter().map(read).collect()
            }
            Charset::Utf8 => match std::str::from_utf8(line) {
                Ok(s) if s.chars().all(|c| u32::from(c) <= 0xFF) => s.to_string(),
                _ => from_bytes(line),
            },
        };
        let text = text.replace('\t', " ");
        text.chars().filter(|c| !matches!(c, '\0'..='\x1F' | '\x7F')).collect()
    }

    /// For the user's terminal. Others may write UTF-8, which is read here.
    pub fn write(self, text: &str) -> Vec<u8> {
        let bytes = to_bytes(text);
        if self == Charset::Iso || bytes.is_ascii() {
            return bytes;
        }
        let text = match std::str::from_utf8(&bytes) {
            Ok(s) => s.to_string(),
            Err(_) => text.to_string(),
        };
        match self {
            Charset::Iso => bytes,
            Charset::Utf8 => text.into_bytes(),
            Charset::Ibm => {
                let write = |c: char| match c {
                    '\0'..='\x7F' => c as u8,
                    c => ibm().find(|(_, i)| *i == c).map_or(b'?', |(b, _)| b),
                };
                text.chars().map(write).collect()
            }
            Charset::Ascii => {
                let mut out = String::new();
                for c in text.chars() {
                    match c {
                        'ä' => out.push_str("ae"),
                        'ö' => out.push_str("oe"),
                        'ü' => out.push_str("ue"),
                        'Ä' => out.push_str("Ae"),
                        'Ö' => out.push_str("Oe"),
                        'Ü' => out.push_str("Ue"),
                        'ß' => out.push_str("ss"),
                        c if c.is_ascii() => out.push(c),
                        _ => out.push('?'),
                    }
                }
                out.into_bytes()
            }
        }
    }
}

/// The column the text of a message begins in, in its first line and in those after it.
pub(crate) const MESSAGE_INDENT: usize = 10;

/// `head` and the words of `text` behind it, broken at `width` columns (0: not at all); the
/// lines after the first are indented by `indent`. Lines end with CR.
pub(crate) fn wrapped(head: &str, text: &str, indent: usize, width: usize) -> String {
    if width == 0 {
        return format!("{head} {text}\r");
    }
    let width = width.saturating_sub(1).max(20);
    let mut out = String::from(head);
    let mut column = head.chars().count();
    let mut first = true;
    for word in text.split(' ').filter(|w| !w.is_empty()) {
        let len = word.chars().count();
        if !first && column + 1 + len > width {
            out.push('\r');
            out.extend(std::iter::repeat_n(' ', indent));
            column = indent;
        } else {
            out.push(' ');
            column += 1;
        }
        out.push_str(word);
        column += len;
        first = false;
    }
    out.push('\r');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charsets() {
        for (set, bytes) in [
            (Charset::Iso, &b"Gr\xFC\xDFe"[..]),
            (Charset::Ibm, b"Gr\x81\xE1e"),
            (Charset::Utf8, "Grüße".as_bytes()),
        ] {
            assert_eq!(set.read(bytes), "Grüße", "{set:?}");
            assert_eq!(set.write("Grüße"), bytes, "{set:?}");
            // others write UTF-8
            let utf8 = from_bytes("Grüße".as_bytes());
            let read = if set == Charset::Iso { "Grüße".as_bytes() } else { bytes };
            assert_eq!(set.write(&utf8), read, "{set:?}");
        }
        assert_eq!(Charset::Ascii.write("Grüße"), b"Gruesse");
        assert_eq!(Charset::Iso.read(b"a\tb\x07\x1b"), "a b");
        assert_eq!(ibm().filter(|(b, c)| (*b, *c) == (0x9A, 'Ü')).count(), 1);
        assert_eq!(ibm().filter(|(b, c)| (*b, *c) == (0xAF, '»')).count(), 1);
    }

    #[test]
    fn long_lines_are_broken() {
        assert_eq!(wrapped("<dl1abc>:", "a bc", 4, 80), "<dl1abc>: a bc\r");
        assert_eq!(
            wrapped("<a>:", "12345678 12345678 1234", 4, 21),
            "<a>: 12345678\r    12345678 1234\r"
        );
        assert_eq!(wrapped("<a>:", "a  b", 4, 0), "<a>: a  b\r");
        let long = "x".repeat(200);
        assert_eq!(wrapped("<a>:", &long, 4, 80), format!("<a>: {long}\r"));
    }
}
