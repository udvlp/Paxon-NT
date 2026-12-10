//! Hints (tooltips): their timing, their window, and which control's hint applies (including
//! the items of toolbars and status bar panels).
//!
//! The hint is an overlay in the form's framebuffer; positions are logical pixels in the form's
//! client area. `HintState` gets every mouse move with the hint targets under the mouse
//! (`target_at`, and a console's), is cancelled by clicks, keys and leaving the window, and
//! shows or hides a hint when its timer (`deadline`, `tick`) runs out. The application's hint
//! and a console's own hint window are separate, each with its own timers, so both can show.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use winit::cursor::CursorIcon;

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::font::{Face, ScaledFonts};
use crate::form::Control;
use crate::menu::Menus;
use crate::widget::Kind;

/// Delay before a hint shows, before the next one shows while hints are active, and before a
/// hint hides.
pub const HINT_PAUSE: Duration = Duration::from_millis(500);
pub const HINT_SHORT_PAUSE: Duration = Duration::from_millis(100);
pub const HINT_HIDE_PAUSE: Duration = Duration::from_millis(20000);

/// Maximum width of a hint (the overlay also wraps at its bounds) and of the key hint.
const MAX_WIDTH: i32 = 1920;
const KEY_HINT_MAX_WIDTH: i32 = 640;

/// The window is the text plus 10 × 5 (the 1 px border included); the text is drawn 4 px
/// right of and 1 px below the client area.
const EXTRA_W: i32 = 10;
const EXTRA_H: i32 = 5;
const TEXT_X: i32 = 5;
const TEXT_Y: i32 = 2;
/// Our Segoe UI 9 glyphs sit 1 px lower in their cell than GDI's (measured against the
/// captured hint, as for the popup menus in toolbar.rs).
const GLYPH_DY: i32 = -1;

/// The themed `BDR_RAISEDOUTER` edge of the hint window on Windows 11 (measured).
const EDGE_LIGHT: Rgb = Rgb::hex(0xB4B4B4);
const EDGE_DARK: Rgb = Rgb::hex(0x646464);
/// Text colour of hints.
const TEXT: Rgb = Rgb::hex(0x000000);

/// The hint font: `lfStatusFont` (Segoe UI 9 on Windows 11).
///
/// `fonts`: the fonts themselves for measuring, or the fonts at the scale drawn at.
pub fn hint_face<'f>(fonts: impl Into<ScaledFonts<'f>>) -> Face {
    fonts.into().face("Segoe UI", -12, false)
}

/// The short hint: the part before the first `|`.
pub fn short_hint(hint: &str) -> &str {
    hint.split_once('|').map_or(hint, |(s, _)| s)
}

/// The long hint: the part after the first `|`, or all of it.
pub fn long_hint(hint: &str) -> &str {
    hint.split_once('|').map_or(hint, |(_, l)| l)
}

/// How far below the mouse a hint shows for the cursor shown: the rows of the 32 px cursor
/// image below its hot spot. Windows 11's cursors carry alpha, so their mask is empty and the
/// whole image counts: 31 − hot spot y (measured: arrow 31, I-beam 15, north-south size 19).
pub fn cursor_margin(icon: CursorIcon) -> i32 {
    match icon {
        CursorIcon::Text => 15,
        CursorIcon::NsResize | CursorIcon::RowResize => 19,
        _ => 31,
    }
}

/// What a hint belongs to: the hint control or the item of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// Identifies the hint control; moving to another one restarts the hint.
    pub key: String,
    /// The text to show; empty: none.
    pub text: String,
    /// In form coordinates: moving out of it restarts the hint.
    pub rect: Rect,
    /// Instead of `rect`: the hint restarts when the mouse is this many pixels away (across or
    /// down) from where the hint last came up, and comes after the full pause (the console,
    /// `TConsole.MouseMove`: 4 px).
    pub moves: Option<i32>,
}

impl Target {
    /// A target that restarts when the mouse leaves `rect`.
    pub fn new(key: String, text: String, rect: Rect) -> Target {
        Target { key, text, rect, moves: None }
    }
}

/// A hint on screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub text: String,
    /// The window, border included, in form coordinates.
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Show,
    Hide,
}

/// The hint state: the application's hint and each console's own hint window, each a `Slot`
/// with its own timers, plus the key hint.
#[derive(Debug, Clone)]
pub struct HintState {
    pub pause: Duration,
    pub short_pause: Duration,
    pub hide_pause: Duration,
    /// The application's hint (`TApplication.HintMouseMessage`): the control under the mouse.
    app: Slot,
    /// The hint windows of the consoles (`TConsole.FHintWindow`), by the key of their target,
    /// shown beside the application's and each other's. Only consoles with something going
    /// on are kept (`Slot::idle`).
    consoles: Vec<(String, Slot)>,
    key_hint: Option<Hint>,
    mouse: (i32, i32),
    /// `cursor_margin` of the cursor shown.
    margin: i32,
    /// Counts the hints that came up: a later one lies above an earlier one.
    seq: u64,
}

impl Default for HintState {
    fn default() -> Self {
        HintState {
            pause: HINT_PAUSE,
            short_pause: HINT_SHORT_PAUSE,
            hide_pause: HINT_HIDE_PAUSE,
            app: Slot::default(),
            consoles: Vec::new(),
            key_hint: None,
            mouse: (0, 0),
            margin: cursor_margin(CursorIcon::Default),
            seq: 0,
        }
    }
}

