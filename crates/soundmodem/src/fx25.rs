//! FX.25 (Stensat Group, 2006): an AX.25 frame with Reed-Solomon check bytes, readable by
//! receivers that know only AX.25. A 64-bit correlation tag names the code; the code block
//! after it holds the frame as HDLC sends it (flag, the stuffed bits with the FCS, flags up to
//! the end of the data part), then the check bytes. Tag and code block go least significant
//! bit first through NRZI like the rest of the transmission.
//!
//! The tags and their codes are those of the FX.25 specification; the codes have the roots
//! α^1 .. α^n ([`crate::rs`]). The sender picks the smallest block that holds the frame, with
//! more check bytes for the middle sizes; a frame longer than 239 bytes goes as plain AX.25.
//!
//! A block shorter than 255 bytes is the full code with zeros that are not sent. They lie
//! between the data and the check bytes, as Dire Wolf has them. Paxon NT up to 4.0.4047 had
//! them in front of the data: such blocks are corrected too.

use crate::decoders::Found;
use crate::hdlc::{self, Deframer, End};
use crate::rs::Code;

/// A correlation tag: its value, the data bytes and the check bytes of its code block.
#[derive(Debug, Clone, Copy)]
struct Tag {
    value: u64,
    data: usize,
    check: usize,
}

const TAGS: [Tag; 11] = [
    Tag { value: 0xB74D_B7DF_8A53_2F3E, data: 239, check: 16 },
    Tag { value: 0x26FF_60A6_00CC_8FDE, data: 128, check: 16 },
    Tag { value: 0xC7DC_0508_F3D9_B09E, data: 64, check: 16 },
    Tag { value: 0x8F05_6EB4_3696_60EE, data: 32, check: 16 },
    Tag { value: 0x6E26_0B1A_C583_5FAE, data: 223, check: 32 },
    Tag { value: 0xFF94_DC63_4F1C_FF4E, data: 128, check: 32 },
    Tag { value: 0x1EB7_B9CD_BC09_C00E, data: 64, check: 32 },
    Tag { value: 0xDBF8_69BD_2DBB_1776, data: 32, check: 32 },
    Tag { value: 0x3ADB_0C13_DEAE_2836, data: 191, check: 64 },
    Tag { value: 0xAB69_DB6A_5431_88D6, data: 128, check: 64 },
    Tag { value: 0x4A4A_BEC4_A724_B796, data: 64, check: 64 },
];

/// The tags the sender uses, by the room the frame needs: 32, 64, 128 (32 check bytes), 191
/// (64), 223 (32), 239 (16) data bytes; as other FX.25 senders choose them.
const SEND_ORDER: [usize; 6] = [3, 2, 5, 8, 4, 0];

/// Bits of a received tag that may differ from the true one.
const TAG_TOLERANCE: u32 = 8;

const FLAG: u8 = 0x7E;

/// The bits of a frame (AX.25 without FCS) as FX.25 sends it, before NRZI: the tag, then the
/// code block; None if the frame does not fit into the largest block.
pub(crate) fn encode(frame: &[u8]) -> Option<Vec<bool>> {
    // the HDLC bits: flag, stuffed frame and FCS, flag
    let hdlc = hdlc::encode(&[frame.to_vec()], 1, 0);
    let bytes = hdlc.len().div_ceil(8);
    let tag = SEND_ORDER.iter().map(|&i| TAGS[i]).find(|t| t.data >= bytes)?;
    // flags after the frame up to the end of the data part, bit by bit
    let mut bits = hdlc;
    let mut k = 0;
    while bits.len() < tag.data * 8 {
        bits.push(FLAG >> (k % 8) & 1 == 1);
        k += 1;
    }
    let data: Vec<u8> =
        bits.chunks(8).map(|c| c.iter().rev().fold(0u8, |b, &x| b << 1 | u8::from(x))).collect();
    let check = Code::new(tag.check, 1).encode(&with_zeros(&data, tag));
    let mut out: Vec<bool> = (0..64).map(|i| tag.value >> i & 1 == 1).collect();
    for b in data.iter().chain(&check) {
        out.extend((0..8).map(|i| b >> i & 1 == 1));
    }
    Some(out)
}

