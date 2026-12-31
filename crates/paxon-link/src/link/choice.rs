//! Which core a window runs on ([`CoreChoice`]) and those it offers ([`Favorites`]).

use std::io;
#[cfg(not(target_family = "wasm"))]
use std::net::Shutdown;
use std::path::{Path, PathBuf};
#[cfg(not(target_family = "wasm"))]
use std::time::Duration;

use paxcore::Waker;
use paxon_base::paths::sibling;
use paxon_relay::protocol::CoreId;
use proto::Key;
#[cfg(not(target_family = "wasm"))]
use proto::stream;

#[cfg(not(target_family = "wasm"))]
use super::remote::{CONNECT, open, short_url};
use super::remote::{ConnectError, RemoteLink, Target};
#[cfg(not(target_family = "wasm"))]
use crate::lock::CoreInfo;
#[cfg(not(target_family = "wasm"))]
use crate::relay::client;
use crate::transport;
#[cfg(not(target_family = "wasm"))]
use crate::transport::Transport;

/// Why an update request got no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateRequestError {
    /// The core closed: it is older than update requests (before 4.0.4035).
    TooOld,
    /// Not reached, a key it does not take, or another failure.
    Failed(String),
}

impl std::fmt::Display for UpdateRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateRequestError::TooOld => {
                f.write_str("the core is too old to be updated from here")
            }
            UpdateRequestError::Failed(e) => f.write_str(e),
        }
    }
}

#[cfg(not(target_family = "wasm"))]
/// How long the answer to an update request is waited for.
const ANSWER: Duration = Duration::from_secs(30);

#[cfg(not(target_family = "wasm"))]
/// Asks the core at the other end of `t`, shown as `at`, to install `version`.
fn ask_update(
    t: Transport,
    at: &str,
    key: (&str, &Key),
    version: &str,
) -> Result<(proto::upgrade::Answer, String), UpdateRequestError> {
    let asked = stream::request_update(t.reader, t.writer, key, version);
    t.closer.shutdown(Shutdown::Both);
    asked.map_err(|e| match e {
        proto::Error::NoUpdate => UpdateRequestError::TooOld,
        e => UpdateRequestError::Failed(format!("{at}: {e}")),
    })
}

#[cfg(not(target_family = "wasm"))]
/// Asks the core of this computer `info` to install `version`, with the key of its lock file
/// (`paxon-core --self-update`). Its answer and reason.
pub fn request_local_update(
    info: &CoreInfo,
    version: &str,
) -> Result<(proto::upgrade::Answer, String), UpdateRequestError> {
    let at = info.address.to_string();
    let t = transport::dial(&at, CONNECT, ANSWER, ANSWER).map_err(UpdateRequestError::Failed)?;
    ask_update(t, &at, (crate::clients::LOCAL, &info.key), version)
}

/// Which core the window of a settings file runs on (`<stem>-remote.toml` next to the
/// settings, readable by the user only, set in the core switcher): the core of this
/// computer, or one on another computer with the key it gave this client
/// (`paxon-core --add-client NAME`). The other computer's data is kept while the local core
/// is chosen.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CoreChoice {
    /// The core on another computer.
    #[serde(default)]
    pub remote: bool,
    /// `computer:port`, or a WebSocket address (`ws://...`, `wss://...`).
    #[serde(default)]
    pub address: String,
    /// The name of the key.
    #[serde(default)]
    pub name: String,
    /// [`Key::to_text`].
    #[serde(default)]
    pub key: String,
    /// The relay the core is reached through when not at `address` (empty: none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    /// The core's ID at the relay.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core: String,
}

impl CoreChoice {
    /// The file of the choice for the settings file `settings`.
    pub fn path(settings: &Path) -> PathBuf {
        sibling(settings, "remote.toml")
    }

    /// The choice for `settings`; none made (or unreadable): the local core.
    pub fn load(settings: &Path) -> CoreChoice {
        portable::fs::read_to_string(CoreChoice::path(settings))
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, settings: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        paxon_base::private::write_private(&CoreChoice::path(settings), text.as_bytes())
    }

    /// The core on the other computer as the window keeps what is its own of it (the input
    /// lines, the lists of the connect dialog): its ID at the relay if it has one, else its address; the same core whether it is
    /// reached at its address or through the relay.
    pub fn place(&self) -> String {
        match self.relay() {
            Some((_, core)) => core.to_string(),
            None => transport::shown(&self.address),
        }
    }

    /// The key, if its text is one.
    pub fn key(&self) -> Option<Key> {
        Key::from_text(&self.key)
    }

    /// The relay and the core's ID there, if both read.
    pub fn relay(&self) -> Option<(String, CoreId)> {
        let url = self.relay.trim();
        if url.is_empty() {
            return None;
        }
        Some((url.to_string(), self.core.trim().parse().ok()?))
    }