impl HintState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The mouse cursor changed: the hint shows `cursor_margin` below the mouse.
    pub fn set_cursor(&mut self, icon: CursorIcon) {
        self.margin = cursor_margin(icon);
    }

    /// The mouse moved to (`x`, `y`) over `app`, the target of the application's hint
    /// (`target_at`; `None`: no control that shows hints there), and `console`, the target of
    /// the console there (with `moves`; `None`: no console). The other consoles' hints are
    /// left as for the mouse leaving them (`Slot::leave`). Returns whether to repaint.
    pub fn mouse_move(
        &mut self,
        now: Instant,
        app: Option<Target>,
        console: Option<Target>,
        x: i32,
        y: i32,
    ) -> bool {
        self.mouse = (x, y);
        let (pause, short) = (self.pause, self.short_pause);
        let mut repaint = self.app.mouse_move(now, pause, short, app, x, y);
        let key = console.as_ref().map(|t| t.key.clone());
        if let Some(k) = &key
            && !self.consoles.iter().any(|(c, _)| c == k)
        {
            self.consoles.push((k.clone(), Slot::default()));
        }
        let mut console = console;
        for (k, slot) in &mut self.consoles {
            let target = if key.as_ref() == Some(k) { console.take() } else { None };
            repaint |= slot.mouse_move(now, pause, short, target, x, y);
        }
        self.consoles.retain(|(_, s)| !s.idle());
        repaint
    }

    /// The slots: the application's, then the consoles'.
    fn slots_mut(&mut self) -> impl Iterator<Item = &mut Slot> {
        std::iter::once(&mut self.app).chain(self.consoles.iter_mut().map(|(_, s)| s))
    }

    /// Cancels all hints at once (the program losing the focus: `ApplicationDeactivate`);
    /// `input` and `leave` for what leaves a console's hint alone. Returns whether to repaint.
    pub fn cancel(&mut self) -> bool {
        self.slots_mut().fold(false, |r, s| s.cancel() | r)
    }

    /// The mouse left the window: cancels the application's hint; a console's stays until it
    /// hides by time (`Slot::leave`). Returns whether to repaint.
    pub fn leave(&mut self) -> bool {
        self.slots_mut().fold(false, |r, s| s.leave() | r)
    }

    /// A mouse button, the wheel, a key or a context menu opening: cancels the application's
    /// hint, not a console's (`Slot::input`). Returns whether to repaint.
    pub fn input(&mut self) -> bool {
        self.slots_mut().fold(false, |r, s| s.input() | r)
    }

    /// A key went down: cancels the hint as `input` does and removes the key hint.
    pub fn key_down(&mut self) -> bool {
        self.key_hint.take().is_some() | self.input()
    }

    /// The key hint (Ctrl+H): shows `text` at (`x`, `y`) until the next key or hint.
    pub fn show_key_hint(&mut self, text: &str, x: i32, y: i32, face: &Face, bounds: Rect) -> bool {
        let text = short_hint(text);
        if text.trim().is_empty() {
            return false;
        }
        let (w, h) = hint_size(text, face, KEY_HINT_MAX_WIDTH.min(bounds.w - EXTRA_W));
        let rect = clamp(Rect::new(x, y, w, h), bounds);
        self.key_hint = Some(Hint { text: text.to_string(), rect });
        true
    }

    /// The slots: the application's, then the consoles'.
    fn slots(&self) -> impl Iterator<Item = &Slot> {
        std::iter::once(&self.app).chain(self.consoles.iter().map(|(_, s)| s))
    }

    /// When `tick` wants to run: the earliest of the hints' timers.
    pub fn deadline(&self) -> Option<Instant> {
        self.slots().filter_map(Slot::deadline).min()
    }

    /// Shows or hides the hints whose time has come. `bounds`: the area the hints must stay
    /// in (the form's client area). Returns whether to repaint.
    pub fn tick(&mut self, now: Instant, face: &Face, bounds: Rect) -> bool {
        let ((x, y), margin, hide) = (self.mouse, self.margin, self.hide_pause);
        let mut repaint = false;
        let consoles = self.consoles.iter_mut().map(|(_, s)| s);
        for slot in std::iter::once(&mut self.app).chain(consoles) {
            self.seq += 1;
            let at = |text: &str| place(text, face, x, y, margin, bounds);
            let (r, came) = slot.tick(now, hide, (x, y), self.seq, at);
            // a hint removes the key hint
            if came {
                repaint |= self.key_hint.take().is_some();
            }
            repaint |= r;
        }
        repaint
    }

    /// The hints to paint, bottom to top: the application's and the consoles' in the order
    /// they came up, then the key hint (it came up after them, as a hint removes it).
    pub fn visible(&self) -> Vec<&Hint> {
        let mut shown: Vec<&(Hint, u64)> = self.slots().filter_map(|s| s.shown.as_ref()).collect();
        shown.sort_by_key(|(_, seq)| *seq);
        shown.into_iter().map(|(h, _)| h).chain(&self.key_hint).collect()
    }
}

/// One hint window and its timers: the hint control, whether hints are active, the cursor
/// rectangle and the hint timer.
#[derive(Debug, Clone, Default)]
struct Slot {
    /// The hint control and the latest target under the mouse.
    control: Option<Target>,
    /// A hint was activated and not cancelled since (also after it hid by time).
    active: bool,
    /// Set when a hint shows; kept after it hides.
    cursor_rect: Rect,
    timer: Option<(Instant, Mode)>,
    /// The hint on screen and its number in `HintState::seq`.
    shown: Option<(Hint, u64)>,
    /// The target with `moves` whose hint last came up, and where the mouse was then
    /// (`FHintPos`).
    anchor: Option<(String, i32, i32)>,
}

impl Slot {
    /// The mouse moved to (`x`, `y`) over `target`. Returns whether to repaint.
    fn mouse_move(
        &mut self,
        now: Instant,
        pause: Duration,
        short_pause: Duration,
        target: Option<Target>,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(target) = target else { return self.leave() };
        let same = self.control.as_ref().is_some_and(|c| c.key == target.key);
        if let Some(d) = target.moves {
            // near where its hint last came up nothing starts, also after a click, a key, the
            // mouse leaving or the program losing the focus (`FHintPos` stays)
            let near = self.anchor.as_ref().is_some_and(|(k, ax, ay)| {
                *k == target.key && (x - ax).abs() < d && (y - ay).abs() < d
            });
            if near {
                let repaint = if same { false } else { self.cancel() };
                self.control = Some(target);
                return repaint;
            }
            if same {
                // further away it goes and comes again after the pause, which each move
                // restarts
                self.control = Some(target);
                self.timer = Some((now + pause, Mode::Show));
                return self.shown.take().is_some();
            }
        }
        if same && self.cursor_rect.contains(x, y) {
            // the text may have changed; it is read when the timer runs out
            self.control = Some(target);
            return false;
        }
        let was_active = self.active;
        let short = was_active && target.moves.is_none();
        let pause = if short { short_pause } else { pause };
        let repaint = self.cancel();
        self.active = was_active;
        self.control = Some(target);
        self.timer = Some((now + pause, Mode::Show));
        repaint
    }

    /// Cancels the hint at once. Returns whether to repaint.
    fn cancel(&mut self) -> bool {
        if self.control.is_none() {
            return false;
        }
        self.control = None;
        self.active = false;
        self.timer = None;
        self.shown.take().is_some()
    }

    /// The mouse left the window, or is over nothing that shows hints (also while a menu is
    /// open): cancels the hint. A console's (a target with `moves`) stays until it hides by
    /// time, as `TConsole` gets no mouse moves then; one still to come does not come, and the
    /// place it came up at last is forgotten (`HandleHint` with the mouse outside:
    /// `FHintPos := (-1, -1)`). Returns whether to repaint.
    fn leave(&mut self) -> bool {
        if !self.control.as_ref().is_some_and(|c| c.moves.is_some()) {
            return self.cancel();
        }
        if matches!(self.timer, Some((_, Mode::Show))) {
            self.timer = None;
            self.anchor = None;
        }
        false
    }

