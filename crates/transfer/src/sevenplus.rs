//! Decoding received 7Plus files, as 7PLUS v2.25 by Axel Bauda (DG1BBQ) does it (its sources
//! `decode.c`, `correct.c`, `rebuild.c`, `utils.c` are the reference). A file encoded with
//! 7PLUS comes in one or more parts; the receiver stores each part as it comes (`NAME.P01`,
//! `NAME.P02`, …, a single part as `NAME.7pl`, see [`crate::LineReceive`]). Once all parts of a
//! file are in the folder, [`decode_received`] puts the file together, writes it into the same
//! folder and deletes the parts. A line damaged by one character (changed, lost or one too
//! many) is repaired; lines that are missing or cannot be repaired are listed in an error
//! report `name.err`, which goes to the sender. His 7PLUS answers it with a correction file
//! (` go_text. NAME.COR`); once that is received too, the file is decoded with the lines from
//! it. [`encode_file`] encodes a file to send as 7PLUS's `encode_file` does, and
//! [`answer_report`] writes the correction file for an error report on a file sent.
//!
//! The format:
//! - Header ` go_7+. 001 of 003 name.ext     0012345 0A80 02A (7PLUS v2.2) °±²*` and a check
//!   character (the CRC of the line up to there modulo 216), then the CRC of code lines:
//!   part and parts in decimal, the name, the size in decimal, the code bytes of the part and
//!   the code lines of a full part ("block lines") in hex. A `*` after `°±²` means that part 1
//!   has a second line `/long name/////…°±²*` with the full file name.
//! - Code lines of 69 characters from an alphabet of 216 bytes: 16 groups of 4 characters,
//!   each a 31-bit number in base 216 (lowest digit first), together 62 bytes of the file; then
//!   3 characters with the line number in the part (9 bits) and the CRC of the 64 code
//!   characters (14 bits), and 2 characters with a CRC (15 bits) over the 67 characters before,
//!   taken backwards.
//! - Footer ` stop_7+. (NAME.P01/03) [timestamp]`, padded to 62 characters, `°±²Û`, check
//!   character and CRC. The timestamp is the DOS date of the file in hex.
//!
//! The CRC is the CCITT polynomial in the shift register form ([`crate::crc16`]).

use std::path::{Path, PathBuf};

use crate::common::{LINE_END, ansi, create_unique, find, receive_file_name, to_ansi};
use crate::crc::crc16;

/// Start of the header line (7PLUS compares 7 characters).
const HEADER: &[u8] = b" go_7+.";
/// Start of the footer line (7PLUS compares 8 characters).
const FOOTER: &[u8] = b" stop_7+";
/// Start of the correction data in a correction file.
const COR_START: &[u8] = b"7PLUS correction:";
/// Start of the first line of an error report.
const ERR_START: &[u8] = b"7PLUS error report:";
/// Bytes of the file in one code line.
const LINE_BYTES: usize = 62;
/// Files larger than this are not looked at as parts or correction files.
const MAX_TEXT_FILE: u64 = 4 * 1024 * 1024;
/// Largest file decoded (the receiver stores no larger text files either).
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// The 216 bytes of the code: `!`..`)`, `+`..`~`, 0x80..0x90, 0x92, 0x94..0xFC
/// (`init_codetab`).
const fn code_table() -> [u8; 216] {
    let mut t = [0u8; 216];
    let mut j = 0;
    let mut b = 0u16;
    while b < 256 {
        let c = b as u8;
        if matches!(c, 0x21..=0x29 | 0x2B..=0x7E | 0x80..=0x90 | 0x92 | 0x94..=0xFC) {
            t[j] = c;
            j += 1;
        }
        b += 1;
    }
    t
}

static CODE: [u8; 216] = code_table();

/// The digit of each byte; 0 for a byte that is no code character (as 7PLUS's table, which
/// is zero there).
const fn decode_table() -> [u8; 256] {
    let code = code_table();
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 216 {
        t[code[i] as usize] = i as u8;
        i += 1;
    }
    t
}

static DIGIT: [u8; 256] = decode_table();

fn digit(b: u8) -> u32 {
    u32::from(DIGIT[usize::from(b)])
}

/// The byte at `i`, 0 past the end (the C string ends there).
fn at(l: &[u8], i: usize) -> u8 {
    l.get(i).copied().unwrap_or(0)
}

fn crc_over(bytes: impl IntoIterator<Item = u8>) -> u16 {
    bytes.into_iter().fold(0, |c, b| crc16(&[b], c))
}

/// CRC of the 64 code characters (`csequence`, 14 bits).
fn crc14(l: &[u8]) -> u32 {
    u32::from(crc_over((0..64).map(|i| at(l, i))) & 0x3FFF)
}

/// Line number and CRC stored in a code line (`crc_n_lnum`).
fn crc_n_lnum(l: &[u8]) -> (u32, usize) {
    let cs = 0xB640 * digit(at(l, 66)) + 0xD8 * digit(at(l, 65)) + digit(at(l, 64));
    (cs & 0x3FFF, (cs >> 14) as usize)
}

/// The second CRC stored in a line (`crc2`).
fn stored_crc2(l: &[u8]) -> u32 {
    0xD8 * digit(at(l, 68)) + digit(at(l, 67))
}

/// The second CRC over the first 67 characters, backwards.
fn crc2(l: &[u8]) -> u32 {
    u32::from(crc_over((0..67).rev().map(|i| at(l, i))) & 0x7FFF)
}

/// The check character of a header or footer line (`mcrc`): the CRC of the line up to 2
/// characters after `°±`, modulo 216, in the character after them.
fn mcrc(l: &[u8]) -> bool {
    let Some(p) = l.windows(2).position(|w| w == b"\xB0\xB1") else { return false };
    let j = p + 4;
    j < l.len() && u32::from(crc_over(l[..j].iter().copied()) % 216) == digit(l[j])
}

/// A code line whose CRC is right.
fn line_ok(l: &[u8]) -> bool {
    crc_n_lnum(l).0 == crc14(l)
}

/// Repairs a line in which one character was lost, changed or is too many (`rebuild`): a
/// line of 68, 69 or 70 characters becomes one of 69 whose second CRC and, for a code line,
/// whose CRC are right; for a header or footer (`header`) the check character must be right
/// instead, and a blank may stand for the last code character. The first candidate in
/// 7PLUS's order is taken.
fn rebuild(l: &[u8], header: bool) -> Option<Vec<u8>> {
    let mut code = CODE;
    if header {
        code[215] = b' ';
    }
    let ok = |p: &[u8]| stored_crc2(p) == crc2(p) && if header { mcrc(p) } else { line_ok(p) };
    match l.len() {
        // a character was lost: one is put in before character j
        68 => (0..=66).rev().find_map(|j| {
            code.iter().find_map(|&k| {
                let mut p = l.to_vec();
                p.insert(j, k);
                ok(&p).then_some(p)
            })
        }),
        // character j was changed
        69 => (0..=66).rev().find_map(|j| {
            code.iter().find_map(|&k| {
                let mut p = l.to_vec();
                p[j] = k;
                ok(&p).then_some(p)
            })
        }),
        // character j is one too many
        70 => (0..=67).rev().find_map(|j| {
            let mut p = l.to_vec();
            p.remove(j);
            ok(&p).then_some(p)
        }),
        _ => None,
    }
}

