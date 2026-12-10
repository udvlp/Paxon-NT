//! Small helpers to read and set the state of the controls of a live form by name: check
//! marks, texts, captions, list items and the selection.
//!
//! The name must be one of the form's: a name it does not have is a mistake of the program
//! (a debug build stops there, a release build does nothing). Where a control is optional,
//! [`FormExt::try_ctl`] asks first.

use widgets::{Control, Fonts};

/// The controls of a form by name.
pub trait FormExt {
    /// The control `id`, which the form must have.
    fn ctl(&self, id: &str) -> &Control;
    /// The control `id`, which the form must have.
    fn ctl_mut(&mut self, id: &str) -> &mut Control;
    /// The control `id` if the form has it.
    fn try_ctl(&self, id: &str) -> Option<&Control>;
    /// The control `id` if the form has it.
    fn try_ctl_mut(&mut self, id: &str) -> Option<&mut Control>;
}

impl FormExt for Control {
    fn ctl(&self, id: &str) -> &Control {
        let name = &self.name;
        self.find(id).unwrap_or_else(|| panic!("form {name} has no control {id}"))
    }

    fn ctl_mut(&mut self, id: &str) -> &mut Control {
        if self.find(id).is_none() {
            panic!("form {} has no control {id}", self.name);
        }
        self.find_mut(id).expect("found")
    }

    fn try_ctl(&self, id: &str) -> Option<&Control> {
        self.find(id)
    }

    fn try_ctl_mut(&mut self, id: &str) -> Option<&mut Control> {
        self.find_mut(id)
    }
}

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
    required(form, name).map(|c| c.text().to_string()).unwrap_or_default()
}

pub fn set_combo_text(form: &mut Control, name: &str, text: &str) {
    set_text(form, name, text);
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
pub fn set_items(form: &mut Control, name: &str, items: &[&str], index: Option<usize>) {
    if let Some(c) = required_mut(form, name) {
        c.set_items(items, index);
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
