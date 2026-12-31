//! Tests of the console: font sizes, painting, scrolling, selecting with the mouse and the
//! keyboard, the caret, line headers, hints, the gutter, saving and loading. `fonts` serves
//! the tests of other controls too.

use super::draw::{paint_line, weighted};
use super::persist::SAVE_MAGIC;
use super::*;
use crate::font::Fonts;
use crate::scale::Scale;
use portable::time::Instant;

/// Fonts with Paxon.fon of the repository (`resources/fonts`).
pub(crate) fn fonts() -> Option<Fonts> {
    let fon =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/fonts/Paxon.fon");
    Some(Fonts::new(Some(&fon), &[]).with_selawik())
}

/// Every size of the console font has the cell and line of the embedded
/// bitmaps of Paxon.ttf (EBLC: ascender and descender of each strike).
#[test]
fn console_font_sizes() {
    let Some(fonts) = fonts() else { return };
    let r = Rect::new(0, 0, 400, 300);
    // name, Font.Height, cell width, cell height, line height, space above the cell
    for (name, height, cw, h, line, above) in [
        ("Paxon Small", -9, 8, 9, 11, 1),
        ("Paxon", -12, 8, 12, 14, 1),
        ("Paxon", -15, 10, 15, 18, 1),
        ("Paxon", -18, 12, 18, 22, 2),
        ("Paxon", -24, 16, 24, 28, 2),
        ("Paxon", -30, 20, 30, 36, 3),
        ("Paxon", -36, 24, 36, 42, 3),
    ] {
        let face = fonts.face(name, height, false);
        let v = View::new(r, &face);
        assert_eq!((v.cw, face.height(), v.ch, face.leading().0), (cw, h, line, above), "{height}");
        // the glyphs fill their cell: "_" in the last row but one or so, "M" from near the top
        let mut b = Bitmap::new(cw as u32, h as u32, Rgb::hex(0xFFFFFF));
        face.draw(&mut b, 0, 0, "M", Rgb::hex(0));
        let rows: Vec<i32> =
            (0..h).filter(|&y| (0..cw).any(|x| b.get(x, y) == Some(Rgb::hex(0)))).collect();
        assert!(rows.len() as i32 >= h * 2 / 3, "{height}: {rows:?}");
    }
}

/// The modern console font (IBM Plex Mono, built in) has the cells of Paxon's font and a line
/// a pixel or more shorter than its own. Where the cells are whole pixels wide at a drawing
/// scale, the letters, digits and signs keep to their cells, so a line draws in runs of one
/// colour (a few others such as "ƒ" stand out at the smallest size: such a line is drawn
/// character by character).
#[test]
fn modern_console_font_sizes() {
    let fonts = Fonts::new(None, &[]);
    let r = Rect::new(0, 0, 400, 300);
    let chars: Vec<char> = (' '..='~').chain('\u{C0}'..='\u{FF}').chain(['€', '§', '°']).collect();
    // Font.Height, cell width, line height, space above the cell
    for (height, cw, line, above) in [
        (-9, 6, 13, 0),
        (-12, 8, 15, -1),
        (-15, 10, 20, -1),
        (-18, 12, 25, -1),
        (-24, 16, 31, -2),
        (-36, 24, 46, -3),
    ] {
        let face = fonts.face("Paxon Modern", height, false);
        assert!(matches!(face, Face::Outline(..)), "{height}");
        let v = View::new(r, &face);
        assert_eq!((v.cw, v.ch, face.leading().0), (cw, line, above), "{height}");
        for dpi in
            [96, 120, 144, 192].into_iter().filter(|dpi| (cw as u32 * dpi).is_multiple_of(96))
        {
            let scale = Scale::from_dpi(dpi);
            let face = fonts.at(scale).face("Paxon Modern", height, false);
            for &c in &chars {
                assert!(face.fits_cell(c, cw, scale), "{height} {dpi} {c:?}");
            }
        }
    }
}

/// At drawing scale 2 a line of the console font looks like the font of twice the size, not
/// like the font of the size enlarged. Where twice the size is no whole multiple of the
/// font's own (125 % font size, 30 px), GDI scaling draws Paxon.ttf's outlines smoothed: grey
/// edges, in the same cells.
#[test]
fn console_font_at_drawing_scale() {
    let Some(fonts) = fonts() else { return };
    let r = Rect::new(0, 0, 200, 40);
    let text = "ABC gjq 019";
    let line = |b: &mut Bitmap, face: &Face| {
        face.draw(b, 0, face.leading().0, text, Rgb::hex(0));
    };
    for (name, height) in [("Paxon", -12), ("Paxon", -18), ("Paxon Small", -9)] {
        let twice = fonts.face(name, height * 2, false);
        let expected = render(Rect::new(0, 0, 400, 80), 1, |b| line(b, &twice));
        let face = fonts.at(2).face(name, height, false);
        let got = render(r, 2, |b| line(b, &face));
        assert!(got.pixels() == expected.pixels(), "{name} {height}");
    }
    let face = fonts.at(2).face("Paxon", -15, false);
    let got = render(r, 2, |b| line(b, &face));
    // text and background mixed at the edges
    let grey = |p: &u32| !matches!(p & 0xFF_FFFF, 0 | 0x12_3456);
    assert!(got.pixels().iter().any(grey));
    assert_eq!(face.text_width(text), fonts.face("Paxon", -15, false).text_width(text));
}

/// The painting before scrollback and selection existed (commit b2f9ef9), for comparison.
fn old_paint(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face, bg: Rgb) {
    const THUMB: Rgb = Rgb::hex(0x858585);
    const THUMB_END: Rgb = Rgb::hex(0x929292);
    let (above, below) = face.leading();
    let (cw, ch) = (face.text_width("M").max(1), face.height().max(1) + above + below);
    let client_rows = (r.h / ch).max(1) as usize;
    let scrolls = buf.rows > client_rows;
    let text_w = if scrolls { r.w - SCROLLBAR } else { r.w };
    let origin = buf.rows.saturating_sub(client_rows);
    let gutter = weighted(color::BTN_HIGHLIGHT, 0.8, color::BTN_FACE);
    let gutter_line = weighted(color::BTN_SHADOW, 0.6, color::BTN_FACE);
    bmp.with_clip(Rect::new(r.x, r.y, text_w, r.h), |b| {
        b.fill_rect(Rect::new(0, 0, text_w, r.h), bg);
        b.fill_rect(Rect::new(0, 0, GUTTER - 2, r.h), gutter);
        b.vline(GUTTER - 2, 0, r.h, gutter_line);
        let visible = (r.h + ch - 1) / ch;
        for j in 0..visible {
            let Some(line) = buf.lines.get(origin + j as usize) else { break };
            let y = j * ch + above;
            for (k, &(c, colour)) in line.iter().enumerate() {
                let mut s = [0u8; 4];
                face.draw(
                    b,
                    GUTTER + k as i32 * cw,
                    y,
                    c.encode_utf8(&mut s),
                    PALETTE[colour as usize & 15],
                );
            }
        }
        let row = (buf.rows - 1 - origin) as i32;
        let cx = buf.cursor_x as i32;
        b.fill_rect(
            Rect::new(cx * cw + 1 + GUTTER, (row + 1) * ch - 4, cw - 1, 2),
            Rgb::hex(0x808080),
        );
    });
    if scrolls {
        let sb = Rect::new(r.x + text_w, r.y, SCROLLBAR, r.h);
        bmp.fill_rect(sb, color::BTN_FACE);
        let (range, page, pos) = (buf.rows, client_rows, origin);
        let arrow = 17;
        let track = (sb.h - 2 * arrow).max(0) as f32;
        let len = (track * page as f32 / range as f32).round() as i32;
        let top = sb.y + arrow + (track * pos as f32 / range as f32).round() as i32;
        if len < 2 {
            return;
        }
        for x in [sb.x + 5, sb.x + 6] {
            bmp.vline(x, top, top + len, THUMB);
            bmp.set(x, top, THUMB_END);
            bmp.set(x, top + len - 1, THUMB_END);
        }
    }
}

