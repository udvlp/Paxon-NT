//! Mouse and keyboard on Paxon's forms: tab order, radio buttons, check boxes, default and
//! cancel buttons, tab controls, access keys.

use paxon::forms::general::id as general;
use paxon::forms::main::id as main_win;
use paxon::forms::overwrite_append::id as overwrite;
use paxon::forms::send_file::id as send;
use paxon::forms::send_file_parts::id as parts;
use paxon::forms::settings::id as settings;
use paxon::forms::text_settings::id as text_set;
use std::path::Path;
use widgets::input::{Event, Key, Mods, MouseButton};
use widgets::interact::{Interaction, find_path, origin};
use widgets::widget::{CheckState, Cursor, DialogResult, Kind};
use widgets::{Control, Fonts};

/// The text of the edit `name`.
fn edit_text(form: &Control, name: &str) -> String {
    match &form.find(name).unwrap().kind {
        Kind::Edit(e) => e.text.clone(),
        _ => panic!("{name} is no edit"),
    }
}

fn set_edit_text(form: &mut Control, name: &str, text: &str) {
    if let Kind::Edit(e) = &mut form.find_mut(name).unwrap().kind {
        e.text = text.into();
    }
}

/// The fonts: Paxon.fon of the repository, Selawik as the dialog font.
fn fonts() -> Fonts {
    let fon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Fonts::new(Some(&fon), &[]).with_selawik()
}

/// The form `name` of `paxon::forms`, in German.
fn load(name: &str, fonts: &Fonts) -> Control {
    let build = paxon::forms::by_name(name).unwrap_or_else(|| panic!("no form {name}"));
    build(i18n::Language::German, fonts)
}

/// The settings dialog with its first page filled in, as Paxon opens it.
fn settings(fonts: &Fonts) -> Control {
    let mut form = load(settings::FORM, fonts);
    let sub = load(general::FORM, fonts);
    assert!(form.embed(settings::GENERAL_PAGE, sub, fonts));
    form
}

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
const CTRL_SHIFT: Mods = Mods { shift: true, ctrl: true, alt: false };
const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };

fn center(form: &Control, name: &str) -> (i32, i32) {
    let p = find_path(form, name).unwrap();
    let (x, y) = origin(form, &p);
    let c = form.find(name).unwrap();
    (x + c.rect.w / 2, y + c.rect.h / 2)
}

fn focused(ia: &Interaction, form: &Control) -> String {
    ia.focused_name(form).unwrap_or("").to_string()
}

fn checked(form: &Control, name: &str) -> bool {
    match &form.find(name).unwrap().kind {
        Kind::CheckBox(c) => c.state == CheckState::Checked,
        Kind::RadioButton(r) => r.checked,
        _ => false,
    }
}

fn click(
    ia: &mut Interaction,
    form: &mut Control,
    fonts: &Fonts,
    (x, y): (i32, i32),
) -> Vec<Event> {
    let mut events = ia.mouse_down(form, fonts, x, y, MouseButton::Left, NONE);
    events.extend(ia.mouse_up(form, fonts, x, y, MouseButton::Left, NONE));
    events
}

fn change(name: &str) -> Vec<Event> {
    vec![Event::Change(name.into())]
}

fn clicked(name: &str) -> Vec<Event> {
    vec![Event::Click(name.into()), Event::Change(name.into())]
}

#[test]
fn settings_tab_order() {
    let fonts = fonts();
    let mut form = settings(&fonts);
    let mut ia = Interaction::new(&mut form);
    assert_eq!(focused(&ia, &form), settings::PAGES);
    assert!(
        !form.find(settings::PAGES).unwrap().ui.cues,
        "no focus rectangle before the keyboard is used"
    );
    // Cancel and Apply are no tab stops; the up-down controls take no focus.
    let expected = [
        general::CALLSIGNS,
        general::EDIT_CALLSIGN,
        general::ADD_CALLSIGN,
        general::REMOVE_CALLSIGN,
        general::CHANNELS,
        general::LINES,
        general::LOCAL_ECHO,
        general::TIMESTAMP,
        general::INCOMING,
        settings::OK,
        settings::PAGES,
    ];
    for name in expected {
        ia.key_down(&mut form, &fonts, Key::Tab, NONE);
        assert_eq!(focused(&ia, &form), name);
    }
    assert!(form.find(settings::PAGES).unwrap().ui.cues);
    ia.key_down(&mut form, &fonts, Key::Tab, SHIFT);
    assert_eq!(focused(&ia, &form), settings::OK);
    ia.key_down(&mut form, &fonts, Key::Tab, SHIFT);
    assert_eq!(focused(&ia, &form), general::INCOMING);
}

