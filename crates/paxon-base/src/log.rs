//! The error log: what went wrong without a message for the user goes to stderr and, as
//! the program has no console on Windows, into `paxon.log` in the folder of the program's
//! data (`paxon-core.log` for the core, [`init_core`]). The file stays small: once it has grown
//! to [`MAX_SIZE`] it becomes `paxon.log.old` (replacing the one before) and a new file is begun.

use portable::time::{SystemTime, UNIX_EPOCH};
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
    /// Whether errors and notices go to the system's log too ([`to_system_log`]).
    system: bool,
}

static LOG: Mutex<Log> = Mutex::new(Log {
    folder: None,
    names: (FILE, OLD_FILE),
    stderr: true,
    last: None,
    system: false,
});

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

/// From now on errors and notices go to the system's log too (K-10): the core as a service,
/// whose stderr nobody reads on Windows and macOS (under systemd it is in the journal).
pub fn to_system_log() {
    lock().system = true;
}

/// An entry that is no error (connections of clients).
pub fn info(text: impl Display) {
    record(&text.to_string(), Level::Info);
}

/// An entry that is no error and goes to the system's log as well: the core's start and end,
/// refused connections.
pub fn notice(text: impl Display) {
    record(&text.to_string(), Level::Notice);
}

/// An error for the log: to stderr and into the file (and the system's log).
pub fn error(text: impl Display) {
    record(&text.to_string(), Level::Error);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Notice,
    Error,
}

/// A line on stderr. Not `eprintln!`, which panics where it cannot write: the terminal the
/// program was started from may be closed by now.
pub fn to_stderr(text: impl Display) {
    #[cfg(not(target_family = "wasm"))]
    let _ = writeln!(std::io::stderr(), "{text}");
    #[cfg(target_family = "wasm")]
    web_sys::console::error_1(&text.to_string().into());
}

fn record(text: &str, level: Level) {
    if lock().stderr {
        to_stderr(text);
    }
    if write(text) && level != Level::Info && lock().system {
        #[cfg(not(test))]
        system::report(level == Level::Error, text);
        #[cfg(test)]
        tests::REPORTED.lock().unwrap().push(text.to_string());
    }
}

/// An entry for the file only (stderr has it already); false: the same text was written just
/// before.
pub fn write(text: &str) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut log = lock();
    // an error that comes with every event fills neither the file nor the disk
    if log.last.as_ref().is_some_and(|(t, at)| t == text && now.saturating_sub(*at) < REPEAT_SECS) {
        return false;
    }
    log.last = Some((text.to_string(), now));
    if let Some(folder) = &log.folder {
        // a log that cannot be written is nothing to report
        let _ = append(folder, log.names, &entry(now, text), MAX_SIZE);
    }
    true
}

/// The Windows event log: the application log, source [`system::SOURCE`] (registered with the
/// service; its messages those of `EventCreate.exe`, each only the entry's text, `%1`).
#[cfg(windows)]
pub mod system {
    use std::sync::OnceLock;

    use windows_sys::Win32::System::EventLog::{
        EVENTLOG_ERROR_TYPE, EVENTLOG_INFORMATION_TYPE, RegisterEventSourceW, ReportEventW,
    };

    /// The event source, the service's name.
    pub const SOURCE: &str = "PaxonCore";
    /// The events of a notice and of an error (messages of `EventCreate.exe`).
    const NOTICE: u32 = 1;
    const ERROR: u32 = 2;

    pub fn report(error: bool, text: &str) {
        static SOURCE_HANDLE: OnceLock<usize> = OnceLock::new();
        let source = *SOURCE_HANDLE.get_or_init(|| {
            let name: Vec<u16> = SOURCE.encode_utf16().chain([0]).collect();
            // SAFETY: a NUL-terminated name; the handle stays open while the program runs
            unsafe { RegisterEventSourceW(std::ptr::null(), name.as_ptr()) as usize }
        });
        if source == 0 {
            return;
        }
        let text: Vec<u16> = text.replace('\0', " ").encode_utf16().chain([0]).collect();
        let strings = [text.as_ptr()];
        let (kind, event) =
            if error { (EVENTLOG_ERROR_TYPE, ERROR) } else { (EVENTLOG_INFORMATION_TYPE, NOTICE) };
        // SAFETY: an open source and a NUL-terminated text that lives through the call
        unsafe {
            ReportEventW(
                source as _,
                kind,
                0,
                event,
                std::ptr::null_mut(),
                1,
                0,
                strings.as_ptr(),
                std::ptr::null(),
            );
        }
    }
}

