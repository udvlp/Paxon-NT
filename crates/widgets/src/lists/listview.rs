//! List views in report style: the column header (clicks, sizing and moving columns), check boxes with
//! up to four states, painting, selection with the mouse and the keyboard.

use portable::time::{Duration, Instant};
use std::collections::BTreeSet;

use super::ListView;
use crate::bitmap::{Bitmap, Rect};
use crate::color;
use crate::font::Face;
use crate::images::Assets;
use crate::input::{Key, Mods, MouseButton};
use crate::scrollbar::{self, Range, Scroll};
use crate::theme::{self, Check, State};

use super::{
    HeaderDrag, ListViewState, Look, Press, Response, Row, RowCheck, RowDrag, SEARCH_TIMEOUT, Sel,
    apply, apply_x, focus_rect, inside, navigate, scroll_into_view, search, select_in,
    selection_mode, space_mode,
};

/// The columns of a list view: caption and width.
pub fn columns(lv: &ListView) -> Vec<(String, i32)> {
    lv.columns.iter().map(|c| (c.caption.clone(), if c.width > 0 { c.width } else { 50 })).collect()
}

/// The smallest and largest width of column `c` (0 = no limit).
fn column_limits(lv: &ListView, c: usize) -> (i32, i32) {
    lv.columns.get(c).map_or((0, 0), |c| (c.min_width.max(0), c.max_width.max(0)))
}

/// Gives the `auto_size` columns the width the others leave of `client` (`TListColumn.AutoSize`),
/// shared evenly, within their limits.
fn auto_size(lv: &ListView, columns: &mut [(String, i32)], client: i32) {
    let auto: Vec<usize> =
        (0..columns.len().min(lv.columns.len())).filter(|&i| lv.columns[i].auto_size).collect();
    if auto.is_empty() {
        return;
    }
    let fixed: i32 =
        columns.iter().enumerate().filter(|(i, _)| !auto.contains(i)).map(|(_, c)| c.1).sum();
    let share = (client - fixed).max(0) / auto.len() as i32;
    for i in auto {
        let (min, max) = column_limits(lv, i);
        let w = if max > 0 { share.min(max) } else { share };
        columns[i].1 = w.max(min);
    }
}

/// Whether the list view shows check boxes (four-state lists always do).
fn has_checks(lv: &ListView) -> bool {
    lv.four_state || lv.checkboxes
}

fn is_report(lv: &ListView) -> bool {
    lv.report
}

/// Width of a state image (check box).
const STATE_IMAGE: i32 = 16;
/// Where the state image, the small image or else the caption's label begins in the first
/// column (comctl32 6, measured): the caption follows 2 px after the images.
const ITEM_INDENT: i32 = 4;
/// How far from a header divider the mouse grabs it.
const DIVIDER_GRIP: i32 = 4;
/// How far the mouse goes with a header or a row pressed until the column or the row moves with it
/// (`SM_CXDRAG`).
const DRAG_START: i32 = 4;
/// How often the list scrolls by a row while one is dragged above or below the rows.
const DRAG_SCROLL: Duration = Duration::from_millis(100);

/// Geometry of a report-style list view.
#[derive(Debug, Clone)]
pub(super) struct Report {
    /// As declared, wherever they are shown.
    columns: Vec<(String, i32)>,
    /// The columns from left to right.
    order: Vec<usize>,
    header_h: i32,
    /// Header and rows: left of the vertical bar, above the horizontal one.
    content: Rect,
    /// The rows' area, below the header.
    pub(super) rows: Rect,
    pub(super) vbar: Option<Rect>,
    pub(super) hbar: Option<Rect>,
    corner: Option<Rect>,
    /// Row height.
    pub(super) rh: i32,
    count: usize,
    total_w: i32,
    checks: bool,
    /// `small_images`: the list, if the program registered it.
    small: Option<std::sync::Arc<crate::images::ImageList>>,
}