/// The 62 bytes of a code line (`decode_n_write`).
fn decode_line(l: &[u8]) -> [u8; LINE_BYTES] {
    let mut out = [0u8; LINE_BYTES];
    let mut k = 0;
    for half in 0..2 {
        let mut v = [0u64; 8];
        for (g, v) in v.iter_mut().enumerate() {
            let base = (half * 8 + g) * 4;
            *v = (0..4).rev().fold(0u64, |a, i| a * 216 + u64::from(digit(at(l, base + i))));
        }
        // eight numbers of 31 bits are eight of 32 bits; the last has 24
        let mut w = [0u32; 8];
        for i in 0..7 {
            w[i] = ((v[i] << (i + 1)) | (v[i + 1] >> (30 - i))) as u32;
        }
        w[7] = (v[7] << 8) as u32;
        for (i, w) in w.iter().enumerate() {
            let n = if i == 7 { 3 } else { 4 };
            for b in &w.to_be_bytes()[..n] {
                out[k] = *b;
                k += 1;
            }
        }
    }
    out
}

/// Lines as 7PLUS reads them (`my_fgets`): CR, CR LF and LF end a line.
fn text_lines(data: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'\r' => {
                if data.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                lines.push(std::mem::take(&mut line));
            }
            b'\n' => lines.push(std::mem::take(&mut line)),
            b => line.push(b),
        }
        i += 1;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The lines of a text file; `None`: it is too large, or `start`, with which one of its lines
/// has to begin, is nowhere in it (a PDF has the extension of a part).
fn read_text(path: &Path, start: &[u8]) -> Option<Vec<Vec<u8>>> {
    if std::fs::metadata(path).ok()?.len() > MAX_TEXT_FILE {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    find(&data, start)?;
    Some(text_lines(&data))
}

/// Hex number as `get_hex` reads it: leading hex digits, 0 if none.
fn get_hex(s: &[u8]) -> usize {
    let digits: Vec<u8> = s.iter().copied().take_while(u8::is_ascii_hexdigit).take(8).collect();
    usize::from_str_radix(std::str::from_utf8(&digits).unwrap_or(""), 16).unwrap_or(0)
}

fn dec(s: &[u8]) -> Option<u64> {
    let digits: Vec<u8> = s.iter().copied().take_while(u8::is_ascii_digit).collect();
    std::str::from_utf8(&digits).ok()?.parse().ok()
}

/// Timestamp in brackets (` stop_7+. (NAME.P01/03) [2D7A63C1]`); 0 if none.
fn timestamp(l: &[u8]) -> u32 {
    let Some(p) = l.iter().position(|&b| b == b'[') else { return 0 };
    let digits: Vec<u8> = l[p + 1..].iter().copied().take_while(u8::is_ascii_hexdigit).collect();
    if l.get(p + 1 + digits.len()) != Some(&b']') {
        return 0;
    }
    u32::from_str_radix(std::str::from_utf8(&digits).unwrap_or(""), 16).unwrap_or(0)
}

/// The header of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    part: usize,
    parts: usize,
    /// The name in lower case, as 7PLUS takes it.
    name: Vec<u8>,
    size: u64,
    /// Code lines of a full part (`splitsize`).
    block_lines: usize,
    /// Part 1 has a line with the full name after the header.
    extended: bool,
}

/// The header as 7PLUS reads it: ten words, a right check character.
fn parse_header(line: &[u8]) -> Option<Header> {
    let line = if mcrc(line) { line.to_vec() } else { rebuild(line, true)? };
    // without °± the file went through a 7-bit channel and cannot be decoded
    line.windows(2).position(|w| w == b"\xB0\xB1")?;
    let words: Vec<&[u8]> = line[8.min(line.len())..]
        .split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() < 10 {
        return None;
    }
    let part = dec(words[0])? as usize;
    let parts = dec(words[2])? as usize;
    let size = dec(words[4])?;
    let block_lines = get_hex(words[6]);
    let valid = (1..=255).contains(&part)
        && (1..=255).contains(&parts)
        && part <= parts
        && (1..=512).contains(&block_lines)
        && size > 0
        && size <= MAX_FILE;
    valid.then(|| Header {
        part,
        parts,
        name: words[3].to_ascii_lowercase(),
        size,
        block_lines,
        extended: words[9].get(3) == Some(&b'*'),
    })
}

/// A part read from a file.
#[derive(Clone, Debug)]
struct Part {
    path: PathBuf,
    header: Header,
    /// The full name from part 1's second line.
    full_name: Option<Vec<u8>>,
    /// The decoded lines by their number in the part (data of 62 bytes).
    lines: Vec<(usize, [u8; LINE_BYTES])>,
    /// Timestamp of the footer; 0: none.
    timestamp: u32,
}

/// Reads a part as `decode_file` does: the first header line, part 1's line with the full
/// name, then code lines up to the footer. A line with a wrong CRC is repaired or ignored;
/// lines count only if their number is higher than that of the line before. `None` too for a
/// part of another file than `set`.
fn read_part(path: &Path, set: Option<&Set>) -> Option<Part> {
    let lines = read_text(path, HEADER)?;
    let start = lines.iter().position(|l| l.starts_with(HEADER))?;
    let header = parse_header(&lines[start])?;
    if set.is_some_and(|s| Set::of(&header) != *s) {
        return None;
    }
    let mut rest = lines[start + 1..].iter();
    let mut full_name = None;
    // the line with the full name is skipped even if damaged
    if header.extended
        && header.part == 1
        && let Some(l) = rest.next()
        && mcrc(l)
    {
        let name: Vec<u8> =
            l.iter().skip(1).take_while(|&&b| b != b'/').take(60).copied().collect();
        if l.first() == Some(&b'/') && !name.is_empty() {
            full_name = Some(name);
        }
    }
    let mut part =
        Part { path: path.to_path_buf(), header, full_name, lines: Vec::new(), timestamp: 0 };
    let mut last: Option<usize> = None;
    for l in rest {
        if l.starts_with(FOOTER) {
            let l = if mcrc(l) { Some(l.clone()) } else { rebuild(l, true) };
            part.timestamp = l.map_or(0, |l| timestamp(&l));
            break;
        }
        let l = if line_ok(l) {
            l.clone()
        } else {
            match rebuild(l, false) {
                Some(l) => l,
                None => continue,
            }
        };
        let n = crc_n_lnum(&l).1;
        if last.is_none_or(|p| n > p) && n < part.header.block_lines {
            part.lines.push((n, decode_line(&l)));
            last = Some(n);
        }
    }
    Some(part)
}

/// Whether `name` is that of a part file: `.7pl` or `.pNN` (NN hex).
fn is_part_name(name: &str) -> bool {
    has_ext(name, "7pl", 'p')
}

/// Whether `name` is that of a correction file: `.cor` or `.cNN` (NN hex).
fn is_cor_name(name: &str) -> bool {
    has_ext(name, "cor", 'c')
}

fn has_ext(name: &str, single: &str, numbered: char) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    let ext = ext.to_ascii_lowercase();
    ext == single
        || (ext.len() == 3
            && ext.starts_with(numbered)
            && ext[1..].bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What became of the decoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SevenPlusOutcome {
    /// Parts of the file are not there yet (index: part number - 1).
    Missing { name: String, missing: Vec<bool> },
    /// The file was decoded and stored here; files that could not be deleted are listed.
    Decoded { file: PathBuf, not_deleted: Vec<PathBuf> },
    /// Lines are missing or damaged: their number, and the error report written.
    Damaged { name: String, lines: usize, err_file: Option<PathBuf> },
    /// The header of the part is damaged or its data do not fit those of the other parts.
    HeaderCorrupted { file: PathBuf },
    /// A correction file whose CRC is wrong or missing, or that belongs to no file whose
    /// parts are here.
    CorrectionInvalid { file: PathBuf },
    /// The decoded file, or the correction file, could not be written.
    WriteError { file: PathBuf, error: String },
    /// An error report asks for lines of a file sent: their number, and the correction file
    /// written for them.
    Requested { name: String, lines: usize, cor_file: PathBuf },
    /// An error report on a file that is not among those sent, or not there any more.
    OriginalMissing { name: String, lines: usize },
    /// An error report on a file that has been changed since it was sent.
    OriginalChanged { file: PathBuf },
    /// An error report whose CRC is wrong or missing, or that asks for lines there are not.
    ReportInvalid { file: PathBuf },
}

/// The data that tie the parts of a file together.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Set {
    name: Vec<u8>,
    parts: usize,
    size: u64,
    block_lines: usize,
}