#[test]
fn settings_pages() {
    let fonts = fonts();
    let mut form = settings(&fonts);
    let mut ia = Interaction::new(&mut form);
    let active =
        |form: &Control| form.find(settings::PAGES).unwrap().active_page_name().to_string();

    // a click on the second tab
    let pc = form.find(settings::PAGES).unwrap();
    let (page, r) = pc
        .tab_rects(&fonts)
        .into_iter()
        .find(|(i, _)| pc.children[*i].name == settings::DEVICES_PAGE)
        .unwrap();
    assert_eq!(pc.children[page].name, settings::DEVICES_PAGE);
    let (ox, oy) = origin(&form, &find_path(&form, settings::PAGES).unwrap());
    let events = click(&mut ia, &mut form, &fonts, (ox + r.x + r.w / 2, oy + r.y + r.h / 2));
    assert_eq!(events, change(settings::PAGES));
    assert_eq!(active(&form), settings::DEVICES_PAGE);
    assert_eq!(focused(&ia, &form), settings::PAGES);

    // Ctrl+Tab, Ctrl+Shift+Tab, arrows on the focused tab control
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Tab, CTRL), change(settings::PAGES));
    assert_eq!(active(&form), settings::FILES_PAGE);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL_SHIFT);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL_SHIFT);
    assert_eq!(active(&form), settings::GENERAL_PAGE);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL_SHIFT);
    assert_eq!(active(&form), settings::EXTENDED_PAGE, "wraps to the last page");
    ia.key_down(&mut form, &fonts, Key::Right, NONE);
    assert_eq!(active(&form), settings::EXTENDED_PAGE, "arrows do not wrap");
    ia.key_down(&mut form, &fonts, Key::Left, NONE);
    assert_eq!(active(&form), settings::SOUNDS_PAGE);

    // a focus on the old page moves to the new page (here: no tab stop there → tab control)
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL);
    assert_eq!(active(&form), settings::GENERAL_PAGE);
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), general::CALLSIGNS);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL);
    assert_eq!(focused(&ia, &form), settings::PAGES);
}

#[test]
fn settings_pages_around_a_nested_tab_control() {
    use paxon::forms::display::id as display;
    let fonts = fonts();
    let mut form = settings(&fonts);
    let sub = load(display::FORM, &fonts);
    assert!(form.embed(settings::DISPLAY_PAGE, sub, &fonts));
    form.find_mut(settings::PAGES).unwrap().set_active_page(settings::DISPLAY_PAGE);
    let mut ia = Interaction::new(&mut form);
    let active =
        |form: &Control, name: &str| form.find(name).unwrap().active_page_name().to_string();
    let inner = active(&form, display::COLOR_PAGES);

    // Ctrl+Tab on the display page's own tab control changes the dialog's pages
    ia.set_focus(&mut form, display::COLOR_PAGES);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Tab, CTRL), change(settings::PAGES));
    assert_eq!(active(&form, settings::PAGES), settings::MONITOR_PAGE);
    assert_eq!(active(&form, display::COLOR_PAGES), inner);
    ia.key_down(&mut form, &fonts, Key::Tab, CTRL_SHIFT);
    assert_eq!(active(&form, settings::PAGES), settings::DISPLAY_PAGE);

    // so does a focus on a page of the inner tab control
    ia.set_focus(&mut form, display::OUTPUT_DEFAULTS);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Tab, CTRL), change(settings::PAGES));
    assert_eq!(active(&form, settings::PAGES), settings::MONITOR_PAGE);

    // the arrows on the inner tabs still change its pages
    form.find_mut(settings::PAGES).unwrap().set_active_page(settings::DISPLAY_PAGE);
    ia.set_focus(&mut form, display::COLOR_PAGES);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Right, NONE), change(display::COLOR_PAGES));
    assert_eq!(active(&form, settings::PAGES), settings::DISPLAY_PAGE);
    assert_ne!(active(&form, display::COLOR_PAGES), inner);
}

