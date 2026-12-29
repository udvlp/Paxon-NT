//! The file of a journal, mapped into memory: a ring of slots of fixed size, each holding a
//! piece of a line. A line takes as many slots as its text needs (most take one); the ring
//! has as many slots as the journal keeps lines.
//!
//! The layout (numbers little-endian): a header of 64 bytes (`PXJ`, 1, 0, 0, 0, 0; slots u32;
//! slot size u32; slots written u64; number of the next line u64), then the slots of
//! [`SLOT`] bytes: line number u64, piece u16 (0 for the first of a line), length of the text
//! u16, runs u8, flags u8 (1: the line is ended, 2: a line of a message list), mark u8 (0
//! none, 1 connected, 2 disconnected), a byte, end time i64, [`RUNS`] runs of 12 bytes (kind
//! u8, a byte, length u16, time i64), [`TEXT`] bytes of text (UTF-8). Slot `k` of all slots
//! written is at `k % slots`.

use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use memmap2::MmapMut;

use crate::api::{JournalLine, JournalRun, LineMark, OutputKind};

const MAGIC: &[u8; 8] = b"PXJ\x01\0\0\0\0";
const HEADER: usize = 64;
/// Runs in one slot.
const RUNS: usize = 8;
/// Bytes of text in one slot.
const TEXT: usize = 256;
const RUN_SIZE: usize = 12;
const TEXT_AT: usize = 24 + RUNS * RUN_SIZE;
pub(super) const SLOT: usize = TEXT_AT + TEXT;

const ENDED: u8 = 1;
const LIST: u8 = 2;

const KINDS: [OutputKind; 8] = [
    OutputKind::Received,
    OutputKind::Sent,
    OutputKind::Status,
    OutputKind::Info,
    OutputKind::MonitorRx,
    OutputKind::MonitorTx,
    OutputKind::MonitorText,
    OutputKind::MonitorLocal,
];

fn kind_byte(k: OutputKind) -> u8 {
    KINDS.iter().position(|&x| x == k).unwrap_or(2) as u8
}

fn mark_byte(m: Option<LineMark>) -> u8 {
    match m {
        None => 0,
        Some(LineMark::Connected) => 1,
        Some(LineMark::Disconnected) => 2,
    }
}

fn mark_of(b: u8) -> Option<LineMark> {
    match b {
        1 => Some(LineMark::Connected),
        2 => Some(LineMark::Disconnected),
        _ => None,
    }
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(b[at..at + 2].try_into().expect("2 bytes"))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

fn i64_at(b: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(b[at..at + 8].try_into().expect("8 bytes"))
}

/// One slot's share of a line: its runs as (kind, time, text).
type Piece<'a> = Vec<(OutputKind, i64, &'a str)>;

