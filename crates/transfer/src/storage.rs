//! Where received files go: the receiving modules write through a [`Storage`] and never touch
//! the file system themselves. [`DiskStorage`] keeps Paxon's folders (incomplete files with
//! the resume data of Didadit, the reception folder, BinSplit parts combined); [`MemStorage`]
//! keeps everything in memory, for tests.
//!
//! Work that takes long (the MD5 of a received file, storing it and combining BinSplit parts)
//! is not done by the modules: they hand it to the caller as [`Work`] in
//! [`Output::work`](crate::Output::work), and the caller runs it where it does not hold up the
//! connection and hands the result back with [`Transfer::work_done`](crate::Transfer::work_done).

use portable::fs::{File, OpenOptions};
use portable::time::{Duration, SystemTime};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use md5::{Digest, Md5};

use crate::common::*;
use crate::didadit::{BlockList, Md5Digest, md5_to_string};

/// A received file being written.
pub trait PartialFile: Send {
    /// Writes `data` at `offset` (Didadit).
    fn write_at(&mut self, offset: u64, data: &[u8]) -> std::io::Result<()>;
    /// Writes `data` after what was written (AutoBIN, text files).
    fn append(&mut self, data: &[u8]) -> std::io::Result<()>;
    /// Cuts the file to `len` if it is longer, and writes out what is buffered.
    fn truncate(&mut self, len: u64) -> std::io::Result<()>;
    /// A reader of the file from its start with a position of its own, for a check beside the
    /// writing.
    fn reader(&mut self) -> std::io::Result<Box<dyn Read + Send>>;
    /// Writes out what is buffered and waits until it is stored.
    fn sync(&mut self) -> std::io::Result<()>;
    /// Where the file is.
    fn path(&self) -> &Path;
}

/// The partial file of a Didadit reception: the MD5 of the file and the remote station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartialKey {
    pub md5: Md5Digest,
    pub call: String,
}

/// Why the partial file of a Didadit reception cannot be had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// The announced size does not fit (a forged SIZE would fill the drive).
    NoSpace,
    /// It cannot be created, or another reception writes it; with the system's error text.
    Unavailable(String),
}

impl OpenError {
    /// What the user is told.
    pub(crate) fn notice(&self, ctx: &Context) -> Notice {
        match self {
            OpenError::NoSpace => Notice::NoSpace(ctx.incomplete_dir.clone()),
            OpenError::Unavailable(e) => Notice::WriteError(e.clone()),
        }
    }
}

/// Where received files go.
pub trait Storage: Send + 'static {
    type Partial: PartialFile + 'static;
    /// A new file with a name of its own in the folder for incomplete files (AutoBIN).
    fn create(&mut self) -> std::io::Result<Self::Partial>;
    /// The partial file of a Didadit reception of `blocks.size` bytes from `blocks.call`:
    /// resumed if its resume data names the same station and size (the ranges received are
    /// then in `blocks`, the offset to resume from is returned), else new and empty. One
    /// another reception writes stays as it is.
    fn open_partial(
        &mut self,
        key: &PartialKey,
        blocks: &mut BlockList,
    ) -> Result<(Self::Partial, Option<i64>), OpenError>;
    /// A text file in the reception folder, under `name` or a free name after it.
    fn create_text(&mut self, name: &str) -> std::io::Result<Self::Partial>;
    /// A complete file goes where it belongs, under the name the sender gave (`remote_name`)
    /// and with the date `mtime`; a BinSplit part waits for the others of its set or is
    /// combined with them. The work for the caller; its result are the notices and where the
    /// file is.
    fn commit(&mut self, p: Self::Partial, remote_name: &[u8], mtime: Option<SystemTime>) -> Work;
    /// A file not received completely, or not as it should be: it goes.
    fn discard(&mut self, p: Self::Partial);
    /// A Didadit partial file stays with what was received (`blocks`) for a later resume; one
    /// without any data goes.
    fn keep(&mut self, p: Self::Partial, blocks: &BlockList);
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Work for the caller

/// Work a transfer hands to its caller (see [`Output::work`](crate::Output::work)). The
/// caller runs it with [`Work::run`], in a thread of its own if it likes, and hands the result
/// to [`Transfer::work_done`](crate::Transfer::work_done).
pub enum Work {
    /// Checks the MD5 of a received file.
    Md5(Md5Check),
    /// Stores a received file: moved into the reception folder, or a BinSplit part combined
    /// with the others of its set.
    Combine(Commit),
}