#[test]
fn settings_default_and_cancel() {
    let fonts = fonts();
    let mut form = settings(&fonts);
    let mut ia = Interaction::new(&mut form);
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        vec![Event::Click(settings::OK.into())]
    );
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Escape, NONE),
        vec![Event::Click(settings::CANCEL.into())]
    );
    // Alt+R: "Übe&rnehmen"
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Char('r'), ALT),
        vec![Event::Click(settings::APPLY.into())]
    );
    // Alt+L: the check box "&Lokales Echo" takes the focus and toggles
    assert!(!checked(&form, general::LOCAL_ECHO));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Char('l'), ALT), clicked(general::LOCAL_ECHO));
    assert!(checked(&form, general::LOCAL_ECHO));
    assert_eq!(focused(&ia, &form), general::LOCAL_ECHO);
    // Space presses on down and toggles on release
    assert!(ia.key_down(&mut form, &fonts, Key::Space, NONE).is_empty());
    assert!(form.find(general::LOCAL_ECHO).unwrap().ui.pressed);
    assert_eq!(ia.key_up(&mut form, Key::Space), clicked(general::LOCAL_ECHO));
    assert!(!checked(&form, general::LOCAL_ECHO));
    assert!(!form.find(general::LOCAL_ECHO).unwrap().ui.pressed);
    // a plain letter in an edit is text, not an access key; `auto_select` made it replace all
    ia.set_focus(&mut form, general::CHANNELS);
    assert_eq!(ia.text(&mut form, &fonts, "l"), change(general::CHANNELS));
    assert_eq!(edit_text(&form, general::CHANNELS), "l");
    assert!(!checked(&form, general::LOCAL_ECHO));
    // editing keys, word moves and undo come from the edit model
    // `max_length` 2
    assert_eq!(ia.text(&mut form, &fonts, "12 34"), change(general::CHANNELS));
    assert_eq!(edit_text(&form, general::CHANNELS), "l1");
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Backspace, NONE), change(general::CHANNELS));
    assert_eq!(edit_text(&form, general::CHANNELS), "l");
    ia.key_down(&mut form, &fonts, Key::Home, NONE);
    ia.key_down(&mut form, &fonts, Key::Right, Mods { shift: true, ..NONE });
    assert_eq!(form.find(general::CHANNELS).unwrap().edit_state().unwrap().selection(), (0, 1));
    // Enter in an edit still clicks the default button
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        vec![Event::Click(settings::OK.into())]
    );
}

#[test]
fn dialog_results() {
    let fonts = fonts();
    let mut form = load(overwrite::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    assert_eq!(focused(&ia, &form), overwrite::APPEND);
    let ev = |name: &str, r| vec![Event::Click(name.into()), Event::Close(r)];
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        ev(overwrite::APPEND, DialogResult::No)
    );
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Escape, NONE),
        ev(overwrite::CANCEL, DialogResult::Cancel)
    );
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Char('ü'), ALT),
        ev(overwrite::OVERWRITE, DialogResult::Yes)
    );
    // the focus is on a button, so a plain letter is an access key too
    assert_eq!(ia.text(&mut form, &fonts, "A"), ev(overwrite::APPEND, DialogResult::No));

    // Tab order 2 → 3 → 1; the focused button takes the default look
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), overwrite::CANCEL);
    assert_eq!(form.find(overwrite::APPEND).unwrap().ui.default, Some(false));
    assert_eq!(form.find(overwrite::CANCEL).unwrap().ui.default, Some(true));
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        ev(overwrite::CANCEL, DialogResult::Cancel)
    );
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), overwrite::OVERWRITE);
    // arrows move between the buttons of the panel
    ia.key_down(&mut form, &fonts, Key::Right, NONE);
    assert_eq!(focused(&ia, &form), overwrite::APPEND);

    // mouse: pressed while over the button, a click when released over it
    let (x, y) = center(&form, overwrite::OVERWRITE);
    assert!(ia.mouse_move(&mut form, &fonts, x, y).repaint);
    assert!(form.find(overwrite::OVERWRITE).unwrap().ui.hot);
    assert!(ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE).is_empty());
    assert!(form.find(overwrite::OVERWRITE).unwrap().ui.pressed);
    assert_eq!(focused(&ia, &form), overwrite::OVERWRITE);
    ia.mouse_move(&mut form, &fonts, x, y + 100);
    assert!(!form.find(overwrite::OVERWRITE).unwrap().ui.pressed);
    ia.mouse_move(&mut form, &fonts, x, y);
    assert!(form.find(overwrite::OVERWRITE).unwrap().ui.pressed);
    assert_eq!(
        ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE),
        ev(overwrite::OVERWRITE, DialogResult::Yes)
    );
    assert!(!form.find(overwrite::OVERWRITE).unwrap().ui.pressed);
    // released elsewhere: no click
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert!(ia.mouse_up(&mut form, &fonts, 1, 1, MouseButton::Left, NONE).is_empty());
    assert!(ia.mouse_leave(&mut form));
    assert!(!form.find(overwrite::MESSAGE_PANEL).unwrap().ui.hot);
}

