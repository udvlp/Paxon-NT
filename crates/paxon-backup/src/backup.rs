//! Backups (File › Backup, `paxon-core --backup`): the settings of the core and the window, the
//! station database, the messages of PaxNet's mailbox, the user's own sounds and, if asked for, the
//! text of the channels in one ZIP file, to be put back on this computer or another one; and the
//! diagnosis package.
//!
//! What must not lie about in the open is taken out of the files (the passwords of the
//! stations and devices) or left out (the keys of the clients and of the relay, the
//! favourites of the core switcher, which hold keys). With a password for the backup it is all
//! in there too, encrypted: `secrets.bin`, an archive of its own of the files as they are
//! (AES-256-GCM, the key from the password with PBKDF2).
//!
//! The files change places only while no core uses them: the window puts what was chosen
//! beside the settings ([`stage`]) and ends with its core; the next start puts it in place
//! before it reads anything ([`apply_staged`]). What was there is kept as a backup in
//! `Backups` first.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use config::Config;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use stationdb::StationDatabase;

use crate::archive;
use paxon_base::paths::{clients_path, convers_path, mailbox_path, sibling, text_buffers};
use paxon_base::private::{create_private, open_private, write_private};
use paxon_base::{log, version};
use paxon_link::folder::FolderLock;
use paxon_link::link::Favorites;
use paxon_link::relay::key::identity_path;

/// The format of the backups; one of a newer format is not read.
const FORMAT: u32 = 1;
/// The most a backup may hold, unpacked.
const MAX_SIZE: usize = 512 << 20;
/// The largest of the user's own sound files that go along.
const MAX_SOUND: u64 = 20 << 20;

/// The folder of the backups made before one is put back.
pub const FOLDER: &str = "Backups";

const MANIFEST: &str = "paxon-backup.toml";
const SECRETS: &str = "secrets.bin";
const CORE: &str = "settings/paxon.toml";
const CLIENT: &str = "settings/client.toml";
const CLIENT_STATE: &str = "settings/client.state.toml";
const CONVERS: &str = "settings/convers.toml";
const FAVORITES: &str = "settings/cores.toml";
const SOUNDS: &str = "settings/Sound/";
const STATIONS: &str = "stations/Stations.json";
const STATION_KEYS: &str = "stations/Station Keys/";
const JOURNALS: &str = "texts/";
const MAILBOX: &str = "mailbox/";
const MAIL_USERS: &str = "mailbox/users.toml";
const MAILS: &str = "mailbox/mail/";
const CLIENTS: &str = "keys/clients.toml";
const RELAY: &str = "keys/relay.key";

/// How the passwords and keys are in a backup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Secrets {
    /// Left out.
    #[default]
    None,
    /// In there with a password.
    Encrypted,
    /// In the files as they are (the backups made before one is put back, which stay in the
    /// folder of the settings).
    Plain,
}

/// What a backup says of itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    /// The program that made it.
    pub version: String,
    /// When (`2026-12-24T14:35:11`, local time).
    pub made: String,
    /// The operating system it was made on (`windows`, `linux`, `macos`).
    #[serde(default)]
    pub system: String,
    #[serde(default)]
    pub secrets: Secrets,
}

/// What goes into a backup besides the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct With {
    /// The text of the channels.
    pub journals: bool,
    /// The messages of the mailbox.
    pub mails: bool,
}

/// What to put back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    /// The settings of the core and the window, the user's own sounds.
    pub settings: bool,
    /// The station database.
    pub stations: bool,
    /// The text of the channels.
    pub journals: bool,
    /// The messages of the mailbox, in place of those there are.
    pub mails: bool,
    /// The keys of the clients and the core's name at the relay: only for the core that takes
    /// the place of the old one, for two with the same key disturb each other there.
    pub keys: bool,
}

/// What a backup holds, for the user to look at.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// The settings are there.
    pub settings: bool,
    /// The own callsigns.
    pub calls: Vec<String>,
    pub devices: usize,
    /// The stations of the database; None: it is not there.
    pub stations: Option<usize>,
    /// The channels with text.
    pub journals: usize,
    /// The messages of the mailbox; None: it is not there.
    pub mails: Option<usize>,
    /// The keys for other computers.
    pub keys: bool,
}

/// Why a file cannot be put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// No backup of Paxon.
    NoBackup,
    /// Made by a newer version (which).
    Newer(String),
    /// Something in it cannot be read.
    Damaged(String),
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Problem::NoBackup => write!(f, "no backup of Paxon"),
            Problem::Newer(v) => write!(f, "made by a newer Paxon ({v})"),
            Problem::Damaged(e) => write!(f, "{e}"),
        }
    }
}

/// A backup read.
#[derive(Clone, Debug)]
pub struct Backup {
    pub manifest: Manifest,
    files: BTreeMap<String, Vec<u8>>,
}

// Making one ----------------------------------------------------------------------------------

/// The backup of the settings file `settings` and what belongs to it; `password`: with the
/// passwords and keys, encrypted with it.
pub fn make(settings: &Path, with: With, password: Option<&str>) -> Result<Vec<u8>, String> {
    let whole = collect(settings, with)?;
    if !whole.contains_key(CORE) {
        return Err(format!("{}: no settings there", settings.display()));
    }
    let mut files = whole.clone();
    let mut hidden = BTreeMap::new();
    for (name, data) in whole {
        let open = match name.as_str() {
            FAVORITES | CLIENTS | RELAY => None,
            CORE => Some(without_passwords(&data)?),
            STATIONS => Some(stations_without_passwords(&data)?),
            _ => continue,
        };
        if open.as_ref() == Some(&data) {
            continue;
        }
        match open {
            Some(o) => files.insert(name.clone(), o),
            None => files.remove(&name),
        };
        hidden.insert(name, data);
    }
    let mut secrets = Secrets::None;
    if let Some(password) = password.filter(|p| !p.is_empty()) {
        files.insert(SECRETS.into(), seal(&packed(&hidden)?, password)?);
        secrets = Secrets::Encrypted;
    }
    written(files, secrets)
}

/// Writes a backup or a diagnosis package to the file the user has named, for its user only.
pub fn save(path: &Path, zip: &[u8]) -> io::Result<()> {
    use io::Write;
    let mut f = open_private(path, true)?;
    f.write_all(zip)?;
    f.sync_all()
}

