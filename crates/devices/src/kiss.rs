//! KISS: frames between FEND bytes, FEND and FESC in the data escaped. The first byte of a frame
//! names the port of the TNC (high nibble) and the command (low nibble): 0 data, 1..5
//! parameters, 6 SetHardware, 0xFF leaves KISS mode.

use std::time::Instant;

use crate::tnc::{Output, Protocol, TncParams};
use crate::{Detail, DeviceStatus, KissChecksum};

pub mod checksum;

pub const FEND: u8 = 0xC0;
pub const FESC: u8 = 0xDB;
pub const TFEND: u8 = 0xDC;
pub const TFESC: u8 = 0xDD;

/// Commands (low nibble of the type byte).
pub const CMD_DATA: u8 = 0;
pub const CMD_TXDELAY: u8 = 1;
pub const CMD_PERSISTENCE: u8 = 2;
pub const CMD_SLOTTIME: u8 = 3;
pub const CMD_TXTAIL: u8 = 4;
pub const CMD_FULLDUPLEX: u8 = 5;
pub const CMD_SETHARDWARE: u8 = 6;
/// Leaves KISS mode (the whole type byte, for every port). Paxon does not send it.
pub const CMD_RETURN: u8 = 0xFF;

/// A received frame longer than this is discarded (AX.25 with 256 bytes of data and eight
/// digipeaters is 330 bytes).
pub const MAX_FRAME: usize = 400;

/// SetHardware query for the name and version of the TNC. Direwolf (1.7 and later) answers
/// with a SetHardware frame "DIREWOLF 1.7"; other TNCs ignore it.
pub const TNC_QUERY: &[u8] = b"TNC:";

/// One KISS frame for `port` (0..15). The type byte is escaped as well: port 12 gives FEND.
pub fn encode(port: u8, command: u8, data: &[u8]) -> Vec<u8> {
    debug_assert!(port < 16 && command < 16, "KISS port {port}, command {command}");
    escape(((port as u32) << 4 | command as u32) as u8, data)
}

/// One data frame for `port` with `checksum` (a port above its [`KissChecksum::max_port`] has
/// none).
pub fn encode_data(port: u8, checksum: KissChecksum, frame: &[u8]) -> Vec<u8> {
    let checksum = checksum.for_port(port.into());
    if checksum.is_none() {
        return encode(port, CMD_DATA, frame);
    }
    let mut data = Vec::with_capacity(frame.len() + 3);
    data.push(port << 4 | checksum::mark(checksum));
    data.extend_from_slice(frame);
    checksum::append(checksum, &mut data);
    escape(data[0], &data[1..])
}

/// The type byte `kind` and `data`, escaped, between two FEND.
fn escape(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 * data.len() + 4);
    out.push(FEND);
    for &b in std::iter::once(&kind).chain(data) {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            _ => out.push(b),
        }
    }
    out.push(FEND);
    out
}

/// The parameters Paxon sends to the TNC after opening the port (when `send_params` is set):
/// TXDELAY, persistence, slot time, TXTAIL, full duplex.
pub fn init_sequence(p: &TncParams) -> Vec<u8> {
    let port = p.kiss_port;
    let mut out = encode(port, CMD_TXDELAY, &[p.tx_delay]);
    out.extend(encode(port, CMD_PERSISTENCE, &[p.persistence]));
    out.extend(encode(port, CMD_SLOTTIME, &[p.slot_time]));
    out.extend(encode(port, CMD_TXTAIL, &[p.tx_tail]));
    out.extend(encode(port, CMD_FULLDUPLEX, &[p.full_duplex as u8]));
    out
}

/// Takes the bytes from the TNC apart: data frames of one port.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    port: u8,
    checksum: KissChecksum,
    /// Frames of our port whose checksum did not fit.
    damaged: u64,
    frame: Vec<u8>,
    escape: bool,
    overflow: bool,
}

impl Decoder {
    pub fn new(port: u8) -> Self {
        Decoder { port, ..Default::default() }
    }

