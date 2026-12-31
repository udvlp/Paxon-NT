//! Tests of the window host that need no windows: placement, forms and modality, copying
//! into the frame buffer, keys and the mouse pointer.

use super::*;
use crate::bitmap::{Bitmap, Rect};
use crate::color;
use crate::font::Fonts;
use crate::form::Control;
use crate::input::{Event, Key, Mods};
use crate::scale::Scale;
use crate::widget::{self, Border, DialogResult, Placement};
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::WindowButtons;

use super::forms::Forms;
use super::input::{
    char_of, has_caret, hit_test, left_of_one, named_key, printable, text_allowed, text_cursor_at,
};
use super::paint::blit;
use super::placement::{ScreenRect, onto_monitor, place, saved_scale, share_of, window_buttons};

fn form(fonts: &crate::Fonts) -> crate::Control {
    use crate::form::Anchors;
    use crate::widget::*;
    use crate::{Control, Rect};
    let mut form = Control::new(
        "form",
        Kind::Window(Window { caption: "Test".into(), ..Default::default() }),
        Rect::new(0, 0, 200, 100),
    );
    form.child(
        "label",
        Kind::Label(Label { caption: "Label".into(), ..Default::default() }),
        Rect::new(0, 0, 200, 20),
        |_| {},
    );
    form.child(
        "edit",
        Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
        Rect::new(10, 10, 80, 21),
        |c| {
            c.anchors = Anchors { left: true, top: true, right: true, bottom: false };
        },
    );
    form.child("combo", Kind::ComboBox(Box::default()), Rect::new(10, 40, 100, 21), |_| {});
    form.child(
        "drop_down_list",
        Kind::ComboBox(Box::new(ComboBox {
            style: ComboStyle::DropDownList,
            ..Default::default()
        })),
        Rect::new(10, 70, 100, 21),
        |_| {},
    );
    form.child(
        "disabled_edit",
        Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
        Rect::new(120, 10, 60, 21),
        |c| {
            c.enabled = false;
        },
    );
    form.layout(fonts);
    form
}

#[test]
fn cursor_follows_controls() {
    let fonts = Fonts::new(None, &[]);
    let f = form(&fonts);
    // The edit lies over the label (windowed above graphic).
    assert_eq!(hit_test(&f, 20, 15).map(|h| h.0.name.as_str()), Some("edit"));
    assert!(text_cursor_at(&f, &fonts, 20, 15));
    assert!(!text_cursor_at(&f, &fonts, 150, 5)); // label
    assert!(!text_cursor_at(&f, &fonts, 130, 15)); // disabled edit
    assert!(text_cursor_at(&f, &fonts, 20, 45)); // combo's edit field
    assert!(!text_cursor_at(&f, &fonts, 105, 45)); // combo's button
    assert!(!text_cursor_at(&f, &fonts, 20, 75)); // drop-down list
    assert!(!text_cursor_at(&f, &fonts, 300, 15)); // outside
    assert!(has_caret(&f.children[1]));
    // a dropped combo box list: the arrow over the edit beneath too
    let mut f = f;
    let ia = crate::interact::Interaction::default();
    assert_eq!(ia.cursor_at(&f, &fonts, 20, 15), None);
    if let widget::Kind::ComboBox(cb) = &mut f.children[2].kind {
        cb.dropped = true;
    }
    assert_eq!(ia.cursor_at(&f, &fonts, 20, 15), Some(widget::Cursor::Arrow));
}

/// The text cursor over a memo's text, the arrow over its scroll bars and their corner.
#[test]
fn arrow_over_the_scroll_bars_of_a_memo() {
    use crate::widget::{Edit, Kind, ScrollBars, Window};
    let fonts = Fonts::new(None, &[]);
    let mut f = Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 200, 100));
    let memo = Edit { multiline: true, scroll_bars: ScrollBars::Both, ..Edit::default() };
    f.child("memo", Kind::Edit(memo), Rect::new(10, 10, 100, 60), |_| {});
    f.layout(&fonts);
    assert!(text_cursor_at(&f, &fonts, 30, 30));
    assert!(!text_cursor_at(&f, &fonts, 100, 30)); // vertical bar
    assert!(!text_cursor_at(&f, &fonts, 30, 60)); // horizontal bar
    assert!(!text_cursor_at(&f, &fonts, 100, 60)); // corner
}

