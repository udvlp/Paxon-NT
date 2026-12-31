//! Menus of Paxon's main window, driven like a user would.

use paxon::forms::main::id as main_win;
use std::path::Path;
use std::time::Instant;
use widgets::bitmap::{Bitmap, Rect};
use widgets::color;
use widgets::font::Fonts;
use widgets::form::Control;
use widgets::input::{Answer, Event, Key, Mods, MouseButton};
use widgets::menu::*;
use widgets::toolbar::{self, BarLook, Item};

fn main_form() -> Option<(Control, Fonts)> {
    main_form_with(|_| {})
}

/// The main window built with the image lists `assets` registers.
fn main_form_with(assets: impl FnOnce(&mut widgets::images::Assets)) -> Option<(Control, Fonts)> {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    let fonts = Fonts::new(Some(&fon), &[]);
    fonts.update_assets(assets);
    Some((paxon::forms::main::build(i18n::Language::German, &fonts), fonts))
}

/// Centre of the bar item named `name`.
fn bar_item(m: &Menus, name: &str) -> (i32, i32) {
    for b in &m.bars {
        if let Some(e) = (0..b.items().len()).find(|&i| b.item_obj(i).unwrap().name == name) {
            let r = b.item_rects()[e];
            return (r.x + r.w / 2, r.y + r.h / 2);
        }
    }
    panic!("no bar item {name}");
}

/// Centre of entry `index` of popup `level`.
fn entry(st: &MenuState, m: &Menus, level: usize, index: usize) -> (i32, i32) {
    let r = st.entry_rect(m, level, index).unwrap();
    (r.x + r.w / 2, r.y + r.h / 2)
}

fn open_item(st: &MenuState) -> Option<usize> {
    st.bar_look(main_win::MENU_BAR).open
}

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };

fn click(name: &str) -> Vec<Event> {
    vec![Event::Click(name.into())]
}

#[test]
fn bars_of_the_main_window() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let names: Vec<&str> = m.bars.iter().map(|b| b.name()).collect();
    // in the order of the control tree: the channel bar's dock comes first in the main form
    assert_eq!(names, [main_win::CHANNEL_BAR, main_win::MENU_BAR, main_win::TOOLBAR]);
    let menu = m.bar(main_win::MENU_BAR).unwrap();
    assert!(menu.menu_bar);
    assert_eq!((menu.rect().x, menu.rect().y, menu.rect().w), (0, 0, form.rect.w));
    assert_eq!(m.bar(main_win::TOOLBAR).unwrap().rect().y, toolbar::ROW_HEIGHT);
    assert!(m.bar(main_win::CHANNEL_BAR).unwrap().rect().y > 2 * toolbar::ROW_HEIGHT);
}

#[test]
fn click_opens_and_the_release_keeps_it_open() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::CONNECTION_MENU);
    let o = st.mouse_down(&m, x, y, MouseButton::Left);
    assert!(o.handled && o.repaint);
    assert!(st.is_active());
    assert_eq!(open_item(&st), Some(1));
    assert_eq!(st.popup_rects().len(), 1);
    // below the button, overlapping its bottom row
    let r = st.popup_rects()[0];
    let b = m.bar(main_win::MENU_BAR).unwrap().item_rects()[1];
    assert_eq!((r.x, r.y), (b.x, b.bottom() - 1));
    let o = st.mouse_up(&m, x, y, MouseButton::Left);
    assert!(o.events.is_empty());
    assert!(st.is_active());
    // a second click on the open item closes it
    st.mouse_down(&m, x, y, MouseButton::Left);
    assert!(!st.is_active());
    assert_eq!(st.bar_look(main_win::MENU_BAR), BarLook::default());
}

#[test]
fn moving_across_the_bar_switches_menus() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::FILE_MENU);
    st.mouse_down(&m, x, y, MouseButton::Left);
    st.mouse_up(&m, x, y, MouseButton::Left);
    let (x, y) = bar_item(&m, main_win::EDIT_MENU);
    st.mouse_move(&m, x, y);
    assert_eq!(open_item(&st), Some(2));
    // separators of the bar are no items: the open menu stays
    st.mouse_move(&m, 1, y);
    assert_eq!(open_item(&st), Some(2));
}