impl Report {
    /// `assets`: where `small_images` are looked up.
    pub(super) fn new(
        lv: &ListView,
        r: Rect,
        face: &Face,
        assets: &Assets,
        st: &ListViewState,
    ) -> Self {
        // Windows 11: the client edge is 2 px, the border line and one pixel of the background
        let area = r.inflate(-2, -2);
        let mut columns = columns(lv);
        for (c, w) in columns.iter_mut().zip(&st.widths) {
            c.1 = *w;
        }
        let count = st.rows.len();
        let header_h = if lv.show_headers { theme::header_height(face) } else { 0 };
        let checks = has_checks(lv);
        let small = assets.images_of(lv.small_images.as_deref());
        // comctl32 6 on Windows 11 (measured, Tahoma 8): text height plus 4, check boxes and
        // small images fit in that
        let icon_h = small.as_ref().map_or(0, |l| l.height);
        let rh = (face.height() + 4).max(if checks { STATE_IMAGE + 1 } else { 0 }).max(icon_h + 4);
        let need_v = |h: i32| count as i32 * rh > h - header_h;
        let mut v = need_v(area.h);
        auto_size(lv, &mut columns, area.w - if v { scrollbar::SIZE } else { 0 });
        let total_w: i32 = columns.iter().map(|c| c.1).sum();
        let h = total_w > area.w - if v { scrollbar::SIZE } else { 0 };
        if h && !v {
            v = need_v(area.h - scrollbar::SIZE);
        }
        let (content, vbar, hbar, corner) = scrollbar::split(area, v, h);
        let rows =
            Rect::new(content.x, content.y + header_h, content.w, (content.h - header_h).max(0));
        let order = st.shown_order(columns.len());
        Report {
            columns,
            order,
            header_h,
            content,
            rows,
            vbar,
            hbar,
            corner,
            rh,
            count,
            total_w,
            checks,
            small,
        }
    }

    #[cfg(test)]
    pub(super) fn widths(&self) -> Vec<i32> {
        self.columns.iter().map(|c| c.1).collect()
    }

    pub(super) fn page(&self) -> usize {
        (self.rows.h / self.rh).max(1) as usize
    }

    fn vrange(&self, top: usize) -> Range {
        Range::lines(self.count, self.page(), top)
    }

    pub(super) fn hrange(&self, scroll_x: i32) -> Range {
        Range::new(0, self.total_w - 1, self.content.w, scroll_x)
    }

    fn clamp_top(&self, top: usize) -> usize {
        self.vrange(0).clamp(top as i32).max(0) as usize
    }

    /// The first row shown: `st.top` in range, moved so far that the row of `st.show` is seen.
    fn top(&self, st: &ListViewState) -> usize {
        let top = self.clamp_top(st.top);
        let show = st.show.filter(|&i| i < self.count);
        show.map_or(top, |i| scroll_into_view(top, i, self.page()))
    }

    /// Before which row one dragged goes when it is dropped at (x, y), above or below the rows
    /// at the first or last place seen; None: beside the list.
    fn row_gap_at(&self, top: usize, x: i32, y: i32) -> Option<usize> {
        if x < self.rows.x || x >= self.vbar.map_or(self.rows.right(), |v| v.right()) {
            return None;
        }
        let gap = (y - self.rows.y + self.rh / 2).div_euclid(self.rh).max(0) as usize;
        Some((top + gap.min(self.page())).min(self.count))
    }

    fn row_at(&self, top: usize, y: i32) -> Option<usize> {
        if y < self.rows.y || y >= self.rows.bottom() {
            return None;
        }
        let i = top + ((y - self.rows.y) / self.rh) as usize;
        (i < self.count).then_some(i)
    }

    fn header_rect(&self) -> Rect {
        Rect::new(self.content.x, self.content.y, self.content.w, self.header_h)
    }

    /// The columns as they are shown, from left to right: which one, its left edge (scrolled:
    /// from the edge of the first one shown) and its width.
    fn shown(&self) -> impl Iterator<Item = (usize, i32, i32)> {
        self.order.iter().scan(0, |right, &c| {
            let (left, w) = (*right, self.columns[c].1);
            *right += w;
            Some((c, left, w))
        })
    }

    /// Left edge of column `c` (scrolled, as in [`Report::shown`]).
    fn left_of(&self, c: usize) -> i32 {
        self.shown().find(|s| s.0 == c).map_or(0, |s| s.1)
    }

    /// The column at `hx` (header x, scrolled: from the left edge of the first one shown).
    fn column_at(&self, hx: i32) -> Option<usize> {
        self.shown().find(|&(_, left, w)| hx >= left && hx < left + w).map(|s| s.0)
    }

    /// Where a column dropped at `hx` goes: before the one shown at this place, or to the end.
    fn gap_at(&self, hx: i32) -> usize {
        self.shown().position(|(_, left, w)| hx < left + w / 2).unwrap_or(self.order.len())
    }

    /// Where a column dragged by its header goes when it is dropped at (x, y); None: too far
    /// from the header.
    fn drop_at(&self, st: &ListViewState, x: i32, y: i32) -> Option<usize> {
        let h = self.header_rect();
        let near = y >= h.y - h.h && y < h.bottom() + h.h;
        near.then(|| self.gap_at(x - self.content.x + st.scroll_x))
    }

