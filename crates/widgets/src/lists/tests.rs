//! Tests of the list controls.

use super::*;
use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::edit;
use crate::font::{Face, Fonts};
use crate::form::Ui;
use crate::input::{Key, Mods, MouseButton};
use crate::scrollbar;
use crate::theme::{self, State};
use crate::widget::{Column, ComboBox, ComboStyle, ListBox, ListView};

use super::combo::DROPDOWN_FRAME;
use super::listbox::listbox_list;
use super::listview::Report;

fn fonts() -> Option<Fonts> {
    crate::console::tests::fonts()
}

fn face(fonts: &Fonts) -> Face {
    fonts.set_scale(1);
    fonts.face("MS Shell Dlg", -11, false)
}

fn listbox(items: &[&str], index: i64) -> ListBox {
    listbox_with(items, index, |_| {})
}

fn listbox_with(items: &[&str], index: i64, f: impl FnOnce(&mut ListBox)) -> ListBox {
    let mut lb =
        ListBox { items: items.iter().map(|s| s.to_string()).collect(), ..ListBox::default() };
    f(&mut lb);
    if lb.sorted {
        lb.items.sort_by_key(|s| s.to_lowercase());
    }
    lb.selected = usize::try_from(index).ok();
    lb
}

fn numbered(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("Item {i}")).collect()
}

fn bitmap(r: Rect, scale: i32) -> Bitmap {
    Bitmap::with_scale(r.right() as u32, r.bottom() as u32, color::BTN_FACE, scale)
}

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };

/// form.rs before the list box model: frame and lines (commit b2f9ef9), with the client
/// edge of 2 px measured later.
fn old_listbox(bmp: &mut Bitmap, r: Rect, lb: &ListBox, face: &Face, fg: Rgb, bg: Rgb) {
    let area = theme::list_frame(bmp, r, bg).inflate(-1, -1);
    bmp.with_clip(area, |b| {
        for (i, s) in lb.items.iter().enumerate() {
            face.draw(b, 1, i as i32 * face.height(), s, fg);
        }
    });
}

#[test]
fn listbox_paints_as_before() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        fonts.set_scale(scale);
        let face = fonts.face("MS Shell Dlg", -11, false);
        for names in [&["Deutsch", "English", "Francais", "Nederlands"][..], &[]] {
            let obj = listbox(names, -1);
            let r = Rect::new(0, 0, 120, 97);
            let mut a = bitmap(r, scale);
            let mut b = bitmap(r, scale);
            paint_listbox(
                &mut a,
                r,
                &obj,
                &Ui::default(),
                &ListState::default(),
                true,
                &face,
                color::WINDOW_TEXT,
                color::WINDOW,
            );
            old_listbox(&mut b, r, &obj, &face, color::WINDOW_TEXT, color::WINDOW);
            assert!(a.pixels() == b.pixels(), "scale {scale}, {} items", names.len());
        }
    }
}

