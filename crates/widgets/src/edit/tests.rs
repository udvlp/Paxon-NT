//! Tests of the edit model: typing, caret moves and selection, deleting, the clipboard, the
//! options (passwords, read-only, maximum length, case), undo, wrapping, the mouse, scrolling.

use super::*;
use crate::bitmap::Rect;
use crate::input::{Key, Mods};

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

/// An edit control for tests: 10 chars fit (view width 60 px), memos show 3 lines.
struct T {
    text: String,
    st: EditState,
    opts: Options,
    clip: MemoryClipboard,
}

const AREA: Rect = Rect::new(0, 0, 62, 41);

impl T {
    fn edit(text: &str) -> T {
        T {
            text: text.into(),
            st: EditState::default(),
            // the PC's keys on every system (the Mac's: `mac`)
            opts: Options { mac_keys: false, ..Options::single_line() },
            clip: MemoryClipboard::default(),
        }
    }

    fn memo(text: &str) -> T {
        T { opts: Options { mac_keys: false, ..Options::memo() }, ..T::edit(text) }
    }

    fn ed(&mut self) -> Editor<'_> {
        Editor {
            text: &mut self.text,
            state: &mut self.st,
            opts: &self.opts,
            measure: &Mono,
            area: AREA,
            cache: None,
        }
    }

    fn key(&mut self, k: Key, m: Mods) -> Response {
        let mut clip = std::mem::take(&mut self.clip);
        let r = self.ed().key(k, m, &mut clip);
        self.clip = clip;
        r
    }

    fn k(&mut self, k: Key) -> Response {
        self.key(k, Mods::default())
    }

    fn shift(&mut self, k: Key) -> Response {
        self.key(k, Mods { shift: true, ..Mods::default() })
    }

    fn ctrl(&mut self, k: Key) -> Response {
        self.key(k, Mods { ctrl: true, ..Mods::default() })
    }

    fn typ(&mut self, s: &str) -> Response {
        self.ed().input(s)
    }

    fn at(&mut self, caret: usize) -> &mut Self {
        self.st.caret = caret;
        self.st.anchor = caret;
        self
    }

    fn sel(&self) -> (usize, usize) {
        (self.st.anchor, self.st.caret)
    }
}

#[test]
fn typing_inserts_and_replaces_the_selection() {
    let mut t = T::edit("");
    let r = t.typ("abc");
    assert!(r.changed && r.handled);
    assert_eq!(r.splice, Some(Splice { start: 0, removed: 0, inserted: 3 }));
    t.at(1).typ("X");
    assert_eq!(t.text, "aXbc");
    assert_eq!(t.st.caret, 2);
    t.st.anchor = 0;
    t.typ("ü");
    assert_eq!(t.text, "übc");
    assert_eq!(t.sel(), (1, 1));
    // Control chars are not typed.
    assert!(!t.typ("\u{8}").handled);
    assert_eq!(t.text, "übc");
}

#[test]
fn numbers_only_takes_digits() {
    let mut t = T::edit("1");
    t.opts.numbers_only = true;
    t.at(1).typ("2");
    assert!(!t.typ("a").changed);
    assert!(!t.typ("-").changed);
    assert_eq!(t.text, "12");
    let e = crate::widget::Edit { numbers_only: true, ..Default::default() };
    assert!(Options::of(&e).numbers_only);
}

#[test]
fn caret_moves_and_shift_selects() {
    let mut t = T::edit("hello world");
    t.at(5);
    t.k(Key::Left);
    assert_eq!(t.sel(), (4, 4));
    t.shift(Key::Right);
    t.shift(Key::Right);
    assert_eq!(t.sel(), (4, 6));
    // Without Shift the selection collapses to its end.
    t.k(Key::Right);
    assert_eq!(t.sel(), (6, 6));
    t.shift(Key::Left);
    t.k(Key::Left);
    assert_eq!(t.sel(), (5, 5));
    t.k(Key::End);
    assert_eq!(t.st.caret, 11);
    t.k(Key::Right);
    assert_eq!(t.st.caret, 11);
    t.shift(Key::Home);
    assert_eq!(t.sel(), (11, 0));
    // Up and Down in a single-line edit act like Left and Right.
    t.at(3).k(Key::Up);
    assert_eq!(t.st.caret, 2);
    t.k(Key::Down);
    assert_eq!(t.st.caret, 3);
}

#[test]
fn word_moves() {
    let mut t = T::memo("one two  three\nfour");
    t.at(0);
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 4);
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 9);
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 14);
    // The line break is a word of its own.
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 15);
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 19);
    t.ctrl(Key::Left);
    assert_eq!(t.st.caret, 15);
    t.ctrl(Key::Left);
    assert_eq!(t.st.caret, 14);
    t.ctrl(Key::Left);
    assert_eq!(t.st.caret, 9);
    t.key(Key::Left, Mods { ctrl: true, shift: true, alt: false });
    assert_eq!(t.sel(), (9, 4));
    // Passwords are one word.
    let mut p = T::edit("ab cd");
    p.opts.password = Some('*');
    p.at(4).ctrl(Key::Left);
    assert_eq!(p.st.caret, 0);
}

#[test]
fn home_end_and_vertical_moves_in_memos() {
    let mut t = T::memo("abcdef\nab\nabcdefgh\nx\ny");
    t.at(4);
    t.k(Key::End);
    assert_eq!(t.st.caret, 6);
    t.k(Key::Home);
    assert_eq!(t.st.caret, 0);
    t.at(5).k(Key::Down);
    // Line 1 is shorter: end of it; the goal column is kept for the next line.
    assert_eq!(t.st.caret, 9);
    t.k(Key::Down);
    assert_eq!(t.st.caret, 15);
    t.k(Key::Up);
    t.k(Key::Up);
    assert_eq!(t.st.caret, 5);
    t.k(Key::Up);
    assert_eq!(t.st.caret, 5);
    t.ctrl(Key::End);
    assert_eq!(t.st.caret, 22);
    // Three lines are visible: the view followed the caret.
    assert_eq!(t.st.top, 2);
    t.ctrl(Key::Home);
    assert_eq!((t.st.caret, t.st.top), (0, 0));
    t.k(Key::PageDown);
    assert_eq!((t.st.caret, t.st.top), (19, 2));
    t.shift(Key::PageUp);
    assert_eq!(t.sel(), (19, 0));
    assert_eq!(t.st.top, 0);
}

