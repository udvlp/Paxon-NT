//! The connections between client and core: a WebSocket, directly over TCP ([`proto::ws`]) or
//! through TLS or a relay (a session of [`crate::relay::client`]), as a [`Transport`] of messages
//! ([`proto::wire`]). The core's server and the client's link run the protocol on it the same
//! whichever way it came.

use std::net::Shutdown;
#[cfg(not(target_family = "wasm"))]
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use proto::wire::{ReadMessage, WriteMessage};
use proto::ws;

/// A client sends a heartbeat when it had nothing to send for this long; the core as well.
pub const HEARTBEAT: Duration = Duration::from_secs(10);
/// A client silent for this long is dropped.
pub const SILENCE: Duration = Duration::from_secs(30);
/// The time a client has for the handshake.
pub const HANDSHAKE: Duration = Duration::from_secs(10);

/// The reading half of a connection.
pub trait Reader: ReadMessage + Send {
    /// From now a read waits at most `timeout` (a deadline of the handshake is over).
    fn lift(&self, timeout: Duration);
}

/// Ends a connection from any thread: `Read` ends the reading only (what is queued is still
/// written), `Both` ends it at once.
pub trait Close: Send + Sync {
    fn shutdown(&self, how: Shutdown);
}

pub type Closer = Arc<dyn Close>;

/// A connection: its halves, which may run in threads of their own, and its end.
pub struct Transport {
    pub reader: Box<dyn Reader>,
    pub writer: Box<dyn WriteMessage + Send>,
    pub closer: Closer,
}

#[cfg(not(target_family = "wasm"))]
impl Close for TcpStream {
    fn shutdown(&self, how: Shutdown) {
        let _ = TcpStream::shutdown(self, how);
    }
}

/// What a WebSocket is read from, with the times of its reads.
pub trait Timed: std::io::Read + Send {
    /// [`Reader::lift`].
    fn lift(&self, timeout: Duration);
}

#[cfg(not(target_family = "wasm"))]
impl Timed for TcpStream {
    fn lift(&self, timeout: Duration) {
        let _ = self.set_read_timeout(Some(timeout));
    }
}

impl<R: Timed> Reader for ws::WsReader<R> {
    fn lift(&self, timeout: Duration) {
        self.get_ref().lift(timeout);
    }
}

/// How a core is reached at its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    /// `ws://computer:port/path` (also written `computer:port` or `computer`).
    Plain { host: String, path: String },
    /// `wss://...`: through TLS, as a reverse proxy offers it.
    Tls(String),
}

/// Reads the address of a core: `computer`, `computer:port`, `ws://computer:port/path` or
/// `wss://...`; the port [`proto::DEFAULT_PORT`] when a plain address has none.
pub fn address(text: &str) -> Option<Address> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if t.starts_with("wss://") {
        return Some(Address::Tls(t.to_string()));
    }
    let rest = t.strip_prefix("ws://").unwrap_or(t);
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ws::PATH),
    };
    let host = proto::with_port(host);
    (!host.is_empty()).then(|| Address::Plain { host, path: path.to_string() })
}

/// Where the core listens for other computers by the setting `general.listen` (empty: none;
/// port 7040 when it names none).
pub fn listen_address(setting: &str) -> String {
    let s = setting.trim();
    if s.is_empty() { String::new() } else { proto::with_port(s) }
}

/// The address as the user sees it: `computer:port` for a plain one at `/`, else the URL.
pub fn shown(text: &str) -> String {
    match address(text) {
        Some(Address::Plain { host, path }) if path == ws::PATH => host,
        Some(Address::Plain { host, path }) => format!("ws://{host}{path}"),
        Some(Address::Tls(url)) => url,
        None => String::new(),
    }
}

#[cfg(not(target_family = "wasm"))]
/// A connection to the core at `text` ([`address`]): connecting may take `connect`, each read
/// `read` until [`Reader::lift`]; a write that does not go through in `write` ends it.
pub fn dial(
    text: &str,
    connect: Duration,
    read: Duration,
    write: Duration,
) -> Result<Transport, String> {
    match address(text) {
        None => Err("no address".into()),
        Some(Address::Plain { host, path }) => {
            let fail = |e: proto::Error| format!("{host}: {e}");
            let stream = tcp(&host, connect).map_err(|e| format!("{host}: {e}"))?;
            let _ = stream.set_nodelay(true);
            let _ = stream.set_read_timeout(Some(read));
            let reader = stream.try_clone().map_err(|e| e.to_string())?;
            // (set on the handle that writes: on Windows each handle has its own times)
            let writer = stream.try_clone().map_err(|e| e.to_string())?;
            let _ = writer.set_write_timeout(Some(write));
            let (r, w) = ws::client(reader, writer, &host, &path).map_err(fail)?;
            Ok(Transport { reader: Box::new(r), writer: Box::new(w), closer: Arc::new(stream) })
        }
        Some(Address::Tls(url)) => crate::relay::client::direct(&url, read),
    }
}

#[cfg(not(target_family = "wasm"))]
/// A TCP connection to `address` (`computer:port`), each of its addresses tried for `timeout`.
fn tcp(address: &str, timeout: Duration) -> std::io::Result<TcpStream> {
    use std::net::ToSocketAddrs;
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "no address");
    for a in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, timeout) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_a_core_read() {
        let plain = |h: &str, p: &str| Some(Address::Plain { host: h.into(), path: p.into() });
        assert_eq!(address("pi"), plain("pi:7040", "/"));
        assert_eq!(address(" pi:40259 "), plain("pi:40259", "/"));
        assert_eq!(address("ws://pi"), plain("pi:7040", "/"));
        assert_eq!(address("ws://[::1]:5/paxon"), plain("[::1]:5", "/paxon"));
        assert_eq!(address("wss://x.example/p"), Some(Address::Tls("wss://x.example/p".into())));
        assert_eq!(address(""), None);
        assert_eq!(shown("ws://pi:7040/"), "pi:7040");
        assert_eq!(shown("ws://pi/paxon"), "ws://pi:7040/paxon");
    }
}
