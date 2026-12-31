use super::*;
use crate::font::Fonts;
use crate::interact::{drop_target_at, target_at};
use crate::menu::Menus;
use crate::scale::Scale;

fn t(key: &str, text: &str, rect: Rect) -> Option<Target> {
    Some(Target::new(key.into(), text.into(), rect))
}

fn face() -> (Fonts, Face) {
    let fonts = Fonts::new(None, &[]);
    let f = hint_face(&fonts);
    (fonts, f)
}

const BOUNDS: Rect = Rect::new(0, 0, 600, 400);
const A: Rect = Rect::new(10, 10, 50, 20);
const B: Rect = Rect::new(70, 10, 50, 20);

#[test]
fn short_and_long() {
    assert_eq!(short_hint("Kurz|Lang"), "Kurz");
    assert_eq!(long_hint("Kurz|Lang"), "Lang");
    assert_eq!(short_hint("Nur"), "Nur");
    assert_eq!(long_hint("Nur"), "Nur");
    assert_eq!(short_hint("a|b|c"), "a");
    assert_eq!(long_hint("a|b|c"), "b|c");
    assert_eq!(short_hint("|"), "");
}

/// A console: one hint control that restarts after 4 px of movement.
fn console(text: &str) -> Option<Target> {
    Some(Target { moves: Some(4), ..Target::new("con".into(), text.into(), BOUNDS) })
}

#[test]
fn a_console_hint_restarts_after_four_pixels() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, None, console("DL1ABC: Ulf"), 100, 50);
    assert!(h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(h.visible()[0].text, "DL1ABC: Ulf");
    // 3 px across and down, onto another word or line: the hint stays
    let t1 = t0 + Duration::from_secs(1);
    assert!(!h.mouse_move(t1, None, console("DB0XYZ"), 103, 53));
    assert_eq!(h.visible()[0].text, "DL1ABC: Ulf");
    assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_HIDE_PAUSE));
    // 4 px from where it came up: it goes, and comes after the full pause
    assert!(h.mouse_move(t1, None, console("DB0XYZ"), 104, 50));
    assert!(h.visible().is_empty());
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    // each move far enough from there restarts the pause
    let t2 = t1 + Duration::from_millis(300);
    h.mouse_move(t2, None, console("DB0XYZ"), 101, 50);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    h.mouse_move(t2, None, console("DB0XYZ"), 110, 50);
    assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
    assert!(h.tick(t2 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(h.visible()[0].text, "DB0XYZ");
    // without text nothing shows, and small moves do not start it again
    let t3 = t2 + Duration::from_secs(1);
    assert!(h.mouse_move(t3, None, console(""), 120, 50));
    assert!(!h.tick(t3 + HINT_PAUSE, &f, BOUNDS));
    assert!(h.visible().is_empty());
    assert!(!h.mouse_move(t3 + HINT_PAUSE, None, console("DL1ABC"), 122, 52));
    assert_eq!(h.deadline(), None);
    // a console hint does not shorten the pause of the next control
    h.mouse_move(t3, None, console("DL1ABC"), 130, 50);
    h.tick(t3 + HINT_PAUSE, &f, BOUNDS);
    let t4 = t3 + Duration::from_secs(2);
    h.mouse_move(t4, t("a", "Verbinden", A), None, 20, 15);
    assert_eq!(h.deadline(), Some(t4 + HINT_PAUSE));
}

#[test]
fn clicks_keys_and_leaving_keep_a_console_hint_and_its_place() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    // a click or a key: the hint stays until it hides by time
    assert!(!h.input());
    assert!(!h.key_down());
    assert_eq!(h.visible()[0].text, "DL1ABC");
    assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_HIDE_PAUSE));
    // the mouse leaving the window or moving where no hints are (a menu open) leaves it
    // too, until it hides by time
    let t1 = t0 + Duration::from_secs(1);
    assert!(!h.leave());
    assert!(!h.mouse_move(t1, None, None, 500, 300));
    assert_eq!(h.visible()[0].text, "DL1ABC");
    assert!(h.tick(t0 + HINT_PAUSE + HINT_HIDE_PAUSE, &f, BOUNDS));
    assert!(h.visible().is_empty());
    // back near where it came up nothing starts, 4 px away the pause runs
    assert!(!h.mouse_move(t1, None, console("DL1ABC"), 102, 51));
    assert_eq!(h.deadline(), None);
    assert!(!h.mouse_move(t1, None, console("DL1ABC"), 100, 54));
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    // leaving before it came: it does not come, and its place is forgotten
    assert!(!h.leave());
    assert_eq!(h.deadline(), None);
    assert!(!h.mouse_move(t1, None, console("DL1ABC"), 101, 51));
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    // the program losing the focus hides it at once; its place stays
    h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
    assert!(h.cancel());
    assert!(h.visible().is_empty());
    h.mouse_move(t1, None, console("DL1ABC"), 100, 54);
    assert_eq!(h.deadline(), None);
    // another console's hint is not held back by this place
    let other = Some(Target { moves: Some(4), ..Target::new("con2".into(), "x".into(), BOUNDS) });
    h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
    let t2 = t1 + Duration::from_secs(1);
    h.mouse_move(t2, None, other, 100, 54);
    assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
    // other controls' hints still go with a click
    h.mouse_move(t2, t("a", "Eins", A), None, 20, 15);
    h.tick(t2 + HINT_PAUSE, &f, BOUNDS);
    assert!(h.input());
    assert!(h.visible().is_empty());
}