#[test]
fn deleting() {
    let mut t = T::edit("one two three");
    t.at(7).k(Key::Backspace);
    assert_eq!(t.text, "one tw three");
    t.k(Key::Delete);
    assert_eq!(t.text, "one twthree");
    t.ctrl(Key::Backspace);
    assert_eq!(t.text, "one three");
    assert_eq!(t.st.caret, 4);
    t.ctrl(Key::Delete);
    assert_eq!(t.text, "one ");
    t.at(0).k(Key::Backspace);
    assert_eq!(t.text, "one ");
    t.st.caret = 2;
    let r = t.k(Key::Delete);
    assert_eq!(t.text, "e ");
    assert_eq!(r.splice, Some(Splice { start: 0, removed: 2, inserted: 0 }));
    let mut m = T::memo("ab\ncd");
    m.at(3).k(Key::Backspace);
    assert_eq!(m.text, "abcd");
}

#[test]
fn enter_only_in_memos() {
    let mut t = T::edit("ab");
    assert!(!t.at(1).k(Key::Enter).handled);
    let mut m = T::memo("ab");
    assert!(m.at(1).k(Key::Enter).changed);
    assert_eq!(m.text, "a\nb");
    m.opts.want_returns = false;
    assert!(!m.k(Key::Enter).handled);
}

#[test]
fn clipboard() {
    let mut t = T::edit("hello world");
    t.ctrl(Key::Char('a'));
    assert_eq!(t.sel(), (0, 11));
    t.st.anchor = 6;
    t.ctrl(Key::Char('c'));
    assert_eq!(t.clip.0.as_deref(), Some("world"));
    t.shift(Key::Delete);
    assert_eq!(t.text, "hello ");
    t.at(0).ctrl(Key::Char('v'));
    assert_eq!(t.text, "worldhello ");
    t.clip.0 = Some("a\r\nb".into());
    t.shift(Key::Insert);
    // A single-line edit takes the first line.
    assert_eq!(t.text, "worldahello ");
    let mut m = T::memo("");
    m.clip.0 = Some("a\r\nb\rc".into());
    m.ctrl(Key::Char('v'));
    assert_eq!(m.text, "a\nb\nc");
    m.st.anchor = 0;
    m.key(Key::Insert, Mods { ctrl: true, ..Mods::default() });
    assert_eq!(m.clip.0.as_deref(), Some("a\nb\nc"));
    m.ctrl(Key::Char('x'));
    assert_eq!(m.text, "");
}

#[test]
fn passwords_are_not_copied() {
    let mut t = T::edit("secret");
    t.opts.password = Some('*');
    t.ctrl(Key::Char('a'));
    t.ctrl(Key::Char('c'));
    t.ctrl(Key::Char('x'));
    assert_eq!(t.clip.0, None);
    assert_eq!(t.text, "secret");
    let lay = t.ed().layout();
    assert_eq!(lay.line_text(0), "******");
}

#[test]
fn read_only() {
    let mut t = T::edit("text");
    t.opts.read_only = true;
    let r = t.typ("x");
    assert!(r.handled && !r.changed);
    t.at(4).k(Key::Backspace);
    t.clip.0 = Some("y".into());
    t.ctrl(Key::Char('v'));
    assert_eq!(t.text, "text");
    // Moving and copying work.
    t.shift(Key::Left);
    t.ctrl(Key::Char('c'));
    assert_eq!(t.clip.0.as_deref(), Some("t"));
}

#[test]
fn max_length() {
    let mut t = T::edit("abc");
    t.opts.max_length = 5;
    t.at(3).typ("de");
    let r = t.typ("f");
    assert!(r.handled && !r.changed);
    assert_eq!(t.text, "abcde");
    t.st.anchor = 1;
    t.clip.0 = Some("XYZW".into());
    t.ctrl(Key::Char('v'));
    assert_eq!(t.text, "aXYZW");
    // A line break counts two.
    let mut m = T::memo("ab");
    m.opts.max_length = 4;
    m.clip.0 = Some("\nc".into());
    m.at(2).ctrl(Key::Char('v'));
    assert_eq!(m.text, "ab\n");
}

#[test]
fn char_case() {
    let mut t = T::edit("");
    t.opts.char_case = CharCase::Upper;
    t.typ("abß");
    assert_eq!(t.text, "ABß");
}

/// One char for one, as Windows maps the case: ß and the ligatures stay, İ lowers to i; the
/// caret, the change, undo and the maximum length count the chars typed.
#[test]
fn char_case_keeps_the_length() {
    let mut t = T::edit("");
    t.opts.char_case = CharCase::Upper;
    let r = t.typ("ß");
    assert_eq!((t.text.as_str(), t.sel()), ("ß", (1, 1)));
    assert_eq!(r.splice, Some(Splice { start: 0, removed: 0, inserted: 1 }));
    t.st.anchor = 0;
    t.clip.0 = Some("straße ﬁ".into());
    t.ctrl(Key::Char('v'));
    assert_eq!((t.text.as_str(), t.st.caret), ("STRAßE ﬁ", 8));
    t.ctrl(Key::Char('z'));
    assert_eq!(t.text, "ß");
    let mut m = T::edit("ab");
    m.opts.char_case = CharCase::Upper;
    m.opts.max_length = 3;
    m.at(2).typ("ßß");
    assert_eq!(m.text, "abß");
    let mut l = T::edit("");
    l.opts.char_case = CharCase::Lower;
    l.typ("İX");
    assert_eq!((l.text.as_str(), l.st.caret), ("ix", 2));
}