fn sample(rows: usize) -> Buffer {
    let mut buf = Buffer::new(80, rows);
    for i in 0..rows + 7 {
        buf.text_color = (i % 16) as u8;
        buf.write(&format!("Line {i}: Paxon 3.7 - Packet-Radio-Terminal äöü\r\n"));
    }
    buf.write("DB0XYZ> ");
    buf
}

fn render(r: Rect, scale: impl Into<Scale>, f: impl Fn(&mut Bitmap)) -> Bitmap {
    let mut b =
        Bitmap::with_scale((r.x + r.w) as u32, (r.y + r.h) as u32, Rgb::hex(0x123456), scale);
    f(&mut b);
    b
}

#[test]
fn painting_at_the_bottom_is_unchanged() {
    let Some(fonts) = fonts() else { return };
    for scale in [1, 2] {
        let face = fonts.at(scale).face("Paxon", -12, false);
        // sizes like the consoles of the main window, and odd ones (thumbs above the minimum
        // length, which the old painting did not have)
        for (rows, r) in [
            (100, Rect::new(0, 0, 565, 135)),
            (100, Rect::new(3, 2, 300, 161)),
            (5, Rect::new(0, 0, 200, 100)),
            (200, Rect::new(0, 0, 400, 250)),
        ] {
            let buf = sample(rows);
            let bg = Rgb::hex(0xFFFFFF);
            let new = render(r, scale, |b| paint(b, r, &buf, &face, bg));
            let old = render(r, scale, |b| old_paint(b, r, &buf, &face, bg));
            if scale == 1 {
                assert!(new.pixels() == old.pixels(), "{rows} lines in {r:?}");
            } else {
                // at 200 % only the thumb differs (5 px with round ends, measured)
                let text_w = (r.w - SCROLLBAR) as u32 * 2;
                let w = new.width();
                let diff = new
                    .pixels()
                    .iter()
                    .zip(old.pixels())
                    .enumerate()
                    .filter(|(i, (a, b))| a != b && (*i as u32 % w) < (r.x as u32 * 2 + text_w))
                    .count();
                assert_eq!(diff, 0, "{rows} lines in {r:?}");
            }
        }
    }
}

fn view() -> View {
    // Paxon 08x12 with 2 px leading: 8 × 14 cells, 9 lines in 130 px
    View { r: Rect::new(0, 0, 400, 130), cw: 8, ch: 14 }
}

#[test]
fn scrolling_back_and_following() {
    let v = view();
    let mut buf = sample(100);
    assert_eq!(v.client_rows(), 9);
    assert_eq!(buf.origin(&v), 91);
    assert!(buf.at_bottom());
    assert!(buf.wheel(&v, 3));
    assert_eq!(buf.origin(&v), 88);
    assert!(!buf.at_bottom());
    // new text keeps the view on its lines
    let first = buf.line(88);
    buf.write("one\r\ntwo\r\n");
    assert_eq!(buf.origin(&v), 86);
    assert_eq!(buf.line(86), first);
    assert!(buf.scroll_page(&v, false));
    assert_eq!(buf.origin(&v), 78);
    assert!(buf.scroll_top(&v));
    assert_eq!(buf.origin(&v), 0);
    assert!(!buf.scroll_by(&v, -1));
    // at the top, more text cannot move the view further
    buf.write("three\r\n");
    assert_eq!(buf.origin(&v), 0);
    assert!(buf.scroll_bottom(&v));
    assert!(buf.at_bottom());
    buf.write("four\r\n");
    assert_eq!(buf.origin(&v), 91);
    assert!(!buf.wheel(&v, -3));
}

#[test]
fn wheel_in_windows_units() {
    let v = view();
    let mut buf = sample(100);
    // a notch (120) is 8 lines of 14 px, the rest is kept
    assert!(buf.wheel_delta(&v, 120));
    assert_eq!(buf.origin(&v), 83);
    assert!(buf.wheel_delta(&v, 120));
    assert_eq!(buf.origin(&v), 74);
    // small steps add up; a change of direction drops the rest
    assert!(!buf.wheel_delta(&v, -10));
    assert!(buf.wheel_delta(&v, -10));
    assert_eq!(buf.origin(&v), 75);
}

#[test]
fn scroll_bar_drag_and_arrows() {
    let v = view();
    let mut buf = sample(100);
    let bar = v.bar_rect();
    // the up arrow
    assert!(buf.mouse_down(&v, bar.x + 8, 5, MouseButton::Left, 1));
    assert_eq!(buf.origin(&v), 90);
    assert!(!buf.repeat(Instant::now(), &v, bar.x + 8, 5));
    let later = Instant::now() + crate::scrollbar::REPEAT_DELAY;
    assert!(buf.repeat(later, &v, bar.x + 8, 5));
    assert_eq!(buf.origin(&v), 89);
    buf.mouse_up(&v, bar.x + 8, 5, MouseButton::Left);
    // drag the thumb to the top
    let thumb = scrollbar::layout(bar, true, &buf.range(&v)).thumb.unwrap();
    buf.mouse_down(&v, bar.x + 8, thumb.y + 2, MouseButton::Left, 1);
    assert!(buf.mouse_move(&v, bar.x + 8, -50).repaint);
    assert_eq!(buf.origin(&v), 0);
    buf.mouse_up(&v, bar.x + 8, -50, MouseButton::Left);
    assert!(!buf.sight.bar.captured());
    // hot: the mouse over the bar shows the arrows
    assert!(buf.mouse_move(&v, bar.x + 8, 60).repaint);
    assert!(buf.sight.bar.hot);
    assert!(buf.mouse_leave());
}

