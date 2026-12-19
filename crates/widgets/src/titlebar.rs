//! A title bar drawn by the program instead of the system's (`Kind::TitleBar`): the window's
//! caption, status symbols with hints that run an action when clicked, and the window's
//! buttons.
//!
//! A form shows it as its first child; the window host then makes the window without the
//! system's caption (Windows: the caption taken into the client area, the frame kept; macOS:
//! the title bar transparent over the content, the traffic lights native; Linux: no
//! decorations, the frame drawn and resized by the program) and passes clicks on the bar to the
//! window: moving, maximizing, the window menu. The bar spans the window; the form's border
//! (`Window::border_width`) lies below it.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;

/// The bar's height (logical pixels): Windows 11's caption without its top border.
pub const HEIGHT: i32 = 30;
/// A window button's width on Windows and Linux (Windows 11's).
const BUTTON_W: i32 = 46;
/// Room for the traffic lights on macOS.
const MAC_LIGHTS: i32 = 78;
/// The width of a status symbol's place, and the size of the symbol in it.
const ICON_W: i32 = 28;
const ICON: i32 = 16;
/// The caption's distance from the left edge (Windows), and between the caption and the
/// symbols.
const CAPTION_X: i32 = 12;
const GAP: i32 = 8;
/// How close to the window's edge the mouse resizes a window without system frame (Linux).
pub const RESIZE_EDGE: i32 = 5;

/// Which system's title bar the bar follows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameStyle {
    /// Caption on the left, buttons on the right. Also where nothing else is known (the
    /// renders of the forms).
    #[default]
    Windows,
    /// The traffic lights on the left (the system's), caption centred, no buttons.
    Mac,
    /// Caption centred, buttons on the right; the window's edge drawn.
    Linux,
}

impl FrameStyle {
    /// The style of the system the program runs on.
    pub fn native() -> FrameStyle {
        if cfg!(target_os = "macos") {
            FrameStyle::Mac
        } else if cfg!(windows) {
            FrameStyle::Windows
        } else {
            FrameStyle::Linux
        }
    }

    /// Whether the bar draws the window's buttons (minimize, maximize, close).
    pub fn has_buttons(self) -> bool {
        self != FrameStyle::Mac
    }
}

/// A status symbol's picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Symbol {
    /// A computer: something on this computer.
    #[default]
    Computer,
    /// A globe: something on another computer.
    Globe,
    /// A mast with waves: the radio ports.
    Antenna,
}

/// The state a symbol shows by a coloured dot.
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

/// A status symbol of the bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatusIcon {
    pub name: String,
    pub symbol: Symbol,
    pub tone: Tone,
    pub visible: bool,
    /// Shown while the mouse rests on it.
    pub hint: String,
    /// The action a click runs: `Event::Click` with this name.
    pub action: String,
}

/// A part of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The rest: moves the window, a double click maximizes it, the right button opens the
    /// window menu.
    Caption,
    /// The status symbol with this index in [`TitleBar::icons`].
    Icon(usize),
    Minimize,
    Maximize,
    Close,
}

impl Part {
    /// Whether the part is a window button.
    pub fn is_button(self) -> bool {
        matches!(self, Part::Minimize | Part::Maximize | Part::Close)
    }
}

/// The bar (`Kind::TitleBar`). The window host sets what the window is like: `style`,
/// `caption`, `active`, `maximized`, and the part under the mouse (`hot`) and held down
/// (`pressed`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleBar {
    pub style: FrameStyle,
    /// The window's caption (the form's, copied when the form is drawn).
    pub caption: String,
    pub icons: Vec<StatusIcon>,
    /// The window has the focus: the caption and symbols are drawn dark, else grey.
    pub active: bool,
    pub maximized: bool,
    pub hot: Option<Part>,
    pub pressed: Option<Part>,
}

impl TitleBar {
    /// The window buttons and their places in a bar `w` wide, from the right.
    fn buttons(&self, w: i32) -> Vec<(Part, Rect)> {
        if !self.style.has_buttons() {
            return Vec::new();
        }
        [Part::Close, Part::Maximize, Part::Minimize]
            .into_iter()
            .enumerate()
            .map(|(i, p)| (p, Rect::new(w - (i as i32 + 1) * BUTTON_W, 0, BUTTON_W, HEIGHT)))
            .collect()
    }

