//! Tests of the list controls.

use super::*;
use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::edit;
use crate::font::{Face, Fonts};
use crate::form::Ui;
use crate::images::Assets;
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
    fonts.dialog(false)
}

fn listbox(items: &[&str], index: i64) -> ListBox {
    listbox_with(items, index, |_| {})
}

fn listbox_with(items: &[&str], index: i64, f: impl FnOnce(&mut ListBox)) -> ListBox {
    let mut lb =
        ListBox { items: items.iter().map(|s| s.to_string()).collect(), ..ListBox::default() };
    f(&mut lb);
    sort_items(&mut lb);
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
        let face = fonts.at(scale).dialog(false);
        for names in [&["Deutsch", "English", "Francais", "Nederlands"][..], &[]] {
            let obj = listbox(names, -1);
            let r = Rect::new(0, 0, 120, 97);
            let mut a = bitmap(r, scale);
            let mut b = bitmap(r, scale);
            paint_listbox(
                &mut a,
                r,
                &obj,
                &Default::default(),
                &face,
                Look {
                    fg: color::WINDOW_TEXT,
                    bg: color::WINDOW,
                    enabled: true,
                    focused: Ui::default().focused,
                    cues: Ui::default().cues,
                },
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
    let ui = Ui::default();
    let st = ListBoxState { top: 1, ..Default::default() };
    paint_listbox(
        &mut b,
        r,
        &obj,
        &st,
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: ui.focused,
            cues: ui.cues,
        },
    );
    // item 2 is the second visible line, highlighted up to the scroll bar
    assert_eq!(b.get(3, 2 + ih + 1), Some(color::HIGHLIGHT));
    assert_eq!(b.get(120 - 2 - scrollbar::SIZE - 1, 2 + ih + 1), Some(color::HIGHLIGHT));
    assert_eq!(b.get(120 - 2 - scrollbar::SIZE, 2 + ih + 1), Some(color::BTN_FACE));
    assert_eq!(b.get(3, 2 + 1), Some(color::WINDOW));
    // focused with keyboard cues: the dotted focus rectangle inverts the highlight
    let ui = Ui { focused: true, cues: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &st,
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: ui.focused,
            cues: ui.cues,
        },
    );
    let inverted = Rgb::new(
        255 - color::HIGHLIGHT.r(),
        255 - color::HIGHLIGHT.g(),
        255 - color::HIGHLIGHT.b(),
    );
    assert_eq!(b.get(2, 2 + ih), Some(inverted));
    assert_eq!(b.get(3, 2 + ih), Some(color::HIGHLIGHT));
    // without cues no focus rectangle
    let ui = Ui { focused: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &st,
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: ui.focused,
            cues: ui.cues,
        },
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
    let mut st = Default::default();
    let m = Mods::default();
    assert!(listbox_key(&mut obj, &mut st, r, &face, Key::Down, m).changed);
    assert_eq!(selected(&obj), Some(0));
    listbox_key(&mut obj, &mut st, r, &face, Key::PageDown, m);
    assert_eq!((selected(&obj), st.top), (Some(page - 1), 0));
    listbox_key(&mut obj, &mut st, r, &face, Key::PageDown, m);
    assert_eq!((selected(&obj), st.top), (Some(2 * page - 2), page - 1));
    listbox_key(&mut obj, &mut st, r, &face, Key::End, m);
    assert_eq!((selected(&obj), st.top), (Some(19), 20 - page));
    assert!(!listbox_key(&mut obj, &mut st, r, &face, Key::Down, m).changed);
    listbox_key(&mut obj, &mut st, r, &face, Key::Home, m);
    assert_eq!((selected(&obj), st.top), (Some(0), 0));
    listbox_key(&mut obj, &mut st, r, &face, Key::Up, m);
    assert_eq!(selected(&obj), Some(0));
    assert_eq!(listbox_key(&mut obj, &mut st, r, &face, Key::Tab, m), Response::default());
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
    let (mut ui, mut st) = (Ui::default(), Default::default());
    assert!(
        listbox_press(
            &mut obj,
            &mut ui,
            &mut st,
            r,
            &face,
            Press::click(10, 1 + 3 * ih + 2, MouseButton::Left)
        )
        .changed
    );
    assert_eq!(selected(&obj), Some(3));
    // dragging selects, below the items it scrolls
    assert!(listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 1 + 4 * ih + 2).changed);
    assert_eq!(selected(&obj), Some(4));
    listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 200);
    assert_eq!(st.top, 1);
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert!(!ui.pressed);
    assert!(!listbox_mouse_move(&mut obj, &mut ui, &mut st, r, &face, 10, 5).changed);
    // the wheel
    assert!(listbox_wheel(&obj, &mut st, r, &face, -WHEEL_LINES).repaint);
    assert_eq!(st.top, 4);
    listbox_wheel(&obj, &mut st, r, &face, 100);
    assert_eq!(st.top, 0);
    // the bar's down arrow, held
    let out = listbox_press(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        Press::click(120 - 9, 97 - 5, MouseButton::Left),
    );
    assert!(out.repaint && !out.changed);
    assert_eq!(st.top, 1);
    let later = Instant::now() + scrollbar::REPEAT_DELAY;
    assert!(listbox_repeat(later, &mut obj, &mut ui, &mut st, r, &face, 111, 92).repaint);
    assert_eq!(st.top, 2);
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert!(st.vbar.mouse_leave());
    // a click below the items changes nothing
    let mut short = listbox(&["a", "b"], 0);
    let mut ui = Ui::default();
    assert_eq!(
        listbox_press(
            &mut short,
            &mut ui,
            &mut st,
            r,
            &face,
            Press::click(10, 80, MouseButton::Left)
        ),
        Response::default()
    );
    assert_eq!(selected(&short), Some(0));
    // a double click on an item
    let out = listbox_press(
        &mut short,
        &mut ui,
        &mut st,
        r,
        &face,
        Press { x: 10, y: 3, button: MouseButton::Left, mods: NONE, clicks: 2 },
    );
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
    let r = Rect::new(0, 0, 120, 120);
    let (mut ui, mut st) = (Ui::default(), Default::default());
    let y = |i: i32| 1 + i * ih + 2;
    let click = |obj: &mut ListBox, ui: &mut Ui, st: &mut ListBoxState, i: i32, m: Mods| {
        let out = listbox_press(
            obj,
            ui,
            st,
            r,
            &face,
            Press { x: 10, y: y(i), button: MouseButton::Left, mods: m, clicks: 1 },
        );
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
    listbox_key(&mut obj, &mut st, r, &face, Key::Down, SHIFT);
    assert_eq!(listbox_selected(&obj, &st), vec![3, 4]);
    // Ctrl+Down moves only the caret, Ctrl+Space toggles there
    let out = listbox_key(&mut obj, &mut st, r, &face, Key::Down, CTRL);
    assert!(out.repaint && !out.changed);
    assert_eq!(selected(&obj), Some(5));
    assert!(listbox_key(&mut obj, &mut st, r, &face, Key::Space, CTRL).changed);
    assert_eq!(listbox_selected(&obj, &st), vec![3, 4, 5]);
    // a plain click selects one
    click(&mut obj, &mut ui, &mut st, 0, NONE);
    assert_eq!(listbox_selected(&obj, &st), vec![0]);
    // dragging selects a range
    listbox_press(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        Press { x: 10, y: y(1), button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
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
    let (mut ui, mut st) = (Ui::default(), Default::default());
    listbox_press(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        Press { x: 10, y: 1 + ih + 2, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    listbox_press(
        &mut obj,
        &mut ui,
        &mut st,
        r,
        &face,
        Press { x: 10, y: 1 + 3 * ih + 2, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    listbox_mouse_up(&mut ui, &mut st, MouseButton::Left);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 3]);
    // arrows move the caret, Space toggles
    listbox_key(&mut obj, &mut st, r, &face, Key::Up, NONE);
    assert_eq!(listbox_selected(&obj, &st), vec![1, 3]);
    listbox_key(&mut obj, &mut st, r, &face, Key::Space, NONE);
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
    let mut st = Default::default();
    assert!(listbox_text(&mut obj, &mut st, r, &face, "h").changed);
    assert_eq!(selected(&obj), Some(4));
    // "a" again and again steps through the items with "a"
    st.search.at = None;
    listbox_text(&mut obj, &mut st, r, &face, "a");
    assert_eq!(selected(&obj), Some(0));
    listbox_text(&mut obj, &mut st, r, &face, "a");
    assert_eq!(selected(&obj), Some(1));
    // a prefix
    st.search.at = None;
    listbox_text(&mut obj, &mut st, r, &face, "f");
    listbox_text(&mut obj, &mut st, r, &face, "l");
    assert_eq!(selected(&obj), Some(3));
    assert!(!listbox_text(&mut obj, &mut st, r, &face, "q").repaint);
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
        &Default::default(),
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: Ui::default().focused,
            cues: Ui::default().cues,
        },
    );
    assert_eq!(b.get(3, 2 + 15), Some(color::HIGHLIGHT));
    assert_eq!(b.get(3, 2 + 30), Some(color::WINDOW));
    // the program's painter
    fn red(bmp: &mut Bitmap, rect: Rect, _: usize, _: &str, _: &Face, _: ItemLook) {
        bmp.fill_rect(Rect::new(rect.x, rect.y, 4, rect.h), Rgb::hex(0xFF0000));
    }
    let st = ListBoxState { painter: Some(ItemPainter(red)), ..Default::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &st,
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: Ui::default().focused,
            cues: Ui::default().cues,
        },
    );
    assert_eq!(b.get(3, 2 + 16), Some(Rgb::hex(0xFF0000)));
    assert_eq!(b.get(7, 2 + 16), Some(color::HIGHLIGHT));
}

#[test]
fn add_item_to_a_sorted_list_keeps_the_selected_item() {
    let mut obj = listbox_with(&["b", "d"], 1, |l| l.sorted = true);
    // before the selected item: it moves down
    assert_eq!(add_item(&mut obj, "a"), 0);
    assert_eq!((selected(&obj), list_items(&obj)[2].as_str()), (Some(2), "d"));
    // after it: it stays
    assert_eq!(add_item(&mut obj, "e"), 3);
    assert_eq!(selected(&obj), Some(2));
    // an equal one goes behind it
    assert_eq!(add_item(&mut obj, "D"), 3);
    assert_eq!(selected(&obj), Some(2));
    assert_eq!(add_item(&mut obj, "c"), 2);
    assert_eq!((selected(&obj), list_items(&obj)[3].as_str()), (Some(3), "d"));
    // an unsorted list appends
    let mut obj = listbox(&["b", "d"], 1);
    assert_eq!(add_item(&mut obj, "a"), 2);
    assert_eq!(selected(&obj), Some(1));
    // a combo box as well
    let mut cb = ComboBox { sorted: true, ..ComboBox::default() };
    add_item(&mut cb, "m");
    cb.selected = Some(0);
    add_item(&mut cb, "a");
    assert_eq!((selected(&cb), list_items(&cb)[1].as_str()), (Some(1), "m"));
}

#[test]
fn focus_rectangle_inverts_every_pixel_at_scale_2() {
    // a background of two colours within each logical pixel
    let mut b = Bitmap::with_scale(6, 4, Rgb::hex(0x102030), 2);
    for px in (1..12).step_by(2) {
        b.fill_rect_px(Rect::new(px, 0, 1, 8), Rgb::hex(0xF0E0D0));
    }
    let before = b.clone();
    focus_rect(&mut b, Rect::new(0, 0, 6, 4));
    // the dots (every other logical pixel of the frame) are the inverse of what was there
    for (px, py) in [(0, 0), (1, 0), (0, 1), (1, 1), (4, 0), (5, 1), (0, 6), (1, 7)] {
        let was = before.get_px(px, py).unwrap();
        assert_eq!(b.get_px(px, py), Some(Rgb(was.0 ^ 0xFF_FFFF)), "{px},{py}");
    }
    // between the dots and inside nothing changed
    for (px, py) in [(2, 0), (3, 1), (2, 2), (5, 4)] {
        assert_eq!(b.get_px(px, py), before.get_px(px, py), "{px},{py}");
    }
}

#[test]
fn combo_wheel_adds_up_small_steps() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let mut obj = combo(ComboStyle::DropDownList, 12, 3);
    let mut st = Default::default();
    // a touchpad gives a line at a time: three make a notch
    assert!(!combo_wheel_lines(&mut obj, &mut st, &face, -1).changed);
    assert!(!combo_wheel_lines(&mut obj, &mut st, &face, -1).changed);
    assert_eq!(selected(&obj), Some(3));
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -1).changed);
    assert_eq!(selected(&obj), Some(4));
    // more than a notch keeps its rest
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -4).changed);
    assert_eq!(selected(&obj), Some(5));
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -2).changed);
    assert_eq!(selected(&obj), Some(6));
    // the other way starts anew
    combo_wheel_lines(&mut obj, &mut st, &face, -2);
    assert!(!combo_wheel_lines(&mut obj, &mut st, &face, 2).changed);
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, 1).changed);
    assert_eq!(selected(&obj), Some(5));
    // whole notches as before
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, 2 * WHEEL_LINES).changed);
    assert_eq!(selected(&obj), Some(3));
    // the open list scrolls line by line
    combo_mouse_down(&mut obj, &mut st, MouseButton::Left);
    assert!(obj.dropped);
    let top = st.drop_top;
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -1).repaint);
    assert_eq!(st.drop_top, top + 1);
}

