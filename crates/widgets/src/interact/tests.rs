//! Tests of the interaction on a small form built here: timed repeats, controls removed while
//! the mouse or the focus is on them, numbers at the limits, texts set by the program.

use super::*;
use crate::edit::EditState;
use crate::widget::{
    Button, Column, ComboBox, ComboStyle, Edit, ListBox, ListView, UpDown, Window,
};

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };

/// An edit "E" with its up-down control "U", a combo box "C" and, last, a list box "L" of 40
/// items.
fn form(fonts: &Fonts) -> Control {
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
    form.child(
        "E",
        Kind::Edit(Edit { text: "5".into(), word_wrap: false, ..Edit::default() }),
        Rect::new(150, 10, 60, 21),
        |_| {},
    );
    form.child(
        "U",
        Kind::UpDown(UpDown { buddy: Some("E".into()), ..UpDown::default() }),
        Rect::new(210, 10, 16, 21),
        |_| {},
    );
    form.child(
        "C",
        Kind::ComboBox(Box::new(ComboBox {
            items: (0..12).map(|i| format!("Port {i}")).collect(),
            selected: Some(3),
            style: ComboStyle::DropDownList,
            ..ComboBox::default()
        })),
        Rect::new(150, 50, 100, 21),
        |_| {},
    );
    form.child(
        "L",
        Kind::ListBox(ListBox {
            items: (0..40).map(|i| format!("Item {i}")).collect(),
            ..ListBox::default()
        }),
        Rect::new(10, 10, 120, 97),
        |_| {},
    );
    form.layout(fonts);
    form
}

fn setup() -> Option<(Control, Fonts, Interaction)> {
    let fonts = crate::console::tests::fonts()?;
    let mut form = form(&fonts);
    let mut ia = Interaction::new(&mut form);
    ia.set_clipboard(edit::MemoryClipboard::default());
    Some((form, fonts, ia))
}

fn rect_of(form: &Control, name: &str) -> Rect {
    let (x, y) = origin(form, &find_path(form, name).unwrap());
    let c = form.find(name).unwrap();
    Rect::new(x, y, c.rect.w, c.rect.h)
}

/// The first row shown of the list box "L".
fn top(form: &Control) -> usize {
    match &form.find("L").unwrap().kind {
        Kind::ListBox(lb) => lb.list.top,
        _ => unreachable!("a list box"),
    }
}

/// Runs the timed work as the host does, each time it is due, up to `until`; its events.
fn run(
    ia: &mut Interaction,
    form: &mut Control,
    fonts: &Fonts,
    from: Instant,
    until: Instant,
) -> Vec<Event> {
    let (mut now, mut events) = (from, Vec::new());
    while let Some(due) = ia.deadline(form, now).filter(|&d| d <= until) {
        now = due;
        events.extend(ia.tick(form, fonts, now).events);
    }
    events
}

#[test]
fn a_held_scroll_bar_arrow_repeats_when_its_time_has_come() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "L");
    // the arrow at the bottom of the list's bar
    let (x, y) = (r.right() - 2 - 8, r.bottom() - 2 - 8);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(top(&form), 1);
    let t0 = Instant::now() + crate::scrollbar::REPEAT_DELAY;
    // the time of the next repeat is fixed when first asked for and does not move with the
    // clock (it would never come)
    assert_eq!(ia.deadline(&form, t0), Some(t0 + DRAG_TICK));
    let early = t0 + DRAG_TICK / 2;
    assert_eq!(ia.deadline(&form, early), Some(t0 + DRAG_TICK));
    ia.tick(&mut form, &fonts, early);
    assert_eq!(top(&form), 1);
    assert!(ia.tick(&mut form, &fonts, t0 + DRAG_TICK).repaint);
    assert_eq!(top(&form), 2);
    assert_eq!(ia.deadline(&form, t0 + DRAG_TICK), Some(t0 + 2 * DRAG_TICK));
    // as the host runs it: a step each tick
    run(&mut ia, &mut form, &fonts, t0 + DRAG_TICK, t0 + 5 * DRAG_TICK);
    assert_eq!(top(&form), 6);
    // released: nothing is due
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(ia.deadline(&form, t0 + 5 * DRAG_TICK), None);
    ia.tick(&mut form, &fonts, t0 + 9 * DRAG_TICK);
    assert_eq!(top(&form), 6);
}