    /// Where the symbols end on the right.
    fn icons_right(&self, w: i32) -> i32 {
        match self.style {
            FrameStyle::Mac => w - 6,
            _ => w - 3 * BUTTON_W - 4,
        }
    }

    /// The visible symbols and their places (the symbol's whole width, the bar's height),
    /// the first one rightmost.
    pub fn icon_rects(&self, w: i32) -> Vec<(usize, Rect)> {
        let mut x = self.icons_right(w);
        let mut out = Vec::new();
        for (i, _) in self.icons.iter().enumerate().filter(|(_, ic)| ic.visible) {
            x -= ICON_W;
            out.push((i, Rect::new(x, 0, ICON_W, HEIGHT)));
        }
        out
    }

    /// Every part but the caption, with its place.
    pub fn parts(&self, w: i32) -> Vec<(Part, Rect)> {
        let mut parts: Vec<(Part, Rect)> =
            self.icon_rects(w).into_iter().map(|(i, r)| (Part::Icon(i), r)).collect();
        parts.extend(self.buttons(w));
        parts
    }

    /// The part at (`x`, `y`) of a bar `w` wide; None below or beside the bar.
    pub fn part_at(&self, w: i32, x: i32, y: i32) -> Option<Part> {
        if !(0..HEIGHT).contains(&y) || !(0..w).contains(&x) {
            return None;
        }
        Some(
            self.parts(w)
                .into_iter()
                .find(|(_, r)| r.contains(x, y))
                .map_or(Part::Caption, |p| p.0),
        )
    }

    /// The symbol at (`x`, `y`): its hint and place.
    pub fn icon_at(&self, w: i32, x: i32, y: i32) -> Option<(&StatusIcon, Rect)> {
        let (i, r) = self.icon_rects(w).into_iter().find(|(_, r)| r.contains(x, y))?;
        Some((&self.icons[i], r))
    }

    /// The left and right end of the room for the caption.
    fn caption_room(&self, w: i32) -> (i32, i32) {
        let left = match self.style {
            FrameStyle::Mac => MAC_LIGHTS,
            _ => CAPTION_X,
        };
        let right = self.icon_rects(w).last().map_or(self.icons_right(w), |(_, r)| r.x) - GAP;
        (left, right)
    }
}

/// The colour of the window's edge drawn on Linux.
pub const EDGE: Rgb = Rgb::hex(0x9A9A9A);
/// A window button under the mouse and held down (light look, darkened for the dark one).
const BUTTON_HOT: Rgb = Rgb::hex(0xDCDCDC);
const BUTTON_DOWN: Rgb = Rgb::hex(0xC8C8C8);
/// The close button under the mouse and held down (Windows 11's red), the same in both looks.
const CLOSE_HOT: Rgb = Rgb::hex(0xC42B1C);
const CLOSE_DOWN: Rgb = Rgb::hex(0xC84031);
/// The dots of the states, the same in both looks.
const GOOD: Rgb = Rgb::hex(0x2EA043);
const BUSY: Rgb = Rgb::hex(0xD99B00);
const BAD: Rgb = Rgb::hex(0xD13438);

