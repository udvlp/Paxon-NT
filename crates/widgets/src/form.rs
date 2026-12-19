//! Controls: the tree of a form, their properties and access to them. Their layout
//! (positions, `Align`, `Anchors`, tabs, docks) is in `layout`, painting in the Windows 11 look
//! in `paint`, the bars, menu items and actions in `actions`.

use crate::bitmap::Rect;
use crate::color::{self, Rgb};
use crate::font::{Face, Fonts};
use crate::widget::{self, Kind};
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    None,
    Top,
    Bottom,
    Left,
    Right,
    Fill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchors {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

impl Anchors {
    pub const TOP_LEFT: Anchors = Anchors { left: true, top: true, right: false, bottom: false };
    pub const ALL: Anchors = Anchors { left: true, top: true, right: true, bottom: true };
}

impl Default for Anchors {
    fn default() -> Self {
        Anchors::TOP_LEFT
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontSpec {
    pub name: String,
    pub height: i32,
    pub bold: bool,
    pub color: Rgb,
}

impl Default for FontSpec {
    fn default() -> Self {
        FontSpec {
            name: crate::font::DIALOG_FONT.0.into(),
            height: crate::font::DIALOG_FONT.1,
            bold: false,
            color: color::WINDOW_TEXT,
        }
    }
}

/// What an action passes to the items that run it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionState {
    pub enabled: bool,
    pub checked: bool,
    pub visible: bool,
    pub image_index: Option<usize>,
}

/// How the interaction shows on a control: mouse, focus, keyboard cues, caret. `Interaction`
/// sets it on every change of these; what a control keeps of its own (the text and caret of
/// an edit, the rows and scroll position of a list, the state of a check box) is in its
/// `kind`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ui {
    /// Under the mouse.
    pub hot: bool,
    /// Pressed (mouse button down on it, or Space held).
    pub pressed: bool,
    /// Has the keyboard focus.
    pub focused: bool,
    /// Keyboard cues are on: a focused control shows its focus rectangle (Windows hides it
    /// until the keyboard is used, `UISF_HIDEFOCUS`).
    pub cues: bool,
    /// Buttons: whether the button looks like the default one, set by focus changes (the
    /// focused button takes the default look); `None` = as its `default` property says.
    pub default: Option<bool>,
    /// The caret is shown (focused text control, window active, in the blink phase).
    pub caret_on: bool,
}

/// The identity of a control: it stays with the control while the tree around it changes
/// (controls added, removed or moved before it). Every control the program makes gets a new
/// one; a clone keeps it (a copy of a tree is the same controls).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlId(NonZeroU32);

impl ControlId {
    fn next() -> ControlId {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        ControlId(NonZeroU32::new(n).expect("fewer than 2^32 controls"))
    }
}

/// A control of a form.
#[derive(Debug, Clone)]
pub struct Control {
    id: ControlId,
    pub name: String,
    /// What it is, with its properties and state.
    pub kind: Kind,
    /// Position relative to the parent's top left corner.
    pub rect: Rect,
    pub align: Align,
    pub anchors: Anchors,
    pub visible: bool,
    pub enabled: bool,
    pub font: FontSpec,
    pub color: Rgb,
    /// Tooltip: a short text, optionally `short|long`.
    pub hint: String,
    /// Hints shown: `Some(on)`, or `None` to follow the parent.
    pub show_hint: Option<bool>,
    /// Position in the Tab order among its siblings (lower first; `None` after the others).
    pub tab_order: Option<i32>,
    /// Takes the focus with Tab: `Some(on)`, or `None` for the kind's default.
    pub tab_stop: Option<bool>,
    /// The context menu of the control (a menu of `menus` here or in a parent).
    pub popup_menu: Option<String>,
    /// Context menus owned by this control.
    pub menus: Vec<widget::PopupMenu>,
    /// Mouse buttons and moves over it are reported (`Event::MouseDown` and the like).
    pub mouse_events: bool,
    /// The mouse pointer over it; `None`: the default.
    pub cursor: Option<widget::Cursor>,
    pub children: Vec<Control>,
    pub ui: Ui,
    /// A control anchored to neither side of a pair moves by half of what its parent grows:
    /// the half pixel (0 or 1, horizontal and vertical) that was not moved yet, so that many
    /// small changes of the size move it as far as one large change.
    centre_rest: (i32, i32),
}

impl Control {
    /// A control of this kind at `rect` with the default font and colour.
    pub fn new(name: &str, kind: Kind, rect: Rect) -> Control {
        let window_colored = matches!(
            kind,
            Kind::Edit(_)
                | Kind::Console(_)
                | Kind::ListView(_)
                | Kind::ListBox(_)
                | Kind::ComboBox(_)
                | Kind::InputLine(_)
        );
        let align = match kind {
            Kind::Dock(_) => Align::Top,
            Kind::StatusBar(_) => Align::Bottom,
            _ => Align::None,
        };
        Control {
            id: ControlId::next(),
            name: name.to_string(),
            kind,
            rect,
            align,
            anchors: Anchors::TOP_LEFT,
            visible: true,
            enabled: true,
            font: FontSpec::default(),
            color: if window_colored { color::WINDOW } else { color::BTN_FACE },
            hint: String::new(),
            show_hint: None,
            tab_order: None,
            tab_stop: None,
            popup_menu: None,
            menus: Vec::new(),
            mouse_events: false,
            cursor: None,
            children: Vec::new(),
            ui: Ui::default(),
            centre_rest: (0, 0),
        }
    }

    /// A control to be added to this one at run time: it takes this control's font, and its
    /// colour unless it has the window colour of its kind (edits, lists, consoles).
    pub fn new_child(&self, name: &str, kind: Kind, rect: Rect) -> Control {
        let mut c = Control::new(name, kind, rect);
        c.font = self.font.clone();
        if c.color == color::BTN_FACE {
            c.color = self.color;
        }
        c
    }

    /// Adds a child (as [`Control::new_child`]) after `f` has set it up; for building forms.
    pub fn child(&mut self, name: &str, kind: Kind, rect: Rect, f: impl FnOnce(&mut Control)) {
        let mut c = self.new_child(name, kind, rect);
        f(&mut c);
        self.children.push(c);
    }

    pub fn id(&self) -> ControlId {
        self.id
    }

    /// The input line's model, if it is one.
    pub fn input_line(&self) -> Option<&crate::inputline::InputLine> {
        match &self.kind {
            Kind::InputLine(il) => Some(il),
            _ => None,
        }
    }

    pub fn input_line_mut(&mut self) -> Option<&mut crate::inputline::InputLine> {
        match &mut self.kind {
            Kind::InputLine(il) => Some(il),
            _ => None,
        }
    }

    /// The state of a list view: its rows, selection, scroll position.
    pub fn list(&self) -> Option<&crate::lists::ListViewState> {
        match &self.kind {
            Kind::ListView(lv) => Some(&lv.list),
            _ => None,
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut crate::lists::ListViewState> {
        match &mut self.kind {
            Kind::ListView(lv) => Some(&mut lv.list),
            _ => None,
        }
    }

    /// The state of the list view `name` (see [`Control::list`]).
    pub fn find_list(&self, name: &str) -> Option<&crate::lists::ListViewState> {
        self.find(name).and_then(Control::list)
    }

    pub fn find_list_mut(&mut self, name: &str) -> Option<&mut crate::lists::ListViewState> {
        self.find_mut(name).and_then(Control::list_mut)
    }

    /// A list box, list view or combo box as new: no rows, no selection of its own, at the
    /// top.
    pub fn reset_list(&mut self) {
        match &mut self.kind {
            Kind::ListBox(lb) => lb.list = Default::default(),
            Kind::ListView(lv) => lv.list = Default::default(),
            Kind::ComboBox(cb) => cb.list = Default::default(),
            _ => {}
        }
    }

    /// The editing state of an edit or memo, or of a combo box's edit.
    pub fn edit_state(&self) -> Option<&crate::edit::EditState> {
        match &self.kind {
            Kind::Edit(e) => Some(&e.state),
            Kind::ComboBox(cb) => Some(&cb.edit),
            _ => None,
        }
    }

    pub fn edit_state_mut(&mut self) -> Option<&mut crate::edit::EditState> {
        match &mut self.kind {
            Kind::Edit(e) => Some(&mut e.state),
            Kind::ComboBox(cb) => Some(&mut cb.edit),
            _ => None,
        }
    }

    /// The text of a console, if it is one and has text.
    pub fn console(&self) -> Option<&crate::console::Buffer> {
        match &self.kind {
            Kind::Console(con) => con.buffer.as_deref(),
            _ => None,
        }
    }

    pub fn console_mut(&mut self) -> Option<&mut crate::console::Buffer> {
        match &mut self.kind {
            Kind::Console(con) => con.buffer.as_deref_mut(),
            _ => None,
        }
    }

    /// Gives a console its text (`None`: empty); nothing on another control.
    pub fn set_console(&mut self, buffer: Option<crate::console::Buffer>) {
        if let Kind::Console(con) = &mut self.kind {
            con.buffer = buffer.map(Box::new);
        }
    }

    /// The picture an image shows.
    pub fn picture(&self) -> Option<&std::sync::Arc<crate::images::Picture>> {
        match &self.kind {
            Kind::Image(img) => img.picture.as_ref(),
            _ => None,
        }
    }

    /// Gives an image its picture; nothing on another control.
    pub fn set_picture(&mut self, picture: Option<std::sync::Arc<crate::images::Picture>>) {
        if let Kind::Image(img) = &mut self.kind {
            img.picture = picture;
        }
    }

    /// The text of a console, taken out of it.
    pub fn take_console(&mut self) -> Option<crate::console::Buffer> {
        match &mut self.kind {
            Kind::Console(con) => con.buffer.take().map(|b| *b),
            _ => None,
        }
    }

    /// The control `id` in this tree.
    pub fn by_id(&self, id: ControlId) -> Option<&Control> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.by_id(id))
    }

    pub fn by_id_mut(&mut self, id: ControlId) -> Option<&mut Control> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.by_id_mut(id))
    }

    pub fn find(&self, name: &str) -> Option<&Control> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(name))
    }

    pub fn find_mut(&mut self, name: &str) -> Option<&mut Control> {
        if self.name == name {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_mut(name))
    }

    pub fn face(&self, fonts: &Fonts) -> Face {
        fonts.face(&self.font.name, self.font.height, self.font.bold)
    }

    /// The view of the control as a console: its own area at the origin, with the cells of its
    /// font.
    pub fn console_view(&self, fonts: &Fonts) -> crate::console::View {
        crate::console::View::new(Rect::new(0, 0, self.rect.w, self.rect.h), &self.face(fonts))
    }

    pub fn caption(&self) -> &str {
        self.kind.caption()
    }

    pub fn set_caption(&mut self, text: &str) {
        self.kind.set_caption(text);
    }

    /// Whether a check box or radio button is checked.
    pub fn checked(&self) -> bool {
        match &self.kind {
            Kind::CheckBox(c) => c.state == widget::CheckState::Checked,
            Kind::RadioButton(r) => r.checked,
            _ => false,
        }
    }

    /// Checks or unchecks a check box or radio button.
    pub fn set_checked(&mut self, on: bool) {
        match &mut self.kind {
            Kind::CheckBox(c) => {
                c.state =
                    if on { widget::CheckState::Checked } else { widget::CheckState::Unchecked }
            }
            Kind::RadioButton(r) => r.checked = on,
            _ => {}
        }
    }

    /// The text of an edit, memo or combo box (lines of a memo joined with `\n`).
    pub fn text(&self) -> &str {
        match &self.kind {
            Kind::Edit(e) => &e.text,
            Kind::ComboBox(cb) => &cb.text,
            _ => "",
        }
    }

    /// Sets the text of an edit, memo or combo box; in a memo CR LF, CR and LF break lines.
    /// A text other than the one it has starts the editing anew (`WM_SETTEXT`): caret and
    /// scroll position at the start, nothing to undo. The same text changes nothing (as
    /// Delphi's `TControl.SetText`).
    pub fn set_text(&mut self, text: &str) {
        match &mut self.kind {
            Kind::Edit(e) => {
                let old = std::mem::take(&mut e.text);
                crate::edit::set_text(e, text);
                if e.text != old {
                    e.state.reset();
                }
            }
            Kind::ComboBox(cb) if cb.text != text => {
                cb.text = text.to_string();
                cb.edit.reset();
            }
            _ => {}
        }
    }

    /// The items of a list box or combo box.
    pub fn items(&self) -> &[String] {
        match &self.kind {
            Kind::ListBox(lb) => &lb.items,
            Kind::ComboBox(cb) => &cb.items,
            _ => &[],
        }
    }

    /// Replaces the items of a list box or combo box (sorted if it sorts) and selects
    /// `index`.
    pub fn set_items<S: AsRef<str>>(&mut self, items: &[S], index: Option<usize>) {
        match &mut self.kind {
            // the items are new ones: `index` is compared with the selection there was
            Kind::ListBox(lb) => {
                crate::lists::set_items(lb, items);
                crate::lists::set_selected(lb, index);
            }
            Kind::ComboBox(cb) => {
                crate::lists::set_items(cb.as_mut(), items);
                crate::lists::set_combo_index(cb, index);
            }
            _ => {}
        }
    }

    /// The selected item of a list box or combo box.
    pub fn selected(&self) -> Option<usize> {
        match &self.kind {
            Kind::ListBox(lb) => lb.selected,
            Kind::ComboBox(cb) => cb.selected,
            _ => None,
        }
    }

    /// Selects an item of a list box or combo box (a combo box with an edit takes its text).
    pub fn set_selected(&mut self, index: Option<usize>) {
        match &mut self.kind {
            Kind::ListBox(lb) => {
                crate::lists::set_selected(lb, index);
            }
            Kind::ComboBox(cb) => {
                crate::lists::set_combo_index(cb, index);
            }
            _ => {}
        }
    }

    /// Whether this is a top-level window (the root of a form).
    pub fn is_window(&self) -> bool {
        matches!(self.kind, Kind::Window(_))
    }

    /// The window properties of a form's root.
    pub fn window(&self) -> Option<&widget::Window> {
        match &self.kind {
            Kind::Window(w) => Some(w),
            _ => None,
        }
    }

    pub fn window_mut(&mut self) -> Option<&mut widget::Window> {
        match &mut self.kind {
            Kind::Window(w) => Some(w),
            _ => None,
        }
    }

    /// A form's own title bar, if it shows one (its first child, visible): the window then
    /// has no title bar of the system's.
    pub fn title_bar(&self) -> Option<&crate::titlebar::TitleBar> {
        match self.children.first() {
            Some(Control { kind: Kind::TitleBar(t), visible: true, .. }) if self.is_window() => {
                Some(t)
            }
            _ => None,
        }
    }

    pub fn title_bar_mut(&mut self) -> Option<&mut crate::titlebar::TitleBar> {
        if !self.is_window() {
            return None;
        }
        match self.children.first_mut() {
            Some(Control { kind: Kind::TitleBar(t), visible: true, .. }) => Some(t),
            _ => None,
        }
    }

    /// Shows or hides a form's own title bar (its first child, a `Kind::TitleBar`) before its
    /// window opens; the window shows it where the system allows it (not Windows before 10).
    /// The form grows or shrinks by the bar and its border (`Window::border_width`), which lies
    /// inside the form while it shows the bar (left, right and below; the bar is the top) and
    /// around it otherwise. False if the form has no bar.
    pub fn show_title_bar(&mut self, on: bool, fonts: &Fonts) -> bool {
        let b = self.window().map_or(0, |w| w.border_width.max(0));
        let Some(bar) = self.children.first_mut().filter(|c| matches!(c.kind, Kind::TitleBar(_)))
        else {
            return false;
        };
        if bar.visible != on {
            bar.visible = on;
            let d = if on { 1 } else { -1 };
            self.rect.w += d * 2 * b;
            self.rect.h += d * (b + crate::titlebar::HEIGHT);
            self.layout(fonts);
        }
        true
    }

    /// Copies the form's caption into its own title bar.
    pub fn caption_to_title_bar(&mut self) {
        let caption = self.window().map(|w| w.caption.clone()).unwrap_or_default();
        if let Some(t) = self.title_bar_mut()
            && t.caption != caption
        {
            t.caption = caption;
        }
    }
}
mod actions;
mod layout;
mod paint;

#[cfg(test)]
mod tests;
