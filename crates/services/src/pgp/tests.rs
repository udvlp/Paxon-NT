use super::*;
use std::path::Path;

// Outputs recorded with GnuPG 2.4.9 (key ring with one Ed25519 key).

const SECRET_KEYS: &str = "\
sec:u:255:22:C993777AA7B82843:1796681065:::u:::scSC:::+::ed25519:::0:
fpr:::::::::B34431668D16E09F54D06CEEC993777AA7B82843:
grp:::::::::7401950DE5FB869A3F43C502B2EC8303D98A532A:
uid:u::::1796681065::ACBC7939EECCCBEB86AEE17BE11290BFE202E3D3::Test Station <test@example.org>::::::::::0:
sec:r:3072:1:0123456789ABCDEF:1500000000:::-:::sc:::+:::23::0:
fpr:::::::::00112233445566778899AABBCCDDEEFF00112233:
uid:r::::1500000000::0000::Revoked Key::::::::::0:
sec:u:3072:1:FEDCBA9876543210:1600000000:::u:::scSC:::+:::23::0:
fpr:::::::::FFEEDDCCBBAA99887766554433221100FFEEDDCC:
uid:u::::1600000000::1111::M\\xfcller\\x3a Ham <dl1abc@example.org>::::::::::0:
";

const VERIFY_GOOD: &str = "\
[GNUPG:] NEWSIG test@example.org
[GNUPG:] KEY_CONSIDERED B34431668D16E09F54D06CEEC993777AA7B82843 0
[GNUPG:] SIG_ID /nWodZ9s8ck+eY5gxt3RG5aWYhQ 2026-12-07 1796681066
[GNUPG:] GOODSIG C993777AA7B82843 Test Station <test@example.org>
[GNUPG:] VALIDSIG B34431668D16E09F54D06CEEC993777AA7B82843 2026-12-07 1796681066 0 4 0 22 10 01 B34431668D16E09F54D06CEEC993777AA7B82843
[GNUPG:] TRUST_ULTIMATE 0 pgp test@example.org
";

const VERIFY_BAD: &str = "\
[GNUPG:] NEWSIG test@example.org
[GNUPG:] KEY_CONSIDERED B34431668D16E09F54D06CEEC993777AA7B82843 0
[GNUPG:] BADSIG C993777AA7B82843 Test Station <test@example.org>
[GNUPG:] FAILURE gpg-exit 33554433
";

const VERIFY_UNKNOWN: &str = "\
[GNUPG:] NEWSIG test@example.org
[GNUPG:] ERRSIG C993777AA7B82843 22 10 01 1796681066 9 B34431668D16E09F54D06CEEC993777AA7B82843
[GNUPG:] NO_PUBKEY C993777AA7B82843
[GNUPG:] FAILURE gpg-exit 33554433
";

const VERIFY_UNKNOWN_STDERR: &str = "\
gpg: Signature made Mon Dec  7 23:04:26 2026 WEST
gpg:                using EDDSA key B34431668D16E09F54D06CEEC993777AA7B82843
gpg:                issuer \"test@example.org\"
gpg: Can't check signature: No public key
";

const IMPORT_NEW: &str = "\
[GNUPG:] KEY_CONSIDERED B34431668D16E09F54D06CEEC993777AA7B82843 0
[GNUPG:] IMPORTED C993777AA7B82843 Test Station <test@example.org>
[GNUPG:] IMPORT_OK 1 B34431668D16E09F54D06CEEC993777AA7B82843
[GNUPG:] IMPORT_RES 1 0 1 0 0 0 0 0 0 0 0 0 0 0 0
";

const IMPORT_KNOWN: &str = "\
[GNUPG:] IMPORT_OK 0 B34431668D16E09F54D06CEEC993777AA7B82843
[GNUPG:] KEY_CONSIDERED B34431668D16E09F54D06CEEC993777AA7B82843 0
[GNUPG:] IMPORT_RES 1 0 0 0 1 0 0 0 0 0 0 0 0 0 0
";

const SHOW_ONLY_PUBLIC: &str = "\
pub:u:255:22:C993777AA7B82843:1796681065:::u:::scSC:::::ed25519:::0:
fpr:::::::::B34431668D16E09F54D06CEEC993777AA7B82843:
uid:u::::1796681065::ACBC7939EECCCBEB86AEE17BE11290BFE202E3D3::Test Station <test@example.org>::::::::::0:
";

