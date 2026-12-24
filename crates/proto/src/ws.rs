//! WebSocket (RFC 6455) over a byte stream, blocking, binary messages only: the opening
//! handshake of either side ([`client`], [`server`]) and a [`WsReader`] and a [`WsWriter`] that
//! may run in threads of their own (the two halves of a `TcpStream`). No extensions, no text
//! messages; a ping is answered, a close returned. A message comes in one frame; one in
//! several (as a browser may send it) is put together.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};

use data_encoding::BASE64;
use sha1::{Digest, Sha1};

use crate::Error;
use crate::wire::{ReadMessage, WriteMessage};

/// The longest HTTP head of the opening handshake (a browser's comes with some headers).
pub const MAX_HEAD: usize = 4096;
/// The path a client asks for at a core (the core takes any).
pub const PATH: &str = "/";

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const CONTINUATION: u8 = 0x0;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;
/// The status of a close: the end as meant.
const NORMAL: u16 = 1000;

/// Which end of the connection this is: a client masks what it sends, a server does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Client,
    Server,
}

/// `Sec-WebSocket-Accept` for the key a client sent.
pub fn accept_of(key: &str) -> String {
    let mut h = Sha1::new();
    h.update(key.trim().as_bytes());
    h.update(GUID.as_bytes());
    BASE64.encode(&h.finalize())
}

fn random<const N: usize>() -> Result<[u8; N], Error> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Error::Io(io::Error::other(e)))?;
    Ok(b)
}

/// One frame: final, of `opcode`, masked if a client sends it.
fn frame(side: Side, opcode: u8, payload: &[u8]) -> Result<Vec<u8>, Error> {
    let mut f = Vec::with_capacity(payload.len() + 14);
    f.push(0x80 | opcode);
    let mask = if side == Side::Client { 0x80 } else { 0 };
    match payload.len() {
        n if n < 126 => f.push(mask | n as u8),
        n if n <= 0xFFFF => {
            f.push(mask | 126);
            f.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            f.push(mask | 127);
            f.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    if side == Side::Client {
        let key: [u8; 4] = random()?;
        f.extend_from_slice(&key);
        f.extend(payload.iter().enumerate().map(|(i, b)| b ^ key[i % 4]));
    } else {
        f.extend_from_slice(payload);
    }
    Ok(f)
}

/// The writing end, shared by the writer and the reader (which answers pings and closes).
struct Out<W> {
    w: W,
    side: Side,
    closed: bool,
}

trait Sink: Send {
    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), Error>;
}

impl<W: Write + Send> Sink for Out<W> {
    fn send_frame(&mut self, opcode: u8, payload: &[u8]) -> Result<(), Error> {
        if self.closed {
            return Err(Error::Io(io::ErrorKind::BrokenPipe.into()));
        }
        self.closed = opcode == CLOSE;
        self.w.write_all(&frame(self.side, opcode, payload)?)?;
        self.w.flush()?;
        Ok(())
    }
}

type Shared = Arc<Mutex<dyn Sink + 'static>>;

fn lock<'a>(s: &'a Mutex<dyn Sink + 'static>) -> std::sync::MutexGuard<'a, dyn Sink + 'static> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// Writes binary messages, each one frame.
pub struct WsWriter<W> {
    out: Arc<Mutex<Out<W>>>,
}

impl<W: Write + Send + 'static> WsWriter<W> {
    fn new(w: W, side: Side) -> WsWriter<W> {
        WsWriter { out: Arc::new(Mutex::new(Out { w, side, closed: false })) }
    }

    fn sink(&self) -> Shared {
        self.out.clone()
    }
}

impl<W: Write + Send + 'static> WriteMessage for WsWriter<W> {
    fn write_message(&mut self, message: &[u8]) -> Result<(), Error> {
        self.out.lock().unwrap_or_else(|e| e.into_inner()).send_frame(BINARY, message)
    }

    fn close(&mut self) {
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = out.send_frame(CLOSE, &NORMAL.to_be_bytes());
    }
}

/// Reads binary messages.
pub struct WsReader<R> {
    input: R,
    /// Bytes read and not yet taken.
    buf: Vec<u8>,
    side: Side,
    /// For the answers to pings and closes.
    reply: Option<Shared>,
    closed: bool,
}