/// Tabs: typed ones are control chars and not taken (the Tab key moves the focus), pasted
/// ones stay; word moves and double clicks treat them as blanks, as spaces.
#[test]
fn tabs() {
    let mut t = T::edit("");
    assert!(!t.typ("\t").handled);
    assert!(!t.k(Key::Tab).handled);
    assert!(!t.key(Key::Tab, Mods { shift: true, ..Mods::default() }).handled);
    assert_eq!(t.text, "");
    t.clip.0 = Some("ab\tcd\t\tef".into());
    t.ctrl(Key::Char('v'));
    assert_eq!((t.text.as_str(), t.st.caret), ("ab\tcd\t\tef", 9));
    t.at(0).ctrl(Key::Right);
    assert_eq!(t.st.caret, 3);
    t.ctrl(Key::Right);
    assert_eq!(t.st.caret, 7);
    t.ctrl(Key::Left);
    assert_eq!(t.st.caret, 3);
    t.ctrl(Key::Left);
    assert_eq!(t.st.caret, 0);
    // a double click on "cd" takes its two tabs with it
    t.ed().mouse_down(1 + 6 * 3 + 2, 5, false, 2);
    assert_eq!(t.sel(), (3, 7));
    t.ed().mouse_up();
    // a tab is one char for the keys and the deleting
    t.at(3).k(Key::Backspace);
    assert_eq!(t.text, "abcd\t\tef");
    t.at(4).k(Key::Delete);
    assert_eq!(t.text, "abcd\tef");
    t.ctrl(Key::Delete);
    assert_eq!(t.text, "abcdef");
    // a memo's pasted tabs stay, line breaks too
    let mut m = T::memo("");
    m.clip.0 = Some("a\tb\r\n\tc".into());
    m.ctrl(Key::Char('v'));
    assert_eq!(m.text, "a\tb\n\tc");
    m.k(Key::Home);
    assert_eq!(m.st.caret, 4);
    m.ctrl(Key::Right);
    assert_eq!(m.st.caret, 5);
}

/// Characters beyond the Basic Multilingual Plane are one char each (positions are chars, not
/// UTF-16 units or bytes): the caret steps over them, deleting takes them whole.
#[test]
fn characters_beyond_the_bmp() {
    let mut t = T::edit("a😀b𝄞");
    t.at(0).k(Key::Right);
    t.k(Key::Right);
    assert_eq!(t.st.caret, 2);
    t.k(Key::End);
    assert_eq!(t.st.caret, 4);
    let r = t.k(Key::Backspace);
    assert_eq!(t.text, "a😀b");
    assert_eq!(r.splice, Some(Splice { start: 3, removed: 1, inserted: 0 }));
    t.at(1).k(Key::Delete);
    assert_eq!(t.text, "ab");
    t.ctrl(Key::Char('z'));
    assert_eq!(t.text, "a😀b");
    // selected and copied whole
    t.at(1).shift(Key::Right);
    t.ctrl(Key::Char('c'));
    assert_eq!(t.clip.0.as_deref(), Some("😀"));
    // typed between them
    t.at(2).typ("🎉x");
    assert_eq!((t.text.as_str(), t.st.caret), ("a😀🎉xb", 4));
    // one char for the maximum length
    let mut m = T::edit("ab");
    m.opts.max_length = 3;
    m.at(2).typ("😀😀");
    assert_eq!(m.text, "ab😀");
    // the mouse: each is one char wide (6 px here), its position one char
    let mut w = T::edit("😀😀 x");
    w.ed().mouse_down(1 + 6 + 4, 5, false, 1);
    assert_eq!(w.st.caret, 2);
    w.ed().mouse_up();
    assert_eq!(caret_rect(&w.text, &w.st, &w.opts, &Mono, AREA).x, 1 + 12);
    w.at(0).ctrl(Key::Right);
    assert_eq!(w.st.caret, 3);
    w.ed().mouse_down(1 + 3, 5, false, 2);
    assert_eq!(w.sel(), (0, 3));
    w.ed().mouse_up();
    // a memo wraps them as other chars
    let mut m = T::memo(&"😀".repeat(15));
    m.ctrl(Key::End);
    let lay = Layout::new(&m.text, &m.opts, &Mono, Some(60));
    assert_eq!(lay.lines.len(), 2);
    assert_eq!(m.st.caret, 15);
    m.k(Key::Up);
    assert_eq!(m.st.caret, 5);
}

/// Combining characters are chars of their own: the caret stops between a letter and its
/// accent, Backspace takes the accent alone, Delete the letter alone.
#[test]
fn combining_characters() {
    // "é" as e and U+0301
    let mut t = T::edit("e\u{301}x");
    t.at(3).k(Key::Left);
    assert_eq!(t.st.caret, 2);
    t.k(Key::Left);
    assert_eq!(t.st.caret, 1);
    t.at(2).k(Key::Backspace);
    assert_eq!(t.text, "ex");
    t.ctrl(Key::Char('z'));
    t.at(0).k(Key::Delete);
    assert_eq!(t.text, "\u{301}x");
    // an accent at the start, typed into an empty edit, after a line break
    let mut e = T::edit("");
    e.typ("\u{301}");
    assert_eq!((e.text.as_str(), e.st.caret), ("\u{301}", 1));
    let mut m = T::memo("a\n\u{308}b");
    m.at(2).k(Key::Backspace);
    assert_eq!(m.text, "a\u{308}b");
    // words: the accent belongs to its word
    let mut w = T::edit("cafe\u{301} noir");
    w.at(0).ctrl(Key::Right);
    assert_eq!(w.st.caret, 6);
    w.ed().mouse_down(1 + 6 * 4 + 1, 5, false, 2);
    assert_eq!(w.sel(), (0, 6));
}

