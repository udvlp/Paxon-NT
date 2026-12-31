//! List controls: list boxes, list views in report style (optionally with four check states)
//! and combo boxes (their drop-down list and edit): painting, mouse and keyboard.
//!
//! Items, `selected` and text of list and combo boxes are in their `ListBox` or `ComboBox`,
//! the edit of a combo box in its `edit`. What the program does not set, the rows of a list
//! view (filled at run time), scroll positions, the selection of multi-select lists, column
//! widths changed by the user, the typed search and the mouse state of scroll bars, headers and
//! drop-down lists, is in the state of each kind (`ListBoxState`, `ListViewState`,
//! `ComboState`, the field `list`); the functions take it apart from the properties.
//! Positions are in the control's own coordinates (its top left corner at 0, 0), the drop-down
//! list's in the coordinates its rectangle is given in.
//!
//! The functions return a `Response`; `changed` means the selection, a check state or the text
//! changed (`Event::Change`).
//!
//! With `sorted` the items are kept in sorted order (as `LBS_SORT`/`CBS_SORT` keep them):
//! `set_items` and `add_item` store them so, and `selected` counts in that order. `add_item`
//! returns where an item went.

use portable::time::{Duration, Instant};
use std::collections::BTreeSet;

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::font::Face;
use crate::input::{Answer, Event, Key, Mods, MouseButton, Source};
use crate::scrollbar::{self, Range, Scroll, ScrollBar};

mod combo;
mod listbox;
mod listview;
mod model;
#[cfg(test)]
mod tests;

pub use combo::{
    combo_caret_rect, combo_drag, combo_drag_tick, combo_edit_area, combo_key_down,
    combo_mouse_down, combo_press, combo_release, combo_text_at, combo_text_input, combo_text_key,
    combo_wheel_lines, drop_close, drop_open, dropdown_fit, dropdown_mouse_down,
    dropdown_mouse_move, dropdown_mouse_up, dropdown_rect, dropdown_repeat, dropdown_shown,
    paint_combo_text, paint_dropdown,
};
pub use listbox::{
    listbox_key, listbox_mouse_move, listbox_mouse_up, listbox_press, listbox_repeat,
    listbox_selected, listbox_shown, listbox_text, listbox_wheel, paint_listbox,
};
pub use listview::{
    ListViewAt, columns, listview_mouse_up, select_row, selected_row, selected_rows, show_row,
};

pub use model::{Column, ComboBox, ComboStyle, Items, ListBox, ListView};

/// A mouse button pressed on a list: where (in the list's coordinates), which button, with
/// which modifier keys, and the how-manieth click it is (2: a double click).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub x: i32,
    pub y: i32,
    pub button: MouseButton,
    pub mods: Mods,
    pub clicks: u32,
}

impl Press {
    /// Whether it is a double click: every second click in a row, as on Windows (the third one
    /// is a single click, else a quick click too many would open a folder's subfolder as well).
    pub(crate) fn is_double(&self) -> bool {
        self.clicks != 0 && self.clicks.is_multiple_of(2)
    }

    /// A single click without modifier keys.
    pub fn click(x: i32, y: i32, button: MouseButton) -> Press {
        Press { x, y, button, mods: Mods::default(), clicks: 1 }
    }
}

/// How a list box or list view is painted: its colours, enabled, focused and with keyboard
/// cues (the focus rectangle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fg: Rgb,
    pub bg: Rgb,
    pub enabled: bool,
    pub focused: bool,
    pub cues: bool,
}

/// Lines a notch of the mouse wheel scrolls (`SPI_GETWHEELSCROLLLINES`).
pub const WHEEL_LINES: i32 = 3;
/// Items a drop-down list shows without `drop_count`.
pub const DROP_DOWN_COUNT: usize = 8;
/// Typed letters of an incremental search belong together within this time (list boxes and
/// list views; comctl32 uses about a second).
pub const SEARCH_TIMEOUT: Duration = Duration::from_millis(1000);
/// The same for `auto_complete` of a drop-down list combo box.
const COMBO_SEARCH_TIMEOUT: Duration = Duration::from_millis(500);
/// `item_height` of an owner-drawn list box that sets none.
const DEFAULT_ITEM_HEIGHT: i32 = 16;

