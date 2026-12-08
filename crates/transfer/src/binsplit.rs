//! One part of a file split by Paxon.
//!
//! Layout: header lines separated by LF (`>BS<`, part number hex, part count hex, part size,
//! original size, file name, date, additional data) ending with #0; the CRC-16 of the header
//! (including #0) as 4 hex digits and LF; the data; the CRC-32 accumulated over all parts so far
//! as 8 hex digits and LF; the CRC-32 of this part's data and the accumulated line, 8 hex
//! digits and LF.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::common::{ansi, str_to_int_def};
use crate::crc;

const MAX_HEADER_SIZE: usize = 1024;
const MAX_PART_COUNT: i64 = 0xFFFF;

/// A parsed part file.
#[derive(Debug)]
pub struct BinSplitPart {
    pub path: PathBuf,
    file: File,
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
        let file = File::open(path).ok()?;
        Some(Self {
            path: path.to_path_buf(),
            file,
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
        if self.file.seek(SeekFrom::Start(0)).is_err() {
            return false;
        }
        let n = crate::didadit::read_full(&mut self.file, &mut buf).unwrap_or(0);
        let Some(z) = buf[..n].iter().position(|&b| b == 0) else {
            return false;
        };
        self.header = buf[..=z].to_vec();
        self.data_start = z as u64 + 1 + 5;
        let c = crc::crc16(&self.header, 0);
        let mut s = [0u8; 5];
        if self.file.seek(SeekFrom::Start(z as u64 + 1)).is_err()
            || self.file.read_exact(&mut s).is_err()
        {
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
        let len = self.file.metadata().map(|m| m.len()).unwrap_or(0);
        len >= self.header.len() as u64 + 5 + self.bytes_in_part as u64 + 18
    }

    fn read_data(&mut self, n: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; n];
        self.file.seek(SeekFrom::Start(self.data_start)).ok()?;
        self.file.read_exact(&mut buf).ok()?;
        Some(buf)
    }

    fn read_crc_line(&mut self) -> Option<u32> {
        let mut s = [0u8; 9];
        self.file.read_exact(&mut s).ok()?;
        if s[8] != b'\n' {
            return None;
        }
        let v = std::str::from_utf8(&s[..8]).ok()?;
        u32::from_str_radix(v.trim(), 16).ok()
    }

    /// CRC-32 over the data and the accumulated CRC line.
    pub fn check_part_crc(&mut self) -> bool {
        let Some(d) = self.read_data(self.bytes_in_part as usize + 9) else {
            return false;
        };
        let c = !crc::crc32_update(&d, 0xFFFF_FFFF);
        self.read_crc_line() == Some(c)
    }

    /// Continues the CRC over all parts with this part's data and compares
    /// it with the accumulated CRC line.
    pub fn check_accumulated_crc(&mut self, acc: &mut u32) -> bool {
        let Some(d) = self.read_data(self.bytes_in_part as usize) else {
            return false;
        };
        *acc = crc::crc32_update(&d, *acc);
        self.read_crc_line() == Some(!*acc)
    }

    /// The data of the part.
    pub fn data(&mut self) -> std::io::Result<Vec<u8>> {
        self.read_data(self.bytes_in_part as usize)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "part too short"))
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
