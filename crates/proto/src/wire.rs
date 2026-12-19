//! The messages under the protocol: each unit of it (a prelude, a key name, a message of the
//! handshake, a piece of an encrypted message) is one message of the transport, a binary
//! WebSocket message ([`crate::ws`], or a relay session's). Nothing counts bytes over them.

use crate::Error;

/// Reads whole messages.
pub trait ReadMessage {
    /// The next message, of at most `max` bytes (a longer one: [`Error::TooLarge`]); its memory
    /// grows with the bytes as they come, not with the length the peer claims (CC-8).
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, Error>;
}

/// Writes whole messages.
pub trait WriteMessage {
    fn write_message(&mut self, message: &[u8]) -> Result<(), Error>;

    /// Says goodbye (a WebSocket close); what was written before still goes.
    fn close(&mut self) {}
}

impl<T: ReadMessage + ?Sized> ReadMessage for Box<T> {
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, Error> {
        (**self).read_message(max)
    }
}

impl<T: WriteMessage + ?Sized> WriteMessage for Box<T> {
    fn write_message(&mut self, message: &[u8]) -> Result<(), Error> {
        (**self).write_message(message)
    }

    fn close(&mut self) {
        (**self).close()
    }
}
