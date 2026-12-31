//! What several kinds of controls have in common: small properties, the identity of a control
//! and how the interaction shows on it. The modules of the controls (edit, lists, bars) build on
//! these and know neither [`Control`](crate::form::Control) nor [`Kind`](crate::widget::Kind).

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU32, Ordering};

/// The mouse pointer over a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    SizeNS,
    SizeWE,
    SizeNESW,
    SizeNWSE,
    SizeAll,
    VSplit,
    HSplit,
    Hand,
    IBeam,
    Wait,
    No,
    Help,
    Cross,
}

/// Horizontal alignment of a caption or text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Vertical alignment of a label's text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VAlign {
    #[default]
    Top,
    Center,
    Bottom,
}

/// A check box's state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CheckState {
    #[default]
    Unchecked,
    Checked,
    Grayed,
}

/// Which scroll bars a multi-line text shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScrollBars {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
}

/// The result a button gives the dialog it closes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DialogResult {
    #[default]
    None,
    Ok,
    Cancel,
    Abort,
    Retry,
    Ignore,
    Yes,
    No,
    All,
    NoToAll,
    YesToAll,
}

/// The identity of a control: it stays with the control while the tree around it changes
/// (controls added, removed or moved before it). Every control the program makes gets a new
/// one; a clone keeps it (a copy of a tree is the same controls).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControlId(NonZeroU32);

impl ControlId {
    pub(crate) fn next() -> ControlId {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        ControlId(NonZeroU32::new(n).expect("fewer than 2^32 controls"))
    }

    /// The number behind it, unique in the program.
    pub fn number(self) -> u32 {
        self.0.get()
    }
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
    /// Keyboard cues are on: a focused control shows its focus rectangle (hidden while the
    /// mouse is used).
    pub cues: bool,
    /// Buttons: whether the button looks like the default one, set by focus changes (the
    /// focused button takes the default look); `None` = as its `default` property says.
    pub default: Option<bool>,
    /// The caret is shown (focused text control, window active, in the blink phase).
    pub caret_on: bool,
}