/// The send dialog with its first wizard page shown.
fn send_dialog(fonts: &Fonts, page: &str) -> Control {
    let mut form = load(send::FORM, fonts);
    let pc = form.find_mut(send::PAGES).unwrap();
    pc.set_active_page(page);
    form
}

#[test]
fn radio_buttons() {
    let fonts = fonts();
    let mut form = send_dialog(&fonts, send::START_PAGE);
    let mut ia = Interaction::new(&mut form);
    // only the checked radio button of a group is a tab stop
    assert_eq!(focused(&ia, &form), send::SEND_FILES);
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), send::PROTOCOL_TEXT);
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), send::NEXT, "the queue list box is on a hidden stack page");

    // arrows move within the group in tab order and check; a disabled one is skipped
    form.find_mut(send::PROTOCOL_GOTEXT).unwrap().enabled = false;
    ia.set_focus(&mut form, send::PROTOCOL_TEXT);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Down, NONE), clicked(send::PROTOCOL_AUTOBIN));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Down, NONE), clicked(send::PROTOCOL_DIDADIT));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Down, NONE), clicked(send::PROTOCOL_7PLUS));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Down, NONE), clicked(send::PROTOCOL_YAPP));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Down, NONE), clicked(send::PROTOCOL_TEXT));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Up, NONE), clicked(send::PROTOCOL_YAPP));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Up, NONE), clicked(send::PROTOCOL_7PLUS));
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Up, NONE), clicked(send::PROTOCOL_DIDADIT));
    let group = [
        send::PROTOCOL_TEXT,
        send::PROTOCOL_AUTOBIN,
        send::PROTOCOL_DIDADIT,
        send::PROTOCOL_7PLUS,
        send::PROTOCOL_GOTEXT,
        send::PROTOCOL_YAPP,
    ];
    assert_eq!(group.iter().filter(|n| checked(&form, n)).count(), 1);
    assert!(checked(&form, send::PROTOCOL_DIDADIT));
    // the tab stop follows the check
    ia.set_focus(&mut form, send::SEND_FILES);
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    assert_eq!(focused(&ia, &form), send::PROTOCOL_DIDADIT);

    // access key and click; the other group stays as it is
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Char('a'), ALT),
        clicked(send::PROTOCOL_AUTOBIN)
    );
    assert_eq!(focused(&ia, &form), send::PROTOCOL_AUTOBIN);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Char('g'), ALT), Vec::new(), "disabled");
    let at = center(&form, send::SEND_TEXT);
    assert_eq!(click(&mut ia, &mut form, &fonts, at), clicked(send::SEND_TEXT));
    assert_eq!(focused(&ia, &form), send::SEND_TEXT);
    assert!(!checked(&form, send::SEND_FILES));
    assert!(checked(&form, send::PROTOCOL_AUTOBIN));
    // clicking the checked one again reports nothing
    assert!(click(&mut ia, &mut form, &fonts, at).is_empty());

    // disabled controls get no hover, press or focus
    let at = center(&form, send::DONE);
    ia.mouse_move(&mut form, &fonts, at.0, at.1);
    assert!(!form.find(send::DONE).unwrap().ui.hot);
    assert!(click(&mut ia, &mut form, &fonts, at).is_empty());
    assert_eq!(focused(&ia, &form), send::SEND_TEXT);
}

#[test]
fn labels_and_check_boxes() {
    let fonts = fonts();
    let mut form = send_dialog(&fonts, send::OPTIONS_PAGE);
    let mut ia = Interaction::new(&mut form);
    // a label's access key focuses its `focus_control`
    ia.key_down(&mut form, &fonts, Key::Char('g'), ALT);
    assert_eq!(focused(&ia, &form), send::PART_SIZE);
    // a click on a label does not move the focus
    let at = center(&form, send::PART_SIZE_LABEL);
    click(&mut ia, &mut form, &fonts, at);
    assert_eq!(focused(&ia, &form), send::PART_SIZE);

    // a click toggles a check box; `allow_grayed` adds the grayed state
    let at = center(&form, send::SPLIT);
    assert_eq!(click(&mut ia, &mut form, &fonts, at), clicked(send::SPLIT));
    assert!(checked(&form, send::SPLIT));
    assert_eq!(focused(&ia, &form), send::SPLIT);
    if let Kind::CheckBox(c) = &mut form.find_mut(send::SPLIT).unwrap().kind {
        c.allow_grayed = true;
    }
    let state = |form: &Control| match &form.find(send::SPLIT).unwrap().kind {
        Kind::CheckBox(c) => c.state,
        _ => panic!("no check box"),
    };
    let mut states = Vec::new();
    for _ in 0..3 {
        click(&mut ia, &mut form, &fonts, at);
        states.push(state(&form));
    }
    assert_eq!(states, [CheckState::Unchecked, CheckState::Grayed, CheckState::Checked]);
}