#[test]
fn listview_hit_test_follows_the_painted_rows_after_they_were_replaced() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 200, 120);
    // scrolled to the end of 30 rows, then the program replaces them by 8 (5 fit)
    let mut st = with_rows(30);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::End,
        NONE,
    );
    assert!(st.top > 20);
    st.rows = rows(8);
    let rep = Report::new(&obj, r, &face, &Assets::default(), &st);
    let shown = rep.page();
    assert!(shown < 8);
    let first = 8 - shown;
    let stale = st.top;
    // painting shows the rows from `first`; the label under the mouse is the one painted
    let (x, y) = (rep.rows.x + rep.caption_x() + 2, rep.rows.y + rep.rh + 3);
    assert_eq!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.label_at(&st, x, y),
        Some(first + 1)
    );
    assert_eq!(st.top, stale);
    // the wheel moves from what is shown: a line up at once
    let mut wheel = st.clone();
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .wheel(&mut wheel, 1)
            .repaint
    );
    assert_eq!(wheel.top, first - 1);
    // a held arrow of the bar steps from there too
    let bar = rep.vbar.unwrap();
    let (bx, by) = (bar.x + bar.w / 2, bar.y + 4);
    st.vbar.mouse_down(bar, true, &scrollbar::Range::lines(8, shown, first), bx, by);
    let later = Instant::now() + scrollbar::REPEAT_DELAY;
    let mut held = st.clone();
    let assets = Assets::default();
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &assets }
            .repeat(later, &mut held, bx, by)
            .repaint
    );
    assert_eq!(held.top, first - 1);
    // a horizontal position out of range is kept in range as well (at the top)
    (st.top, st.scroll_x) = (0, 500);
    assert_eq!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.label_at(&st, x, y),
        Some(1)
    );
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

