//! A status mark on a bar's item instead of an image (`MenuItem::mark`): a symbol with a
//! coloured dot for its state, the item's caption right of it and, for an item that opens a
//! list, a triangle pointing down. The main window's menu bar shows the core switcher and the
//! radio ports so, and a new version.

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;

/// A symbol's size (logical pixels, square).
pub const ICON: i32 = 16;
/// The room left and right of a mark, between symbol, caption and triangle, and the
/// triangle's width.
const PAD: i32 = 4;
const GAP: i32 = 5;
const TRIANGLE_W: i32 = 8;
/// The room right of a caption that ends the mark: more than [`PAD`], as symbols have air of
/// their own and a text at a display scale may be wider than its logical width.
const CAPTION_PAD: i32 = 8;

/// A mark's picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Symbol {
    /// A computer: something on this computer.
    #[default]
    Computer,
    /// A globe: something on another computer.
    Globe,
    /// A mast with waves: the radio ports.
    Antenna,
    /// Rings around a point: a beacon.
    Beacon,
    /// Two arrows in a circle: a new version.
    Update,
}

/// The state a mark shows by a coloured dot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// No dot.
    #[default]
    None,
    /// Green: all well.
    Good,
    /// Amber: on the way (connecting).
    Busy,
    /// Red: something is wrong.
    Bad,
}

/// The mark of an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusMark {
    pub symbol: Symbol,
    pub tone: Tone,
    /// A triangle pointing down after the caption: the item opens a list.
    pub drop_down: bool,
}

impl StatusMark {
    /// The width of an item with this mark and a caption `caption_w` wide (0: none).
    pub fn width(&self, caption_w: i32) -> i32 {
        let caption = if caption_w > 0 { GAP + caption_w } else { 0 };
        let triangle = if self.drop_down { GAP + TRIANGLE_W } else { 0 };
        let end = if caption_w > 0 && !self.drop_down { CAPTION_PAD } else { PAD };
        PAD + ICON + caption + triangle + end
    }

    /// Where the caption starts in an item at `x`.
    pub fn caption_x(x: i32) -> i32 {
        x + PAD + ICON + GAP
    }

    /// Draws the mark into the item's rectangle `r`: the symbol, its dot ringed by `bg`, and
    /// the triangle after a caption `caption_w` wide (drawn by the bar).
    pub fn paint(&self, bmp: &mut Bitmap, r: Rect, caption_w: i32, fg: Rgb, bg: Rgb) {
        let (x, y) = (r.x + PAD, r.y + (r.h - ICON) / 2);
        draw_symbol(bmp, x as f32, y as f32, self.symbol, fg);
        draw_tone(bmp, x as f32, y as f32, self.tone, bg);
        if self.drop_down {
            let mut tx = x + ICON + GAP;
            if caption_w > 0 {
                tx += caption_w + GAP;
            }
            draw_triangle(bmp, tx as f32, (r.y + r.h / 2) as f32, fg);
        }
    }
}

/// The dots of the states, the same in both looks.
const GOOD: Rgb = Rgb::hex(0x2EA043);
const BUSY: Rgb = Rgb::hex(0xD99B00);
const BAD: Rgb = Rgb::hex(0xD13438);

/// Strokes `path` (logical coordinates) `width` wide in `c`.
fn stroke(bmp: &mut Bitmap, path: Option<tiny_skia::Path>, width: f32, c: Rgb) {
    let stroke = tiny_skia::Stroke {
        width,
        line_cap: tiny_skia::LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Default::default()
    };
    // the outline at the bitmap's scale, so that curves stay smooth when it is enlarged
    let res = bmp.scale().factor();
    if let Some(outline) = path.and_then(|p| p.stroke(&stroke, res)) {
        bmp.fill_path(&outline, c);
    }
}

/// A circle as a path.
fn circle(cx: f32, cy: f32, r: f32) -> Option<tiny_skia::Path> {
    tiny_skia::PathBuilder::from_circle(cx, cy, r)
}

