//! Combo boxes: the drop-down list (position, painting, mouse, wheel and keys) and the edit of
//! `ComboStyle::DropDown` (keys, typed text with auto-complete, selecting with the mouse).

use portable::time::Instant;

use super::ComboBox;
use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::edit;
use crate::font::Face;
use crate::input::{Key, Mods, MouseButton};
use crate::props::Ui;
use crate::scrollbar::{self, ScrollBar};

use super::{
    COMBO_SEARCH_TIMEOUT, ComboState, ItemList, Press, Response, WHEEL_LINES, inside, is_editable,
    items, navigate, page, scroll_into_view, selected, set_combo_index,
};

pub(super) const DROPDOWN_FRAME: Rgb = Rgb::hex(0x646464);

/// Where the drop-down list of a combo box at `combo` appears (in the coordinates of
/// `bounds`, the area it may cover, e.g. the form's client area): below the combo box with its
/// width, up to `drop_count` items high; above it if it does not fit below and there is more
/// room above. Where it does not fit either way it is as many items high as do (at least one),
/// the rest by its scroll bar.
pub fn dropdown_rect(
    combo: Rect,
    count: usize,
    drop_count: usize,
    face: &Face,
    bounds: Rect,
) -> Rect {
    let full = dropdown_height(count, drop_count, face);
    let below = bounds.bottom() - combo.bottom();
    let above = combo.y - bounds.y;
    let up = full > below && above > below;
    let room = if up { above } else { below };
    let h = if full > room {
        let fit = (room - 2) / face.height().max(1);
        dropdown_height(count, fit.max(1) as usize, face)
    } else {
        full
    };
    let y = if up { combo.y - h } else { combo.bottom() };
    let x = combo.x.min(bounds.right() - combo.w).max(bounds.x);
    Rect::new(x, y, combo.w, h)
}

/// The height of the drop-down list: `count` items, at most `drop_count`, at least one, and
/// the frame.
fn dropdown_height(count: usize, drop_count: usize, face: &Face) -> i32 {
    count.min(drop_count.max(1)).max(1) as i32 * face.height().max(1) + 2
}

fn dropdown_list(rect: Rect, count: usize, face: &Face) -> ItemList {
    ItemList::new(rect.inflate(-1, -1), count, face.height())
}

/// The items on screen of the open list at `rect` and where they are.
pub fn dropdown_shown(cb: &ComboBox, rect: Rect, face: &Face) -> Vec<(usize, Rect)> {
    dropdown_list(rect, items(cb).len(), face).shown(cb.list.drop_top)
}

/// Tells the open list the place it got (`rect` from `dropdown_rect`): the items it shows
/// are what a page is, and the highlighted one is among them.
pub fn dropdown_fit(cb: &ComboBox, st: &mut ComboState, rect: Rect, face: &Face) -> Response {
    let page = dropdown_list(rect, items(cb).len(), face).page();
    if st.page == Some(page) {
        return Response::default();
    }
    st.page = Some(page);
    let top = st.drop_hot.map_or(st.drop_top, |i| scroll_into_view(st.drop_top, i, page));
    Response::repaint(std::mem::replace(&mut st.drop_top, top) != top)
}

/// Paints the open drop-down list into `rect` (from `dropdown_rect`): white, a frame of one
/// physical pixel, the items from `st.drop_top` with the highlighted one (`st.drop_hot`), a
/// vertical bar if not all items fit. Paint it after everything else.
pub fn paint_dropdown(bmp: &mut Bitmap, rect: Rect, cb: &ComboBox, st: &ComboState, face: &Face) {
    let texts = items(cb);
    bmp.fill_rect(rect, color::WINDOW);
    let Rect { x, y, w, h } = bmp.px_rect(rect);
    for edge in [
        Rect::new(x, y, w, 1),
        Rect::new(x, y + h - 1, w, 1),
        Rect::new(x, y, 1, h),
        Rect::new(x + w - 1, y, 1, h),
    ] {
        bmp.fill_rect_px(edge, DROPDOWN_FRAME);
    }
    let list = dropdown_list(rect, texts.len(), face);
    let top = list.clamp_top(st.drop_top);
    bmp.with_clip(list.content, |b| {
        for (i, text) in texts.iter().enumerate().skip(top) {
            let y = (i - top) as i32 * list.ih;
            if y >= list.content.h {
                break;
            }
            let mut c = color::WINDOW_TEXT;
            if st.drop_hot == Some(i) {
                b.fill_rect(Rect::new(0, y, list.content.w, list.ih), color::HIGHLIGHT);
                c = color::HIGHLIGHT_TEXT;
            }
            face.draw(b, 2, y, text, c);
        }
    });
    if let Some(v) = list.bar {
        scrollbar::paint(bmp, v, true, &list.range(top), &st.vbar, true);
    }
}

