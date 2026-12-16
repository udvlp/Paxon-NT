//! The input line of the main window: a plain text RichEdit that sends what is typed line by
//! line.
//!
//! - Enter sends the paragraph the caret (selection start) is in, colours it in the sent
//!   colour and puts the caret at the start of the next paragraph; after the last one it adds
//!   an empty line first. The text goes to the program with a CR (Ctrl+Shift+Enter: without).
//! - Every char keeps its colour, as a RichEdit does: typed text takes the colour of the char
//!   before it (over a selection: of its first char), line breaks added by Enter the new
//!   colour. Changing the new colour recolours everything.
//! - Down in the last line adds an empty line below a non-empty one and moves there; Tab and
//!   Ctrl+Z do nothing; Ctrl+Shift+letter types `^` and the letter; Ctrl with other letters
//!   than A, X, C, V does nothing; Insert toggles overwrite.
//! - Word wrap and a vertical scroll bar; the view scrolls by lines.
//!
//! Editing itself (caret, selection, clipboard, mouse) is `edit::Editor` on a memo; every change
//! comes back as a `Splice` and the colours follow it. Positions are in the control's
//! coordinates; `r` is its client rectangle (it has no border).

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::edit::{
    self, Clipboard, EditState, Editor, Geometry, Layout, LayoutCache, Measure, Options,
};
use crate::font::Face;
use crate::input::{Key, Mods, MouseButton};
use crate::scrollbar::{self, Range, ScrollBar};
use std::rc::Rc;

/// Default colours: background, new text, sent text.
pub const BACKGROUND: Rgb = Rgb::hex(0xFFFFFF);
pub const NEW_TEXT: Rgb = Rgb::hex(0x000000);
pub const SENT_TEXT: Rgb = Rgb::hex(0xC00000);

/// What an input did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Response {
    /// The input line used the input (otherwise the form may).
    pub handled: bool,
    /// The text changed.
    pub changed: bool,
    pub repaint: bool,
    /// The text to transmit, a paragraph followed by CR (`\r`) unless sent with
    /// Ctrl+Shift+Enter. Line breaks are not part of it: one Enter sends one paragraph.
    pub send: Option<String>,
    /// Shift+Tab: the focus goes back (`WM_NEXTDLGCTL`; Paxon's channel focuses its console).
    pub focus_previous: bool,
    /// Right button released over the text (Paxon's channel shows Cut, Copy, Paste, Delete).
    pub context_menu: bool,
}

impl Response {
    fn handled() -> Self {
        Response { handled: true, ..Response::default() }
    }

    fn from_edit(r: edit::Response) -> Self {
        Response {
            handled: r.handled,
            changed: r.changed,
            repaint: r.repaint || r.changed,
            ..Response::default()
        }
    }
}

/// How to paint: focus (selection and caret are only shown with it) and the caret's blink phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub focused: bool,
    pub caret_visible: bool,
}

/// The input line: text, the colour of every char, caret and scroll state.
#[derive(Debug, Clone)]
pub struct InputLine {
    text: String,
    /// One colour per char of `text`.
    colors: Vec<Rgb>,
    pub state: EditState,
    /// The vertical scroll bar's mouse state.
    pub bar: ScrollBar,
    pub background: Rgb,
    new_color: Rgb,
    pub sent_color: Rgb,
    /// Show the scroll bar always, disabled while nothing scrolls (as Paxon
    /// sets it); otherwise only when the text does not fit.
    pub always_bar: bool,
    /// Overwrite mode (Insert).
    pub overwrite: bool,
    opts: Options,
    /// The last mouse position (for the auto-repeat of the scroll bar).
    mouse: (i32, i32),
    /// While text is dragged over it: the char boundary a drop would go to, where the drop
    /// caret shows (RichEdit's drop caret), focused or not.
    drop_caret: Option<usize>,
    /// The layouts of `text`: the text is never shortened and grows all session long, so it
    /// is laid out once per change, not once per question about it.
    cache: LayoutCache,
}

impl Default for InputLine {
    fn default() -> Self {
        InputLine::new()
    }
}

/// A `Measure` with extra line height.
/// A line as high as the font's line (`Measure::leading`: Paxon.ttf at 12 px has a 14 px line,
/// the bitmap glyphs are 12 px high).
struct Leaded<'a>(&'a dyn Measure);

impl Measure for Leaded<'_> {
    fn char_width(&self, c: char) -> i32 {
        self.0.char_width(c)
    }

    fn line_height(&self) -> i32 {
        let (above, below) = self.0.leading();
        self.0.line_height() + above + below
    }

    fn cache_key(&self) -> Option<(usize, u32)> {
        self.0.cache_key()
    }
}

/// Text as typed or pasted: CR LF and CR become line breaks, other control chars except Tab
/// are dropped.
fn normalize(s: &str) -> String {
    edit::normalize_newlines(s)
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect()
}

