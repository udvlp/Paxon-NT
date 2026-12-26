use super::*;
use crate::edit::MemoryClipboard;

/// Every char 6 px wide, lines 13 px high.
struct Mono;

impl Measure for Mono {
    fn char_width(&self, _: char) -> i32 {
        6
    }

    fn line_height(&self) -> i32 {
        13
    }
}

/// 62 px wide: 10 chars per line, 7 with the scroll bar; 2 lines fit.
const R: Rect = Rect::new(0, 0, 62, 29);

struct T {
    il: InputLine,
    clip: MemoryClipboard,
}

const RED: Rgb = SENT_TEXT;
const BLACK: Rgb = NEW_TEXT;

impl T {
    fn new() -> T {
        // the PC's keys on every system
        let mut il = InputLine::new();
        il.opts.mac_keys = false;
        T { il, clip: MemoryClipboard::default() }
    }

    fn key(&mut self, k: Key, m: Mods) -> Response {
        self.il.key(&Mono, R, k, m, &mut self.clip)
    }

    fn k(&mut self, k: Key) -> Response {
        self.key(k, Mods::default())
    }

    fn ctrl(&mut self, k: Key) -> Response {
        self.key(k, Mods { ctrl: true, ..Mods::default() })
    }

    fn ctrl_shift(&mut self, k: Key) -> Response {
        self.key(k, Mods { ctrl: true, shift: true, alt: false })
    }

    fn typ(&mut self, s: &str) -> Response {
        self.il.input(&Mono, R, s)
    }

    fn enter(&mut self) -> Option<String> {
        self.k(Key::Enter).send
    }

    fn text(&self) -> &str {
        self.il.text()
    }

    /// The colours as a string: `n` new, `s` sent, `?` other.
    fn colors(&self) -> String {
        self.il
            .colors()
            .iter()
            .map(|&c| {
                if c == BLACK {
                    'n'
                } else if c == RED {
                    's'
                } else {
                    '?'
                }
            })
            .collect()
    }

    fn caret(&self) -> usize {
        self.il.state.caret
    }

    fn at(&mut self, i: usize) -> &mut Self {
        self.il.state.caret = i;
        self.il.state.anchor = i;
        self
    }
}

/// The Mac's text keys in the input line: Option+Backspace deletes a word (it does not
/// undo, there is no undo), Cmd+Down goes to the end and adds no line.
#[test]
fn mac_text_keys_in_the_input_line() {
    let mut t = T::new();
    t.il.opts.mac_keys = true;
    let (cmd, option) =
        (Mods { ctrl: true, ..Mods::default() }, Mods { alt: true, ..Mods::default() });
    t.typ("ab cd");
    t.key(Key::Backspace, option);
    assert_eq!(t.text(), "ab ");
    t.at(0).key(Key::Down, cmd);
    assert_eq!((t.text(), t.caret()), ("ab ", 3));
    t.key(Key::Left, cmd);
    assert_eq!(t.caret(), 0);
    // the PC's Down in the last line still adds one
    t.at(3).k(Key::Down);
    assert_eq!(t.text(), "ab \n");
}

#[test]
fn a_restored_text_keeps_what_was_sent() {
    let mut il = InputLine::new();
    il.restore("ab\ncd", &[true, true, false, false, false]);
    // the caret in an empty line after the text
    assert_eq!(il.text(), "ab\ncd\n");
    assert_eq!(il.sent(), [true, true, false, false, false, false]);
    assert_eq!(il.colors()[0], SENT_TEXT);
    assert_eq!(il.state.selection(), (6, 6));
    // a text that ends in an empty line already: no second one
    il.restore("ab\n", &[true, true, false]);
    assert_eq!((il.text(), il.state.selection()), ("ab\n", (3, 3)));
    // nothing kept: no line
    il.restore("", &[]);
    assert_eq!(il.text(), "");
    // marks that do not fit the text: all of it new
    il.restore("xy", &[true]);
    assert_eq!(il.sent(), [false, false, false]);
    // both colours alike: nothing counts as sent
    il.sent_color = il.new_color;
    il.restore("ab", &[true, false]);
    assert_eq!(il.sent(), [false, false, false]);
}