fn with_rows(n: usize) -> ListViewState {
    ListViewState { rows: rows(n), ..Default::default() }
}

/// form.rs before the list view model (commit b2f9ef9).
fn old_listview(bmp: &mut Bitmap, r: Rect, obj: &ListView, face: &Face) {
    // since the client edge of 2 px (measured against comctl32 6)
    let area = theme::list_frame(bmp, r, color::WINDOW).inflate(-1, -1);
    if obj.report && obj.show_headers {
        let columns = columns(obj);
        bmp.with_clip(area, |b| {
            theme::header(b, Rect::new(0, 0, area.w, area.h), &columns, None, face)
        });
    }
}

#[test]
fn empty_listview_paints_as_before() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        let face = fonts.at(scale).dialog(false);
        for headers in [true, false] {
            let obj = listview(|l| l.show_headers = headers);
            let r = Rect::new(0, 0, 200, 120);
            let mut a = bitmap(r, scale);
            let mut b = bitmap(r, scale);
            ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.paint(
                &mut a,
                &Default::default(),
                Look {
                    fg: color::WINDOW_TEXT,
                    bg: color::WINDOW,
                    enabled: true,
                    focused: Ui::default().focused,
                    cues: Ui::default().cues,
                },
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
    let rep = Report::new(&obj, r, &face, &Assets::default(), &with_rows(30));
    // the font's height and 4 (Segoe UI 9)
    assert_eq!(rep.rh, 20);
    assert!(rep.vbar.is_some() && rep.hbar.is_none());
    let mut st = with_rows(30);
    let row_y = |i: i32| rep.rows.y + i * rep.rh + 3;
    let m = Mods::default();
    // a click on the text selects, on the check box toggles
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .press(&mut st, Press::click(60, row_y(2), MouseButton::Left))
            .changed
    );
    assert_eq!(
        (selected_row(&st), st.focus, st.rows[2].check),
        (Some(2), Some(2), RowCheck::Unchecked)
    );
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press::click(rep.rows.x + rep.check_x().0 + 4, row_y(2), MouseButton::Left),
    );
    assert_eq!(st.rows[2].check, RowCheck::Checked);
    // four states with `allow_grayed`: 1 -> 2 (data 0) -> 0, and 1 -> 3 with data
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        m,
    );
    assert_eq!(st.rows[2].check, RowCheck::InheritedUnchecked);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        m,
    );
    assert_eq!(st.rows[2].check, RowCheck::Unchecked);
    st.rows[2].inherited = true;
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        m,
    );
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        m,
    );
    assert_eq!(st.rows[2].check, RowCheck::InheritedChecked);
    // keys and the wheel
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::End,
        m,
    );
    assert_eq!((selected_row(&st), st.top), (Some(29), 30 - rep.page()));
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .wheel(&mut st, 3)
            .repaint
    );
    assert_eq!(st.top, 30 - rep.page() - 3);
    // a click below the rows unselects
    let mut few = with_rows(2);
    select_row(&mut few, Some(1));
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .press(&mut few, Press::click(60, 110, MouseButton::Left))
            .changed
    );
    assert_eq!(selected_row(&few), None);
    // focused: the caption of the first column highlighted, not the second column
    select_row(&mut few, Some(0));
    let mut ui = Ui { focused: true, ..Ui::default() };
    let y = rep.rows.y + 1;
    let paint = |ui: &Ui, obj: &ListView, few: &ListViewState| {
        let mut b = bitmap(r, 1);
        ListViewAt { lv: obj, r, face: &face, assets: &Assets::default() }.paint(
            &mut b,
            few,
            Look {
                fg: color::WINDOW_TEXT,
                bg: color::WINDOW,
                enabled: true,
                focused: ui.focused,
                cues: ui.cues,
            },
        );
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
    let mut st = with_rows(30);
    let rep = Report::new(&obj, r, &face, &Assets::default(), &st);
    let row_y = |i: i32| rep.rows.y + i * rep.rh + 3;
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 60, y: row_y(1), button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 60, y: row_y(3), button: MouseButton::Left, mods: SHIFT, clicks: 1 },
    );
    assert_eq!(selected_rows(&st), vec![1, 2, 3]);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 60, y: row_y(2), button: MouseButton::Left, mods: CTRL, clicks: 1 },
    );
    assert_eq!(selected_rows(&st), vec![1, 3]);
    // a right click on a selected row keeps the selection
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 60, y: row_y(3), button: MouseButton::Right, mods: NONE, clicks: 1 },
    );
    assert_eq!((selected_rows(&st), st.focus), (vec![1, 3], Some(3)));
    // Shift+Down from the anchor (2), Ctrl+Up moves only the focus
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Down,
        SHIFT,
    );
    assert_eq!(selected_rows(&st), vec![2, 3, 4]);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Up,
        CTRL,
    );
    assert_eq!((selected_rows(&st), st.focus), (vec![2, 3, 4], Some(3)));
    // Space toggles the focused row's check box, Ctrl+Space its selection
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        NONE,
    );
    assert_eq!(st.rows[3].check, RowCheck::Checked);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Space,
        CTRL,
    );
    assert_eq!(selected_rows(&st), vec![2, 4]);
    // typing searches the captions from the focused row
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.key_down(
        &mut st,
        Key::Home,
        NONE,
    );
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .text(&mut st, "Name 2")
            .changed
    );
    assert_eq!(selected_rows(&st), vec![2]);
    // a double click
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .press(
                &mut st,
                Press { x: 60, y: row_y(1), button: MouseButton::Left, mods: NONE, clicks: 2 }
            )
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
    let rep =
        Report::new(&obj, Rect::new(0, 0, 200, 120), &face, &Assets::default(), &with_rows(2));
    assert_eq!(rep.widths(), vec![80, 196 - 80]);
    assert!(rep.hbar.is_none());
    let rep =
        Report::new(&obj, Rect::new(0, 0, 200, 120), &face, &Assets::default(), &with_rows(30));
    assert_eq!(rep.widths(), vec![80, 196 - scrollbar::SIZE - 80]);
    assert!(rep.hbar.is_none());
    let rep =
        Report::new(&obj, Rect::new(0, 0, 100, 120), &face, &Assets::default(), &with_rows(2));
    assert_eq!(rep.widths(), vec![80, 30]);
}

