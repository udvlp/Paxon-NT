//! Button glyphs: the size as 32-bit number, then a .bmp file. The colour of the lower left
//! pixel is transparent. The .bmp decoder also serves pictures and the strips of image lists
//! (images.rs).

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::font::Face;
use crate::theme::{self, State};

/// A decoded glyph: `None` pixels are transparent.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<Option<Rgb>>,
}

/// The pixels of a .bmp file, top row first: width, height and colours. Only uncompressed
/// 1/4/8/24/32-bit images.
pub fn decode_bmp(bmp: &[u8]) -> Option<(i32, i32, Vec<Rgb>)> {
    if bmp.get(..2)? != b"BM" {
        return None;
    }
    let u16_at = |o: usize| bmp.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| bmp.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let offset = u32_at(10)? as usize;
    let header = u32_at(14)? as usize;
    let width = u32_at(18)? as i32;
    let raw_h = u32_at(22)? as i32;
    let bits = u16_at(28)?;
    if u32_at(30)? != 0 || width <= 0 || raw_h == 0 || width > 4096 || raw_h.unsigned_abs() > 4096 {
        return None;
    }
    let height = raw_h.abs();
    let colors = match u32_at(46)? {
        0 if bits <= 8 => 1usize << bits,
        n => n as usize,
    };
    let palette: Vec<Rgb> = (0..if bits <= 8 { colors } else { 0 })
        .map(|i| {
            let p = 14 + header + i * 4;
            bmp.get(p..p + 3).map(|b| Rgb::new(b[2], b[1], b[0]))
        })
        .collect::<Option<_>>()?;
    let stride = ((width as usize * bits as usize).div_ceil(32)) * 4;
    let mut px = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        // bottom-up unless the height is negative
        let row = if raw_h > 0 { height - 1 - y } else { y } as usize;
        let line = bmp.get(offset + row * stride..offset + (row + 1) * stride)?;
        for x in 0..width as usize {
            let c = match bits {
                1 => palette.get(((line[x / 8] >> (7 - x % 8)) & 1) as usize).copied(),
                4 => palette
                    .get(((line[x / 2] >> if x % 2 == 0 { 4 } else { 0 }) & 15) as usize)
                    .copied(),
                8 => palette.get(line[x] as usize).copied(),
                24 => Some(Rgb::new(line[x * 3 + 2], line[x * 3 + 1], line[x * 3])),
                32 => Some(Rgb::new(line[x * 4 + 2], line[x * 4 + 1], line[x * 4])),
                _ => None,
            }?;
            px.push(c);
        }
    }
    Some((width, height, px))
}

impl Glyph {
    /// `data`: the size, then the .bmp file. Only uncompressed 1/4/8/24/32-bit images.
    pub fn from_data(data: &[u8]) -> Option<Glyph> {
        Glyph::from_bmp(data.get(4..)?)
    }

    /// A .bmp file whose lower left pixel's colour is transparent.
    pub fn from_bmp(bmp: &[u8]) -> Option<Glyph> {
        let (width, height, px) = decode_bmp(bmp)?;
        let transparent = px[((height - 1) * width) as usize];
        Some(Glyph::masked(width, height, px, transparent))
    }

