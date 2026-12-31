//! What a control is and what it shows: one variant of [`Kind`] per kind of control, each with
//! its own typed properties and state. Forms are built from these in code (see the builder
//! functions at the end); the widget layer paints and drives them.

use crate::color::Rgb;
use crate::input::Mods;
use crate::scale::Scale;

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

pub use crate::edit::CharCase;

/// The frame of a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Border {
    /// Resizable frame with caption.
    #[default]
    Resizable,
    /// Fixed dialog frame.
    Dialog,
    /// Fixed single frame.
    Single,
    /// Fixed tool window frame (small caption).
    ToolWindow,
    /// Resizable tool window frame.
    ResizableToolWindow,
    /// No frame.
    None,
}

/// Where a window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Placement {
    /// Where the window was the last time: the top left corner of its outer rectangle in
    /// logical pixels at `scale`, the scale of the window when it was stored (the physical
    /// position is `scale.px(x)`, `scale.px(y)`). Without a scale (stored by an older version)
    /// the scale is taken from the monitor that holds the position. A position off all monitors
    /// is moved onto the nearest one.
    Saved { x: i32, y: i32, scale: Option<Scale> },
    /// The system chooses the position, the size is kept.
    DefaultPosition,
    /// The system chooses position and size.
    Default,
    /// Centred on the screen.
    CenterOnScreen,
    /// Centred on the desktop.
    CenterOnDesktop,
    /// Centred on the main window.
    CenterOnMain,
    /// Centred on the window that opens it; without one on the main window, without that on
    /// the screen.
    #[default]
    CenterOnOwner,
    /// `num`/`den` of the width and height of the work area (the primary monitor's without
    /// the taskbar; the monitor's outside Windows) as its outer size, centred on it. The form
    /// keeps its designed size until the window has it.
    WorkArea { num: i32, den: i32 },
}

impl Placement {
    /// The stored position, if the window has one.
    pub fn saved(self) -> Option<(i32, i32)> {
        match self {
            Placement::Saved { x, y, .. } => Some((x, y)),
            _ => None,
        }
    }

    /// The scale a stored position was taken at, if it was stored with one.
    pub fn saved_scale(self) -> Option<Scale> {
        match self {
            Placement::Saved { scale, .. } => scale,
            _ => None,
        }
    }
}

/// How a window is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowState {
    #[default]
    Normal,
    Minimized,
    Maximized,
}

/// The buttons of a window's caption.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptionButtons {
    pub system_menu: bool,
    pub minimize: bool,
    pub maximize: bool,
    pub help: bool,
}

impl Default for CaptionButtons {
    fn default() -> Self {
        CaptionButtons { system_menu: true, minimize: true, maximize: true, help: false }
    }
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

/// A top-level window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Window {
    pub caption: String,
    pub border: Border,
    pub buttons: CaptionButtons,
    pub placement: Placement,
    pub state: WindowState,
    /// The window's outer size (frame included) when it is given that way, e.g. stored from
    /// the last time; otherwise the client area has the size of the control.
    pub outer_size: Option<(i32, i32)>,
    /// Limits of the outer size; 0: none.
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: i32,
    pub max_height: i32,
    /// Stays above the other windows of the program.
    pub stay_on_top: bool,
    /// Keys go to the window's handler before the focused control.
    pub key_preview: bool,
    /// Drawn in the light colours also when the program draws dark (a picture with a white
    /// background on a white form).
    pub light: bool,
    /// The control focused when the window opens.
    pub active_control: Option<String>,
    /// Width of the border between the frame and the client area.
    pub border_width: i32,
    /// The commands of its menus and toolbars.
    pub actions: Vec<Action>,
}

/// A text label.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub caption: String,
    pub align: HAlign,
    pub valign: VAlign,
    pub word_wrap: bool,
    pub transparent: bool,
    /// `&` marks the access key; off: `&` is shown as it is.
    pub accel: bool,
    /// The access key focuses this control.
    pub focus_control: Option<String>,
    /// Paints its own background colour instead of its parent's.
    pub own_color: bool,
    /// Clicks are reported.
    pub clickable: bool,
}

