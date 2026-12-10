//! A 32-bit pixel buffer with clipping and a drawing origin.

use crate::color::Rgb;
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
/// Drawing coordinates are logical (96 dpi). With a scale above 1 every logical pixel covers
/// `scale` × `scale` physical pixels, as Windows' GDI scaling draws a DPI-unaware program;
/// anti-aliased shapes and text use the `_px` functions, which take physical pixels relative to
/// the origin.
#[derive(Clone)]
pub struct Bitmap {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
    scale: i32,
    /// Drawing origin and clip rectangle, both in absolute physical pixels.
    origin: (i32, i32),
    clip: Rect,
}

impl Bitmap {
    /// A bitmap of `width` × `height` physical pixels at scale 1.
    pub fn new(width: u32, height: u32, fill: Rgb) -> Self {
        Self::with_scale(width, height, fill, 1)
    }

    /// A bitmap for `width` × `height` logical pixels, drawn at `scale`.
    pub fn with_scale(width: u32, height: u32, fill: Rgb, scale: i32) -> Self {
        let s = scale.max(1);
        let (w, h) = (width as i32 * s, height as i32 * s);
        Bitmap {
            width: w,
            height: h,
            pixels: vec![fill.0; (w * h) as usize],
            scale: s,
            origin: (0, 0),
            clip: Rect::new(0, 0, w, h),
        }
    }

    pub fn scale(&self) -> i32 {
        self.scale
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
        let s = self.scale;
        Rect::new(r.x * s + self.origin.0, r.y * s + self.origin.1, r.w * s, r.h * s)
    }

    /// Runs `f` with the origin moved to `r` (in current coordinates) and drawing clipped to it.
    pub fn with_clip<T>(&mut self, r: Rect, f: impl FnOnce(&mut Bitmap) -> T) -> T {
        let saved = (self.origin, self.clip);
        let abs = self.physical(r);
        self.clip = self.clip.intersect(&abs);
        self.origin = (abs.x, abs.y);
        let result = f(self);
        (self.origin, self.clip) = saved;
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
        self.get_px(x * self.scale, y * self.scale)
    }

    pub fn get_px(&self, px: i32, py: i32) -> Option<Rgb> {
        self.index_px(px, py).map(|i| Rgb(self.pixels[i]))
    }

    pub fn set(&mut self, x: i32, y: i32, c: Rgb) {
        self.fill_rect(Rect::new(x, y, 1, 1), c);
    }

    pub fn set_px(&mut self, px: i32, py: i32, c: Rgb) {
        if let Some(i) = self.index_px(px, py) {
            self.pixels[i] = c.0;
        }
    }

    /// Mixes `c` into a logical pixel with coverage `a` (0–255).
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: u8) {
        let s = self.scale;
        for j in 0..s {
            for i in 0..s {
                self.blend_px(x * s + i, y * s + j, c, a);
            }
        }
    }

    /// Mixes `c` into a physical pixel with coverage `a` (0–255).
    pub fn blend_px(&mut self, px: i32, py: i32, c: Rgb, a: u8) {
        if a == 0 {
            return;
        }
        if let Some(i) = self.index_px(px, py) {
            let bg = Rgb(self.pixels[i]);
            let mix = |f: u8, b: u8| -> u8 {
                ((f as u32 * a as u32 + b as u32 * (255 - a as u32) + 127) / 255) as u8
            };
            self.pixels[i] = Rgb::new(mix(c.r(), bg.r()), mix(c.g(), bg.g()), mix(c.b(), bg.b())).0;
        }
    }

    pub fn fill_rect(&mut self, r: Rect, c: Rgb) {
        let abs = self.physical(r).intersect(&self.clip);
        if abs.is_empty() {
            return;
        }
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
        let s = self.scale as f32;
        let Some(path) = path.clone().transform(tiny_skia::Transform::from_scale(s, s)) else {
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
