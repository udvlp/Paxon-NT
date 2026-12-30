//! The scroll bar of Windows 11 with Common Controls 6, vertical and horizontal: geometry,
//! painting, hit test and the mouse behaviour (arrows, paging, thumb drag). The program applies
//! the resulting `Scroll` to its own position.
//!
//! Windows 11 shows an enabled bar without the mouse over it as a thin line (the arrow areas
//! empty); with the mouse over it, the arrows appear and the thumb gets wider. A bar that cannot
//! scroll (but is always shown) is disabled: grey arrows, no thumb. Measured on the reference
//! images: the main window's console (thin thumb), the memos of the serial hostmode device
//! settings (disabled bars, both directions). The look with the mouse over the bar is not in the
//! references; its sizes and colours are estimates.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::theme;
use portable::time::{Duration, Instant};

/// Width of a vertical bar and height of a horizontal one at 96 dpi: that of the console's
/// gutter with its line, narrower than the 16 px of Windows 11.
pub const SIZE: i32 = 13;
/// Where the thin thumb begins across the bar.
const THIN: i32 = (SIZE - 2) / 2;
/// Length of an arrow button: the thumb never enters it (measured).
pub const ARROW: i32 = 17;
/// Shortest thumb.
pub const MIN_THUMB: i32 = 8;

const THUMB: Rgb = Rgb::hex(0x858585);
const THUMB_END: Rgb = Rgb::hex(0x929292);
const THUMB_PRESSED: Rgb = Rgb::hex(0x606060);
const ARROW_DISABLED: Rgb = Rgb::hex(0xA4A4A4);
const ARROW_HOT: Rgb = Rgb::hex(0x858585);
const ARROW_PRESSED: Rgb = Rgb::hex(0x606060);
/// Width of the thumb with the mouse over the bar.
const WIDE_THUMB: i32 = 6;

/// A part of a scroll bar. `LineUp`/`PageUp` are left of the thumb on a horizontal bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    LineUp,
    PageUp,
    Thumb,
    PageDown,
    LineDown,
}

/// What a scroll bar asks the program to do (`SB_LINEUP`, …, `SB_THUMBTRACK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    /// Move to this position (the thumb is dragged).
    Track(i32),
}

impl Scroll {
    /// The new position for `range`: lines move by 1, pages by `page_step`.
    pub fn apply(self, range: &Range, page_step: i32) -> i32 {
        let pos = match self {
            Scroll::LineUp => range.pos - 1,
            Scroll::LineDown => range.pos + 1,
            Scroll::PageUp => range.pos - page_step.max(1),
            Scroll::PageDown => range.pos + page_step.max(1),
            Scroll::Track(p) => p,
        };
        range.clamp(pos)
    }
}

/// `SCROLLINFO`: positions `min..=max`, `page` of them visible, the first visible at `pos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    pub min: i32,
    pub max: i32,
    pub page: i32,
    pub pos: i32,
}

impl Range {
    pub fn new(min: i32, max: i32, page: i32, pos: i32) -> Self {
        Range { min, max, page, pos }
    }

    /// `count` lines or items, `page` of them visible, the first visible is `pos`.
    pub fn lines(count: usize, page: usize, pos: usize) -> Self {
        Range { min: 0, max: count as i32 - 1, page: page as i32, pos: pos as i32 }
    }

    /// The largest position (the last page visible).
    pub fn max_pos(&self) -> i32 {
        (self.max - (self.page - 1).max(0)).max(self.min)
    }

    pub fn clamp(&self, pos: i32) -> i32 {
        pos.clamp(self.min, self.max_pos())
    }

    /// Whether there is anything to scroll; otherwise a visible bar is disabled.
    pub fn scrollable(&self) -> bool {
        self.max_pos() > self.min
    }
}

/// `MulDiv`: `a * b / c` rounded half away from zero.
fn mul_div(a: i32, b: i32, c: i32) -> i32 {
    if c == 0 {
        return 0;
    }
    let (n, d) = (a as i64 * b as i64, c as i64);
    let q = (2 * n.abs() + d.abs()) / (2 * d.abs());
    (if (n < 0) != (d < 0) { -q } else { q }) as i32
}

/// The parts of a bar in the coordinates of its rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub up: Rect,
    pub down: Rect,
    /// Between the arrows.
    pub track: Rect,
    /// `None` if the bar cannot scroll or the track is too short.
    pub thumb: Option<Rect>,
}