    /// The choice an access line gives (the core on another computer).
    pub fn from_access(a: &crate::access::Access) -> CoreChoice {
        let (relay, core) =
            a.relay.as_ref().map(|(r, c)| (r.clone(), c.to_string())).unwrap_or_default();
        CoreChoice {
            remote: true,
            address: a.address.clone().unwrap_or_default(),
            name: a.name.clone(),
            key: Key::from_text(&a.key).map(|k| k.to_text()).unwrap_or_default(),
            relay,
            core,
        }
    }

    #[cfg(not(target_family = "wasm"))]
    /// Asks the core on the other computer to install `version` (an update request): at its
    /// address, else through its relay. Its answer and reason.
    pub fn request_update(
        &self,
        version: &str,
    ) -> Result<(proto::upgrade::Answer, String), UpdateRequestError> {
        use UpdateRequestError::{Failed, TooOld};
        let key = self.key().ok_or_else(|| Failed(format!("{}: no key", self.address)))?;
        let ask = |t: Transport, at: &str| ask_update(t, at, (&self.name, &key), version);
        let address = self.address.trim();
        let direct = if address.is_empty() {
            None
        } else {
            let shown = transport::shown(address);
            Some(
                transport::dial(address, CONNECT, ANSWER, ANSWER)
                    .map_err(Failed)
                    .and_then(|t| ask(t, &shown)),
            )
        };
        match (direct, self.relay()) {
            (Some(Ok(done)), _) => Ok(done),
            (Some(Err(TooOld)), _) => Err(TooOld),
            (direct, Some((url, core))) => {
                let through = format!("relay {}", short_url(&url));
                let session = client::client(&url, &core, &key, ANSWER)
                    .map_err(|e| Failed(format!("{through}: {e}")))?;
                ask(session, &through).map_err(|e| match (direct, e) {
                    (Some(Err(Failed(d))), Failed(e)) => Failed(format!("{d}; {e}")),
                    (_, e) => e,
                })
            }
            (Some(Err(e)), None) => Err(e),
            (None, None) => Err(Failed("no address".into())),
        }
    }

    #[cfg(not(target_family = "wasm"))]
    /// Connects to the core on the other computer: at its address, else through its relay.
    pub fn connect(&self, wake: Waker) -> Result<RemoteLink, ConnectError> {
        RemoteLink::start(self.target()?, wake)
    }

    #[cfg(not(target_family = "wasm"))]
    /// Connects to it as a core that borrows a port of it ([`paxcore::knows::BORROWER`]); the
    /// link ends when the connection breaks.
    pub fn connect_borrower(&self, wake: Waker) -> Result<RemoteLink, ConnectError> {
        RemoteLink::start(Target::Borrower(Box::new(self.target()?)), wake)
    }

    #[cfg(not(target_family = "wasm"))]
    /// Connects to it for a script or an AI agent that calls itself `name`
    /// ([`RemoteLink::connect_api`]).
    pub fn connect_api(&self, name: String, wake: Waker) -> Result<RemoteLink, ConnectError> {
        RemoteLink::start(Target::Api { there: Box::new(self.target()?), name }, wake)
    }

    #[cfg(not(target_family = "wasm"))]
    /// Tries the core on the other computer as [`CoreChoice::connect`] reaches it and leaves
    /// again at once: what it told of itself, or why it could not be reached.
    pub fn try_core(&self) -> Result<Tried, ConnectError> {
        let (_, conn, _) = open(&self.target()?)?;
        conn.closer.shutdown(Shutdown::Both);
        Ok(Tried { computer: conn.computer, program: conn.program })
    }

    /// Connects to the core on the other computer, as a page does: `done` is told.
    #[cfg(target_family = "wasm")]
    pub fn begin(
        &self,
        wake: Waker,
        done: impl FnOnce(Result<RemoteLink, ConnectError>) + 'static,
    ) {
        match self.target() {
            Ok(target) => RemoteLink::begin(target, wake, done),
            Err(e) => done(Err(e)),
        }
    }

    /// Tries the core on the other computer and leaves again at once: `done` is told what it
    /// said of itself, or why it could not be reached.
    #[cfg(target_family = "wasm")]
    pub fn begin_try(&self, done: impl FnOnce(Result<Tried, ConnectError>) + 'static) {
        match self.target() {
            Ok(target) => RemoteLink::begin_try(&target, |r| {
                done(r.map(|(computer, program)| Tried { computer, program }));
            }),
            Err(e) => done(Err(e)),
        }
    }

    fn target(&self) -> Result<Target, ConnectError> {
        let key = self.key().ok_or_else(|| format!("{}: no key", self.address))?;
        Ok(Target::Remote {
            address: self.address.trim().to_string(),
            relay: self.relay(),
            name: self.name.clone(),
            key,
        })
    }
}