    /// The column whose right divider is at `hx` (the last one if dividers are close).
    fn divider_at(&self, hx: i32) -> Option<usize> {
        let near = |&(_, left, w): &(usize, i32, i32)| (hx - left - w).abs() <= DIVIDER_GRIP;
        self.shown().filter(near).last().map(|s| s.0)
    }

    /// The check box's columns in the first column (from its left edge).
    pub(super) fn check_x(&self) -> (i32, i32) {
        (ITEM_INDENT, ITEM_INDENT + STATE_IMAGE)
    }

    /// Left edge of the caption text in the first column.
    pub(super) fn caption_x(&self) -> i32 {
        self.icon_x() + self.small.as_ref().map_or(0, |l| l.width) + 2
    }

    /// Left edge of the small image in the first column (the caption's without one).
    fn icon_x(&self) -> i32 {
        if self.checks { ITEM_INDENT + STATE_IMAGE } else { ITEM_INDENT }
    }

    /// The area a selected or focused row shows highlighted, from the row's left edge at `x`
    /// (scrolled): the label of the first column, all columns with `row_select`.
    fn label_rect(&self, row: &Row, face: &Face, row_select: bool, x: i32, y: i32) -> Rect {
        let w0 = self.columns.first().map_or(0, |c| c.1);
        if row_select {
            return Rect::new(x, y, self.total_w, self.rh);
        }
        let text = row.cells.first().map(String::as_str).unwrap_or("");
        let tx = self.caption_x();
        let x = x + self.left_of(0);
        Rect::new(x + tx - 2, y, (face.text_width(text) + 4).min(w0 - tx + 2), self.rh)
    }

    /// Keeps `st.top` and `st.scroll_x` in range, the row of `st.show` scrolled into view.
    fn normalise(&self, st: &mut ListViewState) {
        st.top = self.top(st);
        st.show = None;
        st.scroll_x = self.hrange(0).clamp(st.scroll_x);
    }

    /// Applies actions of the bars; returns whether the view moved.
    fn scroll(&self, st: &mut ListViewState, v: Option<Scroll>, h: Option<Scroll>) -> bool {
        let mut moved = false;
        if let Some(s) = v {
            let range = self.vrange(st.top);
            moved |= apply(&mut st.top, &range, s, self.page() as i32 - 1);
        }
        if let Some(s) = h {
            let range = self.hrange(st.scroll_x);
            moved |= apply_x(&mut st.scroll_x, &range, s, self.content.w);
        }
        moved
    }
}

fn check_of(check: RowCheck) -> (Check, bool) {
    let mark = if check.is_checked() { Check::Checked } else { Check::Unchecked };
    (mark, check.is_inherited())
}

/// A list view where it is drawn: its properties, its rectangle and what it draws with. Its
/// state ([`ListViewState`]) goes to each method.
#[derive(Clone, Copy)]
pub struct ListViewAt<'a> {
    pub lv: &'a ListView,
    pub r: Rect,
    pub face: &'a Face,
    pub assets: &'a Assets,
}

