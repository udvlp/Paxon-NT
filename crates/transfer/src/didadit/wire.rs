//! Blocks on the wire: constants, framing, CRC, error texts.

use crate::common::*;

pub const FEND: u8 = 0xC0;
pub const FESC: u8 = 0xDB;
pub const TFEND: u8 = 0xDC;
pub const TFESC: u8 = 0xDD;

pub const BLOCK_INFO: u16 = 1;
pub const BLOCK_START: u16 = 2;
pub const BLOCK_ERR: u16 = 3;
pub const BLOCK_DATA: u16 = 4;
pub const BLOCK_FIN: u16 = 5;
pub const BLOCK_REQ: u16 = 6;
pub const BLOCK_FINACK: u16 = 7;
pub const BLOCK_ECHOREQ: u16 = 9;
pub const BLOCK_ECHOREP: u16 = 10;
pub const BLOCK_ABORT: u16 = 11;
pub const BLOCK_CHAT: u16 = 12;

pub const VERSION: &str = "0.9.1";
pub const FEATURE_CHAT: &str = "CHAT";
pub const DEFAULT_BLOCKSIZE: usize = 1750;
/// The block sizes a station may ask for.
pub(super) const MIN_BLOCKSIZE: usize = 256;
pub(super) const MAX_BLOCKSIZE: usize = 16384;
/// How many blocks beyond the highest byte received a DATA block may reach (TR-2 (b)).
pub(super) const RECEIVE_WINDOW: usize = 64;

/// Header line that starts a Didadit transfer.
pub const HEADER: &[u8] = b"#DIDADIT#";

/// A frame is at most twice the maximum block size (16384) plus header; data without FEND
/// beyond this limit is discarded.
pub(super) const MAX_RECEIVE_BUFFER: usize = 4 * 16384;

pub type Md5Digest = [u8; 16];

/// The block types sent with the MD5. By the specification ABORT has none, but OpenBCM reads
/// one there too and passes over a block that is too short for it; nobody reads the data of an
/// ABORT, so it does no harm elsewhere. Received, an ABORT counts with and without it.
fn has_md5(id: u16) -> bool {
    matches!(id, BLOCK_ERR | BLOCK_DATA | BLOCK_FIN | BLOCK_REQ | BLOCK_FINACK | BLOCK_ABORT)
}

/// A block: id, MD5 (for the block types that carry it), data and CRC, escaped and framed
/// by FEND.
pub fn encode_block(id: u16, md5: &Md5Digest, data: &[u8]) -> Vec<u8> {
    let mut block = id.to_le_bytes().to_vec();
    if has_md5(id) {
        block.extend_from_slice(md5);
    }
    block.extend_from_slice(data);
    let crc = crate::crc::crc16(&block, 0);
    block.extend_from_slice(&crc.to_le_bytes());
    let mut out = Vec::with_capacity(block.len() + 8);
    out.push(FEND);
    for b in block {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            b => out.push(b),
        }
    }
    out.push(FEND);
    out
}

/// A decoded block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: u16,
    /// Zero for block types without MD5.
    pub md5: Md5Digest,
    pub data: Vec<u8>,
}

/// Decodes the bytes between two FENDs. `None` for a bad escape, a wrong CRC or a block
/// too short.
pub fn decode_block(frame: &[u8]) -> Option<Block> {
    if frame.len() < 4 {
        return None;
    }
    let mut s = Vec::with_capacity(frame.len());
    let mut i = 0;
    while i < frame.len() {
        let c = frame[i];
        if c == FESC {
            i += 1;
            match *frame.get(i)? {
                TFEND => s.push(FEND),
                TFESC => s.push(FESC),
                _ => return None,
            }
        } else {
            s.push(c);
        }
        i += 1;
    }
    if s.len() < 4 {
        return None;
    }
    let crc = u16::from_le_bytes([s[s.len() - 2], s[s.len() - 1]]);
    s.truncate(s.len() - 2);
    if crate::crc::crc16(&s, 0) != crc {
        return None;
    }
    let id = u16::from_le_bytes([s[0], s[1]]);
    let mut md5 = [0u8; 16];
    let short_abort = id == BLOCK_ABORT && s.len() < 2 + 16;
    let data = if has_md5(id) && !short_abort {
        if s.len() < 2 + 16 {
            return None;
        }
        md5.copy_from_slice(&s[2..18]);
        s[18..].to_vec()
    } else {
        s[2..].to_vec()
    };
    Some(Block { id, md5, data })
}

