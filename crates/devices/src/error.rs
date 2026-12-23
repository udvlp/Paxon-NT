//! Errors of the byte stream to a TNC: opening the port, reading and writing.

use std::fmt;
use std::io;

pub use soundcard::SoundError;

use crate::{AgwpeFault, Detail, StreamFault};

/// Why the port of a TNC could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// No port is set.
    NoPort,
    /// The serial port could not be opened or set up.
    Serial { port: String, source: serialport::Error },
    /// A port name that is no serial port (a named pipe) could not be opened.
    File { port: String, source: io::Error },
    /// An AATiS modem was not found or could not be opened (its name, the error).
    Modem { port: String, error: String },
    /// No TCP connection to a TNC program such as Direwolf (its address "host:port", the
    /// error); the device tries again every [`crate::REOPEN_INTERVAL`].
    Connect { address: String, source: io::Error },
    /// The TNC program could not be started (its command line, the error); the device tries
    /// again as with [`OpenError::Connect`].
    Launch { program: String, source: io::Error },
    /// Another device has the serial port open with other line settings (as text: "9600",
    /// "9600, RTS/CTS"); the device tries again as with [`OpenError::Connect`].
    Shared { port: String, settings: String },
    /// The sound card of the soundmodem cannot be used; the device tries again as with
    /// [`OpenError::Connect`] (a USB sound card may be plugged in later), unless the program
    /// has no sound at all.
    Sound(SoundError),
}

impl OpenError {
    /// The device tries to open its port again: the USB adapter, modem or sound card may come
    /// (a service starts before the system has found them), the TNC program may not run yet,
    /// the other device on the port may close it.
    pub fn retry(&self) -> bool {
        !matches!(self, OpenError::NoPort | OpenError::Sound(SoundError::NotBuilt))
    }
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::NoPort => f.write_str("no port set"),
            OpenError::Serial { port, source } => write!(f, "{port}: {source}"),
            OpenError::File { port, source } => write!(f, "{port}: {source}"),
            OpenError::Modem { port, error } => write!(f, "{port}: {error}"),
            OpenError::Connect { address, source } => write!(f, "{address}: {source}"),
            OpenError::Launch { program, source } => write!(f, "{program}: {source}"),
            OpenError::Shared { port, settings } => {
                write!(f, "{port}: in use by another device with other settings ({settings})")
            }
            OpenError::Sound(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            OpenError::NoPort | OpenError::Modem { .. } | OpenError::Shared { .. } => None,
            OpenError::Sound(e) => Some(e),
            OpenError::Serial { source, .. } => Some(source),
            OpenError::File { source, .. }
            | OpenError::Connect { source, .. }
            | OpenError::Launch { source, .. } => Some(source),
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
    /// The protocol gives the connection to the AGWPE server up; it is opened again.
    Agwpe(AgwpeFault),
}

impl StreamError {
    /// The failure as the status of the device shows it.
    pub fn fault(&self) -> StreamFault {
        match self {
            StreamError::WriteTimeout => StreamFault::WriteTimeout,
            StreamError::Write(e) => StreamFault::Write(e.to_string()),
            StreamError::Closed => StreamFault::Closed,
            StreamError::Read(e) => StreamFault::Read(e.to_string()),
            StreamError::Agwpe(e) => StreamFault::Agwpe(*e),
        }
    }
}

/// Whether the port has gone for good: the end of the stream, or an error a serial port gives
/// once its device is no longer there (USB adapter pulled, Bluetooth link lost). A device whose
/// port has gone opens it again every [`crate::REOPEN_INTERVAL`]. Timeouts and other errors
/// are not taken for that: hostmode resyncs them as in Paxon; KISS and 6PACK open the port
/// again after a write that timed out and end with the others.
pub fn is_gone(e: &StreamError) -> bool {
    use std::io::ErrorKind as K;
    let io = match e {
        StreamError::Closed | StreamError::Agwpe(_) => return true,
        StreamError::WriteTimeout => return false,
        StreamError::Write(io) | StreamError::Read(io) => io,
    };
    // Windows: access denied, gen failure, bad command, no such device, operation aborted,
    // device not connected; Unix: EIO, ENXIO, ENODEV
    const GONE: &[i32] = if cfg!(windows) { &[5, 22, 31, 433, 995, 1167] } else { &[5, 6, 19] };
    matches!(
        io.kind(),
        K::BrokenPipe
            | K::NotFound
            | K::PermissionDenied
            | K::NotConnected
            | K::ConnectionReset
            | K::ConnectionAborted
            | K::UnexpectedEof
    ) || io.raw_os_error().is_some_and(|c| GONE.contains(&c))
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
            OpenError::Modem { port, error } => {
                Detail::OpenFailed { port: port.clone(), error: error.clone() }
            }
            OpenError::Connect { address, source } => {
                Detail::OpenFailed { port: address.clone(), error: source.to_string() }
            }
            OpenError::Launch { program, source } => {
                Detail::OpenFailed { port: program.clone(), error: source.to_string() }
            }
            OpenError::Shared { port, settings } => {
                Detail::PortShared { port: port.clone(), settings: settings.clone() }
            }
            OpenError::Sound(SoundError::NotBuilt) => Detail::NoSound,
            OpenError::Sound(SoundError::NotFound(device)) => Detail::SoundNotFound(device.clone()),
            OpenError::Sound(SoundError::Failed(device, error)) => {
                Detail::OpenFailed { port: device.clone(), error: error.clone() }
            }
        }
    }
}

impl std::error::Error for StreamError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            StreamError::Write(e) | StreamError::Read(e) => Some(e),
            StreamError::WriteTimeout | StreamError::Closed | StreamError::Agwpe(_) => None,
        }
    }
}
