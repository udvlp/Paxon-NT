//! The text of the consoles across restarts and crashes: each console
//! has a file `Text Buffers\BufferNN.pxm` mapped into memory, a ring of its lines. After every
//! event the lines that changed are written into the mapping; the system writes them to the
//! file, also when the program is killed or crashes.
//!
//! At the first start the buffers of the earlier Paxon (Delphi), mapped files `BufferNN.pxn`
//! as well, are taken over; files `.pxb` of earlier versions of this program once.
//!
//! The layout of a `.pxm` file (numbers little-endian): a header of 64 bytes (`PXCM`, 1, 0,
//! 0, 0; cols u32; rows u32; scrolled u64; cursor column u32; text colour u8; 3 bytes; last
//! line number u32), then `rows` slots of `20 + 5 * cols` bytes: line number u32, line type
//! u8, image u8, wrapped u8 (1: the line goes on from the one before, wrapped at its end), a
//! byte, time i64, length u32, `cols` characters u32, `cols` colours u8.
//! Line `y` of the console is in slot `(scrolled + y) % rows`.
//!
//! The text written ahead in a channel's input line, not sent yet, is kept as well, in
//! `InputNN.txt` (`ahead`, `encode_input`), written whenever the input line has changed;
//! an input line without such text has no file.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use memmap2::MmapMut;
use widgets::console::{Buffer, LineHeader};
use widgets::inputline::InputLine;
use widgets::window::Context;
use widgets::{Control, Fonts, Rect};

use super::{App, console_name, input_name};
use paxon::forms::main::id as main_win;

const MAGIC: &[u8; 8] = b"PXCM\x01\0\0\0";
const HEADER: usize = 64;
const SLOT_HEAD: usize = 20;

/// The folder of the buffers in the program's data folder.
fn folder(data: &Path) -> PathBuf {
    data.join("Text Buffers")
}

/// The file of channel `no` (the monitor is 0).
fn file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Buffer{no:02X}.pxm"))
}

/// The file of earlier versions of this program.
fn old_file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Buffer{no:02X}.pxb"))
}

/// The file of the input line of channel `no`.
fn input_file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Input{no:02X}.txt"))
}

const INPUT_MAGIC: &str = "PXIN 1";

/// The file of an input line: a line `PXIN 1`, a line of the lengths (in chars) of the runs of
/// new and sent text, alternating, starting with new text, then the text itself (UTF-8, lines
/// broken with LF).
fn encode_input(text: &str, sent: &[bool]) -> String {
    let mut runs = Vec::new();
    let (mut kind, mut n) = (false, 0usize);
    for &s in sent {
        if s != kind {
            runs.push(n);
            (kind, n) = (s, 0);
        }
        n += 1;
    }
    runs.push(n);
    let runs: Vec<String> = runs.iter().map(usize::to_string).collect();
    format!("{INPUT_MAGIC}\n{}\n{text}", runs.join(" "))
}

/// The text and which of its chars were sent, from a file [`encode_input`] made; None if it
/// is none.
fn decode_input(file: &str) -> Option<(&str, Vec<bool>)> {
    let rest = file.strip_prefix(INPUT_MAGIC)?.strip_prefix('\n')?;
    let (runs, text) = rest.split_once('\n')?;
    let mut sent = Vec::new();
    for (i, n) in runs.split(' ').enumerate() {
        let n: usize = n.parse().ok()?;
        // never more marks than the text has bytes (a damaged file)
        if n > text.len().saturating_sub(sent.len()) {
            return None;
        }
        sent.extend(std::iter::repeat_n(i % 2 == 1, n));
    }
    Some((text, sent))
}

fn slot_size(cols: usize) -> usize {
    SLOT_HEAD + 5 * cols
}

