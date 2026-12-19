//! The program's hooks of the core: the station database (incoming connects, station types,
//! names, passwords), the texts with their variables, remote commands, file transfers started
//! by the other station, and the settings of the sounds (the hooks ask for a sound with
//! `ProtocolIo::sound`; the window plays it).
//!
//! Everything the hooks share lives in [`Shared`]; the hooks run in the core thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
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

/// Text kinds (the ids of the stored texts).
pub mod text_kind {
    pub const GREETING: u8 = 0;
    pub const END: u8 = 1;
    pub const INFO: u8 = 2;
    pub const NEWS: u8 = 3;
}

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

    pub fn db(&self) -> MutexGuard<'_, StationDatabase> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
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

/// The global text of a kind (the settings' texts), with CR line ends as sent.
pub fn global_text(texts: &config::Texts, kind: u8) -> String {
    wire_text(&settings_text(texts, kind, i18n::language()))
}

/// The global text of a kind as the settings keep it (lines ending in LF). A greeting or
/// end that is not set is the program's in `language`: it follows the language of the
/// program until the user sets a text.
pub fn settings_text(texts: &config::Texts, kind: u8, language: i18n::Language) -> String {
    match texts.get(kind as usize) {
        Some(t) => t.to_string(),
        None => default_text(kind, language).unwrap_or_default(),
    }
}

/// The program's greeting and end (`//quit`) in `language`, lines ending in LF; None for
/// the other kinds, which are empty until set.
pub fn default_text(kind: u8, language: i18n::Language) -> Option<String> {
    let id = match kind {
        text_kind::GREETING => i18n::texts::DEFAULT_CONNECT_TEXT,
        text_kind::END => i18n::texts::DEFAULT_QUIT_TEXT,
        _ => return None,
    };
    // the catalog has them as they are sent
    Some(id.text_in(language).replace('\r', "\n"))
}

/// A text of the settings (lines ending in LF) with the line ends of packet radio (CR).
pub fn wire_text(s: &str) -> String {
    s.replace('\n', "\r")
}

/// The station's text of the kind (the entry of the call, else of the call
/// without SSID), after the global one if the entry says so or has none; "%N" is the station's
/// name from the database, else its call ("?" without connection), "%%" a percent sign, other
/// sequences stay; LF is dropped.
pub fn station_text(
    db: &stationdb::Repository,
    texts: &config::Texts,
    kind: u8,
    call: Option<&str>,
) -> String {
    let global = global_text(texts, kind);
    let s = match call.and_then(|c| db.text(c, kind)) {
        Some(t) if t.default_before => global + &t.text,
        Some(t) => t.text,
        None => global,
    };
    let name = match call {
        Some(c) => {
            let n = db.name(c);
            if n.is_empty() { c.to_string() } else { n.to_string() }
        }
        None => "?".to_string(),
    };
    expand_variables(&s, &name)
}

/// The variables of a text: "%N" is `name`, "%%" a percent sign, other sequences stay; LF is
/// dropped.
pub fn expand_variables(text: &str, name: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '%' => match chars.next() {
                None => out.push('%'),
                Some('n' | 'N') => out.push_str(name),
                Some('%') => out.push('%'),
                Some('\n') => out.push('%'),
                Some(o) => {
                    out.push('%');
                    out.push(o);
                }
            },
            '\n' => {}
            c => out.push(c),
        }
    }
    out
}

/// The sound settings: those of the station database, the global ones of the settings.
pub struct SoundSource<'a> {
    pub db: &'a Repository,
    pub sounds: &'a BTreeMap<String, config::Sound>,
    /// Where the default sounds are; a bare file name is taken from there.
    pub folder: &'a Path,
}

impl SoundSource<'_> {
    /// A stored WAV file: a bare name is in the folder of the default sounds; a missing file
    /// with the name of a default sound (e.g. in an old program folder) is the one of that
    /// folder.
    fn wav(&self, file: &str) -> PathBuf {
        if file.is_empty() {
            return PathBuf::new();
        }
        let p = PathBuf::from(file);
        let name = file.rsplit(['\\', '/']).next().unwrap_or(file);
        if name == file || (!p.exists() && services::sounds::default_wav(name).is_some()) {
            return self.folder.join(name);
        }
        p
    }
}

