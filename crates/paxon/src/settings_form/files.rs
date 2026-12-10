//! The files page: the folders for received and remote files, which stations may start a
//! reception.

use super::bind::Bind;
use super::{Page, Reply, set_text, text};
use crate::forms::files::id as files;
use config::{AutoReceive, Config};
use widgets::Control;

/// The choices of automatic reception, in the order of the box.
const AUTO_RECEIVE: [AutoReceive; 3] =
    [AutoReceive::Always, AutoReceive::NotBoxOrDigi, AutoReceive::Never];

static BINDS: [Bind; 1] = [Bind::Choice {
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
}];

/// The folders of the page with the edit of each.
fn folders(c: &mut Config) -> [(&'static str, &mut String); 2] {
    [(files::RECEIVE_FOLDER, &mut c.files.receive), (files::REMOTE_FOLDER, &mut c.files.remote)]
}

/// A folder as shown: without a separator at the end.
fn shown(path: &std::path::Path) -> String {
    path.to_string_lossy().trim_end_matches(['\\', '/']).to_string()
}

#[derive(Clone, Debug, Default)]
pub(super) struct FilesPage;

impl Page for FilesPage {
    fn key(&self) -> &'static str {
        files::RECEIVE_FOLDER
    }

    fn binds(&self) -> &'static [Bind] {
        &BINDS
    }

    /// The folders in effect, the defaults included.
    fn fill(&mut self, form: &mut Control, c: &Config) {
        let folders = crate::ext::Folders::new(&c.files, None);
        set_text(form, files::RECEIVE_FOLDER, &shown(&folders.reception));
        set_text(form, files::REMOTE_FOLDER, &shown(&folders.remote));
    }

    /// Only an absolute folder or none (the default); else the old one stays and the field
    /// shows it again. The defaults are shown; unchanged they stay "the default" ("").
    fn apply(&mut self, form: &mut Control, c: &mut Config) {
        let mut kept = Vec::new();
        let defaults = crate::ext::Folders::new(&config::Files::default(), None);
        let defaults = [defaults.reception, defaults.remote];
        for ((name, folder), default) in folders(c).into_iter().zip(defaults) {
            let Some(t) = text(form, name) else { continue };
            let t = t.trim();
            if t.trim_end_matches(['\\', '/']) == shown(&default) {
                *folder = String::new();
            } else if t.is_empty() || std::path::Path::new(t).is_absolute() {
                *folder = t.to_string();
            } else {
                let old = if folder.is_empty() { shown(&default) } else { folder.clone() };
                kept.push((name, old));
            }
        }
        for (name, old) in kept {
            set_text(form, name, old.trim_end_matches(['\\', '/']));
        }
    }

    fn click(&mut self, _form: &mut Control, id: &str) -> Option<Reply> {
        let (edit, title) = match id {
            files::RECEIVE_BROWSE => {
                (files::RECEIVE_FOLDER, i18n::files::FOLDER_FOR_DOWNLOADED_FILES)
            }
            files::REMOTE_BROWSE => (files::REMOTE_FOLDER, i18n::files::FOLDER_FOR_REMOTE_FILES),
            _ => return None,
        };
        Some(Reply::PickFolder { edit, title: i18n::tr!(title).to_string() })
    }
}
