//! The text field: its properties beside the state editing keeps.

use super::{CharCase, EditState};
use crate::props::{HAlign, ScrollBars};

/// A text field: one line, several lines, or read-only formatted text.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub text: String,
    pub multiline: bool,
    pub scroll_bars: ScrollBars,
    pub word_wrap: bool,
    pub want_returns: bool,
    pub read_only: bool,
    /// Maximal length in chars; 0: none.
    pub max_length: usize,
    pub char_case: CharCase,
    pub password_char: Option<char>,
    pub hide_selection: bool,
    pub auto_select: bool,
    pub numbers_only: bool,
    pub align: HAlign,
    /// No frame.
    pub borderless: bool,
    /// Formatted text (RTF) shown read-only instead of `text`.
    pub rich_text: Option<crate::rtf::RichText>,
    /// Scroll bars that are not needed are hidden (input lines, formatted text, and memos
    /// that set it; without it a memo always shows the bars it has).
    pub hide_scroll_bars: bool,
    /// Losing the focus is reported.
    pub exit_events: bool,
    /// Caret, selection, scrolling and undo.
    pub state: EditState,
}

impl Default for Edit {
    fn default() -> Self {
        Edit {
            text: String::new(),
            multiline: false,
            scroll_bars: ScrollBars::None,
            word_wrap: true,
            want_returns: true,
            read_only: false,
            max_length: 0,
            char_case: CharCase::Normal,
            password_char: None,
            hide_selection: true,
            auto_select: true,
            numbers_only: false,
            align: HAlign::Left,
            borderless: false,
            rich_text: None,
            hide_scroll_bars: false,
            exit_events: false,
            state: EditState::default(),
        }
    }
}
