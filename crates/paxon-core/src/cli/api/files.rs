//! Files for scripts and agents: one is put on the core's computer and sent from there, a
//! received one is fetched from it. The core may run on another computer, and even on this one
//! its user may not be allowed to read the folder.

use std::time::{Duration, Instant};

use paxcore::{
    ChannelNo, Command, Event, FolderEntry, RequestId, SendFile, SendProtocol, SendSource,
};
use serde_json::{Value, json};

use super::session::{Asking, Session};
use super::text;
use crate::files::PIECE;

/// How long the core has for a piece.
const ANSWER: Duration = Duration::from_secs(60);
/// How long it is waited for whether the core takes the file.
const TAKEN: Duration = Duration::from_secs(3);
/// Files of the list.
const LIST: usize = 200;
/// The largest text that is part of an answer, and the largest file that is fetched.
const TEXT: usize = 64 * 1024;
const LARGEST: u64 = 64 * 1024 * 1024;

/// A file on its way to the core and into the send queue.
pub(super) struct Sending {
    channel: ChannelNo,
    upload: u64,
    name: String,
    data: Vec<u8>,
    protocol: SendProtocol,
    /// So much has gone to the core.
    gone: usize,
    /// It is in the queue as far as known.
    queued: bool,
}

impl Sending {
    pub(super) fn new(
        channel: ChannelNo,
        upload: u64,
        name: String,
        data: Vec<u8>,
        protocol: SendProtocol,
    ) -> Sending {
        Sending { channel, upload, name, data, protocol, gone: 0, queued: false }
    }

    /// The next piece for the core.
    pub(super) fn piece(&mut self, session: &mut Session, job: &mut Asking) {
        let offset = self.gone;
        self.gone = self.data.len().min(offset + PIECE);
        session.ask(job, |request| Command::Upload {
            request,
            upload: self.upload,
            name: self.name.clone(),
            offset: offset as u64,
            data: self.data[offset..self.gone].to_vec(),
            last: self.gone == self.data.len(),
        });
    }

    pub(super) fn step(
        &mut self,
        session: &mut Session,
        job: &mut Asking,
        event: Option<&Event>,
        now: Instant,
        until: &mut Instant,
    ) -> Result<Option<Value>, String> {
        let taken = match event {
            Some(Event::Uploaded { request, path, error }) if *job.request == Some(*request) => {
                if !error.is_empty() {
                    return Err(format!("{}: {error}", self.name));
                }
                if self.gone < self.data.len() {
                    self.piece(session, job);
                    *until = now + ANSWER;
                    return Ok(None);
                }
                if !session.is_up(self.channel) {
                    return Err(format!("channel {} is no longer connected", self.channel));
                }
                let source = SendSource::File { path: path.into(), parts: None };
                let file = SendFile {
                    source,
                    protocol: self.protocol,
                    text_before: None,
                    text_after: None,
                    part_kb: None,
                };
                session.tell(job, Command::SendFile { channel: self.channel, file });
                self.queued = true;
                *until = now + TAKEN;
                return Ok(None);
            }
            _ if !self.queued => false,
            Some(Event::SendQueue { channel, files, .. }) => {
                *channel == self.channel && !files.is_empty()
            }
            Some(Event::Transfer { channel, progress: Some(_) }) => *channel == self.channel,
            // (why it cannot be sent)
            Some(Event::Message { text }) => return Err(text::plain(text)),
            _ => now >= *until,
        };
        Ok(taken.then(|| {
            json!({ "channel": self.channel.get(), "file": self.name, "bytes": self.data.len() })
        }))
    }
}

/// The list of the received files, or one of them on its way here.
pub(super) struct Fetching {
    name: Option<String>,
    /// The folder is asked for; None: the places.
    folder: bool,
    path: String,
    data: Vec<u8>,
}

impl Fetching {
    pub(super) fn new(name: Option<String>) -> Fetching {
        Fetching { name, folder: false, path: String::new(), data: Vec::new() }
    }

    fn piece(&self, session: &mut Session, job: &mut Asking) {
        let (path, offset) = (self.path.clone(), self.data.len() as u64);
        session.ask(job, |request| Command::Download { request, path, offset });
    }