#[test]
fn keys_right_and_down_skip_separators_enter_fires() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::FILE_MENU);
    st.mouse_down(&m, x, y, MouseButton::Left);
    st.key_down(&m, Key::Right, NONE);
    assert_eq!(open_item(&st), Some(1), "Right moves to Verbindung");
    // by keyboard the first entry is selected: Verbinden
    assert_eq!(st.popup_selection(), [Some(0)]);
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(1)]);
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(2)]);
    // separator skipped; the disabled "Lokales Echo" and "Zeichensatz" are selectable
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(4)]);
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(5)]);
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(7)]);
    st.key_down(&m, Key::Down, NONE);
    assert_eq!(st.popup_selection(), [Some(0)], "wraps around");
    st.key_down(&m, Key::Up, NONE);
    assert_eq!(st.popup_selection(), [Some(7)]);
    st.key_down(&m, Key::Home, NONE);
    st.key_down(&m, Key::Down, NONE);
    let o = st.key_down(&m, Key::Enter, NONE);
    assert_eq!(o.events, click(main_win::DISCONNECT_ITEM));
    assert!(!st.is_active());
}

#[test]
fn enter_on_a_disabled_entry_does_nothing() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    st.key_down(&m, Key::Char('u'), ALT);
    for _ in 0..3 {
        st.key_down(&m, Key::Down, NONE);
    }
    assert_eq!(st.popup_selection(), [Some(4)]);
    let o = st.key_down(&m, Key::Enter, NONE);
    assert!(o.events.is_empty());
    assert!(st.is_active());
}

#[test]
fn escape_closes_one_level_at_a_time() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    // Alt+U: Verbind&ung by keyboard
    let o = st.key_down(&m, Key::Char('u'), ALT);
    assert!(o.handled);
    assert_eq!(open_item(&st), Some(1));
    st.key_down(&m, Key::End, NONE);
    st.key_down(&m, Key::Right, NONE);
    assert_eq!(st.popup_selection(), [Some(7), Some(0)], "Pactor submenu, first entry");
    let (parent, sub) = (st.popup_rects()[0], st.popup_rects()[1]);
    assert_eq!(sub.x, parent.right() - 1);
    st.key_down(&m, Key::Escape, NONE);
    assert_eq!(st.popup_rects().len(), 1);
    st.key_down(&m, Key::Escape, NONE);
    assert!(st.popup_rects().is_empty());
    let look = st.bar_look(main_win::MENU_BAR);
    assert_eq!((look.open, look.keyboard), (None, Some(1)), "back on the bar");
    st.key_down(&m, Key::Escape, NONE);
    assert!(!st.is_active());
}

#[test]
fn f10_menu_mode_and_access_keys() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    st.key_down(&m, Key::F(10), NONE);
    assert!(st.is_active());
    let look = st.bar_look(main_win::MENU_BAR);
    assert_eq!((look.keyboard, look.open, look.cues), (Some(0), None, true));
    st.key_down(&m, Key::Right, NONE);
    assert_eq!(st.bar_look(main_win::MENU_BAR).keyboard, Some(1));
    // letters typed in menu mode: access keys of the bar, then of the menu
    st.text(&m, "x");
    assert_eq!(open_item(&st), Some(4), "E&xtras");
    let o = st.text(&m, "e");
    assert_eq!(o.events, click(main_win::SETTINGS_ITEM));
    assert!(!st.is_active());
    // F10 again leaves menu mode, as does Alt
    st.key_down(&m, Key::F(10), NONE);
    st.key_down(&m, Key::F(10), NONE);
    assert!(!st.is_active());
    st.alt_tap(&m);
    assert!(st.is_active());
    st.alt_tap(&m);
    assert!(!st.is_active());
    // the program losing the focus ends menu mode, with or without an open menu
    st.alt_tap(&m);
    assert!(st.close() && !st.is_active());
    st.key_down(&m, Key::F(10), NONE);
    st.text(&m, "x");
    assert_eq!(open_item(&st), Some(4));
    assert!(st.close() && !st.is_active() && open_item(&st).is_none());
    // the next letter is text again, no access key
    assert!(!st.text(&m, "x").handled);
}

#[test]
fn shortcuts_fire_without_an_open_menu() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    assert_eq!(st.shortcut(&m, Key::Char('c'), CTRL).as_deref(), Some(main_win::COPY_ITEM));
    assert_eq!(st.shortcut(&m, Key::Char('v'), CTRL).as_deref(), Some(main_win::PASTE_ITEM));
    assert_eq!(st.shortcut(&m, Key::Delete, NONE).as_deref(), Some(main_win::DELETE_ITEM));
    // Lokales Echo (Ctrl+E) is disabled
    assert_eq!(st.shortcut(&m, Key::Char('e'), CTRL), None);
    assert_eq!(st.shortcut(&m, Key::Char('c'), NONE), None);
    let o = st.key_down(&m, Key::Char('x'), CTRL);
    assert_eq!(o.events, click(main_win::CUT_ITEM));
    assert!(o.handled && !st.is_active());
    assert_eq!(st.key_down(&m, Key::Char('q'), CTRL), Answer::default());
}

