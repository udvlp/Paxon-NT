//! What the hooks of the core and the program share ([`Shared`]): the station database, the
//! settings of the extensions with the folders of the program, the established connections; and
//! the texts and sounds the settings and the station database name.

use portable::time::{Duration, Instant};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use paxcore::{ChannelNo, ConnStatus, ExtensionSettings, StationType};
use services::remote::{ConnectionLine, RemoteCommandSettings};
use services::sounds::{SoundEvent, SoundSetting, SoundSettingsSource};
use stationdb::{Repository, StationDatabase};

use paxon_base::paths::RECEIVED;

mod sounds;
mod texts;

pub use sounds::SoundSource;
pub use texts::{
    default_text, expand_variables, global_text, settings_text, station_language, station_text,
    wire_text,
};

/// The folders of the program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folders {
    /// Received files.
    pub reception: PathBuf,
    /// Root of the files the remote commands may read.
    pub remote: PathBuf,
    /// Files of transfers not yet complete (`Incomplete Files`).
    pub incomplete: PathBuf,
    /// The default sounds (`Sound\Default`).
    pub sounds: PathBuf,
    /// The key ring (GnuPG home) of the public keys collected from other stations
    /// (`Station Keys`; TR-7: not the user's own key ring).
    pub station_keys: PathBuf,
    /// The folder of the settings file the others were made for.
    pub data: Option<PathBuf>,
}

/// The folders that empty ones in the settings in the folder `data` mean on this computer,
/// without a separator at the end.
pub fn default_folders(data: Option<&Path>) -> paxcore::DefaultFolders {
    let f = Folders::new(&config::Files::default(), data);
    let text = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
    paxcore::DefaultFolders { receive: text(&f.reception), remote: text(&f.remote) }
}

/// Whether `a` and `b` are the same folder.
fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

impl Folders {
    /// The folders of the settings; `data` is the folder of the settings file. Empty settings
    /// mean the defaults: the user's downloads for received files, "Paxon" below the user's
    /// documents for the remote commands; without those, folders in `data`.
    pub fn new(files: &config::Files, data: Option<&Path>) -> Folders {
        Folders::of_user(files, data, dirs::download_dir(), dirs::document_dir())
    }

    /// [`Folders::new`] for a user with these folders.
    ///
    /// Neither is ever `data` itself: another station names the files it sends, and one named
    /// like the file of the clients' keys, where there is none yet, would let its sender into
    /// the core; the remote commands would hand those keys out.
    fn of_user(
        files: &config::Files,
        data: Option<&Path>,
        downloads: Option<PathBuf>,
        documents: Option<PathBuf>,
    ) -> Folders {
        let beside = data.unwrap_or(Path::new(""));
        let downloads =
            downloads.or_else(|| documents.clone()).unwrap_or_else(|| beside.join(RECEIVED));
        let documents = documents.unwrap_or_else(|| beside.to_path_buf());
        let or = |s: &str, d: PathBuf, instead: &str| {
            let folder = if s.trim().is_empty() { d } else { PathBuf::from(s.trim()) };
            match data {
                Some(data) if same_folder(&folder, data) => data.join(instead),
                _ => folder,
            }
        };
        let given = data.map(Path::to_path_buf);
        let data = given.clone().unwrap_or_else(portable::temp_dir);
        Folders {
            reception: or(&files.receive, downloads, RECEIVED),
            remote: or(&files.remote, documents.join("Paxon"), "Paxon"),
            incomplete: data.join("Incomplete Files"),
            sounds: data.join("Sound").join("Default"),
            station_keys: data.join("Station Keys"),
            data: given,
        }
    }

    /// The folders of other settings, with the same folder of the settings file.
    pub fn with_files(&self, files: &config::Files) -> Folders {
        Folders::new(files, self.data.as_deref())
    }
}

/// The settings the hooks use, taken from the program's settings.
#[derive(Clone, Debug)]
pub struct ExtSettings {
    pub texts: config::Texts,
    pub remote: RemoteCommandSettings,
    pub sounds: BTreeMap<SoundEvent, config::Sound>,
    pub hide_sent_sid: bool,
    /// Received public keys go into the key ring.
    pub pgp_collect_keys: bool,
    /// The signature check says more.
    pub pgp_details: bool,
    pub folders: Folders,
    /// Which stations may start a reception with a header line.
    pub auto_receive: config::AutoReceive,
    /// Received 7Plus parts are decoded once all are there.
    pub decode_7plus: bool,
    /// ... and then deleted.
    pub delete_7plus_parts: bool,
}