    pub(super) fn step(
        &mut self,
        session: &mut Session,
        job: &mut Asking,
        event: &Event,
        now: Instant,
        until: &mut Instant,
    ) -> Result<Option<Value>, String> {
        let answers = |request: &RequestId| *job.request == Some(*request);
        match event {
            Event::Folder { request, path, entries, error } if answers(request) => {
                if !error.is_empty() {
                    return Err(format!("the folder for received files: {error}"));
                }
                if !self.folder {
                    // (the first place is that of the received files)
                    let place = entries.first().ok_or("the core names no folder")?;
                    self.folder = true;
                    let path = place.name.clone();
                    session.ask(job, |request| Command::ListFolder { request, path });
                    return Ok(None);
                }
                let files = entries.iter().filter(|e| !e.folder);
                let Some(name) = &self.name else { return Ok(Some(list(files))) };
                let file = files.into_iter().find(|e| e.name == *name);
                let file = file.ok_or_else(|| format!("no received file \"{name}\""))?;
                if file.size > LARGEST {
                    return Err(format!("{name}: larger than {} MB", LARGEST / 1024 / 1024));
                }
                self.path = in_folder(path, name);
                self.piece(session, job);
                *until = now + ANSWER;
            }
            Event::Downloaded { request, size, data, error, .. } if answers(request) => {
                let name = self.name.clone().unwrap_or_default();
                if !error.is_empty() {
                    return Err(format!("{name}: {error}"));
                }
                self.data.extend_from_slice(data);
                // (one that grows is taken as long as it was)
                let all = self.data.len() as u64 >= *size || data.is_empty();
                if !all && self.data.len() as u64 <= LARGEST {
                    self.piece(session, job);
                    *until = now + ANSWER;
                    return Ok(None);
                }
                let folder = session.folder.as_ref().ok_or("no folder for files")?;
                let saved = folder.write(&name, &self.data)?;
                let mut answer = json!({
                    "name": name, "bytes": self.data.len(), "saved": saved.to_string_lossy(),
                });
                if self.data.len() <= TEXT && is_text(&self.data) {
                    let text = paxcore::text::decode(&self.data).replace("\r\n", "\n");
                    answer["text"] = text::plain(&text.replace('\r', "\n")).into();
                }
                return Ok(Some(answer));
            }
            _ => {}
        }
        Ok(None)
    }
}

fn list<'a>(files: impl Iterator<Item = &'a FolderEntry>) -> Value {
    let mut files: Vec<&FolderEntry> = files.collect();
    files.sort_by(|a, b| b.modified.cmp(&a.modified));
    let one = |f: &&FolderEntry| json!({ "name": f.name, "size": f.size, "changed": f.modified });
    let shown: Vec<Value> = files.iter().take(LIST).map(one).collect();
    json!({ "found": files.len(), "files": shown })
}

/// The file `name` in the folder `path` of the core's computer, which may have another system.
fn in_folder(path: &str, name: &str) -> String {
    let windows = path.contains('\\') && !path.starts_with('/');
    let sep = if path.ends_with(['/', '\\']) {
        ""
    } else if windows {
        "\\"
    } else {
        "/"
    };
    format!("{path}{sep}{name}")
}

/// Whether the content is a text: no control characters but line ends, tabs, page ends and the
/// end mark of DOS.
fn is_text(data: &[u8]) -> bool {
    data.iter().all(|&b| b >= 0x20 || matches!(b, b'\r' | b'\n' | b'\t' | 0x0C | 0x1A))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_those_of_the_core() {
        assert_eq!(in_folder(r"C:\Paxon\In", "a.txt"), r"C:\Paxon\In\a.txt");
        assert_eq!(in_folder("/var/lib/paxon", "a.txt"), "/var/lib/paxon/a.txt");
        assert_eq!(in_folder("/", "a.txt"), "/a.txt");
    }

    #[test]
    fn text_is_told_from_data() {
        assert!(is_text("Grüße\r\n\u{1a}".as_bytes()));
        assert!(!is_text(b"PK\x03\x04"));
    }
}
