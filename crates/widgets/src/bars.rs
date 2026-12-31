//! What toolbars, menus and status bars consist of: their items, actions and panes. toolbar.rs
//! lays them out and draws them, menu.rs drives them.

use crate::input::Mods;

/// A keyboard shortcut of a menu item or action: a virtual key code with modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    /// Virtual key code (`b'A'`…`b'Z'`, `b'0'`…`b'9'`, `vk` constants).
    pub key: u16,
    pub mods: Mods,
}

impl Shortcut {
    pub const fn new(key: u16, mods: Mods) -> Self {
        Shortcut { key, mods }
    }

    pub const fn key(key: u16) -> Self {
        Shortcut { key, mods: Mods { shift: false, ctrl: false, alt: false } }
    }

    pub const fn ctrl(key: u16) -> Self {
        Shortcut { key, mods: Mods { shift: false, ctrl: true, alt: false } }
    }

    pub const fn ctrl_shift(key: u16) -> Self {
        Shortcut { key, mods: Mods { shift: true, ctrl: true, alt: false } }
    }

    pub const fn shift(key: u16) -> Self {
        Shortcut { key, mods: Mods { shift: true, ctrl: false, alt: false } }
    }

    pub const fn alt(key: u16) -> Self {
        Shortcut { key, mods: Mods { shift: false, ctrl: false, alt: true } }
    }
}

/// An item of a toolbar, menu bar or menu.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuItem {
    pub name: String,
    pub caption: String,
    pub hint: String,
    pub enabled: bool,
    pub visible: bool,
    pub checked: bool,
    pub shortcut: Option<Shortcut>,
    pub image_index: Option<usize>,
    /// On a bar: the caption besides the image.
    pub image_and_text: bool,
    /// Items with the same group number act like radio buttons.
    pub group: i32,
    /// The action it runs; it shows the action's caption, state and shortcut.
    pub action: Option<String>,
    pub separator: bool,
    /// A submenu: its items (also for a submenu that is empty now).
    pub submenu: Option<Vec<MenuItem>>,
    /// On a bar: a status mark in place of an image, the caption right of it.
    pub mark: Option<crate::status_mark::StatusMark>,
    /// On a bar: it and the items after it at the right end of the line, where they fit.
    pub right: bool,
}

impl Default for MenuItem {
    fn default() -> Self {
        MenuItem {
            name: String::new(),
            caption: String::new(),
            hint: String::new(),
            enabled: true,
            visible: true,
            checked: false,
            shortcut: None,
            image_index: None,
            image_and_text: false,
            group: 0,
            action: None,
            separator: false,
            submenu: None,
            mark: None,
            right: false,
        }
    }
}

/// What a bar does with items that do not fit its length.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shrink {
    /// They are left out; a chevron button at the end opens a menu with them (`lkChevron`).
    #[default]
    Chevron,
    /// The bar wraps them onto further lines and grows (`lkWrap`).
    Wrap,
}

/// A toolbar or menu bar in a [`Kind::Dock`](crate::widget::Kind::Dock).
#[derive(Debug, Clone, PartialEq)]
pub struct Toolbar {
    pub name: String,
    pub caption: String,
    pub visible: bool,
    /// Row in the dock.
    pub row: i32,
    /// Horizontal position in its row: the least; the bars of a row are packed from the left
    /// in their order.
    pub left: i32,
    /// Reaches the right edge of the dock.
    pub stretch: bool,
    pub menu_bar: bool,
    /// What happens to items that do not fit (`TToolbarShrink`).
    pub shrink: Shrink,
    /// Name of the image list of its items.
    pub images: Option<String>,
    /// Captions below the images.
    pub image_over_text: bool,
    /// The shortcuts of its items work in the whole window.
    pub process_shortcuts: bool,
    /// Hints: `Some(on)`, or `None` to follow the window.
    pub show_hint: Option<bool>,
    pub items: Vec<MenuItem>,
    /// The submenu whose list is open (by item name).
    pub open_menu: Option<String>,
    /// How its items look while the user handles them (hot, pressed, open item), written by
    /// [`Interaction`](crate::interact::Interaction); `None`: as the properties say.
    pub look: Option<BarLook>,
}