fn file_size(cols: usize, rows: usize) -> usize {
    HEADER + rows * slot_size(cols)
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

/// The buffer file of a console, mapped.
pub(super) struct BufferFile {
    map: MmapMut,
    cols: usize,
    rows: usize,
    /// The stamp of the console as last written.
    stamp: u64,
}

impl BufferFile {
    /// Makes (or takes over) the file for a console of `cols` × `rows`.
    fn create(path: &Path, cols: usize, rows: usize) -> std::io::Result<BufferFile> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let f =
            OpenOptions::new().read(true).write(true).create(true).truncate(false).open(path)?;
        f.set_len(file_size(cols, rows) as u64)?;
        // SAFETY: the file is this program's own (one program per settings folder, paxon.lock)
        let mut map = unsafe { MmapMut::map_mut(&f)? };
        map[..8].copy_from_slice(MAGIC);
        map[8..12].copy_from_slice(&(cols as u32).to_le_bytes());
        map[12..16].copy_from_slice(&(rows as u32).to_le_bytes());
        Ok(BufferFile { map, cols, rows, stamp: 0 })
    }

    /// Writes the cursor, the colour and the position of the ring.
    fn write_header(&mut self, buf: &Buffer) {
        let m = &mut self.map;
        m[16..24].copy_from_slice(&buf.scrolled().to_le_bytes());
        m[24..28].copy_from_slice(&(buf.cursor_x() as u32).to_le_bytes());
        m[28] = buf.text_color;
        m[32..36].copy_from_slice(&buf.last_abs_no().to_le_bytes());
    }

    /// Writes line `y` of `buf` into its slot.
    fn write_line(&mut self, buf: &Buffer, y: usize) {
        let (cols, rows) = (self.cols, self.rows);
        let slot = ((buf.scrolled() + y as u64) % rows as u64) as usize;
        let at = HEADER + slot * slot_size(cols);
        let s = &mut self.map[at..at + slot_size(cols)];
        let h = buf.header(y as i32).unwrap_or_default();
        s[0..4].copy_from_slice(&h.abs_no.to_le_bytes());
        s[4] = h.line_type;
        s[5] = h.image;
        s[6] = u8::from(h.wrapped);
        s[8..16].copy_from_slice(&h.time.to_le_bytes());
        let cells = buf.cells(y);
        let n = cells.len().min(cols);
        s[16..20].copy_from_slice(&(n as u32).to_le_bytes());
        for (i, &(c, color)) in cells[..n].iter().enumerate() {
            let at = SLOT_HEAD + 4 * i;
            s[at..at + 4].copy_from_slice(&u32::from(c).to_le_bytes());
            s[SLOT_HEAD + 4 * cols + i] = color;
        }
    }

    /// Writes `buf`: the lines `lines`, or all of them.
    fn write(&mut self, buf: &Buffer, lines: Option<&[usize]>) {
        self.write_header(buf);
        match lines {
            Some(lines) => {
                for &y in lines {
                    self.write_line(buf, y);
                }
            }
            None => {
                for y in 0..self.rows {
                    self.write_line(buf, y);
                }
            }
        }
        self.stamp = buf.stamp();
    }
}

/// The text of a `.pxm` file, into `buf`; false if it is none.
pub(super) fn read_pxm(bytes: &[u8], buf: &mut Buffer) -> bool {
    if bytes.len() < HEADER || &bytes[..8] != MAGIC {
        return false;
    }
    let (cols, rows) = (u32_at(bytes, 8) as usize, u32_at(bytes, 12) as usize);
    if cols == 0 || rows == 0 || cols > 4096 || bytes.len() != file_size(cols, rows) {
        return false;
    }
    let scrolled = u64::from_le_bytes(bytes[16..24].try_into().expect("8 bytes"));
    let lines = (0..rows)
        .map(|y| {
            let slot = ((scrolled + y as u64) % rows as u64) as usize;
            let s = &bytes[HEADER + slot * slot_size(cols)..][..slot_size(cols)];
            let h = LineHeader {
                abs_no: u32_at(s, 0),
                line_type: s[4],
                image: s[5],
                wrapped: s[6] & 1 != 0,
                time: i64::from_le_bytes(s[8..16].try_into().expect("8 bytes")),
            };
            let n = (u32_at(s, 16) as usize).min(cols);
            let cells = (0..n)
                .map(|i| {
                    let c = char::from_u32(u32_at(s, SLOT_HEAD + 4 * i)).unwrap_or('?');
                    (c, s[SLOT_HEAD + 4 * cols + i] & 15)
                })
                .collect();
            (cells, h)
        })
        .collect();
    buf.restore(u32_at(bytes, 24) as usize, bytes[28], u32_at(bytes, 32), lines);
    true
}