/// Draws the bar into `r` (its control's rectangle at 0, 0).
pub fn paint(bmp: &mut Bitmap, r: Rect, bar: &TitleBar, bg: Rgb, face: &Face) {
    bmp.fill_rect(r, bg);
    let fg = if bar.active { color::BTN_TEXT } else { color::GRAY_TEXT };
    // the caption, cut with "..." where it does not fit
    let (left, right) = bar.caption_room(r.w);
    if right > left && !bar.caption.is_empty() {
        let caption = crate::theme::end_ellipsis(&bar.caption, right - left, face);
        let tw = face.text_width(&caption);
        let x = match bar.style {
            // centred on the bar while that leaves it in its room
            FrameStyle::Mac | FrameStyle::Linux => {
                ((r.w - tw) / 2).clamp(left, (right - tw).max(left))
            }
            FrameStyle::Windows => left,
        };
        let y = (HEIGHT - face.height()) / 2;
        bmp.with_clip(Rect::new(left, 0, right - left, HEIGHT), |b| {
            face.draw(b, x - left, y, &caption, fg);
        });
    }
    for (i, at) in bar.icon_rects(r.w) {
        let icon = &bar.icons[i];
        let hot = bar.hot == Some(Part::Icon(i));
        if hot {
            let down = bar.pressed == Some(Part::Icon(i));
            let back = Rect::new(at.x + 2, at.y + 3, at.w - 4, at.h - 6);
            fill_rounded(bmp, back, 4.0, if down { BUTTON_DOWN } else { BUTTON_HOT });
        }
        let (x, y) = (at.x + (at.w - ICON) / 2, at.y + (at.h - ICON) / 2);
        draw_symbol(bmp, x as f32, y as f32, icon.symbol, fg);
        draw_tone(bmp, x as f32, y as f32, icon.tone, if hot { BUTTON_HOT } else { bg });
    }
    for (part, at) in bar.buttons(r.w) {
        let hot = bar.hot == Some(part);
        let down = hot && bar.pressed == Some(part);
        let close = part == Part::Close;
        let mut glyph = fg;
        if hot && close {
            bmp.with_dark(false, |b| b.fill_rect(at, if down { CLOSE_DOWN } else { CLOSE_HOT }));
            glyph = Rgb::hex(0xFFFFFF);
        } else if hot {
            bmp.fill_rect(at, if down { BUTTON_DOWN } else { BUTTON_HOT });
        }
        let (cx, cy) = ((at.x + at.w / 2) as f32, (at.y + at.h / 2) as f32);
        let dark = bmp.dark() && !(hot && close);
        bmp.with_dark(dark, |b| draw_button_glyph(b, cx, cy, part, bar.maximized, glyph));
    }
}

/// Fills a rectangle with round corners of radius `rad`.
fn fill_rounded(bmp: &mut Bitmap, r: Rect, rad: f32, c: Rgb) {
    let (x, y, w, h) = (r.x as f32, r.y as f32, r.w as f32, r.h as f32);
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x + rad, y);
    pb.line_to(x + w - rad, y);
    pb.quad_to(x + w, y, x + w, y + rad);
    pb.line_to(x + w, y + h - rad);
    pb.quad_to(x + w, y + h, x + w - rad, y + h);
    pb.line_to(x + rad, y + h);
    pb.quad_to(x, y + h, x, y + h - rad);
    pb.line_to(x, y + rad);
    pb.quad_to(x, y, x + rad, y);
    pb.close();
    if let Some(p) = pb.finish() {
        bmp.fill_path(&p, c);
    }
}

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
    }
    stroke(bmp, pb.finish(), 1.0, c);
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

/// The glyph of a window button centred on (`cx`, `cy`): 10 px wide, lines 1 px wide.
fn draw_button_glyph(bmp: &mut Bitmap, cx: f32, cy: f32, part: Part, maximized: bool, c: Rgb) {
    // on the pixel grid at 100 %: lines through pixel centres
    let (x0, y0) = (cx - 5.0 + 0.5, cy - 5.0 + 0.5);
    let mut pb = tiny_skia::PathBuilder::new();
    match part {
        Part::Minimize => {
            pb.move_to(x0, cy + 0.5);
            pb.line_to(x0 + 9.0, cy + 0.5);
        }
        Part::Maximize if maximized => {
            // two windows, the front one lower left
            if let Some(front) = tiny_skia::Rect::from_xywh(x0, y0 + 2.0, 7.0, 7.0) {
                pb.push_rect(front);
            }
            pb.move_to(x0 + 2.0, y0 + 2.0);
            pb.line_to(x0 + 2.0, y0);
            pb.line_to(x0 + 9.0, y0);
            pb.line_to(x0 + 9.0, y0 + 7.0);
            pb.line_to(x0 + 7.0, y0 + 7.0);
        }
        Part::Maximize => {
            if let Some(window) = tiny_skia::Rect::from_xywh(x0, y0, 9.0, 9.0) {
                pb.push_rect(window);
            }
        }
        Part::Close => {
            pb.move_to(x0, y0);
            pb.line_to(x0 + 9.0, y0 + 9.0);
            pb.move_to(x0 + 9.0, y0);
            pb.line_to(x0, y0 + 9.0);
        }
        Part::Caption | Part::Icon(_) => return,
    }
    let stroke = tiny_skia::Stroke { width: 1.0, ..Default::default() };
    let res = bmp.scale().factor();
    if let Some(outline) = pb.finish().and_then(|p| p.stroke(&stroke, res)) {
        bmp.fill_path(&outline, c);
    }
}