#[test]
fn a_held_up_down_arrow_repeats_after_half_a_second() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "U");
    let (x, y) = (r.x + r.w / 2, r.y + 3);
    let text = |form: &Control| form.find("E").unwrap().text().to_string();
    let events = ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(events, vec![Event::Change("E".into())]);
    assert_eq!(text(&form), "6");
    let t0 = Instant::now();
    let ms = Duration::from_millis;
    assert!(run(&mut ia, &mut form, &fonts, t0, t0 + ms(480)).is_empty());
    assert_eq!(text(&form), "6");
    // comctl32: after half a second, then ten times a second
    let events = run(&mut ia, &mut form, &fonts, t0 + ms(480), t0 + ms(580));
    assert_eq!(text(&form), "7");
    assert_eq!(events, vec![Event::Change("E".into())]);
    run(&mut ia, &mut form, &fonts, t0 + ms(580), t0 + ms(880));
    assert_eq!(text(&form), "10");
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(ia.deadline(&form, t0 + ms(880)), None);
}

#[test]
fn a_removed_control_loses_the_mouse_and_the_focus() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "L");
    let path = find_path(&form, "L").unwrap();
    ia.mouse_down(&mut form, &fonts, r.x + 20, r.y + 20, MouseButton::Left, NONE);
    let id = form.find("L").unwrap().id();
    assert_eq!((ia.capture, ia.focus), (Some(id), Some(id)));
    // the program removes the list (the last child) while the button is held
    form.children.retain(|c| c.name != "L");
    assert_eq!(origin(&form, &path), (0, 0));
    assert_eq!(origin(&form, &[0, 7, 1]), origin(&form, &[0]));
    // input before the host has looked does not panic
    ia.mouse_move(&mut form, &fonts, r.x + 21, r.y + 40);
    ia.tick(&mut form, &fonts, Instant::now() + Duration::from_secs(1));
    assert!(ia.caret_rect(&form, &fonts).is_none());
    // the host forgets the controls that are gone
    ia.validate(&form);
    assert_eq!((ia.capture, ia.focus), (None, None));
    assert_eq!(ia.deadline(&form, Instant::now()), None);
    ia.mouse_move(&mut form, &fonts, r.x + 22, r.y + 41);
    ia.mouse_up(&mut form, &fonts, r.x + 22, r.y + 41, MouseButton::Left, NONE);
    assert!(ia.focus_moved(&form).is_empty());
    // the controls that are left keep theirs
    assert!(ia.set_focus(&mut form, "E"));
    ia.validate(&form);
    assert_eq!(ia.focused_name(&form), Some("E"));
}

#[test]
fn focus_and_capture_stay_with_their_control_when_one_is_added_before_it() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "L");
    ia.mouse_down(&mut form, &fonts, r.x + 20, r.y + 20, MouseButton::Left, NONE);
    // the program puts a control in front of the list while the button is held
    let label = form.new_child("New", Kind::Label(Default::default()), Rect::new(0, 0, 5, 5));
    form.children.insert(0, label);
    ia.validate(&form);
    assert_eq!(ia.focused_name(&form), Some("L"));
    let events = ia.key_down(&mut form, &fonts, Key::Down, NONE);
    assert_eq!(events, vec![Event::Change("L".into())]);
    assert!(form.find("L").unwrap().ui.focused);
    assert!(!form.find("E").unwrap().ui.focused);
    ia.mouse_up(&mut form, &fonts, r.x + 20, r.y + 20, MouseButton::Left, NONE);
}

#[test]
fn an_event_carries_the_identity_of_its_control() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    assert!(ia.set_focus(&mut form, "L"));
    let events = ia.key_down(&mut form, &fonts, Key::Down, NONE);
    let [Event::Change(source)] = events.as_slice() else { panic!("{events:?}") };
    assert_eq!(source.id, Some(form.find("L").unwrap().id()));
    // the name alone decides equality (what the program expects is named)
    assert_eq!(*source, Source::named("L"));
}

#[test]
fn names_that_differ_in_case_name_different_controls() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    assert!(form.find("e").is_none() && find_path(&form, "l").is_none());
    let other = form.new_child("e", Kind::Edit(Edit::default()), Rect::new(10, 120, 80, 21));
    form.children.push(other);
    assert_ne!(form.find("e").unwrap().id(), form.find("E").unwrap().id());
    assert!(ia.set_focus(&mut form, "e"));
    assert_eq!(ia.focused_name(&form), Some("e"));
    let _ = fonts;
}

#[test]
fn up_down_steps_stay_within_the_limits_for_any_number() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "U");
    let text = |form: &Control| form.find("E").unwrap().text().to_string();
    let mut click = |form: &mut Control, y: i32| {
        ia.mouse_down(form, &fonts, r.x + r.w / 2, y, MouseButton::Left, NONE);
        ia.mouse_up(form, &fonts, r.x + r.w / 2, y, MouseButton::Left, NONE);
    };
    // the largest number typed into the buddy, and one step up: the maximum, not the minimum
    form.find_mut("E").unwrap().set_text(&i64::MAX.to_string());
    click(&mut form, r.y + 3);
    assert_eq!(text(&form), "100");
    form.find_mut("E").unwrap().set_text(&i64::MIN.to_string());
    click(&mut form, r.bottom() - 3);
    assert_eq!(text(&form), "0");
}

