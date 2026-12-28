//! WebSockets to a relay (`paxon-relay`) or to a core behind TLS, plain or with rustls and the
//! platform's certificates: a client's way to a core ([`client`], [`direct`]) as a
//! [`Transport`], and the pieces of the relay's own protocol both sides use.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use paxon_relay::protocol::{
    CoreId, FromRelay, Ticket, ToRelay, VERSION, connect_path, decode, encode,
};
use polling::{Events, Poller};
use proto::wire::{ReadMessage, WriteMessage};
use tungstenite::protocol::Message;

use crate::transport::{Close, Reader, Transport};

/// How long the relay may take to answer a step of the login.
const ANSWER: Duration = Duration::from_secs(15);
/// The pause of a pump when nothing moved and the system does not let it wait for its socket.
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

/// What the other threads tell the pump besides the messages: how it is to end ([`Close`]), and
/// that there is something to do.
#[derive(Default)]
struct Ends {
    reading: AtomicBool,
    both: AtomicBool,
    /// What the pump waits on; without it the pump looks every [`PUMP_IDLE`].
    poller: Option<Poller>,
    /// How often the pump went round.
    #[cfg(test)]
    rounds: std::sync::atomic::AtomicUsize,
}

impl Ends {
    /// The pump looks again. Called after every change it is to see: what it is told while it
    /// does not wait ends its next wait at once, so nothing is missed.
    fn wake(&self) {
        if let Some(p) = &self.poller {
            let _ = p.notify();
        }
    }
}

impl Close for Ends {
    fn shutdown(&self, how: Shutdown) {
        match how {
            Shutdown::Read => self.reading.store(true, Ordering::SeqCst),
            Shutdown::Both => self.both.store(true, Ordering::SeqCst),
            // (the writer closes with its close)
            Shutdown::Write => {}
        }
        self.wake();
    }
}

/// Wakes the pump when it is dropped: the last field of the halves, so that their channel has
/// gone by then.
struct Leaving(Arc<Ends>);

impl Drop for Leaving {
    fn drop(&mut self) {
        self.0.wake();
    }
}

/// The socket of a pump, registered with the poller as long as this lives.
struct Watched<'a> {
    poller: &'a Poller,
    /// A handle of its own: the WebSocket has the other.
    tcp: TcpStream,
    events: Events,
}

impl<'a> Watched<'a> {
    fn new(poller: &'a Poller, tcp: &TcpStream) -> io::Result<Watched<'a>> {
        let tcp = tcp.try_clone()?;
        // SAFETY: the socket is open until `drop` has taken it out of the poller.
        unsafe { poller.add(&tcp, polling::Event::none(0))? };
        let events = Events::with_capacity(NonZeroUsize::new(4).unwrap());
        Ok(Watched { poller, tcp, events })
    }

    /// Waits until the socket can be read or written, as asked, or until [`Ends::wake`].
    fn wait(&mut self, read: bool, write: bool) -> io::Result<()> {
        // (an event is told once and then has to be asked for again. With nothing asked for it
        // stays at that: a connection that broke would end every wait at once)
        if read || write {
            self.poller.modify(&self.tcp, polling::Event::new(0, read, write))?;
        }
        self.events.clear();
        self.poller.wait(&mut self.events, None).map(|_| ())
    }
}

impl Drop for Watched<'_> {
    fn drop(&mut self) {
        let _ = self.poller.delete(&self.tcp);
    }
}

/// How long the last messages and the goodbye of a pumped WebSocket may take.
const GOODBYE: Duration = Duration::from_secs(2);

/// The WebSocket `ws` (a relay session, or a core behind TLS) as a [`Transport`]: a thread
/// owns it and passes the messages both ways at once, so that a message still going out to a
/// slow relay does not keep the other way waiting (CC-24). Reads wait until `deadline` from
/// now, then as [`Reader::lift`] says.
pub fn pumped(ws: Ws, deadline: Duration) -> Transport {
    pumped_with(ws, deadline, Arc::new(Ends { poller: Poller::new().ok(), ..Ends::default() }))
}