impl Set {
    fn of(h: &Header) -> Set {
        Set { name: h.name.clone(), parts: h.parts, size: h.size, block_lines: h.block_lines }
    }

    /// Code lines of the whole file.
    fn lines(&self) -> usize {
        self.size.div_ceil(LINE_BYTES as u64) as usize
    }
}

/// The parts of `set` in `dir` (index: part number - 1).
fn find_parts(dir: &Path, set: &Set) -> Vec<Vec<Part>> {
    let mut parts: Vec<Vec<Part>> = (0..set.parts).map(|_| Vec::new()).collect();
    let Ok(rd) = std::fs::read_dir(dir) else { return parts };
    let mut paths: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| is_part_name(&e.file_name().to_string_lossy()))
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    for p in paths {
        if let Some(part) = read_part(&p, Some(set)) {
            parts[part.header.part - 1].push(part);
        }
    }
    parts
}

/// Whether what has the timestamp `a` may belong to the version of the file of `b`; 0 is an
/// unknown timestamp.
fn same_version(a: u32, b: u32) -> bool {
    a == 0 || b == 0 || a == b
}

/// A correction file: the lines it brings, by their number in the file.
struct Correction {
    path: PathBuf,
    name: Vec<u8>,
    size: u64,
    /// As [`Part::timestamp`].
    timestamp: u32,
    lines: Vec<(usize, [u8; LINE_BYTES])>,
}

/// Reads a correction file as `correct_meta` does; `None` if it is none or its CRC is
/// wrong or missing (7PLUS uses such a file only when forced).
fn read_correction(path: &Path) -> Option<Correction> {
    let lines = read_text(path, COR_START)?;
    let start = lines.iter().position(|l| l.starts_with(COR_START))?;
    if !file_crc_ok(&lines, b"7PLUS corr", b" P00:") {
        return None;
    }
    // "7PLUS correction: name size splitsize [timestamp]"
    let words: Vec<&[u8]> =
        lines[start].get(18..)?.split(u8::is_ascii_whitespace).filter(|w| !w.is_empty()).collect();
    let name = words.first()?.to_ascii_lowercase();
    let size = dec(words.get(1)?)?;
    let block_lines = get_hex(words.get(2)?);
    if !(1..=MAX_BLOCK).contains(&block_lines) {
        return None;
    }
    let timestamp = timestamp(&lines[start]);
    let mut c = Correction { path: path.to_path_buf(), name, size, timestamp, lines: Vec::new() };
    let mut it = lines[start + 1..].iter();
    let mut part = 0usize;
    while let Some(mut p) = it.next() {
        if p.starts_with(b" P") {
            part = get_hex(&p[2..]);
            if part == 0 {
                break;
            }
            let Some(next) = it.next() else { break };
            p = next;
        }
        let number = get_hex(p.get(2..).unwrap_or_default());
        let Some(code) = it.next() else { break };
        if part == 0 || part > 255 || number > 511 {
            continue;
        }
        let code = if line_ok(code) {
            code.clone()
        } else {
            match rebuild(code, false) {
                Some(l) => l,
                None => continue,
            }
        };
        // is it really the right line?
        if crc_n_lnum(&code).1 != number {
            continue;
        }
        c.lines.push(((part - 1) * block_lines + number, decode_line(&code)));
    }
    Some(c)
}

/// The CRC of a correction file or error report (`crc_file`): over the lines from the one
/// starting with `from` to the one starting with `to`, each with LF; in the line after them as
/// `CRC XXXX`.
fn file_crc_ok(lines: &[Vec<u8>], from: &[u8], to: &[u8]) -> bool {
    let Some(start) = lines.iter().position(|l| l.starts_with(from)) else { return false };
    let mut crc = 0u16;
    for (i, l) in lines[start..].iter().enumerate() {
        crc = crc16(l, crc);
        crc = crc16(b"\n", crc);
        if l.as_slice() == to {
            let Some(c) = lines.get(start + i + 1) else { return false };
            return c.starts_with(b"CRC ") && get_hex(&c[4..]) == usize::from(crc);
        }
    }
    false
}

/// The correction files in `dir` for the file `set`.
fn find_corrections(dir: &Path, set: &Set) -> Vec<Correction> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter(|e| is_cor_name(&e.file_name().to_string_lossy()))
        .filter_map(|e| read_correction(&e.path()))
        .filter(|c| c.name == set.name && c.size == set.size)
        .collect()
}

/// After a file was received into `path`: a 7Plus part, or a correction file for a file whose
/// parts are here. If all parts of the file are in the folder, the file is decoded into it and,
/// with `delete_parts`, the parts, error report and correction files are deleted. `None`:
/// `path` is neither.
pub fn decode_received(path: &Path, delete_parts: bool) -> Option<SevenPlusOutcome> {
    let file_name = path.file_name()?.to_string_lossy().into_owned();
    let dir = path.parent().unwrap_or(Path::new("."));
    let (set, timestamp) = if is_part_name(&file_name) {
        let lines = read_text(path, HEADER)?;
        let header = lines.iter().find(|l| l.starts_with(HEADER))?;
        match parse_header(header) {
            Some(h) => (Set::of(&h), read_part(path, None).map_or(0, |p| p.timestamp)),
            None => return Some(SevenPlusOutcome::HeaderCorrupted { file: path.to_path_buf() }),
        }
    } else if is_cor_name(&file_name) {
        let lines = read_text(path, COR_START)?;
        lines.iter().find(|l| l.starts_with(COR_START))?;
        let Some(c) = read_correction(path) else {
            return Some(SevenPlusOutcome::CorrectionInvalid { file: path.to_path_buf() });
        };
        let found = find_parts_of(dir, &c.name, c.size);
        match found {
            Some(set) => (set, c.timestamp),
            None => return Some(SevenPlusOutcome::CorrectionInvalid { file: path.to_path_buf() }),
        }
    } else {
        return None;
    };
    Some(decode_set(dir, &set, timestamp, delete_parts))
}

/// The file of the parts in `dir` with this name and size.
fn find_parts_of(dir: &Path, name: &[u8], size: u64) -> Option<Set> {
    let rd = std::fs::read_dir(dir).ok()?;
    rd.flatten()
        .filter(|e| is_part_name(&e.file_name().to_string_lossy()))
        .filter_map(|e| {
            let lines = read_text(&e.path(), HEADER)?;
            parse_header(lines.iter().find(|l| l.starts_with(HEADER))?)
        })
        .map(|h| Set::of(&h))
        .find(|s| s.name == name && s.size == size)
}

