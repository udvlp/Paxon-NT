//! The selection, the mouse, the caret and the keys of a console.

use super::*;

impl Buffer {
    pub fn selection(&self) -> Option<Selection> {
        self.sight.selection
    }

    pub fn unselect(&mut self) -> bool {
        self.sight.anchor = None;
        self.sight.selection.take().is_some()
    }

    /// Selects from cell (`x0`, `y0`) up to cell (`x1`, `y1`), the end excluded, as a drag of
    /// the mouse would.
    pub fn select(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.sight.anchor = Some((x0, y0));
        self.modify_selection(x1, y1);
    }

    /// The selection from the anchor to cell (`x`, `y`).
    fn modify_selection(&mut self, x: i32, y: i32) -> bool {
        let Some((ax, ay)) = self.sight.anchor else { return false };
        let (cols, rows) = (self.cols as i32, self.rows as i32);
        let mut s = if ay > y || (ay == y && ax > x) {
            Selection { top: y, left: x, bottom: ay, right: ax - 1 }
        } else {
            Selection { top: ay, left: ax, bottom: y, right: x - 1 }
        };
        if s.left < 0 {
            s.left = 0;
        } else if s.left >= cols {
            s.left = 0;
            s.top += 1;
        }
        if s.top < 0 {
            s.top = 0;
        } else if s.top >= rows {
            s.top = rows - 1;
        }
        if s.right < 0 {
            s.right = cols - 1;
            s.bottom -= 1;
        } else if s.right >= cols {
            s.right = cols - 1;
        }
        if s.bottom > rows {
            s.bottom = rows;
            s.right = 0;
        }
        let new = (s.top <= s.bottom).then_some(s);
        let changed = new != self.sight.selection;
        self.sight.selection = new;
        changed
    }

    /// The selected text, lines without trailing blanks, joined with CR LF.
    pub fn selected_text(&self) -> String {
        let Some(s) = self.sight.selection else { return String::new() };
        let mut out = String::new();
        let y2 = s.bottom.min(self.rows as i32 - 1);
        let mut x = s.left;
        for i in s.top..=y2 {
            let len = if i < s.bottom { self.cols as i32 - x } else { s.right + 1 - x };
            let line = self.lines.get(i as usize).map(Vec::as_slice).unwrap_or(&[]);
            let text: String =
                (x..x + len).map(|k| line.get(k as usize).map_or(' ', |&(c, _)| c)).collect();
            // a line the text goes on from at the line end (`LineHeader::wrapped`): no line
            // break, its blanks are text
            let goes_on = i < y2 && self.heads.get(i as usize + 1).is_some_and(|h| h.wrapped);
            if goes_on {
                out.push_str(&text);
            } else {
                out.push_str(text.trim_end_matches(|c: char| c <= ' '));
            }
            if i < y2 && !goes_on {
                out.push_str("\r\n");
            }
            x = 0;
        }
        out
    }

    /// The cell under (`x`, `y`) for a click; the line may be `rows`.
    fn cell(&self, view: &View, x: i32, y: i32) -> (i32, i32) {
        let (x, y) = (x - view.r.x, y - view.r.y);
        let xt = ((x - GUTTER + view.cw / 2 - 1) / view.cw).max(0);
        let yt = ((y + self.origin(view) as i32 * view.ch) / view.ch).clamp(0, self.rows as i32);
        (xt, yt)
    }

    // --- mouse ---