#[test]
fn listbox_selection_and_scroll_bar_are_painted() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let names = numbered(20);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let obj = listbox(&names, 2);
    let r = Rect::new(0, 0, 120, 97);
    let mut b = bitmap(r, 1);
    let ui = Ui { top: 1, ..Ui::default() };
    paint_listbox(
        &mut b,
        r,
        &obj,
        &ui,
        &ListState::default(),
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    // item 2 is the second visible line, highlighted up to the scroll bar
    assert_eq!(b.get(3, 2 + ih + 1), Some(color::HIGHLIGHT));
    assert_eq!(b.get(120 - 2 - scrollbar::SIZE - 1, 2 + ih + 1), Some(color::HIGHLIGHT));
    assert_eq!(b.get(120 - 2 - scrollbar::SIZE, 2 + ih + 1), Some(color::BTN_FACE));
    assert_eq!(b.get(3, 2 + 1), Some(color::WINDOW));
    // focused with keyboard cues: the dotted focus rectangle inverts the highlight
    let ui = Ui { top: 1, focused: true, cues: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &ui,
        &ListState::default(),
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    let inverted = Rgb::new(
        255 - color::HIGHLIGHT.r(),
        255 - color::HIGHLIGHT.g(),
        255 - color::HIGHLIGHT.b(),
    );
    assert_eq!(b.get(2, 2 + ih), Some(inverted));
    assert_eq!(b.get(3, 2 + ih), Some(color::HIGHLIGHT));
    // without cues no focus rectangle
    let ui = Ui { top: 1, focused: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &ui,
        &ListState::default(),
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    assert_eq!(b.get(2, 2 + ih), Some(color::HIGHLIGHT));
}

#[test]
fn listbox_keyboard() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let names = numbered(20);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut obj = listbox(&names, -1);
    let r = Rect::new(0, 0, 120, 97);
    let page = ((97 - 2) / face.height()) as usize;
    let mut ui = Ui::default();
    let m = Mods::default();
    assert!(listbox_key_down(&mut obj, &mut ui, r, &face, Key::Down, m).changed);
    assert_eq!(selected(&obj), Some(0));
    listbox_key_down(&mut obj, &mut ui, r, &face, Key::PageDown, m);
    assert_eq!((selected(&obj), ui.top), (Some(page - 1), 0));
    listbox_key_down(&mut obj, &mut ui, r, &face, Key::PageDown, m);
    assert_eq!((selected(&obj), ui.top), (Some(2 * page - 2), page - 1));
    listbox_key_down(&mut obj, &mut ui, r, &face, Key::End, m);
    assert_eq!((selected(&obj), ui.top), (Some(19), 20 - page));
    assert!(!listbox_key_down(&mut obj, &mut ui, r, &face, Key::Down, m).changed);
    listbox_key_down(&mut obj, &mut ui, r, &face, Key::Home, m);
    assert_eq!((selected(&obj), ui.top), (Some(0), 0));
    listbox_key_down(&mut obj, &mut ui, r, &face, Key::Up, m);
    assert_eq!(selected(&obj), Some(0));
    assert_eq!(listbox_key_down(&mut obj, &mut ui, r, &face, Key::Tab, m), Response::default());
}

#[test]
fn listbox_mouse() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let names = numbered(20);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut obj = listbox(&names, -1);
    let r = Rect::new(0, 0, 120, 97);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    assert!(
        listbox_mouse_down(
            &mut obj,
            &mut ui,
            &mut st,
            r,
            &face,
            10,
            1 + 3 * ih + 2,
            MouseButton::Left
        )
        .changed
    );
    assert_eq!(selected(&obj), Some(3));
    // dragging selects, below the items it scrolls
    assert!(listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 1 + 4 * ih + 2).changed);
    assert_eq!(selected(&obj), Some(4));
    listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 200);
    assert_eq!(ui.top, 1);
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert!(!ui.pressed);
    assert!(!listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 5).changed);
    // the wheel
    assert!(listbox_wheel(&obj, &mut ui, r, &face, -WHEEL_LINES).repaint);
    assert_eq!(ui.top, 4);
    listbox_wheel(&obj, &mut ui, r, &face, 100);
    assert_eq!(ui.top, 0);
    // the bar's down arrow, held
    let out = listbox_mouse_down(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        120 - 9,
        97 - 5,
        MouseButton::Left,
    );
    assert!(out.repaint && !out.changed);
    assert_eq!(ui.top, 1);
    st.vbar.skip_repeat_delay();
    assert!(listbox_repeat(&obj, &mut ui, &mut st, r, &face, 120 - 9, 97 - 5).repaint);
    assert_eq!(ui.top, 2);
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert!(mouse_leave(&mut st).repaint);
    // a click below the items changes nothing
    let mut short = listbox(&["a", "b"], 0);
    let mut ui = Ui::default();
    assert_eq!(
        listbox_mouse_down(&mut short, &mut ui, &mut st, r, &face, 10, 80, MouseButton::Left),
        Response::default()
    );
    assert_eq!(selected(&short), Some(0));
    // a double click on an item
    let out =
        listbox_press(&mut short, &mut ui, &mut st, r, &face, 10, 3, MouseButton::Left, NONE, 2);
    assert!(out.double_click);
}

#[test]
fn listbox_extended_multi_select() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let names = numbered(20);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut obj = listbox_with(&names, -1, |l| l.multi_select = true);
    let r = Rect::new(0, 0, 120, 97);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    let y = |i: i32| 1 + i * ih + 2;
    let click = |obj: &mut ListBox, ui: &mut Ui, st: &mut ListState, i: i32, m: Mods| {
        let out = listbox_press(obj, ui, st, r, &face, 10, y(i), MouseButton::Left, m, 1);
        listbox_mouse_up(ui, st, MouseButton::Left);
        out
    };
    assert!(click(&mut obj, &mut ui, &mut st, 2, NONE).changed);
    assert!(click(&mut obj, &mut ui, &mut st, 5, SHIFT).changed);
    assert_eq!(listbox_selected(&obj, &st), vec![2, 3, 4, 5]);
    click(&mut obj, &mut ui, &mut st, 3, CTRL);
    assert_eq!(listbox_selected(&obj, &st), vec![2, 4, 5]);
    assert_eq!(selected(&obj), Some(3));
    // Shift+Down from the anchor (3)
    listbox_key(&mut obj, &mut ui, &mut st, r, &face, Key::Down, SHIFT);
    assert_eq!(listbox_selected(&obj, &st), vec![3, 4]);
    // Ctrl+Down moves only the caret, Ctrl+Space toggles there
    let out = listbox_key(&mut obj, &mut ui, &mut st, r, &face, Key::Down, CTRL);
    assert!(out.repaint && !out.changed);
    assert_eq!(selected(&obj), Some(5));
    assert!(listbox_key(&mut obj, &mut ui, &mut st, r, &face, Key::Space, CTRL).changed);
    assert_eq!(listbox_selected(&obj, &st), vec![3, 4, 5]);
    // a plain click selects one
    click(&mut obj, &mut ui, &mut st, 0, NONE);
    assert_eq!(listbox_selected(&obj, &st), vec![0]);
    // dragging selects a range
    listbox_press(&mut obj, &mut ui, &mut st, r, &face, 10, y(1), MouseButton::Left, NONE, 1);
    listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, y(3));
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 2, 3]);
}