/// A dock's pointer shows beside its bars only; over a bar the arrow (the channel bar).
#[test]
fn dock_pointer_beside_its_bars() {
    use crate::widget::{Cursor, Kind, MenuItem, Toolbar, Window};
    let fonts = Fonts::new(None, &[]);
    let mut f = Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 400, 100));
    f.child(
        "dock",
        Kind::Dock(vec![Toolbar {
            name: "channels".into(),
            items: vec![MenuItem { name: "one".into(), caption: "1".into(), ..Default::default() }],
            ..Default::default()
        }]),
        Rect::new(0, 50, 400, 26),
        |c| c.cursor = Some(Cursor::SizeNS),
    );
    f.layout(&fonts);
    let ia = crate::interact::Interaction::default();
    let dock = &f.children[0];
    let face = crate::menu::menu_face(&fonts);
    let bar = crate::menu::dock_bars(dock, &face, &fonts.assets())[0].rect();
    assert!(bar.w > 0 && bar.right() < 390, "{bar:?}");
    let y = dock.rect.y + bar.y + bar.h / 2;
    assert_eq!(ia.cursor_at(&f, &fonts, bar.x + 2, y), Some(Cursor::Arrow));
    assert_eq!(ia.cursor_at(&f, &fonts, 395, y), Some(Cursor::SizeNS));
}

#[test]
fn resize_to_tiny_and_back() {
    let fonts = Fonts::new(None, &[]);
    let mut f = form(&fonts);
    f.set_size(1, 1, &fonts);
    let bmp = f.render(&fonts);
    assert_eq!((bmp.width(), bmp.height()), (1, 1));
    f.set_size(300, 150, &fonts);
    assert_eq!(f.find("edit").unwrap().rect.w, 180);
    let bmp = f.render(fonts.at(2));
    assert_eq!((bmp.width(), bmp.height()), (600, 300));
}

fn named(fonts: &Fonts, name: &str) -> Control {
    let mut c = form(fonts);
    c.name = name.to_string();
    c
}

#[test]
fn stored_places_stay_on_a_monitor() {
    let left = ScreenRect::new(-1920, 0, 1920, 1080);
    let main = ScreenRect::new(0, 0, 2560, 1440);
    let monitors = [left, main];
    // inside: unchanged
    assert_eq!(onto_monitor(ScreenRect::new(100, 50, 800, 600), &monitors, 0), (100, 50));
    assert_eq!(onto_monitor(ScreenRect::new(-1000, 100, 800, 600), &monitors, 0), (-1000, 100));
    // beyond the right edge of the main monitor: moved in
    assert_eq!(onto_monitor(ScreenRect::new(2400, 1300, 800, 600), &monitors, 0), (1760, 840));
    // a monitor that is gone (far left): onto the nearest one
    assert_eq!(onto_monitor(ScreenRect::new(-4000, -50, 800, 600), &monitors, 0), (-1920, 0));
    // larger than the monitor: at its corner
    assert_eq!(onto_monitor(ScreenRect::new(10, 10, 3000, 2000), &[main], 0), (0, 0));
    assert_eq!(onto_monitor(ScreenRect::new(10, 10, 300, 200), &[], 0), (10, 10));
    // Windows' invisible resize border (7 px at 100 %, 10 at 175 %) may stick out left, right
    // and below: a window at the left edge or snapped to the right half stays where it was
    assert_eq!(onto_monitor(ScreenRect::new(-7, 0, 800, 600), &[main], 8), (-7, 0));
    assert_eq!(onto_monitor(ScreenRect::new(1273, 0, 1294, 1447), &[main], 8), (1273, 0));
    // but not more, and never above the monitor (the title bar)
    assert_eq!(onto_monitor(ScreenRect::new(-20, -5, 800, 600), &[main], 8), (-8, 0));
    assert_eq!(onto_monitor(ScreenRect::new(-7, 0, 800, 600), &[main], 0), (0, 0));
}