impl<R> WsReader<R> {
    fn new(input: R, side: Side) -> WsReader<R> {
        WsReader { input, buf: Vec::new(), side, reply: None, closed: false }
    }

    /// The stream read from (its timeouts).
    pub fn get_ref(&self) -> &R {
        &self.input
    }
}

/// One read, again when the system breaks it off (EINTR on Unix, as when a program this one has
/// started ends): the connection is not lost then.
fn read(input: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        match input.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            done => return done,
        }
    }
}

impl<R: Read> WsReader<R> {
    /// At least `n` bytes in the buffer, read as they come.
    fn fill(&mut self, n: usize) -> io::Result<()> {
        let mut chunk = [0; 16 * 1024];
        while self.buf.len() < n {
            let want = (n - self.buf.len()).min(chunk.len());
            let got = read(&mut self.input, &mut chunk[..want])?;
            if got == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.buf.extend_from_slice(&chunk[..got]);
        }
        Ok(())
    }

    /// The HTTP head up to its empty line (at most [`MAX_HEAD`] bytes); what follows stays.
    fn read_head(&mut self) -> Result<String, Error> {
        let mut looked: usize = 0;
        loop {
            if let Some(end) = self.buf[looked.saturating_sub(3)..]
                .windows(4)
                .position(|w| w == b"\r\n\r\n")
                .map(|p| p + looked.saturating_sub(3) + 4)
            {
                let head: Vec<u8> = self.buf.drain(..end).collect();
                return String::from_utf8(head).map_err(|_| Error::NotPaxon);
            }
            looked = self.buf.len();
            if looked >= MAX_HEAD {
                return Err(Error::TooLarge(looked));
            }
            // (no more than the head may hold)
            self.read_some(MAX_HEAD - looked)?;
        }
    }

    /// What comes in one read, at most `cap` bytes; none: the end.
    fn read_some(&mut self, cap: usize) -> io::Result<()> {
        let mut chunk = [0; 1024];
        let got = read(&mut self.input, &mut chunk[..cap.clamp(1, 1024)])?;
        if got == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.buf.extend_from_slice(&chunk[..got]);
        Ok(())
    }

    /// One frame: whether it is the last of its message, its opcode, its payload (of at most
    /// `room` bytes for data).
    fn read_frame(&mut self, room: usize) -> Result<(bool, u8, Vec<u8>), Error> {
        self.fill(2)?;
        let (b0, b1) = (self.buf[0], self.buf[1]);
        // (no extensions are agreed)
        if b0 & 0x70 != 0 {
            return Err(Error::NotPaxon);
        }
        let (fin, opcode, masked) = (b0 & 0x80 != 0, b0 & 0x0F, b1 & 0x80 != 0);
        // a client masks, a server does not
        if masked != (self.side == Side::Server) {
            return Err(Error::NotPaxon);
        }
        let (len, mut at) = match b1 & 0x7F {
            126 => {
                self.fill(4)?;
                (u16::from_be_bytes([self.buf[2], self.buf[3]]) as u64, 4)
            }
            127 => {
                self.fill(10)?;
                let b: [u8; 8] = self.buf[2..10].try_into().expect("8 bytes");
                (u64::from_be_bytes(b), 10)
            }
            n => (n as u64, 2),
        };
        let control = opcode & 0x8 != 0;
        if control && (len > 125 || !fin) {
            return Err(Error::NotPaxon);
        }
        let limit = if control { 125 } else { room };
        if len > limit as u64 {
            return Err(Error::TooLarge(usize::try_from(len).unwrap_or(usize::MAX)));
        }
        let len = len as usize;
        let key = if masked {
            self.fill(at + 4)?;
            let k: [u8; 4] = self.buf[at..at + 4].try_into().expect("4 bytes");
            at += 4;
            Some(k)
        } else {
            None
        };
        self.fill(at + len)?;
        let mut payload: Vec<u8> = self.buf[at..at + len].to_vec();
        self.buf.drain(..at + len);
        if let Some(k) = key {
            payload.iter_mut().enumerate().for_each(|(i, b)| *b ^= k[i % 4]);
        }
        Ok((fin, opcode, payload))
    }

    fn answer(&self, opcode: u8, payload: &[u8]) {
        if let Some(r) = &self.reply {
            let _ = lock(r).send_frame(opcode, payload);
        }
    }
}