    /// For a TNC that sends its data frames with `checksum`: it is checked and taken off, a
    /// frame it does not fit is dropped. A frame without its mark still passes (a SMACK TNC
    /// starts with plain KISS).
    pub fn with_checksum(port: u8, checksum: KissChecksum) -> Self {
        Decoder { checksum: checksum.for_port(port.into()), ..Decoder::new(port) }
    }

    /// Frames of our port dropped for a wrong checksum.
    pub fn damaged(&self) -> u64 {
        self.damaged
    }

    /// The frame that has come, if it is one of our port: its command and what follows the
    /// type byte.
    fn whole(&mut self) -> Option<(u8, &[u8])> {
        if self.overflow || self.frame.len() < 2 {
            return None;
        }
        let kind = self.frame[0];
        let mark = checksum::mark(self.checksum);
        // only data frames carry a checksum
        if mark != 0 && kind == self.port << 4 | mark {
            if !checksum::fits(self.checksum, &self.frame) {
                self.damaged += 1;
                return None;
            }
            return Some((CMD_DATA, &self.frame[1..self.frame.len() - 2]));
        }
        (kind >> 4 == self.port).then(|| (kind & 0x0F, &self.frame[1..]))
    }

    /// Feeds bytes; the data frames of our port (without the type byte) go to `frames`.
    /// Parameters and the like are not for the host.
    pub fn input(&mut self, data: &[u8], mut frames: impl FnMut(Vec<u8>)) {
        self.input_all(data, |command, f| {
            if command == CMD_DATA {
                frames(f);
            }
        });
    }

    /// Feeds bytes; every frame of our port goes to `frames` with its command (the low nibble
    /// of the type byte) and without the type byte.
    pub fn input_all(&mut self, data: &[u8], mut frames: impl FnMut(u8, Vec<u8>)) {
        for &b in data {
            if b == FEND {
                if let Some((command, f)) = self.whole() {
                    frames(command, f.to_vec());
                }
                self.frame.clear();
                self.escape = false;
                self.overflow = false;
            } else if b == FESC {
                self.escape = true;
            } else {
                let mut c = b;
                if self.escape {
                    c = match b {
                        TFEND => FEND,
                        TFESC => FESC,
                        _ => b,
                    };
                    self.escape = false;
                }
                if self.frame.len() <= MAX_FRAME {
                    self.frame.push(c);
                } else {
                    self.overflow = true;
                }
            }
        }
    }
}

/// The name and version of the TNC in an answer to [`TNC_QUERY`] ("DIREWOLF 1.7", also with
/// "TNC:" in front); None for an empty answer.
pub fn tnc_answer(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let text = text.strip_prefix("TNC:").unwrap_or(&text).trim();
    let name: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
    (!name.is_empty()).then_some(name)
}

/// KISS for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Kiss {
    params: TncParams,
    decoder: Decoder,
    /// Over TCP to Direwolf: asks for its version and shows it in the status.
    direwolf: bool,
}

impl Kiss {
    pub fn new(params: &TncParams) -> Self {
        let decoder = Decoder::with_checksum(params.kiss_port, params.checksum);
        Kiss { params: params.clone(), decoder, direwolf: false }
    }

    /// KISS to Direwolf over TCP; `params.port` is the address "host:port".
    pub fn direwolf(params: &TncParams) -> Self {
        Kiss { direwolf: true, ..Kiss::new(params) }
    }
}

impl Protocol for Kiss {
    fn start(&mut self, _now: Instant, out: &mut Output) {
        self.decoder = Decoder::with_checksum(self.params.kiss_port, self.params.checksum);
        if self.params.send_params {
            out.write.extend(init_sequence(&self.params));
        }
        if self.direwolf {
            out.write.extend(encode(self.params.kiss_port, CMD_SETHARDWARE, TNC_QUERY));
        }
    }