impl SoundSettingsSource for SoundSource<'_> {
    fn station(&self, call: &str, event: SoundEvent) -> Option<SoundSetting> {
        // an entry without a setting for the event: undefined, so the global setting applies
        let Some(s) = self.db.get(call)?.sound(event.id()) else {
            return Some(SoundSetting::default());
        };
        Some(SoundSetting {
            signal: SignalType::from_i32(s.signal as i32),
            wav_file: self.wav(&s.wav_file),
            announcement: AnnouncementType::from_i32(s.announcement as i32),
        })
    }

    fn global(&self, event: SoundEvent) -> SoundSetting {
        let name = config::SOUND_EVENTS
            .iter()
            .find(|(id, _)| *id == event.id())
            .map(|(_, n)| *n)
            .unwrap_or("");
        let Some(s) = self.sounds.get(name) else {
            return SoundSetting::default();
        };
        SoundSetting {
            signal: match s.signal {
                config::Signal::Undefined => SignalType::Undefined,
                config::Signal::Silence => SignalType::Silence,
                config::Signal::PcSpeaker => SignalType::PcSpeaker,
                config::Signal::Wave => SignalType::Wave,
            },
            wav_file: self.wav(&s.wav_file),
            announcement: match s.announcement {
                config::Announcement::Undefined => AnnouncementType::Undefined,
                config::Announcement::Silence => AnnouncementType::Silence,
                config::Announcement::Voice => AnnouncementType::Voice,
                config::Announcement::Cw => AnnouncementType::Cw,
            },
        }
    }
}

/// Length of the random string the BayCom answer hides in.
const BAYCOM_NOISE: usize = 67;

/// The characters of `password` at the 1-based `positions` (up to five, a 0
/// ends them), hidden at a random place in a random string of characters of the password and a
/// few others. Err if a position lies beyond the password. `random(n)` gives 0..n.
pub fn baycom_answer(
    positions: &[usize],
    password: &str,
    random: &mut dyn FnMut(usize) -> usize,
) -> Result<String, PasswordError> {
    // five positions at most (ZI: array[0..4])
    if positions.len() > 5 {
        return Err(PasswordError::TooManyPositions);
    }
    let pwd: Vec<char> = password.chars().collect();
    let mut answer = String::new();
    for &p in positions {
        if p == 0 {
            break;
        }
        let Some(&c) = pwd.get(p - 1) else {
            return Err(PasswordError::TooShort);
        };
        answer.push(c);
    }
    // the characters of the password and a few others, in a random order
    let mut charset: Vec<char> = Vec::new();
    for &c in &pwd {
        if !charset.contains(&c) {
            charset.push(c);
        }
    }
    let mut others: Vec<char> =
        (33u8..=126).map(char::from).filter(|c| !charset.contains(c)).collect();
    let keep = charset.len() / 3 + 2;
    while others.len() > keep {
        let i = random(others.len());
        others.remove(i);
    }
    charset.extend(others);
    let noise: Vec<char> = (0..BAYCOM_NOISE).map(|_| charset[random(charset.len())]).collect();
    let at = random(BAYCOM_NOISE) + 1;
    let mut out: String = noise[..at].iter().collect();
    out.push_str(&answer);
    out.extend(&noise[at..]);
    Ok(out)
}

/// 0..n from the system's random source.
pub fn os_random(n: usize) -> usize {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // no random source: the answer is still right, only less hidden
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        b[..4].copy_from_slice(&t.to_le_bytes());
    }
    (u64::from_le_bytes(b) % n.max(1) as u64) as usize
}