/// A cell whose text is cut off gives its whole text as hint, with the cell's rect; a cell
/// whose text fits gives none.
#[test]
fn listview_cut_off_cell_gives_its_text() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 200, 120);
    let mut st = with_rows(2);
    let long = r"Fehler - DLL nicht gefunden: D:\FlexNet\flexnet32\flxapi32.dll".to_string();
    st.rows[0].cells = vec!["A".into(), long.clone()];
    st.rows[1].cells = vec!["B".into(), "kurz".into()];
    let rep = Report::new(&obj, r, &face, &Assets::default(), &st);
    let (x0, y0) = (rep.rows.x, rep.rows.y + 1);
    let at = |x, y| {
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .clipped_cell_at(&st, x, y)
    };
    let (text, cell) = at(x0 + 120, y0).unwrap();
    assert_eq!(text, long);
    assert_eq!((cell.x, cell.y, cell.w, cell.h), (x0 + 80, rep.rows.y, 100, rep.rh));
    assert_eq!(at(x0 + 120, y0 + rep.rh), None);
    assert_eq!(at(x0 + 10, y0), None);
    // the header and below the rows: none
    assert_eq!(at(x0 + 120, 2), None);
    assert_eq!(at(x0 + 120, y0 + 5 * rep.rh), None);
}

#[test]
fn listview_header_click_and_sizing() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 200, 120);
    let mut st = with_rows(3);
    let hy = 1 + 5;
    // a click on the second column
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 1 + 120, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, Some(1));
    // released elsewhere: no click
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 1 + 120, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.mouse_move(
        &mut st,
        1 + 120,
        hy + 60,
    );
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
    // dragging the divider after the second column: not below its `min_width`
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 1 + 181, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .mouse_move(&mut st, 1 + 100, hy)
            .repaint
    );
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
    assert_eq!(st.widths, vec![80, 30]);
    // after the first column
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 1 + 78, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.mouse_move(
        &mut st,
        1 + 108,
        hy,
    );
    listview_mouse_up(&mut st, MouseButton::Left);
    assert_eq!(st.widths, vec![110, 30]);
    // without `column_click`: no click
    let obj = listview(|l| l.column_click = false);
    let mut st = with_rows(3);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.press(
        &mut st,
        Press { x: 1 + 120, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).column, None);
}

/// A column dragged by its header goes where it is dropped, with its cells and its width; what
/// works on the first column goes on working on it.
#[test]
fn listview_columns_move_with_the_mouse() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    // (80, 100 and 60 wide)
    let mut obj = listview(|l| l.column_click = false);
    obj.columns.push(Column { width: 60, ..Column::default() });
    obj.checkboxes = true;
    let r = Rect::new(0, 0, 300, 120);
    let mut st = with_rows(3);
    let assets = Assets::default();
    let at = ListViewAt { lv: &obj, r, face: &face, assets: &assets };
    let hy = 2 + 5;
    let left = |x, y| Press { x, y, button: MouseButton::Left, mods: NONE, clicks: 1 };
    let drag = |st: &mut ListViewState, from: i32, to: (i32, i32)| {
        at.press(st, left(2 + from, hy));
        at.mouse_move(st, 2 + to.0, to.1);
        listview_mouse_up(st, MouseButton::Left)
    };
    // the first one behind the second, then to the end
    assert!(drag(&mut st, 40, (150, hy)).moved);
    assert_eq!(st.order, [1, 0, 2]);
    let out = drag(&mut st, 140, (290, hy));
    assert!(out.moved && out.repaint && out.column.is_none());
    assert_eq!(st.order, [1, 2, 0]);
    // onto itself, less than a drag, or far below the header: it stays
    for to in [(200, hy), (162, hy), (10, 100)] {
        assert!(!drag(&mut st, 200, to).moved, "{to:?}");
        assert_eq!((st.order.as_slice(), st.header), (&[1, 2, 0][..], None), "{to:?}");
    }
    // the divider and the pointer over it: of the column shown there (the second's)
    assert!(at.sizes_at(&st, 2 + 100, hy) && !at.sizes_at(&st, 2 + 80, hy));
    drag(&mut st, 100, (110, hy));
    assert_eq!(st.widths, [80, 110, 60]);
    // the first column, now at 170: its check box and its caption
    let y = Report::new(&obj, r, &face, &assets, &st).rows.y + 2;
    let checked = st.rows[0].check;
    at.press(&mut st, left(2 + 8, y));
    assert_eq!(st.rows[0].check, checked);
    at.press(&mut st, left(2 + 170 + 8, y));
    assert_ne!(st.rows[0].check, checked);
    assert_eq!((at.label_at(&st, 2 + 30, y), at.label_at(&st, 2 + 170 + 26, y)), (None, Some(0)));
    // back to the front; an order that does not name every column once counts for none
    assert!(drag(&mut st, 200, (5, hy)).moved);
    assert_eq!(st.order, [0, 1, 2]);
    for bad in [vec![0, 1], vec![0, 0, 1], vec![1, 2, 3]] {
        assert_eq!(ListViewState { order: bad, ..Default::default() }.shown_order(3), [0, 1, 2]);
    }
}

/// A row the program shows is scrolled into view, and only once: the wheel goes on from there.
#[test]
fn a_row_shown_is_scrolled_into_view() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 200, 120);
    let mut st = with_rows(30);
    let assets = Assets::default();
    let at = ListViewAt { lv: &obj, r, face: &face, assets: &assets };
    let rep = Report::new(&obj, r, &face, &assets, &st);
    let (page, last_row) = (rep.page(), rep.rows.y + (rep.page() as i32 - 1) * rep.rh + 2);
    show_row(&mut st, Some(20));
    // drawn there and found there before any input
    assert_eq!(at.label_at(&st, 2 + 10, last_row), Some(20));
    let mut other = with_rows(30);
    select_row(&mut other, Some(20));
    other.top = 21 - page;
    let mut drawn = [bitmap(r, 1), bitmap(r, 1)];
    let look = Look {
        fg: color::WINDOW_TEXT,
        bg: color::WINDOW,
        enabled: true,
        focused: true,
        cues: true,
    };
    at.paint(&mut drawn[0], &st, look);
    at.paint(&mut drawn[1], &other, look);
    assert!(drawn[0].pixels() == drawn[1].pixels());
    at.wheel(&mut st, 3);
    assert_eq!((st.top, st.show), (21 - page - 3, None));
    // one in view does not move the list
    let top = st.top;
    show_row(&mut st, Some(top + 1));
    at.wheel(&mut st, 0);
    assert_eq!(st.top, top);
    // filled again by itself, the list stays where it is
    select_row(&mut st, Some(0));
    at.wheel(&mut st, 0);
    assert_eq!(st.top, top);
}

