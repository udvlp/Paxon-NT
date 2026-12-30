//! The station database: its file opened at the start, its snapshots written on a
//! thread of its own, the reports of a damaged or partly read file.

use super::*;

/// Writes the snapshots of the station database on a thread of its own, so that a large
/// database does not hold up the core thread (K-16); of several waiting snapshots only the
/// newest is written.
#[derive(Default)]
pub(super) struct Saver {
    tx: Option<std::sync::mpsc::Sender<stationdb::Snapshot>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Why the last snapshot could not be written: told with the next save.
    error: Arc<Mutex<Option<String>>>,
}

/// Writes `s`; the database counts as saved if it has not changed since.
pub(super) fn write_snapshot(shared: &Shared, s: &stationdb::Snapshot) -> Result<(), String> {
    match s.write() {
        Ok(()) => {
            shared.with_db(|db| db.saved(s));
            Ok(())
        }
        Err(e) => {
            shared.with_db(|db| db.original_kept(s));
            Err(e.to_string())
        }
    }
}

impl Saver {
    /// Writes `s` on the thread (started now if there is none); without a thread here.
    pub(super) fn write(&mut self, shared: &Arc<Shared>, s: stationdb::Snapshot) {
        if self.tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<stationdb::Snapshot>();
            let (db, error) = (shared.clone(), self.error.clone());
            let spawned =
                std::thread::Builder::new().name("paxon-stations".into()).spawn(move || {
                    while let Ok(mut s) = rx.recv() {
                        // only the newest of those waiting
                        while let Ok(newer) = rx.try_recv() {
                            s = newer;
                        }
                        let result = write_snapshot(&db, &s);
                        *error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
                    }
                });
            match spawned {
                Ok(t) => (self.tx, self.thread) = (Some(tx), Some(t)),
                Err(_) => {
                    let result = write_snapshot(shared, &s);
                    *self.error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
                    return;
                }
            }
        }
        if let Some(tx) = &self.tx
            && let Err(e) = tx.send(s)
        {
            self.tx = None;
            let result = write_snapshot(shared, &e.0);
            *self.error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
        }
    }

    /// Waits until what was given is written and ends the thread.
    pub(super) fn finish(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// Why the last write failed, once.
    pub(super) fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// The folder of the station database cannot be used: the program cannot start.
#[derive(Debug)]
pub struct DatabaseError {
    pub dir: PathBuf,
    pub source: std::io::Error,
}

impl std::fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.dir.display(), self.source)
    }
}

impl DatabaseError {
    /// The message for the user: a database written by a newer version of the program is
    /// named as such (it is not damaged and stays as it is), anything else with its error.
    pub fn message(&self) -> String {
        match stationdb::LoadError::newer_version(&self.source) {
            Some(version) => i18n::tr!(
                i18n::station_db::NEWER_VERSION,
                self.dir.join(stationdb::NATIVE_FILE).display().to_string(),
                version
            ),
            None => i18n::tr!(i18n::main::ERROR_DATABASE, self.to_string()),
        }
    }
}

