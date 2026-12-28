//! Image lists and pictures the program loads at run time.
//!
//! The program registers the lists by name in the [`Assets`] of its fonts
//! ([`crate::Fonts::update_assets`]) and controls look them up by the name in their `images`
//! field, so the forms show images only when the program has registered them (not in
//! `--render`).

use std::sync::Arc;

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::glyph::{self, Glyph};
use crate::vector::VectorImages;

/// The colour that is transparent in Paxon's image strips (`ImageList_AddMasked`,
/// `ImageList_LoadImage` with `RGB (255, 0, 255)`).
pub const MASK_COLOR: Rgb = Rgb::hex(0xFF00FF);

/// A picture: a bitmap's pixels (the QR code), or an SVG image drawn for the physical pixels
/// it covers, sharp at every display scale (the program's pictures and button glyphs).
#[derive(Debug, PartialEq)]
pub enum Picture {
    Bitmap(Glyph),
    Vector(VectorImages),
}

impl From<Glyph> for Picture {
    fn from(g: Glyph) -> Picture {
        Picture::Bitmap(g)
    }
}

impl Picture {
    /// An SVG file as a picture of the logical size it gives; `None` if it is not SVG.
    pub fn from_svg(source: &[u8]) -> Option<Picture> {
        VectorImages::single(source).map(Picture::Vector)
    }

    /// The logical width.
    pub fn width(&self) -> i32 {
        match self {
            Picture::Bitmap(g) => g.width,
            Picture::Vector(v) => v.width,
        }
    }

    /// The logical height.
    pub fn height(&self) -> i32 {
        match self {
            Picture::Bitmap(g) => g.height,
            Picture::Vector(v) => v.height,
        }
    }

    /// Draws the picture with its top left corner at the logical point (`x`, `y`);
    /// `disabled`: all of it in that one colour.
    pub fn draw(&self, bmp: &mut Bitmap, x: i32, y: i32, disabled: Option<Rgb>) {
        match self {
            Picture::Bitmap(g) => g.draw(bmp, x, y, disabled),
            Picture::Vector(v) => v.draw(bmp, x, y, 0, |c, _| disabled.unwrap_or(c)),
        }
    }

    /// Draws the symbol of a button as [`Picture::draw`] does, but when the program draws dark,
    /// in the dark counterparts of its colours, as the check boxes are.
    pub fn draw_symbol(&self, bmp: &mut Bitmap, x: i32, y: i32, disabled: Option<Rgb>) {
        let Picture::Vector(v) = self else { return self.draw(bmp, x, y, disabled) };
        if disabled.is_some() || !bmp.dark() {
            return self.draw(bmp, x, y, disabled);
        }
        // (a symbol has few colours: each darkened once)
        let last = std::cell::Cell::new(None);
        v.draw(bmp, x, y, 0, |c, _| match last.get() {
            Some((from, to)) if from == c => to,
            _ => {
                let to = crate::color::darkened(c);
                last.set(Some((c, to)));
                to
            }
        });
    }
}

/// An image list: images of the same size, the strip of a bitmap cut from left to right, or
/// SVG files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImageList {
    pub width: i32,
    pub height: i32,
    /// The images at their logical size (of SVG: the pixels at least half covered).
    pub images: Vec<Glyph>,
    /// The images as SVG, drawn sharp at every scale (`None`: a bitmap's).
    pub vector: Option<Arc<VectorImages>>,
}

impl ImageList {
    /// The images of SVG files, one per index, `width` × `height` logical pixels each; an empty
    /// file is an empty cell. `None` if a file is not SVG.
    pub fn from_svg(width: i32, height: i32, sources: &[&[u8]]) -> Option<ImageList> {
        let vector = VectorImages::new(width, height, sources)?;
        let images = (0..vector.count()).map(|i| vector.glyph(i)).collect();
        Some(ImageList { width, height, images, vector: Some(Arc::new(vector)) })
    }

    /// The images of a .bmp strip `width` pixels wide each (as high as the bitmap), with
    /// `transparent` masked out.
    pub fn from_bmp(bmp: &[u8], width: i32, transparent: Rgb) -> Option<ImageList> {
        let (w, h, px) = glyph::decode_bmp(bmp)?;
        if width <= 0 {
            return None;
        }
        let images = (0..w / width)
            .map(|i| {
                let cut = (0..h)
                    .flat_map(|y| (0..width).map(move |x| (y * w + i * width + x) as usize))
                    .map(|k| px[k])
                    .collect();
                Glyph::masked(width, h, cut, transparent)
            })
            .collect();
        Some(ImageList { width, height: h, images, vector: None })
    }

    pub fn count(&self) -> usize {
        self.images.len()
    }

    /// The image `index`, if the list has it.
    pub fn get(&self, index: i64) -> Option<&Glyph> {
        usize::try_from(index).ok().and_then(|i| self.images.get(i))
    }

    /// Draws the image with its top left corner at (`x`, `y`).
    pub fn draw(&self, bmp: &mut Bitmap, x: i32, y: i32, index: usize) {
        if let Some(v) = &self.vector {
            v.draw(bmp, x, y, index, |c, _| c);
        } else if let Some(g) = self.images.get(index) {
            g.draw(bmp, x, y, None);
        }
    }
}

/// The image lists and button pictures the program has registered, by name (names compare
/// without case). The Delphi forms held them as components; here the program puts them in.
#[derive(Debug, Clone, Default)]
pub struct Assets {
    lists: Vec<(String, Arc<ImageList>)>,
    glyphs: Vec<(String, Arc<Picture>)>,
}

