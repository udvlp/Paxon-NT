//! Remote commands of one connection: the commands
//! of `services::remote` with the connection, the station database, the texts, the remote
//! folder and the sounds behind their [`RemoteContext`].
//!
//! The commands run in the core thread and read folders and files. The station database and
//! the settings of [`Shared`], which the thread of the windows uses too, are not locked
//! meanwhile: a command takes the settings as they are (`Shared::settings`, never locked
//! while used), the database is locked for each question on its own ([`SharedStations`]).

use std::sync::Arc;
use std::time::Duration;

use i18n::{remote as R, tr};
use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use paxcore::{
    BinaryProtocol, ConnectionInfo, HeardList, ProtocolIo, RemoteCommands as CoreRemote,
};
use paxtypes::TextKind;
use services::remote::fs::DELIM;
use services::remote::fs::{DirFs, RemoteFs};
use services::remote::{
    Action, Command, ConnectionLine, HeardLine, RemoteCommandSettings, RemoteCommands,
    RemoteContext, Say, Stations,
};
use services::sounds::SoundEvent;
use stationdb::StationDatabase;

use crate::state::{Shared, SoundSource, station_language, station_text};
use crate::transfers::TransferProtocol;

/// The short help of a remote command, in the language set.
pub fn help(command: Command) -> &'static str {
    match command {
        Command::Activity => tr!(R::REMOTE_COMMAND_ACTIVITY_HELP),
        Command::Binmode => tr!(R::REMOTE_COMMAND_BINMODE_HELP),
        Command::Cd => tr!(R::REMOTE_COMMAND_CD_HELP),
        Command::Comp => tr!(R::REMOTE_COMMAND_COMP_HELP),
        Command::CStatus => tr!(R::REMOTE_COMMAND_C_STATUS_HELP),
        Command::Delete => tr!(R::REMOTE_COMMAND_DELETE_HELP),
        Command::Dir => tr!(R::REMOTE_COMMAND_DIR_HELP),
        Command::Disconnect => tr!(R::REMOTE_COMMAND_DISCONNECT_HELP),
        Command::Echo => tr!(R::REMOTE_COMMAND_ECHO_HELP),
        Command::Help => tr!(R::REMOTE_COMMAND_HELP_HELP),
        Command::Info => tr!(R::REMOTE_COMMAND_INFO_HELP),
        Command::Mheard => tr!(R::REMOTE_COMMAND_MHEARD_HELP),
        Command::Name => tr!(R::REMOTE_COMMAND_NAME_HELP),
        Command::News => tr!(R::REMOTE_COMMAND_NEWS_HELP),
        Command::Quit => tr!(R::REMOTE_COMMAND_QUIT_HELP),
        Command::Read => tr!(R::REMOTE_COMMAND_READ_HELP),
        Command::Ring => tr!(R::REMOTE_COMMAND_RING_HELP),
        Command::Rtt => tr!(R::REMOTE_COMMAND_RTT_HELP),
        Command::Sid => tr!(R::REMOTE_COMMAND_SID_HELP),
        Command::Sys => tr!(R::REMOTE_COMMAND_SYS_HELP),
        Command::Time => tr!(R::REMOTE_COMMAND_TIME_HELP),
        Command::Uptime => tr!(R::REMOTE_COMMAND_UPTIME_HELP),
        Command::Version => tr!(R::REMOTE_COMMAND_VERSION_HELP),
    }
}

