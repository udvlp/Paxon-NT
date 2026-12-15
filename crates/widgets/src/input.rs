//! Input as the widget layer sees it, independent of the window system: keys, modifier keys,
//! mouse buttons, and the events controls report to the program.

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

/// What a control reports to the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The named control was clicked (buttons, check boxes, radio buttons, menu items).
    Click(String),
    /// The text, state, selection or active page of the named control changed.
    Change(String),
    /// The named control was double-clicked (lists: a double click on an item).
    DoubleClick(String),
    /// The header of this column of the named list view was clicked.
    ColumnClick(String, usize),
    /// The form is to close with this result, e.g. from a button with a dialog result or Escape
    /// on a dialog with a cancel button.
    Close(crate::widget::DialogResult),
    /// The named input line has text to transmit.
    SendText(String, String),
    /// Context menu wanted for the named input line (right button released over its text, or
    /// Shift+F10 or the menu key while it has the focus). The program may answer with
    /// `Interaction::popup` / `popup_menu` at `Interaction::context_point`.
    ContextPopup(String),
    /// In the named console the left button was released over its gutter, in
    /// this line of the buffer.
    GutterClick(String, i32),
    /// In the named console a web address was clicked (left button pressed and released on it,
    /// nothing selected); the program opens it in the browser.
    OpenLink(String, String),
    /// The named console drags this text (its selection) out: the window host starts the drag
    /// (OLE on Windows) and does not pass the event on.
    DragText(String, String),
    /// The named control got the focus by the mouse or the keyboard (reported before
    /// the events of that input).
    Enter(String),
    /// The named control lost the focus to another control of the form (reported
    /// before the `Enter` of that one).
    Exit(String),
    /// On the named control (a panel) the left button went down at (x, y) in
    /// form coordinates; the control has the mouse captured until the button is released.
    MouseDown(String, i32, i32),
    /// The mouse moved while the named control has it captured (form coordinates).
    MouseMove(String, i32, i32),
    /// The left button the named control captured was released.
    MouseUp(String, i32, i32),
    /// The right button went down (form coordinates), after the control handled it
    /// (a list view has selected the row).
    RightMouseDown(String, i32, i32),
}
