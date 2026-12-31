//! Painting text, selection, caret and an IME composition.

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::font::Face;

use super::text::byte_at;
use super::view::{Frame, frame, wrap_width};
use super::{EditState, Editor, Layout, Measure, Options};

/// How to paint: text colour (`theme::text_color`), focus, and the caret's blink phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub fg: Rgb,
    pub focused: bool,
    pub caret_visible: bool,
}

/// Paints text, selection and caret into `area` (from `theme::edit`). Without focus, selection
/// and scrolling this is the same as `theme::edit_text` (single line) and `form.rs` paint_lines.
pub fn paint(
    bmp: &mut Bitmap,
    face: &Face,
    area: Rect,
    text: &str,
    st: &EditState,
    opts: &Options,
    look: Look,
) {
    if look.focused
        && opts.password.is_none()
        && let Some(Preedited { mut text, mut state, range, caret_shown }) = with_preedit(text, st)
    {
        // The composition is painted as if typed at the caret, scrolled into view and
        // underlined.
        Editor { text: &mut text, state: &mut state, opts, measure: face, area, cache: None }
            .scroll_to_caret();
        let lay = Layout::new(&text, opts, face, wrap_width(area, opts));
        let look = Look { caret_visible: look.caret_visible && caret_shown, ..look };
        paint_layout(bmp, face, area, &lay, &state, opts, look);
        let f = frame(area, opts, lay.line_height);
        let top = if opts.multiline { state.top.min(lay.lines.len() - 1) } else { 0 };
        underline(bmp, &lay, f.clip, f.x0 - state.scroll_x, f.y0, top, range, look.fg);
        return;
    }
    let lay = Layout::new(text, opts, face, wrap_width(area, opts));
    paint_layout(bmp, face, area, &lay, st, opts, look);
}

/// An IME composition shown as if typed at the caret.
#[derive(Debug, Clone)]
pub struct Preedited {
    /// The text with the composition in it.
    pub text: String,
    /// The state for `text`: no composition, the caret at the IME's cursor in it.
    pub state: EditState,
    /// The chars of the composition in `text`.
    pub range: (usize, usize),
    /// Whether the IME shows a cursor (otherwise the caret is hidden).
    pub caret_shown: bool,
}

/// `text` and `st` with the composition of `st` typed at the caret; `None` without one.
pub fn with_preedit(text: &str, st: &EditState) -> Option<Preedited> {
    let pre = st.preedit.as_ref().filter(|p| !p.text.is_empty())?;
    let caret = st.caret.min(text.chars().count());
    let mut shown = text.to_string();
    shown.insert_str(byte_at(text, caret), &pre.text);
    let n = pre.text.chars().count();
    let mut state = st.clone();
    state.preedit = None;
    state.caret = caret + pre.cursor.unwrap_or(n).min(n);
    state.anchor = state.caret;
    Some(Preedited {
        text: shown,
        state,
        range: (caret, caret + n),
        caret_shown: pre.cursor.is_some(),
    })
}

/// Underlines chars `range` of a layout whose first visible line `top` starts at (`x`, `y`),
/// within `clip` (an IME composition).
#[allow(clippy::too_many_arguments)]
pub(crate) fn underline(
    bmp: &mut Bitmap,
    lay: &Layout,
    clip: Rect,
    x: i32,
    y: i32,
    top: usize,
    range: (usize, usize),
    c: Rgb,
) {
    let lh = lay.line_height;
    bmp.with_clip(clip, |b| {
        for (row, li) in (top..lay.lines.len()).enumerate() {
            let l = lay.lines[li];
            let (s0, s1) = (range.0.max(l.start), range.1.min(l.end));
            if s0 >= s1 {
                continue;
            }
            let x0 = x + lay.widths[l.start..s0].iter().sum::<i32>();
            let x1 = x0 + lay.widths[s0..s1].iter().sum::<i32>();
            b.hline(x0 - clip.x, x1 - clip.x, y - clip.y + row as i32 * lh + lh - 1, c);
        }
    });
}

/// The caret's rectangle in the coordinates of `area` (where the IME puts its candidate
/// window).
pub fn caret_rect(text: &str, st: &EditState, opts: &Options, m: &dyn Measure, area: Rect) -> Rect {
    let at = text_at(text, st, opts, m, area);
    let lay = &at.layout;
    let caret = st.caret.min(lay.len());
    let after_wrap = st.caret_after_wrap();
    let row = lay.caret_line(caret, after_wrap) as i32;
    let x = at.x + lay.caret_x(caret, after_wrap);
    Rect::new(x, at.y + row * lay.line_height, 1, lay.line_height)
}

/// A text laid out where it is shown: the top left corner of its first line, which is above or
/// left of the control when the text is scrolled.
#[derive(Debug, Clone)]
pub struct TextAt {
    pub layout: std::rc::Rc<Layout>,
    pub x: i32,
    pub y: i32,
}

/// Where the text of an edit is, in the coordinates of `area`.
pub fn text_at(text: &str, st: &EditState, opts: &Options, m: &dyn Measure, area: Rect) -> TextAt {
    let lay = Layout::new(text, opts, m, wrap_width(area, opts));
    let f = frame(area, opts, lay.line_height);
    let top = if opts.multiline { st.top.min(lay.lines.len() - 1) } else { 0 };
    let x = f.x0 - shown_scroll_x(st, &lay, &f);
    TextAt { x, y: f.y0 - top as i32 * lay.line_height, layout: std::rc::Rc::new(lay) }
}

