//! Reading and checking the catalogs `texts/*.toml`. Part of build.rs (and of the tests, which
//! is why it lies here): every finding is an error of the build, with file and line.

use std::collections::HashMap;

/// A text of a catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// `section.key`
    pub name: String,
    pub text: String,
    /// Its line in the file, from 1.
    pub line: usize,
}

/// Words that cannot be the name of a module.
const KEYWORDS: [&str; 52] = [
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where",
    "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro",
    "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen", "union",
];

/// Whether a section name gives modules: parts of lower-case letters, digits and `_` joined
/// by dots, each starting with a letter and no keyword (`form.send_file`, not
/// `form.send-file`).
fn valid_section(section: &str) -> bool {
    section.split('.').all(|part| {
        part.starts_with(|c: char| c.is_ascii_lowercase())
            && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !KEYWORDS.contains(&part)
    })
}

/// The entries of a catalog in order. The catalogs use a small part of TOML: comments,
/// `[section]` lines and `key = "text"` with the escapes `\" \\ \n \r \t \uXXXX`. `file`
/// names the catalog in the errors.
pub fn parse(file: &str, text: &str) -> Result<Vec<Entry>, String> {
    let mut section = String::new();
    let mut out = Vec::new();
    for (no, line) in text.lines().enumerate() {
        let no = no + 1;
        let at = |msg: String| format!("{file}:{no}: {msg}");
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = s.trim().to_string();
            if !valid_section(&section) {
                return Err(at(format!(
                    "bad section [{section}]: lower-case letters, digits and `_`, parts joined \
                     by dots"
                )));
            }
            continue;
        }
        let (key, value) = line.split_once('=').ok_or_else(|| at("no `=`".into()))?;
        let key = key.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(at(format!("bad key {key:?}")));
        }
        let inner = value
            .trim()
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or_else(|| at("the text must be in double quotes".into()))?;
        let mut s = String::new();
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                if c == '"' {
                    return Err(at("unescaped quote".into()));
                }
                s.push(c);
                continue;
            }
            match chars.next() {
                Some('"') => s.push('"'),
                Some('\\') => s.push('\\'),
                Some('n') => s.push('\n'),
                Some('r') => s.push('\r'),
                Some('t') => s.push('\t'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let c = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32);
                    s.push(c.ok_or_else(|| at(format!("bad escape \\u{hex}")))?);
                }
                e => return Err(at(format!("bad escape {e:?}"))),
            }
        }
        if section.is_empty() {
            return Err(at("text outside a section".into()));
        }
        out.push(Entry { name: format!("{section}.{key}"), text: s, line: no });
    }
    Ok(out)
}

/// The name of the constant of a key: `file-name` is `FILE_NAME`, `8n1` is `N8N1`.
pub fn const_name(key: &str) -> String {
    let mut c = key.replace('-', "_").to_uppercase();
    if c.starts_with(|c: char| c.is_ascii_digit()) {
        c.insert(0, 'N');
    }
    c
}

/// The first name that a catalog holds twice.
fn check_unique(file: &str, entries: &[Entry]) -> Result<(), String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        if let Some(first) = seen.insert(&e.name, e.line) {
            return Err(format!("{file}:{}: {} twice (first in line {first})", e.line, e.name));
        }
    }
    Ok(())
}

/// Checks the catalog with every text (German): no name twice, and no two keys of a section
/// with the same constant (`title` and `Title`, `1x` and `n1x`).
pub fn check_original(file: &str, entries: &[Entry]) -> Result<(), String> {
    check_unique(file, entries)?;
    let mut consts: HashMap<(&str, String), &Entry> = HashMap::new();
    for e in entries {
        let (section, key) = e.name.rsplit_once('.').unwrap_or(("", &e.name));
        let name = const_name(key);
        if let Some(first) = consts.insert((section, name.clone()), e) {
            return Err(format!(
                "{file}:{}: {} and {} (line {}) give the same constant {name}",
                e.line, e.name, first.name, first.line
            ));
        }
    }
    Ok(())
}

/// Checks a translation against the catalog with every text: no name twice, none that the
/// original does not have, and the same placeholders in the same order.
pub fn check_translation(
    file: &str,
    original: &[Entry],
    translation: &[Entry],
) -> Result<(), String> {
    check_unique(file, translation)?;
    let texts: HashMap<&str, &str> =
        original.iter().map(|e| (e.name.as_str(), e.text.as_str())).collect();
    for e in translation {
        let at = |msg: String| format!("{file}:{}: {}", e.line, msg);
        let Some(text) = texts.get(e.name.as_str()) else {
            return Err(at(format!("{} is not in the German catalog", e.name)));
        };
        let (ours, theirs) = (placeholders(text), placeholders(&e.text));
        if ours != theirs {
            return Err(at(format!(
                "{}: placeholders {theirs:?}, the German text has {ours:?}",
                e.name
            )));
        }
    }
    Ok(())
}

/// How many arguments a text takes: `{}` takes the next one, `{1}` the one at that index.
pub fn arg_count(text: &str) -> usize {
    let mut next = 0;
    let mut count = 0;
    for p in placeholders(text) {
        let inner = p.trim_start_matches('{').trim_end_matches('}');
        let index = inner.split(':').next().unwrap_or_default();
        match index.parse::<usize>() {
            Ok(i) => count = count.max(i + 1),
            Err(_) => {
                next += 1;
                count = count.max(next);
            }
        }
    }
    count
}

/// The placeholders of a text (`{0:03}`, `{}`), in order; `{{` is a brace.
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("{{") {
            rest = t;
            continue;
        }
        match tail.find('}') {
            Some(end) => {
                out.push(&tail[..=end]);
                rest = &tail[end + 1..];
            }
            None => {
                out.push(tail);
                break;
            }
        }
    }
    out
}
