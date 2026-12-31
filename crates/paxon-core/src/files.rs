//! Files over the computer boundary: what a client on another computer puts on the core's
//! computer to send it from there ([`Command::Upload`], into `<stem>-uploads` next to the
//! settings, emptied at every start of the core), the folders it looks into
//! ([`Command::ListFolder`]: the received files, the paths of the settings) and the files it
//! fetches ([`Command::Download`]). Answered by the core process's server to the asker alone.
//!
//! A client with a key controls the station and may send any file of the core's computer
//! over the air anyway; reading the files of the core's user adds nothing to that. The files
//! of keys are the exception: with another's key, or the local one, a client would still get
//! in once its own is taken back.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use paxcore::{Command, Event, FolderEntry, RequestId};

use paxon_base::paths::{keys_refused, secret, sibling};
use paxon_engine::state::Folders;

/// The largest piece of a download.
pub const PIECE: usize = 256 * 1024;

/// The folder of the uploads for the settings file `settings`.
pub fn uploads_dir(settings: &Path) -> PathBuf {
    sibling(settings, "uploads")
}

/// Empties the folder of the uploads (at the start of the core: what was sent is done).
pub fn clear_uploads(settings: &Path) {
    let dir = uploads_dir(settings);
    if dir.exists() {
        let _ = fs::remove_dir_all(&dir);
    }
}

/// The answer to a command about files (None: not one) of the client `client` (the server's
/// number of its connection), for the core of the settings file `settings`.
pub fn answer(settings: &Path, client: u64, command: &Command) -> Option<Event> {
    Some(match command {
        Command::Upload { request, upload, name, offset, data, last } => {
            // the folder of this connection's upload: the numbers of the clients' uploads
            // are each their own (CC-7)
            let id = format!("{client}-{upload}");
            match upload_piece(&uploads_dir(settings), &id, name, *offset, data, *last) {
                Ok(path) => Event::Uploaded {
                    request: *request,
                    path: path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
                    error: String::new(),
                },
                Err(e) => {
                    Event::Uploaded { request: *request, path: String::new(), error: e.to_string() }
                }
            }
        }
        Command::ListFolder { request, path } => folder(settings, *request, path),
        Command::Download { request, path, offset } => download(*request, path, *offset),
        _ => return None,
    })
}

/// Only the last part of a name a client gives, never empty, `.` or `..`.
fn plain_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let last: String = last.chars().filter(|c| !c.is_control() && *c != ':').collect();
    if last.is_empty() || last == "." || last == ".." { "upload".into() } else { last }
}

/// Writes a piece of an upload; the file's path once the last piece is written.
fn upload_piece(
    dir: &Path,
    upload: &str,
    name: &str,
    offset: u64,
    data: &[u8],
    last: bool,
) -> io::Result<Option<PathBuf>> {
    let folder = dir.join(upload);
    let path = folder.join(plain_name(name));
    let mut file = if offset == 0 {
        fs::create_dir_all(&folder)?;
        File::create(&path)?
    } else {
        let f = OpenOptions::new().append(true).open(&path)?;
        if f.metadata()?.len() != offset {
            return Err(io::Error::other(format!("piece at {offset} out of order")));
        }
        f
    };
    file.write_all(data)?;
    file.sync_data()?;
    Ok(last.then_some(path))
}

