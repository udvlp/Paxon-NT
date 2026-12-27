use std::io::{Cursor, Write};
use std::path::Path;

use stationdb::legacy;
use stationdb::*;

/// Stream name and raw bytes.
type Streams<'a> = &'a [(&'a str, &'a [u8])];

/// A legacy compound file: raw streams per station storage.
fn delphi_file(stations: &[(&str, Streams)]) -> Vec<u8> {
    write_stations(cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap(), stations)
}

fn write_stations(
    mut cf: cfb::CompoundFile<Cursor<Vec<u8>>>,
    stations: &[(&str, Streams)],
) -> Vec<u8> {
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
    assert_eq!(e.incoming_connect, Some(IncomingConnect::Ignore));
    assert_eq!(e.notes, "Zeile 1\r\nZeile 2");
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Baycom), "geheim");
    assert_eq!(e.password("dl1abc", PasswordKind::Sysop, PasswordMethod::Md5), "sysopä");
    assert_eq!(e.password("DL1ABC", PasswordKind::User, PasswordMethod::Diebox), "x");
    assert_eq!(e.password("DL1ABC", PasswordKind::Sysop, PasswordMethod::Baycom), "");
    assert_eq!(e.remote_command("//NAME"), Some(true));
    assert_eq!(e.remote_command("//sys"), Some(false));
    assert_eq!(e.remote_command("//del"), None);
    assert_eq!(
        e.sound(SoundEvent::ConnectedOut),
        Some(&SoundSetting {
            signal: Signal::Wave,
            wav_file: "C:\\Sounds\\connect 1.wav".into(),
            announcement: Announcement::Voice
        })
    );
    // Out of range: kept raw, read as undefined
    assert_eq!(e.sound(SoundEvent::LinkFailure), None);
    assert_eq!(e.extra.get("S05").map(Vec::as_slice), Some(&b"9,x,9"[..]));
    assert_eq!(
        e.text(TextKind::Greeting),
        TextSetting { default_before: false, text: "Hallo %N,\r\nwillkommen".into() }
    );
    assert_eq!(e.text(TextKind::Key1), TextSetting { default_before: true, text: String::new() });
    assert_eq!(e.text(TextKind::Key4), TextSetting::default());
    assert_eq!(e.extra.get("Q").map(Vec::as_slice), Some(&[1u8, 2, 255][..]));

    // Bound values of older versions count as automatic, a damaged byte as default
    let e = db.get("DL1ABC-7").unwrap();
    assert_eq!(
        (e.name.as_str(), e.station_type, e.incoming_connect),
        ("Ulf", StationType::Unknown, None)
    );
    let e = db.get("DL2XX").unwrap();
    assert_eq!((e.station_type, e.incoming_connect), (StationType::Unknown, None));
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
    e.set_text(TextKind::Info, TextSetting { default_before: true, text: "a b".into() });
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

/// The stations of [`delphi_v3_file`].
const V3_CALLS: [&str; 4] = ["DB0XYZ", "DL1ABC-7", "DL2XX", "DK0WCY"];

/// A legacy file as the Delphi program wrote it: version 3, sectors of 512 bytes. Its streams
/// lie in the mini stream (some over several mini sectors), the notes of DB0XYZ, written last,
/// in a chain of regular sectors at the end of the file.
fn delphi_v3_file() -> Vec<u8> {
    let notes: Vec<u8> = (0..500).flat_map(|i| format!("Zeile {i}\r\n").into_bytes()).collect();
    assert!(notes.len() > 4096);
    let text = [b'x'; 300];
    let cf =
        cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new())).unwrap();
    write_stations(
        cf,
        &[
            ("DL1ABC-7", &[("N", b"Ulf"), ("T", &[7])]),
            ("DL2XX", &[("T", &[0, 9]), ("C", &[b'y'; 700])]),
            ("DK0WCY", &[("N", b"Bake"), ("S01", b"3,x.wav,2")]),
            ("[ alle ]", &[]),
            (
                "DB0XYZ",
                &[("N", b"Mailbox"), ("R", b"//name=1,//sys=0"), ("X00", &text), ("C", &notes)],
            ),
        ],
    )
}