/// Puts `value` under `name` into `entries`, or removes the entry (`None`).
fn put<T>(entries: &mut Vec<(String, Arc<T>)>, name: &str, value: Option<T>) {
    entries.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    if let Some(v) = value {
        entries.push((name.to_string(), Arc::new(v)));
    }
}

/// The entry `name` of `entries`.
fn get<T>(entries: &[(String, Arc<T>)], name: &str) -> Option<Arc<T>> {
    entries.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone())
}

impl Assets {
    /// Registers the image list component `name` (`None`: removes it).
    pub fn set_list(&mut self, name: &str, list: Option<ImageList>) {
        put(&mut self.lists, name, list);
    }

    /// The registered image list `name` (as a control's `images` names it).
    pub fn list(&self, name: &str) -> Option<Arc<ImageList>> {
        get(&self.lists, name)
    }

    /// The image list `name`, if there is a name and it is registered.
    pub fn images_of(&self, name: Option<&str>) -> Option<Arc<ImageList>> {
        name.and_then(|n| self.list(n))
    }

    /// Registers the picture `name` of buttons (`None`: removes it).
    pub fn set_glyph(&mut self, name: &str, glyph: Option<Picture>) {
        put(&mut self.glyphs, name, glyph);
    }

    /// The registered button picture `name`.
    pub fn glyph(&self, name: &str) -> Option<Arc<Picture>> {
        get(&self.glyphs, name)
    }
}

/// An image control: `stretch` fills `r` (a bitmap's nearest pixel, an SVG rendered for the
/// physical pixels), `center` centres the picture, else it sits at the top left.
pub fn draw_picture(bmp: &mut Bitmap, r: Rect, picture: &Picture, img: &crate::widget::Image) {
    let (pw, ph) = (picture.width(), picture.height());
    if pw <= 0 || ph <= 0 {
        return;
    }
    if let Picture::Vector(v) = picture
        && img.stretch
        && r.w > 0
        && r.h > 0
    {
        v.draw_in(bmp, r, 0, |c, _| c);
        return;
    }
    if let Picture::Bitmap(picture) = picture
        && img.stretch
        && (pw, ph) != (r.w, r.h)
        && r.w > 0
        && r.h > 0
    {
        // in physical pixels, so a scaled window samples the picture finer
        let p = bmp.px_rect(r);
        let (w, h) = (p.w, p.h);
        for y in 0..h {
            let sy = (y * ph / h) as usize;
            for x in 0..w {
                let sx = (x * pw / w) as usize;
                if let Some(c) = picture.pixels[sy * pw as usize + sx] {
                    bmp.put_px(p.x + x, p.y + y, c);
                }
            }
        }
        return;
    }
    let (x, y) = if img.center { (r.x + (r.w - pw) / 2, r.y + (r.h - ph) / 2) } else { (r.x, r.y) };
    picture.draw(bmp, x, y, None);
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A 24-bit .bmp of `w` × `h` from a function of the pixel position.
    pub(crate) fn bmp24(w: i32, h: i32, f: impl Fn(i32, i32) -> Rgb) -> Vec<u8> {
        let stride = ((w * 3 + 3) & !3) as usize;
        let mut b = Vec::new();
        b.extend_from_slice(b"BM");
        b.extend_from_slice(&(54 + stride as u32 * h as u32).to_le_bytes());
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&54u32.to_le_bytes());
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&24u16.to_le_bytes());
        b.extend_from_slice(&[0; 24]);
        for y in (0..h).rev() {
            let mut line = Vec::new();
            for x in 0..w {
                let c = f(x, y);
                line.extend_from_slice(&[c.b(), c.g(), c.r()]);
            }
            line.resize(stride, 0);
            b.extend_from_slice(&line);
        }
        b
    }

    #[test]
    fn strip_is_cut_into_images() {
        // three images 4 x 2: image i has colour i in its left column, the rest transparent
        let data =
            bmp24(12, 2, |x, _| if x % 4 == 0 { Rgb::new(x as u8 / 4, 0, 0) } else { MASK_COLOR });
        let list = ImageList::from_bmp(&data, 4, MASK_COLOR).unwrap();
        assert_eq!((list.count(), list.width, list.height), (3, 4, 2));
        assert_eq!(list.get(2).unwrap().pixel(0, 1), Some(Rgb::new(2, 0, 0)));
        assert_eq!(list.get(2).unwrap().pixel(1, 1), None);
        assert!(list.get(3).is_none() && list.get(-1).is_none());
    }

    #[test]
    fn registry_by_name() {
        let data = bmp24(4, 1, |_, _| Rgb::new(1, 2, 3));
        let mut assets = Assets::default();
        assets.set_list("Test_Images", ImageList::from_bmp(&data, 4, MASK_COLOR));
        assert_eq!(assets.images_of(Some("test_images")).unwrap().count(), 1);
        assert!(assets.images_of(None).is_none());
        assets.set_list("TEST_IMAGES", None);
        assert!(assets.images_of(Some("test_images")).is_none());
        assets.set_glyph("Ok", Glyph::from_bmp(&data).map(Picture::from));
        assert_eq!(assets.glyph("OK").unwrap().width(), 4);
        assets.set_glyph("ok", None);
        assert!(assets.glyph("Ok").is_none());
    }
}