#[test]
fn label_click_and_enter() {
    let fonts = fonts();
    let mut form = load(text_set::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    // the first report names the focus the form starts with
    let first = ia.focus_moved(&form);
    assert!(matches!(first[..], [] | [Event::Enter(_)]));
    assert_eq!(ia.focus_moved(&form), []);
    // a clickable label reports its clicks (the link to the station database)
    let at = center(&form, text_set::DATABASE_LINK);
    assert_eq!(
        click(&mut ia, &mut form, &fonts, at),
        vec![Event::Click(text_set::DATABASE_LINK.into())]
    );

    // `Event::Enter` once per move of the focus
    let mut form = send_dialog(&fonts, send::OPTIONS_PAGE);
    let mut ia = Interaction::new(&mut form);
    ia.focus_moved(&form);
    let at = center(&form, send::SPLIT);
    click(&mut ia, &mut form, &fonts, at);
    assert_eq!(ia.focus_moved(&form).last(), Some(&Event::Enter(send::SPLIT.into())));
    click(&mut ia, &mut form, &fonts, at);
    assert_eq!(ia.focus_moved(&form), []);
    // `Exit` of the control left, before `Enter` of the next one
    let at = center(&form, send::PART_SIZE);
    click(&mut ia, &mut form, &fonts, at);
    assert_eq!(
        ia.focus_moved(&form),
        vec![Event::Exit(send::SPLIT.into()), Event::Enter(send::PART_SIZE.into())]
    );
    assert_eq!(ia.focus_moved(&form), vec![]);
}

#[test]
fn focus_rectangle_after_keyboard_use() {
    let fonts = fonts();
    let mut form = load(overwrite::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    let before = form.render(&fonts);
    ia.key_down(&mut form, &fonts, Key::Tab, NONE);
    ia.key_down(&mut form, &fonts, Key::Tab, SHIFT);
    assert_eq!(focused(&ia, &form), overwrite::APPEND);
    assert!(ia.keyboard_cues());
    let after = form.render(&fonts);
    assert_ne!(before.pixels(), after.pixels());
}

/// A click hides the focus rectangle again, wherever it goes: on a tab, which takes the focus,
/// or beside every control; Tab shows it again.
#[test]
fn no_focus_rectangle_with_the_mouse() {
    let fonts = fonts();
    let mut form = small(&fonts);
    let mut ia = Interaction::new(&mut form);
    let click = |ia: &mut Interaction, form: &mut widgets::Control, x, y| {
        ia.mouse_down(form, &fonts, x, y, MouseButton::Left, NONE);
        ia.mouse_up(form, &fonts, x, y, MouseButton::Left, NONE);
    };
    let pages = form.find("PC").unwrap();
    let (r, tab) = (pages.rect, pages.tab_rects(&fonts)[0].1);
    let (x, y) = (r.x + tab.x + tab.w / 2, r.y + tab.y + tab.h / 2);
    click(&mut ia, &mut form, x, y);
    assert_eq!(focused(&ia, &form), "PC");
    ia.mouse_leave(&mut form);
    let plain = form.render(&fonts);
    for (x, y) in [(x, y), (299, 199)] {
        ia.key_down(&mut form, &fonts, Key::Tab, NONE);
        ia.key_down(&mut form, &fonts, Key::Tab, SHIFT);
        assert_eq!(focused(&ia, &form), "PC");
        assert!(ia.keyboard_cues());
        assert_ne!(form.render(&fonts).pixels(), plain.pixels());
        click(&mut ia, &mut form, x, y);
        ia.mouse_leave(&mut form);
        assert!(!ia.keyboard_cues());
        assert_eq!(focused(&ia, &form), "PC");
        assert!(form.render(&fonts).pixels() == plain.pixels(), "{x}, {y}");
    }
}

fn small(fonts: &widgets::Fonts) -> widgets::Control {
    use widgets::widget::*;
    use widgets::{Control, Rect};
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
    form.child(
        "PC",
        Kind::Tabs(Tabs { active_page: "P1".into(), ..Default::default() }),
        Rect::new(0, 0, 300, 150),
        |c| {
            c.tab_order = Some(0);
            c.child(
                "P1",
                Kind::TabPage(TabPage { caption: "&Eins".into(), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        "G",
                        Kind::GroupBox(GroupBox {
                            caption: "&Gruppe".into(),
                            ..Default::default()
                        }),
                        Rect::new(8, 8, 200, 80),
                        |c| {
                            c.tab_order = Some(0);
                            c.child(
                                "C1",
                                Kind::CheckBox(CheckBox {
                                    caption: "&Prüfen".into(),
                                    ..Default::default()
                                }),
                                Rect::new(8, 20, 100, 17),
                                |c| {
                                    c.tab_order = Some(0);
                                },
                            );
                        },
                    );
                },
            );
            c.child(
                "P2",
                Kind::TabPage(TabPage { caption: "&Zwei".into(), ..Default::default() }),
                Rect::new(0, 0, 0, 0),
                |c| {
                    c.child(
                        "E",
                        Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
                        Rect::new(8, 8, 100, 21),
                        |c| {
                            c.tab_order = Some(0);
                        },
                    );
                },
            );
        },
    );
    form.child(
        "B",
        Kind::Button(Button {
            caption: "OK".into(),
            default: true,
            dialog_result: DialogResult::Ok,
            ..Default::default()
        }),
        Rect::new(8, 160, 75, 25),
        |c| {
            c.tab_order = Some(1);
        },
    );
    form.layout(fonts);
    form
}

#[test]
fn access_keys_on_pages_and_group_boxes() {
    let fonts = fonts();
    let mut form = small(&fonts);
    let mut ia = Interaction::new(&mut form);
    assert_eq!(focused(&ia, &form), "PC");
    // a group box passes the focus to its first tab stop
    assert!(ia.key_down(&mut form, &fonts, Key::Char('g'), ALT).is_empty());
    assert_eq!(focused(&ia, &form), "C1");
    // a tab's access key shows the page; the focus leaves the hidden page
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Char('z'), ALT), change("PC"));
    assert_eq!(focused(&ia, &form), "E");
    // text goes to the edit, plain letters are no access keys there
    assert_eq!(ia.text(&mut form, &fonts, "ez"), change("E"));
    assert_eq!(edit_text(&form, "E"), "ez");
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Backspace, NONE), change("E"));
    assert_eq!(edit_text(&form, "E"), "e");
    // Enter in an edit clicks the default button, which closes with its result
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Enter, NONE),
        vec![Event::Click("B".into()), Event::Close(DialogResult::Ok)]
    );
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Char('e'), ALT), change("PC"));
    assert_eq!(form.find("PC").unwrap().active_page_name(), "P1");
}

