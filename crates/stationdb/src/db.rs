//! The database: all stations in memory, stored as one JSON file, and the queries the rest of
//! Paxon makes.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::legacy::{self, ExportReport, ImportReport};
use crate::model::{
    Entry, IncomingConnect, PasswordKind, PasswordMethod, SoundSetting, StationType, TextSetting,
    normalize_call, strip_ssid,
};

/// File name of the native database in the database folder.
pub const NATIVE_FILE: &str = "Stations.json";
/// File name of the database of the earlier Paxon (Delphi) in the same folder.
pub const LEGACY_FILE: &str = "Stations.pxd";

const FORMAT: &str = "paxon-stations";
const VERSION: u32 = 1;

/// Contents of the native file.
#[derive(Serialize, Deserialize)]
struct FileData {
    format: String,
    version: u32,
    stations: Vec<Entry>,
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

/// Errors of `add`.
#[derive(Debug, PartialEq, Eq)]
pub enum AddError {
    /// Empty callsign.
    Invalid,
    /// The station exists; it is not overwritten.
    Exists,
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

/// Answer of the remote command `//name`.
#[derive(Debug, PartialEq, Eq)]
pub enum NameReply {
    /// Name known or just stored.
    Hello(String),
    /// No name given and none known.
    Unknown,
    /// Name could not be stored.
    Error,
}

/// Maximum length of a name set by remote command.
pub const MAX_REMOTE_NAME: usize = 30;

#[derive(Debug, Default)]
pub struct StationDatabase {
    /// By normalized callsign.
    stations: BTreeMap<String, Entry>,
    path: Option<PathBuf>,
    dirty: bool,
}

impl StationDatabase {
    /// An empty database without file.
    pub fn new() -> StationDatabase {
        StationDatabase::default()
    }

    /// Database from entries (e.g. an import); later duplicates replace earlier ones.
    pub fn from_entries(entries: impl IntoIterator<Item = Entry>) -> StationDatabase {
        let mut db = StationDatabase::new();
        for mut e in entries {
            e.call = normalize_call(&e.call);
            if !e.call.is_empty() {
                db.stations.insert(e.call.clone(), e);
            }
        }
        db
    }

    /// Opens the database in `dir`: the native file, else an import of the legacy file, else a
    /// new database. The contents of the legacy file are never changed. A file that cannot be
    /// read because it is damaged is set aside (see [`OpenOutcome::Damaged`]); other errors (no
    /// access, locked) are returned.
    pub fn open_or_import(
        dir: &Path,
        progress: &mut dyn FnMut(usize, usize),
    ) -> io::Result<(StationDatabase, OpenOutcome)> {
        fs::create_dir_all(dir)?;
        let native = dir.join(NATIVE_FILE);
        let legacy_path = dir.join(LEGACY_FILE);
        if native.exists() {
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
            db.stations = StationDatabase::from_entries(entries).stations;
            db.dirty = true;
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
        db.dirty = true;
        db.save()?;
        let file = file.to_path_buf();
        Ok((db, OpenOutcome::Damaged { file, backup, error: error.to_string() }))
    }

    /// Reads a native file. A file that is no station database gives `InvalidData`.
    pub fn load(path: &Path) -> io::Result<StationDatabase> {
        // Not UTF-8 also gives InvalidData
        let text = fs::read_to_string(path)?;
        let mut db = StationDatabase::from_json(&text)?;
        db.path = Some(path.to_path_buf());
        Ok(db)
    }

    /// Parses the native format.
    pub fn from_json(text: &str) -> io::Result<StationDatabase> {
        let data: FileData = serde_json::from_str(text).map_err(|e| invalid(e.to_string()))?;
        if data.format != FORMAT {
            return Err(invalid(format!("not a station database: {}", data.format)));
        }
        if data.version > VERSION {
            return Err(invalid(format!("station database version {} is newer", data.version)));
        }
        Ok(StationDatabase::from_entries(data.stations))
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
            stations: Stations { entries: self.sorted(), progress: RefCell::new(progress) },
        };
        serde_json::to_writer_pretty(&mut *w, &data).map_err(io::Error::from)?;
        w.write_all(b"\n")
    }

