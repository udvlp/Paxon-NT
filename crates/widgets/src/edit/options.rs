//! The properties that decide how a control edits.

/// Letter case an edit box forces on its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CharCase {
    #[default]
    Normal,
    Upper,
    Lower,
}

impl CharCase {
    /// `c` in this case, one char for one as Windows maps it: a letter whose upper case has more
    /// chars stays as it is (ß, the ligatures), İ lowers to i.
    pub fn apply(self, c: char) -> char {
        match self {
            CharCase::Normal => c,
            CharCase::Upper => {
                let mut u = c.to_uppercase();
                match (u.next(), u.next()) {
                    (Some(one), None) => one,
                    _ => c,
                }
            }
            // Only İ lowers to more than one char (i and a combining dot); its simple one is i.
            CharCase::Lower => c.to_lowercase().next().unwrap_or(c),
        }
    }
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
    /// The Mac's text keys (on macOS): Option+arrow by word, Cmd+arrow to the start or end of
    /// the line or text, Option+Backspace deletes a word, Cmd+Backspace to the line start.
    /// Cmd arrives as Ctrl ([`crate::input::Mods`]).
    pub mac_keys: bool,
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
            mac_keys: cfg!(target_os = "macos"),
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
            mac_keys: cfg!(target_os = "macos"),
        }
    }

    /// The options of a combo box's edit (maximal length, letter case).
    pub fn of_combo(cb: &crate::widget::ComboBox) -> Self {
        Options { max_length: cb.max_length, char_case: cb.char_case, ..Options::single_line() }
    }
}
