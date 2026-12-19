//! The database with its file: the [`Repository`] of the stations in memory, where it is
//! stored (one JSON file), whether it has changes to save, and opening, importing and setting
//! aside.

use std::cell::RefCell;
use std::fs;
use std::io::{self, Write};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::file::{restrict, tmp_name, write_atomic};
use crate::legacy::{self, ExportReport, ImportReport};
use crate::model::Entry;
use crate::repo::{MergedStation, Repository};

/// File name of the native database in the database folder.
pub const NATIVE_FILE: &str = "Stations.json";
/// File name of the database of the earlier Paxon (Delphi) in the same folder.
pub const LEGACY_FILE: &str = "Stations.pxd";

const FORMAT: &str = "paxon-stations";
const VERSION: u32 = 1;

/// Why a native file gives no database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not JSON, or no station database.
    Damaged(String),
    /// Written by a later version of the program: nothing is wrong with the file, and it must
    /// be left as it is.
    Newer { version: u32 },
}

impl LoadError {
    /// The version of the file if `e` (of [`StationDatabase::open_or_import`], `load` or
    /// `from_json`) says that the file was written by a later version of the program.
    pub fn newer_version(e: &io::Error) -> Option<u32> {
        match e.get_ref()?.downcast_ref::<LoadError>()? {
            LoadError::Newer { version } => Some(*version),
            LoadError::Damaged(_) => None,
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Damaged(msg) => f.write_str(msg),
            LoadError::Newer { version } => write!(
                f,
                "station database version {version} was written by a newer version of Paxon"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

/// `Damaged` as `InvalidData`, `Newer` as `Unsupported` (see [`LoadError::newer_version`]).
impl From<LoadError> for io::Error {
    fn from(e: LoadError) -> io::Error {
        let kind = match e {
            LoadError::Damaged(_) => io::ErrorKind::InvalidData,
            LoadError::Newer { .. } => io::ErrorKind::Unsupported,
        };
        io::Error::new(kind, e)
    }
}

/// A station of the native file that could not be read (an unknown value, a wrong type); the
/// other stations are loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedStation {
    /// Position in the file, from 0.
    pub index: usize,
    /// Its callsign as far as readable, else empty.
    pub call: String,
    pub error: String,
}

/// [`FileData`] being written, the stations one by one.
#[derive(Serialize)]
struct FileOut<'a, 'p> {
    format: &'a str,
    version: u32,
    stations: Stations<'a, 'p>,
}

/// The stations of [`FileOut`]; after each one `progress` gets the number written and the
/// number of all.
struct Stations<'a, 'p> {
    entries: Vec<&'a Entry>,
    progress: RefCell<&'p mut dyn FnMut(usize, usize)>,
}

impl Serialize for Stations<'_, '_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let total = self.entries.len();
        let mut seq = s.serialize_seq(Some(total))?;
        for (i, e) in self.entries.iter().enumerate() {
            seq.serialize_element(e)?;
            (self.progress.borrow_mut())(i + 1, total);
        }
        seq.end()
    }
}

/// How [`StationDatabase::open_or_import`] found the folder.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenOutcome {
    /// No database yet: a new, empty one.
    New,
    /// The native file was read.
    Loaded,
    /// The legacy file was imported (and left unchanged); the native file was written.
    Imported(ImportReport),
    /// The native file or, without one, the legacy file could not be read because it is damaged
    /// or no station database: `file` has been renamed unchanged to `backup`; the database starts
    /// empty and its native file is written at once.
    Damaged { file: PathBuf, backup: PathBuf, error: String },
}

/// The stations and their file. The stations themselves – reading, changing, the queries of
/// the rest of Paxon – are the [`Repository`], which the database dereferences to; what is
/// added here is the file: its path, whether the stations have changed since they were read or
/// written, and the ways to write them.
#[derive(Debug, Default)]
pub struct StationDatabase {
    stations: Repository,
    path: Option<PathBuf>,
    /// The [revision](Repository::revision) of the stations that is in the file (or was read
    /// from it); any other one has changes to save.
    saved: u64,
    /// To be saved whatever the revision: stations that come from elsewhere (an import) or a
    /// file that is to be begun.
    unsaved: bool,
    /// Stations of the file that were not read.
    skipped: Vec<SkippedStation>,
    /// Entries of the file that were one station and have been merged.
    merged: Vec<MergedStation>,
    /// The callsigns of the entries of the file that were left out: no valid callsign.
    rejected: Vec<String>,
    /// The file holds more than was read: it is copied before it is overwritten.
    keep_original: bool,
}

