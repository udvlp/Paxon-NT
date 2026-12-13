//! Decoding received 7Plus files. A file encoded with 7PLUS is sent in one or more parts; the
//! receiver stores each part as it comes (`NAME.P01`, `NAME.P02`, …, a single part as
//! `NAME.7pl`, see [`crate::LineReceive`]). Once all parts of a file are in the folder,
//! [`decode_received`] puts the file together, writes it into the same folder and deletes the
//! parts. Lines damaged on the way are repaired if only one character is wrong, missing or
//! extra; lines that cannot be repaired are listed in an `.err` file as 7PLUS writes it, which
//! the sender can answer with a correction file.
//!
//! The format (7PLUS v2.2):
//! - Header ` go_7+. ppp of qqq NAME.EXT     bbbbbbb cccc …`: part and parts in decimal, the
//!   name, the size of the file in decimal and the code bytes of the part (lines × 64) in hex.
//! - Code lines of 69 characters from an alphabet of 216 bytes: 16 groups of 4 characters,
//!   each a 31-bit number in base 216 (lowest digit first), together 62 bytes of the file; then
//!   3 characters with the CRC of the 64 code characters (14 bits) and the line number, and 2
//!   characters with a CRC (15 bits) over the 67 characters before, taken backwards.
//! - Footer ` stop_7+. (NAME.Pnn/mm) …`.
//!
//! The CRC is the CCITT polynomial in the shift register form ([`crate::crc16`]).

use std::path::{Path, PathBuf};

use crate::common::{LINE_END, ansi, create_unique, receive_file_name};
use crate::crc::crc16;

/// Header line that starts a part.
const HEADER: &[u8] = b" go_7+. ";
/// Footer line that ends a part.
const FOOTER: &[u8] = b" stop_7+.";
/// Bytes of the file in one code line.
const LINE_BYTES: usize = 62;
/// Characters of a code line.
const LINE_LEN: usize = 69;
/// Part files larger than this are not 7Plus parts the receiver wrote (a part has at most
/// 512 lines of 71 bytes; a header may announce more).
const MAX_PART_FILE: u64 = 4 * 1024 * 1024;
/// Largest file decoded (the receiver stores no larger text files either).
const MAX_FILE: u64 = 16 * 1024 * 1024;

/// The 216 bytes of the code: `!`..`)`, `+`..`~`, 0x80..0x90, 0x92, 0x94..0xFC.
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

/// The digit of each byte; 255 for a byte that is no code character.
const fn decode_table() -> [u8; 256] {
    let code = code_table();
    let mut t = [255u8; 256];
    let mut i = 0;
    while i < 216 {
        t[code[i] as usize] = i as u8;
        i += 1;
    }
    t
}

static DIGIT: [u8; 256] = decode_table();

/// The digit of code character `b`.
fn digit(b: u8) -> Option<u32> {
    let d = DIGIT[usize::from(b)];
    (d != 255).then_some(u32::from(d))
}

/// CRC of the 64 code characters as the line carries it (14 bits).
fn crc14_ok(l: &[u8]) -> bool {
    if l.len() < 67 {
        return false;
    }
    let (Some(a), Some(b), Some(c)) = (digit(l[64]), digit(l[65]), digit(l[66])) else {
        return false;
    };
    let stored = (c * 216 * 216 + b * 216 + a) & 0x3FFF;
    u32::from(crc16(&l[..64], 0) & 0x3FFF) == stored
}

/// CRC over the first 67 characters taken backwards (15 bits).
fn crc15_ok(l: &[u8]) -> bool {
    if l.len() < LINE_LEN {
        return false;
    }
    let (Some(lo), Some(hi)) = (digit(l[67]), digit(l[68])) else {
        return false;
    };
    let mut c = 0u16;
    for &b in l[..67].iter().rev() {
        c = crc16(&[b], c);
    }
    u32::from(c & 0x7FFF) == hi * 216 + lo
}