/// Lengths along the bar: (arrow, track, thumb start from the bar start, thumb length).
fn metrics(len: i32, range: &Range) -> (i32, i32, Option<(i32, i32)>) {
    let arrow = ARROW.min(len / 2);
    let track = (len - 2 * arrow).max(0);
    if !range.scrollable() {
        return (arrow, track, None);
    }
    let span = range.max - range.min + 1;
    let thumb = if range.page > 0 { mul_div(range.page, track, span) } else { SIZE };
    let thumb = thumb.max(MIN_THUMB);
    if thumb > track {
        return (arrow, track, None);
    }
    let start = arrow
        + mul_div(range.clamp(range.pos) - range.min, track - thumb, range.max_pos() - range.min);
    (arrow, track, Some((start, thumb)))
}

/// Geometry of a bar in `r` (`SIZE` across).
pub fn layout(r: Rect, vertical: bool, range: &Range) -> Layout {
    let len = if vertical { r.h } else { r.w };
    let (arrow, track, thumb) = metrics(len, range);
    let span = |from: i32, n: i32| {
        if vertical {
            Rect::new(r.x, r.y + from, r.w, n)
        } else {
            Rect::new(r.x + from, r.y, n, r.h)
        }
    };
    Layout {
        up: span(0, arrow),
        down: span(arrow + track, len - arrow - track),
        track: span(arrow, track),
        thumb: thumb.map(|(s, n)| span(s, n)),
    }
}

/// The part of the bar in `r` at (`x`, `y`), if any.
pub fn hit(r: Rect, vertical: bool, range: &Range, x: i32, y: i32) -> Option<Part> {
    if x < r.x || x >= r.right() || y < r.y || y >= r.bottom() {
        return None;
    }
    let l = layout(r, vertical, range);
    let along = |r: Rect| if vertical { (r.y, r.bottom()) } else { (r.x, r.right()) };
    let m = if vertical { y } else { x };
    if m < along(l.up).1 {
        return Some(Part::LineUp);
    }
    if m >= along(l.down).0 {
        return Some(Part::LineDown);
    }
    match l.thumb {
        Some(t) if m < along(t).0 => Some(Part::PageUp),
        Some(t) if m >= along(t).1 => Some(Part::PageDown),
        Some(_) => Some(Part::Thumb),
        // nothing to scroll: the track does nothing
        None => None,
    }
}

/// Mouse state of one scroll bar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScrollBar {
    /// The mouse is over the bar.
    pub hot: bool,
    /// The part under the mouse.
    pub hot_part: Option<Part>,
    /// The part the left button went down on; the bar has the mouse captured until it goes up.
    pub pressed: Option<Part>,
    /// Thumb drag: distance of the mouse from the thumb's start along the bar.
    grab: i32,
    /// When the left button went down on an arrow or the track: repeats start after
    /// `REPEAT_DELAY`.
    pressed_at: Option<Instant>,
}

/// Delay before a held arrow or track repeats (user32: `GetDoubleClickTime() * 4 / 5`).
pub const REPEAT_DELAY: Duration = Duration::from_millis(400);

/// What a mouse action on a bar did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outcome {
    pub repaint: bool,
    pub scroll: Option<Scroll>,
}

impl ScrollBar {
    /// Whether the bar has the mouse captured (the left button went down on it).
    pub fn captured(&self) -> bool {
        self.pressed.is_some()
    }

    /// Mouse moved to (`x`, `y`), on the bar or (while captured) anywhere.
    pub fn mouse_move(
        &mut self,
        r: Rect,
        vertical: bool,
        range: &Range,
        x: i32,
        y: i32,
    ) -> Outcome {
        let inside = x >= r.x && x < r.right() && y >= r.y && y < r.bottom();
        let part = hit(r, vertical, range, x, y);
        let mut out =
            Outcome { repaint: inside != self.hot || part != self.hot_part, scroll: None };
        self.hot = inside;
        self.hot_part = part;
        if self.pressed == Some(Part::Thumb) {
            let (arrow, track, thumb) = metrics(if vertical { r.h } else { r.w }, range);
            // a thumb that fills the track has no room to move: dragging it changes nothing
            if let Some((_, len)) = thumb
                && track > len
            {
                let m = if vertical { y - r.y } else { x - r.x };
                let pos = range.min
                    + mul_div(m - arrow - self.grab, range.max_pos() - range.min, track - len);
                let pos = range.clamp(pos);
                if pos != range.pos {
                    out.scroll = Some(Scroll::Track(pos));
                    out.repaint = true;
                }
            }
        }
        out
    }

