//! The run-time state of an edit control: caret, selection, scroll position, undo, IME
//! composition, a memo's scroll bars.

use super::Options;
use crate::scrollbar::ScrollBar;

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
    pub(super) goal_x: Option<i32>,
    /// Single-level undo: the text before the last change (undo again redoes).
    pub(super) undo: Option<Undo>,
    /// The kind of the last change and the caret after it, for merging typed chars into one
    /// undo step.
    pub(super) merge: Option<(Group, usize)>,
    pub(super) drag: Option<Drag>,
    /// The caret position this holds is shown at the end of a line wrapped inside a word, not
    /// at the start of the next line, which is the same position (`EF_AFTER_WRAP`).
    pub(super) eol: Option<usize>,
    /// An IME composition in progress, shown at the caret but not part of the text.
    pub preedit: Option<Preedit>,
    /// Memos: the mouse state of the vertical and the horizontal scroll bar.
    pub vbar: ScrollBar,
    pub hbar: ScrollBar,
    /// The size of the control the scroll position was made for (`Control::layout`).
    pub(crate) fitted: Option<(i32, i32)>,
}

/// An IME composition string (`WM_IME_COMPOSITION` before the result).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// The IME's cursor in chars of `text`; `None` hides the caret.
    pub cursor: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Undo {
    pub(super) text: String,
    pub(super) caret: usize,
    pub(super) anchor: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Type,
    Backspace,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Drag {
    pub(super) x: i32,
    pub(super) y: i32,
    /// Selecting by words (after a double click): the word clicked first.
    pub(super) word: Option<(usize, usize)>,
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