#[test]
fn selecting_with_the_mouse() {
    let v = view();
    let mut buf = sample(100);
    let origin = buf.origin(&v) as i32;
    // from line 1 of the window, column 2, to line 3, column 5 (cells: x = 14 + col * 8)
    assert!(buf.mouse_down(&v, 14 + 2 * 8, 14 + 3, MouseButton::Left, 1));
    assert_eq!(buf.caret(&v), (2, origin + 1));
    assert!(buf.mouse_move(&v, 14 + 5 * 8, 3 * 14 + 3).repaint);
    assert_eq!(buf.caret(&v), (5, origin + 3));
    let s = buf.selection().unwrap();
    assert_eq!(s, Selection { left: 2, top: origin + 1, right: 4, bottom: origin + 3 });
    buf.mouse_up(&v, 14 + 5 * 8, 3 * 14 + 3, MouseButton::Left);
    let l1 = buf.line(origin as usize + 1);
    let l2 = buf.line(origin as usize + 2);
    let l3 = buf.line(origin as usize + 3);
    let want = format!(
        "{}\r\n{}\r\n{}",
        l1.chars().skip(2).collect::<String>().trim_end(),
        l2.trim_end(),
        l3.chars().take(5).collect::<String>().trim_end()
    );
    assert_eq!(buf.selected_text(), want);
    // backwards over the line start
    assert!(buf.unselect());
    buf.mouse_down(&v, 14 + 3 * 8, 2 * 14 + 1, MouseButton::Left, 1);
    buf.mouse_move(&v, 0, 14 + 1);
    assert_eq!(
        buf.selection(),
        Some(Selection { left: 0, top: origin + 1, right: 2, bottom: origin + 2 })
    );
    buf.mouse_up(&v, 0, 14 + 1, MouseButton::Left);
    // a click on the selection unselects on release
    buf.mouse_down(&v, 14 + 8, 14 + 1, MouseButton::Left, 1);
    assert!(buf.selection().is_some());
    assert!(buf.mouse_up(&v, 14 + 8, 14 + 1, MouseButton::Left).repaint);
    assert_eq!(buf.selection(), None);
    assert_eq!(buf.selected_text(), "");
}

#[test]
fn pressing_on_the_selection_and_moving_drags_it_out() {
    let v = view();
    let mut buf = sample(100);
    buf.mouse_down(&v, 14 + 2 * 8, 14 + 3, MouseButton::Left, 1);
    buf.mouse_move(&v, 14 + 5 * 8, 14 + 3);
    buf.mouse_up(&v, 14 + 5 * 8, 14 + 3, MouseButton::Left);
    let text = buf.selected_text();
    assert!(!text.is_empty());
    // pressed on the selection: 7 pixels are no drag yet, 8 are (on Windows)
    buf.mouse_down(&v, 14 + 3 * 8, 14 + 3, MouseButton::Left, 1);
    assert_eq!(buf.mouse_move(&v, 14 + 3 * 8 + 7, 14 + 3).action, None);
    let dragged = buf.mouse_move(&v, 14 + 3 * 8, 14 + 3 + 8).action;
    assert_eq!(buf.mouse_move(&v, 14 + 3 * 8, 14 + 3 + 9).action, None);
    // the release after the drag keeps the selection
    buf.mouse_up(&v, 14 + 3 * 8, 14 + 3 + 8, MouseButton::Left);
    if cfg!(windows) {
        assert_eq!(dragged, Some(Action::DragText(text.clone())));
        assert_eq!(buf.selected_text(), text);
    } else {
        assert_eq!(dragged, None);
        assert_eq!(buf.selected_text(), "");
    }
}

#[test]
fn selecting_above_the_window_scrolls() {
    let v = view();
    let mut buf = sample(100);
    buf.mouse_down(&v, 14 + 8, 3 * 14, MouseButton::Left, 1);
    assert!(buf.mouse_move(&v, 14 + 8, -5).repaint);
    assert_eq!(buf.origin(&v), 88);
    assert!(buf.repeat(Instant::now(), &v, 14 + 8, -5));
    assert_eq!(buf.origin(&v), 85);
    let s = buf.selection().unwrap();
    assert_eq!(s.bottom, 91 + 3);
    // selecting below the last line selects to the end
    buf.scroll_bottom(&v);
    buf.mouse_move(&v, 14 + 8, 500);
    assert_eq!(buf.selection().unwrap().bottom, 100);
    assert!(buf.selected_text().ends_with("DB0XYZ>"));
}

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };

#[test]
fn keyboard_moves_the_caret_and_selects() {
    let v = view();
    let mut buf = sample(100);
    let key = |buf: &mut Buffer, k: Key, m: Mods| {
        buf.key(&v, k, m, &mut crate::edit::MemoryClipboard::default())
    };
    // the caret starts at the last visible line
    assert_eq!(buf.caret(&v), (0, 99));
    assert_eq!(key(&mut buf, Key::End, NONE), Some(true));
    assert_eq!(buf.caret(&v), (8, 99));
    // Up keeps the column within the line, Shift selects from the anchor
    key(&mut buf, Key::Up, SHIFT);
    assert_eq!(buf.caret(&v), (8, 98));
    assert_eq!(buf.selection(), Some(Selection { left: 8, top: 98, right: 7, bottom: 99 }));
    key(&mut buf, Key::Home, SHIFT);
    assert_eq!(buf.selected_text(), format!("{}\r\nDB0XYZ>", buf.line(98).trim_end()));
    // Ctrl+C copies (with plain line breaks)
    let mut clip = crate::edit::MemoryClipboard::default();
    assert_eq!(buf.key(&v, Key::Char('c'), CTRL, &mut clip), Some(false));
    assert_eq!(clip.0.as_deref(), Some(format!("{}\nDB0XYZ>", buf.line(98).trim_end()).as_str()));
    // a key without Shift drops the selection
    key(&mut buf, Key::Right, NONE);
    assert_eq!((buf.selection(), buf.caret(&v)), (None, (1, 98)));
    // Page Up moves the caret a page and scrolls a page
    key(&mut buf, Key::PageUp, NONE);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((1, 89), 82));
    key(&mut buf, Key::PageUp, NONE);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((1, 80), 73));
    // Ctrl+Page Down scrolls a line, the caret stays in the window
    key(&mut buf, Key::PageDown, CTRL);
    key(&mut buf, Key::PageDown, CTRL);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((1, 80), 75));
    key(&mut buf, Key::PageUp, CTRL);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((1, 80), 74));
    // Up above the window scrolls
    for _ in 0..7 {
        key(&mut buf, Key::Up, NONE);
    }
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((1, 73), 73));
    // Ctrl+Home, Ctrl+End
    key(&mut buf, Key::Home, CTRL);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((0, 0), 0));
    key(&mut buf, Key::End, CTRL);
    assert_eq!((buf.caret(&v), buf.origin(&v)), ((8, 99), 91));
    // Tab and letters are not the console's
    assert_eq!(key(&mut buf, Key::Tab, NONE), None);
    // new lines move the caret with the text
    buf.write("\r\n");
    assert_eq!(buf.caret(&v), (8, 98));
}

#[test]
fn caret_is_painted_inverted() {
    let Some(fonts) = fonts() else { return };
    let face = fonts.face("Paxon", -12, false);
    let r = Rect::new(0, 0, 400, 130);
    let mut buf = sample(100);
    let v = View::new(r, &face);
    let origin = buf.origin(&v) as i32;
    // after the prompt "DB0XYZ> " in the last line
    buf.key(&v, Key::End, NONE, &mut crate::edit::MemoryClipboard::default());
    let white = Rgb::hex(0xFFFFFF);
    let mut b = render(r, 1, |b| paint(b, r, &buf, &face, white));
    paint_caret(&mut b, r, &buf, &face);
    let (row, x) = (99 - origin, GUTTER + 8 * v.cw);
    assert_eq!(b.get(x, row * v.ch + 1), Some(Rgb::hex(0x000000)));
    assert_eq!(b.get(x + 1, row * v.ch + 1), Some(white));
    assert_eq!(b.get(x, (row + 1) * v.ch + 1), Some(white));
}

