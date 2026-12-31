//! Fonts: TrueType outlines (hinted, smoothed as the system smooths text, see
//! [`crate::smoothing`]) and Windows bitmap fonts, behind one interface.
//!
//! TrueType text is rendered by our own code on every system, so the same font file and
//! smoothing give the same pixels on Windows, macOS and Linux. Dialogs and menus are drawn in
//! Segoe UI 9 ([`DIALOG_FONT`]): the system's (Windows), else the built-in Selawik, which has
//! its metrics.

use crate::bitmap::Bitmap;
use crate::color::Rgb;
use crate::fon::BitmapFont;
use crate::images::Assets;
use crate::scale::Scale;
use crate::smoothing::{self, Gamma, Smoothing};
use skrifa::outline::{
    DrawSettings, Engine, HintingInstance, HintingOptions, OutlinePen, SmoothMode, Target,
};
use skrifa::prelude::*;
use skrifa::raw::TableProvider;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A glyph rendered as coverage values (0–255).
struct GlyphImage {
    left: i32,
    /// Top row relative to the baseline (negative is above).
    top: i32,
    width: i32,
    height: i32,
    /// Row by row; per pixel one value, or with subpixel smoothing three (red, green, blue).
    coverage: Vec<u8>,
    /// Values per pixel in `coverage`: 1 or 3.
    channels: usize,
    advance: i32,
    /// The unrounded advance (used when drawing with natural widths).
    advance_f: f32,
}

impl GlyphImage {
    /// Drops the empty columns at the left and right (the filter's room of subpixel smoothing),
    /// so the glyph reaches only as far as it draws.
    fn trim_columns(&mut self) {
        let (w, ch) = (self.width as usize, self.channels);
        let used = |x: usize| {
            (0..self.height as usize).any(|y| {
                let i = (y * w + x) * ch;
                self.coverage[i..i + ch].iter().any(|&c| c != 0)
            })
        };
        let Some(first) = (0..w).find(|&x| used(x)) else {
            self.width = 0;
            self.height = 0;
            self.coverage.clear();
            return;
        };
        let last = (0..w).rfind(|&x| used(x)).unwrap_or(first);
        if first == 0 && last == w - 1 {
            return;
        }
        let keep = last + 1 - first;
        self.coverage = self
            .coverage
            .chunks_exact(w * ch)
            .flat_map(|row| row[first * ch..(last + 1) * ch].iter().copied())
            .collect();
        self.left += first as i32;
        self.width = keep as i32;
    }
}

/// A TrueType font at one pixel size.
pub struct OutlineFont {
    data: Rc<Vec<u8>>,
    ppem: f32,
    hinting: Option<HintingInstance>,
    /// Glyphs advance by their unrounded widths (GDI scaling draws enlarged text so).
    natural: bool,
    pub ascent: i32,
    pub descent: i32,
    /// Space a console adds above and below the cell (see [`Face::leading`]).
    leading: (i32, i32),
    /// How its glyphs are smoothed: the program's setting when it was made.
    smoothing: Smoothing,
    /// The gamma subpixel glyphs are mixed in.
    gamma: &'static Gamma,
    /// Where the characters the font lacks are taken from (unhinted, at the same size).
    fallback: Option<Rc<Vec<u8>>>,
    /// Glyphs advance by their design widths rounded, not by the auto-hinter's (Selawik, which
    /// has no hinting instructions: so it is as wide as Segoe UI with its hdmx table).
    design_advances: bool,
    cache: RefCell<HashMap<char, Rc<GlyphImage>>>,
}

impl OutlineFont {
    /// `height`: negative = character height (pixels per em), positive = cell height.
    pub fn new(data: Rc<Vec<u8>>, height: i32) -> Result<Self, skrifa::raw::ReadError> {
        Self::sized(data, height as f32, SmoothMode::Light.into())
    }

    /// As `new` with a height in fractions of a pixel (a font height scaled to 125 %): the
    /// size in pixels per em is that fraction, or for a cell height rounded as `new` rounds.
    /// `grey`: how it is hinted when smoothed in grey.
    fn sized(data: Rc<Vec<u8>>, height: f32, grey: Target) -> Result<Self, skrifa::raw::ReadError> {
        let font = FontRef::new(&data)?;
        let upem = font.head()?.units_per_em() as f32;
        let (win_ascent, win_descent) = match font.os2() {
            Ok(os2) => (os2.us_win_ascent() as f32, os2.us_win_descent() as f32),
            Err(_) => {
                let hhea = font.hhea()?;
                (hhea.ascender().to_i16() as f32, -hhea.descender().to_i16() as f32)
            }
        };
        let ppem = if height < 0.0 {
            -height
        } else {
            (height * upem / (win_ascent + win_descent)).round()
        };
        let outlines = font.outline_glyphs();
        // Drawn as the system smooths text (`smoothing`) and hinted as GDI hints for it: for
        // ClearType (subpixel) as the ClearType interpreter does (stems kept where the outline
        // has them across, so the glyphs sit in their advances as on Windows), in grey likewise
        // only in height (the instructions for bilevel rendering move stems to whole pixels
        // across, away from their room, and make those of one word unequally strong; so does the
        // auto-hinter with a font without instructions: at 150 % Selawik's m had 3 pixels on its
        // right instead of 1.3) but for the console font, whose letters keep to their cells
        // so; without smoothing for bilevel rendering. `PAXON_HINT` tries other hinting (debug
        // builds, `tuning`).
        let smoothing = smoothing::get();
        let target: Target = match crate::tuning::tuning().hint.as_deref() {
            Some("normal") => SmoothMode::Normal.into(),
            Some("light") => SmoothMode::Light.into(),
            Some("lcd") => SmoothMode::Lcd.into(),
            Some("mono") => Target::Mono,
            _ => match smoothing {
                Smoothing::Subpixel { .. } => SmoothMode::Lcd.into(),
                Smoothing::Gray => grey,
                Smoothing::Mono => Target::Mono,
            },
        };
        let options = HintingOptions { engine: Engine::AutoFallback, target };
        let hinting =
            HintingInstance::new(&outlines, Size::new(ppem), LocationRef::default(), options).ok();
        // GDI: tmAscent and tmDescent are the rounded Windows metrics.
        let ascent = (win_ascent * ppem / upem).round() as i32;
        let descent = (win_descent * ppem / upem).round() as i32;
        Ok(OutlineFont {
            data,
            ppem,
            hinting,
            natural: false,
            ascent,
            descent,
            leading: (0, 0),
            smoothing,
            gamma: Gamma::of(match smoothing {
                Smoothing::Subpixel { gamma, .. } => gamma,
                _ => 1000,
            }),
            fallback: None,
            design_advances: false,
            cache: RefCell::default(),
        })
    }