    /// A mouse button, the wheel, a key or a context menu opening: cancels the hint, but not
    /// the hint of a target with `moves` (the console's own hint window, which these leave
    /// alone): it stays until it hides by time or the mouse moves that far. Returns whether
    /// to repaint.
    fn input(&mut self) -> bool {
        if self.control.as_ref().is_some_and(|c| c.moves.is_some()) {
            return false;
        }
        self.cancel()
    }

    fn deadline(&self) -> Option<Instant> {
        self.timer.map(|(t, _)| t)
    }

    /// Nothing to remember: no hint control, timer, hint or place where one came up.
    fn idle(&self) -> bool {
        self.control.is_none()
            && self.timer.is_none()
            && self.shown.is_none()
            && self.anchor.is_none()
    }

    /// Shows or hides the hint when its time has come; `place` gives the window for a text,
    /// `seq` numbers a hint that comes up. Returns whether to repaint and whether a hint came
    /// up (its text not empty).
    fn tick(
        &mut self,
        now: Instant,
        hide_pause: Duration,
        mouse: (i32, i32),
        seq: u64,
        place: impl FnOnce(&str) -> Rect,
    ) -> (bool, bool) {
        let Some((at, mode)) = self.timer else { return (false, false) };
        if now < at {
            return (false, false);
        }
        self.timer = None;
        match mode {
            Mode::Hide => (self.shown.take().is_some(), false),
            Mode::Show => self.activate(now, hide_pause, mouse, seq, place),
        }
    }

    fn activate(
        &mut self,
        now: Instant,
        hide_pause: Duration,
        mouse: (i32, i32),
        seq: u64,
        place: impl FnOnce(&str) -> Rect,
    ) -> (bool, bool) {
        let Some(target) = self.control.clone() else { return (false, false) };
        if target.moves.is_some() {
            self.anchor = Some((target.key.clone(), mouse.0, mouse.1));
        }
        if target.text.is_empty() {
            // no hint text; a target with `moves` stays the hint control, its next hint comes
            // only after the mouse has moved that far
            self.active = false;
            if target.moves.is_some() {
                return (false, false);
            }
            return (self.cancel(), false);
        }
        // a console's hint does not shorten the pause of its next one
        self.active = target.moves.is_none();
        self.cursor_rect = target.rect;
        self.timer = Some((now + hide_pause, Mode::Hide));
        let mut repaint = false;
        // nothing shows for blank text
        if !target.text.trim().is_empty() {
            let rect = place(&target.text);
            self.shown = Some((Hint { text: target.text, rect }, seq));
            repaint = true;
        }
        (repaint, true)
    }
}

/// The lines `DrawText` with `DT_WORDBREAK` makes of `text`: CR, LF and CR LF break lines,
/// lines wider than `max_width` break between words.
pub fn hint_lines(text: &str, face: &Face, max_width: i32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split("\r\n").flat_map(|s| s.split(['\r', '\n'])) {
        if face.text_width(para) <= max_width {
            out.push(para.to_string());
            continue;
        }
        let mut line = String::new();
        for word in para.split(' ') {
            let wider = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && face.text_width(&wider) > max_width {
                out.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = wider;
            }
        }
        out.push(line);
    }
    out
}

/// Width and height of the hint window for `text`.
pub fn hint_size(text: &str, face: &Face, max_width: i32) -> (i32, i32) {
    let lines = hint_lines(text, face, max_width);
    let w = lines.iter().map(|l| face.text_width(l)).max().unwrap_or(0);
    (w + EXTRA_W, lines.len() as i32 * face.height() + EXTRA_H)
}

/// Where the hint for `text` shows with the mouse at (`x`, `y`): `margin` below it,
/// within `bounds`, above the mouse if there is no room below.
pub fn place(text: &str, face: &Face, x: i32, y: i32, margin: i32, bounds: Rect) -> Rect {
    let (w, h) = hint_size(text, face, MAX_WIDTH.min(bounds.w - EXTRA_W));
    let below = y + margin;
    let top = if below + h > bounds.bottom() { y - h } else { below };
    clamp(Rect::new(x, top, w, h), bounds)
}

/// Moves `r` into `bounds` (left and top win).
fn clamp(r: Rect, bounds: Rect) -> Rect {
    let x = r.x.min(bounds.right() - r.w).max(bounds.x);
    let y = r.y.min(bounds.bottom() - r.h).max(bounds.y);
    Rect::new(x, y, r.w, r.h)
}

/// HintBackground.bmp, stretched over the hint's client area.
struct Background {
    width: i32,
    height: i32,
    pixels: Vec<Rgb>,
}

fn background() -> &'static Background {
    static BG: OnceLock<Background> = OnceLock::new();
    BG.get_or_init(|| {
        read_bmp8(include_bytes!("../assets/HintBackground.bmp"))
            .expect("HintBackground.bmp is an 8-bit BMP")
    })
}

/// Reads an uncompressed 8-bit BMP.
fn read_bmp8(d: &[u8]) -> Option<Background> {
    let u32_at = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let u16_at = |i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    if d.get(0..2)? != b"BM" || u16_at(28)? != 8 || u32_at(30)? != 0 {
        return None;
    }
    let bits = u32_at(10)? as usize;
    let header = u32_at(14)? as usize;
    let width = u32_at(18)? as i32;
    let raw_h = u32_at(22)? as i32;
    let colors = match u32_at(46)? {
        0 => 256,
        n => n as usize,
    };
    let palette: Vec<Rgb> = (0..colors)
        .map(|i| 14 + header + 4 * i)
        .map(|o| Rgb::new(d[o + 2], d[o + 1], d[o]))
        .collect();
    let height = raw_h.abs();
    let stride = (width as usize + 3) & !3;
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        // bottom-up unless the height is negative
        let row = if raw_h > 0 { height - 1 - y } else { y } as usize;
        let start = bits + row * stride;
        for &i in d.get(start..start + width as usize)? {
            pixels.push(*palette.get(i as usize)?);
        }
    }
    Some(Background { width, height, pixels })
}