    /// A PNG picture, opaque (alpha left out): 8-bit greyscale, RGB and their alpha forms
    /// (with `png`'s expansion also palettes and fewer bits).
    pub fn from_png(data: &[u8]) -> Option<Glyph> {
        let mut d = png::Decoder::new(std::io::Cursor::new(data));
        d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = d.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        let buf = &buf[..info.buffer_size()];
        let step = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => return None,
        };
        let pixels: Vec<Option<Rgb>> = buf
            .chunks_exact(step)
            .map(|p| {
                Some(if step < 3 { Rgb::new(p[0], p[0], p[0]) } else { Rgb::new(p[0], p[1], p[2]) })
            })
            .collect();
        let (w, h) = (i32::try_from(info.width).ok()?, i32::try_from(info.height).ok()?);
        (pixels.len() == (w as usize) * (h as usize)).then_some(Glyph {
            width: w,
            height: h,
            pixels,
        })
    }

    /// A picture file as its first bytes tell: PNG, JPEG or BMP (opaque).
    pub fn from_picture(data: &[u8]) -> Option<Glyph> {
        if data.starts_with(b"\x89PNG") {
            Glyph::from_png(data)
        } else if data.starts_with(&[0xff, 0xd8]) {
            Glyph::from_jpeg(data)
        } else {
            let (width, height, px) = decode_bmp(data)?;
            Some(Glyph { width, height, pixels: px.into_iter().map(Some).collect() })
        }
    }

    /// A JPEG picture, opaque. Greyscale and RGB; others give `None`.
    pub fn from_jpeg(data: &[u8]) -> Option<Glyph> {
        let mut d = jpeg_decoder::Decoder::new(data);
        let px = d.decode().ok()?;
        let info = d.info()?;
        let (w, h) = (i32::from(info.width), i32::from(info.height));
        let pixels: Vec<Option<Rgb>> = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => {
                px.as_chunks::<3>().0.iter().map(|c| Some(Rgb::new(c[0], c[1], c[2]))).collect()
            }
            jpeg_decoder::PixelFormat::L8 => px.iter().map(|&l| Some(Rgb::new(l, l, l))).collect(),
            _ => return None,
        };
        (pixels.len() == (w * h) as usize).then_some(Glyph { width: w, height: h, pixels })
    }

    /// An image of `width` × `height` pixels (top row first) without the pixels of colour
    /// `transparent`.
    pub fn masked(width: i32, height: i32, px: Vec<Rgb>, transparent: Rgb) -> Glyph {
        let pixels = px.into_iter().map(|c| (c != transparent).then_some(c)).collect();
        Glyph { width, height, pixels }
    }

    /// The colour at (`x`, `y`); `None` where transparent or outside.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgb> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        self.pixels[(y * self.width + x) as usize]
    }

    /// Draws the glyph with its top left corner at the logical point (x, y). `disabled`: in one
    /// grey (there is no separate disabled image).
    pub fn draw(&self, bmp: &mut Bitmap, x: i32, y: i32, disabled: Option<Rgb>) {
        // a picture keeps its colours when the program draws dark
        bmp.with_dark(false, |bmp| self.draw_as_is(bmp, x, y, disabled));
    }

    fn draw_as_is(&self, bmp: &mut Bitmap, x: i32, y: i32, disabled: Option<Rgb>) {
        // row by row in runs of one colour
        for gy in 0..self.height {
            let row = &self.pixels[(gy * self.width) as usize..((gy + 1) * self.width) as usize];
            let mut gx = 0;
            while gx < row.len() {
                let Some(c) = row[gx] else {
                    gx += 1;
                    continue;
                };
                let c = disabled.unwrap_or(c);
                let n =
                    row[gx..].iter().take_while(|p| p.map(|p| disabled.unwrap_or(p)) == Some(c));
                let n = n.count();
                bmp.fill_rect(Rect::new(x + gx as i32, y + gy, n as i32, 1), c);
                gx += n;
            }
        }
    }
}

/// A themed button with a glyph left of the caption, 4 px apart, centred together in the
/// content rectangle of the theme (3 px inside).
pub fn button(
    bmp: &mut Bitmap,
    r: Rect,
    s: State,
    g: &crate::images::Picture,
    caption: &str,
    face: &Face,
    fg: Rgb,
) {
    let (gw, gh) = (g.width(), g.height());
    theme::button(bmp, r, s, "", face, fg);
    let (tw, spacing) =
        if caption.is_empty() { (0, 0) } else { (theme::caption_width(caption, face), 4) };
    let gx = r.x + 3 + (r.w - 6 - (gw + spacing + tw) + 1) / 2;
    let gy = r.y + 3 + (r.h - 6 - gh + 1) / 2;
    let off = i32::from(s.pressed);
    g.draw_symbol(bmp, gx + off, gy + off, s.disabled.then_some(DISABLED));
    if !caption.is_empty() {
        let ty = r.y + (r.h - face.scaled_height(bmp.scale())) / 2;
        let c = if s.disabled { DISABLED } else { fg };
        theme::draw_caption(bmp, gx + gw + spacing + off, ty + off, caption, face, c);
    }
}

