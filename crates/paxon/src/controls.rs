//! Small helpers to read and set the state of the controls of a live form by name: check
//! marks, texts, captions, list items and the selection.

use widgets::{Control, Fonts};

pub fn set_checked(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = form.find_mut(name) {
        c.set_checked(on);
    }
}

pub fn checked(form: &Control, name: &str) -> Option<bool> {
    form.find(name).map(Control::checked)
}

pub fn set_text(form: &mut Control, name: &str, text: &str) {
    if let Some(c) = form.find_mut(name) {
        c.set_text(text);
    }
}

pub fn text(form: &Control, name: &str) -> Option<String> {
    form.find(name).map(|c| c.text().to_string())
}

/// The text of a combo box (the edit of one that has one).
pub fn combo_text(form: &Control, name: &str) -> String {
    form.find(name).map(|c| c.text().to_string()).unwrap_or_default()
}

pub fn set_combo_text(form: &mut Control, name: &str, text: &str) {
    set_text(form, name, text);
}

pub fn set_caption(form: &mut Control, name: &str, caption: &str) {
    if let Some(c) = form.find_mut(name) {
        c.set_caption(caption);
    }
}

pub fn caption(form: &Control, name: &str) -> Option<String> {
    form.find(name).map(|c| c.caption().to_string())
}

pub fn set_enabled(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = form.find_mut(name) {
        c.enabled = on;
    }
}

pub fn set_visible(form: &mut Control, name: &str, on: bool) {
    if let Some(c) = form.find_mut(name) {
        c.visible = on;
    }
}

/// A list or combo box with these items and this one selected.
pub fn set_items(form: &mut Control, name: &str, items: &[&str], index: Option<usize>) {
    if let Some(c) = form.find_mut(name) {
        c.set_items(items, index);
    }
}

pub fn selected(form: &Control, name: &str) -> Option<usize> {
    form.find(name).and_then(Control::selected)
}

pub fn set_selected(form: &mut Control, name: &str, index: Option<usize>) {
    if let Some(c) = form.find_mut(name) {
        c.set_selected(index);
    }
}

/// The items of a list or combo box.
pub fn items(form: &Control, name: &str) -> Vec<String> {
    form.find(name).map(|c| c.items().to_vec()).unwrap_or_default()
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
    let t = text(form, name).unwrap_or_default();
    devices::tnc::parse_clamped(&t, old, min, max)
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
