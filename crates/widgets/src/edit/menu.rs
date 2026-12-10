//! The edit context menu: its commands and captions.

use super::{EditState, Options};

/// Names of the edit context menu and its items.
pub mod id {
    pub const MENU: &str = "widgets:edit_menu";
    pub const UNDO: &str = "widgets:edit_undo";
    pub const CUT: &str = "widgets:edit_cut";
    pub const COPY: &str = "widgets:edit_copy";
    pub const PASTE: &str = "widgets:edit_paste";
    pub const DELETE: &str = "widgets:edit_delete";
    pub const SELECT_ALL: &str = "widgets:edit_select_all";
    pub const SEPARATOR_1: &str = "widgets:edit_separator_1";
    pub const SEPARATOR_2: &str = "widgets:edit_separator_2";
}

/// The entries of the Windows edit control's context menu (`EDIT_WM_ContextMenu`), shown by
/// edits and memos without a context menu of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCommand {
    Undo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
}

impl MenuCommand {
    pub const ALL: [MenuCommand; 6] = [
        MenuCommand::Undo,
        MenuCommand::Cut,
        MenuCommand::Copy,
        MenuCommand::Paste,
        MenuCommand::Delete,
        MenuCommand::SelectAll,
    ];

    /// The item name in the menu (reported as its `Event::Click`).
    pub fn name(self) -> &'static str {
        match self {
            MenuCommand::Undo => id::UNDO,
            MenuCommand::Cut => id::CUT,
            MenuCommand::Copy => id::COPY,
            MenuCommand::Paste => id::PASTE,
            MenuCommand::Delete => id::DELETE,
            MenuCommand::SelectAll => id::SELECT_ALL,
        }
    }

    pub fn from_name(name: &str) -> Option<MenuCommand> {
        MenuCommand::ALL.into_iter().find(|c| c.name() == name)
    }

    /// The caption the program has set ([`set_menu_captions`]); without one, that of a German
    /// Windows (user32's menu resource).
    pub fn caption(self) -> String {
        let set = MENU_CAPTIONS.with(|c| {
            let c = c.borrow();
            c.iter().find(|(cmd, _)| *cmd == self).map(|(_, caption)| caption.clone())
        });
        set.unwrap_or_else(|| {
            match self {
                MenuCommand::Undo => "&Rückgängig",
                MenuCommand::Cut => "&Ausschneiden",
                MenuCommand::Copy => "&Kopieren",
                MenuCommand::Paste => "E&infügen",
                MenuCommand::Delete => "&Löschen",
                MenuCommand::SelectAll => "Alles &markieren",
            }
            .to_string()
        })
    }

    /// Whether the entry is enabled for this text and state; `can_paste`: the clipboard holds
    /// text.
    pub fn enabled(self, text: &str, st: &EditState, opts: &Options, can_paste: bool) -> bool {
        let (a, b) = st.selection();
        let sel = a != b;
        match self {
            MenuCommand::Undo => st.can_undo() && !opts.read_only,
            MenuCommand::Cut => sel && opts.password.is_none() && !opts.read_only,
            MenuCommand::Copy => sel && opts.password.is_none(),
            MenuCommand::Paste => can_paste && !opts.read_only,
            MenuCommand::Delete => sel && !opts.read_only,
            MenuCommand::SelectAll => a != 0 || b != text.chars().count(),
        }
    }
}

thread_local! {
    static MENU_CAPTIONS: std::cell::RefCell<Vec<(MenuCommand, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Sets the captions of the edit context menu (with `&` before the access key), as the
/// program has them in its language; a command without one keeps its caption. They belong to
/// the thread of the windows.
pub fn set_menu_captions(captions: &[(MenuCommand, &str)]) {
    MENU_CAPTIONS.with(|c| {
        let mut c = c.borrow_mut();
        for &(cmd, caption) in captions {
            c.retain(|(have, _)| *have != cmd);
            c.push((cmd, caption.to_string()));
        }
    });
}

/// The edit context menu for `menu::MenuState::popup_object`: Undo, separator, Cut, Copy,
/// Paste, Delete, separator, Select All.
pub fn context_menu(
    text: &str,
    st: &EditState,
    opts: &Options,
    can_paste: bool,
) -> crate::widget::PopupMenu {
    use crate::widget::{MenuItem, PopupMenu};
    let item = |c: MenuCommand| MenuItem {
        name: c.name().to_string(),
        caption: c.caption(),
        enabled: c.enabled(text, st, opts, can_paste),
        ..MenuItem::default()
    };
    let sep = |n: &str| MenuItem { name: n.to_string(), separator: true, ..MenuItem::default() };
    use MenuCommand::*;
    PopupMenu {
        name: id::MENU.to_string(),
        images: None,
        items: vec![
            item(Undo),
            sep(id::SEPARATOR_1),
            item(Cut),
            item(Copy),
            item(Paste),
            item(Delete),
            sep(id::SEPARATOR_2),
            item(SelectAll),
        ],
    }
}
