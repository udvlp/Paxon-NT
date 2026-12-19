//! Files to send: the job, the
//! queue of a connection, and the preparation that splits a file into BinSplit parts and fills
//! in the texts before and after it.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use jiff::civil::DateTime;
use jiff::tz::TimeZone;

use crate::common::*;

/// Readable and seekable file data.
pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

/// Protocol of a file to send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// As text, line endings converted to CR.
    Text,
    AutoBin,
    Didadit,
    /// Encoded with 7Plus, its parts one after the other as text.
    SevenPlus,
    /// As text between ` go_text. NAME` and ` stop_text.`: stored under its name at the
    /// other station.
    GoText,
}

/// Where the data of a file to send comes from.
#[derive(Clone, Debug)]
pub enum Source {
    File(PathBuf),
    /// Data in memory (e.g. a PGP-signed text); no file date.
    Memory(Vec<u8>),
}

impl Source {
    /// Opens the data: stream, size and modification time.
    pub(crate) fn open(&self) -> std::io::Result<(Box<dyn ReadSeek>, u64, Option<SystemTime>)> {
        match self {
            Source::File(p) => {
                let f = File::open(p)?;
                let m = f.metadata()?;
                Ok((Box::new(f), m.len(), m.modified().ok()))
            }
            Source::Memory(v) => {
                Ok((Box::new(std::io::Cursor::new(v.clone())), v.len() as u64, None))
            }
        }
    }
}

/// A temporary file of Paxon's own (a BinSplit part): deleted when dropped, on every path, sent
/// or not.
#[derive(Debug)]
pub struct TempFile(PathBuf);

impl TempFile {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Opens a file to send for reading. Others may read it but not write it while it is open
/// (on Windows; elsewhere a plain open).
pub fn open_deny_write(path: &Path) -> std::io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path)
    }
    #[cfg(not(windows))]
    {
        File::open(path)
    }
}

/// A file to send.
#[derive(Debug)]
pub struct SendJob {
    pub source: Source,
    /// Name announced to the receiver (Windows-1252); empty: the source name.
    pub target_name: Vec<u8>,
    pub protocol: Protocol,
    /// Text sent before the file, with `^X` control characters (see [`text_before`]).
    pub text_before: Vec<u8>,
    /// Text sent after a complete file (see [`text_after`]).
    pub text_after: Vec<u8>,
    /// The file of [`Source::File`], opened when the job was made ([`SendJob::open`]) and
    /// kept until it is sent; `None`: opened when sending starts.
    file: Option<File>,
    /// The source is a temporary file (a BinSplit part), deleted with the job or with the
    /// transfer that sends it.
    temp: Option<TempFile>,
}

impl SendJob {
    pub fn new(path: impl Into<PathBuf>, protocol: Protocol) -> Self {
        Self {
            source: Source::File(path.into()),
            target_name: Vec::new(),
            protocol,
            text_before: Vec::new(),
            text_after: Vec::new(),
            file: None,
            temp: None,
        }
    }

    /// A file opened now ([`open_deny_write`]); the handle is kept until the file is sent.
    pub fn open(path: impl Into<PathBuf>, protocol: Protocol) -> std::io::Result<Self> {
        let mut job = Self::new(path, protocol);
        if let Source::File(p) = &job.source {
            job.file = Some(open_deny_write(p)?);
        }
        Ok(job)
    }

    /// Data in memory, announced as `target_name`.
    pub fn memory(data: Vec<u8>, target_name: Vec<u8>, protocol: Protocol) -> Self {
        Self {
            source: Source::Memory(data),
            target_name,
            protocol,
            text_before: Vec::new(),
            text_after: Vec::new(),
            file: None,
            temp: None,
        }
    }

    /// A temporary part file that is deleted with the job.
    fn temporary(path: PathBuf, protocol: Protocol) -> Self {
        let mut job = Self::new(path.clone(), protocol);
        job.temp = Some(TempFile(path));
        job
    }

