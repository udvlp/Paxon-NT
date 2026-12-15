//! The translations keep the form of the German original: an access key (`&`) where it has
//! one, a trailing colon and trailing dots as it has them, and "OK" as Windows writes it. Where
//! English and French follow the Windows conventions instead of the original, the exceptions
//! below say so.

use i18n::{Id, Language};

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