/// Incremental search (typing in a list): the letters typed so far and when the last one came.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Search {
    pub text: String,
    pub at: Option<Instant>,
}

/// Run-time state of a list box beyond its properties.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListBoxState {
    /// The first visible item.
    pub top: usize,
    pub vbar: ScrollBar,
    /// Multi-select: the selected items; `selected` is the caret.
    pub marked: BTreeSet<usize>,
    /// Multi-select: where a Shift selection starts.
    pub anchor: Option<usize>,
    pub search: Search,
    /// Owner-drawn: the program's painter of an item (else the default).
    pub painter: Option<ItemPainter>,
}

/// Run-time state of a list view: its rows, filled by the program, and what the user did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListViewState {
    /// The first visible row.
    pub top: usize,
    /// Horizontal scroll position in pixels.
    pub scroll_x: i32,
    pub vbar: ScrollBar,
    pub hbar: ScrollBar,
    /// The rows (selection in `Row::selected`).
    pub rows: Vec<Row>,
    /// The focused row, where the keyboard works.
    pub focus: Option<usize>,
    /// Multi-select: where a Shift selection starts.
    pub anchor: Option<usize>,
    /// Column widths changed by dragging a header divider (empty: as declared).
    pub widths: Vec<i32>,
    /// The columns from left to right, moved by dragging their headers (empty: as declared).
    /// Everything else counts them as declared: the cells of the rows, `widths`, `sorted`.
    pub order: Vec<usize>,
    /// A header column pressed or dragged, or a divider dragged.
    pub header: Option<HeaderDrag>,
    /// A row pressed or dragged (`ListView::movable_rows`).
    pub row_drag: Option<RowDrag>,
    /// The row the program has scrolled into view (`show_row`): `top` follows once the list
    /// has its size.
    pub show: Option<usize>,
    pub search: Search,
    /// The column the program has sorted the rows by, and whether the other way round: its
    /// header shows a mark.
    pub sorted: Option<(usize, bool)>,
}

impl ListViewState {
    /// The `n` columns from left to right; as declared if `order` does not name each once.
    pub fn shown_order(&self, n: usize) -> Vec<usize> {
        let mut sorted = self.order.clone();
        sorted.sort_unstable();
        if sorted.into_iter().eq(0..n) { self.order.clone() } else { (0..n).collect() }
    }
}

/// Run-time state of a combo box's drop-down list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComboState {
    /// The highlighted item of the open list (it follows the mouse).
    pub drop_hot: Option<usize>,
    /// The first visible item of the open list.
    pub drop_top: usize,
    /// How many items the open list shows, once it has its place (`dropdown_fit`): fewer than
    /// `drop_count` in a low window.
    pub page: Option<usize>,
    pub vbar: ScrollBar,
    /// Wheel lines that are not a whole notch yet (touchpads scroll in small steps).
    pub wheel_rest: i32,
    pub search: Search,
}

/// The kinds with a run-time state of a list (in their field `list`).
pub trait HasList {
    type State: Default;
    fn list_state(&mut self) -> &mut Self::State;
}

impl HasList for ListBox {
    type State = ListBoxState;
    fn list_state(&mut self) -> &mut ListBoxState {
        &mut self.list
    }
}

impl HasList for ListView {
    type State = ListViewState;
    fn list_state(&mut self) -> &mut ListViewState {
        &mut self.list
    }
}

impl HasList for ComboBox {
    type State = ComboState;
    fn list_state(&mut self) -> &mut ComboState {
        &mut self.list
    }
}

impl<T: HasList> HasList for Box<T> {
    type State = T::State;
    fn list_state(&mut self) -> &mut T::State {
        T::list_state(self)
    }
}

/// Runs `f` with the list state of `p` lent out of it: the functions of this module take a
/// list's properties and its state apart.
pub(crate) fn lend<P: HasList, R>(p: &mut P, f: impl FnOnce(&mut P, &mut P::State) -> R) -> R {
    let mut st = std::mem::take(p.list_state());
    let out = f(p, &mut st);
    *p.list_state() = st;
    out
}