/// The texts of the hints painted, bottom to top.
fn texts(h: &HintState) -> Vec<&str> {
    h.visible().iter().map(|h| h.text.as_str()).collect()
}

#[test]
fn console_and_application_hints_show_side_by_side() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    // over the console the application's hint control is the console, without a hint text
    let app_con = || t("con", "", BOUNDS);
    h.mouse_move(t0, app_con(), console("DL1ABC"), 100, 50);
    assert!(h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(texts(&h), ["DL1ABC"]);
    // onto a toolbar button: the console's hint stays, the button's comes after the full
    // pause (the console's did not make hints active) and lies above it
    let t1 = t0 + Duration::from_secs(1);
    assert!(!h.mouse_move(t1, t("a", "Verbinden", A), None, 20, 15));
    assert_eq!(texts(&h), ["DL1ABC"]);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(texts(&h), ["DL1ABC", "Verbinden"]);
    // a click takes only the button's
    assert!(h.input());
    assert_eq!(texts(&h), ["DL1ABC"]);
    let t2 = t1 + Duration::from_secs(1);
    h.mouse_move(t2, t("a", "Verbinden", A), None, 21, 15);
    h.tick(t2 + HINT_PAUSE, &f, BOUNDS);
    assert_eq!(texts(&h), ["DL1ABC", "Verbinden"]);
    // each hides by its own timer
    let gone = t0 + HINT_PAUSE + HINT_HIDE_PAUSE;
    assert_eq!(h.deadline(), Some(gone));
    assert!(h.tick(gone, &f, BOUNDS));
    assert_eq!(texts(&h), ["Verbinden"]);
    assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE + HINT_HIDE_PAUSE));
    // back onto the console: the button's hint goes at once (another hint control), the
    // console's comes after the full pause; the console has no hint text of the
    // application's, so the next control waits the full pause again
    let t3 = gone + Duration::from_secs(1);
    assert!(h.mouse_move(t3, app_con(), console("DB0XYZ"), 110, 50));
    assert!(h.visible().is_empty());
    assert_eq!(h.deadline(), Some(t3 + HINT_SHORT_PAUSE));
    assert!(!h.tick(t3 + HINT_SHORT_PAUSE, &f, BOUNDS));
    assert_eq!(h.deadline(), Some(t3 + HINT_PAUSE));
    assert!(h.tick(t3 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(texts(&h), ["DB0XYZ"]);
    let t4 = t3 + Duration::from_secs(1);
    h.mouse_move(t4, t("b", "Trennen", B), None, 80, 15);
    assert_eq!(h.deadline(), Some(t4 + HINT_PAUSE));
    h.tick(t4 + HINT_PAUSE, &f, BOUNDS);
    assert_eq!(texts(&h), ["DB0XYZ", "Trennen"]);
    // the program losing the focus hides both
    assert!(h.cancel());
    assert!(h.visible().is_empty() && h.deadline().is_none());
}

#[test]
fn each_console_has_its_own_hint() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let other = |text: &str| {
        Some(Target { moves: Some(4), ..Target::new("con2".into(), text.into(), BOUNDS) })
    };
    let t0 = Instant::now();
    h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    // straight onto another console: the first one's hint stays, the second's comes after
    // the full pause and lies above it
    let t1 = t0 + Duration::from_secs(1);
    assert!(!h.mouse_move(t1, None, other("DB0XYZ"), 101, 300));
    assert_eq!(texts(&h), ["DL1ABC"]);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(texts(&h), ["DL1ABC", "DB0XYZ"]);
    // each hides by its own timer
    let gone = t0 + HINT_PAUSE + HINT_HIDE_PAUSE;
    assert_eq!(h.deadline(), Some(gone));
    assert!(h.tick(gone, &f, BOUNDS));
    assert_eq!(texts(&h), ["DB0XYZ"]);
    // back near where the first one's came up: nothing starts there, the second's stays
    let t2 = gone + Duration::from_millis(100);
    assert!(!h.mouse_move(t2, None, console("DL1ABC"), 102, 52));
    assert_eq!(texts(&h), ["DB0XYZ"]);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE + HINT_HIDE_PAUSE));
    // farther away it starts; leaving for the other console before it came drops it there
    assert!(!h.mouse_move(t2, None, console("DL1ABC"), 110, 50));
    assert_eq!(h.deadline(), Some(t2 + HINT_PAUSE));
    assert!(!h.mouse_move(t2, None, other("DB0XYZ"), 103, 302));
    assert!(!h.tick(t2 + HINT_PAUSE, &f, BOUNDS));
    assert_eq!(texts(&h), ["DB0XYZ"]);
    // the program losing the focus hides every console's hint
    assert!(h.cancel());
    assert!(h.visible().is_empty() && h.deadline().is_none());
}

