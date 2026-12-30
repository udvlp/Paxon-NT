//! Files in a browser, with the calls of `std::fs` the window makes. All are in memory; those
//! below [`KEPT`] are in the page's local storage as well and are there the next time.

pub use std::fs::TryLockError;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::memory::{Tree, plain};
use crate::time::SystemTime;

/// The folder whose files stay in the browser.
pub const KEPT: &str = "/paxon";

/// The folder of what the program saves for the user: a file written there goes to the
/// browser's downloads.
pub const DOWNLOADS: &str = "/downloads";

/// The names of the kept files in the local storage start with it.
const PREFIX: &str = "paxon-file:";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The files; those kept are read with the first call.
fn tree() -> MutexGuard<'static, Tree> {
    static TREE: OnceLock<Mutex<Tree>> = OnceLock::new();
    let tree = TREE.get_or_init(|| {
        let mut t = Tree::default();
        let now = SystemTime::now();
        for d in [KEPT, "/tmp", DOWNLOADS] {
            let _ = t.create_dir_all(Path::new(d), now);
        }
        if let Some(s) = storage() {
            for i in 0..s.length().unwrap_or(0) {
                let Ok(Some(key)) = s.key(i) else { continue };
                let Some(name) = key.strip_prefix(PREFIX) else { continue };
                let Some(data) = s.get_item(&key).ok().flatten().and_then(|t| decode(&t)) else {
                    continue;
                };
                let path = Path::new(KEPT).join(name);
                if let Some(dir) = path.parent() {
                    let _ = t.create_dir_all(dir, now);
                }
                let _ = t.write(&path, data, now);
            }
        }
        Mutex::new(t)
    });
    tree.lock().unwrap_or_else(|e| e.into_inner())
}

/// A file as text of the local storage: `t` and the text, or `b` and a character per byte, from
/// U+0100 on (the storage counts characters).
fn encode(data: &[u8]) -> String {
    match std::str::from_utf8(data) {
        Ok(text) => format!("t{text}"),
        Err(_) => std::iter::once('b')
            .chain(data.iter().filter_map(|&b| char::from_u32(0x100 + u32::from(b))))
            .collect(),
    }
}

fn decode(text: &str) -> Option<Vec<u8>> {
    if let Some(t) = text.strip_prefix('t') {
        return Some(t.as_bytes().to_vec());
    }
    let bytes = text.strip_prefix('b')?.chars();
    bytes.map(|c| u8::try_from(u32::from(c).checked_sub(0x100)?).ok()).collect()
}

/// Puts the file at `path` into the local storage as it is now, or takes it out; an error if
/// the browser does not take it (its storage is full or switched off).
fn keep(tree: &Tree, path: &Path) -> Result<()> {
    let path = plain(path);
    let Ok(name) = path.strip_prefix(KEPT) else { return Ok(()) };
    let key = format!("{PREFIX}{}", name.display());
    let s = storage().ok_or(ErrorKind::Unsupported)?;
    let done = match tree.read(&path) {
        Ok(data) => s.set_item(&key, &encode(data)),
        Err(_) => s.remove_item(&key),
    };
    done.map_err(|_| ErrorKind::StorageFull.into())
}

thread_local! {
    /// The files that go to the browser's downloads once the event at hand is over.
    static DONE: std::cell::RefCell<std::collections::BTreeSet<PathBuf>> =
        const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
    /// The files of [`DOWNLOADS`] that are open.
    static OPEN: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The file at `path` is written: one of [`DOWNLOADS`] goes to the browser, unless it is gone by
/// the end of the event at hand.
fn written(path: &Path) {
    let path = plain(path);
    if !path.starts_with(DOWNLOADS) {
        return;
    }
    let first = DONE.with_borrow_mut(|d| {
        d.insert(path);
        d.len() == 1
    });
    if first {
        super::after(std::time::Duration::ZERO, || {
            for path in DONE.take() {
                if let Ok(data) = read(&path) {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let _ = super::download(&name, &data);
                }
                // the browser has it: it would only take up room here
                if !OPEN.with_borrow(|o| o.contains(&path)) {
                    let _ = tree().remove_file(&path);
                }
            }
        });
    }
}

pub fn is_file(path: impl AsRef<Path>) -> bool {
    tree().is_file(path.as_ref())
}

pub fn is_dir(path: impl AsRef<Path>) -> bool {
    tree().is_dir(path.as_ref())
}

/// Whether there is something at `path`.
pub fn is_there(path: impl AsRef<Path>) -> bool {
    let t = tree();
    t.is_file(path.as_ref()) || t.is_dir(path.as_ref())
}

pub fn exists(path: impl AsRef<Path>) -> Result<bool> {
    Ok(is_there(path))
}

pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    tree().read(path.as_ref()).cloned()
}

