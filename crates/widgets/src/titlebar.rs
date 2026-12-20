//! A title bar drawn by the program instead of the system's (`Kind::TitleBar`): the window's
//! caption, status symbols with hints that run an action when clicked, and the window's
//! buttons.
//!
//! A form shows it as its first child; the window host then makes the window without the
//! system's caption (Windows: the caption taken into the client area, the frame kept; macOS:
//! the title bar transparent over the content, the traffic lights native; Linux: no
//! decorations, the frame drawn and resized by the program) and passes clicks on the bar to the
//! window: moving, maximizing, the window menu. The bar spans the window; the form's border
//! (`Window::border_width`) lies left, right and below, not between the bar and the first
//! row.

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
/// The program's icon left of the caption (not on macOS): its distance from the left edge
/// and its size.
const APP_ICON_X: i32 = 10;
const APP_ICON: i32 = 16;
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
    /// A name right of the symbol (the core switcher: the core's short name); empty: the
    /// symbol alone.
    pub label: String,
    /// The label's width as drawn ([`StatusIcon::set_label`]).
    pub label_w: i32,
    /// A triangle pointing down after it: a click opens a list.
    pub drop_down: bool,
}

/// The room left and right of a symbol with a label, between symbol, label and triangle, and
/// the triangle's width.
const LABEL_PAD: i32 = 6;
const LABEL_GAP: i32 = 5;
const TRIANGLE_W: i32 = 8;

impl StatusIcon {
    /// Sets the label, as wide as `face` (the bar's, [`crate::Fonts::dialog`]) draws it at any
    /// scale.
    pub fn set_label(&mut self, label: &str, face: &Face) {
        self.label = label.to_string();
        // a pixel more for the rounding of a scaled font's advances
        self.label_w = if label.is_empty() { 0 } else { face.text_width(label) + 1 };
    }