#[test]
fn listbox_simple_multi_select() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let mut obj = listbox_with(&["a", "b", "c", "d"], -1, |l| {
        (l.multi_select, l.extended_select) = (true, false)
    });
    let r = Rect::new(0, 0, 120, 97);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    listbox_press(&mut obj, &mut ui, &mut st, r, &face, 10, 1 + ih + 2, MouseButton::Left, NONE, 1);
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    listbox_press(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        10,
        1 + 3 * ih + 2,
        MouseButton::Left,
        NONE,
        1,
    );
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 3]);
    // arrows move the caret, Space toggles
    listbox_key(&mut obj, &mut ui, &mut st, r, &face, Key::Up, NONE);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 3]);
    listbox_key(&mut obj, &mut ui, &mut st, r, &face, Key::Space, NONE);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 2, 3]);
}

#[test]
fn listbox_sorted_and_search() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let mut obj =
        listbox_with(&["Kiss", "axudp", "Flexnet", "Hostmode", "AGW"], -1, |l| l.sorted = true);
    assert_eq!(list_items(&obj), ["AGW", "axudp", "Flexnet", "Hostmode", "Kiss"]);
    assert_eq!(add_item(&mut obj, "baycom"), 2);
    assert_eq!(list_items(&obj)[2], "baycom");
    let r = Rect::new(0, 0, 120, 97);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    assert!(listbox_text(&mut obj, &mut ui, &mut st, r, &face, "h").changed);
    assert_eq!(selected(&obj), Some(4));
    // "a" again and again steps through the items with "a"
    st.search_at = None;
    listbox_text(&mut obj, &mut ui, &mut st, r, &face, "a");
    assert_eq!(selected(&obj), Some(0));
    listbox_text(&mut obj, &mut ui, &mut st, r, &face, "a");
    assert_eq!(selected(&obj), Some(1));
    // a prefix
    st.search_at = None;
    listbox_text(&mut obj, &mut ui, &mut st, r, &face, "f");
    listbox_text(&mut obj, &mut ui, &mut st, r, &face, "l");
    assert_eq!(selected(&obj), Some(3));
    assert!(!listbox_text(&mut obj, &mut ui, &mut st, r, &face, "q").repaint);
}

#[test]
fn owner_drawn_listbox() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listbox_with(&["KISS", "AXUDP"], 1, |l| (l.owner_draw, l.item_height) = (true, 15));
    let r = Rect::new(0, 0, 120, 97);
    assert_eq!(listbox_list(&obj, r, &face).ih, 15);
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &Ui::default(),
        &ListState::default(),
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    assert_eq!(b.get(3, 2 + 15), Some(color::HIGHLIGHT));
    assert_eq!(b.get(3, 2 + 30), Some(color::WINDOW));
    // the program's painter
    fn red(bmp: &mut Bitmap, rect: Rect, _: usize, _: &str, _: &Face, _: ItemLook) {
        bmp.fill_rect(Rect::new(rect.x, rect.y, 4, rect.h), Rgb::hex(0xFF0000));
    }
    let st = ListState { painter: Some(ItemPainter(red)), ..ListState::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &Ui::default(),
        &st,
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    assert_eq!(b.get(3, 2 + 16), Some(Rgb::hex(0xFF0000)));
    assert_eq!(b.get(7, 2 + 16), Some(color::HIGHLIGHT));
}

fn listview(f: impl FnOnce(&mut ListView)) -> ListView {
    let mut lv = ListView {
        columns: vec![
            Column { caption: "Name".into(), width: 80, ..Column::default() },
            Column { caption: "Wert".into(), width: 100, min_width: 30, ..Column::default() },
        ],
        report: true,
        ..ListView::default()
    };
    f(&mut lv);
    lv
}

fn rows(n: usize) -> Vec<Row> {
    (0..n).map(|i| Row::new([format!("Name {i}"), format!("Wert {i}")])).collect()
}

fn with_rows(n: usize) -> ListState {
    ListState { rows: rows(n), ..ListState::default() }
}

/// form.rs before the list view model (commit b2f9ef9).
fn old_listview(bmp: &mut Bitmap, r: Rect, obj: &ListView, face: &Face) {
    // since the client edge of 2 px (measured against comctl32 6)
    let area = theme::list_frame(bmp, r, color::WINDOW).inflate(-1, -1);
    if obj.report && obj.show_headers {
        let columns = columns(obj);
        bmp.with_clip(area, |b| theme::header(b, Rect::new(0, 0, area.w, area.h), &columns, face));
    }
}