/// A row dragged goes where it is dropped, if the list has `movable_rows`; held below the
/// rows, the list scrolls.
#[test]
fn listview_rows_move_with_the_mouse() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|l| {
        l.movable_rows = true;
        l.checkboxes = true;
    });
    let r = Rect::new(0, 0, 200, 120);
    let mut st = with_rows(30);
    let assets = Assets::default();
    let at = ListViewAt { lv: &obj, r, face: &face, assets: &assets };
    let rep = Report::new(&obj, r, &face, &assets, &st);
    // a little below the upper edge of a row shown
    let y = |row: i32| rep.rows.y + row * rep.rh + 2;
    let left = |x, y, clicks| Press { x, y, button: MouseButton::Left, mods: NONE, clicks };
    let drag = |st: &mut ListViewState, from: i32, to: (i32, i32)| {
        at.press(st, left(40, y(from), 1));
        at.mouse_move(st, to.0, to.1);
        listview_mouse_up(st, MouseButton::Left).row_moved
    };
    assert_eq!(drag(&mut st, 0, (40, y(3))), Some((0, 2)));
    assert_eq!(drag(&mut st, 3, (40, y(1))), Some((3, 1)));
    // onto itself, less than a drag, beside the list
    for to in [(60, y(2)), (60, y(3)), (42, y(2) + 2), (260, y(0))] {
        assert_eq!(drag(&mut st, 2, to), None, "{to:?}");
        assert_eq!(st.row_drag, None);
    }
    // not by the check box, nor with a double click
    for (x, clicks) in [(2 + 8, 1), (40, 2)] {
        at.press(&mut st, left(x, y(0), clicks));
        at.mouse_move(&mut st, 40, y(3));
        assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).row_moved, None);
    }
    // below the rows: a row at a time, not at every tick
    let (t0, ms) = (Instant::now(), Duration::from_millis);
    at.press(&mut st, left(40, y(0), 1));
    at.mouse_move(&mut st, 40, 300);
    for (after, top) in [(0, 1), (50, 1), (100, 2), (150, 2), (200, 3)] {
        at.repeat(t0 + ms(after), &mut st, 40, 300);
        assert_eq!(st.top, top, "{after} ms");
    }
    let end = 3 + rep.page();
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).row_moved, Some((0, end - 1)));
    // the end of the list is reached, and up again
    at.press(&mut st, left(40, y(0), 1));
    at.mouse_move(&mut st, 40, 300);
    for i in 0..60 {
        at.repeat(t0 + ms(1000 + 100 * i), &mut st, 40, 300);
    }
    assert!(matches!(st.row_drag, Some(RowDrag::Move { row: 3, to: Some(30), .. })));
    at.mouse_move(&mut st, 40, -50);
    for i in 0..60 {
        at.repeat(t0 + ms(9000 + 100 * i), &mut st, 40, -50);
    }
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).row_moved, Some((3, 0)));
    // a list without `movable_rows`
    let fixed = listview(|_| {});
    let at = ListViewAt { lv: &fixed, ..at };
    at.press(&mut st, left(40, y(0), 1));
    at.mouse_move(&mut st, 40, y(3));
    assert_eq!(listview_mouse_up(&mut st, MouseButton::Left).row_moved, None);
}

/// The divider of an `auto_size` column can be grabbed, but the column keeps the width the
/// others leave; dragging the divider before it gives it more or less of the width, down to its
/// `min_width` (then the view scrolls sideways).
#[test]
fn dragging_the_divider_of_an_auto_size_column() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|l| l.columns[1].auto_size = true);
    let r = Rect::new(0, 0, 200, 120);
    let mut st = with_rows(3);
    let shown = |st: &ListViewState| Report::new(&obj, r, &face, &Assets::default(), st).widths();
    assert_eq!(shown(&st), vec![80, 116]);
    let hy = 1 + 5;
    let drag = |st: &mut ListViewState, from: i32, to: i32| {
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .press(st, Press { x: from, y: hy, button: MouseButton::Left, mods: NONE, clicks: 1 });
        assert!(matches!(st.header, Some(HeaderDrag::Size { .. })), "{from}");
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.mouse_move(st, to, hy);
        assert_eq!(listview_mouse_up(st, MouseButton::Left).column, None);
    };
    // the auto-size column's own divider (at the right edge, x 2 + 196), smaller and larger
    for to in [150, 60, 199, 400] {
        drag(&mut st, 2 + 196 - 3, to);
        assert_eq!(shown(&st), vec![80, 116], "{to}");
        assert!(Report::new(&obj, r, &face, &Assets::default(), &st).hbar.is_none());
        assert_eq!(st.scroll_x, 0);
    }
    // the divider before it: the auto-size column takes what is left
    drag(&mut st, 2 + 80, 2 + 110);
    assert_eq!(shown(&st), vec![110, 86]);
    drag(&mut st, 2 + 110, 2 + 20);
    assert_eq!(shown(&st), vec![20, 176]);
    // too wide for the view: the auto-size column at its minimum, a horizontal bar
    drag(&mut st, 2 + 20, 2 + 250);
    assert_eq!(shown(&st), vec![250, 30]);
    assert!(Report::new(&obj, r, &face, &Assets::default(), &st).hbar.is_some());
}

/// The columns and lines with ink in a row of a 150 × 60 list view without header:
/// (runs of columns, first and last line), bitmap coordinates.
#[allow(clippy::type_complexity)]
fn row_ink(
    assets: &Assets,
    f: impl FnOnce(&mut ListView),
) -> Option<(Vec<(i32, i32)>, (i32, i32))> {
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
    let st = ListViewState { rows: vec![Row::new(["DB0XYZ".to_string()])], ..Default::default() };
    let mut b = bitmap(r, 1);
    ListViewAt { lv: &obj, r, face: &face, assets }.paint(
        &mut b,
        &st,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: Ui::default().focused,
            cues: Ui::default().cues,
        },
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
    // as a native list box (150 × 80, item 1 selected and focused) puts them: items as high
    // as the font (16 px, Segoe UI 9) from y 2, the selection over x 2..147, lines 18..33
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listbox(&["DB0XYZ", "DL1ABC", "DG1FAZ"], 1);
    let r = Rect::new(0, 0, 150, 80);
    let st = Default::default();
    let ui = Ui { focused: true, ..Ui::default() };
    let mut b = bitmap(r, 1);
    paint_listbox(
        &mut b,
        r,
        &obj,
        &st,
        &face,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: ui.focused,
            cues: ui.cues,
        },
    );
    let sel: Vec<i32> = (0..80).filter(|&y| b.get(75, y) == Some(color::HIGHLIGHT)).collect();
    assert_eq!((sel.first().copied(), sel.last().copied()), (Some(18), Some(33)));
    let xs: Vec<i32> = (0..150).filter(|&x| b.get(x, 20) == Some(color::HIGHLIGHT)).collect();
    assert_eq!((xs.first().copied(), xs.last().copied()), (Some(2), Some(147)));
}

