//! AGWPE: the TCP interface of the AGW Packet Engine (SV2AGW), which other programs offer as
//! well (Direwolf, UZ7HO's soundmodem). Written from the published description of the interface
//! ("AGWPE TCP/IP API Tutorial", LU7DID and SV2AGW, 2000).
//!
//! Every message is a header of 36 bytes and the data it announces ([`encode`], [`Decoder`]):
//! the radio port of the server (0 for the first), the kind (a letter), a PID, two calls and
//! the length of the data.
//!
//! The server offers both layer 2 of its own (connections by call) and raw AX.25 frames in both
//! directions (kind `K`). Paxon uses it as a frame port with the raw frames: so its own layer 2
//! runs, and with it the monitor, UI frames, the digipeater and the AX.25 parameters, as with
//! KISS. Paxon registers no call with the server (kind `X`), which would make the server answer
//! the frames for that call itself.
//!
//! After connecting, Paxon logs in if a user is set (`P`; the server asks for that only from
//! computers it does not trust, and says nothing about the result), asks for the radio ports
//! (`G`) and switches the raw frames on (`k`, a toggle: sent once per connection). The device
//! is ready once the server has answered. A server that ignores a client it has not let in
//! stays silent: after [`ANSWER_WAIT`] the connection is given up and tried again. The question
//! for the radio ports goes out again every [`ASK_INTERVAL`], so that a server gone without
//! closing the connection is noticed.

use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

use crate::kiss::MAX_FRAME;
use crate::tnc::{Output, Protocol, TncParams};
use crate::{AgwpeFault, Detail, DeviceStatus};

pub mod server;

/// The TCP port of the server unless its settings say otherwise.
pub const DEFAULT_PORT: u16 = 8000;

/// The length of the header of a message.
pub const HEADER_LEN: usize = 36;

/// Data longer than this is no message of the interface: the bytes are out of step.
pub const MAX_DATA: usize = 65_536;

/// The kinds of the messages used.
pub const LOGIN: u8 = b'P';
pub const PORTS: u8 = b'G';
pub const RAW_ON: u8 = b'k';
pub const RAW_FRAME: u8 = b'K';

/// How long the server may take to answer before the connection is given up.
pub const ANSWER_WAIT: Duration = Duration::from_secs(10);

/// The pause between two questions for the radio ports, once the server has answered.
pub const ASK_INTERVAL: Duration = Duration::from_secs(60);

/// User and password take this many bytes each in a login, filled up with zeros.
const LOGIN_FIELD: usize = 255;

/// A frame of Paxon's that the server hands back this long after it was sent is no received
/// one ([`Agwpe::sent`]).
const ECHO_TIME: Duration = Duration::from_secs(120);

/// The frames kept for [`ECHO_TIME`] at most.
const ECHO_FRAMES: usize = 64;

/// User and password for a server that asks for them.
#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    pub user: String,
    pub password: String,
}

/// The password goes into no log.
impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Login").field("user", &self.user).finish_non_exhaustive()
    }
}

impl Login {
    /// The data of the login message: each text as Windows-1252, ended by a zero.
    fn data(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(2 * LOGIN_FIELD);
        for text in [&self.user, &self.password] {
            let end = out.len() + LOGIN_FIELD;
            let bytes = text.chars().map(|c| cp1252::encode_char(c).unwrap_or(b'?'));
            out.extend(bytes.take(LOGIN_FIELD - 1));
            out.resize(end, 0);
        }
        out
    }
}

/// A message of the server: the header as far as it is used, and the data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The radio port, 0 for the first.
    pub port: u8,
    pub kind: u8,
    pub pid: u8,
    /// The calls of the header, as text; empty: none.
    pub from: String,
    pub to: String,
    pub data: Vec<u8>,
}

/// A call of the header: up to its zero.
fn call_text(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    cp1252::decode(&field[..end]).trim().to_string()
}

/// One message; PID and calls stay empty (the kinds used have them in the data or not at all).
pub fn encode(port: u8, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0; HEADER_LEN];
    out[0] = port;
    out[4] = kind;
    out[28..32].copy_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

/// A raw frame for the radio port `port`: in front of it the byte KISS has there, the port in
/// the high nibble (the server takes the port of the header).
pub fn encode_frame(port: u8, frame: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(frame.len() + 1);
    data.push((u32::from(port) << 4) as u8);
    data.extend_from_slice(frame);
    encode(port, RAW_FRAME, &data)
}

/// The announced length of the data makes no sense: nothing after it can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfStep;