#[test]
fn hover_highlights_and_rests_open_submenus() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::VIEW_MENU);
    let o = st.mouse_move(&m, x, y);
    assert!(o.handled && o.repaint);
    assert_eq!(st.bar_look(main_win::MENU_BAR).hot, Some(3));
    assert!(st.mouse_move(&m, 300, 200).repaint);
    assert_eq!(st.bar_look(main_win::MENU_BAR).hot, None);
    st.mouse_down(&m, x, y, MouseButton::Left);
    st.mouse_up(&m, x, y, MouseButton::Left);
    // "&Befehlsleiste" is a submenu: selected at once, opened after the delay
    let (ex, ey) = entry(&st, &m, 0, 3);
    st.mouse_move(&m, ex, ey);
    assert_eq!(st.popup_selection(), [Some(3)]);
    assert!(st.deadline().is_some());
    assert!(!st.tick(&m, Instant::now()));
    assert!(st.tick(&m, Instant::now() + SUBMENU_DELAY * 2));
    assert_eq!(st.popup_rects().len(), 2);
    // into the submenu and click an entry
    let (sx, sy) = entry(&st, &m, 1, 1);
    st.mouse_move(&m, sx, sy);
    assert_eq!(st.popup_selection(), [Some(3), Some(1)]);
    st.mouse_down(&m, sx, sy, MouseButton::Left);
    let o = st.mouse_up(&m, sx, sy, MouseButton::Left);
    assert_eq!(o.events, click(main_win::TOOLBAR_TEXT_RIGHT_ITEM));
    assert!(!st.is_active());
}

#[test]
fn click_on_a_submenu_entry_opens_it_at_once() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    st.open_menu(&m, main_win::VIEW_MENU);
    let (ex, ey) = entry(&st, &m, 0, 3);
    st.mouse_down(&m, ex, ey, MouseButton::Left);
    assert_eq!(st.popup_rects().len(), 2);
    // releasing on a submenu entry chooses nothing
    let o = st.mouse_up(&m, ex, ey, MouseButton::Left);
    assert!(o.events.is_empty() && st.is_active());
    // a click outside closes everything and is swallowed
    let o = st.mouse_down(&m, 400, 200, MouseButton::Left);
    assert!(o.handled && o.events.is_empty());
    assert!(!st.is_active());
}

#[test]
fn toolbar_buttons_press_and_click() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::CONNECT_BUTTON);
    st.mouse_move(&m, x, y);
    assert_eq!(st.bar_look(main_win::TOOLBAR).hot, Some(0));
    st.mouse_down(&m, x, y, MouseButton::Left);
    assert_eq!(st.bar_look(main_win::TOOLBAR).pressed, Some(0));
    assert!(!st.is_active());
    // released elsewhere: no click
    st.mouse_move(&m, 300, 200);
    assert_eq!(st.bar_look(main_win::TOOLBAR).hot, None);
    assert!(st.mouse_up(&m, 300, 200, MouseButton::Left).events.is_empty());
    st.mouse_down(&m, x, y, MouseButton::Left);
    let o = st.mouse_up(&m, x, y, MouseButton::Left);
    assert_eq!(o.events, click(main_win::CONNECT_BUTTON));
    assert_eq!(st.bar_look(main_win::TOOLBAR).pressed, None);
    // outside the bars the mouse is not the menus' business
    assert!(!st.mouse_down(&m, 300, 200, MouseButton::Left).handled);
}

#[test]
fn submenus_flip_left_and_up_at_the_bounds() {
    let Some((form, fonts)) = main_form() else { return };
    let mut m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    st.key_down(&m, Key::Char('u'), ALT);
    let parent = st.popup_rects()[0];
    // no room to the right but on the left, and the bottom close below the Pactor entry
    m.bounds = Rect::new(-500, 0, parent.right() + 10 + 500, parent.bottom());
    st.key_down(&m, Key::End, NONE);
    st.key_down(&m, Key::Right, NONE);
    let sub = st.popup_rects()[1];
    let anchor = parent.x + 1;
    assert_eq!(sub.right(), anchor, "to the left of the entry");
    assert_eq!(sub.bottom(), m.bounds.bottom(), "moved up");
}