pub fn read_to_string(path: impl AsRef<Path>) -> Result<String> {
    String::from_utf8(read(path)?).map_err(|e| Error::new(ErrorKind::InvalidData, e))
}

pub fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) -> Result<()> {
    let mut t = tree();
    t.write(path.as_ref(), data.as_ref().to_vec(), SystemTime::now())?;
    // (one just made for writing is no download yet)
    if !data.as_ref().is_empty() {
        written(path.as_ref());
    }
    keep(&t, path.as_ref())
}

pub fn create_dir(path: impl AsRef<Path>) -> Result<()> {
    tree().create_dir(path.as_ref(), SystemTime::now())
}

pub fn create_dir_all(path: impl AsRef<Path>) -> Result<()> {
    tree().create_dir_all(path.as_ref(), SystemTime::now())
}

pub fn remove_file(path: impl AsRef<Path>) -> Result<()> {
    let mut t = tree();
    t.remove_file(path.as_ref())?;
    keep(&t, path.as_ref())
}

pub fn remove_dir(path: impl AsRef<Path>) -> Result<()> {
    tree().remove_dir(path.as_ref())
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> Result<()> {
    let mut t = tree();
    for gone in t.remove_dir_all(path.as_ref())? {
        keep(&t, &gone)?;
    }
    Ok(())
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
    let mut t = tree();
    t.rename(from.as_ref(), to.as_ref())?;
    written(to.as_ref());
    keep(&t, to.as_ref())?;
    keep(&t, from.as_ref())
}

pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64> {
    let data = read(from)?;
    write(to, &data)?;
    Ok(data.len() as u64)
}

/// A second name is a copy here.
pub fn hard_link(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
    if is_there(&to) {
        return Err(ErrorKind::AlreadyExists.into());
    }
    copy(from, to).map(drop)
}

/// There are no rights on files in memory.
#[derive(Clone, Debug)]
pub struct Permissions;

pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf> {
    let there = is_there(&path);
    if there { Ok(plain(path.as_ref())) } else { Err(ErrorKind::NotFound.into()) }
}

#[derive(Clone, Debug)]
pub struct Metadata {
    /// None: a folder.
    len: Option<u64>,
    modified: SystemTime,
}

impl Metadata {
    #[expect(clippy::len_without_is_empty, reason = "as std has it")]
    pub fn len(&self) -> u64 {
        self.len.unwrap_or(0)
    }

    pub fn is_file(&self) -> bool {
        self.len.is_some()
    }

    pub fn is_dir(&self) -> bool {
        self.len.is_none()
    }

    pub fn is_symlink(&self) -> bool {
        false
    }

    pub fn file_type(&self) -> Metadata {
        self.clone()
    }

    pub fn permissions(&self) -> Permissions {
        Permissions
    }

    pub fn modified(&self) -> Result<SystemTime> {
        Ok(self.modified)
    }
}

pub fn metadata(path: impl AsRef<Path>) -> Result<Metadata> {
    let (t, path) = (tree(), path.as_ref());
    match t.get(path) {
        Some(e) => {
            let len = e.data.as_ref().map(|d| d.len() as u64);
            Ok(Metadata { len, modified: e.modified })
        }
        None if t.is_dir(path) => Ok(Metadata { len: None, modified: SystemTime::now() }),
        None => Err(ErrorKind::NotFound.into()),
    }
}

pub fn symlink_metadata(path: impl AsRef<Path>) -> Result<Metadata> {
    metadata(path)
}

#[derive(Debug)]
pub struct DirEntry(PathBuf);

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.0.clone()
    }

    pub fn file_name(&self) -> std::ffi::OsString {
        self.0.file_name().unwrap_or_default().to_owned()
    }

    pub fn metadata(&self) -> Result<Metadata> {
        metadata(&self.0)
    }

    pub fn file_type(&self) -> Result<Metadata> {
        metadata(&self.0)
    }
}

pub type ReadDir = std::iter::Map<std::vec::IntoIter<PathBuf>, fn(PathBuf) -> Result<DirEntry>>;

