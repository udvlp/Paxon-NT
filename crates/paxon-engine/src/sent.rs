//! The files sent with 7Plus (`sent-7plus.toml` next to the settings): a receiver's error report
//! may come days later, by way of a mailbox, and names the file only by its short name
//! (`transfer::answer_7plus_report`).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// The files kept, the latest ones.
const KEPT: usize = 200;

/// One reader or writer at a time: files are sent on several connections.
static ONE: Mutex<()> = Mutex::new(());

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Sent {
    files: Vec<PathBuf>,
}

fn file(data: &Path) -> PathBuf {
    data.join("sent-7plus.toml")
}

fn read(data: &Path) -> Sent {
    let text = portable::fs::read_to_string(file(data)).unwrap_or_default();
    toml::from_str(&text).unwrap_or_default()
}

/// The files sent, the latest first; `data` is the folder of the settings.
pub fn files(data: &Path) -> Vec<PathBuf> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    read(data).files
}

/// `path` has been sent. Without the list only the answer to an error report is missing: an
/// error goes to the log.
pub fn remember(data: &Path, path: &Path) {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut sent = read(data);
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    if sent.files.first() == Some(&path) {
        return;
    }
    sent.files.retain(|p| *p != path);
    sent.files.insert(0, path);
    sent.files.truncate(KEPT);
    let written = toml::to_string(&sent)
        .map_err(std::io::Error::other)
        .and_then(|t| paxon_base::private::write_private(&file(data), t.as_bytes()));
    if let Err(e) = written {
        paxon_base::log::error(format_args!("{}: {e}", file(data).display()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_files_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = |n: usize| dir.path().join(format!("{n}.jpg"));
        assert!(files(dir.path()).is_empty());
        for n in 0..KEPT + 5 {
            remember(dir.path(), &path(n));
        }
        remember(dir.path(), &path(100));
        let kept = files(dir.path());
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept[..2], [path(100), path(KEPT + 4)]);
        assert_eq!(kept.iter().filter(|p| **p == path(100)).count(), 1);
        // a damaged list starts anew
        portable::fs::write(file(dir.path()), "files = 3").unwrap();
        remember(dir.path(), &path(1));
        assert_eq!(files(dir.path()), [path(1)]);
    }
}