/// The answers of the remote commands in the language set.
pub fn say(s: &Say) -> String {
    match s {
        Say::Help(c) => help(*c).to_string(),
        Say::HelpEnabled => tr!(R::HELP_ENABLED).to_string(),
        Say::HelpDisabled => tr!(R::HELP_DISABLED).to_string(),
        Say::InvalidCommand => tr!(R::INVALID_REMOTE_COMMAND).to_string(),
        Say::Denied => tr!(R::REMOTE_COMMAND_DENIED).to_string(),
        Say::TooMany => tr!(R::REMOTE_COMMAND_TOO_MANY).to_string(),
        Say::Version(v) => tr!(R::VERSION, v),
        Say::Rang(true) => tr!(R::DID_RING).to_string(),
        Say::Rang(false) => tr!(R::DIDNT_RING).to_string(),
        Say::NoInfo => tr!(R::NO_INFO).to_string(),
        Say::NoNews => tr!(R::NO_NEWS).to_string(),
        Say::SysOk => tr!(R::REMOTE_COMMAND_SYS_OK).to_string(),
        Say::SysFailed => tr!(R::REMOTE_COMMAND_SYS_FAILED).to_string(),
        Say::SysNoPassword(call) => tr!(R::REMOTE_COMMAND_SYS_NO_PASSWORD, call),
        Say::Error => tr!(R::REMOTE_COMMAND_ERROR).to_string(),
        Say::LoginRequired => tr!(R::REMOTE_COMMAND_LOGIN_REQUIRED).to_string(),
        Say::DirHeader { folder, wildcard } => {
            tr!(R::REMOTE_COMMAND_DIR_HEADER, folder, DELIM, wildcard)
        }
        Say::DirSummary { files, bytes } => tr!(R::REMOTE_COMMAND_DIR_SUMMARY, *files, *bytes),
        Say::DirDenied(path) => tr!(R::REMOTE_COMMAND_DIR_FOLDER_ACCESS_DENIED, path),
        Say::CdCurrent(folder) => tr!(R::REMOTE_COMMAND_CD_CURRENT_DIRECTORY, folder),
        Say::CdInvalid => tr!(R::REMOTE_COMMAND_CD_INVALID_PARAMETER).to_string(),
        Say::ReadDenied(folder) => tr!(R::REMOTE_COMMAND_READ_FOLDER_ACCESS_DENIED, folder),
        Say::DeleteNoParam => tr!(R::REMOTE_COMMAND_DELETE_NO_PARAM).to_string(),
        Say::DeleteNotFound => tr!(R::REMOTE_COMMAND_DELETE_NOT_FOUND).to_string(),
        Say::Deleted(name) => tr!(R::REMOTE_COMMAND_DELETE_FILE_DELETED, name),
        Say::DeleteDenied(name) => tr!(R::REMOTE_COMMAND_DELETE_FILE_ACCESS_DENIED, name),
        Say::NameHello(name) => tr!(R::NAME_HELLO, name),
        Say::NameUnknown => tr!(R::NAME_UNKNOWN).to_string(),
        Say::NameError => tr!(R::NAME_ERROR).to_string(),
        Say::CStatusTitle => tr!(R::C_STATUS_TITLE).to_string(),
        Say::MheardTitle => tr!(R::MHEARD_TITLE).to_string(),
        Say::MheardNone => tr!(R::MHEARD_NONE).to_string(),
        Say::Rtt(seconds) => tr!(R::RTT_RESULT, *seconds),
        Say::RttError => tr!(R::RTT_ERROR).to_string(),
        Say::Uptime(time) => tr!(R::UPTIME_RESULT, time),
        Say::Activity(Some(time)) => tr!(R::ACTIVITY_RESULT, time),
        Say::Activity(None) => tr!(R::ACTIVITY_NONE).to_string(),
    }
}

/// The station database as the remote commands see it.
pub struct DbStations<'a>(pub &'a mut StationDatabase);

impl Stations for DbStations<'_> {
    fn exists(&self, call: &str) -> bool {
        self.0.get(call).is_some()
    }

    fn remote_command(&self, call: &str, command: &str) -> Option<bool> {
        self.0.get(call)?.remote_command(command)
    }

    fn name(&self, call: &str) -> String {
        self.0.get(call).map(|e| e.name.clone()).unwrap_or_default()
    }

    fn set_name(&mut self, call: &str, name: &str) {
        self.0.update(call, |e| e.name = name.to_string());
    }

    fn add(&mut self, call: &str) -> bool {
        self.0.add(call).is_ok()
    }

    fn sysop_password(&self, call: &str, my_call: &str) -> String {
        self.0
            .get(call)
            .map(|e| {
                e.password(my_call, stationdb::PasswordKind::Sysop, stationdb::PasswordMethod::Md5)
                    .to_string()
            })
            .unwrap_or_default()
    }
}

/// The station database behind [`Stations`], for the texts and the ring sound.
pub trait Database: Stations {
    fn read<R>(&self, f: impl FnOnce(&StationDatabase) -> R) -> R;
}

impl Database for DbStations<'_> {
    fn read<R>(&self, f: impl FnOnce(&StationDatabase) -> R) -> R {
        f(self.0)
    }
}

