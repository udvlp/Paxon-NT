//! The pipe protocol between Paxon and the helper `paxon-flexnet`.
//!
//! Paxon writes one request to the helper's stdin and reads exactly one response from its
//! stdout; there is never more than one request in flight. Every message is a frame:
//!
//! ```text
//! u32 LE  length of the body (at most MAX_MESSAGE)
//! body    u8 tag, then the fields of the message
//! ```
//!
//! Fields: integers little-endian, `bool` one byte (0/1), strings UTF-8 with a `u16` length,
//! byte strings with a `u32` length, `Option<T>` a byte 0/1 and then `T`, lists a `u16` count.
//! The first request is always [`Request::Hello`]; the helper answers with
//! [`Response::Hello`], which carries the outcome of loading the kernel. The helper ends when
//! its stdin closes or after [`Request::Exit`].
//!
//! Encoding and decoding are pure functions ([`Request::encode`], [`Request::decode`], …);
//! [`read_message`] and [`write_message`] add the framing.

use std::io::{self, Read, Write};

use crate::{FramePath, KernelMonitor};

/// Changes whenever a message changes; Paxon and the helper must agree.
pub const PROTOCOL_VERSION: u32 = 1;
/// The largest body accepted (a guard against garbage on the pipe).
pub const MAX_MESSAGE: usize = 1 << 20;

/// A kernel call from Paxon to the helper; one per [`crate::Kernel`] method (`digi` is answered
/// by the handshake).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Handshake with the protocol version of Paxon.
    Hello {
        version: u32,
    },
    Version,
    Channels,
    Cmd {
        func: u8,
        qso: u16,
    },
    Stat {
        func: u8,
        qso: u16,
    },
    FramePath {
        qso: u16,
    },
    GetI {
        qso: u16,
    },
    Ialloc {
        qso: u16,
        len: u32,
    },
    SendFrame {
        qso: u16,
        data: Vec<u8>,
    },
    GetSabm {
        call: String,
    },
    SendUi {
        src: String,
        dest: String,
        text: Vec<u8>,
    },
    BuildFrame {
        src: String,
        path: String,
        port: u8,
    },
    /// `frame` is the id the helper gave in [`Response::Frame`].
    QsoOf {
        frame: u32,
    },
    Connect {
        frame: u32,
    },
    SetMonitor {
        on: bool,
    },
    MonitorActive,
    NextMonitor,
    Exit,
}

/// The helper's answer to one [`Request`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    /// The helper's protocol version, and the kernel: loaded (with the digipeater module or
    /// not) or the reason why not as a code ("dll-not-found", `fault`).
    Hello {
        version: u32,
        kernel: Result<bool, String>,
    },
    /// `Cmd`, `SendFrame`, `SetMonitor`, `Exit`
    Unit,
    /// `Ialloc`, `SendUi`, `MonitorActive`
    Bool(bool),
    /// `Stat`, `GetSabm`, `QsoOf`, `Connect`
    U16(u16),
    /// `Version`
    Text(String),
    Channels(Vec<(u8, String)>),
    /// `FramePath`
    Path(Option<FramePath>),
    /// `GetI`
    Data(Option<Vec<u8>>),
    /// `BuildFrame`: the helper keeps the frame under `id`.
    Frame {
        id: u32,
        path: FramePath,
    },
    /// `NextMonitor`
    Monitor(Option<KernelMonitor>),
    /// The request could not be read.
    Error(String),
}

/// A message that cannot be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid message: {}", self.0)
    }
}

impl std::error::Error for DecodeError {}

/// The errors the helper reports in the handshake ([`Response::Hello`]) and in
/// [`Response::Error`], as codes: Paxon words them in its language. Besides these, the
/// handshake carries the codes of [`crate::KernelError::code`].
pub mod fault {
    use super::DecodeError;

    /// Paxon has sent [`super::Request::Hello`] a second time.
    pub const HELLO_TWICE: &str = "hello-twice";
    const VERSION: &str = "version:";
    const NO_HELLO: &str = "no-hello:";
    const INVALID: &str = "invalid:";

    /// Paxon speaks protocol version `paxon`, the helper `helper`.
    pub fn version(helper: u32, paxon: u32) -> String {
        format!("{VERSION}{helper}:{paxon}")
    }

    /// The first request was no `Hello` (the request, as text).
    pub fn no_hello(request: &str) -> String {
        format!("{NO_HELLO}{request}")
    }

    /// A request that cannot be decoded.
    pub fn invalid(e: &DecodeError) -> String {
        format!("{INVALID}{}", e.0)
    }

