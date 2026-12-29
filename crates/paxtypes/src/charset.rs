//! The character set for the other station.

use serde::{Deserialize, Serialize};

/// The character set a connection sends text in (menu Connection › Character set). Received
/// text is always read character by character, as UTF-8 where the bytes form a UTF-8
/// character, else as code page 1252.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Charset {
    /// UTF-8 once the other station has written UTF-8, else code page 1252.
    Auto,
    /// Code page 1252 (the Latin-1 of Windows); the default.
    #[default]
    Latin1,
    /// UTF-8.
    Utf8,
}

impl Charset {
    /// Whether it is the default, which is not stored.
    pub fn is_default(&self) -> bool {
        *self == Charset::default()
    }
}
