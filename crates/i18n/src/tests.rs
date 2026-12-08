use super::*;

/// The placeholders of a text (`{0:03}`, `{}`), in order.
fn placeholders(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("{{") {
            rest = t;
            continue;
        }
        let end = tail.find('}').unwrap_or(tail.len() - 1);
        out.push(&tail[..=end]);
        rest = &tail[end + 1..];
    }
    out
}

#[test]
fn tables_complete() {
    const { assert!(COUNT > 600) };
    let mut translated = 0;
    for id in Id::all() {
        assert_eq!(Id::by_name(id.name()), Some(id));
        for lang in [Language::English, Language::French] {
            match id.translation(lang) {
                Some(text) => {
                    assert_eq!(id.text_in(lang), text);
                    translated += 1;
                }
                // shown in German
                None => assert_eq!(id.text_in(lang), DEU[usize::from(id.0)]),
            }
        }
    }
    assert!(translated > COUNT, "{translated} translations of {COUNT} texts");
}

#[test]
fn translations_keep_the_arguments() {
    // the same placeholders in every language, in the same order; no `%` specifiers
    // left (the send templates' %n/%p/%q and the strftime pattern are no
    // placeholders)
    let own_syntax = [
        "pgp.creation-time",
        "send_file.standard-text-before-template1",
        "texts.default-connect-text",
    ];
    for id in Id::all() {
        let german = placeholders(id.text_in(Language::German));
        for lang in [Language::English, Language::French] {
            let theirs = placeholders(id.text_in(lang));
            assert_eq!(german, theirs, "{} in {lang:?}: {:?}", id.name(), id.text_in(lang));
        }
        if !own_syntax.contains(&id.name()) {
            for lang in Language::ALL {
                assert!(!id.text_in(lang).contains('%'), "{} in {lang:?}", id.name());
            }
        }
        // every placeholder is one that format fills
        let args = [Arg::from(1), Arg::from(1), Arg::from(1), Arg::from(1)];
        for p in &german {
            assert_ne!(format(p, &args), *p, "{} {p}", id.name());
        }
    }
}

#[test]
fn examples() {
    let remove = crate::devices::REMOVE_DEVICE;
    assert_eq!(remove.name(), "devices.remove-device");
    assert_eq!(remove.text_in(Language::German), "Gerät wirklich entfernen?");
    assert_eq!(remove.text_in(Language::English), "Remove device?");
    assert_eq!(remove.text_in(Language::French), "Supprimer le périphérique?");

    let connected = crate::channel::CONNECTED_TO;
    let args = [Arg::from("DG1FAZ"), Arg::from("DB0FT")];
    assert_eq!(format(connected.text_in(Language::German), &args), "DG1FAZ: Verbunden mit DB0FT");
    assert_eq!(format(connected.text_in(Language::English), &args), "DG1FAZ: Connected to DB0FT");
    assert_eq!(format(connected.text_in(Language::French), &args), "DG1FAZ: Connecté à DB0FT");

    assert_eq!(crate::texts::DEFAULT_QUIT_TEXT.text_in(Language::German), "<Paxon>: Tschüss...\r");
    assert_eq!(
        crate::remote::INVALID_REMOTE_COMMAND.text_in(Language::English),
        "Invalid remote command."
    );
    assert_eq!(
        crate::pgp::CREATION_TIME.text_in(Language::German),
        "Unterzeichnet am %d.%m.%Y um %H:%M:%S utc."
    );
}

#[test]
fn language_codes() {
    assert_eq!(Language::from_code("EN"), Some(Language::English));
    assert_eq!(Language::from_code("fra"), Some(Language::French));
    assert_eq!(Language::from_code("DE"), Some(Language::German));
    assert_eq!(Language::from_code(""), None);
    assert_eq!(Language::from_code("NL"), None);
    assert_eq!(Language::French.code(), "FR");
}

#[test]
fn placeholders_are_filled() {
    let f = |p: &str, a: &[Arg]| format(p, a);
    assert_eq!(f("{} Fehler", &[3.into()]), "3 Fehler");
    assert_eq!(f("Kanal{:02}", &[7.into()]), "Kanal07");
    assert_eq!(f("Teil {0:03} (.B{0:02X})", &[10.into()]), "Teil 010 (.B0A)");
    assert_eq!(f("Fehler {:08X}", &[0x8003_0002u32.into()]), "Fehler 80030002");
    assert_eq!(f("{:08X}", &[(-2147287038i32).into()]), "80030002");
    assert_eq!(f("{:x}", &[255.into()]), "ff");
    assert_eq!(f("Inhalt von {}{}{}", &["A".into(), "\\".into(), "B".into()]), "Inhalt von A\\B");
    assert_eq!(f("{:5}|{:<5}|", &["ab".into(), "cd".into()]), "   ab|cd   |");
    assert_eq!(f("{:.2}", &["abcdef".into()]), "ab");
    assert_eq!(f("{{100%}} {}", &["x".into()]), "{100%} x");
    assert_eq!(f("{} und {}", &["x".into()]), "x und {}");
    assert_eq!(f("{1} {0}", &["a".into(), "b".into()]), "b a");
    assert_eq!(f("{0}, {}", &["a".into(), "b".into()]), "a, b");
    assert_eq!(f("{:4}", &[7.into()]), "   7");
    assert_eq!(f("{:03}", &[(-5i64).into()]), "-05");
    assert_eq!(f("{}", &[42usize.into()]), "42");
    assert_eq!(f("{:y} {", &[1.into()]), "{:y} {");
}

#[test]
fn separators_follow_the_language() {
    // the only test that sets the language; everything else uses text_in
    assert_eq!(language(), Language::German);
    assert_eq!(
        format("{} Dateien, {:.0n} Bytes", &[2.into(), 1234567u64.into()]),
        "2 Dateien, 1.234.567 Bytes"
    );
    assert_eq!(format("{:.1}", &[1.26.into()]), "1,3");
    assert_eq!(thousands(999), "999");
    assert_eq!(tr!(crate::hostmode::ERROR_COUNT, 2), "2 Fehler");
    set_language(Language::English);
    assert_eq!(format("{:.0n}", &[1234567u64.into()]), "1,234,567");
    assert_eq!(thousands(1000), "1,000");
    assert_eq!(tr!(crate::hostmode::ERROR_COUNT, 2), "2 Error(s)");
    assert_eq!(crate::device::STATUS_READY.to_string(), "Ready");
    set_language(Language::French);
    assert_eq!(
        tr!(crate::device::STATUS_READY),
        crate::device::STATUS_READY.text_in(Language::French)
    );
    set_language(Language::German);
    assert_eq!(tr!(crate::device::STATUS_READY), "Bereit");
}
