//! The look of the Common Controls 6 theme of Windows 10 and 11 (as Paxon's standard controls
//! appear under Windows 11), drawn without the theme's bitmaps.
//!
//! Colours and sizes are first values; they are to be measured against the reference images.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;
use crate::scale::Scale;

/// Width of a combo box's drop-down button (`SM_CXVSCROLL` at 96 dpi).
pub(crate) const COMBO_BUTTON: i32 = 17;

/// Interaction state of a control.
#[derive(Debug, Clone, Copy, Default)]
pub struct State {
    pub hot: bool,
    pub pressed: bool,
    pub disabled: bool,
    pub focused: bool,
    /// The default button of a dialog.
    pub default: bool,
    /// Check box or radio button with the caption on the left.
    pub left_text: bool,
    /// Check box or radio button with `BS_MULTILINE | BS_TOP`: the
    /// caption wraps, box and text start at the top.
    pub multiline: bool,
}

const ACCENT: Rgb = Rgb::hex(0x0078D4);
const ACCENT_BOTTOM: Rgb = Rgb::hex(0x006BBE);
const ACCENT_DARK: Rgb = Rgb::hex(0x005499);
const BUTTON_FILL: Rgb = Rgb::hex(0xFDFDFD);
const BUTTON_BORDER: Rgb = Rgb::hex(0xD0D0D0);
const BUTTON_BOTTOM: Rgb = Rgb::hex(0xBABABA);
const HOT_FILL: Rgb = Rgb::hex(0xE5F1FB);
const PRESSED_FILL: Rgb = Rgb::hex(0xCCE4F7);
const DISABLED_BORDER: Rgb = Rgb::hex(0xBFBFBF);
const DISABLED_TEXT: Rgb = Rgb::hex(0x838383);
const BOX_FILL: Rgb = Rgb::hex(0xF3F3F3);
const BOX_BORDER: Rgb = Rgb::hex(0x626262);
const CHECKED_FILL: Rgb = Rgb::hex(0x005FB8);
/// The slightly darker ring around the dot of a checked radio button.
const RADIO_DOT_RING: Rgb = Rgb::hex(0x0055A5);
const EDIT_BORDER: Rgb = Rgb::hex(0xECECEC);
const EDIT_BOTTOM: Rgb = Rgb::hex(0x838383);
const GROUP_BORDER: Rgb = Rgb::hex(0xDCDCDC);
const TAB_BORDER: Rgb = Rgb::hex(0xE5E5E5);
/// Fill of the tab pane and the active tab (also the background of tab sheets).
pub const TAB_PANE: Rgb = Rgb::hex(0xF4F4F4);
const TAB_INACTIVE: Rgb = Rgb::hex(0xF3F3F3);
/// Coverage of the border colour in the corner pixels of tabs: outermost, next to it. They are
/// mixed with what lies behind the control (ECECEC and E6E6E6 on BTN_FACE).
const TAB_CORNER_0: u8 = 93;
const TAB_CORNER_1: u8 = 232;
/// The pixel diagonally inside a corner of an inactive tab.
const TAB_CORNER_2: Rgb = Rgb::hex(0xF2F2F2);
const TAB_ACTIVE_CORNER: Rgb = Rgb::hex(0xF7F7F7);
const LIST_BORDER: Rgb = Rgb::hex(0x828790);
const HEADER_DIVIDER: Rgb = Rgb::hex(0xE5E5E5);
const ARROW: Rgb = Rgb::hex(0x606060);

/// The caption without `&` markers.
pub fn strip_accel(caption: &str) -> String {
    parse_accel(caption).0
}

/// The caption without `&` markers and the index (in chars) of the access key, if any.
pub fn parse_accel(caption: &str) -> (String, Option<usize>) {
    let mut out = String::with_capacity(caption.len());
    let mut accel = None;
    let mut chars = caption.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.peek() {
                Some('&') => {
                    out.push('&');
                    chars.next();
                }
                Some(_) => accel = Some(out.chars().count()),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    (out, accel)
}

/// Switches for trying out other renderings. Painting reads nothing from the environment:
/// debug builds read the variables once, release builds always draw as measured.
pub(crate) struct Tuning {
    /// Access keys are underlined; `PAXON_KEYBOARD_CUES=0` hides them.
    pub keyboard_cues: bool,
    /// `PAXON_HINT` (`mono`, `normal`, `light`, `lcd`): hinting other than the smoothing's.
    pub hint: Option<String>,
    /// `PAXON_NATURAL=1`: enlarged text advances by unrounded widths; otherwise rounded, as a
    /// program aware of the display scaling draws its text on Windows.
    pub natural: bool,
}

pub(crate) fn tuning() -> &'static Tuning {
    static TUNING: std::sync::OnceLock<Tuning> = std::sync::OnceLock::new();
    TUNING.get_or_init(|| {
        let var = |name: &str| {
            if cfg!(debug_assertions) { std::env::var(name).ok() } else { None }
        };
        Tuning {
            keyboard_cues: var("PAXON_KEYBOARD_CUES").is_none_or(|v| v != "0"),
            hint: var("PAXON_HINT"),
            natural: var("PAXON_NATURAL").is_some_and(|v| v == "1"),
        }
    })
}

/// Whether access keys are underlined. Paxon's reference system has "Underline access keys"
/// switched on (`SPI_GETKEYBOARDCUES`).
pub(crate) fn keyboard_cues() -> bool {
    tuning().keyboard_cues
}

/// Draws a caption with `&` markers at (`x`, `y`) as `DrawText` does: the access key underlined.
pub fn draw_caption(bmp: &mut Bitmap, x: i32, y: i32, caption: &str, face: &Face, c: Rgb) {
    let (text, accel) = parse_accel(caption);
    face.draw(bmp, x, y, &text, c);
    if let Some(i) = accel.filter(|_| keyboard_cues()) {
        let before: String = text.chars().take(i).collect();
        if let Some(ch) = text.chars().nth(i) {
            let ux = x + face.text_width(&before);
            bmp.hline(
                ux,
                ux + face.text_width(ch.encode_utf8(&mut [0; 4])),
                y + face.ascent() + 1,
                c,
            );
        }
    }
}

/// Width of a caption without its `&` markers.
pub fn caption_width(caption: &str, face: &Face) -> i32 {
    face.text_width(&strip_accel(caption))
}

/// The width a caption covers when drawn at scale `s` (see [`Face::scaled_text_width`]).
pub fn scaled_caption_width(caption: &str, face: &Face, s: Scale) -> i32 {
    face.scaled_text_width(&strip_accel(caption), s)
}

/// A caption centred in `r` (`DT_CENTER | DT_VCENTER | DT_SINGLELINE`), access key underlined.
pub fn caption_centered(bmp: &mut Bitmap, r: Rect, caption: &str, face: &Face, c: Rgb) {
    let w = caption_width(caption, face);
    draw_caption(
        bmp,
        r.x + (r.w - w) / 2,
        r.y + (r.h - face.scaled_height(bmp.scale())) / 2,
        caption,
        face,
        c,
    );
}

pub fn text_color(s: State, normal: Rgb) -> Rgb {
    if s.disabled { DISABLED_TEXT } else { normal }
}

fn stroke(bmp: &mut Bitmap, points: &[(f32, f32)], width: f32, c: Rgb) {
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(points[0].0, points[0].1);
    for p in &points[1..] {
        pb.line_to(p.0, p.1);
    }
    let Some(path) = pb.finish() else { return };
    let stroke = tiny_skia::Stroke { width, ..Default::default() };
    if let Some(outline) = path.stroke(&stroke, 1.0) {
        bmp.fill_path(&outline, c);
    }
}

