//! The station database file of the earlier Paxon (Delphi), `Database\Stations.pxd` (earlier
//! `Paxon-S.DAT`): an OLE compound file. Read and written with the `cfb` crate.
//!
//! Layout:
//! - root: one storage per station, named by the callsign in upper case (`DL1ABC`, `DB0XYZ-7`).
//!   An obsolete storage `[ alle ]` is ignored.
//! - per station, streams of Windows-1252 bytes, no header, no version field:
//!   - `N` name, `C` notes (raw text);
//!   - `T` two bytes: station type ordinal (1 automatic .. 6 cluster; 0 and 7 count as
//!     automatic), incoming connect (0 default, 1 accept, 2 ignore, 3 busy); a missing byte
//!     counts as 0;
//!   - `R` remote command permissions: comma list of `command=1` / `command=0`;
//!   - `Snn` sound of event ID `nn`: comma list of signal ordinal, wave file, announcement;
//!   - `Xnn` text of text ID `nn`: comma list of `1`/`0` (global text before) and the text;
//!   - `L` language of the texts to the station (`DE`), written by Paxon NT only: the old
//!     program passes over it;
//!   - `P` + kind (`U`/`S`) + method (`B`/`M`/`D`) + own call: the password in plain text.
//!
//! Streams this version does not understand go to [`Entry::extra`] and come back on export.

use portable::fs::File;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use crate::codec::{decode_ansi, encode_ansi};
use crate::model::{
    Announcement, Entry, IncomingConnect, Password, PasswordKey, Signal, SoundSetting, StationType,
    TextSetting, normalize_call,
};
use delphi::comma_text;

/// Storage of older versions, obsolete.
const OBSOLETE_STORAGE: &str = "[ alle ]";

/// Result of an import besides the stations.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Stations that could not be read completely: callsign and error. Their readable streams
    /// are imported anyway.
    pub damaged: Vec<(String, String)>,
    /// Elements of the root that are no station storage.
    pub skipped: Vec<String>,
}

/// Result of an export.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// Stations with characters outside Windows-1252 (written as `?`).
    pub lossy: Vec<String>,
    /// Stations not written because the callsign is no valid storage name, or one written
    /// already names the same station (`DB0ABC-$F` after `DB0ABC-15`).
    pub skipped: Vec<String>,
}

/// Reads the legacy station database. `progress` gets (done, total) per station.
pub fn import_file(
    path: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> io::Result<(Vec<Entry>, ImportReport)> {
    import(File::open(path)?, progress)
}

/// Reads the legacy station database from any reader.
pub fn import<F: Read + Seek>(
    inner: F,
    progress: &mut dyn FnMut(usize, usize),
) -> io::Result<(Vec<Entry>, ImportReport)> {
    let mut inner = inner;
    let len = inner.seek(io::SeekFrom::End(0))?;
    inner.rewind()?;
    let mut cf = cfb::CompoundFile::open(inner)?;
    let mut report = ImportReport::default();
    let mut storages = Vec::new();
    for e in cf.read_root_storage() {
        if e.is_storage() && e.name() != OBSOLETE_STORAGE {
            storages.push(e.name().to_string());
        } else {
            report.skipped.push(e.name().to_string());
        }
    }
    // a root without any element in a file with more than the header, the FAT and the
    // directory: the directory is damaged, not the database empty (it would count as imported
    // and the file would not be set aside)
    let empty_file = 3 * cf.version().sector_len() as u64;
    if storages.is_empty() && report.skipped.is_empty() && len > empty_file {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("no station in a file of {len} bytes"),
        ));
    }
    let total = storages.len();
    let mut entries = Vec::with_capacity(total);
    for (i, storage) in storages.iter().enumerate() {
        let (streams, error) = read_station(&mut cf, storage);
        if let Some(error) = error {
            report.damaged.push((storage.clone(), error));
        }
        entries.push(entry_from_streams(storage, streams));
        progress(i + 1, total);
    }
    Ok((entries, report))
}

