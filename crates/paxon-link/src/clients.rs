//! The keys of the clients a core lets in (`<stem>-clients.toml` next to the settings, readable
//! by the user only): one per client with its name, made by `paxon-core --add-client NAME`,
//! taken back one by one (a lost laptop).

use portable::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clients {
    #[serde(default, rename = "client")]
    pub clients: Vec<Client>,
}

/// The keys the server lets in, looked up for each connection (so that a key taken back
/// counts at once).
pub type Keys = Arc<dyn Fn(&str) -> Option<Key> + Send + Sync>;

/// The name of the local key in the lock file; no client may have it.
pub const LOCAL: &str = proto::brake::STOP_KEY;

/// Whether two key names are the same: the case does not count (a client may type
/// `Laptop` for the key `laptop`).
pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The settings file whose clients' file `path` is, if it is there: `--config` with
/// `paxon-clients.toml` would write the keys into `paxon-clients-clients.toml`, which no core
/// reads.
pub fn settings_beside(path: &Path) -> Option<PathBuf> {
    let stem = path.file_name()?.to_str()?.strip_suffix("-clients.toml")?;
    let settings = path.with_file_name(format!("{stem}.toml"));
    settings.is_file().then_some(settings)
}

/// Whether a client's key can have the name `name`.
pub fn is_name(name: &str) -> bool {
    !name.is_empty() && !same_name(name, LOCAL) && name.len() <= proto::stream::MAX_KEY_NAME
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
    change(path, |clients| {
        if let Some(c) = clients.clients.iter_mut().find(|c| same_name(&c.name, name)) {
            c.last = now();
        }
        Ok(())
    })
}

/// Changes the clients of the file `path` with `f` and writes them if they are others then; an
/// error of the file names it. The core and `paxon-core --remove-client` do so one after the
/// other: each would write back what the other has changed, and a key taken back would count
/// again.
pub fn change<T>(path: &Path, f: impl FnOnce(&mut Clients) -> io::Result<T>) -> io::Result<T> {
    let named = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", path.display()));
    // (where the system gives none, it goes without)
    let _lock = lock(path).ok();
    let before = Clients::load(path).map_err(named)?;
    let mut clients = before.clone();
    let done = f(&mut clients)?;
    if clients != before {
        clients.save(path).map_err(named)?;
    }
    Ok(done)
}

/// The lock on the clients of the file `path` while they are changed: a file of its own beside
/// it, as every change puts a new file in its place.
fn lock(path: &Path) -> io::Result<File> {
    let lock = path.with_extension("lock");
    let mut new = File::options();
    new.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut new, 0o600);
    let file = match new.open(&lock) {
        Ok(f) => {
            config::store::keep_owner(&f, path)?;
            f
        }
        // (only a file just made is handed over: in a service's folder its account could have
        // put a link there, and root would hand it the file that points to)
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            File::options().write(true).open(&lock)?
        }
        Err(e) => return Err(e),
    };
    file.lock()?;
    Ok(file)
}

/// What a client asked of the keys ([`Command::ListClients`], [`Command::AddClient`],
/// [`Command::RemoveClient`]) done on the file `path`: the [`Event::Clients`] answering it.
/// Every client may: one with a key controls the station anyway.
pub fn manage(path: &Path, command: &Command) -> Option<Event> {
    let (request, wanted) = match command {
        Command::ListClients { request } => (*request, None),
        Command::AddClient { request, name } => (*request, Some((true, name.trim()))),
        Command::RemoveClient { request, name } => (*request, Some((false, name.as_str()))),
        _ => return None,
    };
    let done = match wanted {
        Some((true, name)) => change(path, |c| c.add(name, today())).map(|k| Some(k.to_text())),
        Some((false, name)) => change(path, |c| c.take_back(name)).map(|()| None),
        None => Ok(None),
    };
    let (key, mut error) = match done {
        Ok(key) => (key, String::new()),
        Err(e) => (None, e.to_string()),
    };
    let clients = Clients::load(path).unwrap_or_else(|e| {
        if error.is_empty() {
            error = format!("{}: {e}", path.display());
        }
        Clients::default()
    });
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
        match portable::fs::read_to_string(path) {
            // (only the message: the whole error quotes the line, which may be a key)
            Ok(text) => {
                toml::from_str(&text).map_err(|e: toml::de::Error| io::Error::other(e.message()))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Clients::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        paxon_base::private::write_private(path, text.as_bytes())
    }

    /// The key of `name`.
    pub fn key(&self, name: &str) -> Option<Key> {
        let c = self.clients.iter().find(|c| same_name(&c.name, name))?;
        Key::from_text(&c.key)
    }

    /// A new key for `name`, replacing one it had.
    pub fn add(&mut self, name: &str, created: String) -> io::Result<Key> {
        if !is_name(name) {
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

    /// [`Clients::remove`], an error if there was none.
    pub fn take_back(&mut self, name: &str) -> io::Result<()> {
        let there = self.remove(name);
        there.then_some(()).ok_or_else(|| io::Error::other(format!("no client \"{name}\"")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxon_base::paths::clients_path;

    #[test]
    fn the_file_of_the_clients_is_not_taken_for_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let clients = clients_path(&settings);
        // without settings beside it, it may be a settings file of that name
        assert_eq!(settings_beside(&clients), None);
        portable::fs::write(&settings, "version = 1\n").unwrap();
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

    /// The core notes who connects while keys are made and taken back (`paxon-core
    /// --remove-client`): neither writes back what the other has changed.
    #[test]
    fn changes_at_once_are_all_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = clients_path(&dir.path().join("paxon.toml"));
        let request = paxcore::RequestId(1);
        let ask = |command: Command| match manage(&path, &command) {
            Some(Event::Clients { error, .. }) => assert_eq!(error, "", "{command:?}"),
            e => panic!("{e:?}"),
        };
        ask(Command::AddClient { request, name: "phone".into() });
        std::thread::scope(|s| {
            s.spawn(|| (0..200).for_each(|_| seen(&path, "phone").unwrap()));
            for n in 0..100 {
                let name = format!("laptop {n}");
                ask(Command::AddClient { request, name: name.clone() });
                ask(Command::RemoveClient { request, name: name.clone() });
                assert_eq!(Clients::load(&path).unwrap().key(&name), None);
            }
        });
        let c = Clients::load(&path).unwrap();
        assert_eq!(c.clients.len(), 1, "{c:?}");
        assert!(!c.clients[0].last.is_empty());
    }
}
