//! Notifications of a page: the browser asks the user once whether it may.

use std::cell::RefCell;
use std::collections::BTreeMap;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Notification, NotificationOptions, NotificationPermission};

use super::{Clicked, Note};

/// A notification, with what a click on it calls.
type Open = (Notification, Closure<dyn Fn()>);

thread_local! {
    /// Those shown, by what they are about.
    static SHOWN: RefCell<BTreeMap<usize, Open>> = const { RefCell::new(BTreeMap::new()) };
}

pub(super) struct Shown {
    clicked: Clicked,
}

/// Whether the browser has notifications (not on a page that did not come over HTTPS).
fn has_any() -> bool {
    web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"Notification".into()).ok())
        .is_some_and(|n| !n.is_undefined())
}

/// Asks the user for leave: at once, and as some browsers do so only when the user has just done
/// something, with the next key or click again.
pub(super) fn ask() {
    let undecided = || Notification::permission() == NotificationPermission::Default;
    if !has_any() || !undecided() {
        return;
    }
    let _ = Notification::request_permission();
    portable::on_gesture(move || {
        if undecided() {
            let _ = Notification::request_permission();
        }
    });
}

impl Shown {
    pub fn new(clicked: Clicked) -> Shown {
        Shown { clicked }
    }

    pub fn show(&mut self, note: Note) {
        if !has_any() {
            return;
        }
        match Notification::permission() {
            NotificationPermission::Granted => {}
            NotificationPermission::Default => {
                // (this note is lost, the next ones come)
                ask();
                return;
            }
            _ => return,
        }
        let options = NotificationOptions::new();
        options.set_body(&note.text);
        // (takes the place of the one before about the same)
        options.set_tag(&format!("paxon-{}", note.channel));
        let Ok(n) = Notification::new_with_options(&note.title, &options) else { return };
        let (clicked, channel, own) = (self.clicked.clone(), note.channel, n.clone());
        let c = Closure::<dyn Fn()>::new(move || {
            if let Some(w) = web_sys::window() {
                let _ = w.focus();
            }
            own.close();
            clicked(channel);
        });
        n.set_onclick(Some(c.as_ref().unchecked_ref()));
        let before = SHOWN.with_borrow_mut(|s| s.insert(channel, (n, c)));
        later(before);
    }

    pub fn clear(&mut self) {
        let shown = SHOWN.with_borrow_mut(std::mem::take);
        for (n, _) in shown.values() {
            n.close();
        }
        later(shown);
    }
}

/// `what` goes once the event at hand is over, which may be a call of its own closure.
fn later(what: impl Sized + 'static) {
    portable::after(std::time::Duration::ZERO, move || drop(what));
}