/// `YYYY-MM-DD HH:MM` in the core's local time.
fn when(t: SystemTime) -> String {
    jiff::Timestamp::try_from(t)
        .ok()
        .map(|t| {
            t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_default()
}

/// The folder of the received files.
fn reception(settings: &Path) -> PathBuf {
    let config = config::Config::load_core(settings).unwrap_or_default();
    Folders::new(&config.files, settings.parent()).reception
}

/// The places to start from: the received files, the home folder, the drives (or `/`).
fn places(settings: &Path) -> Vec<FolderEntry> {
    let mut places = vec![reception(settings)];
    places.extend(dirs::home_dir());
    if cfg!(windows) {
        places.extend(
            (b'A'..=b'Z')
                .map(|d| PathBuf::from(format!("{}:\\", d as char)))
                .filter(|p| p.exists()),
        );
    } else {
        places.push(PathBuf::from("/"));
    }
    let mut seen = Vec::new();
    places
        .into_iter()
        .filter(|p| {
            let new = !seen.contains(p);
            seen.push(p.clone());
            new
        })
        .map(|p| FolderEntry {
            name: p.to_string_lossy().into_owned(),
            folder: true,
            size: 0,
            modified: String::new(),
        })
        .collect()
}

fn folder(settings: &Path, request: RequestId, path: &str) -> Event {
    if path.trim().is_empty() {
        return Event::Folder {
            request,
            path: String::new(),
            entries: places(settings),
            error: String::new(),
        };
    }
    let dir = PathBuf::from(path.trim());
    let path = fs::canonicalize(&dir).map_or(dir.clone(), plain_path);
    let read = || -> io::Result<Vec<FolderEntry>> {
        let mut entries = Vec::new();
        for e in fs::read_dir(&path)? {
            let Ok(e) = e else { continue };
            let Ok(m) = e.metadata() else { continue };
            entries.push(FolderEntry {
                name: e.file_name().to_string_lossy().into_owned(),
                folder: m.is_dir(),
                size: if m.is_dir() { 0 } else { m.len() },
                modified: m.modified().map(when).unwrap_or_default(),
            });
        }
        entries.sort_by(|a, b| {
            b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    };
    let (entries, error) = match read() {
        Ok(e) => (e, String::new()),
        // (made with the first file)
        Err(e) if e.kind() == io::ErrorKind::NotFound && dir == reception(settings) => {
            (Vec::new(), String::new())
        }
        Err(e) => (Vec::new(), e.to_string()),
    };
    Event::Folder { request, path: path.to_string_lossy().into_owned(), entries, error }
}

/// A canonical path without Windows' `\\?\` in front.
fn plain_path(p: PathBuf) -> PathBuf {
    let text = p.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}

fn download(request: RequestId, path: &str, offset: u64) -> Event {
    let read = || -> io::Result<(u64, Vec<u8>)> {
        if secret(Path::new(path)) {
            return Err(keys_refused());
        }
        // (looked at before it is opened: a pipe opens once somebody writes to it)
        if !fs::metadata(path)?.is_file() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a file"));
        }
        let mut f = File::open(path)?;
        let size = f.metadata()?.len();
        f.seek(SeekFrom::Start(offset.min(size)))?;
        let mut data = Vec::with_capacity(PIECE.min((size - offset.min(size)) as usize));
        f.take(PIECE as u64).read_to_end(&mut data)?;
        Ok((size, data))
    };
    let (size, data, error) = match read() {
        Ok((size, data)) => (size, data, String::new()),
        Err(e) => (0, Vec::new(), e.to_string()),
    };
    Event::Downloaded { request, path: path.into(), offset, size, data, error }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(settings: &Path, offset: u64, data: &[u8], last: bool) -> Event {
        let command = Command::Upload {
            request: RequestId(1),
            upload: 7,
            name: "../../evil/Bild 1.jpg".into(),
            offset,
            data: data.to_vec(),
            last,
        };
        answer(settings, 3, &command).unwrap()
    }

    #[test]
    fn an_upload_lands_in_its_folder_piece_by_piece() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        assert_eq!(
            up(&settings, 0, b"abc", false),
            Event::Uploaded { request: RequestId(1), path: String::new(), error: String::new() }
        );
        // a piece out of order is refused
        let Event::Uploaded { error, .. } = up(&settings, 9, b"x", false) else { panic!() };
        assert!(error.contains("out of order"), "{error}");
        let Event::Uploaded { path, error, .. } = up(&settings, 3, b"def", true) else { panic!() };
        assert_eq!(error, "");
        let path = PathBuf::from(path);
        assert_eq!(path, uploads_dir(&settings).join("3-7").join("Bild 1.jpg"));
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
        // another client's upload of the same number and name goes elsewhere
        let other = Command::Upload {
            request: RequestId(2),
            upload: 7,
            name: "Bild 1.jpg".into(),
            offset: 0,
            data: b"xyz".to_vec(),
            last: true,
        };
        let Some(Event::Uploaded { path: theirs, .. }) = answer(&settings, 4, &other) else {
            panic!()
        };
        assert_ne!(PathBuf::from(theirs), path);
        assert_eq!(fs::read(&path).unwrap(), b"abcdef");
        clear_uploads(&settings);
        assert!(!uploads_dir(&settings).exists());
    }

    #[test]
    fn folders_list_folders_first_and_files_come_in_pieces() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        fs::create_dir(dir.path().join("zeta")).unwrap();
        fs::write(dir.path().join("Alpha.txt"), vec![7u8; PIECE + 10]).unwrap();
        let path = dir.path().to_string_lossy().into_owned();
        let Some(Event::Folder { entries, error, path: shown, .. }) = answer(
            &settings,
            1,
            &Command::ListFolder { request: RequestId(2), path: path.clone() },
        ) else {
            panic!()
        };
        assert_eq!(error, "");
        assert!(!shown.starts_with(r"\\?\"), "{shown}");
        let names: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.folder)).collect();
        assert_eq!(names, [("zeta", true), ("Alpha.txt", false)]);
        assert_eq!(entries[1].size, PIECE as u64 + 10);
        assert_eq!(entries[1].modified.len(), 16);

        let file = dir.path().join("Alpha.txt").to_string_lossy().into_owned();
        let piece = |offset| {
            let c = Command::Download { request: RequestId(3), path: file.clone(), offset };
            match answer(&settings, 1, &c) {
                Some(Event::Downloaded { size, data, error, .. }) => (size, data.len(), error),
                e => panic!("{e:?}"),
            }
        };
        assert_eq!(piece(0), (PIECE as u64 + 10, PIECE, String::new()));
        assert_eq!(piece(PIECE as u64), (PIECE as u64 + 10, 10, String::new()));
        assert_eq!(piece(PIECE as u64 + 10), (PIECE as u64 + 10, 0, String::new()));
        let c = Command::Download { request: RequestId(3), path: "/nowhere/x".into(), offset: 0 };
        assert!(
            matches!(answer(&settings, 1, &c), Some(Event::Downloaded { error, .. }) if !error.is_empty())
        );

        // the places: the received files first
        let Some(Event::Folder { entries, path, .. }) =
            answer(&settings, 1, &Command::ListFolder { request: RequestId(4), path: " ".into() })
        else {
            panic!()
        };
        assert_eq!(path, "");
        assert!(!entries.is_empty() && entries.iter().all(|e| e.folder));
        // theirs is empty as long as none has come, another that is not there is an error
        let list = |path: PathBuf| {
            let path = path.to_string_lossy().into_owned();
            let c = Command::ListFolder { request: RequestId(5), path };
            match answer(&settings, 1, &c) {
                Some(Event::Folder { entries, error, .. }) => (entries.len(), error.is_empty()),
                e => panic!("{e:?}"),
            }
        };
        let received = dir.path().join("received").to_string_lossy().into_owned();
        fs::write(&settings, format!("[files]\nreceive = '{received}'\n")).unwrap();
        assert_eq!(reception(&settings), Path::new(&received));
        assert_eq!(list(reception(&settings)), (0, true));
        assert_eq!(list(dir.path().join("nowhere")), (0, false));
    }

    /// What is no file is not opened: a pipe nobody writes to would hold the server up.
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_not_downloaded() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        let pipe = dir.path().join("pipe");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let path = pipe.to_string_lossy().into_owned();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let c = Command::Download { request: RequestId(1), path, offset: 0 };
            let _ = tx.send(answer(&settings, 1, &c));
        });
        let answer = rx.recv_timeout(std::time::Duration::from_secs(10)).expect("held up");
        assert!(matches!(answer, Some(Event::Downloaded { error, .. }) if !error.is_empty()));
    }

    /// The files of keys next to the settings are not given out, however named (CC-9).
    #[test]
    fn no_file_of_keys_is_downloaded() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("paxon.toml");
        for name in [
            "paxon-core.lock",
            "test-clients.toml",
            "paxon-relay.key",
            "Paxon-Clients.TOML.bak",
            // the cores a window of this computer connects to, with their keys
            "paxon-cores.toml",
            "paxon-remote.toml",
            // left over when a file of them was not written to its end
            "paxon-clients.tmp",
            "paxon-relay.tmp",
            "paxon-cores.tmp",
            "paxon-remote.tmp",
            // the phones notified, with their tokens
            "paxon-push.toml",
            "paxon-push.tmp",
            // backups with the keys as they are
            "paxon-restore.zip",
            "Before restore 2026-12-29 02.00.00.zip",
        ] {
            let file = dir.path().join(name);
            fs::write(&file, b"secret").unwrap();
            let path = file.to_string_lossy().into_owned();
            let c = Command::Download { request: RequestId(1), path, offset: 0 };
            let Some(Event::Downloaded { data, error, .. }) = answer(&settings, 1, &c) else {
                panic!()
            };
            assert!(data.is_empty() && !error.is_empty(), "{name}");
        }
    }
}