/// The MD5 check of a received file.
pub struct Md5Check {
    reader: Option<Box<dyn Read + Send>>,
    size: u64,
    md5: Md5Digest,
}

/// Storing a received file.
pub struct Commit(Box<dyn FnOnce() -> Vec<Action> + Send>);

impl Md5Check {
    /// `reader` from the start of the file; `None`: the file cannot be read (no match).
    pub(crate) fn new(reader: Option<Box<dyn Read + Send>>, size: u64, md5: Md5Digest) -> Self {
        Md5Check { reader, size, md5 }
    }
}

impl Commit {
    pub(crate) fn new(f: impl FnOnce() -> Vec<Action> + Send + 'static) -> Self {
        Commit(Box::new(f))
    }
}

/// The result of a [`Work`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkDone {
    /// Whether the first `size` bytes of the file have the MD5.
    Md5(bool),
    /// What storing the file has to tell: notices and where the file is.
    Combined(Vec<Action>),
}

impl Work {
    pub fn run(self) -> WorkDone {
        match self {
            Work::Md5(c) => WorkDone::Md5(c.reader.is_some_and(|r| md5_matches(r, c.size, &c.md5))),
            Work::Combine(c) => WorkDone::Combined((c.0)()),
        }
    }
}

impl std::fmt::Debug for Work {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Work::Md5(c) => write!(f, "Work::Md5({} bytes)", c.size),
            Work::Combine(_) => f.write_str("Work::Combine"),
        }
    }
}

/// Whether the first `size` bytes of `r` have the MD5 `md5`.
fn md5_matches(mut r: Box<dyn Read + Send>, size: u64, md5: &Md5Digest) -> bool {
    let mut check = || -> std::io::Result<bool> {
        let mut h = Md5::new();
        let mut buf = vec![0u8; 65536];
        let mut remaining = size;
        while remaining > 0 {
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let n = usize::try_from(remaining).map_or(n, |r| n.min(r));
            h.update(&buf[..n]);
            remaining -= n as u64;
        }
        let d: Md5Digest = h.finalize().into();
        Ok(remaining == 0 && &d == md5)
    };
    check().unwrap_or(false)
}

////////////////////////////////////////////////////////////////////////////////////////////////
// On disk

/// The folders of Paxon: incomplete files in `Context::incomplete_dir`, received files in
/// `Context::reception_dir`.
#[derive(Clone, Debug)]
pub struct DiskStorage {
    ctx: Context,
    /// The most the folder for incomplete files may hold ([`incomplete_quota`]).
    incomplete_max: u64,
}

impl DiskStorage {
    pub fn new(ctx: &Context) -> Self {
        DiskStorage { ctx: ctx.clone(), incomplete_max: INCOMPLETE_MAX }
    }

    /// Another upper limit for the folder for incomplete files than [`INCOMPLETE_MAX`].
    pub fn with_incomplete_max(mut self, max: u64) -> Self {
        self.incomplete_max = max;
        self
    }
}

/// How long a partial file stays in the folder for incomplete files after its last change.
pub const INCOMPLETE_MAX_AGE: Duration = Duration::from_secs(30 * 86_400);
/// The most the folder for incomplete files may hold, and at most half the free space
/// ([`incomplete_quota`]).
pub const INCOMPLETE_MAX: u64 = 8 << 30;

/// What the folder for incomplete files may hold with `free` bytes free on its drive (`None`:
/// not known): min(8 GiB, free / 2).
pub fn incomplete_quota(free: Option<u64>) -> u64 {
    quota(INCOMPLETE_MAX, free)
}

fn quota(max: u64, free: Option<u64>) -> u64 {
    free.map_or(max, |f| max.min(f / 2))
}

/// Paxon's files in the folder for incomplete files: partial files (`.pxf`, also BinSplit parts
/// waiting for the others) and the resume data of Didadit (`.pxi`).
fn is_partial_file(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pxf") || e.eq_ignore_ascii_case("pxi"))
}