/// The files as an archive with its manifest.
fn written(mut files: BTreeMap<String, Vec<u8>>, secrets: Secrets) -> Result<Vec<u8>, String> {
    let manifest = Manifest {
        format: FORMAT,
        version: version::RELEASE.into(),
        made: now().to_string(),
        system: std::env::consts::OS.into(),
        secrets,
    };
    let text = toml::to_string(&manifest).map_err(|e| e.to_string())?;
    files.insert(MANIFEST.into(), text.into_bytes());
    packed(&files)
}

/// The local time, in seconds.
fn now() -> jiff::civil::DateTime {
    let t = jiff::ZonedDateTime::now().datetime();
    t.with().subsec_nanosecond(0).build().unwrap_or(t)
}

fn packed(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    let mut w = archive::Writer::new(now());
    for (name, data) in files {
        w.add(name, data).ok_or_else(|| format!("{name}: too large for the backup"))?;
    }
    w.finish().ok_or_else(|| "too large for a backup".into())
}

/// Everything a backup may hold, as it is on disk, by its name in there.
fn collect(settings: &Path, with: With) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let data = folder(settings);
    let mut files = BTreeMap::new();
    for (name, path) in single_files(settings) {
        if let Some(bytes) = read(&path)? {
            files.insert(name.to_string(), bytes);
        }
    }
    let sounds = data.join("Sound");
    for (name, path) in files_in(&sounds, true) {
        // (those supplied with the program are there anyway)
        let supplied = |n: &str| {
            services::sounds::default_wav(n).is_some()
                || services::sounds::DEFAULT_SCHEMES.iter().any(|(s, _)| *s == n)
        };
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= MAX_SOUND);
        if !supplied(name.rsplit('/').next().unwrap_or(&name))
            && small
            && let Some(bytes) = read(&path)?
        {
            files.insert(format!("{SOUNDS}{name}"), bytes);
        }
    }
    for (name, path) in files_in(&data.join("Station Keys"), true) {
        if !name.ends_with(".lock")
            && let Some(bytes) = read(&path)?
        {
            files.insert(format!("{STATION_KEYS}{name}"), bytes);
        }
    }
    if with.journals {
        for (name, path) in files_in(&text_buffers(&data), false) {
            if is_journal(&name)
                && let Some(bytes) = read(&path)?
            {
                files.insert(format!("{JOURNALS}{name}"), bytes);
            }
        }
    }
    if with.mails {
        let folder = mailbox_path(settings);
        if let Some(bytes) = read(&folder.join("users.toml"))? {
            files.insert(MAIL_USERS.into(), bytes);
        }
        for (name, path) in files_in(&folder.join("mail"), true) {
            // (one that is tidied away meanwhile is none any more)
            if is_mail(&name)
                && let Some(bytes) = read(&path)?
            {
                files.insert(format!("{MAILS}{name}"), bytes);
            }
        }
    }
    Ok(files)
}

/// Whether the settings file has a mailbox beside it.
pub fn has_mails(settings: &Path) -> bool {
    mailbox_path(settings).is_dir()
}

/// The file of a message, in the folder of its board or station.
fn is_mail(name: &str) -> bool {
    name.split_once('/').is_some_and(|(place, file)| {
        let number = file.strip_suffix(".msg").unwrap_or_default();
        mailbox::is_place(place) && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The single files of a backup and where they belong.
fn single_files(settings: &Path) -> [(&'static str, PathBuf); 8] {
    [
        (CORE, settings.to_path_buf()),
        (CLIENT, config::store::client_path(settings)),
        (CLIENT_STATE, config::store::client_state_path(settings)),
        (CONVERS, convers_path(settings)),
        (FAVORITES, Favorites::path(settings)),
        (STATIONS, folder(settings).join("Database").join(stationdb::NATIVE_FILE)),
        (CLIENTS, clients_path(settings)),
        (RELAY, identity_path(settings)),
    ]
}

/// The folder of the settings file, where the data of the program is.
fn folder(settings: &Path) -> PathBuf {
    match settings.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// The text of a channel, or the input lines of one.
fn is_journal(name: &str) -> bool {
    (name.starts_with("Journal") && name.ends_with(".pxj"))
        || (name.starts_with("Input") && name.ends_with(".txt"))
}

/// None: there is no such file.
fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The files of a folder, with `/` in their names, and of the folders in it if `deep`. Links
/// are not followed; names that no backup may hold are passed over.
fn files_in(folder: &Path, deep: bool) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
        let Ok(kind) = e.file_type() else { continue };
        if name.contains(['\\', ':']) {
            continue;
        }
        if kind.is_file() {
            found.push((name, e.path()));
        } else if kind.is_dir() && deep {
            let inside = files_in(&e.path(), false);
            found.extend(inside.into_iter().map(|(n, p)| (format!("{name}/{n}"), p)));
        }
    }
    found
}

/// The key of the lines of those who may log in at a user access, each with a password.
const USERS: &str = "users";

/// The settings with the passwords of the devices empty, and the access lines to other cores,
/// which hold keys; as they were if they have none.
fn without_passwords(settings: &[u8]) -> Result<Vec<u8>, String> {
    /// Every password in `v` (all of them, not only the first).
    fn clear(v: &mut toml::Value) -> bool {
        let mut any = false;
        match v {
            toml::Value::Table(t) => {
                for (key, v) in t.iter_mut() {
                    match v {
                        toml::Value::String(s) if key.contains("password") || key == "access" => {
                            any |= !s.is_empty();
                            s.clear();
                        }
                        // (the user access: callsign and password)
                        toml::Value::Array(lines) if key == USERS => {
                            for l in lines {
                                let Some(line) = l.as_str() else { continue };
                                let call = line.split_whitespace().next().unwrap_or_default();
                                if call != line {
                                    *l = toml::Value::String(call.to_string());
                                    any = true;
                                }
                            }
                        }
                        v => any |= clear(v),
                    }
                }
            }
            toml::Value::Array(a) => {
                for v in a {
                    any |= clear(v);
                }
            }
            _ => {}
        }
        any
    }
    let text = std::str::from_utf8(settings).map_err(|e| e.to_string())?;
    let table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut value = toml::Value::Table(table);
    if !clear(&mut value) {
        return Ok(settings.to_vec());
    }
    toml::to_string_pretty(&value).map(String::into_bytes).map_err(|e| e.to_string())
}

/// The station database without passwords; as it was if it has none.
fn stations_without_passwords(json: &[u8]) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(json).map_err(|e| e.to_string())?;
    let mut data: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut any = false;
    if let Some(stations) = data.get_mut("stations").and_then(|s| s.as_array_mut()) {
        for s in stations.iter_mut().filter_map(|s| s.as_object_mut()) {
            any |=
                s.remove("passwords").is_some_and(|p| p.as_array().is_none_or(|p| !p.is_empty()));
        }
    }
    if !any {
        return Ok(json.to_vec());
    }
    serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())
}

// The passwords and keys ----------------------------------------------------------------------

const MAGIC: &[u8; 8] = b"PAXSEC1\n";
const SALT: usize = 16;
const NONCE: usize = 12;
/// How often the password is hashed; a backup tells its own number.
const ROUNDS: u32 = 600_000;
const MAX_ROUNDS: u32 = 10_000_000;

fn key_of(password: &str, salt: &[u8], rounds: NonZeroU32) -> Option<LessSafeKey> {
    let mut key = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, rounds, salt, password.as_bytes(), &mut key);
    Some(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).ok()?))
}

