//! WebSockets to a relay (`paxon-relay`) or to a core behind TLS, plain or with rustls and the
//! platform's certificates: a client's way to a core ([`client`], [`direct`]) as a
//! [`Transport`], and the pieces of the relay's own protocol both sides use.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use paxon_relay::protocol::{
    CoreId, FromRelay, Ticket, ToRelay, VERSION, connect_path, decode, encode,
};
use proto::wire::{ReadMessage, WriteMessage};
use tungstenite::protocol::Message;

use crate::transport::{Close, Reader, Transport};

/// How long the relay may take to answer a step of the login.
const ANSWER: Duration = Duration::from_secs(15);
/// The pause of a relay session's pump when nothing moved.
const PUMP_IDLE: Duration = Duration::from_millis(5);

/// Whether a Noise message passes the relay (`max_frame`: its largest message).
pub fn fits(max_frame: u32) -> Result<(), String> {
    if (max_frame as usize) < proto::noise::NOISE_MAX {
        return Err(format!("the relay passes messages of at most {max_frame} bytes"));
    }
    Ok(())
}

/// Messages for the relay waiting to go: when they are many, the writer waits (and the
/// server's own limit drops a client that does not keep up, CC-24).
const WAITING: usize = 16;

/// What the writer gives the pump.
enum Out {
    Message(Vec<u8>),
    Close,
}

/// How a pumped WebSocket is to end ([`Close`]).
#[derive(Default)]
struct Ends {
    reading: AtomicBool,
    both: AtomicBool,
}

impl Close for Ends {
    fn shutdown(&self, how: Shutdown) {
        match how {
            Shutdown::Read => self.reading.store(true, Ordering::SeqCst),
            Shutdown::Both => self.both.store(true, Ordering::SeqCst),
            // (the writer closes with its close)
            Shutdown::Write => {}
        }
    }
}

/// How long the last messages and the goodbye of a pumped WebSocket may take.
const GOODBYE: Duration = Duration::from_secs(2);

/// The WebSocket `ws` (a relay session, or a core behind TLS) as a [`Transport`]: a thread
/// owns it and passes the messages both ways at once, so that a message still going out to a
/// slow relay does not keep the other way waiting (CC-24). Reads wait until `deadline` from
/// now, then as [`Reader::lift`] says.
pub fn pumped(ws: Ws, deadline: Duration) -> Transport {
    let (out, todo) = mpsc::sync_channel(WAITING);
    let (came, inbox) = mpsc::sync_channel(WAITING);
    let (pumping, pumped) = mpsc::channel::<()>();
    let ends = Arc::new(Ends::default());
    {
        let ends = ends.clone();
        thread::spawn(move || {
            pump(ws, &todo, came, &ends);
            drop(pumping);
        });
    }
    let reader = Pumped {
        inbox,
        until: Cell::new(Some(Instant::now() + deadline)),
        timeout: Cell::new(deadline),
    };
    Transport {
        reader: Box::new(reader),
        writer: Box::new(PumpWriter { out, pumped }),
        closer: ends,
    }
}

/// Passes the messages of the writer to `ws` and those of `ws` to the reader until one side
/// goes.
fn pump(mut ws: Ws, todo: &Receiver<Out>, came: SyncSender<Vec<u8>>, ends: &Ends) {
    let mut came = Some(came);
    if ws.get_ref().tcp().set_nonblocking(true).is_err() {
        return;
    }
    // a message written to the WebSocket and not yet all out
    let mut unsent = false;
    // a message of the WebSocket the reader has not taken yet
    let mut held: Option<Vec<u8>> = None;
    let closing = loop {
        if ends.both.load(Ordering::SeqCst) {
            break true;
        }
        if ends.reading.load(Ordering::SeqCst) {
            came = None;
        }
        let mut moved = false;
        if !unsent {
            match todo.try_recv() {
                Ok(Out::Message(bytes)) => {
                    moved = true;
                    match ws.write(Message::Binary(bytes.into())) {
                        Ok(()) => {}
                        Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                        Err(_) => break false,
                    }
                    unsent = true;
                }
                Ok(Out::Close) | Err(TryRecvError::Disconnected) => break true,
                Err(TryRecvError::Empty) => {}
            }
        }
        if unsent {
            match ws.flush() {
                Ok(()) => unsent = false,
                Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                Err(_) => break false,
            }
        }
        if let Some(m) = held.take() {
            match came.as_ref().map(|c| c.try_send(m)) {
                Some(Ok(())) => moved = true,
                Some(Err(TrySendError::Full(m))) => held = Some(m),
                // the reader has gone: what comes is passed over
                Some(Err(TrySendError::Disconnected(_))) | None => came = None,
            }
        }
        if held.is_none() {
            match ws.read() {
                Ok(Message::Binary(b)) => {
                    moved = true;
                    held = Some(b.to_vec());
                }
                Ok(Message::Close(_)) => break true,
                Ok(_) => moved = true,
                Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                Err(_) => break false,
            }
        }
        if !moved {
            thread::sleep(PUMP_IDLE);
        }
    };
    if closing {
        // what is written still goes, and the goodbye (or the answer to the peer's)
        let tcp = ws.get_ref().tcp();
        let _ = tcp.set_nonblocking(false);
        let _ = tcp.set_write_timeout(Some(GOODBYE));
        let _ = ws.close(None);
        let _ = ws.flush();
    }
    let _ = ws.get_ref().tcp().shutdown(Shutdown::Both);
}