    /// A code of this module, read back.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Fault {
        HelloTwice,
        Version { helper: u32, paxon: u32 },
        NoHello(String),
        Invalid(String),
    }

    /// The fault `code` names; None for any other text.
    pub fn parse(code: &str) -> Option<Fault> {
        if code == HELLO_TWICE {
            return Some(Fault::HelloTwice);
        }
        if let Some(v) = code.strip_prefix(VERSION) {
            let (helper, paxon) = v.split_once(':')?;
            return Some(Fault::Version {
                helper: helper.parse().ok()?,
                paxon: paxon.parse().ok()?,
            });
        }
        if let Some(r) = code.strip_prefix(NO_HELLO) {
            return Some(Fault::NoHello(r.to_string()));
        }
        code.strip_prefix(INVALID).map(|e| Fault::Invalid(e.to_string()))
    }
}

type Res<T> = Result<T, DecodeError>;

// --- writing

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(u8::from(v))
    }
    /// Longer strings are cut (calls and paths are short).
    fn str(&mut self, s: &str) -> &mut Self {
        let mut n = s.len().min(usize::from(u16::MAX));
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        self.u16(n as u16);
        self.0.extend_from_slice(&s.as_bytes()[..n]);
        self
    }
    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        let n = b.len().min(MAX_MESSAGE / 2);
        self.u32(n as u32);
        self.0.extend_from_slice(&b[..n]);
        self
    }
    fn path(&mut self, p: &FramePath) -> &mut Self {
        self.str(&p.src).str(&p.dest).str(&p.digis)
    }
}

// --- reading

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take(&mut self, n: usize) -> Res<&[u8]> {
        if self.0.len() < n {
            return Err(DecodeError("too short".to_string()));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Res<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Res<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Res<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn bool(&mut self) -> Res<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(DecodeError(format!("bool {v}"))),
        }
    }
    fn str(&mut self) -> Res<String> {
        let n = usize::from(self.u16()?);
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| DecodeError("UTF-8".to_string()))
    }
    fn bytes(&mut self) -> Res<Vec<u8>> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }
    fn path(&mut self) -> Res<FramePath> {
        Ok(FramePath { src: self.str()?, dest: self.str()?, digis: self.str()? })
    }
    fn end(&self) -> Res<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(DecodeError(format!("{} bytes too many", self.0.len())))
        }
    }
}

impl Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::default();
        match self {
            Request::Hello { version } => o.u8(1).u32(*version),
            Request::Version => o.u8(2),
            Request::Channels => o.u8(3),
            Request::Cmd { func, qso } => o.u8(4).u8(*func).u16(*qso),
            Request::Stat { func, qso } => o.u8(5).u8(*func).u16(*qso),
            Request::FramePath { qso } => o.u8(6).u16(*qso),
            Request::GetI { qso } => o.u8(7).u16(*qso),
            Request::Ialloc { qso, len } => o.u8(8).u16(*qso).u32(*len),
            Request::SendFrame { qso, data } => o.u8(9).u16(*qso).bytes(data),
            Request::GetSabm { call } => o.u8(10).str(call),
            Request::SendUi { src, dest, text } => o.u8(11).str(src).str(dest).bytes(text),
            Request::BuildFrame { src, path, port } => o.u8(12).str(src).str(path).u8(*port),
            Request::QsoOf { frame } => o.u8(13).u32(*frame),
            Request::Connect { frame } => o.u8(14).u32(*frame),
            Request::SetMonitor { on } => o.u8(15).bool(*on),
            Request::MonitorActive => o.u8(16),
            Request::NextMonitor => o.u8(17),
            Request::Exit => o.u8(18),
        };
        o.0
    }

    pub fn decode(body: &[u8]) -> Res<Request> {
        let mut i = In(body);
        let r = match i.u8()? {
            1 => Request::Hello { version: i.u32()? },
            2 => Request::Version,
            3 => Request::Channels,
            4 => Request::Cmd { func: i.u8()?, qso: i.u16()? },
            5 => Request::Stat { func: i.u8()?, qso: i.u16()? },
            6 => Request::FramePath { qso: i.u16()? },
            7 => Request::GetI { qso: i.u16()? },
            8 => Request::Ialloc { qso: i.u16()?, len: i.u32()? },
            9 => Request::SendFrame { qso: i.u16()?, data: i.bytes()? },
            10 => Request::GetSabm { call: i.str()? },
            11 => Request::SendUi { src: i.str()?, dest: i.str()?, text: i.bytes()? },
            12 => Request::BuildFrame { src: i.str()?, path: i.str()?, port: i.u8()? },
            13 => Request::QsoOf { frame: i.u32()? },
            14 => Request::Connect { frame: i.u32()? },
            15 => Request::SetMonitor { on: i.bool()? },
            16 => Request::MonitorActive,
            17 => Request::NextMonitor,
            18 => Request::Exit,
            t => return Err(DecodeError(format!("request {t}"))),
        };
        i.end()?;
        Ok(r)
    }
}