/// An error message: `nnn text`.
pub fn error_string(no: u32, arg: &str) -> String {
    let text = match no {
        100 => format!("Unexpected block type ({arg})"),
        101 => format!("REQ block with data out of range ({arg})"),
        102 => "MD5 validation error".into(),
        103 => "PARTMD5 format error".into(),
        104 => "Invalid offset/blocksize".into(),
        150 => format!("Block type not implemented ({arg})"),
        200 => "Illegal line in INFO block".into(),
        201 => "Illegal line in START block".into(),
        202 => "INFO block without MD5 info".into(),
        203 => "Empty file or missing size info in INFO block".into(),
        204 => "INFO block without BLOCKSIZE info".into(),
        205 => "INFO block without FILENAME info".into(),
        206 => "Block corrupt".into(),
        208 => "Compression type not supported".into(),
        300 => "Could not create file".into(),
        _ => "Unknown Error".into(),
    };
    format!("{no:03} {text}")
}

/// MD5ToString: 32 upper case hex digits.
pub fn md5_to_string(md5: &Md5Digest) -> String {
    md5.iter().map(|b| format!("{b:02X}")).collect()
}

pub(super) fn string_to_md5(s: &str) -> Option<Md5Digest> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut d = [0u8; 16];
    for (i, b) in d.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(d)
}

/// Splits a block into packets of [`PACK_LEN`].
pub(super) fn send_block(out: &mut Output, id: u16, md5: &Md5Digest, data: &[u8]) {
    for chunk in encode_block(id, md5, data).chunks(PACK_LEN) {
        out.send(chunk.to_vec());
    }
}

/// An ERR block with a code below x50 is fatal (SendError).
pub(super) fn error_is_fatal(no: u32) -> bool {
    no % 100 < 50
}

/// Error code at the start of an ERR block; -1 if none.
pub(super) fn err_code(data: &[u8]) -> i32 {
    let end = data.iter().position(|&b| b == b' ').unwrap_or(data.len());
    str_to_int_def(&ansi(&data[..end]), -1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_round_trip_with_escapes() {
        let md5 = [0xC0u8; 16];
        let data = [0xC0, 0xDB, 1, 2, 0xDC, 0xDD];
        let enc = encode_block(BLOCK_DATA, &md5, &data);
        assert_eq!(enc[0], FEND);
        assert_eq!(*enc.last().unwrap(), FEND);
        assert!(!enc[1..enc.len() - 1].contains(&FEND));
        let b = decode_block(&enc[1..enc.len() - 1]).unwrap();
        assert_eq!(b, Block { id: BLOCK_DATA, md5, data: data.to_vec() });
        // A flipped bit fails the CRC.
        let mut bad = enc[1..enc.len() - 1].to_vec();
        bad[3] ^= 1;
        assert!(decode_block(&bad).is_none());
    }

    #[test]
    fn block_known_answer() {
        // CHAT without data: id 12 LE, CRC-16 of [0x0C, 0x00] in shift register form.
        let enc = encode_block(BLOCK_CHAT, &[0; 16], b"");
        let crc = crate::crc::crc16(&[0x0C, 0x00], 0);
        assert_eq!(crc, 0x0C00);
        assert_eq!(enc, vec![FEND, 0x0C, 0x00, 0x00, 0x0C, FEND]);
        // INFO without MD5, START likewise.
        let b = decode_block(&encode_block(BLOCK_START, &[7; 16], b"OFFSET=0\r")[1..]).is_none();
        assert!(b, "trailing FEND is not part of the frame");
    }

    /// ABORT goes out with the MD5 and is understood without it, as other programs send it.
    #[test]
    fn abort_with_and_without_md5() {
        let enc = encode_block(BLOCK_ABORT, &[7; 16], b"");
        assert_eq!(enc[..19], [&[FEND, 11, 0][..], &[7; 16]].concat());
        assert_eq!(enc.len(), 1 + 2 + 16 + 2 + 1);
        let b = decode_block(&enc[1..enc.len() - 1]).unwrap();
        assert_eq!(b, Block { id: BLOCK_ABORT, md5: [7; 16], data: Vec::new() });
        // id 11 and the CRC only
        let b = decode_block(&[0x0B, 0x00, 0x00, 0x0B]).unwrap();
        assert_eq!(b, Block { id: BLOCK_ABORT, md5: [0; 16], data: Vec::new() });
    }

    #[test]
    fn errors() {
        assert_eq!(
            error_string(101, "offset 5, length 0"),
            "101 REQ block with data out of range (offset 5, length 0)"
        );
        assert_eq!(error_string(300, ""), "300 Could not create file");
        // an unknown block names its type
        assert_eq!(error_string(150, "8"), "150 Block type not implemented (8)");
        assert!(error_is_fatal(202) && error_is_fatal(300) && !error_is_fatal(150));
        assert_eq!(err_code(b"102 MD5 validation error"), 102);
        assert_eq!(err_code(b"x"), -1);
    }
}