/// The mouse on a list view's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderDrag {
    /// A column pressed, at the mouse x `x0`; `over` while the mouse is still on it (a click when
    /// released there; never without `column_click`).
    Press { col: usize, x0: i32, over: bool },
    /// A column dragged from the mouse x `x0` to `x`; `to`: before which of the columns shown it
    /// goes when dropped now (their number: to the end), None: it stays where it was.
    Move { col: usize, x0: i32, x: i32, to: Option<usize> },
    /// A divider dragged: the column left of it, the mouse x and the width at the start.
    Size { col: usize, x0: i32, w0: i32 },
}

/// The mouse on a row of a list view with `movable_rows`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowDrag {
    /// The row pressed at the mouse (`x0`, `y0`), not dragged yet.
    Press { row: usize, x0: i32, y0: i32 },
    /// The row dragged; `to`: before which row it goes when dropped now (their number: to the
    /// end), None: it stays where it was. `scrolled`: when the list last scrolled for it.
    Move { row: usize, to: Option<usize>, scrolled: Option<Instant> },
}

/// A row of a list view: the caption and the sub-items, one per column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<String>,
    /// The check box.
    pub check: RowCheck,
    /// With `allow_grayed`, the value taken from elsewhere: a click on a checked row goes
    /// back to it.
    pub inherited: bool,
    pub selected: bool,
}

/// The check box of a list view's row; with four states (`ListView::four_state`) also the
/// two taken from elsewhere, drawn grey.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RowCheck {
    #[default]
    Unchecked,
    Checked,
    InheritedUnchecked,
    InheritedChecked,
}

impl RowCheck {
    pub fn checked(on: bool) -> RowCheck {
        if on { RowCheck::Checked } else { RowCheck::Unchecked }
    }

    pub fn inherited(on: bool) -> RowCheck {
        if on { RowCheck::InheritedChecked } else { RowCheck::InheritedUnchecked }
    }

    /// Checked, set or taken from elsewhere.
    pub fn is_checked(self) -> bool {
        matches!(self, RowCheck::Checked | RowCheck::InheritedChecked)
    }

    /// Taken from elsewhere (grey).
    pub fn is_inherited(self) -> bool {
        matches!(self, RowCheck::InheritedUnchecked | RowCheck::InheritedChecked)
    }
}

impl Row {
    pub fn new<S: Into<String>>(cells: impl IntoIterator<Item = S>) -> Self {
        Row { cells: cells.into_iter().map(Into::into).collect(), ..Row::default() }
    }
}

/// How an owner-drawn item is to look; its rectangle is filled with `bg` already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemLook {
    pub selected: bool,
    pub enabled: bool,
    pub fg: Rgb,
    pub bg: Rgb,
}

/// The painter of an owner-drawn list box: paints item `index` with text `text` into `rect`
/// (in the list's coordinates). The focus rectangle is drawn afterwards.
pub type PaintItem =
    fn(bmp: &mut Bitmap, rect: Rect, index: usize, text: &str, face: &Face, look: ItemLook);

/// A `PaintItem` kept in `ListBoxState`.
#[derive(Clone, Copy)]
pub struct ItemPainter(pub PaintItem);

impl std::fmt::Debug for ItemPainter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ItemPainter")
    }
}