    /// Writes to the file of the database if it has changes.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let path = self.path.clone().ok_or_else(|| io::Error::other("no file"))?;
        self.save_as(&path)
    }

    /// Writes to `path` and makes it the file of the database. The file is replaced only
    /// after the new contents are on disk, so a crash leaves the old or the new file.
    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        let tmp = tmp_name(path);
        {
            let mut f = File::create(&tmp)?;
            f.write_all(self.to_json().as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&tmp, path)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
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
        {
            let mut f = io::BufWriter::new(File::create(&tmp)?);
            self.write_json(&mut f, progress)?;
            f.into_inner().map_err(io::IntoInnerError::into_error)?.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        self.dirty = false;
        Ok(())
    }

    /// Whether [`check`](Self::check) has a file to check.
    pub fn has_file(&self) -> bool {
        self.path.as_deref().is_some_and(Path::exists)
    }

    /// Writes all stations in the legacy format ([`LEGACY_FILE`]).
    pub fn export_legacy(&self, path: &Path) -> io::Result<ExportReport> {
        let entries: Vec<Entry> = self.sorted().into_iter().cloned().collect();
        legacy::export_file(&entries, path)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Changes not yet saved.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn len(&self) -> usize {
        self.stations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }

    /// The station with exactly this callsign (`Open (Call)`).
    pub fn get(&self, call: &str) -> Option<&Entry> {
        self.stations.get(&normalize_call(call))
    }

    /// The station for changes; marks the database as changed.
    pub fn get_mut(&mut self, call: &str) -> Option<&mut Entry> {
        let e = self.stations.get_mut(&normalize_call(call));
        if e.is_some() {
            self.dirty = true;
        }
        e
    }

    /// Callsign of the entry that stands for `call`: without
    /// SSID `CALL-0` first, then `CALL`; with SSID the exact entry, then the entry without SSID
    /// only if `try_without_ssid`.
    pub fn resolve(&self, call: &str, try_without_ssid: bool) -> Option<String> {
        let call = normalize_call(call);
        let has_ssid = call.contains('-');
        let first = if has_ssid { call.clone() } else { format!("{call}-0") };
        if self.stations.contains_key(&first) {
            return Some(first);
        }
        let base = strip_ssid(&first).to_string();
        if (try_without_ssid || !has_ssid) && self.stations.contains_key(&base) {
            return Some(base);
        }
        None
    }

    /// The entry that stands for `call`, see [`resolve`](Self::resolve).
    pub fn lookup(&self, call: &str, try_without_ssid: bool) -> Option<&Entry> {
        self.resolve(call, try_without_ssid).and_then(|c| self.stations.get(&c))
    }

    /// Creates a station; an existing one is not overwritten.
    pub fn add(&mut self, call: &str) -> Result<&mut Entry, AddError> {
        let call = normalize_call(call);
        if call.is_empty() {
            return Err(AddError::Invalid);
        }
        if self.stations.contains_key(&call) {
            return Err(AddError::Exists);
        }
        self.dirty = true;
        Ok(self.stations.entry(call.clone()).or_insert_with(|| Entry::new(&call)))
    }

    /// The station, created if missing.
    pub fn get_or_add(&mut self, call: &str) -> Option<&mut Entry> {
        let call = normalize_call(call);
        if call.is_empty() {
            return None;
        }
        self.dirty = true;
        Some(self.stations.entry(call.clone()).or_insert_with(|| Entry::new(&call)))
    }

    /// Removes a station; `true` if it existed.
    pub fn delete(&mut self, call: &str) -> bool {
        let removed = self.stations.remove(&normalize_call(call)).is_some();
        self.dirty |= removed;
        removed
    }

    /// Gives a station a new callsign; fails if it does not exist or the new one does.
    pub fn rename(&mut self, old: &str, new: &str) -> bool {
        let (old, new) = (normalize_call(old), normalize_call(new));
        if new.is_empty() || self.stations.contains_key(&new) {
            return false;
        }
        match self.stations.remove(&old) {
            Some(mut e) => {
                e.call = new.clone();
                self.stations.insert(new, e);
                self.dirty = true;
                true
            }
            None => false,
        }
    }

    /// All stations in [`compare_calls`] order.
    pub fn sorted(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.stations.values().collect();
        list.sort_by(|a, b| compare_calls(&a.call, &b.call));
        list
    }

    /// All callsigns in [`compare_calls`] order (the list of the dialog).
    pub fn calls(&self) -> Vec<String> {
        self.sorted().into_iter().map(|e| e.call.clone()).collect()
    }

    /// Stations whose callsign, name or notes contain `query` (case-insensitive), sorted.
    /// An empty query gives all.
    pub fn filter(&self, query: &str) -> Vec<&Entry> {
        let q = query.trim().to_lowercase();
        self.sorted()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.call.to_lowercase().contains(&q)
                    || e.name.to_lowercase().contains(&q)
                    || e.notes.to_lowercase().contains(&q)
            })
            .collect()
    }