// The structures of a version 3 compound file, found in a file not yet damaged.
const SECTOR: usize = 512;
const END_OF_CHAIN: u32 = 0xffff_fffe;
const DIR_ENTRY: usize = 128;

fn u32_at(f: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(f[at..at + 4].try_into().unwrap())
}

fn put_u32(f: &mut [u8], at: usize, value: u32) {
    if let Some(bytes) = f.get_mut(at..at + 4) {
        bytes.copy_from_slice(&value.to_le_bytes());
    }
}

fn sector_at(id: u32) -> usize {
    (id as usize + 1) * SECTOR
}

fn sector_count(f: &[u8]) -> usize {
    f.len() / SECTOR - 1
}

/// Byte offsets of the FAT entries (the FAT sectors listed in the header).
fn fat_entries(f: &[u8]) -> Vec<usize> {
    let count = u32_at(f, 0x2c) as usize;
    (0..count.min(109))
        .flat_map(|k| {
            let start = sector_at(u32_at(f, 0x4c + 4 * k));
            (0..SECTOR / 4).map(move |i| start + 4 * i)
        })
        .collect()
}

fn chain(f: &[u8], start: u32) -> Vec<u32> {
    let fat = fat_entries(f);
    let mut ids = Vec::new();
    let mut id = start;
    while id != END_OF_CHAIN {
        ids.push(id);
        id = u32_at(f, fat[id as usize]);
    }
    ids
}

/// Byte offsets of the entries of the MiniFAT.
fn minifat_entries(f: &[u8]) -> Vec<usize> {
    chain(f, u32_at(f, 0x3c))
        .into_iter()
        .flat_map(|s| (0..SECTOR / 4).map(move |i| sector_at(s) + 4 * i))
        .collect()
}

/// Byte offsets of the directory entries.
fn dir_entries(f: &[u8]) -> Vec<usize> {
    chain(f, u32_at(f, 0x30))
        .into_iter()
        .flat_map(|s| (0..SECTOR / DIR_ENTRY).map(move |i| sector_at(s) + DIR_ENTRY * i))
        .collect()
}

/// What the import of a damaged file gave: the callsigns read and the number of stations
/// reported damaged, or the kind of the error.
type Imported = Result<(Vec<String>, usize), std::io::ErrorKind>;

/// Imports each file in a worker thread. A case that panics, or takes longer than a few
/// seconds (a chain running in circles), fails the test with its name.
fn import_guarded(cases: impl IntoIterator<Item = (String, Vec<u8>)>) -> Vec<(String, Imported)> {
    use std::sync::mpsc;
    let (to_worker, files) = mpsc::channel::<Vec<u8>>();
    let (results, from_worker) = mpsc::channel();
    std::thread::spawn(move || {
        for data in files {
            let imported = std::panic::catch_unwind(move || {
                legacy::import(Cursor::new(data), &mut |_, _| {})
                    .map(|(entries, report)| {
                        (entries.into_iter().map(|e| e.call).collect(), report.damaged.len())
                    })
                    .map_err(|e| e.kind())
            });
            if results.send(imported.ok()).is_err() {
                break;
            }
        }
    });
    let mut outcomes = Vec::new();
    for (name, data) in cases {
        to_worker.send(data).unwrap();
        match from_worker.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Some(imported)) => outcomes.push((name, imported)),
            Ok(None) => panic!("{name}: the import panics"),
            Err(_) => panic!("{name}: the import does not end"),
        }
    }
    outcomes
}

/// The number of stations read and of those reported damaged.
fn summary(imported: &Imported) -> Result<(usize, usize), std::io::ErrorKind> {
    imported.as_ref().map(|(calls, damaged)| (calls.len(), *damaged)).map_err(|kind| *kind)
}

/// The outcome of the case `name`.
fn outcome(
    outcomes: &[(String, Imported)],
    name: &str,
) -> Result<(usize, usize), std::io::ErrorKind> {
    summary(&outcomes.iter().find(|(n, _)| n == name).unwrap().1)
}

