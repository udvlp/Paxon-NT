//! Sending files from the send wizard: the jobs for the files chosen or the text typed, and
//! the protocol that sends them on a connection. Free of windows; the wizard itself is in the
//! program (app/sendfile_dlg.rs).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use i18n::tr;
use paxcore::{ChannelInfo, ConnectionInfo, Protocol};
use transfer::{PrepareError, Preprocessor, SendJob};

use crate::ext::Shared;
use crate::transfers::TransferProtocol;

pub use transfer::Protocol as SendProtocol;

/// Smallest and largest size of a BinSplit part in kB.
pub const MIN_PART_KB: u32 = 5;
pub const MAX_PART_KB: u32 = 10240;
/// The most parts a file is split into (a receiver takes no more).
pub const MAX_PARTS: u64 = 0xFFFF;

/// Column at which typed text is wrapped.
const WRAP_COLUMN: usize = 78;

/// What a protocol needs to know about the connection of a channel.
pub fn connection_info(c: &ChannelInfo) -> ConnectionInfo {
    ConnectionInfo {
        channel: c.channel,
        port: c.port,
        my_call: c.my_call.clone(),
        call: c.call.clone(),
        digis: c.digis.clone(),
        outgoing: c.outgoing,
        station_type: c.station_type,
        bin_mode: c.bin_mode,
    }
}

/// The protocol that sends `job`, an entry of the connection's send queue.
pub fn protocol(shared: Arc<Shared>, job: SendJob, info: &ConnectionInfo) -> Box<dyn Protocol> {
    Box::new(TransferProtocol::send(shared, job, info))
}

/// Signing of text with GnuPG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PgpSign {
    /// Fingerprint of the private key.
    pub key: String,
    pub comment: String,
}

/// What applies to all files of one send.
#[derive(Clone, Debug)]
pub struct Options {
    pub protocol: SendProtocol,
    /// Text before and after each file (unchecked: None), as typed (CR LF line ends).
    pub text_before: Option<String>,
    pub text_after: Option<String>,
    /// Size of a BinSplit part in kB; None: no splitting (only AutoBin and Didadit split).
    pub part_kb: Option<u32>,
    /// Folder for the part files.
    pub temp_dir: PathBuf,
    /// "Paxon 3.8" for the BinSplit header.
    pub app_version: String,
    /// Sign text (text protocol only).
    pub pgp: Option<PgpSign>,
}

impl Options {
    pub fn new(protocol: SendProtocol) -> Options {
        Options {
            protocol,
            text_before: None,
            text_after: None,
            part_kb: None,
            temp_dir: std::env::temp_dir(),
            app_version: format!("Paxon {}", crate::version::VERSION),
            pgp: None,
        }
    }

    /// The memo text as the preprocessor gets it: Windows-1252, CR at the end.
    fn memo(text: &Option<String>) -> Vec<u8> {
        let Some(s) = text else { return Vec::new() };
        let mut b = transfer::to_ansi(s);
        if b.last().is_some_and(|&c| c != b'\r') {
            b.push(b'\r');
        }
        b
    }
}

/// A file of the wizard's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub path: PathBuf,
    pub size: u64,
    /// The parts to send (index = part - 1); None: all.
    pub parts: Option<Vec<bool>>,
}

impl FileEntry {
    pub fn new(path: impl Into<PathBuf>) -> FileEntry {
        let path = path.into();
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        FileEntry { path, size, parts: None }
    }

    pub fn name(&self) -> String {
        file_name(&self.path)
    }
}

/// Whether two paths are the same as the file system of the wizard's files compares names:
/// without case on Windows, as they are written elsewhere ("A.txt" and "a.txt" are two files
/// there).
pub fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
    } else {
        a == b
    }
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Number of parts of a file of `size` bytes in parts of `kb` kB (at least one).
pub fn part_count(size: u64, kb: u32) -> u64 {
    let j = kb.max(1) as u64 * 1024;
    if size == 0 { 1 } else { (size - 1) / j + 1 }
}

/// Why a file was not queued.
#[derive(Debug)]
pub enum SendError {
    /// More than 2 GB.
    TooLarge(String),
    /// More than 65535 parts.
    TooManyParts(String),
    /// The file cannot be read.
    Open(String, std::io::Error),
    Prepare(PrepareError),
    /// GnuPG refused or failed.
    Pgp(String),
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SendError::TooLarge(n) => f.write_str(&tr!(i18n::send_file::FILE_TOO_LARGE, n)),
            SendError::TooManyParts(n) => {
                f.write_str(&tr!(i18n::send_file::FILE_TOO_MANY_PARTS, n))
            }
            // (the wizard asks whether to try again instead, see `open`)
            SendError::Open(n, e) => write!(f, "{n}: {e}"),
            SendError::Prepare(e) => f.write_str(&crate::transfers::prepare_error_text(e)),
            SendError::Pgp(e) => f.write_str(&tr!(i18n::send_file_prepare::PGP_SIGN_ERROR, e)),
        }
    }
}

