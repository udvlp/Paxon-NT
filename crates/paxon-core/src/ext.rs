//! The program's hooks of the core: the station database (incoming connects, station types,
//! names, passwords), the texts with their variables, remote commands, file transfers started
//! by the other station, and the settings of the sounds (the hooks ask for a sound with
//! `ProtocolIo::sound`; the window plays it).
//!
//! Everything the hooks share lives in [`Shared`]; the hooks run in the core thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use paxcore::{
    ConnStatus, ConnectionInfo, ExtensionSettings, Extensions, IncomingConnect, LineWatcher,
    PasswordError, PasswordKind, PasswordPrompt, Protocol, RemoteCommands, StationType,
};
use services::remote::{ConnectionLine, RemoteCommandSettings};
use services::sounds::{
    AnnouncementType, SignalType, SoundEvent, SoundSetting, SoundSettingsSource,
};
use stationdb::{PasswordMethod, Repository, StationDatabase};

use crate::remote::RemoteSession;
use crate::transfers::TransferProtocol;

mod database;
mod passwords;
mod sounds;
mod texts;

pub use database::{
    DatabaseError, delphi_database_path, import_damaged_report, open_station_database,
    skipped_report,
};
use database::{Saver, write_snapshot};
pub use passwords::{
    baycom_answer, diebox_characters, diebox_login_answer, os_random, parse_diebox_login,
    password_answer,
};
pub use sounds::SoundSource;
pub use texts::{
    default_text, expand_variables, global_text, settings_text, station_text, text_kind, wire_text,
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

impl Folders {
    /// The folders of the settings; `data` is the folder of the settings file. Empty settings
    /// mean the defaults: the user's downloads for received files, "Paxon" below the user's
    /// documents for the remote commands.
    pub fn new(files: &config::Files, data: Option<&Path>) -> Folders {
        let documents =
            dirs::document_dir().or_else(|| data.map(Path::to_path_buf)).unwrap_or_default();
        let downloads = dirs::download_dir().unwrap_or_else(|| documents.clone());
        let or = |s: &str, d: PathBuf| {
            if s.trim().is_empty() { d } else { PathBuf::from(s.trim()) }
        };
        let given = data.map(Path::to_path_buf);
        let data = given.clone().unwrap_or_else(std::env::temp_dir);
        Folders {
            reception: or(&files.receive, downloads),
            remote: or(&files.remote, documents.join("Paxon")),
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
    pub sounds: BTreeMap<String, config::Sound>,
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
    lines: Vec<(usize, ConnectionLine)>,
}

impl ConnectionList {
    /// The state of a channel changed.
    pub fn update(&mut self, channel: usize, status: ConnStatus, line: ConnectionLine) {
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
    started: Instant,
    /// The thread that checks PGP blocks, started with the first block.
    pgp: std::sync::OnceLock<crate::pgpcheck::Worker>,
}

impl Shared {
    pub fn new(db: StationDatabase, settings: ExtSettings) -> Shared {
        Shared {
            db: Mutex::new(db),
            settings: RwLock::new(Arc::new(settings)),
            connections: Mutex::new(ConnectionList::default()),
            started: Instant::now(),
            pgp: std::sync::OnceLock::new(),
        }
    }

    /// The one worker for the PGP checks of all connections.
    pub fn pgp_worker(&self) -> &crate::pgpcheck::Worker {
        self.pgp.get_or_init(crate::pgpcheck::Worker::start)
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
}

/// Whether a header line from a station of type `t` starts a reception (TR-3c).
pub fn receives_from(setting: config::AutoReceive, t: StationType) -> bool {
    match setting {
        config::AutoReceive::Always => true,
        config::AutoReceive::NotBoxOrDigi => !matches!(t, StationType::Box | StationType::Digi),
        config::AutoReceive::Never => false,
    }
}

pub fn core_station_type(t: stationdb::StationType) -> StationType {
    match t {
        stationdb::StationType::Unknown => StationType::Unknown,
        stationdb::StationType::Digi => StationType::Digi,
        stationdb::StationType::Box => StationType::Box,
        stationdb::StationType::Convers => StationType::Convers,
        stationdb::StationType::Terminal => StationType::Terminal,
        stationdb::StationType::Cluster => StationType::Cluster,
    }
}

/// The program's hooks of the core.
pub struct AppExtensions {
    pub shared: Arc<Shared>,
    /// How received PGP blocks are checked (gpg; tests put in their own).
    pub pgp_check: crate::pgpcheck::Check,
    saver: Mutex<Saver>,
}

impl AppExtensions {
    pub fn new(shared: Arc<Shared>) -> AppExtensions {
        AppExtensions {
            shared,
            pgp_check: crate::pgpcheck::gpg_check,
            saver: Mutex::new(Saver::default()),
        }
    }
}

impl Extensions for AppExtensions {
    /// Writes the station database if it has changed and has a file: its contents are taken
    /// with the database locked, the file is written by a thread of its own; a write that
    /// failed is told by the next save (the database stays changed, so that one tries again).
    /// The end waits for what is being written and writes the rest here; a changed database
    /// only in memory (its file could not be read) is an error then; before, it is left alone.
    fn save(&self, end: bool) -> Result<(), String> {
        let mut saver = self.saver.lock().unwrap_or_else(|e| e.into_inner());
        if end {
            saver.finish();
        }
        let earlier = saver.take_error();
        let snapshot = self.shared.with_db(|db| {
            if end && db.is_dirty() && db.path().is_none() {
                return Err(String::from("no file"));
            }
            Ok(db.snapshot())
        })?;
        match snapshot {
            Some(s) if end => write_snapshot(&self.shared, &s),
            Some(s) => {
                saver.write(&self.shared, s);
                earlier.map_or(Ok(()), Err)
            }
            // written since, or not changed again
            None if end => Ok(()),
            None => earlier.map_or(Ok(()), Err),
        }
    }

    fn channel_changed(&self, info: &paxcore::ChannelInfo) {
        let line = ConnectionLine {
            my_call: info.my_call.clone(),
            call: info.call.clone(),
            outgoing: info.outgoing,
        };
        // (a panic while another thread held the list does not stop the core)
        let mut list = self.shared.connections.lock().unwrap_or_else(|e| e.into_inner());
        list.update(info.channel, info.status, line);
    }

    fn set_settings(&self, settings: ExtensionSettings) {
        let folders = self.shared.settings().folders.with_files(&settings.files);
        self.shared.set_settings(ExtSettings::from_settings(settings, folders));
    }

    fn stations(&self) -> Vec<paxcore::Station> {
        self.shared.with_db(|db| {
            // what has changed until now is in the stations told here
            db.take_changes();
            db.sorted().into_iter().cloned().collect()
        })
    }

    fn station_changes(&self) -> Vec<(String, Option<paxcore::Station>)> {
        self.shared.with_db(|db| db.take_changes())
    }

    fn put_station(&self, station: paxcore::Station) {
        self.shared.with_db(|db| db.put(station));
    }

    fn delete_station(&self, call: &str) {
        self.shared.with_db(|db| db.delete(call));
    }

    fn change_station(
        &self,
        call: &str,
        station: Option<paxcore::Station>,
        base: u64,
    ) -> Result<(), Box<Option<paxcore::Station>>> {
        self.shared.with_db(|db| {
            let now = db.get(call).cloned();
            if paxcore::Station::revision_of(now.as_ref()) != base {
                return Err(Box::new(now));
            }
            match station {
                Some(s) => {
                    db.put(s);
                }
                None => {
                    db.delete(call);
                }
            }
            Ok(())
        })
    }

    fn incoming(&self, call: &str) -> Option<IncomingConnect> {
        match self.shared.with_db(|db| db.lookup(call, true).map(|e| e.incoming_connect))? {
            stationdb::IncomingConnect::Default => None,
            stationdb::IncomingConnect::Accept => Some(IncomingConnect::Accept),
            stationdb::IncomingConnect::Ignore => Some(IncomingConnect::Ignore),
            stationdb::IncomingConnect::Busy => Some(IncomingConnect::Busy),
        }
    }

    fn station_type(&self, call: &str) -> Option<StationType> {
        self.shared.with_db(|db| db.station_type(call)).map(core_station_type)
    }

    fn known_station(&self, call: &str) -> bool {
        self.shared.with_db(|db| db.lookup(call, true).is_some())
    }

    /// The SID offers Didadit.
    fn sid_capabilities(&self) -> String {
        "D".into()
    }

    fn greeting(&self, info: &ConnectionInfo) -> Option<String> {
        let s = self.shared.settings();
        Some(
            self.shared
                .with_db(|db| station_text(db, &s.texts, text_kind::GREETING, Some(&info.call))),
        )
    }

    fn start_protocol(&self, line: &[u8], info: &ConnectionInfo) -> Option<Box<dyn Protocol>> {
        let kind = transfer::detect_line(line)?;
        if !receives_from(self.shared.settings().auto_receive, info.station_type) {
            return None;
        }
        Some(Box::new(TransferProtocol::receive(self.shared.clone(), kind, info)))
    }

    fn send_file(&self, file: paxcore::SendFile, info: &ConnectionInfo) -> paxcore::SendWork {
        let (shared, info) = (self.shared.clone(), info.clone());
        Box::new(move || {
            crate::sendfile::protocols(&shared, file, &info, &std::env::temp_dir())
                .map_err(|e| e.to_string())
        })
    }

    fn remote_commands(&self, _info: &ConnectionInfo) -> Option<Box<dyn RemoteCommands>> {
        Some(Box::new(RemoteSession::new(self.shared.clone())))
    }

    fn password(
        &self,
        prompt: &PasswordPrompt,
        kind: PasswordKind,
        info: &ConnectionInfo,
    ) -> Result<Option<String>, PasswordError> {
        self.shared.with_db(|db| password_answer(db, prompt, kind, info, &mut os_random))
    }

    fn diebox_login(&self, line: &[u8], info: &ConnectionInfo) -> paxcore::DieboxLogin {
        self.shared.with_db(|db| diebox_login_answer(db, line, info, &mut os_random))
    }

    fn device_detail(&self, detail: &devices::Detail) -> String {
        crate::ports::detail_text(detail)
    }

    fn line_watcher(&self, _info: &ConnectionInfo) -> Option<Box<dyn LineWatcher>> {
        Some(Box::new(crate::pgpcheck::PgpWatcher::new(self.shared.clone(), self.pgp_check)))
    }
}

#[cfg(test)]
mod diebox_tests;
#[cfg(test)]
mod tests;
