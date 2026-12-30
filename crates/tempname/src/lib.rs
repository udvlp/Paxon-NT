//! New files with unique names, and temporary files that are deleted when dropped: the parts
//! BinSplit sends, the incomplete files of a reception, the files gpg reads and writes.

use portable::fs::{File, OpenOptions};
use portable::time::{SystemTime, UNIX_EPOCH};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// How often [`create_new`] tries another name before it gives up.
const ATTEMPTS: usize = 1000;

/// A number for a file name: random from the system, mixed with the time, the process and a
/// counter, so that two calls differ even without the system's random source.
pub fn random() -> u128 {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut r = [0u8; 16];
    let _ = getrandom::fill(&mut r);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let own = (u128::from(portable::process_id()) << 64)
        | u128::from(COUNTER.fetch_add(1, Ordering::Relaxed));
    u128::from_le_bytes(r) ^ nanos.rotate_left(64) ^ own
}

/// A new empty file in `dir` (made if missing), open for reading and writing, named by `name`
/// from a [`random`] number; another number while the name is taken.
pub fn create_new(dir: &Path, name: impl Fn(u128) -> String) -> io::Result<(PathBuf, File)> {
    portable::fs::create_dir_all(dir)?;
    for _ in 0..ATTEMPTS {
        let path = dir.join(name(random()));
        match OpenOptions::new().read(true).write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other(format!("no free file name in {}", dir.display())))
}

/// A file of the program's own that is deleted when dropped, on every path.
#[derive(Debug)]
pub struct TempFile(PathBuf);

impl TempFile {
    /// Takes over the file at `path`: it goes with this.
    pub fn new(path: PathBuf) -> TempFile {
        TempFile(path)
    }

    /// A new empty file in `dir` as [`create_new`] makes it, closed again.
    pub fn create(dir: &Path, name: impl Fn(u128) -> String) -> io::Result<TempFile> {
        create_new(dir, name).map(|(path, _)| TempFile(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = portable::fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_differ_and_files_go() {
        let dir = std::env::temp_dir().join(format!("tempname-test-{}", std::process::id()));
        // a name space of 16 values: taken names are passed over
        let name = |r: u128| format!("t{:x}.tmp", r & 0xF);
        let files: Vec<TempFile> = (0..16).map(|_| TempFile::create(&dir, name).unwrap()).collect();
        let mut paths: Vec<&Path> = files.iter().map(TempFile::path).collect();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), 16);
        assert!(paths.iter().all(|p| p.exists()));
        let kept: Vec<PathBuf> = paths.iter().map(|p| p.to_path_buf()).collect();
        drop(files);
        assert!(kept.iter().all(|p| !p.exists()));
        let _ = portable::fs::remove_dir(&dir);
    }

    #[test]
    fn a_full_name_space_is_an_error() {
        let dir = std::env::temp_dir().join(format!("tempname-full-{}", std::process::id()));
        let one = TempFile::create(&dir, |_| "only.tmp".into()).unwrap();
        assert!(create_new(&dir, |_| "only.tmp".into()).is_err());
        drop(one);
        let _ = portable::fs::remove_dir(&dir);
    }
}