/// Draws a symbol into the 16 × 16 square at (`x`, `y`).
fn draw_symbol(bmp: &mut Bitmap, x: f32, y: f32, symbol: Symbol, c: Rgb) {
    let mut pb = tiny_skia::PathBuilder::new();
    match symbol {
        Symbol::Computer => {
            // the screen, its stand and foot; lines on pixel centres
            if let Some(screen) = tiny_skia::Rect::from_xywh(x + 1.5, y + 2.5, 12.0, 9.0) {
                pb.push_rect(screen);
            }
            pb.move_to(x + 7.5, y + 11.5);
            pb.line_to(x + 7.5, y + 13.5);
            pb.move_to(x + 4.5, y + 13.5);
            pb.line_to(x + 10.5, y + 13.5);
        }
        Symbol::Globe => {
            // the outline, a meridian and the equator
            let (cx, cy, r) = (x + 7.5, y + 7.5, 6.0);
            if let Some(o) = circle(cx, cy, r) {
                pb.push_path(&o);
            }
            if let Some(m) = tiny_skia::Rect::from_xywh(cx - 3.0, cy - r, 6.0, 2.0 * r)
                .and_then(tiny_skia::PathBuilder::from_oval)
            {
                pb.push_path(&m);
            }
            pb.move_to(cx - r, cy);
            pb.line_to(cx + r, cy);
        }
        Symbol::Antenna => {
            // the mast below its tip, waves to both sides
            let (cx, cy) = (x + 7.5, y + 5.5);
            pb.move_to(cx, cy + 2.5);
            pb.line_to(cx, y + 14.5);
            for (r, k) in [(3.0f32, 0.75f32), (5.5, 0.75)] {
                let (dx, dy) = (r * k, r * (1.0 - k * k).sqrt());
                let ctl = r / k;
                pb.move_to(cx + dx, cy - dy);
                pb.quad_to(cx + ctl, cy, cx + dx, cy + dy);
                pb.move_to(cx - dx, cy - dy);
                pb.quad_to(cx - ctl, cy, cx - dx, cy + dy);
            }
            if let Some(tip) = circle(cx, cy, 1.4) {
                bmp.fill_path(&tip, c);
            }
        }
        Symbol::Beacon => {
            let (cx, cy) = (x + 7.5, y + 7.5);
            for ring in [circle(cx, cy, 3.5), circle(cx, cy, 6.5)].into_iter().flatten() {
                pb.push_path(&ring);
            }
            if let Some(point) = circle(cx, cy, 1.5) {
                bmp.fill_path(&point, c);
            }
        }
        Symbol::Update => {
            // two arcs of a circle, each from its tail clockwise to its arrowhead
            let (cx, cy, r) = (x + 7.5, y + 7.5, 5.5f32);
            let at = |deg: f32, r: f32| {
                let (sin, cos) = deg.to_radians().sin_cos();
                (cx + r * cos, cy + r * sin)
            };
            for start in [190.0f32, 10.0] {
                let (sx, sy) = at(start, r);
                pb.move_to(sx, sy);
                // (a curve for each third)
                const STEP: f32 = 40.0;
                for k in 0..3 {
                    let a = start + STEP * k as f32;
                    let ctl = at(a + STEP / 2.0, r / (STEP / 2.0).to_radians().cos());
                    let end = at(a + STEP, r);
                    pb.quad_to(ctl.0, ctl.1, end.0, end.1);
                }
                let mut head = tiny_skia::PathBuilder::new();
                let end = start + 3.0 * STEP;
                let (inner, outer, tip) = (at(end, r - 3.0), at(end, r + 3.0), at(end + 38.0, r));
                head.move_to(inner.0, inner.1);
                head.line_to(outer.0, outer.1);
                head.line_to(tip.0, tip.1);
                head.close();
                if let Some(p) = head.finish() {
                    bmp.fill_path(&p, c);
                }
            }
        }
    }
    let width = if symbol == Symbol::Update { 1.5 } else { 1.0 };
    stroke(bmp, pb.finish(), width, c);
}

/// The triangle of a drop-down ([`TRIANGLE_W`] wide, pointing down), its left edge at `x`,
/// centred on `cy`.
fn draw_triangle(bmp: &mut Bitmap, x: f32, cy: f32, c: Rgb) {
    let w = TRIANGLE_W as f32;
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x, cy - w / 4.0);
    pb.line_to(x + w, cy - w / 4.0);
    pb.line_to(x + w / 2.0, cy + w / 4.0);
    pb.close();
    if let Some(p) = pb.finish() {
        bmp.fill_path(&p, c);
    }
}

/// The dot of a state at the lower right of the symbol at (`x`, `y`), with a ring of `bg`
/// around it.
fn draw_tone(bmp: &mut Bitmap, x: f32, y: f32, tone: Tone, bg: Rgb) {
    let dot = match tone {
        Tone::None => return,
        Tone::Good => GOOD,
        Tone::Busy => BUSY,
        Tone::Bad => BAD,
    };
    let (cx, cy) = (x + 14.0, y + 13.0);
    if let Some(ring) = circle(cx, cy, 4.0) {
        bmp.fill_path(&ring, bg);
    }
    if let Some(p) = circle(cx, cy, 3.0) {
        bmp.with_dark(false, |b| b.fill_path(&p, dot));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mark is as wide as its parts, drawn where they are: the symbol, the caption's room
    /// left free, the triangle after it.
    #[test]
    fn a_mark_takes_its_symbol_caption_and_triangle() {
        let m = StatusMark { symbol: Symbol::Globe, tone: Tone::Good, drop_down: true };
        assert_eq!(m.width(40), PAD + ICON + GAP + 40 + GAP + TRIANGLE_W + PAD);
        assert_eq!(m.width(0), PAD + ICON + GAP + TRIANGLE_W + PAD);
        let alone = StatusMark { drop_down: false, ..m };
        assert_eq!(alone.width(0), PAD + ICON + PAD);
        assert_eq!(alone.width(40), PAD + ICON + GAP + 40 + CAPTION_PAD);
        let bg = Rgb::hex(0xFFFFFF);
        let r = Rect::new(0, 0, m.width(40), 22);
        let mut bmp = Bitmap::new(r.w as u32, r.h as u32, bg);
        m.paint(&mut bmp, r, 40, Rgb::hex(0), bg);
        let inked =
            |x0: i32, x1: i32| (x0..x1).any(|x| (0..r.h).any(|y| bmp.get(x, y) != Some(bg)));
        assert!(inked(PAD, PAD + ICON), "the symbol");
        let caption = StatusMark::caption_x(0);
        assert!(!inked(caption + 2, caption + 40), "the caption's room");
        assert!(inked(caption + 40 + GAP, caption + 40 + GAP + TRIANGLE_W), "the triangle");
    }
}