/// The answer to a password prompt: the password stored for the station and
/// the own call (its SSID dropped), of the kind asked for, else of the other kind; BayCom or
/// MD5 as the prompt says. None without password; Err: the BayCom prompt does not fit the
/// password.
pub fn password_answer(
    db: &StationDatabase,
    prompt: &PasswordPrompt,
    kind: PasswordKind,
    info: &ConnectionInfo,
    random: &mut dyn FnMut(usize) -> usize,
) -> Result<Option<String>, PasswordError> {
    let method = match prompt {
        PasswordPrompt::Baycom(_) => PasswordMethod::Baycom,
        PasswordPrompt::Md5(_) => PasswordMethod::Md5,
    };
    let kinds = match kind {
        PasswordKind::User => [stationdb::PasswordKind::User, stationdb::PasswordKind::Sysop],
        PasswordKind::Sysop => [stationdb::PasswordKind::Sysop, stationdb::PasswordKind::User],
    };
    let pwd = kinds
        .iter()
        .map(|&k| {
            db.password(&info.call, &info.my_call, k, method)
                .chars()
                .filter(|&c| c != '\r' && c != '\n')
                .collect::<String>()
        })
        .find(|p| !p.is_empty());
    let Some(pwd) = pwd else { return Ok(None) };
    match prompt {
        PasswordPrompt::Baycom(pos) => baycom_answer(pos, &pwd, random).map(Some),
        PasswordPrompt::Md5(challenge) => {
            Ok(Some(services::remote::md5_hex(&format!("{challenge}{pwd}"))))
        }
    }
}

/// The length of a DieBox password table.
const DIEBOX_TABLE: usize = 1620;

/// "Login: DD.MM.YY HH:MM" in a line of a DieBox: day, month, year, hour, minute of its last
/// occurrence.
pub fn parse_diebox_login(line: &[u8]) -> Option<[i64; 5]> {
    const KEY: &[u8] = b"Login: ";
    let num = |d: &[u8]| -> Option<i64> {
        d.iter().all(u8::is_ascii_digit).then(|| i64::from((d[0] - b'0') * 10 + (d[1] - b'0')))
    };
    (0..line.len()).rev().filter(|&i| line[i..].starts_with(KEY)).find_map(|i| {
        let t = line.get(i + KEY.len()..i + KEY.len() + 14)?;
        if t[2] != b'.' || t[5] != b'.' || t[8] != b' ' || t[11] != b':' {
            return None;
        }
        Some([num(&t[0..2])?, num(&t[3..5])?, num(&t[6..8])?, num(&t[9..11])?, num(&t[12..14])?])
    })
}

/// The five characters of the DieBox answer for a login at `time` (day, month, year, hour,
/// minute) from the password table `pwd` (1620 letters and digits).
pub fn diebox_characters(pwd: &[u8], time: [i64; 5]) -> [u8; 5] {
    let n = DIEBOX_TABLE as i64;
    let [day, month, year, hour, minute] = time;
    let year = year % 100;
    // five factors: the first digits 1..9 of the table from a place given by the minute
    let mut mul = [3i64, 5, 7, 9, 11];
    let start = (minute + 1) * n / 60;
    let mut i = 0;
    for j in start - 1..=n * 5 - 2 + start {
        let c = pwd[j.rem_euclid(n) as usize];
        if (b'1'..=b'9').contains(&c) {
            mul[i] = i64::from(c - b'0');
            i += 1;
            if i > 4 {
                break;
            }
        }
    }
    let y2 = year * year;
    let pos = [
        hour * mul[0]
            + minute * mul[1]
            + day * mul[2]
            + month * mul[3]
            + y2 * mul[4]
            + mul[2] * mul[3],
        hour * mul[1]
            + minute * mul[3]
            + day * mul[0]
            + month * mul[4]
            + y2 * mul[2]
            + mul[0] * mul[4],
        hour * mul[2]
            + minute * mul[0]
            + day * mul[4]
            + month * mul[1]
            + y2 * mul[3]
            + mul[1] * mul[2],
        hour * mul[3]
            + minute * mul[4]
            + day * mul[1]
            + month * mul[2]
            + y2 * mul[0]
            + mul[3] * mul[4],
        hour * mul[4]
            + minute * mul[2]
            + day * mul[3]
            + month * mul[0]
            + y2 * mul[1]
            + mul[0] * mul[2],
    ];
    pos.map(|p| {
        let p = if p > n { p % n + 1 } else { p };
        pwd[(p - 1) as usize]
    })
}