/// Radius of the rounded corners of Windows 11 buttons (outer edge), measured.
const BUTTON_RADIUS: f32 = 4.0;
/// How much of a radius is added per step of the drawing scale (measured for 200 %).
const RADIUS_SCALE: f32 = 0.5;
/// Radius of the rounded check box (outer edge), measured.
const BOX_RADIUS: f32 = 3.5;

/// A horizontal line of one physical pixel from `x1` to `x2` (logical) in logical row `y`: on
/// its first physical row, or on its last for a bottom edge. Theme parts keep one-pixel lines
/// at every scale, as the theme draws them at the display's resolution.
fn hair_h(bmp: &mut Bitmap, x1: i32, x2: i32, y: i32, bottom: bool, c: Rgb) {
    let py = if bottom { bmp.px_y(y + 1) - 1 } else { bmp.px_y(y) };
    let (px1, px2) = (bmp.px_x(x1), bmp.px_x(x2));
    bmp.fill_rect_px(Rect::new(px1, py, px2 - px1, 1), c);
}

/// A vertical line of one physical pixel in logical column `x` (its last physical column for a
/// right edge) from `y1` to `y2`.
fn hair_v(bmp: &mut Bitmap, x: i32, y1: i32, y2: i32, right: bool, c: Rgb) {
    let px = if right { bmp.px_x(x + 1) - 1 } else { bmp.px_x(x) };
    let (py1, py2) = (bmp.px_y(y1), bmp.px_y(y2));
    bmp.fill_rect_px(Rect::new(px, py1, 1, py2 - py1), c);
}

/// A frame of one physical pixel on the outer edge of `r`.
fn hair_frame(bmp: &mut Bitmap, r: Rect, c: Rgb) {
    if r.is_empty() {
        return;
    }
    hair_h(bmp, r.x, r.right(), r.y, false, c);
    hair_h(bmp, r.x, r.right(), r.bottom() - 1, true, c);
    hair_v(bmp, r.x, r.y, r.bottom(), false, c);
    hair_v(bmp, r.right() - 1, r.y, r.bottom(), true, c);
}

/// A width in physical pixels for one logical pixel of a theme part's border: 1 at 100 %, 1.5
/// at 200 % (check boxes and radio buttons, measured); in between as much, at least 1.
fn box_border(s: Scale) -> f32 {
    match s.whole_factor() {
        Some(1) => 1.0,
        Some(n) => 0.75 * n as f32,
        None => (0.75 * s.factor()).max(1.0),
    }
}

/// A radius in physical pixels for `rad` at 100 %. Theme assets for high DPI do not scale their
/// corners fully (`RADIUS_SCALE`).
fn scaled_radius(rad: f32, s: Scale) -> f32 {
    let steps = match s.whole_factor() {
        Some(n) => (n - 1) as f32,
        None => s.factor() - 1.0,
    };
    rad * (1.0 + steps * RADIUS_SCALE)
}

/// Coverage (0–1) of physical pixel (`px`, `py`) by a rounded rectangle with the edges
/// (`x0`, `y0`, `x1`, `y1`) in physical pixels.
pub(crate) fn rounded_coverage(
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    rad: f32,
    px: i32,
    py: i32,
) -> f32 {
    const N: i32 = 8;
    let rad = rad.max(0.0);
    // A pixel inside the box and within the straight band between the corners, across or
    // down, is covered whole: each sample keeps its x (or y) in the clamp, and its other
    // distance stays short of `rad` by a sixteenth. Only the corners need the samples.
    let (fx, fy) = (px as f32, py as f32);
    if fx >= x0
        && fx + 1.0 <= x1
        && fy >= y0
        && fy + 1.0 <= y1
        && ((fx >= x0 + rad && fx + 1.0 <= x1 - rad) || (fy >= y0 + rad && fy + 1.0 <= y1 - rad))
    {
        return 1.0;
    }
    let mut inside = 0;
    for j in 0..N {
        for i in 0..N {
            let x = px as f32 + (i as f32 + 0.5) / N as f32;
            let y = py as f32 + (j as f32 + 0.5) / N as f32;
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                continue;
            }
            let cx = x.clamp(x0 + rad, x1 - rad);
            let cy = y.clamp(y0 + rad, y1 - rad);
            // plain products: `powi` is not specified to give the same on every system
            let (dx, dy) = (x - cx, y - cy);
            if dx * dx + dy * dy <= rad * rad {
                inside += 1;
            }
        }
    }
    inside as f32 / (N * N) as f32
}

/// Mixes `b` into `a` with coverage `t` (0–1).
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8;
    Rgb::new(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A Windows 11 push button face: 1 px margin, rounded border with a darker bottom edge.
fn button_face(bmp: &mut Bitmap, r: Rect, fill: Rgb, border: Rgb, bottom: Rgb) {
    let s = bmp.scale();
    rounded_frame(bmp, r, 1, scaled_radius(BUTTON_RADIUS, s), 1.0, border, bottom, fill);
}

/// A rounded rectangle inside `b` (logical) less `margin` physical pixels: a border `bw`
/// physical pixels wide (`bottom` on the last row) around `fill`, radius `rad` in physical
/// pixels, anti-aliased over what is already there.
#[allow(clippy::too_many_arguments)]
fn rounded_frame(
    bmp: &mut Bitmap,
    b: Rect,
    margin: i32,
    rad: f32,
    bw: f32,
    border: Rgb,
    bottom: Rgb,
    fill: Rgb,
) {
    let p = bmp.px_rect(b);
    let (x0, y0, x1, y1) = (p.x + margin, p.y + margin, p.right() - margin, p.bottom() - margin);
    let outer = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    let inner = (outer.0 + bw, outer.1 + bw, outer.2 - bw, outer.3 - bw);
    for py in y0..y1 {
        let edge = if (py as f32) + 0.5 >= outer.3 - bw { bottom } else { border };
        for px in x0..x1 {
            let a = rounded_coverage(outer, rad, px, py);
            if a == 0.0 {
                continue;
            }
            bmp.mix_px(px, py, edge, a);
            bmp.mix_px(px, py, fill, rounded_coverage(inner, rad - bw, px, py));
        }
    }
}

/// A downward chevron centred in `r`.
fn chevron_down(bmp: &mut Bitmap, r: Rect, c: Rgb) {
    let (cx, cy) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
    stroke(bmp, &[(cx - 3.5, cy - 1.5), (cx, cy + 2.0), (cx + 3.5, cy - 1.5)], 1.0, c);
}

fn chevron_up(bmp: &mut Bitmap, r: Rect, c: Rgb) {
    let (cx, cy) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
    stroke(bmp, &[(cx - 2.5, cy + 1.0), (cx, cy - 1.5), (cx + 2.5, cy + 1.0)], 1.0, c);
}

/// Text centred in `r` as `DrawText` with `DT_CENTER | DT_VCENTER | DT_SINGLELINE`.
pub fn text_centered(bmp: &mut Bitmap, r: Rect, text: &str, face: &Face, c: Rgb) {
    let w = face.text_width(text);
    face.draw(bmp, r.x + (r.w - w) / 2, r.y + (r.h - face.height()) / 2, text, c);
}

pub fn button(bmp: &mut Bitmap, r: Rect, s: State, caption: &str, face: &Face, text: Rgb) {
    let (fill, border, bottom) = if s.disabled {
        (BUTTON_DISABLED_FILL, BUTTON_DISABLED_BORDER, BUTTON_DISABLED_BORDER)
    } else if s.pressed {
        (PRESSED_FILL, ACCENT_DARK, ACCENT_DARK)
    } else if s.hot {
        (HOT_FILL, ACCENT, ACCENT)
    } else if s.default || s.focused {
        (BUTTON_FILL, ACCENT, ACCENT_BOTTOM)
    } else {
        (BUTTON_FILL, BUTTON_BORDER, BUTTON_BOTTOM)
    };
    button_face(bmp, r, fill, border, bottom);
    caption_centered(bmp, r, caption, face, if s.disabled { BUTTON_DISABLED_TEXT } else { text });
}

/// A disabled push button (measured): nearly the face colour, a faint border, grey text; a
/// disabled drop-down list and up-down look alike.
const BUTTON_DISABLED_FILL: Rgb = Rgb::hex(0xF9F9F9);
const BUTTON_DISABLED_BORDER: Rgb = Rgb::hex(0xE9E9E9);
const BUTTON_DISABLED_TEXT: Rgb = Rgb::hex(0xA0A0A0);

/// Check box state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Unchecked,
    Checked,
    Grayed,
}