#[test]
fn a_text_set_by_the_program_starts_the_editing_anew() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    assert!(ia.set_focus(&mut form, "E"));
    ia.text(&mut form, &fonts, "ein Text, der nicht in das Feld passt");
    assert!(form.find("E").unwrap().edit_state().unwrap().scroll_x > 0);
    assert!(form.find("E").unwrap().edit_state().unwrap().can_undo());
    // the same text changes nothing
    let typed = form.find("E").unwrap().ui;
    form.find_mut("E").unwrap().set_text("ein Text, der nicht in das Feld passt");
    assert!(form.find("E").unwrap().ui == typed);
    // another one: caret and scroll position at the start, nothing to undo
    form.find_mut("E").unwrap().set_text("kurz");
    assert!(form.find("E").unwrap().edit_state().unwrap() == &EditState::default());
    ia.set_caret_visible(&mut form, true);
    // it looks like the form made with this text
    let (mut fresh, _, mut ia2) = setup().unwrap();
    fresh.find_mut("E").unwrap().set_text("kurz");
    ia2.focus = Some(fresh.find("E").unwrap().id());
    ia2.set_caret_visible(&mut fresh, true);
    assert!(form.render(&fonts).pixels() == fresh.render(&fonts).pixels());
    // Ctrl+Z does not bring back what was typed before
    let events = ia.key_down(&mut form, &fonts, Key::Char('z'), CTRL);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(form.find("E").unwrap().text(), "kurz");
    // a combo box's edit as well
    let c = form.find_mut("C").unwrap();
    c.edit_state_mut().unwrap().scroll_x = 40;
    c.edit_state_mut().unwrap().caret = 30;
    c.set_text("Port 3");
    assert!(c.edit_state().unwrap() == &EditState::default());
}

#[test]
fn a_stale_scroll_position_of_an_edit_is_not_painted() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    assert!(ia.set_focus(&mut form, "E"));
    let fresh = form.render(&fonts);
    // a position left over from a longer text
    form.find_mut("E").unwrap().edit_state_mut().unwrap().scroll_x = 500;
    assert!(form.render(&fonts).pixels() == fresh.pixels());
    let caret = ia.caret_rect(&form, &fonts).unwrap();
    assert!(rect_of(&form, "E").x <= caret.x, "{caret:?}");
}

#[test]
fn the_wheel_on_a_combo_box_adds_up_single_lines() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let r = rect_of(&form, "C");
    let (x, y) = (r.x + 10, r.y + 10);
    let selected = |form: &Control| form.find("C").unwrap().selected();
    // the program hears of the item selected, as with the keys
    let change = || Answer::used(true, vec![Event::Change("C".into())]);
    let nothing = Answer::default;
    // a touchpad scrolls a line at a time; a notch of the wheel is three
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, -1), nothing());
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, -1), nothing());
    assert_eq!(selected(&form), Some(3));
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, -1), change());
    assert_eq!(selected(&form), Some(4));
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, 3), change());
    assert_eq!(selected(&form), Some(3));
    // at the end of the list nothing changes
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, 3000), change());
    assert_eq!(selected(&form), Some(0));
    assert_eq!(ia.wheel(&mut form, &fonts, x, y, 3), nothing());
}

#[test]
fn the_wheel_scrolls_an_open_list_and_not_what_lies_beneath_it() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let below = ComboBox {
        items: vec!["A".into(), "B".into(), "C".into()],
        selected: Some(1),
        style: ComboStyle::DropDownList,
        ..ComboBox::default()
    };
    form.child("C2", Kind::ComboBox(Box::new(below)), Rect::new(150, 90, 100, 21), |_| {});
    let r = rect_of(&form, "C");
    ia.mouse_down(&mut form, &fonts, r.x + 10, r.y + 10, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, r.x + 10, r.y + 10, MouseButton::Left, NONE);
    let list = |form: &Control| match &form.find("C").unwrap().kind {
        Kind::ComboBox(cb) => (cb.dropped, cb.list.drop_top),
        _ => unreachable!("a combo box"),
    };
    assert_eq!(list(&form), (true, 0));
    // over the list, where the other combo box lies beneath it, and beside the list
    for name in ["C2", "L"] {
        let (at, before) = (rect_of(&form, name), list(&form).1);
        let answer = ia.wheel(&mut form, &fonts, at.x + 10, at.y + 10, -1);
        assert_eq!(answer, Answer::used(true, Vec::new()), "{name}");
        assert_eq!(list(&form), (true, before + 1), "{name}");
    }
    assert_eq!(form.find("C2").unwrap().selected(), Some(1));
    assert_eq!(form.find("C").unwrap().selected(), Some(3));
    assert_eq!(top(&form), 0);
}

