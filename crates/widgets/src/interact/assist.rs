//! What a screen reader or another assistive program does to controls: neither mouse nor keys,
//! but with the same effects and events. The paths come from the tree shown to it (`access`).

use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Event, Key, Mods, MouseButton};
use crate::widget::Kind;

use super::Interaction;
use super::dispatch::{auto_select, dropped_combo, updown_step};
use super::tree::{id_at, is_shown, node, node_mut, takes_focus};

impl Interaction {
    /// The focus goes to the control at `path`; false if it takes none now.
    pub fn focus_on(&mut self, root: &mut Control, path: &[usize]) -> bool {
        if !is_shown(root, path) || !node(root, path).is_some_and(|c| takes_focus(&c.kind)) {
            return false;
        }
        let id = id_at(root, path);
        if self.focus != id {
            auto_select(root, path);
            self.focus = id;
            self.sync(root);
        }
        true
    }

    /// A button, check box, radio button or clickable label or image is clicked.
    pub fn press_control(&mut self, root: &mut Control, path: &[usize]) -> Vec<Event> {
        if !is_shown(root, path) {
            return Vec::new();
        }
        self.menus.close();
        let events = self.click(root, path);
        self.sync(root);
        events
    }

    /// The tab of the page `page` of the control at `path` is chosen.
    pub fn choose_page(&mut self, root: &mut Control, path: &[usize], page: usize) -> Vec<Event> {
        if !is_shown(root, path) {
            return Vec::new();
        }
        let events = self.select_page(root, path, page);
        self.sync(root);
        events
    }

    /// A click of the left button at (`x`, `y`) without a mouse there: never the second of a
    /// double click, and nothing stays under the mouse.
    pub fn click_at(&mut self, root: &mut Control, fonts: &Fonts, x: i32, y: i32) -> Vec<Event> {
        self.last_down = None;
        let mut events = self.mouse_move(root, fonts, x, y).events;
        events.extend(self.mouse_down(root, fonts, x, y, MouseButton::Left, Mods::default()));
        events.extend(self.mouse_up(root, fonts, x, y, MouseButton::Left, Mods::default()));
        self.last_down = None;
        if !self.menus.is_active() && dropped_combo(root).is_none() {
            self.mouse_leave(root);
        }
        events
    }

    /// The number of the up-down control at `path` goes a step up or down.
    pub fn step(&mut self, root: &mut Control, path: &[usize], up: bool) -> Vec<Event> {
        if is_shown(root, path) { updown_step(root, path, up) } else { Vec::new() }
    }

    /// The text of the field at `path` is replaced by `text`, as if it were selected and typed
    /// over; the field gets the focus.
    pub fn put_text(
        &mut self,
        root: &mut Control,
        fonts: &Fonts,
        path: &[usize],
        text: &str,
    ) -> Vec<Event> {
        if !self.focus_on(root, path) {
            return Vec::new();
        }
        let Some(c) = node_mut(root, path) else { return Vec::new() };
        match &mut c.kind {
            Kind::Edit(e) => e.state.select_all(&e.text),
            Kind::ComboBox(cb) => cb.edit.select_all(&cb.text),
            Kind::InputLine(il) => {
                let all = il.text().to_string();
                il.state.select_all(&all);
            }
            _ => return Vec::new(),
        }
        self.type_over(root, fonts, text)
    }

    /// `text` in place of what is selected in the focused field.
    pub fn type_over(&mut self, root: &mut Control, fonts: &Fonts, text: &str) -> Vec<Event> {
        match text.is_empty() {
            true => self.key_down(root, fonts, Key::Delete, Mods::default()),
            false => self.text(root, fonts, text),
        }
    }

    /// The selection of the field at `path` goes from `anchor` to the caret at `caret` (chars).
    pub fn select_text(
        &mut self,
        root: &mut Control,
        path: &[usize],
        anchor: usize,
        caret: usize,
    ) -> bool {
        let Some(st) = node_mut(root, path).and_then(|c| super::edit_state(&mut c.kind)) else {
            return false;
        };
        (st.anchor, st.caret) = (anchor, caret);
        true
    }
}
