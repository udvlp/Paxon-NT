//! Text editing for edit boxes and memos: caret, selection, undo, clipboard, keyboard and mouse
//! as the Windows EDIT control handles them, and painting.
//!
//! The text is a `String` with `\n` line breaks; positions are char indices (a line break is one
//! char). Layout (wrapping, x positions) is computed from the text and kept apart from it, and
//! every change is reported as a `Splice`, so the main window's input line can build on this
//! model with per-character colours.
//!
//! Positions and areas are logical pixels; `area` is the rectangle `theme::edit` returns.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;
use crate::input::{Key, Mods};

#[cfg(test)]
mod tests;

/// Character widths and line height: a `Face`, or fixed widths in tests.
pub trait Measure {
    fn char_width(&self, c: char) -> i32;
    fn line_height(&self) -> i32;

    /// Space above and below the glyphs in a line beyond `line_height`.
    fn leading(&self) -> (i32, i32) {
        (0, 0)
    }

    /// What tells this measure from every other one that measures differently, for a
    /// [`LayoutCache`]; `None`: its layouts are not kept.
    fn cache_key(&self) -> Option<(usize, u32)> {
        None
    }
}

impl Measure for Face {
    fn char_width(&self, c: char) -> i32 {
        self.text_width(c.encode_utf8(&mut [0; 4]))
    }

    fn line_height(&self) -> i32 {
        self.height()
    }

    fn leading(&self) -> (i32, i32) {
        Face::leading(self)
    }

    /// The font itself: `Fonts` keeps every font it made, so no other one comes to its place.
    fn cache_key(&self) -> Option<(usize, u32)> {
        Some(match self {
            Face::Outline(f, _) => (std::rc::Rc::as_ptr(f) as usize, 0),
            Face::Bitmap(f, s, _) => (std::rc::Rc::as_ptr(f) as usize, *s),
        })
    }
}

/// Letter case an edit box forces on its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CharCase {
    #[default]
    Normal,
    Upper,
    Lower,
}

/// The properties that decide how a control edits (defaults in `single_line` and `memo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub multiline: bool,
    /// Lines wrap at the right edge (memos without a horizontal scroll bar).
    pub word_wrap: bool,
    /// Enter inserts a line break (memos).
    pub want_returns: bool,
    pub read_only: bool,
    /// Maximum length in chars, 0 = none (a line break counts 2, as CR LF in Windows).
    pub max_length: usize,
    /// Shown masked with this char; the text cannot be copied.
    pub password: Option<char>,
    pub char_case: CharCase,
    /// The selection is only shown while focused.
    pub hide_selection: bool,
    /// The whole text is selected when the edit gets the focus by keyboard.
    pub auto_select: bool,
    /// Only digits can be typed (`ES_NUMBER`); pasted text is not checked.
    pub numbers_only: bool,
    /// Changes can be undone; without it no copy of the text is kept at a change (the input
    /// line, whose text grows all session long and which offers no undo).
    pub undo: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options::single_line()
    }
}

impl Options {
    pub fn single_line() -> Self {
        Options {
            multiline: false,
            word_wrap: false,
            want_returns: true,
            read_only: false,
            max_length: 0,
            password: None,
            char_case: CharCase::Normal,
            hide_selection: true,
            auto_select: true,
            numbers_only: false,
            undo: true,
        }
    }

    pub fn memo() -> Self {
        Options { multiline: true, word_wrap: true, auto_select: false, ..Options::single_line() }
    }

    /// The options of an edit or memo.
    pub fn of(e: &crate::widget::Edit) -> Self {
        Options {
            multiline: e.multiline,
            word_wrap: e.word_wrap,
            want_returns: e.want_returns,
            read_only: e.read_only,
            max_length: e.max_length,
            password: e.password_char,
            char_case: e.char_case,
            hide_selection: e.hide_selection,
            auto_select: e.auto_select,
            numbers_only: e.numbers_only,
            undo: true,
        }
    }

    /// The options of a combo box's edit (maximal length, letter case).
    pub fn of_combo(cb: &crate::widget::ComboBox) -> Self {
        Options { max_length: cb.max_length, char_case: cb.char_case, ..Options::single_line() }
    }
}

/// Sets the text of an edit or memo. In a memo CR LF, CR and LF each break the line.
pub fn set_text(e: &mut crate::widget::Edit, text: &str) {
    e.text =
        if e.multiline { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.to_string() };
}

/// A change of the text: `removed` chars at `start` were replaced by `inserted` chars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Splice {
    pub start: usize,
    pub removed: usize,
    pub inserted: usize,
}

/// What an input did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Response {
    /// The control used the input (otherwise the form may, e.g. Enter for the default button).
    pub handled: bool,
    /// The text changed.
    pub changed: bool,
    /// Caret, selection, scroll position or text changed: repaint.
    pub repaint: bool,
    pub splice: Option<Splice>,
}

impl Response {
    const HANDLED: Response =
        Response { handled: true, changed: false, repaint: false, splice: None };
    const MOVED: Response = Response { handled: true, changed: false, repaint: true, splice: None };
}

/// The clipboard, behind a trait so tests run without one.
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
}

/// A clipboard in memory (tests, or no system clipboard).
#[derive(Debug, Clone, Default)]
pub struct MemoryClipboard(pub Option<String>);

impl Clipboard for MemoryClipboard {
    fn get(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set(&mut self, text: &str) {
        self.0 = Some(text.to_string());
    }
}

/// The system clipboard. Keep one for the program's lifetime: on X11 the copied text is only
/// available while it exists.
#[derive(Default)]
pub struct SystemClipboard(Option<arboard::Clipboard>);

impl SystemClipboard {
    fn board(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.0.is_none() {
            self.0 = arboard::Clipboard::new().ok();
        }
        self.0.as_mut()
    }
}

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        self.board()?.get_text().ok()
    }

    fn set(&mut self, text: &str) {
        let text = if cfg!(windows) { text.replace('\n', "\r\n") } else { text.to_string() };
        if let Some(b) = self.board() {
            let _ = b.set_text(text);
        }
    }
}

