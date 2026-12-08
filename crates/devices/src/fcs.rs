//! Frame check sequence of AX.25 (HDLC): CRC-16 of X.25, reflected polynomial 0x8408, start
//! 0xFFFF, result inverted. Sent low byte first.

const fn make_table() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u16;
        let mut b = 0;
        while b < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0x8408 } else { c >> 1 };
            b += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

static TABLE: [u16; 256] = make_table();

/// The FCS of `data`.
pub fn fcs(data: &[u8]) -> u16 {
    let mut c: u16 = 0xFFFF;
    for &b in data {
        c = (c >> 8) ^ TABLE[((c ^ b as u16) & 0xFF) as usize];
    }
    c ^ 0xFFFF
}

/// Appends the FCS, low byte first.
pub fn append_fcs(frame: &mut Vec<u8>) {
    let c = fcs(frame);
    frame.push((c & 0xFF) as u8);
    frame.push((c >> 8) as u8);
}

/// True when the last two bytes of `data` are the FCS of the bytes before them.
pub fn check_fcs(data: &[u8]) -> bool {
    if data.len() < 2 {
        return false;
    }
    let (body, tail) = data.split_at(data.len() - 2);
    let c = fcs(body);
    tail[0] == (c & 0xFF) as u8 && tail[1] == (c >> 8) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_value() {
        // CRC-16/X-25 check value
        assert_eq!(fcs(b"123456789"), 0x906E);
        assert_eq!(fcs(b""), 0x0000);
    }

    #[test]
    fn append_and_check() {
        let mut v = b"123456789".to_vec();
        append_fcs(&mut v);
        assert_eq!(&v[9..], &[0x6E, 0x90]);
        assert!(check_fcs(&v));
        v[3] ^= 1;
        assert!(!check_fcs(&v));
        assert!(!check_fcs(&[0x00]));
    }
}