/// An IME composition shown at the caret of a memo where the composed text crosses the end of
/// a wrapped line and a line break follows: the caret stands at the IME's cursor, the
/// underline goes over both lines, the text stays as it was.
#[test]
fn composition_across_lines() {
    let mut m = T::memo("abcdefgh\nxy");
    m.at(8);
    m.st.preedit = Some(Preedit { text: "123".into(), cursor: Some(1) });
    let p = with_preedit(&m.text, &m.st).unwrap();
    assert_eq!(p.text, "abcdefgh123\nxy");
    assert_eq!((p.range, p.state.caret, p.caret_shown), ((8, 11), 9, true));
    assert_eq!(p.state.preedit, None);
    assert_eq!(m.text, "abcdefgh\nxy");
    // ten chars a line: "abcdefgh12", "3", "xy"
    let lay = Layout::new(&p.text, &m.opts, &Mono, Some(60));
    let starts: Vec<_> = lay.lines.iter().map(|l| (l.start, l.end, l.hard)).collect();
    assert_eq!(starts, [(0, 10, false), (10, 11, true), (12, 14, true)]);
    assert_eq!(caret_rect(&p.text, &p.state, &m.opts, &Mono, AREA), Rect::new(1 + 54, 1, 1, 13));
    // the cursor behind the composition: on the line wrapped into, behind its "3"
    m.st.preedit = Some(Preedit { text: "123".into(), cursor: Some(3) });
    let p = with_preedit(&m.text, &m.st).unwrap();
    assert_eq!(caret_rect(&p.text, &p.state, &m.opts, &Mono, AREA), Rect::new(1 + 6, 14, 1, 13));
    // underlined on both lines: chars 8 and 9 of the first, 10 of the second
    let clip = Rect::new(0, 1, 62, 39);
    let c = crate::color::Rgb::hex(0xFF0000);
    let mut b = crate::bitmap::Bitmap::new(62, 41, crate::color::Rgb::hex(0xFFFFFF));
    super::paint::underline(&mut b, &lay, clip, 1, 1, 0, p.range, c);
    let ink = |y: i32| (0..62).filter(|&x| b.get(x, y) == Some(c)).collect::<Vec<_>>();
    assert_eq!(ink(1 + 12), (1 + 48..1 + 60).collect::<Vec<_>>());
    assert_eq!(ink(1 + 13 + 12), (1..1 + 6).collect::<Vec<_>>());
    assert!(ink(1 + 26 + 12).is_empty());
    // at the start of the line after the break
    m.at(9);
    m.st.preedit = Some(Preedit { text: "の".into(), cursor: None });
    let p = with_preedit(&m.text, &m.st).unwrap();
    assert_eq!((p.text.as_str(), p.range, p.caret_shown), ("abcdefgh\nのxy", (9, 10), false));
    assert_eq!(caret_rect(&p.text, &p.state, &m.opts, &Mono, AREA), Rect::new(1 + 6, 14, 1, 13));
    // a caret behind the text (the program shortened it) and a cursor behind the composition
    m.st.caret = 50;
    m.st.preedit = Some(Preedit { text: "ab".into(), cursor: Some(9) });
    let p = with_preedit(&m.text, &m.st).unwrap();
    assert_eq!((p.range, p.state.caret), ((11, 13), 13));
}

/// A composition at the maximum length: shown whole, as it is not part of the text; committed,
/// it is cut to the room left.
#[test]
fn composition_at_the_maximum_length() {
    let mut t = T::edit("abcd");
    t.opts.max_length = 5;
    t.at(4);
    t.st.preedit = Some(Preedit { text: "XYZ".into(), cursor: Some(3) });
    let p = with_preedit(&t.text, &t.st).unwrap();
    assert_eq!((p.text.as_str(), p.state.caret), ("abcdXYZ", 7));
    assert_eq!(caret_rect(&p.text, &p.state, &t.opts, &Mono, AREA).x, 1 + 42);
    assert_eq!(t.text, "abcd");
    // committed: the IME ends the composition, then the text comes as typed
    t.st.preedit = None;
    let r = t.typ("XYZ");
    assert_eq!((t.text.as_str(), t.st.caret), ("abcdX", 5));
    assert_eq!(r.splice, Some(Splice { start: 4, removed: 0, inserted: 1 }));
    // full: still shown, nothing taken
    t.st.preedit = Some(Preedit { text: "Q".into(), cursor: Some(1) });
    assert_eq!(with_preedit(&t.text, &t.st).unwrap().text, "abcdXQ");
    t.st.preedit = None;
    let r = t.typ("Q");
    assert!(r.handled && !r.changed);
    assert_eq!(t.text, "abcdX");
    // an empty composition is none
    t.st.preedit = Some(Preedit { text: String::new(), cursor: Some(0) });
    assert!(with_preedit(&t.text, &t.st).is_none());
}

#[test]
fn undo_is_single_level_and_merges_typing() {
    let mut t = T::edit("x");
    t.at(1);
    for c in ["a", "b", "c"] {
        t.typ(c);
    }
    assert_eq!(t.text, "xabc");
    let r = t.ctrl(Key::Char('z'));
    assert_eq!(t.text, "x");
    assert_eq!(r.splice, Some(Splice { start: 1, removed: 3, inserted: 0 }));
    assert_eq!(t.st.caret, 1);
    // Undo again redoes.
    t.key(Key::Backspace, Mods { alt: true, ..Mods::default() });
    assert_eq!(t.text, "xabc");
    // Backspaces merge, but not with typing before.
    t.at(4).typ("d");
    t.k(Key::Backspace);
    t.k(Key::Backspace);
    assert_eq!(t.text, "xab");
    t.ctrl(Key::Char('z'));
    assert_eq!(t.text, "xabcd");
    // Typing over a selection and on is one step.
    t.st.anchor = 0;
    t.typ("q");
    t.typ("r");
    assert_eq!(t.text, "qr");
    t.ctrl(Key::Char('z'));
    assert_eq!(t.text, "xabcd");
    assert_eq!(t.sel(), (0, 5));
    // Moving the caret ends the group.
    let mut u = T::edit("");
    u.typ("a");
    u.k(Key::Left);
    u.k(Key::Right);
    u.typ("b");
    u.ctrl(Key::Char('z'));
    assert_eq!(u.text, "a");
}