/// Run-time state of an edit control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditState {
    /// Caret and selection anchor in chars; the selection is between them.
    pub caret: usize,
    pub anchor: usize,
    /// Memos: the first visible line (of the wrapped layout).
    pub top: usize,
    /// Horizontal scroll position in pixels.
    pub scroll_x: i32,
    /// Up and Down keep the x the caret had before.
    goal_x: Option<i32>,
    /// Single-level undo: the text before the last change (undo again redoes).
    undo: Option<Undo>,
    /// The kind of the last change and the caret after it, for merging typed chars into one
    /// undo step.
    merge: Option<(Group, usize)>,
    drag: Option<Drag>,
    /// The caret position this holds is shown at the end of a line wrapped inside a word, not
    /// at the start of the next line, which is the same position (`EF_AFTER_WRAP`).
    eol: Option<usize>,
    /// An IME composition in progress, shown at the caret but not part of the text.
    pub preedit: Option<Preedit>,
}

/// An IME composition string (`WM_IME_COMPOSITION` before the result).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// The IME's cursor in chars of `text`; `None` hides the caret.
    pub cursor: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct Undo {
    text: String,
    caret: usize,
    anchor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Type,
    Backspace,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    x: i32,
    y: i32,
    /// Selecting by words (after a double click): the word clicked first.
    word: Option<(usize, usize)>,
}

impl EditState {
    /// The selection as (start, end).
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn has_selection(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn select_all(&mut self, text: &str) {
        self.anchor = 0;
        self.caret = text.chars().count();
        self.eol = None;
    }

    /// Whether the caret belongs to the end of the line before it: after End or a click
    /// behind the last char of a line that is wrapped inside a word.
    pub fn caret_after_wrap(&self) -> bool {
        self.eol == Some(self.caret)
    }

    /// The program set the text (`WM_SETTEXT`): caret to the start, no undo.
    pub fn reset(&mut self) {
        *self = EditState::default();
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    /// The left mouse button is down in the control (selecting).
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The control got the focus by keyboard (Tab, accelerator): see `Options::auto_select`.
    pub fn focus_by_keyboard(&mut self, text: &str, opts: &Options) {
        if opts.auto_select {
            self.select_all(text);
        }
    }
}

/// One line of the layout: chars `start..end` (without the line break).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    /// Ends at a line break or the end of the text (not wrapped).
    pub hard: bool,
}

/// The layouts of one text, kept between the inputs and the painting: laying out is work for
/// the whole text, and one input asks for the layout several times (the control's geometry,
/// the edit itself, scrolling the caret into view, painting).
///
/// It belongs to one text and one set of options. Whoever changes either calls `clear`;
/// `Editor` does at every change it makes. Measure and wrap width are compared, so two layouts
/// (with and without a scroll bar) stay side by side.
#[derive(Debug, Clone, Default)]
pub struct LayoutCache {
    slots: std::cell::RefCell<Vec<(LayoutKey, std::rc::Rc<Layout>)>>,
}

/// Measure (`Measure::cache_key`), its line height, the wrap width.
type LayoutKey = ((usize, u32), i32, Option<i32>);

impl LayoutCache {
    /// The text or the options changed.
    pub fn clear(&self) {
        self.slots.borrow_mut().clear();
    }

