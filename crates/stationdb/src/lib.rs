//! The station database: entries, search, import of the database file of the earlier Paxon
//! (Delphi), the logic of the station database dialogs.
//!
//! The stations are kept in memory ([`Repository`]) and stored as one JSON file
//! ([`NATIVE_FILE`], [`StationDatabase`] is the repository with its file), replaced
//! atomically on save, so no start-up check and repair is needed, and the file is readable on
//! every platform. The old OLE compound file is imported once ([`legacy`]) and can be exported
//! again.
//!
//! Passwords are stored in plain text (decided in the review 12/2026). Callers that share the
//! database between threads wrap it in a mutex.

mod codec;
mod edit;
mod file;
pub mod legacy;
mod model;
mod repo;
mod store;

pub use codec::{comma_text, decode_ansi, encode_ansi, parse_comma_text};
pub use edit::{GeneralFields, password_dialog_ok, truncate_notes, validate_new_call};
pub use model::{
    Entry, IncomingConnect, MAX_NOTES_CHARS, Password, PasswordKey, PasswordKind, PasswordMethod,
    SoundSetting, StationType, TextSetting, normalize_call, strip_ssid,
};
pub use repo::{
    AddError, MAX_REMOTE_NAME, MergedStation, NameReply, Repository, compare_calls, find_prefix,
    sanitize_remote_name,
};
pub use store::{
    LEGACY_FILE, LoadError, NATIVE_FILE, OpenOutcome, SkippedStation, Snapshot, StationDatabase,
};