/// All streams of one station storage; the error of the first unreadable element, if any.
fn read_station<F: Read + Seek>(
    cf: &mut cfb::CompoundFile<F>,
    storage: &str,
) -> (Vec<(String, Vec<u8>)>, Option<String>) {
    let dir = root_path(storage);
    let mut names = Vec::new();
    let mut error = None;
    match cf.read_storage(&dir) {
        Ok(children) => {
            for e in children {
                if e.is_stream() {
                    names.push(e.name().to_string());
                } else {
                    error.get_or_insert_with(|| format!("{}: no stream", e.name()));
                }
            }
        }
        Err(err) => return (Vec::new(), Some(err.to_string())),
    }
    let mut streams = Vec::new();
    for name in names {
        let mut data = Vec::new();
        match cf.open_stream(dir.join(&name)).and_then(|mut s| s.read_to_end(&mut data)) {
            Ok(_) => streams.push((name, data)),
            Err(err) => {
                error.get_or_insert_with(|| format!("{name}: {err}"));
            }
        }
    }
    (streams, error)
}

/// Builds the entry from the streams of a station storage. The callsign is the name of the
/// storage in upper case, its SSID as the old program wrote it (`-$F`): the repository
/// normalizes it, and knows by it which of two entries of one station came from where
/// ([`crate::Repository::from_entries_merged`]).
pub fn entry_from_streams(storage: &str, streams: Vec<(String, Vec<u8>)>) -> Entry {
    let mut entry = Entry { call: storage.trim().to_uppercase(), ..Entry::default() };
    for (name, data) in streams {
        if !apply_stream(&mut entry, &name, &data) {
            entry.extra.insert(name, data);
        }
    }
    entry
}

/// Interprets one stream; `false` if it is unknown or invalid.
fn apply_stream(entry: &mut Entry, name: &str, data: &[u8]) -> bool {
    match name {
        "N" => entry.name = decode_ansi(data),
        "C" => entry.notes = decode_ansi(data),
        "T" => {
            // 0 and 7 were only bounds of the type; incoming connects 0: the global setting
            entry.station_type = StationType::from_number(data.first().map_or(0, |&b| b.into()));
            entry.incoming_connect =
                IncomingConnect::from_number(data.get(1).map_or(0, |&b| b.into()));
        }
        "L" if data.len() == 2 && data.iter().all(u8::is_ascii_alphabetic) => {
            entry.language = decode_ansi(data).to_uppercase();
        }
        "R" => {
            for item in comma_text::parse(&decode_ansi(data)) {
                // an empty value means "not set", the first name wins
                if let Some((command, value)) = item.split_once('=')
                    && !value.is_empty()
                    && entry.remote_command(command).is_none()
                {
                    entry.remote_commands.push((command.to_string(), value == "1"));
                }
            }
        }
        _ => {
            if let Some(id) = numbered(name, 'S') {
                let items = comma_text::parse(&decode_ansi(data));
                // a stream with numbers out of range stays as it is (unknown stream)
                let number = |s: &str| s.parse::<u8>().ok().filter(|&n| n <= 3).map(i64::from);
                let sound = match items.as_slice() {
                    [signal, wav, announcement] => match (number(signal), number(announcement)) {
                        (Some(signal), Some(announcement)) => SoundSetting {
                            signal: Signal::from_number(signal),
                            wav_file: wav.clone(),
                            announcement: Announcement::from_number(announcement),
                        },
                        _ => return false,
                    },
                    _ => return false,
                };
                entry.sounds.insert(id, sound);
            } else if let Some(id) = numbered(name, 'X') {
                let mut items = comma_text::parse(&decode_ansi(data));
                if items.len() > 2 {
                    return false;
                }
                items.resize(2, String::new());
                entry.texts.insert(
                    id,
                    TextSetting { default_before: items[0] != "0", text: items[1].clone() },
                );
            } else if let Some(key) = PasswordKey::from_stream_name(name) {
                entry.passwords.push(Password { key, value: decode_ansi(data) });
            } else {
                return false;
            }
        }
    }
    true
}

