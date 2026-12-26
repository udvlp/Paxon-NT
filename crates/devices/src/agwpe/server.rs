//! The server's side of the AGWPE interface, over which other programs use Paxon's radio
//! channels, sans-I/O: the bytes of a program in, what it wants out ([`Session`], [`Request`]),
//! and the messages to it. Written from the published description, as the client's side
//! ([`super`]).
//!
//! Frames and the monitor the session does by itself; the connections, the calls registered
//! and the stations heard are the core's, which answers with [`connected`], [`data`] and the
//! other functions here.

use ax25::{Callsign, Control, Digi, Frame, FrameKind, Unnumbered};

use super::{Decoder, HEADER_LEN, LOGIN, Message, OutOfStep, PORTS, RAW_FRAME, RAW_ON};
use crate::kiss::MAX_FRAME;

const VERSION: u8 = b'R';
const PORT_STATE: u8 = b'g';
const REGISTER: u8 = b'X';
const UNREGISTER: u8 = b'x';
const HEARD: u8 = b'H';
const MONITOR_ON: u8 = b'm';
const SEND_UI: u8 = b'M';
const SEND_UI_VIA: u8 = b'V';
const CONNECT: u8 = b'C';
const CONNECT_VIA: u8 = b'v';
const CONNECT_PID: u8 = b'c';
const DATA: u8 = b'D';
const DISCONNECT: u8 = b'd';
const WAITING_PORT: u8 = b'y';
const WAITING_LINK: u8 = b'Y';

/// The version told: that of the AGW Packet Engine whose interface this is.
const AGWPE_VERSION: (u16, u16) = (2005, 127);

/// A call takes this many bytes in the header and in a list of digipeaters.
const CALL_LEN: usize = 10;
/// So many stations heard are told, empty ones for those that are not there.
pub const HEARD_COUNT: usize = 20;

/// What a program with a connection to the server has asked for so far.
#[derive(Debug, Clone, Default)]
pub struct Session {
    decoder: Decoder,
    raw: bool,
    monitor: bool,
}

/// A connection as a program names it: the radio port (0 for the first) and the calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkName {
    pub port: u8,
    /// The program's call.
    pub my: Callsign,
    pub peer: Callsign,
}

/// What a program wants, in the order it has asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Goes back to the program.
    Answer(Vec<u8>),
    /// A frame to send.
    Frame {
        port: u8,
        frame: Vec<u8>,
    },
    /// Takes the connects to `call`; answer with [`registered`].
    Register {
        port: u8,
        call: Option<Callsign>,
        name: String,
    },
    Unregister {
        call: Callsign,
    },
    /// Answer with [`connected`] or [`disconnected`].
    Connect {
        link: LinkName,
        via: Vec<Digi>,
        pid: u8,
    },
    /// `pid` 0: that of the connection.
    Data {
        link: LinkName,
        pid: u8,
        data: Vec<u8>,
    },
    Disconnect {
        link: LinkName,
    },
    /// The frames waiting for a connection; answer with [`waiting`]. (Which of the calls is the
    /// program's depends on who has begun the connection.)
    Waiting {
        link: LinkName,
    },
    /// The frames waiting on a radio port; answer with [`waiting_on`].
    WaitingOn {
        port: u8,
    },
    /// Answer with [`port_state`].
    PortState {
        port: u8,
    },
    /// Answer with [`heard`].
    Heard {
        port: u8,
    },
}

/// How a connection has ended, or not come about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Disconnected, or refused.
    Normal,
    /// The other station does not answer.
    NoAnswer,
}

/// A local time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub year: u16,
    /// 1..12
    pub month: u16,
    /// 0..6 from Sunday
    pub weekday: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// A station heard, when for the first time and when for the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    pub call: String,
    pub first: Stamp,
    pub last: Stamp,
}