/// Where the earlier Paxon keeps its console buffers: `Ulf Haueisen\Paxon\Text Buffers` in
/// the roaming application data. Windows only.
pub fn legacy_text_buffers() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    dirs::config_dir().map(|d| d.join("Ulf Haueisen").join("Paxon").join("Text Buffers"))
}

/// Seconds since 1970 in local time (as the earlier Paxon stamped its lines) as seconds
/// since 1970 UTC.
fn local_to_utc(t: i64) -> i64 {
    if t == 0 {
        return 0;
    }
    let Ok(ts) = jiff::Timestamp::from_second(t) else { return t };
    let civil = ts.to_zoned_datetime(jiff::tz::TimeZone::UTC).datetime();
    civil.to_zoned_datetime(jiff::tz::TimeZone::system()).map_or(t, |z| z.timestamp().as_second())
}

/// The text of a buffer file of the earlier Paxon (format 4 and 5), into `buf`; false if it
/// is none. Its header (packed): signature 64 bytes, format u32, cols, rows, first line,
/// cursor x, cursor y (i32), last line number u32; then `rows` lines of `2 * cols + 20` bytes
/// (line number u32, time u32 in local time, length u8, line type u8, image u8, colour of the
/// line end u8, 8 bytes, `cols` characters in code page 1252, `cols` colours), the file twice
/// as large as the lines need.
fn read_pxn(bytes: &[u8], buf: &mut Buffer) -> bool {
    const HEAD: usize = 92;
    if bytes.len() < HEAD {
        return false;
    }
    let format = u32_at(bytes, 64);
    let (mut cols, mut rows) = (i32_at(bytes, 68), i32_at(bytes, 72));
    let first = i32_at(bytes, 76);
    if !(4..=5).contains(&format) {
        return false;
    }
    if rows == 0 {
        rows = 1250;
    }
    if !(1..=1_000_000).contains(&rows) {
        return false;
    }
    let data = bytes.len() - HEAD;
    if cols == 0 {
        // older files: the width from the size
        cols = (data / (2 * rows as usize)) as i32 - 20;
    }
    if !(1..=255).contains(&cols) || !(0..rows).contains(&first) {
        return false;
    }
    let (cols, rows, first) = (cols as usize, rows as usize, first as usize);
    if data != (cols + 20) * rows * 2 {
        return false;
    }
    let stride = 2 * cols + 20;
    let lines = (0..rows)
        .map(|y| {
            let idx = (y + first) % rows;
            let s = &bytes[HEAD + idx * stride..][..stride];
            let h = LineHeader {
                abs_no: u32_at(s, 0),
                time: local_to_utc(i64::from(u32_at(s, 4))),
                line_type: s[9],
                image: s[10],
                wrapped: false,
            };
            let n = (s[8] as usize).min(cols);
            let cells = (0..n)
                .map(|i| (paxcore::text::decode_byte(s[20 + i]), s[20 + cols + i] & 15))
                .collect();
            (cells, h)
        })
        .collect();
    buf.restore(i32_at(bytes, 80).max(0) as usize, 15, u32_at(bytes, 88), lines);
    true
}

/// At the start: the consoles of the main window get their saved text; the files of channels
/// no longer there are removed. `data`: the program's data folder (none: nothing is kept);
/// `legacy`: the buffers of the earlier Paxon, taken over if this program has none yet.
pub fn load_text_buffers(
    form: &mut Control,
    data: Option<&Path>,
    legacy: Option<&Path>,
    channels: usize,
) {
    let Some(dir) = data.map(folder) else { return };
    let first = !dir.exists();
    for no in 0..=channels {
        if let Some(il) = form.find_mut(&input_name(no)).and_then(|c| c.input.as_mut())
            && let Ok(f) = std::fs::read_to_string(input_file(&dir, no))
            && let Some((text, sent)) = decode_input(&f)
        {
            il.restore(text, &sent);
        }
        let Some(buf) = form.find_mut(&console_name(no)).and_then(|c| c.console.as_mut()) else {
            continue;
        };
        if std::fs::read(file(&dir, no)).is_ok_and(|b| read_pxm(&b, buf)) {
            continue;
        }
        if let Ok(b) = std::fs::read(old_file(&dir, no)) {
            buf.load(&b);
            let _ = std::fs::remove_file(old_file(&dir, no));
            continue;
        }
        if first
            && let Some(d) = legacy
            && let Ok(b) = std::fs::read(d.join(format!("Buffer{no:02X}.pxn")))
        {
            read_pxn(&b, buf);
        }
    }
    for no in channels + 1..=255 {
        let _ = std::fs::remove_file(file(&dir, no));
        let _ = std::fs::remove_file(old_file(&dir, no));
        let _ = std::fs::remove_file(input_file(&dir, no));
    }
}