fn seal(data: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let mut random = [0; SALT + NONCE];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let (salt, nonce) = random.split_at(SALT);
    let rounds = NonZeroU32::new(ROUNDS).unwrap_or(NonZeroU32::MIN);
    let nonce: [u8; NONCE] = nonce.try_into().map_err(|_| "no nonce")?;
    let head = [&MAGIC[..], &ROUNDS.to_le_bytes(), &random].concat();
    let mut sealed = data.to_vec();
    key_of(password, salt, rounds)
        .and_then(|k| {
            let nonce = Nonce::assume_unique_for_key(nonce);
            k.seal_in_place_append_tag(nonce, Aad::from(&head), &mut sealed).ok()
        })
        .ok_or("the passwords and keys were not encrypted")?;
    Ok([head, sealed].concat())
}

/// None: another password, or damaged.
fn open(sealed: &[u8], password: &str) -> Option<Vec<u8>> {
    let (head, data) = sealed.split_at_checked(MAGIC.len() + 4 + SALT + NONCE)?;
    let rest = head.strip_prefix(MAGIC)?;
    let (rounds, random) = rest.split_at(4);
    let rounds = u32::from_le_bytes(rounds.try_into().ok()?);
    let rounds = NonZeroU32::new(rounds).filter(|r| r.get() <= MAX_ROUNDS)?;
    let (salt, nonce) = random.split_at(SALT);
    let nonce = Nonce::assume_unique_for_key(nonce.try_into().ok()?);
    let mut data = data.to_vec();
    let key = key_of(password, salt, rounds)?;
    let n = key.open_in_place(nonce, Aad::from(head), &mut data).ok()?.len();
    data.truncate(n);
    Some(data)
}

// Putting it back -----------------------------------------------------------------------------

impl Backup {
    /// Reads the backup `bytes`; everything in it that will be put back can be read then.
    pub fn read(bytes: &[u8]) -> Result<Backup, Problem> {
        let mut files = archive::unpack(bytes, MAX_SIZE).map_err(|_| Problem::NoBackup)?;
        let manifest = files.remove(MANIFEST).ok_or(Problem::NoBackup)?;
        let table: toml::Table = std::str::from_utf8(&manifest)
            .ok()
            .and_then(|t| toml::from_str(t).ok())
            .ok_or(Problem::NoBackup)?;
        // (a newer format may tell other things)
        let format = table.get("format").and_then(toml::Value::as_integer).unwrap_or(0);
        if format > i64::from(FORMAT) {
            let v = table.get("version").and_then(|v| v.as_str()).unwrap_or("?");
            return Err(Problem::Newer(v.into()));
        }
        let manifest: Manifest = table.try_into().map_err(|_| Problem::NoBackup)?;
        let b = Backup { manifest, files };
        b.check()?;
        Ok(b)
    }

    fn check(&self) -> Result<(), Problem> {
        let newer = |v: String| Problem::Newer(format!("{}, {v}", self.manifest.version));
        if let Some(text) = self.text(CORE)? {
            let c = Config::from_toml_tolerant(text);
            c.map_err(|e| Problem::Damaged(e.to_string()))?;
            // (read as far as it goes otherwise, and what is not known would be lost)
            let format = toml::from_str::<toml::Table>(text).ok();
            let format = format.and_then(|t| t.get("version")?.as_integer()).unwrap_or(0);
            if format > i64::from(config::CURRENT_VERSION) {
                return Err(newer(format!("paxon.toml: {format}")));
            }
        }
        for name in [CLIENT, CLIENT_STATE, CONVERS, FAVORITES, CLIENTS] {
            if let Some(text) = self.text(name)? {
                toml::from_str::<toml::Table>(text)
                    .map_err(|e| Problem::Damaged(format!("{name}: {}", e.message())))?;
            }
        }
        if let Some(text) = self.text(STATIONS)? {
            StationDatabase::parse_json(text).map_err(
                |e| match stationdb::LoadError::newer_version(&io::Error::from(e)) {
                    Some(v) => newer(format!("Stations.json: {v}")),
                    None => Problem::Damaged(STATIONS.into()),
                },
            )?;
        }
        Ok(())
    }

    fn text(&self, name: &str) -> Result<Option<&str>, Problem> {
        let Some(bytes) = self.files.get(name) else { return Ok(None) };
        std::str::from_utf8(bytes).map(Some).map_err(|e| Problem::Damaged(format!("{name}: {e}")))
    }

    /// The passwords and keys wait for the password of the backup.
    pub fn locked(&self) -> bool {
        self.files.contains_key(SECRETS)
    }

    /// Takes the passwords and keys out with `password`; false: it is not this one.
    pub fn unlock(&mut self, password: &str) -> bool {
        let Some(sealed) = self.files.get(SECRETS) else { return true };
        let inside = open(sealed, password).and_then(|z| archive::unpack(&z, MAX_SIZE).ok());
        let Some(inside) = inside else { return false };
        let mut all = self.clone();
        all.files.remove(SECRETS);
        all.files.extend(inside);
        all.manifest.secrets = Secrets::Plain;
        if all.check().is_err() {
            return false;
        }
        *self = all;
        true
    }

    pub fn summary(&self) -> Summary {
        let config =
            self.text(CORE).ok().flatten().and_then(|t| Config::from_toml_tolerant(t).ok());
        let stations = self.text(STATIONS).ok().flatten();
        let stations = stations.and_then(|t| StationDatabase::parse_json(t).ok()).map(|d| d.len());
        let config = config.map(|c| c.value);
        Summary {
            settings: config.is_some(),
            calls: config
                .iter()
                .flat_map(|c| &c.my_calls)
                .map(|m| m.call.clone())
                .filter(|c| !c.is_empty())
                .collect(),
            devices: config.map_or(0, |c| c.devices.len()),
            stations,
            journals: self.files.keys().filter(|n| n.ends_with(".pxj")).count(),
            mails: self
                .has(MAILBOX)
                .then(|| self.files.keys().filter(|n| n.starts_with(MAILS)).count()),
            keys: self.files.contains_key(CLIENTS) || self.files.contains_key(RELAY),
        }
    }