    // ---- Queries of the rest of Paxon ----

    /// Callsign and name for the hint over a callsign in the console.
    pub fn hint(&self, call: &str) -> Option<(&str, &str)> {
        self.lookup(call, true).map(|e| (e.call.as_str(), e.name.as_str()))
    }

    /// Name of the station of a connection, empty if unknown (channel button hint).
    pub fn name(&self, call: &str) -> &str {
        self.lookup(call, true).map_or("", |e| e.name.as_str())
    }

    /// Station type set in the database; `None` for "automatic" or no entry.
    pub fn station_type(&self, call: &str) -> Option<StationType> {
        self.lookup(call, true).and_then(|e| e.station_type.known())
    }

    /// Handling of an incoming connect from `call`; `global` is the setting of the program.
    pub fn incoming_connect(&self, call: &str, global: IncomingConnect) -> IncomingConnect {
        self.lookup(call, true)
            .map_or(IncomingConnect::Default, |e| e.incoming_connect)
            .effective(global)
    }

    /// Password for the login at `station_call` with own call `my_call` (its SSID is dropped);
    /// empty if none (password prompts, DieBox, `//sys`).
    pub fn password(
        &self,
        station_call: &str,
        my_call: &str,
        kind: PasswordKind,
        method: PasswordMethod,
    ) -> &str {
        self.lookup(station_call, true)
            .map_or("", |e| e.password(strip_ssid(&normalize_call(my_call)), kind, method))
    }

    /// Text of a kind for a connection: the entry of the exact call, else of the call without
    /// SSID; `None` without entry.
    pub fn text(&self, call: &str, text_id: u8) -> Option<TextSetting> {
        self.get(call).or_else(|| self.get(strip_ssid(call))).map(|e| e.text(text_id))
    }

    /// Sound of an event for a connection, looked up as [`text`](Self::text); undefined values
    /// if the entry has none.
    pub fn sound(&self, call: &str, event_id: u8) -> Option<SoundSetting> {
        self.get(call)
            .or_else(|| self.get(strip_ssid(call)))
            .map(|e| e.sound(event_id).cloned().unwrap_or_default())
    }

