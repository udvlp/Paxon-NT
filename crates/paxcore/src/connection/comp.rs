//! Compression as TNT, LinPac and others switch it with the remote command `//COMP`: every
//! I frame is packed on its own, with a fixed Huffman code.
//!
//! A frame holds the number of characters less one, then their codes from the highest bit on,
//! filled up with zeros. Text that would not get shorter goes after [`PLAIN`] as it is. Data
//! that is no such frame is taken as it came: the other station has not switched yet.
//!
//! `//COMP 1` and `//COMP 0` say that the sender has switched right behind the line; the
//! receiver switches without an answer. `//COMP ON` and `//COMP OFF` ask the other station to
//! switch, and it says so with `//COMP 1` or `//COMP 0`.

use std::borrow::Cow;
use std::sync::LazyLock;

/// First byte of a frame that is not packed.
const PLAIN: u8 = 255;
/// The most characters in a frame.
pub(super) const MAX_CHARS: usize = 255;

/// The code of each character: its bits from the highest on, and their number. Set up by DK4NB
/// for SP 9.00, as the documentation of TNT prints it (A.1, "Static huffman compression table").
#[rustfmt::skip]
const CODES: [(u16, u8); 256] = [
    (0xab2c, 15), (0xaa84, 15), (0x9fc4, 15), (0xab3c, 15),
    (0xab1c, 15), (0xaafc, 15), (0xaaec, 15), (0xaad4, 15),
    (0xaab4, 15), (0xf340, 10), (0xaaa4, 15), (0x7d64, 15),
    (0xaadc, 15), (0xf400, 7), (0xaa94, 15), (0x9ff4, 15),
    (0x9fd4, 15), (0x7d74, 15), (0xab44, 15), (0xab34, 15),
    (0xab24, 15), (0xab14, 15), (0xab04, 15), (0xaaf4, 15),
    (0xaae4, 15), (0xab60, 14), (0xab0c, 15), (0xaacc, 15),
    (0xaabc, 15), (0xaaac, 15), (0xaa9c, 15), (0xaa8c, 15),
    (0xc000, 3), (0x3a80, 9), (0xabc0, 10), (0x0060, 11),
    (0x7d40, 12), (0xab5c, 14), (0x0000, 12), (0xab58, 14),
    (0x7c00, 9), (0x3c80, 9), (0x7d00, 11), (0x0010, 12),
    (0x1200, 7), (0x7a00, 7), (0xb800, 6), (0x3200, 7),
    (0x2200, 7), (0xf600, 8), (0x3d00, 8), (0x9e00, 9),
    (0xbd80, 9), (0x7c80, 9), (0x0080, 9), (0xaa00, 9),
    (0xbd00, 9), (0x9f00, 9), (0x0300, 8), (0xab78, 13),
    (0xab68, 13), (0x3c00, 9), (0x3000, 9), (0x0020, 11),
    (0x7d50, 12), (0x3800, 7), (0x7800, 7), (0x9c00, 7),
    (0xfe00, 7), (0x2400, 6), (0xbc00, 8), (0x0200, 8),
    (0x0100, 8), (0xf100, 8), (0x0040, 11), (0x3100, 8),
    (0xf200, 8), (0x3400, 7), (0x1c00, 7), (0x1e00, 7),
    (0xbe00, 7), (0xaba0, 11), (0x3e00, 7), (0x1400, 6),
    (0x3600, 7), (0xf380, 9), (0xf080, 9), (0x2000, 8),
    (0xfc00, 8), (0x9f80, 10), (0x9e80, 9), (0xab90, 12),
    (0x3b80, 9), (0xab80, 12), (0xab54, 14), (0x3a50, 13),
    (0xab50, 14), (0xa000, 5), (0x1800, 6), (0x9800, 6),
    (0x7000, 5), (0x4000, 3), (0x0400, 6), (0xac00, 6),
    (0xf800, 6), (0x6000, 4), (0x3a00, 10), (0xfd00, 8),
    (0x2800, 5), (0xb000, 6), (0x8000, 4), (0xb400, 6),
    (0x1000, 7), (0x7d20, 12), (0xe000, 5), (0x9000, 5),
    (0xe800, 5), (0x0800, 5), (0xf700, 8), (0xa800, 7),
    (0x7d80, 9), (0xf300, 10), (0x7e00, 7), (0xab48, 14),
    (0x3a48, 13), (0xab4c, 14), (0x3a60, 12), (0x9ffc, 15),
    (0x9fec, 15), (0x2100, 8), (0x9fdc, 15), (0x9fcc, 15),
    (0xf000, 9), (0x7d7c, 15), (0x7d6c, 15), (0x3a40, 14),
    (0xab40, 15), (0xab38, 15), (0xab30, 15), (0xab28, 15),
    (0xab20, 15), (0xab18, 15), (0xab70, 13), (0xab10, 15),
    (0xab08, 15), (0xab00, 15), (0xaaf8, 15), (0xaaf0, 15),
    (0x3b00, 9), (0xaae8, 15), (0xaae0, 15), (0xaad8, 15),
    (0xaad0, 15), (0xab64, 14), (0x7d30, 12), (0xaac8, 15),
    (0xaac0, 15), (0xaab8, 15), (0xaab0, 15), (0xaaa8, 15),
    (0xaaa0, 15), (0xaa98, 15), (0xaa90, 15), (0xaa88, 15),
    (0xaa80, 15), (0x9ff8, 15), (0x9ff0, 15), (0x9fe8, 15),
    (0x9fe0, 15), (0x9fd8, 15), (0x9fd0, 15), (0x9fc8, 15),
    (0x9fc0, 15), (0x7d78, 15), (0x7d70, 15), (0x3a58, 13),
    (0x7d68, 15), (0x7d60, 15), (0xab46, 15), (0xab42, 15),
    (0xab3e, 15), (0xab3a, 15), (0xab36, 15), (0xab32, 15),
    (0xab2e, 15), (0xab2a, 15), (0xab26, 15), (0xab22, 15),
    (0xab1e, 15), (0xab1a, 15), (0xab16, 15), (0xab12, 15),
    (0xab0e, 15), (0xab0a, 15), (0xab06, 15), (0xab02, 15),
    (0xaafe, 15), (0xaafa, 15), (0xaaf6, 15), (0xaaf2, 15),
    (0xaaee, 15), (0xaaea, 15), (0xaae6, 15), (0xaae2, 15),
    (0xaade, 15), (0xaada, 15), (0xaad6, 15), (0xaad2, 15),
    (0xaace, 15), (0xaaca, 15), (0xaac6, 15), (0xaac2, 15),
    (0xaabe, 15), (0xaaba, 15), (0xaab6, 15), (0xaab2, 15),
    (0xaaae, 15), (0xaaaa, 15), (0xaaa6, 15), (0xaaa2, 15),
    (0xaa9e, 15), (0x3a70, 12), (0xaa9a, 15), (0xaa96, 15),
    (0xaa92, 15), (0x3080, 9), (0xaa8e, 15), (0xaa8a, 15),
    (0xaa86, 15), (0xaa82, 15), (0x9ffe, 15), (0x9ffa, 15),
    (0x9ff6, 15), (0x9ff2, 15), (0x9fee, 15), (0x9fea, 15),
    (0x9fe6, 15), (0x9fe2, 15), (0x9fde, 15), (0x9fda, 15),
    (0x9fd6, 15), (0x9fd2, 15), (0x9fce, 15), (0x9fca, 15),
    (0x9fc6, 15), (0x9fc2, 15), (0x7d7e, 15), (0x7d7a, 15),
    (0x7d76, 15), (0x7d72, 15), (0x7d6e, 15), (0x7d6a, 15),
    (0x7d66, 15), (0x7d62, 15), (0x3a46, 15), (0x3a44, 15),
];

