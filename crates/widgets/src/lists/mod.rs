//! List controls: list boxes, list views in report style (optionally with four check states)
//! and combo boxes (their drop-down list and edit): painting, mouse and keyboard.
//!
//! Items, `selected` and text of list and combo boxes are in their `ListBox` or `ComboBox`;
//! scroll positions are in `Ui` (`top`, `scroll_x`,
//! `dropped`), the edit of a combo box in `Ui::edit`. What is neither, the rows of a list view
//! (filled at run time), the selection of multi-select lists, column widths changed by the user,
//! the typed search and the mouse state of scroll bars, headers and drop-down lists, is in
//! `ListState`. Positions are in the control's own coordinates (its top left corner at 0, 0),
//! the drop-down list's in the coordinates its rectangle is given in.
//!
//! The functions return a `Response`; `changed` means the selection, a check state or the text
//! changed (`Event::Change`).
//!
//! With `sorted` the items are read in sorted order (as `LBS_SORT`/`CBS_SORT` keep them);
//! `selected` counts in that order. `add_item` returns where an item went.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::bitmap::{Bitmap, Rect};
use crate::color::Rgb;
use crate::font::Face;
use crate::input::{Key, Mods};
use crate::scrollbar::{self, Range, Scroll, ScrollBar};
use crate::widget::{ComboBox, ComboStyle, Items};

mod combo;
mod listbox;
mod listview;
#[cfg(test)]
mod tests;

pub use combo::{
    combo_drag, combo_drag_tick, combo_edit_area, combo_key_down, combo_mouse_down, combo_press,
    combo_release, combo_text_input, combo_text_key, combo_wheel, drop_close, drop_open,
    dropdown_mouse_down, dropdown_mouse_move, dropdown_mouse_up, dropdown_rect, dropdown_repeat,
    paint_combo_text, paint_dropdown,
};
pub use listbox::{
    listbox_key, listbox_key_down, listbox_mouse_down, listbox_mouse_move, listbox_mouse_up,
    listbox_press, listbox_repeat, listbox_selected, listbox_text, listbox_wheel, paint_listbox,
};
pub use listview::{
    columns, listview_key_down, listview_label_at, listview_mouse_down, listview_mouse_move,
    listview_mouse_up, listview_press, listview_repeat, listview_text, listview_wheel,
    paint_listview, select_row, selected_row, selected_rows,
};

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

/// Run-time state of list controls beyond their widget and `Ui`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListState {
    pub vbar: ScrollBar,
    pub hbar: ScrollBar,
    /// List views: the rows, filled by the program (selection in `Row::selected`).
    pub rows: Vec<Row>,
    /// List views: the focused row, where the keyboard works.
    pub focus: Option<usize>,
    /// Multi-select list boxes: the selected items; `selected` is the caret.
    pub marked: BTreeSet<usize>,
    /// Multi-select lists: where a Shift selection starts.
    pub anchor: Option<usize>,
    /// List views: column widths changed by dragging a header divider (empty: as declared).
    pub widths: Vec<i32>,
    /// List views: a header column pressed or a divider dragged.
    pub header: Option<HeaderDrag>,
    /// Incremental search: the letters typed so far and when the last one came.
    pub search: String,
    pub search_at: Option<Instant>,
    /// Owner-drawn list boxes: the program's painter of an item (else the default).
    pub painter: Option<ItemPainter>,
    /// Combo boxes: the highlighted item of the open drop-down list (it follows the mouse).
    pub drop_hot: Option<usize>,
    /// Combo boxes: the first visible item of the drop-down list.
    pub drop_top: usize,
}

/// The mouse on a list view's header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderDrag {
    /// A column pressed; `over` while the mouse is still on it (a click when released there).
    Press { col: usize, over: bool },
    /// A divider dragged: the column left of it, the mouse x and the width at the start.
    Size { col: usize, x0: i32, w0: i32 },
}

/// A row of a list view: the caption and the sub-items, one per column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<String>,
    /// The check box: 0 unchecked, 1 checked; with four states also 2 and 3, unchecked and
    /// checked taken from elsewhere (drawn grey).
    pub state: u8,
    /// With `allow_grayed`, a click on a checked item goes to 2 if this is 0, else to 3.
    pub data: usize,
    pub selected: bool,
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

/// A `PaintItem` kept in `ListState`.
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
}

impl Response {
    fn repaint(repaint: bool) -> Self {
        Response { repaint, ..Response::default() }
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
    }
}

// --- items ---

/// The sort key of an item: case-insensitive, as sorted list boxes compare.
fn sort_key(s: &str) -> String {
    s.to_lowercase()
}

/// The items of a list or combo box in the order shown (sorted if `sorted`).
fn items<L: Items>(l: &L) -> Vec<&str> {
    let mut v: Vec<&str> = l.raw().iter().map(String::as_str).collect();
    if l.sorted() {
        v.sort_by_cached_key(|s| sort_key(s));
    }
    v
}

/// The items of a list or combo box in the order shown.
pub fn list_items<L: Items>(l: &L) -> Vec<String> {
    items(l).into_iter().map(String::from).collect()
}

/// Appends an item; a sorted list inserts it in order. Returns its index.
pub fn add_item<L: Items>(l: &mut L, text: &str) -> usize {
    if l.sorted() {
        let key = sort_key(text);
        let mut shown: Vec<String> = list_items(l);
        let i = shown.partition_point(|s| sort_key(s) <= key);
        shown.insert(i, text.to_string());
        *l.raw_mut() = shown;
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
/// whether it changed.
pub fn set_combo_index(cb: &mut ComboBox, index: Option<usize>) -> bool {
    if !set_selected(cb, index) {
        return false;
    }
    if is_editable(cb)
        && let Some(text) = index.and_then(|i| items(cb).get(i).map(|s| s.to_string()))
    {
        cb.text = text;
    }
    true
}

/// Items a combo box's open list shows before it scrolls.
pub fn drop_count(cb: &ComboBox) -> usize {
    if cb.drop_count > 0 { cb.drop_count } else { DROP_DOWN_COUNT }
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
    r.filter(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom())
}

/// Incremental search (typing in a list): the item whose text starts with the letters typed
/// within `timeout`, from `cur` on; a letter typed again and again steps through the items
/// starting with it.
fn search<'a>(
    st: &mut ListState,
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
    if st.search_at.is_none_or(|t| now.duration_since(t) > timeout) {
        st.search.clear();
    }
    st.search_at = Some(now);
    st.search.push_str(&text);
    let labels: Vec<String> = labels.map(str::to_lowercase).collect();
    let n = labels.len();
    if n == 0 {
        return None;
    }
    let first = st.search.chars().next()?;
    let repeated = st.search.chars().all(|c| c == first);
    // a new search or the same letter again: from the item after the current one
    let (prefix, start) = if repeated {
        (first.to_string(), cur.map_or(0, |c| c + 1))
    } else {
        (st.search.clone(), cur.unwrap_or(0))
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
    let mut dot = |x: i32, y: i32| {
        if let Some(c) = bmp.get(x, y) {
            bmp.set(x, y, Rgb::new(255 - c.r(), 255 - c.g(), 255 - c.b()));
        }
    };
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

/// The mouse left a list box or list view.
pub fn mouse_leave(st: &mut ListState) -> Response {
    Response::repaint(st.vbar.mouse_leave() | st.hbar.mouse_leave())
}