#[test]
fn a_dialog_opened_in_the_background_has_the_main_window_flash() {
    let fonts = Fonts::new(None, &[]);
    let mut forms = Forms::default();
    let main = forms.open(named(&fonts, "Main"), None, false);
    let dlg = forms.open(named(&fonts, "Dlg"), Some(main), true);
    let sub = forms.open(named(&fonts, "Sub"), Some(dlg), true);
    // the one with a button in the task bar, once however many ask
    forms.ask_attention(sub);
    forms.ask_attention(dlg);
    assert_eq!(forms.flash, [(main, Flash::Inactive)]);
}

#[test]
fn modal_dialogs_block_the_forms_open_before() {
    let fonts = Fonts::new(None, &[]);
    let mut forms = Forms::default();
    let main = forms.open(named(&fonts, "Main"), None, false);
    let tool = forms.open(named(&fonts, "Tool"), Some(main), false);
    assert_eq!(forms.blocker(main), None); // modeless windows block nothing
    let dlg = forms.open(named(&fonts, "Dlg"), Some(main), true);
    assert_eq!(forms.blocker(main), Some(dlg));
    assert_eq!(forms.blocker(tool), Some(dlg)); // a modal dialog disables every window
    assert_eq!(forms.blocker(dlg), None);
    // a dialog of the dialog blocks it and the rest; a window it shows stays usable
    let sub = forms.open(named(&fonts, "Sub"), Some(dlg), true);
    let help = forms.open(named(&fonts, "Help"), Some(sub), false);
    assert_eq!(forms.blocker(main), Some(sub));
    assert_eq!(forms.blocker(dlg), Some(sub));
    assert_eq!(forms.blocker(help), None);

    // closing the dialog closes what it owns, owned forms first, with `Cancel`
    forms.request_close(sub, DialogResult::Yes);
    forms.request_close(dlg, DialogResult::Ok);
    forms.request_close(dlg, DialogResult::No); // asked twice: the first counts
    assert_eq!(forms.closing.len(), 2);
    let (id, r) = forms.closing.pop_front().unwrap();
    let (id2, r2) = forms.closing.pop_front().unwrap();
    assert_eq!((id, r, id2, r2), (sub, DialogResult::Yes, dlg, DialogResult::Ok));
    forms.request_close(sub, DialogResult::Yes);
    let closed = forms.remove(dlg, DialogResult::Ok);
    let got: Vec<_> = closed.iter().map(|c| (c.root.name.as_str(), c.result, c.owner)).collect();
    assert_eq!(
        got,
        vec![
            ("Help", DialogResult::Cancel, Some(sub)),
            ("Sub", DialogResult::Cancel, Some(dlg)),
            ("Dlg", DialogResult::Ok, Some(main))
        ]
    );
    assert!(forms.closing.is_empty()); // pending closes of removed forms are dropped
    assert_eq!(forms.blocker(main), None);
    assert_eq!(forms.blocker(tool), None);
    assert!(forms.remove(dlg, DialogResult::Ok).is_empty());

    let mut cx = Context { forms: &mut forms, fonts: &fonts, form: main, windows: None };
    assert_eq!(cx.find("Tool"), Some(tool));
    assert_eq!(cx.root().name, "Main");
    let d = cx.show_modal(named(&fonts, "Dlg2"));
    assert_eq!(cx.get(d).map(|c| c.name.clone()), Some("Dlg2".into()));
    assert!(cx.set_focus(d, "edit"));
    cx.close(d, DialogResult::Ok);
    assert_eq!(forms.blocker(main), Some(d)); // until the host carries out the close
    assert_eq!(forms.closing.front(), Some(&(d, DialogResult::Ok)));
}

