//! What the mailbox has kept outside: it says what is to be done ([`Task`]), and hears how it
//! went ([`Done`]). Tasks are carried out one after the other.

use std::collections::BTreeMap;

use crate::mail::Head;
use crate::text::to_bytes;

/// A visitor who has been here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct User {
    /// What the mailbox calls them, one character for each byte.
    pub name: String,
    /// The last login (seconds since 1970, UTC).
    pub last: i64,
    /// The highest [`Head::id`] they have seen: later ones are new.
    pub seen: u32,
    pub logins: u32,
}

/// The visitors, by their callsign without SSID.
pub type Users = BTreeMap<String, User>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Task {
    /// The heads of all messages and the visitors are read: [`Done::Loaded`].
    Load,
    /// A new message is written: [`Done::Stored`], once it is safe. It never takes the place of
    /// another.
    Store { head: Head, text: Vec<u8> },
    /// As [`Task::Store`], with the text of the message `of`, which is on (or to) `to`.
    Copy { head: Head, of: u32, to: String },
    /// The text of a message is read for the visitor `who`: [`Done::Text`].
    Text { who: u64, id: u32, to: String },
    /// Which of these messages (each with its board or callsign) have `part` in their texts,
    /// whatever the case of its letters, is looked up for the visitor `who`: [`Done::Found`].
    Search { who: u64, among: Vec<(u32, String)>, part: String },
    /// These messages have other heads now, their texts stay.
    Change(Vec<Head>),
    /// These are gone for good, each with its board or callsign.
    Remove(Vec<(u32, String)>),
    /// The visitors are written; `next`: the number the next message gets.
    Users { next: u32, users: Users },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// `next`: as in [`Task::Users`], 0 if nobody knows.
    Loaded { heads: Vec<Head>, users: Users, next: u32 },
    /// What there is cannot be read now.
    NotLoaded,
    /// The message `id` is stored, or could not be.
    Stored { id: u32, stored: bool },
    /// None: it cannot be read.
    Text { who: u64, id: u32, text: Option<Vec<u8>> },
    /// The numbers of the messages that have the text, in the order asked for.
    Found { who: u64, ids: Vec<u32> },
}

/// Whether `text` has `part` in it, both as bytes on the air, whatever the case of its letters.
pub fn text_has(text: &[u8], part: &str) -> bool {
    let part = to_bytes(part);
    !part.is_empty() && text.windows(part.len()).any(|w| w.eq_ignore_ascii_case(&part))
}

impl Task {
    /// The answer if nothing could be done.
    pub fn failed(self) -> Option<Done> {
        match self {
            Task::Load => Some(Done::NotLoaded),
            Task::Store { head, .. } | Task::Copy { head, .. } => {
                Some(Done::Stored { id: head.id, stored: false })
            }
            Task::Text { who, id, .. } => Some(Done::Text { who, id, text: None }),
            Task::Search { who, .. } => Some(Done::Found { who, ids: Vec::new() }),
            Task::Change(_) | Task::Remove(_) | Task::Users { .. } => None,
        }
    }
}

/// Keeps the messages. A task that has no answer has None.
pub trait Store: Send {
    fn perform(&mut self, task: Task) -> Option<Done>;
}

/// Keeps them as long as the program runs.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub mails: BTreeMap<u32, (Head, Vec<u8>)>,
    pub users: Users,
    pub next: u32,
}

impl Store for Memory {
    fn perform(&mut self, task: Task) -> Option<Done> {
        Some(match task {
            Task::Load => Done::Loaded {
                heads: self.mails.values().map(|(h, _)| h.clone()).collect(),
                users: self.users.clone(),
                next: self.next,
            },
            Task::Store { head, text } => {
                let id = head.id;
                let stored = !self.mails.contains_key(&id);
                if stored {
                    self.mails.insert(id, (head, text));
                }
                Done::Stored { id, stored }
            }
            Task::Copy { head, of, .. } => {
                let text = self.mails.get(&of).map(|(_, t)| t.clone());
                let task = |text| Task::Store { head: head.clone(), text };
                return match text {
                    Some(text) => self.perform(task(text)),
                    None => task(Vec::new()).failed(),
                };
            }
            Task::Search { who, among, part } => {
                let has = |id: &u32| self.mails.get(id).is_some_and(|(_, t)| text_has(t, &part));
                Done::Found { who, ids: among.into_iter().map(|(id, _)| id).filter(has).collect() }
            }
            Task::Remove(gone) => {
                gone.iter().for_each(|(id, _)| drop(self.mails.remove(id)));
                return None;
            }
            Task::Text { who, id, .. } => {
                Done::Text { who, id, text: self.mails.get(&id).map(|(_, t)| t.clone()) }
            }
            Task::Change(heads) => {
                for h in heads {
                    if let Some((head, _)) = self.mails.get_mut(&h.id) {
                        *head = h;
                    }
                }
                return None;
            }
            Task::Users { next, users } => {
                (self.next, self.users) = (next, users);
                return None;
            }
        })
    }
}
