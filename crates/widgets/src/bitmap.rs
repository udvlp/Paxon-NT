//! A 32-bit pixel buffer with clipping and a drawing origin.

use crate::color::Rgb;
use crate::scale::Scale;
use crate::smoothing::Gamma;
use std::path::Path;

/// A rectangle in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    /// Whether the point (`x`, `y`) lies inside.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The rectangle made smaller by `dx` on the left and right and `dy` on top and bottom.
    pub fn inflate(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.x - dx, self.y - dy, self.w + 2 * dx, self.h + 2 * dy)
    }

    pub fn offset(&self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn intersect(&self, o: &Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        Rect::new(x, y, (r - x).max(0), (b - y).max(0))
    }
}

/// Pixels as `0x00RRGGBB`, the format softbuffer presents.
///
/// Drawing coordinates are logical (96 dpi). At a scale above 100 % a logical pixel covers the
/// physical pixels between its edges, each edge rounded as [`Scale::px`] says (at 200 % the
/// 2 × 2 pixels GDI scaling would draw); anti-aliased shapes and text use the `_px` functions,
/// which take physical pixels relative to the origin ([`Bitmap::px_x`] and friends give them).
#[derive(Clone)]
pub struct Bitmap {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
    scale: Scale,
    /// Drawing origin in absolute logical pixels: edges are rounded at absolute positions.
    at: (i32, i32),
    /// Drawing origin and clip rectangle, both in absolute physical pixels (the origin is
    /// `at` scaled).
    origin: (i32, i32),
    clip: Rect,
    /// Colours are drawn as their dark counterparts (`color::darkened`), pictures
    /// (`put_px`) as they are.
    dark: bool,
    /// Colours darkened lately and their results, each in the place its value gives it: text
    /// draws the same colour many times, a frame two or three by turns.
    darkened: [std::cell::Cell<(u32, u32)>; DARKENED],
}

/// Places for colours darkened (a power of two): a window draws in some dozens.
const DARKENED: usize = 64;