    /// A mouse button went down at (`x`, `y`) (coordinates of `view.r`), the `clicks`th click
    /// in a row; a double click on a word selects it. Returns whether to repaint.
    pub fn mouse_down(
        &mut self,
        view: &View,
        x: i32,
        y: i32,
        button: MouseButton,
        clicks: u32,
    ) -> bool {
        if view.scrolls(self) && x >= view.text_width(self) + view.r.x {
            if button != MouseButton::Left {
                return false;
            }
            let range = self.range(view);
            let out = self.sight.bar.mouse_down(view.bar_rect(), true, &range, x, y);
            return out.scroll.is_some_and(|s| self.apply(view, s)) | out.repaint;
        }
        let (xt, yt) = self.cell(view, x, y);
        let yt_caret = yt.min(self.rows as i32 - 1);
        let in_text = x - view.r.x > GUTTER;
        let on_selection = self.sight.selection.is_some_and(|s| s.contains(xt, yt_caret));
        let mut repaint = false;
        self.sight.link_press =
            (button == MouseButton::Left && in_text && clicks == 1 && !on_selection)
                .then(|| self.link_at(view, x, y))
                .flatten();
        if button == MouseButton::Left
            && in_text
            && clicks == 2
            && let Some((wy, x1, x2)) = self.word_at(view, x, y)
        {
            self.sight.on_selection = None;
            self.sight.selecting = false;
            self.sight.anchor = Some((x1, wy));
            return self.modify_selection(x2, wy) | self.set_caret(x2, wy);
        }
        match button {
            MouseButton::Left if in_text => {
                if on_selection {
                    self.sight.on_selection = Some((x, y));
                } else {
                    self.sight.anchor = Some((xt, yt_caret));
                    repaint |= self.sight.selection.take().is_some();
                    repaint |= self.set_caret(xt, yt_caret);
                    self.sight.selecting = true;
                }
            }
            // the right button keeps a selection wherever it is pressed, so that a shaky hand
            // that misses the selected text still finds Copy in the context menu
            MouseButton::Right if self.sight.selection.is_some() => {}
            MouseButton::Right if in_text => repaint |= self.set_caret(xt, yt_caret),
            MouseButton::Left | MouseButton::Right => {
                // the gutter: a click outside the selected lines unselects, the caret goes to
                // the line's start
                if !self.sight.selection.is_some_and(|s| yt_caret >= s.top && yt_caret <= s.bottom)
                {
                    repaint |= self.sight.selection.take().is_some();
                    if self.sight.caret.is_none_or(|(_, y)| y != yt_caret) {
                        repaint |= self.set_caret(0, yt_caret);
                    }
                }
            }
            MouseButton::Middle => {}
        }
        repaint
    }

    /// The word under (`x`, `y`) for a double click: letters, digits, `-` and `_` around the
    /// character there, as (line, first column, column after it); `None` off a word.
    fn word_at(&self, view: &View, x: i32, y: i32) -> Option<(i32, i32, i32)> {
        let (_, yt) = self.cell(view, x, y);
        let col = usize::try_from((x - view.r.x - GUTTER).div_euclid(view.cw)).ok()?;
        let line = self.lines.get(usize::try_from(yt).ok()?)?;
        let word =
            |i: usize| line.get(i).is_some_and(|&(c, _)| c.is_alphanumeric() || "-_".contains(c));
        if !word(col) {
            return None;
        }
        let x1 = (0..col).rev().take_while(|&i| word(i)).last().unwrap_or(col);
        let x2 = (col..line.len()).take_while(|&i| word(i)).last().unwrap_or(col) + 1;
        Some((yt, x1 as i32, x2 as i32))
    }

    fn set_caret(&mut self, x: i32, y: i32) -> bool {
        self.sight.caret.replace((x, y)) != Some((x, y))
    }

    /// The mouse moved to (`x`, `y`). While selecting, extends the selection and scrolls when
    /// the mouse is above or below the text (call again from a timer, about every 20 ms, while
    /// the mouse rests there). Returns whether to repaint.
    pub fn mouse_move(&mut self, view: &View, x: i32, y: i32) -> Response {
        let range = self.range(view);
        let bar = if view.scrolls(self) {
            self.sight.bar.mouse_move(view.bar_rect(), true, &range, x, y)
        } else {
            Default::default()
        };
        if self.sight.bar.captured() {
            let repaint = bar.scroll.is_some_and(|s| self.apply(view, s)) | bar.repaint;
            return Response { repaint, action: None };
        }
        let mut repaint = bar.repaint;
        let mut action = None;
        // pressed on the selection and moved 8 pixels: the selected text is dragged out (on
        // Windows, where the program can be a drag source); the selection stays
        if let Some((px, py)) = self.sight.on_selection
            && cfg!(windows)
            && ((x - px).abs() >= DRAG_DISTANCE || (y - py).abs() >= DRAG_DISTANCE)
        {
            self.sight.on_selection = None;
            let text = self.selected_text();
            action = (!text.is_empty()).then_some(Action::DragText(text));
        }
        if self.sight.selecting {
            let (xt, yt) = self.cell(view, x, y);
            repaint |= self.set_caret(xt, yt.min(self.rows as i32 - 1));
            repaint |= self.modify_selection(xt, yt);
            let origin = self.origin(view) as i32;
            if yt < origin {
                repaint |= self.scroll_to(view, origin - SELECT_SCROLL);
            } else if yt >= origin + view.client_rows() as i32 {
                repaint |= self.scroll_to(view, origin + SELECT_SCROLL);
            }
        }
        Response { repaint, action }
    }