/// What a core on another computer told of itself when it was tried
/// ([`CoreChoice::try_core`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tried {
    /// The name of its computer.
    pub computer: String,
    /// Its program version.
    pub program: String,
}

/// A core on another computer in the window's list of favourites (the core switcher of its
/// title bar): its short name and how it is reached, as in [`CoreChoice`].
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Favorite {
    /// The short name the user gave it.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub address: String,
    /// The name of the key.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relay: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub core: String,
}

impl Favorite {
    /// The favourite of the core `choice` names, with the short name `label`.
    pub fn of(choice: &CoreChoice, label: &str) -> Favorite {
        Favorite {
            label: label.trim().to_string(),
            address: choice.address.clone(),
            name: choice.name.clone(),
            key: choice.key.clone(),
            relay: choice.relay.clone(),
            core: choice.core.clone(),
        }
    }

    /// The choice of this core.
    pub fn choice(&self) -> CoreChoice {
        CoreChoice {
            remote: true,
            address: self.address.clone(),
            name: self.name.clone(),
            key: self.key.clone(),
            relay: self.relay.clone(),
            core: self.core.clone(),
        }
    }

    /// Whether `choice` names this core, reached the same way with the same key.
    pub fn is(&self, choice: &CoreChoice) -> bool {
        let same = |a: &str, b: &str| a.trim() == b.trim();
        choice.remote
            && same(&self.address, &choice.address)
            && same(&self.name, &choice.name)
            && same(&self.key, &choice.key)
            && same(&self.relay, &choice.relay)
            && same(&self.core, &choice.core)
    }
}

/// A short name for the core `choice` names, until the user gives it one: the computer the
/// core told (`told`), else the host of its address, else the start of its ID at the relay;
/// a host name in lower case.
pub fn default_label(choice: &CoreChoice, told: &str) -> String {
    if !told.trim().is_empty() {
        return told.trim().to_lowercase();
    }
    // `pi`, `pi:7040`, `[::1]:7040`, `ws://pi:7040/x`, `wss://pi.example.org/paxon`; a bare
    // IPv6 address (more than one colon) has no port
    let a = choice.address.trim();
    let a = a.split_once("://").map_or(a, |(_, rest)| rest);
    let a = a.split('/').next().unwrap_or_default();
    let host = match a.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None if a.matches(':').count() == 1 => a.split(':').next().unwrap_or_default(),
        None => a,
    };
    if !host.is_empty() {
        return host.to_lowercase();
    }
    choice.core.trim().chars().take(8).collect()
}

/// The window's favourites (`<stem>-cores.toml` next to the settings, readable by the user
/// only: it holds keys): the cores on other computers it offers in the order the user keeps
/// them. The core of this computer is not among them: it is always offered first.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Favorites {
    #[serde(default)]
    pub cores: Vec<Favorite>,
}

impl Favorites {
    /// The file of the favourites for the settings file `settings`.
    pub fn path(settings: &Path) -> PathBuf {
        sibling(settings, "cores.toml")
    }

    /// The favourites for `settings`. Before there were any (an older version): the core on
    /// another computer chosen in the core switcher, if one was.
    pub fn load(settings: &Path) -> Favorites {
        match portable::fs::read_to_string(Favorites::path(settings)) {
            Ok(t) => toml::from_str(&t).unwrap_or_default(),
            Err(_) => {
                let c = CoreChoice::load(settings);
                let known = !c.key.trim().is_empty()
                    && (!c.address.trim().is_empty() || !c.relay.trim().is_empty());
                let cores =
                    if known { vec![Favorite::of(&c, &default_label(&c, ""))] } else { Vec::new() };
                Favorites { cores }
            }
        }
    }

    pub fn save(&self, settings: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(|e| io::Error::other(e.to_string()))?;
        paxon_base::private::write_private(&Favorites::path(settings), text.as_bytes())
    }

    /// The favourite `choice` names.
    pub fn position(&self, choice: &CoreChoice) -> Option<usize> {
        self.cores.iter().position(|f| f.is(choice))
    }

    /// The short name of the core `choice` names: its favourite's, else [`default_label`].
    pub fn label_of(&self, choice: &CoreChoice) -> String {
        match self.position(choice) {
            Some(i) => self.cores[i].label.clone(),
            None => default_label(choice, ""),
        }
    }

    /// Adds `favorite`, or puts it in the place of the one reached the same way (a new key
    /// for a core that refused the old one); its index.
    pub fn put(&mut self, favorite: Favorite) -> usize {
        let same = |a: &str, b: &str| a.trim() == b.trim();
        let place = self.cores.iter().position(|f| {
            same(&f.address, &favorite.address)
                && same(&f.relay, &favorite.relay)
                && same(&f.core, &favorite.core)
        });
        match place {
            Some(i) => {
                self.cores[i] = favorite;
                i
            }
            None => {
                self.cores.push(favorite);
                self.cores.len() - 1
            }
        }
    }
}