/// Takes the bytes of the server apart into messages.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    buffer: Vec<u8>,
    broken: bool,
}

impl Decoder {
    /// Feeds bytes; every complete message goes to `messages`. After an error the decoder
    /// takes nothing any more.
    pub fn input(
        &mut self,
        data: &[u8],
        mut messages: impl FnMut(Message),
    ) -> Result<(), OutOfStep> {
        if self.broken {
            return Err(OutOfStep);
        }
        self.buffer.extend_from_slice(data);
        let mut rest = &self.buffer[..];
        while let Some((header, after)) = rest.split_at_checked(HEADER_LEN) {
            let len = u32::from_le_bytes([header[28], header[29], header[30], header[31]]);
            let len = usize::try_from(len).unwrap_or(usize::MAX);
            if len > MAX_DATA {
                self.broken = true;
                self.buffer = Vec::new();
                return Err(OutOfStep);
            }
            let Some((data, next)) = after.split_at_checked(len) else { break };
            messages(Message {
                port: header[0],
                kind: header[4],
                pid: header[6],
                from: call_text(&header[8..18]),
                to: call_text(&header[18..28]),
                data: data.to_vec(),
            });
            rest = next;
        }
        let used = self.buffer.len() - rest.len();
        self.buffer.drain(..used);
        Ok(())
    }
}

/// The radio ports a server names in its answer: "2;Port1 with KPC3 on COM1;Port2 with
/// Loopback Port;" (the number of ports, then each with its number and description).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioPorts {
    count: Option<u32>,
    /// The number (1 for the first) and the whole entry.
    entries: Vec<(u32, String)>,
}

impl RadioPorts {
    pub fn parse(data: &[u8]) -> RadioPorts {
        let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
        let text = cp1252::decode(&data[..end]);
        let mut parts = text.split(';').map(str::trim);
        let count = parts.next().and_then(|n| n.parse().ok());
        let entry = |p: &str| {
            let rest = p.strip_prefix("Port")?.trim_start();
            let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            let shown = p.chars().filter(|c| !c.is_control()).take(60).collect();
            Some((rest[..digits].parse().ok()?, shown))
        };
        RadioPorts { count, entries: parts.filter_map(entry).collect() }
    }

    /// What the server says about the port `number` (1 for the first).
    pub fn name(&self, number: u32) -> Option<&str> {
        self.entries.iter().find(|(n, _)| *n == number).map(|(_, name)| name.as_str())
    }

    /// The server has no port `number`: by the entries (Direwolf's channels may have gaps),
    /// by the count if there are none. An answer without either rules no port out.
    pub fn lacks(&self, number: u32) -> bool {
        if self.entries.is_empty() {
            self.count.is_some_and(|c| number > c)
        } else {
            self.name(number).is_none()
        }
    }
}

/// The client's side of the interface for the TNC device thread; `params.port` is the address
/// "host:port", `params.kiss_port` the radio port (0 for the first).
#[derive(Debug, Clone)]
pub struct Agwpe {
    port: u8,
    address: String,
    login: Option<Login>,
    decoder: Decoder,
    /// The server has sent something: it has let the client in.
    answered: bool,
    /// The last question went out then; `waiting` until the server sends something.
    asked: Option<Instant>,
    waiting: bool,
    /// The status with the name of the radio port, reported once the device is open.
    status: Option<String>,
    /// The status last reported.
    reported: String,
    /// The frames sent lately. The server may hand them back as raw frames, like received
    /// ones (AGWPE does for connected frames); each is passed over once.
    sent: VecDeque<(Instant, Vec<u8>)>,
}

impl Agwpe {
    pub fn new(params: &TncParams) -> Agwpe {
        Agwpe {
            port: params.kiss_port,
            address: params.port.clone(),
            login: params.login.clone().filter(|l| !l.user.is_empty()),
            decoder: Decoder::default(),
            answered: false,
            asked: None,
            waiting: false,
            status: None,
            reported: String::new(),
            sent: VecDeque::new(),
        }
    }

    fn ask(&mut self, now: Instant, out: &mut Output) {
        out.write.extend(encode(0, PORTS, &[]));
        self.asked = Some(now);
        self.waiting = true;
    }

    /// Whether `frame` is one of Paxon's own handed back; it is forgotten then.
    fn is_echo(&mut self, frame: &[u8], now: Instant) -> bool {
        while self.sent.front().is_some_and(|(t, _)| now.duration_since(*t) > ECHO_TIME) {
            self.sent.pop_front();
        }
        match self.sent.iter().position(|(_, f)| f == frame) {
            Some(i) => {
                self.sent.remove(i);
                true
            }
            None => false,
        }
    }