/// PasswordDieBox: a login line of a DieBox is answered with "PRIV" and the characters of the
/// password table stored for the station and the own call, hidden in 67 characters of the
/// table, for each kind of password that has one. Without a login line, the next lines are
/// looked at as long as the station has a user password of this kind.
pub fn diebox_login_answer(
    db: &StationDatabase,
    line: &[u8],
    info: &ConnectionInfo,
    random: &mut dyn FnMut(usize) -> usize,
) -> paxcore::DieboxLogin {
    let mut r = paxcore::DieboxLogin::default();
    let password = |kind| db.password(&info.call, &info.my_call, kind, PasswordMethod::Diebox);
    let Some(time) = parse_diebox_login(line) else {
        r.done = password(stationdb::PasswordKind::User).is_empty();
        return r;
    };
    r.done = true;
    let mut last: Option<(Vec<u8>, Vec<u8>, usize)> = None;
    for kind in stationdb::PasswordKind::ALL {
        let table = password(kind);
        if table.is_empty() {
            continue;
        }
        let pwd: Vec<u8> = table.bytes().filter(u8::is_ascii_alphanumeric).collect();
        if pwd.len() != DIEBOX_TABLE {
            r.messages.push(i18n::tr!(i18n::connection::NOT_LENGTH1620).to_string());
            continue;
        }
        // the same table again keeps the random text and its place
        let (noise, at) = match last.take() {
            Some((p, noise, at)) if p == pwd => (noise, at),
            _ => {
                let noise: Vec<u8> = (0..BAYCOM_NOISE).map(|_| pwd[random(DIEBOX_TABLE)]).collect();
                (noise, random(BAYCOM_NOISE))
            }
        };
        let mut t = noise[..at].to_vec();
        t.extend_from_slice(&diebox_characters(&pwd, time));
        t.extend_from_slice(&noise[at..]);
        r.responses.push(format!("PRIV {}", String::from_utf8_lossy(&t)));
        last = Some((pwd, noise, at));
    }
    r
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

/// Writes the snapshots of the station database on a thread of its own, so that a large
/// database does not hold up the core thread (K-16); of several waiting snapshots only the
/// newest is written.
#[derive(Default)]
struct Saver {
    tx: Option<std::sync::mpsc::Sender<stationdb::Snapshot>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Why the last snapshot could not be written: told with the next save.
    error: Arc<Mutex<Option<String>>>,
}

/// Writes `s`; the database counts as saved if it has not changed since.
fn write_snapshot(shared: &Shared, s: &stationdb::Snapshot) -> Result<(), String> {
    match s.write() {
        Ok(()) => {
            shared.db().saved(s);
            Ok(())
        }
        Err(e) => {
            shared.db().original_kept(s);
            Err(e.to_string())
        }
    }
}

impl Saver {
    /// Writes `s` on the thread (started now if there is none); without a thread here.
    fn write(&mut self, shared: &Arc<Shared>, s: stationdb::Snapshot) {
        if self.tx.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<stationdb::Snapshot>();
            let (db, error) = (shared.clone(), self.error.clone());
            let spawned =
                std::thread::Builder::new().name("paxon-stations".into()).spawn(move || {
                    while let Ok(mut s) = rx.recv() {
                        // only the newest of those waiting
                        while let Ok(newer) = rx.try_recv() {
                            s = newer;
                        }
                        let result = write_snapshot(&db, &s);
                        *error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
                    }
                });
            match spawned {
                Ok(t) => (self.tx, self.thread) = (Some(tx), Some(t)),
                Err(_) => {
                    let result = write_snapshot(shared, &s);
                    *self.error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
                    return;
                }
            }
        }
        if let Some(tx) = &self.tx
            && let Err(e) = tx.send(s)
        {
            self.tx = None;
            let result = write_snapshot(shared, &e.0);
            *self.error.lock().unwrap_or_else(|e| e.into_inner()) = result.err();
        }
    }

    /// Waits until what was given is written and ends the thread.
    fn finish(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    /// Why the last write failed, once.
    fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap_or_else(|e| e.into_inner()).take()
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
        let snapshot = {
            let db = self.shared.db();
            if end && db.is_dirty() && db.path().is_none() {
                return Err("no file".into());
            }
            db.snapshot()
        };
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
        let mut db = self.shared.db();
        // what has changed until now is in the stations told here
        db.take_changes();
        db.sorted().into_iter().cloned().collect()
    }

    fn station_changes(&self) -> Vec<(String, Option<paxcore::Station>)> {
        self.shared.db().take_changes()
    }

    fn put_station(&self, station: paxcore::Station) {
        self.shared.db().put(station);
    }

    fn delete_station(&self, call: &str) {
        self.shared.db().delete(call);
    }

    fn change_station(
        &self,
        call: &str,
        station: Option<paxcore::Station>,
        base: u64,
    ) -> Result<(), Box<Option<paxcore::Station>>> {
        let mut db = self.shared.db();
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
    }

    fn incoming(&self, call: &str) -> Option<IncomingConnect> {
        let db = self.shared.db();
        match db.lookup(call, true)?.incoming_connect {
            stationdb::IncomingConnect::Default => None,
            stationdb::IncomingConnect::Accept => Some(IncomingConnect::Accept),
            stationdb::IncomingConnect::Ignore => Some(IncomingConnect::Ignore),
            stationdb::IncomingConnect::Busy => Some(IncomingConnect::Busy),
        }
    }

    fn station_type(&self, call: &str) -> Option<StationType> {
        self.shared.db().station_type(call).map(core_station_type)
    }

    fn known_station(&self, call: &str) -> bool {
        self.shared.db().lookup(call, true).is_some()
    }

    /// The SID offers Didadit.
    fn sid_capabilities(&self) -> String {
        "D".into()
    }

    fn greeting(&self, info: &ConnectionInfo) -> Option<String> {
        let db = self.shared.db();
        let s = self.shared.settings();
        Some(station_text(&db, &s.texts, text_kind::GREETING, Some(&info.call)))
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
        password_answer(&self.shared.db(), prompt, kind, info, &mut os_random)
    }

    fn diebox_login(&self, line: &[u8], info: &ConnectionInfo) -> paxcore::DieboxLogin {
        diebox_login_answer(&self.shared.db(), line, info, &mut os_random)
    }

    fn device_detail(&self, detail: &devices::Detail) -> String {
        crate::ports::detail_text(detail)
    }

    fn line_watcher(&self, _info: &ConnectionInfo) -> Option<Box<dyn LineWatcher>> {
        Some(Box::new(crate::pgpcheck::PgpWatcher::new(self.shared.clone(), self.pgp_check)))
    }
}