/// Start sector (or mini sector) and length of the first stream whose length `len` accepts.
fn stream(f: &[u8], len: impl Fn(usize) -> bool) -> (u32, usize) {
    dir_entries(f)
        .into_iter()
        .map(|at| (u32_at(f, at + 0x74), u32_at(f, at + 0x78) as usize))
        .find(|&(_, l)| len(l))
        .unwrap()
}

/// A failed import is one of a damaged file: the program sets the file aside.
fn assert_damaged_error(name: &str, imported: &Imported) {
    if let Err(kind) = imported {
        assert!(
            matches!(kind, std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof),
            "{name}: {kind:?}"
        );
    }
}

/// An import either fails as one of a damaged file or reads stations of the file.
fn assert_error_or_part(name: &str, imported: &Imported) {
    assert_damaged_error(name, imported);
    if let Ok((calls, _)) = imported {
        assert!(calls.iter().all(|c| V3_CALLS.contains(&c.as_str())), "{name}: {calls:?}");
    }
}

#[test]
fn a_truncated_delphi_file_gives_an_error_or_part_of_its_stations() {
    let file = delphi_v3_file();
    let (entries, report) = legacy::import(Cursor::new(file.clone()), &mut |_, _| {}).unwrap();
    assert_eq!(entries.len(), V3_CALLS.len());
    assert!(report.damaged.is_empty());
    let cuts = (0..file.len()).map(|len| (format!("cut at {len}"), file[..len].to_vec()));
    let outcomes = import_guarded(cuts);
    for (name, imported) in &outcomes {
        assert_error_or_part(name, imported);
    }
    // cut in the header or in the first directory sector: an error
    let first_dir = sector_at(u32_at(&file, 0x30));
    for len in [0, 8, SECTOR - 1, SECTOR, first_dir + 1, first_dir + SECTOR - 1] {
        assert!(outcomes[len].1.is_err(), "cut at {len}: {:?}", outcomes[len].1);
    }
    // cut anywhere in the notes of DB0XYZ (the last sectors, one after the other): all
    // stations, that one damaged; cut behind them, in the rest of the last sector: nothing lost
    let (start, len) = stream(&file, |len| len > 4096);
    let notes = sector_at(start);
    assert_eq!(notes + len, file.len() - SECTOR + len % SECTOR);
    for (name, imported) in &outcomes[notes..notes + len] {
        assert_eq!(summary(imported), Ok((V3_CALLS.len(), 1)), "{name}");
    }
    for (name, imported) in &outcomes[notes + len..] {
        assert_eq!(summary(imported), Ok((V3_CALLS.len(), 0)), "{name}");
    }
}

/// The program sets a truncated file aside or imports what it can read, and never fails to
/// open the database because of it.
#[test]
fn a_truncated_delphi_file_is_set_aside_or_imported_in_part() {
    let file = delphi_v3_file();
    let mut cuts: Vec<usize> = (0..file.len()).step_by(SECTOR / 2).collect();
    cuts.extend([1, 7, SECTOR - 1, SECTOR + 1, file.len() - 1]);
    let (mut damaged, mut imported) = (0, 0);
    for len in cuts {
        let dir = tempfile::tempdir().unwrap();
        let legacy_path = dir.path().join(LEGACY_FILE);
        let cut = &file[..len];
        std::fs::write(&legacy_path, cut).unwrap();
        let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {})
            .unwrap_or_else(|e| panic!("cut at {len}: {e}"));
        match outcome {
            OpenOutcome::Damaged { file, backup, .. } => {
                damaged += 1;
                assert!(db.is_empty());
                assert_eq!(file, legacy_path);
                assert!(!legacy_path.exists());
                assert_eq!(std::fs::read(backup).unwrap(), cut);
            }
            OpenOutcome::Imported(_) => {
                imported += 1;
                assert!(db.calls().iter().all(|c| V3_CALLS.contains(&c.as_str())), "cut at {len}");
                assert_eq!(std::fs::read(&legacy_path).unwrap(), cut);
            }
            o => panic!("cut at {len}: {o:?}"),
        }
        let (_, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
        assert_eq!(outcome, OpenOutcome::Loaded, "cut at {len}");
    }
    assert!(damaged > 0 && imported > 0, "{damaged} {imported}");
}

