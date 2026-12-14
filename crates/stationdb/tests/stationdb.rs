use std::io::{Cursor, Write};
use std::path::Path;

use stationdb::legacy;
use stationdb::*;

/// Stream name and raw bytes.
type Streams<'a> = &'a [(&'a str, &'a [u8])];

/// A legacy compound file: raw streams per station storage.
fn delphi_file(stations: &[(&str, Streams)]) -> Vec<u8> {
    let mut cf = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
    for (call, streams) in stations {
        let dir = Path::new("/").join(call);
        cf.create_storage(&dir).unwrap();
        for (name, data) in *streams {
            cf.create_stream(dir.join(name)).unwrap().write_all(data).unwrap();
        }
    }
    cf.flush().unwrap();
    cf.into_inner().into_inner()
}

fn sample_file() -> Vec<u8> {
    delphi_file(&[
        (
            "DB0XYZ",
            &[
                ("N", b"Mailbox M\xfcnchen"),
                ("T", &[3, 2]),
                ("C", b"Zeile 1\r\nZeile 2"),
                ("PUBDL1ABC", b"geheim"),
                ("PSMDL1ABC", b"sysop\xe4"),
                ("PUDDL1ABC", b"x"),
                ("R", b"//name=1,//sys=0"),
                ("S01", b"3,\"C:\\Sounds\\connect 1.wav\",2"),
                ("S05", b"9,x,9"),
                ("X00", b"0,\"Hallo %N,\r\nwillkommen\""),
                ("X04", b"1,"),
                ("Q", &[1, 2, 255]),
            ],
        ),
        ("DL1ABC-7", &[("N", b"Ulf"), ("T", &[7])]),
        ("DL2XX", &[("T", &[0, 9])]),
        ("[ alle ]", &[]),
    ])
}

#[test]
fn import_delphi_layout() {
    let mut calls_seen = Vec::new();
    let (entries, report) = legacy::import(Cursor::new(sample_file()), &mut |done, total| {
        calls_seen.push((done, total))
    })
    .unwrap();
    assert_eq!(calls_seen, vec![(1, 3), (2, 3), (3, 3)]);
    assert!(report.damaged.is_empty());
    let db = StationDatabase::from_entries(entries);
    assert_eq!(db.len(), 3);

    let e = db.get("db0xyz").unwrap();
    assert_eq!(e.name, "Mailbox München");
    assert_eq!(e.station_type, StationType::Box);
    assert_eq!(e.incoming_connect, IncomingConnect::Ignore);
    assert_eq!(e.notes, "Zeile 1\r\nZeile 2");
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Baycom), "geheim");
    assert_eq!(e.password("dl1abc", PasswordKind::Sysop, PasswordMethod::Md5), "sysopä");
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Diebox), "x");
    assert_eq!(e.password("DL1ABC", PasswordKind::Sysop, PasswordMethod::Baycom), "");
    assert_eq!(e.remote_command("//NAME"), Some(true));
    assert_eq!(e.remote_command("//sys"), Some(false));
    assert_eq!(e.remote_command("//del"), None);
    assert_eq!(
        e.sound(1),
        Some(&SoundSetting {
            signal: 3,
            wav_file: "C:\\Sounds\\connect 1.wav".into(),
            announcement: 2
        })
    );
    // Out of range: kept raw, read as undefined
    assert_eq!(e.sound(5), None);
    assert_eq!(e.extra.get("S05").map(Vec::as_slice), Some(&b"9,x,9"[..]));
    assert_eq!(
        e.text(0),
        TextSetting { default_before: false, text: "Hallo %N,\r\nwillkommen".into() }
    );
    assert_eq!(e.text(4), TextSetting { default_before: true, text: String::new() });
    assert_eq!(e.text(7), TextSetting::default());
    assert_eq!(e.extra.get("Q").map(Vec::as_slice), Some(&[1u8, 2, 255][..]));

    // Bound values of older versions count as automatic, a damaged byte as default
    let e = db.get("DL1ABC-7").unwrap();
    assert_eq!(
        (e.name.as_str(), e.station_type, e.incoming_connect),
        ("Ulf", StationType::Unknown, IncomingConnect::Default)
    );
    let e = db.get("DL2XX").unwrap();
    assert_eq!(
        (e.station_type, e.incoming_connect),
        (StationType::Unknown, IncomingConnect::Default)
    );
}