#[test]
fn the_key_hint_lies_above_a_console_hint() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, None, console("DL1ABC"), 100, 50);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    // Ctrl+H: the key leaves the console's hint, the key hint comes above it
    assert!(!h.key_down());
    assert!(h.show_key_hint("DB0ABC", 5, 30, &f, BOUNDS));
    assert_eq!(texts(&h), ["DL1ABC", "DB0ABC"]);
    // the next key takes only the key hint
    assert!(h.key_down());
    assert_eq!(texts(&h), ["DL1ABC"]);
}

#[test]
fn shows_after_pause_and_hides() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    assert!(!h.mouse_move(t0, t("a", "Verbinden", A), None, 20, 15));
    assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE));
    // moving inside the control before the hint showed restarts the pause (stale cursor rect)
    let t1 = t0 + Duration::from_millis(300);
    h.mouse_move(t1, t("a", "Verbinden", A), None, 21, 15);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    assert!(!h.tick(t1 + Duration::from_millis(499), &f, BOUNDS));
    assert!(h.visible().is_empty());
    assert!(h.tick(t1 + HINT_PAUSE, &f, BOUNDS));
    let hint = h.visible()[0];
    assert_eq!(hint.text, "Verbinden");
    assert_eq!((hint.rect.x, hint.rect.y), (21, 15 + 31));
    // now moves inside the cursor rect leave it alone
    let t2 = t1 + HINT_PAUSE;
    assert!(!h.mouse_move(t2, t("a", "Verbinden", A), None, 30, 20));
    assert_eq!(h.deadline(), Some(t2 + HINT_HIDE_PAUSE));
    assert!(h.tick(t2 + HINT_HIDE_PAUSE, &f, BOUNDS));
    assert!(h.visible().is_empty());
    assert_eq!(h.deadline(), None);
    // still active: the next control shows after the short pause
    let t3 = t2 + HINT_HIDE_PAUSE + Duration::from_secs(1);
    h.mouse_move(t3, t("b", "Trennen", B), None, 80, 15);
    assert_eq!(h.deadline(), Some(t3 + HINT_SHORT_PAUSE));
}