/// Every FAT entry of a chain (its end included) pointed at every sector: chains that run back
/// to their start, into themselves or into another chain.
#[test]
fn fat_chains_in_circles_are_refused_or_cut() {
    let file = delphi_v3_file();
    let fat = fat_entries(&file);
    let sectors = sector_count(&file) as u32;
    let mut cases = Vec::new();
    for (from, &at) in fat.iter().enumerate().take(sectors as usize) {
        let next = u32_at(&file, at);
        if next != END_OF_CHAIN && next >= sectors {
            continue;
        }
        for to in 0..sectors {
            let mut data = file.clone();
            put_u32(&mut data, at, to);
            cases.push((format!("FAT {from} -> {to}"), data));
        }
    }
    assert!(cases.len() > 200, "{}", cases.len());
    let outcomes = import_guarded(cases);
    for (name, imported) in &outcomes {
        assert_error_or_part(name, imported);
    }
    // cfb takes a sector that two FAT entries point to from the first of them only and ends
    // the chain of the second there; a chain back to its start is an error of that stream
    let notes = chain(&file, stream(&file, |len| len > 4096).0);
    let mini_stream = chain(&file, u32_at(&file, dir_entries(&file)[0] + 0x74));
    let dir = chain(&file, u32_at(&file, 0x30));
    let (first, middle, last) = (notes[0], notes[4], notes[notes.len() - 1]);
    let all = V3_CALLS.len();
    for (from, to, expected) in [
        // the end of the notes back to their start: the notes are lost
        (last, first, Ok((all, 1))),
        // the end of the notes to itself or into their middle: ended again, nothing lost
        (last, last, Ok((all, 0))),
        (last, middle, Ok((all, 0))),
        // the middle to itself, back or into another chain: the notes end there, cut short
        (middle, middle, Ok((all, 1))),
        (middle, first, Ok((all, 1))),
        (middle, mini_stream[0], Ok((all, 1))),
        (middle, dir[0], Ok((all, 1))),
        // the mini stream back to its start: every station has a stream in it
        (mini_stream[mini_stream.len() - 1], mini_stream[0], Ok((all, all))),
        // the directory back to its start: the file is damaged
        (dir[dir.len() - 1], dir[0], Err(std::io::ErrorKind::InvalidData)),
        (dir[0], dir[0], Err(std::io::ErrorKind::InvalidData)),
    ] {
        let name = format!("FAT {from} -> {to}");
        assert_eq!(outcome(&outcomes, &name), expected, "{name}");
    }
}

#[test]
fn minifat_chains_in_circles_are_refused_or_cut() {
    let file = delphi_v3_file();
    let minifat = minifat_entries(&file);
    let used = minifat.iter().filter(|&&at| u32_at(&file, at) != 0xffff_ffff).count() as u32;
    let mut cases = Vec::new();
    for (from, &at) in minifat.iter().enumerate().take(used as usize) {
        // one more than the used mini sectors: a free one
        for to in 0..=used {
            let mut data = file.clone();
            put_u32(&mut data, at, to);
            cases.push((format!("MiniFAT {from} -> {to}"), data));
        }
    }
    assert!(cases.len() > 200, "{}", cases.len());
    let outcomes = import_guarded(cases);
    for (name, imported) in &outcomes {
        assert_error_or_part(name, imported);
    }
    // as in the FAT (the text X00 of DB0XYZ: five mini sectors one after the other)
    let (start, len) = stream(&file, |len| len == 300);
    let last = start + len.div_ceil(64) as u32 - 1;
    let all = V3_CALLS.len();
    for (from, to, expected) in [
        (last, start, (all, 1)),
        (last, last, (all, 0)),
        (last, start + 1, (all, 0)),
        (start + 1, start + 1, (all, 1)),
        (start + 2, start, (all, 1)),
    ] {
        let name = format!("MiniFAT {from} -> {to}");
        assert_eq!(outcome(&outcomes, &name), Ok(expected), "{name}");
    }
}