impl<R: Read> ReadMessage for WsReader<R> {
    fn read_message(&mut self, max: usize) -> Result<Vec<u8>, Error> {
        if self.closed {
            return Err(Error::Io(io::ErrorKind::ConnectionAborted.into()));
        }
        let mut message: Option<Vec<u8>> = None;
        loop {
            let room = max - message.as_ref().map_or(0, Vec::len);
            let (fin, opcode, payload) = self.read_frame(room)?;
            match (opcode, &mut message) {
                (PING, _) => {
                    self.answer(PONG, &payload);
                    continue;
                }
                (PONG, _) => continue,
                (CLOSE, _) => {
                    // its status back, as the end is agreed
                    self.answer(CLOSE, &payload[..payload.len().min(2)]);
                    self.closed = true;
                    return Err(Error::Io(io::ErrorKind::ConnectionAborted.into()));
                }
                (BINARY, None) => message = Some(payload),
                (CONTINUATION, Some(m)) => m.extend_from_slice(&payload),
                // text, or a frame out of turn
                _ => return Err(Error::NotPaxon),
            }
            if fin {
                return Ok(message.unwrap_or_default());
            }
        }
    }
}

/// The headers of an HTTP head (names in lower case; repeated ones joined with ", ") and its
/// first line.
fn parse_head(head: &str) -> (String, Vec<(String, String)>) {
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or_default().to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else { continue };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim().to_string());
        match headers.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => {
                v.push_str(", ");
                v.push_str(&value);
            }
            None => headers.push((name, value)),
        }
    }
    (first, headers)
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

/// Whether the comma-separated header `name` has the token `token` (in any case).
fn has_token(headers: &[(String, String)], name: &str, token: &str) -> bool {
    header(headers, name)
        .is_some_and(|v| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
}

/// The client's side: asks for `path` at `host` (the `Host` header, `computer:port`) and
/// takes the server's agreement.
pub fn client<R: Read, W: Write + Send + 'static>(
    reader: R,
    mut writer: W,
    host: &str,
    path: &str,
) -> Result<(WsReader<R>, WsWriter<W>), Error> {
    let key = BASE64.encode(&random::<16>()?);
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    writer.write_all(request.as_bytes())?;
    writer.flush()?;
    let mut r = WsReader::new(reader, Side::Client);
    let head = r.read_head()?;
    let (status, headers) = parse_head(&head);
    let mut words = status.split(' ');
    if !words.next().is_some_and(|v| v.starts_with("HTTP/1.")) {
        return Err(Error::NotPaxon);
    }
    if words.next() != Some("101") {
        return Err(Error::Http(status.split_once(' ').map(|s| s.1).unwrap_or_default().into()));
    }
    if !has_token(&headers, "upgrade", "websocket")
        || header(&headers, "sec-websocket-accept") != Some(accept_of(&key).as_str())
    {
        return Err(Error::NotPaxon);
    }
    let w = WsWriter::new(writer, Side::Client);
    r.reply = Some(w.sink());
    Ok((r, w))
}

/// What a client asked for in its opening handshake.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub path: String,
    pub host: Option<String>,
    /// The page's origin, as a browser or web view sends it (a program sends none).
    pub origin: Option<String>,
    /// It came through a proxy (`Forwarded`, `X-Forwarded-For`): from another computer,
    /// whatever the address it came from.
    pub forwarded: bool,
}

/// Why a server refuses the opening handshake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Forbidden,
}

