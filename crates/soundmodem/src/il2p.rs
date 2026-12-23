//! IL2P (Improved Layer 2 Protocol, N. Carrillo KK4HEJ, specification draft 0.6): an AX.25
//! frame in a packet with Reed-Solomon check bytes, without bit stuffing and NRZI, not
//! readable by AX.25 receivers.
//!
//! A packet: the sync word 0xF15E48, a header of 13 bytes with 2 check bytes, the payload in
//! blocks of at most 239 bytes with 16 check bytes each, optionally a CRC (the AX.25 FCS,
//! each nibble in a (7,4) Hamming code). Bytes go most significant bit first; a 1 is the mark
//! tone (AFSK) or the upper level (FSK), with no differential coding. Header and blocks are
//! scrambled (x^9 + x^4 + 1, from a fixed state in each) before their check bytes are
//! computed. The header of type 1 holds the two addresses, control and PID of most frames in
//! compressed form; any other frame goes whole into the payload (type 0).

use crate::decoders::Found;
use crate::hdlc;
use crate::rs::Code;

/// The sync word in front of every packet.
const SYNC: u32 = 0xF1_5E48;
/// Bits of the sync word that may differ.
const SYNC_TOLERANCE: u32 = 1;
/// The bytes of the header without, and of its check bytes.
const HEADER: usize = 13;
const HEADER_CHECK: usize = 2;
/// The check bytes of each payload block, and the most data bytes in one.
const BLOCK_CHECK: usize = 16;
const BLOCK_MAX: usize = 239;
/// The most payload bytes (10 bits).
const MAX_PAYLOAD: usize = 1023;

/// The scrambler, x^9 + x^4 + 1 as a Galois register, as the specification draws it; its
/// output lags its input by five bits.
fn scramble(data: &[u8]) -> Vec<u8> {
    // cells 0..8 left to right, 0 0 0 0 0 | 1 1 1 1 at the start
    let mut reg: u16 = 0b1_1110_0000;
    let cell = |reg: u16, i: u32| reg >> i & 1;
    let mut out = Vec::with_capacity(data.len() * 8);
    let bits = data.iter().flat_map(|b| (0..8).rev().map(move |i| u16::from(b >> i & 1)));
    for bit in bits.chain(std::iter::repeat_n(0, 5)) {
        let last = cell(reg, 8);
        let tap = cell(reg, 4) ^ last;
        out.push(tap == 1);
        reg = (reg << 1) & 0b1_1101_1110 | (bit ^ last) | tap << 5;
    }
    pack(&out[5..])
}

/// The descrambler as the specification draws it.
fn descramble(data: &[u8]) -> Vec<u8> {
    // cells 0..8 left to right, 1 1 1 1 1 | 0 0 0 0 at the start
    let mut reg: u16 = 0b0_0001_1111;
    let mut out = Vec::with_capacity(data.len() * 8);
    for bit in data.iter().flat_map(|b| (0..8).rev().map(move |i| u16::from(b >> i & 1))) {
        out.push((reg >> 8 & 1 ^ bit) == 1);
        let fifth = (reg >> 4 & 1) ^ bit;
        reg = (reg << 1) & 0b1_1101_1110 | bit | fifth << 5;
    }
    pack(&out)
}

/// Bits, most significant first, as bytes.
fn pack(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8).map(|c| c.iter().fold(0u8, |b, &x| b << 1 | u8::from(x))).collect()
}

/// The sizes of the payload blocks: the larger first.
fn blocks(count: usize) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    let n = count.div_ceil(BLOCK_MAX);
    let small = count / n;
    let large = count - n * small;
    (0..n).map(|i| if i < large { small + 1 } else { small }).collect()
}

/// AX.25 PIDs that the type 1 header holds, by its 4-bit code.
const PIDS: [(u8, u8); 9] = [
    (0x3, 0x01),
    (0x4, 0x06),
    (0x5, 0x07),
    (0x6, 0x08),
    (0xB, 0xCC),
    (0xC, 0xCD),
    (0xD, 0xCE),
    (0xE, 0xCF),
    (0xF, 0xF0),
];
/// Layer 3 PIDs (yy01yyyy, yy10yyyy) share one code; received, it becomes this PID.
const LAYER3: (u8, u8) = (0x2, 0x20);