const BOX: i32 = 13;

fn box_colors(s: State) -> (Rgb, Rgb, Rgb) {
    // (fill, border, glyph) of an unchecked box or a radio button
    if s.disabled {
        (BOX_FILL, DISABLED_BORDER, DISABLED_BORDER)
    } else if s.pressed {
        (PRESSED_FILL, ACCENT_DARK, ACCENT_DARK)
    } else {
        (BOX_FILL, BOX_BORDER, CHECKED_FILL)
    }
}

/// Check box: the box at the left, vertically centred, then the caption. Windows 11: a rounded
/// box; checked and grayed boxes are filled with the accent colour and carry a white mark.
pub fn checkbox(
    bmp: &mut Bitmap,
    r: Rect,
    check: Check,
    s: State,
    caption: &str,
    face: &Face,
    text: Rgb,
) {
    let b = Rect::new(box_x(r, s), box_y(r, s), BOX, BOX);
    let (fill, border, _) = box_colors(s);
    let rad = BOX_RADIUS;
    match check {
        Check::Unchecked => {
            let sc = bmp.scale();
            rounded_frame(bmp, b, 0, scaled_radius(rad, sc), box_border(sc), border, border, fill)
        }
        Check::Checked | Check::Grayed => {
            let accent = if s.disabled { DISABLED_BORDER } else { CHECKED_FILL };
            let sc = bmp.scale();
            rounded_frame(
                bmp,
                b,
                0,
                scaled_radius(rad, sc),
                box_border(sc),
                accent,
                accent,
                accent,
            );
            if check == Check::Grayed {
                // a dash, its ends half a pixel short
                let y = b.y + 6;
                for x in b.x + 3..b.x + 10 {
                    let a = if x == b.x + 3 || x == b.x + 9 { 16 } else { 191 };
                    bmp.blend(x, y, color::WINDOW, a);
                }
            } else {
                let (x, y) = (b.x as f32, b.y as f32);
                stroke(
                    bmp,
                    &[(x + 3.0, y + 6.5), (x + 5.5, y + 9.0), (x + 10.0, y + 4.0)],
                    1.0,
                    color::WINDOW,
                );
            }
        }
    }
    caption_right_of_box(bmp, r, s, caption, face, text_color(s, text));
}

/// Radio button, Windows 11: a ring around a light disc, or an accent disc with a white dot.
pub fn radio(
    bmp: &mut Bitmap,
    r: Rect,
    checked: bool,
    s: State,
    caption: &str,
    face: &Face,
    text: Rgb,
) {
    // the centre of the box as drawn: between its rounded edges (exactly 6.5 logical pixels in
    // at whole scales)
    let b = bmp.px_rect(Rect::new(box_x(r, s), box_y(r, s), BOX, BOX));
    let (cx, cy) = ((b.x + b.right()) as f32 / 2.0, (b.y + b.bottom()) as f32 / 2.0);
    let (fill, border, _) = box_colors(s);
    let sc = bmp.scale().factor();
    let bw = box_border(bmp.scale());
    if checked {
        let accent = if s.disabled { DISABLED_BORDER } else { CHECKED_FILL };
        fill_disc(bmp, cx, cy, 6.5 * sc, accent);
        fill_disc(bmp, cx, cy, 3.5 * sc, RADIO_DOT_RING);
        fill_disc(bmp, cx, cy, 2.5 * sc, color::WINDOW);
    } else {
        fill_disc(bmp, cx, cy, 6.5 * sc, border);
        fill_disc(bmp, cx, cy, 6.5 * sc - bw, fill);
    }
    caption_right_of_box(bmp, r, s, caption, face, text_color(s, text));
}

/// An anti-aliased disc (8×8 samples per pixel) around the point (`cx`, `cy`) with the radius
/// `rad`, all in physical pixels.
fn fill_disc(bmp: &mut Bitmap, cx: f32, cy: f32, rad: f32, c: Rgb) {
    const N: i32 = 8;
    for py in (cy - rad).floor() as i32..(cy + rad).ceil() as i32 {
        for px in (cx - rad).floor() as i32..(cx + rad).ceil() as i32 {
            let mut inside = 0;
            for j in 0..N {
                for i in 0..N {
                    let x = px as f32 + (i as f32 + 0.5) / N as f32 - cx;
                    let y = py as f32 + (j as f32 + 0.5) / N as f32 - cy;
                    if x * x + y * y <= rad * rad {
                        inside += 1;
                    }
                }
            }
            if inside > 0 {
                bmp.mix_px(px, py, c, inside as f32 / (N * N) as f32);
            }
        }
    }
}

fn box_x(r: Rect, s: State) -> i32 {
    if s.left_text { r.right() - BOX } else { r.x }
}

fn box_y(r: Rect, s: State) -> i32 {
    if s.multiline { r.y + MULTILINE_TOP } else { r.y + (r.h - BOX) / 2 }
}

/// Top margin of the box of a `BS_TOP` button; its text starts at the top (measured).
const MULTILINE_TOP: i32 = 1;

fn caption_right_of_box(bmp: &mut Bitmap, r: Rect, s: State, caption: &str, face: &Face, c: Rgb) {
    let x = if s.left_text { r.x } else { r.x + BOX + 4 };
    if s.multiline {
        let width = r.w - BOX - 4;
        for (i, line) in scaled_wrap_words(caption, width, face, bmp.scale()).iter().enumerate() {
            draw_caption(bmp, x, r.y + i as i32 * face.scaled_height(bmp.scale()), line, face, c);
        }
        return;
    }
    draw_caption(bmp, x, r.y + (r.h - face.scaled_height(bmp.scale())) / 2, caption, face, c);
}

/// Greedy word wrap to `width` pixels as `DrawText` with `DT_WORDBREAK` does; `&` markers
/// do not count.
pub fn wrap_words(text: &str, width: i32, face: &Face) -> Vec<String> {
    scaled_wrap_words(text, width, face, Scale::ONE)
}