    pub fn height(&self) -> i32 {
        self.ascent + self.descent
    }

    fn glyph(&self, c: char) -> Rc<GlyphImage> {
        if let Some(g) = self.cache.borrow().get(&c) {
            return g.clone();
        }
        let g = Rc::new(self.render(c));
        self.cache.borrow_mut().insert(c, g.clone());
        g
    }

    fn render(&self, c: char) -> GlyphImage {
        let own = FontRef::new(&self.data).expect("checked in new");
        let own_glyph = own.charmap().map(c).is_some();
        // a character the font lacks: a no-break space as a space, others from the fallback
        let (font, gid, hinting) = match own.charmap().map(c) {
            Some(gid) => (own, gid, self.hinting.as_ref()),
            None if c == '\u{a0}' => {
                let space = own.charmap().map(' ').unwrap_or_default();
                (own, space, self.hinting.as_ref())
            }
            None => match self
                .fallback
                .as_deref()
                .and_then(|d| FontRef::new(d).ok())
                .and_then(|f| Some((f.charmap().map(c)?, f)))
            {
                Some((gid, f)) => (f, gid, None),
                None => (own, GlyphId::default(), self.hinting.as_ref()),
            },
        };
        let outlines = font.outline_glyphs();
        let subpixel = matches!(self.smoothing, Smoothing::Subpixel { .. });
        // subpixel smoothing samples three times as finely across
        let sx = if subpixel { 3.0 } else { 1.0 };
        let mut pen = Pen { b: tiny_skia::PathBuilder::new(), sx };
        let linear = font
            .glyph_metrics(Size::new(self.ppem), LocationRef::default())
            .advance_width(gid)
            .unwrap_or(0.0);
        let mut advance = linear;
        if let Some(glyph) = outlines.get(gid) {
            let drawn = match hinting {
                Some(h) => glyph.draw(DrawSettings::hinted(h, false), &mut pen),
                None => glyph.draw(
                    DrawSettings::unhinted(Size::new(self.ppem), LocationRef::default()),
                    &mut pen,
                ),
            };
            if let Ok(m) = drawn
                && let Some(a) = m.advance_width
                && !self.design_advances
            {
                advance = a;
            }
        }
        // GDI keeps the advances of bilevel rendering: the hdmx table where present (it has
        // whole sizes only).
        let hdmx = font
            .hdmx()
            .ok()
            .filter(|_| self.ppem.fract() == 0.0)
            .and_then(|t| t.record_for_size(self.ppem as u8))
            .and_then(|r| r.widths().get(gid.to_u32() as usize).copied());
        let advance = hdmx.map(i32::from).unwrap_or(advance.round() as i32);
        let advance_f = if self.natural { linear } else { advance as f32 };
        let empty = GlyphImage {
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            coverage: Vec::new(),
            channels: 1,
            advance,
            advance_f,
        };
        let Some(mut path) = pen.b.finish() else { return empty };
        if self.design_advances && own_glyph {
            let units = misplaced(&font, gid).unwrap_or(0) as f32;
            let upem = font.head().map_or(2048.0, |h| h.units_per_em() as f32);
            let dx = (units * self.ppem / upem).round();
            if dx != 0.0 {
                let back = tiny_skia::Transform::from_translate(dx * sx, 0.0);
                path = path.transform(back).expect("a finite translation");
            }
        }
        let b = path.bounds();
        // whole pixels; with subpixel smoothing two samples more on each side for the filter
        let room = if subpixel { 2.0 } else { 0.0 };
        let left = ((b.left() - room) / sx).floor() as i32;
        let right = ((b.right() + room) / sx).ceil() as i32;
        let top = b.top().floor() as i32;
        let (w, h) = (right - left, b.bottom().ceil() as i32 - top);
        if w <= 0 || h <= 0 {
            return empty;
        }
        let samples = (w as f32 * sx) as u32;
        let Some(mut mask) = tiny_skia::Mask::new(samples, h as u32) else { return empty };
        let t = tiny_skia::Transform::from_translate(-left as f32 * sx, -top as f32);
        // without smoothing: no antialiasing, the pixels whose centre the outline covers
        mask.fill_path(&path, tiny_skia::FillRule::Winding, self.smoothing != Smoothing::Mono, t);
        let (coverage, channels) = match self.smoothing {
            Smoothing::Subpixel { bgr, .. } => {
                let rows = mask.data().chunks_exact(samples as usize);
                let px = rows.flat_map(|row| smoothing::filter_row(row, bgr));
                (px.flatten().collect(), 3)
            }
            _ => (mask.data().to_vec(), 1),
        };
        let mut g =
            GlyphImage { left, top, width: w, height: h, coverage, channels, advance, advance_f };
        if subpixel {
            g.trim_columns();
        }
        g
    }