/// The reading half of a pumped WebSocket.
struct Pumped {
    inbox: Receiver<Vec<u8>>,
    /// The deadline of the handshake, then none.
    until: Cell<Option<Instant>>,
    /// How long a read waits after the handshake.
    timeout: Cell<Duration>,
}

impl ReadMessage for Pumped {
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, proto::Error> {
        let wait = match self.until.get() {
            Some(until) => until.saturating_duration_since(Instant::now()),
            None => self.timeout.get(),
        };
        match self.inbox.recv_timeout(wait) {
            Ok(m) if m.len() > max => Err(proto::Error::TooLarge(m.len())),
            Ok(m) => Ok(m),
            Err(RecvTimeoutError::Timeout) => Err(proto::Error::Io(io::ErrorKind::TimedOut.into())),
            Err(RecvTimeoutError::Disconnected) => {
                Err(proto::Error::Io(io::ErrorKind::ConnectionAborted.into()))
            }
        }
    }
}

impl Reader for Pumped {
    fn lift(&self, timeout: Duration) {
        self.until.set(None);
        self.timeout.set(timeout);
    }
}

/// The writing half of a pumped WebSocket.
struct PumpWriter {
    out: SyncSender<Out>,
    /// Nothing comes here: disconnected once the pump has ended.
    pumped: Receiver<()>,
}

impl WriteMessage for PumpWriter {
    fn write_message(&mut self, message: &[u8]) -> Result<(), proto::Error> {
        self.out
            .send(Out::Message(message.to_vec()))
            .map_err(|_| proto::Error::Io(io::ErrorKind::ConnectionAborted.into()))
    }

    /// Returns once all is out (at most [`GOODBYE`]): a program that ends next takes the pump
    /// with it.
    fn close(&mut self) {
        if self.out.send(Out::Close).is_ok() {
            let _ = self.pumped.recv_timeout(GOODBYE);
        }
    }
}

/// A client's way to the core `core` through the relay `url` with the client key `key`; its
/// reads wait at most `deadline` until lifted.
pub fn client(
    url: &str,
    core: &CoreId,
    key: &proto::Key,
    deadline: Duration,
) -> Result<Transport, String> {
    let mut ws = open(url, &connect_path(core))?;
    send(&mut ws, &ToRelay::Connect { version: VERSION, ticket: Ticket::of(key.as_bytes()) })?;
    match answer(&mut ws)? {
        FromRelay::Ready { max_frame } => fits(max_frame)?,
        m => return Err(unexpected(&m)),
    }
    Ok(pumped(ws, deadline))
}

/// A core at the WebSocket address `url` (`wss://`: behind a reverse proxy with TLS); its reads
/// wait at most `deadline` until lifted.
pub fn direct(url: &str, deadline: Duration) -> Result<Transport, String> {
    Ok(pumped(open(url, "")?, deadline))
}

/// A read that only timed out (nothing came meanwhile).
pub fn waiting(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
}

pub fn io_text(e: io::Error) -> String {
    e.to_string()
}

pub fn ws_text(e: tungstenite::Error) -> String {
    e.to_string()
}

pub fn unexpected(m: &FromRelay) -> String {
    match m {
        FromRelay::Refused { reason } => format!("refused: {reason}"),
        m => format!("unexpected answer {m:?}"),
    }
}

pub type Ws = tungstenite::WebSocket<Conn>;

pub fn send(ws: &mut Ws, m: &ToRelay) -> Result<(), String> {
    ws.send(Message::Binary(encode(m).into())).map_err(ws_text)
}

/// A message of the relay's own protocol; `None` if it does not read. (Not generic, for the
/// core's side as well: see [`crate::messages`].)
pub fn read_message(bytes: &[u8]) -> Option<FromRelay> {
    decode(bytes)
}

/// The relay's next message of its own protocol, within 15 s (`ANSWER`).
pub fn answer(ws: &mut Ws) -> Result<FromRelay, String> {
    ws.get_ref().tcp().set_read_timeout(Some(ANSWER)).map_err(io_text)?;
    loop {
        match ws.read().map_err(ws_text)? {
            Message::Binary(b) => {
                return read_message(&b).ok_or_else(|| "unreadable answer".into());
            }
            Message::Close(_) => return Err("closed by the relay".into()),
            _ => {}
        }
    }
}

/// The connection under the WebSocket: plain (`ws://`) or TLS (`wss://`).
pub enum Conn {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
}