#[test]
fn the_wheel_does_nothing_while_a_menu_is_open() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let e = rect_of(&form, "E");
    ia.mouse_down(&mut form, &fonts, e.x + 5, e.y + 5, MouseButton::Right, NONE);
    ia.mouse_up(&mut form, &fonts, e.x + 5, e.y + 5, MouseButton::Right, NONE);
    assert!(ia.menus.is_active());
    let l = rect_of(&form, "L");
    assert_eq!(ia.wheel(&mut form, &fonts, l.x + 5, l.y + 5, -3), Answer::default());
    assert_eq!(top(&form), 0);
    ia.close_menus(&mut form);
    assert!(ia.wheel(&mut form, &fonts, l.x + 5, l.y + 5, -3).handled);
    assert_eq!(top(&form), 3);
}

#[test]
fn a_dialog_ends_what_the_mouse_held_in_the_window_beneath() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    // the thumb of the list's bar: the release goes to the dialog
    let r = rect_of(&form, "L");
    let (x, y) = (r.right() - 2 - 8, r.y + 2 + 17 + 5);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    ia.mouse_move(&mut form, &fonts, x, y + 10);
    let held = top(&form);
    assert!(held > 0);
    ia.blocked(&mut form, &fonts);
    ia.mouse_move(&mut form, &fonts, x, y + 40);
    assert_eq!(top(&form), held);
    assert_eq!(ia.deadline(&form, Instant::now()), None);
    // the arrow of an up-down control
    let u = rect_of(&form, "U");
    ia.mouse_down(&mut form, &fonts, u.x + 5, u.y + 3, MouseButton::Left, NONE);
    ia.blocked(&mut form, &fonts);
    assert_eq!(ia.deadline(&form, Instant::now()), None);
}

#[test]
fn a_dialog_closes_the_menus_and_the_list_of_the_window_beneath() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let c = rect_of(&form, "C");
    ia.mouse_down(&mut form, &fonts, c.x + 10, c.y + 10, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, c.x + 10, c.y + 10, MouseButton::Left, NONE);
    assert!(dropped_combo(&form).is_some());
    ia.blocked(&mut form, &fonts);
    assert!(dropped_combo(&form).is_none());
    assert_eq!(form.find("C").unwrap().selected(), Some(3));
    let e = rect_of(&form, "E");
    ia.mouse_down(&mut form, &fonts, e.x + 5, e.y + 5, MouseButton::Right, NONE);
    ia.mouse_up(&mut form, &fonts, e.x + 5, e.y + 5, MouseButton::Right, NONE);
    // Alt held for the key that opened the dialog
    ia.set_alt_held(&mut form, true);
    assert!(ia.menus.is_active());
    ia.blocked(&mut form, &fonts);
    assert!(!ia.menus.is_active());
    assert!(!ia.set_alt_held(&mut form, false), "the access keys are underlined still");
}

#[test]
fn every_second_click_on_a_list_is_a_double_click() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let row = |i| crate::lists::Row { cells: vec![format!("Row {i}")], ..Default::default() };
    let rows = (0..5).map(row).collect();
    form.child(
        "V",
        Kind::ListView(crate::widget::ListView {
            columns: vec![crate::widget::Column { width: 80, ..Default::default() }],
            list: crate::lists::ListViewState { rows, ..Default::default() },
            double_click_events: true,
            report: true,
            ..Default::default()
        }),
        Rect::new(150, 110, 120, 80),
        |_| {},
    );
    if let Kind::ListBox(lb) = &mut form.find_mut("L").unwrap().kind {
        lb.double_click_events = true;
    }
    for name in ["L", "V"] {
        let r = rect_of(&form, name);
        let (x, y) = (r.x + 30, r.y + 40);
        let double = Event::DoubleClick(Source::of(form.find(name).unwrap()));
        let mut doubles = Vec::new();
        for _ in 0..4 {
            let events = ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
            ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
            doubles.push(events.contains(&double));
        }
        // the third click of three is a single one, as on Windows
        assert_eq!(doubles, [false, true, false, true], "{name}");
    }
}

#[test]
fn a_form_is_drawn_dark_unless_it_keeps_the_light_colours() {
    let Some((mut form, fonts, _)) = setup() else { return };
    let light = form.render_as(&fonts, false);
    let dark = form.render_as(&fonts, true);
    assert!(light.pixels() != dark.pixels());
    assert_eq!(
        dark.get_px(299, 199),
        Some(crate::color::darkened(light.get_px(299, 199).unwrap()))
    );
    form.window_mut().unwrap().light = true;
    assert!(form.render_as(&fonts, true).pixels() == light.pixels());
}