    /// Auto-repeat while a mouse button is held (call from a timer): the scroll bar's arrows
    /// and track, or selecting beyond the window.
    pub fn repeat(&mut self, now: Instant, view: &View, x: i32, y: i32) -> bool {
        if self.sight.bar.captured() {
            let range = self.range(view);
            return self
                .sight
                .bar
                .repeat(now, view.bar_rect(), true, &range, x, y)
                .is_some_and(|s| self.apply(view, s));
        }
        self.sight.selecting && self.mouse_move(view, x, y).repaint
    }

    /// A mouse button went up: a click in the gutter or on a web address asks for its action.
    pub fn mouse_up(&mut self, view: &View, x: i32, y: i32, button: MouseButton) -> Response {
        if button != MouseButton::Left {
            return Response::default();
        }
        let mut action = None;
        // released on the web address it went down on, nothing selected: it is opened
        if let Some(url) = self.sight.link_press.take()
            && !self.sight.bar.captured()
            && self.selected_text().is_empty()
            && self.link_at(view, x, y).as_ref() == Some(&url)
        {
            action = Some(Action::OpenLink(url));
        }
        // released over the gutter reports the line there, unless the scroll bar was held or
        // text selected up to there
        let selected = self.sight.selecting && self.sight.selection.is_some();
        if !self.sight.bar.captured() && !selected && x - view.r.x <= GUTTER {
            let yt = ((y - view.r.y + self.origin(view) as i32 * view.ch) / view.ch)
                .clamp(0, self.rows as i32 - 1);
            action = Some(Action::GutterClick(yt));
        }
        let mut repaint = self.sight.bar.mouse_up();
        self.sight.selecting = false;
        if self.sight.on_selection.take().is_some() {
            // a click on the selection (no drag) unselects
            repaint |= self.sight.selection.take().is_some();
        }
        Response { repaint, action }
    }

    /// The mouse left the console.
    pub fn mouse_leave(&mut self) -> bool {
        self.sight.bar.mouse_leave()
    }

    // --- keyboard ---

    /// The text caret as (column, line): where the keyboard or the mouse put it, else at the
    /// start of the last visible line.
    pub fn caret(&self, view: &View) -> (i32, i32) {
        self.sight.caret.unwrap_or_else(|| {
            (0, (self.origin(view) + view.client_rows()).min(self.rows) as i32 - 1)
        })
    }

    /// The caret set by the program: a caret above the window scrolls it there.
    pub fn move_caret(&mut self, view: &View, x: i32, y: i32) -> bool {
        let mut changed = self.set_caret(x, y);
        if y < self.origin(view) as i32 {
            changed |= self.scroll_to(view, y);
        }
        changed
    }

    /// The caret to the start of the next line, as the Down key moves it.
    pub fn caret_line_down(&mut self, view: &View) -> bool {
        let (_, y) = self.caret(view);
        let moved = self.set_caret(0, y);
        self.step_caret(view, Motion::Down, false) | moved
    }

    /// Length of line `y`.
    pub(super) fn line_len(&self, y: i32) -> i32 {
        self.lines.get(y.max(0) as usize).map_or(0, |l| l.len() as i32)
    }

    /// The arrows, Page Up/Down (with Ctrl: scroll a line, the caret kept
    /// in the window), Home and End (with Ctrl: the text's start, the output cursor) move the
    /// caret, scrolling it into view; with Shift they select from the anchor, else they drop the
    /// selection. Ctrl+C and Ctrl+Insert copy the selection. `Some(repaint)` if the key was
    /// used; other keys (Tab: the next control) are not.
    pub fn key(
        &mut self,
        view: &View,
        key: Key,
        mods: Mods,
        clip: &mut dyn Clipboard,
    ) -> Option<bool> {
        if mods.alt {
            return None;
        }
        if mods.ctrl && !mods.shift && matches!(key, Key::Char('c' | 'C') | Key::Insert) {
            self.copy(clip);
            return Some(false);
        }
        let motion = Motion::of(key, mods.ctrl)?;
        Some(self.step_caret(view, motion, mods.shift))
    }