const SHOW_ONLY_SECRET: &str = "\
sec:u:255:22:C993777AA7B82843:1796681065:::u:::scSC:::::ed25519:::0:
fpr:::::::::B34431668D16E09F54D06CEEC993777AA7B82843:
";

#[test]
fn words_and_status_lines() {
    assert_eq!(
        split_words("GOODSIG ABC Test Station <x>", 3),
        ["GOODSIG", "ABC", "Test Station <x>"]
    );
    assert_eq!(split_words("A B", 5), ["A", "B"]);
    assert_eq!(split_words("", 3), Vec::<&str>::new());
    assert_eq!(status_lines("gpg: x\n[GNUPG:] A b\r\n[GNUPG:] C\n"), ["A b", "C"]);
}

#[test]
fn secret_keys() {
    let k = parse_secret_keys(SECRET_KEYS);
    assert_eq!(k.len(), 2);
    assert_eq!(k[0].display, "Test Station <test@example.org> [ed25519, C993777AA7B82843]");
    assert_eq!(k[0].fingerprint, "B34431668D16E09F54D06CEEC993777AA7B82843");
    // Latin-1 user ID with escaped ':'
    assert_eq!(k[1].display, "Müller: Ham <dl1abc@example.org> [RSA 3072, FEDCBA9876543210]");
}

#[test]
fn good_signature() {
    let i = parse_verify_status(VERIFY_GOOD).unwrap();
    assert!(i.checked && i.verified);
    assert_eq!(i.validity, 3);
    assert_eq!(i.signer, "Test Station <test@example.org>");
    assert_eq!(i.created, 1796681066);
    assert_eq!(signature_sound(&i), SoundEvent::PgpValid);
    assert!(!i.key_revoked && !i.key_expired && !i.sig_expired);
}

#[test]
fn bad_and_unknown_signatures() {
    let i = parse_verify_status(VERIFY_BAD).unwrap();
    assert!(i.checked && !i.verified);
    assert_eq!(signature_sound(&i), SoundEvent::PgpWrong);

    let i = parse_verify_status(VERIFY_UNKNOWN).unwrap();
    assert!(!i.checked);
    assert_eq!(i.key_id, "C993777AA7B82843");
    assert_eq!(signature_sound(&i), SoundEvent::PgpUnknown);
    assert_eq!(parse_verify_status("[GNUPG:] NODATA 1\n"), None);
    assert_eq!(
        gpg_error(VERIFY_UNKNOWN_STDERR, 2),
        PgpError::Gpg(
            "gpg: Signature made Mon Dec  7 23:04:26 2026 WEST\r\
         gpg:                using EDDSA key B34431668D16E09F54D06CEEC993777AA7B82843\r\
         gpg:                issuer \"test@example.org\"\r\
         gpg: Can't check signature: No public key"
                .into()
        )
    );
}

#[test]
fn several_signatures_and_trust() {
    // the last one is reported, but a bad one decides
    let s = format!("{VERIFY_BAD}{VERIFY_GOOD}");
    let i = parse_verify_status(&s).unwrap();
    assert!(i.checked && !i.verified);
    // an unchecked one makes the whole unchecked
    let s = format!("{VERIFY_UNKNOWN}{VERIFY_GOOD}");
    assert!(!parse_verify_status(&s).unwrap().checked);
    // TR-21: the key named as unknown is that of the unchecked signature, not of the good one
    let good = VERIFY_GOOD.replace("C993777AA7B82843", "1111222233334444");
    let i = parse_verify_status(&format!("{VERIFY_UNKNOWN}{good}")).unwrap();
    assert!(!i.checked);
    assert_eq!(i.key_id, "C993777AA7B82843");
    assert_eq!(i.created, 1796681066);
    // and of a wrong signature its own signer
    let good = VERIFY_GOOD.replace("Test Station", "Other Station");
    let i = parse_verify_status(&format!("{VERIFY_BAD}{good}")).unwrap();
    assert!(i.checked && !i.verified);
    assert_eq!(i.signer, "Test Station <test@example.org>");
    // good signature, unknown validity: verified, but the "unknown" sound
    let s = VERIFY_GOOD.replace("TRUST_ULTIMATE", "TRUST_UNDEFINED");
    let i = parse_verify_status(&s).unwrap();
    assert!(i.verified && i.validity < 2);
    assert_eq!(signature_sound(&i), SoundEvent::PgpUnknown);
    // expired key
    let s = VERIFY_GOOD.replace("GOODSIG", "EXPKEYSIG");
    let i = parse_verify_status(&s).unwrap();
    assert!(i.verified && i.key_expired);
    assert_eq!(signature_sound(&i), SoundEvent::PgpUnknown);
}