#[test]
fn stored_position_returns_to_its_monitor_of_another_scale() {
    let (one, two) = (Scale::ONE, Scale::whole(2));
    // the primary monitor at 100 %, right of it one at 200 %
    let monitors =
        [(ScreenRect::new(0, 0, 1920, 1080), one), (ScreenRect::new(1920, 0, 3840, 2160), two)];
    let all = [monitors[0].0, monitors[1].0];
    let restore = |x: i32, y: i32, scale: i32| {
        let scale = Scale::whole(scale);
        let s = saved_scale(x, y, None, scale, &monitors);
        let (px, py) =
            place(Placement::Saved { x, y, scale: None }, (400, 300), s, None, None, None).unwrap();
        onto_monitor(ScreenRect::new(px, py, 400, 300), &all, 0)
    };
    // closed at the physical position 5000, 400 on the second monitor: stored as 2500, 200.
    // The new window is made on the primary monitor; with its scale the window would go to
    // 2500, 200, left of where it was
    let saved = Placement::Saved { x: 2500, y: 200, scale: None };
    assert_eq!(place(saved, (400, 300), one, None, None, None), Some((2500, 200)));
    assert_eq!(restore(2500, 200, 1), (5000, 400));
    // a position only the primary monitor holds stays, whichever monitor the window is made on
    assert_eq!(restore(100, 50, 1), (100, 50));
    assert_eq!(restore(100, 50, 2), (100, 50));
    // a position both monitors could hold keeps the scale of the new window (the stored
    // position does not say which monitor it was on)
    assert_eq!(restore(1000, 500, 1), (1000, 500));
    assert_eq!(restore(1000, 500, 2), (2000, 1000));
    // on no monitor at any scale: as before
    assert_eq!(saved_scale(-5000, 0, None, two, &monitors), two);
    assert_eq!(saved_scale(10, 10, None, two, &[]), two);
    // the other way round: the primary monitor at 200 %, one at 100 % right of it; a window
    // stored there at 4000, 100 would go to 8000, 200 and be pushed to the monitor's edge
    let monitors =
        [(ScreenRect::new(0, 0, 3840, 2160), two), (ScreenRect::new(3840, 0, 1920, 1080), one)];
    assert_eq!(saved_scale(4000, 100, None, two, &monitors), one);
    assert_eq!(saved_scale(200, 150, None, two, &monitors), two);
}

#[test]
fn stored_position_at_a_fractional_scale() {
    // the primary monitor at 100 %, right of it a 2560 px one at 125 %
    let (one, five_fourths) = (Scale::ONE, Scale::from_dpi(120));
    let monitors = [
        (ScreenRect::new(0, 0, 1920, 1080), one),
        (ScreenRect::new(1920, 0, 2560, 1440), five_fourths),
    ];
    // closed at physical 2500, 300 on the second monitor: stored as the logical pixels the
    // window's corner lies in, 2000, 240
    let (x, y) = (five_fourths.logical(2500), five_fourths.logical(300));
    assert_eq!((x, y), (2000, 240));
    // made on the primary monitor, the position goes back at 125 %
    let s = saved_scale(x, y, None, one, &monitors);
    assert_eq!(s, five_fourths);
    assert_eq!(
        place(Placement::Saved { x, y, scale: None }, (400, 300), s, None, None, None),
        Some((2500, 300))
    );
    // an odd physical position comes back to the pixel the rounding gives it
    let (x, y) = (five_fourths.logical(2503), five_fourths.logical(301));
    assert_eq!((x, y), (2002, 241));
    let back =
        place(Placement::Saved { x, y, scale: None }, (400, 300), five_fourths, None, None, None);
    assert_eq!(back, Some((2503, 301)));
}

/// A position stored with its scale goes back to its physical place also where the monitors
/// leave the inference in doubt (WI-8).
#[test]
fn stored_position_with_its_scale() {
    let (one, two) = (Scale::ONE, Scale::whole(2));
    // the primary monitor at 100 %, right of it one at 200 %
    let monitors =
        [(ScreenRect::new(0, 0, 1920, 1080), one), (ScreenRect::new(1920, 0, 3840, 2160), two)];
    let all = [monitors[0].0, monitors[1].0];
    // closed at physical 2000, 1000 on the second monitor: logical 1000, 500, which the first
    // monitor holds at 100 % as well
    let (x, y) = (two.logical(2000), two.logical(1000));
    let restore = |stored: Option<Scale>, new: Scale| {
        let s = saved_scale(x, y, stored, new, &monitors);
        let saved = Placement::Saved { x, y, scale: stored };
        let (px, py) = place(saved, (400, 300), s, None, None, None).unwrap();
        onto_monitor(ScreenRect::new(px, py, 400, 300), &all, 0)
    };
    // without the scale the window made on the primary monitor stays there
    assert_eq!(restore(None, one), (1000, 500));
    // with it the window goes back whichever monitor it is made on
    assert_eq!(restore(Some(two), one), (2000, 1000));
    assert_eq!(restore(Some(two), two), (2000, 1000));
    // a scale no monitor has any longer still gives the physical position
    assert_eq!(saved_scale(x, y, Some(Scale::from_dpi(144)), one, &[]), Scale::from_dpi(144));
    assert_eq!(Placement::Saved { x, y, scale: Some(two) }.saved_scale(), Some(two));
    assert_eq!(Placement::CenterOnOwner.saved_scale(), None);
}

