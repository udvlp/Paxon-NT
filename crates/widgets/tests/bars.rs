//! Bars that do not fit their dock: the menu bar and the channel bar wrap onto further lines
//! and their dock (and a panel that fits its dock) grows; a toolbar puts the rest behind a
//! chevron whose menu runs them.

use widgets::input::{Event, MouseButton};
use widgets::menu::{MenuState, Menus};
use widgets::toolbar;
use widgets::widget::*;
use widgets::{Control, Fonts, Rect, color};

fn button(name: &str, submenu: bool) -> MenuItem {
    MenuItem {
        name: name.into(),
        caption: format!("&{name}"),
        submenu: submenu
            .then(|| vec![MenuItem { name: format!("{name}_sub"), ..Default::default() }]),
        ..Default::default()
    }
}

fn separator(name: &str) -> MenuItem {
    MenuItem { name: name.into(), separator: true, ..Default::default() }
}

/// A window `w` wide: a dock with a wrapping menu bar and a toolbar with a chevron at the top,
/// a panel at the bottom that fits its dock with a wrapping bar.
fn form(w: i32, fonts: &Fonts) -> Control {
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, w, 300));
    form.child(
        "top",
        Kind::Dock(vec![
            Toolbar {
                name: "menu".into(),
                menu_bar: true,
                stretch: true,
                shrink: Shrink::Wrap,
                items: ["Datei", "Verbindung", "Bearbeiten", "Ansicht", "Extras", "Hilfe"]
                    .iter()
                    .map(|n| button(n, true))
                    .collect(),
                ..Default::default()
            },
            Toolbar {
                name: "tools".into(),
                row: 1,
                items: vec![
                    button("Verbinden", false),
                    button("Trennen", false),
                    separator("sep"),
                    button("Senden", false),
                    button("Speichern", false),
                    button("Stopp", false),
                ],
                ..Default::default()
            },
        ]),
        Rect::new(0, 0, w, 50),
        |_| {},
    );
    form.child(
        "bottom",
        Kind::Panel(Panel { fit_dock: true, ..Default::default() }),
        Rect::new(0, 275, w, 25),
        |c| {
            c.align = widgets::form::Align::Bottom;
            c.child(
                "channels",
                Kind::Dock(vec![Toolbar {
                    name: "chan".into(),
                    shrink: Shrink::Wrap,
                    items: (1..=12).map(|n| button(&format!("Kanal{n}"), false)).collect(),
                    ..Default::default()
                }]),
                Rect::new(0, 0, w, 26),
                |_| {},
            );
        },
    );
    form.layout(fonts);
    form
}

fn fonts() -> Fonts {
    let fon =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[])
}

#[test]
fn wide_enough_everything_on_one_row() {
    let fonts = fonts();
    let form = form(2000, &fonts);
    let m = Menus::new(&form, &fonts);
    assert_eq!(form.find("top").unwrap().rect.h, 2 * toolbar::ROW_HEIGHT);
    let bottom = form.find("bottom").unwrap().rect;
    assert_eq!((bottom.y, bottom.h), (300 - toolbar::ROW_HEIGHT, toolbar::ROW_HEIGHT));
    for b in &m.bars {
        let l = b.layout();
        assert!(l.chevron.is_empty() && l.hidden.is_empty(), "{}", b.name());
        assert!(l.rects.iter().all(|r| r.y == b.rect().y + 2), "{}", b.name());
    }
}