/// The 62 bytes of a code line (whose CRC is right).
fn decode_line(l: &[u8]) -> [u8; LINE_BYTES] {
    let mut out = [0u8; LINE_BYTES];
    for half in 0..2 {
        // eight numbers of 31 bits, one after the other, are 31 bytes
        let mut acc: u64 = 0;
        let mut bits = 0;
        let mut k = half * 31;
        for g in half * 8..half * 8 + 8 {
            let v = (0..4)
                .rev()
                .fold(0u64, |v, i| v * 216 + u64::from(DIGIT[usize::from(l[g * 4 + i])]));
            acc = (acc << 31) | (v & 0x7FFF_FFFF);
            bits += 31;
            while bits >= 8 {
                bits -= 8;
                out[k] = (acc >> bits) as u8;
                k += 1;
            }
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// A line whose CRCs are both right after one character is replaced, inserted or removed
/// (in the first 67 characters); the line as it came is 68 to 70 characters long.
fn repair_line(l: &[u8]) -> Option<Vec<u8>> {
    let code = code_table();
    let ok = |c: &[u8]| c.len() == LINE_LEN && crc14_ok(c) && crc15_ok(c);
    match l.len() {
        // a character was lost
        68 => (0..67).find_map(|j| {
            code.iter().find_map(|&k| {
                let mut c = l.to_vec();
                c.insert(j, k);
                ok(&c).then_some(c)
            })
        }),
        // a character was changed
        69 => (0..67).find_map(|j| {
            code.iter().find_map(|&k| {
                let mut c = l.to_vec();
                c[j] = k;
                ok(&c).then_some(c)
            })
        }),
        // a character too many
        70 => (0..67).find_map(|j| {
            let mut c = l.to_vec();
            c.remove(j);
            ok(&c).then_some(c)
        }),
        _ => None,
    }
}

/// The header of a part.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    part: u32,
    parts: u32,
    name: Vec<u8>,
    size: u64,
    /// Code lines of this part as the header says (code bytes / 64); 0: not given.
    lines: usize,
    /// Code lines of a full part (hex field after the code bytes); else those of this part.
    block_lines: usize,
}

fn parse_header(line: &[u8]) -> Option<Header> {
    let rest = line.strip_prefix(HEADER)?;
    let mut t = rest.split(|&b| b == b' ').filter(|t| !t.is_empty());
    let mut dec = || -> Option<u64> { std::str::from_utf8(t.next()?).ok()?.parse().ok() };
    let part = dec()?;
    let _ = t.next().filter(|of| of.eq_ignore_ascii_case(b"of"))?;
    let parts: u64 = std::str::from_utf8(t.next()?).ok()?.parse().ok()?;
    let name = t.next()?.to_vec();
    let size: u64 = std::str::from_utf8(t.next()?).ok()?.parse().ok()?;
    let mut hex = || {
        t.next()
            .and_then(|c| std::str::from_utf8(c).ok())
            .and_then(|c| usize::from_str_radix(c, 16).ok())
    };
    let lines = hex().map_or(0, |c| c / 64);
    let block_lines = hex().unwrap_or(lines);
    let valid = (1..=255).contains(&part) && (1..=255).contains(&parts) && part <= parts;
    (valid && size > 0 && size <= MAX_FILE).then_some(Header {
        part: part as u32,
        parts: parts as u32,
        name,
        size,
        lines,
        block_lines,
    })
}

/// A part read from a file: its header and its code lines (lines of 67 characters or more
/// up to the footer).
#[derive(Clone, Debug)]
struct Part {
    path: PathBuf,
    header: Header,
    lines: Vec<Vec<u8>>,
}

/// The lines of a text file: every CR goes, LF ends a line.
fn text_lines(data: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = data.split(|&b| b == b'\n').collect();
    if v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v
}

fn read_part(path: &Path) -> Option<Part> {
    if std::fs::metadata(path).ok()?.len() > MAX_PART_FILE {
        return None;
    }
    let data: Vec<u8> = std::fs::read(path).ok()?.into_iter().filter(|&b| b != b'\r').collect();
    let lines = text_lines(&data);
    let start = lines.iter().position(|l| l.starts_with(HEADER))?;
    let header = parse_header(lines[start])?;
    let lines = lines[start + 1..]
        .iter()
        .take_while(|l| !l.starts_with(FOOTER))
        .filter(|l| l.len() >= 67)
        .map(|l| l.to_vec())
        .collect();
    Some(Part { path: path.to_path_buf(), header, lines })
}

/// Whether `name` is that of a part file: `.7pl` or `.pNN` (NN hex).
fn is_part_name(name: &str) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    let ext = ext.to_ascii_lowercase();
    ext == "7pl"
        || (ext.len() == 3
            && ext.starts_with('p')
            && ext[1..].bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What became of the decoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SevenPlusOutcome {
    /// Parts of the file are not there yet (index: part number - 1).
    Missing { name: String, missing: Vec<bool> },
    /// The file was decoded and stored here; parts that could not be deleted are listed.
    Decoded { file: PathBuf, not_deleted: Vec<PathBuf> },
    /// Lines could not be repaired: their number, and the error report written.
    Damaged { name: String, lines: usize, err_file: Option<PathBuf> },
    /// A part has fewer or more lines than its header says (its number); a line was lost.
    PartIncomplete { name: String, part: u32 },
    /// The decoded file could not be written.
    WriteError { file: PathBuf, error: String },
}

/// The bytes of one part, the numbers of the lines that could not be repaired (0-based), or
/// `None` if it has not the lines its header says.
fn decode_part(p: &Part) -> Option<(Vec<u8>, Vec<usize>)> {
    if p.header.lines > 0 && p.lines.len() != p.header.lines {
        return None;
    }
    let mut data = Vec::with_capacity(p.lines.len() * LINE_BYTES);
    let mut bad = Vec::new();
    for (i, l) in p.lines.iter().enumerate() {
        let line =
            if l.len() == LINE_LEN && crc14_ok(l) { Some(l.clone()) } else { repair_line(l) };
        match line {
            Some(l) => data.extend_from_slice(&decode_line(&l)),
            None => {
                bad.push(i);
                data.extend_from_slice(&[0; LINE_BYTES]);
            }
        }
    }
    Some((data, bad))
}

/// After a 7Plus part was received into `path`: if all parts of its file are in its folder,
/// the file is decoded into that folder and, with `delete_parts`, the parts are deleted.
/// `None`: `path` is no 7Plus part.
pub fn decode_received(path: &Path, delete_parts: bool) -> Option<SevenPlusOutcome> {
    if !path.file_name().is_some_and(|n| is_part_name(&n.to_string_lossy())) {
        return None;
    }
    let received = read_part(path)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let h = received.header.clone();
    let name = ansi(&h.name);
    // the parts of the same file in the folder, the one just received first
    let mut parts: Vec<Vec<Part>> = (0..h.parts).map(|_| Vec::new()).collect();
    let own = path.file_name();
    parts[h.part as usize - 1].push(received);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let file_name = e.file_name();
            if Some(file_name.as_os_str()) == own
                || !is_part_name(&file_name.to_string_lossy())
                || !p.is_file()
            {
                continue;
            }
            let Some(other) = read_part(&p) else { continue };
            let o = &other.header;
            if o.parts == h.parts && o.size == h.size && o.name.eq_ignore_ascii_case(&h.name) {
                parts[o.part as usize - 1].push(other);
            }
        }
    }
    let missing: Vec<bool> = parts.iter().map(Vec::is_empty).collect();
    if missing.iter().any(|&m| m) {
        return Some(SevenPlusOutcome::Missing { name, missing });
    }
    // of copies of a part, the first that decodes without damage
    let mut data = Vec::new();
    let mut damaged: Vec<(u32, usize)> = Vec::new();
    for (n, copies) in parts.iter().enumerate() {
        let decoded: Vec<_> = copies.iter().filter_map(decode_part).collect();
        let Some((d, bad)) = decoded
            .iter()
            .find(|(_, bad)| bad.is_empty())
            .or_else(|| decoded.iter().min_by_key(|(_, bad)| bad.len()))
        else {
            return Some(SevenPlusOutcome::PartIncomplete { name, part: n as u32 + 1 });
        };
        damaged.extend(bad.iter().map(|&i| (n as u32 + 1, i)));
        data.extend_from_slice(d);
    }
    if (data.len() as u64) < h.size {
        return Some(SevenPlusOutcome::PartIncomplete { name, part: h.parts });
    }
    data.truncate(h.size as usize);
    if !damaged.is_empty() {
        let err_file = write_error_report(dir, &h, &damaged);
        return Some(SevenPlusOutcome::Damaged { name, lines: damaged.len(), err_file });
    }
    let wanted = dir.join(receive_file_name(&h.name, "7plus.bin", dir));
    let written = create_unique(&wanted).and_then(|(file, mut f)| {
        use std::io::Write;
        f.write_all(&data).and_then(|_| f.sync_all()).map(|_| file.clone()).inspect_err(|_| {
            drop(f);
            let _ = std::fs::remove_file(&file);
        })
    });
    let file = match written {
        Ok(f) => f,
        Err(e) => return Some(SevenPlusOutcome::WriteError { file: wanted, error: e.to_string() }),
    };
    let mut not_deleted = Vec::new();
    if delete_parts {
        for p in parts.iter().flatten() {
            if std::fs::remove_file(&p.path).is_err() {
                not_deleted.push(p.path.clone());
            }
        }
    }
    Some(SevenPlusOutcome::Decoded { file, not_deleted })
}

/// The error report 7PLUS writes for lines that could not be decoded, as `name.err` next to
/// the parts: the sender's 7PLUS makes a correction file from it.
fn write_error_report(dir: &Path, h: &Header, damaged: &[(u32, usize)]) -> Option<PathBuf> {
    let block_lines = h.block_lines;
    let upper = h.name.to_ascii_uppercase();
    let base = match upper.iter().rposition(|&b| b == b'.') {
        Some(p) => &upper[..p],
        None => &upper[..],
    };
    let mut text: Vec<String> = vec![
        format!(" go_text. {}.ERR", ansi(base)),
        format!("7PLUS error report: {} {:03X} {}", ansi(&upper), block_lines, h.size),
    ];
    text.extend(damaged.iter().map(|(p, l)| format!("{p:02X} {l:03X}")));
    text.extend(["FFF", "[0]", "00", "________", " stop_text."].map(String::from));
    let mut bytes = Vec::new();
    for t in text {
        bytes.extend_from_slice(&crate::common::to_ansi(&t));
        bytes.extend_from_slice(LINE_END.as_bytes());
    }
    let name = format!("{}.err", ansi(base).to_ascii_lowercase());
    let path = dir.join(receive_file_name(&crate::common::to_ansi(&name), "7plus.err", dir));
    std::fs::write(&path, bytes).ok().map(|_| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encodes 62 bytes as a code line with line number `n` (as 7PLUS does).
    fn encode_line(data: &[u8], n: usize) -> Vec<u8> {
        let code = code_table();
        let mut bytes = [0u8; LINE_BYTES];
        bytes[..data.len()].copy_from_slice(data);
        let mut l = Vec::with_capacity(LINE_LEN);
        for half in 0..2 {
            // bit stream of the 31 bytes, cut into 8 numbers of 31 bits
            let bit = |i: usize| (bytes[half * 31 + i / 8] >> (7 - i % 8)) & 1;
            for g in 0..8 {
                let mut v: u64 = 0;
                for i in 0..31 {
                    v = (v << 1) | u64::from(bit(g * 31 + i));
                }
                for _ in 0..4 {
                    l.push(code[(v % 216) as usize]);
                    v /= 216;
                }
            }
        }
        let crc = u64::from(crc16(&l, 0) & 0x3FFF);
        let mut v = ((n as u64 & 0x1FF) << 14) | crc;
        for _ in 0..3 {
            l.push(code[(v % 216) as usize]);
            v /= 216;
        }
        let mut c = 0u16;
        for &b in l.iter().rev() {
            c = crc16(&[b], c);
        }
        let c = c & 0x7FFF;
        l.push(code[usize::from(c % 216)]);
        l.push(code[usize::from(c / 216)]);
        l
    }

    /// The parts of `data` as the receiver stores them, `lines` code lines each.
    fn encode(data: &[u8], name: &str, lines: usize) -> Vec<Vec<u8>> {
        let chunks: Vec<&[u8]> = data.chunks(LINE_BYTES).collect();
        let parts: Vec<&[&[u8]]> = chunks.chunks(lines).collect();
        let count = parts.len();
        parts
            .iter()
            .enumerate()
            .map(|(p, part)| {
                let mut f = format!(
                    " go_7+. {:03} of {:03} {:<12} {:07} {:04X} {:03X} (7PLUS v2.2) \r\n",
                    p + 1,
                    count,
                    name,
                    data.len(),
                    part.len() * 64,
                    lines
                )
                .into_bytes();
                for (i, c) in part.iter().enumerate() {
                    f.extend(encode_line(c, i));
                    f.extend_from_slice(b"\r\n");
                }
                f.extend(
                    format!(" stop_7+. ({}.P{:02X}/{:02X}) [0]\r\n", name, p + 1, count).bytes(),
                );
                f
            })
            .collect()
    }

    fn sample(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 + i / 300) as u8).collect()
    }

    #[test]
    fn alphabet() {
        let code = code_table();
        assert_eq!(code[0], b'!');
        assert_eq!(code[9], b'+');
        assert_eq!(code[93], 0x80);
        assert_eq!(code[110], 0x92);
        assert_eq!(code[215], 0xFC);
        assert!(!code.contains(&b'*') && !code.contains(&b' '));
    }

    #[test]
    fn lines_round_trip() {
        for n in [0usize, 1, 31, 61, 62] {
            let d = sample(n);
            let l = encode_line(&d, 5);
            assert_eq!(l.len(), LINE_LEN);
            assert!(crc14_ok(&l) && crc15_ok(&l));
            assert_eq!(&decode_line(&l)[..n], &d[..]);
        }
    }

    #[test]
    fn one_character_is_repaired() {
        let l = encode_line(&sample(62), 0);
        let mut changed = l.clone();
        changed[10] = if changed[10] == b'A' { b'B' } else { b'A' };
        assert_eq!(repair_line(&changed), Some(l.clone()));
        let mut lost = l.clone();
        lost.remove(30);
        assert_eq!(repair_line(&lost), Some(l.clone()));
        let mut extra = l.clone();
        extra.insert(40, b'x');
        assert_eq!(repair_line(&extra), Some(l));
    }

    #[test]
    fn header() {
        let h = parse_header(b" go_7+. 002 of 003 TEST.ZIP     0012345 0A80 02A (7PLUS v2.2) ")
            .unwrap();
        assert_eq!((h.part, h.parts, h.size, h.lines), (2, 3, 12345, 42));
        assert_eq!(h.name, b"TEST.ZIP");
        assert!(parse_header(b" go_7+. 004 of 003 X 0000001 0040").is_none());
        assert!(parse_header(b" go_7+. ").is_none());
    }

    #[test]
    fn decodes_when_all_parts_are_there() {
        let dir = crate::tests::TempDir::new("sp1");
        let data = sample(1000);
        let parts = encode(&data, "TEST.BIN", 6);
        assert_eq!(parts.len(), 3);
        let path = |n: usize| dir.path().join(format!("TEST.p{n:02X}"));
        std::fs::write(path(1), &parts[0]).unwrap();
        std::fs::write(path(3), &parts[2]).unwrap();
        assert_eq!(
            decode_received(&path(3), true),
            Some(SevenPlusOutcome::Missing {
                name: "TEST.BIN".into(),
                missing: vec![false, true, false]
            })
        );
        std::fs::write(path(2), &parts[1]).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, not_deleted }) = decode_received(&path(2), true)
        else {
            panic!("not decoded");
        };
        assert!(not_deleted.is_empty());
        assert_eq!(file, dir.path().join("TEST.BIN"));
        assert_eq!(std::fs::read(&file).unwrap(), data);
        assert!(!path(1).exists() && !path(2).exists() && !path(3).exists());
    }

    #[test]
    fn single_part_with_lf_and_mail_lines_around_it() {
        let dir = crate::tests::TempDir::new("sp2");
        let data = sample(62 * 4);
        let mut f = b"From: DL1ABC\nSubject: file\n\n".to_vec();
        f.extend(encode(&data, "A.TXT", 10).remove(0).into_iter().filter(|&b| b != b'\r'));
        f.extend_from_slice(b"73\n");
        let p = dir.path().join("a.7pl");
        std::fs::write(&p, f).unwrap();
        let Some(SevenPlusOutcome::Decoded { file, .. }) = decode_received(&p, false) else {
            panic!("not decoded");
        };
        assert_eq!(std::fs::read(file).unwrap(), data);
        assert!(p.exists());
    }

    #[test]
    fn damaged_lines_give_an_error_report() {
        let dir = crate::tests::TempDir::new("sp3");
        let data = sample(500);
        let mut part = encode(&data, "X.ZIP", 20).remove(0);
        // two characters wrong in the third code line: no repair
        let start = part.iter().position(|&b| b == b'\n').unwrap() + 1 + 2 * 71;
        part[start + 3] = if part[start + 3] == b'A' { b'B' } else { b'A' };
        part[start + 20] = if part[start + 20] == b'A' { b'B' } else { b'A' };
        let p = dir.path().join("X.7pl");
        std::fs::write(&p, part).unwrap();
        let Some(SevenPlusOutcome::Damaged { lines: 1, err_file: Some(err), .. }) =
            decode_received(&p, true)
        else {
            panic!("no error report");
        };
        let report = String::from_utf8(std::fs::read(err).unwrap()).unwrap();
        let lines: Vec<&str> = report.lines().collect();
        assert_eq!(lines[0], " go_text. X.ERR");
        assert_eq!(lines[1], "7PLUS error report: X.ZIP 014 500");
        assert_eq!(lines[2], "01 002");
        assert_eq!(lines[3], "FFF");
        assert!(p.exists());
        assert!(!dir.path().join("X.ZIP").exists());
    }

    #[test]
    fn a_lost_line_is_noticed() {
        let dir = crate::tests::TempDir::new("sp4");
        let part = encode(&sample(300), "Y.BIN", 20).remove(0);
        let mut lines: Vec<&[u8]> = part.split(|&b| b == b'\n').collect();
        lines.remove(2);
        let p = dir.path().join("Y.7pl");
        std::fs::write(&p, lines.join(&b'\n')).unwrap();
        assert!(matches!(
            decode_received(&p, true),
            Some(SevenPlusOutcome::PartIncomplete { part: 1, .. })
        ));
    }

    #[test]
    fn part_names() {
        assert!(is_part_name("TEST.P01") && is_part_name("a.p0F") && is_part_name("x.7PL"));
        assert!(!is_part_name("TEST.ZIP") && !is_part_name("p01") && !is_part_name("a.pxx"));
    }
}
