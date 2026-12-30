//! Why a core that a window started did not start: written by the core before it ends
//! (`<stem>-core.failed` next to the settings), read by the window that waited for it
//! (`link::start_local`), which offers help by its kind rather than the bare text.

use std::path::{Path, PathBuf};

use crate::folder::Taken;

/// Why the core did not start.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum StartFailure {
    /// Another core uses the data folder `folder`: the core of the settings file `settings`
    /// (process `pid`), if it is known.
    FolderTaken {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        settings: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pid: Option<u32>,
    },
    /// Anything else, as the log tells it.
    Other { error: String },
}

impl std::fmt::Display for StartFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartFailure::FolderTaken { folder, settings: Some(s), pid } => write!(
                f,
                "another core uses the folder {} (the core of {}, process {}): one core per folder",
                folder.display(),
                s.display(),
                pid.unwrap_or_default()
            ),
            StartFailure::FolderTaken { folder, .. } => {
                write!(f, "another core uses the folder {}: one core per folder", folder.display())
            }
            StartFailure::Other { error } => f.write_str(error),
        }
    }
}

impl From<Taken> for StartFailure {
    fn from(t: Taken) -> StartFailure {
        match t {
            Taken::Other { folder, holder } => {
                let (settings, pid) = holder.map_or((None, None), |(s, p)| (Some(s), Some(p)));
                StartFailure::FolderTaken { folder, settings, pid }
            }
            t @ Taken::Io(..) => StartFailure::Other { error: t.to_string() },
        }
    }
}

/// The file of the settings file `settings`.
pub fn path(settings: &Path) -> PathBuf {
    paxon_base::paths::sibling(settings, "core.failed")
}

/// Writes why the core of `settings` did not start, for the window that started it.
pub fn write(settings: &Path, failure: &StartFailure) {
    let p = path(settings);
    let written = toml::to_string(failure)
        .map_err(|e| e.to_string())
        .and_then(|t| portable::fs::write(&p, t).map_err(|e| e.to_string()));
    if let Err(e) = written {
        paxon_base::log::error(format_args!("{}: {e}", p.display()));
    }
}

/// Why the core of `settings` did not start, if it wrote it; the file is removed.
pub fn take(settings: &Path) -> Option<StartFailure> {
    let p = path(settings);
    let text = portable::fs::read_to_string(&p).ok()?;
    let _ = portable::fs::remove_file(&p);
    toml::from_str(&text).ok()
}

/// Removes what an earlier start left.
pub fn clear(settings: &Path) {
    let _ = portable::fs::remove_file(path(settings));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_written_and_taken_once() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert_eq!(take(&settings), None);
        let failure = StartFailure::FolderTaken {
            folder: dir.path().into(),
            settings: Some(dir.path().join("other.toml")),
            pid: Some(42),
        };
        write(&settings, &failure);
        assert!(path(&settings).ends_with("paxon-core.failed"));
        assert_eq!(take(&settings), Some(failure));
        assert_eq!(take(&settings), None);
        write(&settings, &StartFailure::Other { error: "port".into() });
        clear(&settings);
        assert_eq!(take(&settings), None);
    }
}