#[test]
fn caret_inverts_every_pixel_at_scale_2() {
    let Some(fonts) = fonts() else { return };
    let face = fonts.at(2).face("Paxon", -12, false);
    let r = Rect::new(0, 0, 400, 130);
    let buf = sample(100);
    let v = View::new(r, &face);
    // a background of two colours within each logical pixel
    let mut b = Bitmap::with_scale(400, 130, Rgb::hex(0xFFFFFF), 2);
    for py in (1..260).step_by(2) {
        b.fill_rect_px(Rect::new(0, py, 800, 1), Rgb::hex(0x204060));
    }
    let before = b.clone();
    paint_caret(&mut b, r, &buf, &face);
    let (cx, cy) = buf.caret(&v);
    let (row, x) = (cy - buf.origin(&v) as i32, GUTTER + cx * v.cw);
    for py in row * v.ch * 2..(row + 1) * v.ch * 2 {
        for px in [2 * x, 2 * x + 1] {
            let was = before.get_px(px, py).unwrap();
            assert_eq!(b.get_px(px, py), Some(Rgb(was.0 ^ 0xFF_FFFF)), "{px},{py}");
        }
        assert_eq!(b.get_px(2 * x + 2, py), before.get_px(2 * x + 2, py));
    }
}

#[test]
fn selection_moves_with_new_lines() {
    let mut buf = sample(10);
    buf.select(0, 5, 3, 6);
    assert_eq!(buf.selection(), Some(Selection { left: 0, top: 5, right: 2, bottom: 6 }));
    let text = buf.selected_text();
    buf.write("x\r\n");
    assert_eq!(buf.selection(), Some(Selection { left: 0, top: 4, right: 2, bottom: 5 }));
    assert_eq!(buf.selected_text(), text);
    for _ in 0..6 {
        buf.write("\r\n");
    }
    assert_eq!(buf.selection(), None);
}

#[test]
fn selection_is_painted_highlighted() {
    let Some(fonts) = fonts() else { return };
    let face = fonts.face("Paxon", -12, false);
    let r = Rect::new(0, 0, 400, 130);
    let mut buf = sample(100);
    let v = View::new(r, &face);
    let origin = buf.origin(&v) as i32;
    buf.select(1, origin + 2, 4, origin + 2);
    let b = render(r, 1, |b| paint(b, r, &buf, &face, Rgb::hex(0xFFFFFF)));
    // the cells 1–3 of window line 2 over the full line height, not cell 4
    assert_eq!(b.get(GUTTER + 8, 2 * 14), Some(color::HIGHLIGHT));
    assert_eq!(b.get(GUTTER + 4 * 8 - 1, 3 * 14 - 1), Some(color::HIGHLIGHT));
    assert_eq!(b.get(GUTTER + 4 * 8, 2 * 14), Some(Rgb::hex(0xFFFFFF)));
    assert_eq!(b.get(GUTTER + 7, 2 * 14), Some(Rgb::hex(0xFFFFFF)));
    let white = (GUTTER + 8..GUTTER + 32)
        .flat_map(|x| (28..42).map(move |y| (x, y)))
        .filter(|&(x, y)| b.get(x, y) == Some(color::HIGHLIGHT_TEXT))
        .count();
    assert!(white > 10, "{white}");
}

#[test]
fn line_headers_move_with_the_text() {
    let mut buf = Buffer::new(80, 5);
    assert_eq!(buf.header(4), Some(LineHeader::default()));
    buf.write_at("a\r\nb\r\n", 0);
    assert_eq!(buf.last_abs_no(), 2);
    assert_eq!(buf.header(4).unwrap().abs_no, 2);
    buf.set_line_type(3, 1);
    buf.set_gutter_image(3, 4);
    buf.write_at("c\r\n", 0);
    assert_eq!(
        buf.header(2),
        Some(LineHeader { abs_no: 1, line_type: 1, image: 4, wrapped: false, time: 0 })
    );
    assert_eq!(buf.line(2), "b");
    assert_eq!(buf.header(4), Some(LineHeader { abs_no: 3, ..LineHeader::default() }));
    assert_eq!(buf.header(5), None);
    assert_eq!(buf.header(-1), None);
}

#[test]
fn lines_written_to_carry_the_time() {
    let mut buf = Buffer::new(10, 6);
    buf.write_at("a\r\nb", 100);
    buf.write_at("c", 200);
    buf.write_at("\r\nd\r\n", 300);
    let times: Vec<i64> = (0..6).map(|y| buf.header(y).unwrap().time).collect();
    // the line continued gets the newer time, the line begun by the last LF as well
    assert_eq!(times, [0, 0, 100, 300, 300, 300]);
    buf.write_at("", 400);
    assert_eq!(buf.header(5).unwrap().time, 300);
}

/// Hints for the tests: the time over the gutter, the word in brackets over the text (none
/// for "hi").
struct TestHints;

impl Hints for TestHints {
    fn gutter(&self, time: i64) -> String {
        format!("t={time}")
    }

    fn word(&self, word: &str) -> Option<String> {
        (word != "hi").then(|| format!("<{word}>"))
    }
}

#[test]
fn the_text_hint_names_the_word_under_the_mouse() {
    let v = view();
    let mut buf = Buffer::new(20, 3);
    buf.write("a\r\nb\r\nDB0XYZ-1> hi");
    let at = |col: i32| (GUTTER + col * 8 + 2, 2 * 14 + 3);
    let (x, y) = at(3);
    assert_eq!(buf.text_hint_at(&TestHints, &v, x, y), Some((2, 0, 8, "<DB0XYZ-1>".into())));
    // on the '>' and the space: no word; "hi" has no hint
    let (x, y) = at(9);
    assert_eq!(buf.text_hint_at(&TestHints, &v, x, y), None);
    let (x, y) = at(11);
    assert_eq!(buf.text_hint_at(&TestHints, &v, x, y), None);
    // the gutter is not text
    assert_eq!(buf.text_hint_at(&TestHints, &v, 3, y), None);
}

#[test]
fn a_double_click_selects_the_word() {
    let v = view();
    let mut buf = Buffer::new(20, 3);
    buf.write("a\r\nb\r\nDB0XYZ-1> hi_2");
    // the character under the mouse counts, its right half included
    let at = |col: i32| (GUTTER + col * 8 + 7, 2 * 14 + 3);
    let (x, y) = at(4);
    buf.mouse_down(&v, x, y, MouseButton::Left, 1);
    buf.mouse_up(&v, x, y, MouseButton::Left);
    assert!(buf.mouse_down(&v, x, y, MouseButton::Left, 2));
    assert_eq!(buf.selection(), Some(Selection { left: 0, top: 2, right: 7, bottom: 2 }));
    assert_eq!(buf.caret(&v), (8, 2));
    // moving with the button still down keeps the word
    assert!(!buf.mouse_move(&v, x + 40, y).repaint);
    buf.mouse_up(&v, x + 40, y, MouseButton::Left);
    assert_eq!(buf.selected_text(), "DB0XYZ-1");
    let (x, y) = at(11);
    buf.mouse_down(&v, x, y, MouseButton::Left, 2);
    assert_eq!(buf.selected_text(), "hi_2");
    // on the '>' a double click is a click
    let (x, y) = at(8);
    buf.mouse_down(&v, x, y, MouseButton::Left, 2);
    assert_eq!(buf.selection(), None);
}