/// ID of a stream name `<prefix>nn`.
fn numbered(name: &str, prefix: char) -> Option<u8> {
    let digits = name.strip_prefix(prefix)?;
    if digits.len() == 2 && digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

/// The streams of the legacy file for this entry; the flag tells whether a string
/// lost characters.
pub fn entry_to_streams(entry: &Entry) -> (Vec<(String, Vec<u8>)>, bool) {
    let mut lossy = false;
    let mut ansi = |s: &str| {
        let (bytes, l) = encode_ansi(s);
        lossy |= l;
        bytes
    };
    let mut streams = Vec::new();
    if !entry.name.is_empty() {
        streams.push(("N".to_string(), ansi(&entry.name)));
    }
    if !entry.notes.is_empty() {
        streams.push(("C".to_string(), ansi(&entry.notes)));
    }
    if entry.station_type != StationType::Unknown || entry.incoming_connect.is_some() {
        streams.push((
            "T".to_string(),
            vec![entry.station_type.number(), entry.incoming_connect.map_or(0, |c| c.number())],
        ));
    }
    if !entry.language.is_empty() {
        streams.push(("L".to_string(), ansi(&entry.language)));
    }
    if !entry.remote_commands.is_empty() {
        let items: Vec<String> = entry
            .remote_commands
            .iter()
            .map(|(c, allowed)| format!("{c}={}", if *allowed { 1 } else { 0 }))
            .collect();
        streams.push(("R".to_string(), ansi(&comma_text::write(&items))));
    }
    for (id, s) in &entry.sounds {
        let items = [
            s.signal.number().to_string(),
            s.wav_file.clone(),
            s.announcement.number().to_string(),
        ];
        streams.push((format!("S{id:02}"), ansi(&comma_text::write(&items))));
    }
    for (id, t) in &entry.texts {
        let items = [if t.default_before { "1" } else { "0" }.to_string(), t.text.clone()];
        streams.push((format!("X{id:02}"), ansi(&comma_text::write(&items))));
    }
    for p in &entry.passwords {
        streams.push((p.key.stream_name(), ansi(&p.value)));
    }
    for (name, data) in &entry.extra {
        if !streams.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            streams.push((name.clone(), data.clone()));
        }
    }
    (streams, lossy)
}

/// Writes the stations as a legacy station database (a new compound file; it holds the
/// passwords, so on Unix only the owner may read it). Written beside it and renamed: a failed
/// export leaves a file that was there as it was.
pub fn export_file(entries: &[Entry], path: &Path) -> io::Result<ExportReport> {
    let mut report = ExportReport::default();
    crate::file::write_atomic(path, |f| {
        report = export(entries, f)?;
        Ok(())
    })?;
    Ok(report)
}

/// Writes the stations as a legacy station database into `inner`.
pub fn export<F: Read + Write + Seek>(entries: &[Entry], inner: F) -> io::Result<ExportReport> {
    let mut cf = cfb::CompoundFile::create(inner)?;
    let mut report = ExportReport::default();
    let mut written = std::collections::BTreeSet::new();
    for entry in entries {
        let call = normalize_call(&entry.call);
        // two entries of one station (only entries not taken from a repository can be): the
        // first is written, the second listed as skipped, not the export failed
        if !valid_name(&call) || !written.insert(call.clone()) {
            report.skipped.push(entry.call.clone());
            continue;
        }
        let (streams, lossy) = entry_to_streams(entry);
        if lossy {
            report.lossy.push(call.clone());
        }
        let dir = root_path(&call);
        cf.create_storage(&dir)?;
        for (name, data) in streams {
            if !valid_name(&name) {
                report.skipped.push(format!("{call}/{name}"));
                continue;
            }
            cf.create_stream(dir.join(&name))?.write_all(&data)?;
        }
    }
    cf.flush()?;
    Ok(report)
}

fn root_path(name: &str) -> PathBuf {
    Path::new("/").join(name)
}

/// Names a compound file accepts: up to 31 UTF-16 units, none of `/ \ : !`, and nothing a
/// path would read as `.` or `..`.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.encode_utf16().count() <= 31
        && !name.contains(['/', '\\', ':', '!'])
        && name != "."
        && name != ".."
}