/// A message with a PID and calls in its header.
fn message(port: u8, kind: u8, pid: u8, from: &str, to: &str, data: &[u8]) -> Vec<u8> {
    let mut out = super::encode(port, kind, data);
    out[6] = pid;
    for (at, call) in [(8, from), (18, to)] {
        for (o, b) in out[at..at + CALL_LEN - 1].iter_mut().zip(call.bytes()) {
            *o = b;
        }
    }
    debug_assert_eq!(out.len(), HEADER_LEN + data.len());
    out
}

/// The answer to the question for the radio ports: "2;Port1 with ...;Port2 with ...;".
fn port_list(ports: &[String]) -> Vec<u8> {
    let mut text = format!("{};", ports.len());
    for (i, name) in ports.iter().enumerate() {
        let name = name.replace([';', '\0'], " ");
        text.push_str(&format!("Port{} with {name};", i + 1));
    }
    let mut data: Vec<u8> = text.chars().map(|c| cp1252::encode_char(c).unwrap_or(b'?')).collect();
    data.push(0);
    data
}

/// Tells the program whether it gets the connects to the call `name`.
pub fn registered(port: u8, name: &str, well: bool) -> Vec<u8> {
    message(port, REGISTER, 0, name, "", &[u8::from(well)])
}

/// The connection is up. `incoming`: the other station has called.
pub fn connected(link: &LinkName, incoming: bool) -> Vec<u8> {
    let how = if incoming { "To Station" } else { "With" };
    notice(link, CONNECT, &format!("*** CONNECTED {how} {}", link.peer))
}

/// The connection has ended, or did not come about.
pub fn disconnected(link: &LinkName, end: End) -> Vec<u8> {
    let how = match end {
        End::Normal => "From Station",
        End::NoAnswer => "RETRYOUT With",
    };
    notice(link, DISCONNECT, &format!("*** DISCONNECTED {how} {}", link.peer))
}

fn notice(link: &LinkName, kind: u8, text: &str) -> Vec<u8> {
    from_peer(link, kind, 0, format!("{text}\r\0").as_bytes())
}

/// Data the other station has sent.
pub fn data(link: &LinkName, pid: u8, data: &[u8]) -> Vec<u8> {
    from_peer(link, DATA, pid, data)
}

fn from_peer(link: &LinkName, kind: u8, pid: u8, data: &[u8]) -> Vec<u8> {
    message(link.port, kind, pid, &link.peer.to_string(), &link.my.to_string(), data)
}

/// The frames waiting for a connection, which is named as the program has asked.
pub fn waiting(link: &LinkName, frames: u32) -> Vec<u8> {
    let (from, to) = (link.my.to_string(), link.peer.to_string());
    message(link.port, WAITING_LINK, 0, &from, &to, &frames.to_le_bytes())
}

/// The frames waiting on a radio port.
pub fn waiting_on(port: u8, frames: u32) -> Vec<u8> {
    message(port, WAITING_PORT, 0, "", "", &frames.to_le_bytes())
}

/// The state of a radio port with its connections: the speed (1200), the load (not told) and
/// the usual parameters, since the devices have their own; no bytes counted.
pub fn port_state(port: u8, links: u8) -> Vec<u8> {
    message(port, PORT_STATE, 0, "", "", &[0, 0xFF, 25, 4, 63, 10, 7, links, 0, 0, 0, 0])
}

/// The stations heard on a radio port, the last one first: always [`HEARD_COUNT`] messages.
pub fn heard(port: u8, stations: &[Heard]) -> Vec<u8> {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let text = |s: &Stamp| {
        let day = DAYS.get(usize::from(s.weekday)).unwrap_or(&"");
        let month = MONTHS.get(usize::from(s.month).wrapping_sub(1)).unwrap_or(&"");
        let (h, m, sec) = (s.hour, s.minute, s.second);
        format!("{day},{:02}{month}{} {h:02}:{m:02}:{sec:02}", s.day, s.year)
    };
    let mut out = Vec::new();
    for i in 0..HEARD_COUNT {
        let (line, first, last) = match stations.get(i) {
            Some(s) => {
                let line = format!("{} {} {} \0", s.call, text(&s.first), text(&s.last));
                (line, s.first, s.last)
            }
            None => (" 00:00:00 00:00:00 \0".into(), Stamp::default(), Stamp::default()),
        };
        let mut data = line.into_bytes();
        for s in [first, last] {
            // (as Windows has a time, with the milliseconds at the end)
            for n in [s.year, s.month, s.weekday, s.day, s.hour, s.minute, s.second, 0] {
                data.extend(n.to_le_bytes());
            }
        }
        out.extend(message(port, HEARD, 0, "", "", &data));
    }
    out
}

