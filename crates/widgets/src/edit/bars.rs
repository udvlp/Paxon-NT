//! The scroll bars of a memo: where they and the text go in the control, their ranges, the
//! mouse on them and painting them. The text keeps clear of the bars: it wraps and scrolls in
//! the area that is left.

use crate::bitmap::{Bitmap, Rect};
use crate::scrollbar::{self, Range, Scroll, ScrollBar};
use crate::widget::{self, ScrollBars};
use portable::time::Instant;

use super::view::{Frame, frame, wrap_width};
use super::{EditState, Editor, Layout, Measure, Options};

/// Where an edit's text and a memo's scroll bars go in the control's rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    /// The edit area for [`Editor`] and [`super::paint`]: what `theme::edit` returns, less the
    /// bars.
    pub area: Rect,
    pub vbar: Option<Rect>,
    pub hbar: Option<Rect>,
    /// The square between two bars.
    pub corner: Option<Rect>,
}

impl Areas {
    /// The areas of the edit `e` in its control rectangle `r`. A memo's bars lie inside its
    /// two-pixel border; with `hide_scroll_bars` a bar is there only while the text does not
    /// fit without it. Formatted text (`rich_text`) has no bars.
    pub fn of(r: Rect, e: &widget::Edit, m: &dyn Measure) -> Areas {
        let (has_v, has_h) = match e.scroll_bars {
            // formatted text is painted without bars (`rtf::paint`)
            _ if !e.multiline || e.rich_text.is_some() => (false, false),
            ScrollBars::None => (false, false),
            ScrollBars::Vertical => (true, false),
            ScrollBars::Horizontal => (false, true),
            ScrollBars::Both => (true, true),
        };
        if !has_v && !has_h {
            return Areas { area: r.inflate(-2, -1), vbar: None, hbar: None, corner: None };
        }
        let inner = r.inflate(-2, -2);
        let with = |v: bool, h: bool| {
            let (text, vbar, hbar, corner) = scrollbar::split(inner, v, h);
            // the text's clip is the rectangle left by the bars (see `view::frame`)
            Areas { area: text.inflate(0, 1), vbar, hbar, corner }
        };
        if !e.hide_scroll_bars {
            return with(has_v, has_h);
        }
        // A bar takes room from the text, which may then need the other bar too.
        let opts = Options::of(e);
        let (mut v, mut h) = (false, false);
        for _ in 0..2 {
            let a = with(v, h);
            let lay = Layout::new(&e.text, &opts, m, wrap_width(a.area, &opts));
            let f = frame(a.area, &opts, m.line_height().max(1));
            v |= has_v && lay.lines.len() > f.rows;
            h |= has_h && lay.max_width > f.view_w;
        }
        with(v, h)
    }

    /// The bar along `vertical`, if shown.
    fn bar(&self, vertical: bool) -> Option<Rect> {
        if vertical { self.vbar } else { self.hbar }
    }

    /// Whether (`x`, `y`) is on a bar or the corner between them.
    pub fn on_bars(&self, x: i32, y: i32) -> bool {
        [self.vbar, self.hbar, self.corner].into_iter().flatten().any(|b| b.contains(x, y))
    }
}

/// The range of the bar along `vertical`: lines of the layout, the first visible at `top`;
/// or pixels of the longest line, `view_w` of them visible from `scroll_x`.
fn range(lay: &Layout, f: &Frame, st: &EditState, vertical: bool) -> Range {
    if vertical {
        Range::lines(lay.lines.len(), f.rows, st.top.min(lay.lines.len().saturating_sub(1)))
    } else {
        let x = st.scroll_x.min(lay.max_width - f.view_w).max(0);
        Range::new(0, lay.max_width - 1, f.view_w, x)
    }
}

fn bar_mut(st: &mut EditState, vertical: bool) -> &mut ScrollBar {
    if vertical { &mut st.vbar } else { &mut st.hbar }
}

