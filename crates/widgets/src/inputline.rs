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
use crate::input::{Answer, Event, Key, Mods, MouseButton, Source};
use crate::scrollbar::{self, Range, ScrollBar};
use portable::time::Instant;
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
    /// The answer of the input line `source`, with the events for the program. Shift+Tab
    /// counts as unused: the dialog moves the focus back.
    pub fn answer(self, source: Source) -> Answer {
        if self.focus_previous || (!self.handled && !self.repaint) {
            return Answer::default();
        }
        let mut events = Vec::new();
        if self.changed {
            events.push(Event::Change(source.clone()));
        }
        if let Some(text) = self.send {
            events.push(Event::SendText(source.clone(), text));
        }
        if self.context_menu {
            events.push(Event::ContextPopup(source));
        }
        Answer::used(self.repaint || self.changed, events)
    }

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

    /// The paragraph just sent did not go (no connection): it is new text again, in the new
    /// colour, the caret at its end, so that Enter sends it once more.
    pub fn not_sent(&mut self) {
        let chars: Vec<char> = self.text.chars().collect();
        let s = self.state.selection().0.min(chars.len());
        // Enter left the caret at the start of the next paragraph
        let Some(e) = chars[..s].iter().rposition(|&c| c == '\n') else { return };
        let b = chars[..e].iter().rposition(|&c| c == '\n').map_or(0, |i| i + 1);
        self.colors[b..e].iter_mut().for_each(|c| *c = self.new_color);
        (self.state.caret, self.state.anchor) = (e, e);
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
    pub fn tick(&mut self, now: Instant, m: &dyn Measure, r: Rect) -> bool {
        let (x, y) = self.mouse;
        let g = self.geometry(m, r);
        if let Some(bar) = g.bar.filter(|_| self.bar.captured()) {
            let lay = self.layout_in(m, &g);
            let range = self.range(&lay, &g);
            return self
                .bar
                .repeat(now, bar, true, &range, x, y)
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

    /// The text where it is shown in `r`.
    pub fn text_at(&self, m: &dyn Measure, r: Rect) -> edit::TextAt {
        let g = self.geometry(m, r);
        let layout = self.layout_in(m, &g);
        let top = self.state.top.min(layout.lines.len() - 1) as i32;
        let (x, y) = (g.text.x + 1 - self.state.scroll_x, g.text.y - top * layout.line_height);
        edit::TextAt { layout, x, y }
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
mod tests;