#[test]
fn wrapping() {
    let lines = |text: &str| {
        let t = T::memo(text);
        let lay = Layout::new(&t.text, &t.opts, &Mono, Some(60));
        lay.lines.iter().map(|l| (l.start, l.end, l.hard)).collect::<Vec<_>>()
    };
    // 10 chars fit.
    assert_eq!(lines("aaaa bbbb cccc"), [(0, 10, false), (10, 14, true)]);
    assert_eq!(lines("aaaa bbbbb"), [(0, 10, true)]);
    // Spaces hang over the edge.
    assert_eq!(lines("aaaa bbbbb   c"), [(0, 13, false), (13, 14, true)]);
    // A longer word breaks between chars.
    assert_eq!(lines("abcdefghijklm"), [(0, 10, false), (10, 13, true)]);
    assert_eq!(lines("ab\n\ncd"), [(0, 2, true), (3, 3, true), (4, 6, true)]);
    assert_eq!(lines(""), [(0, 0, true)]);
    // Without `word_wrap` nothing wraps.
    let mut t = T::memo("aaaa bbbb cccc");
    t.opts.word_wrap = false;
    assert_eq!(t.ed().layout().lines.len(), 1);
    // The caret at the end of a wrapped line: End stops before the space.
    let mut t = T::memo("aaaa bbbb cccc");
    t.at(2).k(Key::End);
    assert_eq!(t.st.caret, 9);
    t.k(Key::Down);
    assert_eq!(t.st.caret, 14);
}

/// Tabs in a memo reach to the next tab stop, every 8 average char widths (48 px here), as in
/// a Windows edit control; lines break after them as after spaces.
#[test]
fn tab_stops() {
    let lay = |text: &str, wrap| Layout::new(text, &T::memo("").opts, &Mono, wrap);
    assert_eq!(Mono.tab_stop(), 48);
    let l = lay("a\tbc\t\td\n\tx\nabcdefgh\ty", None);
    assert_eq!(l.widths[1], 42);
    assert_eq!((l.x_of(2), l.widths[4], l.widths[5], l.x_of(6)), (48, 36, 48, 144));
    // each line counts from its start; a tab at a stop reaches to the next one
    assert_eq!((l.widths[8], l.x_of(9)), (48, 48));
    assert_eq!((l.widths[19], l.x_of(20)), (48, 96));
    // wrapped at 60 px: the line breaks after "ab\t", the next one counts from "cde"
    let l = lay("ab\tcde\tf", Some(60));
    let lines: Vec<_> = l.lines.iter().map(|x| (x.start, x.end)).collect();
    assert_eq!(lines, [(0, 3), (3, 8)]);
    assert_eq!((l.widths[2], l.widths[6]), (36, 30));
    assert_eq!(l.line_end(0), 2);
    // single-line edits keep the tab as a char
    let e = Layout::new("a\tb", &T::edit("").opts, &Mono, None);
    assert_eq!(e.widths[1], 6);
}

#[test]
fn caret_from_mouse() {
    let mut t = T::edit("abcdefghijklmnopqrst");
    // Text starts at x 1; the nearest boundary wins.
    t.ed().mouse_down(1 + 8, 5, false, 1);
    assert_eq!(t.sel(), (1, 1));
    t.ed().mouse_up();
    t.ed().mouse_down(1 + 9, 5, false, 1);
    assert_eq!(t.st.caret, 2);
    t.ed().mouse_up();
    t.ed().mouse_down(-20, 5, false, 1);
    assert_eq!(t.st.caret, 0);
    t.ed().mouse_up();
    // Shift extends.
    t.ed().mouse_down(1 + 30, 5, true, 1);
    assert_eq!(t.sel(), (0, 5));
    t.ed().mouse_up();
    // Scrolled: the scroll position counts.
    t.st.scroll_x = 30;
    t.ed().mouse_down(1, 5, false, 1);
    assert_eq!(t.st.caret, 5);
    t.ed().mouse_up();
    // Memos: the line from y, below the text the last line.
    let mut m = T::memo("ab\ncdef\ng");
    m.ed().mouse_down(1 + 12, 1 + 13 + 3, false, 1);
    assert_eq!(m.st.caret, 5);
    m.ed().mouse_up();
    m.ed().mouse_down(100, 39, false, 1);
    assert_eq!(m.st.caret, 9);
}

#[test]
fn double_click_and_drag() {
    let mut t = T::edit("one two three");
    t.ed().mouse_down(1 + 6 * 5, 5, false, 1);
    t.ed().mouse_up();
    t.ed().mouse_down(1 + 6 * 5, 5, false, 2);
    // The word with its trailing space.
    assert_eq!(t.sel(), (4, 8));
    // Dragging extends by words.
    t.ed().mouse_move(1 + 6 * 10, 5);
    assert_eq!(t.sel(), (4, 13));
    // The view scrolled; left of the text is its start.
    assert!(t.st.scroll_x > 0);
    t.ed().mouse_move(-50, 5);
    assert_eq!(t.sel(), (8, 0));
    t.ed().mouse_up();
    assert!(!t.ed().mouse_move(1 + 6 * 10, 5).repaint);
    // Plain drag.
    t.ed().mouse_down(1, 5, false, 1);
    let r = t.ed().mouse_move(1 + 6 * 3, 5);
    assert!(r.repaint);
    assert_eq!(t.sel(), (0, 3));
}

