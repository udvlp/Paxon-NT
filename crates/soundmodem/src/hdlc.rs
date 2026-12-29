//! HDLC as AX.25 sends it on the air: flags, bit stuffing, the FCS (CRC-CCITT, sent low byte
//! first), bytes least significant bit first; NRZI on top of it ([`nrzi_encode`],
//! [`Nrzi`]).

/// The most bytes of a frame with its FCS taken from the air; longer ones are noise.
pub const MAX_FRAME: usize = 1024;
/// The fewest bytes of a frame with its FCS: two addresses, the control byte and the FCS.
pub const MIN_FRAME: usize = 17;
/// The same with a short header of FlexNet.
const MIN_SHORT: usize = 10;

/// The FCS register over `data`: CRC-CCITT reflected (polynomial 0x8408), starting at 0xFFFF.
fn crc(data: &[u8]) -> u16 {
    data.iter().fold(0xFFFF, |mut crc: u16, &b| {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0x8408 } else { crc >> 1 };
        }
        crc
    })
}

/// The FCS of a frame: the register inverted.
pub fn fcs(frame: &[u8]) -> u16 {
    !crc(frame)
}

/// The register over a frame and its FCS when the frame is whole.
const GOOD_RESIDUE: u16 = 0xF0B8;

/// Whether `data` (a frame with its FCS) came over unharmed.
pub fn check(data: &[u8]) -> bool {
    crc(data) == GOOD_RESIDUE
}

/// The flag between frames, least significant bit first: 0 1 1 1 1 1 1 0.
const FLAG: u8 = 0x7E;

/// The bits of a transmission before NRZI: `lead` flags, the frames (each with its FCS,
/// stuffed) with a flag after each, then `tail` more flags.
pub fn encode(frames: &[Vec<u8>], lead: usize, tail: usize) -> Vec<bool> {
    let mut bits = Vec::new();
    let flag = |bits: &mut Vec<bool>| bits.extend((0..8).map(|i| FLAG >> i & 1 == 1));
    for _ in 0..lead.max(1) {
        flag(&mut bits);
    }
    for frame in frames {
        let f = fcs(frame).to_le_bytes();
        let mut ones = 0;
        for &byte in frame.iter().chain(&f) {
            for i in 0..8 {
                let bit = byte >> i & 1 == 1;
                bits.push(bit);
                if bit {
                    ones += 1;
                    if ones == 5 {
                        bits.push(false);
                        ones = 0;
                    }
                } else {
                    ones = 0;
                }
            }
        }
        flag(&mut bits);
    }
    for _ in 0..tail {
        flag(&mut bits);
    }
    bits
}

/// NRZI as the bits go on the air: a 0 changes the level, a 1 keeps it. `level` is the level
/// before the first bit and after the last.
pub fn nrzi_encode(bits: &[bool], level: &mut bool) -> Vec<bool> {
    bits.iter()
        .map(|&b| {
            if !b {
                *level = !*level;
            }
            *level
        })
        .collect()
}

/// NRZI decoding: the same level as before is a 1, a change a 0.
#[derive(Debug, Clone, Default)]
pub struct Nrzi {
    last: bool,
}

impl Nrzi {
    pub fn decode(&mut self, level: bool) -> bool {
        let bit = level == self.last;
        self.last = level;
        bit
    }
}

/// Takes the bits from the air (after NRZI) and returns the frames whose FCS fits.
#[derive(Debug, Clone, Default)]
pub struct Deframer {
    /// Ones in a row so far.
    ones: u32,
    /// Bits of the byte being collected, least significant first.
    byte: u8,
    nbits: u32,
    frame: Vec<u8>,
    /// Between flags: bits are collected.
    open: bool,
    /// Bits since the last flag.
    bits: u32,
}

/// What a [`Deframer`] has come to the end of, with the bits since the flag before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum End {
    /// A frame (without FCS) whose FCS fits.
    Frame(Vec<u8>, u32),
    /// A frame by its addresses, but its FCS does not fit, or it broke off.
    Damaged(u32),
}

/// Whether `frame` (with FCS) may be one. With bit 0 of the second byte set, which is 0 in a
/// call, it has the short header FlexNet nodes agree on: 7 bytes instead of the addresses.
fn is_long_enough(frame: &[u8]) -> bool {
    let short = frame.get(1).is_some_and(|b| b & 1 != 0);
    frame.len() >= if short { MIN_SHORT } else { MIN_FRAME }
}

/// Whether `frame` starts with the addresses of an AX.25 frame: two calls of capital letters,
/// digits and blanks. Noise between two flags does not.
pub(crate) fn has_addresses(frame: &[u8]) -> bool {
    let call = |a: &[u8]| {
        a.iter().all(|&b| b & 1 == 0 && matches!(b >> 1, b'A'..=b'Z' | b'0'..=b'9' | b' '))
            && a[0] >> 1 != b' '
    };
    frame.len() >= MIN_FRAME - 2 && call(&frame[..6]) && call(&frame[7..13]) && frame[6] & 1 == 0
}

impl Deframer {
    /// The next bit; a frame (without FCS) when a flag ends one whose FCS fits.
    pub fn push(&mut self, bit: bool) -> Option<Vec<u8>> {
        match self.feed(bit)? {
            End::Frame(f, _) => Some(f),
            End::Damaged(_) => None,
        }
    }