/// The contents of a database to be written to its file ([`StationDatabase::snapshot`]).
#[derive(Debug)]
pub struct Snapshot {
    path: PathBuf,
    json: String,
    /// The file holds stations that were not read: it is copied before it is replaced.
    keep_original: bool,
    /// The copy has been made: a write that is tried again after an error makes no second one.
    copied: std::cell::Cell<bool>,
    /// The revision of the stations written.
    revision: u64,
}

impl Snapshot {
    /// Writes the file as [`StationDatabase::save_as`] does: replaced only after the new
    /// contents are on disk, private on Unix, no temporary file left after an error.
    pub fn write(&self) -> io::Result<()> {
        if self.keep_original && !self.copied.get() {
            copy_original(&self.path)?;
            self.copied.set(true);
        }
        write_atomic(&self.path, |f| f.write_all(self.json.as_bytes()))
    }
}

/// Copies the file at `path`, if there is one, to a backup next to it.
fn copy_original(path: &Path) -> io::Result<()> {
    if path.exists() {
        let backup = backup_name(path);
        fs::copy(path, &backup)?;
        restrict(&backup, 0o600);
    }
    Ok(())
}

impl Deref for StationDatabase {
    type Target = Repository;

    fn deref(&self) -> &Repository {
        &self.stations
    }
}

/// Changes go through the repository, which counts them: the database sees from the
/// [revision](Repository::revision) that there is something to save.
impl DerefMut for StationDatabase {
    fn deref_mut(&mut self) -> &mut Repository {
        &mut self.stations
    }
}

impl From<Repository> for StationDatabase {
    /// The stations without a file; they count as saved.
    fn from(stations: Repository) -> StationDatabase {
        let saved = stations.revision();
        StationDatabase { stations, saved, ..StationDatabase::default() }
    }
}

impl StationDatabase {
    /// An empty database without file.
    pub fn new() -> StationDatabase {
        StationDatabase::default()
    }

    /// Database from entries (e.g. an import); entries that are one station are merged
    /// ([`Repository::from_entries_merged`]).
    pub fn from_entries(entries: impl IntoIterator<Item = Entry>) -> StationDatabase {
        Repository::from_entries(entries).into()
    }

    /// The stations without their file.
    pub fn stations(&self) -> &Repository {
        &self.stations
    }