/// macOS: syslog, which the unified log takes (`log show --predicate 'process == "paxon-core"'`).
#[cfg(target_os = "macos")]
mod system {
    pub fn report(error: bool, text: &str) {
        static OPEN: std::sync::Once = std::sync::Once::new();
        // SAFETY: a static identifier
        OPEN.call_once(|| unsafe {
            libc::openlog(c"paxon-core".as_ptr(), libc::LOG_PID, libc::LOG_DAEMON)
        });
        let Ok(text) = std::ffi::CString::new(text.replace('\0', " ")) else { return };
        let level = if error { libc::LOG_ERR } else { libc::LOG_NOTICE };
        // SAFETY: a format with one text, and that text NUL-terminated
        unsafe { libc::syslog(level, c"%s".as_ptr(), text.as_ptr()) };
    }
}

/// Elsewhere stderr is the system's log (systemd's journal).
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    pub fn report(_error: bool, _text: &str) {}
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
    if portable::fs::metadata(&path).is_ok_and(|m| m.len() >= max) {
        let old = folder.join(old);
        let _ = portable::fs::remove_file(&old);
        portable::fs::rename(&path, &old)?;
    }
    let mut f = portable::fs::OpenOptions::new().create(true).append(true).open(&path)?;
    f.write_all(line.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What would have gone to the system's log.
    pub(super) static REPORTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// K-10: errors and notices go to the system's log once it is asked for, an entry repeated
    /// at once not again, the others not at all.
    #[test]
    fn the_system_log_gets_errors_and_notices() {
        let id = std::process::id();
        let reported = |t: &str| REPORTED.lock().unwrap().iter().filter(|r| *r == t).count();
        let before = format!("error before {id}");
        error(&before);
        to_system_log();
        let (e, n, i) = (format!("error {id}"), format!("notice {id}"), format!("info {id}"));
        error(&e);
        error(&e);
        notice(&n);
        info(&i);
        assert_eq!((reported(&before), reported(&e), reported(&n), reported(&i)), (0, 1, 1, 0));
    }

    /// Writes into the system's log (on Windows the application log, source PaxonCore; on
    /// macOS the unified log), to be looked at there.
    #[test]
    #[ignore]
    fn writes_into_the_system_log() {
        system::report(false, "a notice of the test writes_into_the_system_log");
        system::report(true, "an error of the test writes_into_the_system_log");
    }

    /// The terminal a program was started from is closed while it runs on: what it says there
    /// is lost, nothing else. The test runs itself again as that program.
    #[test]
    fn nobody_reads_the_error_output() {
        use std::process::{Command, Stdio};
        const PROGRAM: &str = "PAXON_TEST_NOBODY_READS";
        if std::env::var_os(PROGRAM).is_some() {
            // until the other end is closed
            let _ = std::io::stdin().read_line(&mut String::new());
            error("nobody reads this");
            return;
        }
        let mut program = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "log::tests::nobody_reads_the_error_output", "--nocapture"])
            .env(PROGRAM, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(program.stderr.take());
        drop(program.stdin.take());
        assert!(program.wait().unwrap().success());
    }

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
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), "one\ntwo\n");
        assert!(!old.exists());
        // over the size with the third: the next entry begins a new file, the one before is
        // kept once
        append(dir.path(), (FILE, OLD_FILE), "three\n", 10).unwrap();
        append(dir.path(), (FILE, OLD_FILE), "four\n", 10).unwrap();
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), "four\n");
        assert_eq!(portable::fs::read_to_string(&old).unwrap(), "one\ntwo\nthree\n");
        append(dir.path(), (FILE, OLD_FILE), "0123456789\n", 10).unwrap();
        append(dir.path(), (FILE, OLD_FILE), "five\n", 10).unwrap();
        assert_eq!(portable::fs::read_to_string(&file).unwrap(), "five\n");
        assert_eq!(portable::fs::read_to_string(&old).unwrap(), "four\n0123456789\n");
        // a folder that is not there: an error, nothing else
        assert!(append(&dir.path().join("none"), (FILE, OLD_FILE), "x\n", 10).is_err());
    }
}