/// A form with a memo "M" of 200 × 120 with `bars`: a long first line, then 39 short ones.
fn memo_setup(bars: crate::widget::ScrollBars) -> Option<(Control, Fonts, Interaction)> {
    let fonts = crate::console::tests::fonts()?;
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
    let lines = (1..40).map(|i| format!("Line {i}"));
    let text = std::iter::once("x".repeat(200)).chain(lines).collect::<Vec<_>>().join("\n");
    let wrap = bars == crate::widget::ScrollBars::Vertical;
    form.child(
        "M",
        Kind::Edit(Edit {
            text,
            multiline: true,
            scroll_bars: bars,
            word_wrap: wrap,
            auto_select: false,
            ..Edit::default()
        }),
        Rect::new(10, 10, 200, 120),
        |_| {},
    );
    form.layout(&fonts);
    let mut ia = Interaction::new(&mut form);
    ia.set_clipboard(edit::MemoryClipboard::default());
    Some((form, fonts, ia))
}

fn memo(form: &Control) -> &EditState {
    form.find("M").unwrap().edit_state().unwrap()
}

#[test]
fn the_scroll_bar_of_a_memo_scrolls_and_leaves_the_caret() {
    let Some((mut form, fonts, mut ia)) = memo_setup(crate::widget::ScrollBars::Vertical) else {
        return;
    };
    let r = rect_of(&form, "M");
    // the arrow at the bottom of the bar, inside the memo's two-pixel border
    let (x, y) = (r.right() - 2 - 8, r.bottom() - 2 - 8);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!((memo(&form).top, memo(&form).caret), (1, 0));
    assert!(!memo(&form).dragging());
    // the track below the thumb: a page of the lines that fit
    let rows = ((r.h - 4) / form.find("M").unwrap().face(&fonts).height()) as usize;
    ia.mouse_down(&mut form, &fonts, x, y - 20, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, x, y - 20, MouseButton::Left, NONE);
    assert_eq!(memo(&form).top, 1 + rows);
    assert_eq!(memo(&form).caret, 0);
    // a right click on the bar opens no edit menu
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Right, NONE);
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Right, NONE);
    assert!(!ia.menus.is_active());
    // the text still takes clicks
    ia.mouse_down(&mut form, &fonts, r.x + 20, r.y + 20, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, r.x + 20, r.y + 20, MouseButton::Left, NONE);
    assert!(memo(&form).caret > 0);
}

#[test]
fn a_held_arrow_of_a_memo_scroll_bar_repeats() {
    let Some((mut form, fonts, mut ia)) = memo_setup(crate::widget::ScrollBars::Vertical) else {
        return;
    };
    let r = rect_of(&form, "M");
    let (x, y) = (r.right() - 2 - 8, r.bottom() - 2 - 8);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(memo(&form).top, 1);
    let t0 = Instant::now() + crate::scrollbar::REPEAT_DELAY;
    run(&mut ia, &mut form, &fonts, t0, t0 + 3 * DRAG_TICK);
    assert_eq!(memo(&form).top, 4);
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    assert_eq!(ia.deadline(&form, t0 + 3 * DRAG_TICK), None);
}

#[test]
fn a_memo_wraps_its_text_clear_of_the_scroll_bar() {
    let Some((mut form, fonts, mut ia)) = memo_setup(crate::widget::ScrollBars::Vertical) else {
        return;
    };
    let r = rect_of(&form, "M");
    assert!(ia.set_focus(&mut form, "M"));
    // End on the first line: the end of its first wrapped piece, left of the bar
    ia.key_down(&mut form, &fonts, Key::End, NONE);
    let caret = ia.caret_rect(&form, &fonts).unwrap();
    assert!(memo(&form).caret > 0);
    assert!(caret.right() <= r.right() - 2 - crate::scrollbar::SIZE, "{caret:?} {r:?}");
}

#[test]
fn the_horizontal_bar_of_a_memo_scrolls_sideways() {
    let Some((mut form, fonts, mut ia)) = memo_setup(crate::widget::ScrollBars::Both) else {
        return;
    };
    let r = rect_of(&form, "M");
    let size = crate::scrollbar::SIZE;
    // the right arrow of the bottom bar, left of the corner
    let (x, y) = (r.right() - 2 - size - 8, r.bottom() - 2 - 8);
    ia.mouse_down(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, x, y, MouseButton::Left, NONE);
    let x_width = form.find("M").unwrap().face(&fonts).text_width("x");
    assert_eq!(memo(&form).scroll_x, x_width);
    // the track right of the thumb: a third of the width, in whole chars
    ia.mouse_down(&mut form, &fonts, x - 20, y, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, x - 20, y, MouseButton::Left, NONE);
    let view_w = r.w - 4 - size - 2;
    assert_eq!(memo(&form).scroll_x, x_width + view_w / 3 / x_width * x_width);
    // the corner does nothing, not even move the caret
    let (cx, cy) = (r.right() - 2 - 8, r.bottom() - 2 - 8);
    ia.mouse_down(&mut form, &fonts, cx, cy, MouseButton::Left, NONE);
    ia.mouse_up(&mut form, &fonts, cx, cy, MouseButton::Left, NONE);
    assert_eq!(memo(&form).caret, 0);
}

