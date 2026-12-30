//! The lock file of a running core (`<stem>-core.lock` next to the settings, `paxon-core.lock`
//! for `paxon.toml`): where it listens and the key of the local clients, readable by the user
//! only (that of the system service also by its group, K-11). The core holds a shared lock on
//! it while it runs, so that a second core for the same settings finds it taken; clients read
//! it to find the core.

use portable::fs::{File, TryLockError};
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use proto::Key;

use crate::clients::new_key;
use paxon_base::paths::sibling;
use paxon_base::private::open_private;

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

/// The core that runs for these settings, if one does (the file is there and locked). One that
/// is just taking its lock is waited for a moment: until then the file may still be that of a
/// core that crashed, or half written.
pub fn running(settings: &Path) -> Option<CoreInfo> {
    let path = lock_path(settings);
    let mut free = false;
    for _ in 0..RETRIES {
        match look(&path) {
            Look::Held(info) => return info,
            // nobody holds it: left behind by a core that ended without removing it (a core
            // taking its lock lets it go for a moment between writing and holding it shared:
            // looked again, CC-30)
            Look::Free if free => return None,
            Look::Free => free = true,
            Look::Gone => return None,
            Look::Busy => free = false,
        }
        std::thread::sleep(GAP);
    }
    None
}

/// What a look at the lock file shows.
enum Look {
    /// There is none, or it may not be read.
    Gone,
    Free,
    /// Someone has it for itself: a core that writes it, or another look.
    Busy,
    /// A core runs, with what it has written.
    Held(Option<CoreInfo>),
}

fn look(path: &Path) -> Look {
    let read = || portable::fs::read_to_string(path).ok().and_then(|t| CoreInfo::parse(&t));
    let Ok(f) = File::open(path) else { return Look::Gone };
    let is_free = || match f.try_lock() {
        Ok(()) => {
            let _ = f.unlock();
            Ok(true)
        }
        Err(TryLockError::WouldBlock) => Ok(false),
        Err(TryLockError::Error(e)) => Err(e),
    };
    match is_free() {
        Ok(true) => return Look::Free,
        Ok(false) => {}
        // (a file system that locks only what is open for writing: only the text can tell)
        Err(_) => return Look::Held(read()),
    }
    // held shared beside the core's own lock nobody writes it
    let info = match f.try_lock_shared() {
        Ok(()) => {
            let info = read();
            let _ = f.unlock();
            info
        }
        Err(_) => return Look::Busy,
    };
    // (it was another look that held it)
    if is_free().unwrap_or(false) { Look::Free } else { Look::Held(info) }
}

/// Whether these settings' core runs where this user may not look (the system service's, for
/// a user not yet in its group, K-11): `Some(true)` if its lock file is there but cannot be
/// read, `None` if its folder may not be searched, so that the lock file cannot be seen at all
/// (whether a core runs there only the service manager can tell: the packages create the
/// folder whether the service is switched on or not).
pub fn hidden(settings: &Path) -> Option<bool> {
    let path = lock_path(settings);
    let denied = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;
    match portable::fs::metadata(&path) {
        Ok(_) => Some(portable::fs::read(&path).is_err_and(|e| denied(&e))),
        Err(e) if denied(&e) => None,
        Err(_) => Some(false),
    }
}

/// How long a lock is tried again that someone held only for a look ([`running`], CC-30).
const GAP: Duration = Duration::from_millis(5);
const RETRIES: usize = 40;

/// `lock`, tried again for a while if someone else holds the lock: a window that looks for
/// the core holds it a moment (CC-30).
fn retried(lock: impl Fn() -> Result<(), TryLockError>) -> Result<(), TryLockError> {
    for _ in 0..RETRIES {
        match lock() {
            Err(TryLockError::WouldBlock) => std::thread::sleep(GAP),
            r => return r,
        }
    }
    lock()
}

/// Gives the lock of `file` back. Closing the file alone does not always: on Unix a program just
/// being started has it open too, until it runs, and would hold the lock for that moment.
pub(crate) fn let_go(file: &File) {
    let _ = file.unlock();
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
        let mut file = open_private(&path, false).map_err(LockError::Io)?;
        // the system service's: its group may read it too, whose members' windows take this
        // core (K-11; the folder lets only the group in, Windows grants the user by its ACL)
        #[cfg(unix)]
        if settings.parent() == Some(paxon_base::paths::system_data().as_path()) {
            use std::os::unix::fs::PermissionsExt;
            let _ = file.set_permissions(portable::fs::Permissions::from_mode(0o640));
        }
        match retried(|| file.try_lock()) {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LockError::Running(running(settings))),
            Err(TryLockError::Error(e)) => return Err(LockError::Io(e)),
        }
        let key = new_key().map_err(LockError::Io)?;
        let info = CoreInfo { pid: std::process::id(), address, key, program: program.into() };
        let write = |f: &mut File| -> io::Result<()> {
            f.set_len(0)?;
            f.write_all(info.to_text().as_bytes())?;
            f.sync_all()
        };
        write(&mut file).map_err(LockError::Io)?;
        // shared from now on: the clients read it (an exclusive lock keeps them out on Windows)
        file.unlock().map_err(LockError::Io)?;
        match retried(|| file.try_lock_shared()) {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(LockError::Running(running(settings))),
            Err(TryLockError::Error(e)) => return Err(LockError::Io(e)),
        }
        // a second core that took it in between has written its own
        let now = portable::fs::read_to_string(&path).map_err(LockError::Io)?;
        if CoreInfo::parse(&now).as_ref() != Some(&info) {
            return Err(LockError::Running(CoreInfo::parse(&now)));
        }
        Ok(CoreLock { path, file: Some(file), info })
    }
}