/// The server's side: reads the client's request, lets `check` refuse it (403), agrees.
pub fn server<R: Read, W: Write + Send + 'static>(
    reader: R,
    mut writer: W,
    check: impl FnOnce(&Request) -> Result<(), Refusal>,
) -> Result<(WsReader<R>, WsWriter<W>, Request), Error> {
    let mut r = WsReader::new(reader, Side::Server);
    let head = r.read_head()?;
    let (first, headers) = parse_head(&head);
    let mut refuse = |status: &str, more: &str| -> Error {
        let answer =
            format!("HTTP/1.1 {status}\r\n{more}Connection: close\r\nContent-Length: 0\r\n\r\n");
        let _ = writer.write_all(answer.as_bytes());
        let _ = writer.flush();
        Error::Http(status.to_string())
    };
    let words: Vec<&str> = first.split(' ').collect();
    let &[method, path, version] = &words[..] else {
        return Err(refuse("400 Bad Request", ""));
    };
    if method != "GET" || version != "HTTP/1.1" {
        return Err(refuse("400 Bad Request", ""));
    }
    if !has_token(&headers, "upgrade", "websocket") || !has_token(&headers, "connection", "upgrade")
    {
        return Err(refuse("426 Upgrade Required", "Upgrade: websocket\r\n"));
    }
    if header(&headers, "sec-websocket-version") != Some("13") {
        return Err(refuse("426 Upgrade Required", "Sec-WebSocket-Version: 13\r\n"));
    }
    let Some(key) = header(&headers, "sec-websocket-key")
        .filter(|k| BASE64.decode(k.trim().as_bytes()).is_ok_and(|b| b.len() == 16))
    else {
        return Err(refuse("400 Bad Request", ""));
    };
    let request = Request {
        path: path.to_string(),
        host: header(&headers, "host").map(str::to_string),
        origin: header(&headers, "origin").map(str::to_string),
        forwarded: header(&headers, "forwarded").is_some()
            || header(&headers, "x-forwarded-for").is_some(),
    };
    if check(&request).is_err() {
        return Err(refuse("403 Forbidden", ""));
    }
    let answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {}\r\n\r\n",
        accept_of(key)
    );
    writer.write_all(answer.as_bytes())?;
    writer.flush()?;
    let w = WsWriter::new(writer, Side::Server);
    r.reply = Some(w.sink());
    Ok((r, w, request))
}

/// Whether a page of `origin` may connect: one of an app (`capacitor://localhost`,
/// `tauri://localhost`, any scheme but http and https), of this computer (`http://localhost`,
/// `https://tauri.localhost`, `127.0.0.1`, `[::1]`) or of paxon.app. Any other web page is
/// refused, so that a page in the user's browser cannot reach the core; `null` (a sandboxed
/// frame) as well. A program sends no origin and is let in.
pub fn origin_allowed(origin: &str) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    let Some((scheme, rest)) = o.split_once("://") else { return false };
    if scheme != "http" && scheme != "https" {
        return !scheme.is_empty();
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    host == "localhost"
        || host.ends_with(".localhost")
        || host == "127.0.0.1"
        || host == "::1"
        || host == "paxon.app"
        || host.ends_with(".paxon.app")
}