#[test]
fn narrow_bars_wrap_and_the_panel_follows() {
    let fonts = fonts();
    let form = form(150, &fonts);
    let m = Menus::new(&form, &fonts);
    let menu = m.bar("menu").unwrap();
    let rects = menu.item_rects();
    // several lines, each item inside the bar, the bar reaching across the dock
    let lines: std::collections::BTreeSet<i32> = rects.iter().map(|r| r.y).collect();
    assert!(lines.len() > 1);
    assert_eq!((menu.rect().x, menu.rect().w), (0, 150));
    assert_eq!(menu.rect().h, 2 * 2 + lines.len() as i32 * (toolbar::ROW_HEIGHT - 4));
    for r in rects {
        assert!(
            r.x >= menu.rect().x
                && r.right() <= menu.rect().right()
                && r.bottom() <= menu.rect().bottom()
        );
    }
    let top = form.find("top").unwrap().rect;
    let tools = m.bar("tools").unwrap();
    assert_eq!(top.h, menu.rect().h + tools.rect().h);
    // the channel bar wraps, its panel is as high as its dock and keeps its bottom
    let chan = m.bar("chan").unwrap();
    assert!(chan.rect().h > toolbar::ROW_HEIGHT);
    let bottom = form.find("bottom").unwrap().rect;
    assert_eq!(bottom.h, chan.rect().h);
    assert_eq!(bottom.bottom(), 300);
    // the dock gets narrower again: back to one row
    let mut form = form;
    form.set_size(2000, 300, &fonts);
    assert_eq!(form.find("bottom").unwrap().rect.h, toolbar::ROW_HEIGHT);
    assert_eq!(form.find("top").unwrap().rect.h, 2 * toolbar::ROW_HEIGHT);
}

#[test]
fn a_separator_that_starts_a_wrapped_line_takes_no_room() {
    let fonts = fonts();
    let face = widgets::menu::menu_face(&fonts);
    let items: Vec<toolbar::Item> = [button("Eins", false), separator("s"), button("Zwei", false)]
        .iter()
        .map(|m| toolbar::item(m, &Default::default()))
        .collect();
    let first = toolbar::bar_width(&items[..1], &face);
    let l = toolbar::bar_layout(Rect::new(0, 0, first, 50), &items, &face, Shrink::Wrap);
    assert!(l.rects[1].is_empty());
    assert_eq!(l.rects[2].x, 2);
    assert!(l.rects[2].y > l.rects[0].y);
    // on the second line, as without the separator (no empty line for it)
    let plain = [items[0].clone(), items[2].clone()];
    let p = toolbar::bar_layout(Rect::new(0, 0, first, 50), &plain, &face, Shrink::Wrap);
    assert_eq!(l.rects[2], p.rects[1]);
}

#[test]
fn the_chevron_runs_the_items_that_do_not_fit() {
    let fonts = fonts();
    let form = form(150, &fonts);
    let m = Menus::new(&form, &fonts);
    let tools = m.bar("tools").unwrap();
    let l = tools.layout();
    assert_eq!(l.chevron.w, toolbar::CHEVRON_SIZE);
    assert_eq!(l.chevron.right(), tools.rect().right() - 2);
    assert!(!l.hidden.is_empty());
    for (i, r) in l.rects.iter().enumerate() {
        assert_eq!(r.is_empty(), l.hidden.contains(&i), "item {i}");
        assert!(r.is_empty() || r.right() <= l.chevron.x);
    }
    // no separator before the chevron
    let shown = l.rects.iter().rposition(|r| !r.is_empty()).unwrap();
    assert_ne!(tools.items()[shown], toolbar::Item::Separator);

    // the arrows in the text colour
    let bmp = form.render(&fonts);
    let c = l.chevron;
    assert_eq!(bmp.get((c.x + c.right() + 1 - 8) / 2, c.y + 4), Some(color::BTN_TEXT));

    // pressed, it opens a menu of the hidden items (without separators at its ends)
    let mut st = MenuState::new();
    let (x, y) = (c.x + c.w / 2, c.y + c.h / 2);
    let hidden: Vec<String> = l
        .hidden
        .iter()
        .filter_map(|&i| tools.item_obj(i))
        .filter(|o| !o.separator)
        .map(|o| o.name.clone())
        .collect();
    let out = st.mouse_down(&m, x, y, MouseButton::Left);
    assert!(out.handled && st.is_active());
    assert!(st.bar_look("tools").chevron_open);
    assert_eq!(st.popup_rects().len(), 1);
    let entries = (0..).take_while(|&i| st.entry_rect(&m, 0, i).is_some()).count();
    assert_eq!(entries, hidden.len());
    st.mouse_up(&m, x, y, MouseButton::Left);
    assert!(st.is_active(), "the release of the opening click chooses nothing");
    let e = st.entry_rect(&m, 0, 0).unwrap();
    let (ex, ey) = (e.x + e.w / 2, e.y + e.h / 2);
    st.mouse_move(&m, ex, ey);
    st.mouse_down(&m, ex, ey, MouseButton::Left);
    let out = st.mouse_up(&m, ex, ey, MouseButton::Left);
    assert_eq!(out.events, vec![Event::Click(hidden[0].clone().into())]);
    assert!(!st.is_active());
}