#[test]
fn drag_scrolls() {
    let mut t = T::edit("abcdefghijklmnopqrstuvwxyz");
    t.ed().mouse_down(1, 5, false, 1);
    t.ed().mouse_move(100, 5);
    assert_eq!(t.st.caret, 17);
    assert!(t.st.scroll_x > 0);
    let before = t.st.caret;
    // The timer scrolls on while the mouse stays outside.
    t.ed().drag_tick();
    assert!(t.st.caret > before);
    for _ in 0..10 {
        t.ed().drag_tick();
    }
    assert_eq!(t.st.caret, 26);
    assert_eq!(t.st.scroll_x, 26 * 6 - 60);
    assert_eq!(t.sel(), (0, 26));
}

#[test]
fn scrolling_keeps_the_caret_visible() {
    let mut t = T::edit("");
    t.typ("abcdefghij");
    assert_eq!(t.st.scroll_x, 0);
    t.typ("k");
    // A third of the width further, but no space is shown after the text.
    assert_eq!(t.st.scroll_x, 6);
    t.typ("lmnopqrst");
    assert_eq!(t.st.scroll_x, 60);
    t.k(Key::Left);
    assert_eq!(t.st.scroll_x, 60);
    t.at(9).k(Key::Left);
    assert_eq!(t.st.scroll_x, 48 - 20);
    t.k(Key::Home);
    assert_eq!(t.st.scroll_x, 0);
    t.k(Key::End);
    assert_eq!(t.st.scroll_x, 60);
    // Deleting at the end scrolls back.
    t.k(Key::Backspace);
    assert_eq!(t.st.scroll_x, 54);
    // Memos scroll by lines; the wheel moves the view only.
    let mut m = T::memo("1\n2\n3\n4\n5");
    m.at(0);
    assert!(m.ed().wheel(-1));
    assert_eq!((m.st.top, m.st.caret), (1, 0));
    assert!(m.ed().wheel(-5));
    assert_eq!(m.st.top, 2);
    assert!(!m.ed().wheel(-1));
    m.k(Key::Right);
    assert_eq!(m.st.top, 0);
}

#[test]
fn options_and_text() {
    let mut memo = crate::widget::Edit {
        multiline: true,
        word_wrap: false,
        max_length: 7,
        text: "a\nb".into(),
        ..Default::default()
    };
    let opts = Options::of(&memo);
    assert!(opts.multiline && !opts.word_wrap && opts.want_returns);
    assert_eq!(opts.max_length, 7);
    set_text(&mut memo, "x\n\ny");
    assert_eq!(memo.text, "x\n\ny");
    // CR LF and CR break lines as LF does
    set_text(&mut memo, "x\r\ny\rz");
    assert_eq!(memo.text, "x\ny\nz");
    let edit = crate::widget::Edit { password_char: Some('*'), ..Default::default() };
    assert_eq!(Options::of(&edit).password, Some('*'));
}

mod pixels {
    use super::super::*;
    use crate::bitmap::{Bitmap, Rect};
    use crate::color;
    use crate::font::Fonts;
    use crate::form::Control;
    use crate::theme;

    fn form(fonts: &crate::Fonts) -> crate::Control {
        use crate::widget::*;
        use crate::{Control, Rect};
        let mut form =
            Control::new("F", Kind::Window(Window::default()), Rect::new(0, 0, 220, 120));
        form.child(
            "E",
            Kind::Edit(Edit {
                text: "Hello, World! Ã„gypten".into(),
                word_wrap: false,
                ..Default::default()
            }),
            Rect::new(8, 8, 121, 21),
            |_| {},
        );
        form.child(
            "P",
            Kind::Edit(Edit {
                text: "secret".into(),
                word_wrap: false,
                password_char: Some('*'),
                ..Default::default()
            }),
            Rect::new(136, 8, 70, 21),
            |_| {},
        );
        form.child(
            "M",
            Kind::Edit(Edit {
                text: "First line of text\nSecond, MÃ¤ÃŸig\n\nFourth line".into(),
                multiline: true,
                auto_select: false,
                ..Default::default()
            }),
            Rect::new(8, 36, 185, 60),
            |_| {},
        );
        form.layout(fonts);
        form
    }

    /// The form as form.rs paints it, and with the texts removed and painted by `paint`.
    fn both(scale: i32, change: impl Fn(&str, &mut EditState, &mut Look)) -> (Bitmap, Bitmap) {
        let fonts = Fonts::new(None, &[]);
        let form: Control = form(&fonts);
        let reference = form.render(fonts.at(scale));
        let mut empty = form.clone();
        for c in &mut empty.children {
            if let crate::widget::Kind::Edit(e) = &mut c.kind {
                e.text.clear();
            }
        }
        let mut bmp = empty.render(fonts.at(scale));
        for c in &form.children {
            let crate::widget::Kind::Edit(e) = &c.kind else { continue };
            let opts = Options::of(e);
            let text = e.text.clone();
            let mut st = EditState::default();
            let mut look = Look { fg: c.font.color, focused: false, caret_visible: false };
            change(&c.name, &mut st, &mut look);
            let face = fonts.at(scale).face(&c.font.name, c.font.height, c.font.bold);
            // The area theme::edit returns (drawn into a scratch bitmap).
            let mut scratch =
                Bitmap::with_scale(c.rect.w as u32, c.rect.h as u32, color::WINDOW, scale);
            let area = theme::edit(
                &mut scratch,
                Rect::new(0, 0, c.rect.w, c.rect.h),
                theme::State::default(),
                c.color,
            );
            assert_eq!(area, text_area(c.rect.w, c.rect.h));
            bmp.with_clip(c.rect, |b| {
                paint(b, &face, area, &text, &st, &opts, look);
            });
        }
        (reference, bmp)
    }