impl Default for Label {
    fn default() -> Self {
        Label {
            caption: String::new(),
            align: HAlign::Left,
            valign: VAlign::Top,
            word_wrap: false,
            transparent: false,
            accel: true,
            focus_control: None,
            own_color: false,
            clickable: false,
        }
    }
}

/// A push button, optionally with a picture (the name of an image of `crate::images`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Button {
    pub caption: String,
    /// Enter presses it.
    pub default: bool,
    /// Escape presses it.
    pub cancel: bool,
    pub dialog_result: DialogResult,
    /// A picture next to the caption (name of a registered image).
    pub glyph: Option<String>,
}

/// A check box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckBox {
    pub caption: String,
    pub state: CheckState,
    /// Clicks cycle through the grayed state too.
    pub allow_grayed: bool,
    /// The caption left of the box.
    pub left_text: bool,
    /// The caption wraps onto several lines.
    pub multiline: bool,
}

impl CheckBox {
    pub fn checked(&self) -> bool {
        self.state == CheckState::Checked
    }
}

/// A radio button.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RadioButton {
    pub caption: String,
    pub checked: bool,
    pub left_text: bool,
    pub multiline: bool,
}

/// An edge of a panel. One sunken outside is drawn as a plain frame, that of a combo box, with
/// or without a raised one inside, which only takes its room (`theme::panel`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    None,
    Sunken,
    Raised,
}

/// A panel: a container with optional 3D edges and caption.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub caption: String,
    pub outer_edge: Edge,
    pub inner_edge: Edge,
    pub edge_width: i32,
    pub border_width: i32,
    /// A sunken client edge.
    pub single_border: bool,
    /// Shows its parent's background instead of its own colour.
    pub inherit_background: bool,
    /// Never paints itself (a container for controls drawn over it).
    pub no_paint: bool,
    /// Size changes are reported.
    pub resize_events: bool,
    /// As high as the dock inside it, at least 4 px (Paxon's channel bar panel follows its
    /// wrapping bar, `ResizeDock2Resize`); it grows and shrinks upwards.
    pub fit_dock: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            caption: String::new(),
            outer_edge: Edge::Raised,
            inner_edge: Edge::None,
            edge_width: 1,
            border_width: 0,
            single_border: false,
            inherit_background: true,
            no_paint: false,
            resize_events: false,
            fit_dock: false,
        }
    }
}

/// A group box: a frame with a caption.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupBox {
    pub caption: String,
    pub inherit_background: bool,
}

impl Default for GroupBox {
    fn default() -> Self {
        GroupBox { caption: String::new(), inherit_background: true }
    }
}

/// A text field: one line, several lines, or read-only formatted text.
#[derive(Debug, Clone, PartialEq)]
pub struct Edit {
    pub text: String,
    pub multiline: bool,
    pub scroll_bars: ScrollBars,
    pub word_wrap: bool,
    pub want_returns: bool,
    pub read_only: bool,
    /// Maximal length in chars; 0: none.
    pub max_length: usize,
    pub char_case: CharCase,
    pub password_char: Option<char>,
    pub hide_selection: bool,
    pub auto_select: bool,
    pub numbers_only: bool,
    pub align: HAlign,
    /// No frame.
    pub borderless: bool,
    /// Formatted text (RTF) shown read-only instead of `text`.
    pub rich_text: Option<crate::rtf::RichText>,
    /// Scroll bars that are not needed are hidden (input lines, formatted text, and memos
    /// that set it; without it a memo always shows the bars it has).
    pub hide_scroll_bars: bool,
    /// Losing the focus is reported.
    pub exit_events: bool,
    /// Caret, selection, scrolling and undo.
    pub state: crate::edit::EditState,
}