#[test]
fn listview_rows_sit_where_comctl32_puts_them() {
    // as a comctl32 6 ListView puts them (the ink of Selawik a pixel right of the text):
    // the text from x 8, lines 8..16; a check box at 6..18 and the text from 24; a 12 × 13
    // small image (opaque columns 0..10) from 6, the text from 20
    let mut assets = Assets::default();
    let Some((runs, lines)) = row_ink(&assets, |_| {}) else { return };
    assert_eq!((runs[0].0, lines), (9, (8, 16)), "{runs:?}");
    let (runs, _) = row_ink(&assets, |l| l.checkboxes = true).unwrap();
    assert_eq!((runs[0], runs[1].0), ((6, 18), 25), "{runs:?}");
    let mut data = Vec::new();
    data.extend_from_slice(&crate::images::tests::bmp24(12, 13, |x, _| {
        if x <= 10 { Rgb::new(0, 0, 0) } else { crate::images::MASK_COLOR }
    }));
    assets.set_list(
        "small_test",
        crate::images::ImageList::from_bmp(&data, 12, crate::images::MASK_COLOR),
    );
    let (runs, _) = row_ink(&assets, |l| l.small_images = Some("small_test".into())).unwrap();
    assert_eq!((runs[0], runs[1].0), ((6, 16), 21), "{runs:?}");
}

#[test]
fn listview_horizontal_scrolling() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let obj = listview(|_| {});
    let r = Rect::new(0, 0, 150, 120);
    let (ui, mut st) = (Ui::default(), with_rows(3));
    let rep = Report::new(&obj, r, &face, &Assets::default(), &st);
    assert!(rep.hbar.is_some() && rep.vbar.is_none());
    assert_eq!(rep.hrange(0).max_pos(), 180 - 146);
    let hb = rep.hbar.unwrap();
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
        .press(&mut st, Press::click(hb.right() - 3, hb.y + 8, MouseButton::Left));
    assert_eq!(st.scroll_x, 1);
    listview_mouse_up(&mut st, MouseButton::Left);
    assert!(
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }
            .key_down(&mut st, Key::Right, Mods::default())
            .repaint
    );
    assert_eq!(st.scroll_x, 17);
    let mut b = bitmap(r, 1);
    ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.paint(
        &mut b,
        &st,
        Look {
            fg: color::WINDOW_TEXT,
            bg: color::WINDOW,
            enabled: true,
            focused: ui.focused,
            cues: ui.cues,
        },
    );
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

/// New items while the list is open: the text, the selected and the highlighted item stay, and
/// the list does not scroll away.
#[test]
fn combo_items_change_under_the_user() {
    let mut cb = combo(ComboStyle::DropDown, 12, 5);
    cb.text = "Port 5x".into();
    cb.dropped = true;
    cb.list.drop_hot = Some(6);
    cb.list.drop_top = 3;
    assert!(!update_items(&mut cb, &list_items(&combo(ComboStyle::DropDown, 12, 0))));
    let mut new = list_items(&cb);
    new.insert(0, "New".into());
    assert!(update_items(&mut cb, &new));
    assert_eq!((cb.selected, cb.list.drop_hot, cb.list.drop_top), (Some(6), Some(7), 4));
    assert!(cb.dropped);
    // gone: nothing selected or highlighted, the text stays; a short list starts at its top
    assert!(update_items(&mut cb, &["New", "Port 3"]));
    assert_eq!((cb.selected, cb.list.drop_hot, cb.list.drop_top), (None, None, 0));
    assert_eq!(cb.text, "Port 5x");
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
    let mut st = Default::default();
    assert!(combo_mouse_down(&mut obj, &mut st, MouseButton::Left).repaint);
    assert!(obj.dropped);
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
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -WHEEL_LINES).repaint);
    assert_eq!(st.drop_top, 3);
    // a click selects and closes
    dropdown_mouse_down(&mut obj, &mut st, rect, &face, 50, rect.y + 1 + 2);
    let out =
        dropdown_mouse_up(&mut obj, &mut st, rect, &face, 50, rect.y + 1 + 2, MouseButton::Left);
    assert!(out.changed && !obj.dropped);
    assert_eq!(selected(&obj), Some(3));
    // a click outside closes without a change
    combo_mouse_down(&mut obj, &mut st, MouseButton::Left);
    let out = dropdown_mouse_down(&mut obj, &mut st, rect, &face, 300, 5);
    assert!(out.repaint && !out.changed && !obj.dropped);
    assert_eq!(selected(&obj), Some(3));
    // the wheel on the closed box moves the selection
    assert!(combo_wheel_lines(&mut obj, &mut st, &face, -WHEEL_LINES).changed);
    assert_eq!(selected(&obj), Some(4));
}