    #[test]
    fn unfocused_text_is_unchanged() {
        for scale in [1, 2] {
            let (reference, bmp) = both(scale, |_, _, _| {});
            assert!(reference.pixels() == bmp.pixels(), "scale {scale}");
            // A selection is hidden without focus.
            let (reference, bmp) = both(scale, |_, st, _| st.anchor = 3);
            assert!(reference.pixels() == bmp.pixels(), "scale {scale}");
        }
        // The test paints something at all.
        let (reference, blank) = both(1, |_, _, look| look.fg = color::WINDOW);
        assert!(reference.pixels() != blank.pixels());
    }

    #[test]
    fn selection_and_caret() {
        let fonts = Fonts::new(None, &[]);
        for scale in [1, 2] {
            let face = fonts.at(scale).dialog(false);
            let area = Rect::new(2, 1, 117, 19);
            let paint_with = |st: &EditState, look: Look| {
                let mut bmp = Bitmap::with_scale(121, 21, color::WINDOW, scale);
                paint(&mut bmp, &face, area, "Hello", st, &Options::single_line(), look);
                bmp
            };
            let look = Look { fg: color::WINDOW_TEXT, focused: true, caret_visible: false };
            let st = EditState { caret: 5, anchor: 1, ..EditState::default() };
            let bmp = paint_with(&st, look);
            let lh = face.height();
            let x0 = area.x + 1 + face.text_width("H");
            let x1 = area.x + 1 + face.text_width("Hello");
            let y = area.y + (area.h - lh) / 2;
            // Highlight behind the selected chars, white text on it.
            assert_eq!(bmp.get(x0, y), Some(color::HIGHLIGHT));
            assert_eq!(bmp.get(x1 - 1, y + lh - 1), Some(color::HIGHLIGHT));
            assert_eq!(bmp.get(x1, y), Some(color::WINDOW));
            assert_eq!(bmp.get(x0 - 1, y), Some(color::WINDOW));
            let white = (x0..x1)
                .flat_map(|x| (y..y + lh).map(move |y| (x, y)))
                .filter(|&(x, y)| bmp.get(x, y) == Some(color::HIGHLIGHT_TEXT))
                .count();
            assert!(white > 0);
            // The caret: one logical pixel wide, font height, at the caret position.
            let st = EditState { caret: 2, anchor: 2, ..EditState::default() };
            let bmp = paint_with(&st, Look { caret_visible: true, ..look });
            let off = paint_with(&st, look);
            let cx = area.x + 1 + face.text_width("He");
            for py in 0..lh * scale {
                for px in 0..scale {
                    assert_eq!(
                        bmp.get_px(cx * scale + px, y * scale + py),
                        Some(color::WINDOW_TEXT)
                    );
                }
            }
            let changed = bmp.pixels().iter().zip(off.pixels()).filter(|(a, b)| a != b).count();
            assert!(changed as i32 <= lh * scale * scale);
            assert_eq!(bmp.get(cx, y - 1), Some(color::WINDOW));
            assert_eq!(bmp.get(cx, y + lh), Some(color::WINDOW));
        }
    }

    /// Scaled, the characters stand where the caret positions are: the text before a caret
    /// position ends at the caret and the next character starts there, wherever it stands in
    /// the text (at 175 % the scaled font's narrower advances had put the caret into the "0"
    /// of "44.149.28.1|0").
    #[test]
    fn the_caret_stands_between_the_characters_when_scaled() {
        let fonts = Fonts::new(None, &[]);
        let text: Vec<char> = "44.149.28.10 Gegenstation".chars().collect();
        for dpi in [120, 144, 168, 192, 288] {
            let scale = crate::Scale::from_dpi(dpi);
            let face = fonts.at(scale).dialog(false);
            let area = Rect::new(2, 1, 200, 19);
            let look = Look { fg: color::WINDOW_TEXT, focused: false, caret_visible: false };
            let (w, h) = (scale.px(204), scale.px(21));
            let painted = |n: usize| {
                let s: String = text[..n].iter().collect();
                let mut bmp = Bitmap::with_scale(204, 21, color::WINDOW, scale);
                let st = EditState::default();
                paint(&mut bmp, &face, area, &s, &st, &Options::single_line(), look);
                bmp
            };
            for k in 1..text.len() {
                if text[k - 1] == ' ' || text[k] == ' ' {
                    continue;
                }
                let before: String = text[..k].iter().collect();
                let caret = scale.px(area.x + 1 + face.text_width(&before));
                let (a, b) = (painted(k), painted(k + 1));
                let ink = |x: i32| (0..h).any(|y| a.get_px(x, y) != Some(color::WINDOW));
                let right = (0..w).rev().find(|&x| ink(x)).unwrap();
                assert!(right <= caret, "{dpi} dpi: {before:?} ends at {right}, caret {caret}");
                // the first column where the next character adds ink
                let left = (0..w).find(|&x| (0..h).any(|y| a.get_px(x, y) != b.get_px(x, y)));
                let left = left.unwrap();
                assert!(left >= caret, "{dpi} dpi: after {before:?} at {left}, caret {caret}");
            }
        }
    }
}

