//! The file with what visitors have set in the convers of the node (`<stem>-convers.toml`): their
//! personal texts, the width and the characters of their terminals.

use std::io;
use std::path::Path;
use std::thread::JoinHandle;

use paxcore::ConversProfile;
use paxon_base::log;

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Contents {
    #[serde(default, rename = "station")]
    stations: Vec<ConversProfile>,
}

/// Writes the file on a thread of its own, so that a slow disk does not hold up the core.
#[derive(Default)]
pub(super) struct File(Option<JoinHandle<()>>);

impl File {
    pub(super) fn write(&mut self, path: &Path, stations: Vec<ConversProfile>) {
        // (one after the other; what is written comes seldom)
        self.finish();
        let path = path.to_path_buf();
        let work = move || {
            let text = toml::to_string(&Contents { stations }).map_err(io::Error::other);
            let done = text.and_then(|t| paxon_base::private::write_private(&path, t.as_bytes()));
            if let Err(e) = done {
                log::error(format_args!(
                    "{}: {e}; what visitors have set in the convers is not kept",
                    path.display()
                ));
            }
        };
        match std::thread::Builder::new().name("paxon-convers".into()).spawn(work) {
            Ok(t) => self.0 = Some(t),
            Err(e) => log::error(format_args!("the convers is not kept: {e}")),
        }
    }

    /// Waits until everything is written.
    pub(super) fn finish(&mut self) {
        if let Some(t) = self.0.take() {
            let _ = t.join();
        }
    }
}

/// What the file has. One that cannot be read is kept beside the new one.
pub(super) fn read(path: &Path) -> Vec<ConversProfile> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => Err(e.to_string()),
    };
    match text.and_then(|t| toml::from_str::<Contents>(&t).map_err(|e| e.message().to_string())) {
        Ok(c) => c.stations,
        Err(e) => {
            let bad = path.with_extension("toml.bad");
            let kept = std::fs::rename(path, &bad);
            let kept =
                kept.map_or_else(|e| e.to_string(), |()| format!("kept as {}", bad.display()));
            log::error(format_args!("{}: {e}; {kept}", path.display()));
            Vec::new()
        }
    }
}
