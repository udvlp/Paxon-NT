//! Windows bitmap fonts (`.fon`, `.fnt`), for Paxon's console font.
//!
//! The font resources of the NE file, each a Windows 2.x/3.x `.fnt`. Characters map like the
//! ANSI font: Unicode → Windows-1252 byte.

use std::fmt;

use crate::bitmap::Bitmap;
use crate::color::Rgb;

/// What makes a `.fon` or `.fnt` file unreadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontFileError {
    /// The file has no NE header offset.
    NotFon,
    /// The header is not an NE header.
    NotNe,
    /// The `.fon` file ends within its resource table.
    TruncatedFon,
    /// A font resource lies outside the file.
    ResourceOutside,
    /// The `.fnt` font ends within its header, glyph table or bitmaps.
    TruncatedFnt,
    /// A `.fnt` version other than 2.x and 3.x.
    FntVersion(u32),
    /// Numbers of the file that no font has: a last character before the first one, a glyph
    /// wider than 64 pixels, a resource shifted out of any file.
    Invalid,
}

impl fmt::Display for FontFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FontFileError::NotFon => f.write_str("not a .fon file"),
            FontFileError::NotNe => f.write_str("not an NE font file"),
            FontFileError::TruncatedFon => f.write_str("truncated .fon"),
            FontFileError::ResourceOutside => f.write_str("font resource outside the file"),
            FontFileError::TruncatedFnt => f.write_str("truncated .fnt"),
            FontFileError::FntVersion(v) => write!(f, "unknown .fnt version {v:#x}"),
            FontFileError::Invalid => f.write_str("invalid font file"),
        }
    }
}

impl std::error::Error for FontFileError {}

#[derive(Debug, Clone)]
pub struct Glyph {
    pub width: u32,
    /// One row per pixel line, top first; bit `width - 1 - x` is column x.
    pub rows: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct BitmapFont {
    pub face: String,
    pub ascent: u32,
    pub height: u32,
    pub first: u8,
    pub glyphs: Vec<Glyph>,
    pub default_char: u8,
    /// Space above and below the cell in a line (Paxon.ttf's usWinAscent and usWinDescent
    /// beyond the cell); none for the fonts of a `.fon` file.
    pub leading: (u32, u32),
}

/// Reads little-endian numbers of a file; what lies outside it is the error `end`.
struct Reader<'a> {
    data: &'a [u8],
    end: FontFileError,
}