    /// Permission of a remote command for `call`. Permissions apply to
    /// the exact call; for SSID 0 `CALL-0` and `CALL` both stand for it, `CALL-0` first. The
    /// grants of an entry without SSID apply only to SSID 0, its denials to all SSIDs without an
    /// entry of their own. Otherwise `global` applies.
    pub fn remote_command_allowed(&self, call: &str, command: &str, global: bool) -> bool {
        let call = normalize_call(call);
        let base = strip_ssid(&call).to_string();
        let get = |c: &str| self.get(c).and_then(|e| e.remote_command(command));
        let state = if call == base || call == format!("{base}-0") {
            get(&format!("{base}-0")).or_else(|| get(&base))
        } else {
            get(&call).or_else(|| get(&base).filter(|allowed| !allowed))
        };
        state.unwrap_or(global)
    }

    /// Remote command `//name` from `station_call` with parameter `params`: without a name the
    /// known name, else the name is stored. Only the station's own entry is changed; an SSID
    /// other than 0 never gets an entry of its own and may only fill in a missing name of the
    /// entry without SSID.
    pub fn remote_name(&mut self, station_call: &str, params: &str) -> NameReply {
        let name = sanitize_remote_name(params);
        let call = normalize_call(station_call);
        let base = strip_ssid(&call).to_string();
        let is_base = call == base || call == format!("{base}-0");
        if name.is_empty() {
            return match self.lookup(&call, true) {
                Some(e) if !e.name.is_empty() => NameReply::Hello(e.name.clone()),
                _ => NameReply::Unknown,
            };
        }
        let target = match self.resolve(&call, is_base) {
            Some(c) => Some(c),
            None => {
                let existed = self.stations.contains_key(&base);
                let e = self.get_or_add(&base);
                match e {
                    Some(e) if existed && !is_base && !e.name.is_empty() && e.name != name => None,
                    Some(e) => Some(e.call.clone()),
                    None => None,
                }
            }
        };
        match target.and_then(|c| self.get_mut(&c)) {
            Some(e) => {
                e.name = name.clone();
                NameReply::Hello(name)
            }
            None => NameReply::Error,
        }
    }
}

/// The name from a `//name` parameter: no control characters, no `^` (the name goes into
/// texts whose `^` sequences are interpreted), trimmed, at most [`MAX_REMOTE_NAME`] characters.
pub fn sanitize_remote_name(params: &str) -> String {
    let kept: String = params.chars().filter(|&c| c >= ' ' && c != '^').collect();
    kept.trim().chars().take(MAX_REMOTE_NAME).collect::<String>().trim().to_string()
}

/// Order of the station list: callsign without SSID, then no SSID, then SSIDs by number, then
/// other suffixes; `-2` comes before `-10`.
pub fn compare_calls(a: &str, b: &str) -> Ordering {
    fn key(call: &str) -> (String, u8, u32, String) {
        match call.split_once('-') {
            None => (call.to_uppercase(), 0, 0, String::new()),
            Some((base, ssid)) => match ssid.parse::<u32>() {
                Ok(n) => (base.to_uppercase(), 1, n, String::new()),
                Err(_) => (base.to_uppercase(), 2, 0, ssid.to_uppercase()),
            },
        }
    }
    key(a).cmp(&key(b)).then_with(|| a.cmp(b))
}

/// Index of the first callsign from `start` that begins with `prefix` (case-insensitive),
/// wrapping around if `wrap` (type-ahead search of the list).
pub fn find_prefix<S: AsRef<str>>(
    calls: &[S],
    prefix: &str,
    start: usize,
    wrap: bool,
) -> Option<usize> {
    let n = calls.len();
    if n == 0 {
        return None;
    }
    let prefix = prefix.to_uppercase();
    let matches = |i: usize| calls[i].as_ref().to_uppercase().starts_with(&prefix);
    if wrap {
        (0..n).map(|k| (start + k) % n).find(|&i| matches(i))
    } else {
        (start..n).find(|&i| matches(i))
    }
}

fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// A file that is damaged or no station database (too short, wrong format), as opposed to one
/// that cannot be opened for now.
fn is_damaged(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof)
}

/// `Stations.json.tmp`, the new contents while saving.
fn tmp_name(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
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