#[test]
fn empty_listview_paints_as_before() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        fonts.set_scale(scale);
        let face = fonts.face("MS Shell Dlg", -11, false);
        for headers in [true, false] {
            let obj = listview(|l| l.show_headers = headers);
            let r = Rect::new(0, 0, 200, 120);
            let mut a = bitmap(r, scale);
            let mut b = bitmap(r, scale);
            paint_listview(
                &mut a,
                r,
                &obj,
                &Ui::default(),
                &ListState::default(),
                true,
                &face,
                color::WINDOW_TEXT,
                color::WINDOW,
            );
            old_listview(&mut b, r, &obj, &face);
            assert!(a.pixels() == b.pixels(), "scale {scale} {headers}");
        }
    }
}

#[test]
fn listview_rows_selection_and_checks() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let mut obj = listview(|l| (l.four_state, l.checkboxes, l.allow_grayed) = (true, true, true));
    let r = Rect::new(0, 0, 200, 120);
    let rep = Report::new(&obj, r, &face, &with_rows(30));
    assert_eq!(rep.rh, 17);
    assert!(rep.vbar.is_some() && rep.hbar.is_none());
    let (mut ui, mut st) = (Ui::default(), with_rows(30));
    let row_y = |i: i32| rep.rows.y + i * rep.rh + 3;
    let m = Mods::default();
    // a click on the text selects, on the check box toggles
    assert!(
        listview_mouse_down(&obj, &mut ui, &mut st, r, &face, 60, row_y(2), MouseButton::Left)
            .changed
    );
    assert_eq!((selected_row(&st), st.focus, st.rows[2].state), (Some(2), Some(2), 0));
    listview_mouse_down(
        &obj,
        &mut ui,
        &mut st,
        r,
        &face,
        rep.rows.x + rep.check_x().0 + 4,
        row_y(2),
        MouseButton::Left,
    );
    assert_eq!(st.rows[2].state, 1);
    // four states with `allow_grayed`: 1 -> 2 (data 0) -> 0, and 1 -> 3 with data
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, m);
    assert_eq!(st.rows[2].state, 2);
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, m);
    assert_eq!(st.rows[2].state, 0);
    st.rows[2].data = 1;
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, m);
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, m);
    assert_eq!(st.rows[2].state, 3);
    // keys and the wheel
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::End, m);
    assert_eq!((selected_row(&st), ui.top), (Some(29), 30 - rep.page()));
    assert!(listview_wheel(&obj, &mut ui, &st, r, &face, 3).repaint);
    assert_eq!(ui.top, 30 - rep.page() - 3);
    // a click below the rows unselects
    let mut few = with_rows(2);
    select_row(&mut few, Some(1));
    let mut ui = Ui::default();
    assert!(
        listview_mouse_down(&obj, &mut ui, &mut few, r, &face, 60, 110, MouseButton::Left).changed
    );
    assert_eq!(selected_row(&few), None);
    // focused: the caption of the first column highlighted, not the second column
    select_row(&mut few, Some(0));
    let mut ui = Ui { focused: true, ..Ui::default() };
    let y = rep.rows.y + 1;
    let paint = |ui: &Ui, obj: &ListView, few: &ListState| {
        let mut b = bitmap(r, 1);
        paint_listview(&mut b, r, obj, ui, few, true, &face, color::WINDOW_TEXT, color::WINDOW);
        b
    };
    let b = paint(&ui, &obj, &few);
    let x0 = rep.rows.x;
    assert_eq!(b.get(x0 + rep.caption_x() - 1, y), Some(color::HIGHLIGHT));
    assert_eq!(b.get(x0 + 85, y), Some(color::WINDOW));
    // row select: all columns; unfocused without `hide_selection`: button face
    (obj.row_select, obj.hide_selection) = (true, false);
    assert_eq!(paint(&ui, &obj, &few).get(x0 + 85, y), Some(color::HIGHLIGHT));
    // keyboard cues: the focus rectangle around the row
    ui.cues = true;
    let b = paint(&ui, &obj, &few);
    let inverted = Rgb::new(
        255 - color::HIGHLIGHT.r(),
        255 - color::HIGHLIGHT.g(),
        255 - color::HIGHLIGHT.b(),
    );
    assert_eq!(b.get(x0, rep.rows.y), Some(inverted));
    ui.cues = false;
    ui.focused = false;
    assert_eq!(paint(&ui, &obj, &few).get(x0 + 85, y), Some(color::BTN_FACE));
    obj.hide_selection = true;
    assert_eq!(paint(&ui, &obj, &few).get(x0 + 85, y), Some(color::WINDOW));
}