impl ListViewAt<'_> {
    /// The rows on screen, the last one perhaps in part, and where they are.
    pub fn shown_rows(self, st: &ListViewState) -> Vec<(usize, Rect)> {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return Vec::new();
        }
        let rep = Report::new(lv, r, face, assets, st);
        let (top, rows) = (rep.top(st), rep.rows);
        (top..rep.count)
            .map(|i| (i, Rect::new(rows.x, rows.y + (i - top) as i32 * rep.rh, rows.w, rep.rh)))
            .take_while(|(_, r)| r.y < rows.bottom())
            .collect()
    }

    /// The column headers on screen, from left to right: which column and where it is.
    pub fn shown_headers(self, st: &ListViewState) -> Vec<(usize, Rect)> {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) || !lv.show_headers {
            return Vec::new();
        }
        let rep = Report::new(lv, r, face, assets, st);
        let (h, sx) = (rep.header_rect(), rep.hrange(0).clamp(st.scroll_x));
        rep.shown()
            .map(|(c, left, w)| {
                let (x0, x1) = (h.x + left - sx, h.x + left - sx + w);
                let (x0, x1) = (x0.max(h.x), x1.min(h.right()));
                (c, Rect::new(x0, h.y, x1 - x0, h.h))
            })
            .filter(|(_, r)| r.w > 0)
            .collect()
    }

    /// Paints a list view into `r` (its whole rectangle): frame, column header, and in report
    /// style the rows of `st` from `st.top`, scrolled by `st.scroll_x`, with check boxes, the
    /// selection (focused: highlighted; unfocused only without `hide_selection`, in the button
    /// face colour) and with keyboard cues the focus rectangle on the focused row. Other view
    /// styles show the frame only.
    pub fn paint(self, bmp: &mut Bitmap, st: &ListViewState, look: Look) {
        let ListViewAt { lv, r, face, assets } = self;
        let Look { fg, bg, enabled, focused, cues } = look;
        theme::list_frame(bmp, r, bg);
        if !is_report(lv) {
            return;
        }
        let rep = Report::new(lv, r, face, assets, st);
        let top = rep.top(st);
        let sx = rep.hrange(0).clamp(st.scroll_x);
        if rep.header_h > 0 {
            let h = rep.header_h;
            let hdr = Rect::new(rep.content.x, rep.content.y, rep.content.w, h);
            bmp.with_clip(hdr, |b| {
                let r = Rect::new(-sx, 0, rep.content.w + sx, h);
                let shown: Vec<_> = rep.order.iter().map(|&c| rep.columns[c].clone()).collect();
                let place = |c| rep.order.iter().position(|&o| o == c);
                let sorted = st.sorted.and_then(|(c, reversed)| Some((place(c)?, reversed)));
                theme::header(b, r, &shown, sorted, face);
                if let Some(HeaderDrag::Move { col, x0, x, to }) = st.header {
                    let (caption, w) = &rep.columns[col];
                    let cell = Rect::new(rep.left_of(col) - sx + x - x0, 0, *w, h);
                    let gap = to.map(|to| rep.shown().nth(to).map_or(rep.total_w, |s| s.1) - sx);
                    theme::header_moved(b, cell, caption, gap, face);
                }
            });
        }
        let fg = if enabled { fg } else { color::GRAY_TEXT };
        let row_select = lv.row_select;
        let show_sel = focused || !lv.hide_selection;
        let (sel_bg, sel_fg) =
            if focused { (color::HIGHLIGHT, color::HIGHLIGHT_TEXT) } else { (color::BTN_FACE, fg) };
        bmp.with_clip(rep.rows, |b| {
            for (i, row) in st.rows.iter().enumerate().skip(top) {
                let y = (i - top) as i32 * rep.rh;
                if y >= rep.rows.h {
                    break;
                }
                let selected = show_sel && row.selected;
                if selected {
                    b.fill_rect(rep.label_rect(row, face, row_select, -sx, y), sel_bg);
                }
                for (c, left, w) in rep.shown() {
                    let x = left - sx;
                    let text = row.cells.get(c).map(String::as_str).unwrap_or("");
                    // a text too wide ends in "..." (`DT_END_ELLIPSIS`): the first column's in
                    // its label, the others' with the same space on both sides
                    let (tx, room) = if c == 0 {
                        (rep.caption_x(), w - 2 - rep.caption_x())
                    } else {
                        (theme::CELL_PADDING, w - 2 * theme::CELL_PADDING)
                    };
                    let text = &*theme::end_ellipsis(text, room, face);
                    let colour = if selected && (row_select || c == 0) { sel_fg } else { fg };
                    if c == 0 && rep.checks {
                        let (check, grey) = check_of(row.check);
                        let s = State { disabled: grey || !enabled, ..State::default() };
                        theme::checkbox(
                            b,
                            Rect::new(x + rep.check_x().0, y, 13, rep.rh),
                            check,
                            s,
                            "",
                            face,
                            fg,
                        );
                    }
                    // the small image: Paxon's only list with one (the station database) gives
                    // every item image 0
                    if c == 0
                        && let Some(l) = &rep.small
                    {
                        l.draw(b, x + rep.icon_x(), y + (rep.rh - l.height) / 2, 0);
                    }
                    b.with_clip(Rect::new(x, y, (w - 2).max(0), rep.rh), |b| {
                        face.draw(b, tx, (rep.rh - face.height()) / 2, text, colour)
                    });
                }
            }
            if focused
                && cues
                && let Some(f) = st.focus.filter(|&f| f >= top && f < st.rows.len())
            {
                let y = (f - top) as i32 * rep.rh;
                focus_rect(b, rep.label_rect(&st.rows[f], face, row_select, -sx, y));
            }
            if let Some(RowDrag::Move { to: Some(to), .. }) = st.row_drag
                && to >= top
            {
                theme::row_gap(b, rep.rows.w, rep.rows.h, (to - top) as i32 * rep.rh);
            }
        });
        if let Some(v) = rep.vbar {
            scrollbar::paint(bmp, v, true, &rep.vrange(top), &st.vbar, enabled);
        }
        if let Some(h) = rep.hbar {
            scrollbar::paint(bmp, h, false, &rep.hrange(sx), &st.hbar, enabled);
        }
        if let Some(c) = rep.corner {
            scrollbar::paint_corner(bmp, c);
        }
    }

    /// A mouse button down. On a row: selects it (left or right button; a right click on a
    /// selected row keeps the selection; multi-select: Ctrl toggles, Shift selects from the
    /// anchor), and a left click on its check box toggles that. Below the rows: unselects all. On
    /// the header: presses a column (`Response::column` when released on it, with
    /// `column_click`; dragged, it moves to another place) or grabs a divider to size the column. Or works a scroll bar. `clicks` = 2
    /// on a row is a double click (`Response::double_click`); on a check box it toggles again.
    /// With `movable_rows` a row pressed beside its check box can be dragged to another place.
    pub fn press(self, st: &mut ListViewState, press: Press) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        st.row_drag = None;
        let Press { x, y, button, mods, .. } = press;
        if !is_report(lv) || button == MouseButton::Middle {
            return Response::default();
        }
        let rep = Report::new(lv, r, face, assets, st);
        rep.normalise(st);
        if button == MouseButton::Left {
            if let Some(b) = inside(rep.vbar, x, y) {
                let o = st.vbar.mouse_down(b, true, &rep.vrange(st.top), x, y);
                return Response::repaint(o.repaint | rep.scroll(st, o.scroll, None));
            }
            if let Some(b) = inside(rep.hbar, x, y) {
                let o = st.hbar.mouse_down(b, false, &rep.hrange(st.scroll_x), x, y);
                return Response::repaint(o.repaint | rep.scroll(st, None, o.scroll));
            }
        }
        if rep.header_h > 0 && inside(Some(rep.header_rect()), x, y).is_some() {
            if button == MouseButton::Left {
                let hx = x - rep.content.x + st.scroll_x;
                if let Some(col) = rep.divider_at(hx) {
                    st.header = Some(HeaderDrag::Size { col, x0: x, w0: rep.columns[col].1 });
                } else {
                    let press = |col| HeaderDrag::Press { col, x0: x, over: lv.column_click };
                    st.header = rep.column_at(hx).map(press);
                }
            }
            return Response::default();
        }
        if inside(Some(rep.rows), x, y).is_none() {
            return Response::default();
        }
        let Some(i) = rep.row_at(st.top, y) else {
            if mods.ctrl || mods.shift {
                return Response::default();
            }
            let set = selected_rows(st);
            for k in set.iter().copied() {
                st.rows[k].selected = false;
            }
            return Response::changed(!set.is_empty());
        };
        let sel = if button == MouseButton::Right && st.rows[i].selected {
            Sel::Caret
        } else {
            selection_mode(lv.multi_select, true, mods, true)
        };
        let mut out = listview_apply(lv, st, &rep, i, sel);
        if button == MouseButton::Left {
            out.double_click = press.is_double();
            let (c0, c1) = rep.check_x();
            let cx = x - rep.rows.x + st.scroll_x - rep.left_of(0);
            if rep.checks && cx >= c0 && cx < c1 {
                st.rows[i].check = next_check(lv, &st.rows[i]);
                out |= Response::changed(true);
            } else if lv.movable_rows && !out.double_click && rep.count > 1 {
                st.row_drag = Some(RowDrag::Press { row: i, x0: x, y0: y });
            }
        }
        out
    }

    /// The whole text of the cell at (x, y) in a report list view drawn in `r`, with the cell's
    /// rect, if the cell shows it cut off ("..."): its hint, as Windows shows the info tip of a
    /// truncated item.
    pub fn clipped_cell_at(self, st: &ListViewState, x: i32, y: i32) -> Option<(String, Rect)> {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return None;
        }
        let rep = Report::new(lv, r, face, assets, st);
        inside(Some(rep.rows), x, y)?;
        let top = rep.top(st);
        let sx = rep.hrange(0).clamp(st.scroll_x);
        let i = rep.row_at(top, y)?;
        let c = rep.column_at(x - rep.content.x + sx)?;
        let text = st.rows.get(i)?.cells.get(c)?;
        let w = rep.columns[c].1;
        // the room `paint_listview` gives the text
        let room = if c == 0 { w - 2 - rep.caption_x() } else { w - 2 * theme::CELL_PADDING };
        if face.text_width(text) <= room {
            return None;
        }
        let left = rep.left_of(c);
        let y = rep.rows.y + (i - top) as i32 * rep.rh;
        Some((text.clone(), Rect::new(rep.content.x + left - sx, y, w, rep.rh)))
    }

    /// The row whose caption is at (x, y) in a report list view drawn in `r`.
    pub fn label_at(self, st: &ListViewState, x: i32, y: i32) -> Option<usize> {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return None;
        }
        let rep = Report::new(lv, r, face, assets, st);
        inside(Some(rep.rows), x, y)?;
        // where the rows are painted: the scroll positions kept in range
        let i = rep.row_at(rep.top(st), y)?;
        let cx = x - rep.rows.x + rep.hrange(0).clamp(st.scroll_x) - rep.left_of(0);
        let text = st.rows[i].cells.first().map_or("", String::as_str);
        let x0 = rep.caption_x();
        (cx >= x0 && cx < x0 + face.text_width(text) + 2).then_some(i)
    }

    /// Whether the mouse at (x, y) sizes a column, or does so already: its pointer.
    pub fn sizes_at(self, st: &ListViewState, x: i32, y: i32) -> bool {
        let ListViewAt { lv, r, face, assets } = self;
        if st.header.is_some() || !is_report(lv) {
            return matches!(st.header, Some(HeaderDrag::Size { .. }));
        }
        let rep = Report::new(lv, r, face, assets, st);
        let hx = x - rep.content.x + rep.hrange(0).clamp(st.scroll_x);
        // (an `auto_size` column keeps the width the others leave)
        inside(Some(rep.header_rect()), x, y).is_some()
            && rep.divider_at(hx).is_some_and(|c| !lv.columns[c].auto_size)
    }

    /// The mouse moved: hot tracking and thumb dragging of the bars, sizing a column (within its
    /// `min_width` and `max_width`), a pressed column header, which moves the column, or a pressed
    /// row, which moves the row.
    pub fn mouse_move(self, st: &mut ListViewState, x: i32, y: i32) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return Response::default();
        }
        let rep = Report::new(lv, r, face, assets, st);
        rep.normalise(st);
        let mut out = Response::default();
        match st.header {
            Some(HeaderDrag::Size { col, x0, w0 }) => {
                let (min, max) = column_limits(lv, col);
                let mut w = (w0 + x - x0).max(min).max(0);
                if max > 0 {
                    w = w.min(max);
                }
                if st.widths.len() != rep.columns.len() {
                    st.widths = rep.columns.iter().map(|c| c.1).collect();
                }
                out.repaint |= std::mem::replace(&mut st.widths[col], w) != w;
                // the view may now scroll less far
                let rep = Report::new(lv, r, face, assets, st);
                rep.normalise(st);
                return out;
            }
            Some(HeaderDrag::Press { col, x0, .. })
                if rep.columns.len() > 1 && (x - x0).abs() >= DRAG_START =>
            {
                let to = rep.drop_at(st, x, y);
                st.header = Some(HeaderDrag::Move { col, x0, x, to });
                st.order = rep.order;
                return Response::repaint(true);
            }
            Some(HeaderDrag::Press { col, x0, .. }) => {
                let hx = x - rep.content.x + st.scroll_x;
                let over = lv.column_click
                    && inside(Some(rep.header_rect()), x, y).is_some()
                    && rep.column_at(hx) == Some(col);
                st.header = Some(HeaderDrag::Press { col, x0, over });
                return out;
            }
            Some(HeaderDrag::Move { col, x0, .. }) => {
                let to = rep.drop_at(st, x, y);
                let moved = Some(HeaderDrag::Move { col, x0, x, to });
                out.repaint |= std::mem::replace(&mut st.header, moved) != moved;
                return out;
            }
            None => {}
        }
        match st.row_drag {
            Some(RowDrag::Press { x0, y0, .. })
                if (x - x0).abs() < DRAG_START && (y - y0).abs() < DRAG_START =>
            {
                return out;
            }
            Some(RowDrag::Press { row, .. } | RowDrag::Move { row, .. }) => {
                let scrolled = match st.row_drag {
                    Some(RowDrag::Move { scrolled, .. }) => scrolled,
                    _ => None,
                };
                let to = rep.row_gap_at(st.top, x, y);
                let moved = Some(RowDrag::Move { row, to, scrolled });
                out.repaint |= std::mem::replace(&mut st.row_drag, moved) != moved;
                return out;
            }
            None => {}
        }
        if let Some(b) = rep.vbar {
            let o = st.vbar.mouse_move(b, true, &rep.vrange(st.top), x, y);
            out.repaint |= o.repaint | rep.scroll(st, o.scroll, None);
        }
        if let Some(b) = rep.hbar {
            let o = st.hbar.mouse_move(b, false, &rep.hrange(st.scroll_x), x, y);
            out.repaint |= o.repaint | rep.scroll(st, None, o.scroll);
        }
        out
    }

    /// Auto-repeat of the scroll bars while the button is held (call from a timer), and the rows
    /// scrolling while one is dragged above or below them.
    pub fn repeat(self, now: Instant, st: &mut ListViewState, x: i32, y: i32) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return Response::default();
        }
        let rep = Report::new(lv, r, face, assets, st);
        rep.normalise(st);
        if let Some(RowDrag::Move { row, to: Some(_), scrolled }) = st.row_drag {
            let top = match y {
                y if y < rep.rows.y => st.top.saturating_sub(1),
                y if y >= rep.rows.bottom() => rep.clamp_top(st.top + 1),
                _ => st.top,
            };
            let early = |t| now.saturating_duration_since(t) < DRAG_SCROLL;
            if top == st.top || scrolled.is_some_and(early) {
                return Response::default();
            }
            st.top = top;
            let to = rep.row_gap_at(top, x, y);
            st.row_drag = Some(RowDrag::Move { row, to, scrolled: Some(now) });
            return Response::repaint(true);
        }
        let v = rep.vbar.and_then(|b| st.vbar.repeat(now, b, true, &rep.vrange(st.top), x, y));
        let h =
            rep.hbar.and_then(|b| st.hbar.repeat(now, b, false, &rep.hrange(st.scroll_x), x, y));
        Response::repaint(rep.scroll(st, v, h))
    }

    /// The mouse wheel: `lines` > 0 scrolls up.
    pub fn wheel(self, st: &mut ListViewState, lines: i32) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        let rep = Report::new(lv, r, face, assets, st);
        // from where the rows are painted (the rows may have been replaced by fewer)
        let shown = rep.top(st) as i32;
        st.show = None;
        let top = rep.clamp_top(shown.saturating_sub(lines).max(0) as usize);
        Response::repaint(std::mem::replace(&mut st.top, top) != top)
    }

    /// Keys of a list view: navigation keys move the focus and the selection (multi-select: Shift
    /// selects from the anchor, Ctrl moves only the focus; single-select: Ctrl moves only the
    /// focus); Space toggles the check box (with four states: of the first selected row, else the
    /// focused row's), without check boxes it selects the focused row (Ctrl+Space toggles); Left
    /// and Right scroll horizontally.
    pub fn key_down(self, st: &mut ListViewState, key: Key, mods: Mods) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        if mods.alt || !is_report(lv) {
            return Response::default();
        }
        let rep = Report::new(lv, r, face, assets, st);
        rep.normalise(st);
        let multi = lv.multi_select;
        match key {
            Key::Space if rep.checks && !mods.ctrl => {
                let target = if lv.four_state {
                    selected_row(st)
                } else {
                    st.focus.filter(|&f| f < st.rows.len())
                };
                match target {
                    Some(i) => {
                        let mut out = Response::default();
                        if lv.four_state {
                            // a click on the check box focuses and selects the item
                            out |= listview_apply(lv, st, &rep, i, Sel::Caret);
                        }
                        st.rows[i].check = next_check(lv, &st.rows[i]);
                        out |= Response::changed(true);
                        out
                    }
                    None => Response::default(),
                }
            }
            Key::Space => {
                match st.focus.filter(|&f| f < st.rows.len()).or((rep.count > 0).then_some(0)) {
                    Some(i) => {
                        let sel = if mods.ctrl { Sel::Toggle } else { space_mode(true, mods) };
                        listview_apply(lv, st, &rep, i, sel)
                    }
                    None => Response::default(),
                }
            }
            Key::Left | Key::Right => {
                let s = if key == Key::Left { Scroll::PageUp } else { Scroll::PageDown };
                let range = rep.hrange(st.scroll_x);
                Response::repaint(apply_x(&mut st.scroll_x, &range, s, 16))
            }
            _ => {
                match navigate(
                    key,
                    st.focus.filter(|&f| f < rep.count),
                    rep.count,
                    st.top,
                    rep.page(),
                ) {
                    Some(i) => {
                        let mut out = listview_apply(
                            lv,
                            st,
                            &rep,
                            i,
                            selection_mode(multi, true, mods, false),
                        );
                        out.repaint = true;
                        out
                    }
                    None => Response::default(),
                }
            }
        }
    }

    /// Typed text: incremental search over the captions; the row found is focused and selected
    /// alone.
    pub fn text(self, st: &mut ListViewState, text: &str) -> Response {
        let ListViewAt { lv, r, face, assets } = self;
        if !is_report(lv) {
            return Response::default();
        }
        let labels: Vec<String> =
            st.rows.iter().map(|r| r.cells.first().cloned().unwrap_or_default()).collect();
        let cur = st.focus;
        let Some(i) =
            search(&mut st.search, labels.iter().map(String::as_str), cur, text, SEARCH_TIMEOUT)
        else {
            return Response::default();
        };
        let rep = Report::new(lv, r, face, assets, st);
        let mut out = listview_apply(lv, st, &rep, i, Sel::Only);
        out.repaint = true;
        out
    }
}