#[test]
fn import_results() {
    let (names, n) = parse_import_status(IMPORT_NEW);
    assert_eq!((names.as_slice(), n), (&["Test Station <test@example.org>".to_string()][..], 1));
    assert_eq!(import_result(&names, n, 0, ""), Ok(Imported::Added(names.clone())));
    let (names, n) = parse_import_status(IMPORT_KNOWN);
    assert!(names.is_empty());
    assert_eq!(import_result(&names, n, 0, ""), Ok(Imported::Known));
    assert_eq!(
        import_result(&[], 0, 2, "gpg: no valid OpenPGP data found.\n"),
        Err(PgpError::Gpg("gpg: no valid OpenPGP data found.".into()))
    );
    assert!(!has_secret_keys(SHOW_ONLY_PUBLIC));
    assert!(has_secret_keys(SHOW_ONLY_SECRET));
}

#[test]
fn gpg_error_skips_temp_file_lines() {
    let e = "gpg: signing failed: No secret key\ngpg: C:\\\\Temp\\\\pxg12-0-abcd.tmp: clear-sign failed: No secret key\n";
    assert_eq!(gpg_error(e, 2), PgpError::Gpg("gpg: signing failed: No secret key".into()));
    let e = "gpg: C:\\\\Temp\\\\pxg12-0-abcd.tmp: clear-sign failed\n";
    assert_eq!(
        gpg_error(e, 2),
        PgpError::Gpg("gpg: C:\\Temp\\pxg12-0-abcd.tmp: clear-sign failed".into())
    );
    assert_eq!(gpg_error("", 2), PgpError::Exit(2));
    assert_eq!(version_from_output("gpg (GnuPG) 2.4.9\nlibgcrypt 1.12\n"), "GnuPG 2.4.9");
}

#[test]
fn line_ends_and_armor() {
    assert_eq!(to_crlf(b"a\rb\nc\r\nd"), b"a\r\nb\r\nc\r\nd");
    assert_eq!(to_cr(b"a\rb\nc\r\nd\r\n"), b"a\rb\rc\rd\r");
    let signed = "-----BEGIN PGP SIGNED MESSAGE-----\rHash: SHA512\r\rHallo\r\
                  -----BEGIN PGP SIGNATURE-----\rComment: Grüße\r\rabc\r-----END PGP SIGNATURE-----\r";
    let out = ansi_armor_headers(signed.as_bytes());
    // the UTF-8 header becomes Windows-1252, the rest stays as it is
    assert_eq!(out, pxtext::to_ansi(signed));
    assert!(out.windows(5).any(|w| w == b"Gr\xfc\xdfe"));
    // without headers: unchanged
    let plain = b"x\r-----BEGIN PGP SIGNATURE-----\r\rabc\r";
    assert_eq!(ansi_armor_headers(plain), plain);
}

#[test]
fn command_lines() {
    let a = args::sign(Path::new("s"), Path::new("o"), "FPR", " Paxon ", Path::new("i"));
    let a: Vec<_> = a.iter().map(|s| s.to_str().unwrap()).collect();
    assert_eq!(
        a,
        [
            "--batch",
            "--yes",
            "--status-file",
            "s",
            "--output",
            "o",
            "--local-user",
            "FPR",
            "--comment",
            "Paxon",
            "--clearsign",
            "i"
        ]
    );
    let a = args::sign(Path::new("s"), Path::new("o"), "FPR", "  ", Path::new("i"));
    assert!(!a.iter().any(|s| s == "--comment"));
    let a = args::verify(Path::new("s"), Path::new("i"));
    assert!(a.iter().any(|s| s == "--no-auto-key-retrieve"));
    let a = args::import_show_only(Path::new("i"));
    assert!(a.windows(2).any(|w| w[0] == "--import-options" && w[1] == "show-only"));
    let a = args::import(Path::new("s"), Path::new("i"));
    assert!(
        a.windows(2).any(|w| w[0] == "--import-options" && w[1] == "import-clean,import-minimal")
    );
}

