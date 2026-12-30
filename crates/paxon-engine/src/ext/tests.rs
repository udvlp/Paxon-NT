use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::*;
use crate::remote::{Context, DbStations};
use crate::state::{Folders, expand_variables, extension_settings};
use paxcore::testing::ch;
use paxcore::{BinaryProtocol, ConnStatus};
use services::remote::RemoteCommandSettings;
use services::remote::fs::DirFs;
use services::remote::{Action, RemoteCommands};
use stationdb::{Entry, PasswordKey, TextSetting};

fn db() -> StationDatabase {
    let mut e = Entry::new("DB0XYZ");
    e.name = "Box Frankfurt".into();
    e.station_type = stationdb::StationType::Box;
    e.incoming_connect = Some(IncomingConnect::Busy);
    e.set_password(
        PasswordKey::new("DG1FAZ", stationdb::PasswordKind::User, PasswordMethod::Md5),
        "geheim",
    );
    e.set_password(
        PasswordKey::new("DG1FAZ", stationdb::PasswordKind::Sysop, PasswordMethod::Baycom),
        "abcdefghij",
    );
    let mut f = Entry::new("DL1ABC");
    f.name = "Anna".into();
    f.set_text(
        TextKind::Greeting,
        TextSetting { default_before: false, text: "Hallo %n, schön dich zu sehen!\r".into() },
    );
    f.set_text(
        TextKind::Info,
        TextSetting { default_before: true, text: "Extra fuer %N\r".into() },
    );
    f.set_password(
        PasswordKey::new("DG1FAZ", stationdb::PasswordKind::Sysop, PasswordMethod::Md5),
        "sysop",
    );
    StationDatabase::from_entries([e, f])
}

fn shared() -> Arc<Shared> {
    let c = config::Config::default();
    let folders = Folders::new(&c.files, Some(&std::env::temp_dir()));
    Arc::new(Shared::new(db(), ExtSettings::new(&c, folders)))
}

fn info(call: &str) -> ConnectionInfo {
    ConnectionInfo {
        channel: ch(1),
        my_call: "DG1FAZ-1".into(),
        call: call.into(),
        ..ConnectionInfo::default()
    }
}

#[test]
fn texts_with_variables() {
    let db = db();
    let t = config::Texts { info: "Info von DG1FAZ.\r".into(), ..Default::default() };
    // the station's own greeting replaces the global one; %N is its name
    assert_eq!(
        station_text(&db, &t, TextKind::Greeting, Some("DL1ABC-3")),
        "Hallo Anna, schön dich zu sehen!\r"
    );
    // the station's info follows the global one
    assert_eq!(
        station_text(&db, &t, TextKind::Info, Some("DL1ABC")),
        "Info von DG1FAZ.\rExtra fuer Anna\r"
    );
    // without an entry: the global text, %N the call
    assert_eq!(station_text(&db, &t, TextKind::Greeting, Some("DK0AA")), "\rHallo DK0AA...\r");
    assert_eq!(station_text(&db, &t, TextKind::Greeting, None), "\rHallo ?...\r");
    assert_eq!(expand_variables("100%% %x%", "X"), "100% %x%");
    assert_eq!(expand_variables("a\r\nb", "X"), "a\rb");
}

#[test]
fn lookups_of_the_core() {
    let ext = AppExtensions::new(shared());
    assert_eq!(ext.incoming("DB0XYZ"), Some(IncomingConnect::Busy));
    assert_eq!(ext.incoming("DB0XYZ-7"), Some(IncomingConnect::Busy));
    assert_eq!(ext.incoming("DL1ABC"), None);
    assert_eq!(ext.incoming("DK0AA"), None);
    assert_eq!(ext.station_type("DB0XYZ"), Some(StationType::Box));
    assert_eq!(ext.station_type("DL1ABC"), None);
    assert!(ext.known_station("DL1ABC-2"));
    assert!(!ext.known_station("DK0AA"));
    assert_eq!(ext.sid_capabilities(), "D");
    assert_eq!(
        ext.greeting(&info("DL1ABC")).as_deref(),
        Some("Hallo Anna, schön dich zu sehen!\r")
    );
    assert!(ext.start_protocol(b"#DIDADIT#\r", &info("DL1ABC")).is_some());
    assert!(ext.start_protocol(b"hello\r", &info("DL1ABC")).is_none());
}