#[test]
fn the_hit_policies_differ_at_disabled_controls() {
    use crate::widget::{Label, Panel};
    let mut root = Control::new("Form", Kind::Window(Window::default()), Rect::new(0, 0, 200, 100));
    root.child("Panel", Kind::Panel(Panel::default()), Rect::new(0, 0, 100, 100), |p| {
        p.enabled = false;
        p.child("Edit", Kind::Edit(Edit::default()), Rect::new(10, 10, 50, 20), |_| {});
    });
    root.child("Label", Kind::Label(Label::default()), Rect::new(120, 10, 50, 20), |l| {
        l.enabled = false;
    });
    let at = |x, y, policy| hit(&root, x, y, policy).map(|h| (h.path, h.x, h.y, h.enabled));
    // in the edit of a disabled panel: input and hints pass it over, the pointer finds it
    assert_eq!(at(20, 15, HitPolicy::Input), Some((vec![], 20, 15, true)));
    assert_eq!(at(20, 15, HitPolicy::Cursor), Some((vec![0, 0], 10, 5, false)));
    assert_eq!(at(20, 15, HitPolicy::Drop), Some((vec![], 20, 15, true)));
    // on a disabled label: hints find it (a graphic control), input does not
    assert_eq!(at(130, 15, HitPolicy::Input), Some((vec![], 130, 15, true)));
    assert_eq!(at(130, 15, HitPolicy::Cursor), Some((vec![1], 10, 5, false)));
    assert_eq!(at(130, 15, HitPolicy::Drop), Some((vec![1], 10, 5, false)));
    // outside the form
    assert_eq!(at(250, 15, HitPolicy::Cursor), None);
}

/// The tabs are as wide as their captions at the scale drawn at, with the same room on both
/// sides, and a click meets the tab drawn there.
#[test]
fn a_click_meets_the_tab_drawn_at_the_scale() {
    use crate::widget::{TabPage, Tabs};
    let Some((_, fonts, _)) = setup() else { return };
    let fonts = fonts.with_selawik();
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 500, 200));
    form.child(
        "T",
        Kind::Tabs(Tabs { active_page: "P0".into(), ..Tabs::default() }),
        Rect::new(0, 0, 500, 200),
        |c| {
            for i in 0..3 {
                let caption = "Betrieb ohne Fenster".to_string();
                let page = Kind::TabPage(TabPage { caption, ..TabPage::default() });
                c.child(&format!("P{i}"), page, Rect::new(0, 0, 0, 0), |_| {});
            }
        },
    );
    form.layout(&fonts);
    let mut widths = Vec::new();
    for dpi in [96, 120, 144, 168, 192, 288] {
        let at = fonts.at(Scale::from_dpi(dpi));
        let c = form.find("T").unwrap();
        let tabs = c.tab_rects(at);
        let text = at
            .face(&c.font.name, c.font.height, c.font.bold)
            .scaled_text_width("Betrieb ohne Fenster", at.scale());
        // (the first one is the active tab, 2 px wider on each side)
        assert!(tabs[1..].iter().all(|(_, r)| r.w == text + 12), "{dpi} dpi");
        widths.push(text);
        for &(page, r) in &tabs[1..] {
            for x in [r.x + 3, r.right() - 1] {
                let mut ia = Interaction::new(&mut form);
                ia.scale = at.scale();
                ia.mouse_down(&mut form, &fonts, x, r.y + 5, MouseButton::Left, NONE);
                let c = form.find_mut("T").unwrap();
                assert_eq!(c.active_page_name(), format!("P{page}"), "{dpi} dpi, x {x}");
                c.set_active_page("P0");
            }
        }
    }
    assert!(widths.iter().any(|&w| w != widths[0]), "{widths:?}");
}

/// A row dragged is reported when it is dropped; Escape ends the drag and nothing else.
#[test]
fn a_dragged_row_is_reported_and_escape_lets_go_of_it() {
    let Some(fonts) = crate::console::tests::fonts() else { return };
    let mut form = Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
    let mut list = ListView {
        columns: vec![Column { width: 100, ..Column::default() }],
        movable_rows: true,
        ..ListView::default()
    };
    list.list.rows = (0..4).map(|i| lists::Row::new([format!("Row {i}")])).collect();
    form.child("V", Kind::ListView(list), Rect::new(10, 10, 150, 150), |_| {});
    let button = Button { cancel: true, ..Button::default() };
    form.child("X", Kind::Button(button), Rect::new(200, 10, 60, 23), |_| {});
    form.layout(&fonts);
    let mut ia = Interaction::new(&mut form);
    // (pressed at another place each time: no double click)
    let drag = |ia: &mut Interaction, form: &mut Control, x: i32| {
        ia.mouse_down(form, &fonts, x, 40, MouseButton::Left, NONE);
        ia.mouse_move(form, &fonts, 30, 150);
    };
    let moved = Event::RowMoved("V".into(), 0, 3);
    drag(&mut ia, &mut form, 30);
    let events = ia.mouse_up(&mut form, &fonts, 30, 150, MouseButton::Left, NONE);
    assert_eq!(events, vec![moved.clone()]);
    drag(&mut ia, &mut form, 50);
    assert_eq!(ia.key_down(&mut form, &fonts, Key::Escape, NONE), vec![]);
    let events = ia.mouse_up(&mut form, &fonts, 30, 150, MouseButton::Left, NONE);
    assert!(!events.contains(&moved), "{events:?}");
    // the next one is the dialog's
    let events = ia.key_down(&mut form, &fonts, Key::Escape, NONE);
    assert!(events.contains(&Event::Click("X".into())), "{events:?}");
}