/// The digipeaters in front of the data (their number, then the calls), and the rest.
fn digipeaters(data: &[u8]) -> Option<(Vec<Digi>, &[u8])> {
    let (&count, rest) = data.split_first()?;
    let (calls, rest) = rest.split_at_checked(usize::from(count) * CALL_LEN)?;
    let digi = |call: &[u8]| {
        Some(Digi { call: Callsign::parse(&super::call_text(call))?, repeated: false })
    };
    let via: Option<Vec<Digi>> = calls.chunks(CALL_LEN).map(digi).collect();
    via.filter(|v| v.len() <= ax25::MAX_DIGIS).map(|v| (v, rest))
}

/// The UI frame a program has Paxon build.
fn ui_frame(m: &Message) -> Option<Vec<u8>> {
    let (via, info) =
        if m.kind == SEND_UI_VIA { digipeaters(&m.data)? } else { (Vec::new(), &m.data[..]) };
    let frame = Frame {
        src: Callsign::parse(&m.from)?,
        dest: Callsign::parse(&m.to)?,
        via,
        control: Control::U(Unnumbered::Ui),
        v2: true,
        cmd: true,
        // (0 stands for text)
        pid: if m.pid == 0 { ax25::PID_TEXT } else { m.pid },
        info: info.to_vec(),
        ..Frame::default()
    };
    Some(frame.encode())
}

impl Session {
    /// The program gets the frames as they are.
    pub fn wants_raw(&self) -> bool {
        self.raw
    }

    /// The program gets the frames as lines of a monitor.
    pub fn wants_monitor(&self) -> bool {
        self.monitor
    }

    /// Takes the bytes of the program; `ports`: the names of the radio ports, the first one
    /// has the number 0. After an error nothing can be read any more.
    pub fn input(&mut self, data: &[u8], ports: &[String]) -> Result<Vec<Request>, OutOfStep> {
        let mut messages = Vec::new();
        self.decoder.input(data, |m| messages.push(m))?;
        Ok(messages.into_iter().filter_map(|m| self.message(m, ports)).collect())
    }