    /// As [`Deframer::push`], damaged frames told as well.
    pub(crate) fn feed(&mut self, bit: bool) -> Option<End> {
        self.bits = self.bits.saturating_add(1);
        if bit {
            self.ones = self.ones.saturating_add(1);
            if self.ones >= 7 {
                // abort, or the idle line: no frame until the next flag
                let damaged = self.open && has_addresses(&self.frame);
                self.open = false;
                self.frame.clear();
                return damaged.then_some(End::Damaged(self.bits));
            }
            self.collect(true);
            return None;
        }
        let ones = std::mem::replace(&mut self.ones, 0);
        match ones {
            6 => {
                // a flag; its first seven bits went into the byte: a frame that ends on a
                // byte boundary has seven bits of the next byte now
                let open = self.open;
                let done = open && self.nbits == 7 && is_long_enough(&self.frame);
                let frame = std::mem::take(&mut self.frame);
                let bits = std::mem::take(&mut self.bits);
                self.open = true;
                self.nbits = 0;
                self.byte = 0;
                if done && check(&frame) {
                    let mut frame = frame;
                    frame.truncate(frame.len() - 2);
                    return Some(End::Frame(frame, bits));
                }
                (open && has_addresses(&frame)).then_some(End::Damaged(bits))
            }
            // a zero stuffed after five ones
            5 => None,
            _ => {
                self.collect(false);
                None
            }
        }
    }

    fn collect(&mut self, bit: bool) {
        if !self.open {
            return;
        }
        self.byte = (self.byte >> 1) | if bit { 0x80 } else { 0 };
        self.nbits += 1;
        if self.nbits == 8 {
            self.frame.push(self.byte);
            self.nbits = 0;
            if self.frame.len() > MAX_FRAME {
                self.open = false;
                self.frame.clear();
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Deframer::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A UI frame of DG1FAZ to TEST with the text `info`.
    fn frame(info: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        for (call, last) in [("TEST", false), ("DG1FAZ", true)] {
            let mut a = [b' ' << 1; 7];
            for (i, c) in call.bytes().enumerate() {
                a[i] = c << 1;
            }
            a[6] = 0x60 | u8::from(last);
            f.extend_from_slice(&a);
        }
        f.extend_from_slice(&[0x03, 0xF0]);
        f.extend_from_slice(info);
        f
    }

    fn deframe(bits: &[bool]) -> Vec<Vec<u8>> {
        let mut d = Deframer::default();
        bits.iter().filter_map(|&b| d.push(b)).collect()
    }

    /// Digital silence is a line of ones for days: the count of them stops at its end.
    #[test]
    fn ones_without_end() {
        let mut d = Deframer { ones: u32::MAX - 1, ..Deframer::default() };
        assert!((0..3).all(|_| d.push(true).is_none()));
    }

    #[test]
    fn a_frame_with_the_short_header() {
        // number and command bit with bit 0 set, five bytes of the call, RR; without that bit
        // it is too short
        for (second, passes) in [(0x07, true), (0x06, false)] {
            let f = vec![0x00, second, 0x92, 0x24, 0x21, 0x86, 0x13, 0x01];
            let got = deframe(&encode(std::slice::from_ref(&f), 2, 1));
            assert_eq!(got, if passes { vec![f] } else { Vec::new() });
        }
    }

    #[test]
    fn fcs_of_the_standard_check_string() {
        // CRC-16/X-25 of "123456789"
        assert_eq!(fcs(b"123456789"), 0x906E);
        let mut data = b"123456789".to_vec();
        data.extend_from_slice(&fcs(b"123456789").to_le_bytes());
        assert!(check(&data));
        data[3] ^= 1;
        assert!(!check(&data));
    }

    #[test]
    fn frames_come_back_also_with_bytes_that_need_stuffing() {
        let frames =
            vec![frame(b"hello"), frame(&[0xFF, 0x7E, 0xFE, 0x3F, 0x1F, 0xFF, 0xFF]), frame(b"")];
        let bits = encode(&frames, 4, 2);
        // never six ones in a row between the flags
        assert_eq!(deframe(&bits), frames);
    }

    #[test]
    fn a_broken_frame_is_dropped_and_the_next_comes() {
        let frames = vec![frame(b"one"), frame(b"two")];
        let mut bits = encode(&frames, 2, 1);
        // a bit of the first frame flipped
        bits[16 + 40] = !bits[16 + 40];
        assert_eq!(deframe(&bits), vec![frame(b"two")]);
    }

    #[test]
    fn seven_ones_abort_the_frame() {
        let mut bits = encode(&[frame(b"abc")], 1, 0);
        let end = bits.len() - 8;
        // an abort in front of the closing flag
        bits.splice(end..end, [true; 7]);
        assert!(deframe(&bits).is_empty());
    }

    #[test]
    fn nrzi_round_trip() {
        let bits = encode(&[frame(b"nrzi")], 3, 1);
        let mut level = false;
        let line = nrzi_encode(&bits, &mut level);
        let mut n = Nrzi::default();
        let back: Vec<bool> = line.iter().map(|&l| n.decode(l)).collect();
        assert_eq!(back, bits);
        // inverted on the line: the same bits after the first
        let mut n = Nrzi::default();
        let inv: Vec<bool> = line.iter().map(|&l| n.decode(!l)).collect();
        assert_eq!(inv[1..], bits[1..]);
    }
}