pub fn read_dir(path: impl AsRef<Path>) -> Result<ReadDir> {
    let names = tree().read_dir(path.as_ref())?;
    Ok(names.into_iter().map(|p| Ok(DirEntry(p))))
}

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }

    pub fn read(&mut self, _on: bool) -> &mut Self {
        self
    }

    pub fn write(&mut self, on: bool) -> &mut Self {
        self.write = on;
        self
    }

    pub fn append(&mut self, on: bool) -> &mut Self {
        (self.append, self.write) = (on, on);
        self
    }

    pub fn truncate(&mut self, on: bool) -> &mut Self {
        self.truncate = on;
        self
    }

    pub fn create(&mut self, on: bool) -> &mut Self {
        self.create = on;
        self
    }

    pub fn create_new(&mut self, on: bool) -> &mut Self {
        self.create_new = on;
        self
    }

    pub fn open(&self, path: impl AsRef<Path>) -> Result<File> {
        let path = plain(path.as_ref());
        let there = is_there(&path);
        if there && self.create_new {
            return Err(ErrorKind::AlreadyExists.into());
        }
        if (there && self.truncate) || (!there && (self.create || self.create_new)) {
            write(&path, [])?;
        }
        let at = if self.append { read(&path)?.len() } else { 0 };
        // (a folder does not open)
        tree().read(&path)?;
        if path.starts_with(DOWNLOADS) {
            OPEN.with_borrow_mut(|o| o.push(path.clone()));
        }
        Ok(File { path, at, append: self.append, changed: false })
    }
}

/// An open file: its place in the tree. What is written shows at once and goes to the local
/// storage when it is closed.
#[derive(Debug)]
pub struct File {
    path: PathBuf,
    at: usize,
    append: bool,
    changed: bool,
}

impl File {
    pub fn open(path: impl AsRef<Path>) -> Result<File> {
        OpenOptions::new().open(path)
    }

    pub fn create(path: impl AsRef<Path>) -> Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path)
    }

    pub fn create_new(path: impl AsRef<Path>) -> Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }

    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    pub fn metadata(&self) -> Result<Metadata> {
        metadata(&self.path)
    }

    pub fn set_len(&self, len: u64) -> Result<()> {
        let len = usize::try_from(len).map_err(|_| ErrorKind::FileTooLarge)?;
        tree().data_mut(&self.path, SystemTime::now())?.resize(len, 0);
        Ok(())
    }

    pub fn set_permissions(&self, _permissions: Permissions) -> Result<()> {
        Ok(())
    }

    pub fn set_modified(&self, time: SystemTime) -> Result<()> {
        tree().data_mut(&self.path, time).map(drop)
    }

    pub fn sync_all(&self) -> Result<()> {
        keep(&tree(), &self.path)
    }

    pub fn sync_data(&self) -> Result<()> {
        self.sync_all()
    }

    /// (the page that runs has its files alone)
    pub fn lock(&self) -> Result<()> {
        Ok(())
    }

    pub fn unlock(&self) -> Result<()> {
        Ok(())
    }

    pub fn try_lock(&self) -> std::result::Result<(), TryLockError> {
        Ok(())
    }

    pub fn try_lock_shared(&self) -> std::result::Result<(), TryLockError> {
        Ok(())
    }
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let t = tree();
        let data = t.read(&self.path)?.get(self.at..).unwrap_or_default();
        let n = data.len().min(buf.len());
        buf[..n].copy_from_slice(&data[..n]);
        self.at += n;
        Ok(n)
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        let mut t = tree();
        let data = t.data_mut(&self.path, SystemTime::now())?;
        if self.append {
            self.at = data.len();
        }
        let end = self.at + buf.len();
        if data.len() < end {
            data.resize(end, 0);
        }
        data[self.at..end].copy_from_slice(buf);
        self.at = end;
        self.changed = true;
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        let end = self.metadata()?.len();
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => end.checked_add_signed(n),
            SeekFrom::Current(n) => (self.at as u64).checked_add_signed(n),
        };
        let at = at.ok_or(ErrorKind::InvalidInput)?;
        self.at = usize::try_from(at).map_err(|_| ErrorKind::InvalidInput)?;
        Ok(at)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        OPEN.with_borrow_mut(|o| {
            if let Some(i) = o.iter().position(|p| *p == self.path) {
                o.swap_remove(i);
            }
        });
        if self.changed {
            let _ = keep(&tree(), &self.path);
            written(&self.path);
        }
    }
}
