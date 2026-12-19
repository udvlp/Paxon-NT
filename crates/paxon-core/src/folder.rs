//! One core per data folder (CC-5): the journals of the consoles (mapped files) and the
//! station database next to the settings belong to the core that runs there. A core holds an
//! exclusive lock on `paxon-folder.lock` in that folder while it runs, the core of
//! `paxon-core` and the core in the window's process alike; a second core for another
//! settings file in the same folder does not start. (Two cores for the same settings file
//! are kept apart before, by [`crate::lock`].)

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::lock;

/// The name of the lock file in the folder.
pub const FILE: &str = "paxon-folder.lock";

/// The lock of the folder: free again when dropped.
pub struct FolderLock {
    _file: File,
}

/// Why the folder's lock was not taken.
#[derive(Debug)]
pub enum Taken {
    /// Another core runs in the folder: the core of the settings file `settings` (process
    /// `pid`), or one that is not known.
    Other {
        folder: PathBuf,
        holder: Option<(PathBuf, u32)>,
    },
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for Taken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Taken::Other { folder, holder: Some((settings, pid)) } => write!(
                f,
                "another core uses the folder {} (the core of {}, process {pid}): one core per \
                 folder",
                folder.display(),
                settings.display()
            ),
            Taken::Other { folder, holder: None } => {
                write!(f, "another core uses the folder {}: one core per folder", folder.display())
            }
            Taken::Io(path, e) => write!(f, "{}: {e}", path.display()),
        }
    }
}

impl Taken {
    /// The text for the user, in the program's language.
    pub fn message(&self) -> String {
        use i18n::main as t;
        let shown = |p: &Path| p.display().to_string();
        match self {
            Taken::Other { folder, holder: Some((settings, pid)) } => {
                i18n::tr!(t::FOLDER_TAKEN_BY, &shown(folder), &shown(settings), *pid).to_string()
            }
            Taken::Other { folder, holder: None } => {
                i18n::tr!(t::FOLDER_TAKEN, &shown(folder)).to_string()
            }
            Taken::Io(..) => self.to_string(),
        }
    }
}

/// The folder of the settings file `settings`.
fn folder(settings: &Path) -> PathBuf {
    match settings.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

impl FolderLock {
    /// Takes the lock of the folder of the settings file `settings`.
    pub fn take(settings: &Path) -> Result<FolderLock, Taken> {
        let folder = folder(settings);
        let path = folder.join(FILE);
        let io = |e| Taken::Io(path.clone(), e);
        std::fs::create_dir_all(&folder).map_err(io)?;
        let file = OpenOptions::new().write(true).create(true).truncate(false).open(&path);
        let file = file.map_err(io)?;
        match file.try_lock() {
            Ok(()) => Ok(FolderLock { _file: file }),
            Err(TryLockError::WouldBlock) => {
                Err(Taken::Other { holder: holder(&folder, settings), folder })
            }
            Err(TryLockError::Error(e)) => Err(io(e)),
        }
    }
}

/// The core of another settings file that runs in `folder`: the settings file and its
/// process, as its lock file ([`crate::lock`]) tells.
fn holder(folder: &Path, settings: &Path) -> Option<(PathBuf, u32)> {
    let mine = settings.file_name();
    std::fs::read_dir(folder).ok()?.flatten().find_map(|e| {
        let name = e.file_name();
        let stem = name.to_str()?.strip_suffix("-core.lock")?;
        let other = folder.join(format!("{stem}.toml"));
        if other.file_name() == mine {
            return None;
        }
        lock::running(&other).map(|info| (other, info.pid))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second settings file in the same folder gets no core of its own while the first
    /// runs, and the message names the first; another folder is free.
    #[test]
    fn one_core_per_folder() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::English);
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("paxon.toml");
        let lock = FolderLock::take(&first).unwrap();
        let core = lock::CoreLock::take(&first, "127.0.0.1:7040".parse().unwrap(), "x").unwrap();
        let second = dir.path().join("test.toml");
        let e = FolderLock::take(&second).err().unwrap();
        match &e {
            Taken::Other { folder, holder: Some((settings, pid)) } => {
                assert_eq!(folder, dir.path());
                assert_eq!(settings, &first);
                assert_eq!(*pid, std::process::id());
            }
            e => panic!("{e:?}"),
        }
        assert!(e.message().contains("paxon.toml"), "{}", e.message());
        // elsewhere: free
        let other = tempfile::tempdir().unwrap();
        let _elsewhere = FolderLock::take(&other.path().join("test.toml")).unwrap();
        // free again once the first ends
        drop(core);
        drop(lock);
        let _second = FolderLock::take(&second).unwrap();
    }
}