/// Paints a hint: the background picture stretched over
/// the client area (`StretchBlt`, `COLORONCOLOR`, sampling pixel centres; at a scale above 1
/// in physical pixels), the text, the raised outer edge. The drop shadow (`CS_DROPSHADOW`) is
/// a separate window and is not drawn.
pub fn paint(bmp: &mut Bitmap, hint: &Hint, face: &Face) {
    let r = hint.rect;
    if r.w < 2 || r.h < 2 {
        return;
    }
    let s = bmp.scale();
    let bg = background();
    let (cw, ch) = ((r.w - 2) * s, (r.h - 2) * s);
    let (ox, oy) = ((r.x + 1) * s, (r.y + 1) * s);
    for py in 0..ch {
        let sy = ((2 * py + 1) * bg.height / (2 * ch)) as usize;
        for px in 0..cw {
            let sx = ((2 * px + 1) * bg.width / (2 * cw)) as usize;
            bmp.set_px(ox + px, oy + py, bg.pixels[sy * bg.width as usize + sx]);
        }
    }
    let width = r.w - EXTRA_W;
    bmp.with_clip(Rect::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2), |b| {
        for (i, line) in hint_lines(&hint.text, face, width.max(1)).iter().enumerate() {
            face.draw(b, TEXT_X - 1, TEXT_Y - 1 + GLYPH_DY + i as i32 * face.height(), line, TEXT);
        }
    });
    bmp.frame2(r, EDGE_LIGHT, EDGE_DARK);
}

/// The hint target at (`x`, `y`) in form coordinates; `None` where no control shows hints.
/// `menus`: the form's bars.
pub fn target_at(root: &Control, menus: &Menus, x: i32, y: i32) -> Option<Target> {
    let (path, ox, oy) = drag_target(root, x, y)?;
    // the controls from the form to the one under the mouse, their origins, `show_hint`
    let mut chain: Vec<(&Control, i32, i32, bool)> = Vec::new();
    let mut c = root;
    let mut show = root.show_hint.unwrap_or(false);
    let (mut cx, mut cy) = (ox, oy);
    chain.push((c, cx, cy, show));
    for &i in &path {
        c = &c.children[i];
        (cx, cy) = (cx + c.rect.x, cy + c.rect.y);
        show = c.show_hint.unwrap_or(show);
        chain.push((c, cx, cy, show));
    }
    let key = |n: usize| format!("{:?}", &path[..n]);
    let (last, _, _, last_show) = *chain.last()?;
    // a toolbar of a dock under the mouse: it is a control of its own
    if let Some(bar) = menus
        .bars
        .iter()
        .find(|b| last.bars().iter().any(|t| std::ptr::eq(t, b.toolbar)) && b.rect.contains(x, y))
        && bar.toolbar.show_hint.unwrap_or(last_show)
    {
        let key = format!("{}/{}", key(path.len()), bar.name());
        let element = bar.item_at(&menus.face, x, y);
        let hint = element.and_then(|i| {
            let item = bar.item_obj(i)?;
            let rect = bar.item_rects(&menus.face)[i];
            Some(item.hint.as_str())
                .filter(|h| !h.is_empty())
                .map(|h| (short_hint(h).to_string(), rect))
        });
        return Some(match hint {
            Some((text, rect)) => Target::new(key, text, rect),
            None => Target::new(key, String::new(), bar.rect),
        });
    }
    let n = chain.iter().rposition(|&(_, _, _, s)| s)?;
    let (hc, hx, hy, _) = chain[n];
    let text = chain[..=n]
        .iter()
        .rev()
        .find_map(|(c, ..)| Some(c.hint.as_str()).filter(|h| !h.is_empty()))
        .unwrap_or("");
    let mut target =
        Target::new(key(n), short_hint(text).to_string(), Rect::new(hx, hy, hc.rect.w, hc.rect.h));
    if let Some((hint, r)) = status_panel_at(hc, x - hx, y - hy) {
        // a status bar panel: its whole hint
        target.text = hint;
        target.rect = r.offset(hx, hy);
    }
    Some(target)
}

/// The name of what is under (`x`, `y`) for something dropped there: an element of a toolbar
/// in a dock, else the control.
pub fn drop_target_at(root: &Control, menus: &Menus, x: i32, y: i32) -> Option<String> {
    let (path, _, _) = drag_target(root, x, y)?;
    let mut c = root;
    for &i in &path {
        c = &c.children[i];
    }
    if let Some(bar) = menus
        .bars
        .iter()
        .find(|b| c.bars().iter().any(|t| std::ptr::eq(t, b.toolbar)) && b.rect.contains(x, y))
    {
        let element = bar.item_at(&menus.face, x, y).and_then(|i| bar.item_obj(i));
        return Some(element.map_or_else(|| bar.name().to_string(), |o| o.name.clone()));
    }
    Some(c.name.clone())
}

/// The path of the control `drop_target_at` names for the point.
pub fn drop_path_at(root: &Control, x: i32, y: i32) -> Option<Vec<usize>> {
    drag_target(root, x, y).map(|(path, _, _)| path)
}

/// The deepest windowed control under the point that is enabled
/// (`WindowFromPoint` skips disabled windows), then a graphic control of it, disabled or not.
/// Returns its path and the form's origin.
fn drag_target(root: &Control, x: i32, y: i32) -> Option<(Vec<usize>, i32, i32)> {
    let (ox, oy) = if root.is_window() { (0, 0) } else { (root.rect.x, root.rect.y) };
    if !Rect::new(0, 0, root.rect.w, root.rect.h).contains(x - ox, y - oy) {
        return None;
    }
    let mut path = Vec::new();
    let (mut c, mut lx, mut ly) = (root, x - ox, y - oy);
    'down: loop {
        let shown = shown(c);
        for &i in shown.iter().rev().filter(|&&i| !c.children[i].kind.is_graphic()) {
            let ch = &c.children[i];
            if ch.enabled && ch.rect.contains(lx, ly) {
                path.push(i);
                (c, lx, ly) = (ch, lx - ch.rect.x, ly - ch.rect.y);
                continue 'down;
            }
        }
        if let Some(&i) = shown
            .iter()
            .rev()
            .find(|&&i| c.children[i].kind.is_graphic() && c.children[i].rect.contains(lx, ly))
        {
            path.push(i);
        }
        return Some((path, ox, oy));
    }
}

/// The children on screen: the visible ones; of a tab control or stack the page shown.
fn shown(c: &Control) -> Vec<usize> {
    if matches!(c.kind, Kind::Tabs(_)) {
        return c.active_page().into_iter().collect();
    }
    if let Kind::Stack(st) = &c.kind {
        let index = st.page_index;
        return (index < c.children.len()).then_some(index).into_iter().collect();
    }
    (0..c.children.len()).filter(|&i| c.children[i].visible).collect()
}

