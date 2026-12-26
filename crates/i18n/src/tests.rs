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
        for lang in [
            Language::English,
            Language::French,
            Language::Spanish,
            Language::Italian,
            Language::Portuguese,
            Language::Dutch,
        ] {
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
    // left (the send templates' %n/%p/%q, the strftime pattern and the variables of
    // PaxNet's beacons are no placeholders)
    let own_syntax = [
        "form.node_device.beacons-hint",
        "pgp.creation-time",
        "send_file.standard-text-before-template1",
        "texts.default-connect-text",
    ];
    for id in Id::all() {
        let german = placeholders(id.text_in(Language::German));
        for lang in [
            Language::English,
            Language::French,
            Language::Spanish,
            Language::Italian,
            Language::Portuguese,
            Language::Dutch,
        ] {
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
    assert_eq!(remove.text_in(Language::French), "Supprimer vraiment le périphérique\u{a0}?");

    let connected = crate::channel::CONNECTED_TO;
    let args = [Arg::from("DG1FAZ"), Arg::from("DB0FT")];
    assert_eq!(format(connected.text_in(Language::German), &args), "DG1FAZ: Verbunden mit DB0FT");
    assert_eq!(format(connected.text_in(Language::English), &args), "DG1FAZ: Connected to DB0FT");
    assert_eq!(
        format(connected.text_in(Language::French), &args),
        "DG1FAZ\u{a0}: Connecté à DB0FT"
    );

    assert_eq!(crate::texts::DEFAULT_QUIT_TEXT.text_in(Language::German), "<Paxon>: Tschüss...\r");
    assert_eq!(
        crate::remote::INVALID_REMOTE_COMMAND.text_in(Language::English),
        "Invalid remote command."
    );
    assert_eq!(
        crate::pgp::CREATION_TIME.text_in(Language::German),
        "Unterzeichnet am %d.%m.%Y um %H:%M:%S UTC."
    );
}

/// A caption is translated from every language into every other one: each language has its
/// table (choosing another language with Portuguese set panicked in 4.0.4021).
#[test]
fn translate_from_and_into_every_language() {
    let id = Id::by_name("form.main.connect-item").expect("text");
    for from in Language::ALL {
        for to in Language::ALL {
            assert_eq!(
                translate(id.text_in(from), from, to),
                Some(id.text_in(to)),
                "{from:?} -> {to:?}"
            );
        }
    }
}

#[test]
fn language_codes() {
    assert_eq!(Language::from_code("EN"), Some(Language::English));
    assert_eq!(Language::from_code("fra"), Some(Language::French));
    assert_eq!(Language::from_code("DE"), Some(Language::German));
    assert_eq!(Language::from_code(""), None);
    assert_eq!(Language::from_code("SV"), None);
    assert_eq!(Language::French.code(), "FR");
    assert_eq!(Language::from_code("es"), Some(Language::Spanish));
    assert_eq!(Language::from_code("ESN"), Some(Language::Spanish));
    assert_eq!(Language::from_code("ITA"), Some(Language::Italian));
    assert_eq!(Language::from_code("ptg"), Some(Language::Portuguese));
    assert_eq!(Language::from_code("PTB"), Some(Language::Portuguese));
    assert_eq!(Language::from_code("nld"), Some(Language::Dutch));
    for lang in Language::ALL {
        assert_eq!(Language::from_code(lang.code()), Some(lang));
    }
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
fn width_and_precision_are_capped() {
    // a text from outside (a language file, a remote station) must not ask for gigabytes
    let wide = format("{:99999999999}", &["a".into()]);
    assert_eq!(wide.len(), 4096);
    assert!(wide.ends_with('a'));
    assert_eq!(format("{:<5000}|", &["a".into()]).len(), 4097);
    assert_eq!(format("{:099999}", &[7.into()]).len(), 4096);
    let precise = format("{:.99999999999}", &[1.5.into()]);
    assert_eq!(precise.len(), "1,".len() + 4096);
    assert_eq!(format("{:.99999999999}", &["abc".into()]), "abc");
}

mod catalog_checks {
    use crate::catalog::{check_original, check_translation, const_name, parse, placeholders};

    const GERMAN: &str = "# Kommentar\n[form.send_file]\ntitle = \"Datei {} von {1:03}\"\n\
                          8n1 = \"8N1 \\\"x\\\" {{}}\"\n\n[devices]\nremove-device = \"Weg?\"\n";

    #[test]
    fn a_catalog_is_read_with_its_lines() {
        let entries = parse("de.toml", GERMAN).unwrap();
        let seen: Vec<(&str, &str, usize)> =
            entries.iter().map(|e| (e.name.as_str(), e.text.as_str(), e.line)).collect();
        assert_eq!(
            seen,
            [
                ("form.send_file.title", "Datei {} von {1:03}", 3),
                ("form.send_file.8n1", "8N1 \"x\" {{}}", 4),
                ("devices.remove-device", "Weg?", 7),
            ]
        );
        assert_eq!(check_original("de.toml", &entries), Ok(()));
        assert_eq!(const_name("remove-device"), "REMOVE_DEVICE");
        assert_eq!(const_name("8n1"), "N8N1");
        assert_eq!(placeholders("{} {{x}} {0:03} {"), ["{}", "{0:03}", "{"]);
    }

    #[test]
    fn section_names_must_give_modules() {
        for bad in ["form.send-file", "Form", "form..x", "form.", "", "form.2x", "form.type", "ä"]
        {
            let e = parse("de.toml", &format!("[devices]\na = \"\"\n[{bad}]\n")).unwrap_err();
            assert!(e.starts_with("de.toml:3: bad section"), "{bad}: {e}");
        }
        assert!(parse("de.toml", "[form.send_file2.x_1]\na = \"\"\n").is_ok());
    }

    #[test]
    fn keys_must_not_collide() {
        let twice = parse("de.toml", "[a]\nx = \"1\"\ny = \"2\"\nx = \"3\"\n").unwrap();
        let e = check_original("de.toml", &twice).unwrap_err();
        assert_eq!(e, "de.toml:4: a.x twice (first in line 2)");
        for (first, second, name) in [("title", "Title", "TITLE"), ("1x", "n1x", "N1X")] {
            let text =
                format!("[a]\n{first} = \"1\"\n[b]\n{first} = \"\"\n[a]\n{second} = \"2\"\n");
            let e = check_original("de.toml", &parse("de.toml", &text).unwrap()).unwrap_err();
            assert_eq!(
                e,
                format!(
                    "de.toml:6: a.{second} and a.{first} (line 2) give the same constant {name}"
                )
            );
        }
    }

    #[test]
    fn translations_are_checked_against_the_original() {
        let german = parse("de.toml", GERMAN).unwrap();
        let check = |text: &str| check_translation("en.toml", &german, &parse("en.toml", text)?);
        assert_eq!(check("[devices]\nremove-device = \"Remove?\"\n"), Ok(()));
        assert_eq!(check("[form.send_file]\ntitle = \"File {} of {1:03}\"\n"), Ok(()));
        // the last of two would win silently
        let e = check("[devices]\nremove-device = \"a\"\nremove-device = \"b\"\n").unwrap_err();
        assert_eq!(e, "en.toml:3: devices.remove-device twice (first in line 2)");
        let e = check("[devices]\nremove = \"a\"\n").unwrap_err();
        assert_eq!(e, "en.toml:2: devices.remove is not in the German catalog");
        for bad in ["File {} of {1}", "File {1:03} of {}", "File {}", "File {} of {1:03} {}"] {
            let e = check(&format!("[form.send_file]\ntitle = \"{bad}\"\n")).unwrap_err();
            assert!(e.starts_with("en.toml:2: form.send_file.title: placeholders"), "{e}");
        }
    }
}

#[test]
fn separators_follow_the_language() {
    // the only test that sets the language (everything else uses text_in), in its thread only:
    // a_thread_of_its_own_switches_alone compares the global one before and after
    isolate_thread();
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

#[test]
fn texts_shown_find_their_translation() {
    let (de, en, fr) = (Language::German, Language::English, Language::French);
    assert_eq!(translate("&Verbinden", de, en), Some("&Connect"));
    assert_eq!(translate("Clear &output window", en, de), Some("Ausgabefenster lö&schen"));
    // a text two keys share with two translations: one of them
    let back = translate("&Connect", en, de);
    assert!(matches!(back, Some("&Verbinden" | "Verbinden (&C)")), "{back:?}");
    let fr_connect = crate::form::main::CONNECT.text_in(fr);
    assert_eq!(translate("&Connect", en, fr), Some(fr_connect));
    let back = translate(fr_connect, fr, de);
    assert!(matches!(back, Some("&Verbinden" | "Verbinden (&C)")), "{back:?}");
    // not a text of the catalogs, or one of another language
    assert_eq!(translate("DB0XYZ", de, en), None);
    assert_eq!(translate("", de, en), None);
    assert_eq!(translate("&Connect", de, fr), None);
}

#[test]
fn a_thread_of_its_own_switches_alone() {
    let before = language();
    std::thread::spawn(|| {
        isolate_thread();
        set_language(Language::French);
        assert_eq!(language(), Language::French);
        let connect = crate::form::main::CONNECT;
        assert_eq!(tr!(connect), connect.text_in(Language::French));
    })
    .join()
    .unwrap();
    assert_eq!(language(), before);
}

#[test]
fn arguments_counted_from_the_placeholders() {
    use crate::catalog::arg_count;
    assert_eq!(arg_count("Fehler"), 0);
    assert_eq!(arg_count("{} Fehler"), 1);
    assert_eq!(arg_count("{} von {:5}"), 2);
    assert_eq!(arg_count("{1} vor {0}"), 2);
    assert_eq!(arg_count("{0} und {0}"), 1);
    assert_eq!(arg_count("{{}} ist keiner"), 0);
    assert_eq!(arg_count("{:03}:{:02}"), 2);
    assert_eq!(crate::hostmode::ERROR_COUNT.args(), 1);
}
