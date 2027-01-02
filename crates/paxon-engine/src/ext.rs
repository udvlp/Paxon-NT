//! The program's hooks of the core: the station database (incoming connects, station types,
//! names, passwords), the texts with their variables, remote commands, file transfers started
//! by the other station, and the settings of the sounds (the hooks ask for a sound with
//! `ProtocolIo::sound`; the window plays it).
//!
//! Everything the hooks share lives in [`Shared`]; the hooks run in the core thread.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use paxcore::{
    ConnectionInfo, ExtensionSettings, Extensions, IncomingConnect, LineWatcher, PasswordError,
    PasswordKind, PasswordPrompt, Protocol, RemoteCommands, StationType,
};
use paxtypes::TextKind;
use services::remote::ConnectionLine;
use stationdb::{PasswordMethod, StationDatabase};

use crate::remote::RemoteSession;
use crate::state::{Change, ExtSettings, Shared, station_text};
use crate::transfers::TransferProtocol;

mod database;
mod kept;
mod passwords;
mod words;

pub use database::{
    DatabaseError, delphi_database_path, import_damaged_report, open_station_database,
    skipped_report,
};
use database::{Saver, write_snapshot};
pub use passwords::{
    baycom_answer, diebox_characters, diebox_login_answer, os_random, parse_diebox_login,
    password_answer, winlink_answer,
};

/// Whether a header line from a station of type `t` starts a reception (TR-3c).
pub fn receives_from(setting: config::AutoReceive, t: StationType) -> bool {
    match setting {
        config::AutoReceive::Always => true,
        config::AutoReceive::NotBoxOrDigi => !matches!(t, StationType::Box | StationType::Digi),
        config::AutoReceive::Never => false,
    }
}

/// The program's hooks of the core.
pub struct AppExtensions {
    pub shared: Arc<Shared>,
    /// How received PGP blocks are checked (gpg; tests put in their own).
    pub pgp_check: crate::pgpcheck::Check,
    /// The thread that checks them, one for all connections.
    pgp_worker: Arc<crate::pgpcheck::Worker>,
    saver: Mutex<Saver>,
    convers: Mutex<kept::File>,
    old_stations: Mutex<kept::File>,
    /// The files of beacons that could not be read last: told once.
    beacons_missing: Mutex<BTreeSet<String>>,
}

