//! Context menus (`PopupMenu`, the Windows edit menu, menus the program builds) and IME
//! compositions on a small form built here.

use widgets::edit::MemoryClipboard;
use widgets::input::{Event, Key, Mods, MouseButton};
use widgets::interact::{Interaction, find_path, origin};
use widgets::{Control, Fonts, Rect};

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };

fn form(fonts: &widgets::Fonts) -> widgets::Control {
    use widgets::widget::*;
    use widgets::{Control, Rect};
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 400, 300));
    form.child(
        "E",
        Kind::Edit(Edit { text: "hallo".into(), word_wrap: false, ..Default::default() }),
        Rect::new(10, 10, 120, 21),
        |c| {
            c.tab_order = Some(0);
        },
    );
    form.child("P", Kind::Panel(Panel::default()), Rect::new(10, 50, 380, 240), |c| {
        c.tab_order = Some(1);
        c.popup_menu = Some("panel_menu".into());
        c.menus = vec![PopupMenu {
            name: "panel_menu".into(),
            items: vec![
                MenuItem { name: "one".into(), caption: "&Eins".into(), ..Default::default() },
                MenuItem {
                    name: "separator".into(),
                    caption: "-".into(),
                    separator: true,
                    ..Default::default()
                },
                MenuItem {
                    name: "two".into(),
                    caption: "&Zwei".into(),
                    submenu: Some(vec![MenuItem {
                        name: "two_sub".into(),
                        caption: "&Unter".into(),
                        ..Default::default()
                    }]),
                    ..Default::default()
                },
                MenuItem {
                    name: "three".into(),
                    caption: "&Drei".into(),
                    enabled: false,
                    ..Default::default()
                },
            ],
            ..Default::default()
        }];
        c.child(
            "E2",
            Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
            Rect::new(10, 10, 120, 21),
            |c| {
                c.tab_order = Some(0);
                c.popup_menu = Some("panel_menu".into());
            },
        );
        c.child("IL", Kind::InputLine(Box::default()), Rect::new(10, 40, 200, 60), |c| {
            c.tab_order = Some(1);
        });
    });
    form.layout(fonts);
    form
}

fn setup() -> (Control, Fonts, Interaction) {
    let fonts = Fonts::new(None, &[]);
    let mut form = form(&fonts);
    let mut ia = Interaction::new(&mut form);
    ia.set_clipboard(MemoryClipboard(Some("xy".into())));
    (form, fonts, ia)
}

fn right_click(
    ia: &mut Interaction,
    form: &mut Control,
    fonts: &Fonts,
    (x, y): (i32, i32),
) -> Vec<Event> {
    let mut events = ia.mouse_down(form, fonts, x, y, MouseButton::Right, NONE);
    events.extend(ia.mouse_up(form, fonts, x, y, MouseButton::Right, NONE));
    events
}

fn rect_of(form: &Control, name: &str) -> Rect {
    let (x, y) = origin(form, &find_path(form, name).unwrap());
    let c = form.find(name).unwrap();
    Rect::new(x, y, c.rect.w, c.rect.h)
}

fn text(form: &Control, name: &str) -> String {
    match &form.find(name).unwrap().kind {
        widgets::widget::Kind::Edit(e) => e.text.clone(),
        _ => String::new(),
    }
}