/// TR-3c: the setting "automatic reception" decides which stations a header line starts a
/// reception for; by default all, as before.
#[test]
fn automatic_reception_by_station_type() {
    use config::AutoReceive;
    let shared = shared();
    let ext = AppExtensions::new(shared.clone());
    let typed = |t: StationType| ConnectionInfo { station_type: t, ..info("DB0XYZ") };
    let all = [
        StationType::Unknown,
        StationType::Digi,
        StationType::Box,
        StationType::Convers,
        StationType::Terminal,
        StationType::Cluster,
    ];
    let starts = |t| ext.start_protocol(b"#BIN#5#x.txt\r", &typed(t)).is_some();
    assert_eq!(shared.settings().auto_receive, AutoReceive::Always);
    assert!(all.iter().all(|&t| starts(t)));
    // new settings from the program (Command::ExtensionSettings)
    let mut c = config::Config::default();
    c.files.auto_receive = AutoReceive::NotBoxOrDigi;
    ext.set_settings(extension_settings(&c));
    for t in all {
        assert_eq!(starts(t), !matches!(t, StationType::Box | StationType::Digi), "{t:?}");
    }
    c.files.auto_receive = AutoReceive::Never;
    ext.set_settings(extension_settings(&c));
    assert!(all.iter().all(|&t| !starts(t)));
}

/// New settings keep the folders below the folder of the settings file; those the settings
/// name follow them.
#[test]
fn new_settings_keep_the_data_folders() {
    let shared = shared();
    let ext = AppExtensions::new(shared.clone());
    let before = shared.settings().folders.clone();
    let mut c = config::Config::default();
    let dir = std::env::temp_dir().join("Empfang");
    c.files.receive = dir.to_string_lossy().into_owned();
    c.texts.text_1 = "Hallo".into();
    ext.set_settings(extension_settings(&c));
    let after = shared.settings();
    assert_eq!(after.folders.reception, dir);
    assert_eq!(after.folders.incomplete, before.incomplete);
    assert_eq!(after.folders.station_keys, before.station_keys);
    assert_eq!(after.texts.text_1, "Hallo");
}

#[test]
fn password_answers() {
    let db = db();
    let i = info("DB0XYZ");
    // MD5 of challenge and password, the user password asked for
    let a = password_answer(
        &db,
        &PasswordPrompt::Md5("1234567890".into()),
        PasswordKind::User,
        &i,
        &mut |_| 0,
    );
    assert_eq!(a, Ok(Some(services::remote::md5_hex("1234567890geheim"))));
    // no sysop MD5 password: the user one
    let b = password_answer(
        &db,
        &PasswordPrompt::Md5("1234567890".into()),
        PasswordKind::Sysop,
        &i,
        &mut |_| 0,
    );
    assert_eq!(a, b);
    // BayCom: the characters at the positions, hidden in noise
    let mut n = 0;
    let mut rnd = |m: usize| {
        n += 1;
        n % m
    };
    let s = password_answer(
        &db,
        &PasswordPrompt::Baycom(vec![1, 3, 10, 2, 5]),
        PasswordKind::User,
        &i,
        &mut rnd,
    )
    .unwrap()
    .unwrap();
    assert_eq!(s.chars().count(), 67 + 5);
    assert!(s.contains("acjbe"), "{s}");
    // no password for another own call
    let mut other = info("DB0XYZ");
    other.my_call = "DL9XX".into();
    assert_eq!(
        password_answer(
            &db,
            &PasswordPrompt::Md5("1".into()),
            PasswordKind::User,
            &other,
            &mut |_| 0
        ),
        Ok(None)
    );
}

#[test]
fn baycom_answer_needs_the_positions() {
    let mut r = |_m: usize| 0;
    let s = baycom_answer(&[2, 1, 0, 9], "xyz", &mut r).unwrap();
    // random(..) = 0: the answer after the first noise character
    assert_eq!(&s[1..3], "yx");
    // too short, too many values
    let e = baycom_answer(&[4], "xyz", &mut r).unwrap_err();
    assert_eq!(e, PasswordError::TooShort);
    assert_eq!(e.to_string(), "Gespeichertes Passwort zu kurz.");
    let e = baycom_answer(&[1, 1, 1, 1, 1, 1], "xyz", &mut r).unwrap_err();
    assert_eq!(e, PasswordError::TooManyPositions);
    assert_eq!(e.to_string(), "Passwort-Prompt enthält zu viele Positionen.");
}

