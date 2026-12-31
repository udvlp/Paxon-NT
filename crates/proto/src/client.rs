//! The client's side of the handshake and the messages after it, without I/O: what comes in is
//! handed over, what is to go out comes back. [`crate::stream`] runs it over a blocking
//! transport, the window in a browser on the events of a WebSocket.

use serde::Serialize;

use crate::deflate::{deflate, inflate};
use crate::noise::{Initiator, NOISE_MAX, Opener, PIECE, Sealer};
use crate::stream::{
    LAST, LAST_DEFLATED, MAX_HANDSHAKE, MAX_KEY_NAME, MAX_MESSAGE, MORE, PIECE_DATA, prolog,
};
use crate::{Error, Hello, Key, PRELUDE_LEN, Prelude, Role, try_encode};

/// What a client waits for.
enum State {
    /// The core's prelude.
    Prelude,
    /// The program version of a core that speaks another protocol version.
    Refused { protocol: u16 },
    /// The core's message of the Noise handshake.
    Answer { initiator: Box<Initiator>, version: u16 },
    /// The core's [`Hello`].
    Hello { packer: Packer, unpacker: Unpacker, version: u16 },
    /// It is over.
    Over,
}

/// The handshake of a client: prelude, key name, Noise, [`Hello`]. Give it each message of the
/// core ([`Handshake::receive`]) until it is [`Progress::Done`].
pub struct Handshake {
    prelude: [u8; PRELUDE_LEN],
    mine: Prelude,
    key_name: String,
    key: Key,
    hello: Hello,
    state: State,
}

/// What a message of the core came to.
pub enum Progress {
    /// These are to be sent; the core answers.
    Send(Vec<Vec<u8>>),
    /// More is to come before there is something to do.
    More,
    Done(Box<Greeted>),
}

/// The handshake is over.
pub struct Greeted {
    pub packer: Packer,
    pub unpacker: Unpacker,
    /// The core's [`Hello`].
    pub hello: Hello,
    /// The protocol version of the session.
    pub version: u16,
}

impl Handshake {
    /// Starts it as a client of protocol `version`: with the first message to send.
    pub fn start(
        version: u16,
        role: Role,
        (key_name, key): (&str, &Key),
        hello: &Hello,
    ) -> Result<(Handshake, Vec<u8>), Error> {
        if key_name.len() > MAX_KEY_NAME {
            return Err(Error::UnknownKey(key_name.into()));
        }
        let mine = Prelude { version, role };
        let prelude = mine.to_bytes();
        let handshake = Handshake {
            prelude,
            mine,
            key_name: key_name.into(),
            key: key.clone(),
            hello: hello.clone(),
            state: State::Prelude,
        };
        Ok((handshake, prelude.to_vec()))
    }

    /// The longest message the core may send now.
    pub fn longest(&self) -> usize {
        match self.state {
            State::Prelude => PRELUDE_LEN,
            State::Refused { .. } | State::Answer { .. } => MAX_HANDSHAKE,
            State::Hello { .. } | State::Over => NOISE_MAX,
        }
    }

    /// The core's next message.
    pub fn receive(&mut self, message: &[u8]) -> Result<Progress, Error> {
        if message.len() > self.longest() {
            return Err(Error::TooLarge(message.len()));
        }
        match std::mem::replace(&mut self.state, State::Over) {
            State::Prelude => self.prelude(message),
            State::Refused { protocol } => {
                let program = String::from_utf8(message.to_vec()).unwrap_or_default();
                Err(Error::Version { protocol, program })
            }
            State::Answer { initiator, version } => {
                let session = initiator.finish(message)?;
                let mut packer = Packer::new(session.sealer);
                let unpacker = Unpacker::new(session.opener);
                let hello =
                    Hello { protocol: self.mine.version, deflate: true, ..self.hello.clone() };
                let out = packer.pack(&hello.write()?)?;
                self.state = State::Hello { packer, unpacker, version };
                Ok(Progress::Send(out))
            }
            State::Hello { mut packer, mut unpacker, version } => match unpacker.take(message)? {
                None => {
                    self.state = State::Hello { packer, unpacker, version };
                    Ok(Progress::More)
                }
                Some(m) => {
                    let hello = Hello::read(&m)?;
                    packer.deflate = hello.deflate;
                    Ok(Progress::Done(Box::new(Greeted { packer, unpacker, hello, version })))
                }
            },
            State::Over => Err(Error::NotPaxon),
        }
    }