    /// Keeps `file` (the source, opened by the caller) until the job is sent.
    pub fn set_file(&mut self, file: File) {
        self.file = Some(file);
    }

    /// Whether the source is a temporary file of Paxon's own.
    pub fn is_temporary(&self) -> bool {
        self.temp.is_some()
    }

    /// The data to send: stream, size and modification time. The handle opened with the job
    /// if there is one.
    pub(crate) fn open_source(
        &mut self,
    ) -> std::io::Result<(Box<dyn ReadSeek>, u64, Option<SystemTime>)> {
        match self.file.take() {
            Some(f) => {
                let m = f.metadata()?;
                Ok((Box::new(f), m.len(), m.modified().ok()))
            }
            None => self.source.open(),
        }
    }

    /// The temporary file, for the transfer to delete once it has ended.
    pub(crate) fn take_temp(&mut self) -> Option<TempFile> {
        self.temp.take()
    }

    /// The announced file name: the target name, or the plain name of the source.
    pub fn target_name(&self) -> Vec<u8> {
        if !self.target_name.is_empty() {
            return target_file_name(&self.target_name);
        }
        match &self.source {
            Source::File(p) => target_file_name(&to_ansi(
                &p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
            )),
            Source::Memory(_) => Vec::new(),
        }
    }
}

/// Starts sending a job on a connection.
pub fn start_send(job: SendJob, ctx: Context) -> std::io::Result<(Box<dyn Transfer>, Output)> {
    start_send_until(job, ctx, &AtomicBool::new(false))
}

/// [`start_send`] that gives up the checksum of a large file once `stop` is set (the
/// connection has ended); the error is then `Interrupted`.
pub fn start_send_until(
    job: SendJob,
    ctx: Context,
    stop: &AtomicBool,
) -> std::io::Result<(Box<dyn Transfer>, Output)> {
    Ok(match job.protocol {
        Protocol::Didadit => {
            let (t, o) = crate::didadit::DidaditSend::start_until(job, ctx, stop)?;
            (Box::new(t), o)
        }
        Protocol::AutoBin => {
            let (t, o) = crate::autobin::AutoBinSend::start_until(job, ctx, stop)?;
            (Box::new(t), o)
        }
        Protocol::Text | Protocol::SevenPlus | Protocol::GoText => {
            let (t, o) = crate::text_send::TextSend::start(job, ctx)?;
            (Box::new(t), o)
        }
    })
}

////////////////////////////////////////////////////////////////////////////////////////////////

/// Files waiting to be sent on a connection. The first one is sent next.
#[derive(Debug, Default)]
pub struct SendFileQueue {
    items: VecDeque<SendJob>,
}

impl SendFileQueue {
    pub fn enqueue(&mut self, job: SendJob) {
        self.items.push_back(job);
    }

    pub fn dequeue(&mut self) -> Option<SendJob> {
        self.items.pop_front()
    }

    pub fn current(&self) -> Option<&SendJob> {
        self.items.front()
    }

    pub fn remove(&mut self, index: usize) -> Option<SendJob> {
        self.items.remove(index)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &SendJob> {
        self.items.iter()
    }

    /// The connection closed: the jobs are dropped (temporary part files with them).
    pub fn release(&mut self) {
        self.items.clear();
    }
}

/// The checksum of a stream from its start, in pieces of `chunk`; `Interrupted` once `stop`
/// is set.
pub(crate) fn checksum(
    stream: &mut dyn ReadSeek,
    chunk: usize,
    stop: &AtomicBool,
    mut update: impl FnMut(&[u8]),
) -> std::io::Result<()> {
    let mut buf = vec![0u8; chunk];
    stream.seek(std::io::SeekFrom::Start(0))?;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "stopped"));
        }
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        update(&buf[..n]);
    }
    stream.seek(std::io::SeekFrom::Start(0))?;
    Ok(())
}

////////////////////////////////////////////////////////////////////////////////////////////////
// File dates as Paxon puts them on the wire: DOS date and time in local time.