/// The U-frame opcodes of the type 1 header (bits 5..3 of its control) and the AX.25 control
/// without the P/F bit; the C bit of the commands and responses fixed by AX.25.
const UFRAMES: [(u8, u8, Option<bool>); 8] = [
    (0, 0x2F, Some(true)),  // SABM
    (1, 0x43, Some(true)),  // DISC
    (2, 0x0F, Some(false)), // DM
    (3, 0x63, Some(false)), // UA
    (4, 0x87, Some(false)), // FRMR
    (5, 0x03, None),        // UI
    (6, 0xAF, None),        // XID
    (7, 0xE3, None),        // TEST
];

/// The (7,4) Hamming code of the CRC: the nibble in the low bits, three check bits above.
fn hamming(nibble: u8) -> u8 {
    let d = |i: u8| nibble >> i & 1;
    let p0 = d(0) ^ d(2) ^ d(3);
    let p1 = d(0) ^ d(1) ^ d(3);
    let p2 = d(0) ^ d(1) ^ d(2);
    (p2 << 6 | p1 << 5 | p0 << 4) | (nibble & 0xF)
}

/// The nibble whose code word lies nearest.
fn unhamming(word: u8) -> u8 {
    (0..16u8).min_by_key(|&n| (hamming(n) ^ word & 0x7F).count_ones()).unwrap_or(0)
}

/// The header of type 1 for a frame and the length of the AX.25 header in it, if the frame
/// fits it.
fn header1(frame: &[u8]) -> Option<([u8; HEADER], usize)> {
    if frame.len() < 15 || frame[13] & 1 == 0 || frame[6] & 1 != 0 {
        // repeaters, or an address field that ends early
        return None;
    }
    let mut h = [0u8; HEADER];
    for (i, a) in [&frame[..7], &frame[7..14]].into_iter().enumerate() {
        for k in 0..6 {
            let c = a[k] >> 1;
            // DEC SIXBIT has more, but calls are made of these
            if a[k] & 1 != 0 || !(c == b' ' || c.is_ascii_uppercase() || c.is_ascii_digit()) {
                return None;
            }
            h[i * 6 + k] = c - 0x20;
        }
        // the two reserved bits as AX.25 2.0 sets them
        if a[6] & 0x60 != 0x60 {
            return None;
        }
    }
    h[12] = (frame[6] >> 1 & 0xF) << 4 | (frame[13] >> 1 & 0xF);
    // command: destination C set, source C clear; response: the other way round
    let command = match (frame[6] & 0x80 != 0, frame[13] & 0x80 != 0) {
        (true, false) => true,
        (false, true) => false,
        _ => return None,
    };
    let ctl = frame[14];
    let pf = ctl >> 4 & 1;
    let pid_code = |pid: u8| PIDS.iter().find(|&&(_, p)| p == pid).map(|&(c, _)| c);
    let (ui, pid, control, len) = if ctl & 1 == 0 {
        // I frame: always a command
        if !command {
            return None;
        }
        let pid = pid_code(*frame.get(15)?)?;
        (0, pid, pf << 6 | (ctl >> 5) << 3 | (ctl >> 1 & 7), 16)
    } else if ctl & 3 == 1 {
        // S frame
        (0, 0, pf << 6 | (ctl >> 5) << 3 | u8::from(command) << 2 | (ctl >> 2 & 3), 15)
    } else {
        let &(op, _, fixed) = UFRAMES.iter().find(|&&(_, c, _)| c == ctl & !0x10)?;
        if fixed.is_some_and(|c| c != command) {
            return None;
        }
        let control = pf << 6 | op << 3 | u8::from(command) << 2;
        if op == 5 { (1, pid_code(*frame.get(15)?)?, control, 16) } else { (0, 1, control, 15) }
    };
    set_bit6(&mut h, ui, pid, control);
    Some((h, len))
}