#[test]
fn placement() {
    let screen = Some(ScreenRect::new(0, 0, 1920, 1080));
    let owner = Some(ScreenRect::new(100, 100, 600, 400));
    let main = Some(ScreenRect::new(1000, 500, 800, 500));
    let p = |pos: Placement, o, m| place(pos, (200, 100), Scale::ONE, o, m, screen);
    let saved = Placement::Saved { x: 30, y: 40, scale: None };
    assert_eq!(p(saved, owner, main), Some((30, 40)));
    // stored in logical pixels
    assert_eq!(place(saved, (200, 100), Scale::whole(2), owner, main, screen), Some((60, 80)));
    assert_eq!(Placement::default(), Placement::CenterOnOwner);
    assert_eq!(p(Placement::CenterOnScreen, owner, main), Some((860, 490)));
    assert_eq!(p(Placement::CenterOnOwner, owner, main), Some((300, 250)));
    assert_eq!(p(Placement::CenterOnOwner, None, main), Some((1300, 700)));
    assert_eq!(p(Placement::CenterOnOwner, None, None), Some((860, 490)));
    assert_eq!(p(Placement::CenterOnMain, owner, main), Some((1300, 700)));
    assert_eq!(p(Placement::Default, owner, main), None);
    // not beyond the screen's top left corner
    assert_eq!(
        place(Placement::CenterOnOwner, (800, 600), Scale::ONE, owner, None, screen),
        Some((0, 0))
    );
    // two thirds of the work area, centred; placed by the host itself
    let work = Placement::WorkArea { num: 2, den: 3 };
    assert_eq!(p(work, owner, main), None);
    assert_eq!(
        share_of(ScreenRect::new(0, 0, 1920, 1040), 2, 3),
        ScreenRect::new(320, 174, 1280, 693)
    );
    assert_eq!(
        share_of(ScreenRect::new(1920, 40, 1200, 900), 2, 3),
        ScreenRect::new(2120, 190, 800, 600)
    );
    let close_only =
        widget::CaptionButtons { system_menu: true, minimize: false, maximize: false, help: false };
    let none = widget::CaptionButtons { system_menu: false, ..close_only };
    let all = widget::CaptionButtons::default();
    assert_eq!(window_buttons(&close_only, Border::Resizable), WindowButtons::CLOSE);
    assert_eq!(window_buttons(&close_only, Border::Dialog), WindowButtons::CLOSE);
    assert_eq!(window_buttons(&all, Border::Single), WindowButtons::all());
    // a dialog without a system menu has no close button (languages, command dialog); on
    // Windows it has no system menu at all, and Alt+F4 closes it
    let without = if cfg!(windows) { WindowButtons::CLOSE } else { WindowButtons::empty() };
    assert_eq!(window_buttons(&none, Border::Single), without);
    assert_eq!(window_buttons(&none, Border::Dialog), without);
    assert_eq!(window_buttons(&all, Border::Dialog), WindowButtons::CLOSE);
}