impl Editor<'_> {
    /// The range of the bar along `vertical`.
    pub fn bar_range(&self, vertical: bool) -> Range {
        range(&self.layout(), &self.frame(), self.state, vertical)
    }

    /// Scrolls as the bar along `vertical` asks: by lines and pages of lines, or sideways by
    /// the width of an average char and a third of the width (as the Windows EDIT control).
    /// Returns whether the view moved.
    pub fn bar_scroll(&mut self, s: Scroll, vertical: bool) -> bool {
        let range = self.bar_range(vertical);
        let f = self.frame();
        let pos = if vertical {
            s.apply(&range, f.rows as i32)
        } else {
            let char_w = self.measure.char_width('x').max(1);
            let page = (f.view_w / 3 / char_w).max(1) * char_w;
            let pos = match s {
                Scroll::LineUp => range.pos - char_w,
                Scroll::LineDown => range.pos + char_w,
                Scroll::PageUp => range.pos - page,
                Scroll::PageDown => range.pos + page,
                Scroll::Track(p) => p,
            };
            range.clamp(pos)
        };
        let pos = pos.max(0);
        if vertical {
            self.state.top = pos as usize;
        } else {
            self.state.scroll_x = pos;
        }
        pos != range.pos
    }

    /// The left button went down at (`x`, `y`): on a bar it presses the part there and takes
    /// the first step; on the corner nothing happens. `None` off the bars (the text's turn).
    pub fn bars_mouse_down(&mut self, a: &Areas, x: i32, y: i32) -> Option<bool> {
        for vertical in [true, false] {
            let Some(r) = a.bar(vertical).filter(|r| r.contains(x, y)) else { continue };
            let range = self.bar_range(vertical);
            let out = bar_mut(self.state, vertical).mouse_down(r, vertical, &range, x, y);
            let moved = out.scroll.is_some_and(|s| self.bar_scroll(s, vertical));
            return Some(out.repaint || moved);
        }
        a.corner.filter(|c| c.contains(x, y)).map(|_| false)
    }

    /// The mouse moved to (`x`, `y`): the bars follow it (hot part, dragged thumb). Returns
    /// whether to repaint and whether a bar has the mouse captured (then the text does not
    /// see the move).
    pub fn bars_mouse_move(&mut self, a: &Areas, x: i32, y: i32) -> (bool, bool) {
        let mut repaint = false;
        let mut captured = false;
        for vertical in [true, false] {
            let Some(r) = a.bar(vertical) else { continue };
            let range = self.bar_range(vertical);
            let out = bar_mut(self.state, vertical).mouse_move(r, vertical, &range, x, y);
            repaint |= out.repaint || out.scroll.is_some_and(|s| self.bar_scroll(s, vertical));
            captured |= bar_mut(self.state, vertical).captured();
        }
        (repaint, captured)
    }

    /// The left button went up: a pressed bar lets go. Returns whether to repaint.
    pub fn bars_mouse_up(&mut self) -> bool {
        let v = self.state.vbar.mouse_up();
        self.state.hbar.mouse_up() | v
    }

    /// The left button is held on a bar at (`x`, `y`): it repeats its step. Returns whether
    /// the view moved.
    pub fn bars_repeat(&mut self, now: Instant, a: &Areas, x: i32, y: i32) -> bool {
        for vertical in [true, false] {
            let Some(r) = a.bar(vertical) else { continue };
            let range = self.bar_range(vertical);
            if let Some(s) = bar_mut(self.state, vertical).repeat(now, r, vertical, &range, x, y) {
                return self.bar_scroll(s, vertical);
            }
        }
        false
    }
}

impl EditState {
    /// A memo's bars hold the mouse (the left button went down on one).
    pub fn bars_captured(&self) -> bool {
        self.vbar.captured() || self.hbar.captured()
    }

    /// The mouse left the control: the bars lose their hot part. Returns whether to repaint.
    pub fn bars_mouse_leave(&mut self) -> bool {
        let v = self.vbar.mouse_leave();
        self.hbar.mouse_leave() | v
    }
}

/// Paints the bars of `a` for `text` in the state `st`.
pub fn paint_bars(
    bmp: &mut Bitmap,
    a: &Areas,
    text: &str,
    st: &EditState,
    opts: &Options,
    m: &dyn Measure,
    enabled: bool,
) {
    if a.vbar.is_none() && a.hbar.is_none() {
        return;
    }
    let lay = Layout::new(text, opts, m, wrap_width(a.area, opts));
    let f = frame(a.area, opts, lay.line_height.max(1));
    for (vertical, bar, state) in [(true, a.vbar, &st.vbar), (false, a.hbar, &st.hbar)] {
        if let Some(r) = bar {
            scrollbar::paint(bmp, r, vertical, &range(&lay, &f, st, vertical), state, enabled);
        }
    }
    if let Some(c) = a.corner {
        scrollbar::paint_corner(bmp, c);
    }
}
