use std::fmt;
use std::io;

/// Why a connection failed or a message could not be read.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The peer does not speak this protocol (no `PXNT`, an unknown role).
    NotPaxon,
    /// The peer speaks another protocol version; `program` is its program version if it told.
    Version {
        protocol: u16,
        program: String,
    },
    /// The core has no key of this name (or it was revoked).
    UnknownKey(String),
    /// The handshake or a message did not decrypt: another key, or the data was changed.
    Crypto,
    /// A message longer than allowed ([`crate::stream::MAX_MESSAGE`], or less in the
    /// handshake).
    TooLarge(usize),
    /// A message that is no valid CBOR of the expected type.
    Decode(String),
    /// A message that cannot be written (a path that is no Unicode, CC-31): passed over,
    /// the connection goes on.
    Encode(String),
    /// The core closed on an update request: it is older than update requests.
    NoUpdate,
    /// The WebSocket's opening handshake was refused (the HTTP status: "403 Forbidden").
    Http(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::NotPaxon => f.write_str("not a Paxon core or client"),
            Error::Version { protocol, program } if program.is_empty() => {
                write!(f, "protocol version {protocol}")
            }
            Error::Version { protocol, program } => {
                write!(f, "protocol version {protocol} (Paxon NT {program})")
            }
            Error::UnknownKey(name) => write!(f, "unknown key \"{name}\""),
            Error::Crypto => f.write_str("wrong key or damaged data"),
            Error::TooLarge(n) => write!(f, "message of {n} bytes too large"),
            Error::Decode(e) => write!(f, "unreadable message: {e}"),
            Error::Encode(e) => write!(f, "message not written: {e}"),
            Error::NoUpdate => f.write_str("the core is too old to be updated from here"),
            Error::Http(status) => write!(f, "refused: {status}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}