fn pumped_with(ws: Ws, deadline: Duration, ends: Arc<Ends>) -> Transport {
    let (out, todo) = mpsc::sync_channel(WAITING);
    let (came, inbox) = mpsc::sync_channel(WAITING);
    let (pumping, pumped) = mpsc::channel::<()>();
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
        pump: Leaving(ends.clone()),
    };
    Transport {
        reader: Box::new(reader),
        writer: Box::new(PumpWriter { out, pumped, pump: Leaving(ends.clone()) }),
        closer: ends,
    }
}

/// Passes the messages of the writer to `ws` and those of `ws` to the reader until one side
/// goes. It waits only after a round in which nothing moved: what TLS and the WebSocket have
/// read already the socket does not tell of again, nor [`Ends::wake`] of a message it told of
/// before.
fn pump(mut ws: Ws, todo: &Receiver<Out>, came: SyncSender<Vec<u8>>, ends: &Ends) {
    let mut came = Some(came);
    if ws.get_ref().tcp().set_nonblocking(true).is_err() {
        return;
    }
    let mut socket = ends.poller.as_ref().and_then(|p| Watched::new(p, ws.get_ref().tcp()).ok());
    // something written to the WebSocket and not yet all out
    let mut unsent = false;
    // a message of the WebSocket the reader has not taken yet
    let mut held: Option<Vec<u8>> = None;
    let closing = loop {
        #[cfg(test)]
        ends.rounds.fetch_add(1, Ordering::SeqCst);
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
                Ok(()) => {
                    moved = true;
                    unsent = false;
                }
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
                Ok(m) => {
                    moved = true;
                    // (the WebSocket has its answer ready)
                    unsent |= m.is_ping();
                }
                Err(tungstenite::Error::Io(e)) if waiting(&e) => {}
                Err(_) => break false,
            }
        }
        if !moved {
            let waited = socket.as_mut().is_some_and(|s| s.wait(held.is_none(), unsent).is_ok());
            if !waited {
                thread::sleep(PUMP_IDLE);
            }
        }
    };
    drop(socket);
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
    pump: Leaving,
}