#[test]
fn end_of_a_line_wrapped_inside_a_word() {
    // lines (0, 10) and (10, 13): position 10 is the end of the first and the start of the
    // second line
    let mut t = T::memo("abcdefghijklm");
    let rect = |t: &T| caret_rect(&t.text, &t.st, &t.opts, &Mono, AREA);
    let at9 = rect(t.at(9));
    let at10 = rect(t.at(10));
    assert_eq!((at10.x, at10.y), (at9.x - 9 * 6, at9.y + 13));
    // End: behind the last char of the line, shown there
    t.at(2).k(Key::End);
    assert_eq!(t.st.caret, 10);
    assert_eq!((rect(&t).x, rect(&t).y), (at9.x + 6, at9.y));
    // again: it stays; Home is the start of the same line
    t.k(Key::End);
    assert_eq!(t.st.caret, 10);
    t.k(Key::Home);
    assert_eq!(t.st.caret, 0);
    // Shift+End selects the whole line
    t.shift(Key::End);
    assert_eq!(t.sel(), (0, 10));
    // Down from the end of the first line: the end of the second
    t.at(0).k(Key::End);
    t.k(Key::Down);
    assert_eq!(t.st.caret, 13);
    t.k(Key::Up);
    assert_eq!((t.st.caret, rect(&t).y), (10, at9.y));
    // Left and Right leave the end of the line
    t.k(Key::Left);
    assert_eq!(t.st.caret, 9);
    t.k(Key::Right);
    assert_eq!((t.st.caret, rect(&t).y), (10, at10.y));
    // typed text goes behind the last char
    t.at(0).k(Key::End);
    t.typ("X");
    assert_eq!((t.text.as_str(), t.st.caret), ("abcdefghijXklm", 11));
    // a click behind the line's last char, then a drag to there
    let mut t = T::memo("abcdefghijklm");
    t.ed().mouse_down(at9.x + 20, at9.y + 2, false, 1);
    assert_eq!((t.st.caret, rect(&t).y), (10, at9.y));
    t.ed().mouse_up();
    t.ed().mouse_down(at9.x - 9 * 6, at9.y + 2, false, 1);
    t.ed().mouse_move(at9.x + 20, at9.y + 2);
    assert_eq!(t.sel(), (0, 10));
    assert_eq!(rect(&t).y, at9.y);
    // a click at the start of the second line is the same position shown there
    t.ed().mouse_up();
    t.ed().mouse_down(at10.x, at10.y + 2, false, 1);
    assert_eq!((t.st.caret, rect(&t).y), (10, at10.y));
}

#[test]
fn context_menu_captions_come_from_the_program() {
    // (thread-local: other tests keep the captions of Windows)
    let captions = |st: &EditState| {
        let menu = context_menu("abc", st, &Options::single_line(), false);
        menu.items.iter().filter(|i| !i.separator).map(|i| i.caption.clone()).collect::<Vec<_>>()
    };
    let st = EditState::default();
    assert_eq!(captions(&st)[1..3], ["&Ausschneiden", "&Kopieren"]);
    set_menu_captions(&[(MenuCommand::Cut, "Cu&t"), (MenuCommand::SelectAll, "Select &All")]);
    assert_eq!(
        captions(&st),
        ["&Rückgängig", "Cu&t", "&Kopieren", "E&infügen", "&Löschen", "Select &All"]
    );
    set_menu_captions(&[(MenuCommand::Cut, "Cou&per")]);
    assert_eq!(captions(&st)[1], "Cou&per");
}

/// The Mac's text keys (Cmd arrives as Ctrl, Option as Alt).
#[test]
fn mac_text_keys() {
    let cmd = Mods { ctrl: true, ..Mods::default() };
    let option = Mods { alt: true, ..Mods::default() };
    let mac = |mut t: T| {
        t.opts.mac_keys = true;
        t
    };
    // Option+arrow by word, with Shift selecting
    let mut t = mac(T::memo("one two  three\nfour"));
    t.at(0).key(Key::Right, option);
    assert_eq!(t.st.caret, 4);
    t.key(Key::Right, option);
    assert_eq!(t.st.caret, 9);
    t.key(Key::Left, option);
    assert_eq!(t.st.caret, 4);
    t.key(Key::Right, Mods { shift: true, ..option });
    assert_eq!(t.sel(), (4, 9));
    // Cmd+Left/Right to the start and end of the line, Cmd+Up/Down of the text
    let mut t = mac(T::memo("ab\ncd"));
    t.at(4).key(Key::Left, cmd);
    assert_eq!(t.st.caret, 3);
    t.key(Key::Right, cmd);
    assert_eq!(t.st.caret, 5);
    t.key(Key::Up, cmd);
    assert_eq!(t.st.caret, 0);
    t.key(Key::Down, cmd);
    assert_eq!(t.st.caret, 5);
    t.at(4).key(Key::Left, Mods { shift: true, ..cmd });
    assert_eq!(t.sel(), (4, 3));
    // in a single line Cmd+Left/Right go to its start and end
    let mut t = mac(T::edit("one two"));
    t.at(3).key(Key::Left, cmd);
    assert_eq!(t.st.caret, 0);
    t.key(Key::Right, cmd);
    assert_eq!(t.st.caret, 7);
    // Option+Backspace and Option+Delete delete a word, Cmd+Backspace up to the line start
    t.key(Key::Backspace, option);
    assert_eq!(t.text, "one ");
    let mut t = mac(T::edit("one two"));
    t.at(0).key(Key::Delete, option);
    assert_eq!(t.text, "two");
    let mut t = mac(T::memo("ab\ncd"));
    t.at(5).key(Key::Backspace, cmd);
    assert_eq!(t.text, "ab\n");
    assert_eq!(t.st.caret, 3);
    // a selection goes first
    let mut t = mac(T::edit("one two"));
    t.at(1).shift(Key::Right);
    t.key(Key::Backspace, cmd);
    assert_eq!(t.text, "oe two");
    // Cmd+Z still undoes; Option+Backspace no longer does
    t.key(Key::Char('z'), cmd);
    assert_eq!(t.text, "one two");
    // without the Mac's keys nothing changes
    assert_eq!(mac_text_key(Key::Left, Mods::default()), None);
    assert_eq!(mac_text_key(Key::Home, cmd), None);
    let mut t = T::edit("one two");
    t.at(7).key(Key::Left, cmd);
    assert_eq!(t.st.caret, 4);
}