/// Opens the drop-down list (`cb.dropped`), the current item highlighted and in view.
pub fn drop_open(cb: &mut ComboBox, st: &mut ComboState) -> Response {
    if cb.dropped {
        return Response::default();
    }
    cb.dropped = true;
    st.page = None;
    st.drop_top = 0;
    highlight(cb, st, selected(cb));
    st.vbar = ScrollBar::default();
    Response::repaint(true)
}

/// Highlights item `i` of the open list and scrolls it into view.
fn highlight(cb: &ComboBox, st: &mut ComboState, i: Option<usize>) {
    st.drop_hot = i;
    if let Some(i) = i {
        st.drop_top = scroll_into_view(st.drop_top, i, page(cb, st));
    }
}

/// The edit of a combo box shows a new item: all its text selected (`CBN_SELCHANGE`).
fn select_edit_text(cb: &mut ComboBox) {
    if is_editable(cb) {
        cb.edit.select_all(&cb.text);
        cb.edit.scroll_x = 0;
    }
}

/// Closes the drop-down list; with `accept` the highlighted item becomes the selection.
pub fn drop_close(cb: &mut ComboBox, st: &mut ComboState, accept: bool) -> Response {
    if !cb.dropped {
        return Response::default();
    }
    cb.dropped = false;
    st.vbar = ScrollBar::default();
    let changed = accept && st.drop_hot.is_some() && set_combo_index(cb, st.drop_hot);
    if changed {
        select_edit_text(cb);
    }
    Response { repaint: true, changed, ..Response::default() }
}

/// A mouse button down on the combo box itself: the left button opens or closes the list.
pub fn combo_mouse_down(cb: &mut ComboBox, st: &mut ComboState, button: MouseButton) -> Response {
    if button != MouseButton::Left {
        return Response::default();
    }
    if cb.dropped { drop_close(cb, st, false) } else { drop_open(cb, st) }
}

/// A mouse button down while the list is open, at (`x`, `y`) in the coordinates of `rect`: on
/// the list it highlights the item or works the bar; outside it closes the list without a
/// change (a click on the combo box itself then goes nowhere else).
pub fn dropdown_mouse_down(
    cb: &mut ComboBox,
    st: &mut ComboState,
    rect: Rect,
    face: &Face,
    x: i32,
    y: i32,
) -> Response {
    if inside(Some(rect), x, y).is_none() {
        return drop_close(cb, st, false);
    }
    let list = dropdown_list(rect, items(cb).len(), face);
    st.drop_top = list.clamp_top(st.drop_top);
    if let Some(b) = inside(list.bar, x, y) {
        let o = st.vbar.mouse_down(b, true, &list.range(st.drop_top), x, y);
        let moved = o.scroll.is_some_and(|s| list.scroll(&mut st.drop_top, s));
        return Response::repaint(o.repaint | moved);
    }
    match list.item_at(st.drop_top, y) {
        Some(i) => Response::repaint(st.drop_hot.replace(i) != Some(i)),
        None => Response::default(),
    }
}

/// The mouse moved over the open list (or anywhere while its bar is captured): the item under
/// it is highlighted.
pub fn dropdown_mouse_move(
    cb: &ComboBox,
    st: &mut ComboState,
    rect: Rect,
    face: &Face,
    x: i32,
    y: i32,
) -> Response {
    let list = dropdown_list(rect, items(cb).len(), face);
    st.drop_top = list.clamp_top(st.drop_top);
    let mut out = Response::default();
    if let Some(b) = list.bar {
        let o = st.vbar.mouse_move(b, true, &list.range(st.drop_top), x, y);
        out.repaint |= o.repaint | o.scroll.is_some_and(|s| list.scroll(&mut st.drop_top, s));
    }
    if !st.vbar.captured()
        && inside(Some(list.content), x, y).is_some()
        && let Some(i) = list.item_at(st.drop_top, y)
    {
        out.repaint |= st.drop_hot.replace(i) != Some(i);
    }
    out
}

