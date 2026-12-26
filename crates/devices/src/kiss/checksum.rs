//! The checksums of KISS data frames between computer and TNC (KISS itself has none, a byte
//! lost or changed on the line goes unnoticed): SMACK and the FlexNet CRC (RMNC KISS). Both go
//! over the type byte, which announces them, and the frame, before the escaping. Parameters
//! never carry one.

use crate::KissChecksum;

/// The mark of SMACK in the type byte.
pub const SMACK: u8 = 0x80;
/// The mark of the FlexNet CRC in the type byte.
pub const RMNC: u8 = 0x20;

/// The mark of `checksum` in the type byte; 0 for none.
pub fn mark(checksum: KissChecksum) -> u8 {
    match checksum {
        KissChecksum::None => 0,
        KissChecksum::Smack => SMACK,
        KissChecksum::Rmnc => RMNC,
    }
}

/// Appends `checksum` over `data` (type byte and frame).
pub fn append(checksum: KissChecksum, data: &mut Vec<u8>) {
    match checksum {
        KissChecksum::None => {}
        KissChecksum::Smack => data.extend_from_slice(&smack_crc(data).to_le_bytes()),
        KissChecksum::Rmnc => data.extend_from_slice(&flex_crc(data).to_be_bytes()),
    }
}

/// Whether `data` (type byte, frame and checksum) came whole.
pub fn fits(checksum: KissChecksum, data: &[u8]) -> bool {
    match checksum {
        KissChecksum::None => true,
        KissChecksum::Smack => data.len() > 2 && smack_crc(data) == 0,
        KissChecksum::Rmnc => data.len() > 2 && flex_crc(data) == FLEX_CHECK,
    }
}

/// The CRC-16 of SMACK, from 0. Sent low byte first; over data and CRC it gives 0.
pub fn smack_crc(data: &[u8]) -> u16 {
    crc16(0, data)
}

/// The CRC-16 with the polynomial 0xA001, reflected, going on from `start`.
pub fn crc16(start: u16, data: &[u8]) -> u16 {
    data.iter().fold(start, |crc, &b| {
        (0..8).fold(crc ^ u16::from(b), |c, _| if c & 1 != 0 { c >> 1 ^ 0xA001 } else { c >> 1 })
    })
}

/// The table of the FlexNet CRC: for each byte 0x0F87 and the constants of its set bits.
const FLEX_TABLE: [u16; 256] = {
    const BITS: [u16; 8] = [0x1189, 0x2312, 0x4624, 0x8C48, 0x1081, 0x2102, 0x4204, 0x8408];
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut v = 0x0F87;
        let mut bit = 0;
        while bit < 8 {
            if i >> bit & 1 == 1 {
                v ^= BITS[bit];
            }
            bit += 1;
        }
        table[i] = v;
        i += 1;
    }
    table
};

/// The FlexNet CRC (RMNC KISS) of `data`, as Linux's `mkiss` computes it. Sent high byte
/// first after the data; over data and CRC it gives [`FLEX_CHECK`].
pub fn flex_crc(data: &[u8]) -> u16 {
    data.iter()
        .fold(0xFFFF, |crc: u16, &b| (crc << 8) ^ FLEX_TABLE[((crc >> 8) as u8 ^ b) as usize])
}

/// [`flex_crc`] of a frame with its CRC.
pub const FLEX_CHECK: u16 = 0x7070;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flexnet_crc_is_that_of_mkiss() {
        assert_eq!(FLEX_TABLE[..4], [0x0F87, 0x1E0E, 0x2C95, 0x3D1C]);
        assert_eq!(FLEX_TABLE[8..12], [0x83CF, 0x9246, 0xA0DD, 0xB154]);
        assert_eq!(FLEX_TABLE[16..20], [0x1F06, 0x0E8F, 0x3C14, 0x2D9D]);
    }

    /// The check value of CRC-16/ARC in the usual catalogues.
    #[test]
    fn the_smack_crc_is_crc_16() {
        assert_eq!(smack_crc(b"123456789"), 0xBB3D);
    }
}