    /// Moves the caret as the keys of [`Buffer::key`] do, scrolling the text along; `extend`
    /// (Shift) selects from where the selection began to the caret, else the selection goes.
    /// Returns whether anything changed.
    pub fn step_caret(&mut self, view: &View, motion: Motion, extend: bool) -> bool {
        let before = (self.sight.caret, self.sight.selection, self.sight.back, self.sight.anchor);
        let old = self.caret(view);
        let (mut cx, mut cy) = old;
        let (rows, client) = (self.rows as i32, view.client_rows() as i32);
        let origin = self.origin(view) as i32;
        match motion {
            Motion::Left => cx = (cx - 1).max(0),
            Motion::Right if cx < self.cols as i32 => cx += 1,
            Motion::Right => {}
            Motion::Up | Motion::Down => {
                if motion == Motion::Up && cy > 0 {
                    cy -= 1;
                } else if motion == Motion::Down && cy < rows - 1 {
                    cy += 1;
                }
                if cy < origin {
                    self.scroll_to(view, cy);
                } else if cy >= origin + client {
                    self.scroll_to(view, cy - client + 1);
                }
                cx = cx.min(self.line_len(cy));
            }
            Motion::ScrollUp | Motion::ScrollDown => {
                let down = motion == Motion::ScrollDown;
                self.scroll_to(view, origin + if down { 1 } else { -1 });
                let o = self.origin(view) as i32;
                cy = if down { cy.max(o) } else { cy.min(o + client - 1) };
                cx = cx.min(self.line_len(cy));
            }
            Motion::PageUp | Motion::PageDown => {
                if motion == Motion::PageDown {
                    cy = (cy + client).min(rows - 1);
                    if cy >= origin + client {
                        self.scroll_to(view, origin + client);
                    }
                } else {
                    cy = (cy - client).max(0);
                    if cy < origin {
                        self.scroll_to(view, origin - client);
                    }
                }
                cx = cx.min(self.line_len(cy));
            }
            Motion::Top => {
                (cx, cy) = (0, 0);
                self.scroll_top(view);
            }
            Motion::LineStart => cx = 0,
            Motion::Bottom => {
                (cx, cy) = (self.cursor_x as i32, rows - 1);
                self.scroll_bottom(view);
            }
            Motion::LineEnd => cx = self.line_len(cy),
        }
        self.sight.caret = Some((cx, cy));
        if extend {
            if self.sight.anchor.is_none() {
                self.sight.anchor = Some(old);
            }
            self.modify_selection(cx, cy);
        } else {
            self.sight.anchor = Some((cx, cy));
            self.sight.selection = None;
        }
        (self.sight.caret, self.sight.selection, self.sight.back, self.sight.anchor) != before
    }

    /// Copies the selected text, if there is any.
    pub fn copy(&self, clip: &mut dyn Clipboard) {
        let text = self.selected_text();
        if !text.is_empty() {
            clip.set(&text.replace("\r\n", "\n"));
        }
    }
}

/// A move of the caret ([`Buffer::step_caret`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    /// A window's height up or down.
    PageUp,
    PageDown,
    /// The text one line up or down, the caret kept in the window (Ctrl+PageUp/PageDown).
    ScrollUp,
    ScrollDown,
    LineStart,
    LineEnd,
    /// The start of the oldest line (Ctrl+Home).
    Top,
    /// The cursor, the end of the text (Ctrl+End).
    Bottom,
}

impl Motion {
    /// The motion of a key, with Ctrl held or not; `None`: the key moves nothing.
    pub fn of(key: Key, ctrl: bool) -> Option<Motion> {
        Some(match key {
            Key::Left => Motion::Left,
            Key::Right => Motion::Right,
            Key::Up => Motion::Up,
            Key::Down => Motion::Down,
            Key::PageUp if ctrl => Motion::ScrollUp,
            Key::PageDown if ctrl => Motion::ScrollDown,
            Key::PageUp => Motion::PageUp,
            Key::PageDown => Motion::PageDown,
            Key::Home if ctrl => Motion::Top,
            Key::End if ctrl => Motion::Bottom,
            Key::Home => Motion::LineStart,
            Key::End => Motion::LineEnd,
            _ => return None,
        })
    }
}
