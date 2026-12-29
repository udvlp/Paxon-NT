//! The console buffers of earlier versions, taken over into a journal: `BufferNN.pxm` of this
//! program (before the journal; its lines wrapped at the console's width, marked as such) and
//! `BufferNN.pxn` of the earlier Paxon (Delphi). Both hold the lines of the console as it
//! showed them, with a colour for each character; the colours become the kinds of output they
//! were written for, and the wrapped lines one line again.

use crate::api::{JournalLine, JournalRun, LineMark, OutputKind};
use crate::text::decode_byte;

/// A line of a console as the buffers kept it.
struct Row {
    cells: Vec<(char, u8)>,
    /// The gutter image (5 connected, 6 disconnected, 1, 3 and 4 a line of a message list).
    image: u8,
    /// 1: a line of a message list.
    line_type: u8,
    /// The line goes on from the line before it.
    wrapped: bool,
    time: i64,
    /// Never written to (the start of a buffer not yet full).
    blank: bool,
}

/// The kind of output written in colour `c` on channel `channel` (the colours of the
/// program's consoles, `palette_index` of the window); text of other colours counts as status.
fn kind_of(c: u8, channel: usize) -> OutputKind {
    match (c, channel) {
        (10, 0) => OutputKind::MonitorRx,
        (10, _) => OutputKind::Received,
        (1, 0) => OutputKind::MonitorTx,
        (1, _) => OutputKind::Sent,
        (8, _) => OutputKind::Info,
        (5, _) => OutputKind::MonitorText,
        (6, _) => OutputKind::MonitorLocal,
        _ => OutputKind::Status,
    }
}

/// The lines of a console, oldest first, the last one the cursor's, as journal lines.
fn lines_of(rows: Vec<Row>, channel: usize) -> Vec<JournalLine> {
    let mut out: Vec<JournalLine> = Vec::new();
    let rows: Vec<Row> = rows.into_iter().skip_while(|r| r.blank).collect();
    let n = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        if !row.wrapped || out.is_empty() {
            if let Some(last) = out.last_mut() {
                last.end = Some(row.time);
            }
            out.push(JournalLine {
                mark: match row.image {
                    5 => Some(LineMark::Connected),
                    6 => Some(LineMark::Disconnected),
                    _ => None,
                },
                ..JournalLine::default()
            });
        }
        let line = out.last_mut().expect("a line");
        line.list |= row.line_type == 1;
        for (c, colour) in row.cells {
            let kind = kind_of(colour & 15, channel);
            match line.runs.last_mut() {
                Some(r) if r.kind == kind && r.time == row.time => r.text.push(c),
                _ => line.runs.push(JournalRun { kind, time: row.time, text: c.to_string() }),
            }
        }
        // the cursor's line stays open
        if i + 1 == n {
            line.end = None;
        }
    }
    out
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

fn i32_at(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(b[at..at + 4].try_into().expect("4 bytes"))
}

