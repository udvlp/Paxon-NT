//! Errors of the byte stream to a TNC: opening the port, reading and writing.

use std::fmt;
use std::io;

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
            OpenError::NoPort => f.write_str(i18n::tr!(i18n::tnc::TNC_NO_PORT)),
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

impl fmt::Display for StreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StreamError::WriteTimeout => f.write_str("WriteFile: Timeout"),
            StreamError::Write(e) => write!(f, "WriteFile: {e}"),
            StreamError::Closed => f.write_str("ReadFile: Verbindung beendet"),
            StreamError::Read(e) => write!(f, "ReadFile: {e}"),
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