/// The station database of the program as the remote commands see it: locked for each
/// question only, not while a command reads folders or files.
pub struct SharedStations<'a>(pub &'a Shared);

impl Stations for SharedStations<'_> {
    fn exists(&self, call: &str) -> bool {
        self.0.with_db(|db| DbStations(db).exists(call))
    }

    fn remote_command(&self, call: &str, command: &str) -> Option<bool> {
        self.0.with_db(|db| DbStations(db).remote_command(call, command))
    }

    fn name(&self, call: &str) -> String {
        self.0.with_db(|db| DbStations(db).name(call))
    }

    fn set_name(&mut self, call: &str, name: &str) {
        self.0.with_db(|db| DbStations(db).set_name(call, name));
    }

    fn add(&mut self, call: &str) -> bool {
        self.0.with_db(|db| DbStations(db).add(call))
    }

    fn sysop_password(&self, call: &str, my_call: &str) -> String {
        self.0.with_db(|db| DbStations(db).sysop_password(call, my_call))
    }
}

impl Database for SharedStations<'_> {
    fn read<R>(&self, f: impl FnOnce(&StationDatabase) -> R) -> R {
        self.0.with_db(|db| f(db))
    }
}

/// One call of the remote commands: the connection and the program as they are now.
pub struct Context<'a, S = DbStations<'a>> {
    pub info: &'a ConnectionInfo,
    pub queued: usize,
    /// Files in the send queue of the connection (the user's and those of `//read`).
    pub queued_files: usize,
    pub bin_mode: Option<BinaryProtocol>,
    pub tick_ms: u32,
    pub uptime: Duration,
    /// Since the operator's last input; None before the first one.
    pub idle: Option<Duration>,
    pub texts: &'a config::Texts,
    pub settings: &'a RemoteCommandSettings,
    pub stations: S,
    pub fs: DirFs,
    pub connections: Vec<ConnectionLine>,
    /// None without a core.
    pub heard: Option<&'a HeardList>,
    /// Plays the ring sound with the database at hand; false if none is set up.
    pub ring: &'a mut dyn FnMut(&StationDatabase) -> bool,
}

impl<S: Database> RemoteContext for Context<'_, S> {
    fn call(&self) -> String {
        self.info.call.clone()
    }

    fn my_call(&self) -> String {
        self.info.my_call.clone()
    }

    fn outgoing(&self) -> bool {
        self.info.outgoing
    }

    fn queued_blocks(&self) -> usize {
        self.queued
    }

    fn queued_files(&self) -> Option<usize> {
        Some(self.queued_files)
    }

    fn bin_mode(&self) -> Option<BinaryProtocol> {
        self.bin_mode
    }

    fn tick_ms(&self) -> u32 {
        self.tick_ms
    }

    fn version(&self) -> String {
        paxon_base::version::RELEASE.to_string()
    }

    fn uptime(&self) -> Duration {
        self.uptime
    }

    fn idle(&self) -> Option<Duration> {
        self.idle
    }

    fn now(&self) -> (DateTime, DateTime) {
        let now = jiff::Timestamp::now();
        let at = |tz| now.to_zoned_datetime(tz).datetime();
        (at(TimeZone::system()), at(TimeZone::UTC))
    }

    fn text(&mut self, kind: TextKind) -> String {
        self.stations.read(|db| station_text(db, self.texts, kind, Some(&self.info.call)))
    }

    fn connections(&self) -> Vec<ConnectionLine> {
        self.connections.clone()
    }

    fn heard(&self, count: usize) -> Vec<HeardLine> {
        let last = self.heard.map(|l| l.last(count)).unwrap_or_default();
        last.into_iter().map(|h| HeardLine { call: h.call, at: h.at, via: h.via }).collect()
    }

    fn ring(&mut self) -> bool {
        let ring = &mut *self.ring;
        self.stations.read(|db| ring(db))
    }

    fn settings(&self) -> &RemoteCommandSettings {
        self.settings
    }

    fn stations(&self) -> &dyn Stations {
        &self.stations
    }

    fn stations_mut(&mut self) -> &mut dyn Stations {
        &mut self.stations
    }

    fn remote_fs(&self) -> &dyn RemoteFs {
        &self.fs
    }

    fn remote_fs_mut(&mut self) -> &mut dyn RemoteFs {
        &mut self.fs
    }

    fn locale(&self) -> locale::Locale {
        locale::current()
    }
}