/// The three characters asked for and three others in any order: "ABC123" and 425 give 1, B
/// and 2 (the example of Winlink). No others than the password may have.
#[test]
fn winlink_answers() {
    for _ in 0..200 {
        for (pwd, positions, asked) in [
            ("ABC123", [4, 2, 5], "1B2"),
            ("geheimnis", [1, 1, 9], "ggs"),
            ("12345678", [8, 1, 1], "811"),
        ] {
            let s = winlink_answer(positions, pwd, &mut os_random).unwrap();
            assert_eq!(s.len(), 6);
            let mut rest: Vec<char> = s.chars().collect();
            for c in asked.chars() {
                let at = rest.iter().position(|&r| r == c);
                rest.remove(at.unwrap_or_else(|| panic!("{asked} in {s}")));
            }
            let lower = pwd == "geheimnis";
            let fits = |c: &char| c.is_ascii_digit() || c.is_ascii_lowercase() == lower;
            assert!(rest.iter().all(|c| c.is_ascii_alphanumeric() && fits(c)), "{s}");
        }
    }
    let short = winlink_answer([1, 2, 7], "ABC123", &mut os_random);
    assert_eq!(short, Err(PasswordError::TooShort));

    // the password stored for the gateway, whichever the kind
    let mut e = Entry::new("OE9XFR");
    e.set_password(
        PasswordKey::new("DG1FAZ", stationdb::PasswordKind::User, PasswordMethod::Winlink),
        "ABC123",
    );
    let db = StationDatabase::from_entries([e]);
    let prompt = PasswordPrompt::Winlink([4, 2, 5]);
    let answer = |call| {
        password_answer(&db, &prompt, PasswordKind::Sysop, &info(call), &mut os_random).unwrap()
    };
    assert!(answer("OE9XFR-10").is_some_and(|a| a.len() == 6));
    assert_eq!(answer("DB0XYZ"), None);
}

fn run(
    rc: &mut RemoteCommands,
    db: &mut StationDatabase,
    root: &Path,
    line: &str,
    rang: &mut bool,
) -> Vec<Action> {
    let texts = config::Texts { info: "Info: %N\r".into(), ..config::Texts::default() };
    let mut settings = RemoteCommandSettings::default();
    settings.set_enabled("read", true);
    let i = info("DL1ABC");
    let mut ring = |_: &StationDatabase| {
        *rang = true;
        true
    };
    let mut cx = Context {
        info: &i,
        queued: 0,
        queued_files: 0,
        bin_mode: Some(BinaryProtocol::Didadit),
        tick_ms: 5000,
        uptime: Duration::ZERO,
        idle: None,
        texts: &texts,
        settings: &settings,
        stations: DbStations(db),
        fs: DirFs::new(root),
        connections: Vec::new(),
        heard: None,
        ring: &mut ring,
    };
    rc.call(line, &mut cx)
}

