//! Images drawn from SVG at the size they take in the bitmap they go into, so that they stay
//! sharp at every display scale (the images of the command bar and the menus,
//! `resources/toolbar`). Rendered with resvg on the widgets' tiny-skia; each size is rendered
//! once and kept.

use std::sync::{Arc, Mutex};

use resvg::usvg;

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::glyph::Glyph;

/// An image rendered at one size: per pixel, top row first, its colour and coverage
/// (0: transparent, 255: opaque).
#[derive(Debug, Clone, PartialEq)]
pub struct Raster {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<(Rgb, u8)>,
}

impl Raster {
    /// `tree` rendered into `width` × `height` pixels (stretched to fill them).
    fn render(tree: &usvg::Tree, width: i32, height: i32) -> Option<Raster> {
        let mut pixmap = tiny_skia::Pixmap::new(width.try_into().ok()?, height.try_into().ok()?)?;
        let size = tree.size();
        let t = tiny_skia::Transform::from_scale(
            width as f32 / size.width(),
            height as f32 / size.height(),
        );
        resvg::render(tree, t, &mut pixmap.as_mut());
        let pixels = pixmap
            .pixels()
            .iter()
            .map(|p| {
                let c = p.demultiply();
                (Rgb::new(c.red(), c.green(), c.blue()), c.alpha())
            })
            .collect();
        Some(Raster { width, height, pixels })
    }
}

/// The rasters of one size, by image.
type Rendered = ((i32, i32), Vec<Option<Arc<Raster>>>);

/// The images of an image list as SVG, all of one logical size.
pub struct VectorImages {
    pub width: i32,
    pub height: i32,
    /// `None`: no image at that index (an empty cell of the list).
    trees: Vec<Option<usvg::Tree>>,
    /// The sizes drawn so far.
    rendered: Mutex<Vec<Rendered>>,
}

impl std::fmt::Debug for VectorImages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VectorImages")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("count", &self.trees.len())
            .finish()
    }
}

/// Two lists of vector images are the same list (they are only compared through the image
/// lists that hold them).
impl PartialEq for VectorImages {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl VectorImages {
    /// Images of `width` × `height` logical pixels from SVG files, one per index; an empty
    /// file leaves the index without an image. `None` if a file is not SVG.
    pub fn new(width: i32, height: i32, sources: &[&[u8]]) -> Option<VectorImages> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let options = usvg::Options::default();
        let resolvers = usvg::Resolvers::default();
        let trees = sources
            .iter()
            .map(|s| {
                if s.is_empty() {
                    Some(None)
                } else {
                    usvg::Tree::from_data(s, &options, &resolvers).ok().map(Some)
                }
            })
            .collect::<Option<Vec<_>>>()?;
        Some(VectorImages { width, height, trees, rendered: Mutex::new(Vec::new()) })
    }

    /// One SVG image at the logical size its `width` and `height` give (rounded). `None` if
    /// it is not SVG or has no size.
    pub fn single(source: &[u8]) -> Option<VectorImages> {
        let tree =
            usvg::Tree::from_data(source, &usvg::Options::default(), &usvg::Resolvers::default())
                .ok()?;
        let size = tree.size();
        VectorImages::new(size.width().round() as i32, size.height().round() as i32, &[source])
    }

    pub fn count(&self) -> usize {
        self.trees.len()
    }

    /// The image `index` rendered at `width` × `height` pixels.
    pub fn raster(&self, index: usize, width: i32, height: i32) -> Option<Arc<Raster>> {
        let tree = self.trees.get(index)?.as_ref()?;
        let mut rendered = self.rendered.lock().unwrap_or_else(|e| e.into_inner());
        let at = match rendered.iter().position(|(size, _)| *size == (width, height)) {
            Some(i) => i,
            None => {
                rendered.push(((width, height), vec![None; self.trees.len()]));
                rendered.len() - 1
            }
        };
        let slot = &mut rendered[at].1[index];
        if slot.is_none() {
            *slot = Raster::render(tree, width, height).map(Arc::new);
        }
        slot.clone()
    }

