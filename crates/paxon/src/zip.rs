//! A ZIP archive with one file, for the send dialog: made in memory, deflated.

use std::io::Write;

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use jiff::civil::DateTime;

/// The largest file packed: it is done in memory, and what is larger takes days on the air
/// either way.
pub const MAX_SIZE: u64 = 64 * 1024 * 1024;

/// Names are UTF-8 (bit 11 of the flags).
const UTF8: u16 = 1 << 11;
const DEFLATE: u16 = 8;
/// "Version needed": 2.0, deflate.
const VERSION: u16 = 20;

/// The archive of the file `name` with the contents `data`, last changed at `time`; None if
/// it is not smaller than the file.
pub fn pack(name: &str, data: &[u8], time: DateTime) -> Option<Vec<u8>> {
    let size = u32::try_from(data.len()).ok()?;
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(data).ok()?;
    let packed = encoder.finish().ok()?;
    let mut crc = Crc::new();
    crc.update(data);
    let (time, date) = dos_time(time);
    let name_len = u16::try_from(name.len()).ok()?;
    // what the local header and the directory entry have in common
    let mut common = Vec::with_capacity(26);
    for v in [VERSION, UTF8, DEFLATE, time, date] {
        common.extend(v.to_le_bytes());
    }
    for v in [crc.sum(), u32::try_from(packed.len()).ok()?, size] {
        common.extend(v.to_le_bytes());
    }
    common.extend(name_len.to_le_bytes());
    // no extra field
    common.extend([0; 2]);

    let mut zip = Vec::with_capacity(packed.len() + 2 * name.len() + 98);
    zip.extend(b"PK\x03\x04");
    zip.extend(&common);
    zip.extend(name.as_bytes());
    zip.extend(&packed);
    let directory = u32::try_from(zip.len()).ok()?;
    zip.extend(b"PK\x01\x02");
    // made by: 2.0, no file attributes of a system
    zip.extend(VERSION.to_le_bytes());
    zip.extend(&common);
    // no comment, disk 0, attributes 0, the local header at 0
    zip.extend([0; 14]);
    zip.extend(name.as_bytes());
    let length = u32::try_from(zip.len()).ok()? - directory;
    zip.extend(b"PK\x05\x06");
    zip.extend([0; 4]);
    for v in [1u16, 1] {
        zip.extend(v.to_le_bytes());
    }
    zip.extend(length.to_le_bytes());
    zip.extend(directory.to_le_bytes());
    zip.extend([0; 2]);
    (zip.len() < data.len()).then_some(zip)
}

/// The time and date of MS-DOS: two seconds exact, from 1980 on.
fn dos_time(t: DateTime) -> (u16, u16) {
    let n = |v: i8| v.unsigned_abs() as u16;
    if t.year() < 1980 {
        return (0, 1 << 5 | 1);
    }
    let year = (t.year() - 1980).min(127) as u16;
    (
        n(t.hour()) << 11 | n(t.minute()) << 5 | (n(t.second()) / 2),
        year << 9 | n(t.month()) << 5 | n(t.day()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn a_file_is_packed_if_that_makes_it_smaller() {
        let data = "Paxon NT\r\n".repeat(500).into_bytes();
        let time = jiff::civil::date(2026, 12, 24).at(14, 35, 11, 0);
        let zip = pack("Grüße.txt", &data, time).unwrap();
        assert!(zip.len() < 250, "{}", zip.len());
        let u16_at = |o: usize| u16::from_le_bytes([zip[o], zip[o + 1]]);
        let u32_at = |o: usize| u32::from_le_bytes(zip[o..o + 4].try_into().unwrap());
        // from the end record to the directory entry to the local header
        let end = zip.len() - 22;
        assert_eq!((&zip[end..end + 4], u16_at(end + 10)), (&b"PK\x05\x06"[..], 1));
        let dir = u32_at(end + 16) as usize;
        assert_eq!(dir + u32_at(end + 12) as usize, end);
        assert_eq!(&zip[dir..dir + 4], b"PK\x01\x02");
        assert_eq!(&zip[dir + 46..end], "Grüße.txt".as_bytes());
        assert_eq!((u32_at(dir + 24) as usize, u32_at(dir + 42)), (data.len(), 0));
        assert_eq!((u16_at(dir + 12), u16_at(dir + 14)), (0x7465, 0x5D98));
        assert_eq!((&zip[..4], &zip[4..30]), (&b"PK\x03\x04"[..], &zip[dir + 6..dir + 32]));
        let start = 30 + "Grüße.txt".len();
        let packed = &zip[start..start + u32_at(18) as usize];
        assert_eq!(start + packed.len(), dir);
        let mut out = Vec::new();
        flate2::read::DeflateDecoder::new(packed).read_to_end(&mut out).unwrap();
        assert!(out == data);
        let mut crc = Crc::new();
        crc.update(&data);
        assert_eq!(u32_at(14), crc.sum());

        // random bytes get no smaller
        let noise: Vec<u8> =
            (0..4000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        assert!(pack("x", &noise[..64], time).is_none());
        assert!(pack("x", b"", time).is_none());
    }
}