    /// Left button down at (`x`, `y`); returns the first step (arrows and track) or nothing.
    pub fn mouse_down(
        &mut self,
        r: Rect,
        vertical: bool,
        range: &Range,
        x: i32,
        y: i32,
    ) -> Outcome {
        let Some(part) = hit(r, vertical, range, x, y) else { return Outcome::default() };
        self.pressed = Some(part);
        self.pressed_at = Some(Instant::now());
        self.hot = true;
        self.hot_part = Some(part);
        let scroll = match part {
            Part::LineUp => Scroll::LineUp,
            Part::LineDown => Scroll::LineDown,
            Part::PageUp => Scroll::PageUp,
            Part::PageDown => Scroll::PageDown,
            Part::Thumb => {
                let thumb = layout(r, vertical, range).thumb.unwrap_or_default();
                self.grab = if vertical { y - thumb.y } else { x - thumb.x };
                return Outcome { repaint: true, scroll: None };
            }
        };
        let scroll = (range.scrollable()).then_some(scroll);
        Outcome { repaint: true, scroll }
    }

    /// Auto-repeat while the button is held (call from a timer, about every 50 ms, with its
    /// time `now`): `REPEAT_DELAY` after the press arrows step again; the track pages until the
    /// thumb reaches the mouse.
    pub fn repeat(
        &self,
        now: Instant,
        r: Rect,
        vertical: bool,
        range: &Range,
        x: i32,
        y: i32,
    ) -> Option<Scroll> {
        let part = self.pressed?;
        if self.pressed_at.is_some_and(|t| now.saturating_duration_since(t) < REPEAT_DELAY) {
            return None;
        }
        if part == Part::Thumb || hit(r, vertical, range, x, y) != Some(part) {
            return None;
        }
        match part {
            Part::LineUp => Some(Scroll::LineUp),
            Part::LineDown => Some(Scroll::LineDown),
            Part::PageUp => Some(Scroll::PageUp),
            Part::PageDown => Some(Scroll::PageDown),
            Part::Thumb => None,
        }
    }

    /// Left button up: ends paging or dragging. Returns whether to repaint.
    pub fn mouse_up(&mut self) -> bool {
        self.pressed.take().is_some()
    }

    /// The mouse left the bar's control.
    pub fn mouse_leave(&mut self) -> bool {
        let changed = self.hot || self.hot_part.is_some();
        if self.pressed.is_none() {
            self.hot = false;
            self.hot_part = None;
        }
        changed && self.pressed.is_none()
    }
}

/// A capsule (round ends) in physical pixels relative to the origin, anti-aliased.
fn capsule_px(bmp: &mut Bitmap, r: Rect, c: Rgb) {
    let rad = r.w.min(r.h) as f32 / 2.0;
    // only the round ends are sampled: the straight part between them is covered wholly
    let cap = rad.ceil() as i32;
    let (long, across) = (r.w.max(r.h), r.w.min(r.h));
    if across <= 0 || long <= 2 * cap {
        return capsule_part(bmp, r, rad, r, c);
    }
    let (first, straight, last) = if r.h >= r.w {
        (
            Rect::new(r.x, r.y, r.w, cap),
            Rect::new(r.x, r.y + cap, r.w, r.h - 2 * cap),
            Rect::new(r.x, r.bottom() - cap, r.w, cap),
        )
    } else {
        (
            Rect::new(r.x, r.y, cap, r.h),
            Rect::new(r.x + cap, r.y, r.w - 2 * cap, r.h),
            Rect::new(r.right() - cap, r.y, cap, r.h),
        )
    };
    capsule_part(bmp, r, rad, first, c);
    bmp.fill_rect_px(straight, c);
    capsule_part(bmp, r, rad, last, c);
}

/// The pixels of `part` of the capsule `r`, each mixed in by its coverage.
fn capsule_part(bmp: &mut Bitmap, r: Rect, rad: f32, part: Rect, c: Rgb) {
    let edges = (r.x as f32, r.y as f32, r.right() as f32, r.bottom() as f32);
    for py in part.y..part.bottom() {
        for px in part.x..part.right() {
            let a = theme::rounded_coverage(edges, rad, px, py);
            if a > 0.0 {
                bmp.mix_px(px, py, c, a);
            }
        }
    }
}