#[test]
fn popup_menu_opens_on_right_click_and_reports_clicks() {
    let (mut form, fonts, mut ia) = setup();
    let closed = ia.render(&form, &fonts);
    // a right click on the panel shows its popup menu one pixel up and left of the mouse
    assert!(right_click(&mut ia, &mut form, &fonts, (300, 200)).is_empty());
    assert!(ia.menus().is_active() && ia.menus().is_popup());
    let r = ia.menus().popup_rects()[0];
    assert_eq!((r.x, r.y), (299, 199));
    assert_eq!(ia.context_point(), (300, 200));
    assert!(ia.render(&form, &fonts).pixels() != closed.pixels());
    // Down selects the first entry, Down again skips the separator; Right opens the submenu,
    // Enter chooses its entry
    ia.key_down(&mut form, &fonts, Key::Down, NONE);
    ia.key_down(&mut form, &fonts, Key::Down, NONE);
    assert_eq!(ia.menus().popup_selection(), [Some(2)]);
    ia.key_down(&mut form, &fonts, Key::Right, NONE);
    assert_eq!(ia.menus().popup_selection(), [Some(2), Some(0)]);
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        vec![Event::Click("two_sub".into())]
    );
    assert!(!ia.menus().is_active());
    assert!(ia.render(&form, &fonts).pixels() == closed.pixels());
    // the mouse: a click on the first entry
    right_click(&mut ia, &mut form, &fonts, (300, 100));
    let r = ia.menus().popup_rects()[0];
    let (x, y) = (r.x + 30, r.y + 8);
    ia.mouse_move(&mut form, &fonts, x, y);
    assert_eq!(ia.menus().popup_selection(), [Some(0)]);
    let mut events = ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    events.extend(ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE));
    assert_eq!(events, vec![Event::Click("one".into())]);
    // a disabled entry does nothing; Escape closes
    right_click(&mut ia, &mut form, &fonts, (300, 100));
    assert!(ia.text(&mut form, &fonts, "d").is_empty());
    assert!(ia.menus().is_active());
    ia.key_down(&mut form, &fonts, Key::Escape, NONE);
    assert!(!ia.menus().is_active());
}

#[test]
fn popup_flips_at_the_form_bounds() {
    let (mut form, fonts, mut ia) = setup();
    // outside the panel the form has no menu
    right_click(&mut ia, &mut form, &fonts, (395, 295));
    assert!(!ia.menus().is_active());
    right_click(&mut ia, &mut form, &fonts, (385, 285));
    let r = ia.menus().popup_rects()[0];
    // to the left of and above the mouse, inside the form
    assert_eq!((r.right(), r.bottom()), (385, 286));
    assert!(r.x >= 0 && r.y >= 0);
}

/// A context menu taller and wider than the form starts at the form's top left corner (it
/// cannot flip anywhere it would fit); its entries work with the keyboard and the mouse, a
/// submenu as large opens there as well, and painting it over the form's edges is fine.
#[test]
fn a_popup_larger_than_the_form_starts_at_its_top_left_corner() {
    use widgets::widget::{MenuItem, PopupMenu};
    let (mut form, fonts, mut ia) = setup();
    let items = |prefix: &str| -> Vec<MenuItem> {
        (0..40)
            .map(|i| MenuItem {
                name: format!("{prefix}{i}"),
                caption: format!("{prefix} {i} {}", "with a long caption ".repeat(4)),
                ..MenuItem::default()
            })
            .collect()
    };
    let mut entries = items("Item");
    entries[0].submenu = Some(items("Sub"));
    let menu = PopupMenu { name: "big".into(), images: None, items: entries };
    assert!(ia.popup_menu(&mut form, &fonts, menu, 300, 200));
    let r = ia.menus().popup_rects()[0];
    assert_eq!((r.x, r.y), (0, 0));
    assert!(r.w > 400 && r.h > 300, "{r:?}");
    ia.render(&form, &fonts);
    // the last entry, below the form, by the keyboard
    ia.key_down(&mut form, &fonts, Key::End, NONE);
    assert_eq!(ia.menus().popup_selection(), [Some(39)]);
    // the submenu of the first one: as large, at the corner too
    ia.key_down(&mut form, &fonts, Key::Home, NONE);
    ia.key_down(&mut form, &fonts, Key::Right, NONE);
    let rects = ia.menus().popup_rects();
    assert_eq!(rects.len(), 2);
    assert_eq!((rects[1].x, rects[1].y), (0, 0));
    assert!(rects[1].w > 400 && rects[1].h > 300, "{:?}", rects[1]);
    ia.render(&form, &fonts);
    // the mouse picks an entry of the submenu that is inside the form
    let e = ia.menus().entry_rect(&widgets::menu::Menus::new(&form, &fonts), 1, 5).unwrap();
    assert!(e.bottom() <= 300, "{e:?}");
    let (x, y) = (e.x + 20, e.y + e.h / 2);
    ia.mouse_move(&mut form, &fonts, x, y);
    assert_eq!(ia.menus().popup_selection(), [Some(0), Some(5)]);
    let mut events = ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    events.extend(ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE));
    assert_eq!(events, vec![Event::Click("Sub5".into())]);
    assert!(!ia.menus().is_active());
}

