//! The translations keep the form of the German original: an access key (`&`) where it has
//! one, a trailing colon and trailing dots as it has them, and "OK" as Windows writes it. Where
//! English and French follow the Windows conventions instead of the original, the exceptions
//! below say so. Portuguese keeps to the words of the hams in Portugal, in the handbook too.

use i18n::{Id, Language};
use std::fs;
use std::path::Path;

/// Texts whose translations differ from the German original on purpose.
const EXCEPTIONS: &[(&str, &str)] = &[
    // a check box has an access key; the original has none
    ("form.stations.firewall", "&"),
    // Cancel has no access key in Windows; the original has one
    ("form.add_device.cancel", "&"),
];

/// Whether `text` has an access key (`&&` is a plain `&`).
fn has_key(text: &str) -> bool {
    text.replace("&&", "").contains('&')
}

#[test]
fn translations_keep_access_keys_colons_and_dots() {
    let mut wrong = Vec::new();
    for id in Id::all() {
        let german = id.text_in(Language::German);
        for lang in [
            Language::English,
            Language::French,
            Language::Spanish,
            Language::Italian,
            Language::Portuguese,
            Language::Dutch,
        ] {
            let Some(text) = id.translation(lang) else { continue };
            let excepted = |what: &str| EXCEPTIONS.contains(&(id.name(), what));
            let mut differ = |what: &str, a: bool, b: bool| {
                if a != b && !excepted(what) {
                    wrong.push(format!(
                        "{} {}: {what} {german:?} / {text:?}",
                        lang.code(),
                        id.name()
                    ));
                }
            };
            differ("&", has_key(german), has_key(text));
            differ(":", german.trim_end().ends_with(':'), text.trim_end().ends_with(':'));
            differ("...", german.trim_end().ends_with("..."), text.trim_end().ends_with("..."));
            if ["Ok", "&Ok"].contains(&text.trim()) {
                wrong.push(format!("{} {}: {text:?} is written \"OK\"", lang.code(), id.name()));
            }
        }
    }
    assert!(wrong.is_empty(), "translations unlike the original:\n  {}", wrong.join("\n  "));
    // the exceptions are still needed
    for (name, what) in EXCEPTIONS {
        let id = Id::by_name(name).unwrap_or_else(|| panic!("no text {name}"));
        let german = has_key(id.text_in(Language::German));
        assert!(
            [
                Language::English,
                Language::French,
                Language::Spanish,
                Language::Italian,
                Language::Portuguese,
                Language::Dutch,
            ]
            .iter()
            .any(|&l| id.translation(l).is_some_and(|t| has_key(t) != german)),
            "{name} {what}: no longer an exception"
        );
    }
}

/// Words the hams in Portugal do not use, and theirs.
const NOT_PORTUGUESE: &[(&str, &str)] = &[
    ("nó", "node"),
    ("nós", "nodes"),
    ("baliza", "beacon"),
    ("balizas", "beacons"),
    ("excursão", "desvio"),
    ("excursões", "desvios"),
];

/// The words of `text` that are written differently in Portugal.
fn foreign_words(text: &str) -> Vec<String> {
    text.replace('&', "")
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| NOT_PORTUGUESE.iter().find(|(wrong, _)| *wrong == word))
        .map(|(wrong, right)| format!("{wrong:?} is {right:?}"))
        .collect()
}

/// `line` without the address of a page: it stays as it was published.
fn without_slug(line: &str) -> String {
    match line.split_once("\"slug\": \"") {
        Some((before, rest)) => {
            format!("{before}{}", rest.split_once('"').map_or("", |(_, after)| after))
        }
        None => line.to_string(),
    }
}

#[test]
fn portuguese_uses_the_words_of_the_hams_in_portugal() {
    let mut wrong = Vec::new();
    for id in Id::all() {
        for word in id.translation(Language::Portuguese).map(foreign_words).unwrap_or_default() {
            wrong.push(format!("{}: {word}", id.name()));
        }
    }
    let handbook = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../handbook");
    let mut files: Vec<_> =
        fs::read_dir(handbook.join("pt")).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(!files.is_empty());
    // of the files for all languages only the Portuguese lines
    let shared = [handbook.join("toc.json"), handbook.join("drawings/labels.json")];
    files.extend(shared.iter().cloned());
    for file in &files {
        let mut seen = false;
        for (number, line) in fs::read_to_string(file).unwrap().lines().enumerate() {
            if shared.contains(file) && !line.trim_start().starts_with("\"pt\":") {
                continue;
            }
            seen = true;
            for word in foreign_words(&without_slug(line)) {
                wrong.push(format!("{}:{}: {word}", file.display(), number + 1));
            }
        }
        assert!(seen, "{}: no Portuguese line", file.display());
    }
    assert!(wrong.is_empty(), "not said in Portugal:\n  {}", wrong.join("\n  "));
}