/// A mouse button up while the list is open: on an item, selects it and closes the list.
pub fn dropdown_mouse_up(
    cb: &mut ComboBox,
    st: &mut ComboState,
    rect: Rect,
    face: &Face,
    x: i32,
    y: i32,
    button: MouseButton,
) -> Response {
    if button != MouseButton::Left {
        return Response::default();
    }
    if st.vbar.captured() {
        return Response::repaint(st.vbar.mouse_up());
    }
    let list = dropdown_list(rect, items(cb).len(), face);
    if inside(Some(list.content), x, y).is_none() {
        return Response::default();
    }
    match list.item_at(st.drop_top, y) {
        Some(i) => {
            st.drop_hot = Some(i);
            drop_close(cb, st, true)
        }
        None => Response::default(),
    }
}

/// Auto-repeat of the list's bar while the button is held (call from a timer).
pub fn dropdown_repeat(
    now: Instant,
    cb: &ComboBox,
    st: &mut ComboState,
    rect: Rect,
    face: &Face,
    x: i32,
    y: i32,
) -> Response {
    let list = dropdown_list(rect, items(cb).len(), face);
    let Some(b) = list.bar else { return Response::default() };
    let s = st.vbar.repeat(now, b, true, &list.range(st.drop_top), x, y);
    Response::repaint(s.is_some_and(|s| list.scroll(&mut st.drop_top, s)))
}

/// The mouse wheel in lines (> 0 up, `WHEEL_LINES` a notch): the open list scrolls by them; on
/// the closed combo box the lines add up to notches (a touchpad gives one or two lines at a
/// time), each moving the selection one item.
pub fn combo_wheel_lines(
    cb: &mut ComboBox,
    st: &mut ComboState,
    face: &Face,
    lines: i32,
) -> Response {
    let count = items(cb).len();
    if cb.dropped {
        st.wheel_rest = 0;
        // where the list is does not matter for how far it scrolls, only its height
        let h = dropdown_height(count, page(cb, st), face);
        let list = dropdown_list(Rect::new(0, 0, 0, h), count, face);
        let top = list.clamp_top((st.drop_top as i32).saturating_sub(lines).max(0) as usize);
        return Response::repaint(std::mem::replace(&mut st.drop_top, top) != top);
    }
    // a turn the other way starts anew
    if (st.wheel_rest < 0 && lines > 0) || (st.wheel_rest > 0 && lines < 0) {
        st.wheel_rest = 0;
    }
    st.wheel_rest = st.wheel_rest.saturating_add(lines);
    let notches = st.wheel_rest / WHEEL_LINES;
    st.wheel_rest -= notches * WHEEL_LINES;
    if count == 0 || notches == 0 {
        return Response::default();
    }
    let cur = selected(cb).map_or(-1, |i| i as i32);
    let i = (cur - notches).clamp(0, count as i32 - 1) as usize;
    let changed = set_combo_index(cb, Some(i));
    if changed {
        select_edit_text(cb);
    }
    Response::changed(changed)
}

/// Keys of a combo box: Alt+Down, Alt+Up and F4 open or close the list (closing takes the
/// highlighted item); Up, Down, Page Up, Page Down (and Home, End, which otherwise belong to
/// the edit, for `ComboStyle::DropDownList`) move the selection when closed, the highlight
/// when open; Enter takes the highlighted item and closes, Escape closes.
pub fn combo_key_down(cb: &mut ComboBox, st: &mut ComboState, key: Key, mods: Mods) -> Response {
    let count = items(cb).len();
    let page = page(cb, st);
    if (mods.alt && matches!(key, Key::Down | Key::Up)) || (key == Key::F(4) && !mods.alt) {
        return if cb.dropped { drop_close(cb, st, true) } else { drop_open(cb, st) };
    }
    if mods.alt {
        return Response::default();
    }
    if cb.dropped {
        match key {
            Key::Enter => return drop_close(cb, st, true),
            Key::Escape => return drop_close(cb, st, false),
            _ => {}
        }
        let Some(i) = navigate(key, st.drop_hot, count, st.drop_top, page.min(count)) else {
            return Response::default();
        };
        highlight(cb, st, Some(i));
        return Response::repaint(true);
    }
    if is_editable(cb) && matches!(key, Key::Home | Key::End) {
        return Response::default();
    }
    // closed: a page is the drop-down list's, counted from the selection
    let cur = selected(cb);
    let Some(i) = navigate(key, cur, count, cur.unwrap_or(0), page) else {
        return Response::default();
    };
    let changed = set_combo_index(cb, Some(i));
    if changed {
        select_edit_text(cb);
    }
    Response::changed(changed)
}

// --- combo box edit (`ComboStyle::DropDown`) ---

