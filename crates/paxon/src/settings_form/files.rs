//! The files page: the folders for received and remote files, which stations may start a
//! reception, what happens to the parts of 7Plus files.

use super::bind::Bind;
use super::{Page, Reply, set_text, text};
use crate::forms::files::id as files;
use config::{AutoReceive, Config};
use widgets::Control;

/// The choices of automatic reception, in the order of the box.
const AUTO_RECEIVE: [AutoReceive; 3] =
    [AutoReceive::Always, AutoReceive::NotBoxOrDigi, AutoReceive::Never];

static BINDS: [Bind; 3] = [
    Bind::Choice {
        id: files::AUTO_RECEIVE,
        items: || {
            use i18n::files as F;
            [F::AUTO_RECEIVE_ALWAYS, F::AUTO_RECEIVE_NOT_BOX_OR_DIGI, F::AUTO_RECEIVE_NEVER]
                .iter()
                .map(|t| t.text().to_string())
                .collect()
        },
        get: |c| AUTO_RECEIVE.iter().position(|&a| a == c.files.auto_receive),
        set: |c, i| c.files.auto_receive = AUTO_RECEIVE.get(i).copied().unwrap_or_default(),
    },
    Bind::Check {
        id: files::DECODE_7PLUS,
        get: |c| c.files.decode_7plus,
        set: |c, on| c.files.decode_7plus = on,
    },
    Bind::Check {
        id: files::DELETE_7PLUS_PARTS,
        get: |c| c.files.delete_7plus_parts,
        set: |c, on| c.files.delete_7plus_parts = on,
    },
];

/// Deleting the parts is a choice only while they are joined.
fn enable_delete(form: &mut Control) {
    let on = crate::controls::checked(form, files::DECODE_7PLUS).unwrap_or(true);
    crate::controls::set_enabled(form, files::DELETE_7PLUS_PARTS, on);
}

/// The folders of the page with the edit of each.
fn folders(c: &mut Config) -> [(&'static str, &mut String); 2] {
    [(files::RECEIVE_FOLDER, &mut c.files.receive), (files::REMOTE_FOLDER, &mut c.files.remote)]
}

/// A folder as shown: without a separator at the end, but for the root of a disk ("/", "D:\"),
/// which is none without it.
fn shown(path: &str) -> &str {
    let folder = path.trim_end_matches(['\\', '/']);
    if folder.is_empty() || folder.ends_with(':') { path } else { folder }
}

/// Whether `path` is an absolute one on the core's computer, which may be another system than
/// the window's: `/home/…` or `C:\…`, `\\server\…`. `like`: an absolute path there, if one is
/// known; otherwise either form will do.
fn absolute(path: &str, like: Option<&str>) -> bool {
    let unix = |p: &str| p.starts_with('/') && !p.starts_with("//");
    let windows = |p: &str| {
        let b = p.as_bytes();
        let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':';
        (drive && matches!(b[2], b'\\' | b'/')) || p.starts_with(r"\\") || p.starts_with("//")
    };
    match like {
        Some(l) if unix(l) => path.starts_with('/'),
        Some(l) if windows(l) => windows(path),
        _ => unix(path) || windows(path),
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct FilesPage {
    /// What empty folders mean on the core's computer; None: not known, they are shown empty.
    pub(super) defaults: Option<paxcore::DefaultFolders>,
}

impl FilesPage {
    /// The defaults in the order of [`folders`].
    fn defaults(&self) -> [Option<String>; 2] {
        let d = self.defaults.clone();
        d.map_or([None, None], |d| [Some(d.receive), Some(d.remote)])
    }
}

impl Page for FilesPage {
    fn key(&self) -> &'static str {
        files::RECEIVE_FOLDER
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    /// The folders in effect on the core's computer, the defaults included.
    fn fill(&mut self, form: &mut Control, c: &Config) {
        let set =
            [(files::RECEIVE_FOLDER, &c.files.receive), (files::REMOTE_FOLDER, &c.files.remote)];
        for ((name, folder), default) in set.into_iter().zip(self.defaults()) {
            let folder = folder.trim();
            let text = if folder.is_empty() { default.unwrap_or_default() } else { folder.into() };
            set_text(form, name, shown(&text));
        }
        enable_delete(form);
    }

    /// Only an absolute folder or none (the default); else the old one stays and the field
    /// shows it again. The defaults are shown; unchanged they stay "the default" ("").
    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        let mut kept = Vec::new();
        for ((name, folder), default) in folders(c).into_iter().zip(self.defaults()) {
            let Some(t) = text(form, name) else { continue };
            let t = t.trim();
            if default.as_deref().is_some_and(|d| shown(t) == shown(d)) {
                *folder = String::new();
            } else if t.is_empty() || absolute(t, default.as_deref()) {
                *folder = t.to_string();
            } else {
                let old =
                    if folder.is_empty() { default.unwrap_or_default() } else { folder.clone() };
                kept.push((name, old));
            }
        }
        for (name, old) in kept {
            set_text(form, name, shown(&old));
        }
    }

    fn click(&mut self, form: &mut Control, id: &str) -> Option<Reply> {
        let (edit, title) = match id {
            files::DECODE_7PLUS => {
                enable_delete(form);
                return Some(Reply::Done);
            }
            files::RECEIVE_BROWSE => {
                (files::RECEIVE_FOLDER, i18n::files::FOLDER_FOR_DOWNLOADED_FILES)
            }
            files::REMOTE_BROWSE => (files::REMOTE_FOLDER, i18n::files::FOLDER_FOR_REMOTE_FILES),
            _ => return None,
        };
        Some(Reply::PickFolder { edit, title: i18n::tr!(title).to_string() })
    }
}

#[cfg(test)]
mod tests {
    use super::absolute;

    /// The core's computer decides what an absolute folder is, not the window's.
    #[test]
    fn a_folder_is_absolute_by_the_rules_of_the_cores_computer() {
        let mac = Some("/Users/ulf/Downloads");
        assert!(absolute("/Volumes/Funk", mac));
        assert!(!absolute(r"C:\Funk", mac) && !absolute("Funk", mac));
        let win = Some(r"C:\Users\ulf\Downloads");
        assert!(absolute(r"D:\Funk", win) && absolute("D:/Funk", win));
        assert!(absolute(r"\\nas\funk", win));
        assert!(!absolute("/Volumes/Funk", win) && !absolute("D:Funk", win));
        // not known: either
        assert!(absolute("/srv/paxon", None) && absolute(r"D:\Funk", None));
        assert!(!absolute("Funk", None) && !absolute("", None));
    }
}