/// A WebSocket to a core at `address` (`computer:port`), over TCP: the connection and its
/// reader and writer. Each of its addresses is tried for `timeout`; reads then wait at most
/// `timeout` (a core that hangs in its handshake does not hold the client).
pub fn dial(
    address: &str,
    timeout: std::time::Duration,
) -> Result<(TcpStream, WsReader<TcpStream>, WsWriter<TcpStream>), Error> {
    use std::net::ToSocketAddrs;
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    let mut stream = None;
    for a in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, timeout) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = e,
        }
    }
    let stream = stream.ok_or(last)?;
    let _ = stream.set_nodelay(true);
    stream.set_read_timeout(Some(timeout))?;
    let (reader, writer) = (stream.try_clone()?, stream.try_clone()?);
    let (r, w) = client(reader, writer, address, PATH)?;
    Ok((stream, r, w))
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    #[test]
    fn the_accept_of_rfc_6455() {
        assert_eq!(accept_of("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    type Halves = (WsReader<TcpStream>, WsWriter<TcpStream>);
    type Served = (WsReader<TcpStream>, WsWriter<TcpStream>, Request);

    /// The server's side (with `check`) and the client's of a WebSocket on loopback.
    fn pair(
        check: impl FnOnce(&Request) -> Result<(), Refusal> + Send + 'static,
    ) -> (Result<Served, Error>, Result<Halves, Error>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            server(s.try_clone().unwrap(), s, check)
        });
        let client = dial(&addr, std::time::Duration::from_secs(5)).map(|(_, r, w)| (r, w));
        (server.join().unwrap(), client)
    }

    /// A read the system breaks off is tried again, no end of the connection.
    #[test]
    fn an_interrupted_read_goes_on() {
        struct Broken(io::Cursor<Vec<u8>>, bool);
        impl Read for Broken {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.1 = !self.1;
                if self.1 { Err(io::ErrorKind::Interrupted.into()) } else { self.0.read(buf) }
            }
        }
        let mut input = Broken(io::Cursor::new(b"PXNT".to_vec()), false);
        let mut buf = [0; 3];
        assert_eq!(read(&mut input, &mut buf).unwrap(), 3);
        assert_eq!(&buf, b"PXN");
        assert_eq!(read(&mut input, &mut buf).unwrap(), 1);
        assert_eq!(read(&mut input, &mut buf).unwrap(), 0);
    }

    #[test]
    fn messages_go_both_ways_in_one_piece() {
        let (server, client) = pair(|_| Ok(()));
        let (mut sr, mut sw, request) = server.unwrap();
        let (mut cr, mut cw) = client.unwrap();
        assert_eq!(request.path, "/");
        assert_eq!(request.origin, None);
        for m in [vec![], b"PXNT".to_vec(), vec![7; 125], vec![8; 126], vec![9; 70_000]] {
            cw.write_message(&m).unwrap();
            assert_eq!(sr.read_message(100_000).unwrap(), m);
            sw.write_message(&m).unwrap();
            assert_eq!(cr.read_message(100_000).unwrap(), m);
        }
        // too long for the reader
        cw.write_message(&[1; 300]).unwrap();
        assert!(matches!(sr.read_message(299), Err(Error::TooLarge(300))));
    }

    /// A ping is answered between the messages; a message in several frames is put together;
    /// a close ends the reading on both sides.
    #[test]
    fn pings_pieces_and_the_close() {
        let (server, client) = pair(|_| Ok(()));
        let (mut sr, _sw, _) = server.unwrap();
        let (mut cr, mut cw) = client.unwrap();
        cw.out.lock().unwrap().send_frame(PING, b"hi").unwrap();
        // a message in two frames, as a browser may send it
        let first = frame(Side::Client, BINARY, b"ab").unwrap();
        let mut second = frame(Side::Client, CONTINUATION, b"cd").unwrap();
        let mut both = first;
        both[0] &= 0x7F;
        both.append(&mut second);
        cw.out.lock().unwrap().w.write_all(&both).unwrap();
        assert_eq!(sr.read_message(10).unwrap(), b"abcd");
        cw.close();
        assert!(sr.read_message(10).is_err());
        // the pong, then the close agreed
        assert!(cr.read_message(10).is_err());
    }

    #[test]
    fn a_page_of_another_origin_is_refused() {
        let check = |r: &Request| match &r.origin {
            Some(o) if !origin_allowed(o) => Err(Refusal::Forbidden),
            _ => Ok(()),
        };
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            server(s.try_clone().unwrap(), s, check).err()
        });
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(
            b"GET / HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
              Origin: https://evil.example\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
              Sec-WebSocket-Version: 13\r\n\r\n",
        )
        .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 403"), "{answer}");
        assert!(matches!(server.join().unwrap(), Some(Error::Http(_))));
        for ok in [
            "capacitor://localhost",
            "tauri://localhost",
            "http://localhost",
            "https://tauri.localhost",
            "http://127.0.0.1:8080",
            "http://[::1]:3000",
            "https://app.paxon.app",
        ] {
            assert!(origin_allowed(ok), "{ok}");
        }
        for no in ["null", "https://evil.example", "http://localhost.evil.example", "", "x"] {
            assert!(!origin_allowed(no), "{no}");
        }
    }

    /// Not a WebSocket request, or a head without end: answered and refused, and no more read
    /// than the head may hold.
    #[test]
    fn other_requests_are_refused() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        for (request, status) in [
            (b"GET / HTTP/1.1\r\nHost: x\r\n\r\n".to_vec(), Some("426")),
            (b"POST / HTTP/1.1\r\n\r\n".to_vec(), Some("400")),
            (vec![b'a'; MAX_HEAD + 10], None),
        ] {
            let l = l.try_clone().unwrap();
            let server = thread::spawn(move || {
                let (s, _) = l.accept().unwrap();
                server(s.try_clone().unwrap(), s, |_| Ok(())).err()
            });
            let mut s = TcpStream::connect(addr).unwrap();
            let _ = s.write_all(&request);
            let _ = s.shutdown(std::net::Shutdown::Write);
            let mut answer = String::new();
            let _ = s.read_to_string(&mut answer);
            match status {
                Some(st) => assert!(answer.starts_with(&format!("HTTP/1.1 {st}")), "{answer}"),
                None => assert!(answer.is_empty()),
            }
            assert!(server.join().unwrap().is_some());
        }
    }
}