/// The UI bit, the PID and the control in bit 6 of the header bytes.
fn set_bit6(h: &mut [u8; HEADER], ui: u8, pid: u8, control: u8) {
    let mut put = |byte: usize, bit: u8| h[byte] |= (bit & 1) << 6;
    put(0, ui);
    for k in 0..4 {
        put(1 + k, pid >> (3 - k));
    }
    for k in 0..7 {
        put(5 + k, control >> (6 - k));
    }
}

/// The header type (bit 7 of byte 1) and the payload count (bit 7 of bytes 2..11).
fn set_bit7(h: &mut [u8; HEADER], type1: bool, count: usize) {
    h[1] |= u8::from(type1) << 7;
    for k in 0..10 {
        h[2 + k] |= ((count >> (9 - k)) & 1) as u8 * 0x80;
    }
}

/// The bytes of a packet for a frame (AX.25 without FCS), with the sync word and, if `crc`,
/// the trailing CRC; None if the frame is too long.
pub(crate) fn encode(frame: &[u8], crc: bool) -> Option<Vec<u8>> {
    let (mut h, payload, type1) = match header1(frame) {
        Some((h, len)) => (h, &frame[len..], true),
        None => ([0u8; HEADER], frame, false),
    };
    if payload.len() > MAX_PAYLOAD {
        return None;
    }
    set_bit7(&mut h, type1, payload.len());
    let mut out = SYNC.to_be_bytes()[1..].to_vec();
    let header = Code::new(HEADER_CHECK, 0);
    let block = Code::new(BLOCK_CHECK, 0);
    let s = scramble(&h);
    out.extend_from_slice(&s);
    out.extend(header.encode(&s));
    let mut at = 0;
    for size in blocks(payload.len()) {
        let s = scramble(&payload[at..at + size]);
        at += size;
        out.extend_from_slice(&s);
        out.extend(block.encode(&s));
    }
    if crc {
        let fcs = hdlc::fcs(frame);
        out.extend((0..4).rev().map(|k| hamming((fcs >> (4 * k) & 0xF) as u8)));
    }
    Some(out)
}

/// A frame from a corrected, descrambled header and payload; None for a header that makes
/// no sense (as a false sync gives now and then).
fn decode(h: &[u8], payload: &[u8]) -> Option<Vec<u8>> {
    let bit6 = |range: std::ops::Range<usize>| range.fold(0u8, |v, i| v << 1 | (h[i] >> 6 & 1));
    if h[0] & 0x80 != 0 {
        return None;
    }
    if h[1] & 0x80 == 0 {
        // type 0: the frame is the payload; nothing else may be set
        let rest = h
            .iter()
            .enumerate()
            .any(|(i, &b)| b & if (2..12).contains(&i) { 0x7F } else { 0xFF } != 0);
        return (!rest && !payload.is_empty()).then(|| payload.to_vec());
    }
    let (ui, pid, control) = (bit6(0..1), bit6(1..5), bit6(5..12));
    let mut frame = Vec::with_capacity(16 + payload.len());
    for i in 0..2 {
        for k in 0..6 {
            let c = (h[i * 6 + k] & 0x3F) + 0x20;
            if !(c == b' ' || c.is_ascii_uppercase() || c.is_ascii_digit()) {
                return None;
            }
            frame.push(c << 1);
        }
        let ssid = if i == 0 { h[12] >> 4 } else { h[12] & 0xF };
        frame.push(0x60 | ssid << 1 | i as u8);
    }
    let pf = control >> 6 & 1;
    let ax25_pid = |code: u8| {
        if code == LAYER3.0 {
            Some(LAYER3.1)
        } else {
            PIDS.iter().find(|&&(c, _)| c == code).map(|&(_, p)| p)
        }
    };
    let (command, ctl, pid) = match pid {
        0 => {
            // S frame
            let ctl = (control >> 3 & 7) << 5 | pf << 4 | (control & 3) << 2 | 1;
            (control >> 2 & 1 == 1, ctl, None)
        }
        1 => {
            // U frame without PID
            let op = control >> 3 & 7;
            if ui != 0 || op == 5 {
                return None;
            }
            (control >> 2 & 1 == 1, UFRAMES[usize::from(op)].1 | pf << 4, None)
        }
        code => {
            let pid = Some(ax25_pid(code)?);
            if ui == 1 {
                let op = control >> 3 & 7;
                if op != 5 {
                    return None;
                }
                (control >> 2 & 1 == 1, 0x03 | pf << 4, pid)
            } else {
                // I frame, a command
                let ctl = (control >> 3 & 7) << 5 | pf << 4 | (control & 7) << 1;
                (true, ctl, pid)
            }
        }
    };
    if command {
        frame[6] |= 0x80;
    } else {
        frame[13] |= 0x80;
    }
    frame.push(ctl);
    frame.extend(pid);
    frame.extend_from_slice(payload);
    Some(frame)
}