impl Response {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out::default();
        match self {
            Response::Hello { version, kernel } => {
                o.u8(1).u32(*version);
                match kernel {
                    Ok(digi) => o.u8(0).bool(*digi),
                    Err(e) => o.u8(1).str(e),
                }
            }
            Response::Unit => o.u8(2),
            Response::Bool(v) => o.u8(3).bool(*v),
            Response::U16(v) => o.u8(4).u16(*v),
            Response::Text(s) => o.u8(5).str(s),
            Response::Channels(list) => {
                let n = list.len().min(usize::from(u16::MAX));
                o.u8(6).u16(n as u16);
                for (ch, name) in &list[..n] {
                    o.u8(*ch).str(name);
                }
                &mut o
            }
            Response::Path(p) => match p {
                Some(p) => o.u8(7).bool(true).path(p),
                None => o.u8(7).bool(false),
            },
            Response::Data(d) => match d {
                Some(d) => o.u8(8).bool(true).bytes(d),
                None => o.u8(8).bool(false),
            },
            Response::Frame { id, path } => o.u8(9).u32(*id).path(path),
            Response::Monitor(m) => match m {
                None => o.u8(10).bool(false),
                Some(m) => {
                    o.u8(10).bool(true).u8(m.frame_type).str(&m.src).str(&m.dest);
                    let n = m.digis.len().min(usize::from(u16::MAX));
                    o.u16(n as u16);
                    for d in &m.digis[..n] {
                        o.str(d);
                    }
                    o.u8(m.next_digi)
                        .u8(m.pid)
                        .u8(m.rx_seq)
                        .u8(m.ns)
                        .bool(m.cmd)
                        .bool(m.pf)
                        .bool(m.dama)
                        .bool(m.tx)
                        .u8(m.port)
                        .bytes(&m.text)
                }
            },
            Response::Error(e) => o.u8(11).str(e),
        };
        o.0
    }

    pub fn decode(body: &[u8]) -> Res<Response> {
        let mut i = In(body);
        let r = match i.u8()? {
            1 => {
                let version = i.u32()?;
                let kernel = match i.u8()? {
                    0 => Ok(i.bool()?),
                    1 => Err(i.str()?),
                    v => return Err(DecodeError(format!("Hello {v}"))),
                };
                Response::Hello { version, kernel }
            }
            2 => Response::Unit,
            3 => Response::Bool(i.bool()?),
            4 => Response::U16(i.u16()?),
            5 => Response::Text(i.str()?),
            6 => {
                let n = i.u16()?;
                let mut list = Vec::new();
                for _ in 0..n {
                    list.push((i.u8()?, i.str()?));
                }
                Response::Channels(list)
            }
            7 => Response::Path(if i.bool()? { Some(i.path()?) } else { None }),
            8 => Response::Data(if i.bool()? { Some(i.bytes()?) } else { None }),
            9 => Response::Frame { id: i.u32()?, path: i.path()? },
            10 => Response::Monitor(if i.bool()? {
                let frame_type = i.u8()?;
                let src = i.str()?;
                let dest = i.str()?;
                let n = i.u16()?;
                let mut digis = Vec::new();
                for _ in 0..n {
                    digis.push(i.str()?);
                }
                Some(KernelMonitor {
                    frame_type,
                    src,
                    dest,
                    digis,
                    next_digi: i.u8()?,
                    pid: i.u8()?,
                    rx_seq: i.u8()?,
                    ns: i.u8()?,
                    cmd: i.bool()?,
                    pf: i.bool()?,
                    dama: i.bool()?,
                    tx: i.bool()?,
                    port: i.u8()?,
                    text: i.bytes()?,
                })
            } else {
                None
            }),
            11 => Response::Error(i.str()?),
            t => return Err(DecodeError(format!("response {t}"))),
        };
        i.end()?;
        Ok(r)
    }
}

/// Writes one frame (length and body) and flushes.
pub fn write_message(w: &mut impl Write, body: &[u8]) -> io::Result<()> {
    if body.len() > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "message too long"));
    }
    w.write_all(&(body.len() as u32).to_le_bytes())?;
    w.write_all(body)?;
    w.flush()
}