/// A selection dragged below the items goes on while the mouse rests there, and the program
/// hears of every item it reaches.
#[test]
fn a_drag_below_a_list_box_goes_on_and_is_reported() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let (r, t) = (rect_of(&form, "L"), Instant::now());
    ia.mouse_down(&mut form, &fonts, r.x + 10, r.y + 10, MouseButton::Left, NONE);
    let moved = ia.mouse_move(&mut form, &fonts, r.x + 10, r.bottom() + 20);
    let (before, changed) = (top(&form), Event::Change(Source::of(form.find("L").unwrap())));
    assert_eq!(moved.events, std::slice::from_ref(&changed));
    let events = run(&mut ia, &mut form, &fonts, t, t + 5 * DRAG_TICK);
    assert!(top(&form) > before + 2);
    assert!(events.len() > 2 && events.iter().all(|e| *e == changed), "{events:?}");
    ia.mouse_up(&mut form, &fonts, r.x + 10, r.bottom() + 20, MouseButton::Left, NONE);
    let there = top(&form);
    run(&mut ia, &mut form, &fonts, t + 6 * DRAG_TICK, t + 12 * DRAG_TICK);
    assert_eq!(top(&form), there);
}

/// A control the program disables or hides while it has the focus takes no keys and no text.
#[test]
fn a_disabled_control_with_the_focus_does_nothing() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let button = |default| Kind::Button(Button { default, ..Button::default() });
    form.child("B", button(false), Rect::new(150, 90, 60, 23), |_| {});
    form.child("OK", button(true), Rect::new(150, 120, 60, 23), |_| {});
    for hide in [false, true] {
        assert!(ia.set_focus(&mut form, "B"));
        let set = |form: &mut Control, name: &str, on: bool| {
            let c = form.find_mut(name).unwrap();
            if hide { c.visible = on } else { c.enabled = on }
        };
        assert_eq!(ia.key_down(&mut form, &fonts, Key::Enter, NONE).len(), 1);
        ia.key_down(&mut form, &fonts, Key::Space, NONE);
        set(&mut form, "B", false);
        assert_eq!(ia.key_up(&mut form, Key::Space), []);
        for key in [Key::Enter, Key::Space] {
            assert_eq!(ia.key_down(&mut form, &fonts, key, NONE), [], "{key:?}");
            assert_eq!(ia.key_up(&mut form, key), [], "{key:?}");
        }
        // enabled again it still has the focus
        set(&mut form, "B", true);
        assert_eq!(ia.key_down(&mut form, &fonts, Key::Enter, NONE).len(), 1);

        assert!(ia.set_focus(&mut form, "E"));
        set(&mut form, "E", false);
        assert_eq!(ia.text(&mut form, &fonts, "7"), []);
        assert_eq!(ia.key_down(&mut form, &fonts, Key::Delete, NONE), []);
        assert_eq!(ia.key_down(&mut form, &fonts, Key::Up, NONE), []);
        assert_eq!(form.find("E").unwrap().text(), "5");
        set(&mut form, "E", true);
    }
}

/// Undo after a step of the up-down control does not bring back a text from before it.
#[test]
fn a_step_of_an_up_down_control_starts_the_undo_anew() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    assert!(ia.set_focus(&mut form, "E"));
    ia.text(&mut form, &fonts, "7");
    let before: String = form.find("E").unwrap().text().into();
    ia.key_down(&mut form, &fonts, Key::Up, NONE);
    let stepped: String = form.find("E").unwrap().text().into();
    assert_ne!(stepped, before);
    ia.key_down(&mut form, &fonts, Key::Char('z'), CTRL);
    assert_eq!(form.find("E").unwrap().text(), stepped);
}

