//! Text helpers: setting an edit's text, chars and bytes, the change between two texts.

use super::Splice;

/// The program sets the text of an edit or memo (`WM_SETTEXT`). In a memo CR LF, CR and LF each
/// break the line. A text other than the one it has starts the editing anew: caret and scroll
/// position at the start, nothing to undo.
pub fn set_text(e: &mut crate::widget::Edit, text: &str) {
    let text = if e.multiline { normalize_newlines(text) } else { text.to_string() };
    if e.text != text {
        e.text = text;
        e.state.reset();
    }
}

/// The user changed the text: what the editor made of it, with the state it left.
pub(crate) fn put_edited(e: &mut crate::widget::Edit, text: String) {
    e.text = if e.multiline { normalize_newlines(&text) } else { text };
}

/// CR LF and lone CR become `\n`, the only line break inside the edit model.
pub fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

pub(super) fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Byte offset of char `i` in `s`.
pub(super) fn byte_at(s: &str, i: usize) -> usize {
    s.char_indices().nth(i).map_or(s.len(), |(b, _)| b)
}

/// Length as Windows counts it for `Options::max_length` (a line break is CR LF).
pub(super) fn limit_len(s: &str) -> usize {
    s.chars().map(|c| if c == '\n' { 2 } else { 1 }).sum()
}

/// The change between two texts, from the common start and end.
pub(super) fn diff(old: &str, new: &str) -> Splice {
    let (a, b): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let max_tail = a.len().min(b.len()) - start;
    let tail =
        a.iter().rev().zip(b.iter().rev()).take(max_tail).take_while(|(x, y)| x == y).count();
    Splice { start, removed: a.len() - start - tail, inserted: b.len() - start - tail }
}