/// The next check state after a click (without four states it toggles).
fn next_check(lv: &ListView, row: &Row) -> RowCheck {
    if !lv.four_state {
        return RowCheck::checked(row.check != RowCheck::Checked);
    }
    match row.check {
        RowCheck::Unchecked => RowCheck::Checked,
        RowCheck::Checked if lv.allow_grayed => RowCheck::inherited(row.inherited),
        _ => RowCheck::Unchecked,
    }
}

/// The selected rows of a list view.
pub fn selected_rows(st: &ListViewState) -> Vec<usize> {
    st.rows.iter().enumerate().filter(|(_, r)| r.selected).map(|(i, _)| i).collect()
}

/// The first selected row.
pub fn selected_row(st: &ListViewState) -> Option<usize> {
    st.rows.iter().position(|r| r.selected)
}

/// Selects only row `i` (none with `None`) and focuses it. Returns whether the selection
/// changed.
pub fn select_row(st: &mut ListViewState, i: Option<usize>) -> bool {
    let mut changed = false;
    for (k, r) in st.rows.iter_mut().enumerate() {
        let want = Some(k) == i;
        changed |= std::mem::replace(&mut r.selected, want) != want;
    }
    if i.is_some() {
        st.focus = i;
        st.anchor = i;
    }
    changed
}