/// The codes in the order of their bits, with their characters.
static BY_CODE: LazyLock<Vec<(u16, u8, u8)>> = LazyLock::new(|| {
    let mut v: Vec<_> = (0..=255u8).zip(CODES).map(|(c, (code, len))| (code, len, c)).collect();
    v.sort_unstable();
    v
});

/// The frame for `data` (at most [`MAX_CHARS`]).
pub(super) fn pack(data: &[u8]) -> Vec<u8> {
    debug_assert!((1..=MAX_CHARS).contains(&data.len()));
    let bits: usize = data.iter().map(|&c| usize::from(CODES[usize::from(c)].1)).sum();
    let mut out = Vec::with_capacity(data.len() + 1);
    if bits.div_ceil(8) >= data.len() {
        out.push(PLAIN);
        out.extend_from_slice(data);
        return out;
    }
    out.push((data.len() - 1) as u8);
    let (mut hold, mut held) = (0u32, 0);
    for &c in data {
        let (code, len) = CODES[usize::from(c)];
        hold |= u32::from(code) << (16 - held);
        held += u32::from(len);
        while held >= 8 {
            out.push((hold >> 24) as u8);
            hold <<= 8;
            held -= 8;
        }
    }
    if held > 0 {
        out.push((hold >> 24) as u8);
    }
    out
}