#[test]
fn main_window_menus() {
    let fonts = fonts();
    let mut form = load(main_win::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    let closed = ia.render(&form, &fonts);
    // Alt+U opens the menu "Verbindung"; the bar shows it open and the popup is painted
    ia.key_down(&mut form, &fonts, Key::Char('u'), ALT);
    assert!(ia.menus().is_active());
    assert!(form.find(main_win::TOP_DOCK).is_none_or(
        |d| matches!(&d.kind, Kind::Dock(bars) if bars.iter().any(|b| b.look.is_some()))
    ));
    assert!(ia.render(&form, &fonts).pixels() != closed.pixels());
    // Escape closes the popup, then leaves menu mode
    ia.key_down(&mut form, &fonts, Key::Escape, NONE);
    ia.key_down(&mut form, &fonts, Key::Escape, NONE);
    assert!(!ia.menus().is_active());
    assert!(ia.render(&form, &fonts).pixels() == closed.pixels());
    // shortcuts run menu items without an open menu
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Char('c'), CTRL),
        vec![Event::Click(main_win::COPY_ITEM.into())]
    );
}

#[test]
fn combo_box_drop_down() {
    let fonts = fonts();
    let mut form = settings(&fonts);
    let name = general::INCOMING;
    if let Kind::ComboBox(cb) = &mut form.find_mut(name).unwrap().kind {
        cb.items = vec!["Annehmen".into(), "Ablehnen".into()];
    }
    let selected = |form: &Control| match &form.find(name).unwrap().kind {
        Kind::ComboBox(cb) => cb.selected,
        _ => None,
    };
    let mut ia = Interaction::new(&mut form);
    let closed = form.render(&fonts);
    // a click opens the list over the form; the release does not choose
    let at = center(&form, name);
    assert!(click(&mut ia, &mut form, &fonts, at).is_empty());
    assert!(matches!(&form.find(name).unwrap().kind, Kind::ComboBox(cb) if cb.dropped));
    assert_eq!(focused(&ia, &form), name);
    assert!(form.render(&fonts).pixels() != closed.pixels());
    // a click on the second item selects it and closes the list
    let p = find_path(&form, name).unwrap();
    let (x, y) = origin(&form, &p);
    let c = form.find(name).unwrap();
    let list = c.dropdown_rect(
        &c.face(&fonts),
        widgets::Rect::new(x, y, c.rect.w, c.rect.h),
        widgets::Rect::new(0, 0, form.rect.w, form.rect.h),
    );
    assert_eq!(
        click(&mut ia, &mut form, &fonts, (list.x + 10, list.y + list.h * 3 / 4)),
        change(name)
    );
    assert_eq!(selected(&form), Some(1));
    assert!(!matches!(&form.find(name).unwrap().kind, Kind::ComboBox(cb) if cb.dropped));
    // Up selects the first item while closed; Tab away keeps it
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Up, NONE), change(name));
    assert_eq!(selected(&form), Some(0));
}