/// Removes the partial files of `dir` not changed for [`INCOMPLETE_MAX_AGE`] before `now`
/// with their resume data, and resume data without its file; returns the size of all files
/// left in the folder. Other files stay, and a file that cannot be removed (another
/// reception writes it) too. Called when the program starts and before each new reception.
pub fn tidy_incomplete(dir: &Path, now: SystemTime) -> u64 {
    let Ok(rd) = portable::fs::read_dir(dir) else {
        return 0;
    };
    let files: Vec<(PathBuf, portable::fs::Metadata)> = rd
        .flatten()
        .filter_map(|e| Some((e.path(), e.metadata().ok()?)))
        .filter(|(_, m)| m.is_file())
        .collect();
    // (a BinSplit part waiting for the others has the time it was received, not the sender's
    // date: see `commit`)
    let old = |m: &portable::fs::Metadata| {
        m.modified().is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age > INCOMPLETE_MAX_AGE))
    };
    let mut total = 0;
    for (p, m) in &files {
        let ext = p.extension().map(|e| e.to_ascii_lowercase());
        let gone = is_partial_file(p)
            && if ext.as_deref() == Some("pxi".as_ref()) {
                // resume data goes with its file, or when the file has gone
                let f = p.with_extension("pxf");
                !f.exists() || files.iter().any(|(q, m)| *q == f && old(m))
            } else {
                old(m)
            };
        if !(gone && portable::fs::remove_file(p).is_ok()) {
            total += m.len();
        }
    }
    total
}

/// A file being received on disk.
pub struct DiskPartial {
    file: BufWriter<File>,
    path: PathBuf,
    /// Didadit: the file with the ranges received, for a resume.
    index: Option<PathBuf>,
    receiving: Receiving,
}

/// The files of transfers that have not ended.
static RECEIVING: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

fn receiving() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    RECEIVING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether `path` is the file of a transfer that has not ended: a BinSplit part is none yet.
pub(crate) fn is_being_received(path: &Path) -> bool {
    receiving().contains(path)
}

/// Keeps a file in [`RECEIVING`] until it is dropped.
struct Receiving(PathBuf);

impl Receiving {
    fn new(path: &Path) -> Self {
        receiving().insert(path.to_path_buf());
        Receiving(path.to_path_buf())
    }
}

impl Drop for Receiving {
    fn drop(&mut self) {
        receiving().remove(&self.0);
    }
}

impl DiskPartial {
    /// Binary data is written as it comes (a write error ends the reception at once); text in
    /// pieces.
    fn new(file: File, path: PathBuf, index: Option<PathBuf>, buffered: bool) -> Self {
        let file = if buffered { BufWriter::new(file) } else { BufWriter::with_capacity(0, file) };
        let receiving = Receiving::new(&path);
        DiskPartial { file, path, index, receiving }
    }
}

