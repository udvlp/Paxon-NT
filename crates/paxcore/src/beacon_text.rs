//! The variables in the texts of beacons: `%T` and `%D` the time and date of the computer, `%Z`
//! the time in UTC as APRS has it (`241305z`), `%V` the version, `%U` how long the core runs,
//! `%C` the callsign it is sent under, `%M` the callsigns messages wait for in the mailbox of
//! PaxNet, `%(name)` the first line of a file, `%%` a percent sign.
//! Other text stays as it is.

use jiff::Timestamp;
use jiff::civil::DateTime;

/// A variable of a text.
#[derive(Debug, PartialEq, Eq)]
enum Variable<'a> {
    Letter(char),
    File(&'a str),
}

/// What the variables stand for.
pub(crate) struct Values<'a> {
    pub wall: DateTime,
    pub utc: Timestamp,
    pub version: &'a str,
    /// ms
    pub uptime: u64,
    pub call: &'a str,
    pub mail: &'a [String],
}

/// Whether a beacon may name the file: it lies in the folder for them itself, wherever the
/// program runs. The sysop of PaxNet can change beacons over the air.
fn is_file_name(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    // (devices on Windows, whatever follows the point)
    let numbered =
        |d| stem.strip_prefix(d).is_some_and(|n| n.len() == 1 && n.as_bytes()[0] <= b'9');
    let device = matches!(&stem[..], "CON" | "PRN" | "AUX" | "NUL");
    (1..=64).contains(&name.len())
        && name.chars().all(plain)
        && !name.starts_with('.')
        && !name.ends_with('.')
        && !(device || numbered("COM") || numbered("LPT"))
}

/// Splits a text at its first variable: what stands before it, the variable, the rest.
fn variable(text: &str) -> Option<(&str, Variable<'_>, &str)> {
    let mut from = 0;
    while let Some(i) = text[from..].find('%').map(|i| from + i) {
        let rest = &text[i + 1..];
        match rest.chars().next() {
            Some(c @ ('T' | 'D' | 'Z' | 'V' | 'U' | 'C' | 'M' | '%')) => {
                return Some((&text[..i], Variable::Letter(c), &rest[1..]));
            }
            Some('(') => {
                if let Some(end) = rest.find(')') {
                    return Some((&text[..i], Variable::File(&rest[1..end]), &rest[end + 1..]));
                }
            }
            _ => {}
        }
        from = i + 1;
    }
    None
}

/// The files the text of a beacon names ([`crate::Extensions::beacon_line`]). Err: a name no
/// file of a beacon may have.
pub fn beacon_files(text: &str) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    let mut rest = text;
    while let Some((_, v, after)) = variable(rest) {
        if let Variable::File(name) = v {
            if !is_file_name(name) {
                return Err(name.to_string());
            }
            files.push(name.to_string());
        }
        rest = after;
    }
    Ok(files)
}

/// The text with what its variables stand for; `line`: the first line of a file. Err: the file
/// that is not there.
pub(crate) fn expand(
    text: &str,
    v: &Values,
    line: impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, variable, after)) = variable(rest) {
        out.push_str(before);
        out.push_str(&match variable {
            Variable::File(name) => {
                is_file_name(name).then(|| line(name)).flatten().ok_or_else(|| name.to_string())?
            }
            Variable::Letter('T') => v.wall.strftime("%H:%M").to_string(),
            Variable::Letter('D') => v.wall.strftime("%Y-%m-%d").to_string(),
            Variable::Letter('Z') => v.utc.strftime("%d%H%Mz").to_string(),
            Variable::Letter('V') => v.version.to_string(),
            Variable::Letter('U') => node::duration(v.uptime),
            Variable::Letter('C') => v.call.to_string(),
            Variable::Letter('M') if v.mail.is_empty() => "none".to_string(),
            Variable::Letter('M') => v.mail.join(" "),
            Variable::Letter(_) => "%".to_string(),
        });
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of a beacon that goes out as `text` is: what would be a variable in it is none.
pub fn literal(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        // (also a percent sign before one that is doubled)
        let is =
            rest[i + 1..].starts_with('%') || variable(&rest[i..]).is_some_and(|v| v.0.is_empty());
        out.push_str(if is { "%%" } else { "%" });
        rest = &rest[i + 1..];
    }
    out + rest
}

/// `text` with its percent signs as they go out, its other variables as they stand: for who
/// does not know variables.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, v, after)) = variable(rest) {
        out.push_str(before);
        match v {
            Variable::Letter('%') => out.push('%'),
            Variable::Letter(c) => out.extend(['%', c]),
            Variable::File(name) => out.push_str(&format!("%({name})")),
        }
        rest = after;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(text: &str) -> Result<String, String> {
        let wall = jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0);
        let utc = "2026-12-24T13:05:00Z".parse().unwrap();
        let mail = &["DG1FAZ".into(), "DL1ABC".into()];
        let uptime = 90_061_000;
        let v = Values { wall, utc, version: "4.0.1", uptime, call: "DB0NOD-2", mail };
        expand(text, &v, |f| f.starts_with("wx").then(|| "7 °C".to_string()))
    }

    #[test]
    fn variables() {
        for (text, out) in [
            ("%C %D %T", "DB0NOD-2 2026-12-24 14:05"),
            ("%Z PaxNet %V, up %U", "241305z PaxNet 4.0.1, up 1d 01:01:01"),
            ("Mail for: %M", "Mail for: DG1FAZ DL1ABC"),
            ("100%% of 5% %x %", "100% of 5% %x %"),
            ("%%T %(open", "%T %(open"),
            ("%T: %(wx.txt)%(wx-1_x.dat) Grüße", "14:05: 7 °C7 °C Grüße"),
        ] {
            assert_eq!(sent(text).as_deref(), Ok(out), "{text}");
        }
        assert_eq!(sent("%(wx) %(none) %(other)"), Err("none".into()));
    }

    /// A text is sent as it is, whatever is in it.
    #[test]
    fn a_literal_text() {
        for text in
            ["100%", "%T", "%%T", "%%%T %", "5% %(wx) %(x", "!4903.50N/00812.10E%Test", "%%"]
        {
            assert_eq!(sent(&literal(text)).as_deref(), Ok(text), "{text}: {}", literal(text));
            assert_eq!(plain(&literal(text)), text);
        }
        assert_eq!(literal("5% x"), "5% x");
        assert_eq!(plain("%T %(wx) 5%%"), "%T %(wx) 5%");
    }

    #[test]
    fn files() {
        assert_eq!(beacon_files("%(a) %T %(b.txt)"), Ok(vec!["a".into(), "b.txt".into()]));
        assert!(beacon_files("%(console.txt) %(com10)").is_ok());
        for name in [
            "",
            "..",
            ".x",
            "../a",
            "/etc/passwd",
            "a/b",
            r"a\b",
            "C:x",
            "a b",
            "a.",
            "nul",
            "Com1.txt",
            "lpt9",
            "ä",
        ] {
            assert_eq!(beacon_files(&format!("x %({name})")), Err(name.to_string()));
            assert_eq!(expand_any(name), Err(name.to_string()), "not even asked for");
        }
    }

    fn expand_any(name: &str) -> Result<String, String> {
        let wall = jiff::civil::date(2026, 12, 24).at(14, 5, 0, 0);
        let utc = Timestamp::UNIX_EPOCH;
        let v = Values { wall, utc, version: "", uptime: 0, call: "", mail: &[] };
        expand(&format!("%({name})"), &v, |_| panic!("{name} is asked for"))
    }
}