fn sent(actions: &[Action]) -> String {
    actions
        .iter()
        .filter_map(|a| match a {
            Action::Send { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// `//COMP` goes by the permissions of the remote commands.
#[test]
fn compression_is_a_remote_command() {
    let shared = shared();
    let ext = AppExtensions::new(shared.clone());
    let allowed = || {
        let info = info("DK0AA");
        let mut queue = std::collections::VecDeque::new();
        let mut io = paxcore::ProtocolIo::detached(&info, &mut queue);
        ext.remote_commands(&info).unwrap().compression(&mut io)
    };
    assert!(allowed());
    shared.update_settings(|s| s.remote.set_enabled("comp", false));
    assert!(!allowed());
}

/// Without a window the greeting is the text for that time; blank or not set, it is the
/// greeting as ever. A station may have one of its own.
#[test]
fn greeting_without_a_window() {
    let attended = Arc::new(AtomicBool::new(false));
    let shared = Arc::try_unwrap(shared()).ok().unwrap().with_attended(attended.clone());
    let ext = AppExtensions::new(Arc::new(shared));
    let greeting = |call| ext.greeting(&info(call)).unwrap();
    let set = |t: &str| ext.shared.update_settings(|s| s.texts.away_greeting = t.into());
    let usual = greeting("DK0AA");
    assert!(usual.contains("DK0AA"), "{usual}");
    set(" \n\t\n");
    assert_eq!(greeting("DK0AA"), usual);
    set("Away, %n.\n");
    assert_eq!(greeting("DK0AA"), "Away, DK0AA.\r");
    assert_eq!(greeting("DL1ABC"), "Away, Anna.\r");
    ext.shared.with_db(|db| {
        db.update("DL1ABC", |e| {
            let text = "Back at six.\r".into();
            e.set_text(TextKind::AwayGreeting, TextSetting { default_before: false, text });
        })
    });
    assert_eq!(greeting("DL1ABC"), "Back at six.\r");
    attended.store(true, Ordering::Relaxed);
    assert_eq!(greeting("DK0AA"), usual);
    assert_eq!(greeting("DL1ABC"), "Hallo Anna, schön dich zu sehen!\r");
}

/// A station with a language of its own gets the program's texts in it, whatever the program
/// speaks; one entry stands for all SSIDs.
#[test]
fn a_station_is_told_in_its_language() {
    i18n::isolate_thread();
    i18n::set_language(i18n::Language::German);
    let ext = AppExtensions::new(shared());
    let greeting = |call| ext.greeting(&info(call)).unwrap();
    ext.shared.with_db(|db| {
        db.add("DK0AA").unwrap().language = "EN".into();
        db.add("DK0AB").unwrap().language = "XX".into();
    });
    assert_eq!(greeting("DK0AA"), "\rHello DK0AA...\r");
    assert_eq!(greeting("DK0AA-7"), "\rHello DK0AA-7...\r");
    assert_eq!(greeting("DK0AB"), "\rHallo DK0AB...\r");
    assert_eq!(greeting("DK0AC"), "\rHallo DK0AC...\r");
    // the text the user has set is the same for all
    ext.shared.update_settings(|s| s.texts.greeting = Some("Moin\n".into()));
    assert_eq!(greeting("DK0AA"), "Moin\r");
    assert_eq!(i18n::language(), i18n::Language::German);
}

/// A window of before does not know the language of a station: what it changes leaves it, and
/// it is not refused.
#[test]
fn an_older_window_keeps_the_language_of_a_station() {
    let ext = AppExtensions::new(shared());
    ext.shared.with_db(|db| db.add("DK0AA").unwrap().language = "EN".into());
    let told = Entry::new("DK0AA");
    let base = Entry::revision_of(Some(&told));
    let changed = Entry { name: "Ina".into(), ..told };
    assert_eq!(ext.change_station("DK0AA", Some(changed.clone()), base), Ok(()));
    let now = ext.shared.with_db(|db| db.get("DK0AA").cloned()).unwrap();
    assert_eq!((now.name.as_str(), now.language.as_str()), ("Ina", "EN"));
    // the station has changed since: refused as ever
    assert!(ext.change_station("DK0AA", Some(changed), base).is_err());
    // it deletes it
    let base = Entry::revision_of(Some(&Entry { language: String::new(), ..now }));
    assert_eq!(ext.change_station("DK0AA", None, base), Ok(()));
    assert!(ext.shared.with_db(|db| db.get("DK0AA").is_none()));
}

/// Nor does it know the passwords of Winlink, with a language or without one.
#[test]
fn an_older_window_keeps_the_winlink_passwords_of_a_station() {
    let key = |m| PasswordKey::new("DG1FAZ", stationdb::PasswordKind::User, m);
    // (the language of the station, whether the window knows languages)
    for (language, knows_languages) in [("", true), ("EN", true), ("EN", false)] {
        let ext = AppExtensions::new(shared());
        let mut station = Entry { language: language.into(), ..Entry::new("OE9XFR") };
        station.set_password(key(PasswordMethod::Winlink), "ABC123");
        station.set_password(key(PasswordMethod::Md5), "geheim");
        ext.shared.with_db(|db| db.put(station.clone()));
        let mut told = station;
        assert_eq!(told.take_winlink_passwords().len(), 1);
        if !knows_languages {
            told.language.clear();
        }
        let base = Entry::revision_of(Some(&told));
        let mut changed = Entry { name: "RMS".into(), ..told };
        changed.set_password(key(PasswordMethod::Md5), "neu");
        assert_eq!(ext.change_station("OE9XFR", Some(changed.clone()), base), Ok(()));
        let now = ext.shared.with_db(|db| db.get("OE9XFR").cloned()).unwrap();
        assert_eq!((now.name.as_str(), now.language.as_str()), ("RMS", language));
        let password = |m| now.password("DG1FAZ", stationdb::PasswordKind::User, m);
        assert_eq!(password(PasswordMethod::Winlink), "ABC123");
        assert_eq!(password(PasswordMethod::Md5), "neu");
        assert!(ext.change_station("OE9XFR", Some(changed), base).is_err());
    }
}

/// `//activity` counts from the operator's last input.
#[test]
fn since_the_last_input() {
    let shared = shared();
    let ext = AppExtensions::new(shared.clone());
    assert_eq!(shared.idle(), None);
    ext.operator_input();
    assert!(shared.idle().is_some_and(|t| t <= shared.uptime()));
}

#[test]
fn remote_context_of_a_connection() {
    let dir = tempfile::tempdir().unwrap();
    portable::fs::write(dir.path().join("readme.txt"), "hallo").unwrap();
    let mut db = db();
    let mut rc = RemoteCommands::with_random(
        Box::new(|b: &mut [u8]| {
            b.fill(1);
            true
        }),
        crate::remote::say,
    );
    let mut rang = false;
    // //name stores the name in the database
    let a = run(&mut rc, &mut db, dir.path(), "//name Anne\r", &mut rang);
    assert_eq!(sent(&a), "<Paxon>: Hallo Anne.\r");
    assert_eq!(db.name("DL1ABC"), "Anne");
    // //info: the station text with its variables
    let a = run(&mut rc, &mut db, dir.path(), "//info\r", &mut rang);
    assert_eq!(sent(&a), "Info: Anne\rExtra fuer Anne\r");
    // //version: the release with its build, as in the SID
    let a = run(&mut rc, &mut db, dir.path(), "//version\r", &mut rang);
    assert_eq!(sent(&a), format!("<Paxon>: Version {}\r", paxon_base::version::RELEASE));
    // //ring plays the ring sound
    let a = run(&mut rc, &mut db, dir.path(), "//ring\r", &mut rang);
    assert!(rang);
    assert_eq!(sent(&a), "<Paxon>: Es hat geklingelt.\r");
    // //read sends the file with Didadit
    let a = run(&mut rc, &mut db, dir.path(), "//read readme.txt\r", &mut rang);
    assert!(
        matches!(&a[..], [Action::SendFile { name, protocol: BinaryProtocol::Didadit, .. }] if name == "readme.txt"),
        "{a:?}"
    );
    // //sys: the challenge with the sysop password of the station
    let a = run(&mut rc, &mut db, dir.path(), "//sys\r", &mut rang);
    assert_eq!(sent(&a), "DG1FAZ> [1111111111]\r");
    let answer = services::remote::md5_hex("1111111111sysop");
    let ok = rc.check_login(&answer).unwrap();
    assert_eq!(sent(&ok), "<Paxon>: Sysop-Anmeldung erfolgreich.\r");
    assert!(rc.sysop_logged_in());
}

#[test]
fn the_extensions_save_the_station_database() {
    let dir = tempfile::tempdir().unwrap();
    let (db, _, _) = open_station_database(Some(dir.path()), None).unwrap();
    let with = |db| {
        let c = config::Config::default();
        let folders = Folders::new(&c.files, Some(dir.path()));
        AppExtensions::new(Arc::new(Shared::new(db, ExtSettings::new(&c, folders))))
    };
    let ext = with(db);
    ext.put_station(Entry::new("DL1ABC"));
    assert_eq!(ext.save(false), Ok(()));
    // written by a thread of its own (K-16): the end waits for it
    assert_eq!(ext.save(true), Ok(()));
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    assert!(portable::fs::read_to_string(&native).unwrap().contains("DL1ABC"));
    assert!(!ext.shared.with_db(|db| db.is_dirty()));
    // a write that fails is told by a save after it, the database stays changed; the end
    // writes it once it can
    portable::fs::remove_file(&native).unwrap();
    portable::fs::create_dir(&native).unwrap();
    ext.put_station(Entry::new("DL2XYZ"));
    assert_eq!(ext.save(false), Ok(()));
    let told = (0..200).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(25));
        ext.save(false).err()
    });
    assert!(told.is_some(), "the failed write is told");
    assert!(ext.shared.with_db(|db| db.is_dirty()));
    portable::fs::remove_dir(&native).unwrap();
    assert_eq!(ext.save(true), Ok(()));
    assert!(portable::fs::read_to_string(&native).unwrap().contains("DL2XYZ"));
    // only in memory: left alone, at the end an error
    let ext = with(StationDatabase::new());
    ext.put_station(Entry::new("DL1ABC"));
    assert_eq!(ext.save(false), Ok(()));
    assert_eq!(ext.save(true), Err("no file".to_string()));
}

#[test]
fn station_database_next_to_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    // no folder: a database without file
    let (db, note, report) = open_station_database(None, None).unwrap();
    assert!(db.is_empty() && db.path().is_none() && note.is_none() && report.is_none());
    // a new one
    let (mut db, note, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert!(note.is_none() && report.is_none());
    assert_eq!(db.path(), Some(dir.path().join("Database").join(stationdb::NATIVE_FILE).as_path()));
    db.add("DL1ABC").unwrap();
    db.save().unwrap();
    // read again; an old Stations.pxd named now is not imported over the native one
    let missing = dir.path().join("nothing.pxd");
    let (db, _, report) = open_station_database(Some(dir.path()), Some(&missing)).unwrap();
    assert!(db.get("DL1ABC").is_some() && report.is_none());
    // opened as it is; the check (app::start) writes it anew
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    portable::fs::write(
        &native,
        "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[{\"call\":\"DL1ABC\"}]}",
    )
    .unwrap();
    let (mut db, _, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert!(report.is_none() && db.get("DL1ABC").is_some());
    db.check().unwrap();
    assert_eq!(portable::fs::read_to_string(&native).unwrap(), db.to_json());
    // a damaged file is set aside and reported
    portable::fs::write(&native, "{kaputt").unwrap();
    let (db, note, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert!(db.is_empty() && note.is_some());
    let report = report.unwrap();
    assert!(report.starts_with("Die Stationsdatenbank \""), "{report}");
    assert!(report.contains(&native.display().to_string()));
    // a damaged Stations.pxd is set aside as well: the start goes on with an empty database
    let other = tempfile::tempdir().unwrap();
    let delphi = other.path().join("Stations.pxd");
    portable::fs::write(&delphi, "kein Verbunddokument").unwrap();
    let (db, _, report) = open_station_database(Some(other.path()), Some(&delphi)).unwrap();
    assert!(db.is_empty());
    let legacy = other.path().join("Database").join(stationdb::LEGACY_FILE);
    let report = report.unwrap();
    assert!(report.starts_with("Die Stationsdatenbank \""), "{report}");
    assert!(report.contains(&legacy.display().to_string()));
    // the next start neither copies nor reports again
    let (db, _, report) = open_station_database(Some(other.path()), Some(&delphi)).unwrap();
    assert!(db.is_empty() && report.is_none());
    // a database that cannot be opened at all: the start fails
    let blocked = tempfile::tempdir().unwrap();
    portable::fs::write(blocked.path().join("Database"), "keine Datei").unwrap();
    assert!(open_station_database(Some(blocked.path()), None).is_err());
}

/// A database written by a newer version is not opened and stays as it is; the message says
/// so in the language of the program.
#[test]
fn station_database_of_a_newer_version() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    portable::fs::create_dir_all(native.parent().unwrap()).unwrap();
    let text = r#"{"format":"paxon-stations","version":7,"stations":[]}"#;
    portable::fs::write(&native, text).unwrap();
    let e = open_station_database(Some(dir.path()), None).unwrap_err();
    let message = e.message();
    assert!(message.contains("neueren Version"), "{message}");
    assert!(message.contains(&native.display().to_string()), "{message}");
    assert!(message.contains("Dateiversion 7"), "{message}");
    assert_eq!(portable::fs::read_to_string(&native).unwrap(), text);
    // any other error: the general message with the error
    let blocked = tempfile::tempdir().unwrap();
    portable::fs::write(blocked.path().join("Database"), "keine Datei").unwrap();
    let e = open_station_database(Some(blocked.path()), None).unwrap_err();
    assert!(e.message().starts_with("Fehler beim Öffnen der Datenbank. ("), "{}", e.message());
}

/// Stations of the file that could not be read are named to the user.
#[test]
fn station_database_reports_skipped_stations() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    portable::fs::create_dir_all(native.parent().unwrap()).unwrap();
    portable::fs::write(
        &native,
        r#"{"format":"paxon-stations","version":1,"stations":[{"call":"DL1ABC"},
           {"call":"DB0XYZ","type":"Raumschiff"},{"call":7}]}"#,
    )
    .unwrap();
    let (db, _, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert!(db.get("DL1ABC").is_some() && db.len() == 1);
    assert_eq!(db.skipped_stations().len(), 2);
    let report = report.unwrap();
    assert!(report.starts_with("Aus der Stationsdatenbank \""), "{report}");
    assert!(report.contains(&native.display().to_string()), "{report}");
    assert!(report.contains("\rDB0XYZ ("), "{report}");
    assert!(report.contains("\rNr. 3 ("), "{report}");
    assert_eq!(skipped_report(&native, &[]), None);
}

