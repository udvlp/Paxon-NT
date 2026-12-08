//! Comma lists: the format of the lists in the registry of the earlier Paxon (Delphi), and of
//! the link state in settings files written before the list form.

/// Splits a comma list: items separated by commas or blanks, quoted items with "" for a quote.
pub fn parse(text: &str) -> Vec<String> {
    let c: Vec<char> = text.chars().collect();
    let blank = |ch: char| ('\u{1}'..=' ').contains(&ch);
    let mut items = Vec::new();
    let mut p = 0;
    while p < c.len() && blank(c[p]) {
        p += 1;
    }
    while p < c.len() && c[p] != '\0' {
        let mut s = String::new();
        if c[p] == '"' {
            p += 1;
            while p < c.len() {
                if c[p] == '"' {
                    if p + 1 < c.len() && c[p + 1] == '"' {
                        s.push('"');
                        p += 2;
                        continue;
                    }
                    p += 1;
                    break;
                }
                s.push(c[p]);
                p += 1;
            }
        } else {
            while p < c.len() && c[p] > ' ' && c[p] != ',' {
                s.push(c[p]);
                p += 1;
            }
        }
        items.push(s);
        while p < c.len() && blank(c[p]) {
            p += 1;
        }
        if p < c.len() && c[p] == ',' {
            if p + 1 == c.len() {
                items.push(String::new());
            }
            p += 1;
            while p < c.len() && blank(c[p]) {
                p += 1;
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_and_empty_items() {
        let items = vec!["DB0ABC".to_string(), "#1".into(), "a b".into(), "x\"y".into(), "".into()];
        assert_eq!(parse("DB0ABC,#1,\"a b\",\"x\"\"y\","), items);
    }

    #[test]
    fn blanks_separate() {
        assert_eq!(parse(" A B,C "), vec!["A", "B", "C"]);
        assert_eq!(parse(""), Vec::<String>::new());
        assert_eq!(parse("\"\""), vec![""]);
    }
}