/// Decodes the file `set` of the version `timestamp` (0: the newest here). The parts of two
/// versions of a file can agree in all that ties them together (a picture sent daily under one
/// name), and nothing in them tells a mixture from the file.
fn decode_set(dir: &Path, set: &Set, timestamp: u32, delete_parts: bool) -> SevenPlusOutcome {
    let name = ansi(&set.name);
    let mut parts = find_parts(dir, set);
    // (a DOS date: the later one is the larger number)
    let timestamp = match timestamp {
        0 => parts.iter().flatten().map(|p| p.timestamp).max().unwrap_or(0),
        t => t,
    };
    for copies in &mut parts {
        copies.retain(|p| same_version(p.timestamp, timestamp));
        // copies that are certain to be of this version first
        copies.sort_by_key(|p| p.timestamp != timestamp);
    }
    let missing: Vec<bool> = parts.iter().map(Vec::is_empty).collect();
    if missing.iter().any(|&m| m) {
        return SevenPlusOutcome::Missing { name, missing };
    }
    // the lines of all copies of the parts and of the correction files
    let mut slots: Vec<Option<[u8; LINE_BYTES]>> = vec![None; set.lines()];
    for p in parts.iter().flatten() {
        let first = (p.header.part - 1) * set.block_lines;
        for (n, data) in &p.lines {
            if let Some(s) = slots.get_mut(first + n) {
                s.get_or_insert(*data);
            }
        }
    }
    let mut corrections = find_corrections(dir, set);
    corrections.retain(|c| same_version(c.timestamp, timestamp));
    for c in &corrections {
        for (n, data) in &c.lines {
            if let Some(s) = slots.get_mut(*n) {
                s.get_or_insert(*data);
            }
        }
    }
    let first = &parts[0][0];
    let damaged: Vec<usize> = (0..slots.len()).filter(|&i| slots[i].is_none()).collect();
    if !damaged.is_empty() {
        let local = first.path.file_stem().map(|s| s.to_string_lossy().into_owned());
        let err_file = write_error_report(dir, local.as_deref(), set, first, timestamp, &damaged);
        return SevenPlusOutcome::Damaged { name, lines: damaged.len(), err_file };
    }
    let mut data: Vec<u8> = slots.iter().flatten().flatten().copied().collect();
    data.truncate(set.size as usize);
    let full = first.full_name.as_deref().unwrap_or(&set.name);
    let wanted = dir.join(receive_file_name(full, "7plus.bin", dir));
    let written = create_unique(&wanted).and_then(|(file, mut f)| {
        use std::io::Write;
        let r = f.write_all(&data).and_then(|_| f.sync_all());
        if let Some(t) = crate::send::dos_to_system_time(timestamp).filter(|_| timestamp != 0) {
            let _ = f.set_modified(t);
        }
        drop(f);
        match r {
            Ok(()) => Ok(file),
            Err(e) => {
                let _ = std::fs::remove_file(&file);
                Err(e)
            }
        }
    });
    let file = match written {
        Ok(f) => f,
        Err(e) => return SevenPlusOutcome::WriteError { file: wanted, error: e.to_string() },
    };
    let mut not_deleted = Vec::new();
    if delete_parts {
        let mut gone: Vec<PathBuf> = parts.iter().flatten().map(|p| p.path.clone()).collect();
        gone.extend(corrections.iter().map(|c| c.path.clone()));
        if let Some(stem) = first.path.file_stem() {
            let err = dir.join(format!("{}.err", stem.to_string_lossy()));
            if err.is_file() {
                gone.push(err);
            }
        }
        for p in gone {
            if std::fs::remove_file(&p).is_err() {
                not_deleted.push(p);
            }
        }
    }
    SevenPlusOutcome::Decoded { file, not_deleted }
}

/// The error report (`w_index_err`), `local.err` next to the parts (`local`: the name of the
/// first part without extension): the missing lines by part, 18 to a line, `FFF` after each
/// part, then the timestamp and the CRC of the report, which 7PLUS writes over the line of
/// underscores.
fn write_error_report(
    dir: &Path,
    local: Option<&str>,
    set: &Set,
    first: &Part,
    timestamp: u32,
    damaged: &[usize],
) -> Option<PathBuf> {
    let upper = set.name.to_ascii_uppercase();
    let base = match upper.iter().rposition(|&b| b == b'.') {
        Some(p) => &upper[..p],
        None => &upper[..],
    };
    let mut text: Vec<u8> = Vec::new();
    let mut put = |s: &[u8]| text.extend_from_slice(s);
    put(b" go_text. ");
    put(base);
    put(b".ERR\n7PLUS error report: ");
    put(&upper);
    put(format!(" {:03X}", set.block_lines).as_bytes());
    if let Some(full) = first.full_name.as_deref().filter(|f| *f != set.name.as_slice()) {
        put(b" /");
        put(full);
        put(b"/");
    }
    put(format!(" {}\n", set.size).as_bytes());
    let (mut prev, mut lines) = (0, 0);
    for &i in damaged {
        let part = i / set.block_lines + 1;
        if part != prev {
            if prev != 0 {
                lines = 0;
                put(b"FFF\n");
            }
            prev = part;
            put(format!("{part:02X}\n").as_bytes());
        }
        lines += 1;
        put(format!("{:03X}", i % set.block_lines).as_bytes());
        if lines % 18 == 0 {
            put(b"\n");
            lines = 0;
        } else {
            put(b" ");
        }
    }
    put(format!("FFF\n[{timestamp:X}]\n00\n").as_bytes());
    let lines = text_lines(&text);
    let start = lines.iter().position(|l| l.starts_with(b"7P"))?;
    let crc = lines[start..].iter().fold(0u16, |c, l| crc16(b"\n", crc16(l, c)));
    text.extend_from_slice(format!("CRC {crc:04X}\n stop_text.\n").as_bytes());
    let text: Vec<u8> = text_lines(&text)
        .into_iter()
        .flat_map(|mut l| {
            l.extend_from_slice(LINE_END.as_bytes());
            l
        })
        .collect();
    let stem = local.map_or_else(|| ansi(base).to_ascii_lowercase(), str::to_string);
    let path = dir.join(receive_file_name(&to_ansi(&format!("{stem}.err")), "7plus.err", dir));
    std::fs::write(&path, text).ok().map(|_| path)
}

/// An error report on a file sent: the lines it asks for, by part and number in the part.
struct ErrorReport {
    /// In lower case, as in the header of the parts.
    name: Vec<u8>,
    size: u64,
    block_lines: usize,
    /// As [`Part::timestamp`].
    timestamp: u32,
    lines: Vec<(usize, usize)>,
}

/// Whether `name` is that of an error report: `.err` or `.eNN` (NN hex).
fn is_err_name(name: &str) -> bool {
    has_ext(name, "err", 'e')
}

/// The error report in `lines` as [`write_error_report`] writes it; None: damaged.
fn parse_error_report(lines: &[Vec<u8>]) -> Option<ErrorReport> {
    if !file_crc_ok(lines, ERR_START, b"00") {
        return None;
    }
    let start = lines.iter().position(|l| l.starts_with(ERR_START))?;
    // "7PLUS error report: NAME.EXT blocklines /full name/ size": the full name may be missing
    // and have blanks
    let head = lines[start].get(ERR_START.len()..)?;
    let words: Vec<&[u8]> = head.split(u8::is_ascii_whitespace).filter(|w| !w.is_empty()).collect();
    let name = words.first()?.to_ascii_lowercase();
    let block_lines = get_hex(words.get(1)?);
    let size = dec(words.last().filter(|_| words.len() > 2)?)?;
    if !(1..=MAX_BLOCK).contains(&block_lines) || size == 0 || size > MAX_FILE {
        return None;
    }
    let count = size.div_ceil(LINE_BYTES as u64) as usize;
    let mut r = ErrorReport { name, size, block_lines, timestamp: 0, lines: Vec::new() };
    let mut part = None;
    for l in &lines[start + 1..] {
        if l.starts_with(b"[") {
            r.timestamp = timestamp(l);
            continue;
        }
        for w in l.split(u8::is_ascii_whitespace).filter(|w| !w.is_empty()) {
            if !w.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            match part {
                None if get_hex(w) == 0 => return (!r.lines.is_empty()).then_some(r),
                None => part = Some(get_hex(w)),
                Some(_) if w.eq_ignore_ascii_case(b"FFF") => part = None,
                Some(p) => {
                    let n = get_hex(w);
                    // (in order, each once: a report cannot ask for more than the file)
                    if p > MAX_PARTS
                        || n >= block_lines
                        || (p - 1) * block_lines + n >= count
                        || r.lines.last().is_some_and(|&l| l >= (p, n))
                    {
                        return None;
                    }
                    r.lines.push((p, n));
                }
            }
        }
    }
    None
}