/// Text sent with echo (shown with local echo on): code page 1252, CR line
/// ends, `^X` sequences expanded if `control_chars`.
pub fn send_text(io: &mut ProtocolIo, text: &str, control_chars: bool) {
    let mut b = paxcore::text::encode(text);
    if control_chars {
        b = paxcore::text::expand_control_chars(&b);
    }
    io.send(&b);
    io.echo(&paxcore::text::decode_for_console(&b));
}

/// The remote commands of one connection.
pub struct RemoteSession {
    shared: Arc<Shared>,
    commands: RemoteCommands,
}

impl RemoteSession {
    pub fn new(shared: Arc<Shared>) -> RemoteSession {
        RemoteSession { shared, commands: RemoteCommands::new(say) }
    }

    /// The language of the answers to `call`.
    fn language(&self, call: &str) -> i18n::Language {
        self.shared.with_db(|db| station_language(db, Some(call)))
    }

    /// Runs a received line through the commands and carries out what they ask for.
    fn run(&mut self, line: &[u8], io: &mut ProtocolIo, login_only: bool) -> bool {
        let text = paxcore::text::decode(line);
        let info = io.info().clone();
        let language = self.language(&info.call);
        let actions = if login_only {
            match i18n::with_language(language, || self.commands.check_login(&text)) {
                Some(a) => a,
                None => return false,
            }
        } else {
            let shared = self.shared.clone();
            // nothing of `Shared` stays locked while the command runs (see the module)
            let settings = shared.settings().clone();
            let connections = shared.connections.lock().unwrap_or_else(|e| e.into_inner()).lines();
            let call = info.call.clone();
            // the program plays the sound (Event::Sound); the other station is told whether
            // one is set up
            let mut rang = false;
            let mut ring = |db: &StationDatabase| {
                let src =
                    SoundSource { db, sounds: &settings.sounds, folder: &settings.folders.sounds };
                let audible =
                    services::sounds::resolve(SoundEvent::Ring, Some(&call), &src).audible();
                rang |= audible;
                audible
            };
            let mut cx = Context {
                info: &info,
                queued: io.queued(),
                queued_files: io.queued_files(),
                bin_mode: info.bin_mode,
                tick_ms: shared.tick_ms(),
                uptime: shared.uptime(),
                idle: shared.idle(),
                texts: &settings.texts,
                settings: &settings.remote,
                stations: SharedStations(&shared),
                fs: DirFs::new(settings.folders.remote.clone()),
                connections,
                heard: shared.heard.get(),
                ring: &mut ring,
            };
            let actions = i18n::with_language(language, || self.commands.call(&text, &mut cx));
            if rang {
                io.sound(SoundEvent::Ring);
            }
            actions
        };
        self.apply(actions, &info, io);
        true
    }

    fn apply(&mut self, actions: Vec<Action>, info: &ConnectionInfo, io: &mut ProtocolIo) {
        for a in actions {
            match a {
                Action::Send { text, control_chars } => send_text(io, &text, control_chars),
                Action::SendEndText => {
                    let s = self.shared.settings();
                    let text = self
                        .shared
                        .with_db(|db| station_text(db, &s.texts, TextKind::End, Some(&info.call)));
                    if !text.is_empty() {
                        send_text(io, &text, true);
                    }
                }
                Action::Disconnect => io.disconnect(),
                Action::SendSid => {
                    let known = self.shared.with_db(|db| db.lookup(&info.call, true).is_some());
                    let sid = paxcore::own_sid(paxon_base::version::RELEASE, "D", known) + "\r";
                    let b = paxcore::text::encode(&sid);
                    io.send(&b);
                    if !self.shared.settings().hide_sent_sid {
                        io.echo(&paxcore::text::decode_for_console(&b));
                    }
                }
                Action::SetBinMode(m) => io.set_bin_mode(m),
                // into the send queue of the connection, behind the files queued already; the
                // file stays open (no writing) until it is sent
                Action::SendFile { path, folder, protocol, .. } => {
                    let protocol = match protocol {
                        BinaryProtocol::Didadit => transfer::Protocol::Didadit,
                        _ => transfer::Protocol::AutoBin,
                    };
                    match transfer::SendJob::open(&path, protocol) {
                        Ok(job) => io.start_protocol(Box::new(TransferProtocol::send(
                            self.shared.clone(),
                            job,
                            info,
                        ))),
                        Err(_) => {
                            let t = i18n::with_language(self.language(&info.call), || {
                                tr!(R::REMOTE_COMMAND_READ_FOLDER_ACCESS_DENIED, folder)
                            });
                            send_text(io, &format!("{}{t}\r", transfer::REMOTE_PROMPT), false);
                        }
                    }
                }
                Action::Ignored => {}
            }
        }
    }
}