#[test]
fn the_gutter_hint_names_the_line_under_the_mouse() {
    let v = view();
    let buf = sample(100);
    let origin = buf.origin(&v) as i32;
    let (yt, text) = buf.gutter_hint_at(&TestHints, &v, 3, 2 * 14 + 3).unwrap();
    assert_eq!(yt, origin + 2);
    assert!(text.starts_with("t="), "{text}");
    // in the text: none
    assert_eq!(buf.gutter_hint_at(&TestHints, &v, GUTTER + 4, 2 * 14 + 3), None);
    // a line never written to: none
    let empty = Buffer::new(80, 100);
    assert_eq!(empty.gutter_hint_at(&TestHints, &v, 3, 3), None);
}

/// The web addresses `links` finds in `text`, as (text of the columns, address).
fn found_links(text: &str) -> Vec<(String, String)> {
    let line: Vec<(char, u8)> = text.chars().map(|c| (c, 15)).collect();
    links(&line)
        .into_iter()
        .map(|l| (text.chars().skip(l.start).take(l.end - l.start).collect(), l.url))
        .collect()
}

#[test]
fn web_addresses_are_found_in_a_line() {
    let one = |s: &str, url: &str| vec![(s.to_string(), url.to_string())];
    assert_eq!(
        found_links("see https://paxon.app/help.html"),
        one("https://paxon.app/help.html", "https://paxon.app/help.html")
    );
    // punctuation ending a sentence and brackets around it are not part of it
    assert_eq!(
        found_links("(http://db0xyz.de/a.html)."),
        one("http://db0xyz.de/a.html", "http://db0xyz.de/a.html")
    );
    assert_eq!(
        found_links("https://de.wikipedia.org/wiki/AX.25_(Protokoll), ok"),
        one(
            "https://de.wikipedia.org/wiki/AX.25_(Protokoll)",
            "https://de.wikipedia.org/wiki/AX.25_(Protokoll)"
        )
    );
    assert_eq!(
        found_links("<https://a.de/?q=1&x=2>"),
        one("https://a.de/?q=1&x=2", "https://a.de/?q=1&x=2")
    );
    // www. opens with http://, the scheme in any case
    assert_eq!(found_links("www.darc.de!"), one("www.darc.de", "http://www.darc.de"));
    assert_eq!(found_links("HTTPS://Paxon.app"), one("HTTPS://Paxon.app", "https://Paxon.app"));
    // two in a line
    assert_eq!(found_links("www.a.de www.b.de").len(), 2);
    // within a word, or a scheme without an address: none
    assert!(found_links("xwww.a.de nohttp://a.de").is_empty());
    assert!(found_links("http:// www. https://.").is_empty());
    assert!(found_links("ftp://a.de mailto:a@b.de").is_empty());
}

/// Copied text goes on where the text was wrapped at the line end, without a line break.
#[test]
fn copied_text_goes_on_over_wrapped_lines() {
    let mut buf = Buffer::new(10, 10);
    buf.write("abcdefghi jklm\r\nxy  \r\n");
    assert_eq!(
        (buf.line(6), buf.line(7), buf.line(8)),
        ("abcdefghi ".into(), "jklm".into(), "xy  ".into())
    );
    // the blank at the wrap is text, a line break written stays one
    buf.select(0, 6, 4, 8);
    assert_eq!(buf.selected_text(), "abcdefghi jklm\r\nxy");
    // from the middle of the wrapped line
    buf.select(5, 6, 2, 7);
    assert_eq!(buf.selected_text(), "fghi jk");
}