#[test]
fn typing_in_the_new_colour() {
    let mut t = T::new();
    let r = t.typ("hello");
    assert!(r.handled && r.changed && r.repaint);
    assert_eq!(t.text(), "hello");
    assert_eq!(t.colors(), "nnnnn");
    assert_eq!(t.caret(), 5);
    // CR, Tab and Ctrl+Z chars are not typed.
    assert!(!t.typ("\r\t\u{1a}").handled);
    assert_eq!(t.text(), "hello");
}

#[test]
fn enter_sends_the_line_and_colours_it() {
    let mut t = T::new();
    t.typ("CQ DL1ABC");
    assert_eq!(t.enter().as_deref(), Some("CQ DL1ABC\r"));
    assert_eq!(t.text(), "CQ DL1ABC\n");
    assert_eq!(t.colors(), "sssssssssn");
    assert_eq!(t.caret(), 10);
    // The next line is typed in the new colour.
    t.typ("ok");
    assert_eq!(t.colors(), "sssssssssnnn");
    assert_eq!(t.enter().as_deref(), Some("ok\r"));
    assert_eq!(t.text(), "CQ DL1ABC\nok\n");
    // Enter on the empty last line sends an empty line.
    assert_eq!(t.enter().as_deref(), Some("\r"));
    assert_eq!(t.text(), "CQ DL1ABC\nok\n\n");
}

#[test]
fn enter_in_an_earlier_line_sends_it_again() {
    let mut t = T::new();
    t.typ("one");
    t.enter();
    t.typ("two");
    t.enter();
    // Caret in the middle of the first line: the whole line, the caret to the next one.
    t.at(1);
    assert_eq!(t.enter().as_deref(), Some("one\r"));
    assert_eq!(t.caret(), 4);
    assert_eq!(t.text(), "one\ntwo\n");
    // A selection: the paragraph of its start.
    t.il.state.anchor = 5;
    t.il.state.caret = 1;
    assert_eq!(t.enter().as_deref(), Some("one\r"));
    assert_eq!((t.il.state.anchor, t.caret()), (4, 4));
    // The response asks for a repaint but the text did not change.
    let r = t.at(0).k(Key::Enter);
    assert!(r.handled && r.repaint && !r.changed);
}

#[test]
fn ctrl_shift_enter_sends_without_cr_and_ctrl_enter_breaks_the_line() {
    let mut t = T::new();
    t.typ("abc");
    assert_eq!(t.ctrl_shift(Key::Enter).send.as_deref(), Some("abc"));
    assert_eq!(t.text(), "abc\n");
    t.typ("de");
    let r = t.ctrl(Key::Enter);
    assert_eq!(r.send, None);
    assert!(r.changed);
    assert_eq!(t.text(), "abc\nde\n");
    assert_eq!(t.colors(), "sssnnnn");
    // Shift+Enter sends with CR.
    t.typ("f");
    let r = t.key(Key::Enter, Mods { shift: true, ..Mods::default() });
    assert_eq!(r.send.as_deref(), Some("f\r"));
}