impl PartialEq for ItemPainter {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::fn_addr_eq(self.0, o.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Response {
    pub repaint: bool,
    pub changed: bool,
    /// A double click on an item.
    pub double_click: bool,
    /// List views: a column header was clicked, its index.
    pub column: Option<usize>,
    /// List views: a column was moved to another place (`ListViewState::order`).
    pub moved: bool,
    /// List views: a row was dragged from its place to another one (`Event::RowMoved`).
    pub row_moved: Option<(usize, usize)>,
}

impl Response {
    fn repaint(repaint: bool) -> Self {
        Response { repaint, ..Response::default() }
    }

    /// The answer of the list `source`, with the events for the program.
    pub fn answer(self, source: Source) -> Answer {
        let mut events = Vec::new();
        if self.changed {
            events.push(Event::Change(source.clone()));
        }
        if self.double_click {
            events.push(Event::DoubleClick(source.clone()));
        }
        if let Some(col) = self.column {
            events.push(Event::ColumnClick(source.clone(), col));
        }
        if let Some((from, to)) = self.row_moved {
            events.push(Event::RowMoved(source.clone(), from, to));
        }
        if self.moved {
            events.push(Event::ColumnsMoved(source));
        }
        Answer::done(self.repaint, events)
    }

    fn changed(changed: bool) -> Self {
        Response { repaint: changed, changed, ..Response::default() }
    }
}

impl std::ops::BitOrAssign for Response {
    fn bitor_assign(&mut self, o: Self) {
        self.repaint |= o.repaint;
        self.changed |= o.changed;
        self.double_click |= o.double_click;
        self.column = self.column.or(o.column);
        self.moved |= o.moved;
        self.row_moved = self.row_moved.or(o.row_moved);
    }
}

// --- items ---

/// The sort key of an item, as sorted list boxes compare (`LBS_SORT`: `lstrcmpi`, the word
/// sort of Windows without case), the same on every system: symbols come before digits and
/// digits before letters; a letter with a mark sorts at its letter ("Ä" at "A", "ß" as "ss"),
/// the mark counts only between texts that are the same otherwise; hyphen and apostrophe
/// count last of all. Letters outside of code page 1252 compare by their lower case.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SortKey {
    /// (class, char): symbols, digits, letters without their marks.
    letters: Vec<(u8, char)>,
    /// The marks of the letters.
    marks: Vec<u8>,
    /// Hyphens and apostrophes: how many, then where (a later one first).
    ignored: (usize, Vec<(std::cmp::Reverse<usize>, char)>),
    /// What keeps the order of texts that compare equal the same everywhere.
    text: String,
}

/// A letter of code page 1252 with a mark: its letters without, and the rank of the mark
/// (acute, grave, circumflex, diaeresis, tilde, ring, the others).
fn unmarked(c: char) -> Option<(&'static str, u8)> {
    Some(match c {
        'á' => ("a", 1),
        'à' => ("a", 2),
        'â' => ("a", 3),
        'ä' => ("a", 4),
        'ã' => ("a", 5),
        'å' => ("a", 6),
        'æ' => ("ae", 7),
        'ç' => ("c", 7),
        'é' => ("e", 1),
        'è' => ("e", 2),
        'ê' => ("e", 3),
        'ë' => ("e", 4),
        'í' => ("i", 1),
        'ì' => ("i", 2),
        'î' => ("i", 3),
        'ï' => ("i", 4),
        'ð' => ("d", 7),
        'ñ' => ("n", 5),
        'ó' => ("o", 1),
        'ò' => ("o", 2),
        'ô' => ("o", 3),
        'ö' => ("o", 4),
        'õ' => ("o", 5),
        'ø' => ("o", 7),
        'œ' => ("oe", 7),
        'š' => ("s", 7),
        'ß' => ("ss", 7),
        'ú' => ("u", 1),
        'ù' => ("u", 2),
        'û' => ("u", 3),
        'ü' => ("u", 4),
        'ý' => ("y", 1),
        'ÿ' => ("y", 4),
        'ž' => ("z", 7),
        _ => return None,
    })
}

fn sort_key(s: &str) -> SortKey {
    let text = s.to_lowercase();
    let mut key = SortKey {
        letters: Vec::with_capacity(text.len()),
        marks: Vec::new(),
        ignored: (0, Vec::new()),
        text: String::new(),
    };
    for c in text.chars() {
        let at = key.letters.len();
        match c {
            '-' | '\'' => key.ignored.1.push((std::cmp::Reverse(at), c)),
            // these symbols come after the others
            '+' | '<' | '=' | '>' => key.letters.push((1, c)),
            _ if c.is_ascii_digit() => key.letters.push((2, c)),
            _ if c.is_alphanumeric() => match unmarked(c) {
                Some((letters, mark)) => {
                    key.letters.extend(letters.chars().map(|l| (3, l)));
                    key.marks.resize(at, 0);
                    key.marks.push(mark);
                }
                None => key.letters.push((3, c)),
            },
            _ => key.letters.push((0, c)),
        }
    }
    key.ignored.0 = key.ignored.1.len();
    key.text = text;
    key
}

/// Compares two items as a sorted list does (for the test against the system's `lstrcmpi`).
#[cfg(all(test, windows))]
pub(crate) fn compare_items(a: &str, b: &str) -> std::cmp::Ordering {
    sort_key(a).cmp(&sort_key(b))
}

/// The items of a list or combo box in the order shown: as they are stored. A list with
/// `sorted` holds them sorted, which `set_items` and `add_item` see to; who writes the items
/// of a sorted list directly calls `sort_items` after it.
fn items<L: Items>(l: &L) -> &[String] {
    l.raw()
}

/// The items of a list or combo box in the order shown.
pub fn list_items<L: Items>(l: &L) -> Vec<String> {
    items(l).to_vec()
}

/// Puts the items of a list with `sorted` in order (items that compare equal stay as they
/// are); the selection is not moved along.
pub fn sort_items<L: Items>(l: &mut L) {
    if l.sorted() {
        l.raw_mut().sort_by_cached_key(|s| sort_key(s));
    }
}

/// Replaces the items; a sorted list puts them in order. The selection is left as it is.
pub fn set_items<L: Items, S: AsRef<str>>(l: &mut L, items: &[S]) {
    *l.raw_mut() = items.iter().map(|s| s.as_ref().to_string()).collect();
    sort_items(l);
}

/// Appends an item; a sorted list inserts it in order. Returns its index.
pub fn add_item<L: Items>(l: &mut L, text: &str) -> usize {
    if l.sorted() {
        let key = sort_key(text);
        let i = l.raw().partition_point(|s| sort_key(s) <= key);
        l.raw_mut().insert(i, text.to_string());
        // the selected items stay the same ones (`LB_ADDSTRING` moves the selection along)
        if let Some(s) = l.index_mut().as_mut().filter(|s| **s >= i) {
            *s += 1;
        }
        l.item_inserted(i);
        i
    } else {
        l.raw_mut().push(text.to_string());
        l.raw().len() - 1
    }
}

/// The selected item, if any (multi-select list boxes: the caret).
pub fn selected<L: Items>(l: &L) -> Option<usize> {
    Items::index(l)
}

/// A combo box with an edit, not a drop-down list only.
pub fn is_editable(cb: &ComboBox) -> bool {
    cb.style != ComboStyle::DropDownList
}

/// Selects an item of a list box. Returns whether it changed.
pub fn set_selected<L: Items>(l: &mut L, index: Option<usize>) -> bool {
    if l.index() == index {
        return false;
    }
    *l.index_mut() = index;
    true
}

/// Selects an item of a combo box; one with an edit also takes the item's text. Returns
/// whether the selection or the text changed.
pub fn set_combo_index(cb: &mut ComboBox, index: Option<usize>) -> bool {
    let mut changed = set_selected(cb, index);
    if is_editable(cb)
        && let Some(text) = index.and_then(|i| items(cb).get(i)).filter(|t| **t != cb.text)
    {
        cb.text = text.clone();
        changed = true;
    }
    changed
}

/// The program sets the text of a combo box (`WM_SETTEXT`): a text other than the one it has
/// starts the editing anew, and with an edit the item of that text is the selected one.
pub fn set_combo_text(cb: &mut ComboBox, text: &str) {
    if cb.text == text {
        return;
    }
    cb.text = text.to_string();
    cb.edit.reset();
    if is_editable(cb) {
        combo::index_from_text(cb);
    }
}

/// Replaces the items of a combo box the user may be working with: its edit stays as it is, the
/// selected item and the one highlighted in the open list stay the same ones where they still
/// are. Returns whether the items changed.
pub fn update_items<S: AsRef<str>>(cb: &mut ComboBox, new: &[S]) -> bool {
    let old = cb.items.clone();
    set_items(cb, new);
    if cb.items == old {
        return false;
    }
    let moved = |i: Option<usize>| {
        let text = old.get(i?)?;
        cb.items.iter().position(|s| s == text)
    };
    let (selected, hot) = (moved(cb.selected), moved(cb.list.drop_hot));
    // the first item shown stays on top, so that the list does not move under the mouse
    let top = moved(Some(cb.list.drop_top)).unwrap_or(cb.list.drop_top);
    cb.selected = selected;
    cb.list.drop_hot = hot;
    cb.list.drop_top = top.min(cb.items.len().saturating_sub(page(cb, &cb.list)));
    true
}

/// Items a combo box's open list shows before it scrolls.
pub fn drop_count(cb: &ComboBox) -> usize {
    if cb.drop_count > 0 { cb.drop_count } else { DROP_DOWN_COUNT }
}

/// Items the open list shows at once: `drop_count`, or as many as fit the window.
fn page(cb: &ComboBox, st: &ComboState) -> usize {
    st.page.map_or(drop_count(cb), |n| n.min(drop_count(cb)))
}

// --- shared list logic ---

/// The item a navigation key moves to (Win32 list box rules: Page Up/Down go to the first or
/// last visible item first, then a page further). `None` for other keys or an empty list.
fn navigate(key: Key, cur: Option<usize>, count: usize, top: usize, page: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count - 1;
    let step = page.saturating_sub(1).max(1);
    Some(match key {
        Key::Up => cur.map_or(0, |c| c.saturating_sub(1)),
        Key::Down => cur.map_or(0, |c| (c + 1).min(last)),
        Key::Home => 0,
        Key::End => last,
        Key::PageUp => {
            let c = cur.unwrap_or(0);
            if c != top { top.min(last) } else { c.saturating_sub(step) }
        }
        Key::PageDown => {
            let c = cur.unwrap_or(0);
            let bottom = (top + page.max(1) - 1).min(last);
            if c != bottom { bottom } else { (c + step).min(last) }
        }
        _ => return None,
    })
}

/// The first visible item that shows `index` with `page` items visible.
fn scroll_into_view(top: usize, index: usize, page: usize) -> usize {
    if index < top {
        index
    } else if index >= top + page.max(1) {
        index + 1 - page.max(1)
    } else {
        top
    }
}

/// Applies a scroll bar action to a position; returns whether it changed.
fn apply(pos: &mut usize, range: &Range, s: Scroll, page_step: i32) -> bool {
    let new = s.apply(range, page_step).max(0) as usize;
    std::mem::replace(pos, new) != new
}

fn apply_x(pos: &mut i32, range: &Range, s: Scroll, page_step: i32) -> bool {
    let new = s.apply(range, page_step);
    std::mem::replace(pos, new) != new
}

fn inside(r: Option<Rect>, x: i32, y: i32) -> Option<Rect> {
    r.filter(|r| r.contains(x, y))
}

/// Incremental search (typing in a list): the item whose text starts with the letters typed
/// within `timeout`, from `cur` on; a letter typed again and again steps through the items
/// starting with it.
fn search<'a>(
    st: &mut Search,
    labels: impl Iterator<Item = &'a str>,
    cur: Option<usize>,
    text: &str,
    timeout: Duration,
) -> Option<usize> {
    let text: String =
        text.chars().filter(|c| !c.is_control()).flat_map(char::to_lowercase).collect();
    if text.is_empty() {
        return None;
    }
    let now = Instant::now();
    if st.at.is_none_or(|t| now.duration_since(t) > timeout) {
        st.text.clear();
    }
    st.at = Some(now);
    st.text.push_str(&text);
    let labels: Vec<String> = labels.map(str::to_lowercase).collect();
    let n = labels.len();
    if n == 0 {
        return None;
    }
    let first = st.text.chars().next()?;
    let repeated = st.text.chars().all(|c| c == first);
    // a new search or the same letter again: from the item after the current one
    let (prefix, start) = if repeated {
        (first.to_string(), cur.map_or(0, |c| c + 1))
    } else {
        (st.text.clone(), cur.unwrap_or(0))
    };
    (0..n).map(|k| (start + k) % n).find(|&i| labels[i].starts_with(&prefix))
}