/// The submenu timer runs on the time `tick` is given, not on the clock: before the deadline
/// nothing happens, at it the submenu under the mouse opens, and with the mouse on another
/// entry the next deadline closes it again.
#[test]
fn submenus_open_and_close_at_the_time_tick_is_given() {
    use std::time::Duration;
    use widgets::menu::{Menus, SUBMENU_DELAY};
    let (mut form, fonts, mut ia) = setup();
    assert_eq!(ia.menus().deadline(), None);
    assert!(!ia.menus_mut().tick(&Menus::new(&form, &fonts), std::time::Instant::now()));
    let opened = std::time::Instant::now();
    right_click(&mut ia, &mut form, &fonts, (300, 100));
    // the mouse on "Zwei" (entry 2), which has a submenu
    let entry = |ia: &Interaction, form: &Control, i| {
        let r = ia.menus().entry_rect(&Menus::new(form, &fonts), 0, i).unwrap();
        (r.x + 20, r.y + r.h / 2)
    };
    let (x, y) = entry(&ia, &form, 2);
    ia.mouse_move(&mut form, &fonts, x, y);
    assert_eq!(ia.menus().popup_selection(), [Some(2)]);
    let due = ia.menus().deadline().unwrap();
    assert!(due >= opened + SUBMENU_DELAY && due <= std::time::Instant::now() + SUBMENU_DELAY);
    assert!(!ia.menus_mut().tick(&Menus::new(&form, &fonts), due - Duration::from_millis(1)));
    assert_eq!(ia.menus().popup_rects().len(), 1);
    assert_eq!(ia.menus().deadline(), Some(due));
    assert!(ia.menus_mut().tick(&Menus::new(&form, &fonts), due));
    assert_eq!(ia.menus().popup_selection(), [Some(2), None]);
    assert_eq!(ia.menus().deadline(), None);
    // nothing more is due
    assert!(!ia.menus_mut().tick(&Menus::new(&form, &fonts), due + Duration::from_secs(60)));
    // the mouse on "Eins": the submenu closes when the next deadline is given
    let (x, y) = entry(&ia, &form, 0);
    ia.mouse_move(&mut form, &fonts, x, y);
    let due = ia.menus().deadline().unwrap();
    assert!(!ia.menus_mut().tick(&Menus::new(&form, &fonts), due - Duration::from_millis(1)));
    assert_eq!(ia.menus().popup_rects().len(), 2);
    assert!(ia.tick(&mut form, &fonts, due).repaint);
    assert_eq!(ia.menus().popup_selection(), [Some(0)]);
    // a time long past runs a timer as well
    let (x, y) = entry(&ia, &form, 2);
    ia.mouse_move(&mut form, &fonts, x, y);
    let due = ia.menus().deadline().unwrap();
    assert!(ia.menus_mut().tick(&Menus::new(&form, &fonts), due + Duration::from_secs(3600)));
    assert_eq!(ia.menus().popup_rects().len(), 2);
}

#[test]
fn shift_f10_and_the_menu_key_open_at_the_control() {
    let (mut form, fonts, mut ia) = setup();
    assert!(ia.set_focus(&mut form, "E2"));
    ia.key_down(&mut form, &fonts, Key::F(10), SHIFT);
    assert!(ia.menus().is_popup());
    let e = rect_of(&form, "E2");
    let r = ia.menus().popup_rects()[0];
    assert_eq!((r.x, r.y), (e.x - 1, e.y - 1));
    // opened by keyboard: nothing selected yet, letters are access keys
    assert_eq!(ia.menus().popup_selection(), [None]);
    assert_eq!(ia.text(&mut form, &fonts, "e"), vec![Event::Click("one".into())]);
    ia.key_down(&mut form, &fonts, Key::Apps, NONE);
    assert!(ia.menus().is_popup());
}