#[test]
fn typing_takes_the_colour_before_the_caret() {
    let mut t = T::new();
    t.typ("abc");
    t.enter();
    // At the end of the sent line: sent colour, as a RichEdit does.
    t.at(3).typ("X");
    assert_eq!(t.text(), "abcX\n");
    assert_eq!(t.colors(), "ssssn");
    // At the start: the colour of the first char.
    t.at(0).typ("Y");
    assert_eq!(t.colors(), "sssssn");
    // Over a selection: the colour of its first char.
    t.il.state.anchor = 5;
    t.il.state.caret = 3;
    t.typ("Z");
    assert_eq!(t.text(), "YabZ\n");
    assert_eq!(t.colors(), "ssssn");
    // New colours: sent text stays sent, in the new sent colour, the rest takes the new
    // colour.
    let (new, sent) = (Rgb::hex(0x123456), Rgb::hex(0x00FF00));
    t.il.set_colors(new, sent);
    assert_eq!(t.il.colors(), [sent, sent, sent, sent, new]);
    assert_eq!(t.il.sent(), [true, true, true, true, false]);
    t.at(4).typ("n");
    assert_eq!(t.il.colors(), [sent, sent, sent, sent, sent, new], "the colour before");
    t.at(5).enter();
    t.typ("x");
    assert_eq!(t.il.colors().last(), Some(&new), "written after the send");
}

#[test]
fn deleting_keeps_colours_in_step() {
    let mut t = T::new();
    t.typ("abc");
    t.enter();
    t.typ("de");
    assert_eq!(t.colors(), "sssnnn");
    t.at(2).k(Key::Backspace);
    assert_eq!(t.text(), "ac\nde");
    assert_eq!(t.colors(), "ssnnn");
    // Joining the lines.
    t.at(2).k(Key::Delete);
    assert_eq!(t.text(), "acde");
    assert_eq!(t.colors(), "ssnn");
    t.key(Key::Char('a'), Mods { ctrl: true, ..Mods::default() });
    t.k(Key::Delete);
    assert_eq!(t.text(), "");
    assert_eq!(t.colors(), "");
    // Empty: the new colour.
    t.typ("x");
    assert_eq!(t.colors(), "n");
}

#[test]
fn down_in_the_last_line_adds_one() {
    let mut t = T::new();
    t.typ("abc");
    t.at(1);
    let r = t.k(Key::Down);
    assert!(r.changed);
    assert_eq!(t.text(), "abc\n");
    assert_eq!(t.caret(), 4);
    // After an empty last line nothing happens.
    let r = t.k(Key::Down);
    assert!(r.handled && !r.changed);
    assert_eq!(t.text(), "abc\n");
    // Not in the last line: the caret moves down.
    t.at(0);
    t.k(Key::Down);
    assert_eq!(t.caret(), 4);
    // Nothing on an empty text.
    let mut e = T::new();
    assert!(!e.k(Key::Down).changed);
    assert_eq!(e.text(), "");
    // The last line of the layout counts: a wrapped paragraph is several lines.
    let mut w = T::new();
    w.typ("aaaa bbbb cccc");
    w.at(2);
    w.k(Key::Down);
    assert_eq!((w.text(), w.caret()), ("aaaa bbbb cccc", 12));
    w.k(Key::Down);
    assert_eq!(w.text(), "aaaa bbbb cccc\n");
}

#[test]
fn swallowed_and_special_keys() {
    let mut t = T::new();
    t.typ("ab");
    // Tab does nothing; Shift+Tab hands the focus back.
    let r = t.k(Key::Tab);
    assert!(r.handled && !r.changed && !r.focus_previous);
    assert!(t.key(Key::Tab, Mods { shift: true, ..Mods::default() }).focus_previous);
    // Ctrl+Shift+letter types ^ and the letter.
    t.ctrl_shift(Key::Char('c'));
    assert_eq!(t.text(), "ab^C");
    // Ctrl+Z and other Ctrl letters do nothing (no undo).
    for c in ['z', 'b', 'e', 'l', 'r'] {
        let r = t.ctrl(Key::Char(c));
        assert!(r.handled && !r.changed);
    }
    assert!(t.key(Key::Backspace, Mods { alt: true, ..Mods::default() }).handled);
    assert_eq!(t.text(), "ab^C");
    // Escape and function keys are left to the form.
    assert!(!t.k(Key::Escape).handled);
    assert!(!t.k(Key::F(11)).handled);
    // Ctrl+Alt (AltGr) letters are not shortcuts.
    assert!(!t.key(Key::Char('q'), Mods { ctrl: true, alt: true, shift: false }).handled);
}