impl PartialFile for DiskPartial {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> std::io::Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(data)
    }

    fn append(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.file.write_all(data)
    }

    fn truncate(&mut self, len: u64) -> std::io::Result<()> {
        self.file.flush()?;
        let f = self.file.get_ref();
        if f.metadata()?.len() > len {
            f.set_len(len)?;
        }
        Ok(())
    }

    /// Through a handle of its own: a cloned one would share its position with the one that
    /// writes.
    fn reader(&mut self) -> std::io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(File::open(&self.path)?))
    }

    fn sync(&mut self) -> std::io::Result<()> {
        self.file.flush()?;
        self.file.get_ref().sync_all()
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Storage for DiskStorage {
    type Partial = DiskPartial;

    fn create(&mut self) -> std::io::Result<DiskPartial> {
        // old partial files go first (TR-2 (c))
        tidy_incomplete(&self.ctx.incomplete_dir, SystemTime::now());
        let (path, f) = crate::postprocess::create_incomplete_file(&self.ctx.incomplete_dir)?;
        Ok(DiskPartial::new(f, path, None, false))
    }

    /// The partial file is named after MD5 and callsign, with an index file (`.pxi`) of the
    /// ranges received. It is resumed only if its index file names the same callsign and size.
    /// Otherwise it is emptied, but only once it is open and locked (`open_locked`): a file
    /// without index can also be the one a running transfer of the same file is writing, and
    /// that one must stay as it is.
    fn open_partial(
        &mut self,
        key: &PartialKey,
        blocks: &mut BlockList,
    ) -> Result<(DiskPartial, Option<i64>), OpenError> {
        let dir = &self.ctx.incomplete_dir;
        let base = format!("{}_{}", md5_to_string(&key.md5), call_to_file_name(&key.call));
        let _ = portable::fs::create_dir_all(dir);
        let path = dir.join(format!("{base}.pxf"));
        let index = dir.join(format!("{base}.pxi"));
        // old partial files go first (TR-2 (c))
        let total = tidy_incomplete(dir, SystemTime::now());
        let mut offset = None;
        if path.exists() {
            offset = blocks.read_index(&index);
            // A complete file has no index: received but ended before its FIN, or checked and
            // waiting in the folder as a BinSplit part for the others. Resumed at its end (the
            // FIN checks it), not received anew; truncating it would lose it.
            if offset.is_none()
                && !index.exists()
                && blocks.size > 0
                && portable::fs::metadata(&path).is_ok_and(|m| m.len() == blocks.size as u64)
            {
                offset = Some(blocks.set_complete());
            }
        }
        // The file may grow to SIZE: refuse one that would take the folder beyond its quota,
        // min(8 GiB, half the free space). What this file and its resume data hold now counts
        // as free.
        let size_of = |p: &Path| portable::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        let own = size_of(&path) + size_of(&index);
        let others = total.saturating_sub(own);
        let free = free_space(dir).map(|f| f.saturating_add(own));
        let need = others.saturating_add(blocks.size.max(0) as u64);
        if need > quota(self.incomplete_max, free) {
            return Err(OpenError::NoSpace);
        }
        let f = open_locked(&path, offset.is_none())
            .map_err(|e| OpenError::Unavailable(e.to_string()))?;
        Ok((DiskPartial::new(f, path, Some(index), false), offset))
    }

    fn create_text(&mut self, name: &str) -> std::io::Result<DiskPartial> {
        let _ = portable::fs::create_dir_all(&self.ctx.reception_dir);
        let (path, f) = create_unique(&self.ctx.reception_dir.join(name))?;
        Ok(DiskPartial::new(f, path, None, true))
    }

    fn commit(&mut self, p: DiskPartial, remote_name: &[u8], mtime: Option<SystemTime>) -> Work {
        let ctx = self.ctx.clone();
        let name = remote_name.to_vec();
        Work::Combine(Commit::new(move || {
            let DiskPartial { file, path, index, receiving } = p;
            if let Ok(f) = file.into_inner() {
                let _ = f.sync_all();
            }
            // one part at a time: the last two of a set would each find the set complete
            let _one = crate::postprocess::lock_parts(&path);
            drop(receiving);
            // The sender's date goes to the file only once it has left the folder for
            // incomplete files: a BinSplit part waiting there for the others keeps the local
            // time, else an old date would make `tidy_incomplete` remove it.
            let mut out = Output::default();
            crate::postprocess::execute(&path, &name, &ctx, mtime, &mut out);
            // complete: there is nothing to resume
            if let Some(i) = index {
                let _ = portable::fs::remove_file(i);
            }
            out.actions
        }))
    }

    fn discard(&mut self, p: DiskPartial) {
        let DiskPartial { file, path, index, receiving: _receiving } = p;
        drop(file);
        match index {
            // a Didadit file that is not what was announced: no resume either
            Some(i) => {
                let _ = portable::fs::remove_file(&i);
                let _ = portable::fs::remove_file(&path);
            }
            None => recycle(&path),
        }
    }

    fn keep(&mut self, mut p: DiskPartial, blocks: &BlockList) {
        let _ = p.sync();
        let DiskPartial { file, path, index, receiving: _receiving } = p;
        drop(file);
        if let Some(i) = index {
            let _ = blocks.write_index(&i);
        }
        // Nothing received: there is nothing to resume, and no empty file stays behind for
        // every INFO block a station sends.
        if blocks.ranges().is_empty() {
            let _ = portable::fs::remove_file(&path);
        }
    }
}

/// Callsign as part of a file name: only letters, digits and '-'.
fn call_to_file_name(call: &str) -> String {
    call.to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' { c } else { '_' })
        .collect()
}

/// The partial file, kept open for the transfer: others may read it but not write it,
/// so a second transfer of the same file from the same station fails
/// (error 300) instead of writing into it as well. `fresh`: not resumed; what the file holds is
/// dropped, once it is certain that no other transfer has it.
pub(crate) fn open_locked(path: &Path, fresh: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        o.share_mode(FILE_SHARE_READ);
    }
    let f = o.open(path)?;
    // elsewhere an advisory lock, which only Paxon heeds
    #[cfg(not(windows))]
    if f.try_lock().is_err() {
        return Err(std::io::Error::from(std::io::ErrorKind::WouldBlock));
    }
    if fresh {
        f.set_len(0)?;
    }
    Ok(f)
}

