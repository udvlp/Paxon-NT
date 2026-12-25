//! The messages between a client and the core as bytes, for both sides.
//!
//! serde makes the code that reads and writes a type anew in every crate that asks for it, and
//! the linker keeps each copy. Commands and events share most of their types (settings, saved
//! connections, stations), so the client's side here and the server in `paxon-core` would each
//! bring them along: a quarter of a megabyte twice. These functions are not generic; whoever
//! reads or writes a [`Command`] or an [`Event`] outside of tests calls them.

use paxcore::{Command, Event};
use proto::{Error, ToClient, ToCore};

/// What a client sends.
pub fn write_command(message: &ToCore<Command>) -> Result<Vec<u8>, Error> {
    proto::try_encode(message)
}

/// What the core gets from a client.
pub fn read_command(bytes: &[u8]) -> Result<ToCore<Command>, Error> {
    proto::decode(bytes)
}

/// What the core sends.
pub fn write_event(message: &ToClient<Event>) -> Result<Vec<u8>, Error> {
    proto::try_encode(message)
}

/// What a client gets from the core.
pub fn read_event(bytes: &[u8]) -> Result<ToClient<Event>, Error> {
    proto::decode(bytes)
}
