//! List boxes: item geometry, painting (owner-drawn items too), selection with the mouse
//! and the keyboard, incremental search.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;
use crate::form::Ui;
use crate::input::{Key, Mods, MouseButton};
use crate::scrollbar;
use crate::theme;
use crate::widget::ListBox;

use super::{
    DEFAULT_ITEM_HEIGHT, ItemList, ItemLook, ListState, PaintItem, Response, SEARCH_TIMEOUT, Sel,
    focus_rect, inside, items, navigate, scroll_into_view, search, select_in, selected,
    selection_mode, set_selected, space_mode,
};

pub(super) fn owner_draw(lb: &ListBox) -> bool {
    lb.owner_draw
}

/// Height of an item: the font's, owner-drawn `item_height`.
pub(super) fn item_height(lb: &ListBox, face: &Face) -> i32 {
    if owner_draw(lb) {
        if lb.item_height > 0 { lb.item_height } else { DEFAULT_ITEM_HEIGHT }
    } else {
        face.height()
    }
}

/// The items of a list box: inside its client edge of 2 px (the border line and one pixel of
/// the background, as Windows 11 draws it).
pub(super) fn listbox_list(lb: &ListBox, r: Rect, face: &Face) -> ItemList {
    ItemList::new(r.inflate(-2, -2), items(lb).len(), item_height(lb, face))
}

/// Whether item `i` of a list box is selected.
fn listbox_is_selected(lb: &ListBox, st: &ListState, i: usize) -> bool {
    if lb.multi_select { st.marked.contains(&i) } else { selected(lb) == Some(i) }
}

/// The selected items of a list box (single-select: `selected`).
pub fn listbox_selected(lb: &ListBox, st: &ListState) -> Vec<usize> {
    let count = items(lb).len();
    if lb.multi_select {
        st.marked.iter().copied().filter(|&i| i < count).collect()
    } else {
        selected(lb).filter(|&i| i < count).into_iter().collect()
    }
}

/// An item without a painter: the text 2 px in, vertically centred.
fn default_item(
    bmp: &mut Bitmap,
    rect: Rect,
    _index: usize,
    text: &str,
    face: &Face,
    look: ItemLook,
) {
    face.draw(bmp, rect.x + 2, rect.y + (rect.h - face.height()) / 2, text, look.fg);
}

/// Paints a list box into `r` (its whole rectangle): frame, items from `ui.top`, the
/// selection (a list box shows it with or without focus), a vertical bar if the items do not
/// fit, and with keyboard cues the focus rectangle on the caret's item. Owner-drawn styles use
/// `item_height` and `st.painter`.
#[allow(clippy::too_many_arguments)]
pub fn paint_listbox(
    bmp: &mut Bitmap,
    r: Rect,
    lb: &ListBox,
    ui: &Ui,
    st: &ListState,
    enabled: bool,
    face: &Face,
    fg: Rgb,
    bg: Rgb,
) {
    let area = theme::list_frame(bmp, r, bg);
    let texts = items(lb);
    let list = ItemList::new(area.inflate(-1, -1), texts.len(), item_height(lb, face));
    let top = list.clamp_top(ui.top);
    let fg = if enabled { fg } else { color::GRAY_TEXT };
    let owner = owner_draw(lb);
    bmp.with_clip(list.content, |b| {
        for (i, s) in texts.iter().enumerate().skip(top) {
            let y = (i - top) as i32 * list.ih;
            if y >= list.content.h {
                break;
            }
            let rect = Rect::new(0, y, list.content.w, list.ih);
            let selected = listbox_is_selected(lb, st, i);
            let look = if selected {
                b.fill_rect(rect, color::HIGHLIGHT);
                ItemLook { selected, enabled, fg: color::HIGHLIGHT_TEXT, bg: color::HIGHLIGHT }
            } else {
                ItemLook { selected, enabled, fg, bg }
            };
            if owner {
                let paint = st.painter.map_or(default_item as PaintItem, |p| p.0);
                b.with_clip(rect, |c| paint(c, Rect::new(0, 0, rect.w, rect.h), i, s, face, look));
            } else {
                face.draw(b, 1, y, s, look.fg);
            }
        }
        if ui.focused && ui.cues {
            // the caret's item; an empty list shows it at the first line
            let caret = selected(lb).filter(|&i| i < texts.len()).unwrap_or(0);
            if caret >= top {
                focus_rect(
                    b,
                    Rect::new(0, (caret - top) as i32 * list.ih, list.content.w, list.ih),
                );
            }
        }
    });
    if let Some(v) = list.bar {
        scrollbar::paint(bmp, v, true, &list.range(top), &st.vbar, enabled);
    }
}