/// The pieces of a line, each fitting a slot; a line without text has one empty piece.
fn pieces(line: &JournalLine) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let (mut cur, mut len): (Piece, usize) = (Vec::new(), 0);
    for r in &line.runs {
        let mut rest = r.text.as_str();
        while !rest.is_empty() {
            let room = TEXT - len;
            let mut cut = room.min(rest.len());
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            if cut == 0 || cur.len() == RUNS {
                out.push(std::mem::take(&mut cur));
                len = 0;
                continue;
            }
            cur.push((r.kind, r.time, &rest[..cut]));
            len += cut;
            rest = &rest[cut..];
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

/// Gives `f` its room on the disk; `before`: its length until now, which it gets back if there
/// is not enough. A file made longer has holes there (and one of an earlier version wherever
/// nothing was written), and a write through the mapping into a hole of a full disk ends the
/// process (SIGBUS) instead of failing. NTFS has no holes in such a file.
#[cfg(unix)]
fn fill_holes(f: &std::fs::File, before: u64) -> std::io::Result<()> {
    use std::os::unix::fs::{FileExt, MetadataExt};
    let m = f.metadata()?;
    if m.len() <= before && m.blocks() * 512 >= m.len() {
        return Ok(());
    }
    // what is there written again takes its room and loses nothing if that fails
    let mut data = vec![0; m.len() as usize];
    let filled = f.read_exact_at(&mut data, 0).and_then(|()| f.write_all_at(&data, 0));
    if filled.is_err() {
        let _ = f.set_len(before);
    }
    filled
}

/// A journal's file, mapped.
pub(super) struct JournalFile {
    path: PathBuf,
    map: MmapMut,
    slots: usize,
    /// Slots written in all, the next one free.
    written: u64,
    /// The first slot of each line written, by its number.
    firsts: VecDeque<(u64, u64)>,
}

impl JournalFile {
    /// Makes the file (or takes it over, emptied) for `slots` slots.
    pub fn create(path: &Path, slots: usize) -> std::io::Result<JournalFile> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let f =
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        #[cfg(unix)]
        let before = f.metadata()?.len();
        f.set_len((HEADER + slots * SLOT) as u64)?;
        #[cfg(unix)]
        fill_holes(&f, before)?;
        // SAFETY: the file is this core's own (one core per data folder, the lock
        // `paxon-folder.lock` of `paxon_link::folder`); nothing else changes it while it is
        // mapped
        let mut map = unsafe { MmapMut::map_mut(&f)? };
        map[..8].copy_from_slice(MAGIC);
        map[8..12].copy_from_slice(&(slots as u32).to_le_bytes());
        map[12..16].copy_from_slice(&(SLOT as u32).to_le_bytes());
        let mut f = JournalFile {
            path: path.to_path_buf(),
            map,
            slots,
            written: 0,
            firsts: VecDeque::new(),
        };
        f.write_header(0);
        Ok(f)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn write_header(&mut self, next_no: u64) {
        self.map[16..24].copy_from_slice(&self.written.to_le_bytes());
        self.map[24..32].copy_from_slice(&next_no.to_le_bytes());
    }

    /// Empty from now on.
    pub fn clear(&mut self, next_no: u64) {
        self.written = 0;
        self.firsts.clear();
        self.write_header(next_no);
    }

    /// Writes `lines`, the last lines of the journal from the first that changed on, over
    /// their old slots.
    pub fn write<'a>(&mut self, lines: impl Iterator<Item = &'a JournalLine>, next_no: u64) {
        let mut lines = lines.peekable();
        if let Some(first) = lines.peek() {
            let i = self.firsts.partition_point(|&(no, _)| no < first.no);
            if let Some(&(_, slot)) = self.firsts.get(i) {
                self.written = slot;
            }
            self.firsts.truncate(i);
        }
        for line in lines {
            self.firsts.push_back((line.no, self.written));
            for (n, piece) in pieces(line).iter().enumerate() {
                self.write_slot(line, n as u16, piece);
                self.written += 1;
            }
        }
        // the lines whose slots are written over are forgotten
        let oldest = self.written.saturating_sub(self.slots as u64);
        while self.firsts.front().is_some_and(|&(_, s)| s < oldest) {
            self.firsts.pop_front();
        }
        self.write_header(next_no);
    }

    fn write_slot(&mut self, line: &JournalLine, n: u16, piece: &Piece) {
        let at = HEADER + (self.written % self.slots as u64) as usize * SLOT;
        let s = &mut self.map[at..at + SLOT];
        let len: usize = piece.iter().map(|r| r.2.len()).sum();
        s[0..8].copy_from_slice(&line.no.to_le_bytes());
        s[8..10].copy_from_slice(&n.to_le_bytes());
        s[10..12].copy_from_slice(&(len as u16).to_le_bytes());
        s[12] = piece.len() as u8;
        s[13] = if line.end.is_some() { ENDED } else { 0 } | if line.list { LIST } else { 0 };
        s[14] = mark_byte(line.mark);
        s[16..24].copy_from_slice(&line.end.unwrap_or(0).to_le_bytes());
        let mut text = TEXT_AT;
        for (i, &(kind, time, t)) in piece.iter().enumerate() {
            let r = 24 + i * RUN_SIZE;
            s[r] = kind_byte(kind);
            s[r + 2..r + 4].copy_from_slice(&(t.len() as u16).to_le_bytes());
            s[r + 4..r + 12].copy_from_slice(&time.to_le_bytes());
            s[text..text + t.len()].copy_from_slice(t.as_bytes());
            text += t.len();
        }
    }

    pub fn flush(&self) {
        let _ = self.map.flush();
    }
}

/// The lines of a journal file and the number of the next line; None if it is none. A line
/// whose first slots were written over is left out, and so is one with a damaged slot
/// (CC-33).
pub(super) fn read(b: &[u8]) -> Option<(Vec<JournalLine>, u64)> {
    if b.len() < HEADER || &b[..8] != MAGIC {
        return None;
    }
    let (slots, size) = (u32_at(b, 8) as usize, u32_at(b, 12) as usize);
    let length = slots.checked_mul(SLOT).and_then(|n| n.checked_add(HEADER));
    if slots == 0 || size != SLOT || Some(b.len()) != length {
        return None;
    }
    let (written, next_no) = (u64_at(b, 16), u64_at(b, 24));
    let mut lines: Vec<JournalLine> = Vec::new();
    // the piece the last line read expects next
    let mut expect: Option<(u64, u16)> = None;
    for k in written.saturating_sub(slots as u64)..written {
        let at = HEADER + (k % slots as u64) as usize * SLOT;
        let s = &b[at..at + SLOT];
        let (no, n) = (u64_at(s, 0), u16_at(s, 8));
        if n == 0 {
            let flags = s[13];
            lines.push(JournalLine {
                no,
                runs: Vec::new(),
                end: (flags & ENDED != 0).then(|| i64_at(s, 16)),
                mark: mark_of(s[14]),
                list: flags & LIST != 0,
            });
        } else if expect != Some((no, n)) {
            // the rest of a line whose start was written over (or was damaged)
            continue;
        }
        expect = n.checked_add(1).map(|next| (no, next));
        let line = lines.last_mut().expect("a line");
        if slot_runs(s, n, line).is_none() {
            // damaged: the line goes, the others stay
            lines.pop();
            expect = None;
        }
    }
    Some((lines, next_no))
}

/// The runs of the slot `s`, piece `n` of `line`, added to it; None if the slot is damaged.
fn slot_runs(s: &[u8], n: u16, line: &mut JournalLine) -> Option<()> {
    let (len, runs) = (u16_at(s, 10) as usize, s[12] as usize);
    if len > TEXT || runs > RUNS {
        return None;
    }
    // room for these runs only: trimmed afterwards, the lines of a whole journal would leave
    // gaps between them
    line.runs.reserve_exact(runs);
    let mut text = TEXT_AT;
    for i in 0..runs {
        let r = 24 + i * RUN_SIZE;
        let kind = *KINDS.get(s[r] as usize)?;
        let l = u16_at(s, r + 2) as usize;
        let time = i64_at(s, r + 4);
        if text + l > TEXT_AT + len {
            return None;
        }
        let t = String::from_utf8_lossy(&s[text..text + l]);
        text += l;
        match line.runs.last_mut() {
            // a run cut between two slots
            Some(last) if n > 0 && i == 0 && last.kind == kind && last.time == time => {
                last.text.push_str(&t)
            }
            _ => line.runs.push(JournalRun { kind, time, text: t.into_owned() }),
        }
    }
    Some(())
}