impl Default for Toolbar {
    fn default() -> Self {
        Toolbar {
            name: String::new(),
            caption: String::new(),
            visible: true,
            row: 0,
            left: 0,
            stretch: false,
            menu_bar: false,
            shrink: Shrink::Chevron,
            images: None,
            image_over_text: false,
            process_shortcuts: false,
            show_hint: None,
            items: Vec::new(),
            open_menu: None,
            look: None,
        }
    }
}

/// A context menu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PopupMenu {
    pub name: String,
    pub images: Option<String>,
    pub items: Vec<MenuItem>,
}

/// A command: caption, state and shortcut shared by the menu items that run it.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub name: String,
    pub caption: String,
    pub hint: String,
    pub enabled: bool,
    pub checked: bool,
    pub auto_check: bool,
    pub group: i32,
    pub shortcut: Option<Shortcut>,
    pub image_index: Option<usize>,
}

impl Default for Action {
    fn default() -> Self {
        Action {
            name: String::new(),
            caption: String::new(),
            hint: String::new(),
            enabled: true,
            checked: false,
            auto_check: false,
            group: 0,
            shortcut: None,
            image_index: None,
        }
    }
}

/// How a status bar pane shows a caption wider than its room (`DrawText` flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Truncation {
    /// Cut off at the pane's edge.
    #[default]
    Clip,
    /// "..." at the end (`DT_END_ELLIPSIS`).
    End,
    /// "..." before the part after the last backslash, else cut off (`DT_PATH_ELLIPSIS`).
    Path,
}

/// A pane of a status bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Pane {
    pub size: i32,
    pub caption: String,
    pub hint: String,
    pub centered: bool,
    /// Drawn with a frame.
    pub framed: bool,
    /// Space the panes leave over goes to the pane of the highest priority first (0: none).
    pub stretch: u8,
    /// The most a stretching pane grows to (0: no limit).
    pub max_size: i32,
    pub truncation: Truncation,
    /// A child control of the bar placed over the pane's content.
    pub control: Option<String>,
}

impl Default for Pane {
    fn default() -> Self {
        Pane {
            size: 50,
            caption: String::new(),
            hint: String::new(),
            centered: false,
            framed: true,
            stretch: 0,
            max_size: 0,
            truncation: Truncation::Clip,
            control: None,
        }
    }
}

/// Where the panes of a status bar `width` pixels wide lie (TPaxonStatusbar `UpdatePanels`):
/// left edge and width of each, side by side from the left; space left over goes to the
/// stretching panes, the highest priority first (of equal ones the last), and only a pane held
/// back by its `max_size` leaves some for the others. A pane that starts beyond the right edge
/// has none.
pub fn pane_bounds(panes: &[Pane], width: i32) -> Vec<Option<(i32, i32)>> {
    let mut sizes: Vec<i32> = panes.iter().map(|p| p.size).collect();
    let mut delta = width - sizes.iter().sum::<i32>();
    let mut stretching: Vec<usize> = (0..panes.len()).filter(|&i| panes[i].stretch > 0).collect();
    while delta > 0 && !stretching.is_empty() {
        let mut best = 0;
        for k in 1..stretching.len() {
            if panes[stretching[k]].stretch >= panes[stretching[best]].stretch {
                best = k;
            }
        }
        let i = stretching.remove(best);
        let mut size = sizes[i] + delta;
        let max = panes[i].max_size;
        if max > sizes[i] && size > max {
            size = max;
            delta -= size - sizes[i];
        }
        sizes[i] = size;
    }
    let mut left = 0;
    sizes
        .into_iter()
        .map(|size| {
            (left < width).then(|| {
                let at = left;
                left += size;
                (at, size)
            })
        })
        .collect()
}

/// The state of a bar's items as painted (indices into its items).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarLook {
    /// Under the mouse.
    pub hot: Option<usize>,
    /// Pressed with the mouse: looks pressed while it is also hot.
    pub pressed: Option<usize>,
    /// Its popup is open.
    pub open: Option<usize>,
    /// Selected with the keyboard in menu mode.
    pub keyboard: Option<usize>,
    /// Access keys underlined although keyboard cues are off (menu mode by keyboard, Alt held).
    pub cues: bool,
    /// How the bar lays out its items when they do not fit.
    pub shrink: Shrink,
    /// The chevron is under the mouse.
    pub chevron_hot: bool,
    /// The chevron's menu is open.
    pub chevron_open: bool,
}