/// `scroll_x` kept within the text: a text set by the program may be shorter than the one the
/// position was for.
fn shown_scroll_x(st: &EditState, lay: &Layout, f: &Frame) -> i32 {
    st.scroll_x.min(lay.max_width - f.view_w).max(0)
}

/// `paint` with a layout already made.
pub fn paint_layout(
    bmp: &mut Bitmap,
    face: &Face,
    area: Rect,
    lay: &Layout,
    st: &EditState,
    opts: &Options,
    look: Look,
) {
    let f = frame(area, opts, lay.line_height);
    let (sa, sb) = st.selection();
    let show_sel = sa != sb && (look.focused || !opts.hide_selection);
    let at = Origin {
        clip: f.clip,
        x: f.x0 - shown_scroll_x(st, lay, &f),
        y: f.y0,
        top: if opts.multiline { st.top.min(lay.lines.len() - 1) } else { 0 },
    };
    let style = Style {
        color_at: &|_| look.fg,
        text_dy: 0,
        selection: show_sel.then_some((sa, sb)),
        caret: (look.focused && look.caret_visible).then(|| (st.caret, st.caret_after_wrap())),
    };
    paint_text(bmp, face, lay, at, &style);
}

/// Where `paint_text` puts a layout: its first visible line `top` starts at (`x`, `y`) and it
/// is clipped to `clip`.
#[derive(Debug, Clone, Copy)]
pub struct Origin {
    pub clip: Rect,
    pub x: i32,
    pub y: i32,
    pub top: usize,
}

/// What `paint_text` paints besides the text.
pub struct Style<'a> {
    /// The colour of the char at an index (runs of one colour are drawn together).
    pub color_at: &'a dyn Fn(usize) -> Rgb,
    /// How far below the top of its line a line's text is drawn (the input line's leading).
    pub text_dy: i32,
    /// The selection to highlight, if shown.
    pub selection: Option<(usize, usize)>,
    /// The caret to draw: its index and whether it stands after a wrap.
    pub caret: Option<(usize, bool)>,
}

/// Draws `chars` from `x`. At a scale other than 100 % each character stands where the
/// layout's (logical) widths put it, as under GDI scaling: drawn in one piece, the scaled font's
/// advances would carry the text away from the caret, the selection and the mouse.
/// Tabs are drawn as room up to their tab stop, no glyph.
fn draw_run(b: &mut Bitmap, face: &Face, x: i32, y: i32, chars: &[char], widths: &[i32], c: Rgb) {
    if let Some(t) = chars.iter().position(|&ch| ch == '\t') {
        draw_run(b, face, x, y, &chars[..t], &widths[..t], c);
        let after = x + widths[..=t].iter().sum::<i32>();
        draw_run(b, face, after, y, &chars[t + 1..], &widths[t + 1..], c);
        return;
    }
    if chars.is_empty() {
        return;
    }
    if b.scale().is_one() {
        let s: String = chars.iter().collect();
        face.draw(b, x, y, &s, c);
        return;
    }
    let mut cx = x;
    for (ch, w) in chars.iter().zip(widths) {
        face.draw(b, cx, y, ch.encode_utf8(&mut [0; 4]), c);
        cx += w;
    }
}

/// Paints the visible lines of `lay` with their colours, the selection and the caret.
pub fn paint_text(bmp: &mut Bitmap, face: &Face, lay: &Layout, at: Origin, style: &Style<'_>) {
    let lh = lay.line_height;
    // Positions relative to the clip rectangle.
    let x = at.x - at.clip.x;
    let y0 = at.y - at.clip.y;
    let dy = style.text_dy;
    bmp.with_clip(at.clip, |b| {
        for (row, li) in (at.top..lay.lines.len()).enumerate() {
            let y = y0 + row as i32 * lh;
            if y >= at.clip.h {
                break;
            }
            let l = lay.lines[li];
            // Runs of one colour.
            let mut i = l.start;
            let mut cx = x;
            while i < l.end {
                let c = (style.color_at)(i);
                let j = (i..l.end).find(|&j| (style.color_at)(j) != c).unwrap_or(l.end);
                draw_run(b, face, cx, y + dy, &lay.chars[i..j], &lay.widths[i..j], c);
                cx += lay.widths[i..j].iter().sum::<i32>();
                i = j;
            }
            if let Some((sa, sb)) = style.selection {
                let (s0, s1) = (sa.max(l.start), sb.min(l.end));
                if s0 < s1 {
                    let x0 = x + lay.widths[l.start..s0].iter().sum::<i32>();
                    let x1 = x0 + lay.widths[s0..s1].iter().sum::<i32>();
                    let r = Rect::new(x0, y, x1 - x0, lh);
                    b.fill_rect(r, color::HIGHLIGHT);
                    let (chars, widths) = (&lay.chars[l.start..l.end], &lay.widths[l.start..l.end]);
                    b.with_clip(r, |c| {
                        draw_run(c, face, x - x0, dy, chars, widths, color::HIGHLIGHT_TEXT)
                    });
                }
            }
        }
        if let Some((caret, after_wrap)) = style.caret {
            let caret = caret.min(lay.len());
            let li = lay.caret_line(caret, after_wrap);
            if li >= at.top {
                let y = y0 + (li - at.top) as i32 * lh;
                let cx = x + lay.caret_x(caret, after_wrap);
                b.fill_rect(Rect::new(cx, y, 1, lh), color::WINDOW_TEXT);
            }
        }
    });
}