#[test]
fn listview_multi_select() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|l| (l.multi_select, l.checkboxes) = (true, true));
    let r = Rect::new(0, 0, 200, 120);
    let (mut ui, mut st) = (Ui::default(), with_rows(30));
    let rep = Report::new(&obj, r, &face, &st);
    let row_y = |i: i32| rep.rows.y + i * rep.rh + 3;
    listview_press(&obj, &mut ui, &mut st, r, &face, 60, row_y(1), MouseButton::Left, NONE, 1);
    listview_press(&obj, &mut ui, &mut st, r, &face, 60, row_y(3), MouseButton::Left, SHIFT, 1);
    assert_eq!(selected_rows(&st), vec![1, 2, 3]);
    listview_press(&obj, &mut ui, &mut st, r, &face, 60, row_y(2), MouseButton::Left, CTRL, 1);
    assert_eq!(selected_rows(&st), vec![1, 3]);
    // a right click on a selected row keeps the selection
    listview_press(&obj, &mut ui, &mut st, r, &face, 60, row_y(3), MouseButton::Right, NONE, 1);
    assert_eq!((selected_rows(&st), st.focus), (vec![1, 3], Some(3)));
    // Shift+Down from the anchor (2), Ctrl+Up moves only the focus
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Down, SHIFT);
    assert_eq!(selected_rows(&st), vec![2, 3, 4]);
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Up, CTRL);
    assert_eq!((selected_rows(&st), st.focus), (vec![2, 3, 4], Some(3)));
    // Space toggles the focused row's check box, Ctrl+Space its selection
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, NONE);
    assert_eq!(st.rows[3].state, 1);
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Space, CTRL);
    assert_eq!(selected_rows(&st), vec![2, 4]);
    // typing searches the captions from the focused row
    listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Home, NONE);
    assert!(listview_text(&obj, &mut ui, &mut st, r, &face, "Name 2").changed);
    assert_eq!(selected_rows(&st), vec![2]);
    // a double click
    assert!(
        listview_press(&obj, &mut ui, &mut st, r, &face, 60, row_y(1), MouseButton::Left, NONE, 2)
            .double_click
    );
}

/// An `auto_size` column takes the width the others leave, less the vertical scroll bar, and
/// not less than its `min_width` (the channels of the connect dialog).
#[test]
fn listview_auto_size_column_fills_the_width() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|l| l.columns[1].auto_size = true);
    // 2 px client edge on each side
    let rep = Report::new(&obj, Rect::new(0, 0, 200, 120), &face, &with_rows(2));
    assert_eq!(rep.widths(), vec![80, 196 - 80]);
    assert!(rep.hbar.is_none());
    let rep = Report::new(&obj, Rect::new(0, 0, 200, 120), &face, &with_rows(30));
    assert_eq!(rep.widths(), vec![80, 196 - scrollbar::SIZE - 80]);
    assert!(rep.hbar.is_none());
    let rep = Report::new(&obj, Rect::new(0, 0, 100, 120), &face, &with_rows(2));
    assert_eq!(rep.widths(), vec![80, 30]);
}

#[test]
fn listview_header_click_and_sizing() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 200, 120);
    let (mut ui, mut st) = (Ui::default(), with_rows(3));
    let hy = 1 + 5;
    // a click on the second column
    listview_press(&obj, &mut ui, &mut st, r, &face, 1 + 120, hy, MouseButton::Left, NONE, 1);
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, Some(1));
    // released elsewhere: no click
    listview_press(&obj, &mut ui, &mut st, r, &face, 1 + 120, hy, MouseButton::Left, NONE, 1);
    listview_mouse_move(&obj, &mut ui, &mut st, r, &face, 1 + 40, hy);
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
    // dragging the divider after the second column: not below its `min_width`
    listview_press(&obj, &mut ui, &mut st, r, &face, 1 + 181, hy, MouseButton::Left, NONE, 1);
    assert!(listview_mouse_move(&obj, &mut ui, &mut st, r, &face, 1 + 100, hy).repaint);
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
    assert_eq!(st.widths, vec![80, 30]);
    // after the first column
    listview_press(&obj, &mut ui, &mut st, r, &face, 1 + 78, hy, MouseButton::Left, NONE, 1);
    listview_mouse_move(&obj, &mut ui, &mut st, r, &face, 1 + 108, hy);
    listview_mouse_up(&mut st, MouseButton::Left);
    assert_eq!(st.widths, vec![110, 30]);
    // without `column_click`: no click
    let obj = listview(|l| l.column_click = false);
    let mut st = with_rows(3);
    listview_press(&obj, &mut ui, &mut st, r, &face, 1 + 120, hy, MouseButton::Left, NONE, 1);
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
}