#[test]
fn short_pause_between_controls() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    assert!(!h.visible().is_empty());
    let t1 = t0 + Duration::from_secs(1);
    assert!(h.mouse_move(t1, t("b", "Zwei", B), None, 80, 15), "hides at once");
    assert!(h.visible().is_empty());
    assert_eq!(h.deadline(), Some(t1 + HINT_SHORT_PAUSE));
    // over an edit the I-beam's margin applies
    h.set_cursor(CursorIcon::Text);
    h.tick(t1 + HINT_SHORT_PAUSE, &f, BOUNDS);
    assert_eq!(h.visible()[0].text, "Zwei");
    assert_eq!(h.visible()[0].rect.y, 15 + 15);
    // the same control, outside the cursor rect (another toolbar button): short pause too
    let t2 = t1 + Duration::from_secs(1);
    h.mouse_move(t2, t("b", "Drei", A), None, 20, 15);
    assert_eq!(h.deadline(), Some(t2 + HINT_SHORT_PAUSE));
}

#[test]
fn cancelled_by_input_and_leaving() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    assert!(h.cancel());
    assert!(h.visible().is_empty() && h.deadline().is_none());
    assert!(!h.cancel());
    // after a cancel the full pause applies again
    let t1 = t0 + Duration::from_secs(1);
    h.mouse_move(t1, t("a", "Eins", A), None, 20, 15);
    assert_eq!(h.deadline(), Some(t1 + HINT_PAUSE));
    // no hint control under the mouse
    h.tick(t1 + HINT_PAUSE, &f, BOUNDS);
    assert!(h.mouse_move(t1 + HINT_PAUSE, None, None, 300, 300));
    assert!(h.visible().is_empty() && h.deadline().is_none());
}

#[test]
fn empty_text_shows_nothing() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    let t0 = Instant::now();
    h.mouse_move(t0, t("a", "", A), None, 20, 15);
    assert!(!h.tick(t0 + HINT_PAUSE, &f, BOUNDS));
    assert!(h.visible().is_empty() && h.deadline().is_none());
    // no hint text: the state is cancelled, the next control waits the full pause
    h.mouse_move(t0 + HINT_PAUSE, t("b", "Zwei", B), None, 80, 15);
    assert_eq!(h.deadline(), Some(t0 + HINT_PAUSE + HINT_PAUSE));
}

#[test]
fn key_hint() {
    let (_fonts, f) = face();
    let mut h = HintState::new();
    assert!(h.show_key_hint("DB0ABC\rName: X|", 5, 30, &f, BOUNDS));
    let k = h.visible()[0].clone();
    assert_eq!(k.text, "DB0ABC\rName: X");
    assert_eq!((k.rect.x, k.rect.y), (5, 30));
    assert_eq!(k.rect.h, 2 * f.height() + 5);
    // mouse clicks leave it, keys remove it
    assert!(!h.cancel());
    assert!(!h.visible().is_empty());
    assert!(h.key_down());
    assert!(h.visible().is_empty());
    // a mouse hint replaces it
    h.show_key_hint("X", 5, 30, &f, BOUNDS);
    let t0 = Instant::now();
    h.mouse_move(t0, t("a", "Eins", A), None, 20, 15);
    h.tick(t0 + HINT_PAUSE, &f, BOUNDS);
    assert_eq!(h.visible()[0].text, "Eins");
    h.cancel();
    assert!(h.visible().is_empty());
}

