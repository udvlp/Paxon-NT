//! The journal of each console: the lines the core wrote to a channel ([`Event::Output`],
//! [`Event::LineMark`], [`Event::BoxListLine`]), as logical lines ([`JournalLine`]); the
//! console wraps them to its width. The core keeps the last `console_rows` lines of each
//! channel; a client fetches them with [`crate::Command::JournalPage`].
//!
//! With a folder ([`JournalFolder`]) each journal is kept in a file mapped into memory
//! (`Text Buffers\JournalNN.pxj`, see [`file`]): after every round of the core the lines that
//! changed are written into the mapping, and the system writes them to the file, also when the
//! program is killed or crashes. A channel without a journal file takes over the console
//! buffer of earlier versions of this program (`BufferNN.pxm`) or, at the very first start, of
//! the earlier Paxon (Delphi, `BufferNN.pxn`): see `legacy`.

mod file;
mod legacy;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::api::{Event, JournalLine, JournalRun, LineMark, OutputKind};

use file::JournalFile;

/// The longest line in bytes: a stream without line ends is broken there, so that the
/// journal and its file stay bounded and a line fits a page (CC-32).
pub const MAX_LINE: usize = 4096;

/// Where the journals are kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalFolder {
    /// The folder of the journal files (`Text Buffers` in the program's data folder).
    pub dir: PathBuf,
    /// The console buffers of the earlier Paxon, taken over if `dir` does not exist yet.
    pub legacy: Option<PathBuf>,
}

/// The journal file of channel `no` (the monitor is 0).
fn journal_file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Journal{no:02X}.pxj"))
}

/// The console buffer of channel `no` of earlier versions of this program.
fn pxm_file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Buffer{no:02X}.pxm"))
}

/// The highest channel that has a journal (or a buffer of an earlier version) in `dir`; the
/// monitor, 0, does not count. For a start that does not know the number of channels.
pub fn highest_channel(dir: &Path) -> Option<usize> {
    (1..=255).rev().find(|&no| journal_file(dir, no).exists() || pxm_file(dir, no).exists())
}

/// The journal of one channel; also for a client that keeps a copy.
pub struct Journal {
    rows: usize,
    lines: VecDeque<JournalLine>,
    /// The number of the next line begun.
    next_no: u64,
    /// The first line changed since the journal was last saved; the lines after it changed too.
    dirty: Option<u64>,
    file: Option<JournalFile>,
    /// A file that could not be made, to be logged.
    error: Option<String>,
}

/// A line that is complete keeps no room to grow: a journal holds up to 30 000 of them, and
/// the vector of the runs alone makes room for four at the first (a third of a line).
fn trim(line: &mut JournalLine) {
    line.runs.shrink_to_fit();
    for r in &mut line.runs {
        r.text.shrink_to_fit();
    }
}

impl Journal {
    /// An empty journal in memory.
    pub fn new(rows: usize) -> Journal {
        Journal {
            rows: rows.max(1),
            lines: VecDeque::new(),
            next_no: 0,
            dirty: None,
            file: None,
            error: None,
        }
    }

    /// The journal of `channel` from its file in `folder` (made if there is none; the old
    /// buffers taken over). `first`: the folder did not exist before this start, the earlier
    /// Paxon's buffers are taken over. A file that cannot be made is logged; the journal then
    /// stays in memory ([`Journal::take_error`]).
    pub fn open(channel: usize, rows: usize, folder: &JournalFolder, first: bool) -> Journal {
        let mut j = Journal::new(rows);
        let path = journal_file(&folder.dir, channel);
        let old = pxm_file(&folder.dir, channel);
        let read = |p: &Path| std::fs::read(p).ok();
        let (lines, next_no, taken) =
            if let Some((lines, next)) = read(&path).and_then(|b| file::read(&b)) {
                (lines, next, None)
            } else if let Some(lines) = read(&old).and_then(|b| legacy::read_pxm(&b, channel)) {
                (lines, 0, Some(old))
            } else if let Some(lines) = first
                .then_some(folder.legacy.as_deref())
                .flatten()
                .and_then(|d| read(&d.join(format!("Buffer{channel:02X}.pxn"))))
                .and_then(|b| legacy::read_pxn(&b, channel))
            {
                (lines, 0, None)
            } else {
                (Vec::new(), 0, None)
            };
        j.set_lines(lines, next_no);
        match JournalFile::create(&path, j.rows) {
            Ok(f) => {
                j.file = Some(f);
                j.dirty = Some(0);
                j.save();
                if let Some(old) = taken {
                    let _ = std::fs::remove_file(old);
                }
            }
            Err(e) => j.error = Some(format!("{}: {e}", path.display())),
        }
        j
    }

    /// Sets the lines (oldest first), of which the last that fit are kept; numbered on from
    /// `next_no` where they have no numbers of their own.
    fn set_lines(&mut self, lines: Vec<JournalLine>, next_no: u64) {
        let skip = lines.len().saturating_sub(self.rows);
        self.lines = lines.into_iter().skip(skip).collect();
        let mut next = self.lines.front().map_or(0, |l| l.no);
        for l in &mut self.lines {
            trim(l);
            if l.no < next {
                l.no = next;
            }
            // (a damaged file's numbers do not overflow, CC-33)
            next = l.no.saturating_add(1);
        }
        self.next_no = next.max(next_no);
        self.dirty = Some(0);
    }

    fn touch(&mut self, no: u64) {
        self.dirty = Some(self.dirty.map_or(no, |d| d.min(no)));
    }