#[test]
fn export_and_reimport_is_lossless() {
    let (entries, _) = legacy::import(Cursor::new(sample_file()), &mut |_, _| {}).unwrap();
    let mut out = Cursor::new(Vec::new());
    let report = legacy::export(&entries, &mut out).unwrap();
    assert_eq!(report, legacy::ExportReport::default());
    let (again, _) = legacy::import(Cursor::new(out.into_inner()), &mut |_, _| {}).unwrap();
    assert_eq!(
        StationDatabase::from_entries(entries).to_json(),
        StationDatabase::from_entries(again).to_json()
    );
}

#[test]
fn export_file_replaces_the_file_and_reads_back() {
    let (entries, _) = legacy::import(Cursor::new(sample_file()), &mut |_, _| {}).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("export.pxd");
    std::fs::write(&path, b"an earlier export").unwrap();
    legacy::export_file(&entries, &path).unwrap();
    let (again, _) = legacy::import_file(&path, &mut |_, _| {}).unwrap();
    assert_eq!(again.len(), entries.len());
    // nothing left beside it
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn export_writes_delphi_streams() {
    let mut e = Entry::new("db0abc-1");
    e.name = "Box".into();
    e.station_type = StationType::Cluster;
    e.set_password(PasswordKey::new("DL1ABC", PasswordKind::Sysop, PasswordMethod::Md5), "pw");
    e.set_remote_command("//name", true);
    e.set_text(2, TextSetting { default_before: true, text: "a b".into() });
    e.notes = "\u{4E2D}".into();
    let mut out = Cursor::new(Vec::new());
    let report = legacy::export(&[e], &mut out).unwrap();
    assert_eq!(report.lossy, vec!["DB0ABC-1".to_string()]);

    let mut cf = cfb::CompoundFile::open(Cursor::new(out.into_inner())).unwrap();
    let mut read = |p: &str| {
        let mut v = Vec::new();
        std::io::Read::read_to_end(&mut cf.open_stream(p).unwrap(), &mut v).unwrap();
        v
    };
    assert_eq!(read("/DB0ABC-1/N"), b"Box");
    assert_eq!(read("/DB0ABC-1/T"), [6, 0]);
    assert_eq!(read("/DB0ABC-1/PSMDL1ABC"), b"pw");
    assert_eq!(read("/DB0ABC-1/R"), b"//name=1");
    assert_eq!(read("/DB0ABC-1/X02"), b"1,\"a b\"");
    assert_eq!(read("/DB0ABC-1/C"), b"?");
}

#[test]
fn native_round_trip() {
    let (entries, _) = legacy::import(Cursor::new(sample_file()), &mut |_, _| {}).unwrap();
    let db = StationDatabase::from_entries(entries);
    let json = db.to_json();
    let again = StationDatabase::from_json(&json).unwrap();
    assert_eq!(again.to_json(), json);
    for call in db.calls() {
        assert_eq!(db.get(&call), again.get(&call));
    }
    assert!(
        StationDatabase::from_json("{\"format\":\"x\",\"version\":1,\"stations\":[]}").is_err()
    );
    assert!(
        StationDatabase::from_json(
            "{\"format\":\"paxon-stations\",\"version\":99,\"stations\":[]}"
        )
        .is_err()
    );
}

#[test]
fn open_or_import_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::New);
    assert!(db.is_empty());

    let legacy_path = dir.path().join(LEGACY_FILE);
    let original = sample_file();
    std::fs::write(&legacy_path, &original).unwrap();
    let (mut db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert!(matches!(outcome, OpenOutcome::Imported(_)));
    assert_eq!(db.len(), 3);
    assert_eq!(std::fs::read(&legacy_path).unwrap(), original);

    db.get_mut("DL2XX").unwrap().name = "Neu".into();
    assert!(db.is_dirty());
    db.save().unwrap();
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    assert_eq!(db.name("DL2XX"), "Neu");

    // A damaged native file is set aside unchanged
    std::fs::write(dir.path().join(NATIVE_FILE), b"{kaputt").unwrap();
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert!(db.is_empty());
    match outcome {
        OpenOutcome::Damaged { file, backup, .. } => {
            assert_eq!(file, dir.path().join(NATIVE_FILE));
            assert_eq!(std::fs::read(backup).unwrap(), b"{kaputt")
        }
        o => panic!("{o:?}"),
    }
    // the new, empty database is written at once: the next start reads it
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    assert!(db.is_empty());
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_newer_file_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join(NATIVE_FILE);
    // stations of a shape this version does not know
    let text = "{\"format\":\"paxon-stations\",\"version\":99,\"stations\":{\"DL2XX\":{}}}";
    std::fs::write(&native, text).unwrap();
    let e = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap_err();
    assert_eq!(LoadError::newer_version(&e), Some(99));
    assert!(e.to_string().contains("99"), "{e}");
    assert_eq!(std::fs::read_to_string(&native).unwrap(), text);
    assert_eq!(file_names(dir.path()), [NATIVE_FILE]);
    // other errors are none of a newer version
    let e = StationDatabase::from_json("{kaputt").unwrap_err();
    assert_eq!(LoadError::newer_version(&e), None);
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn one_bad_station_does_not_discard_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join(NATIVE_FILE);
    let text = "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[\
        {\"call\":\"DL2XX\",\"name\":\"Max\"},\
        {\"call\":\"DB0SAT\",\"type\":\"satellite\"},\
        7,\
        {\"call\":\"DB0AB\"}]}";
    std::fs::write(&native, text).unwrap();
    let (mut db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    assert_eq!(db.calls(), ["DB0AB", "DL2XX"]);
    let skipped = db.skipped_stations();
    assert_eq!(skipped.len(), 2);
    assert_eq!((skipped[0].index, skipped[0].call.as_str()), (1, "DB0SAT"));
    assert!(skipped[0].error.contains("satellite"), "{}", skipped[0].error);
    assert_eq!((skipped[1].index, skipped[1].call.as_str()), (2, ""));
    // nothing is written while nothing changes
    assert!(!db.is_dirty());
    db.save().unwrap();
    assert_eq!(file_names(dir.path()), [NATIVE_FILE]);
    // the first save keeps the file with the unread stations
    db.add("DK0WCY").unwrap();
    db.save().unwrap();
    let backup = format!("{NATIVE_FILE}.bak");
    assert_eq!(file_names(dir.path()), [NATIVE_FILE, backup.as_str()]);
    assert_eq!(std::fs::read_to_string(dir.path().join(&backup)).unwrap(), text);
    // once only
    db.add("DK0XYZ").unwrap();
    db.save().unwrap();
    assert_eq!(file_names(dir.path()), [NATIVE_FILE, backup.as_str()]);
    let (db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(db.len(), 4);
    assert!(db.skipped_stations().is_empty());
}

#[test]
fn only_a_change_makes_the_database_dirty() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    db.add("DL2XX").unwrap().name = "Max".into();
    db.save().unwrap();
    assert!(!db.is_dirty());
    assert_eq!(db.update("dl2xx", |e| e.name = "Max".into()), Some(()));
    assert_eq!(db.update("DL2XX", |e| e.name.len()), Some(3));
    assert!(!db.is_dirty());
    assert_eq!(db.update("DB0AB", |e| e.name = "x".into()), None);
    assert!(!db.is_dirty());
    // //name with the name already stored, and one that is refused
    assert_eq!(db.remote_name("DL2XX", "Max"), NameReply::Hello("Max".into()));
    assert_eq!(db.remote_name("DL2XX-3", "Moritz"), NameReply::Error);
    assert!(!db.is_dirty());
    assert_eq!(db.update("DL2XX", |e| e.name = "Moritz".into()), Some(()));
    assert!(db.is_dirty());
    assert_eq!(db.name("DL2XX"), "Moritz");
}

#[test]
fn a_failed_save_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    // a folder in place of the file: the new contents cannot be renamed over it
    let target = dir.path().join(NATIVE_FILE);
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("x"), b"x").unwrap();
    let mut db = db_with(&["DL2XX"]);
    assert!(db.save_as(&target).is_err());
    assert!(db.is_dirty());
    assert_eq!(file_names(dir.path()), [NATIVE_FILE]);
}

