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
    /// Enlarged by a factor that is no whole number ([`BitmapFont::resampled`]): how much of
    /// each pixel the enlarged pixels cover (0–255, row by row), drawn in place of `rows`.
    pub coverage: Option<Vec<u8>>,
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
    let face = cp1252::decode(name);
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
        glyphs.push(Glyph { width, rows, coverage: None });
    }
    Ok(BitmapFont { face, ascent, height, first, glyphs, default_char, leading: (0, 0) })
}

/// Glyph `g` (`h` rows) enlarged to `cw` × `ppem` pixels, its pixels as squares: per enlarged
/// pixel the part of it they cover (0–255).
fn smoothed(g: &Glyph, h: u32, cw: u32, ppem: u32) -> Vec<u8> {
    let w = g.width;
    // the overlap of [t, t + 1) with source pixel s of `n` enlarged to `m`, in 1/(n) units:
    // source pixel s spans [s·m/n, (s+1)·m/n), so in units of 1/n it is [s·m, (s+1)·m)
    let overlap = |t: u32, s: u32, n: u32, m: u32| {
        let (a, b) = (s * m, (s + 1) * m);
        let (lo, hi) = (a.max(t * n), b.min((t + 1) * n));
        hi.saturating_sub(lo)
    };
    let mut out = Vec::with_capacity((cw * ppem) as usize);
    for ty in 0..ppem {
        // the source rows that reach this row
        let rows = (ty * h / ppem)..((ty + 1) * h).div_ceil(ppem).min(h);
        for tx in 0..cw {
            let cols = (tx * w / cw)..((tx + 1) * w).div_ceil(cw).min(w);
            let mut sum = 0u32;
            for sy in rows.clone() {
                let bits = g.rows.get(sy as usize).copied().unwrap_or(0);
                let oy = overlap(ty, sy, h, ppem);
                for sx in cols.clone() {
                    if bits >> (w - 1 - sx) & 1 != 0 {
                        sum += oy * overlap(tx, sx, w, cw);
                    }
                }
            }
            // the full pixel is h·w units
            out.push(((sum * 255 + h * w / 2) / (h * w)).min(255) as u8);
        }
    }
    out
}

impl BitmapFont {
    /// The font at `ppem` pixels per em as the embedded bitmaps of Paxon.ttf: each glyph the
    /// whole cell, scaled by nearest neighbour, the cell width rounded; `leading` pixels at the
    /// font's own size above and below the cell, scaled as the line metrics there.
    pub fn resampled(&self, ppem: u32, leading: (u32, u32)) -> BitmapFont {
        self.resample(ppem, leading, false)
    }

    /// As [`resampled`](Self::resampled), for drawing at a display scale (GDI scaling): there
    /// Windows draws Paxon.ttf's outlines smoothed in grey rather than its embedded bitmaps
    /// (Paxon 3 at 150 %). Enlarged by a factor that is no whole number, each glyph also carries
    /// its pixels as squares smoothed into the enlarged ones ([`Glyph::coverage`]): stems stay
    /// equally wide, where nearest neighbour makes them one or two pixels wide by turns. By a
    /// whole number the squares fill whole pixels, as the bitmaps do.
    pub fn resampled_smooth(&self, ppem: u32, leading: (u32, u32)) -> BitmapFont {
        self.resample(ppem, leading, true)
    }