/// [`wrap_words`] for a text drawn at scale `s`: a line fits `width` as drawn there.
pub fn scaled_wrap_words(text: &str, width: i32, face: &Face, s: Scale) -> Vec<String> {
    let fits = |t: &str| scaled_caption_width(t, face, s) <= width;
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.trim_end_matches('\r').split(' ') {
            let candidate =
                if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line.is_empty() || fits(&candidate) {
                line = candidate;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
            // a word longer than the line (a path) is broken where the line is full, as
            // Windows' DrawText breaks it, not cut off at the label's edges
            while !fits(&line) {
                let Some(cut) = line
                    .char_indices()
                    .skip(1)
                    .map(|(i, _)| i)
                    .take_while(|&i| fits(&line[..i]))
                    .last()
                    .or_else(|| line.char_indices().nth(1).map(|(i, _)| i))
                else {
                    break;
                };
                let rest = line.split_off(cut);
                lines.push(std::mem::replace(&mut line, rest));
            }
        }
        lines.push(line);
    }
    lines
}

/// Group box: frame from half the text height down, caption on the line.
pub fn groupbox(bmp: &mut Bitmap, r: Rect, caption: &str, face: &Face, text: Rgb, bg: Rgb) {
    // Themed: the frame from half the text height down, the
    // caption rectangle (x = 8) excluded from it, no background.
    // The theme part leaves its last physical row empty: the bottom line lies one physical
    // pixel above the control's bottom edge (measured at 100 % and 200 %). The text height is
    // the one GDI scaling reports (14 for Tahoma 8 at 200 %).
    let _ = bg;
    let th = face.scaled_height(bmp.scale());
    let frame = Rect::new(r.x, r.y + th / 2, r.w, r.h - th / 2);
    let w = if caption.is_empty() { 0 } else { caption_width(caption, face) };
    let gap = Rect::new(r.x + 8, r.y, w, th);
    let p = bmp.px_rect(frame);
    let bottom_py = p.bottom() - 2;
    bmp.fill_rect_px(Rect::new(p.x, p.y, 1, bottom_py + 1 - p.y), GROUP_BORDER);
    bmp.fill_rect_px(Rect::new(p.right() - 1, p.y, 1, bottom_py + 1 - p.y), GROUP_BORDER);
    bmp.fill_rect_px(Rect::new(p.x, bottom_py, p.w, 1), GROUP_BORDER);
    hair_h(bmp, frame.x, gap.x.min(frame.right()), frame.y, false, GROUP_BORDER);
    hair_h(bmp, gap.right(), frame.right(), frame.y, false, GROUP_BORDER);
    if w > 0 {
        draw_caption(bmp, gap.x, r.y, caption, face, text);
    }
}

/// Edit frame and background; returns the text area.
pub fn edit(bmp: &mut Bitmap, r: Rect, s: State, bg: Rgb) -> Rect {
    // Windows 11: a very light rounded border, a dark bottom line unless disabled.
    let bottom = if s.disabled {
        EDIT_BORDER
    } else if s.focused {
        ACCENT
    } else {
        EDIT_BOTTOM
    };
    let behind = fill_behind(bmp, r, bg);
    edit_frame(bmp, r, bottom, if bg == color::WINDOW { EDIT_RING } else { bg }, behind);
    r.inflate(-2, -1)
}

/// Light ring inside the border of an edit with a white background.
const EDIT_RING: Rgb = Rgb::hex(0xFEFEFE);
/// Its right column.
const EDIT_RING_RIGHT: Rgb = Rgb::hex(0xF7F7F7);

/// Fills `r` and returns the colour that was behind its top left corner (what the soft
/// corners of a theme part are mixed with).
fn fill_behind(bmp: &mut Bitmap, r: Rect, c: Rgb) -> Rgb {
    let behind = bmp.get(r.x, r.y).unwrap_or(color::BTN_FACE);
    bmp.fill_rect(r, c);
    behind
}

/// Sets physical pixel (`px`, `py`) to the grey `v` as measured on BTN_FACE, which the theme
/// part draws with coverage `a`: on another background the pixel is mixed accordingly.
fn put_grey(bmp: &mut Bitmap, px: i32, py: i32, v: u8, a: f32, behind: Rgb) {
    let Some(bg) = bmp.get_px(px, py) else { return };
    let bg = if a < 1.0 { behind } else { bg };
    let base = color::BTN_FACE.r() as f32;
    let c = (base + (v as f32 - base) / a).clamp(0.0, 255.0);
    // `bg` is read back as drawn: only the grey is toned when drawing dark
    let [cr, cg, cb] = if bmp.dark() {
        let t = bmp.tone(Rgb::new(c as u8, c as u8, c as u8));
        [t.r(), t.g(), t.b()].map(f32::from)
    } else {
        [c; 3]
    };
    let m = |b: u8, c: f32| (b as f32 * (1.0 - a) + c * a + 0.5) as u8;
    bmp.put_px(px, py, Rgb::new(m(bg.r(), cr), m(bg.g(), cg), m(bg.b(), cb)));
}

/// The border of a Windows 11 edit (`EP_EDITBORDERNOSCROLL`) as measured: a one-pixel outline
/// with soft corners, a `bottom` line, and inside it a ring of `ring` that fills the rest of the
/// two-pixel border (three physical pixels at 200 %). The outline keeps its physical size.
fn edit_frame(bmp: &mut Bitmap, r: Rect, bottom: Rgb, ring: Rgb, behind: Rgb) {
    let Rect { x: x0, y: y0, w, h } = bmp.px_rect(r);
    if w < 4 || h < 4 {
        return;
    }
    let t = bmp.scale().px(2) - 1;
    let (x1, y1) = (x0 + w - 1, y0 + h - 1);
    // the ring, then the client area is left as it is
    bmp.fill_rect_px(Rect::new(x0 + 1, y0 + 1, w - 2, t), ring);
    bmp.fill_rect_px(Rect::new(x0 + 1, y1 - t, w - 2, t), ring);
    bmp.fill_rect_px(Rect::new(x0 + 1, y0 + 1, t, h - 2), ring);
    bmp.fill_rect_px(Rect::new(x1 - t, y0 + 1, t, h - 2), ring);
    if ring == EDIT_RING {
        bmp.fill_rect_px(Rect::new(x1 - 1, y0 + 2, 1, h - 4), EDIT_RING_RIGHT);
    }
    let edge = EDIT_BORDER.r();
    // outline: left, top, right (darker), bottom line
    bmp.fill_rect_px(Rect::new(x0, y0 + 2, 1, h - 4), EDIT_BORDER);
    bmp.fill_rect_px(Rect::new(x0 + 2, y0, w - 4, 1), EDIT_BORDER);
    bmp.fill_rect_px(Rect::new(x1, y0 + 2, 1, h - 4), Rgb::hex(0xE6E6E6));
    bmp.fill_rect_px(Rect::new(x0 + 2, y1, w - 4, 1), bottom);
    const A_CORNER: f32 = 1.0 / 3.0;
    const A_NEXT: f32 = 8.0 / 9.0;
    put_grey(bmp, x0, y0, 0xEF, A_CORNER, behind);
    put_grey(bmp, x0 + 1, y0, edge, A_NEXT, behind);
    put_grey(bmp, x0, y0 + 1, 0xED, A_NEXT, behind);
    put_grey(bmp, x0 + 1, y0 + 1, 0xFA, 1.0, behind);
    put_grey(bmp, x1, y0, 0xE8, A_CORNER, behind);
    put_grey(bmp, x1 - 1, y0, 0xE6, A_NEXT, behind);
    put_grey(bmp, x1, y0 + 1, 0xE6, A_NEXT, behind);
    put_grey(bmp, x1 - 1, y0 + 1, 0xF3, 1.0, behind);
    put_grey(bmp, x0, y1 - 1, edge, A_NEXT, behind);
    put_grey(bmp, x0 + 1, y1 - 1, 0xDD, 1.0, behind);
    put_grey(bmp, x0, y1, 0xEE, A_CORNER, behind);
    put_grey(bmp, x1, y1 - 1, 0xE7, A_NEXT, behind);
    put_grey(bmp, x1 - 1, y1 - 1, 0xDD, 1.0, behind);
    put_grey(bmp, x1, y1, 0xEE, A_CORNER, behind);
    // the ends of the bottom line
    let end = mix(bottom, EDIT_BORDER, 0.14);
    bmp.set_px(x0 + 1, y1, end);
    bmp.set_px(x1 - 1, y1, end);
}