#[test]
fn handled_close_keeps_the_form_open() {
    assert_eq!(closes(Flow::Continue, Some(DialogResult::Cancel)), Some(DialogResult::Cancel));
    assert_eq!(closes(Flow::StayOpen, Some(DialogResult::Cancel)), None);
    assert_eq!(
        closes(Flow::Close(DialogResult::Ok), Some(DialogResult::Cancel)),
        Some(DialogResult::Ok)
    );
    assert_eq!(closes(Flow::Continue, None), None);
    let fonts = Fonts::new(None, &[]);
    let mut h = Harness::new(&fonts);
    let main = h.open(named(&fonts, "Main"));
    let mut handler = |_: &mut Context, ev: AppEvent| match ev {
        AppEvent::Control(Event::Close(_)) => Flow::StayOpen,
        _ => Flow::Continue,
    };
    h.event(main, AppEvent::Control(Event::Close(DialogResult::Cancel)), &mut handler);
    assert_eq!(h.names(), ["Main"]);
    let mut handler = |_: &mut Context, _: AppEvent| Flow::Continue;
    h.event(main, AppEvent::Control(Event::Close(DialogResult::Cancel)), &mut handler);
    assert!(h.names().is_empty());
}

#[test]
fn main_form_closes_its_forms_first() {
    let fonts = Fonts::new(None, &[]);
    let mut h = Harness::new(&fonts);
    let main = h.open(named(&fonts, "Main"));
    let mut open = |cx: &mut Context, _: AppEvent| {
        cx.show(named(&fonts, "Stations"));
        cx.show(named(&fonts, "Status"));
        Flow::Continue
    };
    h.event(main, AppEvent::Wake, &mut open);
    assert_eq!(h.names(), ["Main", "Stations", "Status"]);
    // the main form ends: its forms are reported closed to it, last opened first
    let mut seen = Vec::new();
    let mut handler = |_: &mut Context, ev: AppEvent| {
        if let AppEvent::Closed { root, result, .. } = ev {
            seen.push((root.name.clone(), result));
        }
        Flow::Continue
    };
    h.event(main, AppEvent::Control(Event::Close(DialogResult::Ok)), &mut handler);
    assert!(h.names().is_empty());
    assert_eq!(
        seen,
        [
            ("Status".to_string(), DialogResult::Cancel),
            ("Stations".to_string(), DialogResult::Cancel)
        ]
    );
}

#[test]
fn blit_fills_the_rest() {
    let mut image = Bitmap::new(2, 2, color::Rgb(0x123456));
    image.set(1, 1, color::Rgb(0xABCDEF));
    let mut buf = vec![0u32; 3 * 3];
    let face = color::BTN_FACE.0;
    blit(&mut buf, 3, 3, &image, 0, face);
    assert_eq!(buf, vec![0x123456, 0x123456, face, 0x123456, 0xABCDEF, face, face, face, face]);
    // A window smaller than the image clips it.
    let mut buf = vec![0u32; 1];
    blit(&mut buf, 1, 1, &image, 0, face);
    assert_eq!(buf, vec![0x123456]);
    // the form's `border_width`: the image one pixel in, framed
    let mut buf = vec![0u32; 4 * 4];
    blit(&mut buf, 4, 4, &image, 1, 7);
    assert_eq!(
        buf,
        vec![7, 7, 7, 7, 7, 0x123456, 0x123456, 7, 7, 0x123456, 0xABCDEF, 7, 7, 7, 7, 7]
    );
    // larger than the window
    let mut buf = vec![0u32; 2 * 2];
    blit(&mut buf, 2, 2, &image, 1, 7);
    assert_eq!(buf, vec![7, 7, 7, 0x123456]);
}