/// A save in two steps for a database behind a lock: the contents are taken with the lock
/// held, written without it, and the database counts as saved only if the write worked and
/// nothing changed meanwhile.
#[test]
fn snapshot_saves_outside_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join(NATIVE_FILE);
    let (mut db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    // nothing changed: nothing to write
    assert!(db.snapshot().is_none());
    assert!(StationDatabase::new().snapshot().is_none());
    db.add("DL2XX").unwrap().name = "Max".into();
    let snap = db.snapshot().unwrap();
    // still dirty until the write is confirmed
    assert!(db.is_dirty());
    snap.write().unwrap();
    assert_eq!(std::fs::read_to_string(&native).unwrap(), db.to_json());
    assert_eq!(file_names(dir.path()), [NATIVE_FILE]);
    db.saved(&snap);
    assert!(!db.is_dirty() && db.snapshot().is_none());

    // changed between snapshot and confirmation: the change is still to be saved
    db.update("DL2XX", |e| e.name = "Moritz".into());
    let snap = db.snapshot().unwrap();
    db.update("DL2XX", |e| e.name = "Fritz".into());
    snap.write().unwrap();
    db.saved(&snap);
    assert!(db.is_dirty());
    assert!(std::fs::read_to_string(&native).unwrap().contains("Moritz"));
    let snap = db.snapshot().unwrap();
    snap.write().unwrap();
    db.saved(&snap);
    assert!(!db.is_dirty());
    assert_eq!(StationDatabase::load(&native).unwrap().name("DL2XX"), "Fritz");

    // a failed write: no temporary file, the database stays dirty
    let other = tempfile::tempdir().unwrap();
    let target = other.path().join(NATIVE_FILE);
    let mut db = db_with(&["DL2XX"]);
    db.save_as(&target).unwrap();
    db.add("DB0AB").unwrap();
    let snap = db.snapshot().unwrap();
    std::fs::remove_file(&target).unwrap();
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("x"), b"x").unwrap();
    assert!(snap.write().is_err());
    assert!(db.is_dirty());
    assert_eq!(file_names(other.path()), [NATIVE_FILE]);
}