impl std::error::Error for DatabaseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// The station database in the folder `Database` next to the settings file. Without one there
/// yet, the database of the earlier Paxon (Delphi) is imported once from `delphi_database` (a
/// copy of it is put into the folder first; the original stays unchanged). The check of
/// "Stationsdatenbank reparieren" runs afterwards, with its window (`app::start`).
///
/// Returns a note worth telling on the console, if any, and a message for the user (a damaged
/// file set aside, stations that could not be read or only in part).
pub fn open_station_database(
    data: Option<&Path>,
    delphi_database: Option<&Path>,
) -> Result<(StationDatabase, Option<String>, Option<String>), DatabaseError> {
    use i18n::{station_db as S, tr};
    let Some(data) = data else {
        return Ok((StationDatabase::new(), None, None));
    };
    let dir = data.join("Database");
    let native = dir.join(stationdb::NATIVE_FILE);
    let legacy = dir.join(stationdb::LEGACY_FILE);
    let mut note = None;
    if !native.exists()
        && !legacy.exists()
        && let Some(src) = delphi_database.filter(|p| p.is_file())
        && let Err(e) =
            portable::fs::create_dir_all(&dir).and_then(|_| portable::fs::copy(src, &legacy))
    {
        note = Some(format!("{}: {e}", src.display()));
    }
    match StationDatabase::open_or_import(&dir, &mut |_, _| {}) {
        Ok((db, outcome)) => {
            let mut report = None;
            let imported = matches!(outcome, stationdb::OpenOutcome::Imported(_));
            let n = match outcome {
                stationdb::OpenOutcome::Imported(r) => {
                    report = import_damaged_report(&legacy, &r);
                    Some(format!("station database imported: {} stations", db.len()))
                }
                stationdb::OpenOutcome::Damaged { file, backup, error } => {
                    report = Some(tr!(
                        S::DATABASE_SAVED,
                        file.display().to_string(),
                        backup.display().to_string()
                    ));
                    Some(format!(
                        "station database damaged ({error}), kept as {}",
                        backup.display()
                    ))
                }
                stationdb::OpenOutcome::Loaded => {
                    report = skipped_report(&native, db.skipped_stations());
                    None
                }
                stationdb::OpenOutcome::New => None,
            };
            // entries without a valid callsign: left out, the file kept
            let file = if imported { &legacy } else { &native };
            if let Some(r) = rejected_report(file, db.rejected_stations()) {
                report = Some(report.map_or(r.clone(), |old| format!("{old}\r\r{r}")));
            }
            let mut note = note.or(n);
            // entries of one station (old and new form of the SSID) merged: for the log
            let merged = db.merged_stations();
            if !merged.is_empty() {
                let list: Vec<String> = merged.iter().map(|m| m.to_string()).collect();
                let text = format!("station database: {}", list.join(", "));
                note = Some(note.map_or(text.clone(), |n| format!("{n}; {text}")));
            }
            Ok((db, note, report))
        }
        // no database: the program cannot start
        Err(source) => Err(DatabaseError { dir, source }),
    }
}

/// Most stations a report lists by name.
const REPORT_STATIONS: usize = 20;

/// The message about the stations an import could read only in part, with the error of each;
/// `None` if all were read.
pub fn import_damaged_report(
    file: &Path,
    report: &stationdb::legacy::ImportReport,
) -> Option<String> {
    if report.damaged.is_empty() {
        return None;
    }
    let mut lines: Vec<String> =
        report.damaged.iter().take(REPORT_STATIONS).map(|(c, e)| format!("{c} ({e})")).collect();
    if report.damaged.len() > REPORT_STATIONS {
        lines.push("…".into());
    }
    Some(i18n::tr!(i18n::station_db::IMPORT_DAMAGED, file.display().to_string(), lines.join("\r")))
}

/// The message about the stations of the native file that could not be read, with the error
/// of each; `None` if all were read.
pub fn skipped_report(file: &Path, skipped: &[stationdb::SkippedStation]) -> Option<String> {
    use i18n::{station_db as S, tr};
    if skipped.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = skipped
        .iter()
        .take(REPORT_STATIONS)
        .map(|s| {
            // without a readable callsign: its place in the file
            let name = if s.call.is_empty() {
                tr!(S::STATION_NUMBER, s.index + 1)
            } else {
                s.call.clone()
            };
            format!("{name} ({})", s.error)
        })
        .collect();
    if skipped.len() > REPORT_STATIONS {
        lines.push("…".into());
    }
    Some(tr!(S::STATIONS_SKIPPED, file.display().to_string(), lines.join("\r")))
}

/// The message about the stations of `file` left out because their callsign is invalid;
/// `None` if there are none.
pub fn rejected_report(file: &Path, rejected: &[String]) -> Option<String> {
    if rejected.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = rejected.iter().take(REPORT_STATIONS).cloned().collect();
    if rejected.len() > REPORT_STATIONS {
        lines.push("…".into());
    }
    Some(i18n::tr!(
        i18n::station_db::STATIONS_REJECTED,
        file.display().to_string(),
        lines.join("\r")
    ))
}

/// Where the earlier Paxon (Delphi) keeps its station database:
/// `%APPDATA%\Ulf Haueisen\Paxon\Database\Stations.pxd`. Windows only.
pub fn delphi_database_path() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    dirs::config_dir()
        .map(|d| d.join("Ulf Haueisen").join("Paxon").join("Database").join(stationdb::LEGACY_FILE))
}