impl std::error::Error for SendError {}

/// Signs `data` with GnuPG. It waits for gpg and the passphrase entry: not on the UI thread.
fn sign(data: &[u8], pgp: &PgpSign) -> Result<Vec<u8>, SendError> {
    if pgp.key.is_empty() {
        return Err(SendError::Pgp(tr!(i18n::send_file_prepare::NO_PGP_KEY).into()));
    }
    let failed = |e| SendError::Pgp(crate::pgpcheck::error_text(&e));
    let gpg = services::pgp::Gpg::new().map_err(failed)?;
    gpg.sign(&pgp.key, &pgp.comment, data).map_err(failed)
}

/// The size of a part that applies to `opts` (only AutoBin and Didadit split).
fn part_kb(opts: &Options) -> Option<u32> {
    let binary = matches!(opts.protocol, SendProtocol::AutoBin | SendProtocol::Didadit);
    opts.part_kb.filter(|_| binary)
}

/// What is checked before a file is opened: at most 2 GB (larger sizes cannot be announced)
/// and at most 65535 parts (a receiver takes no more). A file that is not there passes; opening
/// it fails then.
pub fn check(entry: &FileEntry, opts: &Options) -> Result<(), SendError> {
    let Ok(size) = std::fs::metadata(&entry.path).map(|m| m.len()) else { return Ok(()) };
    if size > i32::MAX as u64 {
        return Err(SendError::TooLarge(entry.name()));
    }
    if let Some(kb) = part_kb(opts)
        && part_count(size, kb) > MAX_PARTS
    {
        return Err(SendError::TooManyParts(entry.name()));
    }
    Ok(())
}

/// Opens the file of `entry`: others may only read it then, and it stays open until it is
/// sent.
pub fn open(entry: &FileEntry) -> std::io::Result<std::fs::File> {
    transfer::open_deny_write(&entry.path)
}

/// The jobs for one file of the list: checked (`check`), opened (`open`) and made
/// (`opened_file_jobs`).
pub fn file_jobs(entry: &FileEntry, opts: &Options) -> Result<Vec<SendJob>, SendError> {
    check(entry, opts)?;
    let file = open(entry).map_err(|e| SendError::Open(entry.name(), e))?;
    opened_file_jobs(entry, file, opts)
}

/// The jobs for the file of `entry`, opened as `file`: split into BinSplit parts if asked for,
/// signed if it goes as text with PGP.
pub fn opened_file_jobs(
    entry: &FileEntry,
    mut file: std::fs::File,
    opts: &Options,
) -> Result<Vec<SendJob>, SendError> {
    let name = entry.name();
    let part_kb = part_kb(opts);
    let before = Options::memo(&opts.text_before);
    let after = Options::memo(&opts.text_after);
    if let (SendProtocol::Text, Some(pgp)) = (opts.protocol, &opts.pgp) {
        // the signed text in place of the file
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut data)
            .map_err(|e| SendError::Open(name.clone(), e))?;
        drop(file);
        // signed as it goes on the air: a UTF-8 file as Windows-1252 (TR-18)
        let data = transfer::text_file_to_ansi(&data).unwrap_or(data);
        let signed = sign(&data, pgp)?;
        let n = transfer::to_ansi(&name);
        let mut job = SendJob::memory(signed, n.clone(), SendProtocol::Text);
        job.text_before = transfer::text_before(&transfer::insert_values(&before, &n, &n, 1, 1));
        job.text_after = transfer::text_after(&transfer::insert_values(&after, &n, &n, 1, 1));
        return Ok(vec![job]);
    }
    let pre = Preprocessor {
        file: entry.path.clone(),
        protocol: opts.protocol,
        text_before: before,
        text_after: after,
        size_per_part: part_kb.unwrap_or(0),
        selected_parts: entry.parts.clone(),
        temp_dir: opts.temp_dir.clone(),
        app_version: opts.app_version.clone(),
    };
    let mut jobs = pre.prepare().map_err(SendError::Prepare)?;
    // the file itself (not split): sent from the handle opened now; the parts of a split
    // file are temporary files of their own, the file is closed once they are made
    if let [job] = jobs.as_mut_slice()
        && !job.is_temporary()
    {
        job.set_file(file);
    }
    Ok(jobs)
}