#[test]
fn size_and_lines() {
    let (_fonts, f) = face();
    let lh = f.height();
    let (w, hgt) = hint_size("Wg", &f, MAX_WIDTH);
    assert_eq!((w, hgt), (f.text_width("Wg") + 10, lh + 5));
    assert_eq!(hint_lines("a\rb\r\nc\nd", &f, MAX_WIDTH), ["a", "b", "c", "d"]);
    assert_eq!(hint_size("a\rbb", &f, MAX_WIDTH), (f.text_width("bb") + 10, 2 * lh + 5));
    // word wrap at the maximum width
    let max = f.text_width("eins zwei");
    assert_eq!(hint_lines("eins zwei drei", &f, max), ["eins zwei", "drei"]);
}

#[test]
fn placement_stays_inside() {
    let (_fonts, f) = face();
    let (w, h) = hint_size("Verbinden", &f, MAX_WIDTH);
    assert_eq!(place("Verbinden", &f, 100, 50, 31, BOUNDS), Rect::new(100, 81, w, h));
    // right edge: moved left
    let r = place("Verbinden", &f, 590, 50, 31, BOUNDS);
    assert_eq!((r.x, r.right()), (600 - w, 600));
    // bottom (status bar): above the mouse
    let r = place("Verbinden", &f, 100, 390, 31, BOUNDS);
    assert_eq!(r.bottom(), 390);
    // tiny bounds: left and top win
    let r = place("Verbinden", &f, 5, 5, 31, Rect::new(0, 0, 20, 10));
    assert_eq!((r.x, r.y), (0, 0));
}

