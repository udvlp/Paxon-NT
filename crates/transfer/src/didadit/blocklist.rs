//! The received ranges of a file and their index file (`.pxi`).

use std::path::Path;

use crate::common::*;

/// Received ranges of the file, sorted and merged, inclusive ends.
#[derive(Clone, Debug, Default)]
pub struct BlockList {
    ranges: Vec<(i64, i64)>,
    pub size: i64,
    pub call: String,
}

impl BlockList {
    /// Nothing received yet of a file of `size` bytes from `call`.
    pub(crate) fn new(size: i64, call: &str) -> BlockList {
        BlockList { ranges: Vec::new(), size, call: call.to_uppercase() }
    }

    /// Adds a received range; returns the number of bytes received in total. An invalid range
    /// (from the remote station) is ignored.
    pub fn add(&mut self, offset: i64, length: i64) -> i64 {
        if offset >= 0 && length > 0 && offset <= i64::from(i32::MAX) - length {
            let (mut from, mut to) = (offset, offset + length - 1);
            let mut merged = Vec::with_capacity(self.ranges.len() + 1);
            let mut placed = false;
            for &(f, t) in &self.ranges {
                if t + 1 < from {
                    merged.push((f, t));
                } else if to + 1 < f {
                    if !placed {
                        merged.push((from, to));
                        placed = true;
                    }
                    merged.push((f, t));
                } else {
                    from = from.min(f);
                    to = to.max(t);
                }
            }
            if !placed {
                merged.push((from, to));
            }
            self.ranges = merged;
        }
        self.received()
    }

    pub fn received(&self) -> i64 {
        self.ranges.iter().map(|(f, t)| t - f + 1).sum()
    }

    pub fn ranges(&self) -> &[(i64, i64)] {
        &self.ranges
    }

    /// The gaps up to `size`, at most `max`.
    pub fn requests(&self, max: usize) -> Vec<(i32, i32)> {
        let mut r = Vec::new();
        let mut from = 0i64;
        for &(f, t) in &self.ranges {
            let len = f - from;
            if len > 0 {
                r.push((from as i32, len as i32));
                if r.len() >= max {
                    return r;
                }
            }
            from = t + 1;
        }
        let len = self.size - from;
        if len > 0 && r.len() < max {
            r.push((from as i32, len as i32));
        }
        r
    }

    /// Marks the whole file as received (a complete partial file, which has no index); returns
    /// the resume offset, its size.
    pub(crate) fn set_complete(&mut self) -> i64 {
        self.ranges = if self.size > 0 { vec![(0, self.size - 1)] } else { Vec::new() };
        self.size
    }

    pub(crate) fn is_complete(&self) -> bool {
        matches!(self.ranges.first(), Some(&(0, t)) if t == self.size - 1)
    }

    /// Writes the ranges of an incomplete file, or removes the index file when the file
    /// is complete (resumed at its end then, see [`crate::storage`]) or nothing was received.
    pub fn write_index(&self, path: &Path) -> std::io::Result<()> {
        if !self.ranges.is_empty() && !self.is_complete() {
            let e = LINE_END;
            let mut s = format!("[File]{e}CALL={}{e}SIZE={}{e}[Blocks]{e}", self.call, self.size);
            for (n, (f, t)) in self.ranges.iter().enumerate() {
                s.push_str(&format!("{n:04}={f},{t}{e}"));
            }
            portable::fs::write(path, s)
        } else {
            match portable::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        }
    }

    /// The resume offset from the index file (end of the last received range), or `None` if there
    /// is no index file or it belongs to another callsign or size. Clears the list first.
    pub fn read_index(&mut self, path: &Path) -> Option<i64> {
        self.ranges.clear();
        let text = portable::fs::read(path).ok()?;
        let ini = Ini::parse(&text);
        let call = ini.get("File", "CALL");
        if call.is_empty() || call != self.call {
            return None;
        }
        if i64::from(str_to_int_def(&ini.get("File", "SIZE"), -1)) != self.size {
            return None;
        }
        // The entries 0000, 0001, ... up to the first one missing; looked up in a map and merged
        // in one pass, so a long index costs no more than its length.
        let blocks = ini.section("Blocks");
        let mut ranges = Vec::new();
        let mut result = 0;
        for n in 0.. {
            let Some(s) = blocks.get(format!("{n:04}").as_str()) else { break };
            let Some(i) = s.find(',') else { break };
            if i == 0 {
                break;
            }
            let from = i64::from(str_to_int_def(&s[..i], -1));
            let to = i64::from(str_to_int_def(&s[i + 1..], -1));
            if from >= 0 && to >= from && to < self.size {
                ranges.push((from, to));
                result = result.max(to + 1);
            }
        }
        ranges.sort_unstable();
        for (from, to) in ranges {
            match self.ranges.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ => self.ranges.push((from, to)),
            }
        }
        Some(result)
    }
}