/// Over a web address in a console the mouse shows the hand, and a click on it reports the
/// address to open.
#[test]
fn console_links_show_the_hand_and_report_a_click() {
    let fonts = fonts();
    let forms = paxon::form_set::Forms::new(i18n::Language::German);
    let mut form = forms.form(main_win::FORM, None, &fonts).unwrap();
    form.layout(&fonts);
    let name = main_win::console(1);
    let buf = form.find_mut(&name).unwrap().console_mut().unwrap();
    buf.write("Info: https://www.paxon.app\r\n");
    let mut ia = Interaction::new(&mut form);
    let p = find_path(&form, &name).unwrap();
    let (ox, oy) = origin(&form, &p);
    let h = form.find(&name).unwrap().rect.h;
    // the link's line: the hand over the address, not over "Info"
    let x = ox + widgets::console::GUTTER + 10 * 8;
    let y = (oy..oy + h)
        .find(|&y| ia.cursor_at(&form, &fonts, x, y) == Some(Cursor::Hand))
        .expect("the hand over the address");
    assert_eq!(ia.cursor_at(&form, &fonts, ox + widgets::console::GUTTER + 8, y), None);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(
        ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE),
        vec![Event::OpenLink(name.into(), "https://www.paxon.app".into())]
    );
}

/// The bars of the main window report their mouse (down, moves while captured, up) and show
/// the north-south pointer.
#[test]
fn main_window_bars_report_the_mouse() {
    let fonts = fonts();
    let mut form = load(main_win::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    // the channel bar's dock: the arrow over the bar, the north-south pointer beside it
    let p = find_path(&form, main_win::CHANNEL_DOCK).unwrap();
    let (dx, dy) = origin(&form, &p);
    let dock = form.find(main_win::CHANNEL_DOCK).unwrap();
    let face = widgets::menu::menu_face(&fonts);
    let bar = widgets::menu::dock_bars(dock, &face, &fonts.assets())[0].rect();
    let by = dy + bar.y + bar.h / 2;
    assert_eq!(ia.cursor_at(&form, &fonts, dx + bar.x + 2, by), Some(Cursor::Arrow));
    let beside = dx + dock.rect.w - 2;
    assert!(beside > dx + bar.right());
    assert_eq!(ia.cursor_at(&form, &fonts, beside, by), Some(Cursor::SizeNS));
    let (x, y) = center(&form, main_win::INPUT_SPLITTER_BAR);
    assert_eq!(ia.cursor_at(&form, &fonts, x, y), Some(Cursor::SizeNS));
    assert_eq!(
        ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE),
        vec![Event::MouseDown(main_win::INPUT_SPLITTER_BAR.into(), x, y)]
    );
    assert_eq!(
        ia.mouse_move(&mut form, &fonts, x, y - 20).events,
        vec![Event::MouseMove(main_win::INPUT_SPLITTER_BAR.into(), x, y - 20)]
    );
    assert_eq!(
        ia.mouse_up(&mut form, &fonts, x, y - 20, MouseButton::Left, NONE),
        vec![Event::MouseUp(main_win::INPUT_SPLITTER_BAR.into(), x, y - 20)]
    );
    // without the button held nothing is reported
    assert!(ia.mouse_move(&mut form, &fonts, x, y - 30).events.is_empty());
}