/// One-line text inside an edit area, vertically centred, with Windows' left margin.
pub fn edit_text(bmp: &mut Bitmap, area: Rect, text: &str, face: &Face, c: Rgb) {
    // spaced as the edit control draws it, so the text does not move when the edit gets focus
    bmp.with_clip(area, |b| face.draw_spaced(b, 1, (area.h - face.height()) / 2, text, c));
}

/// Combo box. `list`: a drop-down list (looks like a button), otherwise an edit with an arrow.
#[allow(clippy::too_many_arguments)]
pub fn combobox(
    bmp: &mut Bitmap,
    r: Rect,
    list: bool,
    s: State,
    text: &str,
    face: &Face,
    fg: Rgb,
    bg: Rgb,
) {
    let arrow = Rect::new(r.right() - COMBO_BUTTON, r.y, COMBO_BUTTON, r.h);
    if list {
        let (fill, border, bottom) = if s.disabled {
            (BUTTON_DISABLED_FILL, BUTTON_DISABLED_BORDER, BUTTON_DISABLED_BORDER)
        } else if s.hot || s.focused {
            (HOT_FILL, ACCENT, ACCENT)
        } else {
            (BUTTON_FILL, COMBO_BORDER, COMBO_BOTTOM)
        };
        let behind = fill_behind(bmp, r, fill);
        soft_frame(bmp, r, border, bottom, 0.34, behind);
        let area = Rect::new(r.x + 3, r.y + 1, r.w - 3 - arrow.w, r.h - 2);
        edit_text(bmp, area, text, face, text_color(s, fg));
    } else {
        // Windows 11 draws an editable combo box with an even dark outline and the arrow
        // inside the white field (no button).
        let behind = fill_behind(bmp, r, bg);
        let border = if s.disabled { DISABLED_BORDER } else { COMBO_EDIT_BORDER };
        soft_frame(bmp, r, border, if s.focused { ACCENT } else { border }, 0.34, behind);
        let area = r.inflate(-2, -1);
        edit_text(
            bmp,
            Rect::new(area.x, area.y, area.w - arrow.w + 2, area.h),
            text,
            face,
            text_color(s, fg),
        );
    }
    combo_arrow(bmp, r, if s.disabled { DISABLED_BORDER } else { COMBO_ARROW });
}

const COMBO_BORDER: Rgb = Rgb::hex(0xD2D2D2);
const COMBO_BOTTOM: Rgb = Rgb::hex(0xBCBCBC);
const COMBO_EDIT_BORDER: Rgb = Rgb::hex(0x8D8D8D);
const COMBO_ARROW: Rgb = Rgb::hex(0x474747);

/// A one-physical-pixel frame with softened corners, as Windows 11 draws combo boxes at every
/// scale: the corner pixel has coverage `corner`, its neighbours lighten towards the inside.
fn soft_frame(bmp: &mut Bitmap, r: Rect, border: Rgb, bottom: Rgb, corner: f32, behind: Rgb) {
    let Rect { x: x0, y: y0, w, h } = bmp.px_rect(r);
    if w < 4 || h < 4 {
        return;
    }
    let (x1, y1) = (x0 + w - 1, y0 + h - 1);
    bmp.fill_rect_px(Rect::new(x0 + 2, y0, w - 4, 1), border);
    bmp.fill_rect_px(Rect::new(x0, y0 + 2, 1, h - 4), border);
    bmp.fill_rect_px(Rect::new(x1, y0 + 2, 1, h - 4), border);
    bmp.fill_rect_px(Rect::new(x0 + 2, y1, w - 4, 1), bottom);
    for (cx, cy, dx, dy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] {
        let edge = if dy < 0 { bottom } else { border };
        bmp.put_over(cx, cy, behind, border, corner);
        // next to the corner: the edge, slightly lighter (measured D4 for D2, 94 for 8D)
        bmp.put_over(cx + dx, cy, behind, edge, 0.93);
        bmp.put_over(cx, cy + dy, behind, border, 0.93);
        // diagonally inside: a trace of the edge over the fill
        bmp.mix_px(cx + dx, cy + dy, border, 0.18);
    }
}

/// The drop-down arrow of a combo box: the theme glyph at 100 %, its larger form (drawn in
/// 2×2 blocks) at 200 %. Values are the glyph over white; `ink` replaces its darkest grey.
fn combo_arrow(bmp: &mut Bitmap, r: Rect, ink: Rgb) {
    const SMALL: [&[u8]; 6] = [
        &[0xFA, 0xDF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xDF, 0xFA],
        &[0xF9, 0x6F, 0xCD, 0xFF, 0xFF, 0xFF, 0xFF, 0xCD, 0x6F, 0xF8],
        &[0xFF, 0xF4, 0x6F, 0xCD, 0xFF, 0xFF, 0xCD, 0x6F, 0xF4, 0xFF],
        &[0xFF, 0xFF, 0xF4, 0x6F, 0xCD, 0xCD, 0x6F, 0xF4, 0xFF, 0xFF],
        &[0xFF, 0xFF, 0xFF, 0xF4, 0x6F, 0x6F, 0xF4, 0xFF, 0xFF, 0xFF],
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xF7, 0xF7, 0xFF, 0xFF, 0xFF, 0xFF],
    ];
    const LARGE: [&[u8]; 7] = [
        &[0x70, 0xBA, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xBA, 0x6E],
        &[0xCD, 0x48, 0xBA, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xBA, 0x48, 0xCD],
        &[0xFF, 0xCD, 0x48, 0xB0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xB0, 0x48, 0xCD, 0xFF],
        &[0xFF, 0xFF, 0xCD, 0x47, 0xB0, 0xFF, 0xFF, 0xFF, 0xB0, 0x47, 0xCD, 0xFF, 0xFF],
        &[0xFF, 0xFF, 0xFF, 0xCD, 0x47, 0xB0, 0xFF, 0xB0, 0x47, 0xCD, 0xFF, 0xFF, 0xFF],
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xCD, 0x47, 0x81, 0x47, 0xCD, 0xFF, 0xFF, 0xFF, 0xFF],
        &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xCD, 0x4F, 0xCD, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
    ];
    let top = r.y + (r.h - 6) / 2 + 1;
    // (glyph, its darkest value, cell size and top left in physical pixels)
    let (rows, darkest, cell, px, py): (&[&[u8]], u8, i32, i32, i32) =
        match bmp.scale().whole_factor() {
            Some(1) => (&SMALL, 0x6F, 1, r.right() - 14, top),
            Some(s) => (&LARGE, 0x47, s, (r.right() - 15) * s, top * s + (r.h - 21) / 2),
            // between whole scales the larger glyph in blocks of the whole part of the factor
            // (1 below 200 %), centred in the button's 17 px as at 200 %, one logical pixel
            // below the middle as at 100 %
            None => {
                let cell = (bmp.scale().factor() as i32).max(1);
                let (gw, gh) = (LARGE[0].len() as i32 * cell, LARGE.len() as i32 * cell);
                let (left, right) = (bmp.px_x(r.right() - COMBO_BUTTON), bmp.px_x(r.right()));
                let (y0, y1) = (bmp.px_y(r.y + 1), bmp.px_y(r.bottom() + 1));
                (&LARGE, 0x47, cell, (left + right - gw) / 2, (y0 + y1 - gh) / 2)
            }
        };
    let ink = if ink == COMBO_ARROW { Rgb::new(darkest, darkest, darkest) } else { ink };
    for (j, row) in rows.iter().enumerate() {
        for (i, &v) in row.iter().enumerate().filter(|&(_, &v)| v != 0xFF) {
            let a = ((255 - v) as f32 / (255 - darkest) as f32).min(1.0);
            for by in 0..cell {
                for bx in 0..cell {
                    let (x, y) = (px + i as i32 * cell + bx, py + j as i32 * cell + by);
                    if let Some(b) = bmp.get_px(x, y) {
                        bmp.set_px(x, y, mix(b, ink, a));
                    }
                }
            }
        }
    }
}