#[test]
fn input_line_reports_context_popup_and_the_program_opens_a_menu() {
    let (mut form, fonts, mut ia) = setup();
    let il = rect_of(&form, "IL");
    let at = (il.x + 20, il.y + 10);
    assert_eq!(right_click(&mut ia, &mut form, &fonts, at), vec![Event::ContextPopup("IL".into())]);
    assert!(!ia.menus().is_active());
    assert_eq!(ia.context_point(), at);
    // from the keyboard at its top left corner
    assert!(ia.set_focus(&mut form, "IL"));
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Apps, NONE),
        vec![Event::ContextPopup("IL".into())]
    );
    assert_eq!(ia.context_point(), (il.x, il.y));
    // the program answers with a menu built at run time (as Paxon's channel does)
    use widgets::widget::{MenuItem, PopupMenu};
    let item = |name: &str, caption: &str| MenuItem {
        name: name.into(),
        caption: caption.into(),
        ..MenuItem::default()
    };
    let menu = PopupMenu {
        name: "menu".into(),
        images: None,
        items: vec![
            item("A", "&Kopieren"),
            MenuItem { name: "S".into(), separator: true, ..MenuItem::default() },
            item("B", "E&infuegen"),
        ],
    };
    assert!(ia.popup_menu(&mut form, &fonts, menu, at.0, at.1));
    assert_eq!(ia.text(&mut form, &fonts, "i"), vec![Event::Click("B".into())]);
    // and by name
    assert!(ia.popup(&mut form, &fonts, "panel_menu", at.0, at.1));
    assert!(!ia.popup(&mut form, &fonts, "panel_menu", at.0, at.1), "not while a menu is open");
    ia.key_down(&mut form, &fonts, Key::Escape, NONE);
    assert!(!ia.popup(&mut form, &fonts, "Nothing", 0, 0));
}

#[test]
fn edits_without_popup_menu_show_the_windows_edit_menu() {
    let (mut form, fonts, mut ia) = setup();
    assert!(ia.set_focus(&mut form, "E2"));
    // a right click focuses the edit and opens its menu; the item clicks run on the edit
    let e = rect_of(&form, "E");
    assert!(right_click(&mut ia, &mut form, &fonts, (e.x + 5, e.y + 5)).is_empty());
    assert_eq!(ia.focused_name(&form), Some("E"));
    assert!(ia.menus().is_popup());
    assert_eq!(ia.menus().popup_rects()[0].x, e.x + 4);
    // "Alles markieren"
    assert!(ia.text(&mut form, &fonts, "m").is_empty());
    assert!(!ia.menus().is_active());
    assert_eq!(form.find("E").unwrap().edit_state().unwrap().selection(), (0, 5));
    // "Ausschneiden" by the mouse
    right_click(&mut ia, &mut form, &fonts, (e.x + 5, e.y + 5));
    ia.key_down(&mut form, &fonts, Key::Down, NONE);
    ia.key_down(&mut form, &fonts, Key::Down, NONE);
    assert_eq!(ia.menus().popup_selection(), [Some(2)]);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Enter, NONE), vec![Event::Change("E".into())]);
    assert_eq!(text(&form, "E"), "");
    // "Einfügen" from the keyboard (menu in the edit's centre), then "Rückgängig"
    ia.key_down(&mut form, &fonts, Key::Apps, NONE);
    let r = ia.menus().popup_rects()[0];
    assert_eq!((r.x, r.y), (e.x + e.w / 2 - 1, e.y + e.h / 2 - 1));
    assert_eq!(ia.text(&mut form, &fonts, "i"), vec![Event::Change("E".into())]);
    assert_eq!(text(&form, "E"), "hallo");
    ia.key_down(&mut form, &fonts, Key::Apps, NONE);
    assert_eq!(ia.text(&mut form, &fonts, "r"), vec![Event::Change("E".into())]);
    assert_eq!(text(&form, "E"), "");
}

#[test]
fn edit_menu_entries_follow_the_state() {
    use widgets::edit::{EditState, MenuCommand, Options, context_menu};
    use widgets::widget::PopupMenu;
    let caption = |o: &PopupMenu, i: usize| {
        let item = &o.items[i];
        if item.separator { "-".to_string() } else { item.caption.clone() }
    };
    let enabled = |o: &PopupMenu| {
        o.items.iter().filter(|c| !c.separator).map(|c| c.enabled).collect::<Vec<_>>()
    };
    let mut st = EditState::default();
    let opts = Options::single_line();
    let m = context_menu("abc", &st, &opts, true);
    let captions: Vec<String> = (0..m.items.len()).map(|i| caption(&m, i)).collect();
    assert_eq!(
        captions,
        [
            "&Rückgängig",
            "-",
            "&Ausschneiden",
            "&Kopieren",
            "E&infügen",
            "&Löschen",
            "-",
            "Alles &markieren"
        ]
    );
    // nothing selected: Paste and Select All
    assert_eq!(enabled(&m), [false, false, false, true, false, true]);
    // all selected, empty clipboard: Cut, Copy, Delete
    st.select_all("abc");
    assert_eq!(
        enabled(&context_menu("abc", &st, &opts, false)),
        [false, true, true, false, true, false]
    );
    // password: no Cut or Copy; read only: only Copy and Select All
    let pw = Options { password: Some('*'), ..Options::single_line() };
    assert_eq!(
        enabled(&context_menu("abc", &st, &pw, true)),
        [false, false, false, true, true, false]
    );
    let ro = Options { read_only: true, ..Options::single_line() };
    st.anchor = 1;
    assert_eq!(
        enabled(&context_menu("abc", &st, &ro, true)),
        [false, false, true, false, false, true]
    );
    assert_eq!(MenuCommand::from_name(MenuCommand::Paste.name()), Some(MenuCommand::Paste));
}