impl AppExtensions {
    pub fn new(shared: Arc<Shared>) -> AppExtensions {
        AppExtensions {
            shared,
            pgp_check: crate::pgpcheck::gpg_check,
            pgp_worker: Arc::default(),
            saver: Mutex::new(Saver::default()),
            convers: Mutex::default(),
            old_stations: Mutex::default(),
            beacons_missing: Mutex::default(),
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
            for file in [&self.convers, &self.old_stations] {
                file.lock().unwrap_or_else(|e| e.into_inner()).finish();
            }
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

    fn node_version(&self) -> String {
        paxon_base::version::node_text()
    }

    fn sysop_login(&self, port: &str, call: &str, right: bool) {
        let how = if right { "logged in as" } else { "gave a wrong password for" };
        paxon_base::log::notice(format_args!("PaxNet: {call} on port {port} {how} sysop"));
    }

    fn user_login(&self, port: &str, call: &str, right: bool) {
        let how = if right { "logged in" } else { "gave a wrong password" };
        paxon_base::log::notice(format_args!("PaxNet: {call} on port {port} {how}"));
    }

    fn sysop_change(&self, call: &str, what: &str) {
        paxon_base::log::notice(format_args!("PaxNet: settings changed by {call}: {what}"));
    }

    fn node_neighbour(&self, port: u32, call: &str, net: paxcore::NodeNet, up: bool) {
        let how = if up { "up" } else { "down" };
        paxon_base::log::info(format_args!(
            "PaxNet: neighbour {call} ({net:?}) on port {port} {how}"
        ));
    }

    fn devices_changed(&self, call: &str, devices: Vec<(paxcore::PortId, config::DeviceKind)>) {
        self.shared.changed(call, Change::Devices(devices));
    }

    fn ports_changed(&self, call: &str, ports: paxcore::PortsChanged) {
        self.shared.changed(call, Change::Ports(ports));
    }

    fn kept_beacons(&self) -> Vec<config::BeaconSettings> {
        self.shared.beacons().to_vec()
    }

    fn beacons_changed(&self, call: &str, beacons: Vec<config::BeaconSettings>) {
        self.shared.changed(call, Change::Beacons(beacons));
    }

    fn beacon_line(&self, file: &str) -> Option<String> {
        let data = self.shared.settings().folders.data.clone()?;
        let path = crate::beacons::path(&data, file);
        let line = crate::beacons::first_line(&path);
        let mut missing = self.beacons_missing.lock().unwrap_or_else(|e| e.into_inner());
        match &line {
            Ok(_) => {
                missing.remove(file);
            }
            Err(e) => {
                if missing.insert(file.to_string()) {
                    let path = path.display();
                    paxon_base::log::error(format_args!(
                        "{path}: {e}; the beacon with it is not sent"
                    ));
                }
            }
        }
        line.ok()
    }

    fn keep_node(&self, state: &[u8]) {
        let Some(file) = self.shared.node_state() else { return };
        if let Err(e) = paxon_base::private::write_private(file, state) {
            paxon_base::log::error(format_args!(
                "{}: {e}; the connections of PaxNet are not kept",
                file.display()
            ));
        }
    }

    /// The file goes first: a core that ends otherwise leaves none behind.
    fn kept_node(&self) -> Option<Vec<u8>> {
        let file = self.shared.node_state()?;
        let state = portable::fs::read(file).ok()?;
        match portable::fs::remove_file(file) {
            Ok(()) => Some(state),
            Err(e) => {
                paxon_base::log::error(format_args!("{}: {e}", file.display()));
                None
            }
        }
    }

    fn keep_convers(&self, profiles: Vec<paxcore::ConversProfile>, end: bool) {
        let Some(path) = self.shared.convers() else { return };
        let mut file = self.convers.lock().unwrap_or_else(|e| e.into_inner());
        let contents = kept::Convers { stations: profiles };
        file.write(path, contents, "what visitors have set in the convers");
        if end {
            file.finish();
        }
    }

    fn kept_convers(&self) -> Vec<paxcore::ConversProfile> {
        let Some(path) = self.shared.convers() else { return Vec::new() };
        // (a node before this one may have written it just now)
        self.convers.lock().unwrap_or_else(|e| e.into_inner()).finish();
        kept::read::<kept::Convers>(path).stations
    }

    fn mail_store(&self) -> Option<Box<dyn paxcore::mailbox::Store>> {
        let folder = self.shared.mailbox()?.to_path_buf();
        Some(Box::new(crate::mail::MailFiles::new(folder)))
    }

    fn keep_old_stations(&self, stations: Vec<paxcore::OldStation>) {
        let Some(path) = self.shared.old_stations() else { return };
        let mut file = self.old_stations.lock().unwrap_or_else(|e| e.into_inner());
        file.write(path, kept::OldStations { stations }, "which stations take no SABME");
    }

    fn kept_old_stations(&self) -> Vec<paxcore::OldStation> {
        let Some(path) = self.shared.old_stations() else { return Vec::new() };
        kept::read::<kept::OldStations>(path).stations
    }

    fn heard_list(&self, list: paxcore::HeardList) {
        let _ = self.shared.heard.set(list);
    }

    fn operator_input(&self) {
        self.shared.operator_input();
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
        mut station: Option<paxcore::Station>,
        base: u64,
    ) -> Result<(), Box<Option<paxcore::Station>>> {
        self.shared.with_db(|db| {
            let now = db.get(call).cloned();
            if paxcore::Station::revision_of(now.as_ref()) != base {
                // a window that does not know the language of a station or the passwords of
                // Winlink changes the rest of it (`paxcore::knows::STATION_LANGUAGE`,
                // `WINLINK_PASSWORDS`)
                if !now.as_ref().is_some_and(|now| now.complete_older(base, station.as_mut())) {
                    return Err(Box::new(now));
                }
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
        self.shared.with_db(|db| db.lookup(call, true).and_then(|e| e.incoming_connect))
    }

    fn station_type(&self, call: &str) -> Option<StationType> {
        self.shared.with_db(|db| db.station_type(call))
    }

    fn known_station(&self, call: &str) -> bool {
        self.shared.with_db(|db| db.lookup(call, true).is_some())
    }

    /// The SID offers Didadit.
    fn sid_capabilities(&self) -> String {
        "D".into()
    }

    fn text_block(&self, kind: TextKind, call: &str) -> String {
        let s = self.shared.settings();
        self.shared.with_db(|db| station_text(db, &s.texts, kind, Some(call)))
    }

    fn greeting(&self, info: &ConnectionInfo) -> Option<String> {
        let s = self.shared.settings();
        let away = !self.shared.is_attended();
        Some(self.shared.with_db(|db| {
            let text = |kind| station_text(db, &s.texts, kind, Some(&info.call));
            let greeting = if away { text(TextKind::AwayGreeting) } else { String::new() };
            // no text for the time without a window: the greeting as ever
            if greeting.trim().is_empty() { text(TextKind::Greeting) } else { greeting }
        }))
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
            crate::sendfile::protocols(&shared, file, &info, &portable::temp_dir())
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

    fn say(&self, s: &paxcore::Say) -> String {
        words::say(s)
    }

    fn device_detail(&self, detail: &devices::Detail) -> String {
        crate::ports::detail_text(detail)
    }

    fn line_watcher(&self, _info: &ConnectionInfo) -> Option<Box<dyn LineWatcher>> {
        Some(Box::new(crate::pgpcheck::PgpWatcher::new(
            self.shared.clone(),
            self.pgp_worker.clone(),
            self.pgp_check,
        )))
    }
}

#[cfg(test)]
mod diebox_tests;
#[cfg(test)]
mod tests;