/// As [`select_row`], and scrolls the row into view: for a row the user's action has put
/// somewhere else. (A list filled again by itself keeps its place with `select_row`.)
pub fn show_row(st: &mut ListViewState, i: Option<usize>) -> bool {
    st.show = i;
    select_row(st, i)
}

/// Changes the selection of a list view at row `i` as `sel` says, focuses it and scrolls it
/// into view.
fn listview_apply(
    lv: &ListView,
    st: &mut ListViewState,
    rep: &Report,
    i: usize,
    sel: Sel,
) -> Response {
    let mut set: BTreeSet<usize> = selected_rows(st).into_iter().collect();
    let sel = match sel {
        // single selection: Ctrl+Space toggles the focused row alone
        Sel::Toggle if !lv.multi_select && !set.contains(&i) => Sel::Only,
        Sel::Range(_) if !lv.multi_select => Sel::Only,
        s => s,
    };
    let changed = select_in(&mut set, &mut st.anchor, st.focus, i, sel);
    for (k, r) in st.rows.iter_mut().enumerate() {
        r.selected = set.contains(&k);
    }
    let mut out = Response::changed(changed);
    out.repaint |= st.focus.replace(i) != Some(i);
    let top = scroll_into_view(rep.top(st), i, rep.page());
    st.show = None;
    out.repaint |= std::mem::replace(&mut st.top, top) != top;
    out
}