    fn message(&mut self, m: Message, ports: &[String]) -> Option<Request> {
        let port = m.port;
        let answer =
            |data: &[u8]| Some(Request::Answer(message(port, m.kind, 0, &m.from, &m.to, data)));
        let link = || {
            let (my, peer) = (Callsign::parse(&m.from)?, Callsign::parse(&m.to)?);
            Some(LinkName { port, my, peer })
        };
        match m.kind {
            VERSION => {
                let mut data = [0; 8];
                data[..2].copy_from_slice(&AGWPE_VERSION.0.to_le_bytes());
                data[4..6].copy_from_slice(&AGWPE_VERSION.1.to_le_bytes());
                answer(&data)
            }
            PORTS => answer(&port_list(ports)),
            PORT_STATE => Some(Request::PortState { port }),
            HEARD => Some(Request::Heard { port }),
            // (both are switches)
            RAW_ON => {
                self.raw = !self.raw;
                None
            }
            MONITOR_ON => {
                self.monitor = !self.monitor;
                None
            }
            REGISTER => {
                Some(Request::Register { port, call: Callsign::parse(&m.from), name: m.from })
            }
            UNREGISTER => Some(Request::Unregister { call: Callsign::parse(&m.from)? }),
            WAITING_PORT => Some(Request::WaitingOn { port }),
            WAITING_LINK => Some(Request::Waiting { link: link()? }),
            RAW_FRAME => {
                // in front of the frame the byte with the port, as KISS has it
                let f = m.data.get(1..).filter(|f| f.len() <= MAX_FRAME)?;
                Some(Request::Frame { port, frame: f.to_vec() })
            }
            SEND_UI | SEND_UI_VIA => {
                let frame = ui_frame(&m).filter(|f| f.len() <= MAX_FRAME)?;
                Some(Request::Frame { port, frame })
            }
            CONNECT | CONNECT_VIA | CONNECT_PID => {
                let via = match m.kind {
                    CONNECT_VIA => digipeaters(&m.data).map(|(via, _)| via),
                    _ => Some(Vec::new()),
                };
                if let (Some(link), Some(via)) = (link(), via) {
                    let pid = if m.kind == CONNECT_PID { m.pid } else { 0 };
                    return Some(Request::Connect { link, via, pid });
                }
                // no calls to connect with: told as a station that does not answer
                let text = format!("*** DISCONNECTED RETRYOUT With {}\r\0", m.to);
                let no = message(port, DISCONNECT, 0, &m.to, &m.from, text.as_bytes());
                Some(Request::Answer(no))
            }
            DATA => Some(Request::Data { link: link()?, pid: m.pid, data: m.data }),
            DISCONNECT => Some(Request::Disconnect { link: link()? }),
            // whoever reaches the port may use it
            LOGIN => None,
            _ => None,
        }
    }

    /// The messages of a frame that has been received or (`sent`) goes out, as far as the
    /// program wants any: raw, the sent ones only `with_sent`, and as a line of the monitor.
    /// `time`: hour, minute and second.
    pub fn frame(
        &self,
        port: u8,
        frame: &Frame,
        sent: bool,
        with_sent: bool,
        time: (u8, u8, u8),
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let (from, to) = (frame.src.to_string(), frame.dest.to_string());
        if self.raw && (!sent || with_sent) {
            let mut data = vec![(u32::from(port) << 4) as u8];
            data.extend(frame.encode());
            out.extend(message(port, RAW_FRAME, frame.pid, &from, &to, &data));
        }
        if self.monitor {
            let kind = match frame.kind() {
                _ if sent => b'T',
                FrameKind::I => b'I',
                FrameKind::UI => b'U',
                _ => b'S',
            };
            let data = monitor_line(port, frame, time);
            out.extend(message(port, kind, frame.pid, &from, &to, &data));
        }
        out
    }
}

/// A frame as AGWPE's monitor shows it: " 1:Fm DL1ABC To APRS Via WIDE1-1 <UI pid=F0 Len=5
/// >[12:34:56]", CR and the content.
fn monitor_line(port: u8, f: &Frame, (h, m, s): (u8, u8, u8)) -> Vec<u8> {
    let mut line = format!(" {}:Fm {} To {} ", u32::from(port) + 1, f.src, f.dest);
    if !f.via.is_empty() {
        let last = f.via.iter().rposition(|d| d.repeated);
        let calls = f.via.iter().enumerate();
        let calls: Vec<String> = calls
            .map(|(i, d)| format!("{}{}", d.call, if last == Some(i) { "*" } else { "" }))
            .collect();
        line.push_str(&format!("Via {} ", calls.join(",")));
    }
    let pf = match (f.pf, f.cmd) {
        (false, _) => "",
        (true, true) => " P",
        (true, false) => " F",
    };
    let len = f.info.len();
    let with_info = match f.control {
        Control::I { ns, nr } => {
            line.push_str(&format!("<I R{nr} S{ns} pid={:02X} Len={len}{pf} >", f.pid));
            true
        }
        Control::S { nr, .. } => {
            line.push_str(&format!("<{:?} R{nr}{pf} >", f.kind()));
            false
        }
        _ if f.kind() == FrameKind::UI => {
            line.push_str(&format!("<UI pid={:02X} Len={len}{pf} >", f.pid));
            true
        }
        _ => {
            line.push_str(&format!("<{:?}{pf} >", f.kind()));
            false
        }
    };
    line.push_str(&format!("[{h:02}:{m:02}:{s:02}]\r"));
    let mut data = line.into_bytes();
    if with_info {
        data.extend_from_slice(&f.info);
        data.push(b'\r');
    }
    data.push(0);
    data
}