/// Glyph and caption of a disabled button.
const DISABLED: Rgb = Rgb::hex(0xA0A0A0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_with_an_impossible_height_is_none() {
        let mut bmp = vec![0; 62];
        bmp[..2].copy_from_slice(b"BM");
        bmp[10] = 62;
        bmp[14] = 40;
        bmp[18] = 1;
        bmp[28] = 24;
        for height in [i32::MIN, i32::MAX, 0, -4097] {
            bmp[22..26].copy_from_slice(&height.to_le_bytes());
            assert!(Glyph::from_picture(&bmp).is_none(), "{height}");
        }
    }

    #[test]
    fn a_png_reads_in_grey_and_colour() {
        for (colour, px) in [
            (png::ColorType::Grayscale, vec![0u8, 255]),
            (png::ColorType::Rgba, vec![255, 0, 0, 255, 0, 0, 255, 0]),
        ] {
            let mut data = Vec::new();
            let mut e = png::Encoder::new(&mut data, 2, 1);
            e.set_color(colour);
            e.write_header().unwrap().write_image_data(&px).unwrap();
            let g = Glyph::from_picture(&data).unwrap();
            assert_eq!((g.width, g.height), (2, 1));
            let want = if colour == png::ColorType::Grayscale {
                [Rgb::new(0, 0, 0), Rgb::new(255, 255, 255)]
            } else {
                [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)]
            };
            assert_eq!(g.pixels, want.map(Some).to_vec());
        }
    }

    #[test]
    fn draw_fills_every_pixel_of_the_glyph() {
        let (a, b, mask) = (Rgb::hex(0x112233), Rgb::hex(0x445566), Rgb::hex(0xFF00FF));
        // runs of one colour, of two, with gaps, to the end of the row
        let rows = [[a, a, b, mask, a], [mask, mask, mask, mask, mask], [b, mask, b, b, b]];
        let g = Glyph::masked(5, 3, rows.concat(), mask);
        let bg = Rgb::hex(0xFFFFFF);
        for scale in [1, 2] {
            for disabled in [None, Some(Rgb::hex(0x808080))] {
                let mut bmp = Bitmap::with_scale(8, 6, bg, scale);
                g.draw(&mut bmp, 2, 1, disabled);
                for y in 0..6 {
                    for x in 0..8 {
                        let inside = (2..7).contains(&x) && (1..4).contains(&y);
                        let p =
                            if inside { rows[(y - 1) as usize][(x - 2) as usize] } else { mask };
                        let want = if p == mask { bg } else { disabled.unwrap_or(p) };
                        assert_eq!(bmp.get(x, y), Some(want), "{x}, {y} at scale {scale}");
                    }
                }
            }
        }
    }

    #[test]
    fn four_bit_arrow() {
        // the up button of the device settings
        let hex = "F6000000424DF600000000000000760000002800000010000000100000000100\
            0400000000008000000000000000000000001000000010000000000000000000\
            80000080000000808000800000008000800080800000C0C0C000808080000000\
            FF0000FF000000FFFF00FF000000FF00FF00FFFF0000FFFFFF00BBBBBBBBBBBB\
            BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB88888BB\
            BBBBBBBBB88888BBBBBBBBBBB88888BBBBBBBBBBB88888BBBBBBBBBBB88888BB\
            BBBBBB88888888888BBBBBB888888888BBBBBBBB8888888BBBBBBBBBB88888BB\
            BBBBBBBBBB888BBBBBBBBBBBBBB8BBBBBBBBBBBBBBBBBBBBBBBB";
        let data: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let g = Glyph::from_data(&data).unwrap();
        assert_eq!((g.width, g.height), (16, 16));
        // the tip of the arrow at the top, grey (palette 8 = $808080)
        let row = |y: i32| {
            (0..16).filter(|&x| g.pixels[(y * 16 + x) as usize].is_some()).collect::<Vec<_>>()
        };
        assert_eq!(row(1), vec![7]);
        assert_eq!(row(6), (2..=12).collect::<Vec<_>>());
        assert_eq!(row(11), (5..=9).collect::<Vec<_>>());
        assert_eq!(g.pixels[16 + 7], Some(Rgb::new(0x80, 0x80, 0x80)));
        assert!(row(0).is_empty() && row(12).is_empty());
    }
}