/// A mouse button up: ends the bars' capture and column sizing; a column header pressed and
/// released on it is clicked (`Response::column`), one dragged goes where it is dropped
/// (`Response::moved`), and so does a row (`Response::row_moved`; the program moves it).
pub fn listview_mouse_up(st: &mut ListViewState, button: MouseButton) -> Response {
    if button != MouseButton::Left {
        return Response::default();
    }
    let mut out = Response::repaint(st.vbar.mouse_up() | st.hbar.mouse_up());
    if let Some(RowDrag::Move { row, to, .. }) = st.row_drag.take() {
        out.repaint = true;
        // (the places below it are one less without it)
        let to = to.map(|to| if to > row { to - 1 } else { to });
        out.row_moved = to.filter(|&to| to != row).map(|to| (row, to));
    }
    match st.header.take() {
        Some(HeaderDrag::Press { col, over: true, .. }) => out.column = Some(col),
        Some(HeaderDrag::Size { .. }) => out.repaint = true,
        Some(HeaderDrag::Move { col, to, .. }) => {
            out.repaint = true;
            if let (Some(to), Some(from)) = (to, st.order.iter().position(|&c| c == col)) {
                // (the gaps right of it are one less without it)
                let to = if to > from { to - 1 } else { to };
                st.order.remove(from);
                st.order.insert(to, col);
                out.moved = to != from;
            }
        }
        _ => {}
    }
    out
}