/// The text typed into the wizard as it is sent: lines end in CR, each wrapped at 78 columns
/// if asked for, Windows-1252.
pub fn typed_text(text: &str, wrap: bool) -> Vec<u8> {
    let s = transfer::to_ansi(&text.replace("\r\n", "\r").replace('\n', "\r"));
    let mut out = Vec::with_capacity(s.len());
    for line in s.split_inclusive(|&b| b == b'\r') {
        if wrap {
            out.extend(paxcore::text::wrap(line, WRAP_COLUMN));
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

/// The job for the text typed into the wizard (sent with the text protocol, signed if asked).
pub fn text_job(text: &str, wrap: bool, opts: &Options) -> Result<SendJob, SendError> {
    let mut data = typed_text(text, wrap);
    if let Some(pgp) = &opts.pgp {
        data = sign(&data, pgp)?;
    }
    let n = b"???";
    // "???", in the queue as "___"
    let mut job = SendJob::memory(data, n.to_vec(), SendProtocol::Text);
    job.text_before = transfer::text_before(&transfer::insert_values(
        &Options::memo(&opts.text_before),
        n,
        n,
        1,
        1,
    ));
    job.text_after = transfer::text_after(&transfer::insert_values(
        &Options::memo(&opts.text_after),
        n,
        n,
        1,
        1,
    ));
    Ok(job)
}

/// The parts chosen ("nur Teile 1..3, 5."), "keine Teile
/// ausgewählt" for none.
pub fn parts_text(parts: &[bool]) -> String {
    let Some(high) = parts.iter().rposition(|&p| p) else {
        return tr!(i18n::send_file::NO_PARTS).into();
    };
    let count = parts[..=high].iter().filter(|&&p| p).count();
    let mut s = String::new();
    let mut run = false;
    for n in 0..=high {
        if !parts[n] {
            continue;
        }
        if n < high && parts[n + 1] {
            if !run {
                run = true;
                s.push_str(&format!("{}..", n + 1));
            }
        } else {
            run = false;
            s.push_str(&(n + 1).to_string());
            if n < high {
                s.push_str(", ");
            }
        }
    }
    if count > 1 { tr!(i18n::send_file::ONLY_PARTS, s) } else { tr!(i18n::send_file::ONLY_PART, s) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_compare_as_the_file_system_does() {
        let p = Path::new;
        assert!(same_path(p("/tmp/A.txt"), p("/tmp/A.txt")));
        assert!(!same_path(p("/tmp/A.txt"), p("/tmp/B.txt")));
        // two files except on Windows
        assert_eq!(same_path(p("/tmp/A.txt"), p("/tmp/a.txt")), cfg!(windows));
        assert_eq!(same_path(p("/tmp/Ärger.txt"), p("/tmp/ärger.txt")), cfg!(windows));
    }

    #[test]
    fn parts_as_delphi_shows_them() {
        assert_eq!(parts_text(&[true, true, true, false, true]), "nur Teile 1..3, 5.");
        assert_eq!(parts_text(&[false, true, false]), "nur Teil 2.");
        assert_eq!(parts_text(&[false, false]), "keine Teile ausgewählt");
        assert_eq!(part_count(0, 5), 1);
        assert_eq!(part_count(5120, 5), 1);
        assert_eq!(part_count(5121, 5), 2);
    }

    #[test]
    fn typed_text_has_cr_line_ends() {
        assert_eq!(typed_text("a\r\nb\nä", false), b"a\rb\r\xe4");
        let long = "wort ".repeat(30);
        let out = typed_text(&long, true);
        assert!(out.split(|&b| b == b'\r').all(|l| l.len() <= 78));
    }

    /// Typed text waits in the queue as "___" ("???" made a file name).
    #[test]
    fn typed_text_is_named_in_the_queue() {
        let job = text_job("Hallo", false, &Options::new(SendProtocol::Text)).unwrap();
        assert_eq!(job.target_name(), b"___");
    }

    /// Fertigstellen opens the file; it cannot be written until it has been sent.
    #[cfg(windows)]
    #[test]
    fn a_queued_file_cannot_be_written() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("brief.txt");
        std::fs::write(&p, b"Hallo").unwrap();
        let jobs = file_jobs(&FileEntry::new(&p), &Options::new(SendProtocol::AutoBin)).unwrap();
        assert!(std::fs::OpenOptions::new().write(true).open(&p).is_err());
        assert!(std::fs::read(&p).is_ok(), "reading stays possible");
        drop(jobs);
        assert!(std::fs::OpenOptions::new().write(true).open(&p).is_ok());
    }

    #[test]
    fn jobs_of_a_file_in_parts() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bild.jpg");
        std::fs::write(&p, vec![7u8; 12 * 1024]).unwrap();
        let mut opts = Options::new(SendProtocol::Didadit);
        opts.temp_dir = dir.path().to_path_buf();
        opts.part_kb = Some(5);
        opts.text_before = Some("s rubrik %n (%p/%q)".into());
        let mut e = FileEntry::new(&p);
        e.parts = Some(vec![true, false, true]);
        let jobs = file_jobs(&e, &opts).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].target_name, b"bild.b01");
        assert_eq!(jobs[1].text_before, b"s rubrik bild.b03 (03/03)\r");
        // text: not split
        opts.protocol = SendProtocol::Text;
        assert_eq!(file_jobs(&e, &opts).unwrap().len(), 1);
        // a missing file passes the check, opening it fails (the wizard asks again)
        let missing = FileEntry::new(dir.path().join("fehlt.txt"));
        assert!(check(&missing, &opts).is_ok());
        assert!(open(&missing).is_err());
        assert!(matches!(file_jobs(&missing, &opts), Err(SendError::Open(..))));
    }
}