/// The input lines of the main window `form`, laid out, scrolled to their caret: at the end of
/// the text kept from before the restart, so that its last line is in view with the caret.
/// The hidden ones (the channels not active) are not laid out; they are scrolled for the area
/// of the one shown, which they take when their channel becomes the active one.
pub fn input_lines_to_caret(form: &mut Control, fonts: &Fonts, channels: usize) {
    let shown = (0..=channels)
        .filter_map(|no| form.find(&input_name(no)))
        .find(|c| c.visible)
        .map(|c| Rect::new(0, 0, c.rect.w, c.rect.h));
    for no in 0..=channels {
        let Some(c) = form.find_mut(&input_name(no)) else { continue };
        let own = Rect::new(0, 0, c.rect.w, c.rect.h);
        let r = if c.visible { own } else { shown.unwrap_or(own) };
        let face = c.face(fonts);
        if let Some(il) = c.input.as_mut() {
            il.scroll_to_caret(&face, r);
        }
    }
}

/// The part of an input line kept across a restart, the text written ahead: the paragraphs
/// with text not yet sent, each whole (a paragraph sent in part keeps its sent part, marked),
/// with which chars of them were sent; None if all was sent. What was sent is the session's
/// past, which the input line keeps all session long, but not across a restart. Of more than
/// `KEPT_LINES` such paragraphs, the last ones.
fn ahead(text: &str, sent: &[bool]) -> Option<(String, Vec<bool>)> {
    let chars: Vec<char> = text.chars().collect();
    let is_sent = |i: usize| sent.get(i).copied().unwrap_or(false);
    let mut paragraphs = Vec::new();
    let mut start = 0;
    for end in (0..=chars.len()).filter(|&i| i == chars.len() || chars[i] == '\n') {
        if (start..end).any(|i| !is_sent(i)) {
            paragraphs.push(start..end);
        }
        start = end + 1;
    }
    let skip = paragraphs.len().saturating_sub(KEPT_LINES);
    let (mut kept, mut marks) = (String::new(), Vec::new());
    for p in paragraphs.into_iter().skip(skip) {
        if !marks.is_empty() {
            kept.push('\n');
            marks.push(false);
        }
        kept.extend(&chars[p.clone()]);
        marks.extend(p.map(is_sent));
    }
    (!marks.is_empty()).then_some((kept, marks))
}

/// The most lines of an input line kept across a restart.
const KEPT_LINES: usize = 20;

/// Writes the text written ahead in input line `il` to `path` (none: no file); a failure is
/// logged.
fn write_input(path: &Path, il: &InputLine) {
    let result = match ahead(il.text(), &il.sent()) {
        None => match std::fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        },
        Some((text, sent)) => path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(path, encode_input(&text, &sent))),
    };
    if let Err(e) = result {
        paxon::log::error(format_args!("{}: {e}", path.display()));
    }
}

/// After a buffer file could not be made, none is tried again for this long.
const CREATE_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

impl App {
    /// The highest channel that has a buffer file in the data folder `data` (the monitor,
    /// 0, does not count): for a start that does not know the number of channels, see
    /// `paxon::setup::Loaded::keep_channels`.
    pub fn highest_text_buffer(data: &Path) -> Option<usize> {
        let dir = folder(data);
        (1..=255).rev().find(|&no| file(&dir, no).exists() || old_file(&dir, no).exists())
    }

    /// The file of a channel removed.
    pub(super) fn remove_text_buffer(&mut self, no: usize) {
        // unmapped before it is removed
        self.buffer_files.truncate(no);
        self.inputs_written.truncate(no);
        if let Some(dir) = self.data.as_deref().map(folder) {
            let _ = std::fs::remove_file(file(&dir, no));
            let _ = std::fs::remove_file(input_file(&dir, no));
        }
    }