    /// The symbol's width in the bar: [`ICON_W`] for a symbol alone, more with a label or a
    /// triangle.
    pub fn width(&self) -> i32 {
        if self.label.is_empty() && !self.drop_down {
            return ICON_W;
        }
        let label = if self.label.is_empty() { 0 } else { LABEL_GAP + self.label_w };
        let triangle = if self.drop_down { LABEL_GAP + TRIANGLE_W } else { 0 };
        LABEL_PAD + ICON + label + triangle + LABEL_PAD
    }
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
    /// The start of the caption drawn bold, the program's name ("Paxon NT"); the rest
    /// (the version) follows in the normal weight.
    pub name: String,
    /// The program's icon left of the caption, as PNGs of several sizes (8-bit RGB or RGBA);
    /// the smallest one at least as large as the icon is drawn is scaled down. None if empty,
    /// and none on macOS.
    pub app_icon: Vec<&'static [u8]>,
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
        for (i, ic) in self.icons.iter().enumerate().filter(|(_, ic)| ic.visible) {
            let w = ic.width();
            x -= w;
            out.push((i, Rect::new(x, 0, w, HEIGHT)));
        }
        out
    }

    /// Whether the bar shows the program's icon.
    fn shows_app_icon(&self) -> bool {
        self.style != FrameStyle::Mac && !self.app_icon.is_empty()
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
            _ if self.shows_app_icon() => APP_ICON_X + APP_ICON + GAP,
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
/// `face` draws the caption, `bold` the program's name at its start ([`TitleBar::name`]).
pub fn paint(bmp: &mut Bitmap, r: Rect, bar: &TitleBar, bg: Rgb, face: &Face, bold: &Face) {
    bmp.fill_rect(r, bg);
    let fg = if bar.active { color::BTN_TEXT } else { color::GRAY_TEXT };
    if bar.shows_app_icon() {
        let at = Rect::new(APP_ICON_X, (HEIGHT - APP_ICON) / 2, APP_ICON, APP_ICON);
        draw_app_icon(bmp, at, &bar.app_icon);
    }
    // the caption: the name bold, the rest normal and grey, cut with "..." where it does not
    // fit
    let (left, right) = bar.caption_room(r.w);
    let room = right - left;
    if room > 0 && !bar.caption.is_empty() {
        let (name, rest) = match bar.caption.strip_prefix(bar.name.as_str()) {
            Some(rest) if !bar.name.is_empty() => (bar.name.as_str(), rest),
            _ => ("", bar.caption.as_str()),
        };
        // the widths as drawn at the bitmap's scale, so that the rest follows the name with
        // its space
        let sc = bmp.scale();
        let name = crate::theme::end_ellipsis(name, room, bold);
        let nw = bold.scaled_text_width(&name, sc);
        let rest = crate::theme::end_ellipsis(rest, (room - nw).max(0), face);
        let rw = face.scaled_text_width(&rest, sc);
        let (rest, rw) = if nw + rw <= room { (rest, rw) } else { ("".into(), 0) };
        let tw = nw + rw;
        let x = match bar.style {
            // centred on the bar while that leaves it in its room
            FrameStyle::Mac | FrameStyle::Linux => {
                ((r.w - tw) / 2).clamp(left, (right - tw).max(left))
            }
            FrameStyle::Windows => left,
        };
        let rest_fg = if name.is_empty() { fg } else { color::GRAY_TEXT };
        bmp.with_clip(Rect::new(left, 0, room, HEIGHT), |b| {
            bold.draw(b, x - left, (HEIGHT - bold.height()) / 2, &name, fg);
            face.draw(b, x - left + nw, (HEIGHT - face.height()) / 2, &rest, rest_fg);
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
        let labelled = icon.width() != ICON_W;
        let x = if labelled { at.x + LABEL_PAD } else { at.x + (at.w - ICON) / 2 };
        let y = at.y + (at.h - ICON) / 2;
        draw_symbol(bmp, x as f32, y as f32, icon.symbol, fg);
        draw_tone(bmp, x as f32, y as f32, icon.tone, if hot { BUTTON_HOT } else { bg });
        let mut tx = x + ICON;
        if !icon.label.is_empty() {
            tx += LABEL_GAP;
            let room = Rect::new(tx, 0, icon.label_w, HEIGHT);
            bmp.with_clip(room, |b| {
                face.draw(b, 0, (HEIGHT - face.height()) / 2, &icon.label, fg);
            });
            tx += icon.label_w;
        }
        if icon.drop_down {
            tx += LABEL_GAP;
            draw_triangle(bmp, tx as f32, (at.y + at.h / 2) as f32, fg);
        }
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

/// An icon's pixels: width, height and RGBA, top row first.
type Rgba = (u32, u32, Vec<[u8; 4]>);

/// The pixels of an 8-bit RGB or RGBA PNG (grey ones expanded); None for another one.
fn decode_png(data: &[u8]) -> Option<Rgba> {
    let mut d = png::Decoder::new(std::io::Cursor::new(data));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = d.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let buf = &buf[..info.buffer_size()];
    let px: Vec<[u8; 4]> = match info.color_type {
        png::ColorType::Rgba => buf.as_chunks::<4>().0.to_vec(),
        png::ColorType::Rgb => {
            buf.as_chunks::<3>().0.iter().map(|&[r, g, b]| [r, g, b, 255]).collect()
        }
        png::ColorType::GrayscaleAlpha => {
            buf.as_chunks::<2>().0.iter().map(|&[g, a]| [g, g, g, a]).collect()
        }
        png::ColorType::Grayscale => buf.iter().map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (px.len() == info.width as usize * info.height as usize).then_some((
        info.width,
        info.height,
        px,
    ))
}

/// The icon `pngs` (see [`TitleBar::app_icon`]) `n` physical pixels square: the smallest one
/// at least that large (else the largest), its pixels averaged down. Decoded once per PNG.
fn app_icon_pixels(pngs: &[&'static [u8]], n: u32) -> Option<Rgba> {
    use std::sync::Mutex;
    static DECODED: Mutex<Vec<(usize, Option<Rgba>)>> = Mutex::new(Vec::new());
    let mut decoded = DECODED.lock().unwrap_or_else(|e| e.into_inner());
    let mut sizes: Vec<&Rgba> = Vec::new();
    for png in pngs {
        let key = png.as_ptr() as usize;
        if !decoded.iter().any(|(k, _)| *k == key) {
            decoded.push((key, decode_png(png)));
        }
    }
    for png in pngs {
        let key = png.as_ptr() as usize;
        if let Some((_, Some(icon))) = decoded.iter().find(|(k, _)| *k == key) {
            sizes.push(icon);
        }
    }
    sizes.sort_by_key(|(w, _, _)| *w);
    let (w, h, px) = *sizes.iter().find(|(w, h, _)| *w >= n && *h >= n).or(sizes.last())?;
    if (*w, *h) == (n, n) {
        return Some((n, n, px.clone()));
    }
    // each target pixel the average of the source pixels it covers, the colours weighted by
    // their alpha
    let mut out = Vec::with_capacity((n * n) as usize);
    for ty in 0..n {
        let (y0, y1) = (ty * h / n, ((ty + 1) * h / n).max(ty * h / n + 1));
        for tx in 0..n {
            let (x0, x1) = (tx * w / n, ((tx + 1) * w / n).max(tx * w / n + 1));
            let (mut sum, mut count) = ([0u32; 4], 0u32);
            for sy in y0..y1.min(*h) {
                for sx in x0..x1.min(*w) {
                    let p = px[(sy * w + sx) as usize];
                    let a = p[3] as u32;
                    sum[0] += p[0] as u32 * a;
                    sum[1] += p[1] as u32 * a;
                    sum[2] += p[2] as u32 * a;
                    sum[3] += a;
                    count += 1;
                }
            }
            let a = sum[3];
            let c = |s: u32| (s + a / 2).checked_div(a).unwrap_or(0) as u8;
            let alpha = (a + count / 2).checked_div(count).unwrap_or(0) as u8;
            out.push([c(sum[0]), c(sum[1]), c(sum[2]), alpha]);
        }
    }
    Some((n, n, out))
}

/// Draws the program's icon into the logical square `at`, at full resolution, in its own
/// colours in both looks.
fn draw_app_icon(bmp: &mut Bitmap, at: Rect, pngs: &[&'static [u8]]) {
    let p = bmp.px_rect(at);
    let Some((n, _, px)) = app_icon_pixels(pngs, p.w.min(p.h).max(1) as u32) else {
        return;
    };
    bmp.with_dark(false, |b| {
        for (i, c) in px.iter().enumerate() {
            let (x, y) = ((i as u32 % n) as i32, (i as u32 / n) as i32);
            b.blend_px(p.x + x, p.y + y, Rgb::new(c[0], c[1], c[2]), c[3]);
        }
    });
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

    /// A symbol with a label and a triangle (the core switcher) is as wide as they are; the
    /// whole of it is one part, and the symbols left of it move.
    #[test]
    fn a_symbol_with_a_label_takes_its_width() {
        let fonts = crate::Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let mut b = bar(FrameStyle::Windows);
        b.icons[0].set_label("oscar", &face);
        b.icons[0].drop_down = true;
        let w = b.icons[0].width();
        assert_eq!(
            w,
            LABEL_PAD + ICON + LABEL_GAP + b.icons[0].label_w + LABEL_GAP + TRIANGLE_W + LABEL_PAD
        );
        assert!(b.icons[0].label_w > face.text_width("osca"));
        let right = 600 - 3 * BUTTON_W - 4;
        assert_eq!(b.part_at(600, right - 1, 10), Some(Part::Icon(0)));
        assert_eq!(b.part_at(600, right - w, 10), Some(Part::Icon(0)), "its left edge");
        assert_eq!(b.part_at(600, right - w - 1, 10), Some(Part::Icon(1)));
        // without a label: a triangle alone, and nothing at all
        b.icons[0].set_label("", &face);
        assert_eq!(b.icons[0].width(), LABEL_PAD + ICON + LABEL_GAP + TRIANGLE_W + LABEL_PAD);
        b.icons[0].drop_down = false;
        assert_eq!(b.icons[0].width(), ICON_W);
        // drawn: the label's pixels right of the symbol
        let mut b = bar(FrameStyle::Windows);
        b.icons[0].set_label("oscar", &face);
        b.icons[0].drop_down = true;
        b.active = true;
        let bg = Rgb::hex(0xFFFFFF);
        let mut bmp = Bitmap::new(600, HEIGHT as u32, bg);
        paint(&mut bmp, Rect::new(0, 0, 600, HEIGHT), &b, bg, &face, &fonts.dialog(true));
        let (_, at) = b.icon_rects(600)[0];
        let label_x = at.x + LABEL_PAD + ICON + LABEL_GAP;
        let inked =
            |x0: i32, x1: i32| (x0..x1).any(|x| (0..HEIGHT).any(|y| bmp.get(x, y) != Some(bg)));
        assert!(inked(label_x, label_x + b.icons[0].label_w), "the label");
        let tri = label_x + b.icons[0].label_w + LABEL_GAP;
        assert!(inked(tri, tri + TRIANGLE_W), "the triangle");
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
