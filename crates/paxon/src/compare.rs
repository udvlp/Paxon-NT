//! Comparison of a rendered form with its reference image (taken with `Tools/FormShot` of the
//! Delphi version).

use widgets::{Bitmap, Rgb};

pub struct Diff {
    /// Pixels that differ at all.
    pub differing: usize,
    /// Pixels that differ by more than 48 in a channel: visible differences, not text fringes.
    pub strong: usize,
    pub total: usize,
    /// Bounding box of the strong differences.
    pub bounds: Option<(i32, i32, i32, i32)>,
    /// The reference, faded, with differing pixels red (strong) and orange (weak).
    pub image: Bitmap,
}

impl Diff {
    pub fn equal_percent(&self) -> f64 {
        100.0 * (self.total - self.differing) as f64 / self.total.max(1) as f64
    }

    pub fn strong_percent(&self) -> f64 {
        100.0 * self.strong as f64 / self.total.max(1) as f64
    }
}

pub fn compare(reference: &Bitmap, rendered: &Bitmap) -> Diff {
    let (w, h) =
        (reference.width().max(rendered.width()), reference.height().max(rendered.height()));
    let mut image = Bitmap::new(w, h, Rgb(0xFF00FF));
    let (mut differing, mut strong) = (0, 0);
    let mut bounds: Option<(i32, i32, i32, i32)> = None;
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let (a, b) = (reference.get_px(x, y), rendered.get_px(x, y));
            let delta = match (a, b) {
                (Some(a), Some(b)) => {
                    [a.r().abs_diff(b.r()), a.g().abs_diff(b.g()), a.b().abs_diff(b.b())]
                        .into_iter()
                        .max()
                        .unwrap()
                }
                _ => 255,
            };
            let base = a.unwrap_or(Rgb(0));
            let grey = ((base.r() as u32 + base.g() as u32 + base.b() as u32) / 3) as u8;
            let faded = 160 + (grey / 3);
            let c = if delta > 48 {
                strong += 1;
                bounds = Some(match bounds {
                    None => (x, y, x, y),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                });
                Rgb::hex(0xFF0000)
            } else if delta > 0 {
                Rgb::hex(0xFFA000)
            } else {
                Rgb::new(faded, faded, faded)
            };
            if delta > 0 {
                differing += 1;
            }
            image.set(x, y, c);
        }
    }
    Diff { differing, strong, total: (w * h) as usize, bounds, image }
}