/// The columns and lines with ink in a row of a 150 × 60 list view without header:
/// (runs of columns, first and last line), bitmap coordinates.
#[allow(clippy::type_complexity)]
fn row_ink(f: impl FnOnce(&mut ListView)) -> Option<(Vec<(i32, i32)>, (i32, i32))> {
    let fonts = fonts()?;
    let face = face(&fonts);
    let mut obj = ListView {
        columns: vec![Column { width: 120, ..Column::default() }],
        show_headers: false,
        report: true,
        ..ListView::default()
    };
    f(&mut obj);
    let r = Rect::new(0, 0, 150, 60);
    let st = ListState { rows: vec![Row::new(["DB0XYZ".to_string()])], ..ListState::default() };
    let mut b = bitmap(r, 1);
    paint_listview(
        &mut b,
        r,
        &obj,
        &Ui::default(),
        &st,
        true,
        &face,
        color::WINDOW_TEXT,
        color::WINDOW,
    );
    let ink = |x: i32, y: i32| b.get(x, y).is_some_and(|c| c != color::WINDOW);
    let cols: Vec<i32> = (3..147).filter(|&x| (3..57).any(|y| ink(x, y))).collect();
    let mut runs: Vec<(i32, i32)> = Vec::new();
    for x in cols {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == x => r.1 = x,
            _ => runs.push((x, x)),
        }
    }
    let lines: Vec<i32> = (3..57).filter(|&y| (3..147).any(|x| ink(x, y))).collect();
    Some((runs, (*lines.first()?, *lines.last()?)))
}

#[test]
fn listbox_items_sit_where_windows_puts_them() {
    // measured with a native list box (WinForms, Tahoma 8, 96 dpi, 150 × 80, item 1
    // selected and focused): items 13 px from y 2, text ink of item 0 from x 3 and line 5,
    // the selection over x 2..147, lines 15..27
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listbox(&["DB0XYZ", "DL1ABC", "DG1FAZ"], 1);
    let r = Rect::new(0, 0, 150, 80);
    let st = ListState::default();
    let ui = Ui { focused: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(&mut b, r, &obj, &ui, &st, true, &face, color::WINDOW_TEXT, color::WINDOW);
    let sel: Vec<i32> = (0..80).filter(|&y| b.get(75, y) == Some(color::HIGHLIGHT)).collect();
    assert_eq!((sel.first().copied(), sel.last().copied()), (Some(15), Some(27)));
    let xs: Vec<i32> = (0..150).filter(|&x| b.get(x, 20) == Some(color::HIGHLIGHT)).collect();
    assert_eq!((xs.first().copied(), xs.last().copied()), (Some(2), Some(147)));
    let ink = |x: i32, y: i32| b.get(x, y).is_some_and(|c| c != color::WINDOW);
    let first_x = (2..140).find(|&x| (2..14).any(|y| ink(x, y)));
    let first_y = (2..14).find(|&y| (2..140).any(|x| ink(x, y)));
    if fonts.has_microsoft_tahoma() {
        assert_eq!((first_x, first_y), (Some(3), Some(5)));
    }
}

#[test]
fn listview_rows_sit_where_comctl32_puts_them() {
    // measured with a comctl32 6 ListView (WinForms, Tahoma 8, 96 dpi): ink of the text
    // from x 8, lines 7..14; a check box at 6..18 and the text from 24; a 12 × 13 small
    // image (opaque columns 0..10) from 6, the text from 20
    if !fonts().is_some_and(|f| f.has_microsoft_tahoma()) {
        return;
    }
    let Some((runs, lines)) = row_ink(|_| {}) else { return };
    assert_eq!((runs[0].0, lines), (8, (7, 14)), "{runs:?}");
    let (runs, _) = row_ink(|l| l.checkboxes = true).unwrap();
    assert_eq!((runs[0], runs[1].0), ((6, 18), 24), "{runs:?}");
    let mut data = Vec::new();
    data.extend_from_slice(&crate::images::tests::bmp24(12, 13, |x, _| {
        if x <= 10 { Rgb::new(0, 0, 0) } else { crate::images::MASK_COLOR }
    }));
    crate::images::set_list(
        "small_test",
        crate::images::ImageList::from_bmp(&data, 12, crate::images::MASK_COLOR),
    );
    let (runs, _) = row_ink(|l| l.small_images = Some("small_test".into())).unwrap();
    crate::images::set_list("small_test", None);
    assert_eq!((runs[0], runs[1].0), ((6, 16), 20), "{runs:?}");
}

#[test]
fn listview_horizontal_scrolling() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 150, 120);
    let (mut ui, mut st) = (Ui::default(), with_rows(3));
    let rep = Report::new(&obj, r, &face, &st);
    assert!(rep.hbar.is_some() && rep.vbar.is_none());
    assert_eq!(rep.hrange(0).max_pos(), 180 - 146);
    let hb = rep.hbar.unwrap();
    listview_mouse_down(
        &obj,
        &mut ui,
        &mut st,
        r,
        &face,
        hb.right() - 3,
        hb.y + 8,
        MouseButton::Left,
    );
    assert_eq!(ui.scroll_x, 1);
    listview_mouse_up(&mut st, MouseButton::Left);
    assert!(
        listview_key_down(&obj, &mut ui, &mut st, r, &face, Key::Right, Mods::default()).repaint
    );
    assert_eq!(ui.scroll_x, 17);
    let mut b = bitmap(r, 1);
    paint_listview(&mut b, r, &obj, &ui, &st, true, &face, color::WINDOW_TEXT, color::WINDOW);
    assert_eq!(b.get(5, hb.y + 1), Some(color::BTN_FACE));
}

