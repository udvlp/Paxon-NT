//! Checksums: the CRC-16 Paxon uses for Didadit, AutoBin and BinSplit headers, and
//! the CRC-32 of BinSplit parts.

const fn crc16_table() -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const fn crc32_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static CRC16_TAB: [u16; 256] = crc16_table();
static CRC32_TAB: [u32; 256] = crc32_table();

/// CRC-16: CCITT polynomial in the shift register form (the data byte enters the low
/// byte, no augmentation). Start with 0. Equals CRC-16/XMODEM of the data without its last two
/// bytes followed by them, i.e. `crc16(m ++ [0, 0]) == xmodem(m)`.
pub fn crc16(data: &[u8], mut crc: u16) -> u16 {
    for &b in data {
        crc = (crc << 8) ^ u16::from(b) ^ CRC16_TAB[usize::from(crc >> 8)];
    }
    crc
}

/// CRC-32 of one byte: reflected CRC-32 (zip). Start with 0xFFFF_FFFF, invert at the end.
pub fn crc32_byte(b: u8, crc: u32) -> u32 {
    CRC32_TAB[((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8)
}

/// Continues a CRC-32 over `data` (no inversion).
pub fn crc32_update(data: &[u8], mut crc: u32) -> u32 {
    for &b in data {
        crc = crc32_byte(b, crc);
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_crcu() {
        // Spot checks of the table.
        assert_eq!(CRC16_TAB[1], 0x1021);
        assert_eq!(CRC16_TAB[0x10], 0x1231);
        assert_eq!(CRC16_TAB[255], 0x1ef0);
        assert_eq!(CRC32_TAB[1], 0x7707_3096);
        assert_eq!(CRC32_TAB[255], 0x2d02_ef8d);
    }

    #[test]
    fn crc16_known_answers() {
        // Shift register form over the message plus two zero bytes is CRC-16/XMODEM.
        assert_eq!(crc16(b"123456789\0\0", 0), 0x31C3);
        assert_eq!(crc16(b"", 0), 0);
        // Without augmentation the first two bytes pass unchanged.
        assert_eq!(crc16(b"AB", 0), 0x4142);
        // Incremental use as in AutoBin (blockwise).
        let whole = crc16(b"Hello, Packet Radio!", 0);
        let part = crc16(b"Radio!", crc16(b"Hello, Packet ", 0));
        assert_eq!(whole, part);
    }

    #[test]
    fn crc32_known_answer() {
        assert_eq!(!crc32_update(b"123456789", 0xFFFF_FFFF), 0xCBF4_3926);
    }
}
