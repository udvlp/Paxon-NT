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

pub fn encode<T: Serialize>(v: &T) -> Vec<u8> {
    let mut bytes = Vec::new();
    // writing into a Vec fails only for a type serde cannot serialize
    ciborium::into_writer(v, &mut bytes).expect("serializable");
    bytes
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    ciborium::from_reader(bytes).map_err(|e| Error::Decode(e.to_string()))
}