#[test]
fn insert_toggles_overwrite() {
    let mut t = T::new();
    t.typ("abc");
    t.enter();
    t.typ("de");
    t.k(Key::Insert);
    assert!(t.il.overwrite);
    t.at(1).typ("XY");
    assert_eq!(t.text(), "aXY\nde");
    // Not past the end of the paragraph.
    t.at(2).typ("123");
    assert_eq!(t.text(), "aX123\nde");
    assert_eq!(t.colors(), "sssssnnn");
    t.k(Key::Insert);
    t.at(0).typ("_");
    assert_eq!(t.text(), "_aX123\nde");
}

#[test]
fn clipboard_and_multi_line_paste() {
    let mut t = T::new();
    t.typ("ab");
    t.enter();
    t.clip.0 = Some("line 1\r\nline 2\rline 3".into());
    t.ctrl(Key::Char('v'));
    assert_eq!(t.text(), "ab\nline 1\nline 2\nline 3");
    assert_eq!(t.colors(), format!("ssn{}", "n".repeat(20)));
    // Enter sends only the paragraph of the caret.
    assert_eq!(t.enter().as_deref(), Some("line 3\r"));
    t.at(4);
    assert_eq!(t.enter().as_deref(), Some("line 1\r"));
    assert_eq!(t.caret(), 10);
    // Copy, cut, select all, delete from the menu.
    t.il.select_all(&Mono, R);
    t.il.copy(&Mono, R, &mut t.clip);
    assert_eq!(t.clip.0.as_deref(), Some("ab\nline 1\nline 2\nline 3\n"));
    t.il.state.anchor = 0;
    t.il.state.caret = 3;
    t.il.cut(&Mono, R, &mut t.clip);
    assert_eq!(t.clip.0.as_deref(), Some("ab\n"));
    assert_eq!(t.colors().len(), t.text().chars().count());
    t.il.state.anchor = 0;
    t.il.state.caret = 7;
    t.il.delete(&Mono, R, &mut t.clip);
    assert_eq!(t.text(), "line 2\nline 3\n");
    t.il.paste(&Mono, R, &mut t.clip);
    assert_eq!(t.text(), "ab\nline 2\nline 3\n");
    // inserted text (Ctrl+Shift+digit texts): CR becomes a line break.
    t.il.caret_to_end(&Mono, R);
    t.il.insert(&Mono, R, "73\r");
    assert_eq!(t.text(), "ab\nline 2\nline 3\n73\n");
}

#[test]
fn caret_moves() {
    let mut t = T::new();
    t.typ("one");
    t.enter();
    t.typ("two");
    t.k(Key::Home);
    assert_eq!(t.caret(), 4);
    t.k(Key::Up);
    assert_eq!(t.caret(), 0);
    t.k(Key::End);
    assert_eq!(t.caret(), 3);
    t.ctrl(Key::End);
    assert_eq!(t.caret(), 7);
    t.ctrl(Key::Home);
    assert_eq!(t.caret(), 0);
    t.k(Key::Right);
    t.key(Key::Right, Mods { shift: true, ..Mods::default() });
    assert_eq!(t.il.state.selection(), (1, 2));
    t.il.caret_to_end(&Mono, R);
    assert_eq!((t.il.state.anchor, t.caret()), (7, 7));
}