    fn input(&mut self, data: &[u8], _now: Instant, out: &mut Output) {
        let direwolf = self.direwolf;
        let address = &self.params.port;
        let damaged = self.decoder.damaged();
        self.decoder.input_all(data, |command, f| match command {
            CMD_DATA => out.received(f),
            CMD_SETHARDWARE if direwolf => {
                if let Some(name) = tnc_answer(&f) {
                    out.debug(format!("TNC: {name}"));
                    let text = format!("{name}, {address}");
                    out.status = Some((DeviceStatus::Ready, Detail::Text(text)));
                }
            }
            _ => {}
        });
        if damaged == 0 && self.decoder.damaged() > 0 {
            out.debug("KISS: Rahmen mit falscher Prüfsumme vom TNC verworfen");
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], _now: Instant, out: &mut Output) {
        for f in frames {
            out.write.extend(encode_data(self.params.kiss_port, self.params.checksum, f));
        }
    }

    /// Persistence 255 and slot time 0 under DAMA, the parameters as set afterwards; only
    /// when Paxon sends the parameters (otherwise the TNC keeps its own).
    fn set_dama(&mut self, on: bool, out: &mut Output) {
        if self.params.send_params {
            out.write.extend(dama_sequence(&self.params, on));
        }
    }
}

/// The channel access for DAMA (`on`: persistence 255, slot time 0) or as set.
pub fn dama_sequence(p: &TncParams, on: bool) -> Vec<u8> {
    let (persistence, slot_time) = if on { (255, 0) } else { (p.persistence, p.slot_time) };
    let mut out = encode(p.kiss_port, CMD_PERSISTENCE, &[persistence]);
    out.extend(encode(p.kiss_port, CMD_SLOTTIME, &[slot_time]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_all(port: u8, data: &[u8]) -> Vec<Vec<u8>> {
        let mut v = Vec::new();
        Decoder::new(port).input(data, |f| v.push(f));
        v
    }

    #[test]
    fn encode_escapes() {
        assert_eq!(encode(0, 0, &[1, 2]), [0xC0, 0x00, 1, 2, 0xC0]);
        assert_eq!(
            encode(0, 0, &[0xC0, 0xDB, 0xDC]),
            [0xC0, 0x00, 0xDB, 0xDC, 0xDB, 0xDD, 0xDC, 0xC0]
        );
        // port 12, data: the type byte is FEND
        assert_eq!(encode(12, 0, &[7]), [0xC0, 0xDB, 0xDC, 7, 0xC0]);
        // port 13, data: the type byte is FESC
        assert_eq!(encode(13, 11, &[]), [0xC0, 0xDB, 0xDD, 0xC0]);
        assert_eq!(encode(3, CMD_RETURN, &[]), [0xC0, 0xFF, 0xC0]);
    }

    #[test]
    fn init_bytes() {
        // the defaults of Paxon: TXDELAY 25, persistence 63, slot time 10, TXTAIL 3, half duplex
        let p = TncParams::default();
        assert_eq!(
            init_sequence(&p),
            [
                0xC0, 0x01, 25, 0xC0, 0xC0, 0x02, 63, 0xC0, 0xC0, 0x03, 10, 0xC0, 0xC0, 0x04, 3,
                0xC0, 0xC0, 0x05, 0, 0xC0
            ]
        );
        let p =
            TncParams { kiss_port: 2, tx_delay: 0xC0, full_duplex: true, ..TncParams::default() };
        let s = init_sequence(&p);
        assert_eq!(&s[..5], &[0xC0, 0x21, 0xDB, 0xDC, 0xC0]);
        assert_eq!(&s[s.len() - 4..], &[0xC0, 0x25, 1, 0xC0]);
    }

    #[test]
    fn round_trip() {
        let frames: Vec<Vec<u8>> = vec![
            (0..=255).collect(),
            vec![0xC0; 20],
            vec![0xDB, 0xDC, 0xDD, 0xC0],
            b"abcdefghijklmnop".to_vec(),
        ];
        for port in [0u8, 1, 12, 13, 15] {
            let mut wire = Vec::new();
            for f in &frames {
                wire.extend(encode(port, CMD_DATA, f));
            }
            assert_eq!(decode_all(port, &wire), frames, "port {port}");
            // byte by byte
            let mut d = Decoder::new(port);
            let mut got = Vec::new();
            for b in &wire {
                d.input(std::slice::from_ref(b), |f| got.push(f));
            }
            assert_eq!(got, frames);
        }
    }

    #[test]
    fn decoder_filters() {
        let mut wire = vec![0xC0, 0xC0]; // empty frames
        wire.extend(encode(1, CMD_DATA, b"other port"));
        wire.extend(encode(0, CMD_TXDELAY, &[30])); // a parameter echoed back
        wire.extend([0xC0, 0x00, 0xC0]); // only the type byte
        wire.extend(b"noise before FEND");
        wire.extend(encode(0, CMD_DATA, b"mine"));
        assert_eq!(decode_all(0, &wire), vec![b"mine".to_vec()]);
    }

    #[test]
    fn decoder_overflow() {
        // the type byte and MAX_FRAME bytes still pass; one more is too long
        let ok = vec![0x55; MAX_FRAME];
        let long = vec![0x55; MAX_FRAME + 1];
        let mut wire = encode(0, CMD_DATA, &long);
        wire.extend(encode(0, CMD_DATA, &ok));
        assert_eq!(decode_all(0, &wire), vec![ok]);
    }

    #[test]
    fn decoder_passes_commands_of_its_port() {
        let mut wire = encode(0, CMD_SETHARDWARE, b"DIREWOLF 1.7");
        wire.extend(encode(1, CMD_SETHARDWARE, b"other port"));
        wire.extend(encode(0, CMD_DATA, b"data"));
        let mut got = Vec::new();
        Decoder::new(0).input_all(&wire, |c, f| got.push((c, f)));
        assert_eq!(
            got,
            [(CMD_SETHARDWARE, b"DIREWOLF 1.7".to_vec()), (CMD_DATA, b"data".to_vec())]
        );
    }

    /// Direwolf is asked for its version after the parameters; its answer goes into the
    /// status, a KISS TNC that is no Direwolf neither gets the question nor shows an answer.
    #[test]
    fn direwolf_shows_its_version() {
        let now = Instant::now();
        let p = TncParams { port: "localhost:8001".into(), kiss_port: 1, ..TncParams::default() };
        let mut k = Kiss::direwolf(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        let mut expect = init_sequence(&p);
        expect.extend([0xC0, 0x16, b'T', b'N', b'C', b':', 0xC0]);
        assert_eq!(out.write, expect);
        k.input(&encode(1, CMD_SETHARDWARE, b"DIREWOLF 1.7"), now, &mut out);
        let text = Detail::Text("DIREWOLF 1.7, localhost:8001".into());
        assert_eq!(out.status, Some((DeviceStatus::Ready, text)));

        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        assert_eq!(out.write, init_sequence(&p));
        k.input(&encode(1, CMD_SETHARDWARE, b"DIREWOLF 1.7"), now, &mut out);
        assert_eq!(out.status, None);
    }

    #[test]
    fn dama_sends_at_once() {
        let now = Instant::now();
        let p = TncParams::default();
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        out.write.clear();
        k.set_dama(true, &mut out);
        assert_eq!(out.write, [0xC0, 0x02, 0xFF, 0xC0, 0xC0, 0x03, 0x00, 0xC0]);
        out.write.clear();
        k.set_dama(false, &mut out);
        assert_eq!(out.write, [0xC0, 0x02, 63, 0xC0, 0xC0, 0x03, 10, 0xC0]);
        // the TNC keeps its own parameters: nothing sent
        let p = TncParams { send_params: false, ..TncParams::default() };
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        k.set_dama(true, &mut out);
        assert!(out.write.is_empty());
    }

    /// A UI frame DJ0PN0 > DE0NT0 "Hi" with both checksums, computed with the table of
    /// TheFirmware's SMACK (TFKISS.MAC) and that of Linux's `mkiss`.
    #[test]
    fn data_frames_with_a_checksum() {
        let ui: Vec<u8> = vec![
            0x82, 0xA0, 0xB4, 0x84, 0x62, 0x60, 0xE0, 0x88, 0x8A, 0x40, 0x40, 0x40, 0x40, 0x61,
            0x03, 0xF0, 0x48, 0x69,
        ];
        for (checksum, kind, crc) in
            [(KissChecksum::Smack, 0x80, [0xDF, 0x48]), (KissChecksum::Rmnc, 0x20, [0xB1, 0xD5])]
        {
            let wire = encode_data(0, checksum, &ui);
            assert_eq!(wire, [&[FEND, kind], &ui[..], &crc, &[FEND]].concat());
        }
        // FEND and FESC in the data: the checksum goes over them as they are
        let special = encode_data(0, KissChecksum::Smack, &[0xC0, 0xDB, 0xDC, 0xDD]);
        assert_eq!(special, [0xC0, 0x80, 0xDB, 0xDC, 0xDB, 0xDD, 0xDC, 0xDD, 0xD5, 0x7C, 0xC0]);
    }

    #[test]
    fn a_wrong_checksum_drops_the_frame() {
        let now = Instant::now();
        for (checksum, port) in
            [(KissChecksum::Smack, 0), (KissChecksum::Smack, 7), (KissChecksum::Rmnc, 0)]
        {
            let p = TncParams { kiss_port: port, checksum, ..TncParams::default() };
            let mut k = Kiss::new(&p);
            let mut out = Output::default();
            k.start(now, &mut out);
            // the parameters go without one
            assert_eq!(out.write, init_sequence(&p));
            let f: Vec<u8> = (0..60u8).map(|i| i.wrapping_mul(7)).collect();
            out.write.clear();
            k.send(std::slice::from_ref(&f), now, &mut out);
            let wire = std::mem::take(&mut out.write);
            k.input(&wire, now, &mut out);
            assert_eq!(out.frames, std::slice::from_ref(&f), "{checksum:?}, port {port}");
            // each bit wrong, each byte lost
            let mut out = Output::default();
            for i in 2..wire.len() - 1 {
                for bit in 0..8 {
                    let mut bad = wire.clone();
                    bad[i] ^= 1 << bit;
                    k.input(&bad, now, &mut out);
                }
                let mut bad = wire.clone();
                bad.remove(i);
                k.input(&bad, now, &mut out);
            }
            assert!(out.frames.is_empty(), "{checksum:?}, port {port}");
            assert_eq!(out.debug.len(), 1, "told once");
            // the TNC does not use it (yet), or for another port
            k.input(&encode(port, CMD_DATA, &f), now, &mut out);
            k.input(&encode_data(port ^ 1, checksum, &f), now, &mut out);
            assert_eq!(out.frames, [f], "{checksum:?}, port {port}");
        }
    }

    /// Its mark leaves no room for the high ports: they go without a checksum.
    #[test]
    fn a_checksum_only_on_the_ports_it_leaves() {
        assert_eq!(encode_data(8, KissChecksum::Smack, b"x"), encode(8, CMD_DATA, b"x"));
        assert_eq!(encode_data(1, KissChecksum::Rmnc, b"x"), encode(1, CMD_DATA, b"x"));
        let mut got = Vec::new();
        Decoder::with_checksum(8, KissChecksum::Smack)
            .input(&encode(8, CMD_DATA, b"x"), |f| got.push(f));
        assert_eq!(got, [b"x"]);
    }

    #[test]
    fn tnc_answers() {
        assert_eq!(tnc_answer(b"DIREWOLF 1.8").as_deref(), Some("DIREWOLF 1.8"));
        assert_eq!(tnc_answer(b"TNC:DIREWOLF 1.7\r").as_deref(), Some("DIREWOLF 1.7"));
        assert_eq!(tnc_answer(b"TNC:"), None);
        assert_eq!(tnc_answer(b""), None);
    }

    #[test]
    fn protocol_filters_short_frames() {
        let now = Instant::now();
        let p = TncParams { send_params: false, ..TncParams::default() };
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        assert!(out.write.is_empty());
        let long = vec![0x40; 15];
        let mut wire = encode(0, 0, &[0x40; 14]);
        wire.extend(encode(0, 0, &long));
        k.input(&wire, now, &mut out);
        assert_eq!(out.frames, vec![long.clone()]);
        k.send(&[long.clone(), vec![0xC0]], now, &mut out);
        let mut expect = encode(0, 0, &long);
        expect.extend([0xC0, 0x00, 0xDB, 0xDC, 0xC0]);
        assert_eq!(out.write, expect);
    }
}