/// Up-down control: two buttons above each other.
pub fn updown(bmp: &mut Bitmap, r: Rect, s: State) {
    let half = r.h / 2;
    let up = Rect::new(r.x, r.y, r.w, half);
    let down = Rect::new(r.x, r.y + half, r.w, r.h - half);
    let (fill, border, arrow) = if s.disabled {
        (BUTTON_DISABLED_FILL, BUTTON_DISABLED_BORDER, BUTTON_DISABLED_BORDER)
    } else {
        (BUTTON_FILL, BUTTON_BORDER, ARROW)
    };
    for b in [up, down] {
        bmp.fill_rect(b, fill);
        hair_frame(bmp, b, border);
    }
    chevron_up(bmp, up, arrow);
    chevron_down(bmp, down.inflate(0, -1), arrow);
}

/// Frame of a list view, list box or memo; returns the inside.
pub fn list_frame(bmp: &mut Bitmap, r: Rect, bg: Rgb) -> Rect {
    bmp.fill_rect(r, bg);
    hair_frame(bmp, r, LIST_BORDER);
    r.inflate(-1, -1)
}

/// Height of the header of a report-style list view (Windows 11, measured: 24 px for Tahoma 8).
pub fn header_height(face: &Face) -> i32 {
    face.height() + 11
}

/// `text` as it is shown in `width` pixels (`DT_END_ELLIPSIS`): if it is wider, as many of
/// its chars as fit together with "..." behind them, at least one.
pub fn end_ellipsis<'a>(text: &'a str, width: i32, face: &Face) -> std::borrow::Cow<'a, str> {
    if face.text_width(text) <= width {
        return text.into();
    }
    const DOTS: &str = "...";
    let mut shown = String::with_capacity(text.len() + DOTS.len());
    let mut fits = 0;
    for (n, c) in text.chars().enumerate() {
        shown.truncate(fits);
        shown.push(c);
        shown.push_str(DOTS);
        if n > 0 && face.text_width(&shown) > width {
            break;
        }
        fits += c.len_utf8();
    }
    shown.truncate(fits);
    shown.push_str(DOTS);
    shown.into()
}

/// `text` as it is shown in `width` pixels with `DT_PATH_ELLIPSIS`: if it is wider and has a
/// backslash, "..." replaces as many chars before the last backslash as needed, from its end;
/// the part from the backslash on stays whole even when it does not fit. Without a backslash
/// the text stays as it is (and is cut off at the edge).
pub fn path_ellipsis<'a>(text: &'a str, width: i32, face: &Face) -> std::borrow::Cow<'a, str> {
    let Some(slash) = text.rfind('\\') else { return text.into() };
    if face.text_width(text) <= width {
        return text.into();
    }
    let (head, tail) = text.split_at(slash);
    let mut cut = head.len();
    loop {
        let shown = format!("{}...{tail}", &head[..cut]);
        if cut == 0 || face.text_width(&shown) <= width {
            return shown.into();
        }
        cut = head[..cut].char_indices().next_back().map_or(0, |(i, _)| i);
    }
}

/// Space left and right of the text in a header item and in the cells of the columns after
/// the first.
pub const CELL_PADDING: i32 = 6;

/// Header of a report-style list view; returns its height. `sorted`: the column with the mark
/// of the order at its top edge, as Windows draws it, down when the order is reversed.
pub fn header(
    bmp: &mut Bitmap,
    r: Rect,
    columns: &[(String, i32)],
    sorted: Option<(usize, bool)>,
    face: &Face,
) -> i32 {
    let h = header_height(face);
    bmp.fill_rect(Rect::new(r.x, r.y, r.w, h), color::WINDOW);
    let mut x = r.x;
    for (i, (caption, width)) in columns.iter().enumerate() {
        bmp.with_clip(Rect::new(x, r.y, *width - 1, h), |b| {
            if let Some((_, reversed)) = sorted.filter(|s| s.0 == i) {
                let mark = Rect::new(0, 0, *width - 1, 7);
                let draw = if reversed { chevron_down } else { chevron_up };
                draw(b, mark, color::WINDOW_TEXT)
            }
            let caption = strip_accel(caption);
            let caption = end_ellipsis(&caption, *width - 2 * CELL_PADDING, face);
            face.draw(b, CELL_PADDING, (h - face.height()) / 2, &caption, color::WINDOW_TEXT)
        });
        x += width;
        hair_v(bmp, x - 1, r.y, r.y + h, true, HEADER_DIVIDER);
    }
    h
}

/// Width of a tab (comctl32: text extent plus 6 px padding on each side, at least 42 px).
fn tab_width(caption: &str, face: &Face) -> i32 {
    (caption_width(caption, face) + 12).max(42)
}