#[test]
fn collector() {
    let mut c = PgpCollector::new();
    assert_eq!(c.receive(b"hello\r"), None);
    assert_eq!(c.receive(b"-----BEGIN PGP SIGNED MESSAGE-----\r"), None);
    assert_eq!(c.receive(b"Hash: SHA512\r"), None);
    assert_eq!(c.receive(b"\r"), None);
    assert_eq!(c.receive(b"text\r"), None);
    assert_eq!(c.receive(b"-----BEGIN PGP SIGNATURE-----\r"), None);
    let r = c.receive(b"-----END PGP SIGNATURE-----\r").unwrap();
    let Collected::Block(PgpBlock::SignedMessage(d)) = r else { panic!() };
    assert!(
        d.starts_with(b"-----BEGIN PGP SIGNED") && d.ends_with(b"-----END PGP SIGNATURE-----\r")
    );
    // public keys
    c.receive(b"-----BEGIN PGP PUBLIC KEY BLOCK-----\r");
    assert!(matches!(
        c.receive(b"-----END PGP PUBLIC KEY BLOCK-----\r"),
        Some(Collected::Block(PgpBlock::PublicKeys(_)))
    ));
    // too big
    c.receive(b"-----BEGIN PGP SIGNED MESSAGE-----\r");
    let line = vec![b'x'; 1000];
    let mut r = None;
    for _ in 0..2000 {
        r = c.receive(&line);
        if r.is_some() {
            break;
        }
    }
    assert_eq!(r, Some(Collected::TooBig));
    assert_eq!(c.receive(b"-----END PGP SIGNATURE-----\r"), None);
}

/// An END line without a BEGIN before it is just a line: nothing is collected, and the next
/// block is collected as usual.
#[test]
fn collector_passes_over_an_end_without_begin() {
    let mut c = PgpCollector::new();
    assert_eq!(c.receive(b"-----END PGP SIGNATURE-----\r"), None);
    assert_eq!(c.receive(b"-----END PGP PUBLIC KEY BLOCK-----\r"), None);
    assert_eq!(c.receive(b"text\r"), None);
    c.receive(b"-----BEGIN PGP PUBLIC KEY BLOCK-----\r");
    c.receive(b"abc\r");
    assert_eq!(
        c.receive(b"-----END PGP PUBLIC KEY BLOCK-----\r"),
        Some(Collected::Block(PgpBlock::PublicKeys(
            b"-----BEGIN PGP PUBLIC KEY BLOCK-----\rabc\r-----END PGP PUBLIC KEY BLOCK-----\r"
                .to_vec()
        )))
    );
}

/// A BEGIN inside a block does not start a new one (as in Paxon): it is a line of the block,
/// which the first END closes, with the kind of the outer BEGIN.
#[test]
fn collector_keeps_a_begin_inside_a_block() {
    let mut c = PgpCollector::new();
    c.receive(b"-----BEGIN PGP SIGNED MESSAGE-----\r");
    c.receive(b"one\r");
    assert_eq!(c.receive(b"-----BEGIN PGP SIGNED MESSAGE-----\r"), None);
    assert_eq!(c.receive(b"-----BEGIN PGP PUBLIC KEY BLOCK-----\r"), None);
    let r = c.receive(b"-----END PGP PUBLIC KEY BLOCK-----\r");
    let Some(Collected::Block(PgpBlock::SignedMessage(d))) = r else { panic!("{r:?}") };
    assert_eq!(
        d,
        b"-----BEGIN PGP SIGNED MESSAGE-----\rone\r-----BEGIN PGP SIGNED MESSAGE-----\r\
          -----BEGIN PGP PUBLIC KEY BLOCK-----\r-----END PGP PUBLIC KEY BLOCK-----\r"
    );
    // and then nothing is open any more
    assert_eq!(c.receive(b"-----END PGP SIGNATURE-----\r"), None);
}