impl Default for Edit {
    fn default() -> Self {
        Edit {
            text: String::new(),
            multiline: false,
            scroll_bars: ScrollBars::None,
            word_wrap: true,
            want_returns: true,
            read_only: false,
            max_length: 0,
            char_case: CharCase::Normal,
            password_char: None,
            hide_selection: true,
            auto_select: true,
            numbers_only: false,
            align: HAlign::Left,
            borderless: false,
            rich_text: None,
            hide_scroll_bars: false,
            exit_events: false,
            state: crate::edit::EditState::default(),
        }
    }
}

/// How a combo box takes input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ComboStyle {
    /// An edit with a drop-down list.
    #[default]
    DropDown,
    /// Only the items of the list.
    DropDownList,
}

/// A combo box.
#[derive(Debug, Clone, PartialEq)]
pub struct ComboBox {
    pub items: Vec<String>,
    /// Selected item (index into `items` in display order).
    pub selected: Option<usize>,
    /// The text of the edit (`ComboStyle::DropDown`).
    pub text: String,
    pub style: ComboStyle,
    /// Items in the open list before it scrolls.
    pub drop_count: usize,
    pub sorted: bool,
    pub char_case: CharCase,
    pub max_length: usize,
    /// Typing completes the text from the items.
    pub auto_complete: bool,
    /// The state of its edit: caret, selection, scrolling and undo.
    pub edit: crate::edit::EditState,
    /// The drop-down list is open.
    pub dropped: bool,
    /// The open list: highlighted item, scrolling.
    pub list: crate::lists::ComboState,
}

impl Default for ComboBox {
    fn default() -> Self {
        ComboBox {
            items: Vec::new(),
            selected: None,
            text: String::new(),
            style: ComboStyle::DropDown,
            drop_count: 8,
            sorted: false,
            char_case: CharCase::Normal,
            max_length: 0,
            auto_complete: true,
            edit: crate::edit::EditState::default(),
            dropped: false,
            list: Default::default(),
        }
    }
}

/// A list box.
#[derive(Debug, Clone, PartialEq)]
pub struct ListBox {
    pub items: Vec<String>,
    pub selected: Option<usize>,
    pub multi_select: bool,
    /// Shift and Ctrl extend the selection.
    pub extended_select: bool,
    pub sorted: bool,
    /// Fixed item height; 0: the font's.
    pub item_height: i32,
    /// The program paints the items.
    pub owner_draw: bool,
    pub double_click_events: bool,
    /// Selection, scroll bars and what the mouse and keyboard are doing.
    pub list: crate::lists::ListBoxState,
}

impl Default for ListBox {
    fn default() -> Self {
        ListBox {
            items: Vec::new(),
            selected: None,
            multi_select: false,
            extended_select: true,
            sorted: false,
            item_height: 0,
            owner_draw: false,
            double_click_events: false,
            list: Default::default(),
        }
    }
}

/// The items of a list or combo box.
pub trait Items {
    /// The items in the order they are shown in (`lists::set_items` and `add_item` sort those of
    /// a sorted list).
    fn raw(&self) -> &Vec<String>;
    fn raw_mut(&mut self) -> &mut Vec<String>;
    fn sorted(&self) -> bool;
    fn index(&self) -> Option<usize>;
    fn index_mut(&mut self) -> &mut Option<usize>;
    /// An item was put in at `i`; what else is kept by index moves along.
    fn item_inserted(&mut self, _i: usize) {}
}

impl Items for ListBox {
    fn item_inserted(&mut self, i: usize) {
        let list = &mut self.list;
        let along = |k: usize| if k >= i { k + 1 } else { k };
        list.marked = list.marked.iter().map(|&k| along(k)).collect();
        list.anchor = list.anchor.map(along);
    }
    fn raw(&self) -> &Vec<String> {
        &self.items
    }
    fn raw_mut(&mut self) -> &mut Vec<String> {
        &mut self.items
    }
    fn sorted(&self) -> bool {
        self.sorted
    }
    fn index(&self) -> Option<usize> {
        self.selected
    }
    fn index_mut(&mut self) -> &mut Option<usize> {
        &mut self.selected
    }
}