/// Every sibling and child of every directory entry pointed at every entry: trees with loops,
/// entries reached twice, streams in the place of storages.
#[test]
fn directory_trees_in_circles_are_refused_or_read() {
    let file = delphi_v3_file();
    let entries = dir_entries(&file);
    let mut cases = Vec::new();
    for (id, &at) in entries.iter().enumerate() {
        for (field, offset) in [("left", 0x44), ("right", 0x48), ("child", 0x4c)] {
            for to in 0..entries.len() as u32 {
                let mut data = file.clone();
                put_u32(&mut data, at + offset, to);
                cases.push((format!("entry {id} {field} -> {to}"), data));
            }
        }
    }
    let outcomes = import_guarded(cases);
    for (name, imported) in &outcomes {
        assert_error_or_part(name, imported);
    }
    // an entry its own sibling or child, or the root reached again: a loop, the file is damaged
    // (the child of a stream is not read)
    for (id, &at) in entries.iter().enumerate() {
        let stream = file[at + 0x42] == 2;
        for field in ["left", "right", "child"].into_iter().filter(|&f| !stream || f != "child") {
            for to in [id, 0] {
                let name = format!("entry {id} {field} -> {to}");
                assert_eq!(
                    outcome(&outcomes, &name),
                    Err(std::io::ErrorKind::InvalidData),
                    "{name}"
                );
            }
        }
    }
}

/// A root without elements in a file with stations in its sectors: the directory is damaged,
/// the file is not an empty database. One written without stations is.
#[test]
fn a_root_without_stations_in_a_full_file_is_damaged() {
    let mut file = delphi_v3_file();
    let root = dir_entries(&file)[0];
    put_u32(&mut file, root + 0x4c, 0xffff_ffff);
    let e = legacy::import(Cursor::new(file), &mut |_, _| {}).unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);

    for version in [cfb::Version::V3, cfb::Version::V4] {
        let mut empty = Cursor::new(Vec::new());
        cfb::CompoundFile::create_with_version(version, &mut empty).unwrap().flush().unwrap();
        let (entries, report) =
            legacy::import(Cursor::new(empty.into_inner()), &mut |_, _| {}).unwrap();
        assert!(entries.is_empty() && report == legacy::ImportReport::default());
    }
    let mut out = Cursor::new(Vec::new());
    legacy::export(&[], &mut out).unwrap();
    assert!(legacy::import(Cursor::new(out.into_inner()), &mut |_, _| {}).unwrap().0.is_empty());
}