/// Local time of a file date, truncated to 2 s as a DOS date; `None` outside the
/// years -9999 to 9999.
fn local_dos_time(t: SystemTime) -> Option<DateTime> {
    let n = jiff::Timestamp::try_from(t).ok()?.to_zoned_datetime(TimeZone::system()).datetime();
    n.with().second(n.second() & !1).subsec_nanosecond(0).build().ok()
}

/// DOS file date: date in the high word, time in the low word.
pub fn dos_date_time(t: SystemTime) -> u32 {
    let Some(n) = local_dos_time(t) else { return 0 };
    if n.year() < 1980 || n.year() > 2107 {
        return 0;
    }
    let date = ((n.year() as u32 - 1980) << 9) | ((n.month() as u32) << 5) | n.day() as u32;
    let time = ((n.hour() as u32) << 11) | ((n.minute() as u32) << 5) | (n.second() as u32 / 2);
    (date << 16) | time
}

/// A DOS date in local time as file time; `None` if invalid. A time that occurs
/// twice (end of daylight saving time) is the earlier one.
pub fn dos_to_system_time(d: u32) -> Option<SystemTime> {
    let date = d >> 16;
    let time = d & 0xFFFF;
    let n = DateTime::new(
        1980 + (date >> 9) as i16,
        ((date >> 5) & 15) as i8,
        (date & 31) as i8,
        (time >> 11) as i8,
        ((time >> 5) & 63) as i8,
        ((time & 31) * 2) as i8,
        0,
    )
    .ok()?;
    let l = TimeZone::system().to_ambiguous_zoned_datetime(n).earlier().ok()?;
    l.timestamp().try_into().ok()
}

/// The local file date as seconds since 1970 of the local time as if it
/// were UTC (Didadit TIME).
pub fn local_unix_time(t: SystemTime) -> i64 {
    local_dos_time(t).and_then(|n| TimeZone::UTC.to_timestamp(n).ok()).map_or(0, |t| t.as_second())
}