/// A block of exactly `MAX_BLOCK` bytes is collected; one byte more drops it.
#[test]
fn collector_takes_a_block_of_exactly_max_block() {
    const BEGIN: &[u8] = b"-----BEGIN PGP SIGNED MESSAGE-----\r";
    const END: &[u8] = b"-----END PGP SIGNATURE-----\r";
    // lines of 100 bytes with their CR, the rest in the last one before END
    let feed = |c: &mut PgpCollector, len: usize| -> Option<Collected> {
        let mut left = len;
        while left > 0 {
            let n = left.min(100);
            let mut line = vec![b'x'; n - 1];
            line.push(b'\r');
            if let Some(r) = c.receive(&line) {
                return Some(r);
            }
            left -= n;
        }
        None
    };
    let middle = MAX_BLOCK - BEGIN.len() - END.len();
    let mut c = PgpCollector::new();
    c.receive(BEGIN);
    assert_eq!(feed(&mut c, middle), None);
    let Some(Collected::Block(PgpBlock::SignedMessage(d))) = c.receive(END) else { panic!() };
    assert_eq!(d.len(), MAX_BLOCK);
    assert!(d.starts_with(BEGIN) && d.ends_with(END));

    // without END: MAX_BLOCK bytes are still collected, the next byte is too many
    c.receive(BEGIN);
    assert_eq!(feed(&mut c, MAX_BLOCK - BEGIN.len()), None);
    assert_eq!(c.receive(b"x"), Some(Collected::TooBig));
    assert_eq!(c.receive(END), None);
}

/// Key ring in a temporary folder (named after `tag`) with a key of `uid` without passphrase;
/// `None` without gpg.
fn test_gpg(tag: &str, uid: &str) -> Option<(Gpg, PathBuf)> {
    let Ok(mut gpg) = Gpg::new() else {
        eprintln!("gpg not installed: test skipped");
        return None;
    };
    let home = std::env::temp_dir().join(format!("paxon-gpg-{tag}-{}", std::process::id()));
    let _ = portable::fs::remove_dir_all(&home);
    portable::fs::create_dir_all(&home).ok()?;
    gpg.home = Some(home.clone());
    let gen_args: Vec<OsString> =
        ["--batch", "--passphrase", "", "--quick-gen-key", uid, "ed25519", "sign", "never"]
            .iter()
            .map(OsString::from)
            .collect();
    match gpg.run(&gen_args, false) {
        Ok(o) if o.code == 0 => Some((gpg, home)),
        r => {
            eprintln!("gpg cannot create a key: {r:?}: test skipped");
            None
        }
    }
}

fn kill_agent(gpg: &Gpg, home: &Path) {
    let conf = gpg.path.with_file_name(if cfg!(windows) { "gpgconf.exe" } else { "gpgconf" });
    let _ = Command::new(conf).arg("--kill").arg("gpg-agent").env("GNUPGHOME", home).status();
    let _ = portable::fs::remove_dir_all(home);
}

#[test]
fn gpg_round_trip() {
    let Some((gpg, home)) = test_gpg("trip", "Paxon Test <test@example.org>") else {
        return;
    };
    assert!(gpg.version().starts_with("GnuPG 2"));
    let keys = gpg.secret_keys().unwrap();
    assert_eq!(keys.len(), 1);
    let signed =
        gpg.sign(&keys[0].fingerprint, "Paxon", "Hallo Welt\rZeile 2\r".as_bytes()).unwrap();
    assert!(signed.starts_with(b"-----BEGIN PGP SIGNED MESSAGE-----\r"));
    assert!(!signed.contains(&b'\n'));
    let r = gpg.check_signature(&signed).unwrap();
    assert!(r.info.verified, "{r:?}");
    assert_eq!(r.sound, SoundEvent::PgpValid);
    // changed text
    let bad: Vec<u8> =
        String::from_utf8_lossy(&signed).replace("Hallo Welt", "Hallo Welx").into_bytes();
    let r = gpg.check_signature(&bad).unwrap();
    assert_eq!(r.sound, SoundEvent::PgpWrong);
    // collector -> check, and public keys refused while collecting is off
    let mut c = PgpCollector::new();
    let mut got = None;
    for line in signed.split_inclusive(|&b| b == b'\r') {
        got = got.or(c.receive(line));
    }
    let h = handle_collected(&gpg, &got.unwrap(), false);
    assert!(
        matches!(&h, Handled::Checked(r) if r.info.verified && r.sound == SoundEvent::PgpValid),
        "{h:?}"
    );
    let keys = Collected::Block(PgpBlock::PublicKeys(b"x".to_vec()));
    assert_eq!(handle_collected(&gpg, &keys, false), Handled::KeysNotCollected);
    // known key: nothing new
    let export: Vec<OsString> = ["--armor", "--export"].iter().map(OsString::from).collect();
    let block = gpg.run(&export, false).unwrap().stdout;
    assert_eq!(gpg.import_keys(block.as_bytes()), Ok(Imported::Known));
    // a block with the secret key is refused
    let export: Vec<OsString> = [
        "--batch",
        "--pinentry-mode",
        "loopback",
        "--passphrase",
        "",
        "--armor",
        "--export-secret-keys",
    ]
    .iter()
    .map(OsString::from)
    .collect();
    let block = gpg.run(&export, false).unwrap().stdout;
    assert_eq!(gpg.import_keys(block.as_bytes()), Err(PgpError::SecretKeyRefused));
    kill_agent(&gpg, &home);
}