/// The file with stations that were not read is copied before a snapshot replaces it, once.
#[test]
fn snapshot_keeps_the_file_with_unread_stations() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join(NATIVE_FILE);
    let text = "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[\
        {\"call\":\"DL2XX\"},{\"call\":\"DB0SAT\",\"type\":\"satellite\"}]}";
    std::fs::write(&native, text).unwrap();
    let (mut db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    db.add("DK0WCY").unwrap();
    let snap = db.snapshot().unwrap();
    snap.write().unwrap();
    db.saved(&snap);
    let backup = format!("{NATIVE_FILE}.bak");
    assert_eq!(file_names(dir.path()), [NATIVE_FILE, backup.as_str()]);
    assert_eq!(std::fs::read_to_string(dir.path().join(&backup)).unwrap(), text);
    db.add("DK0XYZ").unwrap();
    let snap = db.snapshot().unwrap();
    snap.write().unwrap();
    db.saved(&snap);
    assert_eq!(file_names(dir.path()), [NATIVE_FILE, backup.as_str()]);
}

#[cfg(unix)]
#[test]
fn files_with_passwords_are_private() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Database");
    let (mut db, _) = StationDatabase::open_or_import(&folder, &mut |_, _| {}).unwrap();
    assert_eq!(mode(&folder) & 0o077, 0);
    db.add("DL2XX").unwrap();
    db.save().unwrap();
    let native = folder.join(NATIVE_FILE);
    assert_eq!(mode(&native), 0o600);
    // a file of an earlier version is readable for others: closed when it is opened
    std::fs::set_permissions(&native, std::fs::Permissions::from_mode(0o644)).unwrap();
    let (mut db, _) = StationDatabase::open_or_import(&folder, &mut |_, _| {}).unwrap();
    assert_eq!(mode(&native), 0o600);
    std::fs::set_permissions(&native, std::fs::Permissions::from_mode(0o644)).unwrap();
    db.check().unwrap();
    assert_eq!(mode(&native), 0o600);
    let export = dir.path().join(LEGACY_FILE);
    db.export_legacy(&export).unwrap();
    assert_eq!(mode(&export), 0o600);
}