/// The text area of a combo box's edit in `r` (the combo box's rectangle): the edit area
/// without the arrow button, as `theme::combobox` paints the text.
pub fn combo_edit_area(r: Rect) -> Rect {
    let area = edit::text_area(r.w, r.h).offset(r.x, r.y);
    Rect::new(area.x, area.y, area.w - crate::theme::COMBO_BUTTON + 2, area.h)
}

/// The options of a combo box's edit (`max_length`, `char_case`).
fn combo_options(cb: &ComboBox) -> edit::Options {
    cb.options()
}

/// Runs `f` on the edit of a combo box; returns its result and whether the text changed.
fn with_combo_edit<T>(
    cb: &mut ComboBox,
    face: &Face,
    r: Rect,
    f: impl FnOnce(&mut edit::Editor) -> T,
) -> (T, bool) {
    let opts = combo_options(cb);
    let mut text = cb.text.clone();
    let old = text.clone();
    let out = f(&mut edit::Editor {
        text: &mut text,
        state: &mut cb.edit,
        opts: &opts,
        measure: face,
        area: combo_edit_area(r),
        cache: None,
    });
    let changed = text != old;
    if changed {
        cb.text = text;
    }
    (out, changed)
}

/// After the text changed: `selected` is the item with that text, else `None`.
pub(super) fn index_from_text(cb: &mut ComboBox) {
    let text = cb.text.as_str().to_lowercase();
    let index = items(cb).iter().position(|s| s.to_lowercase() == text);
    cb.selected = index;
}

/// After the user changed the text: the selection goes with it, and in the open list the
/// highlight, or Enter would put the item highlighted before in place of what was typed.
fn text_changed(cb: &mut ComboBox, st: &mut ComboState) {
    index_from_text(cb);
    if cb.dropped {
        highlight(cb, st, selected(cb));
    }
}

fn edit_response(r: edit::Response, changed: bool) -> Response {
    Response { repaint: r.handled || r.repaint || changed, changed, ..Response::default() }
}

/// Keys of a combo box with its edit (all styles; `DropDownList` has no edit): the list keys
/// of `combo_key_down` first, then the edit's (caret, selection, deleting, clipboard).
pub fn combo_text_key(
    cb: &mut ComboBox,
    st: &mut ComboState,
    r: Rect,
    face: &Face,
    key: Key,
    mods: Mods,
    clip: &mut dyn edit::Clipboard,
) -> Response {
    let out = combo_key_down(cb, st, key, mods);
    if out.repaint
        || out.changed
        || !is_editable(cb)
        || matches!(key, Key::Enter | Key::Escape | Key::Tab)
    {
        return out;
    }
    let (resp, changed) = with_combo_edit(cb, face, r, |ed| ed.key(key, mods, clip));
    if changed {
        text_changed(cb, st);
    }
    edit_response(resp, changed)
}

/// Text typed into a combo box. With an edit and `auto_complete` (default), text typed at the end
/// (also in place of a selection that reaches it) is completed with what is before it to the
/// first item starting with it, the completed part selected; else the edit takes the text.
/// `DropDownList` selects the item
/// starting with the letters typed within half a second, else the next one starting with the
/// letter.
pub fn combo_text_input(
    cb: &mut ComboBox,
    st: &mut ComboState,
    r: Rect,
    face: &Face,
    text: &str,
) -> Response {
    let typed: String = text.chars().filter(|c| !c.is_control()).collect();
    if typed.is_empty() {
        return Response::default();
    }
    let auto = cb.auto_complete;
    if !is_editable(cb) {
        let labels = items(cb);
        let found = if auto {
            // the letters typed so far, from the first item; else Windows' next item
            let now = Instant::now();
            if st.search.at.is_none_or(|t| now.duration_since(t) >= COMBO_SEARCH_TIMEOUT) {
                st.search.text.clear();
            }
            st.search.at = Some(now);
            st.search.text.push_str(&typed.to_lowercase());
            let prefix = st.search.text.clone();
            labels.iter().position(|s| s.to_lowercase().starts_with(&prefix))
        } else {
            None
        };
        let found = found.or_else(|| {
            let first = typed.chars().next()?.to_lowercase().to_string();
            let n = labels.len();
            let start = selected(cb).map_or(0, |i| i + 1);
            (0..n).map(|k| (start + k) % n).find(|&i| labels[i].to_lowercase().starts_with(&first))
        });
        let Some(i) = found else { return Response::default() };
        if cb.dropped {
            highlight(cb, st, Some(i));
            return Response::repaint(true);
        }
        return Response::changed(set_combo_index(cb, Some(i)));
    }
    let (a, b) = cb.edit.selection();
    if auto && b >= cb.text.chars().count() {
        let filter: String = cb.text.chars().take(a).collect::<String>() + &typed;
        let lower = filter.to_lowercase();
        let found = items(cb).iter().position(|s| s.to_lowercase().starts_with(&lower));
        if let Some(i) = found {
            let item = items(cb)[i].to_string();
            let len = filter.chars().count();
            let completed: String = filter.clone() + &item.chars().skip(len).collect::<String>();
            let (_, changed) = with_combo_edit(cb, face, r, |ed| {
                ed.state.anchor = 0;
                ed.state.caret = ed.text.chars().count();
                ed.input(&completed);
                ed.state.anchor = len.min(ed.state.caret);
            });
            let index_changed = selected(cb) != Some(i);
            cb.selected = Some(i);
            if cb.dropped {
                highlight(cb, st, Some(i));
            }
            return Response::changed(changed || index_changed);
        }
    }
    let (resp, changed) = with_combo_edit(cb, face, r, |ed| ed.input(&typed));
    if changed {
        text_changed(cb, st);
    }
    edit_response(resp, changed)
}