    /// Writes the input lines of the main window `root` whose text or colours have changed
    /// since they were last written (the first time: all of them).
    fn save_inputs(&mut self, root: &Control) {
        let Some(dir) = self.data.as_deref().map(folder) else { return };
        if self.inputs_written.len() <= self.channels {
            self.inputs_written.resize_with(self.channels + 1, || None);
        }
        for no in 0..=self.channels {
            let Some(il) = root.find(&input_name(no)).and_then(|c| c.input.as_ref()) else {
                continue;
            };
            let written = &mut self.inputs_written[no];
            if written.as_ref().is_some_and(|(t, c)| t == il.text() && c == il.colors()) {
                continue;
            }
            // a file that could not be written is tried again with the next change only
            write_input(&input_file(&dir, no), il);
            *written = Some((il.text().to_string(), il.colors().to_vec()));
        }
    }

    /// The file of channel `no` for `buf`, and whether it is new: made anew if the size of the
    /// console has changed.
    fn buffer_file(&mut self, no: usize, buf: &Buffer) -> Option<(&mut BufferFile, bool)> {
        let dir = self.data.as_deref().map(folder)?;
        if self.buffer_files.len() <= no {
            self.buffer_files.resize_with(no + 1, || None);
        }
        let slot = &mut self.buffer_files[no];
        if slot.as_ref().is_some_and(|f| (f.cols, f.rows) != (buf.cols, buf.rows)) {
            // unmapped before the file changes its size
            *slot = None;
        }
        let new = slot.is_none();
        if new {
            // a file that cannot be made (no rights, a full disk) is not tried with every
            // event
            if self.buffer_failed.is_some_and(|at| at.elapsed() < CREATE_RETRY) {
                return None;
            }
            match BufferFile::create(&file(&dir, no), buf.cols, buf.rows) {
                Ok(f) => *slot = Some(f),
                Err(e) => {
                    paxon::log::error(format_args!("{}: {e}", file(&dir, no).display()));
                    self.buffer_failed = Some(std::time::Instant::now());
                    return None;
                }
            }
        }
        slot.as_mut().map(|f| (f, new))
    }

    /// The stamp of the console of channel `no` as last written.
    fn written_stamp(&self, no: usize) -> Option<u64> {
        self.buffer_files.get(no).and_then(Option::as_ref).map(|f| f.stamp)
    }

    /// Writes what changed in the consoles into their files, after an event.
    pub fn save_text_buffers(&mut self, cx: &mut Context) {
        if self.data.is_none() {
            return;
        }
        let Some(id) = cx.find(main_win::FORM) else { return };
        for no in 0..=self.channels {
            let name = self.console_of(no);
            let Some(buf) =
                cx.get(id).and_then(|r| r.find_mut(&name)).and_then(|c| c.console.as_mut())
            else {
                continue;
            };
            if self.written_stamp(no) == Some(buf.stamp()) {
                continue;
            }
            let changes = buf.take_changes();
            let buf: &Buffer = buf;
            let Some((f, new)) = self.buffer_file(no, buf) else { continue };
            let lines = (!changes.all && !new).then_some(changes.lines.as_slice());
            f.write(buf, lines);
        }
        if let Some(root) = cx.get(id) {
            let root: &Control = root;
            self.save_inputs(root);
        }
    }