impl InputLine {
    pub fn new() -> Self {
        InputLine {
            text: String::new(),
            colors: Vec::new(),
            state: EditState::default(),
            bar: ScrollBar::default(),
            background: BACKGROUND,
            new_color: NEW_TEXT,
            sent_color: SENT_TEXT,
            always_bar: false,
            overwrite: false,
            opts: Options { hide_selection: true, undo: false, ..Options::memo() },
            mouse: (0, 0),
            drop_caret: None,
            cache: LayoutCache::default(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The colour of every char of `text`.
    pub fn colors(&self) -> &[Rgb] {
        &self.colors
    }

    pub fn new_color(&self) -> Rgb {
        self.new_color
    }

    /// The colours of new and of sent text (the settings changed): the text keeps which of
    /// it was sent, in the new colours. (Recolouring all of it in the new colour would make
    /// sent text new: kept across a restart, see `sent`.)
    pub fn set_colors(&mut self, new: Rgb, sent: Rgb) {
        let was = self.sent();
        (self.new_color, self.sent_color) = (new, sent);
        for (c, s) in self.colors.iter_mut().zip(was) {
            *c = if s { sent } else { new };
        }
    }

    /// Replaces the text (all in the new colour), caret at the start, nothing scrolled.
    pub fn set_text(&mut self, text: &str) {
        self.text = normalize(text);
        self.cache.clear();
        self.colors = vec![self.new_color; self.text.chars().count()];
        self.state.reset();
    }

    pub fn clear(&mut self) {
        self.set_text("");
    }

    /// Which chars of `text` are in the sent colour (`sent_color`, unless it is the new one).
    pub fn sent(&self) -> Vec<bool> {
        let sent = self.sent_color != self.new_color;
        self.colors.iter().map(|&c| sent && c == self.sent_color).collect()
    }

    /// A text kept from earlier (across a restart): as `set_text`, the chars `sent` names in
    /// the sent colour, the caret in an empty line after it, where the next line is written.
    /// `sent` is ignored if it does not fit the text.
    pub fn restore(&mut self, text: &str, sent: &[bool]) {
        let fits = sent.len() == text.chars().count();
        if text.is_empty() || text.ends_with('\n') {
            self.set_text(text);
        } else {
            self.set_text(&format!("{text}\n"));
        }
        if fits {
            for (c, &s) in self.colors.iter_mut().zip(sent) {
                if s {
                    *c = self.sent_color;
                }
            }
        }
        let n = self.colors.len();
        (self.state.caret, self.state.anchor) = (n, n);
    }

    fn geometry(&self, m: &dyn Measure, r: Rect) -> Geometry {
        let lh = Leaded(m).line_height().max(1);
        // more paragraphs than lines fit: the bar is there, whatever the wrapping (and no
        // layout of the full width is needed to know)
        Geometry::new(r, lh, self.always_bar, |full| {
            self.text.bytes().filter(|&b| b == b'\n').take(full.rows).count() < full.rows
                && self.layout_in(m, full).lines.len() as i32 * lh <= r.h
        })
    }

    fn layout_in(&self, m: &dyn Measure, g: &Geometry) -> Rc<Layout> {
        self.cache.layout(&self.text, &self.opts, &Leaded(m), Some((g.area.w - 2).max(1)))
    }

    fn range(&self, lay: &Layout, g: &Geometry) -> Range {
        g.range(lay.lines.len(), self.state.top)
    }

    /// The colour typed text gets: that of the first selected char, else of the char before
    /// the caret, else of the first char (RichEdit's insertion point format).
    fn insertion_color(&self) -> Rgb {
        let (a, b) = self.state.selection();
        let at = |i: usize| self.colors.get(i).copied();
        let c = if a < b {
            at(a)
        } else if a > 0 {
            at(a - 1)
        } else {
            at(0)
        };
        c.unwrap_or(self.new_color)
    }

    /// Runs `f` on the editor and makes the colours follow its change in `color`.
    fn edit_with(
        &mut self,
        m: &dyn Measure,
        r: Rect,
        color: Rgb,
        f: impl FnOnce(&mut Editor) -> edit::Response,
    ) -> Response {
        let g = self.geometry(m, r);
        let lm = Leaded(m);
        let er = f(&mut Editor {
            text: &mut self.text,
            state: &mut self.state,
            opts: &self.opts,
            measure: &lm,
            area: g.area,
            cache: Some(&self.cache),
        });
        if let Some(sp) = er.splice {
            self.colors
                .splice(sp.start..sp.start + sp.removed, std::iter::repeat_n(color, sp.inserted));
        }
        debug_assert_eq!(self.colors.len(), self.text.chars().count());
        if er.changed {
            // The scroll bar may have come or gone, and with it the wrapping.
            self.scroll_to_caret(m, r);
        }
        Response::from_edit(er)
    }

    fn edit(
        &mut self,
        m: &dyn Measure,
        r: Rect,
        f: impl FnOnce(&mut Editor) -> edit::Response,
    ) -> Response {
        let color = self.insertion_color();
        self.edit_with(m, r, color, f)
    }

    /// Scrolls so the caret is visible.
    pub fn scroll_to_caret(&mut self, m: &dyn Measure, r: Rect) {
        let g = self.geometry(m, r);
        let lm = Leaded(m);
        Editor {
            text: &mut self.text,
            state: &mut self.state,
            opts: &self.opts,
            measure: &lm,
            area: g.area,
            cache: Some(&self.cache),
        }
        .scroll_to_caret();
    }

    /// A key pressed while the input line has the focus.
    pub fn key(
        &mut self,
        m: &dyn Measure,
        r: Rect,
        key: Key,
        mods: Mods,
        clip: &mut dyn Clipboard,
    ) -> Response {
        match key {
            // Enter sends; Ctrl+Shift+Enter without CR. Ctrl+Enter is not handled by Paxon
            // and reaches the RichEdit as a line feed: a line break, nothing sent.
            Key::Enter if !mods.ctrl => self.send_paragraph(m, r, true),
            Key::Enter if mods.shift => self.send_paragraph(m, r, false),
            Key::Enter => self.insert(m, r, "\n"),
            Key::Tab if mods.shift => Response { focus_previous: true, ..Response::handled() },
            // the input line swallows Tab and its char
            Key::Tab => Response::handled(),
            // (on the Mac, Cmd+Down goes to the end of the text)
            Key::Down if !(self.opts.mac_keys && mods.ctrl) && self.on_last_line(m, r) => {
                self.add_line(m, r)
            }
            Key::Char(c) if mods.ctrl && !mods.alt && c.is_ascii_alphabetic() => {
                let c = c.to_ascii_uppercase();
                if mods.shift {
                    self.insert(m, r, &format!("^{c}"))
                } else if matches!(c, 'A' | 'X' | 'C' | 'V') {
                    self.edit(m, r, |ed| ed.key(Key::Char(c.to_ascii_lowercase()), mods, clip))
                } else {
                    // Ctrl+Z (no undo) and the RichEdit shortcuts (alignment, …)
                    Response::handled()
                }
            }
            Key::Insert if !mods.ctrl && !mods.shift && !mods.alt => {
                self.overwrite = !self.overwrite;
                Response::handled()
            }
            // Alt+Backspace would undo: the input line has no undo (on the Mac, Option+Backspace
            // deletes a word).
            Key::Backspace if mods.alt && !self.opts.mac_keys => Response::handled(),
            Key::Escape | Key::F(_) => Response::default(),
            _ => self.edit(m, r, |ed| ed.key(key, mods, clip)),
        }
    }

    /// Text typed (after keyboard layout and IME); CR, Tab and Ctrl+Z chars are not typed.
    pub fn input(&mut self, m: &dyn Measure, r: Rect, s: &str) -> Response {
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() {
            return Response::default();
        }
        if self.overwrite && !self.state.has_selection() {
            // Overwrites up to the end of the paragraph.
            let caret = self.state.caret;
            let n = s.chars().count();
            let over = self.text.chars().skip(caret).take(n).take_while(|&c| c != '\n').count();
            self.state.anchor = caret + over;
        }
        self.edit(m, r, |ed| ed.input(&s))
    }

    /// Replaces the selection with `text` (Paxon's Ctrl+Shift+digit texts).
    pub fn insert(&mut self, m: &dyn Measure, r: Rect, text: &str) -> Response {
        let s = normalize(text);
        self.edit(m, r, |ed| {
            let (a, b) = ed.state.selection();
            ed.replace_range(a, b, &s)
        })
    }

    /// The caret to the end of the text (Paxon's Ctrl+End).
    pub fn caret_to_end(&mut self, m: &dyn Measure, r: Rect) -> Response {
        let n = self.colors.len();
        self.edit(m, r, |ed| ed.select(n, n))
    }

    /// Edit menu and context menu of the channel.
    pub fn copy(&mut self, m: &dyn Measure, r: Rect, clip: &mut dyn Clipboard) -> Response {
        self.edit(m, r, |ed| ed.copy(clip))
    }

    pub fn cut(&mut self, m: &dyn Measure, r: Rect, clip: &mut dyn Clipboard) -> Response {
        self.edit(m, r, |ed| ed.cut(clip))
    }

    pub fn paste(&mut self, m: &dyn Measure, r: Rect, clip: &mut dyn Clipboard) -> Response {
        self.edit(m, r, |ed| ed.paste(clip))
    }

    pub fn delete(&mut self, m: &dyn Measure, r: Rect, clip: &mut dyn Clipboard) -> Response {
        self.key(m, r, Key::Delete, Mods::default(), clip)
    }

    pub fn select_all(&mut self, m: &dyn Measure, r: Rect) -> Response {
        let n = self.colors.len();
        self.edit(m, r, |ed| ed.select(0, n))
    }

    /// Text dragged over (`x`, `y`): the drop caret goes to the char boundary there. Returns
    /// whether it moved.
    pub fn drag_over(&mut self, m: &dyn Measure, r: Rect, x: i32, y: i32) -> bool {
        let g = self.geometry(m, r);
        let lm = Leaded(m);
        let at = Editor {
            text: &mut self.text,
            state: &mut self.state,
            opts: &self.opts,
            measure: &lm,
            area: g.area,
            cache: Some(&self.cache),
        }
        .position_at(x, y);
        self.drop_caret.replace(at) != Some(at)
    }

    /// The drag has left or ended: no drop caret. Returns whether there was one.
    pub fn drag_leave(&mut self) -> bool {
        self.drop_caret.take().is_some()
    }

    /// Where the drop caret is, while text is dragged over.
    pub fn drop_caret(&self) -> Option<usize> {
        self.drop_caret
    }

    /// Text dropped at (`x`, `y`) (dragged from the console): inserted there and
    /// selected.
    pub fn drop_text(&mut self, m: &dyn Measure, r: Rect, x: i32, y: i32, text: &str) -> Response {
        self.drop_caret = None;
        self.edit(m, r, |ed| {
            ed.mouse_down(x, y, false, 1);
            ed.mouse_up()
        });
        let s = normalize(text);
        let at = self.state.caret;
        let mut resp = self.insert(m, r, &s);
        let n = s.chars().count();
        self.edit(m, r, |ed| ed.select(at, at + n));
        resp.repaint = true;
        resp
    }

    /// Whether the selection start is in the last line of the layout.
    fn on_last_line(&self, m: &dyn Measure, r: Rect) -> bool {
        let lay = self.layout_in(m, &self.geometry(m, r));
        lay.line_of(self.state.selection().0.min(lay.len())) + 1 >= lay.lines.len()
    }

    /// Down in the last line: `Lines.Add ('')` adds a line break after a non-empty last line
    /// and leaves the caret behind it; after an empty one nothing happens.
    fn add_line(&mut self, m: &dyn Measure, r: Rect) -> Response {
        let n = self.colors.len();
        if n == 0 || self.text.ends_with('\n') {
            return Response::handled();
        }
        let color = self.colors[n - 1];
        self.edit_with(m, r, color, |ed| ed.replace_range(n, n, "\n"))
    }

    /// Enter: the paragraph of the selection start in the sent colour, the caret to the start
    /// of the next paragraph (a new one in the new colour after the last), the text reported.
    fn send_paragraph(&mut self, m: &dyn Measure, r: Rect, with_cr: bool) -> Response {
        let chars: Vec<char> = self.text.chars().collect();
        let n = chars.len();
        let s = self.state.selection().0.min(n);
        let b = chars[..s].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        let e = chars[s..].iter().position(|&c| c == '\n').map_or(n, |i| s + i);
        self.colors[b..e].iter_mut().for_each(|c| *c = self.sent_color);
        let mut resp = if e == n {
            let color = self.new_color;
            self.edit_with(m, r, color, |ed| ed.replace_range(n, n, "\n"))
        } else {
            self.edit(m, r, |ed| ed.select(e + 1, e + 1))
        };
        let mut text: String = chars[b..e].iter().collect();
        if with_cr {
            text.push('\r');
        }
        resp.send = Some(text);
        resp.handled = true;
        resp.repaint = true;
        resp
    }

    /// Mouse button pressed at (`x`, `y`); `clicks` = 2 for a double click.
    #[allow(clippy::too_many_arguments)]
    pub fn mouse_down(
        &mut self,
        m: &dyn Measure,
        r: Rect,
        x: i32,
        y: i32,
        button: MouseButton,
        shift: bool,
        clicks: u32,
    ) -> Response {
        self.mouse = (x, y);
        if button != MouseButton::Left {
            // A RichEdit does not move the caret on a right click.
            return Response::handled();
        }
        let g = self.geometry(m, r);
        if let Some(bar) = g.bar.filter(|b| b.contains(x, y)) {
            let lay = self.layout_in(m, &g);
            let range = self.range(&lay, &g);
            let out = self.bar.mouse_down(bar, true, &range, x, y);
            let scrolled =
                out.scroll.is_some_and(|s| self.scroll_to(s.apply(&range, g.rows as i32)));
            return Response { repaint: out.repaint || scrolled, ..Response::handled() };
        }
        self.edit(m, r, |ed| ed.mouse_down(x, y, shift, clicks))
    }

    /// The mouse moved: hover and thumb drag of the scroll bar, selecting while the button is
    /// down in the text.
    pub fn mouse_move(&mut self, m: &dyn Measure, r: Rect, x: i32, y: i32) -> Response {
        self.mouse = (x, y);
        let g = self.geometry(m, r);
        let mut repaint = false;
        if let Some(bar) = g.bar {
            let lay = self.layout_in(m, &g);
            let range = self.range(&lay, &g);
            let out = self.bar.mouse_move(bar, true, &range, x, y);
            repaint = out.repaint
                || out.scroll.is_some_and(|s| self.scroll_to(s.apply(&range, g.rows as i32)));
            if self.bar.captured() {
                return Response { repaint, ..Response::handled() };
            }
        }
        let mut resp = self.edit(m, r, |ed| ed.mouse_move(x, y));
        resp.repaint |= repaint;
        resp.handled |= repaint;
        resp
    }

    /// Mouse button released; the right button asks for the context menu.
    pub fn mouse_up(
        &mut self,
        m: &dyn Measure,
        r: Rect,
        x: i32,
        y: i32,
        button: MouseButton,
    ) -> Response {
        self.mouse = (x, y);
        match button {
            MouseButton::Left => {
                let repaint = self.bar.mouse_up();
                let mut resp = self.edit(m, r, |ed| ed.mouse_up());
                resp.handled = true;
                resp.repaint |= repaint;
                resp
            }
            MouseButton::Right => {
                let on_bar = self.geometry(m, r).bar.is_some_and(|b| b.contains(x, y));
                Response { context_menu: !on_bar, ..Response::handled() }
            }
            MouseButton::Middle => Response::default(),
        }
    }

    /// The mouse left the control. Returns whether to repaint.
    pub fn mouse_leave(&mut self) -> bool {
        self.bar.mouse_leave()
    }

    /// The left button is held: on the scroll bar or selecting (`tick` repeats).
    pub fn captured(&self) -> bool {
        self.bar.captured() || self.state.dragging()
    }

    /// Timer while the left button is held: the scroll bar repeats, a selection beyond the
    /// edge scrolls on. Returns whether to repaint.
    pub fn tick(&mut self, m: &dyn Measure, r: Rect) -> bool {
        let (x, y) = self.mouse;
        let g = self.geometry(m, r);
        if let Some(bar) = g.bar.filter(|_| self.bar.captured()) {
            let lay = self.layout_in(m, &g);
            let range = self.range(&lay, &g);
            return self
                .bar
                .repeat(bar, true, &range, x, y)
                .is_some_and(|s| self.scroll_to(s.apply(&range, g.rows as i32)));
        }
        self.state.dragging() && self.edit(m, r, |ed| ed.drag_tick()).repaint
    }

    /// Mouse wheel: scrolls `lines` up (negative: down). Returns whether to repaint.
    pub fn wheel(&mut self, m: &dyn Measure, r: Rect, lines: i32) -> bool {
        let g = self.geometry(m, r);
        let lm = Leaded(m);
        Editor {
            text: &mut self.text,
            state: &mut self.state,
            opts: &self.opts,
            measure: &lm,
            area: g.area,
            cache: Some(&self.cache),
        }
        .wheel(lines)
    }

    /// Sets the first visible line; returns whether it changed.
    fn scroll_to(&mut self, top: i32) -> bool {
        let top = top.max(0) as usize;
        std::mem::replace(&mut self.state.top, top) != top
    }

    /// The caret's rectangle in the coordinates of `r` (for the IME's candidate window).
    pub fn caret_rect(&self, m: &dyn Measure, r: Rect) -> Rect {
        let g = self.geometry(m, r);
        let lay = self.layout_in(m, &g);
        let caret = self.state.caret.min(lay.len());
        let top = self.state.top.min(lay.lines.len() - 1);
        let after_wrap = self.state.caret_after_wrap();
        let row = lay.caret_line(caret, after_wrap) as i32 - top as i32;
        let lh = lay.line_height;
        let x = g.text.x + 1 - self.state.scroll_x + lay.caret_x(caret, after_wrap);
        Rect::new(x, g.text.y + row * lh, 1, lh)
    }

    /// The scroll bar's rectangle and range, if it is shown.
    pub fn scroll_bar(&self, m: &dyn Measure, r: Rect) -> Option<(Rect, Range)> {
        let g = self.geometry(m, r);
        let lay = self.layout_in(m, &g);
        g.bar.map(|b| (b, self.range(&lay, &g)))
    }
}

/// Paints the input line into `r` (its client rectangle): background, text in its colours,
/// selection and caret while focused, the scroll bar.
pub fn paint(bmp: &mut Bitmap, face: &Face, r: Rect, input: &InputLine, look: Look) {
    if look.focused
        && let Some(pre) = edit::with_preedit(&input.text, &input.state)
    {
        // The IME composition as if typed at the caret (in the colour typing would give),
        // scrolled into view and underlined.
        let (caret, end) = pre.range;
        let color = input.insertion_color();
        let mut shown = input.clone();
        shown.text = pre.text;
        shown.state = pre.state;
        shown.cache.clear();
        shown.colors.splice(caret..caret, std::iter::repeat_n(color, end - caret));
        shown.scroll_to_caret(face, r);
        paint(
            bmp,
            face,
            r,
            &shown,
            Look { caret_visible: look.caret_visible && pre.caret_shown, ..look },
        );
        let g = shown.geometry(face, r);
        let lay = shown.layout_in(face, &g);
        let top = shown.state.top.min(lay.lines.len() - 1);
        edit::underline(
            bmp,
            &lay,
            g.text,
            g.text.x + 1 - shown.state.scroll_x,
            g.text.y,
            top,
            pre.range,
            color,
        );
        return;
    }
    let g = input.geometry(face, r);
    let lay = input.layout_in(face, &g);
    bmp.fill_rect(g.text, input.background);
    let st = &input.state;
    let (sa, sb) = st.selection();
    let show_sel = sa != sb && look.focused;
    // the text at x 1
    let at = edit::Origin {
        clip: g.text,
        x: g.text.x + 1 - st.scroll_x,
        y: g.text.y,
        top: st.top.min(lay.lines.len() - 1),
    };
    // while text is dragged over: the drop caret instead of the caret, focused or not; the
    // caret at the end of a line wrapped inside a word (not the drop caret)
    let caret = match input.drop_caret {
        Some(at) => Some((at, false)),
        None => (look.focused && look.caret_visible).then(|| (st.caret, st.caret_after_wrap())),
    };
    let style = edit::Style {
        color_at: &|i| input.colors[i],
        text_dy: face.leading().0,
        selection: show_sel.then_some((sa, sb)),
        caret,
    };
    edit::paint_text(bmp, face, &lay, at, &style);
    if let Some(bar) = g.bar {
        scrollbar::paint(bmp, bar, true, &input.range(&lay, &g), &input.bar, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::MemoryClipboard;

    /// Every char 6 px wide, lines 13 px high.
    struct Mono;

    impl Measure for Mono {
        fn char_width(&self, _: char) -> i32 {
            6
        }

        fn line_height(&self) -> i32 {
            13
        }
    }

    /// 62 px wide: 10 chars per line, 7 with the scroll bar; 2 lines fit.
    const R: Rect = Rect::new(0, 0, 62, 29);

    struct T {
        il: InputLine,
        clip: MemoryClipboard,
    }

    const RED: Rgb = SENT_TEXT;
    const BLACK: Rgb = NEW_TEXT;

    impl T {
        fn new() -> T {
            // the PC's keys on every system
            let mut il = InputLine::new();
            il.opts.mac_keys = false;
            T { il, clip: MemoryClipboard::default() }
        }

        fn key(&mut self, k: Key, m: Mods) -> Response {
            self.il.key(&Mono, R, k, m, &mut self.clip)
        }

        fn k(&mut self, k: Key) -> Response {
            self.key(k, Mods::default())
        }

        fn ctrl(&mut self, k: Key) -> Response {
            self.key(k, Mods { ctrl: true, ..Mods::default() })
        }

        fn ctrl_shift(&mut self, k: Key) -> Response {
            self.key(k, Mods { ctrl: true, shift: true, alt: false })
        }

        fn typ(&mut self, s: &str) -> Response {
            self.il.input(&Mono, R, s)
        }

        fn enter(&mut self) -> Option<String> {
            self.k(Key::Enter).send
        }

        fn text(&self) -> &str {
            self.il.text()
        }

        /// The colours as a string: `n` new, `s` sent, `?` other.
        fn colors(&self) -> String {
            self.il
                .colors()
                .iter()
                .map(|&c| {
                    if c == BLACK {
                        'n'
                    } else if c == RED {
                        's'
                    } else {
                        '?'
                    }
                })
                .collect()
        }

        fn caret(&self) -> usize {
            self.il.state.caret
        }

        fn at(&mut self, i: usize) -> &mut Self {
            self.il.state.caret = i;
            self.il.state.anchor = i;
            self
        }
    }

    /// The Mac's text keys in the input line: Option+Backspace deletes a word (it does not
    /// undo, there is no undo), Cmd+Down goes to the end and adds no line.
    #[test]
    fn mac_text_keys_in_the_input_line() {
        let mut t = T::new();
        t.il.opts.mac_keys = true;
        let (cmd, option) =
            (Mods { ctrl: true, ..Mods::default() }, Mods { alt: true, ..Mods::default() });
        t.typ("ab cd");
        t.key(Key::Backspace, option);
        assert_eq!(t.text(), "ab ");
        t.at(0).key(Key::Down, cmd);
        assert_eq!((t.text(), t.caret()), ("ab ", 3));
        t.key(Key::Left, cmd);
        assert_eq!(t.caret(), 0);
        // the PC's Down in the last line still adds one
        t.at(3).k(Key::Down);
        assert_eq!(t.text(), "ab \n");
    }

    #[test]
    fn a_restored_text_keeps_what_was_sent() {
        let mut il = InputLine::new();
        il.restore("ab\ncd", &[true, true, false, false, false]);
        // the caret in an empty line after the text
        assert_eq!(il.text(), "ab\ncd\n");
        assert_eq!(il.sent(), [true, true, false, false, false, false]);
        assert_eq!(il.colors()[0], SENT_TEXT);
        assert_eq!(il.state.selection(), (6, 6));
        // a text that ends in an empty line already: no second one
        il.restore("ab\n", &[true, true, false]);
        assert_eq!((il.text(), il.state.selection()), ("ab\n", (3, 3)));
        // nothing kept: no line
        il.restore("", &[]);
        assert_eq!(il.text(), "");
        // marks that do not fit the text: all of it new
        il.restore("xy", &[true]);
        assert_eq!(il.sent(), [false, false, false]);
        // both colours alike: nothing counts as sent
        il.sent_color = il.new_color;
        il.restore("ab", &[true, false]);
        assert_eq!(il.sent(), [false, false, false]);
    }

    #[test]
    fn typing_in_the_new_colour() {
        let mut t = T::new();
        let r = t.typ("hello");
        assert!(r.handled && r.changed && r.repaint);
        assert_eq!(t.text(), "hello");
        assert_eq!(t.colors(), "nnnnn");
        assert_eq!(t.caret(), 5);
        // CR, Tab and Ctrl+Z chars are not typed.
        assert!(!t.typ("\r\t\u{1a}").handled);
        assert_eq!(t.text(), "hello");
    }

    #[test]
    fn enter_sends_the_line_and_colours_it() {
        let mut t = T::new();
        t.typ("CQ DL1ABC");
        assert_eq!(t.enter().as_deref(), Some("CQ DL1ABC\r"));
        assert_eq!(t.text(), "CQ DL1ABC\n");
        assert_eq!(t.colors(), "sssssssssn");
        assert_eq!(t.caret(), 10);
        // The next line is typed in the new colour.
        t.typ("ok");
        assert_eq!(t.colors(), "sssssssssnnn");
        assert_eq!(t.enter().as_deref(), Some("ok\r"));
        assert_eq!(t.text(), "CQ DL1ABC\nok\n");
        // Enter on the empty last line sends an empty line.
        assert_eq!(t.enter().as_deref(), Some("\r"));
        assert_eq!(t.text(), "CQ DL1ABC\nok\n\n");
    }

    #[test]
    fn enter_in_an_earlier_line_sends_it_again() {
        let mut t = T::new();
        t.typ("one");
        t.enter();
        t.typ("two");
        t.enter();
        // Caret in the middle of the first line: the whole line, the caret to the next one.
        t.at(1);
        assert_eq!(t.enter().as_deref(), Some("one\r"));
        assert_eq!(t.caret(), 4);
        assert_eq!(t.text(), "one\ntwo\n");
        // A selection: the paragraph of its start.
        t.il.state.anchor = 5;
        t.il.state.caret = 1;
        assert_eq!(t.enter().as_deref(), Some("one\r"));
        assert_eq!((t.il.state.anchor, t.caret()), (4, 4));
        // The response asks for a repaint but the text did not change.
        let r = t.at(0).k(Key::Enter);
        assert!(r.handled && r.repaint && !r.changed);
    }

    #[test]
    fn ctrl_shift_enter_sends_without_cr_and_ctrl_enter_breaks_the_line() {
        let mut t = T::new();
        t.typ("abc");
        assert_eq!(t.ctrl_shift(Key::Enter).send.as_deref(), Some("abc"));
        assert_eq!(t.text(), "abc\n");
        t.typ("de");
        let r = t.ctrl(Key::Enter);
        assert_eq!(r.send, None);
        assert!(r.changed);
        assert_eq!(t.text(), "abc\nde\n");
        assert_eq!(t.colors(), "sssnnnn");
        // Shift+Enter sends with CR.
        t.typ("f");
        let r = t.key(Key::Enter, Mods { shift: true, ..Mods::default() });
        assert_eq!(r.send.as_deref(), Some("f\r"));
    }

    #[test]
    fn typing_takes_the_colour_before_the_caret() {
        let mut t = T::new();
        t.typ("abc");
        t.enter();
        // At the end of the sent line: sent colour, as a RichEdit does.
        t.at(3).typ("X");
        assert_eq!(t.text(), "abcX\n");
        assert_eq!(t.colors(), "ssssn");
        // At the start: the colour of the first char.
        t.at(0).typ("Y");
        assert_eq!(t.colors(), "sssssn");
        // Over a selection: the colour of its first char.
        t.il.state.anchor = 5;
        t.il.state.caret = 3;
        t.typ("Z");
        assert_eq!(t.text(), "YabZ\n");
        assert_eq!(t.colors(), "ssssn");
        // New colours: sent text stays sent, in the new sent colour, the rest takes the new
        // colour.
        let (new, sent) = (Rgb::hex(0x123456), Rgb::hex(0x00FF00));
        t.il.set_colors(new, sent);
        assert_eq!(t.il.colors(), [sent, sent, sent, sent, new]);
        assert_eq!(t.il.sent(), [true, true, true, true, false]);
        t.at(4).typ("n");
        assert_eq!(t.il.colors(), [sent, sent, sent, sent, sent, new], "the colour before");
        t.at(5).enter();
        t.typ("x");
        assert_eq!(t.il.colors().last(), Some(&new), "written after the send");
    }

    #[test]
    fn deleting_keeps_colours_in_step() {
        let mut t = T::new();
        t.typ("abc");
        t.enter();
        t.typ("de");
        assert_eq!(t.colors(), "sssnnn");
        t.at(2).k(Key::Backspace);
        assert_eq!(t.text(), "ac\nde");
        assert_eq!(t.colors(), "ssnnn");
        // Joining the lines.
        t.at(2).k(Key::Delete);
        assert_eq!(t.text(), "acde");
        assert_eq!(t.colors(), "ssnn");
        t.key(Key::Char('a'), Mods { ctrl: true, ..Mods::default() });
        t.k(Key::Delete);
        assert_eq!(t.text(), "");
        assert_eq!(t.colors(), "");
        // Empty: the new colour.
        t.typ("x");
        assert_eq!(t.colors(), "n");
    }

    #[test]
    fn down_in_the_last_line_adds_one() {
        let mut t = T::new();
        t.typ("abc");
        t.at(1);
        let r = t.k(Key::Down);
        assert!(r.changed);
        assert_eq!(t.text(), "abc\n");
        assert_eq!(t.caret(), 4);
        // After an empty last line nothing happens.
        let r = t.k(Key::Down);
        assert!(r.handled && !r.changed);
        assert_eq!(t.text(), "abc\n");
        // Not in the last line: the caret moves down.
        t.at(0);
        t.k(Key::Down);
        assert_eq!(t.caret(), 4);
        // Nothing on an empty text.
        let mut e = T::new();
        assert!(!e.k(Key::Down).changed);
        assert_eq!(e.text(), "");
        // The last line of the layout counts: a wrapped paragraph is several lines.
        let mut w = T::new();
        w.typ("aaaa bbbb cccc");
        w.at(2);
        w.k(Key::Down);
        assert_eq!((w.text(), w.caret()), ("aaaa bbbb cccc", 12));
        w.k(Key::Down);
        assert_eq!(w.text(), "aaaa bbbb cccc\n");
    }

    #[test]
    fn swallowed_and_special_keys() {
        let mut t = T::new();
        t.typ("ab");
        // Tab does nothing; Shift+Tab hands the focus back.
        let r = t.k(Key::Tab);
        assert!(r.handled && !r.changed && !r.focus_previous);
        assert!(t.key(Key::Tab, Mods { shift: true, ..Mods::default() }).focus_previous);
        // Ctrl+Shift+letter types ^ and the letter.
        t.ctrl_shift(Key::Char('c'));
        assert_eq!(t.text(), "ab^C");
        // Ctrl+Z and other Ctrl letters do nothing (no undo).
        for c in ['z', 'b', 'e', 'l', 'r'] {
            let r = t.ctrl(Key::Char(c));
            assert!(r.handled && !r.changed);
        }
        assert!(t.key(Key::Backspace, Mods { alt: true, ..Mods::default() }).handled);
        assert_eq!(t.text(), "ab^C");
        // Escape and function keys are left to the form.
        assert!(!t.k(Key::Escape).handled);
        assert!(!t.k(Key::F(11)).handled);
        // Ctrl+Alt (AltGr) letters are not shortcuts.
        assert!(!t.key(Key::Char('q'), Mods { ctrl: true, alt: true, shift: false }).handled);
    }

    #[test]
    fn insert_toggles_overwrite() {
        let mut t = T::new();
        t.typ("abc");
        t.enter();
        t.typ("de");
        t.k(Key::Insert);
        assert!(t.il.overwrite);
        t.at(1).typ("XY");
        assert_eq!(t.text(), "aXY\nde");
        // Not past the end of the paragraph.
        t.at(2).typ("123");
        assert_eq!(t.text(), "aX123\nde");
        assert_eq!(t.colors(), "sssssnnn");
        t.k(Key::Insert);
        t.at(0).typ("_");
        assert_eq!(t.text(), "_aX123\nde");
    }

    #[test]
    fn clipboard_and_multi_line_paste() {
        let mut t = T::new();
        t.typ("ab");
        t.enter();
        t.clip.0 = Some("line 1\r\nline 2\rline 3".into());
        t.ctrl(Key::Char('v'));
        assert_eq!(t.text(), "ab\nline 1\nline 2\nline 3");
        assert_eq!(t.colors(), format!("ssn{}", "n".repeat(20)));
        // Enter sends only the paragraph of the caret.
        assert_eq!(t.enter().as_deref(), Some("line 3\r"));
        t.at(4);
        assert_eq!(t.enter().as_deref(), Some("line 1\r"));
        assert_eq!(t.caret(), 10);
        // Copy, cut, select all, delete from the menu.
        t.il.select_all(&Mono, R);
        t.il.copy(&Mono, R, &mut t.clip);
        assert_eq!(t.clip.0.as_deref(), Some("ab\nline 1\nline 2\nline 3\n"));
        t.il.state.anchor = 0;
        t.il.state.caret = 3;
        t.il.cut(&Mono, R, &mut t.clip);
        assert_eq!(t.clip.0.as_deref(), Some("ab\n"));
        assert_eq!(t.colors().len(), t.text().chars().count());
        t.il.state.anchor = 0;
        t.il.state.caret = 7;
        t.il.delete(&Mono, R, &mut t.clip);
        assert_eq!(t.text(), "line 2\nline 3\n");
        t.il.paste(&Mono, R, &mut t.clip);
        assert_eq!(t.text(), "ab\nline 2\nline 3\n");
        // inserted text (Ctrl+Shift+digit texts): CR becomes a line break.
        t.il.caret_to_end(&Mono, R);
        t.il.insert(&Mono, R, "73\r");
        assert_eq!(t.text(), "ab\nline 2\nline 3\n73\n");
    }

    #[test]
    fn caret_moves() {
        let mut t = T::new();
        t.typ("one");
        t.enter();
        t.typ("two");
        t.k(Key::Home);
        assert_eq!(t.caret(), 4);
        t.k(Key::Up);
        assert_eq!(t.caret(), 0);
        t.k(Key::End);
        assert_eq!(t.caret(), 3);
        t.ctrl(Key::End);
        assert_eq!(t.caret(), 7);
        t.ctrl(Key::Home);
        assert_eq!(t.caret(), 0);
        t.k(Key::Right);
        t.key(Key::Right, Mods { shift: true, ..Mods::default() });
        assert_eq!(t.il.state.selection(), (1, 2));
        t.il.caret_to_end(&Mono, R);
        assert_eq!((t.il.state.anchor, t.caret()), (7, 7));
    }

    #[test]
    fn wrapping_and_the_scroll_bar() {
        let mut t = T::new();
        // 10 chars fit without the bar.
        t.typ("aaaa bbbb ");
        assert!(t.il.scroll_bar(&Mono, R).is_none());
        t.typ("cc");
        let lay = t.il.layout_in(&Mono, &t.il.geometry(&Mono, R));
        assert_eq!(lay.lines.len(), 2);
        assert!(t.il.scroll_bar(&Mono, R).is_none());
        // A third line: the bar appears and the text wraps narrower (7 chars).
        t.typ(" dddd");
        assert!(t.il.scroll_bar(&Mono, R).is_none());
        t.typ(" eeee");
        let (bar, range) = t.il.scroll_bar(&Mono, R).unwrap();
        assert_eq!(bar, Rect::new(62 - scrollbar::SIZE, 0, scrollbar::SIZE, 29));
        let lay = t.il.layout_in(&Mono, &t.il.geometry(&Mono, R));
        assert_eq!(
            lay.lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(),
            [(0, 5), (5, 13), (13, 18), (18, 22)]
        );
        assert_eq!(range, Range::lines(4, 2, 2));
        // The view followed the caret to the last line.
        assert_eq!(t.il.state.top, 2);
        // Always shown: also for an empty text, disabled.
        let mut a = InputLine::new();
        a.always_bar = true;
        let (_, range) = a.scroll_bar(&Mono, R).unwrap();
        assert!(!range.scrollable());
    }

    #[test]
    fn scrolling() {
        let mut t = T::new();
        for i in 0..6 {
            t.typ(&format!("line {i}"));
            t.enter();
        }
        // 7 lines, 2 visible: the caret in the last one.
        assert_eq!(t.il.state.top, 5);
        assert!(t.il.wheel(&Mono, R, 3));
        assert_eq!(t.il.state.top, 2);
        assert!(t.il.wheel(&Mono, R, 10));
        assert_eq!(t.il.state.top, 0);
        assert!(!t.il.wheel(&Mono, R, 1));
        // Typing scrolls back to the caret.
        t.typ("x");
        assert_eq!(t.il.state.top, 5);
        // The scroll bar: the up arrow scrolls a line, the track a page.
        let (bar, _) = t.il.scroll_bar(&Mono, R).unwrap();
        let r = t.il.mouse_down(&Mono, R, bar.x + 5, 3, MouseButton::Left, false, 1);
        assert!(r.repaint);
        assert_eq!(t.il.state.top, 4);
        assert!(t.il.captured());
        t.il.mouse_up(&Mono, R, bar.x + 5, 3, MouseButton::Left);
        assert!(!t.il.captured());
        // The caret stays where it was.
        assert_eq!(t.caret(), t.text().chars().count());
        // PageUp moves caret and view.
        t.k(Key::PageUp);
        assert_eq!(t.il.state.top, 3);
    }

    #[test]
    fn mouse() {
        let mut t = T::new();
        t.typ("abc");
        t.enter();
        t.typ("defgh");
        // Second line (y 13..26), between e and f.
        t.il.mouse_down(&Mono, R, 1 + 12, 15, MouseButton::Left, false, 1);
        assert_eq!(t.caret(), 6);
        t.il.mouse_move(&Mono, R, 1 + 30, 15);
        assert_eq!(t.il.state.selection(), (6, 9));
        t.il.mouse_up(&Mono, R, 1 + 30, 15, MouseButton::Left);
        // Double click selects a word.
        t.il.mouse_down(&Mono, R, 1 + 6, 2, MouseButton::Left, false, 2);
        assert_eq!(t.il.state.selection(), (0, 3));
        t.il.mouse_up(&Mono, R, 1 + 6, 2, MouseButton::Left);
        // The right button keeps the selection and asks for the context menu.
        assert!(!t.il.mouse_down(&Mono, R, 40, 20, MouseButton::Right, false, 1).changed);
        assert_eq!(t.il.state.selection(), (0, 3));
        assert!(t.il.mouse_up(&Mono, R, 40, 20, MouseButton::Right).context_menu);
    }

    #[test]
    fn dropped_text_is_inserted_and_selected() {
        let mut t = T::new();
        t.typ("ab");
        t.il.drop_text(&Mono, R, 1 + 6, 2, "XY\r\nZ");
        assert_eq!(t.text(), "aXY\nZb");
        assert_eq!(t.il.state.selection(), (1, 5));
    }

    #[test]
    fn a_drag_over_shows_the_drop_caret_until_it_leaves_or_drops() {
        let mut t = T::new();
        t.typ("abc");
        assert_eq!(t.il.drop_caret(), None);
        assert!(t.il.drag_over(&Mono, R, 1 + 6, 2));
        assert_eq!(t.il.drop_caret(), Some(1));
        // the same place again changes nothing; another place moves it
        assert!(!t.il.drag_over(&Mono, R, 1 + 6, 2));
        assert!(t.il.drag_over(&Mono, R, 1 + 12, 2));
        assert_eq!(t.il.drop_caret(), Some(2));
        // the caret of the text stays where it was
        assert_eq!(t.caret(), 3);
        assert!(t.il.drag_leave());
        assert!(!t.il.drag_leave());
        assert_eq!(t.il.drop_caret(), None);
        t.il.drag_over(&Mono, R, 1 + 6, 2);
        t.il.drop_text(&Mono, R, 1 + 6, 2, "X");
        assert_eq!(t.il.drop_caret(), None);
        assert_eq!(t.text(), "aXbc");
    }

    /// `Mono` as a measure whose layouts are kept (as those of a font are).
    struct Kept;

    impl Measure for Kept {
        fn char_width(&self, _: char) -> i32 {
            6
        }

        fn line_height(&self) -> i32 {
            13
        }

        fn cache_key(&self) -> Option<(usize, u32)> {
            Some((1, 0))
        }
    }

    /// The layouts made while `f` runs.
    fn layouts(f: impl FnOnce()) -> usize {
        let before = edit::LAYOUTS.with(|n| n.get());
        f();
        edit::LAYOUTS.with(|n| n.get()) - before
    }

    #[test]
    fn a_key_lays_out_a_long_text_once() {
        // the text of a long session: 200 000 chars in paragraphs
        let text = "abcdefghi jklmnopqr\n".repeat(10_000);
        for always_bar in [true, false] {
            let mut il = InputLine::new();
            il.always_bar = always_bar;
            il.set_text(&text);
            let mut clip = MemoryClipboard::default();
            il.caret_to_end(&Kept, R);
            // typing: one layout of the changed text, also for painting it afterwards
            let n = layouts(|| {
                assert!(il.input(&Kept, R, "x").changed);
                il.caret_rect(&Kept, R);
                il.scroll_bar(&Kept, R);
            });
            assert_eq!(n, 1, "always_bar {always_bar}");
            // moving the caret, the mouse and the wheel: none
            let n = layouts(|| {
                il.key(&Kept, R, Key::Left, Mods::default(), &mut clip);
                il.key(&Kept, R, Key::Up, Mods::default(), &mut clip);
                il.mouse_move(&Kept, R, 5, 5);
                il.mouse_down(&Kept, R, 5, 5, MouseButton::Left, false, 1);
                il.mouse_up(&Kept, R, 5, 5, MouseButton::Left);
                il.wheel(&Kept, R, 1);
                il.caret_rect(&Kept, R);
            });
            assert_eq!(n, 0, "always_bar {always_bar}");
            // Enter sends and adds a line: one again
            il.caret_to_end(&Kept, R);
            let n = layouts(|| {
                assert!(il.key(&Kept, R, Key::Enter, Mods::default(), &mut clip).send.is_some());
            });
            assert_eq!(n, 1, "always_bar {always_bar}");
            // no copy of the text is kept for an undo the input line does not offer
            assert!(!il.state.can_undo());
            // the kept layout is that of the text as it is now
            let fresh = Layout::new(il.text(), &il.opts, &Leaded(&Kept), Some(46 - 2));
            let kept = il.layout_in(&Kept, &il.geometry(&Kept, R));
            assert_eq!((&kept.lines, &kept.chars), (&fresh.lines, &fresh.chars));
            // a text set by the program is laid out anew
            il.set_text("ab cd");
            assert_eq!(il.layout_in(&Kept, &il.geometry(&Kept, R)).len(), 5);
        }
        // a text without paragraphs, the bar only when needed: the full width is tried too
        let mut il = InputLine::new();
        il.set_text(&"abcdefghi ".repeat(2_000));
        il.caret_to_end(&Kept, R);
        assert!(layouts(|| drop(il.input(&Kept, R, "x"))) <= 2);
    }

    mod pixels {
        use super::super::*;
        use crate::color;
        use crate::edit::MemoryClipboard;
        use crate::font::Fonts;

        fn fonts() -> Option<Fonts> {
            crate::console::tests::fonts()
        }

        #[test]
        fn empty_is_the_background() {
            let fonts = Fonts::new(None, &[]);
            for scale in [1, 2] {
                let face = fonts.at(scale).face("MS Shell Dlg", -11, false);
                let r = Rect::new(0, 0, 200, 29);
                let mut expected = Bitmap::with_scale(200, 29, color::BTN_FACE, scale);
                expected.fill_rect(r, BACKGROUND);
                for look in [Look::default(), Look { focused: true, caret_visible: false }] {
                    let mut bmp = Bitmap::with_scale(200, 29, color::BTN_FACE, scale);
                    paint(&mut bmp, &face, r, &InputLine::new(), look);
                    assert!(bmp.pixels() == expected.pixels(), "scale {scale}");
                }
            }
        }

        #[test]
        fn the_drop_caret_shows_without_focus() {
            let fonts = Fonts::new(None, &[]);
            let face = fonts.face("MS Shell Dlg", -11, false);
            let r = Rect::new(0, 0, 200, 29);
            let mut il = InputLine::new();
            let mut plain = Bitmap::new(200, 29, color::BTN_FACE);
            paint(&mut plain, &face, r, &il, Look::default());
            assert_eq!(plain.get(1, 2), Some(BACKGROUND));
            il.drag_over(&face, r, 1, 2);
            assert_eq!(il.drop_caret(), Some(0));
            let mut bmp = Bitmap::new(200, 29, color::BTN_FACE);
            paint(&mut bmp, &face, r, &il, Look::default());
            assert_eq!(bmp.get(1, 2), Some(color::WINDOW_TEXT));
            // with focus but the blink off it shows all the same
            let mut off = Bitmap::new(200, 29, color::BTN_FACE);
            paint(&mut off, &face, r, &il, Look { focused: true, caret_visible: false });
            assert_eq!(off.get(1, 2), Some(color::WINDOW_TEXT));
        }

        #[test]
        fn text_colours_selection_and_caret() {
            let Some(fonts) = fonts() else { return };
            let face = fonts.face("Paxon", -12, false);
            let (cw, lh) = (face.text_width("M"), face.height() + 2);
            let r = Rect::new(0, 0, 300, 40);
            let mut il = InputLine::new();
            il.set_text("");
            let mut clip = MemoryClipboard::default();
            il.input(&face, r, "MMM");
            il.key(&face, r, Key::Enter, Mods::default(), &mut clip);
            il.input(&face, r, "MMM");
            let count = |bmp: &Bitmap, rect: Rect, c: Rgb| {
                (rect.x..rect.right())
                    .flat_map(|x| (rect.y..rect.bottom()).map(move |y| (x, y)))
                    .filter(|&(x, y)| bmp.get(x, y) == Some(c))
                    .count()
            };
            let mut bmp = Bitmap::new(300, 40, color::BTN_FACE);
            paint(&mut bmp, &face, r, &il, Look::default());
            let line = |row: i32| Rect::new(1, row * lh, 3 * cw, lh);
            // First line sent (red), second new (black); a pixel above and below is free.
            assert!(count(&bmp, line(0), SENT_TEXT) > 0 && count(&bmp, line(0), NEW_TEXT) == 0);
            assert!(count(&bmp, line(1), NEW_TEXT) > 0 && count(&bmp, line(1), SENT_TEXT) == 0);
            assert_eq!(count(&bmp, Rect::new(0, 0, 300, 1), BACKGROUND), 300);
            // Without focus no selection; with it highlight over the full line height.
            il.state.anchor = 0;
            let mut unfocused = Bitmap::new(300, 40, color::BTN_FACE);
            paint(&mut unfocused, &face, r, &il, Look::default());
            assert!(unfocused.pixels() == bmp.pixels());
            let mut focused = Bitmap::new(300, 40, color::BTN_FACE);
            paint(&mut focused, &face, r, &il, Look { focused: true, caret_visible: true });
            assert_eq!(focused.get(1, 0), Some(color::HIGHLIGHT));
            assert_eq!(focused.get(1 + 3 * cw - 1, lh - 1), Some(color::HIGHLIGHT));
            assert!(count(&focused, line(0), color::HIGHLIGHT_TEXT) > 0);
            // The caret after the second line's text, one pixel wide, the line high.
            for y in lh..2 * lh {
                assert_eq!(focused.get(1 + 3 * cw, y), Some(color::WINDOW_TEXT));
            }
            assert_eq!(focused.get(1 + 3 * cw + 1, lh), Some(BACKGROUND));
        }

        #[test]
        fn scroll_bar_is_painted_when_needed() {
            let Some(fonts) = fonts() else { return };
            let face = fonts.face("Paxon", -12, false);
            let r = Rect::new(0, 0, 200, 29);
            let mut il = InputLine::new();
            il.set_text("1\n2\n3");
            let mut bmp = Bitmap::new(200, 29, color::BTN_FACE);
            paint(&mut bmp, &face, r, &il, Look::default());
            let bar = Rect::new(200 - scrollbar::SIZE, 0, scrollbar::SIZE, 29);
            let mut expected = Bitmap::new(200, 29, color::BTN_FACE);
            let (_, range) = il.scroll_bar(&face, r).unwrap();
            scrollbar::paint(&mut expected, bar, true, &range, &il.bar, true);
            for y in 0..29 {
                for x in bar.x..200 {
                    assert_eq!(bmp.get(x, y), expected.get(x, y));
                }
            }
        }
    }
}