/// The folder of the station database cannot be used: the program cannot start.
#[derive(Debug)]
pub struct DatabaseError {
    pub dir: PathBuf,
    pub source: std::io::Error,
}

impl std::fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.dir.display(), self.source)
    }
}

impl DatabaseError {
    /// The message for the user: a database written by a newer version of the program is
    /// named as such (it is not damaged and stays as it is), anything else with its error.
    pub fn message(&self) -> String {
        match stationdb::LoadError::newer_version(&self.source) {
            Some(version) => i18n::tr!(
                i18n::station_db::NEWER_VERSION,
                self.dir.join(stationdb::NATIVE_FILE).display().to_string(),
                version
            ),
            None => i18n::tr!(i18n::main::ERROR_DATABASE, self.to_string()),
        }
    }
}

impl std::error::Error for DatabaseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// The station database in the folder `Database` next to the settings file. Without one there
/// yet, the database of the earlier Paxon (Delphi) is imported once from `delphi_database` (a
/// copy of it is put into the folder first; the original stays unchanged). The check of
/// "Stationsdatenbank reparieren" runs afterwards, with its window (`app::start`).
///
/// Returns a note worth telling on the console, if any, and a message for the user (a damaged
/// file set aside, stations that could not be read or only in part).
pub fn open_station_database(
    data: Option<&Path>,
    delphi_database: Option<&Path>,
) -> Result<(StationDatabase, Option<String>, Option<String>), DatabaseError> {
    use i18n::{station_db as S, tr};
    let Some(data) = data else {
        return Ok((StationDatabase::new(), None, None));
    };
    let dir = data.join("Database");
    let native = dir.join(stationdb::NATIVE_FILE);
    let legacy = dir.join(stationdb::LEGACY_FILE);
    let mut note = None;
    if !native.exists()
        && !legacy.exists()
        && let Some(src) = delphi_database.filter(|p| p.is_file())
        && let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(src, &legacy))
    {
        note = Some(format!("{}: {e}", src.display()));
    }
    match StationDatabase::open_or_import(&dir, &mut |_, _| {}) {
        Ok((db, outcome)) => {
            let mut report = None;
            let n = match outcome {
                stationdb::OpenOutcome::Imported(r) => {
                    report = import_damaged_report(&legacy, &r);
                    Some(format!("station database imported: {} stations", db.len()))
                }
                stationdb::OpenOutcome::Damaged { file, backup, error } => {
                    report = Some(tr!(
                        S::DATABASE_SAVED,
                        file.display().to_string(),
                        backup.display().to_string()
                    ));
                    Some(format!(
                        "station database damaged ({error}), kept as {}",
                        backup.display()
                    ))
                }
                stationdb::OpenOutcome::Loaded => {
                    report = skipped_report(&native, db.skipped_stations());
                    None
                }
                stationdb::OpenOutcome::New => None,
            };
            let mut note = note.or(n);
            // entries of one station (old and new form of the SSID) merged: for the log
            let merged = db.merged_stations();
            if !merged.is_empty() {
                let list: Vec<String> = merged.iter().map(|m| m.to_string()).collect();
                let text = format!("station database: {}", list.join(", "));
                note = Some(note.map_or(text.clone(), |n| format!("{n}; {text}")));
            }
            Ok((db, note, report))
        }
        // no database: the program cannot start
        Err(source) => Err(DatabaseError { dir, source }),
    }
}

