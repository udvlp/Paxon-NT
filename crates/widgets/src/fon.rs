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

/// All fonts of a `.fon` file.
pub fn read_fon(data: &[u8]) -> Result<Vec<BitmapFont>, FontFileError> {
    let u16_at = |p: usize| -> Result<usize, FontFileError> {
        data.get(p..p + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
            .ok_or(FontFileError::TruncatedFon)
    };
    let ne = data
        .get(0x3C..0x40)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or(FontFileError::NotFon)?;
    if data.get(ne..ne + 2) != Some(b"NE") {
        return Err(FontFileError::NotNe);
    }
    let mut p = ne + u16_at(ne + 0x24)?;
    let shift = u16_at(p)?;
    p += 2;
    let mut fonts = Vec::new();
    loop {
        let type_id = u16_at(p)?;
        if type_id == 0 {
            break;
        }
        let count = u16_at(p + 2)?;
        p += 8;
        for _ in 0..count {
            let (offset, length) = (u16_at(p)? << shift, u16_at(p + 2)? << shift);
            p += 12;
            if type_id == 0x8008 {
                let fnt =
                    data.get(offset..offset + length).ok_or(FontFileError::ResourceOutside)?;
                fonts.push(read_fnt(fnt)?);
            }
        }
    }
    Ok(fonts)
}

/// One `.fnt` font.
pub fn read_fnt(data: &[u8]) -> Result<BitmapFont, FontFileError> {
    let u16_at = |p: usize| data.get(p..p + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32);
    let u32_at = |p: usize| data.get(p..p + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let bad = || FontFileError::TruncatedFnt;
    let version = u16_at(0).ok_or_else(bad)?;
    let ascent = u16_at(74).ok_or_else(bad)?;
    let height = u16_at(88).ok_or_else(bad)?;
    let (first, last, default_char) = (data[95], data[96], data[97].wrapping_add(data[95]));
    let face_at = u32_at(105).ok_or_else(bad)? as usize;
    let face_end =
        data[face_at..].iter().position(|&b| b == 0).map(|n| face_at + n).ok_or_else(bad)?;
    let face = encoding_rs::WINDOWS_1252
        .decode_without_bom_handling(&data[face_at..face_end])
        .0
        .into_owned();
    let (table, entry) = match version {
        0x200 => (118, 4),
        0x300 => (148, 6),
        v => return Err(FontFileError::FntVersion(v)),
    };
    let mut glyphs = Vec::new();
    for n in 0..=(last - first) as usize {
        let e = table + n * entry;
        let width = u16_at(e).ok_or_else(bad)?;
        let offset = if entry == 4 {
            u16_at(e + 2).ok_or_else(bad)?
        } else {
            u32_at(e + 2).ok_or_else(bad)?
        } as usize;
        let columns = width.div_ceil(8) as usize;
        let mut rows = Vec::with_capacity(height as usize);
        for row in 0..height as usize {
            let mut bits = 0u64;
            for col in 0..columns {
                bits = bits << 8
                    | *data.get(offset + col * height as usize + row).ok_or_else(bad)? as u64;
            }
            rows.push(bits >> (columns * 8 - width as usize));
        }
        glyphs.push(Glyph { width, rows });
    }
    Ok(BitmapFont { face, ascent, height, first, glyphs, default_char, leading: (0, 0) })
}

impl BitmapFont {
    /// The font at `ppem` pixels per em as the embedded bitmaps of Paxon.ttf: each glyph the
    /// whole cell, scaled by nearest neighbour, the cell width rounded; `leading` pixels at the
    /// font's own size above and below the cell, scaled as the line metrics there.
    pub fn resampled(&self, ppem: u32, leading: (u32, u32)) -> BitmapFont {
        let h = self.height.max(1);
        let ppem = ppem.max(1);
        let scale = |v: u32| (v * ppem + h / 2) / h;
        let glyphs = self
            .glyphs
            .iter()
            .map(|g| {
                let (w, cw) = (g.width, scale(g.width).max(1));
                let rows = (0..ppem)
                    .map(|y| {
                        let src = g.rows.get((y * h / ppem) as usize).copied().unwrap_or(0);
                        (0..cw).fold(0u64, |acc, x| (acc << 1) | (src >> (w - 1 - x * w / cw) & 1))
                    })
                    .collect();
                Glyph { width: cw, rows }
            })
            .collect();
        let ascent = scale(self.ascent);
        let line_ascent = scale(self.ascent + leading.0);
        let line_descent = scale(self.height - self.ascent + leading.1);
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
}