#[test]
fn keys_and_text() {
    assert_eq!(named_key(&WKey::Named(NamedKey::F12)), Some(Key::F(12)));
    assert_eq!(named_key(&WKey::Named(NamedKey::F24)), Some(Key::F(24)));
    assert_eq!(named_key(&WKey::Named(NamedKey::F25)), None);
    assert_eq!(named_key(&WKey::Named(NamedKey::ArrowUp)), Some(Key::Up));
    assert_eq!(named_key(&WKey::Named(NamedKey::ContextMenu)), Some(Key::Apps));
    assert_eq!(named_key(&WKey::Character("a".into())), None);
    assert_eq!(named_key(&WKey::Character(" ".into())), Some(Key::Space));
    assert_eq!(char_of(&WKey::Character("A".into())), Some('a'));
    assert_eq!(printable("a\tb\r\u{8}"), "ab");
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    assert!(text_allowed(Mods::default()));
    assert!(!text_allowed(ctrl));
    if !cfg!(target_os = "macos") {
        assert!(text_allowed(Mods { ctrl: true, alt: true, ..Mods::default() }));
    }
    // the key left of 1 by its place, with Ctrl (also with Shift), not with Alt or alone
    use winit::keyboard::{KeyCode, PhysicalKey};
    let left_of_1 = PhysicalKey::Code(KeyCode::Backquote);
    assert_eq!(left_of_one(left_of_1, ctrl), Some(Key::LeftOfOne));
    assert_eq!(left_of_one(left_of_1, Mods { shift: true, ..ctrl }), Some(Key::LeftOfOne));
    assert_eq!(left_of_one(left_of_1, Mods { alt: true, ..ctrl }), None);
    assert_eq!(left_of_one(left_of_1, Mods::default()), None);
    assert_eq!(left_of_one(PhysicalKey::Code(KeyCode::Digit1), ctrl), None);
    // the display's scale as it is, 125 % and 150 % too
    assert_eq!(Scale::from_factor(1.25).dpi(), 120);
    assert_eq!(Scale::from_factor(1.5).dpi(), 144);
    assert_eq!(Scale::from_factor(0.5), Scale::ONE);
}

/// The program's icon is read as RGBA: the PNG of the program as it is, an RGB one opaque,
/// anything else not at all.
#[test]
fn the_icon_png_becomes_rgba() {
    let icon =
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/icons/paxon-128.png"));
    let (rgba, w, h) = rgba_of_png(icon).unwrap();
    assert_eq!((w, h, rgba.len()), (128, 128, 128 * 128 * 4));
    assert_eq!(rgba[3], 0, "the corner is transparent");
    let mut rgb = Vec::new();
    let mut enc = png::Encoder::new(&mut rgb, 2, 1);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
    assert_eq!(rgba_of_png(&rgb), Some((vec![1, 2, 3, 255, 4, 5, 6, 255], 2, 1)));
    assert_eq!(rgba_of_png(b"no png"), None);
}

/// A dialog over a window on a monitor of another scale is centred with the size it has there.
#[test]
fn a_window_is_centred_with_its_size_on_the_other_monitor() {
    use super::placement::{scale_at, size_there};
    let (one, two) = (Scale::ONE, Scale::whole(2));
    assert_eq!(size_there((401, 300), one, one), (401, 300));
    assert_eq!(size_there((400, 300), one, two), (800, 600));
    assert_eq!(size_there((801, 600), two, one), (401, 300));
    let owner = Some(ScreenRect::new(1920, 0, 2000, 1200));
    let at = |outer| place(Placement::CenterOnOwner, outer, two, owner, None, None);
    assert_eq!(at(size_there((400, 300), one, two)), Some((2520, 300)));
    let monitors =
        [(ScreenRect::new(0, 0, 1920, 1080), one), (ScreenRect::new(1920, 0, 3840, 2160), two)];
    assert_eq!(scale_at(1919, 5, &monitors), Some(one));
    assert_eq!(scale_at(1920, 5, &monitors), Some(two));
    assert_eq!(scale_at(-1, 5, &monitors), None);
}

/// Only the windows of forms the program could change are drawn anew, not those it reads.
#[test]
fn reading_a_form_does_not_draw_it_anew() {
    let fonts = Fonts::new(None, &[]);
    let mut h = Harness::new(&fonts);
    let form = |name: &str| {
        Control::new(name, crate::widget::Kind::Window(Default::default()), Rect::default())
    };
    let (main, other) = (h.open(form("Main")), h.open(form("Other")));
    assert_eq!(h.take_changed(), ["Main", "Other"]);
    h.event(main, AppEvent::Wake, &mut |cx: &mut Context, _| {
        assert_eq!((cx.view().name.as_str(), cx.form()), ("Main", main));
        assert_eq!(cx.peek(other).unwrap().name, "Other");
        Flow::Continue
    });
    assert!(h.take_changed().is_empty());
    h.event(main, AppEvent::Wake, &mut |cx: &mut Context, _| {
        cx.get(other).unwrap().visible = true;
        Flow::Continue
    });
    assert_eq!(h.take_changed(), ["Other"]);
}