    /// The image `index` at its logical size as a glyph: the pixels at least half covered,
    /// for what reads images pixel by pixel. An empty glyph where there is no image.
    pub fn glyph(&self, index: usize) -> Glyph {
        let (w, h) = (self.width, self.height);
        let pixels = match self.raster(index, w, h) {
            Some(r) => r.pixels.iter().map(|&(c, a)| (a >= 128).then_some(c)).collect(),
            None => vec![None; (w * h) as usize],
        };
        Glyph { width: w, height: h, pixels }
    }

    /// Draws the image `index` with its top left corner at the logical point (`x`, `y`),
    /// rendered for the physical pixels it covers there. `colour` gives each pixel's colour
    /// from the image's and the background's; it is mixed in by the pixel's coverage. The
    /// colours stay as they are when the program draws dark, as a picture's do.
    pub fn draw(
        &self,
        bmp: &mut Bitmap,
        x: i32,
        y: i32,
        index: usize,
        colour: impl Fn(Rgb, Rgb) -> Rgb,
    ) {
        self.draw_in(bmp, Rect::new(x, y, self.width, self.height), index, colour);
    }

    /// Draws the image `index` stretched to the logical rectangle `r`, rendered for the
    /// physical pixels it covers; `colour` as in [`VectorImages::draw`].
    pub fn draw_in(
        &self,
        bmp: &mut Bitmap,
        r: Rect,
        index: usize,
        colour: impl Fn(Rgb, Rgb) -> Rgb,
    ) {
        let p = bmp.px_rect(r);
        let Some(r) = self.raster(index, p.w, p.h) else { return };
        bmp.with_dark(false, |bmp| {
            for gy in 0..r.height {
                for gx in 0..r.width {
                    let (c, a) = r.pixels[(gy * r.width + gx) as usize];
                    let (px, py) = (p.x + gx, p.y + gy);
                    if a == 0 {
                        continue;
                    }
                    let Some(bg) = bmp.get_px(px, py) else { continue };
                    bmp.blend_px(px, py, colour(c, bg), a);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red square in the left half of a 4 × 4 image, transparent on the right.
    const HALF: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"
        viewBox="0 0 4 4"><rect x="0" y="0" width="2" height="4" fill="#FF0000"/></svg>"##;

    #[test]
    fn renders_at_the_size_drawn() {
        let v = VectorImages::new(4, 4, &[HALF, b""]).unwrap();
        assert_eq!(v.count(), 2);
        let r = v.raster(0, 8, 8).unwrap();
        assert_eq!((r.width, r.height, r.pixels.len()), (8, 8, 64));
        assert_eq!(r.pixels[0], (Rgb::new(255, 0, 0), 255));
        assert_eq!(r.pixels[7].1, 0);
        // kept: the same raster again
        assert!(Arc::ptr_eq(&r, &v.raster(0, 8, 8).unwrap()));
        assert!(v.raster(1, 8, 8).is_none(), "empty cell");
        assert!(v.raster(2, 8, 8).is_none(), "no such index");
        let g = v.glyph(0);
        assert_eq!((g.pixel(1, 3), g.pixel(2, 0)), (Some(Rgb::new(255, 0, 0)), None));
        assert!(v.glyph(1).pixels.iter().all(Option::is_none));
        assert!(VectorImages::new(4, 4, &[b"no svg"]).is_none());
    }

    #[test]
    fn drawn_sharp_at_twice_the_scale() {
        let v = VectorImages::new(4, 4, &[HALF]).unwrap();
        let mut bmp = Bitmap::with_scale(6, 6, Rgb::new(0, 0, 255), 2);
        v.draw(&mut bmp, 1, 1, 0, |c, _| c);
        // the logical image covers physical 2..10; its left half (2..6) is red, sharp at 5/6
        assert_eq!(bmp.get_px(2, 2), Some(Rgb::new(255, 0, 0)));
        assert_eq!(bmp.get_px(5, 9), Some(Rgb::new(255, 0, 0)));
        assert_eq!(bmp.get_px(6, 2), Some(Rgb::new(0, 0, 255)));
        assert_eq!(bmp.get_px(1, 2), Some(Rgb::new(0, 0, 255)));
    }
}