#[test]
fn a_damaged_delphi_file_is_set_aside() {
    for garbage in [&b"kaputt"[..], &[0u8; 2048][..]] {
        let dir = tempfile::tempdir().unwrap();
        let legacy_path = dir.path().join(LEGACY_FILE);
        std::fs::write(&legacy_path, garbage).unwrap();
        let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
        assert!(db.is_empty());
        match outcome {
            OpenOutcome::Damaged { file, backup, .. } => {
                assert_eq!(file, legacy_path);
                assert!(!legacy_path.exists());
                assert_eq!(std::fs::read(backup).unwrap(), garbage);
            }
            o => panic!("{o:?}"),
        }
        let (_, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
        assert_eq!(outcome, OpenOutcome::Loaded);
    }
}

#[test]
fn check_writes_the_file_anew() {
    let dir = tempfile::tempdir().unwrap();
    // without a file there is nothing to check
    let (mut db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    db.check().unwrap();
    assert!(!dir.path().join(NATIVE_FILE).exists());
    // written by hand (not sorted, not pretty), with a temporary file of a save cut short
    let native = dir.path().join(NATIVE_FILE);
    std::fs::write(&native, "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[{\"call\":\"DL2XX\"},{\"call\":\"DB0AB\"}]}").unwrap();
    let tmp = dir.path().join(format!("{NATIVE_FILE}.tmp"));
    std::fs::write(&tmp, "{halb").unwrap();
    let (mut db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    db.check().unwrap();
    assert!(!tmp.exists());
    assert!(!db.is_dirty());
    let text = std::fs::read_to_string(&native).unwrap();
    assert_eq!(text, db.to_json());
    assert!(text.find("DB0AB").unwrap() < text.find("DL2XX").unwrap());
}

#[test]
fn check_copies_station_by_station() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, _) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert!(!db.has_file());
    let mut steps = Vec::new();
    db.check_with(&mut |done, total| steps.push((done, total))).unwrap();
    assert!(steps.is_empty());
    for c in ["DL2XX", "DB0AB", "DK0WCY"] {
        db.add(c).unwrap();
    }
    db.save().unwrap();
    assert!(db.has_file());
    db.check_with(&mut |done, total| steps.push((done, total))).unwrap();
    assert_eq!(steps, [(1, 3), (2, 3), (3, 3)]);
    let text = std::fs::read_to_string(dir.path().join(NATIVE_FILE)).unwrap();
    assert_eq!(text, db.to_json());
    assert_eq!(
        StationDatabase::new().to_json(),
        "{\n  \"format\": \"paxon-stations\",\n  \"version\": 1,\n  \"stations\": []\n}\n"
    );
}

fn db_with(calls: &[&str]) -> StationDatabase {
    let mut db = StationDatabase::new();
    for c in calls {
        db.add(c).unwrap();
    }
    db
}

#[test]
fn sort_search_filter() {
    let mut db = db_with(&["DL1ABC-10", "DL1ABC-2", "DL1ABC", "DB0FFM", "DL1ABC-0", "dl1xyz"]);
    assert_eq!(db.calls(), ["DB0FFM", "DL1ABC", "DL1ABC-0", "DL1ABC-2", "DL1ABC-10", "DL1XYZ"]);
    let calls = db.calls();
    assert_eq!(find_prefix(&calls, "dl1", 0, false), Some(1));
    assert_eq!(find_prefix(&calls, "DL1X", 0, false), Some(5));
    assert_eq!(find_prefix(&calls, "DB", 2, false), None);
    assert_eq!(find_prefix(&calls, "DB", 2, true), Some(0));
    assert_eq!(find_prefix(&calls, "Q", 0, true), None);

    db.get_mut("DB0FFM").unwrap().name = "Frankfurt".into();
    db.get_mut("DL1XYZ").unwrap().notes = "trifft man in frankfurt".into();
    let hits: Vec<&str> = db.filter("FRANK").iter().map(|e| e.call.as_str()).collect();
    assert_eq!(hits, ["DB0FFM", "DL1XYZ"]);
    assert_eq!(db.filter("abc-1").len(), 1);
    assert_eq!(db.filter("").len(), 6);
}

#[test]
fn add_delete_rename() {
    let mut db = db_with(&["DL1ABC"]);
    assert_eq!(db.add("dl1abc").err(), Some(AddError::Exists));
    assert_eq!(db.add("  ").err(), Some(AddError::Invalid));
    assert!(db.rename("DL1ABC", "DL1ABD"));
    assert!(!db.rename("DL1ABC", "DL1ABE"));
    db.add("DL1ABE").unwrap();
    assert!(!db.rename("DL1ABD", "DL1ABE"));
    assert_eq!(db.get("dl1abd").unwrap().call, "DL1ABD");
    assert!(db.delete("DL1ABD"));
    assert!(!db.delete("DL1ABD"));
}

#[test]
fn lookup_with_ssid() {
    let db = db_with(&["DL1ABC", "DL1ABC-0", "DL1ABC-3", "DB0XYZ"]);
    let r = |c: &str, t: bool| db.resolve(c, t);
    assert_eq!(r("DL1ABC", false).as_deref(), Some("DL1ABC-0"));
    assert_eq!(r("DL1ABC-3", false).as_deref(), Some("DL1ABC-3"));
    assert_eq!(r("DL1ABC-5", false), None);
    assert_eq!(r("DL1ABC-5", true).as_deref(), Some("DL1ABC"));
    assert_eq!(r("db0xyz", false).as_deref(), Some("DB0XYZ"));
    assert_eq!(r("DB0XYZ-0", false), None);
    assert_eq!(r("DB0XYZ-0", true).as_deref(), Some("DB0XYZ"));
}

#[test]
fn connection_queries() {
    let mut db = db_with(&["DB0XYZ", "DL1ABC-5"]);
    {
        let e = db.get_mut("DB0XYZ").unwrap();
        e.name = "Box".into();
        e.station_type = StationType::Box;
        e.incoming_connect = IncomingConnect::Busy;
        e.set_password(PasswordKey::new("DL9ZZZ", PasswordKind::User, PasswordMethod::Md5), "pw");
        e.set_text(0, TextSetting { default_before: false, text: "Hi".into() });
        e.set_sound(4, SoundSetting { signal: 1, wav_file: String::new(), announcement: 0 });
    }
    assert_eq!(db.hint("DB0XYZ-4"), Some(("DB0XYZ", "Box")));
    assert_eq!(db.name("DB0XYZ-4"), "Box");
    assert_eq!(db.name("DL7QQQ"), "");
    assert_eq!(db.station_type("DB0XYZ"), Some(StationType::Box));
    assert_eq!(db.station_type("DB0XYZ-0"), Some(StationType::Box));
    assert_eq!(db.station_type("db0xyz-$0"), Some(StationType::Box), "SSID as the old program");
    // another SSID is another station: its type comes from its connect text
    assert_eq!(db.station_type("DB0XYZ-8"), None);
    assert_eq!(db.station_type("DL1ABC-5"), None);
    assert_eq!(db.incoming_connect("DB0XYZ", IncomingConnect::Accept), IncomingConnect::Busy);
    assert_eq!(db.incoming_connect("DL1ABC-5", IncomingConnect::Ignore), IncomingConnect::Ignore);
    assert_eq!(db.password("DB0XYZ", "DL9ZZZ-2", PasswordKind::User, PasswordMethod::Md5), "pw");
    assert_eq!(db.password("DB0XYZ", "DL9ZZZ", PasswordKind::Sysop, PasswordMethod::Md5), "");
    assert_eq!(db.text("DB0XYZ-1", 0).unwrap().text, "Hi");
    assert_eq!(db.text("DB0XYZ", 1), Some(TextSetting::default()));
    assert_eq!(db.text("DL7QQQ", 0), None);
    assert_eq!(db.sound("DB0XYZ-1", 4).unwrap().signal, 1);
    assert_eq!(db.sound("DB0XYZ", 3), Some(SoundSetting::default()));
}

#[test]
fn remote_command_permissions() {
    let mut db = db_with(&["DL1ABC", "DL1ABC-0", "DL1ABC-2", "DL2B"]);
    db.get_mut("DL1ABC").unwrap().set_remote_command("//a", true);
    db.get_mut("DL1ABC").unwrap().set_remote_command("//b", false);
    db.get_mut("DL1ABC-0").unwrap().set_remote_command("//c", true);
    db.get_mut("DL1ABC-2").unwrap().set_remote_command("//a", false);
    db.get_mut("DL2B").unwrap().set_remote_command("//a", true);
    let allowed = |c: &str, cmd: &str, g: bool| db.remote_command_allowed(c, cmd, g);
    // SSID 0: CALL-0 first, then CALL
    assert!(allowed("DL1ABC", "//a", false));
    assert!(allowed("DL1ABC-0", "//c", false));
    assert!(!allowed("DL1ABC", "//b", true));
    // Other SSIDs: own entry, else only the denials of the entry without SSID
    assert!(!allowed("DL1ABC-2", "//a", true));
    assert!(!allowed("DL1ABC-5", "//a", false));
    assert!(allowed("DL1ABC-5", "//a", true));
    assert!(!allowed("DL1ABC-5", "//b", true));
    assert!(allowed("DL2B-1", "//x", true));
}

#[test]
fn remote_name_command() {
    let mut db = StationDatabase::new();
    assert_eq!(db.remote_name("DL1ABC", ""), NameReply::Unknown);
    assert_eq!(db.remote_name("DL1ABC", "  Ulf^\u{7}  "), NameReply::Hello("Ulf".into()));
    assert_eq!(db.calls(), ["DL1ABC"]);
    // Another SSID only fills in a missing name, and gets no entry of its own
    assert_eq!(db.remote_name("DL1ABC-3", "Peter"), NameReply::Error);
    assert_eq!(db.remote_name("DL1ABC-3", "Ulf"), NameReply::Hello("Ulf".into()));
    assert_eq!(db.remote_name("DL2XY-1", "Eva"), NameReply::Hello("Eva".into()));
    assert_eq!(db.calls(), ["DL1ABC", "DL2XY"]);
    assert_eq!(db.remote_name("DL1ABC-0", "Ulrich"), NameReply::Hello("Ulrich".into()));
    assert_eq!(db.remote_name("DL1ABC-7", ""), NameReply::Hello("Ulrich".into()));
    assert_eq!(sanitize_remote_name(&"x".repeat(40)).len(), MAX_REMOTE_NAME);
}

#[test]
fn dialog_logic() {
    assert_eq!(validate_new_call("dl1abc-1").as_deref(), Some("DL1ABC-1"));
    assert_eq!(validate_new_call(""), None);
    assert_eq!(validate_new_call("DL1 ABC"), None);
    assert_eq!(validate_new_call("DL1ÄBC"), None);
    assert!(password_dialog_ok("DL1ABC", "x"));
    assert!(!password_dialog_ok("", "x"));
    assert!(!password_dialog_ok("DL1ABC", ""));

    let mut e = Entry::new("DB0XYZ");
    e.name = "Alt".into();
    let loaded = GeneralFields::from_entry(&e, IncomingConnect::Accept);
    assert!(!loaded.own_incoming);
    assert_eq!(loaded.incoming, IncomingConnect::Accept);
    // Meanwhile //name changed the name; the dialog only changed the type
    e.name = "Neu".into();
    let mut edited = loaded.clone();
    edited.station_type = StationType::Convers;
    edited.notes = "n".repeat(MAX_NOTES_CHARS + 10);
    assert!(edited.apply(&loaded, &mut e));
    assert_eq!(e.name, "Neu");
    assert_eq!(e.station_type, StationType::Convers);
    assert_eq!(e.notes.chars().count(), MAX_NOTES_CHARS);
    assert_eq!(e.incoming_connect, IncomingConnect::Default);
    let mut edited = GeneralFields::from_entry(&e, IncomingConnect::Accept);
    let loaded = edited.clone();
    edited.own_incoming = true;
    edited.incoming = IncomingConnect::Busy;
    assert!(edited.apply(&loaded, &mut e));
    assert_eq!(e.incoming_connect, IncomingConnect::Busy);
    assert!(!edited.apply(&edited.clone(), &mut e));
}

#[test]
fn password_editing() {
    let mut e = Entry::new("DB0XYZ");
    let old = PasswordKey::new("DL1ABC", PasswordKind::User, PasswordMethod::Baycom);
    e.set_password(old.clone(), "a");
    e.set_password(PasswordKey::new("DL1ABC", PasswordKind::Sysop, PasswordMethod::Md5), "b");
    // Same slot (case-insensitive): replaced, not duplicated
    e.replace_password(
        Some(&old),
        PasswordKey::new("dl1abc", PasswordKind::User, PasswordMethod::Baycom),
        "c",
    );
    assert_eq!(e.passwords.len(), 2);
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Baycom), "c");
    // Other slot: old one removed
    let cur = PasswordKey::new("dl1abc", PasswordKind::User, PasswordMethod::Baycom);
    e.replace_password(
        Some(&cur),
        PasswordKey::new("DL1ABC", PasswordKind::User, PasswordMethod::Diebox),
        "d",
    );
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Baycom), "");
    // the order of the dialog's list (its texts are in paxon)
    let keys: Vec<PasswordKey> = e.passwords_sorted().into_iter().map(|p| p.key.clone()).collect();
    let names: Vec<String> = keys.iter().map(PasswordKey::stream_name).collect();
    assert_eq!(names, ["PSMDL1ABC", "PUDDL1ABC"]);
    assert_eq!((keys[0].kind, keys[0].method.text()), (PasswordKind::Sysop, "MD5"));
    assert!(e.delete_password(&keys[0]));
    assert_eq!(PasswordKey::from_stream_name("PUB"), None);
    assert_eq!(PasswordKey::from_stream_name("PXBDL1ABC"), None);
}