/// What a frame holds; None if it is no packed one: a character is cut off, or bytes are left.
pub(super) fn unpack(frame: &[u8]) -> Option<Vec<u8>> {
    let (&first, packed) = frame.split_first()?;
    if first == PLAIN {
        return Some(packed.to_vec()).filter(|p| !p.is_empty());
    }
    let count = usize::from(first) + 1;
    let mut out = Vec::with_capacity(count);
    let mut at = 0;
    while out.len() < count {
        let byte = |i: usize| u32::from(packed.get(at / 8 + i).copied().unwrap_or(0));
        let window = ((byte(0) << 16 | byte(1) << 8 | byte(2)) << (at % 8) >> 8) as u16;
        // no code starts another one: the last one not behind these bits is theirs
        let i = BY_CODE.partition_point(|&(code, ..)| code <= window);
        let (code, len, c) = BY_CODE[i.saturating_sub(1)];
        at += usize::from(len);
        // (two rows of bits belong to no character)
        if (window ^ code) >> (16 - len) != 0 || at > packed.len() * 8 {
            return None;
        }
        out.push(c);
    }
    (at.div_ceil(8) == packed.len()).then_some(out)
}

/// A line `//COMP ...`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    /// "1", "0": the sender has switched.
    Done(bool),
    /// "ON", "OFF": the other station is to switch.
    Ask(bool),
}

impl Switch {
    pub(super) fn read(line: &[u8]) -> Option<Switch> {
        let line = line.trim_ascii().to_ascii_uppercase();
        let value = line.strip_prefix(b"//COMP")?;
        if !value.starts_with(b" ") {
            return None;
        }
        match value.trim_ascii() {
            b"1" => Some(Switch::Done(true)),
            b"0" => Some(Switch::Done(false)),
            b"ON" => Some(Switch::Ask(true)),
            b"OFF" => Some(Switch::Ask(false)),
            _ => None,
        }
    }

    /// The first complete line in `data` that tells of a switch: where it ends, and to what.
    pub(super) fn done_in(data: &[u8]) -> Option<(usize, bool)> {
        let mut end = 0;
        data.split_inclusive(|&b| b == b'\r').find_map(|line| {
            end += line.len();
            match Switch::read(line) {
                Some(Switch::Done(on)) if line.ends_with(b"\r") => Some((end, on)),
                _ => None,
            }
        })
    }
}

/// The compression of a connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Compression {
    /// What goes out is packed, what comes in is unpacked.
    pub on: bool,
    /// Switched off here: the other station may still pack until it has read so, that is until
    /// its first frame that is not packed.
    pub ending: bool,
}