/// The status bar panel at (`x`, `y`) in the bar's coordinates: its hint and bounds (from 2 px
/// below the top, side by side by `size`, as `toolbar::paint_statusbar` lays them out).
fn status_panel_at(bar: &Control, x: i32, y: i32) -> Option<(String, Rect)> {
    let Kind::StatusBar(panes) = &bar.kind else { return None };
    let mut left = 0;
    for pane in panes {
        let r = Rect::new(left, 2, pane.size, bar.rect.h - 2);
        if r.contains(x, y) {
            return Some((pane.hint.clone(), r));
        }
        left += pane.size;
        if left >= bar.rect.w {
            break;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::Fonts;

    fn t(key: &str, text: &str, rect: Rect) -> Option<Target> {
        Some(Target::new(key.into(), text.into(), rect))
    }

    fn face() -> (Fonts, Face) {
        let fonts = Fonts::new(None, &[]);
        let f = hint_face(&fonts);
        (fonts, f)
    }

    const BOUNDS: Rect = Rect::new(0, 0, 600, 400);
    const A: Rect = Rect::new(10, 10, 50, 20);
    const B: Rect = Rect::new(70, 10, 50, 20);

    #[test]
    fn short_and_long() {
        assert_eq!(short_hint("Kurz|Lang"), "Kurz");
        assert_eq!(long_hint("Kurz|Lang"), "Lang");
        assert_eq!(short_hint("Nur"), "Nur");
        assert_eq!(long_hint("Nur"), "Nur");
        assert_eq!(short_hint("a|b|c"), "a");
        assert_eq!(long_hint("a|b|c"), "b|c");
        assert_eq!(short_hint("|"), "");
    }

    /// A console: one hint control that restarts after 4 px of movement.
    fn console(text: &str) -> Option<Target> {
        Some(Target { moves: Some(4), ..Target::new("con".into(), text.into(), BOUNDS) })
    }

    #[test]
    fn a_console_hint_restarts_after_four_pixels() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, None, console("DL1ABC: Ulf"), 100, 50);
        assert!(h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(h.visible()[0].text, "DL1ABC: Ulf");
        // 3 px across and down, onto another word or line: the hint stays
        let t1 = t0 + Duration::from_secs(1);
        assert!(!h.mouse_move(t1, None, console("DB0XYZ"), 103, 53));
        assert_eq!(h.visible()[0].text, "DL1ABC: Ulf");
        assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_HIDE_PAUSE));
        // 4 px from where it came up: it goes, and comes after the full pause
        assert!(h.mouse_move(t1, None, console("DB0XYZ"), 104, 50));
        assert!(h.visible().is_empty());
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        // each move far enough from there restarts the pause
        let t2 = t1 + Duration::from_millis(300);
        h.mouse_move(t2, None, console("DB0XYZ"), 101, 50);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        h.mouse_move(t2, None, console("DB0XYZ"), 110, 50);
        assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
        assert!(h.tick(t2 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(h.visible()[0].text, "DB0XYZ");
        // without text nothing shows, and small moves do not start it again
        let t3 = t2 + Duration::from_secs(1);
        assert!(h.mouse_move(t3, None, console(""), 120, 50));
        assert!(!h.tick(t3 + HINT_PAUSE, &f, BOUNDS));
        assert!(h.visible().is_empty());
        assert!(!h.mouse_move(t3 + HINT_PAUSE, None, console("DL1ABC"), 122, 52));
        assert_eq!(h.deadline(), None);
        // a console hint does not shorten the pause of the next control
        h.mouse_move(t3, None, console("DL1ABC"), 130, 50);
        h.tick(t3 + HINT_PAUSE, &f, BOUNDS);
        let t4 = t3 + Duration::from_secs(2);
        h.mouse_move(t4, t("a", "Verbinden", A), None, 20, 15);
        assert_eq!(h.deadline(), Some(t4 + HINT_PAUSE));
    }

    #[test]
    fn clicks_keys_and_leaving_keep_a_console_hint_and_its_place() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        // a click or a key: the hint stays until it hides by time
        assert!(!h.input());
        assert!(!h.key_down());
        assert_eq!(h.visible()[0].text, "DL1ABC");
        assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_HIDE_PAUSE));
        // the mouse leaving the window or moving where no hints are (a menu open) leaves it
        // too, until it hides by time
        let t1 = t0 + Duration::from_secs(1);
        assert!(!h.leave());
        assert!(!h.mouse_move(t1, None, None, 500, 300));
        assert_eq!(h.visible()[0].text, "DL1ABC");
        assert!(h.tick(t0 + HINT_PAUSE + HINT_HIDE_PAUSE, &f, BOUNDS));
        assert!(h.visible().is_empty());
        // back near where it came up nothing starts, 4 px away the pause runs
        assert!(!h.mouse_move(t1, None, console("DL1ABC"), 102, 51));
        assert_eq!(h.deadline(), None);
        assert!(!h.mouse_move(t1, None, console("DL1ABC"), 100, 54));
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        // leaving before it came: it does not come, and its place is forgotten
        assert!(!h.leave());
        assert_eq!(h.deadline(), None);
        assert!(!h.mouse_move(t1, None, console("DL1ABC"), 101, 51));
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        // the program losing the focus hides it at once; its place stays
        h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
        assert!(h.cancel());
        assert!(h.visible().is_empty());
        h.mouse_move(t1, None, console("DL1ABC"), 100, 54);
        assert_eq!(h.deadline(), None);
        // another console's hint is not held back by this place
        let other =
            Some(Target { moves: Some(4), ..Target::new("con2".into(), "x".into(), BOUNDS) });
        h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
        let t2 = t1 + Duration::from_secs(1);
        h.mouse_move(t2, None, other, 100, 54);
        assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
        // other controls' hints still go with a click
        h.mouse_move(t2, t("a", "Eins", A), None, 20, 15);
        h.tick(t2 + HINT_PAUSE, &f, BOUNDS);
        assert!(h.input());
        assert!(h.visible().is_empty());
    }

    /// The texts of the hints painted, bottom to top.
    fn texts(h: &HintState) -> Vec<&str> {
        h.visible().iter().map(|h| h.text.as_str()).collect()
    }

    #[test]
    fn console_and_application_hints_show_side_by_side() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        // over the console the application's hint control is the console, without a hint text
        let app_con = || t("con", "", BOUNDS);
        h.mouse_move(t0, app_con(), console("DL1ABC"), 100, 50);
        assert!(h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(texts(&h), ["DL1ABC"]);
        // onto a toolbar button: the console's hint stays, the button's comes after the full
        // pause (the console's did not make hints active) and lies above it
        let t1 = t0 + Duration::from_secs(1);
        assert!(!h.mouse_move(t1, t("a", "Verbinden", A), None, 20, 15));
        assert_eq!(texts(&h), ["DL1ABC"]);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(texts(&h), ["DL1ABC", "Verbinden"]);
        // a click takes only the button's
        assert!(h.input());
        assert_eq!(texts(&h), ["DL1ABC"]);
        let t2 = t1 + Duration::from_secs(1);
        h.mouse_move(t2, t("a", "Verbinden", A), None, 21, 15);
        h.tick(t2 + HINT_PAUSE, &f, BOUNDS);
        assert_eq!(texts(&h), ["DL1ABC", "Verbinden"]);
        // each hides by its own timer
        let gone = t0 + HINT_PAUSE + HINT_HIDE_PAUSE;
        assert_eq!(h.deadline(), Some(gone));
        assert!(h.tick(gone, &f, BOUNDS));
        assert_eq!(texts(&h), ["Verbinden"]);
        assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE + HINT_HIDE_PAUSE));
        // back onto the console: the button's hint goes at once (another hint control), the
        // console's comes after the full pause; the console has no hint text of the
        // application's, so the next control waits the full pause again
        let t3 = gone + Duration::from_secs(1);
        assert!(h.mouse_move(t3, app_con(), console("DB0XYZ"), 110, 50));
        assert!(h.visible().is_empty());
        assert_eq!(h.deadline(), Some(t3 + HINT_SHORT_PAUSE));
        assert!(!h.tick(t3 + HINT_SHORT_PAUSE, &f, BOUNDS));
        assert_eq!(h.deadline(), Some(t3 + HINT_PAUSE));
        assert!(h.tick(t3 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(texts(&h), ["DB0XYZ"]);
        let t4 = t3 + Duration::from_secs(1);
        h.mouse_move(t4, t("b", "Trennen", B), None, 80, 15);
        assert_eq!(h.deadline(), Some(t4 + HINT_PAUSE));
        h.tick(t4 + HINT_PAUSE, &f, BOUNDS);
        assert_eq!(texts(&h), ["DB0XYZ", "Trennen"]);
        // the program losing the focus hides both
        assert!(h.cancel());
        assert!(h.visible().is_empty() && h.deadline().is_none());
    }

    #[test]
    fn each_console_has_its_own_hint() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let other = |text: &str| {
            Some(Target { moves: Some(4), ..Target::new("con2".into(), text.into(), BOUNDS) })
        };
        let t0 = Instant::now();
        h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        // straight onto another console: the first one's hint stays, the second's comes after
        // the full pause and lies above it
        let t1 = t0 + Duration::from_secs(1);
        assert!(!h.mouse_move(t1, None, other("DB0XYZ"), 101, 300));
        assert_eq!(texts(&h), ["DL1ABC"]);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(texts(&h), ["DL1ABC", "DB0XYZ"]);
        // each hides by its own timer
        let gone = t0 + HINT_PAUSE + HINT_HIDE_PAUSE;
        assert_eq!(h.deadline(), Some(gone));
        assert!(h.tick(gone, &f, BOUNDS));
        assert_eq!(texts(&h), ["DB0XYZ"]);
        // back near where the first one's came up: nothing starts there, the second's stays
        let t2 = gone + Duration::from_millis(100);
        assert!(!h.mouse_move(t2, None, console("DL1ABC"), 102, 52));
        assert_eq!(texts(&h), ["DB0XYZ"]);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE + HINT_HIDE_PAUSE));
        // farther away it starts; leaving for the other console before it came drops it there
        assert!(!h.mouse_move(t2, None, console("DL1ABC"), 110, 50));
        assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
        assert!(!h.mouse_move(t2, None, other("DB0XYZ"), 103, 302));
        assert!(!h.tick(t2 + HINT_PAUSE, &f, BOUNDS));
        assert_eq!(texts(&h), ["DB0XYZ"]);
        // the program losing the focus hides every console's hint
        assert!(h.cancel());
        assert!(h.visible().is_empty() && h.deadline().is_none());
    }

    #[test]
    fn the_key_hint_lies_above_a_console_hint() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        // Ctrl+H: the key leaves the console's hint, the key hint comes above it
        assert!(!h.key_down());
        assert!(h.show_key_hint("DB0ABC", 5, 30, &f, BOUNDS));
        assert_eq!(texts(&h), ["DL1ABC", "DB0ABC"]);
        // the next key takes only the key hint
        assert!(h.key_down());
        assert_eq!(texts(&h), ["DL1ABC"]);
    }

    #[test]
    fn shows_after_pause_and_hides() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        assert!(!h.mouse_move(t0, t("a", "Verbinden", A), None, 20, 15));
        assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE));
        // moving inside the control before the hint showed restarts the pause (stale cursor rect)
        let t1 = t0 + Duration::from_millis(300);
        h.mouse_move(t1, t("a", "Verbinden", A), None, 21, 15);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        assert!(!h.tick(t1 + Duration::from_millis(499), &f, BOUNDS));
        assert!(h.visible().is_empty());
        assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
        let hint = h.visible()[0];
        assert_eq!(hint.text, "Verbinden");
        assert_eq!((hint.rect.x, hint.rect.y), (21, 15 + 31));
        // now moves inside the cursor rect leave it alone
        let t2 = t1 + HINT_PAUSE;
        assert!(!h.mouse_move(t2, t("a", "Verbinden", A), None, 30, 20));
        assert_eq!(h.deadline(), Some(t2 + HINT_HIDE_PAUSE));
        assert!(h.tick(t2 + HINT_HIDE_PAUSE, &f, BOUNDS));
        assert!(h.visible().is_empty());
        assert_eq!(h.deadline(), None);
        // still active: the next control shows after the short pause
        let t3 = t2 + HINT_HIDE_PAUSE + Duration::from_secs(1);
        h.mouse_move(t3, t("b", "Trennen", B), None, 80, 15);
        assert_eq!(h.deadline(), Some(t3 + HINT_SHORT_PAUSE));
    }

    #[test]
    fn short_pause_between_controls() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        assert!(!h.visible().is_empty());
        let t1 = t0 + Duration::from_secs(1);
        assert!(h.mouse_move(t1, t("b", "Zwei", B), None, 80, 15), "hides at once");
        assert!(h.visible().is_empty());
        assert_eq!(h.deadline(), Some(t1 + HINT_SHORT_PAUSE));
        // over an edit the I-beam's margin applies
        h.set_cursor(CursorIcon::Text);
        h.tick(t1 + HINT_SHORT_PAUSE, &f, BOUNDS);
        assert_eq!(h.visible()[0].text, "Zwei");
        assert_eq!(h.visible()[0].rect.y, 15 + 15);
        // the same control, outside the cursor rect (another toolbar button): short pause too
        let t2 = t1 + Duration::from_secs(1);
        h.mouse_move(t2, t("b", "Drei", A), None, 20, 15);
        assert_eq!(h.deadline(), Some(t2 + HINT_SHORT_PAUSE));
    }

    #[test]
    fn cancelled_by_input_and_leaving() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        assert!(h.cancel());
        assert!(h.visible().is_empty() && h.deadline().is_none());
        assert!(!h.cancel());
        // after a cancel the full pause applies again
        let t1 = t0 + Duration::from_secs(1);
        h.mouse_move(t1, t("a", "Eins", A), None, 20, 15);
        assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
        // no hint control under the mouse
        h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
        assert!(h.mouse_move(t1 + HINT_PAUSE, None, None, 300, 300));
        assert!(h.visible().is_empty() && h.deadline().is_none());
    }

    #[test]
    fn empty_text_shows_nothing() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        let t0 = Instant::now();
        h.mouse_move(t0, t("a", "", A), None, 20, 15);
        assert!(!h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
        assert!(h.visible().is_empty() && h.deadline().is_none());
        // no hint text: the state is cancelled, the next control waits the full pause
        h.mouse_move(t0 + HINT_PAUSE, t("b", "Zwei", B), None, 80, 15);
        assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_PAUSE));
    }

    #[test]
    fn key_hint() {
        let (_fonts, f) = face();
        let mut h = HintState::new();
        assert!(h.show_key_hint("DB0ABC\rName: X|", 5, 30, &f, BOUNDS));
        let k = h.visible()[0].clone();
        assert_eq!(k.text, "DB0ABC\rName: X");
        assert_eq!((k.rect.x, k.rect.y), (5, 30));
        assert_eq!(k.rect.h, 2 * f.height() + 5);
        // mouse clicks leave it, keys remove it
        assert!(!h.cancel());
        assert!(!h.visible().is_empty());
        assert!(h.key_down());
        assert!(h.visible().is_empty());
        // a mouse hint replaces it
        h.show_key_hint("X", 5, 30, &f, BOUNDS);
        let t0 = Instant::now();
        h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
        h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
        assert_eq!(h.visible()[0].text, "Eins");
        h.cancel();
        assert!(h.visible().is_empty());
    }

    #[test]
    fn size_and_lines() {
        let (_fonts, f) = face();
        let lh = f.height();
        let (w, hgt) = hint_size("Wg", &f, MAX_WIDTH);
        assert_eq!((w, hgt), (f.text_width("Wg") + 10, lh + 5));
        assert_eq!(hint_lines("a\rb\r\nc\nd", &f, MAX_WIDTH), ["a", "b", "c", "d"]);
        assert_eq!(hint_size("a\rbb", &f, MAX_WIDTH), (f.text_width("bb") + 10, 2 * lh + 5));
        // word wrap at the maximum width
        let max = f.text_width("eins zwei");
        assert_eq!(hint_lines("eins zwei drei", &f, max), ["eins zwei", "drei"]);
    }

    #[test]
    fn placement_stays_inside() {
        let (_fonts, f) = face();
        let (w, h) = hint_size("Verbinden", &f, MAX_WIDTH);
        assert_eq!(place("Verbinden", &f, 100, 50, 31, BOUNDS), Rect::new(100, 81, w, h));
        // right edge: moved left
        let r = place("Verbinden", &f, 590, 50, 31, BOUNDS);
        assert_eq!((r.x, r.right()), (600 - w, 600));
        // bottom (status bar): above the mouse
        let r = place("Verbinden", &f, 100, 390, 31, BOUNDS);
        assert_eq!(r.bottom(), 390);
        // tiny bounds: left and top win
        let r = place("Verbinden", &f, 5, 5, 31, Rect::new(0, 0, 20, 10));
        assert_eq!((r.x, r.y), (0, 0));
    }

    #[test]
    fn background_reads() {
        let bg = background();
        assert_eq!((bg.width, bg.height), (200, 50));
        // first pixel of the top row (bottom-up file), measured from the bitmap
        assert_eq!(bg.pixels[0], Rgb::new(223, 237, 255));
        assert_eq!(bg.pixels[199], Rgb::new(207, 225, 255));
    }

    #[test]
    fn paints_like_hintu() {
        let (fonts, f) = face();
        let _ = fonts;
        let mut bmp = Bitmap::new(60, 30, Rgb::hex(0xFF00FF));
        let (w, h) = hint_size("Wg", &f, MAX_WIDTH);
        let hint = Hint { text: "Wg".into(), rect: Rect::new(2, 3, w, h) };
        paint(&mut bmp, &hint, &f);
        let r = hint.rect;
        assert_eq!(bmp.get(r.x, r.y), Some(EDGE_LIGHT));
        assert_eq!(bmp.get(r.x, r.bottom() - 2), Some(EDGE_LIGHT));
        assert_eq!(bmp.get(r.right() - 1, r.y), Some(EDGE_DARK));
        assert_eq!(bmp.get(r.x, r.bottom() - 1), Some(EDGE_DARK));
        assert_eq!(bmp.get(r.right(), r.y), Some(Rgb::hex(0xFF00FF)));
        // the client area of a 28 × 21 window, as captured from Paxon (StretchBlt of 200 × 50
        // onto 26 × 19): row 0 samples source row 1, column 0 source column 3
        if (w, h) == (28, 21) {
            assert_eq!(bmp.get(r.x + 1, r.y + 1), Some(Rgb::hex(0xD7E7FF)));
            assert_eq!(bmp.get(r.x + 1, r.y + 3), Some(Rgb::hex(0xCFE1FF)));
            assert_eq!(bmp.get(r.x + 26, r.y + 19), Some(Rgb::hex(0xDFEDFF)));
        }
        // dark text inside
        let dark = (r.y + 2..r.bottom() - 1)
            .flat_map(|y| (r.x + 5..r.right() - 1).map(move |x| (x, y)))
            .filter(|&(x, y)| bmp.get(x, y).is_some_and(|c| c.r() < 0x60))
            .count();
        assert!(dark > 10, "{dark}");
    }

    #[test]
    fn paints_at_scale_two() {
        let (fonts, _) = face();
        let f = hint_face(fonts.at(2));
        let mut bmp = Bitmap::with_scale(60, 30, Rgb::hex(0xFF00FF), 2);
        let hint = Hint { text: "Wg".into(), rect: Rect::new(0, 0, 28, 21) };
        paint(&mut bmp, &hint, &f);
        assert_eq!(bmp.get_px(1, 1), Some(EDGE_LIGHT));
        // sampled in physical pixels: 52 × 38 from 200 × 50, the first one is source (1, 0)
        assert_eq!(bmp.get_px(2, 2), Some(Rgb::hex(0xDFEDFF)));
        assert_eq!(bmp.get_px(55, 41), Some(EDGE_DARK));
    }

    fn form(fonts: &crate::Fonts) -> crate::Control {
        use crate::widget::*;
        use crate::{Control, Rect};
        let mut form =
            Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
        form.child("hint_panel", Kind::Panel(Panel::default()), Rect::new(0, 0, 150, 100), |c| {
            c.hint = "Panel|Langer Text".into();
            c.show_hint = Some(true);
            c.child("button", Kind::Button(Button::default()), Rect::new(10, 10, 75, 25), |_| {});
            c.child(
                "disabled_button",
                Kind::Button(Button::default()),
                Rect::new(10, 40, 75, 25),
                |c| {
                    c.enabled = false;
                    c.hint = "Zwei".into();
                },
            );
            c.child(
                "disabled_label",
                Kind::Label(Label::default()),
                Rect::new(10, 70, 50, 13),
                |c| {
                    c.enabled = false;
                    c.hint = "Etikett".into();
                },
            );
        });
        form.child(
            "plain_panel",
            Kind::Panel(Panel::default()),
            Rect::new(150, 0, 150, 100),
            |c| {
                c.hint = "Ohne".into();
                c.child(
                    "edit",
                    Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                    Rect::new(10, 10, 75, 21),
                    |c| {
                        c.hint = "Eingabe".into();
                        c.show_hint = Some(true);
                    },
                );
            },
        );
        form.child(
            "status_bar",
            Kind::StatusBar(vec![
                Pane { size: 100, ..Default::default() },
                Pane { size: 70, hint: "eff. Baud|x".into(), ..Default::default() },
            ]),
            Rect::new(0, 180, 300, 20),
            |c| {
                c.show_hint = Some(true);
            },
        );
        form.layout(fonts);
        form
    }

    #[test]
    fn inheritance_and_targets() {
        let fonts = Fonts::new(None, &[]);
        let form = form(&fonts);
        let menus = Menus::new(&form, &fonts);
        let at = |x, y| target_at(&form, &menus, x, y);
        // the button inherits `show_hint` and the panel's hint (short part)
        let b1 = at(20, 20).unwrap();
        assert_eq!(b1.text, "Panel");
        assert_eq!(b1.rect, Rect::new(10, 10, 75, 25));
        // a disabled windowed control lets the mouse through to its parent
        let b2 = at(20, 50).unwrap();
        assert_eq!((b2.text.as_str(), b2.rect), ("Panel", Rect::new(0, 0, 150, 100)));
        // a disabled graphic control is found
        assert_eq!(at(20, 75).unwrap().text, "Etikett");
        // no `show_hint` on the plain panel (the form's default is off)
        assert_eq!(at(200, 50), None);
        // its own `show_hint`, on
        let e = at(170, 15).unwrap();
        assert_eq!((e.text.as_str(), e.rect), ("Eingabe", Rect::new(160, 10, 75, 21)));
        assert_ne!(e.key, b1.key);
        // status bar panels: the panel's whole hint and bounds
        let p = at(120, 190).unwrap();
        assert_eq!((p.text.as_str(), p.rect), ("eff. Baud|x", Rect::new(100, 182, 70, 18)));
        let p0 = at(20, 190).unwrap();
        assert_eq!(p0.text, "");
        assert_eq!(p0.key, p.key);
    }

    fn bars(fonts: &crate::Fonts) -> crate::Control {
        use crate::widget::*;
        use crate::{Control, Rect};
        let mut form =
            Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 400, 200));
        form.child(
            "dock",
            Kind::Dock(vec![
                Toolbar {
                    name: "menu_bar".into(),
                    menu_bar: true,
                    items: vec![MenuItem {
                        name: "file_menu".into(),
                        caption: "&Datei".into(),
                        hint: "kein Hinweis".into(),
                        submenu: Some(Vec::new()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                Toolbar {
                    name: "toolbar".into(),
                    row: 1,
                    show_hint: Some(true),
                    items: vec![
                        MenuItem {
                            name: "connect".into(),
                            caption: "Verbinden".into(),
                            hint: "Verbinden (Alt+V)|lang".into(),
                            ..Default::default()
                        },
                        MenuItem {
                            name: "separator".into(),
                            separator: true,
                            ..Default::default()
                        },
                        MenuItem {
                            name: "send".into(),
                            caption: "Senden".into(),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            ]),
            Rect::new(0, 0, 400, 50),
            |_| {},
        );
        form.layout(fonts);
        form
    }

    #[test]
    fn toolbar_items() {
        let fonts = Fonts::new(None, &[]);
        let form = bars(&fonts);
        let menus = Menus::new(&form, &fonts);
        let bar = menus.bar("toolbar").unwrap();
        let rects = bar.item_rects(&menus.face);
        let at = |r: Rect| target_at(&form, &menus, r.x + 2, r.y + 2);
        // the menu bar does not show hints
        let m = menus.bar("menu_bar").unwrap().item_rects(&menus.face)[0];
        assert_eq!(at(m), None);
        // an element with a hint: its short part, the element as cursor rect
        let b1 = at(rects[0]).unwrap();
        assert_eq!((b1.text.as_str(), b1.rect), ("Verbinden (Alt+V)", rects[0]));
        // without a hint: refused, the same control
        let b2 = at(rects[2]).unwrap();
        assert_eq!((b2.text.as_str(), b2.rect), ("", bar.rect));
        assert_eq!(b1.key, b2.key);
    }

    #[test]
    fn drop_targets() {
        let fonts = Fonts::new(None, &[]);
        let form = bars(&fonts);
        let menus = Menus::new(&form, &fonts);
        let bar = menus.bar("toolbar").unwrap();
        let rects = bar.item_rects(&menus.face);
        let at = |x, y| drop_target_at(&form, &menus, x, y);
        // an element of a toolbar, the toolbar beside its elements, the form
        assert_eq!(at(rects[2].x + 2, rects[2].y + 2).as_deref(), Some("send"));
        assert_eq!(at(bar.rect.x + bar.rect.w - 2, bar.rect.y + 2).as_deref(), Some("toolbar"));
        assert_eq!(at(200, 150).as_deref(), Some("form"));
        assert_eq!(at(500, 150), None);
    }
}