    pub fn text_width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.glyph(c).advance).sum()
    }

    /// Development aid: (char, linear advance, hinted advance, hdmx advance) per character.
    pub fn debug_advances(&self, text: &str) -> Vec<(char, f32, Option<f32>, Option<u8>)> {
        let font = FontRef::new(&self.data).expect("checked in new");
        let outlines = font.outline_glyphs();
        let gm = font.glyph_metrics(Size::new(self.ppem), LocationRef::default());
        text.chars()
            .map(|c| {
                let gid = font.charmap().map(c).unwrap_or_default();
                let mut pen = Pen { b: tiny_skia::PathBuilder::new(), sx: 1.0 };
                let hinted = self.hinting.as_ref().and_then(|h| {
                    outlines
                        .get(gid)?
                        .draw(DrawSettings::hinted(h, false), &mut pen)
                        .ok()?
                        .advance_width
                });
                let hdmx = font
                    .hdmx()
                    .ok()
                    .and_then(|t| t.record_for_size(self.ppem as u8))
                    .and_then(|r| r.widths().get(gid.to_u32() as usize).copied());
                (c, gm.advance_width(gid).unwrap_or(0.0), hinted, hdmx)
            })
            .collect()
    }

    /// Draws `text` with the top of its cell at physical pixel (`x`, `y`); returns the x after
    /// the text.
    pub fn draw_px(&self, bmp: &mut Bitmap, x: i32, y: i32, text: &str, color: Rgb) -> i32 {
        let base = y + self.ascent;
        let mut pen = x as f32;
        for c in text.chars() {
            let g = self.glyph(c);
            let x = pen.round() as i32;
            for gy in 0..g.height {
                for gx in 0..g.width {
                    let (px, py) = (x + g.left + gx, base + g.top + gy);
                    let i = (gy * g.width + gx) as usize * g.channels;
                    if g.channels == 3 {
                        let cov = [g.coverage[i], g.coverage[i + 1], g.coverage[i + 2]];
                        bmp.blend_px_rgb(px, py, color, cov, self.gamma);
                    } else {
                        bmp.blend_px(px, py, color, g.coverage[i]);
                    }
                }
            }
            pen += g.advance_f;
        }

        pen.round() as i32
    }
}

/// How far left of its place a glyph is drawn, in font units: an outline is moved so that the
/// left edge its header names lies at the left side bearing, and Selawik's „ names the edge of
/// its second mark. (The font is not to be modified.)
fn misplaced(font: &FontRef, gid: GlyphId) -> Option<i32> {
    let glyph = font.loca(None).ok()?.get_glyf(gid, &font.glyf().ok()?).ok()??;
    let bearing = font.hmtx().ok()?.side_bearing(gid)?;
    Some(i32::from(glyph.x_min()) - i32::from(bearing))
}

