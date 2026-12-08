//! The station database: entries, search, import of the database file of the earlier Paxon
//! (Delphi), the logic of the station database dialogs.
//!
//! The stations are kept in memory and stored as one JSON file ([`NATIVE_FILE`]), replaced
//! atomically on save, so no start-up check and repair is needed, and the file is readable on
//! every platform. The old OLE compound file is imported once ([`legacy`]) and can be exported
//! again.
//!
//! Passwords are stored in plain text (decided in the review 12/2026). Callers that share the
//! database between threads wrap it in a mutex.

mod codec;
mod db;
mod edit;
pub mod legacy;
mod model;

pub use codec::{comma_text, decode_ansi, encode_ansi, parse_comma_text};
pub use db::{
    AddError, LEGACY_FILE, MAX_REMOTE_NAME, NATIVE_FILE, NameReply, OpenOutcome, StationDatabase,
    compare_calls, find_prefix, sanitize_remote_name,
};
pub use edit::{
    GeneralFields, password_dialog_ok, password_rows, truncate_notes, validate_new_call,
};
pub use model::{
    Entry, IncomingConnect, MAX_NOTES_CHARS, Password, PasswordKey, PasswordKind, PasswordMethod,
    SoundSetting, StationType, TextSetting, normalize_call, strip_ssid,
};