/// A web address wrapped at the line end is one address in both lines; a line break written
/// joins nothing.
#[test]
fn a_web_address_goes_on_in_a_wrapped_line() {
    let mut buf = Buffer::new(20, 10);
    buf.write("Info: https://paxon.app/help/a.html, ok\r\nhttps://a.de\r\n/b");
    let rows = |buf: &Buffer| {
        (5..10)
            .map(|y| {
                let line = buf.line(y);
                (
                    line.clone(),
                    buf.links_in_line(y)
                        .iter()
                        .map(|l| (l.start, l.end, l.url.clone()))
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    let url = "https://paxon.app/help/a.html".to_string();
    assert_eq!(
        rows(&buf),
        [
            (String::new(), vec![]),
            ("Info: https://paxon.".to_string(), vec![(6, 20, url.clone())]),
            ("app/help/a.html, ok".to_string(), vec![(0, 15, url)]),
            ("https://a.de".to_string(), vec![(0, 12, "https://a.de".to_string())]),
            ("/b".to_string(), vec![]),
        ]
    );
    assert!(buf.header(7).unwrap().wrapped);
    assert!(!buf.header(8).unwrap().wrapped && !buf.header(9).unwrap().wrapped);

    // a click on its second line opens the whole address
    let v = View { r: Rect::new(0, 0, 400, 14 * 10), cw: 8, ch: 14 };
    let origin = buf.origin(&v) as i32;
    let y = (7 - origin) * 14 + 5;
    let x = GUTTER + 3 * 8 + 3;
    assert_eq!(buf.link_at(&v, x, y).as_deref(), Some("https://paxon.app/help/a.html"));
    buf.mouse_down(&v, x, y, MouseButton::Left, 1);
    let url = "https://paxon.app/help/a.html".to_string();
    assert_eq!(buf.mouse_up(&v, x, y, MouseButton::Left).action, Some(Action::OpenLink(url)));
}

#[test]
fn a_click_on_a_web_address_opens_it() {
    let v = view();
    let mut buf = Buffer::new(80, 100);
    buf.write("Info: https://paxon.app/help.html.\r\n");
    let origin = buf.origin(&v) as i32;
    let row = 99 - 1 - origin;
    let (y, at) = (row * 14 + 5, |col: i32| GUTTER + col * 8 + 3);
    assert_eq!(buf.link_at(&v, at(6), y).as_deref(), Some("https://paxon.app/help.html"));
    assert_eq!(buf.link_at(&v, at(32), y).as_deref(), Some("https://paxon.app/help.html"));
    // the full stop after it, the text before it and the gutter: none
    assert_eq!(buf.link_at(&v, at(33), y), None);
    assert_eq!(buf.link_at(&v, at(5), y), None);
    assert_eq!(buf.link_at(&v, 3, y), None);

    buf.mouse_down(&v, at(10), y, MouseButton::Left, 1);
    let url = "https://paxon.app/help.html".to_string();
    assert_eq!(buf.mouse_up(&v, at(10), y, MouseButton::Left).action, Some(Action::OpenLink(url)));
    // dragged over it: selected, not opened
    buf.mouse_down(&v, at(10), y, MouseButton::Left, 1);
    buf.mouse_move(&v, at(20), y);
    assert_eq!(buf.mouse_up(&v, at(20), y, MouseButton::Left).action, None);
    assert_eq!(buf.selected_text(), "s://paxon.");
    // pressed on it, released off it: not opened
    buf.mouse_down(&v, at(10), y, MouseButton::Left, 1);
    assert_eq!(buf.mouse_up(&v, at(10), y + 14, MouseButton::Left).action, None);
    // a double click selects the word, the right button only moves the caret
    buf.mouse_down(&v, at(10), y, MouseButton::Left, 1);
    buf.mouse_up(&v, at(10), y, MouseButton::Left);
    buf.mouse_down(&v, at(10), y, MouseButton::Left, 2);
    assert_eq!(buf.mouse_up(&v, at(10), y, MouseButton::Left).action, None);
    buf.mouse_down(&v, at(10), y, MouseButton::Right, 1);
    assert_eq!(buf.mouse_up(&v, at(10), y, MouseButton::Right).action, None);
}

#[test]
fn a_click_in_the_gutter_reports_its_line() {
    let v = view();
    let mut buf = sample(100);
    let origin = buf.origin(&v) as i32;
    buf.mouse_down(&v, 5, 2 * 14 + 3, MouseButton::Left, 1);
    assert_eq!(buf.caret(&v), (0, origin + 2));
    let up = buf.mouse_up(&v, 5, 2 * 14 + 3, MouseButton::Left);
    assert_eq!(up.action, Some(Action::GutterClick(origin + 2)));
    // in the text: none
    buf.mouse_down(&v, 50, 3, MouseButton::Left, 1);
    assert_eq!(buf.mouse_up(&v, 50, 3, MouseButton::Left).action, None);
}

#[test]
fn the_right_button_keeps_the_selection_wherever_it_is_pressed() {
    let v = view();
    let mut buf = sample(100);
    buf.mouse_down(&v, 50, 3, MouseButton::Left, 1);
    buf.mouse_move(&v, 100, 3);
    buf.mouse_up(&v, 100, 3, MouseButton::Left);
    let (selection, caret) = (buf.selection(), buf.caret(&v));
    assert!(selection.is_some());
    // beside the selected text, on another line, in the gutter: all kept, the caret too
    for (x, y) in [(200, 3), (50, 4 * 14 + 3), (5, 3), (5, 6 * 14 + 3)] {
        assert!(!buf.mouse_down(&v, x, y, MouseButton::Right, 1), "at {x}, {y}");
        buf.mouse_up(&v, x, y, MouseButton::Right);
        assert_eq!((buf.selection(), buf.caret(&v)), (selection, caret), "at {x}, {y}");
    }
    // the left button still unselects; without a selection the right one moves the caret
    buf.mouse_down(&v, 50, 4 * 14 + 3, MouseButton::Left, 1);
    buf.mouse_up(&v, 50, 4 * 14 + 3, MouseButton::Left);
    assert_eq!(buf.selection(), None);
    let origin = buf.origin(&v) as i32;
    buf.mouse_down(&v, 50, 2 * 14 + 3, MouseButton::Right, 1);
    assert_eq!(buf.caret(&v).1, origin + 2);
}

#[test]
fn gutter_images_and_list_lines_are_painted() {
    let Some(fonts) = fonts() else { return };
    let face = fonts.face("Paxon", -12, false);
    let r = Rect::new(0, 0, 400, 130);
    let mut buf = sample(100);
    let v = View::new(r, &face);
    let origin = buf.origin(&v) as i32;
    for y in [origin + 1, origin + 2] {
        buf.set_line_type(y, 1);
    }
    buf.set_gutter_image(origin + 1, 4);
    buf.set_gutter_image(origin + 2, 1);
    buf.move_caret(&v, 0, origin + 1);
    let white = Rgb::hex(0xFFFFFF);
    let list_bg = weighted(color::BTN_HIGHLIGHT, 0.4, color::BTN_FACE);
    let unfocused = render(r, 1, |b| paint(b, r, &buf, &face, white));
    let focused = render(r, 1, |b| paint_focused(b, r, &buf, &face, white, true));
    // the dot (image 4, 8 × 9 at x 2, centred in the 14 px line) and the cross (image 1)
    let gutter = weighted(color::BTN_HIGHLIGHT, 0.8, color::BTN_FACE);
    assert_eq!(unfocused.get(2, 14 + 2 + 3), Some(gutter), "transparent beside the dot");
    assert_ne!(unfocused.get(2 + 1, 14 + 2 + 3), Some(gutter), "the dot's ring");
    assert_ne!(unfocused.get(2, 2 * 14 + 2 + 2), Some(gutter), "the cross");
    assert_eq!(unfocused.get(2, 0), Some(gutter), "no image");
    // the caret's list line is grey only while the console has the focus
    let far = r.w - SCROLLBAR - 2;
    assert_eq!(unfocused.get(far, 14 + 5), Some(white));
    assert_eq!(focused.get(far, 14 + 5), Some(list_bg));
    assert_eq!(focused.get(far, 2 * 14 + 5), Some(white), "a list line away from the caret");
}

#[test]
fn changes_line_by_line() {
    let mut b = Buffer::new(10, 4);
    assert!(b.take_changes().all, "a new buffer");
    assert_eq!(b.take_changes(), Changes::default());
    b.write_at("ab", 1);
    assert_eq!(b.take_changes(), Changes { all: false, lines: vec![3] });
    b.write_at("c\r\nd", 2);
    assert_eq!(b.scrolled(), 1);
    assert_eq!(b.take_changes(), Changes { all: false, lines: vec![2, 3] });
    assert_eq!(b.cells(2).iter().map(|c| c.0).collect::<String>(), "abc");
    b.set_gutter_image(1, 3);
    b.write_at("\n", 3);
    // line 1 has moved up to 0 since
    assert_eq!(b.take_changes(), Changes { all: false, lines: vec![0, 2, 3] });
    b.write_at("\n\n\n\n", 4);
    assert!(b.take_changes().all, "more lines than the buffer has");
    let data = b.save();
    assert!(b.load(&data));
    assert!(b.take_changes().all, "loaded");
    assert_eq!(b.scrolled(), 0);
}

#[test]
fn saved_and_loaded() {
    let mut b = Buffer::new(10, 4);
    b.text_color = 3;
    b.write_at("eins\r\nzwei ÄÖ\r\ndrei", 1000);
    b.set_gutter_image(2, 5);
    b.set_line_type(1, 1);
    let s = b.stamp();
    let data = b.save();
    assert_eq!(b.stamp(), s, "saving changes nothing");

    let mut c = Buffer::new(10, 4);
    assert!(c.load(&data));
    assert_ne!(c.stamp(), s);
    assert_eq!((0..4).map(|y| c.line(y)).collect::<Vec<_>>(), ["", "eins", "zwei ÄÖ", "drei"]);
    assert_eq!(c.header(2), b.header(2));
    assert_eq!(c.header(2).unwrap().image, 5);
    assert_eq!(c.header(1).unwrap().line_type, 1);
    assert_eq!(c.header(3).unwrap().time, 1000);
    assert_eq!(c.last_abs_no(), b.last_abs_no());
    // a line the text was wrapped into stays one
    let mut w = Buffer::new(4, 3);
    w.write("abcdef");
    let mut v = Buffer::new(4, 3);
    assert!(v.load(&w.save()));
    assert!(v.header(2).unwrap().wrapped && !v.header(1).unwrap().wrapped);
    assert_eq!(v.header(2).unwrap().line_type, 0);
    // the text goes on where it ended
    c.write_at("!", 1001);
    assert_eq!(c.line(3), "drei!");
    assert_eq!(c.lines[3][4].1, 3);

    // fewer rows and columns: the last lines, cut
    let mut d = Buffer::new(3, 2);
    assert!(d.load(&data));
    assert_eq!((0..2).map(|y| d.line(y)).collect::<Vec<_>>(), ["zwe", "dre"]);
    // anything else is refused
    assert!(!d.load(b"PXCB1\x01"));
    assert!(!d.load(b"other"));
    assert_eq!(d.line(1), "dre");
}

/// A small xorshift generator: the same numbers on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Whatever follows the magic, `load` does not panic; when it refuses, the buffer is as it
/// was, and when it takes the data, the text keeps to the buffer's size and colours.
#[test]
fn loading_damaged_data_never_panics_and_a_refusal_changes_nothing() {
    let mut src = Buffer::new(12, 5);
    src.text_color = 9;
    src.write_at("eins\r\nzwei ÄÖ €\r\ndrei 😀 vier fünf sechs\r\n", 77);
    src.set_gutter_image(3, 2);
    let good = src.save();
    let mut rng = Rng(0x5EED_CAFE_F00D_1234);
    let mut loaded = 0;
    for round in 0..3000 {
        let data: Vec<u8> = match round % 3 {
            // random bytes after the magic
            0 => {
                let n = rng.below(160);
                SAVE_MAGIC.iter().copied().chain((0..n).map(|_| rng.next() as u8)).collect()
            }
            // a saved buffer with some bytes changed
            1 => {
                let mut d = good.clone();
                for _ in 0..1 + rng.below(4) {
                    let i = SAVE_MAGIC.len() + rng.below(d.len() - SAVE_MAGIC.len());
                    d[i] = rng.next() as u8;
                }
                d
            }
            // a saved buffer cut short, or with bytes after it
            _ => {
                let mut d = good.clone();
                if rng.below(2) == 0 {
                    d.truncate(SAVE_MAGIC.len() + rng.below(d.len() - SAVE_MAGIC.len()));
                } else {
                    d.extend((0..1 + rng.below(20)).map(|_| rng.next() as u8));
                }
                d
            }
        };
        let mut b = Buffer::new(10, 4);
        b.write_at("vorher\r\ntext", 5);
        b.select(1, 2, 3, 3);
        let v = view();
        b.move_caret(&v, 2, 3);
        let (before, stamp) = (format!("{b:?}"), b.stamp());
        if b.load(&data) {
            loaded += 1;
            assert_eq!((b.lines.len(), b.heads.len()), (4, 4), "round {round}");
            for y in 0..4 {
                assert!(b.cells(y).len() <= 10, "round {round}");
                assert!(b.cells(y).iter().all(|&(_, c)| c < 16), "round {round}");
            }
            assert!(b.cursor_x() <= 10 && b.text_color < 16, "round {round}");
            assert_eq!(b.selection(), None);
            // the text goes on
            b.write_at("x\r\ny", 6);
            assert_eq!(b.line(3), "y");
        } else {
            assert_eq!(format!("{b:?}"), before, "round {round}");
            assert_eq!(b.stamp(), stamp, "round {round}");
        }
    }
    // some of the changed and lengthened ones are still read
    assert!(loaded > 0);
}

/// A console without columns: every character written wraps onto a line of its own, a
/// loaded text is cut to nothing, and the mouse, the keys, a search and painting work.
#[test]
fn a_buffer_without_columns() {
    let mut b = Buffer::new(0, 3);
    assert_eq!((b.cols, b.rows), (0, 3));
    b.write_at("ab\r\nc", 1);
    assert_eq!((0..3).map(|y| b.line(y)).collect::<Vec<_>>(), ["b", "", "c"]);
    assert!(b.header(2).unwrap().wrapped && !b.header(1).unwrap().wrapped);
    assert_eq!(b.cursor_x(), 1);
    let v = View { r: Rect::new(0, 0, 100, 50), cw: 8, ch: 14 };
    b.mouse_down(&v, 20, 3, MouseButton::Left, 1);
    b.mouse_move(&v, 60, 40);
    b.mouse_up(&v, 60, 40, MouseButton::Left);
    b.mouse_down(&v, 20, 17, MouseButton::Left, 2);
    b.mouse_up(&v, 20, 17, MouseButton::Left);
    let _ = b.selected_text();
    let mut clip = crate::edit::MemoryClipboard::default();
    for key in [Key::Right, Key::End, Key::Left, Key::Up, Key::PageDown, Key::Home] {
        b.key(&v, key, Mods { shift: true, ..Mods::default() }, &mut clip);
    }
    b.key(&v, Key::End, Mods { ctrl: true, ..Mods::default() }, &mut clip);
    assert_eq!(b.caret(&v), (1, 2), "the output cursor");
    b.set_search(Some(Search { text: "c".into(), match_case: false }));
    assert_eq!(b.match_count(), 1);
    b.find_next(&v, true);
    let _ = b.links_in_line(2);
    // saved and loaded into a buffer of the same size: cut to the width
    let mut c = Buffer::new(0, 3);
    assert!(c.load(&b.save()));
    assert!((0..3).all(|y| c.line(y).is_empty()));
    assert_eq!(c.cursor_x(), 0);
    // and painted
    let Some(fonts) = fonts() else { return };
    let face = fonts.face("Paxon", -12, false);
    for buf in [&b, &c, &Buffer::new(0, 0)] {
        let mut bmp = Bitmap::new(100, 50, Rgb::hex(0));
        paint_focused(&mut bmp, v.r, buf, &face, Rgb::hex(0), true);
        paint_caret(&mut bmp, v.r, buf, &face);
    }
    assert_eq!(Buffer::new(0, 0).rows, 1);
}

/// The text of one line painted cell by cell, as `paint_line` did before it drew runs.
fn paint_line_by_cells(
    b: &mut Bitmap,
    view: &View,
    j: i32,
    buf: &Buffer,
    y_line: usize,
    face: &Face,
) {
    let (cw, ch) = (view.cw, view.ch);
    let y = j * ch + face.leading().0;
    for (k, &(c, colour)) in buf.lines[y_line].iter().enumerate() {
        let x = GUTTER + k as i32 * cw;
        let fg = if buf.sight.selection.is_some_and(|s| s.contains(k as i32, y_line as i32)) {
            b.fill_rect(Rect::new(x, j * ch, cw, ch), color::HIGHLIGHT);
            color::HIGHLIGHT_TEXT
        } else {
            buf.palette[colour as usize & 15]
        };
        face.draw(b, x, y, c.encode_utf8(&mut [0u8; 4]), fg);
    }
}

/// Lines in runs of one colour and the selection as one rectangle per line paint the same
/// pixels as cell by cell: for the console fonts at both drawing scales, an outline font of
/// fixed and one of varying width (cell by cell there), colours changing within lines,
/// selections of parts of a line and across lines, characters the font lacks.
#[test]
fn lines_in_runs_paint_as_cell_by_cell() {
    let Some(fonts) = fonts() else { return };
    let mut buf = Buffer::new(60, 12);
    let texts = [
        "Plain text in one colour",
        "DB0XYZ> ÄÖÜ äöü ß €‰ «»",
        "box ─│┌┐ wide 中文 emoji 😀 tab\tbell\u{7} nul\u{0} del\u{7f}",
        "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123",
        "    leading blanks and trailing ones    ",
    ];
    for (i, t) in texts.iter().cycle().take(14).enumerate() {
        // a colour change every few characters, some next to each other the same
        for (n, chunk) in t.chars().collect::<Vec<_>>().chunks(3 + i % 4).enumerate() {
            buf.text_color = ((i * 5 + n * (1 + i % 3)) % 16) as u8;
            buf.write(&chunk.iter().collect::<String>());
        }
        buf.write("\r\n");
    }
    buf.write("x");
    let selections = [
        None,
        Some((2, 3, 9, 3)),
        Some((0, 1, 60, 1)),
        Some((5, 2, 7, 6)),
        Some((40, 0, 3, 11)),
        Some((10, 4, 11, 4)),
    ];
    let faces = [("Paxon", -12), ("Paxon", -15), ("Paxon Small", -9), ("Courier New", -13)];
    let faces = faces.iter().chain([("Segoe UI", -12), ("Fixedsys", -12)].iter());
    let mut runs = 0;
    for &(name, height) in faces {
        // whole scales and those in between (the cells' edges rounded)
        for scale in [96, 120, 144, 168, 192].map(Scale::from_dpi) {
            let face = fonts.at(scale).face(name, height, false);
            let r = Rect::new(0, 0, 520, 200);
            let view = View::new(r, &face);
            for sel in selections {
                match sel {
                    Some((x0, y0, x1, y1)) => buf.select(x0, y0, x1, y1),
                    None => {
                        buf.unselect();
                    }
                }
                for y_line in 0..buf.rows {
                    let line = &buf.lines[y_line];
                    if line.iter().all(|&(c, _)| face.fits_cell(c, view.cw, scale)) {
                        runs += 1;
                    }
                    let j = (y_line % 3) as i32;
                    let new = render(r, scale, |b| {
                        paint_line(b, &view, j, &buf, (y_line, line), &face);
                    });
                    let old = render(r, scale, |b| {
                        paint_line_by_cells(b, &view, j, &buf, y_line, &face);
                    });
                    assert!(
                        new.pixels() == old.pixels(),
                        "{name} {height} at {scale}: line {y_line}, selection {sel:?}"
                    );
                }
            }
        }
    }
    // the console fonts take the runs, at every scale
    assert!(runs > 0);
    for scale in [96, 120, 144, 168, 192].map(Scale::from_dpi) {
        let face = fonts.at(scale).face("Paxon", -12, false);
        let cw = View::new(Rect::new(0, 0, 100, 100), &face).cw;
        let mut chars = texts[..2].iter().flat_map(|t| t.chars());
        assert!(chars.all(|c| face.fits_cell(c, cw, scale)), "{scale}");
    }
}

/// A search marks its matches in every line, also over a line wrapped at the end, and
/// selects them one after the other up and down, going on at the other end.
#[test]
fn a_search_finds_and_selects_its_matches() {
    let v = view();
    let mut buf = Buffer::new(10, 30);
    buf.write("Hallo DB0XYZ\r\nnichts\r\nhier db0xyz und\r\nDB0XYZ\r\n");
    let lines: Vec<String> = (23..29).map(|y| buf.line(y)).collect();
    assert_eq!(lines, ["Hallo DB0X", "YZ", "nichts", "hier db0xy", "z und", "DB0XYZ"]);
    assert!(!buf.find_next(&v, true), "nothing to look for");
    assert!(buf.set_search(Some(Search { text: "db0xyz".into(), match_case: false })));
    assert!(!buf.set_search(Some(Search { text: "db0xyz".into(), match_case: false })));
    assert_eq!(buf.matches_in_line(23), [(6, 10)]);
    assert_eq!(buf.matches_in_line(24), [(0, 2)]);
    assert_eq!(buf.matches_in_line(25), []);
    assert_eq!(buf.matches_in_line(27), [(0, 1)]);
    // upwards from the end of what is visible: the last one first
    let sel = |b: &Buffer| b.selection().map(|s| (s.left, s.top, s.right, s.bottom));
    assert!(buf.find_next(&v, true));
    assert_eq!(sel(&buf), Some((0, 28, 5, 28)));
    assert!(buf.find_next(&v, true));
    assert_eq!(sel(&buf), Some((5, 26, 0, 27)));
    assert_eq!(buf.selected_text(), "db0xyz");
    assert!(buf.find_next(&v, true));
    assert_eq!(sel(&buf), Some((6, 23, 1, 24)));
    assert_eq!(buf.caret(&v), (6, 23));
    // past the start: the last one again; downwards back to the first
    assert!(buf.find_next(&v, true));
    assert_eq!(sel(&buf), Some((0, 28, 5, 28)));
    assert!(buf.find_next(&v, false));
    assert_eq!(sel(&buf), Some((6, 23, 1, 24)));
    // the case
    buf.set_search(Some(Search { text: "db0xyz".into(), match_case: true }));
    assert!(buf.find_next(&v, false));
    assert_eq!(sel(&buf), Some((5, 26, 0, 27)));
    assert!(buf.find_next(&v, false));
    assert_eq!(sel(&buf), Some((5, 26, 0, 27)), "the only match");
    buf.set_search(Some(Search { text: "fehlt".into(), match_case: false }));
    assert!(!buf.find_next(&v, false));
    assert!(buf.set_search(None));
    assert_eq!(buf.matches_in_line(28), []);
}

/// A match out of view is scrolled into the middle of the window.
#[test]
fn a_match_out_of_view_is_scrolled_into_it() {
    let v = view();
    let mut buf = sample(100);
    buf.set_search(Some(Search { text: buf.line(10).trim().to_string(), match_case: true }));
    assert!(buf.find_next(&v, true));
    assert_eq!(buf.selection().map(|s| s.top), Some(10));
    assert_eq!(buf.origin(&v), 6);
    assert!(!buf.at_bottom());
}

/// The matches of a search have a yellow background, also in the dark look; the selected one
/// is drawn as selected.
#[test]
fn matches_are_painted_yellow() {
    let Some(fonts) = fonts() else { return };
    let face = fonts.face("Paxon", -12, false);
    let r = Rect::new(0, 0, 400, 130);
    let mut buf = sample(100);
    let v = View::new(r, &face);
    buf.set_search(Some(Search { text: "Paxon".into(), match_case: true }));
    let white = Rgb::hex(0xFFFFFF);
    // "Line 106: Paxon" in line 98: the match from column 10
    let (row, x) = (98 - buf.origin(&v) as i32, GUTTER + 10 * v.cw);
    for dark in [false, true] {
        let b = render(r, 1, |b| {
            b.set_dark(dark);
            paint(b, r, &buf, &face, white)
        });
        assert_eq!(b.get(x, row * v.ch), Some(MATCH_BACKGROUND), "dark {dark}");
        assert_eq!(b.get(x - 2, row * v.ch), Some(b.tone(white)), "dark {dark}");
    }
    assert!(buf.find_next(&v, true));
    let b = render(r, 1, |b| paint(b, r, &buf, &face, white));
    assert_eq!(b.get(x, row * v.ch), Some(color::HIGHLIGHT));
}

/// A selection dragged to the left ends in the gutter without being a click there; a click in
/// the gutter still is one.
#[test]
fn a_selection_that_ends_over_the_gutter_is_no_click_there() {
    let v = view();
    let mut b = sample(100);
    let y = 2 * 14 + 3;
    b.mouse_down(&v, 50, y, MouseButton::Left, 1);
    b.mouse_move(&v, 1, y);
    assert_eq!(b.mouse_up(&v, 1, y, MouseButton::Left).action, None);
    assert!(!b.selected_text().is_empty());
    b.mouse_down(&v, 1, y, MouseButton::Left, 1);
    let up = b.mouse_up(&v, 1, y, MouseButton::Left);
    assert!(matches!(up.action, Some(Action::GutterClick(_))));
}