#[test]
fn wrapping_and_the_scroll_bar() {
    let mut t = T::new();
    // 10 chars fit without the bar.
    t.typ("aaaa bbbb ");
    assert!(t.il.scroll_bar(&Mono, R).is_none());
    t.typ("cc");
    let lay = t.il.layout_in(&Mono, &t.il.geometry(&Mono, R));
    assert_eq!(lay.lines.len(), 2);
    assert!(t.il.scroll_bar(&Mono, R).is_none());
    // A third line: the bar appears and the text wraps narrower (7 chars).
    t.typ(" dddd");
    assert!(t.il.scroll_bar(&Mono, R).is_none());
    t.typ(" eeee");
    let (bar, range) = t.il.scroll_bar(&Mono, R).unwrap();
    assert_eq!(bar, Rect::new(62 - scrollbar::SIZE, 0, scrollbar::SIZE, 29));
    let lay = t.il.layout_in(&Mono, &t.il.geometry(&Mono, R));
    assert_eq!(
        lay.lines.iter().map(|l| (l.start, l.end)).collect::<Vec<_>>(),
        [(0, 5), (5, 13), (13, 18), (18, 22)]
    );
    assert_eq!(range, Range::lines(4, 2, 2));
    // The view followed the caret to the last line.
    assert_eq!(t.il.state.top, 2);
    // Always shown: also for an empty text, disabled.
    let mut a = InputLine::new();
    a.always_bar = true;
    let (_, range) = a.scroll_bar(&Mono, R).unwrap();
    assert!(!range.scrollable());
}

/// Blanks behind a full line hang over the edge: the caret stays there and nothing scrolls
/// sideways; the next word goes to the next line.
#[test]
fn blanks_at_the_edge_do_not_scroll_sideways() {
    let mut t = T::new();
    t.typ("abcdefghij");
    let edge = t.il.caret_rect(&Mono, R).x;
    assert_eq!(edge, 61);
    for _ in 0..5 {
        t.typ(" ");
        assert_eq!((t.il.state.scroll_x, t.il.caret_rect(&Mono, R).x), (0, edge));
    }
    t.typ("k");
    assert_eq!((t.il.state.scroll_x, t.il.caret_rect(&Mono, R).x), (0, 7));
    t.k(Key::Left);
    t.k(Key::Left);
    assert_eq!((t.il.state.scroll_x, t.il.caret_rect(&Mono, R).x), (0, edge));
}

#[test]
fn scrolling() {
    let mut t = T::new();
    for i in 0..6 {
        t.typ(&format!("line {i}"));
        t.enter();
    }
    // 7 lines, 2 visible: the caret in the last one.
    assert_eq!(t.il.state.top, 5);
    assert!(t.il.wheel(&Mono, R, 3));
    assert_eq!(t.il.state.top, 2);
    assert!(t.il.wheel(&Mono, R, 10));
    assert_eq!(t.il.state.top, 0);
    assert!(!t.il.wheel(&Mono, R, 1));
    // Typing scrolls back to the caret.
    t.typ("x");
    assert_eq!(t.il.state.top, 5);
    // The scroll bar: the up arrow scrolls a line, the track a page.
    let (bar, _) = t.il.scroll_bar(&Mono, R).unwrap();
    let r = t.il.mouse_down(&Mono, R, bar.x + 5, 3, MouseButton::Left, false, 1);
    assert!(r.repaint);
    assert_eq!(t.il.state.top, 4);
    assert!(t.il.captured());
    t.il.mouse_up(&Mono, R, bar.x + 5, 3, MouseButton::Left);
    assert!(!t.il.captured());
    // The caret stays where it was.
    assert_eq!(t.caret(), t.text().chars().count());
    // PageUp moves caret and view.
    t.k(Key::PageUp);
    assert_eq!(t.il.state.top, 3);
}

#[test]
fn mouse() {
    let mut t = T::new();
    t.typ("abc");
    t.enter();
    t.typ("defgh");
    // Second line (y 13..26), between e and f.
    t.il.mouse_down(&Mono, R, 1 + 12, 15, MouseButton::Left, false, 1);
    assert_eq!(t.caret(), 6);
    t.il.mouse_move(&Mono, R, 1 + 30, 15);
    assert_eq!(t.il.state.selection(), (6, 9));
    t.il.mouse_up(&Mono, R, 1 + 30, 15, MouseButton::Left);
    // Double click selects a word.
    t.il.mouse_down(&Mono, R, 1 + 6, 2, MouseButton::Left, false, 2);
    assert_eq!(t.il.state.selection(), (0, 3));
    t.il.mouse_up(&Mono, R, 1 + 6, 2, MouseButton::Left);
    // The right button keeps the selection and asks for the context menu.
    assert!(!t.il.mouse_down(&Mono, R, 40, 20, MouseButton::Right, false, 1).changed);
    assert_eq!(t.il.state.selection(), (0, 3));
    assert!(t.il.mouse_up(&Mono, R, 40, 20, MouseButton::Right).context_menu);
}