impl Items for ComboBox {
    fn raw(&self) -> &Vec<String> {
        &self.items
    }
    fn raw_mut(&mut self) -> &mut Vec<String> {
        &mut self.items
    }
    fn sorted(&self) -> bool {
        self.sorted
    }
    fn index(&self) -> Option<usize> {
        self.selected
    }
    fn index_mut(&mut self) -> &mut Option<usize> {
        &mut self.selected
    }
}

/// A column of a list view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Column {
    pub caption: String,
    pub width: i32,
    pub min_width: i32,
    pub max_width: i32,
    pub align: HAlign,
    /// Takes the width left over.
    pub auto_size: bool,
}

/// A list view in report style (rows and columns).
#[derive(Debug, Clone, PartialEq)]
pub struct ListView {
    pub columns: Vec<Column>,
    pub checkboxes: bool,
    /// Check boxes with four states (unchecked, checked, grayed, grayed checked).
    pub four_state: bool,
    pub allow_grayed: bool,
    pub multi_select: bool,
    pub row_select: bool,
    pub show_headers: bool,
    pub read_only: bool,
    pub hide_selection: bool,
    pub column_click: bool,
    /// Name of the image list of the rows.
    pub small_images: Option<String>,
    /// Report style; off: a list of captions.
    pub report: bool,
    pub double_click_events: bool,
    /// The user drags rows to another place (`Event::RowMoved`).
    pub movable_rows: bool,
    /// Rows, selection, scroll bars and what the mouse and keyboard are doing.
    pub list: crate::lists::ListViewState,
}

impl Default for ListView {
    fn default() -> Self {
        ListView {
            columns: Vec::new(),
            checkboxes: false,
            four_state: false,
            allow_grayed: false,
            multi_select: false,
            row_select: false,
            show_headers: true,
            read_only: false,
            hide_selection: true,
            column_click: true,
            small_images: None,
            report: true,
            double_click_events: false,
            movable_rows: false,
            list: Default::default(),
        }
    }
}

/// Pages with tabs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    /// The name of the page shown.
    pub active_page: String,
    /// Tab height; 0: from the font.
    pub tab_height: i32,
    pub tab_width: i32,
    /// No tabs are drawn; the program switches the pages.
    pub hidden: bool,
    /// The tabs are at the bottom.
    pub bottom: bool,
}

/// A page of [`Tabs`].
#[derive(Debug, Clone, PartialEq)]
pub struct TabPage {
    pub caption: String,
    /// The page has a tab.
    pub tab_visible: bool,
    pub image_index: Option<usize>,
}

impl Default for TabPage {
    fn default() -> Self {
        TabPage { caption: String::new(), tab_visible: true, image_index: None }
    }
}

/// Pages without tabs, one shown at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stack {
    pub page_index: usize,
}

/// Arrow buttons that step a number in the edit they belong to.
#[derive(Debug, Clone, PartialEq)]
pub struct UpDown {
    /// The edit showing the number.
    pub buddy: Option<String>,
    pub min: i64,
    pub max: i64,
    pub position: i64,
    pub increment: i64,
    /// Thousands separators in the edit.
    pub thousands: bool,
}

impl Default for UpDown {
    fn default() -> Self {
        UpDown { buddy: None, min: 0, max: 100, position: 0, increment: 1, thousands: true }
    }
}

/// A picture set by the program.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Image {
    pub center: bool,
    pub stretch: bool,
    pub clickable: bool,
    /// The picture the program loaded (drawn centred and transparent).
    pub picture: Option<std::sync::Arc<crate::images::Picture>>,
}

/// The shape of a [`Kind::Line`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LineShape {
    #[default]
    Box,
    Frame,
    Top,
    Bottom,
    Left,
    Right,
    Spacer,
}

/// An etched line or box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Line {
    pub shape: LineShape,
    pub raised: bool,
}

/// A filled rectangle with a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    pub fill: Option<Rgb>,
    pub pen: Rgb,
    pub pen_width: i32,
}

/// A progress gauge with the percentage written in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gauge {
    pub min: i64,
    pub max: i64,
    pub progress: i64,
    pub fore: Rgb,
    pub back: Rgb,
    pub border: bool,
    pub show_text: bool,
}