/// A bar's menu taller than the window opens neither below nor above its button but from
/// the window's top, over the bar; the entries below the window are reached by the keyboard.
#[test]
fn a_bar_menu_taller_than_the_window_starts_at_its_top() {
    let fonts = fonts();
    let mut form = form(2000, &fonts);
    let tall: Vec<MenuItem> = (0..40).map(|i| button(&format!("Eintrag{i}"), false)).collect();
    for (dock, item) in [("top", "Datei"), ("channels", "Kanal3")] {
        let Kind::Dock(bars) = &mut form.find_mut(dock).unwrap().kind else { panic!("{dock}") };
        let it = bars[0].items.iter_mut().find(|i| i.name == item).unwrap();
        it.submenu = Some(tall.clone());
    }
    let m = Menus::new(&form, &fonts);
    for (bar, item) in [("menu", "Datei"), ("chan", "Kanal3")] {
        let b = m.bar(bar).unwrap();
        let i = (0..b.items().len()).find(|&i| b.item_obj(i).unwrap().name == item).unwrap();
        let button = b.item_rects()[i];
        let mut st = MenuState::new();
        assert!(st.open_menu(&m, item));
        let r = st.popup_rects()[0];
        assert_eq!((r.x, r.y), (button.x, 0), "{item}");
        assert!(r.h > 300, "{item}: {r:?}");
        let mut bmp = form.render(&fonts);
        st.paint_popups(&m, &mut bmp);
        st.key_down(&m, widgets::input::Key::End, widgets::input::Mods::default());
        assert_eq!(st.popup_selection(), [Some(39)]);
        let out = st.key_down(&m, widgets::input::Key::Enter, widgets::input::Mods::default());
        assert_eq!(out.events, vec![Event::Click("Eintrag39".into())]);
    }
}

/// A window with a menu bar that puts the items that do not fit behind a chevron.
fn chevron_menu_form(w: i32, fonts: &Fonts) -> Control {
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, w, 300));
    form.child(
        "top",
        Kind::Dock(vec![Toolbar {
            name: "menu".into(),
            menu_bar: true,
            items: ["Datei", "Verbindung", "Bearbeiten", "Ansicht", "Extras", "Hilfe"]
                .iter()
                .map(|n| button(n, true))
                .collect(),
            ..Default::default()
        }]),
        Rect::new(0, 0, w, 25),
        |_| {},
    );
    form.layout(fonts);
    form
}

#[test]
fn an_access_key_reaches_a_menu_behind_the_chevron() {
    use widgets::input::{Key, Mods};
    let fonts = fonts();
    let form = chevron_menu_form(150, &fonts);
    let m = Menus::new(&form, &fonts);
    let menu = m.bar("menu").unwrap();
    let l = menu.layout();
    assert!(l.hidden.contains(&5), "{:?}", l.hidden);
    let mut st = MenuState::new();
    let out = st.key_down(&m, Key::Char('h'), Mods { alt: true, ..Mods::default() });
    assert!(out.handled && st.is_active());
    // the chevron's menu below the chevron with the item selected, and the item's menu
    assert!(st.bar_look("menu").chevron_open);
    let rects = st.popup_rects();
    assert_eq!(rects.len(), 2, "{rects:?}");
    assert_eq!(rects[0].y, l.chevron.bottom() - 1);
    let entry = l.hidden.iter().position(|&i| i == 5).unwrap();
    assert_eq!(st.popup_selection()[0], Some(entry));
    let e = st.entry_rect(&m, 0, entry).unwrap();
    assert_eq!(rects[1].y, e.y);
    // Enter runs the first entry of the item's menu
    let out = st.key_down(&m, Key::Enter, Mods::default());
    assert_eq!(out.events, vec![Event::Click("Hilfe_sub".into())]);
    assert!(!st.is_active());
}