/// Finds FX.25 code blocks in the bits from the air (after NRZI) and returns the frames in
/// them whose FCS fits.
#[derive(Debug, Clone, Default)]
pub(crate) struct Receiver {
    /// The last 64 bits, the newest highest (as the tag arrives, least significant first).
    shift: u64,
    /// A code block being collected: the tag's index, the bytes so far, the bits of the next.
    block: Option<(usize, Vec<u8>, u8, u32)>,
}

impl Receiver {
    /// The next bit; a frame when it completes a code block that holds one.
    pub(crate) fn push(&mut self, bit: bool) -> Option<Found> {
        if let Some((tag, bytes, byte, nbits)) = &mut self.block {
            *byte |= u8::from(bit) << *nbits;
            *nbits += 1;
            if *nbits < 8 {
                return None;
            }
            bytes.push(*byte);
            (*byte, *nbits) = (0, 0);
            let t = TAGS[*tag];
            if bytes.len() < t.data + t.check {
                return None;
            }
            let block = std::mem::take(bytes);
            self.block = None;
            self.shift = 0;
            return extract(&block, t);
        }
        self.shift = self.shift >> 1 | u64::from(bit) << 63;
        let found = TAGS.iter().position(|t| (t.value ^ self.shift).count_ones() <= TAG_TOLERANCE);
        if let Some(i) = found {
            self.block = Some((i, Vec::with_capacity(255), 0, 0));
        }
        None
    }

    pub(crate) fn reset(&mut self) {
        *self = Receiver::default();
    }
}

/// The data of a block followed by the zeros that are not sent.
fn with_zeros(data: &[u8], tag: Tag) -> Vec<u8> {
    let mut full = data.to_vec();
    full.resize(255 - tag.check, 0);
    full
}

/// The frame in a received code block, corrected.
fn extract(block: &[u8], tag: Tag) -> Option<Found> {
    let code = Code::new(tag.check, 1);
    let (data, check) = block.split_at(tag.data);
    let mut full = with_zeros(data, tag);
    full.extend_from_slice(check);
    // a "corrected" zero: more bytes were wrong than the code can correct
    let zeros = tag.data..255 - tag.check;
    if let Ok(corrected) = code.decode(&mut full)
        && full[zeros].iter().all(|&b| b == 0)
        && let Some(found) = frame_in(&full[..tag.data], tag, corrected)
    {
        return Some(found);
    }
    // from an older Paxon NT
    let mut block = block.to_vec();
    let corrected = code.decode(&mut block).ok()?;
    frame_in(&block[..tag.data], tag, corrected)
}

