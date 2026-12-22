//! The keys of the clients a core lets in (`<stem>-clients.toml` next to the settings, readable
//! by the user only): one per client with its name, made by `paxon-core --add-client NAME`,
//! taken back one by one (a lost laptop).

use std::io;
use std::path::{Path, PathBuf};

use paxcore::{Command, Event, RemoteClient};
use proto::Key;
use serde::{Deserialize, Serialize};

/// One client's key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    pub name: String,
    /// [`Key::to_text`].
    pub key: String,
    /// When it was made (`YYYY-MM-DD`).
    #[serde(default)]
    pub created: String,
    /// When it last connected (RFC 3339, UTC); empty: never.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last: String,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clients {
    #[serde(default, rename = "client")]
    pub clients: Vec<Client>,
}

/// The name of the local key in the lock file; no client may have it.
pub const LOCAL: &str = proto::brake::STOP_KEY;

/// Whether two key names are the same: the case does not count (a client may type
/// `Laptop` for the key `laptop`).
pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The file of the clients for the settings file `settings`.
pub fn clients_path(settings: &Path) -> PathBuf {
    sibling(settings, "clients.toml")
}

/// The settings file whose clients' file `path` is, if it is there: `--config` with
/// `paxon-clients.toml` would write the keys into `paxon-clients-clients.toml`, which no core
/// reads.
pub fn settings_beside(path: &Path) -> Option<PathBuf> {
    let stem = path.file_name()?.to_str()?.strip_suffix("-clients.toml")?;
    let settings = path.with_file_name(format!("{stem}.toml"));
    settings.is_file().then_some(settings)
}

/// `<stem>-<suffix>` next to `settings`.
pub(crate) fn sibling(settings: &Path, suffix: &str) -> PathBuf {
    let stem = settings.file_stem().and_then(|s| s.to_str()).unwrap_or("paxon");
    settings.with_file_name(format!("{stem}-{suffix}"))
}

/// A new key: 25 random characters a–z0–9 ([`Key::generate`]).
pub fn new_key() -> io::Result<Key> {
    Key::generate().map_err(|e| io::Error::other(e.to_string()))
}

/// Today as a key's date of making (`YYYY-MM-DD`, UTC).
pub fn today() -> String {
    jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC).date().to_string()
}

/// Now as the time a client last connected (RFC 3339, UTC, in seconds).
pub fn now() -> String {
    jiff::Timestamp::from_second(jiff::Timestamp::now().as_second())
        .map(|t| t.to_string())
        .unwrap_or_default()
}

/// Notes in the file `path` that the client `name` has connected now; nothing for a name the
/// file does not have (the local key, a key taken back meanwhile).
pub fn seen(path: &Path, name: &str) -> io::Result<()> {
    let mut clients = Clients::load(path)?;
    let Some(c) = clients.clients.iter_mut().find(|c| same_name(&c.name, name)) else {
        return Ok(());
    };
    c.last = now();
    clients.save(path)
}

/// What a client asked of the keys ([`Command::ListClients`], [`Command::AddClient`],
/// [`Command::RemoveClient`]) done on the file `path`: the [`Event::Clients`] answering it.
/// Only the window on the core's own computer (the local key) manages the keys.
pub fn manage(path: &Path, asker: &str, command: &Command) -> Option<Event> {
    let (request, change) = match command {
        Command::ListClients { request } => (*request, None),
        Command::AddClient { request, name } => (*request, Some((true, name.trim()))),
        Command::RemoveClient { request, name } => (*request, Some((false, name.as_str()))),
        _ => return None,
    };
    let mut key = None;
    let mut error = String::new();
    let mut clients = Clients::load(path).unwrap_or_else(|e| {
        error = format!("{}: {e}", path.display());
        Clients::default()
    });
    match change {
        _ if !error.is_empty() => {}
        Some(_) if asker != LOCAL => error = "only on the core's own computer".into(),
        Some((true, name)) => match clients.add(name, today()) {
            Ok(k) => key = Some(k.to_text()),
            Err(e) => error = e.to_string(),
        },
        Some((false, name)) if !clients.remove(name) => error = format!("no client \"{name}\""),
        Some((false, _)) | None => {}
    }
    if change.is_some()
        && error.is_empty()
        && let Err(e) = clients.save(path)
    {
        error = format!("{}: {e}", path.display());
        key = None;
    }
    let clients = clients
        .clients
        .iter()
        .map(|c| RemoteClient {
            name: c.name.clone(),
            created: c.created.clone(),
            last: c.last.clone(),
            connected: false,
        })
        .collect();
    Some(Event::Clients { request, clients, key, error, relay: None, reach: None })
}