/// Collects a glyph outline as a path: x scaled by `sx` (samples per pixel), y downwards.
struct Pen {
    b: tiny_skia::PathBuilder,
    sx: f32,
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(x * self.sx, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(x * self.sx, -y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.b.quad_to(cx * self.sx, -cy, x * self.sx, -y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.b.cubic_to(cx0 * self.sx, -cy0, cx1 * self.sx, -cy1, x * self.sx, -y);
    }
    fn close(&mut self) {
        self.b.close();
    }
}

/// A font ready for drawing. Metrics are logical (96 dpi); an outline font and Paxon.ttf carry
/// a second instance at the drawing scale, as GDI scaling draws text with a larger font (for
/// Paxon.ttf the strike of twice the size, not the strike of the size doubled).
#[derive(Clone)]
pub enum Face {
    Outline(Rc<OutlineFont>, Option<Rc<OutlineFont>>),
    /// The font, a whole number it is enlarged by, the font at the drawing scale.
    Bitmap(Rc<BitmapFont>, u32, Option<Rc<BitmapFont>>),
}

impl Face {
    pub fn height(&self) -> i32 {
        match self {
            Face::Outline(f, _) => f.height(),
            Face::Bitmap(f, s, _) => (f.height * s) as i32,
        }
    }

    /// The cell height a program sees at drawing scale `s` under GDI scaling: the scaled font's
    /// height in logical pixels, rounded up (13 at 100 %, 14 for Tahoma 8 at 200 %).
    pub fn scaled_height(&self, s: Scale) -> i32 {
        match self {
            Face::Outline(_, Some(big)) if !s.is_one() => s.logical_ceil(big.height()),
            _ => self.height(),
        }
    }

    /// Space a console adds to the line above and below the cell (a console line is as
    /// high as the font: Paxon.ttf has a pixel more on each side at 12 px; the modern console
    /// font has less, see `MODERN`).
    pub fn leading(&self) -> (i32, i32) {
        match self {
            Face::Outline(f, _) => f.leading,
            Face::Bitmap(f, s, _) => ((f.leading.0 * s) as i32, (f.leading.1 * s) as i32),
        }
    }

    pub fn ascent(&self) -> i32 {
        match self {
            Face::Outline(f, _) => f.ascent,
            Face::Bitmap(f, s, _) => (f.ascent * s) as i32,
        }
    }

    pub fn text_width(&self, text: &str) -> i32 {
        match self {
            Face::Outline(f, _) => f.text_width(text),
            Face::Bitmap(f, s, _) => f.text_width(text, *s),
        }
    }

    /// The width `text` covers when drawn at scale `s`, in logical pixels rounded up: a
    /// TrueType face draws with the scaled instance, whose hinted advances can add up to more
    /// than the logical width times the scale (bitmap faces keep the logical cells).
    pub fn scaled_text_width(&self, text: &str, s: Scale) -> i32 {
        match self {
            Face::Outline(f, Some(big)) if !s.is_one() => {
                s.logical_ceil(big.text_width(text)).max(f.text_width(text))
            }
            _ => self.text_width(text),
        }
    }

    /// Whether `draw` keeps `c` in a cell `cw` wide on a bitmap of drawing scale `scale`: the
    /// pen moves on by exactly `cw` and no pixel left or right of the cell is touched. A text
    /// made of such characters draws the same in one `draw` as one character after the other
    /// at multiples of `cw`, and fills of other cells do not touch its pixels.
    pub fn fits_cell(&self, c: char, cw: i32, scale: Scale) -> bool {
        match self {
            Face::Outline(f, big) => {
                // as `draw`: physical positions, the big instance's advances when it is used;
                // at a fractional scale only where every cell is equally wide, a whole number
                // of physical pixels (else a text's pen runs apart from the rounded cell edges)
                let font = big.as_ref().filter(|_| !scale.is_one()).unwrap_or(f);
                let g = font.glyph(c);
                let cell = scale.min_len(cw);
                (cw as i64 * scale.dpi() as i64) % 96 == 0
                    && g.advance_f == cell as f32
                    && (g.width == 0 || (g.left >= 0 && g.left + g.width <= cell))
            }
            Face::Bitmap(f, s, Some(big)) if !scale.is_one() => {
                // each glyph is drawn at its cell's left edge (`draw`): it must keep to the
                // narrowest the cell can be
                (f.glyph(c).width * s) as i32 == cw
                    && big.glyph(c).width as i32 <= scale.min_len(cw)
            }
            Face::Bitmap(f, s, _) => (f.glyph(c).width * s) as i32 == cw,
        }
    }

    /// [`Face::draw`] with each character where the logical advances put it, as an edit
    /// control places its caret (as under GDI scaling); the same as `draw` at 100 %.
    pub fn draw_spaced(&self, bmp: &mut Bitmap, x: i32, y: i32, text: &str, color: Rgb) -> i32 {
        if bmp.scale().is_one() {
            return self.draw(bmp, x, y, text, color);
        }
        let mut x = x;
        for c in text.chars() {
            let mut b = [0; 4];
            let s = c.encode_utf8(&mut b);
            self.draw(bmp, x, y, s, color);
            x += self.text_width(s);
        }
        x
    }

    /// Draws `text` with the top of its cell at `y`; returns the x after the text.
    pub fn draw(&self, bmp: &mut Bitmap, x: i32, y: i32, text: &str, color: Rgb) -> i32 {
        match self {
            Face::Outline(f, big) => {
                let font = big.as_ref().filter(|_| !bmp.scale().is_one()).unwrap_or(f);
                font.draw_px(bmp, bmp.px_x(x), bmp.px_y(y), text, color);
                x + f.text_width(text)
            }
            Face::Bitmap(f, s, Some(big)) if !bmp.scale().is_one() => {
                // each cell where the logical font has it; the glyphs as far below the top of
                // the line as in the big font
                let lead = (f.leading.0 * s) as i32;
                let py = bmp.px_y(y - lead) + big.leading.0 as i32;
                let mut x = x;
                for c in text.chars() {
                    let mut b = [0; 4];
                    big.draw_px(bmp, bmp.px_x(x), py, c.encode_utf8(&mut b), color);
                    x += f.text_width(c.encode_utf8(&mut b), *s);
                }
                x
            }
            Face::Bitmap(f, s, _) => f.draw(bmp, x, y, text, color, None, *s),
        }
    }
}

/// Where a font name comes from.
enum Source {
    TrueType {
        regular: &'static str,
        bold: &'static str,
    },
    Bitmap(&'static str),
    /// A system bitmap font file; Paxon's 8x12 font if it is missing.
    FonFile(&'static str),
    /// The modern console font, built in.
    Modern,
}

/// The modern console font "Paxon Modern", built in: IBM Plex Mono Medium (SIL Open Font
/// License 1.1, the license in `resources/fonts`) whose characters map to the alternate glyphs
/// of four of its stylistic sets, ss02 the single-storey g, ss05 the ß with an x-height
/// joint, ss06 the # with upright strokes, ss08 the l with a tail; renamed, as the license
/// reserves the name "Plex". The same file as Delphi Paxon's (made there by
/// `Tools/MakeModernTtf.py`), whose GDI applies no stylistic sets.
const MODERN: (&str, &[u8]) =
    ("PaxonModern.ttf", include_bytes!("../../../resources/fonts/PaxonModern.ttf"));
/// The advance of its characters in em.
const MODERN_ADVANCE: f32 = 0.6;

/// Selawik, Microsoft's free stand-in for Segoe UI with its metrics (SIL Open Font License
/// 1.1 with the reserved name "Selawik", the license in `resources/fonts`), built in for the
/// systems without Segoe UI. Version 1.01 has Latin only: the characters it lacks (other
/// scripts in what users type) are drawn in Paxon Modern, a no-break space as a space.
const SELAWIK: [(&str, &[u8]); 2] = [
    ("Selawik.ttf", include_bytes!("../../../resources/fonts/Selawik.ttf")),
    ("Selawik-Bold.ttf", include_bytes!("../../../resources/fonts/Selawik-Bold.ttf")),
];

fn source(name: &str) -> Source {
    match name.to_ascii_lowercase().as_str() {
        "courier new" => Source::TrueType { regular: "cour.ttf", bold: "courbd.ttf" },
        "arial" => Source::TrueType { regular: "arial.ttf", bold: "arialbd.ttf" },
        // Windows' menu font (lfMenuFont), used by Paxon's menu bar and toolbars.
        "segoe ui" => Source::TrueType { regular: "segoeui.ttf", bold: "segoeuib.ttf" },
        "paxon" => Source::Bitmap("Paxon 08x12"),
        "paxon small" => Source::Bitmap("Paxon 08x09"),
        "paxon modern" => Source::Modern,
        // Fixedsys at 96 dpi; not on macOS and Linux, where Paxon's 8x12 font stands in.
        "fixedsys" => Source::FonFile("vgafix.fon"),
        "terminal" => Source::FonFile("app850.fon"),
        // any other: the dialog font
        _ => Source::TrueType { regular: "segoeui.ttf", bold: "segoeuib.ttf" },
    }
}

/// The font of dialogs and menus: Segoe UI 9 (12 px; Windows' message and menu font), or
/// Selawik where the system has no Segoe UI.
pub const DIALOG_FONT: (&str, i32) = ("Segoe UI", -12);

/// The faces of one font name by bold, height and drawing scale.
type Sizes = HashMap<(bool, i32, Scale), Face>;

/// Loads and caches fonts.
pub struct Fonts {
    search: Vec<PathBuf>,
    bitmap: Vec<Rc<BitmapFont>>,
    files: RefCell<HashMap<String, Option<Rc<Vec<u8>>>>>,
    /// By name (as asked for: found without a new string), then bold, height and drawing
    /// scale.
    sized: RefCell<HashMap<String, Sizes>>,
    /// The image lists and button pictures of the program: what laying out and painting the
    /// forms needs besides the fonts, so it goes where they go.
    assets: RefCell<Rc<Assets>>,
    /// Segoe UI is Selawik even where the system has it.
    selawik: bool,
}

impl Fonts {
    /// `fon`: Paxon's console font file (`Paxon.fon`); `extra`: directories searched first.
    pub fn new(fon: Option<&Path>, extra: &[PathBuf]) -> Self {
        let bitmap = fon
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|d| crate::fon::read_fon(&d).ok())
            .unwrap_or_default()
            .into_iter()
            .map(Rc::new)
            .collect();
        let mut search = extra.to_vec();
        search.extend(system_font_dirs());
        let files = [MODERN, SELAWIK[0], SELAWIK[1]]
            .into_iter()
            .map(|(name, data)| (name.to_string(), Some(Rc::new(data.to_vec()))))
            .collect();
        Fonts {
            search,
            bitmap,
            files: RefCell::new(files),
            sized: RefCell::default(),
            assets: RefCell::default(),
            selawik: false,
        }
    }

    /// Whether "Segoe UI" is the system's Segoe UI, not Selawik.
    pub fn has_segoe(&self) -> bool {
        !self.selawik && self.file("segoeui.ttf").is_some()
    }

    /// Segoe UI drawn as Selawik even where the system has it (to measure texts in it).
    pub fn with_selawik(mut self) -> Self {
        self.selawik = true;
        self
    }

    /// As `new`, with the console font from memory (a `.fon` embedded in the program).
    pub fn with_fon_data(fon: &[u8], extra: &[PathBuf]) -> Self {
        let mut fonts = Self::new(None, extra);
        fonts.bitmap =
            crate::fon::read_fon(fon).unwrap_or_default().into_iter().map(Rc::new).collect();
        fonts
    }

    /// The image lists and button pictures registered (see [`Fonts::update_assets`]).
    pub fn assets(&self) -> Rc<Assets> {
        self.assets.borrow().clone()
    }

    /// Registers or removes image lists and button pictures; the forms show them from their
    /// next layout or paint on.
    pub fn update_assets(&self, f: impl FnOnce(&mut Assets)) {
        f(Rc::make_mut(&mut self.assets.borrow_mut()));
    }

    /// The fonts for drawing at `scale` (see `Bitmap::with_scale`): their faces carry the
    /// instance for that scale. The faces are kept per scale, so windows on displays of
    /// different scales do not build them again at every switch.
    pub fn at(&self, scale: impl Into<Scale>) -> ScaledFonts<'_> {
        ScaledFonts { fonts: self, scale: scale.into() }
    }

    /// An outline face at `height` with its instance for the drawing scale `s`: the height
    /// scaled exactly, a fraction of a pixel at 125 % (Tahoma 8, 11 px, is drawn at 13.75 px
    /// per em), with the advances that size has.
    fn outline(&self, data: Rc<Vec<u8>>, height: i32, s: Scale) -> Option<Face> {
        self.outline_with(data, height, s, |_| ())
    }

    /// As `outline`, for Selawik: the characters it lacks taken from `fallback`, its advances
    /// its design widths.
    fn selawik(
        &self,
        data: Rc<Vec<u8>>,
        height: i32,
        s: Scale,
        fallback: Option<Rc<Vec<u8>>>,
    ) -> Option<Face> {
        self.outline_with(data, height, s, |f| {
            f.fallback = fallback.clone();
            f.design_advances = true;
        })
    }

    /// As `outline`, each font made as `setup` says.
    fn outline_with(
        &self,
        data: Rc<Vec<u8>>,
        height: i32,
        s: Scale,
        setup: impl Fn(&mut OutlineFont),
    ) -> Option<Face> {
        let mut f = OutlineFont::new(data.clone(), height).ok()?;
        setup(&mut f);
        let natural = crate::tuning::tuning().natural;
        let big = if s.is_one() {
            None
        } else {
            let big = match s.whole_factor() {
                Some(n) => OutlineFont::new(data, height * n),
                None => {
                    OutlineFont::sized(data, height as f32 * s.factor(), SmoothMode::Light.into())
                }
            };
            big.ok().map(|mut f| {
                f.natural = natural;
                setup(&mut f);
                Rc::new(f)
            })
        };
        Some(Face::Outline(Rc::new(f), big))
    }

    fn file(&self, name: &str) -> Option<Rc<Vec<u8>>> {
        if let Some(f) = self.files.borrow().get(name) {
            return f.clone();
        }
        let data = self
            .search
            .iter()
            .find_map(|dir| find_file(dir, name, 4))
            .and_then(|p| std::fs::read(p).ok())
            .map(Rc::new);
        self.files.borrow_mut().insert(name.to_string(), data.clone());
        data
    }

    /// The font `name` in `height` (as for [`OutlineFont::new`]), bold or not, for measuring
    /// and for drawing at scale 1; drawing at another scale takes [`ScaledFonts::face`].
    pub fn face(&self, name: &str, height: i32, bold: bool) -> Face {
        self.face_at(name, height, bold, Scale::ONE)
    }

    /// The dialog font ([`DIALOG_FONT`]), bold or not.
    pub fn dialog(&self, bold: bool) -> Face {
        self.face(DIALOG_FONT.0, DIALOG_FONT.1, bold)
    }

    /// As `face`, with the instance for drawing at `scale`.
    fn face_at(&self, name: &str, height: i32, bold: bool, scale: Scale) -> Face {
        let key = (bold, height, scale);
        if let Some(f) = self.sized.borrow().get(name).and_then(|m| m.get(&key)) {
            return f.clone();
        }
        let mut face = self.load(name, height, bold, scale);
        if !scale.is_one() {
            // the logical font is the one of scale 1 itself, not a second one like it: what
            // was measured with the one (a kept layout) holds for the other
            face = match (self.face_at(name, height, bold, Scale::ONE), face) {
                (Face::Outline(logical, _), Face::Outline(_, big)) => Face::Outline(logical, big),
                (Face::Bitmap(logical, n, _), Face::Bitmap(_, m, big)) if n == m => {
                    Face::Bitmap(logical, n, big)
                }
                (_, face) => face,
            };
        }
        self.sized.borrow_mut().entry(name.to_string()).or_default().insert(key, face.clone());
        face
    }

    fn load(&self, name: &str, height: i32, bold: bool, scale: Scale) -> Face {
        match source(name) {
            Source::Bitmap(face) => {
                // Paxon.ttf: any size, with a pixel above and below the cell at its own size.
                // Drawn at a scale, the font of the scaled size (as Delphi asks Windows for
                // the font at that DPI: `MulDiv(Height, dpi, 96)`), 15 px for 12 px at 125 %,
                // 18 px at 150 %, its outlines smoothed in grey as GDI scaling draws them
                // (`resampled_smooth`); its glyphs are drawn at the rounded edges of their cells.
                if let Some(f) = self.bitmap.iter().find(|f| f.face == face) {
                    let ppem = height.unsigned_abs().max(1);
                    let big = (!scale.is_one()).then(|| {
                        let px = scale.px(ppem.min(i32::MAX as u32) as i32).max(1) as u32;
                        Rc::new(f.resampled_smooth(px, (1, 1)))
                    });
                    return Face::Bitmap(Rc::new(f.resampled(ppem, (1, 1))), 1, big);
                }
            }
            // A system bitmap font has one size: drawn at a scale, its pixels are enlarged to
            // the rounded edges of the logical ones (as at 200 %, where GDI scaling doubles
            // them; Windows' larger strikes such as 8514fix.fon are not looked for).
            Source::FonFile(file) => {
                let font = self
                    .file(file)
                    .and_then(|d| crate::fon::read_fon(&d).ok())
                    .and_then(|v| v.into_iter().next());
                if let Some(f) = font {
                    return Face::Bitmap(Rc::new(f), 1, None);
                }
                if let Some(f) = self.bitmap.iter().find(|f| f.face == "Paxon 08x12") {
                    return Face::Bitmap(f.clone(), 1, None);
                }
            }
            Source::Modern => {
                // Plex is 0.6 em wide: 10/9 of the height in pixels per em gives the cells of
                // Paxon's font, 8 pixels wide at 12 px (13 per em). Its line (1.3 em, 17 px
                // there) is a pixel shorter at top and bottom per 13 px per em, which accents
                // and descenders leave free.
                let ppem = ((height.unsigned_abs() * 10 + 4) / 9).clamp(1, i32::MAX as u32);
                if let Some(data) = self.file(MODERN.0)
                    && let Ok(mut f) =
                        OutlineFont::sized(data.clone(), -(ppem as f32), Target::Mono)
                {
                    let lead = -((ppem / 13) as i32);
                    f.leading = (lead, lead);
                    // drawn at a scale, the size whose characters are as wide as the cells
                    // there (at 125 % 10 pixels, 16.7 per em rather than 13 × 1.25)
                    let big = (!scale.is_one())
                        .then(|| {
                            let cell = f.text_width("M") as f32 * scale.factor();
                            let height = -cell / MODERN_ADVANCE;
                            OutlineFont::sized(data, height, Target::Mono).ok().map(Rc::new)
                        })
                        .flatten();
                    return Face::Outline(Rc::new(f), big);
                }
            }
            // Segoe UI where the system has none: Selawik
            Source::TrueType { regular: "segoeui.ttf", .. } if !self.has_segoe() => {
                let data = self.file(SELAWIK[usize::from(bold)].0);
                let modern = self.file(MODERN.0);
                if let Some(f) = data.and_then(|d| self.selawik(d, height, scale, modern)) {
                    return f;
                }
            }
            Source::TrueType { regular, bold: bold_file } => {
                let data = if bold {
                    self.file(bold_file).or_else(|| self.file(regular))
                } else {
                    self.file(regular)
                };
                if let Some(f) = data.and_then(|d| self.outline(d, height, scale)) {
                    return f;
                }
            }
        }
        // Fallbacks: Selawik, then any bitmap font.
        let modern = self.file(MODERN.0);
        if let Some(f) = self
            .file(SELAWIK[usize::from(bold)].0)
            .and_then(|d| self.selawik(d, height, scale, modern))
        {
            return f;
        }
        Face::Bitmap(
            self.bitmap.first().cloned().expect("no font found: neither Selawik nor Paxon.fon"),
            1,
            None,
        )
    }
}

/// The fonts at one drawing scale: what painting takes, so that the scale is said where it is
/// drawn and not set on the fonts beforehand. Measuring needs no scale (metrics are logical).
#[derive(Clone, Copy)]
pub struct ScaledFonts<'a> {
    fonts: &'a Fonts,
    scale: Scale,
}

/// The fonts themselves draw at scale 1.
impl<'a> From<&'a Fonts> for ScaledFonts<'a> {
    fn from(fonts: &'a Fonts) -> Self {
        fonts.at(1)
    }
}