impl ReadMessage for Pumped {
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, proto::Error> {
        let wait = match self.until.get() {
            Some(until) => until.saturating_duration_since(Instant::now()),
            None => self.timeout.get(),
        };
        let came = self.inbox.recv_timeout(wait);
        // (there is room for the message the pump may hold)
        self.pump.0.wake();
        match came {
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
    pump: Leaving,
}

impl WriteMessage for PumpWriter {
    fn write_message(&mut self, message: &[u8]) -> Result<(), proto::Error> {
        self.out
            .send(Out::Message(message.to_vec()))
            .map_err(|_| proto::Error::Io(io::ErrorKind::ConnectionAborted.into()))?;
        self.pump.0.wake();
        Ok(())
    }

    /// Returns once all is out (at most [`GOODBYE`]): a program that ends next takes the pump
    /// with it.
    fn close(&mut self) {
        if self.out.send(Out::Close).is_ok() {
            self.pump.0.wake();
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

    /// How long anything may take here: a wake that was missed fails the test.
    const LONG: Duration = Duration::from_secs(20);

    /// The far end's stream: plain or TLS.
    trait Both: Read + Write + Send {}
    impl<T: Read + Write + Send> Both for T {}
    type Far = tungstenite::WebSocket<Box<dyn Both>>;

    /// A certificate and a key for a TLS connection that nobody checks.
    #[derive(Debug)]
    struct Unchecked;

    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, SignatureAlgorithm, SignatureScheme};

    impl ServerCertVerifier for Unchecked {
        fn verify_server_cert(
            &self,
            _: &CertificateDer<'_>,
            _: &[CertificateDer<'_>],
            _: &ServerName<'_>,
            _: &[u8],
            _: UnixTime,
        ) -> Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(
            &self,
            _: &[u8],
            _: &CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(
            &self,
            _: &[u8],
            _: &CertificateDer<'_>,
            _: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![SignatureScheme::ECDSA_NISTP256_SHA256]
        }
    }

    impl rustls::sign::SigningKey for Unchecked {
        fn choose_scheme(&self, _: &[SignatureScheme]) -> Option<Box<dyn rustls::sign::Signer>> {
            Some(Box::new(Unchecked))
        }
        fn algorithm(&self) -> SignatureAlgorithm {
            SignatureAlgorithm::ECDSA
        }
    }

    impl rustls::sign::Signer for Unchecked {
        fn sign(&self, _: &[u8]) -> Result<Vec<u8>, rustls::Error> {
            Ok(vec![0; 64])
        }
        fn scheme(&self) -> SignatureScheme {
            SignatureScheme::ECDSA_NISTP256_SHA256
        }
    }

    impl rustls::server::ResolvesServerCert for Unchecked {
        fn resolve(
            &self,
            _: rustls::server::ClientHello<'_>,
        ) -> Option<Arc<rustls::sign::CertifiedKey>> {
            let cert = CertificateDer::from(vec![0]);
            Some(Arc::new(rustls::sign::CertifiedKey::new(vec![cert], Arc::new(Unchecked))))
        }
    }

    /// Both ends of a TLS connection over `near` and `far`.
    fn tls(near: TcpStream, far: TcpStream) -> (Conn, Box<dyn Both>) {
        #[allow(deprecated)] // (as in `tls_config`)
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let client = rustls::ClientConfig::builder_with_provider(ring.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Unchecked))
            .with_no_client_auth();
        let server = rustls::ServerConfig::builder_with_provider(ring)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_no_client_auth()
            .with_cert_resolver(Arc::new(Unchecked));
        let name = ServerName::try_from("core.test").unwrap();
        let client = rustls::ClientConnection::new(Arc::new(client), name).unwrap();
        let server = rustls::ServerConnection::new(Arc::new(server)).unwrap();
        (
            Conn::Tls(Box::new(rustls::StreamOwned::new(client, near))),
            Box::new(rustls::StreamOwned::new(server, far)),
        )
    }

    /// A pumped WebSocket and its far end, as a relay is.
    struct Line {
        near: Transport,
        ends: Arc<Ends>,
        far: Far,
        /// The far end's socket.
        tcp: TcpStream,
    }

    fn line(over_tls: bool, poller: Option<Poller>) -> Line {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let far = listener.accept().unwrap().0;
        for s in [&near, &far] {
            s.set_nodelay(true).unwrap();
            s.set_read_timeout(Some(LONG)).unwrap();
            s.set_write_timeout(Some(LONG)).unwrap();
        }
        let tcp = far.try_clone().unwrap();
        let (near, far): (Conn, Box<dyn Both>) =
            if over_tls { tls(near, far) } else { (Conn::Plain(near), Box::new(far)) };
        let far = thread::spawn(move || tungstenite::accept(far).ok().unwrap());
        let ws = tungstenite::client("ws://core.test/", near).ok().unwrap().0;
        let ends = Arc::new(Ends { poller, ..Ends::default() });
        Line { near: pumped_with(ws, LONG, ends.clone()), ends, far: far.join().unwrap(), tcp }
    }

    /// Runs `test` with every kind of pump: plain and TLS, waiting for the socket and (where the
    /// system does not let it) looking now and then.
    fn every_pump(test: fn(Line)) {
        thread::scope(|s| {
            for over_tls in [false, true] {
                s.spawn(move || test(line(over_tls, Some(Poller::new().unwrap()))));
                s.spawn(move || test(line(over_tls, None)));
            }
        });
    }

    /// Time enough for a pump to have nothing to do.
    fn rest() {
        thread::sleep(Duration::from_millis(100));
    }

    fn message(n: usize, len: usize) -> Vec<u8> {
        let mut m = vec![n as u8; len];
        m[..8].copy_from_slice(&(n as u64).to_le_bytes());
        m
    }

    fn next(far: &mut Far) -> Vec<u8> {
        loop {
            match far.read().unwrap() {
                Message::Binary(b) => return b.to_vec(),
                Message::Close(_) => panic!("closed"),
                _ => {}
            }
        }
    }

    #[test]
    fn a_resting_pump_passes_what_comes() {
        every_pump(|mut l| {
            for n in 0..5 {
                rest();
                l.near.writer.write_message(&message(n, 100)).unwrap();
                assert_eq!(next(&mut l.far), message(n, 100));
                rest();
                l.far.send(Message::Binary(message(n, 70_000).into())).unwrap();
                assert_eq!(l.near.reader.read_message(100_000).unwrap(), message(n, 70_000));
            }
            // (a ping is answered by the pump alone)
            rest();
            l.far.send(Message::Ping(vec![7].into())).unwrap();
            assert_eq!(l.far.read().unwrap(), Message::Pong(vec![7].into()));
        });
    }

    #[test]
    fn many_messages_at_once_go_both_ways() {
        const MANY: usize = 3000;
        every_pump(|l| {
            let Line { near: Transport { mut reader, mut writer, closer }, mut far, .. } = l;
            let echo = thread::spawn(move || {
                for _ in 0..MANY {
                    let m = next(&mut far);
                    far.send(Message::Binary(m.into())).unwrap();
                }
                far
            });
            let write = thread::spawn(move || {
                for n in 0..MANY {
                    writer.write_message(&message(n, 8 + n % 3000)).unwrap();
                }
                writer
            });
            for n in 0..MANY {
                assert_eq!(reader.read_message(100_000).unwrap(), message(n, 8 + n % 3000));
            }
            drop((echo.join().unwrap(), write.join().unwrap(), closer));
        });
    }

    /// Either side takes nothing for a while: the other's messages wait and all arrive.
    #[test]
    fn a_side_that_does_not_keep_up_gets_all() {
        const MANY: usize = 200;
        const LEN: usize = 60_000;
        every_pump(|l| {
            let Line { near: Transport { mut reader, mut writer, closer }, mut far, .. } = l;
            let write = thread::spawn(move || {
                for n in 0..MANY {
                    writer.write_message(&message(n, LEN)).unwrap();
                }
                writer
            });
            thread::sleep(Duration::from_millis(400));
            for n in 0..MANY {
                assert_eq!(next(&mut far), message(n, LEN));
            }
            let writer = write.join().unwrap();
            let write = thread::spawn(move || {
                for n in 0..MANY {
                    far.send(Message::Binary(message(n, LEN).into())).unwrap();
                }
                far
            });
            thread::sleep(Duration::from_millis(400));
            for n in 0..MANY {
                assert_eq!(reader.read_message(100_000).unwrap(), message(n, LEN));
            }
            drop((write.join().unwrap(), writer, closer));
        });
    }

    fn gone(r: Result<Vec<u8>, proto::Error>) -> bool {
        matches!(r, Err(proto::Error::Io(e)) if e.kind() == io::ErrorKind::ConnectionAborted)
    }

    #[test]
    fn a_resting_pump_ends_when_told() {
        // at once
        every_pump(|mut l| {
            rest();
            l.near.closer.shutdown(Shutdown::Both);
            assert!(gone(l.near.reader.read_message(100)));
            assert!(matches!(l.far.read(), Ok(Message::Close(_))));
        });
        // the reading only
        every_pump(|mut l| {
            rest();
            l.near.closer.shutdown(Shutdown::Read);
            assert!(gone(l.near.reader.read_message(100)));
            l.near.writer.write_message(&message(1, 100)).unwrap();
            assert_eq!(next(&mut l.far), message(1, 100));
        });
        // by the writer's close, which waits for what is under way
        every_pump(|mut l| {
            rest();
            l.near.writer.write_message(&message(1, 100)).unwrap();
            let begun = Instant::now();
            l.near.writer.close();
            assert!(begun.elapsed() < GOODBYE);
            assert_eq!(next(&mut l.far), message(1, 100));
            assert!(matches!(l.far.read(), Ok(Message::Close(_))));
        });
        // by the writer dropped
        every_pump(|mut l| {
            rest();
            drop(l.near.writer);
            assert!(matches!(l.far.read(), Ok(Message::Close(_))));
            assert!(gone(l.near.reader.read_message(100)));
        });
        // by the far end, with a goodbye and without
        every_pump(|mut l| {
            rest();
            l.far.close(None).unwrap();
            assert!(gone(l.near.reader.read_message(100)));
        });
        every_pump(|mut l| {
            rest();
            l.tcp.shutdown(Shutdown::Both).unwrap();
            assert!(gone(l.near.reader.read_message(100)));
        });
    }

    /// The pump holds a message that nobody takes: it still ends, and passes the rest over once
    /// the reader has gone.
    #[test]
    fn a_pump_with_a_message_nobody_takes_ends() {
        fn full(l: &mut Line) {
            for n in 0..WAITING + 4 {
                l.far.send(Message::Binary(message(n, 100).into())).unwrap();
            }
            rest();
        }
        every_pump(|mut l| {
            full(&mut l);
            l.near.closer.shutdown(Shutdown::Both);
            assert!(matches!(l.far.read(), Ok(Message::Close(_)) | Err(_)));
        });
        every_pump(|mut l| {
            full(&mut l);
            drop(l.near.reader);
            l.far.send(Message::Ping(vec![7].into())).unwrap();
            assert_eq!(l.far.read().unwrap(), Message::Pong(vec![7].into()));
        });
    }

    /// Nothing to do, nothing done: also while a message waits for the reader, and after the far
    /// end has gone meanwhile. (A few rounds are let pass; looking would take some 80.)
    #[test]
    fn a_resting_pump_rests() {
        fn rounds(l: &Line) -> usize {
            rest();
            let before = l.ends.rounds.load(Ordering::SeqCst);
            thread::sleep(Duration::from_millis(400));
            l.ends.rounds.load(Ordering::SeqCst) - before
        }
        for over_tls in [false, true] {
            let mut l = line(over_tls, Some(Poller::new().unwrap()));
            assert!(rounds(&l) < 5);
            for n in 0..WAITING + 4 {
                l.far.send(Message::Binary(message(n, 100).into())).unwrap();
            }
            assert!(rounds(&l) < 5);
            l.tcp.shutdown(Shutdown::Both).unwrap();
            assert!(rounds(&l) < 5);
            for n in 0..WAITING + 4 {
                assert_eq!(l.near.reader.read_message(1000).unwrap(), message(n, 100));
            }
            assert!(gone(l.near.reader.read_message(1000)));
        }
    }

    /// What waiting for the socket brings (`--ignored --nocapture`): the rounds of a resting pump
    /// in a second and the way there and back through it.
    #[test]
    #[ignore]
    fn measure() {
        for (what, poller) in [("waiting", Some(Poller::new().unwrap())), ("looking", None)] {
            let l = line(true, poller);
            thread::sleep(Duration::from_secs(1));
            let rounds = l.ends.rounds.load(Ordering::SeqCst);
            let Line { near: Transport { mut reader, mut writer, closer }, mut far, .. } = l;
            let echo = thread::spawn(move || {
                while let Ok(Message::Binary(b)) = far.read() {
                    far.send(Message::Binary(b)).unwrap();
                }
            });
            let mut times: Vec<Duration> = (0..300)
                .map(|n| {
                    // (not in step with the pump)
                    thread::sleep(Duration::from_micros(3000 + n * 37 % 5000));
                    let begun = Instant::now();
                    writer.write_message(&message(1, 200)).unwrap();
                    reader.read_message(1000).unwrap();
                    begun.elapsed()
                })
                .collect();
            times.sort();
            println!(
                "{what}: {rounds} rounds/s at rest, there and back {:?} (median), {:?} (99 %)",
                times[150], times[297]
            );
            closer.shutdown(Shutdown::Both);
            echo.join().unwrap();
        }
    }
}