#[test]
fn painting_matches_the_static_open_menu() {
    let Some((form, fonts)) = main_form() else { return };
    let mut static_form = form.clone();
    assert!(static_form.open_menu(main_win::CONNECTION_MENU));
    let expected = static_form.render(&fonts);

    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    assert!(st.open_menu(&m, main_win::CONNECTION_MENU));
    let mut bmp = form.render(&fonts);
    let bar = m.bar(main_win::MENU_BAR).unwrap();
    // the dock's colour, the main window's
    bmp.fill_rect(bar.rect(), toolbar::TOOLBAR_COLOR);
    toolbar::paint_bar(
        &mut bmp,
        bar.rect(),
        bar.items(),
        &m.face,
        true,
        &st.bar_look(main_win::MENU_BAR),
    );
    st.paint_popups(&m, &mut bmp);
    assert!(expected.pixels() == bmp.pixels());
}

#[test]
fn painting_hot_items() {
    let Some((form, fonts)) = main_form() else { return };
    let m = Menus::new(&form, &fonts);
    let mut st = MenuState::new();
    st.key_down(&m, Key::Char('u'), ALT);
    let mut bmp = Bitmap::new(m.bounds.w as u32, m.bounds.h as u32, color::BTN_FACE);
    st.paint_popups(&m, &mut bmp);
    let p = st.popup_rects()[0];
    let slot = toolbar::popup_item_rects(
        p,
        &toolbar::items(
            m.bar(main_win::MENU_BAR).unwrap().toolbar().items[1].submenu.as_deref().unwrap(),
            &toolbar::View::default(),
        ),
        &m.face,
        false,
    )[0];
    // Office XP selection: highlight frame, light blue body, from the image strip on
    assert_eq!(bmp.get(slot.x + 1, slot.y + 3), Some(color::HIGHLIGHT));
    assert_eq!(bmp.get(slot.x + 2, slot.y + 1), Some(HOT_FACE));
    assert_eq!(bmp.get(slot.x, slot.y + 3), Some(toolbar::TOOLBAR_COLOR));

    // a hot bar button
    let mut st = MenuState::new();
    let (x, y) = bar_item(&m, main_win::DISCONNECT_BUTTON);
    st.mouse_move(&m, x, y);
    let bar = m.bar(main_win::TOOLBAR).unwrap();
    toolbar::paint_bar(
        &mut bmp,
        bar.rect(),
        bar.items(),
        &m.face,
        false,
        &st.bar_look(main_win::TOOLBAR),
    );
    let b = bar.item_rects()[1];
    assert_eq!(bmp.get(b.x, b.y), Some(color::HIGHLIGHT));
    assert_eq!(bmp.get(b.x + 1, b.y + 1), Some(HOT_FACE));
}

const HOT_FACE: widgets::Rgb = widgets::Rgb::hex(0xB3D7F3);

/// An image list of `n` single-coloured images `w` × `h`.
fn solid_list(w: i32, h: i32, n: usize) -> widgets::images::ImageList {
    let g = widgets::glyph::Glyph::masked(
        w,
        h,
        vec![color::Rgb::new(0, 0, 128); (w * h) as usize],
        widgets::images::MASK_COLOR,
    );
    widgets::images::ImageList { width: w, height: h, images: vec![g; n], vector: None }
}

#[test]
fn bars_with_images_take_their_rows_from_the_items() {
    let Some((form, fonts)) = main_form_with(|a| {
        a.set_list(main_win::TOOLBAR_IMAGES, Some(solid_list(16, 16, 20)));
        a.set_list(main_win::CHANNEL_IMAGES, Some(solid_list(10, 13, 3)));
    }) else {
        return;
    };
    let m = Menus::new(&form, &fonts);
    // an image of 16 beside the text 16 + 6 high, the bar's frame 2 + 2
    let bar = m.bar(main_win::TOOLBAR).unwrap();
    assert_eq!((bar.rect().y, bar.rect().h), (toolbar::ROW_HEIGHT, 26));
    // the channel buttons show no image without `image_index` in the main form
    assert_eq!(m.bar(main_win::CHANNEL_BAR).unwrap().rect().h, toolbar::ROW_HEIGHT);
    // an image takes the width of 16 + 1 beside the text, which gets a pixel more at its right
    let plain = toolbar::item(&bar.toolbar().items[0], &Default::default());
    let with_image = &bar.items()[0];
    let w = |i: &[Item]| toolbar::bar_width(i, &m.face) - toolbar::bar_width(&[], &m.face);
    assert_eq!(w(std::slice::from_ref(with_image)), w(&[plain]) + 18);
    // `over_text`: image above the text, the row 16 + 15 + 6 + 4 high
    let view =
        toolbar::View { images: fonts.assets().list(main_win::TOOLBAR_IMAGES), over_text: true };
    assert_eq!(toolbar::bar_height(&toolbar::items(&bar.toolbar().items, &view), &m.face), 41);
}