#[derive(Debug, Clone)]
enum State {
    /// Looking for the sync word.
    Hunt,
    /// Collecting the header.
    Header,
    /// Collecting the payload blocks, then the CRC.
    Payload { header: Vec<u8>, length: usize, count: usize, corrected: usize },
}

/// Finds IL2P packets in the bits from the air (as sliced: no NRZI) and returns their frames.
#[derive(Debug, Clone)]
pub(crate) struct Receiver {
    /// The packets carry the trailing CRC, and it must fit.
    crc: bool,
    shift: u32,
    /// The packet came inverted.
    invert: bool,
    state: State,
    bytes: Vec<u8>,
    byte: u8,
    nbits: u32,
    /// Bits of the packet so far, the sync word included.
    bits: u32,
}

impl Receiver {
    pub(crate) fn new(crc: bool) -> Receiver {
        Receiver {
            crc,
            shift: 0,
            invert: false,
            state: State::Hunt,
            bytes: Vec::new(),
            byte: 0,
            nbits: 0,
            bits: 0,
        }
    }

    /// The next bit; a frame (AX.25 without FCS), or a damaged one, when it completes a packet.
    pub(crate) fn push(&mut self, bit: bool) -> Option<Found> {
        if let State::Hunt = self.state {
            self.shift = (self.shift << 1 | u32::from(bit)) & 0xFF_FFFF;
            let errors = (self.shift ^ SYNC).count_ones();
            if errors <= SYNC_TOLERANCE || errors >= 24 - SYNC_TOLERANCE {
                self.invert = errors > SYNC_TOLERANCE;
                self.state = State::Header;
                self.bytes.clear();
                (self.byte, self.nbits) = (0, 0);
                self.bits = 24;
            }
            return None;
        }
        self.bits += 1;
        self.byte = self.byte << 1 | u8::from(bit != self.invert);
        self.nbits += 1;
        if self.nbits < 8 {
            return None;
        }
        self.bytes.push(self.byte);
        (self.byte, self.nbits) = (0, 0);
        match &self.state {
            State::Hunt => None,
            State::Header => {
                if self.bytes.len() < HEADER + HEADER_CHECK {
                    return None;
                }
                let mut block = std::mem::take(&mut self.bytes);
                let fixed = Code::new(HEADER_CHECK, 0).decode(&mut block);
                let header = descramble(&block[..HEADER]);
                let count = header[2..12].iter().fold(0usize, |v, b| v << 1 | usize::from(b >> 7));
                // a header that makes no sense, or a frame of type 0 without bytes
                let type0 = header[1] & 0x80 == 0;
                let Some(corrected) = fixed
                    .ok()
                    .filter(|_| decode(&header, &[0]).is_some() && !(type0 && count == 0))
                else {
                    self.hunt();
                    return None;
                };
                let length = blocks(count).iter().map(|s| s + BLOCK_CHECK).sum::<usize>()
                    + if self.crc { 4 } else { 0 };
                self.state = State::Payload { header, length, count, corrected };
                self.finish()
            }
            State::Payload { .. } => self.finish(),
        }
    }