impl Conn {
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Conn::Plain(s) => s,
            Conn::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.read(buf),
            Conn::Tls(s) if s.conn.is_handshaking() => s.read(buf),
            // reads without writing first what waits to go out (rustls's stream would, and a
            // relay slow to take it would keep the reading waiting, CC-24)
            Conn::Tls(s) => loop {
                match s.conn.reader().read(buf) {
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    r => return r,
                }
                if s.conn.read_tls(&mut s.sock)? == 0 {
                    // (the reader tells whether the peer said goodbye first)
                    return s.conn.reader().read(buf);
                }
                s.conn.process_new_packets().map_err(io::Error::other)?;
            },
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(s) => s.write(buf),
            Conn::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(s) => s.flush(),
            Conn::Tls(s) => s.flush(),
        }
    }
}

/// The parts of a relay address: TLS, host, port, path before the relay's own.
#[derive(Debug, PartialEq, Eq)]
pub struct RelayUrl {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub prefix: String,
}

/// Reads a relay address (`wss://relay.example.org`, `ws://192.0.2.1:9454/paxon`).
pub fn parse_url(url: &str) -> Result<RelayUrl, String> {
    let url = url.trim();
    let (tls, rest) = if let Some(r) = url.strip_prefix("wss://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("ws://") {
        (false, r)
    } else {
        return Err(format!("\"{url}\": not ws:// or wss://"));
    };
    let (authority, prefix) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
        let (h, after) = v6.split_once(']').ok_or_else(|| format!("\"{url}\": no host"))?;
        (h.to_string(), after.strip_prefix(':'))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        }
    };
    if host.is_empty() {
        return Err(format!("\"{url}\": no host"));
    }
    let port = match port {
        Some(p) => p.parse().map_err(|_| format!("\"{url}\": port"))?,
        None if tls => 443,
        None => 80,
    };
    let prefix = prefix.trim_end_matches('/');
    let prefix = if prefix.is_empty() { String::new() } else { format!("/{prefix}") };
    Ok(RelayUrl { tls, host, port, prefix })
}

/// rustls with ring and the platform's certificates, made once.
fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            // ring, as the update check (aws-lc-rs needs CMake and NASM)
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            use rustls_platform_verifier::ConfigVerifierExt;
            rustls::ClientConfig::with_platform_verifier().map(Arc::new).map_err(|e| e.to_string())
        })
        .clone()
}

/// A WebSocket to `path` of the relay `url`.
pub fn open(url: &str, path: &str) -> Result<Ws, String> {
    let u = parse_url(url)?;
    let host = if u.host.contains(':') { format!("[{}]", u.host) } else { u.host.clone() };
    let addrs = (u.host.as_str(), u.port).to_socket_addrs().map_err(|e| format!("{host}: {e}"))?;
    let mut last = format!("{host}: no address");
    let mut tcp = None;
    for a in addrs {
        match TcpStream::connect_timeout(&a, Duration::from_secs(10)) {
            Ok(s) => {
                tcp = Some(s);
                break;
            }
            Err(e) => last = format!("{a}: {e}"),
        }
    }
    let tcp = tcp.ok_or(last)?;
    let _ = tcp.set_nodelay(true);
    tcp.set_read_timeout(Some(ANSWER)).map_err(io_text)?;
    let conn = if u.tls {
        let name = rustls::pki_types::ServerName::try_from(u.host.clone())
            .map_err(|e| format!("{host}: {e}"))?;
        let c = rustls::ClientConnection::new(tls_config()?, name).map_err(|e| e.to_string())?;
        Conn::Tls(Box::new(rustls::StreamOwned::new(c, tcp)))
    } else {
        Conn::Plain(tcp)
    };
    let scheme = if u.tls { "wss" } else { "ws" };
    let full = format!("{scheme}://{host}:{}{}{path}", u.port, u.prefix);
    match tungstenite::client(full.as_str(), conn) {
        Ok((ws, _)) => Ok(ws),
        Err(tungstenite::HandshakeError::Failure(e)) => Err(format!("{full}: {e}")),
        Err(tungstenite::HandshakeError::Interrupted(_)) => Err(format!("{full}: no answer")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_addresses_read() {
        let u = parse_url("wss://relay.example.org").unwrap();
        assert_eq!(
            u,
            RelayUrl {
                tls: true,
                host: "relay.example.org".into(),
                port: 443,
                prefix: String::new()
            }
        );
        let u = parse_url(" ws://192.0.2.1:9454/paxon/ ").unwrap();
        assert_eq!((u.tls, u.port, u.prefix.as_str()), (false, 9454, "/paxon"));
        assert_eq!(parse_url("ws://[::1]:9454").unwrap().host, "::1");
        assert!(parse_url("http://x").is_err());
        assert!(parse_url("wss://").is_err());
        assert!(parse_url("ws://x:port").is_err());
    }
}