#[test]
fn the_chevron_is_hot_under_the_mouse_and_a_second_click_closes_its_menu() {
    let fonts = fonts();
    let form = form(150, &fonts);
    let m = Menus::new(&form, &fonts);
    let c = m.bar("tools").unwrap().layout().chevron;
    let (x, y) = (c.x + c.w / 2, c.y + c.h / 2);
    let mut st = MenuState::new();
    st.mouse_move(&m, x, y);
    assert!(st.bar_look("tools").chevron_hot);
    st.mouse_down(&m, x, y, MouseButton::Left);
    st.mouse_up(&m, x, y, MouseButton::Left);
    assert!(st.is_active());
    st.mouse_down(&m, x, y, MouseButton::Left);
    assert!(!st.is_active());
    assert!(st.mouse_leave() || !st.bar_look("tools").chevron_hot);
}

#[test]
fn the_chevron_menu_works_with_the_keyboard() {
    use widgets::input::{Key, Mods};
    let fonts = fonts();
    let form = form(150, &fonts);
    let m = Menus::new(&form, &fonts);
    let tools = m.bar("tools").unwrap();
    let l = tools.layout();
    let hidden: Vec<String> = l
        .hidden
        .iter()
        .filter_map(|&i| tools.item_obj(i))
        .filter(|o| !o.separator)
        .map(|o| o.name.clone())
        .collect();
    assert!(hidden.len() >= 2, "{hidden:?}");
    let c = l.chevron;
    let (x, y) = (c.x + c.w / 2, c.y + c.h / 2);
    let open = |st: &mut MenuState| {
        st.mouse_down(&m, x, y, MouseButton::Left);
        st.mouse_up(&m, x, y, MouseButton::Left);
        assert!(st.is_active());
    };
    let none = Mods::default();
    // arrow keys and Enter
    let mut st = MenuState::new();
    open(&mut st);
    st.key_down(&m, Key::Down, none);
    st.key_down(&m, Key::Down, none);
    st.key_down(&m, Key::Up, none);
    let out = st.key_down(&m, Key::Enter, none);
    assert_eq!(out.events, vec![Event::Click(hidden[0].clone().into())]);
    assert!(!st.is_active());
    // an access key: shared by several entries it selects the next one, Enter runs it
    let mut st = MenuState::new();
    open(&mut st);
    let key = hidden[1].chars().next().unwrap().to_lowercase().to_string();
    let first = hidden[0].chars().next().unwrap().to_lowercase().to_string();
    let times = if key == first { 2 } else { 1 };
    let mut out = None;
    for _ in 0..times {
        out = Some(st.text(&m, &key));
    }
    if st.is_active() {
        out = Some(st.key_down(&m, Key::Enter, none));
    }
    assert_eq!(out.unwrap().events, vec![Event::Click(hidden[1].clone().into())]);
    // Left and right select the neighbouring items on the bar, cyclic, past separators and
    // not those behind the chevron; the menu stays open and Enter still runs its entry
    let shown: Vec<usize> = (0..tools.items().len())
        .filter(|&i| !l.hidden.contains(&i) && tools.items()[i] != toolbar::Item::Separator)
        .collect();
    assert!(shown.len() >= 2, "{shown:?}");
    let mut st = MenuState::new();
    open(&mut st);
    assert_eq!(st.bar_look("tools").keyboard, None);
    st.key_down(&m, Key::Right, none);
    assert_eq!(st.bar_look("tools").keyboard, Some(shown[0]));
    st.key_down(&m, Key::Right, none);
    assert_eq!(st.bar_look("tools").keyboard, Some(shown[1]));
    st.key_down(&m, Key::Left, none);
    st.key_down(&m, Key::Left, none);
    assert_eq!(st.bar_look("tools").keyboard, Some(*shown.last().unwrap()));
    assert!(st.bar_look("tools").chevron_open);
    assert_eq!(st.popup_rects().len(), 1);
    st.key_down(&m, Key::Down, none);
    let out = st.key_down(&m, Key::Enter, none);
    assert_eq!(out.events, vec![Event::Click(hidden[0].clone().into())]);
    // from the bar's start Left goes to its last item
    let mut st = MenuState::new();
    open(&mut st);
    st.key_down(&m, Key::Left, none);
    assert_eq!(st.bar_look("tools").keyboard, Some(*shown.last().unwrap()));
    // Escape closes it
    let mut st = MenuState::new();
    open(&mut st);
    st.key_down(&m, Key::Escape, none);
    assert!(!st.is_active());
    assert!(!st.bar_look("tools").chevron_open);
}
