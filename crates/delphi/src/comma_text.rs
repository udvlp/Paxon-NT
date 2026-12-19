//! Comma lists as Delphi's `TStrings.CommaText` writes and reads them: the lists of the
//! registry of the earlier Paxon, its station database and sound schemes, the link state in
//! settings files written before the list form, the features of DIDADIT.

/// A comma list: items separated by `,`; an item with a character up to
/// space, `"` or `,` is quoted (quotes doubled). A single empty item gives `""`.
pub fn write<S: AsRef<str>>(items: &[S]) -> String {
    if items.len() == 1 && items[0].as_ref().is_empty() {
        return "\"\"".to_string();
    }
    let mut out = String::new();
    for (i, item) in items.iter().map(AsRef::as_ref).enumerate() {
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
pub fn parse(text: &str) -> Vec<String> {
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
    fn comma_text_like_delphi() {
        assert_eq!(write(&v(&["1", "C:\\a b.wav", "2"])), "1,\"C:\\a b.wav\",2");
        assert_eq!(write(&v(&["1", ""])), "1,");
        assert_eq!(write(&v(&[""])), "\"\"");
        assert_eq!(write(&v(&["a\"b", "x,y"])), "\"a\"\"b\",\"x,y\"");
        assert_eq!(write(&v(&["0", "Zeile 1\r\nZeile 2"])), "0,\"Zeile 1\r\nZeile 2\"");
        assert_eq!(write::<&str>(&[]), "");
    }

    #[test]
    fn parse_like_delphi() {
        assert_eq!(parse("1,\"C:\\a b.wav\",2"), v(&["1", "C:\\a b.wav", "2"]));
        assert_eq!(parse("1,"), v(&["1", ""]));
        assert_eq!(parse("\"\""), v(&[""]));
        assert_eq!(parse(""), Vec::<String>::new());
        assert_eq!(parse("a b,c"), v(&["a", "b", "c"]));
        assert_eq!(parse("  x , y "), v(&["x", "y"]));
        assert_eq!(parse("\"a\"\"b\",\"x,y\""), v(&["a\"b", "x,y"]));
        assert_eq!(parse("\"abc"), v(&["ab"]));
    }

    #[test]
    fn comma_text_round_trip() {
        for items in [
            v(&["//name=1", "//sys=0"]),
            v(&["1", "Hallo %N,\r\nwie geht's?"]),
            v(&["", "x"]),
            v(&["a", ""]),
        ] {
            assert_eq!(parse(&write(&items)), items);
        }
    }

    /// The cases of the parsers this one replaced (registry import, sound schemes, DIDADIT).
    #[test]
    fn cases_of_the_earlier_parsers() {
        let items = v(&["DB0ABC", "#1", "a b", "x\"y", ""]);
        assert_eq!(parse("DB0ABC,#1,\"a b\",\"x\"\"y\","), items);
        assert_eq!(parse(" A B,C "), v(&["A", "B", "C"]));
        assert_eq!(parse("0,"), v(&["0", ""]));
        assert_eq!(parse("1,a b.wav"), v(&["1", "a", "b.wav"]));
        assert_eq!(parse("CHAT,\"A B\" X"), v(&["CHAT", "A B", "X"]));
        // the text ends at #0
        assert_eq!(parse("a,b\0,c"), v(&["a", "b"]));
    }
}
