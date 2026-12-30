//! One part of a file split by Paxon.
//!
//! Layout: header lines separated by LF (`>BS<`, part number hex, part count hex, part size,
//! original size, file name, date, additional data) ending with #0; the CRC-16 of the header
//! (including #0) as 4 hex digits and LF; the data; the CRC-32 accumulated over all parts so far
//! as 8 hex digits and LF; the CRC-32 of this part's data and the accumulated line, 8 hex
//! digits and LF.

use portable::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::common::{ansi, str_to_int_def};
use crate::crc;

const MAX_HEADER_SIZE: usize = 1024;
const MAX_PART_COUNT: i64 = 0xFFFF;
/// The data of a part is read in blocks of this size.
const BLOCK: usize = 64 * 1024;

/// A parsed part file. The file is open only while it is read: a set can have more parts
/// than a process may have files open.
#[derive(Debug)]
pub struct BinSplitPart {
    pub path: PathBuf,
    header: Vec<u8>,
    data_start: u64,
    pub part_number: i64,
    pub part_count: i64,
    pub split_size: i64,
    pub original_size: i64,
    pub file_name: Vec<u8>,
    pub date: Vec<u8>,
    pub bytes_in_part: i64,
}

impl BinSplitPart {
    /// Opens a file and checks header and header CRC and the header values. `None` if it is
    /// not a valid part.
    pub fn open(path: &Path) -> Option<Self> {
        let mut p = Self::open_unchecked(path)?;
        (p.read_header() && p.parse()).then_some(p)
    }

    /// Opens a file without reading anything yet.
    pub fn open_unchecked(path: &Path) -> Option<Self> {
        File::open(path).ok()?;
        Some(Self {
            path: path.to_path_buf(),
            header: Vec::new(),
            data_start: 0,
            part_number: 0,
            part_count: 0,
            split_size: 0,
            original_size: 0,
            file_name: Vec::new(),
            date: Vec::new(),
            bytes_in_part: 0,
        })
    }

    /// Reads the header up to #0 (searched in the first KiB) and its CRC line.
    pub fn read_header(&mut self) -> bool {
        let mut buf = vec![0u8; MAX_HEADER_SIZE];
        let Ok(mut file) = File::open(&self.path) else {
            return false;
        };
        let n = crate::common::read_full(&mut file, &mut buf).unwrap_or(0);
        let Some(z) = buf[..n].iter().position(|&b| b == 0) else {
            return false;
        };
        self.header = buf[..=z].to_vec();
        self.data_start = z as u64 + 1 + 5;
        let c = crc::crc16(&self.header, 0);
        let mut s = [0u8; 5];
        if file.seek(SeekFrom::Start(z as u64 + 1)).is_err() || file.read_exact(&mut s).is_err() {
            return false;
        }
        s[..4] == *format!("{c:04X}").as_bytes() && s[4] == b'\n'
    }

    /// Parse: the header fields, checked for consistent values (they come from the remote
    /// station).
    pub fn parse(&mut self) -> bool {
        let mut fields = self.header.split(|&b| b == b'\n');
        let mut next = || fields.next().map(<[u8]>::to_vec);
        let hex = |s: &[u8]| i64::from(str_to_int_def(&format!("${}", ansi(s)), i32::MIN));
        let dec = |s: &[u8]| i64::from(str_to_int_def(&ansi(s), i32::MIN));
        if next().as_deref() != Some(b">BS<".as_slice()) {
            return false;
        }
        let (Some(pn), Some(pc), Some(ss), Some(os)) = (next(), next(), next(), next()) else {
            return false;
        };
        self.part_number = hex(&pn);
        self.part_count = hex(&pc);
        self.split_size = dec(&ss);
        self.original_size = dec(&os);
        if [self.part_number, self.part_count, self.split_size, self.original_size]
            .contains(&i64::from(i32::MIN))
        {
            return false;
        }
        // Fields 5 and 6 need their LF; a missing one leaves them empty.
        let rest: Vec<Vec<u8>> = std::iter::from_fn(&mut next).collect();
        if rest.len() >= 2 {
            self.file_name = rest[0].clone();
        }
        if rest.len() >= 3 {
            self.date = rest[1].clone();
        }
        if self.part_count < 1
            || self.part_count > MAX_PART_COUNT
            || self.part_number < 1
            || self.part_number > self.part_count
            || self.split_size < 1
            || self.original_size < 1
            || self.part_count != (self.original_size - 1) / self.split_size + 1
        {
            return false;
        }
        self.bytes_in_part = if self.part_number < self.part_count {
            self.split_size
        } else {
            (self.original_size - 1) % self.split_size + 1
        };
        let len = portable::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        len >= self.header.len() as u64 + 5 + self.bytes_in_part as u64 + 18
    }