/// A tab row with the page frame, as measured on Windows 11. `tabs`: captions; returns the
/// client rectangle of a page.
///
/// Inactive tabs are `tab_height` high from `r.y + 2`, the active one is 2 px larger on the
/// left, right and top. Tab corners are softened by single lighter pixels; the pane has a 2 px
/// light strip at the right and 1 px at the bottom.
pub fn tabs(
    bmp: &mut Bitmap,
    r: Rect,
    tabs: &[String],
    active: usize,
    tab_height: i32,
    face: &Face,
) -> Rect {
    let top = r.y + 2;
    let pane_top = top + tab_height;
    let behind = bmp.get(r.x, r.y).unwrap_or(color::BTN_FACE);
    let corner = |a: u8| {
        let mix =
            |f: u8, b: u8| ((f as u32 * a as u32 + b as u32 * (255 - a as u32) + 127) / 255) as u8;
        Rgb::new(
            mix(TAB_BORDER.r(), behind.r()),
            mix(TAB_BORDER.g(), behind.g()),
            mix(TAB_BORDER.b(), behind.b()),
        )
    };
    let (c0, c1) = (corner(TAB_CORNER_0), corner(TAB_CORNER_1));
    let pane = Rect::new(r.x, pane_top, r.w - 2, r.bottom() - 1 - pane_top);
    bmp.fill_rect(Rect::new(r.right() - 2, pane_top, 2, r.bottom() - pane_top), TAB_INACTIVE);
    bmp.hline(r.x, r.right(), r.bottom() - 1, TAB_INACTIVE);
    bmp.fill_rect(pane, TAB_PANE);
    hair_frame(bmp, pane, TAB_BORDER);
    // Corner pixels are measured at 100 %; at higher scales the corners stay square.
    let corners = bmp.scale().is_one();

    let rects = tab_rects(r, tabs, active, tab_height, face);
    for (i, (item, caption)) in rects.iter().zip(tabs).enumerate() {
        if i == active {
            continue;
        }
        let (l, rt) = (item.x, item.right() - 1);
        bmp.fill_rect(Rect::new(l, top, rt - l, tab_height), TAB_INACTIVE);
        hair_h(bmp, l, rt + 1, top, false, TAB_BORDER);
        hair_v(bmp, rt, top, pane_top, true, TAB_BORDER);
        if corners {
            bmp.set(rt - 1, top, c1);
            bmp.set(rt, top, c0);
            bmp.set(rt - 1, top + 1, TAB_CORNER_2);
            bmp.set(rt, top + 1, c1);
        }
        if i == 0 {
            hair_v(bmp, l, top, pane_top, false, TAB_BORDER);
            if corners {
                bmp.set(l, top, c0);
                bmp.set(l + 1, top, c1);
                bmp.set(l, top + 1, c1);
                bmp.set(l + 1, top + 1, TAB_CORNER_2);
            }
        }
        caption_centered(bmp, item.offset(0, 1), caption, face, color::WINDOW_TEXT);
    }

    if let (Some(&a), Some(caption)) = (rects.get(active), tabs.get(active)) {
        let item = Rect::new(a.x + 2, top, a.w - 4, tab_height);
        let rt = a.right() - 1;
        bmp.fill_rect(a, TAB_PANE);
        hair_h(bmp, a.x, a.right(), a.y, false, TAB_BORDER);
        hair_v(bmp, a.x, a.y, pane_top + 1, false, TAB_BORDER);
        hair_v(bmp, rt, a.y, pane_top + 1, true, TAB_BORDER);
        for (x, inner) in [(a.x, a.x + 1), (rt, rt - 1)].into_iter().filter(|_| corners) {
            bmp.set(x, a.y, c0);
            bmp.set(inner, a.y, c1);
            bmp.set(x, a.y + 1, c1);
            bmp.set(inner, a.y + 1, TAB_ACTIVE_CORNER);
        }
        caption_centered(
            bmp,
            Rect::new(item.x, r.y, item.w, tab_height),
            caption,
            face,
            color::WINDOW_TEXT,
        );
    }
    tab_page_rect(r, tab_height)
}

/// The tabs of a tab row at `r` as `tabs` draws them: inactive tabs `tab_height` high from
/// `r.y + 2`, the active one 2 px larger on the left, right and top and reaching 1 px into the
/// pane.
pub fn tab_rects(
    r: Rect,
    captions: &[String],
    active: usize,
    tab_height: i32,
    face: &Face,
) -> Vec<Rect> {
    let top = r.y + 2;
    let mut x = r.x + 2;
    captions
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let w = tab_width(c, face);
            let item = Rect::new(x, top, w, tab_height);
            x += w;
            if i == active {
                Rect::new(item.x - 2, r.y, item.w + 4, top + tab_height + 1 - r.y)
            } else {
                item
            }
        })
        .collect()
}

/// The focus rectangle on the active tab `a` (as returned by `tab_rects`).
pub fn tab_focus_rect(a: Rect, tab_height: i32) -> Rect {
    Rect::new(a.x + 3, a.y + 2, a.w - 6, tab_height - 1)
}

/// The focus rectangle around the caption of a check box or radio button at `r`.
pub fn check_focus_rect(r: Rect, s: State, caption: &str, face: &Face) -> Rect {
    let x = if s.left_text { r.x } else { r.x + BOX + 4 };
    if s.multiline {
        // around the wrapped lines, from the top as they are drawn
        let lines = wrap_words(caption, r.w - BOX - 4, face);
        let w = lines.iter().map(|l| caption_width(l, face)).max().unwrap_or(0);
        let h = face.height() * lines.len() as i32;
        return Rect::new(x - 1, r.y - 1, w + 2, h + 2).intersect(&r);
    }
    let y = r.y + (r.h - face.height()) / 2;
    Rect::new(x - 1, y - 1, caption_width(caption, face) + 2, face.height() + 2).intersect(&r)
}

/// The focus rectangle inside a push button at `r`.
pub fn button_focus_rect(r: Rect) -> Rect {
    r.inflate(-3, -3)
}

/// Where the pages of a tab control at `r` lie (`TCM_ADJUSTRECT` on Windows 11).
pub fn tab_page_rect(r: Rect, tab_height: i32) -> Rect {
    let pane_top = r.y + 2 + tab_height;
    Rect::new(r.x + 4, pane_top + 4, r.w - 8, r.bottom() - pane_top - 8)
}

/// Raised or sunken one-pixel edge (edges of panels).
pub fn edge(bmp: &mut Bitmap, r: Rect, raised: bool) {
    let (tl, br) = if raised {
        (color::BTN_HIGHLIGHT, color::BTN_SHADOW)
    } else {
        (color::BTN_SHADOW, color::BTN_HIGHLIGHT)
    };
    edge_frame(bmp, r, tl, br);
}

/// The classic sunken 2-px edge of `WS_EX_CLIENTEDGE` windows that are not themed (panels with
/// a single border).
pub fn client_edge(bmp: &mut Bitmap, r: Rect) {
    edge_frame(bmp, r, color::BTN_SHADOW, color::BTN_HIGHLIGHT);
    edge_frame(bmp, r.inflate(-1, -1), color::DK_SHADOW, color::LIGHT);
}

/// A frame of 3D edge colours, top left `tl`, bottom right `br`; drawing dark, in their dark
/// edge colours (`color::dark_edge`).
fn edge_frame(bmp: &mut Bitmap, r: Rect, tl: Rgb, br: Rgb) {
    if bmp.dark() {
        let (tl, br) = (color::dark_edge(tl), color::dark_edge(br));
        bmp.with_dark(false, |b| b.frame2(r, tl, br));
    } else {
        bmp.frame2(r, tl, br);
    }
}

/// The top of a chart's scale: the least round number (1, 2 or 5 times a power of ten) not
/// below `v`.
pub fn chart_top(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        return 1.0;
    }
    let mut p = 1.0;
    while p * 10.0 <= v {
        p *= 10.0;
    }
    while p > v {
        p /= 10.0;
    }
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|&t| t >= v).unwrap_or(10.0 * p)
}