fn combo(style: ComboStyle, n: usize, index: i64) -> ComboBox {
    ComboBox {
        items: (0..n).map(|i| format!("Port {i}")).collect(),
        selected: usize::try_from(index).ok(),
        style,
        ..ComboBox::default()
    }
}

#[test]
fn dropdown_geometry() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let bounds = Rect::new(0, 0, 400, 300);
    let c = Rect::new(10, 20, 145, 21);
    assert_eq!(dropdown_rect(c, 3, 8, &face, bounds), Rect::new(10, 41, 145, 3 * ih + 2));
    assert_eq!(dropdown_rect(c, 30, 8, &face, bounds), Rect::new(10, 41, 145, 8 * ih + 2));
    assert_eq!(dropdown_rect(c, 0, 8, &face, bounds).h, ih + 2);
    // no room below: above
    assert_eq!(dropdown_rect(Rect::new(10, 260, 145, 21), 30, 8, &face, bounds).bottom(), 260);
    // kept inside on the right
    assert_eq!(dropdown_rect(Rect::new(300, 20, 145, 21), 3, 8, &face, bounds).x, 255);
}

#[test]
fn dropdown_mouse_and_painting() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let ih = face.height();
    let mut obj = combo(ComboStyle::DropDownList, 12, 1);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    assert!(combo_mouse_down(&mut obj, &mut ui, &mut st, MouseButton::Left).repaint);
    assert!(ui.dropped);
    assert_eq!(st.drop_hot, Some(1));
    let rect = dropdown_rect(
        Rect::new(10, 20, 145, 21),
        12,
        drop_count(&obj),
        &face,
        Rect::new(0, 0, 400, 300),
    );
    // hot tracking
    assert!(dropdown_mouse_move(&obj, &mut st, rect, &face, 50, rect.y + 1 + 4 * ih + 2).repaint);
    assert_eq!(st.drop_hot, Some(4));
    let mut b = bitmap(Rect::new(0, 0, 400, 300), 1);
    paint_dropdown(&mut b, rect, &obj, &st, &face);
    assert_eq!(b.get(rect.x, rect.y), Some(DROPDOWN_FRAME));
    assert_eq!(b.get(rect.x + 1, rect.y + 1 + 4 * ih), Some(color::HIGHLIGHT));
    assert_eq!(b.get(rect.x + 1, rect.y + 1 + 3 * ih), Some(color::WINDOW));
    // 12 items, 8 visible: a bar
    assert_eq!(b.get(rect.right() - 2, rect.y + 30), Some(color::BTN_FACE));
    // the wheel scrolls the open list
    assert!(combo_wheel(&mut obj, &mut ui, &mut st, &face, -1).repaint);
    assert_eq!(st.drop_top, 3);
    // a click selects and closes
    dropdown_mouse_down(&mut obj, &mut ui, &mut st, rect, &face, 50, rect.y + 1 + 2);
    let out = dropdown_mouse_up(
        &mut obj,
        &mut ui,
        &mut st,
        rect,
        &face,
        50,
        rect.y + 1 + 2,
        MouseButton::Left,
    );
    assert!(out.changed && !ui.dropped);
    assert_eq!(selected(&obj), Some(3));
    // a click outside closes without a change
    combo_mouse_down(&mut obj, &mut ui, &mut st, MouseButton::Left);
    let out = dropdown_mouse_down(&mut obj, &mut ui, &mut st, rect, &face, 300, 5);
    assert!(out.repaint && !out.changed && !ui.dropped);
    assert_eq!(selected(&obj), Some(3));
    // the wheel on the closed box moves the selection
    assert!(combo_wheel(&mut obj, &mut ui, &mut st, &face, -1).changed);
    assert_eq!(selected(&obj), Some(4));
}

#[test]
fn combo_keyboard() {
    let mut obj = combo(ComboStyle::DropDown, 12, -1);
    let (mut ui, mut st) = (Ui::default(), ListState::default());
    let m = Mods::default();
    let alt = Mods { alt: true, ..Mods::default() };
    // closed: Down selects and takes the text
    assert!(combo_key_down(&mut obj, &mut ui, &mut st, Key::Down, m).changed);
    assert_eq!((selected(&obj), Some(obj.text.as_str())), (Some(0), Some("Port 0")));
    assert_eq!(ui.edit.selection(), (0, 6));
    // Home and End belong to the edit of `DropDown`
    assert_eq!(combo_key_down(&mut obj, &mut ui, &mut st, Key::End, m), Response::default());
    // open, move, Escape: no change
    combo_key_down(&mut obj, &mut ui, &mut st, Key::Down, alt);
    assert!(ui.dropped);
    combo_key_down(&mut obj, &mut ui, &mut st, Key::End, m);
    assert_eq!((st.drop_hot, st.drop_top), (Some(11), 4));
    assert!(!combo_key_down(&mut obj, &mut ui, &mut st, Key::Escape, m).changed);
    assert!(!ui.dropped);
    assert_eq!(selected(&obj), Some(0));
    // F4 opens, Page Down, Enter: selected
    combo_key_down(&mut obj, &mut ui, &mut st, Key::F(4), m);
    combo_key_down(&mut obj, &mut ui, &mut st, Key::PageDown, m);
    assert_eq!(st.drop_hot, Some(7));
    assert!(combo_key_down(&mut obj, &mut ui, &mut st, Key::Enter, m).changed);
    assert_eq!((selected(&obj), Some(obj.text.as_str())), (Some(7), Some("Port 7")));
    assert!(combo_key_down(&mut obj, &mut ui, &mut st, Key::Up, m).changed);
    assert_eq!(selected(&obj), Some(6));
}

