//! What goes through the encrypted connection, as CBOR.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::Error;

/// Each side's first message: who it is and what it knows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// The program version ("4.0.4034").
    pub program: String,
    /// The client's name (the computer, the app) or the core's.
    pub name: String,
    /// The messages this side knows beyond those of its protocol version (their `t`): what
    /// the other side may send it.
    #[serde(default)]
    pub knows: Vec<String>,
    /// The newest protocol version this side speaks (0: not told, before 4.0.4041), set by
    /// [`crate::stream`]: an app in the version before the core's sees here that a newer one
    /// is due (K-2).
    #[serde(default)]
    pub protocol: u16,
    /// This side reads deflated messages ([`crate::stream::LAST_DEFLATED`]; from 4.0.4070, beyond
    /// protocol version 2), set by [`crate::stream`].
    #[serde(default)]
    pub deflate: bool,
}

impl Hello {
    /// As CBOR. Like [`Hello::read`] not generic: its code is in the program once, not once in
    /// each crate that shakes hands.
    pub(crate) fn write(&self) -> Result<Vec<u8>, Error> {
        try_encode(self)
    }

    pub(crate) fn read(bytes: &[u8]) -> Result<Hello, Error> {
        decode(bytes)
    }
}

/// From a client to the core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToCore<C> {
    Command {
        command: C,
    },
    /// Sent when nothing else was for a while; the core ends a connection silent for long.
    Heartbeat,
    #[serde(other)]
    Unknown,
}

/// From the core to a client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToClient<E> {
    /// An event, numbered for the client to name the last one it has when it connects again.
    Event {
        seq: u64,
        event: E,
    },
    Heartbeat,
    #[serde(other)]
    Unknown,
}

/// `v` as CBOR, for a value that always serializes (the tests' and the golden files'); a
/// message to a peer goes through [`try_encode`].
pub fn encode<T: Serialize>(v: &T) -> Vec<u8> {
    try_encode(v).expect("serializable")
}

/// `v` as CBOR; an error for a value serde cannot write (a path that is no Unicode, CC-31).
pub fn try_encode<T: Serialize>(v: &T) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    ciborium::into_writer(v, &mut bytes).map_err(|e| Error::Encode(e.to_string()))?;
    Ok(bytes)
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    ciborium::from_reader(bytes).map_err(|e| Error::Decode(e.to_string()))
}