impl Compression {
    /// The data of a received frame.
    pub(super) fn received<'a>(&mut self, frame: &'a [u8]) -> Cow<'a, [u8]> {
        if !self.on && !self.ending {
            return Cow::Borrowed(frame);
        }
        match unpack(frame) {
            Some(data) => Cow::Owned(data),
            None => {
                self.ending = false;
                Cow::Borrowed(frame)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_code_starts_another() {
        for pair in BY_CODE.windows(2) {
            let ((a, len, _), (b, ..)) = (pair[0], pair[1]);
            assert!(u32::from(a) + (1 << (16 - len)) <= u32::from(b), "{a:x} {b:x}");
        }
        // bits without a character
        assert_eq!(unpack(&[0, 0x9f, 0xe4]), None);
        assert_eq!(unpack(&[0, 0xaa, 0xc4]), None);
    }

    #[test]
    fn known_frames() {
        // blank = 110, "e" = 010: one byte for two characters
        assert_eq!(pack(b"e e"), [2, 0b0101_1001, 0]);
        assert_eq!(unpack(&[2, 0b0101_1001, 0]), Some(b"e e".to_vec()));
        // not shorter: as it is
        assert_eq!(pack(b"e"), [255, b'e']);
        assert_eq!(pack(&[0, 1, 2]), [255, 0, 1, 2]);
        assert_eq!(unpack(&[255, 0, 1, 2]), Some(vec![0, 1, 2]));
        // the longest frame fits an I field of 256 bytes
        assert_eq!(pack(&[0; MAX_CHARS]).len(), 256);
        assert_eq!(pack(&[b'e'; MAX_CHARS]).len(), 1 + (255 * 3usize).div_ceil(8));
    }

    #[test]
    fn everything_comes_back() {
        let all: Vec<u8> = (0..=255).collect();
        for c in &all {
            // (blanks make it worth packing)
            let mut text = vec![b' '; 12];
            text.insert(5, *c);
            let frame = pack(&text);
            assert!(frame.len() < text.len(), "{c}");
            assert_eq!(unpack(&frame), Some(text), "{c}");
        }
        for n in 1..=MAX_CHARS {
            assert_eq!(unpack(&pack(&all[..n])), Some(all[..n].to_vec()));
        }
        let text = b"Hallo Ulf, der Digi laeuft seit gestern wieder. 73 de DB0ABC\r";
        assert!(pack(text).len() * 4 < text.len() * 3);
    }

    #[test]
    fn plain_text_is_no_packed_frame() {
        for text in [
            &b""[..],
            b"\r",
            b"x",
            b"//COMP 1\r",
            b"\r//COMP 0\r",
            b"DB0ABC> \r",
            b"*** reconnected to DB0ABC\r",
            &[255],
        ] {
            assert_eq!(unpack(text), None, "{text:?}");
        }
        // cut off, or longer than it says
        let frame = pack(b"Hallo Ulf, wie geht es");
        assert_eq!(unpack(&frame[..frame.len() - 1]), None);
        assert_eq!(unpack(&[&frame[..], &[0]].concat()), None);
    }

    #[test]
    fn lines_that_switch() {
        assert_eq!(Switch::read(b"//COMP 1\r"), Some(Switch::Done(true)));
        assert_eq!(Switch::read(b"//comp  0 \r\n"), Some(Switch::Done(false)));
        assert_eq!(Switch::read(b"//Comp on"), Some(Switch::Ask(true)));
        assert_eq!(Switch::read(b"//COMP OFF\r"), Some(Switch::Ask(false)));
        for line in [&b"//COMP\r"[..], b"//COMP1\r", b"//COMP 2\r", b"//COMP 1 x\r", b"x //COMP 1"]
        {
            assert_eq!(Switch::read(line), None);
        }
        assert_eq!(Switch::done_in(b"\r//COMP 1\rabc\r"), Some((10, true)));
        assert_eq!(Switch::done_in(b"//COMP on\r//COMP 0"), None);
    }
}