/// Entries that are one station once their callsigns are normalized (the old program's
/// `-$F` next to `-15` of Paxon NT, `-03` next to `-3`) are merged, not one of them dropped:
/// in a legacy import, in the native file, and an export writes such entries once.
#[test]
fn entries_of_one_station_are_merged() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_path = dir.path().join(LEGACY_FILE);
    std::fs::write(
        &legacy_path,
        delphi_file(&[
            ("DB0ABC-$F", &[("N", b"Alt"), ("C", b"Notiz")]),
            ("DB0ABC-15", &[("N", b"Neu")]),
            ("DB0Q-03", &[("N", b"Q")]),
            ("DB0Q-3", &[("C", b"q")]),
        ]),
    )
    .unwrap();
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert!(matches!(outcome, OpenOutcome::Imported(_)));
    assert_eq!(db.calls(), ["DB0ABC-15", "DB0Q-3"]);
    let e = db.get("DB0ABC-15").unwrap();
    assert_eq!((e.name.as_str(), e.notes.as_str()), ("Neu", "Notiz"));
    let e = db.get("DB0Q-3").unwrap();
    assert_eq!((e.name.as_str(), e.notes.as_str()), ("Q", "q"));
    // (in the order of the compound file)
    let mut merged: Vec<String> = db.merged_stations().iter().map(|m| m.to_string()).collect();
    merged.sort();
    assert_eq!(merged, ["DB0ABC-$F merged into DB0ABC-15", "DB0Q-03 merged into DB0Q-3"]);

    // the native file of an earlier version with both forms
    let native = dir.path().join(NATIVE_FILE);
    let text = "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[\
        {\"call\":\"DB0ABC-15\",\"name\":\"Neu\"},\
        {\"call\":\"DB0ABC-$F\",\"name\":\"Alt\",\"notes\":\"Notiz\"}]}";
    std::fs::write(&native, text).unwrap();
    let (mut db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    assert_eq!(db.len(), 1);
    assert_eq!(db.get("DB0ABC-15").unwrap().notes, "Notiz");
    assert_eq!(db.merged_stations().len(), 1);
    // the file as it was is kept by the first save
    db.add("DK0WCY").unwrap();
    db.save().unwrap();
    let backup = dir.path().join(format!("{NATIVE_FILE}.bak"));
    assert_eq!(std::fs::read_to_string(backup).unwrap(), text);

    // an export of two entries of one station writes the first and names the second
    let entries = [Entry::new("DB0ABC-15"), Entry { call: "DB0ABC-$F".into(), ..Entry::default() }];
    let mut out = Cursor::new(Vec::new());
    let report = legacy::export(&entries, &mut out).unwrap();
    assert_eq!(report.skipped, ["DB0ABC-$F"]);
}