impl ExtSettings {
    pub fn new(c: &config::Config, folders: Folders) -> ExtSettings {
        ExtSettings::from_settings(extension_settings(c), folders)
    }

    pub fn from_settings(s: ExtensionSettings, folders: Folders) -> ExtSettings {
        let mut remote = RemoteCommandSettings::default();
        for (name, &on) in &s.remote_commands {
            remote.set_enabled(name, on);
        }
        ExtSettings {
            texts: s.texts,
            remote,
            sounds: s.sounds,
            hide_sent_sid: s.extended.sid.hide_sent,
            pgp_collect_keys: s.extended.pgp.collect_public_keys,
            pgp_details: s.extended.pgp.detailed_output,
            folders,
            auto_receive: s.files.auto_receive,
            decode_7plus: s.files.decode_7plus,
            delete_7plus_parts: s.files.delete_7plus_parts,
        }
    }
}

/// The parts of the program's settings the extensions use ([`paxcore::Command::ExtensionSettings`]).
pub fn extension_settings(c: &config::Config) -> ExtensionSettings {
    ExtensionSettings {
        texts: c.texts.clone(),
        remote_commands: c.remote_commands.clone(),
        sounds: c.sounds.clone(),
        files: c.files.clone(),
        extended: c.extended.clone(),
    }
}

/// The established connections for `//cstatus`, in the order they were established (Paxon's
/// `ConnectionsList`: added when the connection is up, removed when it has ended; a connection
/// that is being disconnected stays in it).
#[derive(Debug, Default)]
pub struct ConnectionList {
    lines: Vec<(ChannelNo, ConnectionLine)>,
}

impl ConnectionList {
    /// The state of a channel changed.
    pub fn update(&mut self, channel: ChannelNo, status: ConnStatus, line: ConnectionLine) {
        let at = self.lines.iter().position(|(c, _)| *c == channel);
        match (status, at) {
            (ConnStatus::Disconnected, Some(i)) => {
                self.lines.remove(i);
            }
            (ConnStatus::Disconnected, None) => {}
            (_, Some(i)) => self.lines[i].1 = line,
            (ConnStatus::Connected, None) => self.lines.push((channel, line)),
            // not established yet
            (_, None) => {}
        }
    }

    pub fn lines(&self) -> Vec<ConnectionLine> {
        self.lines.iter().map(|(_, l)| l.clone()).collect()
    }
}

/// What has changed of the settings while the core runs, to be written.
#[derive(Debug)]
pub enum Change {
    /// The sysop of the node has given devices other settings, by their ports.
    Devices(Vec<(paxcore::PortId, config::DeviceKind)>),
    /// ... has added ports, given them another partner or taken them away.
    Ports(paxcore::PortsChanged),
    /// The beacons are these.
    Beacons(Vec<config::BeaconSettings>),
}

/// Takes what has changed and who did it: the sysop of the node (a callsign) at its prompt, or a
/// client (empty; `server::ServerHandle::settings_changed`).
pub type Changes = Box<dyn Fn(&str, Change) + Send + Sync>;

/// What the hooks and the program share.
///
/// Lock order: whoever holds `db` and `settings` together takes `db` first (`greeting`, the
/// end text of the remote commands); `connections` is never held with another of them. The
/// program saves the station database from a snapshot taken under the lock
/// and written without it (`StationDatabase::snapshot`); the remote commands run on a copy of
/// the settings.
pub struct Shared {
    db: Mutex<StationDatabase>,
    /// Replaced as a whole ([`Shared::set_settings`]): a reader keeps its copy and never holds
    /// a lock, so the order of locks concerns only `db` and `connections`.
    settings: RwLock<Arc<ExtSettings>>,
    /// The established connections, for `//cstatus`.
    pub connections: Mutex<ConnectionList>,
    /// The stations heard, for `//mheard`; the core gives the list when it starts.
    pub heard: std::sync::OnceLock<paxcore::HeardList>,
    started: Instant,
    /// The operator's last input, for `//activity`.
    last_input: Mutex<Option<Instant>>,
    /// Whether a window is connected to the core.
    attended: Arc<AtomicBool>,
    /// Where changes of the settings go to be written.
    changes: Option<Changes>,
    /// The beacons at the start.
    beacons: Vec<config::BeaconSettings>,
    /// The file with the state of the node between two runs; None: it is not kept.
    node_state: Option<PathBuf>,
    /// The file with what visitors have set in the convers of the node; None: it is not kept.
    convers: Option<PathBuf>,
    /// The folder of the node's mailbox; None: its messages are not kept.
    mailbox: Option<PathBuf>,
    /// The file with the stations that take no SABME; None: it is not kept.
    old_stations: Option<PathBuf>,
}

