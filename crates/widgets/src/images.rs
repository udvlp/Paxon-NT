//! Image lists and pictures the program loads at run time.
//!
//! The program registers the lists by name ([`set_list`]) and controls look them up by the
//! name in their `images` field, so the forms show images only when the program has registered
//! them (not in `--render`). The registry belongs to the thread that paints the forms.

use std::cell::RefCell;
use std::sync::Arc;

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::glyph::{self, Glyph};

/// The colour that is transparent in Paxon's image strips (`ImageList_AddMasked`,
/// `ImageList_LoadImage` with `RGB (255, 0, 255)`).
pub const MASK_COLOR: Rgb = Rgb::hex(0xFF00FF);

/// An image list: images of the same size, the strip of a bitmap cut from left to right.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageList {
    pub width: i32,
    pub height: i32,
    pub images: Vec<Glyph>,
}

impl ImageList {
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
        Some(ImageList { width, height: h, images })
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
        if let Some(g) = self.images.get(index) {
            g.draw(bmp, x, y, None);
        }
    }
}

thread_local! {
    static LISTS: RefCell<Vec<(String, Arc<ImageList>)>> = const { RefCell::new(Vec::new()) };
}

/// Registers the image list component `name` (`None`: removes it). Names compare without case.
pub fn set_list(name: &str, list: Option<ImageList>) {
    LISTS.with(|l| {
        let mut l = l.borrow_mut();
        l.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        if let Some(list) = list {
            l.push((name.to_string(), Arc::new(list)));
        }
    });
}

/// The registered image list `name` (as a control's `images` names it).
pub fn list(name: &str) -> Option<Arc<ImageList>> {
    LISTS.with(|l| {
        l.borrow().iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, list)| list.clone())
    })
}

/// The image list `name`, if there is a name and it is registered.
pub fn images_of(name: Option<&str>) -> Option<Arc<ImageList>> {
    name.and_then(list)
}

thread_local! {
    static GLYPHS: RefCell<Vec<(String, Arc<Glyph>)>> = const { RefCell::new(Vec::new()) };
}

/// Registers the picture `name` of buttons (`None`: removes it). Names compare without case.
pub fn set_glyph(name: &str, glyph: Option<Glyph>) {
    GLYPHS.with(|l| {
        let mut l = l.borrow_mut();
        l.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        if let Some(g) = glyph {
            l.push((name.to_string(), Arc::new(g)));
        }
    });
}

/// The registered button picture `name`.
pub fn glyph(name: &str) -> Option<Arc<Glyph>> {
    GLYPHS.with(|l| {
        l.borrow().iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, g)| g.clone())
    })
}

/// An image control: `stretch` fills `r` (nearest pixel), `center` centres the picture, else
/// it sits at the top left.
pub fn draw_picture(bmp: &mut Bitmap, r: Rect, picture: &Glyph, img: &crate::widget::Image) {
    let (pw, ph) = (picture.width, picture.height);
    if pw <= 0 || ph <= 0 {
        return;
    }
    if img.stretch && (pw, ph) != (r.w, r.h) && r.w > 0 && r.h > 0 {
        // in physical pixels, so a scaled window samples the picture finer
        let s = bmp.scale();
        let (w, h) = (r.w * s, r.h * s);
        for y in 0..h {
            let sy = (y * ph / h) as usize;
            for x in 0..w {
                let sx = (x * pw / w) as usize;
                if let Some(c) = picture.pixels[sy * pw as usize + sx] {
                    bmp.set_px(r.x * s + x, r.y * s + y, c);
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
        set_list("Test_Images", ImageList::from_bmp(&data, 4, MASK_COLOR));
        assert_eq!(images_of(Some("test_images")).unwrap().count(), 1);
        set_list("TEST_IMAGES", None);
        assert!(images_of(Some("test_images")).is_none());
    }
}