    /// The frame when the payload (and the CRC) is complete; damaged if it cannot be
    /// corrected but its header has the addresses of a frame.
    fn finish(&mut self) -> Option<Found> {
        let State::Payload { header, length, count, corrected } = &self.state else { return None };
        if self.bytes.len() < *length {
            return None;
        }
        let (header, count, corrected) = (header.clone(), *count, *corrected);
        let bytes = std::mem::take(&mut self.bytes);
        self.hunt();
        let bits = self.bits;
        match self.payload(&header, count, bytes) {
            Some((frame, n)) => {
                Some(Found::Frame { frame, corrected: corrected + n, bits, lag: 0 })
            }
            None => decode(&header, &[0])
                .is_some_and(|f| hdlc::has_addresses(&f))
                .then_some(Found::Damaged { bits }),
        }
    }

    /// The frame of a packet with the bytes corrected in its payload.
    fn payload(&self, header: &[u8], count: usize, mut bytes: Vec<u8>) -> Option<(Vec<u8>, usize)> {
        let mut corrected = 0;
        let mut payload = Vec::with_capacity(count);
        let mut at = 0;
        let code = Code::new(BLOCK_CHECK, 0);
        for size in blocks(count) {
            let block = &mut bytes[at..at + size + BLOCK_CHECK];
            corrected += code.decode(block).ok()?;
            payload.extend(descramble(&block[..size]));
            at += size + BLOCK_CHECK;
        }
        let frame = decode(header, &payload)?;
        if self.crc {
            let crc = bytes[at..at + 4].iter().fold(0u16, |v, &w| v << 4 | u16::from(unhamming(w)));
            if crc != hdlc::fcs(&frame) {
                return None;
            }
        }
        Some((frame, corrected))
    }

    fn hunt(&mut self) {
        self.state = State::Hunt;
        self.shift = 0;
        self.bytes.clear();
    }

    pub(crate) fn reset(&mut self) {
        *self = Receiver::new(self.crc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|h| u8::from_str_radix(h, 16).expect("hex")).collect()
    }

    /// The example packets of the specification: the AX.25 frame (without FCS) and the IL2P
    /// packet with the trailing CRC, without the sync word.
    const EXAMPLES: [(&str, &str); 3] = [
        (
            "96 82 64 88 8A AE E4 96 96 68 90 8A 94 6F 81",
            "26 57 4D 57 F1 D2 A8 F0 6A F2 7B AD 23 BD C0 7F 00 1D 2B",
        ),
        (
            "86 A2 40 40 40 40 60 96 96 68 90 8A 94 FF 03 F0",
            "6A EA 9C C2 01 11 FC 14 1F DA 6E F2 53 91 BD 47 6C 54 54",
        ),
        (
            "96 82 64 88 8A AE E4 96 96 68 90 8A 94 65 B8 CF 30 31 32 33 34 35 36 37 38",
            "26 13 6D 02 8C FE FB E8 AA 94 2D 6A 34 43 35 3C 69 9F 0C 75 5A 38 A1 7F A5 DA D8 F6 EA \
             57 37 3D B1 2A B0 DE 44 A8 20 D0 1D 5A 2B 38",
        ),
    ];

    #[test]
    fn the_examples_of_the_specification() {
        for (ax25, il2p) in EXAMPLES {
            let frame = hex(ax25);
            let packet = hex(il2p);
            let encoded = encode(&frame, true).expect("fits");
            assert_eq!(encoded[..3], [0xF1, 0x5E, 0x48]);
            assert_eq!(encoded[3..], packet[..], "{ax25}");
        }
    }

    #[test]
    fn scrambling_is_undone() {
        let data: Vec<u8> = (0..50u8).map(|i| i.wrapping_mul(73) ^ 0x5A).collect();
        assert_eq!(descramble(&scramble(&data)), data);
    }

    #[test]
    fn the_hamming_code_of_the_specification() {
        assert_eq!(hamming(0x7), 0x47);
        assert_eq!(unhamming(0x06), 0xE);
        for n in 0..16 {
            for bit in 0..7 {
                assert_eq!(unhamming(hamming(n) ^ 1 << bit), n);
            }
        }
    }

    #[test]
    fn block_sizes() {
        assert_eq!(blocks(0), Vec::<usize>::new());
        assert_eq!(blocks(239), vec![239]);
        assert_eq!(blocks(240), vec![120, 120]);
        assert_eq!(blocks(500), vec![167, 167, 166]);
    }