#[test]
fn paints_like_hintu() {
    let (fonts, f) = face();
    let _ = fonts;
    let mut bmp = Bitmap::new(60, 30, Rgb::hex(0xFF00FF));
    let (w, h) = hint_size("Wg", &f, MAX_WIDTH);
    let hint = Hint { text: "Wg".into(), rect: Rect::new(2, 3, w, h) };
    paint(&mut bmp, &hint, &f);
    let r = hint.rect;
    assert_eq!(bmp.get(r.x, r.y), Some(EDGE_LIGHT));
    assert_eq!(bmp.get(r.x, r.bottom() - 2), Some(EDGE_LIGHT));
    assert_eq!(bmp.get(r.right() - 1, r.y), Some(EDGE_DARK));
    assert_eq!(bmp.get(r.x, r.bottom() - 1), Some(EDGE_DARK));
    assert_eq!(bmp.get(r.right(), r.y), Some(Rgb::hex(0xFF00FF)));
    // the client area: plain light blue
    assert_eq!(bmp.get(r.x + 1, r.y + 1), Some(BACKGROUND));
    assert_eq!(bmp.get(r.right() - 2, r.bottom() - 2), Some(BACKGROUND));
    // dark text inside
    let dark = (r.y + 2..r.bottom() - 1)
        .flat_map(|y| (r.x + 5..r.right() - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| bmp.get(x, y).is_some_and(|c| c.r() < 0x60))
        .count();
    assert!(dark > 10, "{dark}");
}

/// At a display scale the rounded advances of the scaled font can be wider than the logical
/// text measured: the box grows to hold the text and stays in the window at its right edge.
#[test]
fn the_text_fits_its_box_at_every_scale() {
    let (fonts, logical) = face();
    let text = "Verbunden mit Paxon auf 10.80.1.14:9453";
    let mut wider = false;
    for factor in [1.25, 1.5, 1.75, 2.0, 2.25] {
        let s = Scale::from_factor(factor);
        let f = hint_face(fonts.at(s));
        let (w, h) = hint_size(text, &logical, MAX_WIDTH);
        let (bw, bh) = (w + 40, h + 10);
        let mut bmp = Bitmap::with_scale(bw as u32, bh as u32, Rgb::hex(0xFF00FF), s);
        // placed at the right edge as `place` puts it
        let hint = Hint { text: text.into(), rect: Rect::new(bw - w, 5, w, h) };
        paint(&mut bmp, &hint, &f);
        let drawn = f.scaled_text_width(text, s);
        wider |= drawn > logical.text_width(text);
        let y = s.px(5 + h / 2);
        let row: Vec<_> = (0..bmp.width() as i32).map(|x| bmp.get_px(x, y)).collect();
        let left = row.iter().position(|&c| c == Some(EDGE_LIGHT)).unwrap() as i32;
        let right = row.iter().rposition(|&c| c == Some(EDGE_DARK)).unwrap() as i32;
        assert_eq!(right, bmp.width() as i32 - 1, "{factor}: in the window, at its edge");
        let inner = s.logical(right - left + 1);
        assert!(inner >= drawn + EXTRA_W - 1, "{factor}: box {inner}, text {drawn}");
    }
    eprintln!("scaled text wider than logical: {wider}");
}

#[test]
fn paints_at_scale_two() {
    let (fonts, _) = face();
    let f = hint_face(fonts.at(2));
    let mut bmp = Bitmap::with_scale(60, 30, Rgb::hex(0xFF00FF), 2);
    let hint = Hint { text: "Wg".into(), rect: Rect::new(0, 0, 28, 21) };
    paint(&mut bmp, &hint, &f);
    assert_eq!(bmp.get_px(1, 1), Some(EDGE_LIGHT));
    assert_eq!(bmp.get_px(2, 2), Some(BACKGROUND));
    assert_eq!(bmp.get_px(53, 39), Some(BACKGROUND));
    assert_eq!(bmp.get_px(55, 41), Some(EDGE_DARK));
}

fn form(fonts: &crate::Fonts) -> crate::Control {
    use crate::widget::*;
    use crate::{Control, Rect};
    let mut form = Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 300, 200));
    form.child("hint_panel", Kind::Panel(Panel::default()), Rect::new(0, 0, 150, 100), |c| {
        c.hint = "Panel|Langer Text".into();
        c.show_hint = Some(true);
        c.child("button", Kind::Button(Button::default()), Rect::new(10, 10, 75, 25), |_| {});
        c.child(
            "disabled_button",
            Kind::Button(Button::default()),
            Rect::new(10, 40, 75, 25),
            |c| {
                c.enabled = false;
                c.hint = "Zwei".into();
            },
        );
        c.child("disabled_label", Kind::Label(Label::default()), Rect::new(10, 70, 50, 13), |c| {
            c.enabled = false;
            c.hint = "Etikett".into();
        });
    });
    form.child("plain_panel", Kind::Panel(Panel::default()), Rect::new(150, 0, 150, 100), |c| {
        c.hint = "Ohne".into();
        c.child(
            "edit",
            Kind::Edit(Edit { word_wrap: false, ..Default::default() }),
            Rect::new(10, 10, 75, 21),
            |c| {
                c.hint = "Eingabe".into();
                c.show_hint = Some(true);
            },
        );
    });
    form.child(
        "status_bar",
        Kind::StatusBar(vec![
            Pane { size: 100, ..Default::default() },
            Pane { size: 70, hint: "eff. Baud|x".into(), ..Default::default() },
        ]),
        Rect::new(0, 180, 300, 20),
        |c| {
            c.show_hint = Some(true);
        },
    );
    form.layout(fonts);
    form
}