#[cfg(test)]
mod tests {
    use super::super::{RadioPorts, encode, encode_frame};
    use super::*;

    fn ports() -> Vec<String> {
        vec!["KISS COM3".into(), "AXUDP; DB0ABC".into()]
    }

    fn call(s: &str) -> Callsign {
        Callsign::parse(s).unwrap()
    }

    fn position() -> Frame {
        Frame {
            src: call("DL1ABC-9"),
            dest: call("APRS"),
            via: vec![
                Digi { call: call("DB0ABC"), repeated: true },
                Digi { call: call("WIDE2-1"), repeated: false },
            ],
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            pid: 0xF0,
            info: b"!5045.00N/00838.00E>".to_vec(),
            ..Frame::default()
        }
    }

    fn read(data: &[u8]) -> Vec<Message> {
        let mut v = Vec::new();
        Decoder::default().input(data, |m| v.push(m)).unwrap();
        v
    }

    fn input(s: &mut Session, wire: &[u8]) -> Vec<Request> {
        s.input(wire, &ports()).unwrap()
    }

    fn link(port: u8, my: &str, peer: &str) -> LinkName {
        LinkName { port, my: call(my), peer: call(peer) }
    }

    /// The answers a program waits for at its start, which Paxon's own client reads as well.
    #[test]
    fn a_program_learns_the_ports() {
        let mut s = Session::default();
        let mut wire = encode(0, VERSION, &[]);
        wire.extend(encode(0, PORTS, &[]));
        wire.extend(message(0, REGISTER, 0, "DL1ABC-9", "", &[]));
        wire.extend(message(0, REGISTER, 0, "?", "", &[]));
        wire.extend(encode(1, PORT_STATE, &[]));
        wire.extend(encode(1, WAITING_PORT, &[]));
        wire.extend(message(0, UNREGISTER, 0, "DL1ABC-9", "", &[]));
        let r = input(&mut s, &wire);
        let [Request::Answer(version), Request::Answer(list), r @ ..] = &r[..] else {
            panic!("{r:?}")
        };
        let register =
            |call, name: &str| Request::Register { port: 0, call, name: name.to_string() };
        assert_eq!(
            r,
            [
                register(Some(call("DL1ABC-9")), "DL1ABC-9"),
                register(None, "?"),
                Request::PortState { port: 1 },
                Request::WaitingOn { port: 1 },
                Request::Unregister { call: call("DL1ABC-9") },
            ]
        );
        let mut answers = [&version[..], list].concat();
        answers.extend(registered(0, "DL1ABC-9", true));
        answers.extend(registered(0, "?", false));
        answers.extend(port_state(1, 3));
        answers.extend(waiting_on(1, 258));
        let a = read(&answers);
        assert_eq!(a.iter().map(|m| m.kind).collect::<Vec<_>>(), *b"RGXXgy");
        assert_eq!(a[0].data, [0xD5, 7, 0, 0, 127, 0, 0, 0]);
        let list = RadioPorts::parse(&a[1].data);
        assert_eq!(list.name(1), Some("Port1 with KISS COM3"));
        assert_eq!(list.name(2), Some("Port2 with AXUDP  DB0ABC"));
        assert!(list.lacks(3));
        assert_eq!((&a[2].data[..], a[2].from.as_str()), (&[1][..], "DL1ABC-9"));
        assert_eq!(a[3].data, [0]);
        assert_eq!((a[4].port, a[4].data.len(), a[4].data[7]), (1, 12, 3));
        assert_eq!(a[5].data, [2, 1, 0, 0]);
    }