/// A small seeded pseudo-random generator (SplitMix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// Damages a copy of `file` in one to four ways: flipped bits (in the structures or anywhere),
/// pointers set to sectors or special values, chains in the FAT and the MiniFAT run in circles,
/// sectors repeated over others or inserted twice, the file cut.
fn damage(file: &[u8], rng: &mut Rng) -> Vec<u8> {
    let fat = fat_entries(file);
    let minifat = minifat_entries(file);
    let dirs = dir_entries(file);
    let sectors = sector_count(file);
    let mut pointers: Vec<usize> = fat.iter().chain(&minifat).copied().collect();
    pointers.extend(dirs.iter().flat_map(|&at| [0x44, 0x48, 0x4c, 0x74, 0x78].map(|o| at + o)));
    pointers.extend([0x2c, 0x30, 0x3c, 0x40, 0x44, 0x48, 0x4c]);
    let mut data = file.to_vec();
    for _ in 0..1 + rng.below(4) {
        match rng.below(9) {
            0 => {
                let at = rng.pick(&pointers) + rng.below(4);
                if let Some(b) = data.get_mut(at) {
                    *b ^= 1 << rng.below(8);
                }
            }
            1 => {
                let at = rng.below(data.len());
                if let Some(b) = data.get_mut(at) {
                    *b ^= 1 << rng.below(8);
                }
            }
            2 => {
                let value = match rng.below(3) {
                    0 => rng.below(sectors + 2) as u32,
                    1 => rng.pick(&[
                        0xffff_fffa,
                        0xffff_fffb,
                        0xffff_fffc,
                        0xffff_fffd,
                        END_OF_CHAIN,
                    ]),
                    _ => rng.next() as u32,
                };
                put_u32(&mut data, rng.pick(&pointers), value);
            }
            3 | 4 => {
                // a circle of one to four sectors, or mini sectors
                let entries = if rng.below(2) == 0 { &fat[..sectors] } else { &minifat[..] };
                let circle: Vec<usize> =
                    (0..1 + rng.below(4)).map(|_| rng.below(entries.len())).collect();
                for (i, &from) in circle.iter().enumerate() {
                    put_u32(&mut data, entries[from], circle[(i + 1) % circle.len()] as u32);
                }
            }
            5 => data.truncate(rng.below(data.len() + 1)),
            6 if data.len() >= 2 * SECTOR => {
                let n = data.len() / SECTOR;
                let (from, to) = (rng.below(n) * SECTOR, rng.below(n) * SECTOR);
                let sector = data[from..from + SECTOR].to_vec();
                data[to..to + SECTOR].copy_from_slice(&sector);
            }
            7 if data.len() >= SECTOR => {
                let from = rng.below(data.len() / SECTOR) * SECTOR;
                let sector = data[from..from + SECTOR].to_vec();
                data.splice(from..from, sector);
            }
            _ => {
                // a directory entry made the child or sibling of itself
                let at = rng.pick(&dirs);
                let id = dirs.iter().position(|&a| a == at).unwrap() as u32;
                put_u32(&mut data, at + rng.pick(&[0x44, 0x48, 0x4c]), id);
            }
        }
    }
    data
}

#[test]
fn randomly_damaged_delphi_files_never_panic_or_hang() {
    let file = delphi_v3_file();
    let cases = (0..5000u64).map(|seed| {
        let mut rng = Rng(seed);
        (format!("seed {seed}"), damage(&file, &mut rng))
    });
    let outcomes = import_guarded(cases);
    for (name, imported) in &outcomes {
        assert_damaged_error(name, imported);
    }
    // the damage is not all of one kind: some files are refused, some read in part
    let read = outcomes.iter().filter(|(_, imported)| imported.is_ok()).count();
    let partly = outcomes.iter().filter(|(_, imported)| matches!(imported, Ok((_, 1..)))).count();
    assert!(read > 500 && read < 4500 && partly > 100, "{read} {partly}");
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
        e.incoming_connect = Some(IncomingConnect::Busy);
        e.set_password(PasswordKey::new("DL9ZZZ", PasswordKind::User, PasswordMethod::Md5), "pw");
        e.set_text(TextKind::Greeting, TextSetting { default_before: false, text: "Hi".into() });
        e.set_sound(
            SoundEvent::Disconnected,
            SoundSetting { signal: Signal::Silence, ..SoundSetting::default() },
        );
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
    assert_eq!(db.text("DB0XYZ-1", TextKind::Greeting).unwrap().text, "Hi");
    assert_eq!(db.text("DB0XYZ", TextKind::End), Some(TextSetting::default()));
    assert_eq!(db.text("DL7QQQ", TextKind::Greeting), None);
    assert_eq!(db.sound("DB0XYZ-1", SoundEvent::Disconnected).unwrap().signal, Signal::Silence);
    assert_eq!(db.sound("DB0XYZ", SoundEvent::Disconnecting), Some(SoundSetting::default()));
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
    assert_eq!(e.incoming_connect, None);
    let mut edited = GeneralFields::from_entry(&e, IncomingConnect::Accept);
    let loaded = edited.clone();
    edited.own_incoming = true;
    edited.incoming = IncomingConnect::Busy;
    assert!(edited.apply(&loaded, &mut e));
    assert_eq!(e.incoming_connect, Some(IncomingConnect::Busy));
    assert!(!edited.apply(&edited.clone(), &mut e));
    let loaded = edited.clone();
    edited.language = "EN".into();
    assert!(edited.apply(&loaded, &mut e));
    assert_eq!(e.language, "EN");
}