/// Stations without a valid callsign are left out and named in the report to the user.
#[test]
fn station_database_reports_invalid_callsigns() {
    i18n::isolate_thread();
    i18n::set_language(i18n::Language::German);
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    portable::fs::create_dir_all(native.parent().unwrap()).unwrap();
    portable::fs::write(
        &native,
        r#"{"format":"paxon-stations","version":1,"stations":[{"call":"DB0ABC"},
           {"call":"DL1ABC/P"}]}"#,
    )
    .unwrap();
    let (db, _, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert_eq!(db.calls(), ["DB0ABC"]);
    let report = report.unwrap();
    assert!(report.contains("deren Rufzeichen ungültig ist"), "{report}");
    assert!(report.ends_with("Es fehlen:\r\rDL1ABC/P"), "{report}");
}

/// Entries of one station merged on loading are named in the note for the log.
#[test]
fn station_database_logs_merged_stations() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("Database").join(stationdb::NATIVE_FILE);
    portable::fs::create_dir_all(native.parent().unwrap()).unwrap();
    portable::fs::write(
        &native,
        r#"{"format":"paxon-stations","version":1,"stations":[{"call":"DB0ABC-15"},
           {"call":"DB0ABC-$F","name":"Box"}]}"#,
    )
    .unwrap();
    let (db, note, report) = open_station_database(Some(dir.path()), None).unwrap();
    assert_eq!((db.len(), db.name("DB0ABC-15")), (1, "Box"));
    assert_eq!(note.as_deref(), Some("station database: DB0ABC-$F merged into DB0ABC-15"));
    assert_eq!(report, None);
}

