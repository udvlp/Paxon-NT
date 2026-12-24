//! ZIP archives, made and read in memory: a file packed for the send dialog, backups.

use std::collections::BTreeMap;
use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use jiff::civil::DateTime;

/// The largest file the send dialog packs: it is done in memory, and what is larger takes days on the air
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
    let mut w = Writer::new(time);
    w.add(name, data)?;
    let zip = w.finish()?;
    (zip.len() < data.len()).then_some(zip)
}

/// Makes an archive in memory; None: a file, or all of them, are too large for it.
pub struct Writer {
    zip: Vec<u8>,
    directory: Vec<u8>,
    count: u16,
    /// When the files were changed last.
    time: (u16, u16),
}

impl Writer {
    pub fn new(time: DateTime) -> Writer {
        Writer { zip: Vec::new(), directory: Vec::new(), count: 0, time: dos_time(time) }
    }

    /// Adds the file `name` (folders with `/`).
    pub fn add(&mut self, name: &str, data: &[u8]) -> Option<()> {
        let size = u32::try_from(data.len()).ok()?;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
        encoder.write_all(data).ok()?;
        let packed = encoder.finish().ok()?;
        let mut crc = Crc::new();
        crc.update(data);
        let (time, date) = self.time;
        let name_len = u16::try_from(name.len()).ok()?;
        let at = u32::try_from(self.zip.len()).ok()?;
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

        self.count = self.count.checked_add(1)?;
        self.zip.extend(b"PK\x03\x04");
        self.zip.extend(&common);
        self.zip.extend(name.as_bytes());
        self.zip.extend(&packed);
        self.directory.extend(b"PK\x01\x02");
        // made by: 2.0, no file attributes of a system
        self.directory.extend(VERSION.to_le_bytes());
        self.directory.extend(&common);
        // no comment, disk 0, attributes 0
        self.directory.extend([0; 10]);
        self.directory.extend(at.to_le_bytes());
        self.directory.extend(name.as_bytes());
        Some(())
    }

    pub fn finish(mut self) -> Option<Vec<u8>> {
        let at = u32::try_from(self.zip.len()).ok()?;
        let length = u32::try_from(self.directory.len()).ok()?;
        self.zip.extend(&self.directory);
        self.zip.extend(b"PK\x05\x06");
        self.zip.extend([0; 4]);
        for v in [self.count, self.count] {
            self.zip.extend(v.to_le_bytes());
        }
        self.zip.extend(length.to_le_bytes());
        self.zip.extend(at.to_le_bytes());
        self.zip.extend([0; 2]);
        Some(self.zip)
    }
}

/// The files of the archive `zip` by name, `limit` bytes together at most; Err: why it cannot
/// be read. Folders are passed over; a name that leads out of a folder is an error.
pub fn unpack(zip: &[u8], limit: usize) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let bad = || "no ZIP archive, or a damaged one".to_string();
    // the end record: at the end, but for a comment
    let from = zip.len().saturating_sub(22 + 0xFFFF);
    let end = (from..zip.len().saturating_sub(21))
        .rev()
        .find(|&i| zip[i..].starts_with(b"PK\x05\x06"))
        .ok_or_else(bad)?;
    let u16_at = |i: usize| -> Option<usize> {
        Some(usize::from(u16::from_le_bytes(zip.get(i..i + 2)?.try_into().ok()?)))
    };
    let u32_at =
        |i: usize| -> Option<u32> { Some(u32::from_le_bytes(zip.get(i..i + 4)?.try_into().ok()?)) };
    let mut files = BTreeMap::new();
    let mut left = limit;
    let mut at = u32_at(end + 16).ok_or_else(bad)? as usize;
    for _ in 0..u16_at(end + 10).ok_or_else(bad)? {
        // an entry of the directory, and what it says of its file
        let entry = || {
            let sizes = (u32_at(at + 20)? as usize, u32_at(at + 24)? as usize);
            let (name, extra, comment) = (u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?);
            let text = std::str::from_utf8(zip.get(at + 46..at + 46 + name)?).ok()?;
            let local = u32_at(at + 42)? as usize;
            zip.get(local..)?.starts_with(b"PK\x03\x04").then_some(())?;
            let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
            let packed = zip.get(start..start.checked_add(sizes.0)?)?;
            let next = at + 46 + name + extra + comment;
            Some((text, u16_at(at + 10)?, u32_at(at + 16)?, sizes.1, packed, next))
        };
        if !zip.get(at..).is_some_and(|z| z.starts_with(b"PK\x01\x02")) {
            return Err(bad());
        }
        let (name, method, crc, size, packed, next) = entry().ok_or_else(bad)?;
        at = next;
        if name.ends_with('/') {
            continue;
        }
        let inside = |p: &str| !p.is_empty() && p != "." && p != ".." && !p.contains(['\\', ':']);
        if !name.split('/').all(inside) {
            return Err(format!("not a name for a file in the archive: {name}"));
        }
        left = left.checked_sub(size).ok_or("the archive is too large")?;
        let mut data = Vec::new();
        match method {
            0 => data.extend_from_slice(packed),
            8 => {
                // (one byte more than told would be read if there is one)
                let mut from = DeflateDecoder::new(packed).take(size as u64 + 1);
                from.read_to_end(&mut data).map_err(|_| bad())?;
            }
            _ => return Err(format!("{name}: packed in a way not known here")),
        }
        let mut sum = Crc::new();
        sum.update(&data);
        if data.len() != size || sum.sum() != crc {
            return Err(format!("{name}: damaged"));
        }
        files.insert(name.to_string(), data);
    }
    Ok(files)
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

    #[test]
    fn archives_there_and_back() {
        let time = jiff::civil::date(2026, 12, 24).at(14, 35, 11, 0);
        let mut w = Writer::new(time);
        let noise: Vec<u8> =
            (0..9000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        w.add("a/Grüße.txt", "Paxon ".repeat(99).as_bytes()).unwrap();
        w.add("b", &noise).unwrap();
        w.add("leer", b"").unwrap();
        let mut zip = w.finish().unwrap();
        let files = unpack(&zip, 1 << 20).unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), ["a/Grüße.txt", "b", "leer"]);
        assert!(files["b"] == noise && files["leer"].is_empty());
        assert_eq!(files["a/Grüße.txt"].len(), 6 * 99);
        assert!(unpack(&zip, 9000).is_err(), "more than allowed");
        // damaged: an error or the same files, never a panic
        let n = zip.len();
        for i in (0..700).chain(n - 400..n) {
            let old = zip[i];
            zip[i] = old.wrapping_add(1 + (i % 7) as u8);
            if let Ok(f) = unpack(&zip, 1 << 20) {
                assert!(f.values().all(|v| files.values().any(|w| v == w)), "byte {i}");
            }
            zip[i] = old;
        }
        for n in [0, 10, 22, zip.len() - 1] {
            assert!(unpack(&zip[..n], 1 << 20).is_err());
        }
    }

    /// No file outside the folder an archive is unpacked into.
    #[test]
    fn names_stay_inside() {
        for name in ["../x", "a/../../x", "/x", "C:x", "a\\x", "a//x", "."] {
            let mut w = Writer::new(jiff::civil::date(2026, 12, 24).at(0, 0, 0, 0));
            w.add(name, b"x").unwrap();
            assert!(unpack(&w.finish().unwrap(), 99).is_err(), "{name}");
        }
    }
}