    /// At the end of the program: the consoles of the main window as it closed, written in
    /// full where they differ, and the files flushed.
    pub(super) fn save_text_buffers_of(&mut self, root: &Control) {
        if self.data.is_none() {
            return;
        }
        for no in 0..=self.channels {
            let Some(buf) = root.find(&self.console_of(no)).and_then(|c| c.console.as_ref()) else {
                continue;
            };
            if self.written_stamp(no) != Some(buf.stamp())
                && let Some((f, _)) = self.buffer_file(no, buf)
            {
                f.write(buf, None);
            }
        }
        for f in self.buffer_files.iter().flatten() {
            let _ = f.map.flush();
        }
        self.save_inputs(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(b: &Buffer) -> Vec<String> {
        (0..b.rows).map(|y| b.line(y)).collect()
    }

    #[test]
    fn input_files_written_and_read_back() {
        let sent = [false, false, true, true, true, false, false];
        let file = encode_input("ab\ncd\te", &sent);
        assert_eq!(file, "PXIN 1\n2 3 2\nab\ncd\te");
        assert_eq!(decode_input(&file), Some(("ab\ncd\te", sent.to_vec())));
        assert_eq!(decode_input(&encode_input("", &[])), Some(("", vec![])));
        assert_eq!(decode_input(&encode_input("ab", &[true, true])), Some(("ab", vec![true; 2])));
        // not a file of ours, or damaged: nothing
        assert_eq!(decode_input("Hallo"), None);
        assert_eq!(decode_input("PXIN 1\nx\nab"), None);
        assert_eq!(decode_input("PXIN 1\n99999999999\nab"), None);
    }

    #[test]
    fn the_paragraphs_not_sent_are_kept() {
        let marks = |s: &str| s.chars().map(|c| c == 's').collect::<Vec<_>>();
        // sent before and after: dropped
        let got = ahead("alt\nneu\nauch", &marks("sss.nnn.ssss"));
        assert_eq!(got, Some(("neu".into(), marks("nnn"))));
        let got = ahead("a\nalt\nb\n", &marks("n.sss.n."));
        assert_eq!(got, Some(("a\nb".into(), marks("n.n"))));
        // a paragraph sent only in part is kept whole
        let got = ahead("alt\nhalb", &marks("sss.ssnn"));
        assert_eq!(got, Some(("halb".into(), marks("ssnn"))));
        // all sent, the empty new paragraph after it included: nothing
        assert_eq!(ahead("alt\n", &marks("sssn")), None);
        assert_eq!(ahead("", &[]), None);
        assert_eq!(ahead("neu", &marks("nnn")), Some(("neu".into(), marks("nnn"))));
        // of more lines, the last 20
        let lines: Vec<String> = (1..=25).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        let (kept, sent) = ahead(&text, &vec![false; text.chars().count()]).unwrap();
        assert_eq!(kept, lines[5..].join("\n"));
        assert_eq!(sent.len(), kept.chars().count());
    }

    #[test]
    fn written_line_by_line_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Buffer01.pxm");
        let mut b = Buffer::new(8, 6);
        b.text_color = 5;
        b.write_at("eins\r\nzwei", 100);
        let mut f = BufferFile::create(&path, 8, 6).unwrap();
        b.take_changes();
        f.write(&b, None);
        // more lines, written as changes only
        b.write_at("\r\ndrei\r\nvier\r\nfünf", 200);
        b.set_gutter_image(1, 3);
        let ch = b.take_changes();
        assert!(!ch.all);
        f.write(&b, Some(&ch.lines));
        drop(f);
        let mut c = Buffer::new(8, 6);
        assert!(read_pxm(&std::fs::read(&path).unwrap(), &mut c));
        assert_eq!(text(&c), text(&b));
        assert_eq!(text(&c), ["", "eins", "zwei", "drei", "vier", "fünf"]);
        assert_eq!(c.header(1), b.header(1));
        assert_eq!(c.header(1).unwrap().image, 3);
        assert_eq!(c.cursor_x(), 4);
        assert_eq!(c.text_color, 5);
        assert_eq!(c.last_abs_no(), b.last_abs_no());
        assert!(!read_pxm(b"PXCM\x01\0\0\0", &mut c));
    }

    /// A line the text was wrapped into keeps that mark across a restart.
    #[test]
    fn wrapped_lines_are_kept_as_such() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Buffer01.pxm");
        let mut b = Buffer::new(8, 4);
        b.write_at("abcdefghijk\r\nlm", 100);
        let mut f = BufferFile::create(&path, 8, 4).unwrap();
        f.write(&b, None);
        drop(f);
        let mut c = Buffer::new(8, 4);
        assert!(read_pxm(&std::fs::read(&path).unwrap(), &mut c));
        let wrapped = |c: &Buffer| (0..4).map(|y| c.header(y).unwrap().wrapped).collect::<Vec<_>>();
        assert_eq!(wrapped(&b), [false, false, true, false]);
        assert_eq!(wrapped(&c), wrapped(&b));
    }