#[test]
fn stations_an_import_read_in_part_are_reported() {
    let file = Path::new("Stations.pxd");
    let mut r = stationdb::legacy::ImportReport::default();
    assert_eq!(import_damaged_report(file, &r), None);
    r.damaged.push(("DL1ABC".into(), "X: no stream".into()));
    r.damaged.push(("DB0XY".into(), "N: unexpected end".into()));
    let text = import_damaged_report(file, &r).unwrap();
    assert!(text.starts_with("Aus der Stationsdatenbank \"Stations.pxd\""), "{text}");
    assert!(text.ends_with(":\r\rDL1ABC (X: no stream)\rDB0XY (N: unexpected end)"), "{text}");
    // a long list is cut short
    r.damaged = (0..30).map(|i| (format!("DL{i}AA"), "kaputt".into())).collect();
    let text = import_damaged_report(file, &r).unwrap();
    assert!(text.contains("DL19AA (kaputt)\r…") && !text.contains("DL20AA"), "{text}");
}

/// The core tells the extensions the channel states; they keep the list of `//cstatus`.
#[test]
fn the_extensions_keep_the_connection_list() {
    let shared = shared();
    let ext = AppExtensions::new(shared.clone());
    let info = |status| paxcore::ChannelInfo {
        channel: ch(2),
        status,
        call: "DB0ABC".into(),
        my_call: "DG1FAZ".into(),
        outgoing: true,
        ..paxcore::ChannelInfo::default()
    };
    ext.channel_changed(&info(ConnStatus::Connected));
    let lines = shared.connections.lock().unwrap().lines();
    assert_eq!(lines.iter().map(|l| l.call.as_str()).collect::<Vec<_>>(), ["DB0ABC"]);
    ext.channel_changed(&info(ConnStatus::Disconnected));
    assert!(shared.connections.lock().unwrap().lines().is_empty());
}