/// The local DOS file date as `yyyymmddhhmmss` (BinSplit header).
pub fn binsplit_date(t: Option<SystemTime>) -> String {
    match t.and_then(local_dos_time) {
        Some(n) => n.strftime("%Y%m%d%H%M%S").to_string(),
        // no date: the zero date 1899-12-30
        None => "18991230000000".into(),
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Preprocessor

/// Preparation of a file to send. PGP signing is up to the caller
/// (it passes the signed text as [`Source::Memory`]).
#[derive(Clone, Debug)]
pub struct Preprocessor {
    pub file: PathBuf,
    pub protocol: Protocol,
    /// Texts with placeholders %N (part file), %O (original file), %P (part number), %Q (part
    /// count), %% (percent sign).
    pub text_before: Vec<u8>,
    pub text_after: Vec<u8>,
    /// Size of a BinSplit part in KiB; 0: no splitting. Only for AutoBin and Didadit.
    pub size_per_part: u32,
    /// Parts to create (1-based index - 1); `None`: all parts. Ignored when the count does not
    /// match the number of parts.
    pub selected_parts: Option<Vec<bool>>,
    /// Folder for the part files.
    pub temp_dir: PathBuf,
    /// "Paxon 3.7.0" for the additional data in the BinSplit header.
    pub app_version: String,
}

/// Error of the preparation.
#[derive(Debug)]
pub enum PrepareError {
    /// The file is too large for the protocols (more than 2 GiB) or for the parts (> 0xFFFF).
    TooLarge,
    /// A part file could not be created: (part file name, error).
    Part(String, std::io::Error),
    /// The file got shorter while its part (named) was made.
    ShortRead(String),
    Io(std::io::Error),
}

/// In English, for logs; the program words it in its language.
impl std::fmt::Display for PrepareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrepareError::TooLarge => f.write_str("file too large"),
            PrepareError::Part(n, e) => write!(f, "part file \"{n}\" not created: {e}"),
            PrepareError::ShortRead(n) => write!(f, "part file \"{n}\" not created: read error"),
            PrepareError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PrepareError {}

impl Preprocessor {
    pub fn new(file: impl Into<PathBuf>, protocol: Protocol) -> Self {
        Self {
            file: file.into(),
            protocol,
            text_before: Vec::new(),
            text_after: Vec::new(),
            size_per_part: 0,
            selected_parts: None,
            temp_dir: std::env::temp_dir(),
            app_version: "Paxon".into(),
        }
    }

    /// Execute: the jobs to enqueue, in order.
    pub fn prepare(&self) -> Result<Vec<SendJob>, PrepareError> {
        if self.size_per_part > 0 && matches!(self.protocol, Protocol::AutoBin | Protocol::Didadit)
        {
            self.bin_split()
        } else {
            Ok(vec![self.dont_split()])
        }
    }

    fn file_name(&self) -> Vec<u8> {
        to_ansi(&self.file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
    }

    fn dont_split(&self) -> SendJob {
        let name = self.file_name();
        let mut job = SendJob::new(self.file.clone(), self.protocol);
        job.text_before = text_before(&insert_values(&self.text_before, &name, &name, 1, 1));
        job.text_after = text_after(&insert_values(&self.text_after, &name, &name, 1, 1));
        job
    }

    fn bin_split(&self) -> Result<Vec<SendJob>, PrepareError> {
        let part_size = self.size_per_part as u64 * 1024;
        let meta = std::fs::metadata(&self.file).map_err(PrepareError::Io)?;
        let size = meta.len();
        if size > i32::MAX as u64 {
            return Err(PrepareError::TooLarge);
        }
        let parts = if size == 0 { 1 } else { (size - 1) / part_size + 1 };
        if parts > 0xFFFF {
            return Err(PrepareError::TooLarge);
        }
        if parts <= 1 {
            return Ok(vec![self.dont_split()]);
        }
        let all = match &self.selected_parts {
            None => true,
            Some(s) => s.len() as u64 != parts,
        };
        let date = binsplit_date(meta.modified().ok());
        let name = self.file_name();
        let mut src = File::open(&self.file).map_err(PrepareError::Io)?;
        let mut acc: u32 = 0xFFFF_FFFF;
        // the part files made so far are deleted with their jobs if a later part fails
        let mut jobs: Vec<SendJob> = Vec::new();
        for part_no in 1..=parts {
            let create =
                all || self.selected_parts.as_ref().is_some_and(|s| s[part_no as usize - 1]);
            let part_name = change_ext(&ansi(&name), &format!(".b{part_no:02x}"));
            let expected = if part_no < parts { part_size } else { size - (parts - 1) * part_size };
            let mut buf = vec![0u8; expected as usize];
            let res = (|| -> std::io::Result<Option<SendJob>> {
                let n = crate::common::read_full(&mut src, &mut buf)?;
                if n as u64 != expected {
                    return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, ShortRead));
                }
                let mut crc: u32 = 0xFFFF_FFFF;
                for &b in &buf {
                    acc = crate::crc::crc32_byte(b, acc);
                    crc = crate::crc::crc32_byte(b, crc);
                }
                if !create {
                    return Ok(None);
                }
                let (path, mut f) = temp_part_file(&self.temp_dir)?;
                let r = (|| {
                    // Additional data: "P" CR, program and version, CR LF; then #0.
                    let mut hdr =
                        format!(">BS<\n{part_no:02X}\n{parts:02X}\n{part_size}\n{size}\n")
                            .into_bytes();
                    hdr.extend_from_slice(&name);
                    hdr.extend_from_slice(
                        format!("\n{date}\nP\r{}\r\n", self.app_version).as_bytes(),
                    );
                    hdr.push(0);
                    f.write_all(&hdr)?;
                    let hcrc = crate::crc::crc16(&hdr, 0);
                    f.write_all(format!("{hcrc:04X}\n").as_bytes())?;
                    f.write_all(&buf)?;
                    let acc_line = format!("{:08X}\n", !acc);
                    let crc = crate::crc::crc32_update(acc_line.as_bytes(), crc);
                    f.write_all(acc_line.as_bytes())?;
                    f.write_all(format!("{:08X}\n", !crc).as_bytes())?;
                    f.sync_all()
                })();
                if let Err(e) = r {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(e);
                }
                drop(f);
                let pn = to_ansi(&part_name);
                let mut job = SendJob::temporary(path, self.protocol);
                job.text_before =
                    text_before(&insert_values(&self.text_before, &pn, &name, part_no, parts));
                job.text_after =
                    text_after(&insert_values(&self.text_after, &pn, &name, part_no, parts));
                job.target_name = pn;
                Ok(Some(job))
            })();
            match res {
                Ok(Some(j)) => jobs.push(j),
                Ok(None) => {}
                // No incomplete set is sent (the parts made are deleted with `jobs`).
                Err(e) if e.get_ref().is_some_and(|e| e.is::<ShortRead>()) => {
                    return Err(PrepareError::ShortRead(part_name));
                }
                Err(e) => return Err(PrepareError::Part(part_name, e)),
            }
        }
        Ok(jobs)
    }
}

/// The source file ended before a part was complete (it was shortened meanwhile).
#[derive(Debug)]
struct ShortRead;

impl std::fmt::Display for ShortRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("read error")
    }
}