/// Most stations a report lists by name.
const REPORT_STATIONS: usize = 20;

/// The message about the stations an import could read only in part, with the error of each;
/// `None` if all were read.
pub fn import_damaged_report(
    file: &Path,
    report: &stationdb::legacy::ImportReport,
) -> Option<String> {
    if report.damaged.is_empty() {
        return None;
    }
    let mut lines: Vec<String> =
        report.damaged.iter().take(REPORT_STATIONS).map(|(c, e)| format!("{c} ({e})")).collect();
    if report.damaged.len() > REPORT_STATIONS {
        lines.push("…".into());
    }
    Some(i18n::tr!(i18n::station_db::IMPORT_DAMAGED, file.display().to_string(), lines.join("\r")))
}

/// The message about the stations of the native file that could not be read, with the error
/// of each; `None` if all were read.
pub fn skipped_report(file: &Path, skipped: &[stationdb::SkippedStation]) -> Option<String> {
    use i18n::{station_db as S, tr};
    if skipped.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = skipped
        .iter()
        .take(REPORT_STATIONS)
        .map(|s| {
            // without a readable callsign: its place in the file
            let name = if s.call.is_empty() {
                tr!(S::STATION_NUMBER, s.index + 1)
            } else {
                s.call.clone()
            };
            format!("{name} ({})", s.error)
        })
        .collect();
    if skipped.len() > REPORT_STATIONS {
        lines.push("…".into());
    }
    Some(tr!(S::STATIONS_SKIPPED, file.display().to_string(), lines.join("\r")))
}

/// Where the earlier Paxon (Delphi) keeps its station database:
/// `%APPDATA%\Ulf Haueisen\Paxon\Database\Stations.pxd`. Windows only.
pub fn delphi_database_path() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    dirs::config_dir()
        .map(|d| d.join("Ulf Haueisen").join("Paxon").join("Database").join(stationdb::LEGACY_FILE))
}

#[cfg(test)]
mod diebox_tests;
#[cfg(test)]
mod tests;