impl Reader<'_> {
    fn bytes(&self, at: usize, len: usize) -> Result<&[u8], FontFileError> {
        at.checked_add(len).and_then(|to| self.data.get(at..to)).ok_or_else(|| self.end.clone())
    }

    fn u8_at(&self, at: usize) -> Result<u8, FontFileError> {
        Ok(self.bytes(at, 1)?[0])
    }

    fn u16_at(&self, at: usize) -> Result<u16, FontFileError> {
        let b = self.bytes(at, 2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32_at(&self, at: usize) -> Result<u32, FontFileError> {
        let b = self.bytes(at, 4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// All fonts of a `.fon` file.
pub fn read_fon(data: &[u8]) -> Result<Vec<BitmapFont>, FontFileError> {
    let r = Reader { data, end: FontFileError::TruncatedFon };
    let ne = data
        .get(0x3C..0x40)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        .ok_or(FontFileError::NotFon)?;
    if r.bytes(ne, 2).ok() != Some(b"NE") {
        return Err(FontFileError::NotNe);
    }
    // positions only grow by what was read, so they stay far from overflowing
    let mut p = ne.saturating_add(r.u16_at(ne.saturating_add(0x24))? as usize);
    let shift = u32::from(r.u16_at(p)?);
    p += 2;
    // a file offset shifted: within the file it fits an `usize`
    let shifted = |v: u16| -> Result<usize, FontFileError> {
        let wide = u64::from(v).checked_shl(shift).filter(|w| w >> shift == u64::from(v));
        wide.and_then(|w| usize::try_from(w).ok()).ok_or(FontFileError::Invalid)
    };
    let mut fonts = Vec::new();
    loop {
        let type_id = r.u16_at(p)?;
        if type_id == 0 {
            break;
        }
        let count = r.u16_at(p + 2)?;
        p += 8;
        for _ in 0..count {
            let (offset, length) = (r.u16_at(p)?, r.u16_at(p + 2)?);
            p += 12;
            if type_id == 0x8008 {
                let (offset, length) = (shifted(offset)?, shifted(length)?);
                let fnt = offset
                    .checked_add(length)
                    .and_then(|end| data.get(offset..end))
                    .ok_or(FontFileError::ResourceOutside)?;
                fonts.push(read_fnt(fnt)?);
            }
        }
    }
    Ok(fonts)
}

/// One `.fnt` font.
pub fn read_fnt(data: &[u8]) -> Result<BitmapFont, FontFileError> {
    let r = Reader { data, end: FontFileError::TruncatedFnt };
    let bad = || FontFileError::TruncatedFnt;
    let version = u32::from(r.u16_at(0)?);
    let ascent = u32::from(r.u16_at(74)?);
    let height = u32::from(r.u16_at(88)?);
    let (first, last) = (r.u8_at(95)?, r.u8_at(96)?);
    let default_char = r.u8_at(97)?.wrapping_add(first);
    let face_at = r.u32_at(105)? as usize;
    let name = data.get(face_at..).ok_or_else(bad)?;
    let name = &name[..name.iter().position(|&b| b == 0).ok_or_else(bad)?];
    let face = encoding_rs::WINDOWS_1252.decode_without_bom_handling(name).0.into_owned();
    let (table, entry) = match version {
        0x200 => (118, 4),
        0x300 => (148, 6),
        v => return Err(FontFileError::FntVersion(v)),
    };
    let count = usize::from(last.checked_sub(first).ok_or(FontFileError::Invalid)?) + 1;
    let mut glyphs = Vec::with_capacity(count);
    for n in 0..count {
        let e = table + n * entry;
        let width = u32::from(r.u16_at(e)?);
        // a row of a glyph is kept in 64 bits
        if width > 64 {
            return Err(FontFileError::Invalid);
        }
        let offset =
            if entry == 4 { usize::from(r.u16_at(e + 2)?) } else { r.u32_at(e + 2)? as usize };
        let columns = width.div_ceil(8) as usize;
        // the bitmap: column after column of bytes, each `height` rows (none for a glyph
        // without width, wherever its offset points)
        let bitmap =
            if columns == 0 { &[][..] } else { r.bytes(offset, columns * height as usize)? };
        let rows = (0..height as usize)
            .map(|row| {
                let bits = (0..columns)
                    .fold(0u64, |bits, col| bits << 8 | bitmap[col * height as usize + row] as u64);
                bits >> (columns * 8 - width as usize)
            })
            .collect();
        glyphs.push(Glyph { width, rows });
    }
    Ok(BitmapFont { face, ascent, height, first, glyphs, default_char, leading: (0, 0) })
}

/// A line of pixels (`set`) enlarged to `m` pixels, each run of set pixels on its own: it
/// starts where its first pixel lands (rounded) and keeps its length times the factor
/// (rounded), so that equally wide strokes stay equally wide wherever they lie; runs keep at
/// least one pixel apart, as they were.
fn even_line(set: &[bool], m: u32) -> Vec<bool> {
    let n = set.len() as u32;
    let mut out = vec![false; m as usize];
    if n == 0 {
        return out;
    }
    // a position or a length enlarged, halves up
    let at = |v: u32| (v * m + n / 2) / n;
    let mut runs = Vec::new();
    let mut i = 0;
    while i < set.len() {
        if set[i] {
            let s = i;
            while i < set.len() && set[i] {
                i += 1;
            }
            runs.push((s as u32, i as u32));
        } else {
            i += 1;
        }
    }
    for (k, &(s, e)) in runs.iter().enumerate() {
        let start = at(s);
        let mut end = start + at(e - s).max(1);
        if let Some(&(next, _)) = runs.get(k + 1) {
            let next = at(next);
            if end >= next {
                end = next.saturating_sub(1).max(start + 1);
            }
        }
        for x in start..end.min(m) {
            out[x as usize] = true;
        }
    }
    out
}

/// Glyph `g` (`h` rows) enlarged to `cw` × `ppem` pixels with strokes of even width
/// ([`even_line`]): first each row across, then each column of that down.
fn even_rows(g: &Glyph, h: u32, cw: u32, ppem: u32) -> Vec<u64> {
    let w = g.width;
    let wide: Vec<Vec<bool>> = (0..h)
        .map(|y| {
            let bits = g.rows.get(y as usize).copied().unwrap_or(0);
            let row: Vec<bool> = (0..w).map(|x| bits >> (w - 1 - x) & 1 != 0).collect();
            even_line(&row, cw)
        })
        .collect();
    let mut rows = vec![0u64; ppem as usize];
    for x in 0..cw {
        let column: Vec<bool> = wide.iter().map(|r| r[x as usize]).collect();
        for (y, on) in even_line(&column, ppem).into_iter().enumerate() {
            if on {
                rows[y] |= 1 << (cw - 1 - x);
            }
        }
    }
    rows
}

impl BitmapFont {
    /// The font at `ppem` pixels per em as the embedded bitmaps of Paxon.ttf: each glyph the
    /// whole cell, scaled by nearest neighbour, the cell width rounded; `leading` pixels at the
    /// font's own size above and below the cell, scaled as the line metrics there.
    pub fn resampled(&self, ppem: u32, leading: (u32, u32)) -> BitmapFont {
        self.resample(ppem, leading, false)
    }

    /// As [`resampled`](Self::resampled), for drawing at a display scale. Enlarged by a factor
    /// that is no whole number, the strokes keep an even width ([`even_line`]): nearest
    /// neighbour makes stems and bars one or two pixels wide by turns (at 125 % two or three),
    /// and smoothing the pixels as squares in grey (Paxon 3 under GDI scaling) blurs them. By a
    /// whole number both are the same.
    pub fn resampled_even(&self, ppem: u32, leading: (u32, u32)) -> BitmapFont {
        self.resample(ppem, leading, true)
    }

    fn resample(&self, ppem: u32, leading: (u32, u32), even: bool) -> BitmapFont {
        let h = self.height.max(1);
        let ppem = ppem.max(1);
        let scale = |v: u32| (v * ppem + h / 2) / h;
        let even = even && !ppem.is_multiple_of(h);
        let glyphs = self
            .glyphs
            .iter()
            .map(|g| {
                let (w, cw) = (g.width, scale(g.width).max(1));
                if even && w > 0 {
                    return Glyph { width: cw, rows: even_rows(g, h, cw, ppem) };
                }
                let rows = (0..ppem)
                    .map(|y| {
                        let src = g.rows.get((y * h / ppem) as usize).copied().unwrap_or(0);
                        // a glyph without width stays empty
                        let bit = |x: u32| if w == 0 { 0 } else { src >> (w - 1 - x * w / cw) & 1 };
                        (0..cw).fold(0u64, |acc, x| (acc << 1) | bit(x))
                    })
                    .collect();
                Glyph { width: cw, rows }
            })
            .collect();
        let ascent = scale(self.ascent);
        let line_ascent = scale(self.ascent + leading.0);
        let line_descent = scale(self.height.saturating_sub(self.ascent) + leading.1);
        BitmapFont {
            face: self.face.clone(),
            ascent,
            height: ppem,
            first: self.first,
            glyphs,
            default_char: self.default_char,
            leading: (line_ascent - ascent, (line_descent + ascent).saturating_sub(ppem)),
        }
    }

    pub fn glyph(&self, c: char) -> &Glyph {
        let mut buf = [0; 4];
        let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
        let byte = if unmappable || bytes.len() != 1 {
            // Control codes and bytes undefined in Windows-1252 map to U+00xx.
            if (c as u32) < 256 { c as u32 as u8 } else { self.default_char }
        } else {
            bytes[0]
        };
        let i = byte.wrapping_sub(self.first) as usize;
        self.glyphs.get(i).unwrap_or_else(|| {
            &self.glyphs[self.default_char.wrapping_sub(self.first) as usize % self.glyphs.len()]
        })
    }

    pub fn text_width(&self, text: &str, scale: u32) -> i32 {
        text.chars().map(|c| (self.glyph(c).width * scale) as i32).sum()
    }

    /// Draws `text` with its cell top at physical pixel (`x`, `y`); returns the x after it.
    pub fn draw_px(&self, bmp: &mut Bitmap, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let mut x = x;
        for c in text.chars() {
            let g = self.glyph(c);
            let w = g.width as i32;
            for (row, bits) in g.rows.iter().enumerate() {
                for col in 0..w {
                    if bits >> (w - 1 - col) & 1 != 0 {
                        bmp.fill_rect_px(crate::Rect::new(x + col, y + row as i32, 1, 1), fg);
                    }
                }
            }
            x += w;
        }
        x
    }

    /// Draws `text` with its cell top at `y`; `bg` fills the cells (opaque text).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        bmp: &mut Bitmap,
        x: i32,
        y: i32,
        text: &str,
        fg: Rgb,
        bg: Option<Rgb>,
        scale: u32,
    ) -> i32 {
        let s = scale as i32;
        let mut x = x;
        for c in text.chars() {
            let g = self.glyph(c);
            let w = g.width as i32;
            if let Some(bg) = bg {
                bmp.fill_rect(crate::Rect::new(x, y, w * s, self.height as i32 * s), bg);
            }
            for (row, bits) in g.rows.iter().enumerate() {
                for col in 0..w {
                    if bits >> (w - 1 - col) & 1 != 0 {
                        bmp.fill_rect(crate::Rect::new(x + col * s, y + row as i32 * s, s, s), fg);
                    }
                }
            }
            x += w * s;
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paxon_fon() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../Paxon/src/Font/Paxon.fon");
        let Ok(data) = std::fs::read(&path) else { return };
        let fonts = read_fon(&data).unwrap();
        let f = fonts.iter().find(|f| f.face == "Paxon 08x12").expect("Paxon 08x12");
        assert_eq!((f.height, f.glyph('A').width), (12, 8));
        assert!(f.glyph('A').rows.iter().any(|&r| r != 0));
        assert!(fonts.iter().any(|f| f.face == "Paxon 08x09" && f.height == 9));
        // 'ä' is byte 0xE4 in Windows-1252
        assert_ne!(f.glyph('\u{e4}').rows, f.glyph('a').rows);
    }

    /// A version 2 `.fnt` with the chars `first..=last`, each `width` wide and 2 rows high,
    /// all pixels set.
    fn fnt(first: u8, last: u8, width: u16) -> Vec<u8> {
        let count = last as usize - first as usize + 1;
        let mut d = vec![0u8; 118 + count * 4];
        d[0..2].copy_from_slice(&0x200u16.to_le_bytes());
        d[74..76].copy_from_slice(&1u16.to_le_bytes());
        d[88..90].copy_from_slice(&2u16.to_le_bytes());
        (d[95], d[96]) = (first, last);
        let face_at = d.len() as u32;
        d[105..109].copy_from_slice(&face_at.to_le_bytes());
        d.extend(b"Test\0");
        let bitmap_at = d.len() as u16;
        for n in 0..count {
            let e = 118 + n * 4;
            d[e..e + 2].copy_from_slice(&width.to_le_bytes());
            d[e + 2..e + 4].copy_from_slice(&bitmap_at.to_le_bytes());
        }
        d.extend(vec![0xFF; width.div_ceil(8) as usize * 2]);
        d
    }

    #[test]
    fn a_small_fnt_is_read() {
        let f = read_fnt(&fnt(b'A', b'B', 12)).unwrap();
        assert_eq!((f.face.as_str(), f.height, f.ascent, f.first), ("Test", 2, 1, b'A'));
        assert_eq!(f.glyphs.len(), 2);
        assert_eq!((f.glyph('B').width, f.glyph('B').rows.clone()), (12, vec![0xFFF, 0xFFF]));
    }

    #[test]
    fn truncated_fnt_is_an_error_not_a_panic() {
        let d = fnt(b'A', b'C', 8);
        // within the header (before, at and after the char range), within the glyph table
        for len in [0, 91, 97, 120] {
            assert_eq!(read_fnt(&d[..len]).err(), Some(FontFileError::TruncatedFnt), "{len}");
        }
        for len in 0..d.len() {
            assert!(read_fnt(&d[..len]).is_err(), "{len}");
        }
        assert!(read_fnt(&d).is_ok());
        // the face name outside the file
        let mut far = d.clone();
        far[105..109].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(read_fnt(&far).err(), Some(FontFileError::TruncatedFnt));
    }

    #[test]
    fn numbers_no_font_has_are_an_error() {
        // the last char before the first
        let mut d = fnt(b'A', b'C', 8);
        d[95] = b'F';
        assert_eq!(read_fnt(&d).err(), Some(FontFileError::Invalid));
        // a glyph wider than a row can hold
        let mut d = fnt(b'A', b'A', 8);
        d[118..120].copy_from_slice(&65u16.to_le_bytes());
        assert_eq!(read_fnt(&d).err(), Some(FontFileError::Invalid));
    }

    #[test]
    fn a_glyph_without_width_stays_empty_at_every_size() {
        let mut d = fnt(b'A', b'A', 0);
        // its offset points nowhere, and the ascent is beyond the height
        d[120..122].copy_from_slice(&u16::MAX.to_le_bytes());
        d[74..76].copy_from_slice(&9u16.to_le_bytes());
        let f = read_fnt(&d).unwrap();
        assert_eq!((f.glyph('A').width, f.glyph('A').rows.clone()), (0, vec![0, 0]));
        let big = f.resampled(24, (1, 1));
        assert_eq!(big.glyph('A').width, 1);
        assert!(big.glyph('A').rows.iter().all(|&r| r == 0));
        let mut bmp = Bitmap::new(8, 8, Rgb::hex(0xFFFFFF));
        assert_eq!(f.draw(&mut bmp, 0, 0, "AxA", Rgb::hex(0), None, 1), 0);
    }

    #[test]
    fn enlarged_by_no_whole_number_the_strokes_stay_equally_wide() {
        // "A": 8 × 8, two stems two pixels wide (columns 1–2 and 5–6) and two bars two rows
        // high (rows 1–2 and 5–6)
        let row = |bars: bool| if bars { 0b0111_1110 } else { 0b0110_0110 };
        let rows =
            (0..8).map(|y| if y == 0 || y == 7 { 0 } else { row(matches!(y, 1 | 2 | 5 | 6)) });
        let f = BitmapFont {
            face: "Test".into(),
            ascent: 8,
            height: 8,
            first: b'A',
            glyphs: vec![Glyph { width: 8, rows: rows.collect() }],
            default_char: b'A',
            leading: (0, 0),
        };
        let runs = |bits: Vec<bool>| {
            let mut runs = Vec::new();
            let mut i = 0;
            while i < bits.len() {
                let s = i;
                while i < bits.len() && bits[i] == bits[s] {
                    i += 1;
                }
                if bits[s] {
                    runs.push(i - s);
                }
            }
            runs
        };
        // 125 %: 10 × 10; nearest neighbour leaves the stems at 2 pixels here, wherever a stem
        // takes a third depends on where it lies
        let near = f.resampled(10, (0, 0));
        let g = near.glyph('A');
        let across =
            |g: &Glyph, y: usize| runs((0..10).map(|x| g.rows[y] >> (9 - x) & 1 != 0).collect());
        let down = |g: &Glyph, x: u32| runs(g.rows.iter().map(|r| r >> (9 - x) & 1 != 0).collect());
        assert_ne!(across(g, 4), [3, 3]);
        let even = f.resampled_even(10, (0, 0));
        let g = even.glyph('A');
        assert_eq!(g.width, 10);
        assert_eq!(across(g, 4), [3, 3]);
        assert_eq!(down(g, 2), [8]);
        assert_eq!(down(g, 4), [3, 3]);
        // 200 %: the same as nearest neighbour
        assert_eq!(
            f.resampled_even(16, (0, 0)).glyph('A').rows,
            f.resampled(16, (0, 0)).glyph('A').rows
        );
    }

    #[test]
    fn even_runs_keep_apart() {
        let line = |s: &str, m: u32| {
            let set: Vec<bool> = s.chars().map(|c| c == '#').collect();
            even_line(&set, m).iter().map(|&b| if b { '#' } else { '.' }).collect::<String>()
        };
        assert_eq!(line("##.##...", 10), "###.###...");
        assert_eq!(line("#.#.#.#.", 10), "#..#.#..#.");
        assert_eq!(line("###.....", 14), "#####.........");
        assert_eq!(line("........", 10), "..........");
    }

    /// A `.fon` whose resource table holds one font resource at `offset` << `shift`.
    fn fon(shift: u16, offset: u16, length: u16) -> Vec<u8> {
        let mut d = vec![0u8; 0x80];
        d[0x3C] = 0x40;
        d[0x40..0x42].copy_from_slice(b"NE");
        // the resource table follows the header
        d[0x64..0x66].copy_from_slice(&0x40u16.to_le_bytes());
        d.extend(shift.to_le_bytes());
        d.extend(0x8008u16.to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend([0; 4]);
        d.extend(offset.to_le_bytes());
        d.extend(length.to_le_bytes());
        d.extend([0; 8]);
        d.extend(0u16.to_le_bytes());
        d
    }

    #[test]
    fn broken_fon_is_an_error_not_a_panic() {
        assert_eq!(read_fon(&[]).err(), Some(FontFileError::NotFon));
        assert_eq!(read_fon(&[0; 0x40]).err(), Some(FontFileError::NotNe));
        // the NE header beyond the file
        let mut d = vec![0xFF; 0x40];
        assert_eq!(read_fon(&d).err(), Some(FontFileError::NotNe));
        d[0x3C..0x40].copy_from_slice(&0x3Eu32.to_le_bytes());
        assert_eq!(read_fon(&d).err(), Some(FontFileError::NotNe));
        // a shift no offset survives
        assert_eq!(read_fon(&fon(200, 1, 1)).err(), Some(FontFileError::Invalid));
        assert_eq!(read_fon(&fon(60, 0x100, 1)).err(), Some(FontFileError::Invalid));
        // the resource outside the file, the file ending in its table
        assert_eq!(read_fon(&fon(4, 0x100, 0x100)).err(), Some(FontFileError::ResourceOutside));
        let whole = fon(0, 0, 0);
        for len in 0x42..0x8E {
            assert_eq!(read_fon(&whole[..len]).err(), Some(FontFileError::TruncatedFon), "{len}");
        }
        for len in 0..=whole.len() {
            assert!(read_fon(&whole[..len]).is_err(), "{len}");
        }
        // a font inside it is read
        let font = fnt(b'A', b'B', 8);
        let mut d = fon(0, 0, font.len() as u16);
        let at = d.len() as u16;
        d[0x8A..0x8C].copy_from_slice(&at.to_le_bytes());
        d.extend(&font);
        assert_eq!(read_fon(&d).unwrap().len(), 1);
    }
}