/// An up-down button with its buddy edit: the arrows and Up/Down in the buddy step its number
/// within the range by the increment; the buddy reports the change.
#[test]
fn updown_steps_its_buddy() {
    let fonts = fonts();
    let mut form = settings(&fonts);
    let mut ia = Interaction::new(&mut form);
    let text = |form: &Control| edit_text(form, general::LINES);
    set_edit_text(&mut form, general::LINES, "500");
    let p = find_path(&form, general::LINES_UPDOWN).unwrap();
    let (x, y) = origin(&form, &p);
    let (w, h) = {
        let c = form.find(general::LINES_UPDOWN).unwrap();
        (c.rect.w, c.rect.h)
    };
    let (up, down) = ((x + w / 2, y + 2), (x + w / 2, y + h - 3));
    assert_eq!(click(&mut ia, &mut form, &fonts, up), vec![Event::Change(general::LINES.into())]);
    assert_eq!(text(&form), "550");
    click(&mut ia, &mut form, &fonts, down);
    // at Min nothing changes
    assert_eq!(click(&mut ia, &mut form, &fonts, down), vec![]);
    assert_eq!(text(&form), "500");
    // a number out of range comes back into it
    set_edit_text(&mut form, general::LINES, "99999");
    click(&mut ia, &mut form, &fonts, up);
    assert_eq!(text(&form), "30000");
    // Up and Down in the buddy
    let at = center(&form, general::LINES);
    click(&mut ia, &mut form, &fonts, at);
    assert_eq!(focused(&ia, &form), general::LINES);
    assert_eq!(
        ia.key_down(&mut form, &fonts, Key::Down, NONE),
        vec![Event::Change(general::LINES.into())]
    );
    assert_eq!(text(&form), "29950");
}

/// The right button on a list view: the list selects the row, then the program hears of it
/// (the parts dialog of the send wizard).
#[test]
fn right_mouse_down_on_a_list_view() {
    let fonts = fonts();
    let mut form = load(parts::FORM, &fonts);
    form.find_list_mut(parts::PARTS).unwrap().rows =
        vec![widgets::lists::Row::new(["Teil 001"]), widgets::lists::Row::new(["Teil 002"])];
    form.layout(&fonts);
    let mut ia = Interaction::new(&mut form);
    let p = find_path(&form, parts::PARTS).unwrap();
    let (x, y) = origin(&form, &p);
    let events = ia.mouse_down(&mut form, &fonts, x + 40, y + 8, MouseButton::Right, NONE);
    assert!(events.contains(&Event::RightMouseDown(parts::PARTS.into(), x + 40, y + 8)));
    assert!(form.find_list(parts::PARTS).unwrap().rows[0].selected);
    // the left button gives no `RightMouseDown`
    let events = ia.mouse_down(&mut form, &fonts, x + 40, y + 8, MouseButton::Left, NONE);
    assert!(!events.iter().any(|e| matches!(e, Event::RightMouseDown(..))));
}

/// A button pressed beside the bars and released over one is no longer held.
#[test]
fn a_button_released_over_a_bar_is_released() {
    let fonts = fonts();
    let mut form = load(main_win::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    let path = find_path(&form, main_win::CHANNEL_DOCK).unwrap();
    let (dx, dy) = origin(&form, &path);
    let dock = form.find(main_win::CHANNEL_DOCK).unwrap();
    let face = widgets::menu::menu_face(&fonts);
    let bar = widgets::menu::dock_bars(dock, &face, &fonts.assets())[0].rect();
    let (x, y) = (dx + bar.x + 2, dy + bar.y + bar.h / 2);
    let beside = dx + dock.rect.w - 2;
    ia.mouse_down(&mut form, &fonts, beside, y, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert!(ia.capture().is_none());
}

/// The item under the mouse is drawn raised, and as the others again once the mouse left it.
#[test]
fn a_bar_item_the_mouse_left_is_drawn_anew() {
    let fonts = fonts();
    let mut form = load(main_win::FORM, &fonts);
    let mut ia = Interaction::new(&mut form);
    // (the menu bar's first item)
    let path = find_path(&form, main_win::TOP_DOCK).unwrap();
    let (dx, dy) = origin(&form, &path);
    let dock = form.find(main_win::TOP_DOCK).unwrap();
    let face = widgets::menu::menu_face(&fonts);
    let item = widgets::menu::dock_bars(dock, &face, &fonts.assets())[0].item_rects()[0];
    let on = (dx + item.x + item.w / 2, dy + item.y + item.h / 2);
    let away = (form.rect.w / 2, form.rect.h / 2);
    ia.mouse_move(&mut form, &fonts, away.0, away.1);
    let before = ia.render(&form, &fonts);
    assert!(ia.mouse_move(&mut form, &fonts, on.0, on.1).repaint);
    assert!(ia.render(&form, &fonts).pixels() != before.pixels());
    assert!(ia.mouse_move(&mut form, &fonts, away.0, away.1).repaint);
    assert!(ia.render(&form, &fonts).pixels() == before.pixels());
}