    /// A buffer file of the earlier Paxon: 3 columns, 4 lines, the ring starting at line 2.
    fn pxn(cols: i32) -> Vec<u8> {
        let (c, rows) = (3usize, 4usize);
        let mut b = vec![0u8; 92 + (c + 20) * rows * 2];
        b[..12].copy_from_slice(b"PaxonConsole");
        b[64..68].copy_from_slice(&5u32.to_le_bytes());
        b[68..72].copy_from_slice(&cols.to_le_bytes());
        b[72..76].copy_from_slice(&(rows as i32).to_le_bytes());
        b[76..80].copy_from_slice(&2i32.to_le_bytes());
        b[80..84].copy_from_slice(&1i32.to_le_bytes());
        b[84..88].copy_from_slice(&3i32.to_le_bytes());
        b[88..92].copy_from_slice(&9u32.to_le_bytes());
        let stride = 2 * c + 20;
        let lines = [("ab", 8u32), ("x", 9), ("", 6), ("\u{e4}cd", 7)];
        for (idx, (t, abs)) in lines.iter().enumerate() {
            let s = &mut b[92 + idx * stride..][..stride];
            s[0..4].copy_from_slice(&abs.to_le_bytes());
            s[8] = t.chars().count() as u8;
            s[10] = (idx == 3) as u8;
            s[20..20 + c].fill(b' ');
            s[20 + c..20 + 2 * c].fill(0xFF);
            for (i, ch) in t.chars().enumerate() {
                s[20 + i] = ch as u32 as u8;
                s[20 + c + i] = 10;
            }
        }
        b
    }

    #[test]
    fn legacy_buffers_are_read() {
        for cols in [3, 0] {
            let mut buf = Buffer::new(80, 10);
            assert!(read_pxn(&pxn(cols), &mut buf), "cols {cols}");
            // the first line is line 2 of the ring
            let lines: Vec<String> = (6..10).map(|y| buf.line(y)).collect();
            assert_eq!(lines, ["", "\u{e4}cd", "ab", "x"]);
            assert_eq!(buf.header(7).unwrap().abs_no, 7);
            assert_eq!(buf.header(7).unwrap().image, 1);
            assert_eq!(buf.runs(8), vec![(10, "ab".to_string())]);
            assert_eq!(buf.cursor_x(), 1);
            assert_eq!(buf.last_abs_no(), 9);
        }
        let mut bad = pxn(3);
        bad[64] = 3;
        assert!(!read_pxn(&bad, &mut Buffer::new(80, 10)));
        assert!(!read_pxn(&pxn(3)[..200], &mut Buffer::new(80, 10)));
    }