/// The frame in the data of a block with `corrected` bytes corrected, see [`extract`].
fn frame_in(data: &[u8], tag: Tag, corrected: usize) -> Option<Found> {
    let mut d = Deframer::default();
    let bits = data.iter().flat_map(|b| (0..8).map(move |i| b >> i & 1 == 1));
    let (i, frame, bits) = bits.enumerate().find_map(|(i, bit)| match d.feed(bit)? {
        End::Frame(f, bits) => Some((i, f, bits)),
        End::Damaged(_) => None,
    })?;
    let lag = ((tag.data + tag.check) * 8 - i - 1) as u32;
    Some(Found::Frame { frame, corrected, bits, lag })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|h| u8::from_str_radix(h, 16).expect("hex")).collect()
    }

    /// A code block of tag 0x01 received from the satellite CASTOR, as published with its
    /// corrections in "AX.25 + FEC = FX.25" (J. Langner, 2019): wrong in bytes 15, 137, 138
    /// and the last four.
    const CASTOR_3: &str = "
        7e 86 a2 40 40 40 40 60 96 88 68 90 84 9e 62 98
        8a 98 8a 9a 40 61 03 f0 a5 b2 a6 40 64 62 6a 60
        62 60 40 6c 6a 6a 66 6a 40 60 40 66 60 40 60 40
        cc cc cc ca 40 60 6a 66 70 40 cc cc cc ca 40 60
        68 c8 60 40 cc cc cc ca 40 60 6c c6 60 40 cc ca
        72 68 40 62 64 ca 60 40 cc cc cc ca 40 60 cc 72
        70 40 cc cc c8 6c 40 62 62 64 60 40 62 66 5c 6c
        40 6a 5c 60 40 62 60 5c 72 40 40 5c 68 6a 40 60
        5c 6e 6e 40 60 5c 6e 6c 40 e2 6f 5c 66 72 40 62
        68 5c 6a 62 40 62 68 5c 6a 62 40 68 40 66 6a 40
        64 62 40 40 7a 4d fd fc fc fc fc fc fc fc fc fc
        fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc
        fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc
        fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc
        fc fc fc fc fc fc fc fc fc fc fc fc fc fc fc d8
        2c 13 12 bb dc 55 b7 d3 4e a7 c0 c7 4b 06 e0";

    /// The frame in it, with its FCS.
    const CASTOR_3_FRAME: &str = "
        86 a2 40 40 40 40 60 96 88 68 90 84 9e 62 a8 8a
        98 8a 9a 40 61 03 f0 53 59 53 20 32 31 35 30 31
        30 20 36 35 35 33 35 20 30 20 33 30 20 30 20 66
        66 66 65 20 30 35 33 38 20 66 66 66 65 20 30 34
        64 30 20 66 66 66 65 20 30 36 63 30 20 66 65 39
        34 20 31 32 65 30 20 66 66 66 65 20 30 66 39 38
        20 66 66 64 36 20 31 31 32 30 20 31 33 2e 36 20
        35 2e 30 20 31 30 2e 39 20 20 2e 34 35 20 30 2e
        37 37 20 30 2e 37 36 20 31 37 2e 33 39 20 31 34
        2e 35 31 20 31 34 2e 35 31 20 34 20 33 35 20 32
        31 20 20 bd a6";

    /// Another block of the same recording, wrong only in its last four bytes.
    const CASTOR_1: &str = "
        7e 86 a2 40 40 40 40 60 96 88 68 90 84 9e 62 a8
        8a 98 8a 9a 40 61 03 f0 a5 b2 a6 40 64 62 68 72
        6a 60 40 6c 6a 6a 66 6a 40 60 40 66 60 40 60 40
        cc cc cc ca 40 60 6a 6c 60 40 cc cc cc ca 40 60
        6a 66 60 40 cc cc cc ca 40 60 6c c8 60 40 cc ca
        72 72 40 62 62 c6 70 40 cc cc cc ca 40 60 cc c8
        70 40 cc cc c8 ca 40 62 60 6c 70 40 62 66 5c 6c
        40 6a 5c 60 40 62 60 5c 68 40 40 5c 60 66 40 60
        5c 6c 68 40 60 5c 70 72 40 62 6e 5c 66 72 40 62
        68 5c 6a 62 40 62 68 5c 6a 62 40 6e 40 66 68 40
        62 66 40 40 c0 f5 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9
        f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9
        f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9
        f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9
        f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 f9 a9
        c0 59 2f 10 80 70 88 87 d1 bb 59 ba c1 99 f9";

    #[test]
    fn the_check_bytes_of_a_received_block_are_ours() {
        let block = hex(CASTOR_1);
        assert_eq!(block.len(), 255);
        let check = Code::new(16, 1).encode(&block[..239]);
        // the last four were received wrong
        assert_eq!(check[..12], block[239..251]);
    }

    #[test]
    fn a_damaged_received_block_gives_its_frame() {
        let block = hex(CASTOR_3);
        assert_eq!(block.len(), 255);
        let mut frame = hex(CASTOR_3_FRAME);
        assert!(hdlc::check(&frame));
        frame.truncate(frame.len() - 2);
        assert_eq!(extract(&block, TAGS[0]).and_then(Found::frame), Some(frame));
    }

    /// A UI frame with `n` bytes of text.
    fn frame(n: usize) -> Vec<u8> {
        let mut f = Vec::new();
        for (call, last) in [("APRS", false), ("DG1FAZ", true)] {
            let mut a = [b' ' << 1; 7];
            for (k, c) in call.bytes().enumerate() {
                a[k] = c << 1;
            }
            a[6] = 0x60 | u8::from(last);
            f.extend_from_slice(&a);
        }
        f.extend_from_slice(&[0x03, 0xF0]);
        f.extend((0..n).map(|k| (k * 37 % 256) as u8));
        f
    }

    /// `frame(10)` in the block of 32 data bytes with the check bytes as Dire Wolf computes
    /// them (checked against its transmissions).
    const SHORT: &str = "
        7e 82 a0 a4 a6 40 40 60 88 8e 62 8c 82 b4 61 03
        f0 00 25 4a 6f 94 b9 de 03 28 4d 5b ab 7e 7e 7e
        cb 5e 18 24 30 6e 98 fc 8f d7 76 fb f6 fb 59 84";

    #[test]
    fn a_short_block_is_that_of_dire_wolf() {
        let block = hex(SHORT);
        let bits: Vec<bool> =
            block.iter().flat_map(|b| (0..8).map(move |i| b >> i & 1 == 1)).collect();
        assert_eq!(encode(&frame(10)).expect("fits")[64..], bits);
    }

    #[test]
    fn short_blocks_are_corrected_wherever_the_zeros_lie() {
        for tag in TAGS {
            let f = frame(10);
            let mut data: Vec<u8> = hex(SHORT)[..32].to_vec();
            data.resize(tag.data, FLAG);
            let code = Code::new(tag.check, 1);
            for check in [code.encode(&with_zeros(&data, tag)), code.encode(&data)] {
                let good = [data.clone(), check].concat();
                let damaged = |n: usize| {
                    let mut b = good.clone();
                    (0..n).for_each(|k| b[3 + k * (good.len() - 3) / n] ^= 0x5A);
                    extract(&b, tag).and_then(Found::frame)
                };
                for n in [0, 1, tag.check / 2] {
                    assert_eq!(damaged(n), Some(f.clone()), "{tag:?} {n}");
                }
                assert_eq!(damaged(tag.check / 2 + 1), None, "{tag:?}");
            }
        }
    }

    fn receive(bits: &[bool]) -> Vec<Vec<u8>> {
        let mut r = Receiver::default();
        bits.iter().filter_map(|&b| r.push(b)?.frame()).collect()
    }

    #[test]
    fn frames_of_every_size_come_back_through_errors() {
        for n in [0, 10, 20, 40, 100, 150, 180, 200, 215] {
            let f = frame(n);
            let mut bits: Vec<bool> = (0..40).map(|i| FLAG >> (i % 8) & 1 == 1).collect();
            let start = bits.len();
            bits.extend(encode(&f).expect("fits"));
            // a byte's worth of bits wrong in three places of the code block, two in the tag
            for at in [100, 700, 1300] {
                let at = start + 64 + at.min(bits.len() - start - 80);
                for k in 0..6 {
                    bits[at + k] = !bits[at + k];
                }
            }
            bits[start + 3] = !bits[start + 3];
            bits[start + 40] = !bits[start + 40];
            assert_eq!(receive(&bits), vec![f.clone()], "{n}");
            // and an AX.25 receiver reads it too, without the errors
            let clean = encode(&f).expect("fits");
            let mut d = Deframer::default();
            assert_eq!(clean.iter().filter_map(|&b| d.push(b)).collect::<Vec<_>>(), vec![f]);
        }
    }

    #[test]
    fn a_frame_too_long_for_a_block_is_not_encoded() {
        assert!(encode(&frame(240)).is_none());
    }

    #[test]
    fn the_tags_lie_far_apart() {
        for (i, a) in TAGS.iter().enumerate() {
            for b in &TAGS[i + 1..] {
                assert!((a.value ^ b.value).count_ones() > 2 * TAG_TOLERANCE);
            }
            // nor does a run of flags look like a tag
            for shift in 0..8 {
                let flags =
                    (0..64).fold(0u64, |v, k| v | u64::from(FLAG >> ((k + shift) % 8) & 1) << k);
                assert!((a.value ^ flags).count_ones() > TAG_TOLERANCE);
            }
        }
    }
}
