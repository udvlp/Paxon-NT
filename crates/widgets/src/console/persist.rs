//! A console's text saved and read back ([`Buffer::save`], [`Buffer::load`]).

use super::*;

/// The start of a saved buffer ([`Buffer::save`]).
pub(super) const SAVE_MAGIC: &[u8; 5] = b"PXCB1";

/// Reads the numbers of a saved buffer.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|a| a[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn i64(&mut self) -> Option<i64> {
        self.take().map(i64::from_le_bytes)
    }
}

impl Buffer {
    /// The text with its colours and line headers and the cursor, to be read back with
    /// [`Buffer::load`].
    pub fn save(&self) -> Vec<u8> {
        let mut out = SAVE_MAGIC.to_vec();
        for n in [self.cols, self.rows, self.cursor_x] {
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
        out.push(self.text_color);
        out.extend_from_slice(&self.last_abs_no.to_le_bytes());
        out.extend_from_slice(&(self.lines.len() as u32).to_le_bytes());
        for (line, h) in self.lines.iter().zip(&self.heads) {
            out.extend_from_slice(&h.abs_no.to_le_bytes());
            // bit 7 of the line type: wrapped
            out.extend_from_slice(&[h.line_type | u8::from(h.wrapped) << 7, h.image]);
            out.extend_from_slice(&h.time.to_le_bytes());
            out.extend_from_slice(&(line.len() as u32).to_le_bytes());
            for &(c, color) in line {
                out.extend_from_slice(&u32::from(c).to_le_bytes());
                out.push(color);
            }
        }
        out
    }

    /// Takes back what [`Buffer::save`] wrote: the last lines that fit, each cut to the width;
    /// false (and nothing changed) if `data` is not a saved buffer.
    pub fn load(&mut self, data: &[u8]) -> bool {
        let Some(rest) = data.strip_prefix(SAVE_MAGIC) else { return false };
        let mut r = Reader(rest);
        let read = |r: &mut Reader| -> Option<_> {
            let (_cols, _rows, cursor_x) = (r.u32()?, r.u32()?, r.u32()?);
            let (text_color, last_abs_no, n) = (r.u8()?, r.u32()?, r.u32()?);
            let mut lines = Vec::new();
            for _ in 0..n {
                let (abs_no, line_type, image) = (r.u32()?, r.u8()?, r.u8()?);
                let h = LineHeader {
                    abs_no,
                    line_type: line_type & 0x7F,
                    image,
                    wrapped: line_type & 0x80 != 0,
                    time: r.i64()?,
                };
                let len = r.u32()? as usize;
                if len > r.0.len() / 5 {
                    return None;
                }
                let mut line = Vec::with_capacity(len);
                for _ in 0..len {
                    let c = char::from_u32(r.u32()?).unwrap_or('?');
                    line.push((c, r.u8()? & 15));
                }
                lines.push((line, h));
            }
            Some((cursor_x as usize, text_color & 15, last_abs_no, lines))
        };
        let Some((cursor_x, text_color, last_abs_no, lines)) = read(&mut r) else {
            return false;
        };
        self.restore(cursor_x, text_color, last_abs_no, lines);
        true
    }

    /// Sets the text: `lines` oldest first, of which the last that fit are kept, each cut to
    /// the width; the cursor in column `cursor_x` of the last line.
    pub fn restore(
        &mut self,
        cursor_x: usize,
        text_color: u8,
        last_abs_no: u32,
        mut lines: Vec<(Vec<(char, u8)>, LineHeader)>,
    ) {
        let keep = lines.len().min(self.rows);
        let lines = lines.split_off(lines.len() - keep);
        let blank = self.rows - keep;
        self.lines = std::iter::repeat_n(Vec::new(), blank)
            .chain(lines.iter().map(|(l, _)| l.iter().copied().take(self.cols).collect()))
            .collect();
        self.heads = std::iter::repeat_n(LineHeader::default(), blank)
            .chain(lines.iter().map(|(_, h)| *h))
            .collect();
        self.cursor_x = cursor_x.min(self.cols);
        self.text_color = text_color & 15;
        self.last_abs_no = last_abs_no;
        self.sight.back = 0;
        self.sight.selection = None;
        self.sight.anchor = None;
        self.sight.caret = None;
        self.stamp = next_stamp();
        self.scrolled = 0;
        self.above = 0;
        self.changed.clear();
        self.changed_all = true;
    }
}