    fn message(&mut self, m: Message, now: Instant, out: &mut Output) {
        match m.kind {
            RAW_FRAME if m.port == self.port => {
                // in front of the frame the byte with the port, as KISS has it
                let Some(frame) = m.data.get(1..).filter(|f| f.len() <= MAX_FRAME) else { return };
                if !self.is_echo(frame, now) {
                    out.received(frame.to_vec());
                }
            }
            PORTS => {
                let ports = RadioPorts::parse(&m.data);
                let number = u32::from(self.port) + 1;
                if ports.lacks(number) {
                    let names: Vec<&str> = ports.entries.iter().map(|(_, n)| n.as_str()).collect();
                    out.debug(format!(
                        "AGWPE: {:?} radio ports: {}",
                        ports.count,
                        names.join("; ")
                    ));
                    out.failed = Some(AgwpeFault::NoRadioPort(number));
                    return;
                }
                if let Some(name) = ports.name(number) {
                    let text = format!("{name}, {}", self.address);
                    if text != self.reported {
                        self.reported.clone_from(&text);
                        out.debug(format!("AGWPE: {text}"));
                        self.status = Some(text);
                    }
                }
            }
            _ => {}
        }
    }
}

impl Protocol for Agwpe {
    fn start(&mut self, now: Instant, out: &mut Output) {
        if let Some(login) = &self.login {
            out.write.extend(encode(0, LOGIN, &login.data()));
        }
        self.ask(now, out);
        out.write.extend(encode(0, RAW_ON, &[]));
    }

    fn start_wait(&self) -> Duration {
        ANSWER_WAIT
    }

