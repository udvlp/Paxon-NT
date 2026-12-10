//! Errors of the byte stream to a TNC: opening the port, reading and writing.

use std::fmt;
use std::io;

use crate::{Detail, StreamFault};

/// Why the port of a TNC could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// No port is set.
    NoPort,
    /// The serial port could not be opened or set up.
    Serial { port: String, source: serialport::Error },
    /// A port name that is no serial port (a named pipe) could not be opened.
    File { port: String, source: io::Error },
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::NoPort => f.write_str("no port set"),
            OpenError::Serial { port, source } => write!(f, "{port}: {source}"),
            OpenError::File { port, source } => write!(f, "{port}: {source}"),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OpenError::NoPort => None,
            OpenError::Serial { source, .. } => Some(source),
            OpenError::File { source, .. } => Some(source),
        }
    }
}

/// A failure of the open byte stream; the device ends with it.
#[derive(Debug)]
pub enum StreamError {
    /// Bytes could not be written in time.
    WriteTimeout,
    Write(io::Error),
    /// The other end has closed the stream.
    Closed,
    Read(io::Error),
}

impl StreamError {
    /// The failure as the status of the device shows it.
    pub fn fault(&self) -> StreamFault {
        match self {
            StreamError::WriteTimeout => StreamFault::WriteTimeout,
            StreamError::Write(e) => StreamFault::Write(e.to_string()),
            StreamError::Closed => StreamFault::Closed,
            StreamError::Read(e) => StreamFault::Read(e.to_string()),
        }
    }
}

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fault().fmt(f)
    }
}

impl From<&StreamError> for Detail {
    fn from(e: &StreamError) -> Detail {
        Detail::Stream(e.fault())
    }
}

impl From<&OpenError> for Detail {
    fn from(e: &OpenError) -> Detail {
        match e {
            OpenError::NoPort => Detail::NoPort,
            OpenError::Serial { port, source } => {
                Detail::OpenFailed { port: port.clone(), error: source.to_string() }
            }
            OpenError::File { port, source } => {
                Detail::OpenFailed { port: port.clone(), error: source.to_string() }
            }
        }
    }
}

impl std::error::Error for StreamError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StreamError::Write(e) | StreamError::Read(e) => Some(e),
            StreamError::WriteTimeout | StreamError::Closed => None,
        }
    }
}
