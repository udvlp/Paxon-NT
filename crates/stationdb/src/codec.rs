//! Byte-level encodings of the station database file of the earlier Paxon (Delphi):
//! Windows-1252 strings and comma lists.

use std::sync::OnceLock;

/// The 128 upper characters of Windows-1252 as WHATWG defines them: the five undefined bytes map
/// to the C1 control characters, so every byte decodes and encodes back unchanged.
fn high_table() -> &'static [char; 128] {
    static TABLE: OnceLock<[char; 128]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let bytes: Vec<u8> = (0x80..=0xFF).collect();
        let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(&bytes);
        let mut table = ['\0'; 128];
        for (slot, c) in table.iter_mut().zip(text.chars()) {
            *slot = c;
        }
        table
    })
}

/// Decodes Windows-1252 bytes. Lossless: [`encode_ansi`] gives the bytes back.
pub fn decode_ansi(bytes: &[u8]) -> String {
    let table = high_table();
    bytes.iter().map(|&b| if b < 0x80 { b as char } else { table[(b - 0x80) as usize] }).collect()
}

/// Encodes as Windows-1252. Characters outside it become `?`; the flag tells
/// whether that happened.
pub fn encode_ansi(text: &str) -> (Vec<u8>, bool) {
    let table = high_table();
    let mut lossy = false;
    let bytes = text
        .chars()
        .map(|c| {
            if (c as u32) < 0x80 {
                c as u8
            } else if let Some(i) = table.iter().position(|&t| t == c) {
                0x80 + i as u8
            } else {
                lossy = true;
                b'?'
            }
        })
        .collect();
    (bytes, lossy)
}

/// A comma list: items separated by `,`; an item with a character up to
/// space, `"` or `,` is quoted (quotes doubled). A single empty item gives `""`.
pub fn comma_text(items: &[String]) -> String {
    if items.len() == 1 && items[0].is_empty() {
        return "\"\"".to_string();
    }
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        // an embedded #0 ends the check
        let needs_quotes =
            item.chars().take_while(|&c| c != '\0').any(|c| c <= ' ' || c == '"' || c == ',');
        if needs_quotes {
            out.push('"');
            out.push_str(&item.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(item);
        }
    }
    out
}

/// Parses a comma list: whitespace (#1..space)
/// around items is skipped, unquoted items end at whitespace or `,`, a trailing `,` adds an
/// empty item, the text ends at #0.
pub fn parse_comma_text(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().take_while(|&c| c != '\0').collect();
    let is_space = |c: char| ('\u{1}'..=' ').contains(&c);
    let mut items = Vec::new();
    let mut p = 0;
    while p < chars.len() && is_space(chars[p]) {
        p += 1;
    }
    while p < chars.len() {
        if chars[p] == '"' {
            let (item, next) = extract_quoted(&chars, p);
            items.push(item);
            p = next;
        } else {
            let start = p;
            while p < chars.len() && chars[p] > ' ' && chars[p] != ',' {
                p += 1;
            }
            items.push(chars[start..p].iter().collect());
        }
        while p < chars.len() && is_space(chars[p]) {
            p += 1;
        }
        if p < chars.len() && chars[p] == ',' {
            if p + 1 == chars.len() {
                items.push(String::new());
            }
            p += 1;
            while p < chars.len() && is_space(chars[p]) {
                p += 1;
            }
        }
    }
    items
}

/// A quoted item at `chars[start] == '"'`: returns the item and the index after it. Without a
/// closing quote the last character is dropped.
fn extract_quoted(chars: &[char], start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut p = start + 1;
    loop {
        if p >= chars.len() {
            out.pop();
            return (out, p);
        }
        if chars[p] == '"' {
            if p + 1 < chars.len() && chars[p + 1] == '"' {
                out.push('"');
                p += 2;
            } else {
                return (out, p + 1);
            }
        } else {
            out.push(chars[p]);
            p += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ansi_round_trip_all_bytes() {
        let bytes: Vec<u8> = (0..=255).collect();
        let text = decode_ansi(&bytes);
        assert_eq!(text.chars().count(), 256);
        assert_eq!(encode_ansi(&text), (bytes, false));
        assert_eq!(decode_ansi(&[0xE4, 0x80]), "ä€");
        assert_eq!(encode_ansi("a\u{4E2D}"), (b"a?".to_vec(), true));
    }

    #[test]
    fn comma_text_like_delphi() {
        assert_eq!(comma_text(&v(&["1", "C:\\a b.wav", "2"])), "1,\"C:\\a b.wav\",2");
        assert_eq!(comma_text(&v(&["1", ""])), "1,");
        assert_eq!(comma_text(&v(&[""])), "\"\"");
        assert_eq!(comma_text(&v(&["a\"b", "x,y"])), "\"a\"\"b\",\"x,y\"");
        assert_eq!(comma_text(&v(&["0", "Zeile 1\r\nZeile 2"])), "0,\"Zeile 1\r\nZeile 2\"");
        assert_eq!(comma_text(&[]), "");
    }

    #[test]
    fn parse_like_delphi() {
        assert_eq!(parse_comma_text("1,\"C:\\a b.wav\",2"), v(&["1", "C:\\a b.wav", "2"]));
        assert_eq!(parse_comma_text("1,"), v(&["1", ""]));
        assert_eq!(parse_comma_text("\"\""), v(&[""]));
        assert_eq!(parse_comma_text(""), Vec::<String>::new());
        assert_eq!(parse_comma_text("a b,c"), v(&["a", "b", "c"]));
        assert_eq!(parse_comma_text("  x , y "), v(&["x", "y"]));
        assert_eq!(parse_comma_text("\"a\"\"b\",\"x,y\""), v(&["a\"b", "x,y"]));
        assert_eq!(parse_comma_text("\"abc"), v(&["ab"]));
    }

    #[test]
    fn comma_text_round_trip() {
        for items in [
            v(&["//name=1", "//sys=0"]),
            v(&["1", "Hallo %N,\r\nwie geht's?"]),
            v(&["", "x"]),
            v(&["a", ""]),
        ] {
            assert_eq!(parse_comma_text(&comma_text(&items)), items);
        }
    }
}