    /// Whether there is a file whose name begins so.
    fn has(&self, start: &str) -> bool {
        self.files.keys().any(|n| n.starts_with(start))
    }

    /// Only what is chosen; what is still encrypted is left out.
    fn only(&self, choice: Choice) -> Backup {
        let wanted = |name: &str| match name.split_once('/').map(|n| n.0) {
            Some("settings") => choice.settings,
            Some("stations") => choice.stations,
            Some("texts") => choice.journals,
            Some("mailbox") => choice.mails,
            Some("keys") => choice.keys,
            _ => false,
        };
        let mut manifest = self.manifest.clone();
        if self.locked() {
            manifest.secrets = Secrets::None;
        }
        let files = self.files.iter().filter(|(n, _)| wanted(n));
        Backup { manifest, files: files.map(|(n, d)| (n.clone(), d.clone())).collect() }
    }
}

/// The file with what is to be put in place at the next start.
fn staged_path(settings: &Path) -> PathBuf {
    sibling(settings, "restore.zip")
}

/// Puts what is `chosen` of `backup` beside the settings, for the next start
/// ([`apply_staged`]).
pub fn stage(settings: &Path, backup: &Backup, choice: Choice) -> Result<(), String> {
    let b = backup.only(choice);
    let mut files = b.files;
    let text = toml::to_string(&b.manifest).map_err(|e| e.to_string())?;
    files.insert(MANIFEST.into(), text.into_bytes());
    let path = staged_path(settings);
    write_private(&path, &packed(&files)?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether something is to be put in place at the next start.
pub fn staged(settings: &Path) -> bool {
    staged_path(settings).is_file()
}

/// Not after all: nothing is put in place at the next start.
pub fn unstage(settings: &Path) {
    let _ = std::fs::remove_file(staged_path(settings));
}

/// Puts in place what [`stage`] has left, if anything: the backup made before of what was
/// there, or why it was not put back (`put_in_place`). Waits up to `wait` for the core before
/// to end. For a program that has not read its settings yet.
pub fn apply_staged(settings: &Path, wait: Duration) -> Option<Result<PathBuf, String>> {
    let path = staged_path(settings);
    if !path.is_file() {
        return None;
    }
    let until = Instant::now() + wait;
    let lock = loop {
        match FolderLock::take(settings) {
            Ok(l) => break Ok(l),
            Err(_) if Instant::now() < until => std::thread::sleep(Duration::from_millis(200)),
            Err(e) => break Err(e.to_string()),
        }
    };
    // (another program of these settings has done it meanwhile)
    if !path.is_file() {
        return None;
    }
    let done = lock.and_then(|_lock| {
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let b = Backup::read(&bytes).map_err(|e| e.to_string())?;
        put_in_place(settings, &b)
    });
    // once: what failed would fail again
    unstage(settings);
    match &done {
        Ok(kept) => log::info(format_args!("backup restored; before: {}", kept.display())),
        Err(e) => log::error(format_args!("the backup was not restored: {e}")),
    }
    Some(done)
}

/// Puts what is chosen of `backup` in place at once, for `--restore`; no core may use the
/// folder.
pub fn restore(settings: &Path, backup: &Backup, choice: Choice) -> Result<PathBuf, String> {
    let _lock = FolderLock::take(settings).map_err(|e| e.to_string())?;
    put_in_place(settings, &backup.only(choice))
}

/// Writes the files of `backup`, after a backup of what there is; its file. All are written
/// beside those they replace first, so that a full disk changes nothing; an error after that
/// names the backup of what was there.
fn put_in_place(settings: &Path, backup: &Backup) -> Result<PathBuf, String> {
    let with = With { journals: backup.has(JOURNALS), mails: backup.has(MAILBOX) };
    let kept = keep(settings, with)?;
    let data = folder(settings);
    let failed = |p: &Path, e: io::Error| format!("{}: {e}", p.display());
    let mut new = NewFiles(Vec::new());
    let single = single_files(settings);
    for (name, bytes) in &backup.files {
        let path = if let Some((_, path)) = single.iter().find(|(n, _)| n == name) {
            path.clone()
        } else if let Some(n) = name.strip_prefix(SOUNDS) {
            data.join("Sound").join(n)
        } else if let Some(n) = name.strip_prefix(STATION_KEYS) {
            data.join("Station Keys").join(n)
        } else if let Some(n) = name.strip_prefix(JOURNALS).filter(|n| is_journal(n)) {
            text_buffers(&data).join(n)
        } else if name == MAIL_USERS {
            mailbox_path(settings).join("users.toml")
        } else if let Some(n) = name.strip_prefix(MAILS).filter(|n| is_mail(n)) {
            mailbox_path(settings).join("mail").join(n)
        } else {
            continue;
        };
        let without = backup.manifest.secrets == Secrets::None;
        let bytes = match name.as_str() {
            CORE => core_settings(bytes, &path, without),
            STATIONS if without => with_known_passwords(bytes, &path),
            _ => bytes.clone(),
        };
        new.write(&path, &bytes).map_err(|e| failed(&path, e))?;
    }
    let exchange = || {
        if backup.files.contains_key(CORE) {
            // the links kept at the last end are those of the settings before
            let state = config::store::state_path(settings);
            match std::fs::remove_file(&state) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(failed(&state, e)),
                _ => {}
            }
        }
        for (beside, path) in &new.0 {
            std::fs::rename(beside, path).map_err(|e| failed(path, e))?;
        }
        // the texts of now go: those of the backup are others, also for the channels it has none
        // of; so do the messages
        let mut old = Vec::new();
        if with.journals {
            old = files_in(&text_buffers(&data), false);
            old.retain(|(name, _)| is_journal(name));
        }
        if with.mails {
            let mails = files_in(&mailbox_path(settings).join("mail"), true);
            old.extend(mails.into_iter().filter(|(name, _)| is_mail(name)));
        }
        let new: BTreeSet<&PathBuf> = new.0.iter().map(|(_, p)| p).collect();
        for (_, path) in old.iter().filter(|(_, p)| !new.contains(p)) {
            std::fs::remove_file(path).map_err(|e| failed(path, e))?;
        }
        Ok(())
    };
    exchange().map_err(|e| {
        format!(
            "{e}; the files may be those of the backup in part, what was there before is in {}",
            kept.display()
        )
    })?;
    Ok(kept)
}

/// Files written beside those they are to replace, and those; what is left of them goes.
struct NewFiles(Vec<(PathBuf, PathBuf)>);

impl Drop for NewFiles {
    fn drop(&mut self) {
        for (beside, _) in &self.0 {
            let _ = std::fs::remove_file(beside);
        }
    }
}

/// A backup of all there is now, in [`FOLDER`], with the passwords and keys as they are (it
/// stays where they are anyway).
fn keep(settings: &Path, with: With) -> Result<PathBuf, String> {
    let dir = folder(settings).join(FOLDER);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let at = now().strftime("%Y-%m-%d %H.%M.%S").to_string();
    // (a new computer has no settings yet, perhaps nothing at all)
    let zip = written(collect(settings, with)?, Secrets::Plain)?;
    let mut path = dir.join(format!("Before restore {at}.zip"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("Before restore {at} ({n}).zip"));
        n += 1;
    }
    write_private(&path, &zip).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Makes the folder and those above it that are not there.
fn make_folder(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(above) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        make_folder(above)?;
    }
    std::fs::create_dir(dir)?;
    // (root puts it back for the account of the service)
    #[cfg(unix)]
    config::store::keep_owner(&std::fs::File::open(dir)?, &dir.join(".."))?;
    Ok(())
}

impl NewFiles {
    /// Writes the file that is to replace `path`, for its user only, with the rights of the one
    /// it replaces.
    fn write(&mut self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        use io::Write;
        if let Some(dir) = path.parent() {
            make_folder(dir)?;
        }
        let mut beside = path.as_os_str().to_owned();
        beside.push(".restored");
        let beside = PathBuf::from(beside);
        let mut f = create_private(&beside)?;
        self.0.push((beside, path.to_path_buf()));
        #[cfg(unix)]
        if let Ok(m) = std::fs::metadata(path) {
            f.set_permissions(m.permissions())?;
        }
        config::store::keep_owner(&f, path)?;
        f.write_all(bytes)?;
        f.sync_all()
    }
}

/// The core's settings of a backup for this computer: folders that are none here (of another
/// system) are the usual ones. `without`: the passwords were left out; those the settings
/// `path` have now for the same devices stay.
fn core_settings(bytes: &[u8], path: &Path, without: bool) -> Vec<u8> {
    let parsed = std::str::from_utf8(bytes).ok().and_then(|t| toml::from_str(t).ok());
    let Some(mut table): Option<toml::Table> = parsed else { return bytes.to_vec() };
    let mut changed = false;
    if let Some(files) = table.get_mut("files").and_then(|f| f.as_table_mut()) {
        for name in ["receive", "remote"] {
            if let Some(toml::Value::String(f)) = files.get_mut(name)
                && !f.trim().is_empty()
                && !Path::new(f.trim()).is_absolute()
            {
                f.clear();
                changed = true;
            }
        }
    }
    let now = std::fs::read_to_string(path).ok().filter(|_| without);
    let now: Option<toml::Table> = now.and_then(|t| toml::from_str(&t).ok());
    let list = |t: &toml::Table| t.get("devices").and_then(|d| d.as_array()).cloned();
    let now = now.as_ref().and_then(list).unwrap_or_default();
    let mut devices = list(&table).unwrap_or_default();
    for d in devices.iter_mut().filter_map(|d| d.as_table_mut()) {
        if let Some(users) = users_with_passwords(d, &now) {
            d.insert(USERS.into(), users);
            changed = true;
        }
        let same = |n: &&toml::Table, keys: &[&str]| keys.iter().all(|k| n.get(*k) == d.get(*k));
        let known: Vec<&toml::Table> = now
            .iter()
            .filter_map(|n| n.as_table())
            .filter(|n| same(n, &["type", "host", "port", "user"]))
            .collect();
        // (ports of two other cores may have the same name there)
        let known = known.iter().copied().find(|n| same(n, &["name"])).or(known.first().copied());
        // (the sysop's is that of PaxNet, the access line that of the port of another core)
        for name in ["password", "sysop_password", "access"] {
            let password = known.and_then(|n| n.get(name)).filter(|p| p.as_str() != Some(""));
            if let Some(p) = password
                && d.get(name).is_some_and(|p| p.as_str() == Some(""))
            {
                d.insert(name.into(), p.clone());
                changed = true;
            }
        }
    }
    if !changed {
        return bytes.to_vec();
    }
    if !devices.is_empty() {
        table.insert("devices".into(), toml::Value::Array(devices));
    }
    toml::to_string_pretty(&table).map_or_else(|_| bytes.to_vec(), String::into_bytes)
}

/// The lines of those who may log in at the user access `d` of a backup without passwords, with
/// the passwords the devices `now` have for the same callsigns; None: none of them has one.
fn users_with_passwords(d: &toml::Table, now: &[toml::Value]) -> Option<toml::Value> {
    let lines = |t: &toml::Table| t.get(USERS).and_then(|u| u.as_array()).cloned();
    let access = now.iter().filter_map(|n| n.as_table()).filter(|n| n.get("type") == d.get("type"));
    let known: Vec<toml::Value> = access.filter_map(lines).flatten().collect();
    let call = |l: &toml::Value| {
        let call = l.as_str().and_then(|l| l.split_whitespace().next());
        call.map(str::to_ascii_uppercase)
    };
    let mut users = lines(d)?;
    let mut any = false;
    for l in users.iter_mut().filter(|l| l.as_str().is_some_and(|l| !l.contains(' '))) {
        let whole = known.iter().find(|k| call(k) == call(l) && *k != l);
        if let Some(k) = whole {
            *l = k.clone();
            any = true;
        }
    }
    any.then_some(toml::Value::Array(users))
}

/// The stations of a backup without passwords with those the database `path` has now for the
/// same stations.
fn with_known_passwords(bytes: &[u8], path: &Path) -> Vec<u8> {
    let read = |t: &str| StationDatabase::parse_json(t).ok();
    let now = std::fs::read_to_string(path).ok().and_then(|t| read(&t));
    let new = std::str::from_utf8(bytes).ok().and_then(read);
    let (Some(now), Some(mut new)) = (now, new) else { return bytes.to_vec() };
    let mut any = false;
    for old in now.sorted().into_iter().filter(|e| !e.passwords.is_empty()) {
        if let Some(e) = new.get_mut(&old.call).filter(|e| e.passwords.is_empty()) {
            e.passwords = old.passwords.clone();
            any = true;
        }
    }
    if any { new.to_json().into_bytes() } else { bytes.to_vec() }
}

// The diagnosis package -----------------------------------------------------------------------

/// The most of a log that goes into the package: its end.
const MAX_LOG: usize = 2 << 20;

/// The package for the search of an error: the logs, the version and the system, the settings
/// without passwords, the names and sizes of the program's files. No keys, no stations, no
/// texts of the channels. `about`: what the window has to add (its version, the core's state).
pub fn diagnosis(settings: &Path, about: &str) -> Result<Vec<u8>, String> {
    let data = folder(settings);
    let mut files = BTreeMap::new();
    let mut list = String::new();
    let mut names = files_in(&data, true);
    names.sort();
    for (name, path) in names {
        if let Ok(m) = std::fs::metadata(&path) {
            let changed = m.modified().ok().and_then(|t| jiff::ZonedDateTime::try_from(t).ok());
            let changed = changed.map(|t| t.strftime("%Y-%m-%d %H:%M:%S").to_string());
            list += &format!("{:>10}  {}  {name}\n", m.len(), changed.unwrap_or_default());
        }
        let is_log = !name.contains('/') && (name.ends_with(".log") || name.ends_with(".log.old"));
        if is_log && let Some(bytes) = read(&path)? {
            files.insert(
                format!("logs/{name}"),
                bytes[bytes.len().saturating_sub(MAX_LOG)..].into(),
            );
        }
    }
    let text = format!(
        "{}\nmade {}\nsystem {} {}\nlanguage {}\n{about}\n\nfiles in the folder of the settings:\n{list}",
        version::version_text(),
        now(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        i18n::language().code(),
    );
    files.insert("about.txt".into(), text.into_bytes());
    for (name, path) in [
        ("settings/paxon.toml", settings.to_path_buf()),
        ("settings/client.toml", config::store::client_path(settings)),
    ] {
        if let Some(bytes) = read(&path)? {
            // (a file that cannot be read as settings may hold a password anywhere)
            let open =
                without_passwords(&bytes).unwrap_or_else(|e| format!("not read: {e}").into());
            files.insert(name.into(), open);
        }
    }
    packed(&files)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Choice =
        Choice { settings: true, stations: true, journals: true, mails: true, keys: true };
    const WITH: With = With { journals: true, mails: true };

    fn settings_with(dir: &Path, call: &str, password: &str) -> PathBuf {
        let path = dir.join("paxon.toml");
        let agwpe = config::AgwpeSettings {
            user: "me".into(),
            password: password.into(),
            ..Default::default()
        };
        let node = config::NodeSettings {
            call: "DB0ABC".into(),
            sysop_password: format!("{password}-SYSOP"),
            ..Default::default()
        };
        let access = config::AxudpUsersSettings {
            login: true,
            users: vec![format!("DL1USR {password}-USER")],
            ..Default::default()
        };
        let paxon = |name: &str| config::PaxonSettings {
            name: name.into(),
            access: format!("paxon://connect?name=a&key={password}-{name}"),
            port: "KISS:COM1:0".into(),
            ..Default::default()
        };
        let mut c = Config {
            my_calls: vec![config::MyCall { call: call.into(), ssids: vec![0] }],
            devices: vec![
                config::Device::new(config::DeviceKind::Paxon(paxon("Hill"))),
                config::Device::new(config::DeviceKind::Paxon(paxon("Shack"))),
                config::Device::new(config::DeviceKind::Agwpe(agwpe)),
                config::Device::new(config::DeviceKind::Node(node)),
                config::Device::new(config::DeviceKind::AxudpUsers(access)),
            ],
            ..Default::default()
        };
        c.set_experiment(config::Experiment::LendPorts, true);
        c.save(&path).unwrap();
        path
    }

    fn put(dir: &Path, name: &str, text: &str) {
        let p = dir.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn stations(password: Option<&str>) -> String {
        let mut db = StationDatabase::new();
        let e = db.add("DB0ABC").unwrap();
        e.name = "Box".into();
        if let Some(p) = password {
            let key = stationdb::PasswordKey {
                my_call: "DL1ABC".into(),
                kind: stationdb::PasswordKind::User,
                method: stationdb::PasswordMethod::Md5,
            };
            e.passwords.push(stationdb::Password { key, value: p.into() });
        }
        db.to_json()
    }

    /// A computer with everything a backup may hold.
    fn computer() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let settings = settings_with(dir.path(), "DL1ABC", "GEHEIM-AGW");
        for (name, text) in [
            ("Database/Stations.json", &stations(Some("GEHEIM-DB"))[..]),
            ("Sound/Default/Paxon Ring.wav", "supplied"),
            ("Sound/Default/Meins.wav", "own"),
            ("Station Keys/pubring.kbx", "public"),
            ("Text Buffers/Journal01.pxj", "journal"),
            ("Text Buffers/Input01.txt", "input"),
            ("Text Buffers/Remote/x/Input01.txt", "remote"),
            ("paxon-clients.toml", "[[clients]]\nname = \"a\"\nkey = \"GEHEIM-CLIENT\"\n"),
            ("paxon-relay.key", "GEHEIM-RELAY\n"),
            ("paxon-cores.toml", "[[cores]]\nlabel = \"Shack\"\nkey = \"GEHEIM-CORE\"\n"),
            ("paxon-convers.toml", "[[station]]\ncall = \"dl1aaa\"\npersonal = \"Tom\"\n"),
            ("paxon.log", "a line\n"),
        ] {
            put(dir.path(), name, text);
        }
        (dir, settings)
    }

    /// The names in the archive `zip`, and whether a secret can be read in it.
    fn look(zip: &[u8]) -> (Vec<String>, bool) {
        let files = archive::unpack(zip, MAX_SIZE).unwrap();
        let open = files.values().any(|d| String::from_utf8_lossy(d).contains("GEHEIM"));
        (files.into_keys().collect(), open)
    }

    #[test]
    fn passwords_and_keys_are_left_out_or_encrypted() {
        let (_dir, settings) = computer();
        let zip = make(&settings, With::default(), None).unwrap();
        let (names, open) = look(&zip);
        assert_eq!(
            names,
            [
                MANIFEST,
                CLIENT,
                CLIENT_STATE,
                CONVERS,
                CORE,
                "stations/Station Keys/pubring.kbx",
                STATIONS,
                "settings/Sound/Default/Meins.wav",
            ]
            .map(String::from)
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
        );
        assert!(!open);
        let b = Backup::read(&zip).unwrap();
        assert!(!b.locked() && b.manifest.secrets == Secrets::None);
        let s = b.summary();
        assert_eq!((s.calls, s.devices, s.stations), (vec!["DL1ABC".to_string()], 5, Some(1)));
        assert_eq!((s.settings, s.journals, s.keys), (true, 0, false));

        let zip = make(&settings, WITH, Some("Passwort äöü")).unwrap();
        let (names, open) = look(&zip);
        assert!(!open && names.contains(&SECRETS.to_string()));
        let mut b = Backup::read(&zip).unwrap();
        assert!(b.locked() && b.summary().journals == 1 && !b.summary().keys);
        assert!(!b.unlock("Passwort") && b.locked());
        assert!(b.unlock("Passwort äöü") && !b.locked());
        assert!(b.summary().keys);
        let text = |n: &str| String::from_utf8_lossy(&b.files[n]).into_owned();
        assert!(text(CORE).contains("GEHEIM-AGW") && text(STATIONS).contains("GEHEIM-DB"));
        assert!(text(RELAY).contains("GEHEIM-RELAY") && text(FAVORITES).contains("GEHEIM-CORE"));
    }

    #[test]
    fn a_backup_moves_to_another_computer() {
        let (_old, settings) = computer();
        let mut b = Backup::read(&make(&settings, WITH, Some("x")).unwrap()).unwrap();
        assert!(b.unlock("x"));
        let new = tempfile::tempdir().unwrap();
        let here = |n: &str| std::fs::read_to_string(new.path().join(n)).ok();
        // another name of the settings, nothing there yet
        let target = new.path().join("test.toml");
        put(new.path(), "test.state.toml", "[state]\n");
        assert!(apply_staged(&target, Duration::ZERO).is_none());
        stage(&target, &b, Choice { keys: false, ..ALL }).unwrap();
        let kept = apply_staged(&target, Duration::ZERO).unwrap().unwrap();
        assert!(kept.starts_with(new.path().join(FOLDER)) && kept.is_file());
        assert!(apply_staged(&target, Duration::ZERO).is_none(), "only once");
        assert!(here("test.toml").unwrap().contains("GEHEIM-AGW"));
        assert!(here("Database/Stations.json").unwrap().contains("GEHEIM-DB"));
        assert_eq!(here("Text Buffers/Journal01.pxj").as_deref(), Some("journal"));
        assert_eq!(here("Text Buffers/Input01.txt").as_deref(), Some("input"));
        assert_eq!(here("Sound/Default/Meins.wav").as_deref(), Some("own"));
        assert!(here("test-convers.toml").is_some());
        assert!(here("test.client.toml").is_some() && here("test-cores.toml").is_some());
        assert!(here("test.state.toml").is_none(), "the links of the settings before");
        // the keys only when asked for: two cores with one relay key disturb each other
        assert!(here("test-relay.key").is_none() && here("test-clients.toml").is_none());
        restore(
            &target,
            &b,
            Choice { settings: false, stations: false, journals: false, mails: false, keys: true },
        )
        .unwrap();
        assert_eq!(here("test-relay.key").as_deref(), Some("GEHEIM-RELAY\n"));
        assert!(here("test-clients.toml").is_some());
    }

    /// What was there is a backup of its own, whole; the passwords a backup lacks stay.
    #[test]
    fn what_was_there_is_kept() {
        let (_old, settings) = computer();
        let b = Backup::read(&make(&settings, WITH, None).unwrap()).unwrap();
        let (now, here) = computer();
        settings_with(now.path(), "DK9XYZ", "GEHEIM-NEU");
        put(now.path(), "Database/Stations.json", &stations(Some("GEHEIM-NEU-DB")));
        put(now.path(), "Text Buffers/Journal02.pxj", "of now");
        let read = |n: &str| std::fs::read_to_string(now.path().join(n)).unwrap();
        let kept = restore(&here, &b, ALL).unwrap();
        assert!(read("paxon.toml").contains("DL1ABC"));
        assert!(read("paxon.toml").contains("password = \"GEHEIM-NEU\""));
        assert!(read("paxon.toml").contains("sysop_password = \"GEHEIM-NEU-SYSOP\""));
        assert!(read("paxon.toml").contains("users = [\"DL1USR GEHEIM-NEU-USER\"]"));
        for name in ["Hill", "Shack"] {
            assert!(read("paxon.toml").contains(&format!("&key=GEHEIM-NEU-{name}\"")));
        }
        assert!(read("Database/Stations.json").contains("GEHEIM-NEU-DB"));
        assert!(!now.path().join("Text Buffers/Journal02.pxj").exists());
        assert_eq!(read("paxon-relay.key"), "GEHEIM-RELAY\n");

        let before = Backup::read(&std::fs::read(kept).unwrap()).unwrap();
        assert!(!before.locked() && before.manifest.secrets == Secrets::Plain);
        assert_eq!((before.summary().calls, before.summary().journals), (vec!["DK9XYZ".into()], 2));
        restore(&here, &before, ALL).unwrap();
        assert!(read("paxon.toml").contains("DK9XYZ"));
        assert_eq!(read("Text Buffers/Journal02.pxj"), "of now");

        // a core at work: nothing changes
        let _core = FolderLock::take(&here).unwrap();
        assert!(restore(&here, &b, ALL).is_err());
        stage(&here, &b, ALL).unwrap();
        assert!(apply_staged(&here, Duration::ZERO).unwrap().is_err());
        assert!(read("paxon.toml").contains("DK9XYZ"));
        assert!(!staged_path(&here).exists());
    }

    /// Without the core's settings, whatever else is there is kept all the same.
    #[test]
    fn what_was_there_is_kept_without_settings() {
        let (_old, settings) = computer();
        let b = Backup::read(&make(&settings, With::default(), None).unwrap()).unwrap();
        let (_now, here) = computer();
        std::fs::remove_file(&here).unwrap();
        let kept = restore(&here, &b, ALL).unwrap();
        let (names, open) = look(&std::fs::read(kept).unwrap());
        assert!(open && [STATIONS, CLIENTS, RELAY].iter().all(|n| names.contains(&n.to_string())));
        std::fs::remove_file(&here).unwrap();
        assert!(make(&here, With::default(), None).is_err(), "no backup without settings");
    }

    /// A file that cannot be written: nothing is changed.
    #[test]
    fn a_backup_that_cannot_be_written_changes_nothing() {
        let (_old, settings) = computer();
        let b = Backup::read(&make(&settings, WITH, None).unwrap()).unwrap();
        let now = tempfile::tempdir().unwrap();
        let here = settings_with(now.path(), "DK9XYZ", "GEHEIM-NEU");
        put(now.path(), "Text Buffers/Journal02.pxj", "of now");
        // a file where a folder should be
        put(now.path(), "Station Keys", "");
        let files = || {
            let mut f = files_in(now.path(), true);
            // (nor the lock of the folder)
            f.retain(|(n, _)| !n.starts_with(FOLDER) && !n.ends_with(".lock"));
            f.sort();
            f.into_iter().map(|(n, p)| (n, std::fs::read(p).unwrap())).collect::<Vec<_>>()
        };
        let before = files();
        assert!(restore(&here, &b, ALL).is_err());
        assert_eq!(files(), before);
    }

    /// One that cannot take the place of the old one when others have: where the old ones are is
    /// told.
    #[test]
    fn a_backup_put_back_in_part_names_the_files_before() {
        let (_old, settings) = computer();
        let b = Backup::read(&make(&settings, WITH, None).unwrap()).unwrap();
        let (now, here) = computer();
        // a folder where a file should be
        std::fs::remove_file(now.path().join("Text Buffers/Journal01.pxj")).unwrap();
        put(now.path(), "Text Buffers/Journal01.pxj/x", "");
        let e = restore(&here, &b, ALL).unwrap_err();
        assert!(e.contains(FOLDER) && e.contains("Before restore"), "{e}");
        let left = files_in(now.path(), true);
        assert!(!left.iter().any(|(n, _)| n.ends_with(".restored")), "{left:?}");
    }

    /// The mailbox goes along if it is wanted, and comes back as a whole.
    #[test]
    fn the_mailbox_comes_back_as_it_was() {
        let (dir, settings) = computer();
        put(dir.path(), "paxon-mailbox/users.toml", "next = 9\n");
        put(dir.path(), "paxon-mailbox/mail/ALL/000003.msg", "three");
        put(dir.path(), "paxon-mailbox/mail/DL1ABC/000007.msg", "seven");
        put(dir.path(), "paxon-mailbox/mail/DL1ABC/000008.tmp", "half");
        put(dir.path(), "paxon-mailbox/mail/notes/000008.msg", "none of it");
        assert!(has_mails(&settings));
        let without = Backup::read(&make(&settings, With::default(), None).unwrap()).unwrap();
        assert_eq!(without.summary().mails, None);
        let b = Backup::read(&make(&settings, WITH, None).unwrap()).unwrap();
        assert_eq!(b.summary().mails, Some(2));

        let mails = |dir: &Path| {
            let mut m = files_in(&dir.join("paxon-mailbox/mail"), true);
            m.sort();
            m.into_iter().map(|(n, p)| (n, std::fs::read_to_string(p).unwrap())).collect::<Vec<_>>()
        };
        let (now, here) = computer();
        put(now.path(), "paxon-mailbox/users.toml", "next = 5\n");
        put(now.path(), "paxon-mailbox/mail/ALL/000003.msg", "another");
        put(now.path(), "paxon-mailbox/mail/NEWS/000004.msg", "four");
        restore(&here, &b, Choice { mails: false, ..ALL }).unwrap();
        assert_eq!(mails(now.path()).len(), 2);
        let kept = restore(&here, &b, ALL).unwrap();
        let of = |list: &[(&str, &str)]| {
            list.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect::<Vec<_>>()
        };
        let back = of(&[("ALL/000003.msg", "three"), ("DL1ABC/000007.msg", "seven")]);
        assert_eq!(mails(now.path()), back);
        let users =
            || std::fs::read_to_string(now.path().join("paxon-mailbox/users.toml")).unwrap();
        assert_eq!(users(), "next = 9\n");
        // what was there before is in the backup made first
        let before = Backup::read(&std::fs::read(kept).unwrap()).unwrap();
        restore(&here, &before, ALL).unwrap();
        let old = of(&[("ALL/000003.msg", "another"), ("NEWS/000004.msg", "four")]);
        assert_eq!((mails(now.path()), users().as_str()), (old, "next = 5\n"));
        // messages are private: none in the package for others
        let files = archive::unpack(&diagnosis(&here, "").unwrap(), MAX_SIZE).unwrap();
        assert!(!files.keys().any(|n| n.starts_with(MAILBOX)), "{:?}", files.keys());
    }

    #[test]
    fn other_files_are_no_backups() {
        assert_eq!(Backup::read(b"x").unwrap_err(), Problem::NoBackup);
        let with = |files: &[(&str, &str)]| {
            let files = files.iter().map(|(n, d)| (n.to_string(), d.as_bytes().to_vec()));
            Backup::read(&packed(&files.collect()).unwrap()).map(drop)
        };
        assert_eq!(with(&[("a", "b")]), Err(Problem::NoBackup));
        let newer = "format = 2\nversion = \"9.0.1\"\n";
        assert_eq!(with(&[(MANIFEST, newer)]), Err(Problem::Newer("9.0.1".into())));
        let mine = "format = 1\nversion = \"4.0.1\"\nmade = \"\"\n";
        assert_eq!(with(&[(MANIFEST, mine)]), Ok(()));
        assert!(matches!(with(&[(MANIFEST, mine), (CORE, "[a")]), Err(Problem::Damaged(_))));
        assert!(matches!(with(&[(MANIFEST, mine), (STATIONS, "{}")]), Err(Problem::Damaged(_))));
        let core = "version = 999\n";
        assert!(matches!(with(&[(MANIFEST, mine), (CORE, core)]), Err(Problem::Newer(_))));
    }

    /// The folders of another system are the usual ones here.
    #[test]
    fn folders_of_another_system_are_not_taken() {
        let (theirs, mine) =
            if cfg!(windows) { ("/home/me/in", r"C:\in") } else { (r"C:\in", "/home/me/in") };
        let text = format!("[files]\nreceive = '{theirs}'\nremote = '{mine}'\n");
        let got = core_settings(text.as_bytes(), Path::new("none"), false);
        let c = Config::from_toml(std::str::from_utf8(&got).unwrap()).unwrap();
        assert_eq!((&c.files.receive[..], &c.files.remote[..]), ("", mine));
    }

    #[test]
    fn the_diagnosis_has_no_passwords_and_keys() {
        let (_dir, settings) = computer();
        let zip = diagnosis(&settings, "core: here").unwrap();
        let (names, open) = look(&zip);
        assert!(!open);
        assert_eq!(names, ["about.txt", "logs/paxon.log", CLIENT, CORE]);
        let files = archive::unpack(&zip, MAX_SIZE).unwrap();
        let about = String::from_utf8_lossy(&files["about.txt"]).into_owned();
        assert!(about.contains("core: here") && about.contains("Text Buffers/Journal01.pxj"));
    }
}