impl Drop for CoreLock {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            let_go(&file);
        }
        // removed so that no client looks for a core that is gone
        let _ = portable::fs::remove_file(&self.path);
    }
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

    /// A core is hidden only where its lock file is there and cannot be read; a folder that
    /// may not be searched tells nothing (`None`: the service manager is asked), as the
    /// packages' `/var/lib/paxon` (0750) for a user outside the group: 4.0.4037 took it for a
    /// running service core and did not start.
    #[test]
    fn a_folder_that_may_not_be_searched_does_not_hide_a_core() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert_eq!(hidden(&settings), Some(false), "no lock file");
        portable::fs::write(lock_path(&settings), "x").unwrap();
        assert_eq!(hidden(&settings), Some(false), "a lock file that may be read");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let set = |p: &Path, mode| {
                portable::fs::set_permissions(p, portable::fs::Permissions::from_mode(mode))
                    .unwrap()
            };
            set(&lock_path(&settings), 0o000);
            // (root reads it anyway: nothing to test then)
            if portable::fs::read(lock_path(&settings)).is_err() {
                assert_eq!(hidden(&settings), Some(true), "a lock file that may not be read");
                set(dir.path(), 0o000);
                assert_eq!(hidden(&settings), None, "a folder that may not be searched");
                set(dir.path(), 0o700);
            }
            set(&lock_path(&settings), 0o600);
        }
    }

    /// A window that looks for the core all the time does not make the core's start fail
    /// (CC-30).
    #[test]
    fn looking_for_the_core_does_not_stop_its_start() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let looker = {
            let (settings, done) = (settings.clone(), done.clone());
            std::thread::spawn(move || {
                while !done.load(std::sync::atomic::Ordering::SeqCst) {
                    let _ = running(&settings);
                }
            })
        };
        let address = "127.0.0.1:9453".parse().unwrap();
        for i in 0..300 {
            let taken = CoreLock::take(&settings, address, "4.0.1");
            assert!(taken.is_ok(), "try {i}: {}", taken.err().unwrap());
        }
        done.store(true, std::sync::atomic::Ordering::SeqCst);
        looker.join().unwrap();
    }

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

    /// A core that starts beside the lock file of one that crashed: whoever looks meanwhile
    /// hears of the new one, never of the old one and not of none while it is being written.
    #[test]
    fn a_core_that_starts_after_a_crash_is_never_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let info = |address: &str| CoreInfo {
            pid: 1,
            address: address.parse().unwrap(),
            key: new_key().unwrap(),
            program: "x".into(),
        };
        let (old, new) = (info("127.0.0.1:1"), info("127.0.0.1:2"));
        portable::fs::write(lock_path(&settings), old.to_text()).unwrap();
        // as in `CoreLock::take`, slowly
        let mut file = open_private(&lock_path(&settings), false).unwrap();
        file.try_lock().unwrap();
        let text = new.to_text();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(4 * GAP);
            file.set_len(0).unwrap();
            std::thread::sleep(4 * GAP);
            file.write_all(text.as_bytes()).unwrap();
            file.unlock().unwrap();
            retried(|| file.try_lock_shared()).unwrap();
            file
        });
        assert_eq!(running(&settings), Some(new.clone()));
        let file = writer.join().unwrap();
        assert_eq!(running(&settings), Some(new));
        let_go(&file);
        assert_eq!(running(&settings), None);
    }

    /// The same with real starts, one after the other: once found the core stays found.
    #[test]
    fn a_core_found_once_stays_found() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        for port in 1..=100 {
            let address = SocketAddr::from(([127, 0, 0, 1], port));
            let start = {
                let settings = settings.clone();
                std::thread::spawn(move || CoreLock::take(&settings, address, "x").unwrap())
            };
            let found = loop {
                if let Some(info) = running(&settings) {
                    break info;
                }
            };
            assert_eq!(found.address, address);
            assert_eq!(running(&settings).as_ref(), Some(&found));
            // (a crash: the file stays)
            let_go(&start.join().unwrap().file.take().unwrap());
            portable::fs::write(lock_path(&settings), found.to_text()).unwrap();
        }
    }

    /// The lock is free once the core lets it go, even while a program just being started still
    /// has the file open (here: a second handle of the same open file).
    #[test]
    fn a_program_being_started_does_not_keep_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let lock = CoreLock::take(&settings, "127.0.0.1:1".parse().unwrap(), "x").unwrap();
        let seen = File::open(lock_path(&settings)).unwrap();
        let _started = lock.file.as_ref().unwrap().try_clone().unwrap();
        assert!(seen.try_lock().is_err());
        drop(lock);
        seen.try_lock().unwrap();
    }

    #[test]
    fn a_lock_file_left_behind_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        portable::fs::write(lock_path(&settings), "pid = 1\naddress = \"127.0.0.1:1\"\n").unwrap();
        assert!(running(&settings).is_none());
        let lock = CoreLock::take(&settings, "127.0.0.1:2".parse().unwrap(), "x").unwrap();
        assert_eq!(running(&settings).unwrap().address, lock.info.address);
    }
}
