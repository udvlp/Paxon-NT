//! Whether a device file (a serial port) may be opened, without opening it: that would switch
//! the lines of the port, and some TNCs start anew then.

use std::path::Path;

/// Whether this program's user, or the account of the system service (`system`), may read and
/// write `path`. True where it cannot be told: on Windows, and without that account.
pub fn may_open(path: &Path, system: bool) -> bool {
    #[cfg(unix)]
    let may = if system { account::may_open(path).unwrap_or(true) } else { user_may_open(path) };
    #[cfg(not(unix))]
    let may = {
        let _ = (path, system);
        true
    };
    may
}

/// The account of the system service; None on Windows.
pub fn system_account() -> Option<&'static str> {
    match std::env::consts::OS {
        "linux" => Some(paxon_base::paths::LINUX_ACCOUNT),
        "macos" => Some(paxon_base::paths::MAC_ACCOUNT),
        _ => None,
    }
}

#[cfg(unix)]
fn user_may_open(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return true };
    // SAFETY: `path` is a string with a zero at its end that lives through the call.
    unsafe { libc::access(path.as_ptr(), libc::R_OK | libc::W_OK) == 0 }
}

#[cfg(unix)]
mod account {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    /// From the owner and the mode of the file and the groups of the account: root, who asks,
    /// may open everything.
    pub fn may_open(path: &Path) -> Option<bool> {
        let file = std::fs::metadata(path).ok()?;
        let account = super::system_account()?;
        let ids = |option: &str| {
            let out = paxon_base::quiet::command("id").args([option, account]).output().ok()?;
            let text = String::from_utf8(out.stdout).ok().filter(|_| out.status.success())?;
            text.split_whitespace().map(|w| w.parse().ok()).collect::<Option<Vec<u32>>>()
        };
        Some(allowed(file.mode(), (file.uid(), file.gid()), *ids("-u")?.first()?, &ids("-G")?))
    }

    pub fn allowed(mode: u32, (uid, gid): (u32, u32), user: u32, groups: &[u32]) -> bool {
        let shift = if uid == user {
            6
        } else if groups.contains(&gid) {
            3
        } else {
            0
        };
        (mode >> shift) & 0o6 == 0o6
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn rights_of_an_account() {
        let port = |user, groups: &[u32]| account::allowed(0o020660, (0, 20), user, groups);
        assert!(port(0, &[0]) && port(990, &[990, 20]) && !port(990, &[990]));
        assert!(account::allowed(0o666, (0, 0), 990, &[990]));
        assert!(!account::allowed(0o066, (990, 0), 990, &[990]));
    }

    #[test]
    fn a_file_of_ones_own() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(may_open(file.path(), false));
        assert!(!may_open(&file.path().join("no such"), false));
    }
}