    /// Whether what is written next begins a line.
    pub(crate) fn at_line_start(&self) -> bool {
        self.lines.back().is_none_or(|l| l.end.is_some() || l.runs.is_empty())
    }

    /// The open last line, begun if the last line is ended (or there is none).
    fn open_line(&mut self) -> &mut JournalLine {
        if self.lines.back().is_none_or(|l| l.end.is_some()) {
            if self.lines.len() >= self.rows {
                self.lines.pop_front();
            }
            self.lines.push_back(JournalLine { no: self.next_no, ..JournalLine::default() });
            self.next_no = self.next_no.saturating_add(1);
        }
        let no = self.lines.back().expect("a line").no;
        self.touch(no);
        self.lines.back_mut().expect("a line")
    }

    /// `text` of `kind` written at `time` (seconds since 1970, UTC): "\n" ends a line.
    pub fn write(&mut self, kind: OutputKind, text: &str, time: i64) {
        let mut parts = text.split('\n').peekable();
        while let Some(part) = parts.next() {
            let part: String = part.chars().filter(|&c| c != '\r').collect();
            let mut rest = part.as_str();
            while !rest.is_empty() {
                let line = self.open_line();
                // (a line taken over from a file may be longer)
                let len = line.runs.iter().map(|r| r.text.len()).sum::<usize>();
                let room = MAX_LINE.saturating_sub(len);
                let mut cut = room.min(rest.len());
                while !rest.is_char_boundary(cut) {
                    cut -= 1;
                }
                let (now, later) = rest.split_at(cut);
                match line.runs.last_mut() {
                    _ if now.is_empty() => {}
                    Some(r) if r.kind == kind && r.time == time => r.text.push_str(now),
                    _ => {
                        // most lines have one run
                        if line.runs.is_empty() {
                            line.runs.reserve_exact(1);
                        }
                        line.runs.push(JournalRun { kind, time, text: now.into() })
                    }
                }
                rest = later;
                // full: the rest goes on in a line of its own
                if !rest.is_empty() {
                    line.end = Some(time);
                    trim(line);
                }
            }
            if parts.peek().is_some() {
                let line = self.open_line();
                line.end = Some(time);
                trim(line);
            }
        }
    }

    /// The cursor's line starts a status line of kind `mark`.
    pub fn mark(&mut self, mark: LineMark) {
        self.open_line().mark = Some(mark);
    }

    /// The line above the cursor's line is a line of a message list.
    pub fn list_line(&mut self) {
        let n = self.lines.len();
        let open = self.lines.back().is_some_and(|l| l.end.is_none());
        let at = if open { n.checked_sub(2) } else { n.checked_sub(1) };
        if let Some(l) = at.and_then(|i| self.lines.get_mut(i)) {
            l.list = true;
            let no = l.no;
            self.touch(no);
        }
    }

    /// Takes what an event writes to this journal, at `time` (seconds since 1970, UTC).
    pub fn take(&mut self, e: &Event, time: i64) {
        match e {
            Event::Output { kind, text, .. } => self.write(*kind, text, time),
            Event::LineMark { mark, .. } => self.mark(*mark),
            Event::BoxListLine { .. } => self.list_line(),
            _ => {}
        }
    }

    /// The last `count` lines before line `before` (None: the newest), oldest first.
    pub fn page(&self, before: Option<u64>, count: usize) -> Vec<JournalLine> {
        let end = before.map_or(self.lines.len(), |b| self.lines.partition_point(|l| l.no < b));
        let start = end.saturating_sub(count);
        self.lines.range(start..end).cloned().collect()
    }

    /// Empties the journal; the numbers go on.
    pub fn clear(&mut self) {
        self.lines.clear();
        self.dirty = Some(self.next_no);
        if let Some(f) = &mut self.file {
            f.clear(self.next_no);
        }
    }

    /// Keeps `rows` lines from now on, the last ones of those there are; the file is made
    /// anew in its new size.
    pub fn resize(&mut self, rows: usize) {
        let rows = rows.max(1);
        if rows == self.rows {
            return;
        }
        self.rows = rows;
        while self.lines.len() > rows {
            self.lines.pop_front();
        }
        if let Some(path) = self.file.take().map(|f| f.path().to_path_buf()) {
            match JournalFile::create(&path, rows) {
                Ok(f) => self.file = Some(f),
                Err(e) => self.error = Some(format!("{}: {e}", path.display())),
            }
        }
        self.dirty = Some(0);
    }

    /// Writes the lines changed since the last time into the file.
    pub fn save(&mut self) {
        let Some(from) = self.dirty.take() else { return };
        let Some(f) = &mut self.file else { return };
        let start = self.lines.partition_point(|l| l.no < from);
        f.write(self.lines.range(start..), self.next_no);
    }

    /// The file written out to the disk (at the end).
    pub fn flush(&mut self) {
        self.save();
        if let Some(f) = &self.file {
            f.flush();
        }
    }

    /// The journal of a channel that is gone: its file removed.
    pub fn remove(mut self) {
        if let Some(path) = self.file.take().map(|f| f.path().to_path_buf()) {
            let _ = std::fs::remove_file(path);
        }
    }

    /// The error of a file that could not be made, once.
    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }
}

/// The files of the channels above `channels` in `dir` removed (the channels are gone).
pub(crate) fn remove_above(dir: &Path, channels: usize) {
    for no in channels + 1..=255 {
        let _ = std::fs::remove_file(journal_file(dir, no));
        let _ = std::fs::remove_file(pxm_file(dir, no));
    }
}

#[cfg(test)]
mod tests;