/// What visitors have set in the convers stays in its file; one that cannot be read is put
/// aside.
#[test]
fn what_visitors_set_in_the_convers() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon-convers.toml");
    let new = || {
        let c = config::Config::default();
        let folders = Folders::new(&c.files, Some(dir.path()));
        let shared = Shared::new(StationDatabase::new(), ExtSettings::new(&c, folders));
        AppExtensions::new(Arc::new(shared.with_convers(Some(file.clone()))))
    };
    let tom = paxcore::ConversProfile {
        call: "dl1aaa".into(),
        // (as the convers has it: a character for each byte)
        personal: "Tom \"T\", M\u{fc}nchen \u{c3}\u{bc}".into(),
        width: 40,
        charset: "ibm".into(),
        verbose: false,
        seen: 1_798_117_500,
    };
    let ext = new();
    assert_eq!(ext.kept_convers(), []);
    ext.keep_convers(vec![tom.clone()], false);
    assert_eq!(ext.kept_convers(), std::slice::from_ref(&tom));
    ext.keep_convers(vec![tom.clone(), tom.clone()], false);
    ext.save(true).unwrap();
    assert_eq!(new().kept_convers().len(), 2);
    // written by hand
    portable::fs::write(&file, "[[station]]\ncall = \"dl2bbb\"\npersonal = \"Eva\"\n").unwrap();
    let eva = &new().kept_convers()[0];
    assert_eq!((eva.width, eva.charset.as_str(), eva.verbose), (80, "iso", true));
    portable::fs::write(&file, "[[station]\n").unwrap();
    assert_eq!(new().kept_convers(), []);
    assert!(!file.exists() && dir.path().join("paxon-convers.toml.bad").exists());
}