/// Values over time (not in Paxon 3): each series a step line, or filled, over the same
/// samples, the newest at the right; the scale from 0 to a round number above the largest
/// value shown, written top right with `unit`. The caption is written top left, the names
/// of the series after it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chart {
    pub caption: String,
    pub series: Vec<Series>,
    /// Samples the width stands for; older ones are not drawn.
    pub span: usize,
    /// The least top of the scale (small values do not fill the height).
    pub min_top: f64,
    /// Written after the top of the scale ("B/s").
    pub unit: String,
}

/// A series of a [`Chart`]: its values, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    /// Written after the caption with a square in its colour.
    pub name: String,
    pub color: Rgb,
    pub values: Vec<f64>,
    /// Filled down to 0 instead of a line.
    pub filled: bool,
}

/// A picture of values (not in Paxon 3): a curve filled down to the bottom, or points on a
/// square. The caption is written top left.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub caption: String,
    pub color: Rgb,
    pub shape: PlotShape,
    /// Upright grid lines: where, as a part of the width, and what is written below.
    pub ticks: Vec<(f32, String)>,
    /// Level grid lines: where, as a part of the height.
    pub lines: Vec<f32>,
}

/// What a [`Plot`] shows.
#[derive(Debug, Clone, PartialEq)]
pub enum PlotShape {
    /// From the left to the right edge, as parts of the height.
    Curve(Vec<f32>),
    /// To the right and up from the middle, each from -1 to 1.
    Points(Vec<[f32; 2]>),
}

/// A terminal console: a grid of characters in the console font.
#[derive(Debug, Clone)]
pub struct Console {
    /// The size of an empty one.
    pub cols: usize,
    pub rows: usize,
    /// The text, filled at run time; empty if `None`.
    pub buffer: Option<Box<crate::console::Buffer>>,
    /// The program's hints show over it (`Context::set_console_hints`).
    pub hints: bool,
    /// Text typed while it has the focus goes to the form's shown input line, which takes the
    /// focus, so that typing never ends up in the console.
    pub typing_to_input: bool,
}

impl Console {
    /// An empty console of `cols` × `rows` without text.
    pub fn new(cols: usize, rows: usize) -> Console {
        Console { cols, rows, buffer: None, hints: false, typing_to_input: false }
    }
}

impl Default for Console {
    fn default() -> Self {
        Console::new(80, 25)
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

/// A toolbar or menu bar in a [`Kind::Dock`].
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
    pub look: Option<crate::toolbar::BarLook>,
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

/// What a control is, with its own properties and state.
#[derive(Debug, Clone)]
pub enum Kind {
    Window(Window),
    Label(Label),
    Button(Button),
    /// A button showing a colour (the control's colour).
    ColorButton,
    CheckBox(CheckBox),
    RadioButton(RadioButton),
    GroupBox(GroupBox),
    Panel(Panel),
    Edit(Edit),
    ComboBox(Box<ComboBox>),
    ListBox(ListBox),
    ListView(ListView),
    Tabs(Tabs),
    TabPage(TabPage),
    Stack(Stack),
    /// A page of a [`Kind::Stack`].
    StackPage,
    UpDown(UpDown),
    Image(Image),
    Line(Line),
    Shape(Shape),
    Gauge(Gauge),
    Chart(Chart),
    Plot(Plot),
    Console(Console),
    /// The input line of a channel, with its text and state.
    InputLine(Box<crate::inputline::InputLine>),
    /// Toolbars and menu bars in rows.
    Dock(Vec<Toolbar>),
    StatusBar(Vec<Pane>),
}

/// The classes of controls ([`Kind::class`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    /// Drawn by its parent before the others; takes no input.
    Graphic,
    /// Clicked by the mouse, Space and access keys; takes the focus.
    Clickable,
    /// Has an input model of its own (`interact::dispatch`): takes mouse, keys and typed text.
    Model,
    /// Toolbars and menu bars: the menus have their input.
    Bars,
    /// Changes its page by mouse and keys; takes the focus.
    Tabs,
    /// Holds or shows others; takes no focus.
    Area,
}

impl Kind {
    /// What the control is to input and painting: the one place that says it of every kind, so
    /// that none is forgotten.
    pub(crate) fn class(&self) -> Class {
        match self {
            Kind::Label(_)
            | Kind::Line(_)
            | Kind::Image(_)
            | Kind::Shape(_)
            | Kind::Gauge(_)
            | Kind::Chart(_)
            | Kind::Plot(_) => Class::Graphic,
            Kind::Button(_) | Kind::ColorButton | Kind::CheckBox(_) | Kind::RadioButton(_) => {
                Class::Clickable
            }
            Kind::Edit(_)
            | Kind::InputLine(_)
            | Kind::ComboBox(_)
            | Kind::ListBox(_)
            | Kind::ListView(_)
            | Kind::Console(_) => Class::Model,
            Kind::Dock(_) => Class::Bars,
            Kind::Tabs(_) => Class::Tabs,
            Kind::Window(_)
            | Kind::GroupBox(_)
            | Kind::Panel(_)
            | Kind::TabPage(_)
            | Kind::Stack(_)
            | Kind::StackPage
            | Kind::UpDown(_)
            | Kind::StatusBar(_) => Class::Area,
        }
    }