/// TR-7: a public key received from another station goes into Paxon's key ring of the keys
/// of other stations, not into the user's; a message signed with it is checked with it.
#[test]
fn station_keys_go_into_their_own_key_ring() {
    let Some((gpg, home)) = test_gpg("own", "Own Station <own@example.org>") else {
        return;
    };
    let Some((other, other_home)) = test_gpg("other", "Other Station <other@example.org>") else {
        kill_agent(&gpg, &home);
        return;
    };
    let stations = home.with_file_name(format!("paxon-gpg-stations-{}", std::process::id()));
    let _ = portable::fs::remove_dir_all(&stations);
    let gpg = gpg.with_stations_home(&stations);
    let key = &other.secret_keys().unwrap()[0].fingerprint;
    let signed = other.sign(key, "", b"Hallo\r").unwrap();
    let export: Vec<OsString> = ["--armor", "--export"].iter().map(OsString::from).collect();
    let block = other.run(&export, false).unwrap().stdout;

    // unknown before
    let r = gpg.check_signature(&signed).unwrap();
    assert!(!r.info.checked, "{r:?}");
    let collected = Collected::Block(PgpBlock::PublicKeys(block.into_bytes()));
    let h = handle_collected(&gpg, &collected, true);
    assert!(matches!(h, Handled::Imported(Imported::Added(_))), "{h:?}");
    // in the key ring of the stations, not in the user's
    let list: Vec<OsString> =
        ["--batch", "--with-colons", "--list-keys"].iter().map(OsString::from).collect();
    assert!(!gpg.run(&list, false).unwrap().stdout.contains(key.as_str()));
    let ring = Gpg { home: Some(stations.clone()), ..gpg.clone() };
    assert!(ring.run(&list, false).unwrap().stdout.contains(key.as_str()));
    // and the signature is checked with it; the own key still signs
    let r = gpg.check_signature(&signed).unwrap();
    assert!(r.info.checked && r.info.verified, "{r:?}");
    assert_eq!(gpg.secret_keys().unwrap().len(), 1);

    kill_agent(&other, &other_home);
    kill_agent(&ring, &stations);
    kill_agent(&gpg, &home);
}

#[cfg(windows)]
#[test]
fn gpg_in_install_dir_prefers_bin_and_resolves_dot_dot() {
    let root = std::env::temp_dir().join(format!("paxon-gpgdir-{}", std::process::id()));
    let gnupg = root.join("GnuPG");
    portable::fs::create_dir_all(gnupg.join("bin")).unwrap();
    portable::fs::create_dir_all(root.join("Gpg4win")).unwrap();
    // only <dir>\gpg.exe
    portable::fs::write(gnupg.join("gpg.exe"), b"").unwrap();
    let via = root.join("Gpg4win").join("..").join("GnuPG");
    assert_eq!(gpg_in_install_dir(&via), Some(gnupg.join("gpg.exe")));
    // <dir>\bin\gpg.exe comes first
    portable::fs::write(gnupg.join("bin").join("gpg.exe"), b"").unwrap();
    assert_eq!(gpg_in_install_dir(&via), Some(gnupg.join("bin").join("gpg.exe")));
    assert_eq!(gpg_in_install_dir(&root.join("Gpg4win")), None);
    let _ = portable::fs::remove_dir_all(&root);
}