    /// Feeds `n` bytes from the start of the data to `sink`, in blocks: a part can be as
    /// large as a file, and is never read into memory as a whole. Returns the file, positioned
    /// after these bytes.
    fn stream(&self, n: u64, mut sink: impl FnMut(&[u8]) -> std::io::Result<()>) -> Option<File> {
        let mut file = File::open(&self.path).ok()?;
        file.seek(SeekFrom::Start(self.data_start)).ok()?;
        let mut buf = vec![0u8; BLOCK.min(n as usize)];
        let mut left = n;
        while left > 0 {
            let want = (left.min(BLOCK as u64)) as usize;
            file.read_exact(&mut buf[..want]).ok()?;
            sink(&buf[..want]).ok()?;
            left -= want as u64;
        }
        Some(file)
    }

    fn read_crc_line(file: &mut File) -> Option<u32> {
        let mut s = [0u8; 9];
        file.read_exact(&mut s).ok()?;
        if s[8] != b'\n' {
            return None;
        }
        let v = std::str::from_utf8(&s[..8]).ok()?;
        u32::from_str_radix(v.trim(), 16).ok()
    }

    /// CRC-32 over the data and the accumulated CRC line.
    pub fn check_part_crc(&mut self) -> bool {
        let mut c = 0xFFFF_FFFF;
        let file = self.stream(self.bytes_in_part as u64 + 9, |d| {
            c = crc::crc32_update(d, c);
            Ok(())
        });
        file.is_some_and(|mut f| Self::read_crc_line(&mut f) == Some(!c))
    }

    /// The CRC over all parts, `acc` after the parts before, continued with this part's
    /// data: `None` if that is not what the accumulated CRC line of the part says.
    pub fn accumulated_crc(&self, acc: u32) -> Option<u32> {
        let mut acc = acc;
        let mut file = self.stream(self.bytes_in_part as u64, |d| {
            acc = crc::crc32_update(d, acc);
            Ok(())
        })?;
        (Self::read_crc_line(&mut file) == Some(!acc)).then_some(acc)
    }

    /// Continues the CRC over all parts with this part's data and compares
    /// it with the accumulated CRC line.
    #[cfg(test)]
    pub fn check_accumulated_crc(&mut self, acc: &mut u32) -> bool {
        match self.accumulated_crc(*acc) {
            Some(a) => {
                *acc = a;
                true
            }
            None => false,
        }
    }

    /// Writes the data of the part to `to`.
    pub fn copy_data(&self, to: &mut dyn Write) -> std::io::Result<()> {
        self.stream(self.bytes_in_part as u64, |d| to.write_all(d))
            .map(|_| ())
            .ok_or_else(|| std::io::Error::other("part not copied"))
    }

    /// Same set as `other`: count, sizes, name and date match.
    pub fn same_set(&self, other: &Self) -> bool {
        self.part_count == other.part_count
            && self.split_size == other.split_size
            && self.original_size == other.original_size
            && self.file_name == other.file_name
            && self.date == other.date
    }
}
