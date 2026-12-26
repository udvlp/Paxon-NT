//! The server's side of the AGWPE interface, over which other programs use Paxon's radio
//! channels, sans-I/O: the bytes of a program in, answers and the frames it sends out
//! ([`Session`]). Written from the published description, as the client's side ([`super`]).
//!
//! Offered is what goes without a connection: the version, the radio ports, raw frames in both
//! directions, UI frames to send and the monitor. The connections of the interface are not: a
//! program that calls a station is told at once that it did not answer, so that it does not
//! wait. (Over raw frames, or KISS, a program connects with a layer 2 of its own.)

use ax25::{Callsign, Control, Digi, Frame, FrameKind, Unnumbered};

use super::{Decoder, HEADER_LEN, LOGIN, Message, OutOfStep, PORTS, RAW_FRAME, RAW_ON};
use crate::kiss::MAX_FRAME;

const VERSION: u8 = b'R';
const PORT_STATE: u8 = b'g';
const REGISTER: u8 = b'X';
const MONITOR_ON: u8 = b'm';
const SEND_UI: u8 = b'M';
const SEND_UI_VIA: u8 = b'V';
const CONNECT: [u8; 3] = *b"Cvc";
const DISCONNECT: u8 = b'd';
const WAITING_PORT: u8 = b'y';
const WAITING_LINK: u8 = b'Y';

/// The version told: that of the AGW Packet Engine whose interface this is.
const AGWPE_VERSION: (u16, u16) = (2005, 127);

/// A call takes this many bytes in the header and in a list of digipeaters.
const CALL_LEN: usize = 10;

/// What a program with a connection to the server has asked for so far.
#[derive(Debug, Clone, Default)]
pub struct Session {
    decoder: Decoder,
    raw: bool,
    monitor: bool,
}

/// What came of the bytes of a program.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// Goes back to the program.
    pub answer: Vec<u8>,
    /// Frames to send, each with its radio port (0 for the first).
    pub frames: Vec<(u8, Vec<u8>)>,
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

/// The UI frame a program has Paxon build.
fn ui_frame(m: &Message) -> Option<Vec<u8>> {
    let mut info = &m.data[..];
    let mut via = Vec::new();
    if m.kind == SEND_UI_VIA {
        let (&count, rest) = info.split_first()?;
        let (calls, rest) = rest.split_at_checked(usize::from(count) * CALL_LEN)?;
        for call in calls.chunks(CALL_LEN) {
            via.push(Digi { call: Callsign::parse(&super::call_text(call))?, repeated: false });
        }
        info = rest;
    }
    if via.len() > ax25::MAX_DIGIS {
        return None;
    }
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
    pub fn input(&mut self, data: &[u8], ports: &[String]) -> Result<Taken, OutOfStep> {
        let mut messages = Vec::new();
        self.decoder.input(data, |m| messages.push(m))?;
        let mut taken = Taken::default();
        for m in messages {
            self.message(m, ports, &mut taken);
        }
        Ok(taken)
    }

    fn message(&mut self, m: Message, ports: &[String], taken: &mut Taken) {
        let mut answer =
            |data: &[u8]| taken.answer.extend(message(m.port, m.kind, 0, &m.from, &m.to, data));
        match m.kind {
            VERSION => {
                let mut data = [0; 8];
                data[..2].copy_from_slice(&AGWPE_VERSION.0.to_le_bytes());
                data[4..6].copy_from_slice(&AGWPE_VERSION.1.to_le_bytes());
                answer(&data);
            }
            PORTS => answer(&port_list(ports)),
            // the speed (1200), the load (not told), the usual parameters, no connections and
            // no bytes counted: the devices have their own
            PORT_STATE => answer(&[0, 0xFF, 25, 4, 63, 10, 7, 0, 0, 0, 0, 0]),
            // (both are switches)
            RAW_ON => self.raw = !self.raw,
            MONITOR_ON => self.monitor = !self.monitor,
            // many programs register their call and send nothing until that was a success
            REGISTER => answer(&[u8::from(Callsign::parse(&m.from).is_some())]),
            WAITING_PORT | WAITING_LINK => answer(&[0; 4]),
            RAW_FRAME => {
                // in front of the frame the byte with the port, as KISS has it
                if let Some(f) = m.data.get(1..).filter(|f| f.len() <= MAX_FRAME) {
                    taken.frames.push((m.port, f.to_vec()));
                }
            }
            SEND_UI | SEND_UI_VIA => {
                let frame = ui_frame(&m).filter(|f| f.len() <= MAX_FRAME);
                taken.frames.extend(frame.map(|f| (m.port, f)));
            }
            kind if CONNECT.contains(&kind) => {
                let text = format!("*** DISCONNECTED RETRYOUT With {}\r\0", m.to);
                let no = message(m.port, DISCONNECT, 0, &m.to, &m.from, text.as_bytes());
                taken.answer.extend(no);
            }
            // whoever reaches the port may use it
            LOGIN => {}
            _ => {}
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
        let t = s.input(&wire, &ports()).unwrap();
        assert!(t.frames.is_empty());
        let a = read(&t.answer);
        assert_eq!(a.iter().map(|m| m.kind).collect::<Vec<_>>(), *b"RGXXgy");
        assert_eq!(a[0].data, [0xD5, 7, 0, 0, 127, 0, 0, 0]);
        let list = RadioPorts::parse(&a[1].data);
        assert_eq!(list.name(1), Some("Port1 with KISS COM3"));
        assert_eq!(list.name(2), Some("Port2 with AXUDP  DB0ABC"));
        assert!(list.lacks(3));
        assert_eq!((&a[2].data[..], a[2].from.as_str()), (&[1][..], "DL1ABC-9"));
        assert_eq!(a[3].data, [0]);
        assert_eq!((a[4].port, a[4].data.len(), a[5].data.len()), (1, 12, 4));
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
        let t = s.input(&wire, &ports()).unwrap();
        assert!(t.answer.is_empty());
        let [raw, via, ui] = &t.frames[..] else { panic!("{:?}", t.frames) };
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

    /// A connect is refused at once.
    #[test]
    fn there_are_no_connections() {
        let mut s = Session::default();
        let c = message(0, CONNECT[0], 0, "DL1ABC", "DB0ABC", &[]);
        let t = s.input(&c, &ports()).unwrap();
        let m = &read(&t.answer)[0];
        assert_eq!((m.kind, m.from.as_str(), m.to.as_str()), (b'd', "DB0ABC", "DL1ABC"));
        assert!(t.frames.is_empty());
        let mut bad = encode(0, RAW_FRAME, &[]);
        bad[28..32].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(s.input(&bad, &ports()), Err(OutOfStep));
    }
}