    fn resample(&self, ppem: u32, leading: (u32, u32), smooth: bool) -> BitmapFont {
        let h = self.height.max(1);
        let ppem = ppem.max(1);
        let scale = |v: u32| (v * ppem + h / 2) / h;
        let smooth = smooth && !ppem.is_multiple_of(h);
        // a row of `Glyph::rows` holds no more than 64 pixels
        let wide = |cw: u32| cw > u64::BITS;
        let glyphs = self
            .glyphs
            .iter()
            .map(|g| {
                let (w, cw) = (g.width, scale(g.width).max(1));
                let lines = if wide(cw) { 0 } else { ppem };
                let rows = (0..lines)
                    .map(|y| {
                        let src = g.rows.get((y * h / ppem) as usize).copied().unwrap_or(0);
                        // a glyph without width stays empty
                        let bit = |x: u32| if w == 0 { 0 } else { src >> (w - 1 - x * w / cw) & 1 };
                        (0..cw).fold(0u64, |acc, x| (acc << 1) | bit(x))
                    })
                    .collect();
                let coverage = ((smooth || wide(cw)) && w > 0).then(|| smoothed(g, h, cw, ppem));
                Glyph { width: cw, rows, coverage }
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
        // Control codes and bytes undefined in Windows-1252 map to U+00xx.
        let byte = cp1252::encode_char(c).unwrap_or(if (c as u32) < 256 {
            c as u32 as u8
        } else {
            self.default_char
        });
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
            if let Some(cov) = &g.coverage {
                for (i, &a) in cov.iter().enumerate() {
                    let (row, col) = (i as i32 / w, i as i32 % w);
                    bmp.blend_px(x + col, y + row, fg, a);
                }
                x += w;
                continue;
            }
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
    fn enlarged_by_no_whole_number_the_pixels_are_smoothed_squares() {
        // "A": 2 × 2, the right column set
        let f = BitmapFont {
            face: "Test".into(),
            ascent: 2,
            height: 2,
            first: b'A',
            glyphs: vec![Glyph { width: 2, rows: vec![0b01, 0b01], coverage: None }],
            default_char: b'A',
            leading: (0, 0),
        };
        // 150 %: the column spans 1.5 to 3, half the middle pixel and all of the right one
        let big = f.resampled_smooth(3, (0, 0));
        let g = big.glyph('A');
        assert_eq!(g.width, 3);
        assert_eq!(g.coverage.as_deref(), Some(&[0, 128, 255, 0, 128, 255, 0, 128, 255][..]));
        let mut bmp = Bitmap::new(3, 3, Rgb::hex(0xFFFFFF));
        big.draw_px(&mut bmp, 0, 0, "A", Rgb::hex(0));
        let row: Vec<u32> = (0..3).map(|x| bmp.get(x, 1).map_or(0, |c| c.0 & 0xFF)).collect();
        assert_eq!(row, [255, 127, 0]);
        // 200 %: whole pixels as before; without a display scale (a larger font size at
        // 100 %) the embedded bitmaps, unsmoothed
        assert!(f.resampled_smooth(4, (0, 0)).glyph('A').coverage.is_none());
        assert!(f.resampled(3, (0, 0)).glyph('A').coverage.is_none());
    }

    /// Enlarged to more than the 64 pixels a row holds (the console font at 300 % on a display
    /// at 300 %, where its cell is 72 pixels wide), every pixel is still drawn.
    #[test]
    fn a_glyph_wider_than_a_row_holds_is_drawn_whole() {
        // "A": 8 × 12, its outer columns set
        let f = BitmapFont {
            face: "Test".into(),
            ascent: 10,
            height: 12,
            first: b'A',
            glyphs: vec![Glyph { width: 8, rows: vec![0x81; 12], coverage: None }],
            default_char: b'A',
            leading: (0, 0),
        };
        for (ppem, col) in [(96, 8), (108, 9), (144, 12)] {
            for big in [f.resampled(ppem, (0, 0)), f.resampled_smooth(ppem, (0, 0))] {
                let w = 8 * col;
                let mut bmp = Bitmap::new(w as u32, ppem, Rgb::hex(0xFFFFFF));
                assert_eq!(big.draw_px(&mut bmp, 0, 0, "A", Rgb::hex(0)), w);
                for x in 0..w {
                    let ink = x < col || x >= w - col;
                    let c = Rgb::hex(if ink { 0 } else { 0xFFFFFF });
                    assert_eq!(bmp.get(x, ppem as i32 / 2), Some(c), "{ppem} {x}");
                }
            }
        }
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