    #[test]
    fn frames_of_a_program() {
        let mut s = Session::default();
        let f = position();
        let mut wire = encode_frame(1, &f.encode());
        let mut data = vec![2];
        for c in ["DB0ABC", "WIDE2-1"] {
            let mut field = c.as_bytes().to_vec();
            field.resize(CALL_LEN, 0);
            data.extend(field);
        }
        data.extend(&f.info);
        wire.extend(message(0, SEND_UI_VIA, 0xF0, "dl1abc-9", "APRS", &data));
        wire.extend(message(0, SEND_UI, 0, "DL1ABC-9", "APRS", b"x"));
        // no frames: a bad call, digipeaters cut off, too long
        wire.extend(message(0, SEND_UI, 0, "", "APRS", b"x"));
        wire.extend(message(0, SEND_UI_VIA, 0, "DL1ABC-9", "APRS", &[3, b'A']));
        wire.extend(message(0, SEND_UI, 0, "DL1ABC-9", "APRS", &[b'x'; MAX_FRAME]));
        let frames: Vec<(u8, Vec<u8>)> = input(&mut s, &wire)
            .into_iter()
            .map(|r| match r {
                Request::Frame { port, frame } => (port, frame),
                r => panic!("{r:?}"),
            })
            .collect();
        let [raw, via, ui] = &frames[..] else { panic!("{frames:?}") };
        assert_eq!(*raw, (1, f.encode()));
        let mut plain = f.clone();
        plain.via[0].repeated = false;
        assert_eq!(*via, (0, plain.encode()));
        let ui = Frame::decode(&ui.1).unwrap();
        assert_eq!((ui.via.len(), ui.pid, &ui.info[..]), (0, 0xF0, &b"x"[..]));
    }

    /// Raw frames and the monitor are switched on, and off again.
    #[test]
    fn received_and_sent_frames() {
        let mut s = Session::default();
        let f = position();
        let time = (9, 5, 7);
        assert!(s.frame(0, &f, false, true, time).is_empty(), "nothing asked for");
        s.input(&encode(0, RAW_ON, &[]), &ports()).unwrap();
        let m = &read(&s.frame(1, &f, false, false, time))[0];
        assert_eq!((m.port, m.kind, m.from.as_str(), m.to.as_str()), (1, b'K', "DL1ABC-9", "APRS"));
        assert_eq!(m.data[0], 0x10);
        assert_eq!(m.data[1..], f.encode());
        assert!(s.frame(1, &f, true, false, time).is_empty());
        assert!(!s.frame(1, &f, true, true, time).is_empty());
        s.input(&encode(0, RAW_ON, &[]), &ports()).unwrap();
        s.input(&encode(0, MONITOR_ON, &[]), &ports()).unwrap();
        let m = read(&s.frame(1, &f, false, false, time));
        assert_eq!((m.len(), m[0].kind, m[0].pid), (1, b'U', 0xF0));
        assert_eq!(
            String::from_utf8_lossy(&m[0].data),
            " 2:Fm DL1ABC-9 To APRS Via DB0ABC*,WIDE2-1 <UI pid=F0 Len=20 >[09:05:07]\r\
             !5045.00N/00838.00E>\r\0"
        );
        // what goes out has a kind of its own
        assert_eq!(read(&s.frame(1, &f, true, false, time))[0].kind, b'T');
        let sabm = Frame { control: Control::U(Unnumbered::Sabm), pf: true, ..f };
        let m = &read(&s.frame(0, &sabm, false, false, time))[0];
        assert_eq!(m.kind, b'S');
        assert!(String::from_utf8_lossy(&m.data).contains("<SABM P >"));
    }