impl Clients {
    /// The file read; none there: no clients.
    pub fn load(path: &Path) -> io::Result<Clients> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| io::Error::other(e.to_string())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Clients::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        crate::lock::write_private(path, text.as_bytes())
    }

    /// The key of `name`.
    pub fn key(&self, name: &str) -> Option<Key> {
        let c = self.clients.iter().find(|c| same_name(&c.name, name))?;
        Key::from_text(&c.key)
    }

    /// A new key for `name`, replacing one it had.
    pub fn add(&mut self, name: &str, created: String) -> io::Result<Key> {
        if name.is_empty() || same_name(name, LOCAL) || name.len() > proto::stream::MAX_KEY_NAME {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("name \"{name}\"")));
        }
        let key = new_key()?;
        self.clients.retain(|c| !same_name(&c.name, name));
        self.clients.push(Client {
            name: name.into(),
            key: key.to_text(),
            created,
            last: String::new(),
        });
        Ok(key)
    }

    /// Takes the key of `name` back; false if there was none.
    pub fn remove(&mut self, name: &str) -> bool {
        let n = self.clients.len();
        self.clients.retain(|c| !same_name(&c.name, name));
        self.clients.len() != n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_the_clients_is_not_taken_for_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let clients = clients_path(&settings);
        // without settings beside it, it may be a settings file of that name
        assert_eq!(settings_beside(&clients), None);
        std::fs::write(&settings, "version = 1\n").unwrap();
        assert_eq!(settings_beside(&clients), Some(settings.clone()));
        assert_eq!(settings_beside(&settings), None);
    }

    #[test]
    fn keys_are_added_kept_and_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = clients_path(&dir.path().join("paxon.toml"));
        assert!(path.ends_with("paxon-clients.toml"));
        let mut c = Clients::load(&path).unwrap();
        assert!(c.clients.is_empty());
        let laptop = c.add("laptop", "2026-12-18".into()).unwrap();
        let phone = c.add("phone", String::new()).unwrap();
        assert_ne!(laptop, phone);
        assert!(c.add(LOCAL, String::new()).is_err());
        assert!(c.add("Local", String::new()).is_err());
        c.save(&path).unwrap();
        let mut c = Clients::load(&path).unwrap();
        assert_eq!(c.key("laptop"), Some(laptop.clone()));
        // the name in any case
        assert_eq!(c.key("Laptop"), Some(laptop.clone()));
        assert_eq!(c.key("LAPTOP"), Some(laptop.clone()));
        assert!(c.remove("Phone"));
        assert!(!c.remove("phone"));
        assert_eq!(c.key("phone"), None);
        assert_eq!(c.clients[0].created, "2026-12-18");
        // its last connection noted, kept
        assert!(c.clients[0].last.is_empty());
        c.save(&path).unwrap();
        seen(&path, "LapTop").unwrap();
        seen(&path, LOCAL).unwrap();
        let c = Clients::load(&path).unwrap();
        assert!(c.clients[0].last.ends_with('Z') && c.clients[0].last.len() == 20, "{:?}", c);
        assert_eq!(c.key("laptop"), Some(laptop));
    }
}