    fn started(&self) -> bool {
        self.answered
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        let mut decoder = std::mem::take(&mut self.decoder);
        let read = decoder.input(data, |m| {
            self.answered = true;
            self.waiting = false;
            self.message(m, now, out);
        });
        self.decoder = decoder;
        if read.is_err() {
            out.failed = Some(AgwpeFault::OutOfStep);
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        for f in frames {
            out.write.extend(encode_frame(self.port, f));
            if self.sent.len() == ECHO_FRAMES {
                self.sent.pop_front();
            }
            self.sent.push_back((now, f.clone()));
        }
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        if let Some(text) = self.status.take() {
            out.status = Some((DeviceStatus::Ready, Detail::Text(text)));
        }
        let since = self.asked.map_or(Duration::MAX, |t| now.saturating_duration_since(t));
        if self.waiting && since >= ANSWER_WAIT {
            out.failed = Some(AgwpeFault::NoAnswer);
            return None;
        }
        if !self.waiting && since >= ASK_INTERVAL {
            self.ask(now, out);
            return Some(ANSWER_WAIT);
        }
        Some(if self.waiting { ANSWER_WAIT } else { ASK_INTERVAL }.saturating_sub(since))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(n: u8) -> Vec<u8> {
        (0..20).map(|i| i ^ n).collect()
    }

    fn params(kiss_port: u8) -> TncParams {
        TncParams { port: "localhost:8000".into(), kiss_port, ..TncParams::default() }
    }

    fn decode(data: &[u8]) -> Vec<Message> {
        let mut v = Vec::new();
        Decoder::default().input(data, |m| v.push(m)).unwrap();
        v
    }

    #[test]
    fn a_message_is_a_header_and_its_data() {
        let m = encode(1, RAW_FRAME, b"abc");
        assert_eq!(m.len(), HEADER_LEN + 3);
        assert_eq!((m[0], m[4]), (1, b'K'));
        assert_eq!(m[28..36], [3, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&m[36..], b"abc");
        assert!(m[5..28].iter().all(|&b| b == 0), "no PID, no calls");
        let [m] = &decode(&m)[..] else { panic!() };
        assert_eq!((m.port, m.kind, m.pid, &m.data[..]), (1, b'K', 0, &b"abc"[..]));
        assert!(m.from.is_empty() && m.to.is_empty());
        // the byte in front of a raw frame: the port in the high nibble
        assert_eq!(encode_frame(0, &[9])[36..], [0x00, 9]);
        assert_eq!(encode_frame(2, &[9])[36..], [0x20, 9]);
        assert_eq!(encode_frame(17, &[9])[0], 17);
    }

    #[test]
    fn messages_come_in_any_pieces() {
        let mut wire = encode(0, PORTS, b"1;Port1 x;");
        wire.extend(encode(0, b'k', &[]));
        wire.extend(encode_frame(3, &frame(1)));
        wire.extend(encode(0, b'H', &vec![7; MAX_DATA]));
        let whole = decode(&wire);
        assert_eq!(whole.len(), 4);
        for size in [1, 35, 36, 37, 1000] {
            let mut decoder = Decoder::default();
            let mut got = Vec::new();
            for piece in wire.chunks(size) {
                decoder.input(piece, |m| got.push(m)).unwrap();
            }
            assert_eq!(got, whole, "pieces of {size} bytes");
        }
        // an incomplete message waits
        assert_eq!(decode(&wire[..wire.len() - 1]).len(), 3);
    }

    /// A length no message has: what came before it counts, nothing after it does, and
    /// nothing is kept for it.
    #[test]
    fn a_senseless_length_ends_the_reading() {
        for len in [MAX_DATA as u32 + 1, 0x8000_0000, u32::MAX] {
            let mut wire = encode(0, PORTS, b"1;");
            let mut bad = encode(0, RAW_FRAME, &[]);
            bad[28..32].copy_from_slice(&len.to_le_bytes());
            wire.extend(bad);
            wire.extend(encode(0, PORTS, b"1;"));
            let mut decoder = Decoder::default();
            let mut got = 0;
            assert_eq!(decoder.input(&wire, |_| got += 1), Err(OutOfStep));
            assert_eq!(got, 1);
            assert_eq!(decoder.input(&encode(0, PORTS, &[]), |_| got += 1), Err(OutOfStep));
            assert_eq!((got, decoder.buffer.len()), (1, 0));
            // the device gives the connection up
            let mut a = Agwpe::new(&params(0));
            let mut out = Output::default();
            a.input(&wire, Instant::now(), &mut out);
            assert_eq!(out.failed, Some(AgwpeFault::OutOfStep));
        }
    }

    #[test]
    fn radio_ports_of_an_answer() {
        // with zeros behind it, as AGWPE sends it
        let p = RadioPorts::parse(b"2;Port1 with KPC3 On COM1: 145.030Mhz;Port2 with Loop;\0\0\0");
        assert_eq!(p.name(1), Some("Port1 with KPC3 On COM1: 145.030Mhz"));
        assert_eq!(p.name(2), Some("Port2 with Loop"));
        assert!(!p.lacks(2) && p.lacks(3) && p.lacks(0));
        // gaps between the channels
        let p = RadioPorts::parse(b"2;Port1 first soundcard mono;Port3 other;");
        assert!(!p.lacks(1) && p.lacks(2) && !p.lacks(3));
        // Port1 is not Port10
        assert_eq!(RadioPorts::parse(b"1;Port10 x;").name(1), None);
        // only the count, and nothing that can be read
        let p = RadioPorts::parse(b"2;KISS TNC;");
        assert!(!p.lacks(2) && p.lacks(3));
        for text in [&b""[..], b"\0", b"x;y;z", b"\xFF\xFE", b"Port1;"] {
            assert!(!RadioPorts::parse(text).lacks(9), "{text:?}");
        }
    }

    /// The start: login (only with a user), the question for the ports, raw frames on, once.
    #[test]
    fn start_messages() {
        let now = Instant::now();
        let mut out = Output::default();
        Agwpe::new(&params(0)).start(now, &mut out);
        let kinds = |out: &Output| decode(&out.write).iter().map(|m| m.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&out), [PORTS, RAW_ON]);

        let login = |user: &str, password: &str| {
            Some(Login { user: user.into(), password: password.into() })
        };
        let mut out = Output::default();
        let p = TncParams { login: login("", "geheim"), ..params(0) };
        Agwpe::new(&p).start(now, &mut out);
        assert_eq!(kinds(&out), [PORTS, RAW_ON], "no user, no login");

        let mut out = Output::default();
        let long = "x".repeat(300);
        let p = TncParams { login: login("Jörg", &long), ..params(0) };
        Agwpe::new(&p).start(now, &mut out);
        assert_eq!(kinds(&out), [LOGIN, PORTS, RAW_ON]);
        let data = &decode(&out.write)[0].data;
        assert_eq!(data.len(), 510);
        assert_eq!(data[..6], [b'J', 0xF6, b'r', b'g', 0, 0]);
        assert_eq!((data[254], data[255], data[508], data[509]), (0, b'x', b'x', 0));
        let shown = format!("{:?}", login("DL1ABC", "geheim"));
        assert!(shown.contains("DL1ABC") && !shown.contains("geheim"), "{shown}");
    }

    /// Ready with the first answer, with the server's name of the radio port; frames of other
    /// radio ports and other messages are passed over.
    #[test]
    fn frames_of_its_radio_port() {
        let now = Instant::now();
        let mut a = Agwpe::new(&params(1));
        let mut out = Output::default();
        a.start(now, &mut out);
        assert!(!a.started());
        a.input(&encode(0, PORTS, b"2;Port1 VHF;Port2 UHF;"), now, &mut out);
        assert!(a.started());
        out = Output::default();
        assert_eq!(a.service(now, &mut out), Some(ASK_INTERVAL));
        let text = Detail::Text("Port2 UHF, localhost:8000".into());
        assert_eq!(out.status, Some((DeviceStatus::Ready, text)));

        out = Output::default();
        let mut wire = encode_frame(0, &frame(1));
        wire.extend(encode_frame(1, &frame(2)));
        wire.extend(encode(1, b'U', b"1:Fm DL1ABC To CQ <UI>"));
        wire.extend(encode(1, RAW_FRAME, &[]));
        wire.extend(encode_frame(1, &[0; 14]));
        wire.extend(encode_frame(1, &vec![0; MAX_FRAME + 1]));
        a.input(&wire, now, &mut out);
        assert_eq!(out, Output { frames: vec![frame(2)], ..Output::default() });

        out = Output::default();
        a.send(&[frame(3), frame(4)], now, &mut out);
        let mut expect = encode_frame(1, &frame(3));
        expect.extend(encode_frame(1, &frame(4)));
        assert_eq!(out.write, expect);
    }

    /// A frame the server hands back is passed over, once for each time it was sent; one that
    /// comes much later was received.
    #[test]
    fn own_frames_handed_back_are_no_received_ones() {
        let now = Instant::now();
        let mut a = Agwpe::new(&params(0));
        let mut out = Output::default();
        a.send(&[frame(1), frame(2), frame(1)], now, &mut out);
        let back = encode_frame(0, &frame(1));
        for _ in 0..2 {
            a.input(&back, now, &mut out);
        }
        assert!(out.frames.is_empty());
        a.input(&back, now, &mut out);
        assert_eq!(out.frames, [frame(1)]);
        a.input(&encode_frame(0, &frame(2)), now + ECHO_TIME * 2, &mut out);
        assert_eq!(out.frames, [frame(1), frame(2)]);
        for i in 0..200 {
            a.send(&[frame(i)], now, &mut out);
        }
        assert_eq!(a.sent.len(), ECHO_FRAMES);
    }

    #[test]
    fn a_radio_port_the_server_lacks() {
        let now = Instant::now();
        let mut a = Agwpe::new(&params(2));
        let mut out = Output::default();
        a.input(&encode(0, PORTS, b"1;Port1 VHF;"), now, &mut out);
        assert_eq!(out.failed, Some(AgwpeFault::NoRadioPort(3)));
    }

    /// A silent server (no login, or gone) is given up; one that answers is asked again and
    /// again, anything it sends counts as an answer.
    #[test]
    fn a_silent_server_is_given_up() {
        let start = Instant::now();
        let mut a = Agwpe::new(&params(0));
        let mut out = Output::default();
        a.start(start, &mut out);
        assert_eq!(a.service(start, &mut out), Some(ANSWER_WAIT));
        assert_eq!(out.failed, None);
        a.service(start + ANSWER_WAIT, &mut out);
        assert_eq!(out.failed, Some(AgwpeFault::NoAnswer));

        let mut a = Agwpe::new(&params(0));
        out = Output::default();
        a.start(start, &mut out);
        a.input(&encode_frame(0, &frame(1)), start, &mut out);
        assert!(a.started());
        out = Output::default();
        let later = start + ASK_INTERVAL;
        assert_eq!(a.service(later, &mut out), Some(ANSWER_WAIT));
        assert_eq!(out.write, encode(0, PORTS, &[]), "asked again, raw frames not switched off");
        // a message meanwhile: the server is there
        a.input(&encode_frame(0, &frame(1)), later, &mut out);
        a.service(later + ANSWER_WAIT, &mut out);
        assert_eq!(out.failed, None);
        let again = later + ASK_INTERVAL;
        a.service(again, &mut out);
        a.service(again + ANSWER_WAIT, &mut out);
        assert_eq!(out.failed, Some(AgwpeFault::NoAnswer));
    }
}