    fn prelude(&mut self, message: &[u8]) -> Result<Progress, Error> {
        let theirs: [u8; PRELUDE_LEN] = message.try_into().map_err(|_| Error::NotPaxon)?;
        let core = Prelude::parse(&theirs)?;
        if core.role != Role::Core {
            return Err(Error::NotPaxon);
        }
        let version = self.mine.version;
        let fits = match self.mine.role {
            Role::App => core.version.abs_diff(version) <= 1 && core.version <= version,
            _ => core.version == version,
        };
        if !fits {
            // the core refused: its program version follows
            self.state = State::Refused { protocol: core.version };
            return Ok(Progress::More);
        }
        let (initiator, first) =
            Initiator::start(&self.key, &prolog(&self.prelude, &theirs, &self.key_name))?;
        self.state = State::Answer { initiator: Box::new(initiator), version: core.version };
        Ok(Progress::Send(vec![self.key_name.clone().into_bytes(), first]))
    }

    /// The connection ended with `e` while the core's next message was waited for: what that
    /// says.
    pub fn ended(&self, e: Error) -> Error {
        match (&self.state, e) {
            (State::Refused { protocol }, _) => {
                Error::Version { protocol: *protocol, program: String::new() }
            }
            // a core without the key closes: no answer (one that has not answered in time says
            // nothing of the key)
            (State::Answer { .. }, Error::Io(e)) if closed(&e) => {
                Error::UnknownKey(self.key_name.clone())
            }
            (_, e) => e,
        }
    }
}

/// Whether the other end has closed the connection.
pub(crate) fn closed(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    matches!(e.kind(), UnexpectedEof | ConnectionReset | ConnectionAborted | BrokenPipe)
}

/// Makes messages into sealed pieces, each a message of the transport.
pub struct Packer {
    sealer: Sealer,
    /// The other side reads deflated messages, as its [`Hello`] says.
    pub(crate) deflate: bool,
}

impl Packer {
    pub(crate) fn new(sealer: Sealer) -> Packer {
        Packer { sealer, deflate: false }
    }

    /// The pieces of `message` (CBOR).
    pub fn pack_message<T: Serialize>(&mut self, message: &T) -> Result<Vec<Vec<u8>>, Error> {
        self.pack(&try_encode(message)?)
    }

    /// The pieces of a message that is CBOR already ([`try_encode`]).
    pub fn pack(&mut self, plain: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        let mut out = Vec::with_capacity(plain.len() / PIECE_DATA + 1);
        self.pack_to(plain, |sealed| {
            out.push(sealed);
            Ok(())
        })?;
        Ok(out)
    }

    /// As [`Packer::pack`], each piece given to `write` once it is sealed.
    pub fn pack_to(
        &mut self,
        plain: &[u8],
        mut write: impl FnMut(Vec<u8>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if plain.len() > MAX_MESSAGE {
            return Err(Error::Encode(format!("{} bytes", plain.len())));
        }
        let deflated = if self.deflate { deflate(plain) } else { None };
        let last = if deflated.is_some() { LAST_DEFLATED } else { LAST };
        let plain = deflated.as_deref().unwrap_or(plain);
        let mut piece = Vec::with_capacity(PIECE.min(plain.len() + 1));
        let mut pieces = plain.chunks(PIECE_DATA).peekable();
        // an empty message is one piece without data
        if pieces.peek().is_none() {
            return write(self.sealer.seal(&[LAST])?);
        }
        while let Some(p) = pieces.next() {
            piece.clear();
            piece.push(if pieces.peek().is_some() { MORE } else { last });
            piece.extend_from_slice(p);
            write(self.sealer.seal(&piece)?)?;
        }
        Ok(())
    }
}

/// Makes the sealed pieces into messages again.
pub struct Unpacker {
    opener: Opener,
    /// What has come of the message.
    message: Vec<u8>,
}

impl Unpacker {
    pub(crate) fn new(opener: Opener) -> Unpacker {
        Unpacker { opener, message: Vec::new() }
    }

    /// The next piece: with the last one the message, for [`crate::decode`].
    pub fn take(&mut self, sealed: &[u8]) -> Result<Option<Vec<u8>>, Error> {
        let piece = self.opener.open(sealed)?;
        let (&flag, data) = piece.split_first().ok_or(Error::Crypto)?;
        if self.message.len() + data.len() > MAX_MESSAGE {
            return Err(Error::TooLarge(self.message.len() + data.len()));
        }
        self.message.extend_from_slice(data);
        match flag {
            LAST => Ok(Some(std::mem::take(&mut self.message))),
            LAST_DEFLATED => inflate(&std::mem::take(&mut self.message)).map(Some),
            MORE => Ok(None),
            _ => Err(Error::Crypto),
        }
    }
}