impl Shared {
    pub fn new(db: StationDatabase, settings: ExtSettings) -> Shared {
        Shared {
            db: Mutex::new(db),
            settings: RwLock::new(Arc::new(settings)),
            connections: Mutex::new(ConnectionList::default()),
            heard: std::sync::OnceLock::new(),
            started: Instant::now(),
            last_input: Mutex::new(None),
            attended: Arc::new(AtomicBool::new(true)),
            changes: None,
            beacons: Vec::new(),
            node_state: None,
            convers: None,
            mailbox: None,
            old_stations: None,
        }
    }

    /// Runs `f` on the station database. The lock is held only for `f`; a panic while another
    /// thread held it does not stop the core.
    pub fn with_db<R>(&self, f: impl FnOnce(&mut StationDatabase) -> R) -> R {
        f(&mut self.db.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// No one holds the station database (tests).
    #[cfg(test)]
    pub(crate) fn db_is_free(&self) -> bool {
        self.db.try_lock().is_ok()
    }

    /// The settings as they are now.
    pub fn settings(&self) -> Arc<ExtSettings> {
        Arc::clone(&self.settings.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// Changes the settings: `f` works on a copy that then replaces them.
    pub fn update_settings(&self, f: impl FnOnce(&mut ExtSettings)) {
        let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
        f(Arc::make_mut(&mut s));
    }

    pub fn set_settings(&self, settings: ExtSettings) {
        *self.settings.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(settings);
    }

    /// Milliseconds since the start (GetTickCount for `//rtt`).
    pub fn tick_ms(&self) -> u32 {
        self.started.elapsed().as_millis() as u32
    }

    /// With what the server knows of the windows (`server::Server::attended`);
    /// without it one is taken to be there.
    pub fn with_attended(self, attended: Arc<AtomicBool>) -> Shared {
        Shared { attended, ..self }
    }

    /// What changes of the settings goes to `changes`; without it, nowhere.
    pub fn with_changes(self, changes: Changes) -> Shared {
        Shared { changes: Some(changes), ..self }
    }

    /// The beacons of the settings.
    pub fn with_beacons(self, beacons: Vec<config::BeaconSettings>) -> Shared {
        Shared { beacons, ..self }
    }

    pub fn beacons(&self) -> &[config::BeaconSettings] {
        &self.beacons
    }

    /// The state of the node is kept in this file.
    pub fn with_node_state(self, file: Option<PathBuf>) -> Shared {
        Shared { node_state: file, ..self }
    }

    pub fn node_state(&self) -> Option<&Path> {
        self.node_state.as_deref()
    }

    /// What visitors set in the convers of the node is kept in this file.
    pub fn with_convers(self, file: Option<PathBuf>) -> Shared {
        Shared { convers: file, ..self }
    }

    pub fn convers(&self) -> Option<&Path> {
        self.convers.as_deref()
    }

    /// The messages of the node's mailbox are kept in this folder.
    pub fn with_mailbox(self, folder: Option<PathBuf>) -> Shared {
        Shared { mailbox: folder, ..self }
    }

    pub fn mailbox(&self) -> Option<&Path> {
        self.mailbox.as_deref()
    }

    /// The stations that take no SABME are kept in this file.
    pub fn with_old_stations(self, file: Option<PathBuf>) -> Shared {
        Shared { old_stations: file, ..self }
    }

    pub fn old_stations(&self) -> Option<&Path> {
        self.old_stations.as_deref()
    }

    /// How long the core has run (`//uptime`).
    pub fn uptime(&self) -> Duration {
        self.started.elapsed()
    }

    /// The operator has typed something now.
    pub fn operator_input(&self) {
        *self.last_input.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }

    /// Whether a window is connected to the core.
    pub fn is_attended(&self) -> bool {
        self.attended.load(Ordering::Relaxed)
    }

    /// Hands on what has changed; `call`: the sysop who did it, empty for a client.
    pub fn changed(&self, call: &str, change: Change) {
        if let Some(changes) = &self.changes {
            changes(call, change);
        }
    }

    /// How long ago the operator's last input was, `None` before the first one.
    pub fn idle(&self) -> Option<Duration> {
        self.last_input.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed())
    }
}

/// Whether the other station takes Paxon's status texts (a terminal, or not known yet).
pub fn is_terminal(t: StationType) -> bool {
    matches!(t, StationType::Unknown | StationType::Terminal)
}

#[cfg(test)]
mod tests;
