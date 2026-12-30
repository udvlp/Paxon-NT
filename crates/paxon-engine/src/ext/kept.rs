//! The files with what the core has learnt or been told on the air and keeps between two runs:
//! what visitors have set in the convers of the node (`<stem>-convers.toml`: their personal
//! texts, the width and the characters of their terminals), and which stations take no SABME
//! (`<stem>-ax25.toml`).

use std::io;
use std::path::Path;
use std::thread::JoinHandle;

use paxcore::{ConversProfile, OldStation};
use paxon_base::log;
use serde::Serialize;
use serde::de::DeserializeOwned;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Convers {
    #[serde(default, rename = "station")]
    pub stations: Vec<ConversProfile>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct OldStations {
    #[serde(default, rename = "without-sabme")]
    pub stations: Vec<OldStation>,
}

/// Writes a file on a thread of its own, so that a slow disk does not hold up the core.
#[derive(Default)]
pub(super) struct File(Option<JoinHandle<()>>);

impl File {
    /// `what` it has, for the log.
    pub(super) fn write<T>(&mut self, path: &Path, contents: T, what: &'static str)
    where
        T: Serialize + Send + 'static,
    {
        // (one after the other; what is written comes seldom)
        self.finish();
        let path = path.to_path_buf();
        let work = move || {
            let text = toml::to_string(&contents).map_err(io::Error::other);
            let done = text.and_then(|t| paxon_base::private::write_private(&path, t.as_bytes()));
            if let Err(e) = done {
                log::error(format_args!("{}: {e}; {what} is not kept", path.display()));
            }
        };
        match std::thread::Builder::new().name("paxon-kept".into()).spawn(work) {
            Ok(t) => self.0 = Some(t),
            Err(e) => log::error(format_args!("{what} is not kept: {e}")),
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
pub(super) fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    let text = match portable::fs::read_to_string(path) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return T::default(),
        Err(e) => Err(e.to_string()),
    };
    match text.and_then(|t| toml::from_str(&t).map_err(|e| e.message().to_string())) {
        Ok(c) => c,
        Err(e) => {
            let bad = path.with_extension("toml.bad");
            let kept = portable::fs::rename(path, &bad);
            let kept =
                kept.map_or_else(|e| e.to_string(), |()| format!("kept as {}", bad.display()));
            log::error(format_args!("{}: {e}; {kept}", path.display()));
            T::default()
        }
    }
}