////////////////////////////////////////////////////////////////////////////////////////////////
// In memory

/// Largest file [`MemStorage`] holds ([`MemStorage::with_file_max`]); writing beyond fails as
/// on a full drive.
const MEM_FILE_MAX: u64 = 64 << 20;

/// Files in memory, under the paths they would have on disk (for tests). A clone shares the
/// files. Received files are stored under the name the sender gave; BinSplit parts are not
/// combined.
#[derive(Clone, Debug)]
pub struct MemStorage {
    ctx: Context,
    fs: Arc<Mutex<MemFiles>>,
    file_max: u64,
}

#[derive(Debug, Default)]
struct MemFiles {
    files: BTreeMap<PathBuf, Vec<u8>>,
    /// The resume data of Didadit partial files.
    indexes: HashMap<PathBuf, BlockList>,
    /// Files being written.
    open: HashSet<PathBuf>,
    counter: u64,
}

/// A file being received into a [`MemStorage`].
pub struct MemPartial {
    fs: Arc<Mutex<MemFiles>>,
    path: PathBuf,
    index: Option<PathBuf>,
    /// Where [`PartialFile::append`] writes.
    end: u64,
    file_max: u64,
}

impl MemStorage {
    pub fn new(ctx: &Context) -> Self {
        MemStorage { ctx: ctx.clone(), fs: Arc::default(), file_max: MEM_FILE_MAX }
    }

    /// Another size of the largest file, for a drive that gets full.
    pub fn with_file_max(mut self, max: u64) -> Self {
        self.file_max = max;
        self
    }

    fn lock(&self) -> MutexGuard<'_, MemFiles> {
        self.fs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// All files with their sizes.
    pub fn files(&self) -> Vec<(PathBuf, u64)> {
        self.lock().files.iter().map(|(p, d)| (p.clone(), d.len() as u64)).collect()
    }

    pub fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.lock().files.get(path).cloned()
    }

    pub fn is_file(&self, path: &Path) -> bool {
        self.lock().files.contains_key(path)
    }

    pub fn remove(&self, path: &Path) {
        self.lock().files.remove(path);
    }

    fn partial(&self, path: PathBuf, index: Option<PathBuf>) -> MemPartial {
        let mut fs = self.lock();
        fs.open.insert(path.clone());
        let end = fs.files.entry(path.clone()).or_default().len() as u64;
        MemPartial { fs: self.fs.clone(), path, index, end, file_max: self.file_max }
    }

    /// A free name after `path`, as [`create_unique`] picks it.
    fn free_name(fs: &MemFiles, path: &Path) -> PathBuf {
        std::iter::once(path.to_path_buf())
            .chain(crate::common::numbered(path))
            .find(|p| !fs.files.contains_key(p))
            .expect("free name")
    }
}

impl MemPartial {
    fn lock(&self) -> MutexGuard<'_, MemFiles> {
        self.fs.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for MemPartial {
    fn drop(&mut self) {
        let path = self.path.clone();
        self.lock().open.remove(&path);
    }
}

impl PartialFile for MemPartial {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> std::io::Result<()> {
        let end = offset.saturating_add(data.len() as u64);
        if end > self.file_max {
            return Err(std::io::Error::other("memory storage full"));
        }
        let path = self.path.clone();
        let mut fs = self.lock();
        let f = fs.files.entry(path).or_default();
        if (f.len() as u64) < end {
            f.resize(end as usize, 0);
        }
        f[offset as usize..end as usize].copy_from_slice(data);
        Ok(())
    }

    fn append(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.write_at(self.end, data)?;
        self.end += data.len() as u64;
        Ok(())
    }

    fn truncate(&mut self, len: u64) -> std::io::Result<()> {
        let path = self.path.clone();
        if let Some(f) = self.lock().files.get_mut(&path) {
            f.truncate(usize::try_from(len).unwrap_or(usize::MAX));
        }
        Ok(())
    }

