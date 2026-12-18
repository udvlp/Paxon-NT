//! The lock file of a running core (`<stem>-core.lock` next to the settings, `paxon-core.lock`
//! for `paxon.toml`): where it listens and the key of the local clients, readable by the user
//! only. The core holds a shared lock on it while it runs, so that a second core for the same
//! settings finds it taken; clients read it to find the core.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use proto::Key;

use crate::clients::{new_key, sibling};

/// What the lock file tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreInfo {
    pub pid: u32,
    /// Where the core listens.
    pub address: SocketAddr,
    /// The key of the local clients (name [`crate::clients::LOCAL`]).
    pub key: Key,
    /// The program version of the core.
    pub program: String,
}

impl CoreInfo {
    fn to_text(&self) -> String {
        format!(
            "pid = {}\naddress = \"{}\"\nkey = \"{}\"\nprogram = \"{}\"\n",
            self.pid,
            self.address,
            self.key.to_text(),
            self.program
        )
    }

    fn parse(text: &str) -> Option<CoreInfo> {
        let value = |name: &str| {
            text.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == name).then(|| v.trim().trim_matches('"').to_string())
            })
        };
        Some(CoreInfo {
            pid: value("pid")?.parse().ok()?,
            address: value("address")?.parse().ok()?,
            key: Key::from_text(&value("key")?)?,
            program: value("program").unwrap_or_default(),
        })
    }
}

/// The lock file for the settings file `settings`.
pub fn lock_path(settings: &Path) -> PathBuf {
    sibling(settings, "core.lock")
}

/// The core that runs for these settings, if one does (the file is there and locked).
pub fn running(settings: &Path) -> Option<CoreInfo> {
    let path = lock_path(settings);
    let text = std::fs::read_to_string(&path).ok()?;
    let f = File::open(&path).ok()?;
    match f.try_lock() {
        // nobody holds it: left behind by a core that ended without removing it
        Ok(()) => None,
        Err(_) => CoreInfo::parse(&text),
    }
}

/// The lock of this core: removed when dropped.
pub struct CoreLock {
    path: PathBuf,
    file: Option<File>,
    pub info: CoreInfo,
}

/// Why the lock was not taken.
#[derive(Debug)]
pub enum LockError {
    /// Another core runs for these settings.
    Running(Option<CoreInfo>),
    Io(io::Error),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Running(Some(i)) => {
                write!(
                    f,
                    "a core runs already for these settings (process {}, {})",
                    i.pid, i.address
                )
            }
            LockError::Running(None) => f.write_str("a core runs already for these settings"),
            LockError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl CoreLock {
    /// Takes the lock for `settings` and writes where this core listens with a new local key.
    pub fn take(
        settings: &Path,
        address: SocketAddr,
        program: &str,
    ) -> Result<CoreLock, LockError> {
        let path = lock_path(settings);
        let file = open_private(&path, false).map_err(LockError::Io)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LockError::Running(running(settings))),
            Err(TryLockError::Error(e)) => return Err(LockError::Io(e)),
        }
        let key = new_key().map_err(LockError::Io)?;
        let info = CoreInfo { pid: std::process::id(), address, key, program: program.into() };
        let write = |mut f: &File| -> io::Result<()> {
            f.set_len(0)?;
            f.write_all(info.to_text().as_bytes())?;
            f.sync_all()
        };
        write(&file).map_err(LockError::Io)?;
        // shared from now on: the clients read it (an exclusive lock keeps them out on Windows)
        file.unlock().map_err(LockError::Io)?;
        match file.try_lock_shared() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LockError::Running(running(settings))),
            Err(TryLockError::Error(e)) => return Err(LockError::Io(e)),
        }
        // a second core that took it in between has written its own
        let now = std::fs::read_to_string(&path).map_err(LockError::Io)?;
        if CoreInfo::parse(&now).as_ref() != Some(&info) {
            return Err(LockError::Running(CoreInfo::parse(&now)));
        }
        Ok(CoreLock { path, file: Some(file), info })
    }
}

impl Drop for CoreLock {
    fn drop(&mut self) {
        // unlocked by closing; removed so that no client looks for a core that is gone
        drop(self.file.take());
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Opens (creating) a file only its user may read and write; `truncate` empties it.
fn open_private(path: &Path, truncate: bool) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(truncate);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Writes a file only its user may read and write (keys).
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = open_private(&tmp, true)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Where the windows of this computer reach a core listening on `addr`: on loopback when it
/// listens on every network (`0.0.0.0`, `::`).
pub fn reachable(mut addr: SocketAddr) -> SocketAddr {
    if addr.ip().is_unspecified() {
        addr.set_ip(match addr {
            SocketAddr::V4(_) => std::net::Ipv4Addr::LOCALHOST.into(),
            SocketAddr::V6(_) => std::net::Ipv6Addr::LOCALHOST.into(),
        });
    }
    addr
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_core_on_every_network_is_reached_on_loopback() {
        let r = |a: &str| super::reachable(a.parse().unwrap()).to_string();
        assert_eq!(r("0.0.0.0:9453"), "127.0.0.1:9453");
        assert_eq!(r("[::]:9453"), "[::1]:9453");
        assert_eq!(r("192.0.2.1:9453"), "192.0.2.1:9453");
    }

    use super::*;

    #[test]
    fn one_core_per_settings_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert!(lock_path(&settings).ends_with("paxon-core.lock"));
        assert!(running(&settings).is_none());
        let addr: SocketAddr = "127.0.0.1:4711".parse().unwrap();
        let lock = CoreLock::take(&settings, addr, "4.0.4034").unwrap();
        let info = running(&settings).expect("running");
        assert_eq!(info, lock.info);
        assert_eq!(info.address, addr);
        match CoreLock::take(&settings, "127.0.0.1:4712".parse().unwrap(), "x") {
            Err(LockError::Running(Some(i))) => assert_eq!(i.address, addr),
            _ => panic!("taken twice"),
        }
        // another settings file has a core of its own
        let other = CoreLock::take(&dir.path().join("test.toml"), addr, "x").unwrap();
        assert!(other.path.ends_with("test-core.lock"));
        drop(lock);
        assert!(running(&settings).is_none());
        assert!(!lock_path(&settings).exists());
    }

    #[test]
    fn a_lock_file_left_behind_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        std::fs::write(lock_path(&settings), "pid = 1\naddress = \"127.0.0.1:1\"\n").unwrap();
        assert!(running(&settings).is_none());
        let lock = CoreLock::take(&settings, "127.0.0.1:2".parse().unwrap(), "x").unwrap();
        assert_eq!(running(&settings).unwrap().address, lock.info.address);
    }
}