impl<'a> ScaledFonts<'a> {
    /// The scale drawn at: that of the bitmap painted into.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The fonts themselves, for what only measures.
    pub fn logical(&self) -> &'a Fonts {
        self.fonts
    }

    /// The font `name` in `height` (as [`Fonts::face`]) with its instance for the scale.
    pub fn face(&self, name: &str, height: i32, bold: bool) -> Face {
        self.fonts.face_at(name, height, bold, self.scale)
    }

    /// The dialog font ([`DIALOG_FONT`]) for drawing at this scale.
    pub fn dialog(&self, bold: bool) -> Face {
        self.face(DIALOG_FONT.0, DIALOG_FONT.1, bold)
    }
}

fn system_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(p) = std::env::var_os("PAXON_FONTS") {
        dirs.push(PathBuf::from(p));
    }
    // Only these and the built-in fonts, the same on every system (CI compares renders
    // across systems).
    if std::env::var_os("PAXON_FONTS_ONLY").is_some() {
        return dirs;
    }
    if let Some(w) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(w).join("Fonts"));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(l).join("Microsoft/Windows/Fonts"));
    }
    if let Some(h) = std::env::var_os("HOME") {
        let h = PathBuf::from(h);
        dirs.push(h.join("Library/Fonts"));
        dirs.push(h.join(".local/share/fonts"));
        dirs.push(h.join(".fonts"));
    }
    for d in [
        "/System/Library/Fonts/Supplemental",
        "/Library/Fonts",
        "/usr/share/fonts",
        "/usr/local/share/fonts",
    ] {
        dirs.push(PathBuf::from(d));
    }
    dirs
}