#[test]
fn dropped_text_is_inserted_and_selected() {
    let mut t = T::new();
    t.typ("ab");
    t.il.drop_text(&Mono, R, 1 + 6, 2, "XY\r\nZ");
    assert_eq!(t.text(), "aXY\nZb");
    assert_eq!(t.il.state.selection(), (1, 5));
}

#[test]
fn a_drag_over_shows_the_drop_caret_until_it_leaves_or_drops() {
    let mut t = T::new();
    t.typ("abc");
    assert_eq!(t.il.drop_caret(), None);
    assert!(t.il.drag_over(&Mono, R, 1 + 6, 2));
    assert_eq!(t.il.drop_caret(), Some(1));
    // the same place again changes nothing; another place moves it
    assert!(!t.il.drag_over(&Mono, R, 1 + 6, 2));
    assert!(t.il.drag_over(&Mono, R, 1 + 12, 2));
    assert_eq!(t.il.drop_caret(), Some(2));
    // the caret of the text stays where it was
    assert_eq!(t.caret(), 3);
    assert!(t.il.drag_leave());
    assert!(!t.il.drag_leave());
    assert_eq!(t.il.drop_caret(), None);
    t.il.drag_over(&Mono, R, 1 + 6, 2);
    t.il.drop_text(&Mono, R, 1 + 6, 2, "X");
    assert_eq!(t.il.drop_caret(), None);
    assert_eq!(t.text(), "aXbc");
}

/// `Mono` as a measure whose layouts are kept (as those of a font are).
struct Kept;

impl Measure for Kept {
    fn char_width(&self, _: char) -> i32 {
        6
    }

    fn line_height(&self) -> i32 {
        13
    }

    fn cache_key(&self) -> Option<(usize, u32)> {
        Some((1, 0))
    }
}

/// The layouts made while `f` runs.
fn layouts(f: impl FnOnce()) -> usize {
    let before = edit::LAYOUTS.with(|n| n.get());
    f();
    edit::LAYOUTS.with(|n| n.get()) - before
}

#[test]
fn a_key_lays_out_a_long_text_once() {
    // the text of a long session: 200 000 chars in paragraphs
    let text = "abcdefghi jklmnopqr\n".repeat(10_000);
    for always_bar in [true, false] {
        let mut il = InputLine::new();
        il.always_bar = always_bar;
        il.set_text(&text);
        let mut clip = MemoryClipboard::default();
        il.caret_to_end(&Kept, R);
        // typing: one layout of the changed text, also for painting it afterwards
        let n = layouts(|| {
            assert!(il.input(&Kept, R, "x").changed);
            il.caret_rect(&Kept, R);
            il.scroll_bar(&Kept, R);
        });
        assert_eq!(n, 1, "always_bar {always_bar}");
        // moving the caret, the mouse and the wheel: none
        let n = layouts(|| {
            il.key(&Kept, R, Key::Left, Mods::default(), &mut clip);
            il.key(&Kept, R, Key::Up, Mods::default(), &mut clip);
            il.mouse_move(&Kept, R, 5, 5);
            il.mouse_down(&Kept, R, 5, 5, MouseButton::Left, false, 1);
            il.mouse_up(&Kept, R, 5, 5, MouseButton::Left);
            il.wheel(&Kept, R, 1);
            il.caret_rect(&Kept, R);
        });
        assert_eq!(n, 0, "always_bar {always_bar}");
        // Enter sends and adds a line: one again
        il.caret_to_end(&Kept, R);
        let n = layouts(|| {
            assert!(il.key(&Kept, R, Key::Enter, Mods::default(), &mut clip).send.is_some());
        });
        assert_eq!(n, 1, "always_bar {always_bar}");
        // no copy of the text is kept for an undo the input line does not offer
        assert!(!il.state.can_undo());
        // the kept layout is that of the text as it is now
        let fresh = Layout::new(il.text(), &il.opts, &Leaded(&Kept), Some(46 - 2));
        let kept = il.layout_in(&Kept, &il.geometry(&Kept, R));
        assert_eq!((&kept.lines, &kept.chars), (&fresh.lines, &fresh.chars));
        // a text set by the program is laid out anew
        il.set_text("ab cd");
        assert_eq!(il.layout_in(&Kept, &il.geometry(&Kept, R)).len(), 5);
    }
    // a text without paragraphs, the bar only when needed: the full width is tried too
    let mut il = InputLine::new();
    il.set_text(&"abcdefghi ".repeat(2_000));
    il.caret_to_end(&Kept, R);
    assert!(layouts(|| drop(il.input(&Kept, R, "x"))) <= 2);
}