    /// Opens the database in `dir`: the native file, else an import of the legacy file, else a
    /// new database. The contents of the legacy file are never changed. A file that cannot be
    /// read because it is damaged is set aside (see [`OpenOutcome::Damaged`]); other errors (no
    /// access, locked, a file of a newer version – see [`LoadError::newer_version`]) are
    /// returned and the file stays as it is. Single stations that cannot be read are left out
    /// ([`skipped_stations`](Self::skipped_stations)).
    ///
    /// The files hold passwords in plain text: on Unix the folder and the native file are
    /// closed for other users.
    pub fn open_or_import(
        dir: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> io::Result<(StationDatabase, OpenOutcome)> {
        fs::create_dir_all(dir)?;
        restrict(dir, 0o700);
        let native = dir.join(NATIVE_FILE);
        let legacy_path = dir.join(LEGACY_FILE);
        if native.exists() {
            restrict(&native, 0o600);
            return match StationDatabase::load(&native) {
                Ok(db) => Ok((db, OpenOutcome::Loaded)),
                Err(e) if is_damaged(&e) => StationDatabase::set_aside(&native, &native, e),
                Err(e) => Err(e),
            };
        }
        let mut db = StationDatabase::new();
        db.path = Some(native.clone());
        if legacy_path.exists() {
            let (entries, report) = match legacy::import_file(&legacy_path, progress) {
                Ok(r) => r,
                Err(e) if is_damaged(&e) => {
                    return StationDatabase::set_aside(&legacy_path, &native, e);
                }
                Err(e) => return Err(e),
            };
            (db.stations, db.merged, db.rejected) = Repository::from_entries_merged(entries);
            db.unsaved = true;
            db.save()?;
            return Ok((db, OpenOutcome::Imported(report)));
        }
        Ok((db, OpenOutcome::New))
    }

    /// Renames the damaged `file` unchanged and starts an empty database, written at once to
    /// `native` so that the next start neither reports nor imports again.
    fn set_aside(
        file: &Path,
        native: &Path,
        error: io::Error,
    ) -> io::Result<(StationDatabase, OpenOutcome)> {
        let backup = backup_name(file);
        fs::rename(file, &backup)?;
        let mut db = StationDatabase::new();
        db.path = Some(native.to_path_buf());
        db.unsaved = true;
        db.save()?;
        let file = file.to_path_buf();
        Ok((db, OpenOutcome::Damaged { file, backup, error: error.to_string() }))
    }

    /// Reads a native file. A file that is no station database gives `InvalidData`, one of a
    /// newer version `Unsupported` ([`LoadError::newer_version`]).
    pub fn load(path: &Path) -> io::Result<StationDatabase> {
        // Not UTF-8 also gives InvalidData
        let text = fs::read_to_string(path)?;
        let mut db = StationDatabase::from_json(&text)?;
        db.path = Some(path.to_path_buf());
        // (merged entries are written as one, rejected ones not at all: the file as it was is
        // kept too)
        db.keep_original =
            !db.skipped.is_empty() || !db.merged.is_empty() || !db.rejected.is_empty();
        Ok(db)
    }

    /// Parses the native format; errors as [`load`](Self::load).
    pub fn from_json(text: &str) -> io::Result<StationDatabase> {
        StationDatabase::parse_json(text).map_err(io::Error::from)
    }

    /// Parses the native format. The version is looked at before the stations, so a file of a
    /// newer version is recognized whatever it holds. A station that cannot be read does not
    /// take the others with it.
    pub fn parse_json(text: &str) -> Result<StationDatabase, LoadError> {
        use serde_json::Value;
        let damaged = |msg: &str| LoadError::Damaged(msg.to_string());
        let mut data: Value =
            serde_json::from_str(text).map_err(|e| LoadError::Damaged(e.to_string()))?;
        match data.get("format").and_then(Value::as_str) {
            Some(FORMAT) => {}
            Some(other) => {
                return Err(LoadError::Damaged(format!("not a station database: {other}")));
            }
            None => return Err(damaged("not a station database")),
        }
        let version = data
            .get("version")
            .and_then(Value::as_u64)
            .ok_or_else(|| damaged("station database without version"))?;
        if version > u64::from(VERSION) {
            return Err(LoadError::Newer { version: u32::try_from(version).unwrap_or(u32::MAX) });
        }
        let Some(Value::Array(stations)) = data.get_mut("stations").map(Value::take) else {
            return Err(damaged("station database without stations"));
        };
        let mut entries = Vec::with_capacity(stations.len());
        let mut skipped = Vec::new();
        for (index, station) in stations.into_iter().enumerate() {
            let call = station.get("call").and_then(Value::as_str).unwrap_or_default().to_string();
            match serde_json::from_value::<Entry>(station) {
                Ok(e) => entries.push(e),
                Err(e) => skipped.push(SkippedStation { index, call, error: e.to_string() }),
            }
        }
        let (stations, merged, rejected) = Repository::from_entries_merged(entries);
        let mut db = StationDatabase::from(stations);
        db.merged = merged;
        db.rejected = rejected;
        db.skipped = skipped;
        Ok(db)
    }

    /// The entries of the file (native or legacy) that were one station once their callsigns
    /// were normalized and have been merged ([`Repository::from_entries_merged`]). A native
    /// file with them is kept as `Stations.json.bak` by the first save, as one with
    /// [`skipped_stations`](Self::skipped_stations).
    pub fn merged_stations(&self) -> &[MergedStation] {
        &self.merged
    }

    /// The callsigns of the entries of the file (native or legacy) that were left out because
    /// they are no valid callsign ([`crate::call_key`]): `DL1ABC/P`, alias names, more than six
    /// characters. A native file with them is kept as `Stations.json.bak` by the first save;
    /// the legacy file is never changed.
    pub fn rejected_stations(&self) -> &[String] {
        &self.rejected
    }

    /// The stations of the file that could not be read. The file with them is kept: the first
    /// save copies it to `Stations.json.bak` before it is replaced.
    pub fn skipped_stations(&self) -> &[SkippedStation] {
        &self.skipped
    }

    /// Before the file at `path` is replaced: if it is the one read and holds stations that
    /// were not read, it is copied once to a backup next to it.
    fn keep_original(&mut self, path: &Path) -> io::Result<()> {
        if self.keep_original && self.path.as_deref() == Some(path) {
            copy_original(path)?;
            self.keep_original = false;
        }
        Ok(())
    }

    /// The contents to save if the database has a file and changes, for a save that does not
    /// hold up the other users of a shared database: take the snapshot with the database
    /// locked, [write](Snapshot::write) it unlocked, then confirm it with
    /// [`saved`](Self::saved). The result is that of [`save`](Self::save).
    pub fn snapshot(&self) -> Option<Snapshot> {
        if !self.is_dirty() {
            return None;
        }
        Some(Snapshot {
            path: self.path.clone()?,
            json: self.to_json(),
            keep_original: self.keep_original,
            copied: std::cell::Cell::new(false),
            revision: self.stations.revision(),
        })
    }

    /// The copy of the original file exists, though `snapshot` could not be written: the
    /// next snapshot makes no further one.
    pub fn original_kept(&mut self, snapshot: &Snapshot) {
        if snapshot.copied.get() && self.path.as_deref() == Some(snapshot.path.as_path()) {
            self.keep_original = false;
        }
    }

    /// `snapshot` was written: the database counts as saved unless it has changed since the
    /// snapshot was taken (or got another file).
    pub fn saved(&mut self, snapshot: &Snapshot) {
        if self.path.as_deref() != Some(snapshot.path.as_path()) {
            return;
        }
        if snapshot.keep_original {
            self.keep_original = false;
        }
        if self.stations.revision() == snapshot.revision {
            self.mark_saved();
        }
    }

    /// The stations as they are now are in the file.
    fn mark_saved(&mut self) {
        self.saved = self.stations.revision();
        self.unsaved = false;
    }

    /// The native format: stations sorted by callsign, pretty-printed.
    pub fn to_json(&self) -> String {
        let mut out = Vec::new();
        self.write_json(&mut out, &mut |_, _| {}).expect("serializable");
        String::from_utf8(out).expect("JSON is UTF-8")
    }

    /// Writes [`to_json`](Self::to_json) station by station; `progress` gets the number of
    /// stations written and the number of all after each one.
    fn write_json(
        &self,
        w: &mut dyn Write,
        progress: &mut dyn FnMut(usize, usize),
    ) -> io::Result<()> {
        let data = FileOut {
            format: FORMAT,
            version: VERSION,
            stations: Stations {
                entries: self.stations.sorted(),
                progress: RefCell::new(progress),
            },
        };
        serde_json::to_writer_pretty(&mut *w, &data).map_err(io::Error::from)?;
        w.write_all(b"\n")
    }

    /// Writes to the file of the database if it has changes.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.is_dirty() {
            return Ok(());
        }
        let path = self.path.clone().ok_or_else(|| io::Error::other("no file"))?;
        self.save_as(&path)
    }

    /// Writes to `path` and makes it the file of the database. The file is replaced only
    /// after the new contents are on disk, so a crash leaves the old or the new file; after an
    /// error no temporary file is left. On Unix only the owner may read the file.
    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        self.keep_original(path)?;
        let json = self.to_json();
        write_atomic(path, |f| f.write_all(json.as_bytes()))?;
        self.path = Some(path.to_path_buf());
        self.mark_saved();
        Ok(())
    }

    /// The check asked for with "Stationsdatenbank reparieren": the file was read completely
    /// already (a damaged one is set aside when opening), so the check removes
    /// a temporary file left by an interrupted save and writes all stations anew, replacing the
    /// file only once the new one is on disk. Without a file there is nothing to check.
    pub fn check(&mut self) -> io::Result<()> {
        self.check_with(&mut |_, _| {})
    }

    /// [`check`](Self::check), copying station by station (`DoCheck`): after each one
    /// `progress` gets the number of stations written and the number of all.
    pub fn check_with(&mut self, progress: &mut dyn FnMut(usize, usize)) -> io::Result<()> {
        let Some(path) = self.path.clone() else { return Ok(()) };
        let tmp = tmp_name(&path);
        if tmp.exists() {
            fs::remove_file(&tmp)?;
        }
        if !path.exists() {
            return Ok(());
        }
        self.keep_original(&path)?;
        write_atomic(&path, |f| {
            let mut w = io::BufWriter::new(f);
            self.write_json(&mut w, progress)?;
            w.flush()
        })?;
        self.mark_saved();
        Ok(())
    }

    /// Whether [`check`](Self::check) has a file to check.
    pub fn has_file(&self) -> bool {
        self.path.as_deref().is_some_and(Path::exists)
    }

    /// Writes all stations in the legacy format ([`LEGACY_FILE`]).
    pub fn export_legacy(&self, path: &Path) -> io::Result<ExportReport> {
        let entries: Vec<Entry> = self.stations.sorted().into_iter().cloned().collect();
        legacy::export_file(&entries, path)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Changes not yet saved: the stations differ from the file, or have none yet.
    pub fn is_dirty(&self) -> bool {
        self.unsaved || self.saved != self.stations.revision()
    }
}
/// A file that is damaged or no station database (too short, wrong format), as opposed to one
/// that cannot be opened for now.
fn is_damaged(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof)
}

/// `Stations.json.bak`, or with a number if that exists.
fn backup_name(path: &Path) -> PathBuf {
    let mut n = 0;
    loop {
        let mut name = path.as_os_str().to_owned();
        name.push(if n == 0 { ".bak".to_string() } else { format!(".{n}.bak") });
        let candidate = PathBuf::from(name);
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}
