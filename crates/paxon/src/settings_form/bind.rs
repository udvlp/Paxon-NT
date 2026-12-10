//! What a control of a page shows of the settings: `fill` puts it in, `apply` takes it back,
//! each from one line of a page's table.

use super::{set_checked, set_items, set_text, text};
use crate::controls::{checked, selected};
use config::Config;
use widgets::Control;
use widgets::widget::Kind;

/// A control and the setting it shows.
pub enum Bind {
    /// A check box.
    Check { id: &'static str, get: fn(&Config) -> bool, set: fn(&mut Config, bool) },
    /// An edit with an up-down button: the number limited to the button's range.
    Number {
        edit: &'static str,
        updown: &'static str,
        get: fn(&Config) -> u32,
        set: fn(&mut Config, u32),
    },
    /// A list of choices: its items, the one selected (`None`: none) and the choice taken.
    Choice {
        id: &'static str,
        items: fn() -> Vec<String>,
        get: fn(&Config) -> Option<usize>,
        set: fn(&mut Config, usize),
    },
}

impl Bind {
    /// The controls of the binding.
    #[cfg(test)]
    pub fn ids(&self) -> Vec<&'static str> {
        match self {
            Bind::Check { id, .. } | Bind::Choice { id, .. } => vec![id],
            Bind::Number { edit, updown, .. } => vec![edit, updown],
        }
    }
}

/// Puts the settings into the controls of `binds`.
pub fn fill(form: &mut Control, binds: &[Bind], c: &Config) {
    for b in binds {
        match b {
            Bind::Check { id, get, .. } => set_checked(form, id, get(c)),
            Bind::Number { edit, updown, get, .. } => set_number(form, edit, updown, get(c)),
            Bind::Choice { id, items, get, .. } => {
                let items = items();
                let items: Vec<&str> = items.iter().map(String::as_str).collect();
                set_items(form, id, &items, get(c));
            }
        }
    }
}

/// Takes the settings from the controls of `binds`.
pub fn apply(form: &Control, binds: &[Bind], c: &mut Config) {
    for b in binds {
        match b {
            Bind::Check { id, set, .. } => {
                if let Some(on) = checked(form, id) {
                    set(c, on);
                }
            }
            Bind::Number { edit, updown, set, .. } => {
                if let Some(n) = number(form, edit, updown) {
                    set(c, n);
                }
            }
            Bind::Choice { id, set, .. } => {
                if let Some(i) = selected(form, id) {
                    set(c, i);
                }
            }
        }
    }
}

/// The number of an edit with an up-down button: its text if a number, limited to the range
/// of the button.
pub fn number(form: &Control, edit: &str, updown: &str) -> Option<u32> {
    let Kind::UpDown(ud) = &form.find(updown)?.kind else {
        return None;
    };
    let (min, max) = (ud.min, ud.max);
    let n = text(form, edit).and_then(|t| t.trim().parse::<i64>().ok()).unwrap_or(min);
    Some(n.clamp(min, max) as u32)
}

pub fn set_number(form: &mut Control, edit: &str, updown: &str, n: u32) {
    if let Some(Kind::UpDown(ud)) = form.find_mut(updown).map(|c| &mut c.kind) {
        ud.position = n as i64;
    }
    set_text(form, edit, &n.to_string());
}