    fn reader(&mut self) -> std::io::Result<Box<dyn Read + Send>> {
        let path = self.path.clone();
        let data = self.lock().files.get(&path).cloned().unwrap_or_default();
        Ok(Box::new(std::io::Cursor::new(data)))
    }

    fn sync(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Storage for MemStorage {
    type Partial = MemPartial;

    fn create(&mut self) -> std::io::Result<MemPartial> {
        let path = {
            let mut fs = self.lock();
            fs.counter += 1;
            self.ctx.incomplete_dir.join(format!("{:032X}.pxf", fs.counter))
        };
        Ok(self.partial(path, None))
    }

    fn open_partial(
        &mut self,
        key: &PartialKey,
        blocks: &mut BlockList,
    ) -> Result<(MemPartial, Option<i64>), OpenError> {
        let base = format!("{}_{}", md5_to_string(&key.md5), call_to_file_name(&key.call));
        let path = self.ctx.incomplete_dir.join(format!("{base}.pxf"));
        let index = self.ctx.incomplete_dir.join(format!("{base}.pxi"));
        let offset = {
            let mut fs = self.lock();
            if fs.open.contains(&path) {
                return Err(OpenError::Unavailable("in use".into()));
            }
            let resumed = match fs.indexes.get(&index) {
                Some(b)
                    if fs.files.contains_key(&path)
                        && b.call == blocks.call
                        && b.size == blocks.size =>
                {
                    Some(b.clone())
                }
                _ => None,
            };
            match resumed {
                Some(b) => {
                    *blocks = b;
                    Some(blocks.ranges().last().map_or(0, |r| r.1 + 1))
                }
                None => {
                    fs.files.insert(path.clone(), Vec::new());
                    None
                }
            }
        };
        Ok((self.partial(path, Some(index)), offset))
    }

    fn create_text(&mut self, name: &str) -> std::io::Result<MemPartial> {
        let path = {
            let mut fs = self.lock();
            let path = Self::free_name(&fs, &self.ctx.reception_dir.join(name));
            fs.files.insert(path.clone(), Vec::new());
            path
        };
        Ok(self.partial(path, None))
    }

    fn commit(&mut self, p: MemPartial, remote_name: &[u8], _mtime: Option<SystemTime>) -> Work {
        let fs = self.fs.clone();
        let dir = self.ctx.reception_dir.clone();
        let name = receive_file_name(remote_name, "empfang.bin", &dir);
        Work::Combine(Commit::new(move || {
            let mut files = fs.lock().unwrap_or_else(|e| e.into_inner());
            let data = files.files.remove(&p.path).unwrap_or_default();
            if let Some(i) = &p.index {
                files.indexes.remove(i);
            }
            let target = Self::free_name(&files, &dir.join(name));
            files.files.insert(target.clone(), data);
            drop(files);
            drop(p);
            vec![Action::Prompt(Notice::FileSaved(target.clone())), Action::Saved(target)]
        }))
    }

    fn discard(&mut self, p: MemPartial) {
        let mut fs = self.lock();
        fs.files.remove(&p.path);
        if let Some(i) = &p.index {
            fs.indexes.remove(i);
        }
    }

    fn keep(&mut self, p: MemPartial, blocks: &BlockList) {
        let mut fs = self.lock();
        if let Some(i) = &p.index {
            if blocks.ranges().is_empty() || blocks.is_complete() {
                fs.indexes.remove(i);
            } else {
                fs.indexes.insert(i.clone(), blocks.clone());
            }
        }
        if blocks.ranges().is_empty() {
            fs.files.remove(&p.path);
        }
    }
}

/// The free space of the disk that holds the folder `dir`, if the system tells.
fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(not(target_family = "wasm"))]
    return fs4::available_space(dir).ok();
    #[cfg(target_family = "wasm")]
    {
        let _ = dir;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A partial file being received cannot be written by a second transfer.
    #[test]
    fn partial_file_is_locked_while_received() {
        let dir = std::env::temp_dir().join(format!("paxon-pxf-{}", std::process::id()));
        portable::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("A_B.pxf");
        let first = open_locked(&p, true).unwrap();
        assert!(open_locked(&p, false).is_err());
        // reading stays possible
        assert!(portable::fs::File::open(&p).is_ok());
        drop(first);
        assert!(open_locked(&p, false).is_ok());
        portable::fs::remove_dir_all(&dir).unwrap();
    }
}