/// The thumb: a thin line without the mouse over the bar, wider with it. `t` is the thumb's
/// rectangle (logical), `SIZE` across.
fn paint_thumb(bmp: &mut Bitmap, t: Rect, vertical: bool, wide: bool, c: Rgb) {
    let scale = bmp.scale();
    if !wide && scale.is_one() {
        // 2 px, the end pixels lighter (measured at 100 %)
        if vertical {
            for x in [t.x + THIN, t.x + THIN + 1] {
                bmp.vline(x, t.y, t.bottom(), c);
                bmp.set(x, t.y, THUMB_END);
                bmp.set(x, t.bottom() - 1, THUMB_END);
            }
        } else {
            for y in [t.y + THIN, t.y + THIN + 1] {
                bmp.hline(t.x, t.right(), y, c);
                bmp.set(t.x, y, THUMB_END);
                bmp.set(t.right() - 1, y, THUMB_END);
            }
        }
        return;
    }
    // 200 %: 5 px with round ends (measured), in the middle as the wide one. In between, the
    // thin thumb 2.5 logical pixels across (rounded down) from logical column `THIN`.
    let (from, across) = match scale.whole_factor() {
        Some(s) if wide => ((SIZE - WIDE_THUMB) * s / 2, WIDE_THUMB * s),
        Some(s) => ((SIZE - 2) * s / 2, 2 * s + s / 2),
        None if wide => (scale.px((SIZE - WIDE_THUMB) / 2), scale.min_len(WIDE_THUMB)),
        None => (scale.px(THIN), (5 * scale.dpi() as i32) / (2 * 96)),
    };
    let p = bmp.px_rect(t);
    let r = if vertical {
        Rect::new(p.x + from, p.y, across, p.h)
    } else {
        Rect::new(p.x, p.y + from, p.w, across)
    };
    capsule_px(bmp, r, c);
}

/// An arrow (a filled triangle with blunt corners) in the arrow button `b` of a bar, pointing
/// up, down, left or right. Measured at 100 %: 6 rows from row 6 of the button (up) or ending 6
/// rows before its end (down), 8 px wide at the base, centred across.
fn paint_arrow(bmp: &mut Bitmap, b: Rect, vertical: bool, forward: bool, c: Rgb) {
    // the triangle pointing up in a frame where (0, 0) is the button's top left corner:
    // apex 1.8 px wide at y = 6, sides widening 0.7 px per row, base 7.8 px wide at y = 12
    // over the middle of the thumb, which is on whole pixels
    let mid = if bmp.scale().is_one() { (SIZE / 2) as f32 } else { SIZE as f32 / 2.0 };
    let pts = [
        (mid - 0.9, 6.0),
        (mid + 0.9, 6.0),
        (mid + 3.9, 6.0 + 3.0 / 0.7),
        (mid + 3.9, 12.0),
        (mid - 3.9, 12.0),
        (mid - 3.9, 6.0 + 3.0 / 0.7),
    ];
    let len = if vertical { b.h } else { b.w } as f32;
    // horizontal bars draw the left arrow one pixel further left (measured)
    let shift = if !vertical && !forward { -1.0 } else { 0.0 };
    let map = |(u, v): (f32, f32)| {
        let along = if forward { len - v } else { v } + shift;
        if vertical {
            (b.x as f32 + u, b.y as f32 + along)
        } else {
            (b.x as f32 + along, b.y as f32 + u)
        }
    };
    let mut pb = tiny_skia::PathBuilder::new();
    let first = map(pts[0]);
    pb.move_to(first.0, first.1);
    for &p in &pts[1..] {
        let (x, y) = map(p);
        pb.line_to(x, y);
    }
    pb.close();
    if let Some(path) = pb.finish() {
        bmp.fill_path(&path, c);
    }
}

/// Paints a bar into `r`. `enabled`: the control is enabled (a disabled control shows a
/// disabled bar).
pub fn paint(
    bmp: &mut Bitmap,
    r: Rect,
    vertical: bool,
    range: &Range,
    st: &ScrollBar,
    enabled: bool,
) {
    bmp.fill_rect(r, color::BTN_FACE);
    let l = layout(r, vertical, range);
    if !enabled || !range.scrollable() {
        paint_arrow(bmp, l.up, vertical, false, ARROW_DISABLED);
        paint_arrow(bmp, l.down, vertical, true, ARROW_DISABLED);
        return;
    }
    let active = st.hot || st.pressed.is_some();
    if active {
        let arrow = |p: Part| if st.pressed == Some(p) { ARROW_PRESSED } else { ARROW_HOT };
        paint_arrow(bmp, l.up, vertical, false, arrow(Part::LineUp));
        paint_arrow(bmp, l.down, vertical, true, arrow(Part::LineDown));
    }
    if let Some(t) = l.thumb {
        let len = if vertical { t.h } else { t.w };
        if len >= 2 {
            let c = if st.pressed == Some(Part::Thumb) { THUMB_PRESSED } else { THUMB };
            paint_thumb(bmp, t, vertical, active, c);
        }
    }
}

/// The square where a vertical and a horizontal bar meet (no size grip in a control).
pub fn paint_corner(bmp: &mut Bitmap, r: Rect) {
    bmp.fill_rect(r, color::BTN_FACE);
}