#[test]
fn ime_composition_is_shown_at_the_caret_but_not_committed() {
    let (mut form, fonts, mut ia) = setup();
    assert!(ia.set_focus(&mut form, "E"));
    ia.key_down(&mut form, &fonts, Key::End, NONE);
    let plain = form.render(&fonts);
    let caret = ia.caret_rect(&form, &fonts).unwrap();
    let e = rect_of(&form, "E");
    assert!(
        caret.x > e.x
            && caret.right() < e.right()
            && caret.y >= e.y
            && caret.bottom() <= e.bottom()
    );
    // the composition shows, the text stays
    assert!(ia.set_preedit(&mut form, "かな", Some(2)));
    assert!(!ia.set_preedit(&mut form, "かな", Some(2)));
    assert_eq!(text(&form, "E"), "hallo");
    assert!(form.render(&fonts).pixels() != plain.pixels());
    // the IME's window stays at the start of the composition
    assert_eq!(ia.caret_rect(&form, &fonts), Some(caret));
    // ending it (or committing) leaves the edit as before
    assert!(ia.set_preedit(&mut form, "", None));
    assert!(form.render(&fonts).pixels() == plain.pixels());
    // a composition belongs to the focused control: moving the focus drops it
    ia.set_preedit(&mut form, "x", None);
    assert!(ia.set_focus(&mut form, "IL"));
    assert!(form.find("E").unwrap().edit_state().unwrap().preedit.is_none());
    // the input line shows it as well
    let plain = form.render(&fonts);
    assert!(ia.caret_rect(&form, &fonts).is_some());
    assert!(ia.set_preedit(&mut form, "ab", Some(1)));
    assert!(form.render(&fonts).pixels() != plain.pixels());
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), "");
}

#[test]
fn consoles_report_context_popup_and_copy_their_selection() {
    use widgets::edit::MenuCommand;
    let fonts = Fonts::new(None, &[]);
    fn console_form(fonts: &widgets::Fonts) -> widgets::Control {
        use widgets::widget::*;
        use widgets::{Control, Rect};
        let mut form =
            Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 400, 300));
        form.child("C", Kind::Console(Console::default()), Rect::new(10, 10, 300, 150), |c| {
            c.tab_stop = Some(true);
        });
        form.child("IL", Kind::InputLine(Box::default()), Rect::new(10, 200, 200, 30), |_| {});
        form.layout(fonts);
        form
    }
    let mut form = console_form(&fonts);
    let mut buf = widgets::console::Buffer::new(40, 10);
    buf.write("Hallo Welt");
    // the text is on the line of the caret
    let rows = (0..10).filter(|&y| {
        buf.select(0, y, 5, y);
        buf.selected_text() == "Hallo"
    });
    let y = rows.last().expect("a line with the text");
    buf.select(0, y, 5, y);
    let selected = buf.selected_text();
    form.find_mut("C").unwrap().set_console(Some(buf));
    let mut ia = Interaction::new(&mut form);
    ia.set_clipboard(MemoryClipboard(None));
    // the right button over the console: the program builds the menu
    let c = rect_of(&form, "C");
    let at = (c.x + 30, c.y + 20);
    assert_eq!(right_click(&mut ia, &mut form, &fonts, at), vec![Event::ContextPopup("C".into())]);
    assert_eq!(ia.context_point(), at);
    // the right click beside the selected text keeps it
    assert_eq!(form.find("C").unwrap().console().unwrap().selected_text(), selected);
    // its Copy puts the selection on the clipboard; the other commands do nothing there
    ia.input_command(&mut form, &fonts, "C", MenuCommand::Paste);
    ia.input_command(&mut form, &fonts, "C", MenuCommand::Copy);
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::Paste);
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), selected);
}

