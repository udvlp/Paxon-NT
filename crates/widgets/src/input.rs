//! Input as the widget layer sees it, independent of the window system: keys, modifier keys,
//! mouse buttons, and the events controls report to the program.

use crate::form::{Control, ControlId};

/// A key, as far as controls react to it. Letters and other printable characters arrive as
/// text (`Interaction::text`); `Char` is used for shortcuts with Ctrl or Alt (lower case).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    Enter,
    Escape,
    Space,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    /// F1 … F24.
    F(u8),
    /// The menu key (`VK_APPS`): opens the context menu like Shift+F10.
    Apps,
    /// The key left of 1, below Escape, told by its place whatever it is labelled (^ on
    /// German, ` on US, ² on French keyboards; often a dead key); reported with Ctrl only.
    LeftOfOne,
    Char(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// What an input did, whoever got it: the menus, the open list of a combo box or a control.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The input was used: it goes to nobody else.
    pub handled: bool,
    /// Something looks otherwise than before.
    pub repaint: bool,
    /// For the program.
    pub events: Vec<Event>,
}

impl Answer {
    /// An input that was used.
    pub fn used(repaint: bool, events: Vec<Event>) -> Answer {
        Answer { handled: true, repaint, events }
    }

    /// One that was used if it did something.
    pub fn done(repaint: bool, events: Vec<Event>) -> Answer {
        Answer { handled: repaint || !events.is_empty(), repaint, events }
    }

    /// With what else is to be drawn anew.
    pub fn and_repaint(mut self, repaint: bool) -> Answer {
        self.repaint |= repaint;
        self
    }
}

/// The control an event comes from: its name and, but for menu items (which are no controls),
/// its identity. Two sources are equal when their names are (a test or the program names the
/// event it expects); `id` tells controls of the same name apart.
#[derive(Debug, Clone, Eq)]
pub struct Source {
    pub id: Option<ControlId>,
    pub name: String,
}

impl Source {
    /// The control `c`.
    pub fn of(c: &Control) -> Source {
        Source { id: Some(c.id()), name: c.name.clone() }
    }

    /// A menu item, or an event the program makes up.
    pub fn named(name: impl Into<String>) -> Source {
        Source { id: None, name: name.into() }
    }

    pub fn as_str(&self) -> &str {
        &self.name
    }
}

impl PartialEq for Source {
    fn eq(&self, other: &Source) -> bool {
        self.name == other.name
    }
}

impl PartialEq<str> for Source {
    fn eq(&self, other: &str) -> bool {
        self.name == other
    }
}

impl PartialEq<&str> for Source {
    fn eq(&self, other: &&str) -> bool {
        self.name == *other
    }
}

impl PartialEq<String> for Source {
    fn eq(&self, other: &String) -> bool {
        self.name == *other
    }
}

impl std::ops::Deref for Source {
    type Target = str;
    fn deref(&self) -> &str {
        &self.name
    }
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

impl From<&str> for Source {
    fn from(name: &str) -> Source {
        Source::named(name)
    }
}

impl From<String> for Source {
    fn from(name: String) -> Source {
        Source::named(name)
    }
}

impl From<Source> for String {
    fn from(s: Source) -> String {
        s.name
    }
}

/// What a control reports to the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The named control was clicked (buttons, check boxes, radio buttons, menu items).
    Click(Source),
    /// The text, state, selection or active page of the named control changed.
    Change(Source),
    /// The named control was double-clicked (lists: a double click on an item).
    DoubleClick(Source),
    /// The header of this column of the named list view was clicked.
    ColumnClick(Source, usize),
    /// A column of the named list view was moved to another place by dragging its header
    /// (`ListViewState::order`).
    ColumnsMoved(Source),
    /// A row of the named list view (`ListView::movable_rows`) was dragged from the first place
    /// to the second, counted as the rows stand after the move. The program moves it.
    RowMoved(Source, usize, usize),
    /// The form is to close with this result, e.g. from a button with a dialog result or Escape
    /// on a dialog with a cancel button.
    Close(crate::widget::DialogResult),
    /// The named input line has text to transmit.
    SendText(Source, String),
    /// Context menu wanted for the named input line (right button released over its text, or
    /// Shift+F10 or the menu key while it has the focus). The program may answer with
    /// `Interaction::popup` / `popup_menu` at `Interaction::context_point`.
    ContextPopup(Source),
    /// In the named console the left button was released over its gutter, in
    /// this line of the buffer.
    GutterClick(Source, i32),
    /// In the named console a web address was clicked (left button pressed and released on it,
    /// nothing selected); the program opens it in the browser.
    OpenLink(Source, String),
    /// The named console drags this text (its selection) out: the window host starts the drag
    /// (OLE on Windows) and does not pass the event on.
    DragText(Source, String),
    /// The named control got the focus by the mouse or the keyboard (reported before
    /// the events of that input).
    Enter(Source),
    /// The named control lost the focus to another control of the form (reported
    /// before the `Enter` of that one).
    Exit(Source),
    /// On the named control (a panel) the left button went down at (x, y) in
    /// form coordinates; the control has the mouse captured until the button is released.
    MouseDown(Source, i32, i32),
    /// The mouse moved while the named control has it captured (form coordinates).
    MouseMove(Source, i32, i32),
    /// The left button the named control captured was released.
    MouseUp(Source, i32, i32),
    /// The right button went down (form coordinates), after the control handled it
    /// (a list view has selected the row).
    RightMouseDown(Source, i32, i32),
}

/// Whether the keyboard is a Mac's: on macOS, and in a browser there.
#[cfg(not(target_family = "wasm"))]
pub(crate) const fn on_mac() -> bool {
    cfg!(target_os = "macos")
}

#[cfg(target_family = "wasm")]
pub(crate) fn on_mac() -> bool {
    thread_local! {
        static MAC: bool = web_sys::window()
            .and_then(|w| w.navigator().platform().ok())
            .is_some_and(|p| p.starts_with("Mac"));
    }
    MAC.with(|&m| m)
}