    fn bits(bytes: &[u8]) -> Vec<bool> {
        bytes.iter().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1 == 1)).collect()
    }

    fn receive(r: &mut Receiver, bits: &[bool]) -> Vec<Vec<u8>> {
        bits.iter().filter_map(|&b| r.push(b)?.frame()).collect()
    }

    #[test]
    fn the_examples_are_received_also_damaged_and_inverted() {
        for (ax25, il2p) in EXAMPLES {
            let frame = hex(ax25);
            let mut packet = vec![0x55, 0x55, 0xF1, 0x5E, 0x48];
            packet.extend(hex(il2p));
            packet.extend([0x55, 0x55]);
            let mut b = bits(&packet);
            assert_eq!(receive(&mut Receiver::new(true), &b), vec![frame.clone()]);
            // a bit of the sync word, one of the header, one of the CRC
            for at in [20, 50, b.len() - 30] {
                b[at] = !b[at];
            }
            assert_eq!(receive(&mut Receiver::new(true), &b), vec![frame.clone()]);
            let inverted: Vec<bool> = b.iter().map(|&x| !x).collect();
            assert_eq!(receive(&mut Receiver::new(true), &inverted), vec![frame.clone()]);
        }
    }

    #[test]
    fn random_bits_give_no_frames() {
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut r = Receiver::new(false);
        let mut syncs = 0;
        for _ in 0..2_000_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            assert_eq!(r.push(x & 1 == 1), None);
            syncs +=
                usize::from(matches!(r.state, State::Header) && r.bytes.is_empty() && r.nbits == 0);
        }
        // about 25 in 2^24 bits fit the sync word with one error, inverted too
        assert!(syncs > 0);
    }

    /// A frame with two addresses and the given control, PID and info.
    fn frame(command: bool, ctl: u8, pid: Option<u8>, info: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        for (i, (call, ssid)) in [("DB0ABC", 3u8), ("DG1FAZ", 15)].into_iter().enumerate() {
            f.extend(call.bytes().map(|c| c << 1));
            let c = if (i == 0) == command { 0x80 } else { 0 };
            f.push(c | 0x60 | ssid << 1 | i as u8);
        }
        f.push(ctl);
        f.extend(pid);
        f.extend_from_slice(info);
        f
    }

    #[test]
    fn every_kind_of_frame_comes_back() {
        let long: Vec<u8> = (0..700u32).map(|i| (i * 13) as u8).collect();
        let frames = [
            frame(true, 0x3F, None, b""),            // SABM P
            frame(true, 0x53, None, b""),            // DISC P
            frame(false, 0x73, None, b""),           // UA F
            frame(false, 0x1F, None, b""),           // DM F
            frame(false, 0x87, None, b"abc"),        // FRMR
            frame(true, 0x03, Some(0xF0), b"hello"), // UI
            frame(false, 0x13, Some(0xCF), b"x"),    // UI response with F
            frame(true, 0xAF, None, b"xid"),         // XID
            frame(true, 0xB4, Some(0xF0), b"info"),  // I N(S)=2 N(R)=5 P
            frame(true, 0xB4, Some(0xF0), &long),    // I, three blocks
            frame(false, 0xA1, None, b""),           // RR N(R)=5 response
            frame(true, 0x79, None, b""),            // REJ N(R)=3 P command
            frame(true, 0x6F, None, b""),            // SABME: type 0
            frame(false, 0xB4, Some(0xF0), b"r"),    // I as a response: type 0
            frame(true, 0x03, Some(0x99), b"pid"),   // unknown PID: type 0
        ];
        for f in frames {
            for crc in [false, true] {
                let packet = encode(&f, crc).expect("fits");
                let mut b = bits(&[0x55, 0x55]);
                b.extend(bits(&packet));
                b.extend(bits(&[0x55; 4]));
                assert_eq!(receive(&mut Receiver::new(crc), &b), vec![f.clone()], "{f:02X?}");
            }
        }
    }
}