/// A mouse button down on a combo box: the left button in the edit of `DropDown` places the
/// caret or selects (double click: a word); elsewhere it opens or closes the list.
pub fn combo_press(
    cb: &mut ComboBox,
    st: &mut ComboState,
    r: Rect,
    face: &Face,
    press: Press,
) -> Response {
    let Press { x, y, button, mods, clicks } = press;
    if is_editable(cb) && inside(Some(combo_edit_area(r)), x, y).is_some() {
        if button != MouseButton::Left {
            return Response::default();
        }
        let (resp, _) = with_combo_edit(cb, face, r, |ed| ed.mouse_down(x, y, mods.shift, clicks));
        return edit_response(resp, false);
    }
    combo_mouse_down(cb, st, button)
}

/// The mouse moved over a combo box or while it has the mouse: selects in the edit while the
/// left button is down there.
pub fn combo_drag(cb: &mut ComboBox, r: Rect, face: &Face, x: i32, y: i32) -> Response {
    if !cb.edit.dragging() {
        return Response::default();
    }
    let (resp, _) = with_combo_edit(cb, face, r, |ed| ed.mouse_move(x, y));
    edit_response(resp, false)
}

/// Timer while selecting in the edit with the mouse outside it: scrolls on.
pub fn combo_drag_tick(cb: &mut ComboBox, r: Rect, face: &Face) -> Response {
    if !cb.edit.dragging() {
        return Response::default();
    }
    let (resp, _) = with_combo_edit(cb, face, r, |ed| ed.drag_tick());
    // a repaint only when the selection scrolled on
    Response { repaint: resp.repaint, ..Response::default() }
}

/// A mouse button up on a combo box: ends selecting in the edit.
pub fn combo_release(cb: &mut ComboBox, r: Rect, face: &Face, button: MouseButton) -> Response {
    if button != MouseButton::Left || !cb.edit.dragging() {
        return Response::default();
    }
    let (resp, _) = with_combo_edit(cb, face, r, |ed| ed.mouse_up());
    edit_response(resp, false)
}

/// The caret of a combo box's edit in `r` (the combo box's rectangle).
pub fn combo_caret_rect(cb: &ComboBox, r: Rect, face: &Face) -> Rect {
    edit::caret_rect(&cb.text, &cb.edit, &combo_options(cb), face, combo_edit_area(r))
}

/// The text of a combo box's edit where it is shown in `r`.
pub fn combo_text_at(cb: &ComboBox, r: Rect, face: &Face) -> edit::TextAt {
    edit::text_at(&cb.text, &cb.edit, &combo_options(cb), face, combo_edit_area(r))
}

/// Paints the text of a combo box's edit (`DropDown`) with selection and caret over what
/// `theme::combobox` painted with an empty text into `r`. Without focus and selection it looks
/// as `theme::combobox` with the text. `fg` as `theme::text_color` gives it.
pub fn paint_combo_text(bmp: &mut Bitmap, r: Rect, cb: &ComboBox, ui: &Ui, face: &Face, fg: Rgb) {
    let opts = combo_options(cb);
    let text = cb.text.as_str();
    let look = edit::Look { fg, focused: ui.focused, caret_visible: ui.caret_on };
    edit::paint(bmp, face, combo_edit_area(r), text, &cb.edit, &opts, look);
}