/// How a click or key changes the selection of a multi-select list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sel {
    /// Only this item.
    Only,
    /// This item toggles (Ctrl+click, `LBS_MULTIPLESEL` click).
    Toggle,
    /// From the anchor to this item; `true` keeps the other selected items (Ctrl+Shift).
    Range(bool),
    /// The caret moves, the selection stays (Ctrl+arrows, `LBS_MULTIPLESEL` arrows).
    Caret,
}

/// The selection change of a click (`click`) or navigation key on a list.
fn selection_mode(multi: bool, extended: bool, mods: Mods, click: bool) -> Sel {
    if !multi {
        return if !click && mods.ctrl { Sel::Caret } else { Sel::Only };
    }
    if !extended {
        return if click { Sel::Toggle } else { Sel::Caret };
    }
    match (mods.shift, mods.ctrl) {
        (true, keep) => Sel::Range(keep),
        (false, true) if click => Sel::Toggle,
        (false, true) => Sel::Caret,
        _ => Sel::Only,
    }
}

/// Space on a multi-select list: `LBS_MULTIPLESEL` toggles; extended: Ctrl+Space toggles,
/// Shift+Space selects from the anchor, Space selects the caret's item only.
fn space_mode(extended: bool, mods: Mods) -> Sel {
    match (extended, mods.shift, mods.ctrl) {
        (false, _, _) => Sel::Toggle,
        (true, true, keep) => Sel::Range(keep),
        (true, false, true) => Sel::Toggle,
        _ => Sel::Only,
    }
}