    /// Kinds that are drawn by their parent before its other children (no own window in the
    /// classic sense: they never take the focus).
    pub fn is_graphic(&self) -> bool {
        self.class() == Class::Graphic
    }

    /// The kind's name, for messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            Kind::Window(_) => "Window",
            Kind::Label(_) => "Label",
            Kind::Button(_) => "Button",
            Kind::ColorButton => "ColorButton",
            Kind::CheckBox(_) => "CheckBox",
            Kind::RadioButton(_) => "RadioButton",
            Kind::GroupBox(_) => "GroupBox",
            Kind::Panel(_) => "Panel",
            Kind::Edit(_) => "Edit",
            Kind::ComboBox(_) => "ComboBox",
            Kind::ListBox(_) => "ListBox",
            Kind::ListView(_) => "ListView",
            Kind::Tabs(_) => "Tabs",
            Kind::TabPage(_) => "TabPage",
            Kind::Stack(_) => "Stack",
            Kind::StackPage => "StackPage",
            Kind::UpDown(_) => "UpDown",
            Kind::Image(_) => "Image",
            Kind::Line(_) => "Line",
            Kind::Shape(_) => "Shape",
            Kind::Gauge(_) => "Gauge",
            Kind::Chart(_) => "Chart",
            Kind::Plot(_) => "Plot",
            Kind::Console(_) => "Console",
            Kind::InputLine(_) => "InputLine",
            Kind::Dock(_) => "Dock",
            Kind::StatusBar(_) => "StatusBar",
        }
    }

    /// The caption of kinds that have one.
    pub fn caption(&self) -> &str {
        match self {
            Kind::Window(w) => &w.caption,
            Kind::Label(l) => &l.caption,
            Kind::Button(b) => &b.caption,
            Kind::CheckBox(c) => &c.caption,
            Kind::RadioButton(r) => &r.caption,
            Kind::GroupBox(g) => &g.caption,
            Kind::Panel(p) => &p.caption,
            Kind::TabPage(p) => &p.caption,
            _ => "",
        }
    }

    /// Sets the caption of kinds that have one.
    pub fn set_caption(&mut self, text: &str) {
        let s = match self {
            Kind::Window(w) => &mut w.caption,
            Kind::Label(l) => &mut l.caption,
            Kind::Button(b) => &mut b.caption,
            Kind::CheckBox(c) => &mut c.caption,
            Kind::RadioButton(r) => &mut r.caption,
            Kind::GroupBox(g) => &mut g.caption,
            Kind::Panel(p) => &mut p.caption,
            Kind::TabPage(p) => &mut p.caption,
            _ => return,
        };
        *s = text.to_string();
    }
}