impl CoreRemote for RemoteSession {
    fn check_login(&mut self, line: &[u8], io: &mut ProtocolIo) -> bool {
        self.run(line, io, true)
    }

    fn command(&mut self, line: &[u8], io: &mut ProtocolIo) {
        self.run(line, io, false);
    }

    fn compression(&mut self, io: &mut ProtocolIo) -> bool {
        let settings = self.shared.settings();
        services::remote::remote_command_allowed(
            &io.info().call,
            Command::Comp.name(),
            &settings.remote,
            &SharedStations(&self.shared),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{ExtSettings, Folders};

    /// A station is answered in its own language, the others in the program's.
    #[test]
    fn answers_in_the_language_of_the_station() {
        i18n::isolate_thread();
        i18n::set_language(i18n::Language::German);
        let config = config::Config::default();
        let shared = Shared::new(
            StationDatabase::new(),
            ExtSettings::new(&config, Folders::new(&config.files, None)),
        );
        shared.with_db(|db| db.add("DL1ABC").unwrap().language = "EN".into());
        let mut session = RemoteSession::new(Arc::new(shared));
        let mut answer = |call: &str| {
            let info = ConnectionInfo { call: call.into(), ..ConnectionInfo::default() };
            let mut queue = std::collections::VecDeque::new();
            let mut io = ProtocolIo::detached(&info, &mut queue);
            CoreRemote::command(&mut session, b"//name", &mut io);
            drop(io);
            paxcore::text::decode(&queue.into_iter().flatten().collect::<Vec<u8>>())
        };
        let unknown = |l| R::NAME_UNKNOWN.text_in(l);
        let (own, other) = (answer("DL1ABC-3"), answer("DL2ABC"));
        assert!(own.contains(unknown(i18n::Language::English)), "{own}");
        assert!(other.contains(unknown(i18n::Language::German)), "{other}");
    }

    /// A command reads folders and files while the thread of the windows uses the station
    /// database (the settings are never locked for long, see `Shared`).
    #[test]
    fn nothing_stays_locked_while_a_command_runs() {
        let dir = tempfile::tempdir().unwrap();
        let config = config::Config::default();
        let folders = Folders::new(&config.files, Some(dir.path()));
        let shared = Shared::new(StationDatabase::new(), ExtSettings::new(&config, folders));
        let settings = shared.settings().clone();
        let info = ConnectionInfo {
            call: "DL1ABC".into(),
            my_call: "DG1FAZ".into(),
            ..ConnectionInfo::default()
        };
        let mut rang = false;
        let mut ring = |_: &StationDatabase| {
            // the database is at hand for the sound of the station
            rang = true;
            true
        };
        let mut cx = Context {
            info: &info,
            queued: 0,
            queued_files: 0,
            bin_mode: None,
            tick_ms: 0,
            uptime: Duration::ZERO,
            idle: None,
            texts: &settings.texts,
            settings: &settings.remote,
            stations: SharedStations(&shared),
            fs: DirFs::new(dir.path()),
            connections: Vec::new(),
            heard: None,
            ring: &mut ring,
        };
        assert!(shared.db_is_free());
        // what the commands ask and change reaches the database of the program
        assert!(!cx.stations().exists("DL1ABC"));
        assert!(cx.stations_mut().add("DL1ABC"));
        cx.stations_mut().set_name("DL1ABC", "Hans");
        assert_eq!(cx.stations().name("DL1ABC"), "Hans");
        assert!(cx.ring());
        let _ = cx.text(TextKind::Info);
        assert!(shared.db_is_free());
        assert!(rang);
        assert_eq!(
            shared.with_db(|db| db.get("DL1ABC").map(|e| e.name.clone())),
            Some("Hans".to_string())
        );
    }
}