/// Applies `sel` at item `i` to a set of selected items; returns whether it changed.
fn select_in(
    set: &mut BTreeSet<usize>,
    anchor: &mut Option<usize>,
    caret: Option<usize>,
    i: usize,
    sel: Sel,
) -> bool {
    let before = set.clone();
    match sel {
        Sel::Only => {
            set.clear();
            set.insert(i);
            *anchor = Some(i);
        }
        Sel::Toggle => {
            if !set.remove(&i) {
                set.insert(i);
            }
            *anchor = Some(i);
        }
        Sel::Range(keep) => {
            let a = anchor.or(caret).unwrap_or(i);
            *anchor = Some(a);
            if !keep {
                set.clear();
            }
            set.extend(a.min(i)..=a.max(i));
        }
        Sel::Caret => {}
    }
    *set != before
}

/// The focus rectangle: a dotted frame that inverts the pixels under it.
fn focus_rect(bmp: &mut Bitmap, r: Rect) {
    let mut dot = |x: i32, y: i32| bmp.invert_rect(Rect::new(x, y, 1, 1));
    for x in (r.x..r.right()).step_by(2) {
        dot(x, r.y);
        if r.h > 1 {
            dot(x, r.bottom() - 1);
        }
    }
    // the corners are done
    for y in (r.y + 2..r.bottom() - 1).step_by(2) {
        dot(r.x, y);
        if r.w > 1 {
            dot(r.right() - 1, y);
        }
    }
}