/// Dead keys and input methods show in a combo box with an edit, as in every edit.
#[test]
fn a_composition_shows_in_a_combo_box_with_an_edit() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    for (name, y, style) in [("D", 90, ComboStyle::DropDown), ("S", 120, ComboStyle::DropDownList)]
    {
        let cb = ComboBox { text: "Port".into(), style, ..ComboBox::default() };
        form.child(name, Kind::ComboBox(Box::new(cb)), Rect::new(150, y, 100, 23), |_| {});
    }
    assert!(ia.set_focus(&mut form, "S"));
    assert!(!ia.set_preedit(&mut form, "\u{b4}", Some(1)));
    assert!(ia.set_focus(&mut form, "D"));
    let r = rect_of(&form, "D");
    assert!(ia.caret_rect(&form, &fonts).is_some_and(|c| r.contains(c.x, c.y)));
    let before = ia.render(&form, &fonts);
    assert!(ia.set_preedit(&mut form, "\u{b4}", Some(1)));
    assert!(before.pixels() != ia.render(&form, &fonts).pixels());
    assert_eq!(form.find("D").unwrap().text(), "Port");
    // a dialog over the window ends it
    ia.blocked(&mut form, &fonts);
    assert!(before.pixels() == ia.render(&form, &fonts).pixels());
}

/// A memo made smaller keeps its caret in view, one made larger shows no empty lines below its
/// text while there are some above; a text scrolled away from its caret stays where it is.
#[test]
fn a_memo_scrolls_with_its_size() {
    let Some((mut form, fonts, mut ia)) = memo_setup(crate::widget::ScrollBars::Vertical) else {
        return;
    };
    let name = ia.focused_name(&form).unwrap().to_string();
    ia.key_down(&mut form, &fonts, Key::End, CTRL);
    let r = form.find(&name).unwrap().rect;
    let (end, resize) = (memo(&form).top, |form: &mut Control, h: i32| {
        form.find_mut(&name).unwrap().set_size(r.w, h, &fonts);
        form.layout(&fonts);
    });
    assert!(end > 0);
    resize(&mut form, r.h / 2);
    assert!(memo(&form).top > end);
    resize(&mut form, r.h);
    assert_eq!(memo(&form).top, end);
    // the caret out of view
    ia.key_down(&mut form, &fonts, Key::Home, CTRL);
    ia.wheel(&mut form, &fonts, r.x + 5, r.y + 5, -3);
    let top = memo(&form).top;
    assert!(top > 0);
    resize(&mut form, r.h - 30);
    assert_eq!(memo(&form).top, top);
}

/// The blinking caret drawn alone gives the frame that drawing everything gives, at every
/// scale, in edits, memos and combo boxes; under a menu or an open list it takes a whole frame.
#[test]
fn the_caret_drawn_alone_is_as_in_a_whole_frame() {
    let Some((mut form, fonts, mut ia)) = setup() else { return };
    let cb = ComboBox { text: "Port 7".into(), style: ComboStyle::DropDown, ..Default::default() };
    form.child("D", Kind::ComboBox(Box::new(cb)), Rect::new(150, 90, 100, 23), |_| {});
    let memo = Edit { text: "one\ntwo\nthree".into(), multiline: true, ..Edit::default() };
    form.child("M", Kind::Edit(memo), Rect::new(150, 120, 100, 60), |_| {});
    for (name, scale) in ["E", "D", "M"]
        .into_iter()
        .flat_map(|n| [1.0, 1.25, 1.5, 1.75, 2.0].map(|k| (n, crate::scale::Scale::from_factor(k))))
    {
        assert!(ia.set_focus(&mut form, name));
        ia.key_down(&mut form, &fonts, Key::End, NONE);
        let mut bmp = crate::bitmap::Bitmap::new(0, 0, crate::color::Rgb(0));
        for on in [true, false] {
            ia.set_caret_visible(&mut form, !on);
            ia.render_into(&form, fonts.at(scale), &mut bmp);
            ia.set_caret_visible(&mut form, on);
            let mut all = crate::bitmap::Bitmap::new(0, 0, crate::color::Rgb(0));
            ia.render_into(&form, fonts.at(scale), &mut all);
            assert!(bmp.pixels() != all.pixels(), "{name} {scale:?}: no caret");
            assert!(ia.render_caret(&form, fonts.at(scale), &mut bmp).is_some());
            assert!(bmp.pixels() == all.pixels(), "{name} {scale:?} {on}");
        }
        // drawn at another scale before
        let other = crate::scale::Scale::whole(3);
        assert!(ia.render_caret(&form, fonts.at(other), &mut bmp).is_none());
    }
    assert!(ia.set_focus(&mut form, "D"));
    let mut bmp = ia.render(&form, &fonts);
    lists::lend(
        match &mut form.find_mut("D").unwrap().kind {
            Kind::ComboBox(cb) => cb.as_mut(),
            _ => unreachable!(),
        },
        lists::drop_open,
    );
    assert!(ia.render_caret(&form, (&fonts).into(), &mut bmp).is_none());
}