#[test]
fn combo_edit_and_autocomplete() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let mut obj = combo(ComboStyle::DropDown, 0, -1);
    for s in ["COM1", "COM10", "Kiss", "localhost"] {
        add_item(&mut obj, s);
    }
    let r = Rect::new(0, 0, 145, 21);
    let (mut ui, mut st) = (Ui { focused: true, ..Ui::default() }, ListState::default());
    let mut clip = edit::MemoryClipboard::default();
    // typing completes to the first item, the completed part selected
    assert!(combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "c").changed);
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM1"), Some(0)));
    assert_eq!(ui.edit.selection(), (1, 4));
    combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "O");
    combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "M");
    combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "1");
    combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "0");
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10"), Some(1)));
    // no item: the edit takes the text, no item selected
    combo_text_input(&mut obj, &mut ui, &mut st, r, &face, "x");
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10x"), None));
    // edit keys
    assert!(
        combo_text_key(&mut obj, &mut ui, &mut st, r, &face, Key::Backspace, NONE, &mut clip)
            .changed
    );
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10"), Some(1)));
    combo_text_key(&mut obj, &mut ui, &mut st, r, &face, Key::Home, SHIFT, &mut clip);
    combo_text_key(&mut obj, &mut ui, &mut st, r, &face, Key::Char('c'), CTRL, &mut clip);
    assert_eq!(clip.0.as_deref(), Some("cOM10"));
    // Down still selects items
    assert!(
        combo_text_key(&mut obj, &mut ui, &mut st, r, &face, Key::Down, NONE, &mut clip).changed
    );
    assert_eq!(Some(obj.text.as_str()), Some("Kiss"));
    // the mouse: the edit places the caret, the arrow opens the list
    let area = combo_edit_area(r);
    combo_press(&mut obj, &mut ui, &mut st, r, &face, area.x + 3, 10, MouseButton::Left, NONE, 1);
    combo_release(&mut obj, &mut ui, r, &face, MouseButton::Left);
    assert!(!ui.dropped && !ui.edit.has_selection());
    combo_press(&mut obj, &mut ui, &mut st, r, &face, 140, 10, MouseButton::Left, NONE, 1);
    assert!(ui.dropped);
    // `DropDownList`: letters select
    let mut list = combo(ComboStyle::DropDownList, 12, -1);
    let mut ui = Ui::default();
    assert!(combo_text_input(&mut list, &mut ui, &mut st, r, &face, "p").changed);
    assert_eq!(selected(&list), Some(0));
}

#[test]
fn combo_text_paints_as_theme() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        fonts.set_scale(scale);
        let face = fonts.face("MS Shell Dlg", -11, false);
        let mut obj = combo(ComboStyle::DropDown, 3, -1);
        obj.text = "Paxon 3.7".into();
        let r = Rect::new(0, 0, 145, 21);
        let mut a = bitmap(r, scale);
        let mut b = bitmap(r, scale);
        let s = State::default();
        theme::combobox(&mut a, r, false, s, "Paxon 3.7", &face, color::WINDOW_TEXT, color::WINDOW);
        theme::combobox(&mut b, r, false, s, "", &face, color::WINDOW_TEXT, color::WINDOW);
        paint_combo_text(
            &mut b,
            r,
            &obj,
            &Ui::default(),
            &face,
            theme::text_color(s, color::WINDOW_TEXT),
        );
        assert!(a.pixels() == b.pixels(), "scale {scale}");
    }
}

#[test]
fn navigation_rules() {
    assert_eq!(navigate(Key::Down, None, 5, 0, 3), Some(0));
    assert_eq!(navigate(Key::PageDown, Some(0), 10, 0, 4), Some(3));
    assert_eq!(navigate(Key::PageDown, Some(3), 10, 0, 4), Some(6));
    assert_eq!(navigate(Key::PageUp, Some(6), 10, 3, 4), Some(3));
    assert_eq!(navigate(Key::PageUp, Some(3), 10, 3, 4), Some(0));
    assert_eq!(navigate(Key::End, None, 0, 0, 4), None);
    assert_eq!(scroll_into_view(0, 9, 4), 6);
    assert_eq!(scroll_into_view(6, 2, 4), 2);
    assert_eq!(scroll_into_view(2, 3, 4), 2);
}