/// The language of a station goes into the old file and comes back; something else under the
/// name of its stream stays as it is.
#[test]
fn the_language_in_the_old_file() {
    let mut e = Entry::new("DL1ABC");
    e.language = "NL".into();
    let (streams, lossy) = stationdb::legacy::entry_to_streams(&e);
    assert!(!lossy);
    assert_eq!(stationdb::legacy::entry_from_streams("DL1ABC", streams), e);
    let other = vec![("L".to_string(), vec![1, 2, 3])];
    let e = stationdb::legacy::entry_from_streams("DL1ABC", other);
    assert_eq!((e.language.as_str(), e.extra.len()), ("", 1));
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

#[test]
fn own_incoming_connects_are_written_as_before() {
    let mut e = Entry::new("DB0XYZ");
    assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"call":"DB0XYZ"}"#);
    e.incoming_connect = Some(IncomingConnect::Busy);
    e.station_type = StationType::Box;
    let json = serde_json::to_string(&e).unwrap();
    assert_eq!(json, r#"{"call":"DB0XYZ","type":"box","incoming_connect":"busy"}"#);
    assert_eq!(serde_json::from_str::<Entry>(&json).unwrap(), e);
    // "default" was never written, but stands for the global setting
    let e: Entry =
        serde_json::from_str(r#"{"call":"DB0XYZ","incoming_connect":"default"}"#).unwrap();
    assert_eq!(e.incoming_connect, None);
}

/// Entries whose callsign is no valid one (8.4 step 5) are left out and named, in a legacy
/// import and in the native file; the native file as it was is kept by the first save, and
/// such a callsign is neither added nor put nor taken as a new name.
#[test]
fn entries_without_a_valid_callsign_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join(LEGACY_FILE),
        delphi_file(&[
            ("DB0ABC", &[("N", b"Box")]),
            ("DB0ABCDE", &[("N", b"zu lang")]),
            ("ALIAS_1", &[("N", b"Alias")]),
        ]),
    )
    .unwrap();
    let (db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert!(matches!(outcome, OpenOutcome::Imported(_)));
    assert_eq!(db.calls(), ["DB0ABC"]);
    let mut rejected = db.rejected_stations().to_vec();
    rejected.sort();
    assert_eq!(rejected, ["ALIAS_1", "DB0ABCDE"]);

    let native = dir.path().join(NATIVE_FILE);
    let text = "{\"format\":\"paxon-stations\",\"version\":1,\"stations\":[\
        {\"call\":\"DL1ABC/P\"},{\"call\":\"DOR:OE9XVF\"},{\"call\":\"DB0XY-16\"},\
        {\"call\":\"DB0XY-15\",\"name\":\"Digi\"},{\"call\":\"\"}]}";
    std::fs::write(&native, text).unwrap();
    let (mut db, outcome) = StationDatabase::open_or_import(dir.path(), &mut |_, _| {}).unwrap();
    assert_eq!(outcome, OpenOutcome::Loaded);
    assert_eq!(db.calls(), ["DB0XY-15"]);
    // (an entry without any callsign goes without a word, as before)
    assert_eq!(db.rejected_stations(), ["DL1ABC/P", "DOR:OE9XVF", "DB0XY-16"]);
    db.add("DK0WCY").unwrap();
    db.save().unwrap();
    let backup = dir.path().join(format!("{NATIVE_FILE}.bak"));
    assert_eq!(std::fs::read_to_string(backup).unwrap(), text);

    assert_eq!(db.add("DL1ABC/P").err(), Some(AddError::Invalid));
    assert!(!db.put(Entry { call: "DB0ABCDE".into(), ..Entry::default() }));
    assert!(db.get_or_add("X-99").is_none());
    assert!(!db.rename("DK0WCY", "DK0WCY-16"));
    assert_eq!(validate_new_call("dl1abc-0").as_deref(), Some("DL1ABC-0"));
    assert_eq!(validate_new_call("DL1ABC/P"), None);
    assert_eq!(validate_new_call("DB0ABCDE"), None);
    assert_eq!(validate_new_call(" DL1ABC"), None);
}