impl std::error::Error for ShortRead {}

/// GetTempFileName with prefix "pbs": a new empty file in `dir`.
fn temp_part_file(dir: &Path) -> std::io::Result<(PathBuf, File)> {
    std::fs::create_dir_all(dir)?;
    let seed = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    for i in 0..0x10000u32 {
        let n = (seed.wrapping_add(i).wrapping_mul(2654435761) ^ std::process::id()) & 0xFFFF;
        let p = dir.join(format!("pbs{n:x}.tmp"));
        match std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no free temporary file name"))
}

/// Placeholders in a text before or after a file; LF removed, CR at the end.
pub fn insert_values(
    text: &[u8],
    part_file: &[u8],
    file: &[u8],
    part_no: u64,
    part_count: u64,
) -> Vec<u8> {
    let mut r = Vec::with_capacity(text.len());
    let mut n = 0;
    while n < text.len() {
        if text[n] == b'%' {
            n += 1;
            let c = text.get(n).copied().unwrap_or(0);
            match c.to_ascii_uppercase() {
                b'N' => r.extend_from_slice(crate::common::extract_file_name(part_file)),
                b'O' => r.extend_from_slice(crate::common::extract_file_name(file)),
                b'P' => r.extend_from_slice(format!("{part_no:02}").as_bytes()),
                b'Q' => r.extend_from_slice(format!("{part_count:02}").as_bytes()),
                b'%' => r.push(b'%'),
                _ => {
                    // No placeholder: keep "%" and the following character.
                    r.push(b'%');
                    if n < text.len() && c != b'\n' {
                        r.push(c);
                    }
                }
            }
        } else if text[n] != b'\n' {
            r.push(text[n]);
        }
        n += 1;
    }
    if r.last().is_some_and(|&b| b != b'\r') {
        r.push(b'\r');
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders() {
        assert_eq!(
            insert_values(b"#%N %P/%Q (%O)\n", b"a.b01", b"a.zip", 1, 12),
            b"#a.b01 01/12 (a.zip)\r"
        );
        assert_eq!(insert_values(b"50% auf%%", b"", b"", 1, 1), b"50% auf%\r");
        assert_eq!(insert_values(b"x%", b"", b"", 1, 1), b"x%\r");
        assert_eq!(insert_values(b"", b"", b"", 1, 1), b"");
    }

    #[test]
    fn dos_dates() {
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_001);
        let d = dos_date_time(t);
        let back = dos_to_system_time(d).unwrap();
        let diff = t.duration_since(back).unwrap().as_secs();
        assert!(diff <= 1, "2 s granularity");
        assert_eq!(binsplit_date(Some(back)).len(), 14);
        assert_eq!(local_unix_time(back) % 2, 0);
    }
}