/// Changes the selection at item `i` as `sel` says, makes it the caret (`selected`) and
/// scrolls it into view.
fn listbox_apply(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    list: &ItemList,
    i: usize,
    sel: Sel,
) -> Response {
    let mut out = if lb.multi_select {
        let caret = selected(lb);
        let changed = select_in(&mut st.marked, &mut st.anchor, caret, i, sel);
        let mut out = Response::changed(changed);
        out.repaint |= set_selected(lb, Some(i));
        out
    } else {
        Response::changed(set_selected(lb, Some(i)))
    };
    let top = scroll_into_view(list.clamp_top(ui.top), i, list.page());
    out.repaint |= std::mem::replace(&mut ui.top, top) != top;
    out
}

/// A mouse button down at (`x`, `y`): the left button selects the item under it (and keeps
/// selecting while held: `ui.pressed`) or works the scroll bar. Multi-select list boxes take
/// Ctrl (toggle) and Shift (from the anchor) with `extended_select`, else a click toggles.
/// `clicks` = 2 on an item is a double click (`Response::double_click`).
#[allow(clippy::too_many_arguments)]
pub fn listbox_press(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    x: i32,
    y: i32,
    button: MouseButton,
    mods: Mods,
    clicks: u32,
) -> Response {
    if button != MouseButton::Left {
        return Response::default();
    }
    let list = listbox_list(lb, r, face);
    ui.top = list.clamp_top(ui.top);
    if let Some(b) = inside(list.bar, x, y) {
        let o = st.vbar.mouse_down(b, true, &list.range(ui.top), x, y);
        let moved = o.scroll.is_some_and(|s| list.scroll(&mut ui.top, s));
        return Response::repaint(o.repaint | moved);
    }
    ui.pressed = true;
    match list.item_at(ui.top, y) {
        Some(i) => {
            let sel = selection_mode(lb.multi_select, lb.extended_select, mods, true);
            let mut out = listbox_apply(lb, ui, st, &list, i, sel);
            out.double_click = clicks >= 2;
            out
        }
        None => Response::default(),
    }
}

/// `listbox_press` without modifier keys and as a single click.
#[allow(clippy::too_many_arguments)]
pub fn listbox_mouse_down(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    x: i32,
    y: i32,
    button: MouseButton,
) -> Response {
    listbox_press(lb, ui, st, r, face, x, y, button, Mods::default(), 1)
}

/// The mouse moved: hot tracking of the bar, dragging its thumb, or selecting with the button
/// held (scrolling when above or below the items; call again from a timer while it rests).
/// Extended multi-select lists select from the anchor; `LBS_MULTIPLESEL` only moves the caret.
#[allow(clippy::too_many_arguments)]
pub fn listbox_mouse_move(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    x: i32,
    y: i32,
) -> Response {
    let list = listbox_list(lb, r, face);
    ui.top = list.clamp_top(ui.top);
    let mut out = Response::default();
    if let Some(b) = list.bar {
        let o = st.vbar.mouse_move(b, true, &list.range(ui.top), x, y);
        out.repaint |= o.repaint | o.scroll.is_some_and(|s| list.scroll(&mut ui.top, s));
    }
    if ui.pressed && !st.vbar.captured() && list.count > 0 {
        let c = list.content;
        let i = if y < c.y {
            ui.top.saturating_sub(1)
        } else if y >= c.y + list.page() as i32 * list.ih {
            (ui.top + list.page()).min(list.count - 1)
        } else {
            list.item_at(ui.top, y).unwrap_or(list.count - 1)
        };
        let sel = match (lb.multi_select, lb.extended_select) {
            (false, _) => Sel::Only,
            (true, true) => Sel::Range(false),
            (true, false) => Sel::Caret,
        };
        if selected(lb) != Some(i) {
            out |= listbox_apply(lb, ui, st, &list, i, sel);
        }
    }
    out
}