#[test]
fn combo_keyboard() {
    let mut obj = combo(ComboStyle::DropDown, 12, -1);
    let mut st = Default::default();
    let m = Mods::default();
    let alt = Mods { alt: true, ..Mods::default() };
    // closed: Down selects and takes the text
    assert!(combo_key_down(&mut obj, &mut st, Key::Down, m).changed);
    assert_eq!((selected(&obj), Some(obj.text.as_str())), (Some(0), Some("Port 0")));
    assert_eq!(obj.edit.selection(), (0, 6));
    // Home and End belong to the edit of `DropDown`
    assert_eq!(combo_key_down(&mut obj, &mut st, Key::End, m), Response::default());
    // open, move, Escape: no change
    combo_key_down(&mut obj, &mut st, Key::Down, alt);
    assert!(obj.dropped);
    combo_key_down(&mut obj, &mut st, Key::End, m);
    assert_eq!((st.drop_hot, st.drop_top), (Some(11), 4));
    assert!(!combo_key_down(&mut obj, &mut st, Key::Escape, m).changed);
    assert!(!obj.dropped);
    assert_eq!(selected(&obj), Some(0));
    // F4 opens, Page Down, Enter: selected
    combo_key_down(&mut obj, &mut st, Key::F(4), m);
    combo_key_down(&mut obj, &mut st, Key::PageDown, m);
    assert_eq!(st.drop_hot, Some(7));
    assert!(combo_key_down(&mut obj, &mut st, Key::Enter, m).changed);
    assert_eq!((selected(&obj), Some(obj.text.as_str())), (Some(7), Some("Port 7")));
    assert!(combo_key_down(&mut obj, &mut st, Key::Up, m).changed);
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
    let mut st = Default::default();
    let mut clip = edit::MemoryClipboard::default();
    // typing completes to the first item, the completed part selected
    assert!(combo_text_input(&mut obj, &mut st, r, &face, "c").changed);
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM1"), Some(0)));
    assert_eq!(obj.edit.selection(), (1, 4));
    combo_text_input(&mut obj, &mut st, r, &face, "O");
    combo_text_input(&mut obj, &mut st, r, &face, "M");
    combo_text_input(&mut obj, &mut st, r, &face, "1");
    combo_text_input(&mut obj, &mut st, r, &face, "0");
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10"), Some(1)));
    // no item: the edit takes the text, no item selected
    combo_text_input(&mut obj, &mut st, r, &face, "x");
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10x"), None));
    // edit keys
    assert!(combo_text_key(&mut obj, &mut st, r, &face, Key::Backspace, NONE, &mut clip).changed);
    assert_eq!((Some(obj.text.as_str()), selected(&obj)), (Some("cOM10"), Some(1)));
    combo_text_key(&mut obj, &mut st, r, &face, Key::Home, SHIFT, &mut clip);
    combo_text_key(&mut obj, &mut st, r, &face, Key::Char('c'), CTRL, &mut clip);
    assert_eq!(clip.0.as_deref(), Some("cOM10"));
    // Down still selects items
    assert!(combo_text_key(&mut obj, &mut st, r, &face, Key::Down, NONE, &mut clip).changed);
    assert_eq!(Some(obj.text.as_str()), Some("Kiss"));
    // the mouse: the edit places the caret, the arrow opens the list
    let area = combo_edit_area(r);
    combo_press(
        &mut obj,
        &mut st,
        r,
        &face,
        Press { x: area.x + 3, y: 10, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    combo_release(&mut obj, r, &face, MouseButton::Left);
    assert!(!obj.dropped && !obj.edit.has_selection());
    combo_press(
        &mut obj,
        &mut st,
        r,
        &face,
        Press { x: 140, y: 10, button: MouseButton::Left, mods: NONE, clicks: 1 },
    );
    assert!(obj.dropped);
    // `DropDownList`: letters select
    let mut list = combo(ComboStyle::DropDownList, 12, -1);
    assert!(combo_text_input(&mut list, &mut st, r, &face, "p").changed);
    assert_eq!(selected(&list), Some(0));
}

#[test]
fn combo_text_paints_as_theme() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        let face = fonts.at(scale).dialog(false);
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

#[test]
fn sorted_lists_compare_as_windows_does() {
    // `LBS_SORT` compares with `lstrcmpi`: symbols first, letters with marks at their letter
    let obj = listbox_with(&["Ärger.txt", "b.txt", "_x.txt", "Z.txt", "az.txt"], -1, |l| {
        l.sorted = true
    });
    assert_eq!(list_items(&obj), ["_x.txt", "Ärger.txt", "az.txt", "b.txt", "Z.txt"]);
    let sorted = |items: &[&str]| {
        let obj = listbox_with(items, -1, |l| l.sorted = true);
        list_items(&obj)
    };
    // digits before letters, symbols before digits; "ß" as "ss"; hyphens count last
    assert_eq!(sorted(&["a1", "ab", "a b", "a.b", "a_b"]), ["a b", "a.b", "a_b", "a1", "ab"]);
    assert_eq!(sorted(&["st", "ß", "sr", "ss"]), ["sr", "ss", "ß", "st"]);
    assert_eq!(sorted(&["co-op", "cooq", "coop", "coo"]), ["coo", "coop", "co-op", "cooq"]);
    assert_eq!(sorted(&["äb", "ab", "ac", "áb"]), ["ab", "áb", "äb", "ac"]);
    // an inserted item finds its place
    let mut obj = listbox_with(&["Z.txt", "b.txt"], -1, |l| l.sorted = true);
    assert_eq!(add_item(&mut obj, "Ärger.txt"), 0);
}

#[test]
fn sorted_lists_store_their_items_in_order() {
    let names = ["b.txt", "Z.txt", "B.TXT", "Ärger.txt", "_x.txt", "a-b", "ab", "b.txt"];
    // all at once as one after the other; equal ones stay in the order given
    let mut all = ListBox { sorted: true, ..ListBox::default() };
    set_items(&mut all, &names);
    let mut each = ListBox { sorted: true, ..ListBox::default() };
    for n in names {
        add_item(&mut each, n);
    }
    assert_eq!(all.items, each.items);
    assert_eq!(all.items, ["_x.txt", "ab", "a-b", "Ärger.txt", "b.txt", "B.TXT", "b.txt", "Z.txt"]);
    // what is shown is what is stored
    assert_eq!(list_items(&all), all.items);
    // through the control: sorted, the selection set anew
    let mut c = crate::form::Control::new(
        "L",
        crate::widget::Kind::ListBox(ListBox { sorted: true, ..ListBox::default() }),
        Rect::new(0, 0, 100, 100),
    );
    c.set_items(&["m", "a", "z"], Some(1));
    assert_eq!(c.items(), ["a", "m", "z"]);
    assert_eq!(c.selected(), Some(1));
    // an unsorted list keeps the order given
    let mut plain = ListBox::default();
    set_items(&mut plain, &["m", "a"]);
    assert_eq!(plain.items, ["m", "a"]);
    // many items take no time to speak of (one sort, not one per item)
    let many: Vec<String> = (0..20_000).rev().map(|i| format!("file{i:05}.txt")).collect();
    let mut big = ListBox { sorted: true, ..ListBox::default() };
    set_items(&mut big, &many);
    assert_eq!((big.items[0].as_str(), big.items.len()), ("file00000.txt", 20_000));
}

/// The order of sorted lists against `lstrcmpi` of the system the tests run on.
#[cfg(windows)]
#[test]
fn sorted_lists_compare_as_lstrcmpi() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn lstrcmpiW(a: *const u16, b: *const u16) -> i32;
    }
    let system = |a: &str, b: &str| {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (a, b) = (wide(a), wide(b));
        // SAFETY: NUL-terminated strings that live across the call
        unsafe { lstrcmpiW(a.as_ptr(), b.as_ptr()) }.cmp(&0)
    };
    let names = [
        "Ärger.txt",
        "b.txt",
        "_x.txt",
        "Z.txt",
        "a.txt",
        "ab.txt",
        "äb.txt",
        "az.txt",
        r"C:\a\b.txt",
        r"C:\a b\a.txt",
        r"C:\a-b\a.txt",
        r"C:\a.b\a.txt",
        r"C:\a_b\a.txt",
        r"C:\ab\a.txt",
        r"C:\a\Z.txt",
        r"C:\A\c.txt",
        r"C:\a1\a.txt",
        r"D:\Daten\Übung 2.txt",
        r"D:\Daten\Uebung (1).txt",
        r"D:\Daten\übung 10.txt",
        r"D:\Daten\Straße.txt",
        r"D:\Daten\Strasse1.txt",
        r"D:\Daten\Strast.txt",
        "1.txt",
        "10.txt",
        "9.txt",
        "é.txt",
        "e.txt",
        "f.txt",
        "a+b",
        "a=b",
        "a~b",
        "a#b",
        "a b",
        "a!b",
        "a,b",
        "a;b",
        "a@b",
        "a[b",
        "a]b",
        "a^b",
        "a`b",
        "a{b",
        "a}b",
        "a$b",
        "a%b",
        "a&b",
        "a(b",
        "a)b",
    ];
    for a in names {
        for b in names {
            let ours = super::compare_items(a, b);
            let theirs = system(a, b);
            if theirs != std::cmp::Ordering::Equal {
                assert_eq!(ours, theirs, "{a:?} and {b:?}");
            }
        }
    }
}