/// Finds a file by name (case-insensitive) in `dir` and its subdirectories.
fn find_file(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        // the type comes with the entry; only a link needs a look at what it points to
        let dir = e.file_type().is_ok_and(|t| t.is_dir() || (t.is_symlink() && path.is_dir()));
        if dir {
            subdirs.push(path);
        } else if e.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(path);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.iter().find_map(|d| find_file(d, name, depth - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_at_a_scale() {
        let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
        let fonts = Fonts::new(Some(&fon), &[]);
        let Face::Bitmap(logical, 1, None) = fonts.at(1).face("Paxon", -12, false) else {
            panic!("the console font at scale 1");
        };
        // the scale asked for, around the same logical font
        let Face::Bitmap(f, 1, Some(big)) = fonts.at(2).face("Paxon", -12, false) else {
            panic!("the console font at scale 2");
        };
        assert!(Rc::ptr_eq(&f, &logical));
        assert_eq!(big.height, 2 * logical.height);
        assert_eq!((fonts.at(2).scale(), fonts.at(0).scale()), (Scale::whole(2), Scale::ONE));
        assert!(matches!(fonts.at(1).face("Paxon", -12, false), Face::Bitmap(_, 1, None)));
        // `face` itself is the one of scale 1
        assert!(matches!(fonts.face("Paxon", -12, false), Face::Bitmap(_, 1, None)));
        assert_eq!(ScaledFonts::from(&fonts).scale(), Scale::ONE);
        assert!(std::ptr::eq(fonts.at(2).logical(), &fonts));
    }

    /// The low quotation mark stands in the middle of its room, not over the space before it.
    #[test]
    fn selawik_draws_the_low_quotation_mark_in_its_place() {
        let fonts = Fonts::new(None, &[]).with_selawik();
        for (bold, height) in [(false, -12), (false, -48), (true, -12), (true, -48)] {
            let data = Rc::new(SELAWIK[usize::from(bold)].1.to_vec());
            let Some(Face::Outline(f, ..)) = fonts.selawik(data, height, Scale::ONE, None) else {
                panic!("Selawik as outlines");
            };
            for c in ['„', '“', '”', '‚'] {
                let g = f.glyph(c);
                assert!(g.left >= 0, "{c} {height} {bold}: from {}", g.left);
                let end = g.left + g.width;
                assert!(end <= g.advance + 1, "{c} {height} {bold}: to {end} of {}", g.advance);
            }
        }
    }

    /// The room between two letters is that of the design, to the pixel the widths are rounded by.
    #[test]
    fn selawik_keeps_the_room_between_letters() {
        let bounds = |f: &OutlineFont, c: char, hinted: bool| {
            let font = FontRef::new(&f.data).unwrap();
            let glyph = font.outline_glyphs().get(font.charmap().map(c).unwrap()).unwrap();
            let mut pen = Pen { b: tiny_skia::PathBuilder::new(), sx: 1.0 };
            let settings = match f.hinting.as_ref().filter(|_| hinted) {
                Some(h) => DrawSettings::hinted(h, false),
                None => DrawSettings::unhinted(Size::new(f.ppem), LocationRef::default()),
            };
            glyph.draw(settings, &mut pen).unwrap();
            let b = pen.b.finish().unwrap().bounds();
            (b.left(), b.right())
        };
        for (bold, height) in [(0, -12), (0, -15), (0, -18), (0, -24), (1, -12), (1, -18)] {
            let data = Rc::new(SELAWIK[bold].1.to_vec());
            let fonts = Fonts::new(None, &[]);
            let Some(Face::Outline(f, ..)) = fonts.selawik(data, height, Scale::ONE, None) else {
                panic!("Selawik as outlines");
            };
            for pair in ["mm", "mt", "im", "gi", "ib", "bt", "te", "nn", "on", "rd"] {
                let (a, b) = (pair.chars().next().unwrap(), pair.chars().last().unwrap());
                let font = FontRef::new(&f.data).unwrap();
                let metrics = font.glyph_metrics(Size::new(f.ppem), LocationRef::default());
                let width = metrics.advance_width(font.charmap().map(a).unwrap()).unwrap();
                let design = width - bounds(&f, a, false).1 + bounds(&f, b, false).0;
                let drawn = f.glyph(a).advance_f - bounds(&f, a, true).1 + bounds(&f, b, true).0;
                assert!((drawn - design).abs() <= 0.6, "{pair} {height}: {drawn} for {design}");
            }
        }
    }

    /// In grey hinting leaves the outlines where they are across: stems that stood on whole
    /// pixels would be unequally strong and far apart within a word.
    #[test]
    fn grey_text_is_hinted_in_height_only() {
        let fonts = Fonts::new(None, &[]);
        let segoe = ["segoeui.ttf", "segoeuib.ttf"].into_iter().filter_map(|f| fonts.file(f));
        let own = SELAWIK.into_iter().map(|f| Rc::new(f.1.to_vec()));
        for (n, data) in own.chain(segoe).enumerate() {
            for height in [-12, -15, -18, -24] {
                let f = OutlineFont::new(data.clone(), height).unwrap();
                let font = FontRef::new(&f.data).unwrap();
                let across = |c: char, settings: DrawSettings| {
                    let glyph = font.outline_glyphs().get(font.charmap().map(c).unwrap()).unwrap();
                    let mut pen = Pen { b: tiny_skia::PathBuilder::new(), sx: 1.0 };
                    glyph.draw(settings, &mut pen).unwrap();
                    pen.b.finish().unwrap().points().iter().map(|p| p.x).collect::<Vec<_>>()
                };
                for c in "TNCsmitKSAaSeriellünghd".chars() {
                    let design = DrawSettings::unhinted(Size::new(f.ppem), LocationRef::default());
                    let hinted = DrawSettings::hinted(f.hinting.as_ref().unwrap(), false);
                    let (design, hinted) = (across(c, design), across(c, hinted));
                    assert_eq!(design.len(), hinted.len(), "font {n} {height} {c}");
                    let off = design.iter().zip(&hinted).map(|(a, b)| (a - b).abs());
                    let most = off.fold(0.0, f32::max);
                    assert!(most <= 0.1, "font {n} {height} {c}: moved by {most}");
                }
            }
        }
    }

    #[test]
    fn modern_font_draws_the_alternates_of_its_stylistic_sets() {
        // the characters whose glyph the stylistic sets ss02, ss05, ss06 and ss08 of IBM Plex
        // Mono replace, and the replacements: the character map has them
        const ALTERNATES: &[(char, &str)] = &[
            ('g', "g.alt01"),
            ('ğ', "gbreve.alt01"),
            ('ĝ', "gcircumflex.alt01"),
            ('ģ', "gcommaaccent.alt01"),
            ('ġ', "gdotaccent.alt01"),
            ('ß', "germandbls.alt01"),
            ('#', "numbersign.alt01"),
            ('l', "l.alt01"),
            ('ĺ', "lacute.alt01"),
            ('ľ', "lcaron.alt01"),
            ('ļ', "lcommaaccent.alt01"),
            ('ŀ', "ldot.alt01"),
            ('ł', "lslash.alt01"),
            ('\u{1E37}', "uni1E37.alt01"),
            ('\u{1E3D}', "uni1E3D.alt01"),
        ];
        let font = FontRef::new(MODERN.1).unwrap();
        let post = font.post().unwrap();
        let name = |c| post.glyph_name(font.charmap().map(c).unwrap().try_into().unwrap());
        for &(c, alternate) in ALTERNATES {
            assert_eq!(name(c), Some(alternate), "{c}");
        }
        // everything else as Plex has it
        assert_eq!(name('s'), Some("s"));
        assert_eq!(name('G'), Some("G"));
    }
}