/// After a file was received into `path`: an error report on one of the files `sent` (the
/// latest first) with 7Plus. Writes the correction file with the lines it asks for next to it,
/// for the user to send as text. The file must be the one that was sent: lines of a changed one
/// would spoil it at the receiver without anyone noticing. `None`: `path` is no error report.
pub fn answer_report(path: &Path, sent: &[PathBuf]) -> Option<SevenPlusOutcome> {
    if !is_err_name(&path.file_name()?.to_string_lossy()) {
        return None;
    }
    let text = read_text(path, ERR_START)?;
    text.iter().find(|l| l.starts_with(ERR_START))?;
    let Some(report) = parse_error_report(&text) else {
        return Some(SevenPlusOutcome::ReportInvalid { file: path.to_path_buf() });
    };
    let stem = |n: &[u8]| n.iter().rposition(|&b| b == b'.').unwrap_or(n.len());
    let mut changed = None;
    for file in sent {
        let Some(own) = file.file_name() else { continue };
        let name = short_name(&to_ansi(&own.to_string_lossy())).0;
        let lower = name.to_ascii_lowercase();
        // (a name without its extension names the file as well)
        if lower != report.name && lower[..stem(&lower)] != report.name[..] {
            continue;
        }
        let Ok(meta) = std::fs::metadata(file) else { continue };
        let time = meta.modified().map_or(0, crate::send::dos_date_time);
        if meta.len() != report.size || !same_version(time, report.timestamp) {
            changed.get_or_insert_with(|| file.clone());
            continue;
        }
        let Some(data) = std::fs::read(file).ok().filter(|d| d.len() as u64 == report.size) else {
            continue;
        };
        let text = correction_file(&data, &name, time, &report);
        let dir = path.parent().unwrap_or(Path::new("."));
        let cor = [&name[..stem(&name)], b".cor"].concat();
        let wanted = dir.join(receive_file_name(&cor, "7plus.cor", dir));
        let written = create_unique(&wanted).and_then(|(cor, mut f)| {
            std::io::Write::write_all(&mut f, &text)?;
            f.sync_all()?;
            Ok(cor)
        });
        return Some(match written {
            Ok(cor_file) => SevenPlusOutcome::Requested {
                name: own.to_string_lossy().into_owned(),
                lines: report.lines.len(),
                cor_file,
            },
            Err(e) => SevenPlusOutcome::WriteError { file: wanted, error: e.to_string() },
        });
    }
    Some(match changed {
        Some(file) => SevenPlusOutcome::OriginalChanged { file },
        None => SevenPlusOutcome::OriginalMissing {
            name: ansi(&report.name),
            lines: report.lines.len(),
        },
    })
}

/// The correction file with the lines `report` asks for of the file `data`, named `name` in
/// the header of its parts, as 7PLUS writes it.
fn correction_file(data: &[u8], name: &[u8], timestamp: u32, report: &ErrorReport) -> Vec<u8> {
    let upper = name.to_ascii_uppercase();
    let stem = upper.iter().rposition(|&b| b == b'.').map_or(&upper[..], |p| &upper[..p]);
    let mut head = COR_START.to_vec();
    head.push(b' ');
    head.extend_from_slice(name);
    head.extend(format!(" {} {:03X} [{timestamp:X}]", data.len(), report.block_lines).bytes());
    let mut lines = vec![head];
    let mut before = 0;
    for &(part, n) in &report.lines {
        if part != before {
            lines.push(format!(" P{part:02X}:").into_bytes());
            before = part;
        }
        lines.push(format!(" L{n:03X}:").into_bytes());
        let at = ((part - 1) * report.block_lines + n) * LINE_BYTES;
        lines.push(encode_line(&data[at..(at + LINE_BYTES).min(data.len())], n));
    }
    lines.push(b" P00:".to_vec());
    let crc = lines.iter().fold(0u16, |c, l| crc16(b"\n", crc16(l, c)));
    lines.insert(0, [b" go_text. ", stem, b".COR"].concat());
    lines.push(format!("CRC {crc:04X}").into_bytes());
    lines.push(b" stop_text.".to_vec());
    lines.into_iter().flat_map(|l| [&l[..], LINE_END.as_bytes()].concat()).collect()
}

/// Code lines of a part at most (the line number has 9 bits).
const MAX_BLOCK: usize = 512;
/// Parts of a file at most.
const MAX_PARTS: usize = 255;
/// Length of the full name in the line after the header of part 1 at most.
const MAX_FULL_NAME: usize = 60;

/// A code line as 7PLUS's `encode_file` writes it: `data` (62 bytes at most, zeros after
/// them) as line `n` of its part.
fn encode_line(data: &[u8], n: usize) -> Vec<u8> {
    let mut bytes = [0u8; LINE_BYTES];
    bytes[..data.len()].copy_from_slice(data);
    let mut l = Vec::with_capacity(69);
    for half in 0..2 {
        let bit = |i: usize| (bytes[half * 31 + i / 8] >> (7 - i % 8)) & 1;
        for g in 0..8 {
            let mut v: u64 = (0..31).fold(0, |v, i| (v << 1) | u64::from(bit(g * 31 + i)));
            for _ in 0..4 {
                l.push(CODE[(v % 216) as usize]);
                v /= 216;
            }
        }
    }
    let mut v = ((n as u64 & 0x1FF) << 14) | u64::from(crc14(&l));
    for _ in 0..3 {
        l.push(CODE[(v % 216) as usize]);
        v /= 216;
    }
    add_crc2(&mut l);
    l
}

/// `add_crc2`: the second CRC after the first 67 characters.
fn add_crc2(l: &mut Vec<u8>) {
    let c = crc2(l);
    l.truncate(67);
    l.push(CODE[(c % 216) as usize]);
    l.push(CODE[(c / 216) as usize]);
}

/// `mcrc (line, 1)`: the check character after `°±²x`.
fn set_mcrc(l: &mut Vec<u8>) {
    let Some(p) = l.windows(2).position(|w| w == b"\xB0\xB1") else { return };
    let j = p + 4;
    let c = crc_over(l[..j].iter().copied()) % 216;
    l.truncate(j);
    l.push(CODE[usize::from(c)]);
}

/// The name in the header for `name` (Windows-1252): itself if it is a DOS name (8.3, no
/// blanks), else one made of its letters and digits in lower case, with the full name (60
/// characters at most) for the line after the header of part 1.
fn short_name(name: &[u8]) -> (Vec<u8>, Option<Vec<u8>>) {
    let (stem, ext) = match name.iter().rposition(|&b| b == b'.') {
        Some(p) => (&name[..p], Some(&name[p + 1..])),
        None => (name, None),
    };
    let plain = |s: &[u8]| s.iter().all(|&b| b.is_ascii_alphanumeric() || b"_-~!#$%&".contains(&b));
    let fits = !stem.is_empty()
        && stem.len() <= 8
        && plain(stem)
        && ext.is_none_or(|e| !e.is_empty() && e.len() <= 3 && plain(e));
    if fits {
        return (name.to_vec(), None);
    }
    let letters = |s: &[u8], n: usize| -> Vec<u8> {
        s.iter().filter(|b| b.is_ascii_alphanumeric()).take(n).map(u8::to_ascii_lowercase).collect()
    };
    let mut short = letters(stem, 8);
    if short.is_empty() {
        short = b"7plus".to_vec();
    }
    let ext = ext.map(|e| letters(e, 3)).unwrap_or_default();
    if !ext.is_empty() {
        short.push(b'.');
        short.extend(ext);
    }
    (short, Some(name[..name.len().min(MAX_FULL_NAME)].to_vec()))
}