impl Bitmap {
    /// A bitmap of `width` × `height` physical pixels at scale 1.
    pub fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Self::with_scale(width, height, fill, Scale::ONE)
    }

    /// A bitmap for `width` × `height` logical pixels, drawn at `scale`.
    pub fn with_scale(width: u32, height: u32, fill: Rgb, scale: impl Into<Scale>) -> Self {
        let s = scale.into();
        let (w, h) = s.size(width, height);
        let (w, h) = (w as i32, h as i32);
        Bitmap {
            width: w,
            height: h,
            pixels: vec![fill.0; (w * h) as usize],
            scale: s,
            at: (0, 0),
            origin: (0, 0),
            clip: Rect::new(0, 0, w, h),
            dark: false,
            darkened: [const { std::cell::Cell::new((u32::MAX, 0)) }; DARKENED],
        }
    }

    /// Makes the bitmap what [`Bitmap::with_scale`] makes, keeping its memory: a window
    /// draws each frame into the same bitmap (a new one costs more than painting it: the
    /// system hands out fresh pages each time).
    pub fn reset(&mut self, width: u32, height: u32, fill: Rgb, scale: impl Into<Scale>) {
        let s = scale.into();
        let (w, h) = s.size(width, height);
        let (w, h) = (w as i32, h as i32);
        self.pixels.clear();
        self.pixels.resize((w * h) as usize, fill.0);
        self.width = w;
        self.height = h;
        self.scale = s;
        self.at = (0, 0);
        self.origin = (0, 0);
        self.clip = Rect::new(0, 0, w, h);
        self.dark = false;
    }

    /// [`Bitmap::reset`] for a painter that draws every pixel itself: where the size stays, the
    /// pixels are those of the frame before.
    pub(crate) fn reset_unfilled(&mut self, width: u32, height: u32, scale: Scale) {
        let (w, h) = scale.size(width, height);
        if (w as i32, h as i32) != (self.width, self.height) {
            return self.reset(width, height, Rgb(0), scale);
        }
        self.scale = scale;
        (self.at, self.origin, self.dark) = ((0, 0), (0, 0), false);
        self.clip = Rect::new(0, 0, self.width, self.height);
    }

    /// Whether nothing drawn now shows: the clip rectangle is empty.
    pub(crate) fn clipped_away(&self) -> bool {
        self.clip.w <= 0 || self.clip.h <= 0
    }

    /// Runs `f` with only the pixels of `r` drawn, the origin staying where it is.
    pub(crate) fn within<T>(&mut self, r: Rect, f: impl FnOnce(&mut Bitmap) -> T) -> T {
        let saved = self.clip;
        self.clip = saved.intersect(&self.physical(r));
        let result = f(self);
        self.clip = saved;
        result
    }

    /// Whether colours are drawn dark.
    pub fn dark(&self) -> bool {
        self.dark
    }

    /// Draws the colours given from now on dark (`color::darkened`) or as they are.
    pub fn set_dark(&mut self, on: bool) {
        self.dark = on;
    }

    /// Runs `f` with the colours drawn as they are (dark or not as `on` says), e.g. for colours
    /// the user chose and that are to show as they are.
    pub fn with_dark<T>(&mut self, on: bool, f: impl FnOnce(&mut Bitmap) -> T) -> T {
        let was = std::mem::replace(&mut self.dark, on);
        let out = f(self);
        self.dark = was;
        out
    }

    /// The colour as it is drawn.
    pub fn tone(&self, c: Rgb) -> Rgb {
        if !self.dark {
            return c;
        }
        // the top bits of the product tell greys and tints of one colour apart
        let place = c.0.wrapping_mul(0x9E37_79B1) >> (u32::BITS - DARKENED.ilog2());
        let kept = &self.darkened[place as usize];
        let (from, to) = kept.get();
        if from == c.0 {
            return Rgb(to);
        }
        let d = crate::color::darkened(c);
        kept.set((c.0, d.0));
        d
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The physical column (relative to the origin) of the logical x coordinate `x`: where a
    /// left edge at `x` lies, and one pixel after a right edge at `x`.
    pub fn px_x(&self, x: i32) -> i32 {
        self.scale.px(self.at.0 + x) - self.origin.0
    }

    /// The physical row (relative to the origin) of the logical y coordinate `y`.
    pub fn px_y(&self, y: i32) -> i32 {
        self.scale.px(self.at.1 + y) - self.origin.1
    }

    /// A logical rectangle in physical pixels relative to the origin (its edges scaled).
    pub fn px_rect(&self, r: Rect) -> Rect {
        let (x, y) = (self.px_x(r.x), self.px_y(r.y));
        Rect::new(x, y, self.px_x(r.right()) - x, self.px_y(r.bottom()) - y)
    }

    /// A logical point given in fractions, in physical pixels relative to the origin (the
    /// centre of a disc, a point of a path): scaled exactly, not rounded.
    pub fn px_point(&self, x: f32, y: f32) -> (f32, f32) {
        let f = self.scale.factor();
        let exact = |at: i32, v: f32, origin: i32| (at as f32 + v) * f - origin as f32;
        match self.scale.whole_factor() {
            // as drawing at whole scales always did
            Some(s) => (x * s as f32, y * s as f32),
            None => (exact(self.at.0, x, self.origin.0), exact(self.at.1, y, self.origin.1)),
        }
    }

    pub fn width(&self) -> u32 {
        self.width as u32
    }

    pub fn height(&self) -> u32 {
        self.height as u32
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// A logical rectangle in absolute physical pixels.
    fn physical(&self, r: Rect) -> Rect {
        self.px_rect(r).offset(self.origin.0, self.origin.1)
    }

    /// Runs `f` with the origin moved to `r` (in current coordinates) and drawing clipped to it.
    pub fn with_clip<T>(&mut self, r: Rect, f: impl FnOnce(&mut Bitmap) -> T) -> T {
        let saved = (self.at, self.origin, self.clip);
        let abs = self.physical(r);
        self.clip = self.clip.intersect(&abs);
        self.at = (self.at.0 + r.x, self.at.1 + r.y);
        self.origin = (abs.x, abs.y);
        let result = f(self);
        (self.at, self.origin, self.clip) = saved;
        result
    }

    /// Index of a physical pixel relative to the origin, if it is inside the clip.
    fn index_px(&self, px: i32, py: i32) -> Option<usize> {
        let (ax, ay) = (px + self.origin.0, py + self.origin.1);
        let c = &self.clip;
        (ax >= c.x && ax < c.right() && ay >= c.y && ay < c.bottom())
            .then(|| (ay * self.width + ax) as usize)
    }

    /// The colour of a logical pixel (its top left physical pixel).
    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.get_px(self.px_x(x), self.px_y(y))
    }

    pub fn get_px(&self, px: i32, py: i32) -> Option<Rgb> {
        self.index_px(px, py).map(|i| Rgb(self.pixels[i]))
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        self.fill_rect(Rect::new(x, y, 1, 1), c);
    }

    pub fn set_px(&mut self, px: i32, py: i32, c: Rgb) {
        let c = self.tone(c);
        self.put_px(px, py, c);
    }

    /// Sets a physical pixel to `c` as it is, also when drawing dark: pictures and pixels
    /// copied from a bitmap.
    pub fn put_px(&mut self, px: i32, py: i32, c: Rgb) {
        if let Some(i) = self.index_px(px, py) {
            self.pixels[i] = c.0;
        }
    }

    /// Mixes `c` into a physical pixel by `t` (0–1). The pixel is read as drawn (dark when
    /// drawing dark), so only `c` is toned: mixing the pixel read back with a colour of the
    /// light look and toning the result would turn a dark background light.
    pub fn mix_px(&mut self, px: i32, py: i32, c: Rgb, t: f32) {
        let c = self.tone(c);
        if let Some(bg) = self.get_px(px, py) {
            self.put_px(px, py, crate::theme::mix(bg, c, t));
        }
    }

    /// Sets a physical pixel to `behind`, a colour read back from the bitmap, mixed with `c`
    /// by `t`; only `c` is toned (see `mix_px`).
    pub fn put_over(&mut self, px: i32, py: i32, behind: Rgb, c: Rgb, t: f32) {
        let c = self.tone(c);
        self.put_px(px, py, crate::theme::mix(behind, c, t));
    }

    /// Mixes `c` into a logical pixel with coverage `a` (0–255).
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: u8) {
        let r = self.px_rect(Rect::new(x, y, 1, 1));
        for py in r.y..r.bottom() {
            for px in r.x..r.right() {
                self.blend_px(px, py, c, a);
            }
        }
    }

    /// Mixes `c` into a physical pixel with coverage `a` (0–255).
    pub fn blend_px(&mut self, px: i32, py: i32, c: Rgb, a: u8) {
        if a == 0 {
            return;
        }
        let c = self.tone(c);
        if let Some(i) = self.index_px(px, py) {
            let bg = Rgb(self.pixels[i]);
            let mix = |f: u8, b: u8| -> u8 {
                ((f as u32 * a as u32 + b as u32 * (255 - a as u32) + 127) / 255) as u8
            };
            self.pixels[i] = Rgb::new(mix(c.r(), bg.r()), mix(c.g(), bg.g()), mix(c.b(), bg.b())).0;
        }
    }

    /// Mixes `c` into a physical pixel with a coverage for each of red, green and blue
    /// (subpixel smoothing), in `gamma`.
    pub fn blend_px_rgb(&mut self, px: i32, py: i32, c: Rgb, a: [u8; 3], gamma: &Gamma) {
        if a == [0; 3] {
            return;
        }
        let c = self.tone(c);
        if let Some(i) = self.index_px(px, py) {
            let bg = Rgb(self.pixels[i]);
            self.pixels[i] = Rgb::new(
                gamma.mix(c.r(), bg.r(), a[0]),
                gamma.mix(c.g(), bg.g(), a[1]),
                gamma.mix(c.b(), bg.b(), a[2]),
            )
            .0;
        }
    }

    pub fn fill_rect(&mut self, r: Rect, c: Rgb) {
        let abs = self.physical(r).intersect(&self.clip);
        if abs.is_empty() {
            return;
        }
        let c = self.tone(c);
        for y in abs.y..abs.bottom() {
            let row = (y * self.width) as usize;
            self.pixels[row + abs.x as usize..row + abs.right() as usize].fill(c.0);
        }
    }

    /// Fills a rectangle given in physical pixels relative to the origin.
    pub fn fill_rect_px(&mut self, r: Rect, c: Rgb) {
        let abs = r.offset(self.origin.0, self.origin.1).intersect(&self.clip);
        if abs.is_empty() {
            return;
        }
        let c = self.tone(c);
        for y in abs.y..abs.bottom() {
            let row = (y * self.width) as usize;
            self.pixels[row + abs.x as usize..row + abs.right() as usize].fill(c.0);
        }
    }

    /// Inverts every physical pixel of a rectangle (carets and focus rectangles of lists, as
    /// `DSTINVERT` does).
    pub fn invert_rect(&mut self, r: Rect) {
        let abs = self.physical(r).intersect(&self.clip);
        if abs.is_empty() {
            return;
        }
        for y in abs.y..abs.bottom() {
            let row = (y * self.width) as usize;
            for p in &mut self.pixels[row + abs.x as usize..row + abs.right() as usize] {
                *p ^= 0xFF_FFFF;
            }
        }
    }

    pub fn hline(&mut self, x1: i32, x2: i32, y: i32, c: Rgb) {
        self.fill_rect(Rect::new(x1, y, x2 - x1, 1), c);
    }

    pub fn vline(&mut self, x: i32, y1: i32, y2: i32, c: Rgb) {
        self.fill_rect(Rect::new(x, y1, 1, y2 - y1), c);
    }

    /// A one-pixel frame inside `r`.
    pub fn frame(&mut self, r: Rect, c: Rgb) {
        self.frame2(r, c, c);
    }

    /// A one-pixel frame: `tl` on top and left, `br` on bottom and right (3D edges).
    pub fn frame2(&mut self, r: Rect, tl: Rgb, br: Rgb) {
        if r.is_empty() {
            return;
        }
        self.hline(r.x, r.right() - 1, r.y, tl);
        self.vline(r.x, r.y, r.bottom() - 1, tl);
        self.hline(r.x, r.right(), r.bottom() - 1, br);
        self.vline(r.right() - 1, r.y, r.bottom(), br);
    }

    /// Fills an anti-aliased path given in current (logical) coordinates, at full resolution.
    pub fn fill_path(&mut self, path: &tiny_skia::Path, c: Rgb) {
        let s = self.scale.factor();
        // the logical origin's place among the physical pixels: 0 at whole scales
        let (tx, ty) = self.px_point(0.0, 0.0);
        let t = tiny_skia::Transform::from_row(s, 0.0, 0.0, s, tx, ty);
        let Some(path) = path.clone().transform(t) else {
            return;
        };
        let b = path.bounds();
        let (x0, y0) = (b.left().floor() as i32, b.top().floor() as i32);
        let (x1, y1) = (b.right().ceil() as i32, b.bottom().ceil() as i32);
        let (w, h) = ((x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32);
        let Some(mut mask) = tiny_skia::Mask::new(w, h) else { return };
        let t = tiny_skia::Transform::from_translate(-x0 as f32, -y0 as f32);
        mask.fill_path(&path, tiny_skia::FillRule::Winding, true, t);
        for (i, &a) in mask.data().iter().enumerate() {
            let (x, y) = (i as i32 % w as i32, i as i32 / w as i32);
            self.blend_px(x0 + x, y0 + y, c, a);
        }
    }

    /// A dotted line pattern as Windows draws focus rectangles.
    pub fn focus_rect(&mut self, r: Rect, c: Rgb) {
        for x in r.x..r.right() {
            if (x - r.x) % 2 == 0 {
                self.set(x, r.y, c);
                self.set(x, r.bottom() - 1, c);
            }
        }
        for y in r.y..r.bottom() {
            if (y - r.y) % 2 == 0 {
                self.set(r.x, y, c);
                self.set(r.right() - 1, y, c);
            }
        }
    }

    /// Reads an 8-bit RGB or RGBA PNG.
    pub fn load_png(path: impl AsRef<Path>) -> std::io::Result<Bitmap> {
        let file = std::io::BufReader::new(std::fs::File::open(path)?);
        let mut reader = png::Decoder::new(file).read_info().map_err(std::io::Error::other)?;
        let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader.next_frame(&mut buf).map_err(std::io::Error::other)?;
        let step = match info.color_type {
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            t => return Err(std::io::Error::other(format!("unsupported PNG colour type {t:?}"))),
        };
        if info.bit_depth != png::BitDepth::Eight {
            return Err(std::io::Error::other("unsupported PNG bit depth"));
        }
        let mut bmp = Bitmap::new(info.width, info.height, Rgb(0));
        for (i, px) in buf[..info.buffer_size()].chunks(step).enumerate() {
            bmp.pixels[i] = Rgb::new(px[0], px[1], px[2]).0;
        }
        Ok(bmp)
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut enc = png::Encoder::new(file, self.width as u32, self.height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(std::io::Error::other)?;
        let data: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|&p| {
                let c = Rgb(p);
                [c.r(), c.g(), c.b()]
            })
            .collect();
        writer.write_image_data(&data).map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod dark_tests {
    use super::*;
    use crate::color::darkened;

    #[test]
    fn a_dark_bitmap_tones_colours_but_not_pictures() {
        let white = Rgb::new(255, 255, 255);
        let red = Rgb::new(200, 30, 30);
        let mut bmp = Bitmap::new(4, 1, white);
        bmp.set_px(0, 0, red);
        assert_eq!(bmp.get_px(0, 0), Some(red));
        bmp.set_dark(true);
        bmp.set_px(1, 0, red);
        bmp.set_px(2, 0, red);
        bmp.put_px(3, 0, red);
        assert_eq!(bmp.get_px(1, 0), Some(darkened(red)));
        assert_eq!(bmp.get_px(2, 0), Some(darkened(red)));
        assert_eq!(bmp.get_px(3, 0), Some(red));
        // colours the user chose are drawn as they are
        bmp.with_dark(false, |b| b.fill_rect(Rect::new(0, 0, 1, 1), white));
        assert_eq!(bmp.get_px(0, 0), Some(white));
        assert!(bmp.dark());
    }

    /// Many colours by turns, more than are kept: each comes out as `darkened` says.
    #[test]
    fn colours_by_turns_are_each_toned_right() {
        let mut bmp = Bitmap::new(1, 1, Rgb::hex(0));
        bmp.set_dark(true);
        for _ in 0..2 {
            for i in 0..300u32 {
                let c = Rgb::hex((i * 0x01_0F07) & 0xFF_FFFF);
                assert_eq!(bmp.tone(c), darkened(c), "{c:?}");
            }
        }
    }
}