#[test]
fn inheritance_and_targets() {
    let fonts = Fonts::new(None, &[]);
    let form = form(&fonts);
    let menus = Menus::new(&form, &fonts);
    let at = |x, y| target_at(&form, &menus, x, y);
    // the button inherits `show_hint` and the panel's hint (short part)
    let b1 = at(20, 20).unwrap();
    assert_eq!(b1.text, "Panel");
    assert_eq!(b1.rect, Rect::new(10, 10, 75, 25));
    // a disabled windowed control lets the mouse through to its parent
    let b2 = at(20, 50).unwrap();
    assert_eq!((b2.text.as_str(), b2.rect), ("Panel", Rect::new(0, 0, 150, 100)));
    // a disabled graphic control is found
    assert_eq!(at(20, 75).unwrap().text, "Etikett");
    // no `show_hint` on the plain panel (the form's default is off)
    assert_eq!(at(200, 50), None);
    // its own `show_hint`, on
    let e = at(170, 15).unwrap();
    assert_eq!((e.text.as_str(), e.rect), ("Eingabe", Rect::new(160, 10, 75, 21)));
    assert_ne!(e.key, b1.key);
    // status bar panels: the panel's whole hint and bounds
    let p = at(120, 190).unwrap();
    assert_eq!((p.text.as_str(), p.rect), ("eff. Baud|x", Rect::new(100, 182, 70, 18)));
    let p0 = at(20, 190).unwrap();
    assert_eq!(p0.text, "");
    assert_eq!(p0.key, p.key);
}

fn bars(fonts: &crate::Fonts) -> crate::Control {
    use crate::widget::*;
    use crate::{Control, Rect};
    let mut form = Control::new("form", Kind::Window(Window::default()), Rect::new(0, 0, 400, 200));
    form.child(
        "dock",
        Kind::Dock(vec![
            Toolbar {
                name: "menu_bar".into(),
                menu_bar: true,
                items: vec![MenuItem {
                    name: "file_menu".into(),
                    caption: "&Datei".into(),
                    hint: "kein Hinweis".into(),
                    submenu: Some(Vec::new()),
                    ..Default::default()
                }],
                ..Default::default()
            },
            Toolbar {
                name: "toolbar".into(),
                row: 1,
                show_hint: Some(true),
                items: vec![
                    MenuItem {
                        name: "connect".into(),
                        caption: "Verbinden".into(),
                        hint: "Verbinden (Alt+V)|lang".into(),
                        ..Default::default()
                    },
                    MenuItem { name: "separator".into(), separator: true, ..Default::default() },
                    MenuItem {
                        name: "send".into(),
                        caption: "Senden".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        ]),
        Rect::new(0, 0, 400, 50),
        |_| {},
    );
    form.layout(fonts);
    form
}

#[test]
fn toolbar_items() {
    let fonts = Fonts::new(None, &[]);
    let form = bars(&fonts);
    let menus = Menus::new(&form, &fonts);
    let bar = menus.bar("toolbar").unwrap();
    let rects = bar.item_rects();
    let at = |r: Rect| target_at(&form, &menus, r.x + 2, r.y + 2);
    // the menu bar does not show hints
    let m = menus.bar("menu_bar").unwrap().item_rects()[0];
    assert_eq!(at(m), None);
    // an element with a hint: its short part, the element as cursor rect
    let b1 = at(rects[0]).unwrap();
    assert_eq!((b1.text.as_str(), b1.rect), ("Verbinden (Alt+V)", rects[0]));
    // without a hint: refused, the same control
    let b2 = at(rects[2]).unwrap();
    assert_eq!((b2.text.as_str(), b2.rect), ("", bar.rect()));
    assert_eq!(b1.key, b2.key);
}

#[test]
fn drop_targets() {
    let fonts = Fonts::new(None, &[]);
    let form = bars(&fonts);
    let menus = Menus::new(&form, &fonts);
    let bar = menus.bar("toolbar").unwrap();
    let rects = bar.item_rects();
    let at = |x, y| drop_target_at(&form, &menus, x, y);
    // an element of a toolbar, the toolbar beside its elements, the form
    assert_eq!(at(rects[2].x + 2, rects[2].y + 2).as_deref(), Some("send"));
    assert_eq!(at(bar.rect().x + bar.rect().w - 2, bar.rect().y + 2).as_deref(), Some("toolbar"));
    assert_eq!(at(200, 150).as_deref(), Some("form"));
    assert_eq!(at(500, 150), None);
}