    /// What a program asks for around a connection, and what it is told.
    #[test]
    fn connections() {
        let mut s = Session::default();
        let mut wire = message(1, CONNECT, 0xF0, "DL1ABC", "DB0ABC", &[]);
        let mut digi = b"\x01DB0XYZ-2".to_vec();
        digi.resize(1 + CALL_LEN, 0);
        wire.extend(message(0, CONNECT_VIA, 0, "DL1ABC", "DB0ABC", &digi));
        wire.extend(message(0, CONNECT_PID, 0xCF, "DL1ABC", "DB0ABC", &[]));
        wire.extend(message(1, DATA, 0xF0, "DL1ABC", "DB0ABC", b"hello\r"));
        wire.extend(message(1, WAITING_LINK, 0, "DL1ABC", "DB0ABC", &[]));
        wire.extend(message(1, DISCONNECT, 0, "DL1ABC", "DB0ABC", &[]));
        wire.extend(encode(1, HEARD, &[]));
        let l = |port| link(port, "DL1ABC", "DB0ABC");
        let digi = Digi { call: call("DB0XYZ-2"), repeated: false };
        assert_eq!(
            input(&mut s, &wire),
            [
                Request::Connect { link: l(1), via: vec![], pid: 0 },
                Request::Connect { link: l(0), via: vec![digi], pid: 0 },
                Request::Connect { link: l(0), via: vec![], pid: 0xCF },
                Request::Data { link: l(1), pid: 0xF0, data: b"hello\r".to_vec() },
                Request::Waiting { link: l(1) },
                Request::Disconnect { link: l(1) },
                Request::Heard { port: 1 },
            ]
        );
        let told = |m: Vec<u8>| {
            let m = read(&m).remove(0);
            let text = String::from_utf8(m.data).unwrap();
            assert_eq!((m.port, m.from.as_str(), m.to.as_str()), (1, "DB0ABC", "DL1ABC"));
            (m.kind, text)
        };
        let text = |kind, s: &str| (kind, format!("*** {s} DB0ABC\r\0"));
        assert_eq!(told(connected(&l(1), false)), text(b'C', "CONNECTED With"));
        assert_eq!(told(connected(&l(1), true)), text(b'C', "CONNECTED To Station"));
        let end = |end| told(disconnected(&l(1), end));
        assert_eq!(end(End::Normal), text(b'd', "DISCONNECTED From Station"));
        assert_eq!(end(End::NoAnswer), text(b'd', "DISCONNECTED RETRYOUT With"));
        assert_eq!(told(data(&l(1), 0xF0, b"hi")), (b'D', "hi".into()));
        let m = read(&waiting(&l(1), 7)).remove(0);
        assert_eq!((m.kind, m.from.as_str(), &m.data[..]), (b'Y', "DL1ABC", &[7, 0, 0, 0][..]));
        // calls that are none: no connection, and the program is told
        let r = input(&mut s, &message(0, CONNECT, 0, "DL1ABC", "", &[]));
        let [Request::Answer(no)] = &r[..] else { panic!("{r:?}") };
        assert_eq!(read(no)[0].kind, b'd');
    }

    #[test]
    fn stations_heard() {
        let first =
            Stamp { year: 2000, month: 2, weekday: 2, day: 22, hour: 11, minute: 14, second: 30 };
        let last = Stamp { hour: 12, ..first };
        let all = read(&heard(1, &[Heard { call: "DL1ABC-4".into(), first, last }]));
        assert_eq!((all.len(), all[0].port), (HEARD_COUNT, 1));
        let text = b"DL1ABC-4 Tue,22Feb2000 11:14:30 Tue,22Feb2000 12:14:30 \0";
        let (line, times) = all[0].data.split_at(text.len());
        assert_eq!((line, times.len()), (&text[..], 32));
        assert_eq!(times[..8], [0xD0, 7, 2, 0, 2, 0, 22, 0]);
        assert!(all[1].data.starts_with(b" 00:00:00"));
    }

    #[test]
    fn bytes_out_of_step() {
        let mut s = Session::default();
        let mut bad = encode(0, RAW_FRAME, &[]);
        bad[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(s.input(&bad, &ports()), Err(OutOfStep));
    }
}