/// A mouse button up: ends selecting and the scroll bar's capture.
pub fn listbox_mouse_up(ui: &mut Ui, st: &mut ListState, button: MouseButton) -> Response {
    if button != MouseButton::Left {
        return Response::default();
    }
    ui.pressed = false;
    Response::repaint(st.vbar.mouse_up())
}

/// Auto-repeat of the scroll bar while the button is held (call from a timer).
#[allow(clippy::too_many_arguments)]
pub fn listbox_repeat(
    lb: &ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    x: i32,
    y: i32,
) -> Response {
    let list = listbox_list(lb, r, face);
    let Some(b) = list.bar else { return Response::default() };
    let s = st.vbar.repeat(b, true, &list.range(ui.top), x, y);
    Response::repaint(s.is_some_and(|s| list.scroll(&mut ui.top, s)))
}

/// The mouse wheel: `lines` > 0 scrolls up (a notch is `WHEEL_LINES`).
pub fn listbox_wheel(lb: &ListBox, ui: &mut Ui, r: Rect, face: &Face, lines: i32) -> Response {
    let list = listbox_list(lb, r, face);
    let top = list.clamp_top((ui.top as i32 - lines).max(0) as usize);
    Response::repaint(std::mem::replace(&mut ui.top, top) != top)
}

/// Keys of a list box: Up, Down, Home, End, Page Up and Page Down move the caret and the
/// selection (multi-select: Shift selects from the anchor, Ctrl moves only the caret;
/// `LBS_MULTIPLESEL` always only the caret); Space selects in multi-select lists (Ctrl+Space
/// toggles).
#[allow(clippy::too_many_arguments)]
pub fn listbox_key(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    key: Key,
    mods: Mods,
) -> Response {
    if mods.alt {
        return Response::default();
    }
    let list = listbox_list(lb, r, face);
    ui.top = list.clamp_top(ui.top);
    let (multi, extended) = (lb.multi_select, lb.extended_select);
    if key == Key::Space && multi && list.count > 0 {
        let caret = selected(lb).unwrap_or(0).min(list.count - 1);
        return listbox_apply(lb, ui, st, &list, caret, space_mode(extended, mods));
    }
    match navigate(key, selected(lb), list.count, ui.top, list.page()) {
        Some(i) => {
            let mut out =
                listbox_apply(lb, ui, st, &list, i, selection_mode(multi, extended, mods, false));
            // the caret moved: its focus rectangle
            out.repaint = true;
            out
        }
        None => Response::default(),
    }
}

/// `listbox_key` for single-select list boxes (no `ListState`).
pub fn listbox_key_down(
    lb: &mut ListBox,
    ui: &mut Ui,
    r: Rect,
    face: &Face,
    key: Key,
    mods: Mods,
) -> Response {
    listbox_key(lb, ui, &mut ListState::default(), r, face, key, mods)
}

/// Typed text: incremental search, the item found is selected as by the arrow keys.
pub fn listbox_text(
    lb: &mut ListBox,
    ui: &mut Ui,
    st: &mut ListState,
    r: Rect,
    face: &Face,
    text: &str,
) -> Response {
    let found = {
        let labels = items(lb);
        search(st, labels.iter().map(String::as_str), selected(lb), text, SEARCH_TIMEOUT)
    };
    let Some(i) = found else { return Response::default() };
    let list = listbox_list(lb, r, face);
    let sel = selection_mode(lb.multi_select, lb.extended_select, Mods::default(), false);
    let mut out = listbox_apply(lb, ui, st, &list, i, sel);
    out.repaint = true;
    out
}