/// Minimal reader for the INI-style index files (CR LF or LF, names without case).
struct Ini {
    entries: Vec<(String, String, String)>,
}

impl Ini {
    fn parse(text: &[u8]) -> Self {
        let mut entries = Vec::new();
        let mut section = String::new();
        for line in string_list(text) {
            let l = ansi(&line);
            let l = l.trim();
            if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = s.trim().to_string();
            } else if let Some((k, v)) = l.split_once('=') {
                entries.push((section.clone(), k.trim().to_string(), v.trim().to_string()));
            }
        }
        Self { entries }
    }

    fn get(&self, section: &str, key: &str) -> String {
        self.entries
            .iter()
            .find(|(s, k, _)| s.eq_ignore_ascii_case(section) && k.eq_ignore_ascii_case(key))
            .map(|(_, _, v)| v.clone())
            .unwrap_or_default()
    }

    /// The entries of a section by name (as written; the first of a name counts).
    fn section(&self, section: &str) -> std::collections::HashMap<&str, &str> {
        let mut map = std::collections::HashMap::new();
        for (s, k, v) in &self.entries {
            if s.eq_ignore_ascii_case(section) {
                map.entry(k.as_str()).or_insert(v.as_str());
            }
        }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_list_merges_and_requests() {
        let mut l = BlockList { size: 100, ..Default::default() };
        assert_eq!(l.add(10, 10), 10);
        assert_eq!(l.add(30, 10), 20);
        assert_eq!(l.add(20, 10), 30); // joins both
        assert_eq!(l.ranges(), &[(10, 39)]);
        assert_eq!(l.add(5, 10), 35); // overlaps the start
        assert_eq!(l.add(-1, 5), 35);
        assert_eq!(l.add(60, 5), 40);
        assert_eq!(l.requests(10), vec![(0, 5), (40, 20), (65, 35)]);
        assert_eq!(l.requests(2), vec![(0, 5), (40, 20)]);
        l.add(0, 100);
        assert!(l.requests(10).is_empty());
        assert!(l.is_complete());
    }

    #[test]
    fn index_file_round_trip() {
        let dir = crate::tests::TempDir::new("idx");
        let p = dir.path().join("x.pxi");
        let mut l = BlockList { size: 1000, call: "DL1ABC".into(), ..Default::default() };
        l.add(0, 100);
        l.add(200, 50);
        l.write_index(&p).unwrap();
        let mut r = BlockList { size: 1000, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(r.read_index(&p), Some(250));
        assert_eq!(r.ranges(), &[(0, 99), (200, 249)]);
        // Other callsign or size: not this transfer.
        let mut o = BlockList { size: 1000, call: "DL2XYZ".into(), ..Default::default() };
        assert_eq!(o.read_index(&p), None);
        let mut o = BlockList { size: 999, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(o.read_index(&p), None);
        // An index file with CR LF.
        portable::fs::write(&p, "[File]\r\nCALL=DL1ABC\r\nSIZE=1000\r\n[Blocks]\r\n0000=5,9\r\n")
            .unwrap();
        assert_eq!(r.read_index(&p), Some(10));
        // Entries in any order, overlapping and adjoining; the list ends at the first gap in
        // the numbering.
        let text = "[File]\nCALL=DL1ABC\nSIZE=1000\n[Blocks]\n0000=200,249\n0001=0,99\n\
                    0002=100,150\n0003=120,130\n0005=500,600\n";
        portable::fs::write(&p, text).unwrap();
        assert_eq!(r.read_index(&p), Some(250));
        assert_eq!(r.ranges(), &[(0, 150), (200, 249)]);
        // a long index
        let mut text = "[File]\nCALL=DL1ABC\nSIZE=1000000\n[Blocks]\n".to_string();
        for n in 0..5000 {
            text.push_str(&format!("{n:04}={},{}\n", n * 100, n * 100 + 49));
        }
        portable::fs::write(&p, text).unwrap();
        let mut big = BlockList { size: 1_000_000, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(big.read_index(&p), Some(499_950));
        assert_eq!(big.ranges().len(), 5000);
        assert_eq!(big.received(), 250_000);
        // Complete: the index file goes.
        l.add(0, 1000);
        l.write_index(&p).unwrap();
        assert!(!p.exists());
    }
}