#[test]
fn too_wide_cells_and_headers_end_in_an_ellipsis() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let r = Rect::new(0, 0, 200, 120);
    let paint = |name: &str, value: &str, header: &str| {
        let obj = listview(|l| l.columns[1].caption = header.into());
        let st = ListViewState {
            rows: vec![Row::new([name.to_string(), value.to_string()])],
            ..Default::default()
        };
        let mut b = bitmap(r, 1);
        let ui = Ui::default();
        ListViewAt { lv: &obj, r, face: &face, assets: &Assets::default() }.paint(
            &mut b,
            &st,
            Look {
                fg: color::WINDOW_TEXT,
                bg: color::WINDOW,
                enabled: true,
                focused: ui.focused,
                cues: ui.cues,
            },
        );
        b
    };
    let long = "Ein Text, der nicht in die Spalte passt";
    let rep = Report::new(&listview(|_| {}), r, &face, &Assets::default(), &Default::default());
    // the first column (80 wide) from its caption, the second (100 wide) with 6 px each side
    let name = theme::end_ellipsis(long, 80 - 2 - rep.caption_x(), &face);
    let value = theme::end_ellipsis(long, 100 - 12, &face);
    assert!(name.ends_with("...") && value.ends_with("...") && name.len() < value.len());
    assert!(face.text_width(&value) <= 88 && face.text_width(&name) <= 80);
    let a = paint(long, long, long);
    let b = paint(&name, &value, &value);
    assert!(a.pixels() == b.pixels());
    // what fits stays as it is
    assert_eq!(theme::end_ellipsis("Wert 1", 88, &face), "Wert 1");
    assert_eq!(theme::end_ellipsis(long, 2, &face), "E...");
}

/// What is typed while the list is open stays: Enter takes the item typed, not the one that was
/// highlighted before.
#[test]
fn enter_in_an_open_list_keeps_what_was_typed() {
    let Some(fonts) = fonts() else { return };
    let (face, r) = (face(&fonts), Rect::new(0, 0, 120, 21));
    let mut cb = combo(ComboStyle::DropDown, 12, 3);
    cb.text = "Port 3".into();
    let mut st = ComboState::default();
    drop_open(&mut cb, &mut st);
    assert_eq!(st.drop_hot, Some(3));
    cb.edit.select_all(&cb.text);
    combo_text_input(&mut cb, &mut st, r, &face, "DB0X");
    assert_eq!((cb.text.as_str(), st.drop_hot), ("DB0X", None));
    combo_key_down(&mut cb, &mut st, Key::Enter, Mods::default());
    assert_eq!((cb.text.as_str(), selected(&cb), cb.dropped), ("DB0X", None, false));
    // an item typed whole is highlighted and in view
    drop_open(&mut cb, &mut st);
    cb.auto_complete = false;
    cb.edit.select_all(&cb.text);
    combo_text_input(&mut cb, &mut st, r, &face, "port 11");
    assert_eq!((st.drop_hot, st.drop_top), (Some(11), 4));
}

/// A text the program sets is no longer the item selected before: selecting that item takes its
/// text again. (`Interaction` and the program go through `Control`.)
#[test]
fn a_text_set_by_the_program_changes_the_selected_item() {
    let mut cb = combo(ComboStyle::DropDown, 3, 0);
    cb.text = "Port 0".into();
    set_combo_text(&mut cb, "X");
    assert_eq!(selected(&cb), None);
    assert!(set_combo_index(&mut cb, Some(0)));
    assert_eq!(cb.text, "Port 0");
    set_combo_text(&mut cb, "Port 2");
    assert_eq!(selected(&cb), Some(2));
    // the same index with another text, as a program may leave them
    cb.text = "Y".into();
    assert!(set_combo_index(&mut cb, Some(2)));
    assert_eq!(cb.text, "Port 2");
    assert!(!set_combo_index(&mut cb, Some(2)));
}

/// Text typed inside the text goes where the caret is, also when an item begins with the text.
#[test]
fn a_combo_box_completes_only_what_is_typed_at_the_end() {
    let Some(fonts) = fonts() else { return };
    let (face, r) = (face(&fonts), Rect::new(0, 0, 120, 21));
    let mut cb = combo(ComboStyle::DropDown, 3, -1);
    cb.items = vec!["DB0ABC".into()];
    cb.text = "DBA".into();
    (cb.edit.caret, cb.edit.anchor) = (2, 2);
    combo_text_input(&mut cb, &mut Default::default(), r, &face, "0");
    assert_eq!((cb.text.as_str(), cb.edit.caret), ("DB0A", 3));
}

/// A list with no room for all its items above or below ends at the window's edge and scrolls;
/// the item the keys go to stays in view.
#[test]
fn a_long_list_stays_in_the_window() {
    let Some(fonts) = fonts() else { return };
    let face = face(&fonts);
    let bounds = Rect::new(0, 0, 300, 210);
    for y in [0, 60, 89, 120, 187, 205] {
        let r = dropdown_rect(Rect::new(12, y, 103, 23), 20, 40, &face, bounds);
        assert!(r.y >= 0 || r.h == face.height() + 2, "{y}: {r:?}");
        assert!(r.bottom() <= bounds.bottom() || r.h == face.height() + 2, "{y}: {r:?}");
    }
    let mut cb = combo(ComboStyle::DropDownList, 20, 19);
    cb.drop_count = 40;
    let mut st = ComboState::default();
    drop_open(&mut cb, &mut st);
    let rect = dropdown_rect(Rect::new(12, 89, 103, 23), 20, 40, &face, bounds);
    dropdown_fit(&cb, &mut st, rect, &face);
    let page = st.page.unwrap();
    assert!((1..20).contains(&page));
    assert_eq!(st.drop_top, 20 - page);
    combo_key_down(&mut cb, &mut st, Key::Home, Mods::default());
    assert_eq!((st.drop_hot, st.drop_top), (Some(0), 0));
    for _ in 0..page {
        combo_key_down(&mut cb, &mut st, Key::Down, Mods::default());
    }
    assert_eq!((st.drop_hot, st.drop_top), (Some(page), 1));
}

/// An item added to a sorted list with several selected ones leaves the same ones selected.
#[test]
fn add_item_keeps_the_marked_items() {
    let mut lb =
        listbox_with(&["b", "d", "f"], 2, |lb| (lb.sorted, lb.multi_select) = (true, true));
    lb.list.marked = [0, 2].into();
    lb.list.anchor = Some(2);
    assert_eq!(add_item(&mut lb, "c"), 1);
    assert_eq!(lb.list.marked, [0, 3].into());
    assert_eq!((selected(&lb), lb.list.anchor), (Some(3), Some(3)));
}