/// Areas of a control's client rectangle `r` with optional bars: (content, vertical bar,
/// horizontal bar, corner).
pub fn split(
    r: Rect,
    vertical: bool,
    horizontal: bool,
) -> (Rect, Option<Rect>, Option<Rect>, Option<Rect>) {
    let w = if vertical { r.w - SIZE } else { r.w };
    let h = if horizontal { r.h - SIZE } else { r.h };
    let content = Rect::new(r.x, r.y, w.max(0), h.max(0));
    let v = vertical.then(|| Rect::new(r.x + w, r.y, SIZE, h.max(0)));
    let hb = horizontal.then(|| Rect::new(r.x, r.y + h, w.max(0), SIZE));
    let corner = (vertical && horizontal).then(|| Rect::new(r.x + w, r.y + h, SIZE, SIZE));
    (content, v, hb, corner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_limits() {
        let r = Range::lines(100, 13, 0);
        assert_eq!(r.max_pos(), 87);
        assert!(r.scrollable());
        assert_eq!(r.clamp(200), 87);
        assert_eq!(r.clamp(-3), 0);
        assert!(!Range::lines(5, 13, 0).scrollable());
        assert!(!Range::lines(13, 13, 0).scrollable());
        assert_eq!(Scroll::PageDown.apply(&Range::lines(100, 13, 80), 12), 87);
        assert_eq!(Scroll::LineUp.apply(&Range::lines(100, 13, 0), 12), 0);
    }

    #[test]
    fn mul_div_rounds_like_windows() {
        assert_eq!(mul_div(1, 3, 2), 2);
        assert_eq!(mul_div(-1, 3, 2), -2);
        assert_eq!(mul_div(10, 10, 3), 33);
        assert_eq!(mul_div(5, 5, 0), 0);
    }

    #[test]
    fn capsule_is_the_sampled_one_at_every_size() {
        let c = Rgb::hex(0x336699);
        for (w, h) in [(6, 40), (40, 6), (5, 17), (17, 5), (4, 4), (7, 8), (8, 7), (1, 9), (3, 6)] {
            let r = Rect::new(3, 2, w, h);
            let mut fast = Bitmap::new(50, 50, Rgb::hex(0xF0F0F0));
            capsule_px(&mut fast, r, c);
            // every pixel sampled
            let mut slow = Bitmap::new(50, 50, Rgb::hex(0xF0F0F0));
            capsule_part(&mut slow, r, w.min(h) as f32 / 2.0, r, c);
            assert!(fast.pixels() == slow.pixels(), "{w} x {h}");
        }
    }

    #[test]
    fn layout_of_a_vertical_bar() {
        let r = Rect::new(100, 10, SIZE, 134);
        // 100 lines, 9 visible, at the bottom: the thumb ends where the down arrow begins
        let range = Range::lines(100, 9, 91);
        let l = layout(r, true, &range);
        assert_eq!(l.up, Rect::new(100, 10, SIZE, ARROW));
        assert_eq!(l.down, Rect::new(100, 10 + 134 - ARROW, SIZE, ARROW));
        assert_eq!(l.track, Rect::new(100, 10 + ARROW, SIZE, 100));
        assert_eq!(l.thumb, Some(Rect::new(100, 10 + ARROW + 91, SIZE, 9)));
        let top = layout(r, true, &Range::lines(100, 9, 0)).thumb.unwrap();
        assert_eq!(top.y, 10 + ARROW);
        // a tiny page gets the minimum thumb
        let t = layout(r, true, &Range::lines(10_000, 9, 0)).thumb.unwrap();
        assert_eq!(t.h, MIN_THUMB);
        // nothing to scroll: no thumb
        assert_eq!(layout(r, true, &Range::lines(5, 9, 0)).thumb, None);
    }

    /// No lines at all: nothing to scroll, every position is 0, the bar is disabled.
    #[test]
    fn a_range_of_no_lines_has_only_position_0() {
        for (page, pos) in [(13, 0), (13, 7), (0, 0), (1, 3)] {
            let range = Range::lines(0, page, pos);
            assert_eq!(range.max_pos(), 0, "{page} {pos}");
            assert!(!range.scrollable());
            assert_eq!((range.clamp(-5), range.clamp(0), range.clamp(9)), (0, 0, 0));
            for s in [Scroll::LineUp, Scroll::LineDown, Scroll::PageUp, Scroll::PageDown] {
                assert_eq!(s.apply(&range, 12), 0, "{s:?}");
            }
            assert_eq!(Scroll::Track(4).apply(&range, 12), 0);
            let r = Rect::new(0, 0, SIZE, 134);
            assert_eq!(layout(r, true, &range).thumb, None);
            // the track does nothing, the arrows ask for no step
            assert_eq!(hit(r, true, &range, 8, 60), None);
            let mut bar = ScrollBar::default();
            assert_eq!(bar.mouse_down(r, true, &range, 8, 5).scroll, None);
            assert_eq!(bar.mouse_move(r, true, &range, 8, 130).scroll, None);
            let later = Instant::now() + REPEAT_DELAY;
            assert_eq!(bar.repeat(later, r, true, &range, 8, 5), Some(Scroll::LineUp));
            assert_eq!(Scroll::LineUp.apply(&range, 12), 0);
            // painted disabled
            let mut b = bitmap(SIZE, 134, 1);
            paint(&mut b, r, true, &range, &bar, true);
            assert_eq!(b.get(8, 60), Some(color::BTN_FACE));
        }
    }

    /// A thumb exactly as long as the track (the page rounds up to the track, or the track is
    /// as short as the shortest thumb): it fills the track, which has no room for paging, and
    /// it has no room to move: dragging it changes nothing.
    #[test]
    fn a_thumb_as_long_as_the_track() {
        // 100 lines, 99 visible on a 40 px track: 39.6 px, rounded to 40
        let r = Rect::new(0, 0, SIZE, 2 * ARROW + 40);
        let range = Range::lines(100, 99, 1);
        let l = layout(r, true, &range);
        assert_eq!(l.track.h, 40);
        assert_eq!(l.thumb, Some(l.track));
        for y in [ARROW, ARROW + 20, ARROW + 39] {
            assert_eq!(hit(r, true, &range, 8, y), Some(Part::Thumb), "{y}");
        }
        assert_eq!(hit(r, true, &range, 8, ARROW - 1), Some(Part::LineUp));
        assert_eq!(hit(r, true, &range, 8, ARROW + 40), Some(Part::LineDown));
        // dragging changes nothing: the view stays where it is (arrows and wheel move it)
        let mut bar = ScrollBar::default();
        assert_eq!(bar.mouse_down(r, true, &range, 8, ARROW + 10).scroll, None);
        for y in [ARROW + 30, -100, 1000] {
            assert_eq!(bar.mouse_move(r, true, &range, 8, y).scroll, None, "{y}");
        }
        let at_start = Range { pos: 0, ..range };
        assert_eq!(bar.mouse_move(r, true, &at_start, 8, 1000).scroll, None);
        assert!(bar.mouse_up());

        // the shortest thumb on a track of its length stays at the start wherever the view is
        let r = Rect::new(0, 0, 2 * ARROW + MIN_THUMB, SIZE);
        for pos in [0, 500, 990, 5000] {
            let range = Range::lines(1000, 10, pos);
            let l = layout(r, false, &range);
            assert_eq!(l.thumb, Some(Rect::new(ARROW, 0, MIN_THUMB, SIZE)), "{pos}");
            let mut b = bitmap(r.w, SIZE, 2);
            paint(&mut b, r, false, &range, &ScrollBar { hot: true, ..ScrollBar::default() }, true);
        }
    }

    #[test]
    fn short_bars_shrink_the_arrows() {
        let l = layout(Rect::new(0, 0, 20, SIZE), false, &Range::lines(10, 2, 0));
        assert_eq!(l.up.w, 10);
        assert_eq!(l.down, Rect::new(10, 0, 10, SIZE));
        assert_eq!(l.thumb, None);
    }

    #[test]
    fn hit_test() {
        let r = Rect::new(0, 0, SIZE, 134);
        let range = Range::lines(100, 9, 40);
        let t = layout(r, true, &range).thumb.unwrap();
        assert_eq!(hit(r, true, &range, 8, 0), Some(Part::LineUp));
        assert_eq!(hit(r, true, &range, 8, 16), Some(Part::LineUp));
        assert_eq!(hit(r, true, &range, 8, 17), Some(Part::PageUp));
        assert_eq!(hit(r, true, &range, 8, t.y), Some(Part::Thumb));
        assert_eq!(hit(r, true, &range, 8, t.bottom() - 1), Some(Part::Thumb));
        assert_eq!(hit(r, true, &range, 8, t.bottom()), Some(Part::PageDown));
        assert_eq!(hit(r, true, &range, 8, 133), Some(Part::LineDown));
        assert_eq!(hit(r, true, &range, 8, 134), None);
        assert_eq!(hit(r, true, &range, 16, 50), None);
        // horizontal
        let r = Rect::new(10, 50, 200, SIZE);
        assert_eq!(hit(r, false, &range, 12, 55), Some(Part::LineUp));
        assert_eq!(hit(r, false, &range, 209, 55), Some(Part::LineDown));
        // disabled track
        assert_eq!(hit(r, false, &Range::lines(3, 9, 0), 100, 55), None);
    }

    #[test]
    fn dragging_the_thumb() {
        let r = Rect::new(0, 0, SIZE, 134);
        let mut range = Range::lines(100, 9, 0);
        let mut bar = ScrollBar::default();
        let t = layout(r, true, &range).thumb.unwrap();
        let out = bar.mouse_down(r, true, &range, 8, t.y + 3);
        assert_eq!(out.scroll, None);
        assert!(bar.captured());
        // half way down the track
        let out = bar.mouse_move(r, true, &range, 8, ARROW + 3 + (100 - 9) / 2);
        let Some(Scroll::Track(p)) = out.scroll else { panic!("no track") };
        assert!((44..=46).contains(&p), "{p}");
        range.pos = p;
        // far below and to the side: the end
        let out = bar.mouse_move(r, true, &range, 300, 1000);
        assert_eq!(out.scroll, Some(Scroll::Track(91)));
        range.pos = 91;
        // back to where it started: the start
        let out = bar.mouse_move(r, true, &range, 8, t.y + 3);
        assert_eq!(out.scroll, Some(Scroll::Track(0)));
        assert!(bar.mouse_up());
        assert!(!bar.captured());
    }

    #[test]
    fn arrows_and_paging() {
        let r = Rect::new(0, 0, SIZE, 134);
        let range = Range::lines(100, 9, 40);
        let mut bar = ScrollBar::default();
        assert_eq!(bar.mouse_down(r, true, &range, 8, 5).scroll, Some(Scroll::LineUp));
        // the first repeat waits
        assert_eq!(bar.repeat(Instant::now(), r, true, &range, 8, 5), None);
        let later = Instant::now() + REPEAT_DELAY;
        assert_eq!(bar.repeat(later, r, true, &range, 8, 5), Some(Scroll::LineUp));
        assert_eq!(bar.repeat(later, r, true, &range, 8, 60), None);
        bar.mouse_up();
        assert_eq!(bar.mouse_down(r, true, &range, 8, 130).scroll, Some(Scroll::LineDown));
        bar.mouse_up();
        assert_eq!(bar.mouse_down(r, true, &range, 8, 20).scroll, Some(Scroll::PageUp));
        // the thumb has reached the mouse: paging stops
        let near = Range::lines(100, 9, 0);
        let later = Instant::now() + REPEAT_DELAY;
        assert_eq!(bar.repeat(later, r, true, &range, 8, 20), Some(Scroll::PageUp));
        assert_eq!(bar.repeat(later, r, true, &near, 8, 20), None);
        bar.mouse_up();
        assert_eq!(bar.mouse_down(r, true, &range, 8, 110).scroll, Some(Scroll::PageDown));
    }

    #[test]
    fn hot_tracking() {
        let r = Rect::new(0, 0, SIZE, 134);
        let range = Range::lines(100, 9, 40);
        let mut bar = ScrollBar::default();
        assert!(bar.mouse_move(r, true, &range, 8, 5).repaint);
        assert!(bar.hot);
        assert_eq!(bar.hot_part, Some(Part::LineUp));
        assert!(!bar.mouse_move(r, true, &range, 9, 6).repaint);
        assert!(bar.mouse_move(r, true, &range, 30, 6).repaint);
        assert!(!bar.hot);
        bar.mouse_move(r, true, &range, 8, 5);
        assert!(bar.mouse_leave());
        assert!(!bar.hot);
    }

    fn bitmap(w: i32, h: i32, scale: i32) -> Bitmap {
        Bitmap::with_scale(w as u32, h as u32, Rgb::hex(0xFFFFFF), scale)
    }

    #[test]
    fn thin_thumb_at_100_and_200_percent() {
        let r = Rect::new(0, 0, SIZE, 134);
        let range = Range::lines(100, 9, 91);
        let t = layout(r, true, &range).thumb.unwrap();
        let mut b = bitmap(SIZE, 134, 1);
        paint(&mut b, r, true, &range, &ScrollBar::default(), true);
        assert_eq!(b.get(5, t.y + 4), Some(THUMB));
        assert_eq!(b.get(6, t.y), Some(THUMB_END));
        assert_eq!(b.get(4, t.y + 4), Some(color::BTN_FACE));
        assert_eq!(b.get(8, 5), Some(color::BTN_FACE));
        // 200 %: physical columns 11–15, the middle row solid, the first row light at the sides
        let mut b = bitmap(SIZE, 134, 2);
        paint(&mut b, r, true, &range, &ScrollBar::default(), true);
        let y = t.y * 2 + 8;
        assert_eq!(b.get_px(10, y), Some(color::BTN_FACE));
        for x in 11..16 {
            assert_eq!(b.get_px(x, y), Some(THUMB), "{x}");
        }
        assert_eq!(b.get_px(16, y), Some(color::BTN_FACE));
        assert_eq!(b.get_px(13, t.y * 2), Some(THUMB));
        let corner = b.get_px(11, t.y * 2).unwrap();
        assert!(corner.r() > 0xD0 && corner.r() < 0xF0, "{corner:?}");
    }

    /// The bar has an odd width: the thumb is in the middle, thin and wide, to half a pixel.
    #[test]
    fn the_thumb_is_in_the_middle_of_the_bar() {
        let r = Rect::new(0, 0, SIZE, 134);
        let range = Range::lines(100, 9, 91);
        let y = layout(r, true, &range).thumb.unwrap().y + 4;
        let hot = ScrollBar { hot: true, ..ScrollBar::default() };
        for s in 1..=4 {
            for (st, name) in [(&ScrollBar::default(), "thin"), (&hot, "wide")] {
                let mut b = bitmap(SIZE, 134, s);
                paint(&mut b, r, true, &range, st, true);
                let at = |x: i32| b.get_px(x, y * s) != Some(color::BTN_FACE);
                let left = (0..SIZE * s).take_while(|&x| !at(x)).count() as i32;
                let right = (0..SIZE * s).rev().take_while(|&x| !at(x)).count() as i32;
                assert!(
                    left > 0 && (left - right).abs() <= (s + 1) / 2,
                    "{name} {s}: {left} {right}"
                );
            }
        }
    }

    #[test]
    fn disabled_arrows_match_the_reference() {
        // serial hostmode device settings at 100 %: the up arrow of a disabled vertical bar,
        // rows 6–11 of the bar, columns 3–12 of its 16 (reference pixels, grey levels), here 1–10
        const UP: [[u8; 10]; 6] = [
            [0xF0, 0xF0, 0xF0, 0xE2, 0xAB, 0xAB, 0xE2, 0xF0, 0xF0, 0xF0],
            [0xF0, 0xF0, 0xED, 0xAF, 0xA4, 0xA4, 0xAF, 0xED, 0xF0, 0xF0],
            [0xF0, 0xF0, 0xC4, 0xA4, 0xA4, 0xA4, 0xA4, 0xC4, 0xF0, 0xF0],
            [0xF0, 0xDA, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xDA, 0xF0],
            [0xEF, 0xAC, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xAC, 0xEF],
            [0xEF, 0xAF, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xA4, 0xAF, 0xEF],
        ];
        let r = Rect::new(0, 0, SIZE, 101);
        let mut b = bitmap(SIZE, 101, 1);
        paint(&mut b, r, true, &Range::lines(1, 7, 0), &ScrollBar::default(), true);
        let mut worst = 0;
        for (j, row) in UP.iter().enumerate() {
            for (i, &want) in row.iter().enumerate() {
                let got = b.get(1 + i as i32, 6 + j as i32).unwrap().r();
                worst = worst.max((got as i32 - want as i32).abs());
            }
        }
        assert!(worst <= 16, "worst difference {worst}");
        // the rows around it are empty; the down arrow is the mirror image
        assert_eq!(b.get(6, 5), Some(color::BTN_FACE));
        assert_eq!(b.get(6, 12), Some(color::BTN_FACE));
        assert_eq!(b.get(5, 101 - 7), b.get(5, 6));
        assert_eq!(b.get(5, 101 - 12), b.get(5, 11));
        // horizontal: the left arrow's tip in column 5, the right arrow's in column w - 7
        let r = Rect::new(0, 0, 149, SIZE);
        let mut b = bitmap(149, SIZE, 1);
        paint(&mut b, r, false, &Range::lines(1, 7, 0), &ScrollBar::default(), true);
        assert!(b.get(5, 5).unwrap().r() < 0xC0);
        assert_eq!(b.get(4, 5), Some(color::BTN_FACE));
        assert!(b.get(149 - 7, 5).unwrap().r() < 0xC0);
        assert_eq!(b.get(149 - 6, 5), Some(color::BTN_FACE));
    }

    #[test]
    fn split_areas() {
        let (c, v, h, k) = split(Rect::new(1, 1, 100, 50), true, true);
        assert_eq!(c, Rect::new(1, 1, 87, 37));
        assert_eq!(v, Some(Rect::new(88, 1, SIZE, 37)));
        assert_eq!(h, Some(Rect::new(1, 38, 87, SIZE)));
        assert_eq!(k, Some(Rect::new(88, 38, SIZE, SIZE)));
        assert_eq!(
            split(Rect::new(0, 0, 10, 10), false, false),
            (Rect::new(0, 0, 10, 10), None, None, None)
        );
    }
}
