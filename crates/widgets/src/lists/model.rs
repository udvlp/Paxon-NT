//! The lists and the combo box: their properties beside the state the lists keep.

use super::{ComboState, ListBoxState, ListViewState};
use crate::edit::{CharCase, EditState, Options};
use crate::props::HAlign;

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
    pub edit: EditState,
    /// The drop-down list is open.
    pub dropped: bool,
    /// The open list: highlighted item, scrolling.
    pub list: ComboState,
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
            edit: EditState::default(),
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
    pub list: ListBoxState,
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
    pub list: ListViewState,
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

impl ComboBox {
    /// How its edit takes input (maximal length, letter case).
    pub fn options(&self) -> Options {
        Options { max_length: self.max_length, char_case: self.char_case, ..Options::single_line() }
    }
}