/// `data` encoded as 7PLUS v2.2 does it for the file `name` (Windows-1252) of the DOS date
/// `timestamp`: the text of each part, lines ending in CR LF; up to 512 code lines (31 KB) in
/// one part. None: nothing to encode, or more than 255 parts (8 MB).
pub fn encode_file(data: &[u8], name: &[u8], timestamp: u32) -> Option<Vec<Vec<u8>>> {
    let lines = data.len().div_ceil(LINE_BYTES);
    if lines == 0 || lines.div_ceil(MAX_BLOCK) > MAX_PARTS {
        return None;
    }
    let (short, full) = short_name(name);
    Some(encode_parts(data, &short, lines.min(MAX_BLOCK), full.as_deref(), timestamp))
}

/// The parts of `data` as `encode_file` writes them, `block` code lines each; `full` adds
/// the line with the long name.
fn encode_parts(
    data: &[u8],
    name: &[u8],
    block: usize,
    full: Option<&[u8]>,
    timestamp: u32,
) -> Vec<Vec<u8>> {
    let chunks: Vec<&[u8]> = data.chunks(LINE_BYTES).collect();
    let parts: Vec<&[&[u8]]> = chunks.chunks(block).collect();
    let count = parts.len();
    let ext = if full.is_some() { b'*' } else { 0xDB };
    let upper = name.to_ascii_uppercase();
    let stem = match upper.iter().rposition(|&b| b == b'.') {
        Some(p) => &upper[..p],
        None => &upper[..],
    };
    let line_end = |f: &mut Vec<u8>, l: Vec<u8>| {
        f.extend(l);
        f.extend_from_slice(b"\r\n");
    };
    parts
        .iter()
        .enumerate()
        .map(|(p, part)| {
            let mut f = Vec::new();
            let mut h = format!(" go_7+. {:03} of {:03} ", p + 1, count).into_bytes();
            h.extend_from_slice(name);
            h.resize(h.len() + 12usize.saturating_sub(name.len()), b' ');
            let numbers =
                format!(" {:07} {:04X} {:03X} (7PLUS v2.2) ", data.len(), part.len() * 64, block);
            h.extend_from_slice(numbers.as_bytes());
            h.extend_from_slice(&[0xB0, 0xB1, 0xB2, ext]);
            set_mcrc(&mut h);
            add_crc2(&mut h);
            line_end(&mut f, h);
            if let (0, Some(full)) = (p, full) {
                let mut l = vec![b'/'; 62];
                l[1..1 + full.len()].copy_from_slice(full);
                l.extend_from_slice(&[0xB0, 0xB1, 0xB2, b'*']);
                set_mcrc(&mut l);
                add_crc2(&mut l);
                line_end(&mut f, l);
            }
            for (i, c) in part.iter().enumerate() {
                line_end(&mut f, encode_line(c, i));
            }
            let mut s = b" stop_7+. (".to_vec();
            s.extend_from_slice(stem);
            if count > 1 {
                s.extend(format!(".P{:02X}/{count:02X})", p + 1).bytes());
            } else {
                s.extend_from_slice(b".7PL)");
            }
            s.extend(format!(" [{timestamp:X}]").bytes());
            s.resize(s.len().max(62), b' ');
            s.extend_from_slice(&[0xB0, 0xB1, 0xB2, 0xDB]);
            set_mcrc(&mut s);
            add_crc2(&mut s);
            line_end(&mut f, s);
            f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of `data` as `encode_file` writes them, `block` code lines each; `full` adds
    /// the line with the long name.
    fn encode(data: &[u8], name: &str, block: usize, full: Option<&str>) -> Vec<Vec<u8>> {
        encode_parts(data, name.as_bytes(), block, full.map(str::as_bytes), 0x2D7A63C1)
    }

    #[test]
    fn a_file_is_encoded_to_be_decoded() {
        let dir = crate::tests::TempDir::new("sp5");
        // one part, a name 7PLUS takes as it is
        let data = sample(1000);
        let parts = encode_file(&data, b"bild.jpg", 0x2D7A63C1).unwrap();
        assert_eq!(parts.len(), 1);
        let p = dir.path().join("bild.7pl");
        std::fs::write(&p, &parts[0]).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&p, true) else {
            panic!("not decoded");
        };
        assert_eq!(file, dir.path().join("bild.jpg"));
        assert_eq!(std::fs::read(file).unwrap(), data);
        // more than 512 lines in parts of 512, a long name in the line after the header
        let data = sample(62 * 1100);
        let parts = encode_file(&data, b"Ein langer Name.tar.gz", 0x2D7A63C1).unwrap();
        assert_eq!(parts.len(), 3);
        let h = parse_header(&text_lines(&parts[0])[0]).unwrap();
        assert_eq!((h.parts, h.block_lines, h.extended), (3, 512, true));
        assert_eq!(h.name, b"einlange.gz");
        for (i, part) in parts.iter().enumerate() {
            std::fs::write(dir.path().join(format!("EINLANGE.p{:02X}", i + 1)), part).unwrap();
        }
        let Some(SevenPlusOutcome::Decoded { file, .. }) =
            decode_received(&dir.path().join("EINLANGE.p03"), true)
        else {
            panic!("not decoded");
        };
        assert_eq!(file, dir.path().join("Ein langer Name.tar.gz"));
        assert_eq!(std::fs::read(file).unwrap(), data);
        // nothing to encode, or more than 255 parts
        assert!(encode_file(b"", b"leer.txt", 0).is_none());
        assert!(encode_file(&vec![0; 62 * 512 * 255 + 1], b"gross.bin", 0).is_none());
    }

    /// Parts of an older version of the file, the same in name, size and number of parts, do
    /// not get into the new one, and stay.
    #[test]
    fn versions_of_a_file_are_kept_apart() {
        const MONDAY: u32 = 0x2D7A63C1;
        const TUESDAY: u32 = MONDAY + (1 << 16);
        let dir = crate::tests::TempDir::new("sp-versions");
        let (old, new) = (vec![1u8; 62 * 6], vec![2u8; 62 * 6]);
        let write = |data: &[u8], timestamp, part: usize, file: &str| {
            let parts = encode_parts(data, b"wx.bmp", 2, None, timestamp);
            let p = dir.path().join(file);
            std::fs::write(&p, &parts[part - 1]).unwrap();
            p
        };
        let old1 = write(&old, MONDAY, 1, "WX.p01");
        let old3 = write(&old, MONDAY, 3, "WX.p03");
        let p = write(&new, TUESDAY, 2, "WX.p02");
        let Some(SevenPlusOutcome::Missing { missing, .. }) = decode_received(&p, true) else {
            panic!("old and new parts mixed");
        };
        assert_eq!(missing, [true, false, true]);
        write(&new, TUESDAY, 1, "WX (1).p01");
        let p = write(&new, TUESDAY, 3, "WX (1).p03");
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&p, true) else {
            panic!("not decoded");
        };
        assert_eq!(std::fs::read(file).unwrap(), new);
        assert!(old1.is_file() && old3.is_file());
        // a late part of the old version completes that one
        let p = write(&old, MONDAY, 2, "WX.p02");
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&p, true) else {
            panic!("not decoded");
        };
        assert_eq!(std::fs::read(file).unwrap(), old);
    }

    #[test]
    fn short_names() {
        assert_eq!(short_name(b"BILD.JPG"), (b"BILD.JPG".to_vec(), None));
        assert_eq!(short_name(b"readme"), (b"readme".to_vec(), None));
        assert_eq!(
            short_name(b"Mein Bild.jpeg"),
            (b"meinbild.jpe".to_vec(), Some(b"Mein Bild.jpeg".to_vec()))
        );
        assert_eq!(short_name(b".profile").0, b"7plus.pro");
        assert_eq!(short_name(&[b'x'; 70]).1.unwrap().len(), 60);
    }

    /// A correction file as `encode_file` writes it for an error report, CRC included.
    fn correction(data: &[u8], name: &str, block: usize, lines: &[(usize, usize)]) -> Vec<u8> {
        let upper = name.to_ascii_uppercase();
        let stem = upper.rsplit_once('.').map_or(upper.as_str(), |(s, _)| s);
        let mut t = format!(
            " go_text. {stem}.COR\n7PLUS correction: {name} {} {block:03X} [2D7A63C1]\n",
            data.len()
        )
        .into_bytes();
        let mut prev = 0;
        for &(part, line) in lines {
            if part != prev {
                t.extend(format!(" P{part:02X}:\n").bytes());
                prev = part;
            }
            t.extend(format!(" L{line:03X}:\n").bytes());
            let at = ((part - 1) * block + line) * LINE_BYTES;
            let chunk = &data[at..(at + LINE_BYTES).min(data.len())];
            t.extend(encode_line(chunk, line));
            t.push(b'\n');
        }
        t.extend_from_slice(b" P00:\n");
        let lines = text_lines(&t);
        let start = lines.iter().position(|l| l.starts_with(b"7P")).unwrap();
        let crc = lines[start..].iter().fold(0u16, |c, l| crc16(b"\n", crc16(l, c)));
        t.extend(format!("CRC {crc:04X}\n stop_text.\n").bytes());
        t
    }

    fn sample(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 + i / 300) as u8).collect()
    }

    fn change(b: &mut u8) {
        *b = if *b == b'A' { b'B' } else { b'A' };
    }

    /// Offset of code line `n` in a part written by [`encode`] (lines of 71 bytes).
    fn code_line(n: usize) -> usize {
        71 * (n + 1)
    }

    #[test]
    fn alphabet() {
        assert_eq!(CODE[0], b'!');
        assert_eq!(CODE[9], b'+');
        assert_eq!(CODE[93], 0x80);
        assert_eq!(CODE[110], 0x92);
        assert_eq!(CODE[215], 0xFC);
        assert!(!CODE.contains(&b'*') && !CODE.contains(&b' '));
    }

    #[test]
    fn lines_round_trip() {
        for n in [0usize, 1, 31, 61, 62] {
            let d = sample(n);
            let l = encode_line(&d, 5);
            assert_eq!(l.len(), 69);
            assert!(line_ok(&l) && crc2(&l) == stored_crc2(&l));
            assert_eq!(crc_n_lnum(&l).1, 5);
            assert_eq!(&decode_line(&l)[..n], &d[..]);
        }
    }

    #[test]
    fn one_character_is_repaired() {
        let l = encode_line(&sample(62), 0);
        let mut changed = l.clone();
        change(&mut changed[10]);
        assert_eq!(rebuild(&changed, false), Some(l.clone()));
        let mut lost = l.clone();
        lost.remove(30);
        assert_eq!(rebuild(&lost, false), Some(l.clone()));
        let mut extra = l.clone();
        extra.insert(40, b'x');
        assert_eq!(rebuild(&extra, false), Some(l));
    }

    #[test]
    fn header() {
        let part = encode(&sample(12345), "test.zip", 42, None).remove(1);
        let h = parse_header(&text_lines(&part)[0]).unwrap();
        assert_eq!((h.part, h.parts, h.size, h.block_lines, h.extended), (2, 5, 12345, 42, false));
        assert_eq!(h.name, b"test.zip");
        // a damaged character is repaired, a wrong check character is not accepted
        let mut l = text_lines(&part).remove(0);
        change(&mut l[20]);
        assert_eq!(parse_header(&l).map(|h| h.part), Some(2));
        l[20] = b'X';
        l[30] = b'Y';
        assert!(parse_header(&l).is_none());
        assert!(parse_header(b" go_7+. ").is_none());
    }

    #[test]
    fn decodes_when_all_parts_are_there() {
        let dir = crate::tests::TempDir::new("sp1");
        let data = sample(1000);
        let parts = encode(&data, "test.bin", 6, None);
        assert_eq!(parts.len(), 3);
        let path = |n: usize| dir.path().join(format!("TEST.p{n:02X}"));
        std::fs::write(path(1), &parts[0]).unwrap();
        std::fs::write(path(3), &parts[2]).unwrap();
        assert_eq!(
            decode_received(&path(3), true),
            Some(SevenPlusOutcome::Missing {
                name: "test.bin".into(),
                missing: vec![false, true, false]
            })
        );
        std::fs::write(path(2), &parts[1]).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, not_deleted }) = decode_received(&path(2), true)
        else {
            panic!("not decoded");
        };
        assert!(not_deleted.is_empty());
        assert_eq!(file, dir.path().join("test.bin"));
        assert_eq!(std::fs::read(&file).unwrap(), data);
        assert!(!path(1).exists() && !path(2).exists() && !path(3).exists());
    }

    #[test]
    fn single_part_with_long_name_and_mail_lines_around_it() {
        let dir = crate::tests::TempDir::new("sp2");
        let data = sample(62 * 4);
        let mut f = b"From: DL1ABC\nSubject: file\n\n".to_vec();
        f.extend(encode(&data, "longna~1.txt", 10, Some("Long name.txt")).remove(0));
        f.extend_from_slice(b"73\n");
        let p = dir.path().join("longna~1.7pl");
        std::fs::write(&p, f).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&p, false) else {
            panic!("not decoded");
        };
        assert_eq!(file, dir.path().join("Long name.txt"));
        assert_eq!(std::fs::read(file).unwrap(), data);
        assert!(p.exists());
    }

    #[test]
    fn error_report_and_correction() {
        let dir = crate::tests::TempDir::new("sp3");
        let data = sample(62 * 30);
        let mut parts = encode(&data, "x.zip", 20, None);
        // part 1: line 2 damaged beyond repair, line 5 lost; part 2: line 3 damaged
        let at = code_line(2);
        change(&mut parts[0][at + 3]);
        change(&mut parts[0][at + 20]);
        let at = code_line(5);
        parts[0].drain(at..at + 71);
        let at = code_line(3);
        change(&mut parts[1][at + 1]);
        change(&mut parts[1][at + 9]);
        let p1 = dir.path().join("X.p01");
        let p2 = dir.path().join("X.p02");
        std::fs::write(&p1, &parts[0]).unwrap();
        std::fs::write(&p2, &parts[1]).unwrap();
        let Some(SevenPlusOutcome::Damaged { lines: 3, err_file: Some(err), .. }) =
            decode_received(&p2, true)
        else {
            panic!("no error report");
        };
        assert_eq!(err, dir.path().join("X.err"));
        let report = std::fs::read(&err).unwrap();
        let lines: Vec<String> =
            text_lines(&report).iter().map(|l| String::from_utf8_lossy(l).into()).collect();
        assert_eq!(
            lines[..8],
            [
                " go_text. X.ERR",
                "7PLUS error report: X.ZIP 014 1860",
                "01",
                "002 005 FFF",
                "02",
                "003 FFF",
                "[2D7A63C1]",
                "00"
            ]
        );
        assert!(lines[8].starts_with("CRC "));
        assert_eq!(lines[9], " stop_text.");
        assert!(file_crc_ok(&text_lines(&report), b"7P", b"00"));
        assert!(!dir.path().join("x.zip").exists());
        // the sender's correction file, received as GoText
        let cor = dir.path().join("X.COR");
        let mut bad = correction(&data, "x.zip", 20, &[(1, 2), (1, 5), (2, 3)]);
        let n = bad.len() - 30;
        change(&mut bad[n]);
        std::fs::write(&cor, &bad).unwrap();
        assert_eq!(
            decode_received(&cor, true),
            Some(SevenPlusOutcome::CorrectionInvalid { file: cor.clone() })
        );
        std::fs::write(&cor, correction(&data, "x.zip", 20, &[(1, 2), (1, 5), (2, 3)])).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, not_deleted }) = decode_received(&cor, true)
        else {
            panic!("not corrected");
        };
        assert!(not_deleted.is_empty());
        assert_eq!(std::fs::read(file).unwrap(), data);
        assert!(!p1.exists() && !p2.exists() && !err.exists() && !cor.exists());
    }

    /// Both sides: the report of the receiver, the sender's correction for it, the file.
    #[test]
    fn a_report_on_a_file_sent_is_answered() {
        let dir = crate::tests::TempDir::new("sp6");
        let (here, there) = (dir.path().join("here"), dir.path().join("there"));
        std::fs::create_dir_all(&here).unwrap();
        std::fs::create_dir_all(&there).unwrap();
        let data = sample(62 * 1100 + 7);
        let original = here.join("Mein Bild.jpeg");
        std::fs::write(&original, &data).unwrap();
        let time = crate::send::dos_date_time(original.metadata().unwrap().modified().unwrap());
        let mut parts = encode_file(&data, b"Mein Bild.jpeg", time).unwrap();
        assert_eq!(parts.len(), 3);
        // 20 lines of part 1 (its line with the long name before them) and the last of the file
        for n in 1..=20 {
            let at = code_line(n);
            change(&mut parts[0][at + 3]);
            change(&mut parts[0][at + 20]);
        }
        let at = code_line(1100 - 2 * 512 - 1);
        change(&mut parts[2][at + 71 + 3]);
        change(&mut parts[2][at + 71 + 20]);
        let mut outcome = None;
        for (i, p) in parts.iter().enumerate() {
            let path = there.join(format!("MEINBILD.p{:02X}", i + 1));
            std::fs::write(&path, p).unwrap();
            outcome = decode_received(&path, true);
        }
        let Some(SevenPlusOutcome::Damaged { lines: 21, err_file: Some(err), .. }) = outcome else {
            panic!("no error report: {outcome:?}");
        };
        let report = here.join("MEINBILD.ERR");
        std::fs::copy(&err, &report).unwrap();
        let other = here.join("anders.jpg");
        std::fs::write(&other, b"x").unwrap();
        let sent = [here.join("weg.jpg"), other, original.clone()];
        let outcome = answer_report(&report, &sent);
        let Some(SevenPlusOutcome::Requested { name, lines: 21, cor_file }) = outcome else {
            panic!("no correction: {outcome:?}");
        };
        assert_eq!((name.as_str(), &cor_file), ("Mein Bild.jpeg", &here.join("meinbild.cor")));
        let text = std::fs::read(&cor_file).unwrap();
        assert!(text.starts_with(b" go_text. MEINBILD.COR"));
        let cor = there.join("MEINBILD.COR");
        std::fs::copy(&cor_file, &cor).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&cor, true) else {
            panic!("not corrected");
        };
        assert_eq!(std::fs::read(file).unwrap(), data);
        // the correction before stays: another name
        let again = answer_report(&report, &sent);
        assert!(
            matches!(&again, Some(SevenPlusOutcome::Requested { cor_file: c, .. }) if *c != cor_file),
            "{again:?}"
        );
        // not sent from here
        assert_eq!(
            answer_report(&report, &sent[..2]),
            Some(SevenPlusOutcome::OriginalMissing { name: "meinbild.jpe".into(), lines: 21 })
        );
        // changed since: the same size, another time
        let f = std::fs::File::options().write(true).open(&original).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(86_400))
            .unwrap();
        drop(f);
        assert_eq!(
            answer_report(&report, &sent),
            Some(SevenPlusOutcome::OriginalChanged { file: original })
        );
        // damaged: nothing is written for it
        let mut bad = std::fs::read(&report).unwrap();
        let at = bad.windows(4).position(|w| w == b"002 ").unwrap();
        bad[at + 2] = b'9';
        std::fs::write(&report, &bad).unwrap();
        let invalid = Some(SevenPlusOutcome::ReportInvalid { file: report.clone() });
        assert_eq!(answer_report(&report, &sent), invalid);
        // no report at all
        std::fs::write(&report, b"error log\n").unwrap();
        assert_eq!(answer_report(&report, &sent), None);
        assert_eq!(answer_report(&cor_file, &sent), None);
    }

    /// More code lines in a part than there can be: it is no correction of any file, and the
    /// number of its lines in the file would overflow on 32 bits.
    #[test]
    fn a_correction_with_too_many_lines_in_a_part_is_none() {
        let dir = crate::tests::TempDir::new("sp7");
        let data = sample(62 * 30);
        let cor = dir.path().join("X.COR");
        for (block, valid) in [(1, true), (512, true), (513, false), (0xFFFF_FFFF, false)] {
            std::fs::write(&cor, correction(&data, "x.zip", block, &[(1, 2)])).unwrap();
            assert_eq!(read_correction(&cor).is_some(), valid, "{block}");
        }
    }

    /// The report's own correction equals what the tests here take for 7PLUS's.
    #[test]
    fn a_correction_file_is_as_7plus_writes_it() {
        let data = sample(62 * 30);
        let report = |body: &str| {
            let mut t = format!(" go_text. X.ERR\n7PLUS error report: X.ZIP 014 1860\n{body}");
            let lines = text_lines(t.as_bytes());
            let crc = lines[1..].iter().fold(0u16, |c, l| crc16(b"\n", crc16(l, c)));
            t.push_str(&format!("CRC {crc:04X}\n stop_text.\n"));
            parse_error_report(&text_lines(t.as_bytes()))
        };
        let r = report("01\n002 005 FFF\n02\n003 FFF\n[2D7A63C1]\n00\n").unwrap();
        assert_eq!(r.lines, [(1, 2), (1, 5), (2, 3)]);
        assert_eq!(
            text_lines(&correction_file(&data, b"x.zip", r.timestamp, &r)),
            text_lines(&correction(&data, "x.zip", 20, &r.lines))
        );
        // lines or parts there are not, nothing asked for
        for body in ["01\n014 FFF\n00\n", "02\n00A FFF\n00\n", "09\n001 FFF\n00\n", "00\n"] {
            assert!(report(body).is_none(), "{body}");
        }
    }

    #[test]
    fn many_damaged_lines_go_18_to_a_line() {
        let dir = crate::tests::TempDir::new("sp4");
        let data = sample(62 * 25);
        let mut part = encode(&data, "y.bin", 30, None).remove(0);
        for n in 0..20 {
            let at = code_line(n);
            change(&mut part[at + 3]);
            change(&mut part[at + 20]);
        }
        let p = dir.path().join("y.7pl");
        std::fs::write(&p, part).unwrap();
        let Some(SevenPlusOutcome::Damaged { lines: 20, err_file: Some(err), .. }) =
            decode_received(&p, true)
        else {
            panic!("no error report");
        };
        let report = std::fs::read(err).unwrap();
        let lines = text_lines(&report);
        let all: Vec<String> = (0..20).map(|i| format!("{i:03X}")).collect();
        assert_eq!(lines[3], format!("{} ", all[..18].join(" ")).trim_end().as_bytes());
        assert_eq!(lines[4], b"012 013 FFF");
    }

    #[test]
    fn file_names() {
        assert!(is_part_name("TEST.P01") && is_part_name("a.p0F") && is_part_name("x.7PL"));
        assert!(!is_part_name("TEST.ZIP") && !is_part_name("p01") && !is_part_name("a.pxx"));
        assert!(is_cor_name("X.COR") && is_cor_name("x.c01") && !is_cor_name("x.err"));
    }
}