/// The stations that take no SABME stay in their file.
#[test]
fn the_stations_without_sabme() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon-ax25.toml");
    let new = || {
        let c = config::Config::default();
        let folders = Folders::new(&c.files, Some(dir.path()));
        let shared = Shared::new(StationDatabase::new(), ExtSettings::new(&c, folders));
        AppExtensions::new(Arc::new(shared.with_old_stations(Some(file.clone()))))
    };
    let ext = new();
    assert_eq!(ext.kept_old_stations(), []);
    let station = |path: &str| paxcore::OldStation {
        port: "COM3: KISS".into(),
        path: path.into(),
        since: 1_798_117_500,
    };
    ext.keep_old_stations(vec![station("DB0TST")]);
    let list = vec![station("DB0TST"), station("DB0ABC-5 DB0DIG")];
    ext.keep_old_stations(list.clone());
    ext.save(true).unwrap();
    assert_eq!(new().kept_old_stations(), list);
}

/// The state of the node goes through its file once; without a file there is none.
#[test]
fn the_state_of_the_node() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("paxon-paxnet.state");
    let new = |file: Option<std::path::PathBuf>| {
        let c = config::Config::default();
        let folders = Folders::new(&c.files, Some(dir.path()));
        let shared = Shared::new(StationDatabase::new(), ExtSettings::new(&c, folders));
        AppExtensions::new(Arc::new(shared.with_node_state(file)))
    };
    let (kept, none) = (new(Some(file.clone())), new(None));
    assert_eq!(kept.kept_node(), None);
    kept.keep_node(b"state");
    none.keep_node(b"state");
    assert_eq!(none.kept_node(), None);
    assert_eq!(kept.kept_node().as_deref(), Some(&b"state"[..]));
    assert!(!file.exists() && kept.kept_node().is_none());
}
