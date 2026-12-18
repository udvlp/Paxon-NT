//! The error log: what went wrong without a message for the user goes to stderr and, as
//! the program has no console on Windows, into `paxon.log` in the folder of the program's
//! data (`paxon-core.log` for the core, [`init_core`]). The file stays small: once it has grown
//! to [`MAX_SIZE`] it becomes `paxon.log.old` (replacing the one before) and a new file is begun.

use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The name of the log in the data folder.
pub const FILE: &str = "paxon.log";
/// The log before the current one.
pub const OLD_FILE: &str = "paxon.log.old";
/// The core's log and the one before it.
pub const CORE_FILE: &str = "paxon-core.log";
pub const CORE_OLD_FILE: &str = "paxon-core.log.old";
/// The size from which the log is begun anew.
pub const MAX_SIZE: u64 = 256 * 1024;
/// A longer entry is cut (chars).
const MAX_ENTRY: usize = 4000;
/// The same text again is not written within this time.
const REPEAT_SECS: u64 = 60;

struct Log {
    /// The folder of the file; None until [`init`]: stderr only.
    folder: Option<PathBuf>,
    /// The names of the file and of the one before it.
    names: (&'static str, &'static str),
    /// Whether the entries go to stderr as well.
    stderr: bool,
    /// The last entry and when it was written (seconds since 1970).
    last: Option<(String, u64)>,
}

static LOG: Mutex<Log> =
    Mutex::new(Log { folder: None, names: (FILE, OLD_FILE), stderr: true, last: None });

fn lock() -> std::sync::MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(|e| e.into_inner())
}

/// From now on the entries go into `paxon.log` in `folder` too (the program's data folder).
pub fn init(folder: &Path) {
    lock().folder = Some(folder.to_path_buf());
}

/// From now on the entries go into `paxon-core.log` in `folder`, and to stderr only with
/// `stderr` (the core in the foreground).
pub fn init_core(folder: &Path, stderr: bool) {
    let mut log = lock();
    log.folder = Some(folder.to_path_buf());
    log.names = (CORE_FILE, CORE_OLD_FILE);
    log.stderr = stderr;
}

/// An entry that is no error (the core's start and end, connections of clients).
pub fn info(text: impl Display) {
    error(text)
}

/// An error for the log: to stderr and into the file.
pub fn error(text: impl Display) {
    let text = text.to_string();
    if lock().stderr {
        eprintln!("{text}");
    }
    write(&text);
}

/// An entry for the file only (stderr has it already).
pub fn write(text: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut log = lock();
    // an error that comes with every event fills neither the file nor the disk
    if log.last.as_ref().is_some_and(|(t, at)| t == text && now.saturating_sub(*at) < REPEAT_SECS) {
        return;
    }
    log.last = Some((text.to_string(), now));
    if let Some(folder) = &log.folder {
        // a log that cannot be written is nothing to report
        let _ = append(folder, log.names, &entry(now, text), MAX_SIZE);
    }
}

/// The line of an entry: the time (UTC), then the text with its line breaks as " | ".
fn entry(secs: u64, text: &str) -> String {
    let (y, mo, d) = civil(secs / 86400);
    let t = secs % 86400;
    let text: String = text.chars().take(MAX_ENTRY).collect();
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim_end().replace('\n', " | ");
    format!("{y:04}-{mo:02}-{d:02} {:02}:{:02}:{:02}Z {text}\n", t / 3600, t / 60 % 60, t % 60)
}

/// Year, month and day of a day counted from 1970-01-01.
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + u64::from(m <= 2), m, d)
}

/// Appends `line` to the log in `folder`; a log of `max` bytes or more becomes the old one
/// first.
fn append(folder: &Path, (file, old): (&str, &str), line: &str, max: u64) -> std::io::Result<()> {
    let path = folder.join(file);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() >= max) {
        let old = folder.join(old);
        let _ = std::fs::remove_file(&old);
        std::fs::rename(&path, &old)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    f.write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_have_the_time_and_one_line() {
        assert_eq!(entry(0, "x"), "1970-01-01 00:00:00Z x\n");
        // 2024-02-29 12:34:56 UTC
        assert_eq!(
            entry(1_709_210_096, "a.toml: denied\r\nmore\rlast\n"),
            "2024-02-29 12:34:56Z a.toml: denied | more | last\n"
        );
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(civil(20_088), (2024, 12, 31));
        let long = "ä".repeat(MAX_ENTRY + 50);
        assert_eq!(entry(0, &long).chars().count(), "1970-01-01 00:00:00Z \n".len() + MAX_ENTRY);
    }

    #[test]
    fn the_log_is_appended_to_and_stays_small() {
        let dir = tempfile::tempdir().unwrap();
        let (file, old) = (dir.path().join(FILE), dir.path().join(OLD_FILE));
        append(dir.path(), (FILE, OLD_FILE), "one\n", 10).unwrap();
        append(dir.path(), (FILE, OLD_FILE), "two\n", 10).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        assert!(!old.exists());
        // over the size with the third: the next entry begins a new file, the one before is
        // kept once
        append(dir.path(), (FILE, OLD_FILE), "three\n", 10).unwrap();
        append(dir.path(), (FILE, OLD_FILE), "four\n", 10).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "four\n");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "one\ntwo\nthree\n");
        append(dir.path(), (FILE, OLD_FILE), "0123456789\n", 10).unwrap();
        append(dir.path(), (FILE, OLD_FILE), "five\n", 10).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "five\n");
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "four\n0123456789\n");
        // a folder that is not there: an error, nothing else
        assert!(append(&dir.path().join("none"), (FILE, OLD_FILE), "x\n", 10).is_err());
    }
}