/// The direction a window without system frame is resized in from (`x`, `y`) of a window
/// `w` × `h` (logical pixels): within [`RESIZE_EDGE`] of an edge, near a corner both.
/// `(dx, dy)`: -1 left/top, 1 right/bottom, 0 neither.
pub fn resize_edge(w: i32, h: i32, x: i32, y: i32) -> Option<(i8, i8)> {
    let corner = RESIZE_EDGE * 3;
    let side = |p: i32, len: i32, near: i32| {
        if p < near {
            -1
        } else if p >= len - near {
            1
        } else {
            0
        }
    };
    let (dx, dy) = (side(x, w, RESIZE_EDGE), side(y, h, RESIZE_EDGE));
    match (dx, dy) {
        (0, 0) => None,
        // near a corner along an edge: the corner
        (0, dy) => Some((side(x, w, corner), dy)),
        (dx, 0) => Some((dx, side(y, h, corner))),
        d => Some(d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(style: FrameStyle) -> TitleBar {
        let icon =
            |name: &str| StatusIcon { name: name.into(), visible: true, ..Default::default() };
        TitleBar { style, icons: vec![icon("core"), icon("ports")], ..Default::default() }
    }

    #[test]
    fn the_parts_of_a_bar() {
        let b = bar(FrameStyle::Windows);
        assert_eq!(b.part_at(600, 599, 10), Some(Part::Close));
        assert_eq!(b.part_at(600, 600 - 47, 10), Some(Part::Maximize));
        assert_eq!(b.part_at(600, 600 - 93, 10), Some(Part::Minimize));
        // the first symbol rightmost, left of the buttons
        let right = 600 - 3 * BUTTON_W - 4;
        assert_eq!(b.part_at(600, right - 1, 10), Some(Part::Icon(0)));
        assert_eq!(b.part_at(600, right - ICON_W - 1, 10), Some(Part::Icon(1)));
        assert_eq!(b.part_at(600, 100, 10), Some(Part::Caption));
        assert_eq!(b.part_at(600, 100, HEIGHT), None);
        let mac = bar(FrameStyle::Mac);
        assert_eq!(mac.part_at(600, 599, 10), Some(Part::Caption));
        assert_eq!(mac.part_at(600, 600 - 7, 10), Some(Part::Icon(0)));
        // a hidden symbol takes no room
        let mut b = bar(FrameStyle::Windows);
        b.icons[0].visible = false;
        assert_eq!(b.part_at(600, right - 1, 10), Some(Part::Icon(1)));
        assert_eq!(b.icon_at(600, right - 1, 10).map(|(i, _)| i.name.as_str()), Some("ports"));
    }

    #[test]
    fn the_edges_resize_and_the_corners_both_ways() {
        assert_eq!(resize_edge(400, 300, 200, 150), None);
        assert_eq!(resize_edge(400, 300, 0, 150), Some((-1, 0)));
        assert_eq!(resize_edge(400, 300, 399, 150), Some((1, 0)));
        assert_eq!(resize_edge(400, 300, 200, 0), Some((0, -1)));
        assert_eq!(resize_edge(400, 300, 200, 299), Some((0, 1)));
        assert_eq!(resize_edge(400, 300, 0, 0), Some((-1, -1)));
        assert_eq!(resize_edge(400, 300, 10, 0), Some((-1, -1)));
        assert_eq!(resize_edge(400, 300, 399, 290), Some((1, 1)));
    }
}
