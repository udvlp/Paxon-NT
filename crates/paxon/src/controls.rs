//! Small helpers to read and set the state of the controls of a live form by name: check
//! marks, texts, captions, list items and the selection.
//!
//! The name must be one of the form's: a name it does not have is a mistake of the program
//! (a debug build stops there, a release build does nothing). Where a control is optional,
//! `Control::find` asks first.

use widgets::{Control, Fonts};

/// The control `name` of a form that must have it (see the module).
fn required<'a>(form: &'a Control, name: &str) -> Option<&'a Control> {
    let c = form.find(name);
    debug_assert!(c.is_some(), "form {} has no control {name}", form.name);
    c
}

fn required_mut<'a>(form: &'a mut Control, name: &str) -> Option<&'a mut Control> {
    debug_assert!(form.find(name).is_some(), "form {} has no control {name}", form.name);
    form.find_mut(name)
}

pub fn set_checked(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = required_mut(form, name) {
        c.set_checked(on);
    }
}

pub fn checked(form: &Control, name: &str) -> Option<bool> {
    required(form, name).map(Control::checked)
}

pub fn set_text(form: &mut Control, name: &str, text: &str) {
    if let Some(c) = required_mut(form, name) {
        c.set_text(text);
    }
}

pub fn text(form: &Control, name: &str) -> Option<String> {
    required(form, name).map(|c| c.text().to_string())
}

/// The text of a combo box (the edit of one that has one).
pub fn combo_text(form: &Control, name: &str) -> String {
    text(form, name).unwrap_or_default()
}

pub fn set_caption(form: &mut Control, name: &str, caption: &str) {
    if let Some(c) = required_mut(form, name) {
        c.set_caption(caption);
    }
}

pub fn caption(form: &Control, name: &str) -> Option<String> {
    required(form, name).map(|c| c.caption().to_string())
}

pub fn set_enabled(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = required_mut(form, name) {
        c.enabled = on;
    }
}

pub fn set_visible(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = required_mut(form, name) {
        c.visible = on;
    }
}

/// A list or combo box with these items and this one selected.
pub fn set_items<S: AsRef<str>>(form: &mut Control, name: &str, items: &[S], index: Option<usize>) {
    if let Some(c) = required_mut(form, name) {
        c.set_items(items, index);
    }
}

/// New items for a combo box in an open dialog: what the user typed or chose stays.
pub fn update_items<S: AsRef<str>>(form: &mut Control, name: &str, items: &[S]) {
    if let Some(c) = required_mut(form, name) {
        c.update_items(items);
    }
}

pub fn selected(form: &Control, name: &str) -> Option<usize> {
    required(form, name).and_then(Control::selected)
}

pub fn set_selected(form: &mut Control, name: &str, index: Option<usize>) {
    if let Some(c) = required_mut(form, name) {
        c.set_selected(index);
    }
}

/// The items of a list or combo box.
pub fn items(form: &Control, name: &str) -> Vec<String> {
    required(form, name).map(|c| c.items().to_vec()).unwrap_or_default()
}

/// The lines of a memo: a last empty line does not count.
pub fn memo_lines(form: &Control, name: &str) -> Vec<String> {
    let t = text(form, name).unwrap_or_default();
    if t.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> =
        t.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

pub fn set_memo_lines(form: &mut Control, name: &str, lines: &[String]) {
    set_text(form, name, &lines.join("\n"));
}

/// The number in the edit `name` (trimmed), `old` if it is none, limited to `min..=max`.
pub fn read_number(form: &Control, name: &str, old: i64, min: i64, max: i64) -> i64 {
    parse_clamped(&text(form, name).unwrap_or_default(), old, min, max)
}

/// A number typed in the settings dialog, limited to `min..=max`; `old` when it is no number.
pub fn parse_clamped(text: &str, old: i64, min: i64, max: i64) -> i64 {
    text.trim().parse::<i64>().unwrap_or(old).clamp(min, max)
}

/// Lines of `text` broken at blanks to fit `width` pixels (`DT_WORDBREAK`).
pub fn wrap(text: &str, width: i32, fonts: &Fonts, font: &widgets::form::FontSpec) -> Vec<String> {
    let face = fonts.face(&font.name, font.height, font.bold);
    let mut out = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate =
                if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && face.text_width(&candidate) > width {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::parse_clamped;

    #[test]
    fn numbers_are_clamped() {
        assert_eq!(parse_clamped("300", 25, 0, 255), 255);
        assert_eq!(parse_clamped(" 7 ", 25, 0, 255), 7);
        assert_eq!(parse_clamped("x", 25, 0, 255), 25);
        assert_eq!(parse_clamped("16", 0, 0, 15), 15);
    }
}