/// A chart (`widget::Chart`): a sunken frame in the window colour, the caption top left, the
/// top of the scale top right, a grid line at half the height, and the series as step lines
/// or filled columns, the newest sample at the right edge.
pub fn chart(bmp: &mut Bitmap, r: Rect, c: &crate::widget::Chart, face: &Face) {
    bmp.fill_rect(r, color::WINDOW);
    bmp.frame2(r, color::BTN_SHADOW, color::BTN_HIGHLIGHT);
    let inner = r.inflate(-1, -1);
    let th = face.height() + 2;
    let plot = Rect::new(inner.x + 1, inner.y + th, inner.w - 2, inner.h - th - 1);
    if plot.w <= 0 || plot.h <= 1 {
        return;
    }
    let span = c.span.max(1);
    let shown =
        |s: &crate::widget::Series| s.values[s.values.len().saturating_sub(span)..].to_vec();
    let largest = c.series.iter().flat_map(shown).fold(0.0f64, f64::max);
    let top = chart_top(largest.max(c.min_top));
    let mid = plot.y + plot.h / 2;
    bmp.hline(plot.x, plot.right(), mid, GRID);
    bmp.hline(plot.x, plot.right(), plot.y, GRID);
    let mut lx = inner.x + 3;
    lx = face.draw(bmp, lx, inner.y + 1, &c.caption, color::WINDOW_TEXT) + 8;
    // the legend: a square in the colour of each series and its name
    let square = (face.height() / 2).max(4);
    for s in c.series.iter().filter(|s| !s.name.is_empty()) {
        let sy = inner.y + 1 + (face.height() - square) / 2;
        bmp.fill_rect(Rect::new(lx, sy, square, square), s.color);
        lx = face.draw(bmp, lx + square + 3, inner.y + 1, &s.name, color::BTN_SHADOW) + 8;
    }
    let scale = format!("{} {}", number(top), c.unit);
    let w = face.text_width(&scale);
    face.draw(bmp, inner.right() - 3 - w, inner.y + 1, &scale, color::BTN_SHADOW);
    // sample i of n (the last at the right edge) covers x(i)..x(i + 1)
    let x = |i: usize, n: usize| plot.x + (plot.w as usize * (span + i - n) / span) as i32;
    let y = |v: f64| {
        plot.bottom() - 1 - ((v / top).clamp(0.0, 1.0) * (plot.h - 1) as f64).round() as i32
    };
    for s in &c.series {
        let values = shown(s);
        let n = values.len();
        let mut last: Option<i32> = None;
        for (i, &v) in values.iter().enumerate() {
            let (x0, x1, y1) = (x(i, n), x(i + 1, n), y(v));
            if s.filled {
                bmp.fill_rect(Rect::new(x0, y1, (x1 - x0).max(1), plot.bottom() - y1), s.color);
            } else {
                if let Some(y0) = last {
                    bmp.vline(x0, y0.min(y1), y0.max(y1) + 1, s.color);
                }
                bmp.hline(x0, x1.max(x0 + 1), y1, s.color);
            }
            last = Some(y1);
        }
    }
}

/// The grid lines of a chart.
const GRID: Rgb = Rgb::hex(0xE0E0E0);

/// A number for a chart's scale: without decimals from 1 on ("2000"), else as few as needed
/// ("0.5").
fn number(v: f64) -> String {
    if v >= 1.0 { format!("{v:.0}") } else { format!("{v}") }
}

/// Horizontal progress bar: frame, bar, percentage.
#[allow(clippy::too_many_arguments)]
pub fn gauge(
    bmp: &mut Bitmap,
    r: Rect,
    percent: i32,
    fore: Rgb,
    back: Rgb,
    border: bool,
    show_text: bool,
    face: &Face,
) {
    bmp.fill_rect(r, back);
    let inner = if border {
        bmp.frame(r, color::WINDOW_TEXT);
        r.inflate(-1, -1)
    } else {
        r
    };
    // TGauge keeps its progress within its limits: never "150%"
    let percent = percent.clamp(0, 100);
    let w = inner.w * percent / 100;
    bmp.fill_rect(Rect::new(inner.x, inner.y, w, inner.h), fore);
    if show_text {
        text_centered(bmp, inner, &format!("{percent}%"), face, color::WINDOW_TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::{Chart, Series};

    /// The focus rectangle of a check box with wrapped text lies around its lines, from the
    /// top, as wide as the longest.
    #[test]
    fn a_wrapped_check_box_has_its_focus_around_the_lines() {
        let fonts = crate::Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let caption = "Öffentliche Schlüssel automatisch zum Schlüsselring hinzufügen";
        let r = Rect::new(12, 18, 217, 33);
        let s = State { multiline: true, ..Default::default() };
        let lines = wrap_words(caption, r.w - BOX - 4, &face);
        assert_eq!(lines.len(), 2);
        let widest = lines.iter().map(|l| caption_width(l, &face)).max().unwrap();
        let f = check_focus_rect(r, s, caption, &face);
        assert_eq!((f.x, f.y), (r.x + BOX + 3, r.y));
        assert_eq!((f.w, f.h), (widest + 2, 2 * face.height() + 1));
        assert!(f.w < caption_width(caption, &face));
    }

    /// A word longer than the line (the path in the message that the core is missing) is
    /// broken where the line is full, not cut off; the words around it wrap as before.
    #[test]
    fn a_word_longer_than_the_line_is_broken() {
        let fonts = crate::Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let path = r"C:\Users\someone\AppData\Local\Temp\a\long\folder\nocore\paxon-core.exe";
        let text = format!("Paxon cannot start or reach its core ({path} is missing).");
        let width = 200;
        let lines = wrap_words(&text, width, &face);
        assert!(lines.iter().all(|l| caption_width(l, &face) <= width), "{lines:?}");
        assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""), "nothing lost");
        assert!(lines.len() >= 3, "{lines:?}");
        // the words before the path stay whole
        assert!(lines[0].starts_with("Paxon cannot"), "{lines:?}");
        // a line narrower than one character: one character each, and an end
        let narrow = wrap_words("abc", 1, &face);
        assert_eq!(narrow, ["a", "b", "c"]);
    }

    #[test]
    fn the_top_of_a_chart_is_a_round_number() {
        let tops: Vec<f64> =
            [0.0, 0.3, 1.0, 1.5, 7.0, 120.0, 4999.0, f64::NAN].into_iter().map(chart_top).collect();
        assert_eq!(tops, [1.0, 0.5, 1.0, 2.0, 10.0, 200.0, 5000.0, 1.0]);
        assert_eq!((number(5000.0), number(0.5)), ("5000".to_string(), "0.5".to_string()));
    }

    /// The newest sample at the right edge, a filled series from the bottom up to its value,
    /// a line at its value.
    #[test]
    fn a_chart_draws_its_series_from_the_right() {
        let Some(fonts) = crate::console::tests::fonts() else { return };
        let face = fonts.dialog(false);
        let (fill, line) = (Rgb::hex(0x2E9E4F), Rgb::hex(0x2F6FD0));
        let c = Chart {
            caption: "Durchsatz".into(),
            series: vec![
                Series {
                    name: "rx".into(),
                    color: fill,
                    values: vec![0.0, 50.0, 100.0],
                    filled: true,
                },
                Series {
                    name: "tx".into(),
                    color: line,
                    values: vec![20.0, 20.0, 20.0],
                    filled: false,
                },
            ],
            span: 100,
            min_top: 10.0,
            unit: "B/s".into(),
        };
        let r = Rect::new(0, 0, 202, 80);
        let mut b = Bitmap::new(202, 80, color::BTN_FACE);
        chart(&mut b, r, &c, &face);
        // the plot: 200 px for 100 samples, 2 px each, the last at the right edge
        let th = face.height() + 2;
        let plot = Rect::new(2, 1 + th, 198, 80 - 2 - th - 1);
        let bottom = plot.bottom() - 1;
        assert_eq!(b.get(plot.right() - 1, bottom), Some(fill), "the newest sample");
        assert_eq!(b.get(plot.right() - 1, plot.y + 1), Some(fill), "100 of 100: full height");
        assert_eq!(b.get(plot.right() - 7, bottom - 1), Some(color::WINDOW), "before the first");
        let y20 = bottom - ((plot.h - 1) as f64 * 0.2).round() as i32;
        assert_eq!(b.get(plot.right() - 5, y20), Some(line), "tx 20 of 100");
    }
}