mod pixels {
    use super::super::*;
    use crate::color;
    use crate::edit::MemoryClipboard;
    use crate::font::Fonts;

    fn fonts() -> Option<Fonts> {
        crate::console::tests::fonts()
    }

    #[test]
    fn empty_is_the_background() {
        let fonts = Fonts::new(None, &[]);
        for scale in [1, 2] {
            let face = fonts.at(scale).dialog(false);
            let r = Rect::new(0, 0, 200, 29);
            let mut expected = Bitmap::with_scale(200, 29, color::BTN_FACE, scale);
            expected.fill_rect(r, BACKGROUND);
            for look in [Look::default(), Look { focused: true, caret_visible: false }] {
                let mut bmp = Bitmap::with_scale(200, 29, color::BTN_FACE, scale);
                paint(&mut bmp, &face, r, &InputLine::new(), look);
                assert!(bmp.pixels() == expected.pixels(), "scale {scale}");
            }
        }
    }

    #[test]
    fn the_drop_caret_shows_without_focus() {
        let fonts = Fonts::new(None, &[]);
        let face = fonts.dialog(false);
        let r = Rect::new(0, 0, 200, 29);
        let mut il = InputLine::new();
        let mut plain = Bitmap::new(200, 29, color::BTN_FACE);
        paint(&mut plain, &face, r, &il, Look::default());
        assert_eq!(plain.get(1, 2), Some(BACKGROUND));
        il.drag_over(&face, r, 1, 2);
        assert_eq!(il.drop_caret(), Some(0));
        let mut bmp = Bitmap::new(200, 29, color::BTN_FACE);
        paint(&mut bmp, &face, r, &il, Look::default());
        assert_eq!(bmp.get(1, 2), Some(color::WINDOW_TEXT));
        // with focus but the blink off it shows all the same
        let mut off = Bitmap::new(200, 29, color::BTN_FACE);
        paint(&mut off, &face, r, &il, Look { focused: true, caret_visible: false });
        assert_eq!(off.get(1, 2), Some(color::WINDOW_TEXT));
    }

