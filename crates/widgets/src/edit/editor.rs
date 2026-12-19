//! `Editor`: keyboard, mouse, clipboard and undo on a text, as the Windows EDIT control
//! handles them.

use crate::bitmap::Rect;
use crate::input::{Key, Mods};

use super::text::{byte_at, diff, is_blank, limit_len, normalize_newlines};
use super::view::{Frame, frame, wrap_width};
use super::{
    CharCase, Clipboard, Drag, EditState, Group, Layout, LayoutCache, Measure, MenuCommand,
    Options, Undo,
};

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

/// A text key of the Mac as the PC key that does the same, Shift kept (`None`: the Mac takes
/// the key as the PC does). Cmd arrives as `ctrl`, Option as `alt`. Cmd+Backspace, which has no
/// PC key, is handled by [`Editor::key`].
pub fn mac_text_key(key: Key, mods: Mods) -> Option<(Key, Mods)> {
    let (cmd, option) = (mods.ctrl && !mods.alt, mods.alt && !mods.ctrl);
    let pc = |key: Key, ctrl: bool| Some((key, Mods { shift: mods.shift, ctrl, alt: false }));
    match key {
        // Option: by word
        Key::Left | Key::Right | Key::Backspace | Key::Delete if option => pc(key, true),
        // Cmd: to the start or end of the line, up and down to that of the text
        Key::Left if cmd => pc(Key::Home, false),
        Key::Right if cmd => pc(Key::End, false),
        Key::Up if cmd => pc(Key::Home, true),
        Key::Down if cmd => pc(Key::End, true),
        _ => None,
    }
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

    pub(super) fn frame(&self) -> Frame {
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
        if self.opts.mac_keys {
            // Cmd+Backspace: everything from the start of the line to the caret
            if key == Key::Backspace && mods.ctrl && !mods.alt && !mods.shift {
                let lay = self.layout();
                let (a, b) = self.state.selection();
                let caret = self.state.caret;
                let line = lay.caret_line(caret, self.state.caret_after_wrap());
                let (from, to) = if a != b { (a, b) } else { (lay.lines[line].start, caret) };
                return if from < to {
                    self.replace(from, to, "", None)
                } else {
                    Response::HANDLED
                };
            }
            if let Some((key, mods)) = mac_text_key(key, mods) {
                return self.key_pc(key, mods, clip);
            }
        }
        self.key_pc(key, mods, clip)
    }

    /// A key as Windows' edit control takes it (the Mac's text keys translated already).
    fn key_pc(&mut self, key: Key, mods: Mods, clip: &mut dyn Clipboard) -> Response {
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
        let case = |c: char| -> String {
            match self.opts.char_case {
                CharCase::Normal => c.to_string(),
                CharCase::Upper => c.to_uppercase().collect(),
                CharCase::Lower => c.to_lowercase().collect(),
            }
        };
        let (bs, be) = (byte_at(self.text, start), byte_at(self.text, end));
        let mut room = match self.opts.max_length {
            0 => usize::MAX,
            max => max.saturating_sub(limit_len(self.text) - limit_len(&self.text[bs..be])),
        };
        // A letter whose other case is longer (ß → SS) goes in whole or not at all.
        let mut ins_cased = String::with_capacity(ins.len());
        for c in ins.chars() {
            let cased = case(c);
            let n = limit_len(&cased);
            if n > room {
                break;
            }
            room -= n;
            ins_cased.push_str(&cased);
        }
        let ins = ins_cased;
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
        let mut s = normalize_newlines(&s);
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