/// The lines of a `.pxm` file; None if it is none. Its layout (little-endian): a header of
/// 64 bytes (`PXCM`, 1, 0, 0, 0; cols u32; rows u32; scrolled u64; cursor column u32; text
/// colour u8; 3 bytes; last line number u32), then `rows` slots of `20 + 5 * cols` bytes: line
/// number u32, line type u8, image u8, wrapped u8, a byte, time i64, length u32, `cols`
/// characters u32, `cols` colours u8. Line `y` of the console is in slot
/// `(scrolled + y) % rows`.
pub(super) fn read_pxm(b: &[u8], channel: usize) -> Option<Vec<JournalLine>> {
    const HEADER: usize = 64;
    const SLOT_HEAD: usize = 20;
    if b.len() < HEADER || &b[..8] != b"PXCM\x01\0\0\0" {
        return None;
    }
    let (cols, rows) = (u32_at(b, 8) as usize, u32_at(b, 12) as usize);
    // (before anything is reckoned with it: usize may have 32 bits)
    if cols == 0 || rows == 0 || cols > 4096 {
        return None;
    }
    let slot = SLOT_HEAD + 5 * cols;
    let length = rows.checked_mul(slot).and_then(|n| n.checked_add(HEADER));
    if Some(b.len()) != length {
        return None;
    }
    let scrolled = u64::from_le_bytes(b[16..24].try_into().expect("8 bytes"));
    let rows = (0..rows)
        .map(|y| {
            let at = HEADER + (scrolled.wrapping_add(y as u64) % rows as u64) as usize * slot;
            let s = &b[at..at + slot];
            let n = (u32_at(s, 16) as usize).min(cols);
            let time = i64::from_le_bytes(s[8..16].try_into().expect("8 bytes"));
            let cells: Vec<(char, u8)> = (0..n)
                .map(|i| {
                    let c = char::from_u32(u32_at(s, SLOT_HEAD + 4 * i)).unwrap_or('?');
                    (c, s[SLOT_HEAD + 4 * cols + i])
                })
                .collect();
            Row {
                blank: u32_at(s, 0) == 0 && time == 0 && cells.is_empty(),
                cells,
                line_type: s[4],
                image: s[5],
                wrapped: s[6] & 1 != 0,
                time,
            }
        })
        .collect();
    Some(lines_of(rows, channel))
}

/// Seconds since 1970 in local time (as the earlier Paxon stamped its lines) as seconds since
/// 1970 UTC.
fn local_to_utc(t: i64) -> i64 {
    if t == 0 {
        return 0;
    }
    let Ok(ts) = jiff::Timestamp::from_second(t) else { return t };
    let civil = ts.to_zoned_datetime(jiff::tz::TimeZone::UTC).datetime();
    civil.to_zoned_datetime(jiff::tz::TimeZone::system()).map_or(t, |z| z.timestamp().as_second())
}

/// The lines of a buffer file of the earlier Paxon (format 4 and 5); None if it is none. Its
/// header (packed): signature 64 bytes, format u32, cols, rows, first line, cursor x, cursor y
/// (i32), last line number u32; then `rows` lines of `2 * cols + 20` bytes (line number u32,
/// time u32 in local time, length u8, line type u8, image u8, colour of the line end u8, 8
/// bytes, `cols` characters in code page 1252, `cols` colours), the file twice as large as the
/// lines need.
pub(super) fn read_pxn(b: &[u8], channel: usize) -> Option<Vec<JournalLine>> {
    const HEAD: usize = 92;
    if b.len() < HEAD {
        return None;
    }
    let format = u32_at(b, 64);
    let (mut cols, mut rows) = (i32_at(b, 68), i32_at(b, 72));
    let first = i32_at(b, 76);
    if !(4..=5).contains(&format) {
        return None;
    }
    if rows == 0 {
        rows = 1250;
    }
    if !(1..=1_000_000).contains(&rows) {
        return None;
    }
    let data = b.len() - HEAD;
    if cols == 0 {
        // older files: the width from the size
        cols = (data / (2 * rows as usize)) as i32 - 20;
    }
    if !(1..=255).contains(&cols) || !(0..rows).contains(&first) {
        return None;
    }
    let (cols, rows, first) = (cols as usize, rows as usize, first as usize);
    if data != (cols + 20) * rows * 2 {
        return None;
    }
    let stride = 2 * cols + 20;
    let rows = (0..rows)
        .map(|y| {
            let s = &b[HEAD + (y + first) % rows * stride..][..stride];
            let n = (s[8] as usize).min(cols);
            let time = local_to_utc(i64::from(u32_at(s, 4)));
            let cells: Vec<(char, u8)> =
                (0..n).map(|i| (decode_byte(s[20 + i]), s[20 + cols + i])).collect();
            Row {
                blank: u32_at(s, 0) == 0 && time == 0 && cells.is_empty(),
                cells,
                line_type: s[9],
                image: s[10],
                wrapped: false,
                time,
            }
        })
        .collect();
    Some(lines_of(rows, channel))
}