    #[test]
    fn text_colours_selection_and_caret() {
        let Some(fonts) = fonts() else { return };
        let face = fonts.face("Paxon", -12, false);
        let (cw, lh) = (face.text_width("M"), face.height() + 2);
        let r = Rect::new(0, 0, 300, 40);
        let mut il = InputLine::new();
        il.set_text("");
        let mut clip = MemoryClipboard::default();
        il.input(&face, r, "MMM");
        il.key(&face, r, Key::Enter, Mods::default(), &mut clip);
        il.input(&face, r, "MMM");
        let count = |bmp: &Bitmap, rect: Rect, c: Rgb| {
            (rect.x..rect.right())
                .flat_map(|x| (rect.y..rect.bottom()).map(move |y| (x, y)))
                .filter(|&(x, y)| bmp.get(x, y) == Some(c))
                .count()
        };
        let mut bmp = Bitmap::new(300, 40, color::BTN_FACE);
        paint(&mut bmp, &face, r, &il, Look::default());
        let line = |row: i32| Rect::new(1, row * lh, 3 * cw, lh);
        // First line sent (red), second new (black); a pixel above and below is free.
        assert!(count(&bmp, line(0), SENT_TEXT) > 0 && count(&bmp, line(0), NEW_TEXT) == 0);
        assert!(count(&bmp, line(1), NEW_TEXT) > 0 && count(&bmp, line(1), SENT_TEXT) == 0);
        assert_eq!(count(&bmp, Rect::new(0, 0, 300, 1), BACKGROUND), 300);
        // Without focus no selection; with it highlight over the full line height.
        il.state.anchor = 0;
        let mut unfocused = Bitmap::new(300, 40, color::BTN_FACE);
        paint(&mut unfocused, &face, r, &il, Look::default());
        assert!(unfocused.pixels() == bmp.pixels());
        let mut focused = Bitmap::new(300, 40, color::BTN_FACE);
        paint(&mut focused, &face, r, &il, Look { focused: true, caret_visible: true });
        assert_eq!(focused.get(1, 0), Some(color::HIGHLIGHT));
        assert_eq!(focused.get(1 + 3 * cw - 1, lh - 1), Some(color::HIGHLIGHT));
        assert!(count(&focused, line(0), color::HIGHLIGHT_TEXT) > 0);
        // The caret after the second line's text, one pixel wide, the line high.
        for y in lh..2 * lh {
            assert_eq!(focused.get(1 + 3 * cw, y), Some(color::WINDOW_TEXT));
        }
        assert_eq!(focused.get(1 + 3 * cw + 1, lh), Some(BACKGROUND));
    }

    #[test]
    fn scroll_bar_is_painted_when_needed() {
        let Some(fonts) = fonts() else { return };
        let face = fonts.face("Paxon", -12, false);
        let r = Rect::new(0, 0, 200, 29);
        let mut il = InputLine::new();
        il.set_text("1\n2\n3");
        let mut bmp = Bitmap::new(200, 29, color::BTN_FACE);
        paint(&mut bmp, &face, r, &il, Look::default());
        let bar = Rect::new(200 - scrollbar::SIZE, 0, scrollbar::SIZE, 29);
        let mut expected = Bitmap::new(200, 29, color::BTN_FACE);
        let (_, range) = il.scroll_bar(&face, r).unwrap();
        scrollbar::paint(&mut expected, bar, true, &range, &il.bar, true);
        for y in 0..29 {
            for x in bar.x..200 {
                assert_eq!(bmp.get(x, y), expected.get(x, y));
            }
        }
    }
}

/// A paragraph that did not go is new text again, the caret at its end: Enter sends it once
/// more, without another empty line.
#[test]
fn a_paragraph_not_sent_is_new_text_again() {
    let mut t = T::new();
    t.typ("ab");
    assert_eq!(t.enter().as_deref(), Some("ab\r"));
    t.typ("cd");
    assert_eq!(t.enter().as_deref(), Some("cd\r"));
    assert_eq!((t.text(), t.colors().as_str()), ("ab\ncd\n", "ssnssn"));
    t.il.not_sent();
    assert_eq!((t.colors().as_str(), t.caret()), ("ssnnnn", 5));
    assert_eq!(t.enter().as_deref(), Some("cd\r"));
    assert_eq!((t.text(), t.colors().as_str(), t.caret()), ("ab\ncd\n", "ssnssn", 6));
    // nothing sent before: nothing to take back
    let mut t = T::new();
    t.typ("ab");
    t.il.not_sent();
    assert_eq!((t.colors().as_str(), t.caret()), ("nn", 2));
}