/// Items of one line each in an area, with a vertical bar if they do not fit.
#[derive(Debug, Clone, Copy)]
struct ItemList {
    content: Rect,
    bar: Option<Rect>,
    ih: i32,
    count: usize,
}

impl ItemList {
    fn new(area: Rect, count: usize, ih: i32) -> Self {
        let ih = ih.max(1);
        let fits = (area.h / ih).max(0) as usize;
        let (content, bar, _, _) = scrollbar::split(area, count > fits, false);
        ItemList { content, bar, ih, count }
    }

    /// Whole items visible (at least 1).
    fn page(&self) -> usize {
        (self.content.h / self.ih).max(1) as usize
    }

    fn range(&self, top: usize) -> Range {
        Range::lines(self.count, self.page(), top)
    }

    /// The items on screen, the last one perhaps in part, and where they are.
    fn shown(&self, top: usize) -> Vec<(usize, Rect)> {
        let top = self.clamp_top(top);
        let c = self.content;
        (top..self.count)
            .map(|i| (i, Rect::new(c.x, c.y + (i - top) as i32 * self.ih, c.w, self.ih)))
            .take_while(|(_, r)| r.y < c.bottom())
            .collect()
    }

    fn clamp_top(&self, top: usize) -> usize {
        self.range(0).clamp(top as i32).max(0) as usize
    }

    /// The item at `y` (`None` above or below the items).
    fn item_at(&self, top: usize, y: i32) -> Option<usize> {
        if y < self.content.y {
            return None;
        }
        let i = top + ((y - self.content.y) / self.ih) as usize;
        (i < self.count).then_some(i)
    }

    /// Scroll bar action on `top`; returns whether it moved.
    fn scroll(&self, top: &mut usize, s: Scroll) -> bool {
        apply(top, &self.range(*top), s, self.page() as i32 - 1)
    }
}