    /// The layout of `text` (see [`Layout::new`]), kept if the measure can be told apart.
    pub fn layout(
        &self,
        text: &str,
        opts: &Options,
        m: &dyn Measure,
        wrap: Option<i32>,
    ) -> std::rc::Rc<Layout> {
        let Some(measure) = m.cache_key() else {
            return std::rc::Rc::new(Layout::new(text, opts, m, wrap));
        };
        let key = (measure, m.line_height(), wrap);
        let mut slots = self.slots.borrow_mut();
        if let Some((_, lay)) = slots.iter().find(|(k, _)| *k == key) {
            return lay.clone();
        }
        let lay = std::rc::Rc::new(Layout::new(text, opts, m, wrap));
        if slots.len() >= 2 {
            slots.remove(0);
        }
        slots.push((key, lay.clone()));
        lay
    }
}

// Counts the layouts made in this thread (tests of how often a control lays out its text).
#[cfg(test)]
thread_local! {
    pub(crate) static LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The text laid out in lines, with the char widths (of the masked text for passwords).
#[derive(Debug, Clone)]
pub struct Layout {
    /// The chars as shown.
    pub chars: Vec<char>,
    pub widths: Vec<i32>,
    pub lines: Vec<Line>,
    pub line_height: i32,
    /// Width of the longest line.
    pub max_width: i32,
}

impl Layout {
    /// Lays out `text`; `wrap` is the width to wrap at.
    pub fn new(text: &str, opts: &Options, m: &dyn Measure, wrap: Option<i32>) -> Layout {
        #[cfg(test)]
        LAYOUTS.with(|n| n.set(n.get() + 1));
        let chars: Vec<char> = match opts.password {
            Some(p) => text.chars().map(|_| p).collect(),
            None => text.chars().collect(),
        };
        let widths: Vec<i32> =
            chars.iter().map(|&c| if c == '\n' { 0 } else { m.char_width(c) }).collect();
        let mut lay = Layout {
            chars,
            widths,
            lines: Vec::new(),
            line_height: m.line_height().max(1),
            max_width: 0,
        };
        if !opts.multiline {
            lay.lines.push(Line { start: 0, end: lay.chars.len(), hard: true });
        } else {
            let mut start = 0;
            loop {
                let end = lay.chars[start..]
                    .iter()
                    .position(|&c| c == '\n')
                    .map_or(lay.chars.len(), |i| start + i);
                match wrap {
                    Some(w) => lay.wrap(start, end, w),
                    None => lay.lines.push(Line { start, end, hard: true }),
                }
                if end == lay.chars.len() {
                    break;
                }
                start = end + 1;
            }
        }
        lay.max_width =
            lay.lines.iter().map(|l| lay.widths[l.start..l.end].iter().sum()).max().unwrap_or(0);
        lay
    }

    /// Greedy word wrap of the paragraph `s..e`, as `form::wrap`: lines break after spaces,
    /// which may hang over the edge; a word longer than a line breaks between chars (Windows).
    fn wrap(&mut self, s: usize, e: usize, width: i32) {
        let mut ls = s;
        loop {
            let (mut acc, mut k, mut brk) = (0, ls, None);
            while k < e {
                if self.chars[k] == ' ' {
                    acc += self.widths[k];
                    k += 1;
                    brk = Some(k);
                    continue;
                }
                if acc + self.widths[k] > width {
                    break;
                }
                acc += self.widths[k];
                k += 1;
            }
            if k == e {
                self.lines.push(Line { start: ls, end: e, hard: true });
                return;
            }
            let next = brk.unwrap_or(k.max(ls + 1));
            self.lines.push(Line { start: ls, end: next, hard: false });
            ls = next;
        }
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// The line the caret at `i` is shown in.
    pub fn line_of(&self, i: usize) -> usize {
        self.lines.partition_point(|l| l.start <= i).saturating_sub(1)
    }

    /// The x of position `i` relative to the start of its line.
    pub fn x_of(&self, i: usize) -> i32 {
        let l = self.lines[self.line_of(i)];
        self.widths[l.start..i.min(l.end)].iter().sum()
    }

    /// The last caret position in a line: before the trailing space of a wrapped line, whose
    /// end is the start of the next line; behind the last char of a line wrapped inside a
    /// word (see [`Layout::wraps_at`]).
    pub fn line_end(&self, line: usize) -> usize {
        let l = self.lines[line];
        if l.hard || l.end == l.start || self.chars[l.end - 1] != ' ' { l.end } else { l.end - 1 }
    }

    /// Whether `pos` is the end of `line` where it is wrapped inside a word: the same position
    /// is the start of the next line, and the caret needs to know which of the two it is at.
    pub fn wraps_at(&self, line: usize, pos: usize) -> bool {
        let l = self.lines[line];
        !l.hard && pos == l.end && l.end > l.start && self.chars[l.end - 1] != ' '
    }

    /// The line the caret at `i` is shown in; `after_wrap`: at the end of the line before, if
    /// that is wrapped inside a word ([`EditState::caret_after_wrap`]).
    pub fn caret_line(&self, i: usize, after_wrap: bool) -> usize {
        let line = self.line_of(i);
        if after_wrap && line > 0 && self.wraps_at(line - 1, i) { line - 1 } else { line }
    }

    /// The x of the caret at `i` relative to the start of its line ([`Layout::caret_line`]).
    pub fn caret_x(&self, i: usize, after_wrap: bool) -> i32 {
        let l = self.lines[self.caret_line(i, after_wrap)];
        self.widths[l.start..i.min(l.end)].iter().sum()
    }

    /// The char boundary in `line` nearest to `x` (relative to the line start).
    pub fn hit(&self, line: usize, x: i32) -> usize {
        let l = self.lines[line];
        let end = self.line_end(line);
        let mut acc = 0;
        for (i, &w) in self.widths[l.start..end].iter().enumerate() {
            if x < acc + (w + 1) / 2 {
                return l.start + i;
            }
            acc += w;
        }
        end
    }

    /// The chars of a line as shown.
    pub fn line_text(&self, line: usize) -> String {
        let l = self.lines[line];
        self.chars[l.start..l.end].iter().collect()
    }
}

/// The edit area of a control of size `w` × `h`: what `theme::edit` returns for it, without
/// painting (for mouse input).
pub fn text_area(w: i32, h: i32) -> Rect {
    Rect::new(0, 0, w, h).inflate(-2, -1)
}

/// Where the text goes inside the edit area.
struct Frame {
    /// The clip rectangle of the text.
    clip: Rect,
    /// Top left of the first line at scroll position 0, in the area's coordinates.
    x0: i32,
    y0: i32,
    /// Width the caret may move in without scrolling.
    view_w: i32,
    /// Lines that fit completely.
    rows: usize,
}

fn frame(area: Rect, opts: &Options, lh: i32) -> Frame {
    if opts.multiline {
        // As form.rs paint_lines: one pixel off the area at top and bottom, text at x 1.
        let clip = area.inflate(0, -1);
        Frame {
            clip,
            x0: clip.x + 1,
            y0: clip.y,
            view_w: (clip.w - 2).max(1),
            rows: (clip.h / lh).max(1) as usize,
        }
    } else {
        // As theme::edit_text: vertically centred, text at x 1.
        Frame {
            clip: area,
            x0: area.x + 1,
            y0: area.y + (area.h - lh) / 2,
            view_w: (area.w - 2).max(1),
            rows: 1,
        }
    }
}

fn wrap_width(area: Rect, opts: &Options) -> Option<i32> {
    (opts.multiline && opts.word_wrap).then(|| (area.w - 2).max(1))
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Byte offset of char `i` in `s`.
fn byte_at(s: &str, i: usize) -> usize {
    s.char_indices().nth(i).map_or(s.len(), |(b, _)| b)
}

/// Length as Windows counts it for `Options::max_length` (a line break is CR LF).
fn limit_len(s: &str) -> usize {
    s.chars().map(|c| if c == '\n' { 2 } else { 1 }).sum()
}

/// The change between two texts, from the common start and end.
fn diff(old: &str, new: &str) -> Splice {
    let (a, b): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let max_tail = a.len().min(b.len()) - start;
    let tail =
        a.iter().rev().zip(b.iter().rev()).take(max_tail).take_while(|(x, y)| x == y).count();
    Splice { start, removed: a.len() - start - tail, inserted: b.len() - start - tail }
}

/// An edit control at work: its text, state and options, and where it is.
pub struct Editor<'a> {
    pub text: &'a mut String,
    pub state: &'a mut EditState,
    pub opts: &'a Options,
    pub measure: &'a dyn Measure,
    /// The edit area as `theme::edit` returns it, in the coordinates of the mouse positions.
    pub area: Rect,
    /// Where the layouts of `text` are kept between inputs, if the control keeps them.
    pub cache: Option<&'a LayoutCache>,
}

impl Editor<'_> {
    pub fn layout(&self) -> std::rc::Rc<Layout> {
        let wrap = wrap_width(self.area, self.opts);
        match self.cache {
            Some(c) => c.layout(self.text, self.opts, self.measure, wrap),
            None => std::rc::Rc::new(Layout::new(self.text, self.opts, self.measure, wrap)),
        }
    }

    /// The text changed: its layouts are no longer the kept ones.
    fn text_changed(&self) {
        if let Some(c) = self.cache {
            c.clear();
        }
    }

    fn frame(&self) -> Frame {
        frame(self.area, self.opts, self.measure.line_height().max(1))
    }

    fn chars(&self) -> Vec<char> {
        self.text.chars().collect()
    }

    /// Keeps caret and anchor inside the text (the program may have changed it).
    fn clamp(&mut self) {
        let n = self.text.chars().count();
        self.state.caret = self.state.caret.min(n);
        self.state.anchor = self.state.anchor.min(n);
    }

    /// A key pressed while the control has the focus.
    pub fn key(&mut self, key: Key, mods: Mods, clip: &mut dyn Clipboard) -> Response {
        self.clamp();
        let lay = self.layout();
        let n = lay.len();
        let (a, b) = self.state.selection();
        let caret = self.state.caret;
        let (shift, ctrl, alt) = (mods.shift, mods.ctrl && !mods.alt, mods.alt && !mods.ctrl);
        let multi = self.opts.multiline;
        let line = lay.caret_line(caret, self.state.caret_after_wrap());
        match key {
            Key::Left | Key::Up if key == Key::Left || !multi => {
                let to = if ctrl {
                    self.prev_word(caret)
                } else if a != b && !shift {
                    a
                } else {
                    caret.saturating_sub(1)
                };
                self.move_to(&lay, to, shift)
            }
            Key::Right | Key::Down if key == Key::Right || !multi => {
                let to = if ctrl {
                    self.next_word(caret)
                } else if a != b && !shift {
                    b
                } else {
                    (caret + 1).min(n)
                };
                self.move_to(&lay, to, shift)
            }
            Key::Home => {
                self.move_to(&lay, if ctrl || !multi { 0 } else { lay.lines[line].start }, shift)
            }
            Key::End if ctrl || !multi => self.move_to(&lay, n, shift),
            Key::End => {
                let to = lay.line_end(line);
                self.move_with(&lay, to, lay.wraps_at(line, to), shift)
            }
            Key::Up => self.vertical(&lay, -1, false, shift),
            Key::Down => self.vertical(&lay, 1, false, shift),
            Key::PageUp if multi => self.vertical(&lay, -(self.frame().rows as isize), true, shift),
            Key::PageDown if multi => self.vertical(&lay, self.frame().rows as isize, true, shift),
            Key::Enter if multi && self.opts.want_returns && !ctrl && !alt => {
                self.replace(a, b, "\n", Some(Group::Type))
            }
            Key::Backspace if alt => self.undo(),
            Key::Backspace if !alt => {
                if a != b {
                    self.replace(a, b, "", None)
                } else if ctrl {
                    let from = self.prev_word(caret);
                    self.replace(from, caret, "", None)
                } else if caret > 0 {
                    self.replace(caret - 1, caret, "", Some(Group::Backspace))
                } else {
                    Response::HANDLED
                }
            }
            Key::Delete if shift && !ctrl && !alt => self.cut(clip),
            Key::Delete if !alt => {
                if a != b {
                    self.replace(a, b, "", None)
                } else if ctrl {
                    let to = self.next_word(caret);
                    self.replace(caret, to, "", None)
                } else if caret < n {
                    self.replace(caret, caret + 1, "", Some(Group::Delete))
                } else {
                    Response::HANDLED
                }
            }
            Key::Insert if ctrl && !shift => self.copy(clip),
            Key::Insert if shift && !ctrl && !alt => self.paste(clip),
            Key::Char(c) if ctrl && !shift => match c.to_ascii_lowercase() {
                'a' => {
                    self.state.select_all(self.text);
                    self.state.merge = None;
                    self.ensure_visible(&lay);
                    Response::MOVED
                }
                'c' => self.copy(clip),
                'x' => self.cut(clip),
                'v' => self.paste(clip),
                'z' => self.undo(),
                _ => Response::default(),
            },
            _ => Response::default(),
        }
    }

    /// Text typed (after keyboard layout and IME): replaces the selection.
    pub fn input(&mut self, s: &str) -> Response {
        self.clamp();
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() || (self.opts.numbers_only && !s.chars().all(|c| c.is_ascii_digit())) {
            return Response::default();
        }
        let (a, b) = self.state.selection();
        self.replace(a, b, &s, Some(Group::Type))
    }

    /// The char boundary a click at (`x`, `y`) would put the caret on.
    pub fn position_at(&self, x: i32, y: i32) -> usize {
        let lay = self.layout();
        self.hit(&lay, x, y).0.min(self.text.chars().count())
    }

    /// Left button pressed at (`x`, `y`); `clicks` = 2 for a double click.
    pub fn mouse_down(&mut self, x: i32, y: i32, shift: bool, clicks: u32) -> Response {
        self.clamp();
        let lay = self.layout();
        let (pos, after_wrap) = self.hit(&lay, x, y);
        let st = &mut *self.state;
        st.merge = None;
        st.goal_x = None;
        st.eol = (after_wrap && clicks < 2).then_some(pos);
        if clicks >= 2 {
            let (s, e) = self.word_at(pos);
            let st = &mut *self.state;
            (st.anchor, st.caret) = (s, e);
            st.drag = Some(Drag { x, y, word: Some((s, e)) });
        } else {
            st.caret = pos;
            if !shift {
                st.anchor = pos;
            }
            st.drag = Some(Drag { x, y, word: None });
        }
        self.ensure_visible(&lay);
        Response::MOVED
    }

    /// The mouse moved; selects while the button is down.
    pub fn mouse_move(&mut self, x: i32, y: i32) -> Response {
        let Some(d) = self.state.drag.as_mut() else { return Response::default() };
        (d.x, d.y) = (x, y);
        self.drag_to(x, y)
    }

    /// Timer while the button is down: scrolls on if the mouse is outside the text.
    pub fn drag_tick(&mut self) -> Response {
        let Some(d) = self.state.drag else { return Response::default() };
        let c = self.frame().clip;
        if d.x >= c.x && d.x < c.right() && d.y >= c.y && d.y < c.bottom() {
            return Response::default();
        }
        self.drag_to(d.x, d.y)
    }

    pub fn mouse_up(&mut self) -> Response {
        self.state.drag = None;
        Response::default()
    }

    /// Mouse wheel in a memo: scrolls `lines` up (negative: down). Returns whether to repaint.
    pub fn wheel(&mut self, lines: i32) -> bool {
        if !self.opts.multiline {
            return false;
        }
        let lay = self.layout();
        let max_top = lay.lines.len().saturating_sub(self.frame().rows) as i64;
        let top = (self.state.top as i64 - lines as i64).clamp(0, max_top) as usize;
        std::mem::replace(&mut self.state.top, top) != top
    }

    /// Replaces the chars `start..end` with `ins` (text the program inserts); the caret goes
    /// after the inserted text.
    pub fn replace_range(&mut self, start: usize, end: usize, ins: &str) -> Response {
        self.clamp();
        let n = self.text.chars().count();
        self.replace(start.min(n), end.min(n), ins, None)
    }

    /// Sets the selection and scrolls the caret into view.
    pub fn select(&mut self, anchor: usize, caret: usize) -> Response {
        let n = self.text.chars().count();
        let st = &mut *self.state;
        (st.anchor, st.caret) = (anchor.min(n), caret.min(n));
        st.eol = None;
        st.goal_x = None;
        st.merge = None;
        self.scroll_to_caret();
        Response::MOVED
    }

    /// Scrolls so the caret is visible (after the text or the area changed).
    pub fn scroll_to_caret(&mut self) {
        self.clamp();
        let lay = self.layout();
        self.ensure_visible(&lay);
    }

    fn drag_to(&mut self, x: i32, y: i32) -> Response {
        self.clamp();
        let lay = self.layout();
        let (pos, after_wrap) = self.hit(&lay, x, y);
        let st = &*self.state;
        let before = (st.caret, st.anchor, st.top, st.scroll_x, st.eol);
        self.state.eol = None;
        match self.state.drag.and_then(|d| d.word) {
            Some((s, e)) => {
                let (ws, we) = self.word_at(pos);
                let st = &mut *self.state;
                if pos < s {
                    (st.anchor, st.caret) = (e, ws);
                } else if pos > e {
                    (st.anchor, st.caret) = (s, we);
                } else {
                    (st.anchor, st.caret) = (s, e);
                }
            }
            None => {
                self.state.caret = pos;
                self.state.eol = after_wrap.then_some(pos);
            }
        }
        self.ensure_visible(&lay);
        let st = &*self.state;
        let after = (st.caret, st.anchor, st.top, st.scroll_x, st.eol);
        Response { handled: true, repaint: before != after, ..Response::default() }
    }

    /// The char boundary nearest to a point, and whether it is the end of a line wrapped
    /// inside a word ([`Layout::wraps_at`]).
    fn hit(&self, lay: &Layout, x: i32, y: i32) -> (usize, bool) {
        let f = self.frame();
        let line = if self.opts.multiline {
            let row = (y - f.y0).div_euclid(lay.line_height) as i64;
            (self.state.top as i64 + row).clamp(0, lay.lines.len() as i64 - 1) as usize
        } else {
            0
        };
        let pos = lay.hit(line, x - f.x0 + self.state.scroll_x);
        (pos, lay.wraps_at(line, pos))
    }

    /// Start of the word before `i` (Ctrl+Left); a line break is a word of its own.
    fn prev_word(&self, i: usize) -> usize {
        if self.opts.password.is_some() {
            return 0;
        }
        let c = self.chars();
        let mut i = i.min(c.len());
        if i > 0 && c[i - 1] == '\n' {
            return i - 1;
        }
        while i > 0 && is_blank(c[i - 1]) {
            i -= 1;
        }
        while i > 0 && !is_blank(c[i - 1]) && c[i - 1] != '\n' {
            i -= 1;
        }
        i
    }

    /// Start of the next word after `i` (Ctrl+Right).
    fn next_word(&self, i: usize) -> usize {
        let c = self.chars();
        if self.opts.password.is_some() {
            return c.len();
        }
        let mut i = i.min(c.len());
        if i < c.len() && c[i] == '\n' {
            return i + 1;
        }
        while i < c.len() && !is_blank(c[i]) && c[i] != '\n' {
            i += 1;
        }
        while i < c.len() && is_blank(c[i]) {
            i += 1;
        }
        i
    }

    /// The word at `pos` with its trailing blanks (double click).
    fn word_at(&self, pos: usize) -> (usize, usize) {
        let c = self.chars();
        if self.opts.password.is_some() {
            return (0, c.len());
        }
        // At the end of a word, the word before.
        let i = if pos >= c.len() || c[pos] == '\n' { pos.saturating_sub(1) } else { pos };
        if i >= c.len() || c[i] == '\n' {
            return (pos, pos);
        }
        let (mut s, mut e) = (i, i);
        if is_blank(c[i]) {
            while s > 0 && is_blank(c[s - 1]) {
                s -= 1;
            }
            while e < c.len() && is_blank(c[e]) {
                e += 1;
            }
            return (s, e);
        }
        while s > 0 && !is_blank(c[s - 1]) && c[s - 1] != '\n' {
            s -= 1;
        }
        while e < c.len() && !is_blank(c[e]) && c[e] != '\n' {
            e += 1;
        }
        while e < c.len() && is_blank(c[e]) {
            e += 1;
        }
        (s, e)
    }

    fn move_to(&mut self, lay: &Layout, to: usize, shift: bool) -> Response {
        self.move_with(lay, to, false, shift)
    }

    /// Moves the caret; `after_wrap`: to the end of a line wrapped inside a word.
    fn move_with(&mut self, lay: &Layout, to: usize, after_wrap: bool, shift: bool) -> Response {
        let st = &mut *self.state;
        st.caret = to;
        st.eol = after_wrap.then_some(to);
        if !shift {
            st.anchor = to;
        }
        st.goal_x = None;
        st.merge = None;
        self.ensure_visible(lay);
        Response::MOVED
    }

    /// Up, Down, PageUp, PageDown in a memo.
    fn vertical(&mut self, lay: &Layout, delta: isize, page: bool, shift: bool) -> Response {
        let rows = self.frame().rows;
        let st = &mut *self.state;
        let after_wrap = st.caret_after_wrap();
        let line = lay.caret_line(st.caret, after_wrap);
        let goal = st.goal_x.unwrap_or_else(|| lay.caret_x(st.caret, after_wrap));
        let last = lay.lines.len() as isize - 1;
        let target = (line as isize + delta).clamp(0, last) as usize;
        if page {
            let max_top = lay.lines.len().saturating_sub(rows) as isize;
            st.top = (st.top as isize + delta).clamp(0, max_top) as usize;
        }
        if target != line {
            st.caret = lay.hit(target, goal);
            st.eol = lay.wraps_at(target, st.caret).then_some(st.caret);
        }
        if !shift {
            st.anchor = st.caret;
        }
        st.goal_x = Some(goal);
        st.merge = None;
        self.ensure_visible(lay);
        Response::MOVED
    }

    /// Scrolls so the caret is visible; horizontally in steps of a third of the width.
    fn ensure_visible(&mut self, lay: &Layout) {
        let f = self.frame();
        let st = &mut *self.state;
        let after_wrap = st.caret_after_wrap();
        if self.opts.multiline {
            let line = lay.caret_line(st.caret, after_wrap);
            if line < st.top {
                st.top = line;
            } else if line >= st.top + f.rows {
                st.top = line + 1 - f.rows;
            }
            st.top = st.top.min(lay.lines.len().saturating_sub(f.rows));
        } else {
            st.top = 0;
        }
        let cx = lay.caret_x(st.caret, after_wrap);
        if cx < st.scroll_x {
            st.scroll_x = (cx - f.view_w / 3).max(0);
        } else if cx > st.scroll_x + f.view_w {
            st.scroll_x = cx - f.view_w + f.view_w / 3;
        }
        st.scroll_x = st.scroll_x.min(lay.max_width - f.view_w).max(0);
    }

    /// Replaces the chars `start..end` with `ins`; `group` merges typing into one undo step.
    fn replace(&mut self, start: usize, end: usize, ins: &str, group: Option<Group>) -> Response {
        if self.opts.read_only {
            return Response::HANDLED;
        }
        let mut ins: String = match self.opts.char_case {
            CharCase::Normal => ins.to_string(),
            CharCase::Upper => ins.to_uppercase(),
            CharCase::Lower => ins.to_lowercase(),
        };
        let (bs, be) = (byte_at(self.text, start), byte_at(self.text, end));
        if self.opts.max_length > 0 {
            let rest = limit_len(self.text) - limit_len(&self.text[bs..be]);
            let mut room = self.opts.max_length.saturating_sub(rest);
            ins = ins
                .chars()
                .take_while(|&c| {
                    let n = if c == '\n' { 2 } else { 1 };
                    let fits = n <= room;
                    room = room.saturating_sub(n);
                    fits
                })
                .collect();
        }
        if ins.is_empty() && start == end {
            return Response::HANDLED;
        }
        let st = &mut *self.state;
        let merging =
            group.is_some() && st.merge == group.map(|g| (g, st.caret)) && st.caret == st.anchor;
        if !merging && self.opts.undo {
            st.undo = Some(Undo { text: self.text.clone(), caret: st.caret, anchor: st.anchor });
        }
        self.text.replace_range(bs..be, &ins);
        self.text_changed();
        let inserted = ins.chars().count();
        let st = &mut *self.state;
        st.caret = start + inserted;
        st.anchor = st.caret;
        st.eol = None;
        st.goal_x = None;
        st.merge = group.map(|g| (g, st.caret));
        let lay = self.layout();
        self.ensure_visible(&lay);
        Response {
            handled: true,
            changed: true,
            repaint: true,
            splice: Some(Splice { start, removed: end - start, inserted }),
        }
    }

    /// Ctrl+Z, Alt+Backspace: back to the text before the last change; again redoes.
    pub fn undo(&mut self) -> Response {
        if self.opts.read_only {
            return Response::HANDLED;
        }
        let Some(u) = self.state.undo.take() else { return Response::HANDLED };
        let old = std::mem::replace(self.text, u.text);
        self.text_changed();
        let st = &mut *self.state;
        st.undo = Some(Undo { text: old.clone(), caret: st.caret, anchor: st.anchor });
        (st.caret, st.anchor) = (u.caret, u.anchor);
        st.eol = None;
        st.merge = None;
        st.goal_x = None;
        self.clamp();
        let lay = self.layout();
        self.ensure_visible(&lay);
        Response {
            handled: true,
            changed: true,
            repaint: true,
            splice: Some(diff(&old, self.text)),
        }
    }

    fn selected(&self) -> String {
        let (a, b) = self.state.selection();
        self.text.chars().skip(a).take(b - a).collect()
    }

    pub fn copy(&mut self, clip: &mut dyn Clipboard) -> Response {
        if self.state.has_selection() && self.opts.password.is_none() {
            clip.set(&self.selected());
        }
        Response::HANDLED
    }

    pub fn cut(&mut self, clip: &mut dyn Clipboard) -> Response {
        if !self.state.has_selection() || self.opts.password.is_some() || self.opts.read_only {
            return Response::HANDLED;
        }
        clip.set(&self.selected());
        let (a, b) = self.state.selection();
        self.replace(a, b, "", None)
    }

    pub fn paste(&mut self, clip: &mut dyn Clipboard) -> Response {
        self.clamp();
        let Some(s) = clip.get() else { return Response::HANDLED };
        let mut s = s.replace("\r\n", "\n").replace('\r', "\n");
        if !self.opts.multiline {
            // A single-line edit takes the first line.
            s.truncate(s.find('\n').unwrap_or(s.len()));
        }
        let s: String = s.chars().filter(|&c| c == '\n' || c == '\t' || !c.is_control()).collect();
        let (a, b) = self.state.selection();
        self.replace(a, b, &s, None)
    }

    /// An entry of the context menu chosen.
    pub fn command(&mut self, cmd: MenuCommand, clip: &mut dyn Clipboard) -> Response {
        match cmd {
            MenuCommand::Undo => self.undo(),
            MenuCommand::Cut => self.cut(clip),
            MenuCommand::Copy => self.copy(clip),
            MenuCommand::Paste => self.paste(clip),
            MenuCommand::Delete => {
                self.clamp();
                let (a, b) = self.state.selection();
                if a == b || self.opts.read_only {
                    Response::HANDLED
                } else {
                    self.replace(a, b, "", None)
                }
            }
            MenuCommand::SelectAll => {
                self.state.select_all(self.text);
                self.state.merge = None;
                let lay = self.layout();
                self.ensure_visible(&lay);
                Response::MOVED
            }
        }
    }
}

/// Names of the edit context menu and its items.
pub mod id {
    pub const MENU: &str = "widgets:edit_menu";
    pub const UNDO: &str = "widgets:edit_undo";
    pub const CUT: &str = "widgets:edit_cut";
    pub const COPY: &str = "widgets:edit_copy";
    pub const PASTE: &str = "widgets:edit_paste";
    pub const DELETE: &str = "widgets:edit_delete";
    pub const SELECT_ALL: &str = "widgets:edit_select_all";
    pub const SEPARATOR_1: &str = "widgets:edit_separator_1";
    pub const SEPARATOR_2: &str = "widgets:edit_separator_2";
}

/// The entries of the Windows edit control's context menu (`EDIT_WM_ContextMenu`), shown by
/// edits and memos without a context menu of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Undo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}

impl MenuCommand {
    pub const ALL: [MenuCommand; 6] = [
        MenuCommand::Undo,
        MenuCommand::Cut,
        MenuCommand::Copy,
        MenuCommand::Paste,
        MenuCommand::Delete,
        MenuCommand::SelectAll,
    ];

    /// The item name in the menu (reported as its `Event::Click`).
    pub fn name(self) -> &'static str {
        match self {
            MenuCommand::Undo => id::UNDO,
            MenuCommand::Cut => id::CUT,
            MenuCommand::Copy => id::COPY,
            MenuCommand::Paste => id::PASTE,
            MenuCommand::Delete => id::DELETE,
            MenuCommand::SelectAll => id::SELECT_ALL,
        }
    }

    pub fn from_name(name: &str) -> Option<MenuCommand> {
        MenuCommand::ALL.into_iter().find(|c| c.name() == name)
    }

    /// The caption the program has set ([`set_menu_captions`]); without one, that of a German
    /// Windows (user32's menu resource).
    pub fn caption(self) -> String {
        let set = MENU_CAPTIONS.with(|c| {
            let c = c.borrow();
            c.iter().find(|(cmd, _)| *cmd == self).map(|(_, caption)| caption.clone())
        });
        set.unwrap_or_else(|| {
            match self {
                MenuCommand::Undo => "&Rückgängig",
                MenuCommand::Cut => "&Ausschneiden",
                MenuCommand::Copy => "&Kopieren",
                MenuCommand::Paste => "E&infügen",
                MenuCommand::Delete => "&Löschen",
                MenuCommand::SelectAll => "Alles &markieren",
            }
            .to_string()
        })
    }

    /// Whether the entry is enabled for this text and state; `can_paste`: the clipboard holds
    /// text.
    pub fn enabled(self, text: &str, st: &EditState, opts: &Options, can_paste: bool) -> bool {
        let (a, b) = st.selection();
        let sel = a != b;
        match self {
            MenuCommand::Undo => st.can_undo() && !opts.read_only,
            MenuCommand::Cut => sel && opts.password.is_none() && !opts.read_only,
            MenuCommand::Copy => sel && opts.password.is_none(),
            MenuCommand::Paste => can_paste && !opts.read_only,
            MenuCommand::Delete => sel && !opts.read_only,
            MenuCommand::SelectAll => a != 0 || b != text.chars().count(),
        }
    }
}

thread_local! {
    static MENU_CAPTIONS: std::cell::RefCell<Vec<(MenuCommand, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Sets the captions of the edit context menu (with `&` before the access key), as the
/// program has them in its language; a command without one keeps its caption. Like the
/// image lists (`images::set_list`) they belong to the thread of the windows.
pub fn set_menu_captions(captions: &[(MenuCommand, &str)]) {
    MENU_CAPTIONS.with(|c| {
        let mut c = c.borrow_mut();
        for &(cmd, caption) in captions {
            c.retain(|(have, _)| *have != cmd);
            c.push((cmd, caption.to_string()));
        }
    });
}

/// The edit context menu for `menu::MenuState::popup_object`: Undo, separator, Cut, Copy,
/// Paste, Delete, separator, Select All.
pub fn context_menu(
    text: &str,
    st: &EditState,
    opts: &Options,
    can_paste: bool,
) -> crate::widget::PopupMenu {
    use crate::widget::{MenuItem, PopupMenu};
    let item = |c: MenuCommand| MenuItem {
        name: c.name().to_string(),
        caption: c.caption(),
        enabled: c.enabled(text, st, opts, can_paste),
        ..MenuItem::default()
    };
    let sep = |n: &str| MenuItem { name: n.to_string(), separator: true, ..MenuItem::default() };
    use MenuCommand::*;
    PopupMenu {
        name: id::MENU.to_string(),
        images: None,
        items: vec![
            item(Undo),
            sep(id::SEPARATOR_1),
            item(Cut),
            item(Copy),
            item(Paste),
            item(Delete),
            sep(id::SEPARATOR_2),
            item(SelectAll),
        ],
    }
}

/// How to paint: text colour (`theme::text_color`), focus, and the caret's blink phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fg: Rgb,
    pub focused: bool,
    pub caret_visible: bool,
}

/// Paints text, selection and caret into `area` (from `theme::edit`). Without focus, selection
/// and scrolling this is the same as `theme::edit_text` (single line) and `form.rs` paint_lines.
pub fn paint(
    bmp: &mut Bitmap,
    face: &Face,
    area: Rect,
    text: &str,
    st: &EditState,
    opts: &Options,
    look: Look,
) {
    if look.focused
        && opts.password.is_none()
        && let Some(pre) = st.preedit.as_ref().filter(|p| !p.text.is_empty())
    {
        // The composition is painted as if typed at the caret, scrolled into view and
        // underlined; the caret stands at the IME's cursor in it.
        let caret = st.caret.min(text.chars().count());
        let mut shown = text.to_string();
        shown.insert_str(byte_at(text, caret), &pre.text);
        let n = pre.text.chars().count();
        let mut st2 = st.clone();
        st2.preedit = None;
        st2.caret = caret + pre.cursor.unwrap_or(n).min(n);
        st2.anchor = st2.caret;
        Editor { text: &mut shown, state: &mut st2, opts, measure: face, area, cache: None }
            .scroll_to_caret();
        let lay = Layout::new(&shown, opts, face, wrap_width(area, opts));
        let look = Look { caret_visible: look.caret_visible && pre.cursor.is_some(), ..look };
        paint_layout(bmp, face, area, &lay, &st2, opts, look);
        let f = frame(area, opts, lay.line_height);
        let top = if opts.multiline { st2.top.min(lay.lines.len() - 1) } else { 0 };
        underline(bmp, &lay, f.clip, f.x0 - st2.scroll_x, f.y0, top, (caret, caret + n), look.fg);
        return;
    }
    let lay = Layout::new(text, opts, face, wrap_width(area, opts));
    paint_layout(bmp, face, area, &lay, st, opts, look);
}

/// Underlines chars `range` of a layout whose first visible line `top` starts at (`x`, `y`),
/// within `clip` (an IME composition).
#[allow(clippy::too_many_arguments)]
pub(crate) fn underline(
    bmp: &mut Bitmap,
    lay: &Layout,
    clip: Rect,
    x: i32,
    y: i32,
    top: usize,
    range: (usize, usize),
    c: Rgb,
) {
    let lh = lay.line_height;
    bmp.with_clip(clip, |b| {
        for (row, li) in (top..lay.lines.len()).enumerate() {
            let l = lay.lines[li];
            let (s0, s1) = (range.0.max(l.start), range.1.min(l.end));
            if s0 >= s1 {
                continue;
            }
            let x0 = x + lay.widths[l.start..s0].iter().sum::<i32>();
            let x1 = x0 + lay.widths[s0..s1].iter().sum::<i32>();
            b.hline(x0 - clip.x, x1 - clip.x, y - clip.y + row as i32 * lh + lh - 1, c);
        }
    });
}

/// The caret's rectangle in the coordinates of `area` (where the IME puts its candidate
/// window).
pub fn caret_rect(text: &str, st: &EditState, opts: &Options, m: &dyn Measure, area: Rect) -> Rect {
    let lay = Layout::new(text, opts, m, wrap_width(area, opts));
    let lh = lay.line_height;
    let f = frame(area, opts, lh);
    let caret = st.caret.min(lay.len());
    let after_wrap = st.caret_after_wrap();
    let top = if opts.multiline { st.top.min(lay.lines.len() - 1) } else { 0 };
    let row = lay.caret_line(caret, after_wrap) as i32 - top as i32;
    let x = f.x0 - shown_scroll_x(st, &lay, &f) + lay.caret_x(caret, after_wrap);
    Rect::new(x, f.y0 + row * lh, 1, lh)
}

/// `scroll_x` kept within the text: a text set by the program may be shorter than the one the
/// position was for.
fn shown_scroll_x(st: &EditState, lay: &Layout, f: &Frame) -> i32 {
    st.scroll_x.min(lay.max_width - f.view_w).max(0)
}

/// `paint` with a layout already made.
pub fn paint_layout(
    bmp: &mut Bitmap,
    face: &Face,
    area: Rect,
    lay: &Layout,
    st: &EditState,
    opts: &Options,
    look: Look,
) {
    let lh = lay.line_height;
    let f = frame(area, opts, lh);
    let (sa, sb) = st.selection();
    let show_sel = sa != sb && (look.focused || !opts.hide_selection);
    let top = if opts.multiline { st.top.min(lay.lines.len() - 1) } else { 0 };
    // Positions relative to the clip rectangle.
    let x = f.x0 - f.clip.x - shown_scroll_x(st, lay, &f);
    let y0 = f.y0 - f.clip.y;
    bmp.with_clip(f.clip, |b| {
        for (row, li) in (top..lay.lines.len()).enumerate() {
            let y = y0 + row as i32 * lh;
            if y >= f.clip.h {
                break;
            }
            let l = lay.lines[li];
            let s = lay.line_text(li);
            face.draw(b, x, y, &s, look.fg);
            let (s0, s1) = (sa.max(l.start), sb.min(l.end));
            if show_sel && s0 < s1 {
                let x0 = x + lay.widths[l.start..s0].iter().sum::<i32>();
                let x1 = x0 + lay.widths[s0..s1].iter().sum::<i32>();
                let r = Rect::new(x0, y, x1 - x0, lh);
                b.fill_rect(r, color::HIGHLIGHT);
                b.with_clip(r, |c| face.draw(c, x - x0, 0, &s, color::HIGHLIGHT_TEXT));
            }
        }
        if look.focused && look.caret_visible {
            let (caret, after_wrap) = (st.caret.min(lay.len()), st.caret_after_wrap());
            let li = lay.caret_line(caret, after_wrap);
            if li >= top {
                let y = y0 + (li - top) as i32 * lh;
                let cx = x + lay.caret_x(caret, after_wrap);
                b.fill_rect(Rect::new(cx, y, 1, lh), color::WINDOW_TEXT);
            }
        }
    });
}