#[test]
fn typing_in_a_console_goes_to_the_shown_input_line() {
    use widgets::widget::*;
    let fonts = Fonts::new(None, &[]);
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 400, 300));
    let console = Console { typing_to_input: true, ..Console::default() };
    form.child("C", Kind::Console(console), Rect::new(10, 10, 300, 150), |c| {
        c.tab_stop = Some(true);
    });
    // a hidden one is passed over
    form.child("IL0", Kind::InputLine(Box::default()), Rect::new(10, 200, 200, 30), |c| {
        c.visible = false;
    });
    form.child("IL1", Kind::InputLine(Box::default()), Rect::new(10, 200, 200, 30), |_| {});
    form.layout(&fonts);
    let mut ia = Interaction::new(&mut form);
    fn typed(form: &Control, name: &str) -> String {
        form.find(name).unwrap().input_line().unwrap().text().to_string()
    }
    assert!(ia.set_focus(&mut form, "C"));
    ia.text(&mut form, &fonts, "ab");
    assert_eq!(ia.focused_name(&form), Some("IL1"));
    ia.text(&mut form, &fonts, "c");
    assert_eq!((typed(&form, "IL0").as_str(), typed(&form, "IL1").as_str()), ("", "abc"));
    // a console that keeps its typing: nothing happens
    if let Kind::Console(k) = &mut form.find_mut("C").unwrap().kind {
        k.typing_to_input = false;
    }
    assert!(ia.set_focus(&mut form, "C"));
    ia.text(&mut form, &fonts, "d");
    assert_eq!((ia.focused_name(&form), typed(&form, "IL1").as_str()), (Some("C"), "abc"));
}

#[test]
fn edit_commands_on_an_input_line() {
    use widgets::edit::MenuCommand;
    let (mut form, fonts, mut ia) = setup();
    // paste "xy" from the clipboard, select all, cut: the clipboard gets it back
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::Paste);
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), "xy");
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::SelectAll);
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::Cut);
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), "");
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::Paste);
    ia.input_command(&mut form, &fonts, "IL", MenuCommand::Paste);
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), "xyxy");
    // not an input line: nothing happens
    assert!(ia.input_command(&mut form, &fonts, "E", MenuCommand::Paste).is_empty());
    assert_eq!(text(&form, "E"), "hallo");
}

#[test]
fn text_dropped_on_an_input_line_goes_in() {
    let (mut form, fonts, mut ia) = setup();
    let r = rect_of(&form, "IL");
    let path = find_path(&form, "IL").unwrap();
    let events = ia.drop_text(&mut form, &fonts, &path, r.x + 2, r.y + 2, "73 de\r\nDL1");
    assert!(events.contains(&Event::Change("IL".into())));
    assert_eq!(form.find("IL").unwrap().input_line().unwrap().text(), "73 de\nDL1");
    // not an input line: nothing happens
    let edit = find_path(&form, "E").unwrap();
    assert!(ia.drop_text(&mut form, &fonts, &edit, 0, 0, "x").is_empty());
    assert_eq!(text(&form, "E"), "hallo");
}

#[test]
fn text_dragged_over_an_input_line_shows_its_drop_caret() {
    let (mut form, fonts, mut ia) = setup();
    let r = rect_of(&form, "IL");
    let path = find_path(&form, "IL").unwrap();
    let caret = |form: &Control| form.find("IL").unwrap().input_line().unwrap().drop_caret();
    assert!(ia.drag_over_input(&mut form, &fonts, Some(&path), r.x + 2, r.y + 2));
    assert_eq!(caret(&form), Some(0));
    assert!(!ia.drag_over_input(&mut form, &fonts, Some(&path), r.x + 2, r.y + 2));
    // over something else it goes away
    assert!(ia.drag_over_input(&mut form, &fonts, None, 0, 0));
    assert_eq!(caret(&form), None);
    ia.drag_over_input(&mut form, &fonts, Some(&path), r.x + 2, r.y + 2);
    assert!(ia.drag_leave_inputs(&mut form));
    assert!(!ia.drag_leave_inputs(&mut form));
    assert_eq!(caret(&form), None);
}