/// Reads one frame; `Ok(None)` when the stream ends before it starts.
pub fn read_message(r: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    let mut got = 0;
    while got < len.len() {
        match r.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "message too long"));
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body)?;
    Ok(Some(body))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> FramePath {
        FramePath { src: "DL1XYZ-1".into(), dest: "DB0ABC".into(), digis: "3 DB0XYZ".into() }
    }

    #[test]
    fn requests_round_trip() {
        let all = [
            Request::Hello { version: PROTOCOL_VERSION },
            Request::Version,
            Request::Channels,
            Request::Cmd { func: 18, qso: 513 },
            Request::Stat { func: 4, qso: 0xFFFF },
            Request::FramePath { qso: 7 },
            Request::GetI { qso: 8 },
            Request::Ialloc { qso: 9, len: 256 },
            Request::SendFrame { qso: 10, data: (0..=255).collect() },
            Request::SendFrame { qso: 10, data: Vec::new() },
            Request::GetSabm { call: "DL1XYZ-15".into() },
            Request::SendUi {
                src: "DL1XYZ".into(),
                dest: "CQ 3".into(),
                text: b"hallo\r\x00\xff".to_vec(),
            },
            Request::BuildFrame { src: "DL1XYZ".into(), path: "DB0ABC 3 DB0XYZ".into(), port: 3 },
            Request::QsoOf { frame: 42 },
            Request::Connect { frame: u32::MAX },
            Request::SetMonitor { on: true },
            Request::SetMonitor { on: false },
            Request::MonitorActive,
            Request::NextMonitor,
            Request::Exit,
        ];
        let mut tags = std::collections::HashSet::new();
        for r in all {
            let b = r.encode();
            tags.insert(b[0]);
            assert_eq!(Request::decode(&b), Ok(r));
        }
        // every request kind is covered
        assert_eq!(tags.len(), 18);
    }

    #[test]
    fn responses_round_trip() {
        let all = [
            Response::Hello { version: PROTOCOL_VERSION, kernel: Ok(true) },
            Response::Hello { version: 7, kernel: Err("DLL nicht gefunden".into()) },
            Response::Unit,
            Response::Bool(true),
            Response::Bool(false),
            Response::U16(0x4005),
            Response::Text("3.3h".into()),
            Response::Channels(vec![(0, "AFSK 1200".into()), (15, "Ä9600".into())]),
            Response::Channels(Vec::new()),
            Response::Path(Some(path())),
            Response::Path(None),
            Response::Data(Some(b"text\r".to_vec())),
            Response::Data(Some(Vec::new())),
            Response::Data(None),
            Response::Frame { id: 3, path: path() },
            Response::Monitor(None),
            Response::Monitor(Some(KernelMonitor {
                frame_type: 10,
                src: "DL1XYZ".into(),
                dest: "CQ".into(),
                digis: vec!["DB0AAA".into(), "DB0BBB".into()],
                next_digi: 1,
                pid: 0xF0,
                rx_seq: 3,
                ns: 5,
                cmd: true,
                pf: false,
                dama: true,
                tx: true,
                port: 15,
                text: b"cq cq".to_vec(),
            })),
            Response::Monitor(Some(KernelMonitor::default())),
            Response::Error("ungültig".into()),
        ];
        let mut tags = std::collections::HashSet::new();
        for r in all {
            let b = r.encode();
            tags.insert(b[0]);
            assert_eq!(Response::decode(&b), Ok(r));
        }
        assert_eq!(tags.len(), 11);
    }

    #[test]
    fn bad_messages() {
        assert!(Request::decode(&[]).is_err());
        assert!(Request::decode(&[99]).is_err());
        // cut short, and one byte too many
        let b = Request::Cmd { func: 1, qso: 2 }.encode();
        assert!(Request::decode(&b[..b.len() - 1]).is_err());
        let mut long = b.clone();
        long.push(0);
        assert!(Request::decode(&long).is_err());
        assert!(Response::decode(&[3, 2]).is_err());
        assert!(Response::decode(&[5, 2, 0, 0xFF, 0xFE]).is_err());
    }

    #[test]
    fn framing() {
        let mut pipe = Vec::new();
        write_message(&mut pipe, &Request::Version.encode()).unwrap();
        write_message(&mut pipe, &Request::Exit.encode()).unwrap();
        assert_eq!(&pipe[..5], &[1, 0, 0, 0, 2]);
        let mut r = pipe.as_slice();
        assert_eq!(read_message(&mut r).unwrap(), Some(vec![2]));
        assert_eq!(read_message(&mut r).unwrap(), Some(vec![18]));
        assert_eq!(read_message(&mut r).unwrap(), None);
        // a frame cut off in the length or in the body
        assert!(read_message(&mut &[1u8, 0][..]).is_err());
        assert!(read_message(&mut &[3u8, 0, 0, 0, 1][..]).is_err());
        assert!(read_message(&mut &[0xFFu8, 0xFF, 0xFF, 0xFF][..]).is_err());
    }
}
