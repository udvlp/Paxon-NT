//! The files of PaxNet's mailbox, in the folder `<stem>-mailbox` beside the settings:
//! `mail/<board or callsign>/000031.msg` with a message each ([`Head::file`]), `users.toml` with
//! the visitors and the number of the next message.

use portable::fs;
use std::collections::BTreeMap;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

use paxcore::mailbox::{Done, Head, Store, Task, User, Users, is_place, text_has};
use paxon_base::log;
use paxon_base::private::write_private;

/// Bytes of a file at most that may be one of the mailbox.
const MAX_FILE: u64 = 32 * 1024 * 1024;
/// Bytes read of each file at the start: a head is much shorter.
const START: u64 = 1024;

pub struct MailFiles {
    folder: PathBuf,
    /// The messages there are, and where: none ever takes the place of another.
    places: BTreeMap<u32, String>,
    /// The highest number of a file, a broken one included.
    last: u32,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct UsersFile {
    /// The number the next message gets.
    #[serde(default)]
    next: u32,
    #[serde(default)]
    users: BTreeMap<String, UserEntry>,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct UserEntry {
    name: String,
    last: i64,
    seen: u32,
    logins: u32,
}

fn told(path: &Path, e: &dyn std::fmt::Display) {
    log::error(format_args!("mailbox: {}: {e}", path.display()));
}

/// Makes the folder and those above it; only the user may look into it.
#[cfg(target_family = "wasm")]
fn make_folder(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

/// Makes the folder and those above it; only the user may look into it.
#[cfg(not(target_family = "wasm"))]
fn make_folder(path: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

/// None: there is no such file or folder.
fn there<T>(r: io::Result<T>) -> io::Result<Option<T>> {
    match r {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

impl MailFiles {
    pub fn new(folder: PathBuf) -> MailFiles {
        MailFiles { folder, places: BTreeMap::new(), last: 0 }
    }

    fn mail(&self) -> PathBuf {
        self.folder.join("mail")
    }

    fn file(&self, to: &str, id: u32) -> PathBuf {
        self.mail().join(to).join(format!("{id:06}.msg"))
    }

    fn users(&self) -> PathBuf {
        self.folder.join("users.toml")
    }

    /// The heads of all messages. A file that is none is passed over; a folder that cannot be
    /// read is an error, or its messages would seem to be gone.
    fn heads(&mut self) -> io::Result<Vec<Head>> {
        (self.places, self.last) = Default::default();
        let mut heads = Vec::new();
        let Some(folders) = there(fs::read_dir(self.mail()))? else { return Ok(heads) };
        let mut folders = folders.collect::<io::Result<Vec<_>>>()?;
        folders.sort_by_key(|f| f.file_name());
        for folder in folders {
            let name = folder.file_name();
            let Some(to) = name.to_str().filter(|n| is_place(n)) else { continue };
            if !folder.file_type()?.is_dir() {
                continue;
            }
            for file in fs::read_dir(folder.path())? {
                let path = file?.path();
                if path.extension().is_none_or(|e| e != "msg") {
                    continue;
                }
                match self.head(&path, to) {
                    Ok(head) => {
                        self.places.insert(head.id, to.to_string());
                        heads.push(head);
                    }
                    Err(e) => told(&path, &e),
                }
            }
        }
        Ok(heads)
    }

    /// The head of the message in a file of the folder `to`.
    fn head(&mut self, path: &Path, to: &str) -> Result<Head, String> {
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or_default();
        let digits = name.bytes().all(|b| b.is_ascii_digit());
        let id = name.parse().ok().filter(|id| digits && *id > 0 && format!("{id:06}") == name);
        let id = id.ok_or("no number of a message")?;
        self.last = self.last.max(id);
        let head = read_head(path, id)?;
        if head.to != to {
            return Err(format!("it is to {}", head.to));
        }
        match self.places.get(&id) {
            Some(there) => Err(format!("{there} has a message of this number")),
            None => Ok(head),
        }
    }

    fn read_users(&self) -> io::Result<(Users, u32)> {
        let path = self.users();
        let Some(text) = there(fs::read(&path))? else { return Ok(Default::default()) };
        let text = String::from_utf8_lossy(&text);
        let file = toml::from_str::<UsersFile>(&text).unwrap_or_else(|e| {
            // (it is written anew soon)
            told(&path, &e);
            let _ = fs::rename(&path, path.with_extension("bad"));
            UsersFile::default()
        });
        let user = |(call, u): (String, UserEntry)| {
            let UserEntry { name, last, seen, logins } = u;
            (call, User { name, last, seen, logins })
        };
        Ok((file.users.into_iter().map(user).collect(), file.next))
    }

    fn load(&mut self) -> io::Result<Done> {
        let (users, next) = self.read_users()?;
        let heads = self.heads()?;
        Ok(Done::Loaded { heads, users, next: next.max(self.last.saturating_add(1)) })
    }

    fn store(&mut self, head: &Head, text: &[u8]) -> io::Result<()> {
        let path = self.file(&head.to, head.id);
        if !is_place(&head.to) || self.places.contains_key(&head.id) || path.try_exists()? {
            return Err(ErrorKind::AlreadyExists.into());
        }
        make_folder(path.parent().unwrap_or(&self.folder))?;
        write_private(&path, &head.file(text))?;
        self.places.insert(head.id, head.to.clone());
        Ok(())
    }

    /// Stores the text of the message `of` with the head.
    fn copy(&mut self, head: &Head, of: u32, to: &str) -> io::Result<()> {
        let (_, text) = read_mail(&self.file(to, of), of).map_err(io::Error::other)?;
        self.store(head, &text)
    }

    /// Whether there is `part` in the text of the message.
    fn has(&self, id: u32, to: &str, part: &str) -> bool {
        let path = self.file(to, id);
        let text = read_mail(&path, id).inspect_err(|e| told(&path, e));
        text.is_ok_and(|(_, text)| text_has(&text, part))
    }

    /// Takes the messages away, and folders that are empty then.
    fn remove(&mut self, gone: &[(u32, String)]) {
        for (id, to) in gone {
            if self.places.get(id) != Some(to) {
                continue;
            }
            let path = self.file(to, *id);
            match there(fs::remove_file(&path)) {
                Ok(_) => {
                    self.places.remove(id);
                }
                // (it is there again after the next start, and goes then)
                Err(e) => told(&path, &e),
            }
            if let Some(folder) = path.parent() {
                let _ = fs::remove_dir(folder);
            }
        }
    }

    fn change(&self, head: &Head) -> Result<(), String> {
        let path = self.file(&head.to, head.id);
        let (_, text) = read_mail(&path, head.id)?;
        write_private(&path, &head.file(&text)).map_err(|e| e.to_string())
    }

    fn write_users(&self, next: u32, users: Users) -> io::Result<()> {
        let entry = |(call, u): (String, User)| {
            let User { name, last, seen, logins } = u;
            (call, UserEntry { name, last, seen, logins })
        };
        let file = UsersFile { next, users: users.into_iter().map(entry).collect() };
        let text = toml::to_string(&file).map_err(io::Error::other)?;
        make_folder(&self.folder)?;
        write_private(&self.users(), text.as_bytes())
    }
}

/// The file of a message, and its length.
fn open_mail(path: &Path) -> Result<(fs::File, u64), String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len > MAX_FILE { Err("too long for a message".into()) } else { Ok((file, len)) }
}

const NO_MESSAGE: &str = "no message, or not all of it";

/// The head of the message `id` in the file, without reading its text; the length of the file
/// tells whether that is whole.
fn read_head(path: &Path, id: u32) -> Result<Head, String> {
    let (file, len) = open_mail(path)?;
    let mut start = Vec::new();
    file.take(START).read_to_end(&mut start).map_err(|e| e.to_string())?;
    match Head::read_start(id, &start, len) {
        Some((head, _)) => Ok(head),
        // (one of a newer program may have a longer head)
        None if len > START => read_mail(path, id).map(|(head, _)| head),
        None => Err(NO_MESSAGE.into()),
    }
}

/// The message `id` in the file, with its text.
fn read_mail(path: &Path, id: u32) -> Result<(Head, Vec<u8>), String> {
    let (mut from, _) = open_mail(path)?;
    let mut file = Vec::new();
    from.read_to_end(&mut file).map_err(|e| e.to_string())?;
    let (head, at) = Head::read_file(id, &file).ok_or(NO_MESSAGE)?;
    file.drain(..at);
    Ok((head, file))
}

impl Store for MailFiles {
    fn perform(&mut self, task: Task) -> Option<Done> {
        match task {
            Task::Load => Some(self.load().unwrap_or_else(|e| {
                told(&self.folder, &e);
                Done::NotLoaded
            })),
            Task::Store { head, text } => {
                let done = self.store(&head, &text);
                if let Err(e) = &done {
                    told(&self.file(&head.to, head.id), e);
                }
                Some(Done::Stored { id: head.id, stored: done.is_ok() })
            }
            Task::Copy { head, of, to } => {
                let done = self.copy(&head, of, &to);
                if let Err(e) = &done {
                    told(&self.file(&head.to, head.id), e);
                }
                Some(Done::Stored { id: head.id, stored: done.is_ok() })
            }
            Task::Search { who, among, part } => {
                let has = |(id, to): &(u32, String)| self.has(*id, to, &part).then_some(*id);
                Some(Done::Found { who, ids: among.iter().filter_map(has).collect() })
            }
            Task::Remove(gone) => {
                self.remove(&gone);
                None
            }
            Task::Text { who, id, to } => {
                let path = self.file(&to, id);
                let text = read_mail(&path, id).inspect_err(|e| told(&path, e));
                Some(Done::Text { who, id, text: text.ok().map(|(_, text)| text) })
            }
            Task::Change(heads) => {
                for h in heads {
                    if let Err(e) = self.change(&h) {
                        told(&self.file(&h.to, h.id), &e);
                    }
                }
                None
            }
            Task::Users { next, users } => {
                if let Err(e) = self.write_users(next, users) {
                    told(&self.users(), &e);
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(id: u32, to: &str) -> Head {
        let date = 1_798_614_120 + i64::from(id);
        let title = "Gr\u{FC}\u{DF}e".into();
        Head { id, from: "DL1ABC".into(), to: to.into(), date, size: 5, title, ..Head::default() }
    }

    fn store(m: &mut MailFiles, head: Head) -> bool {
        let done = m.perform(Task::Store { head, text: b"a\r\n\xFF\0".to_vec() });
        matches!(done, Some(Done::Stored { stored: true, .. }))
    }

    fn load(folder: &Path) -> (MailFiles, Vec<Head>, Users, u32) {
        let mut m = MailFiles::new(folder.into());
        match m.perform(Task::Load) {
            Some(Done::Loaded { heads, users, next }) => (m, heads, users, next),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn messages_are_there_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("paxon-mailbox");
        let (mut m, heads, users, next) = load(&folder);
        assert!(heads.is_empty() && users.is_empty() && next == 1 && !folder.exists());
        assert!(store(&mut m, head(1, "DL2XYZ")) && store(&mut m, head(2, "ALL")));
        // no message takes the place of another
        assert!(!store(&mut m, head(1, "DL2XYZ")) && !store(&mut m, head(2, "NEWS")));
        assert!(!store(&mut m, head(3, "../X")));
        let erased = Head { erased: Some((1_798_700_000, "DL1ABC".into())), ..head(2, "ALL") };
        assert_eq!(m.perform(Task::Change(vec![erased.clone()])), None);
        let user = User { name: "J\u{F6}rg \"x\"".into(), last: 5, seen: 2, logins: 3 };
        let users = Users::from([("DL2XYZ".to_string(), user)]);
        m.perform(Task::Users { next: 9, users: users.clone() });

        let (mut m, mut heads, there, next) = load(&folder);
        heads.sort_by_key(|h| h.id);
        assert_eq!((heads, there, next), (vec![head(1, "DL2XYZ"), erased], users, 9));
        let text = m.perform(Task::Text { who: 7, id: 2, to: "ALL".into() });
        assert_eq!(text, Some(Done::Text { who: 7, id: 2, text: Some(b"a\r\n\xFF\0".to_vec()) }));
        let none = m.perform(Task::Text { who: 7, id: 3, to: "ALL".into() });
        assert_eq!(none, Some(Done::Text { who: 7, id: 3, text: None }));
        assert!(!store(&mut m, head(1, "ALL")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for (path, mode) in [("mail/DL2XYZ", 0o700), ("mail/DL2XYZ/000001.msg", 0o600)] {
                let rights = fs::metadata(folder.join(path)).unwrap().permissions().mode();
                assert_eq!(rights & 0o777, mode, "{path}");
            }
        }
    }

    #[test]
    fn messages_move_and_go() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, ..) = load(dir.path());
        assert!(store(&mut m, head(1, "ALL")) && store(&mut m, head(2, "ALL")));
        let copy = |m: &mut MailFiles, head: Head, of| {
            m.perform(Task::Copy { head, of, to: "ALL".into() })
        };
        let stored = |id, stored| Some(Done::Stored { id, stored });
        assert_eq!(copy(&mut m, head(3, "NEWS"), 1), stored(3, true));
        assert_eq!(copy(&mut m, head(4, "NEWS"), 9), stored(4, false));
        let text = |m: &mut MailFiles, id, to: &str| match m.perform(Task::Text {
            who: 7,
            id,
            to: to.into(),
        }) {
            Some(Done::Text { text, .. }) => text,
            other => panic!("{other:?}"),
        };
        assert_eq!(text(&mut m, 3, "NEWS"), Some(b"a\r\n\xFF\0".to_vec()));
        let among = vec![(1, "ALL".into()), (3, "NEWS".into()), (4, "NEWS".into())];
        let find = |part: &str| Task::Search { who: 7, among: among.clone(), part: part.into() };
        assert_eq!(m.perform(find("A")), Some(Done::Found { who: 7, ids: vec![1, 3] }));
        assert_eq!(m.perform(find("b")), Some(Done::Found { who: 7, ids: Vec::new() }));
        // (only where the message is)
        let gone = [(1, "ALL"), (2, "NEWS"), (3, "NEWS"), (8, "../x")];
        m.perform(Task::Remove(gone.map(|(id, to)| (id, to.to_string())).to_vec()));
        assert!(!dir.path().join("mail/NEWS").exists() && text(&mut m, 2, "ALL").is_some());
        let (_, heads, ..) = load(dir.path());
        assert_eq!(heads, [head(2, "ALL")]);
    }

    /// A message another program holds stays, and goes once it is let go of.
    #[cfg(windows)]
    #[test]
    fn a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (mut m, ..) = load(dir.path());
        assert!(store(&mut m, head(1, "ALL")) && store(&mut m, head(2, "ALL")));
        let path = dir.path().join("mail/ALL/000001.msg");
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        m.remove(&[(1, "ALL".into()), (2, "ALL".into())]);
        assert!(path.exists() && !path.with_file_name("000002.msg").exists());
        // (its number is not given again meanwhile)
        assert!(!store(&mut m, head(1, "ALL")));
        drop(held);
        m.remove(&[(1, "ALL".into())]);
        assert!(!path.exists());
    }

    /// The start reads the beginning of a file alone, but still knows a long message that is not
    /// whole, and a head longer than that.
    #[test]
    fn heads_of_long_messages() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, ..) = load(dir.path());
        let text = vec![b'x'; 3 * START as usize];
        let long = |id| Head { size: text.len() as u32, ..head(id, "ALL") };
        for id in 1..=3 {
            let done = m.perform(Task::Store { head: long(id), text: text.clone() });
            assert_eq!(done, Some(Done::Stored { id, stored: true }));
        }
        let path = |id: u32| dir.path().join(format!("mail/ALL/{id:06}.msg"));
        let whole = fs::read(path(2)).unwrap();
        fs::write(path(2), &whole[..whole.len() - 1]).unwrap();
        let mut newer = format!("New: {}\n", "y".repeat(START as usize)).into_bytes();
        newer.extend(fs::read(path(3)).unwrap());
        fs::write(path(3), newer).unwrap();
        let (mut m, mut heads, ..) = load(dir.path());
        heads.sort_by_key(|h| h.id);
        assert_eq!(heads, [long(1), long(3)]);
        let read = m.perform(Task::Text { who: 7, id: 1, to: "ALL".into() });
        assert_eq!(read, Some(Done::Text { who: 7, id: 1, text: Some(text.clone()) }));
    }

    /// What somebody has put there or a crash has left does not hinder the others.
    #[test]
    fn files_that_are_no_messages() {
        let dir = tempfile::tempdir().unwrap();
        let (mut m, ..) = load(dir.path());
        assert!(store(&mut m, head(4, "ALL")) && store(&mut m, head(5, "DL2XYZ")));
        let mail = dir.path().join("mail");
        let whole = fs::read(mail.join("ALL/000004.msg")).unwrap();
        fs::write(mail.join("ALL/000006.msg"), &whole[..whole.len() - 1]).unwrap();
        fs::write(mail.join("ALL/7.msg"), &whole).unwrap();
        fs::write(mail.join("ALL/000008.tmp"), &whole).unwrap();
        fs::write(mail.join("ALL/x.msg"), b"").unwrap();
        // to somebody else than its folder says, and of a number that is there
        fs::write(mail.join("DL2XYZ/000009.msg"), &whole).unwrap();
        fs::copy(mail.join("DL2XYZ/000005.msg"), mail.join("ALL/000005.msg")).unwrap();
        fs::write(mail.join("readme"), b"").unwrap();
        fs::create_dir(mail.join("lower")).unwrap();
        fs::write(dir.path().join("users.toml"), b"next = \"x\"").unwrap();
        let (mut m, mut heads, users, next) = load(dir.path());
        heads.sort_by_key(|h| h.id);
        assert_eq!(heads, [head(4, "ALL"), head(5, "DL2XYZ")]);
        // (9: the broken ones count)
        assert!(users.is_empty() && next == 10 && dir.path().join("users.bad").exists());
        // the half one is not written over
        assert!(!store(&mut m, head(6, "ALL")) && store(&mut m, head(8, "ALL")));

        // a folder that cannot be read is no empty one
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("mail"), b"").unwrap();
        let mut m = MailFiles::new(dir.path().into());
        assert_eq!(m.perform(Task::Load), Some(Done::NotLoaded));
    }
}