    #[test]
    fn a_kept_input_shows_its_end_with_the_caret() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let config = config::Config::default();
        let data = tempfile::tempdir().unwrap();
        let lines: Vec<String> = (1..=60).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        std::fs::create_dir_all(folder(data.path())).unwrap();
        let file = encode_input(&text, &vec![false; text.chars().count()]);
        std::fs::write(input_file(&folder(data.path()), 1), file).unwrap();
        let caret_in_view = |scrolled: bool| {
            let mut form = forms.load(main_win::FORM, &fonts).unwrap();
            super::super::build_main_window(&mut form, &fonts, &config);
            load_text_buffers(&mut form, Some(data.path()), None, 2);
            if scrolled {
                input_lines_to_caret(&mut form, &fonts, 2);
            }
            let c = form.find(&input_name(1)).unwrap();
            let il = c.input.as_ref().unwrap();
            // the caret in the empty line after the text
            assert_eq!(il.text(), format!("{text}\n"));
            let r = Rect::new(0, 0, c.rect.w, c.rect.h);
            let caret = il.caret_rect(&c.face(&fonts), r);
            caret.y >= 0 && caret.y + caret.h <= r.h
        };
        // the caret at the end, below the lines shown until scrolled to
        assert!(!caret_in_view(false));
        assert!(caret_in_view(true));
    }

    /// The input line of a channel not active at the start shows the end of its kept text when
    /// the channel is switched to, the view full of it (not scrolled for its hidden size, with
    /// only the empty last line in view).
    #[test]
    fn a_kept_input_of_another_channel_shows_its_end_too() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let config = config::Config::default();
        let data = tempfile::tempdir().unwrap();
        let lines: Vec<String> = (1..=60).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        std::fs::create_dir_all(folder(data.path())).unwrap();
        let file = encode_input(&text, &vec![false; text.chars().count()]);
        let mut form = forms.load(main_win::FORM, &fonts).unwrap();
        super::super::build_main_window(&mut form, &fonts, &config);
        // an input panel of several lines
        form.rect.h += 200;
        form.find_mut(main_win::INPUT).unwrap().rect.h = 120;
        form.layout(&fonts);
        // the channel not active at the start
        let other = (1..=2).find(|&no| !form.find(&input_name(no)).unwrap().visible).unwrap();
        let active = 3 - other;
        std::fs::write(input_file(&folder(data.path()), other), file).unwrap();
        load_text_buffers(&mut form, Some(data.path()), None, 2);
        input_lines_to_caret(&mut form, &fonts, 2);
        // switched to it
        form.find_mut(&input_name(active)).unwrap().visible = false;
        form.find_mut(&input_name(other)).unwrap().visible = true;
        form.layout(&fonts);
        let c = form.find(&input_name(other)).unwrap();
        let face = c.face(&fonts);
        let r = Rect::new(0, 0, c.rect.w, c.rect.h);
        let caret = c.input.as_ref().unwrap().caret_rect(&face, r);
        assert!(r.h >= 4 * face.height(), "{r:?}");
        // the caret in the last line of the view, the lines above it shown
        assert!(caret.y + caret.h <= r.h && caret.y + 2 * caret.h > r.h, "{caret:?} in {r:?}");
    }

    #[test]
    fn load_takes_over_the_legacy_buffers_once() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let config = config::Config::default();
        let mut form = forms.load(main_win::FORM, &fonts).unwrap();
        super::super::build_main_window(&mut form, &fonts, &config);
        let data = tempfile::tempdir().unwrap();
        let legacy = tempfile::tempdir().unwrap();
        std::fs::write(legacy.path().join("Buffer01.pxn"), pxn(3)).unwrap();
        let console = |f: &Control| f.find(&console_name(1)).unwrap().console.clone().unwrap();
        load_text_buffers(&mut form, Some(data.path()), Some(legacy.path()), 2);
        assert!(text(&console(&form)).contains(&"ab".to_string()));
        // with a folder of its own, not again
        std::fs::create_dir_all(folder(data.path())).unwrap();
        let mut again = forms.load(main_win::FORM, &fonts).unwrap();
        super::super::build_main_window(&mut again, &fonts, &config);
        load_text_buffers(&mut again, Some(data.path()), Some(legacy.path()), 2);
        assert!(!text(&console(&again)).contains(&"ab".to_string()));
    }

    /// A settings file that cannot be read gives the default number of channels; the
    /// buffer files of the channels above it are still there after the next start, which
    /// reads the settings saved by this one.
    #[test]
    fn buffers_survive_a_start_with_settings_that_could_not_be_read() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let data = tempfile::tempdir().unwrap();
        let dir = folder(data.path());
        assert_eq!(App::highest_text_buffer(data.path()), None);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file(&dir, 0), b"monitor").unwrap();
        assert_eq!(App::highest_text_buffer(data.path()), None, "the monitor is no channel");
        for no in 1..=12 {
            std::fs::write(file(&dir, no), b"text").unwrap();
        }
        std::fs::write(old_file(&dir, 14), b"text").unwrap();
        assert_eq!(App::highest_text_buffer(data.path()), Some(14));
        let settings = data.path().join(config::FILE_NAME);
        std::fs::write(&settings, b"= 1\n").unwrap();
        // two starts: the first with the damaged file, the second with what the first saved
        for start in 0..2 {
            let mut loaded = paxon::setup::load_config(Some(settings.clone()), None);
            assert_eq!(loaded.channels_unknown(), start == 0);
            if loaded.channels_unknown() {
                let highest = loaded.data_folder().and_then(App::highest_text_buffer);
                loaded.keep_channels(highest);
            }
            let channels = loaded.config.general.channels;
            assert_eq!(channels, 14, "start {start}");
            let mut form = forms.load(main_win::FORM, &fonts).unwrap();
            super::super::build_main_window(&mut form, &fonts, &loaded.config);
            load_text_buffers(&mut form, loaded.data_folder(), None, channels as usize);
            for no in 0..=12 {
                assert!(file(&dir, no).exists(), "start {start}, channel {no}");
            }
            loaded.config.save(loaded.path.as_deref().unwrap()).unwrap();
        }
    }
}
