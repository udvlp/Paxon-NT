//! Where the text goes inside a control's edit area.

use crate::bitmap::Rect;
use crate::scrollbar::{self, Range};

use super::Options;

/// The edit area of a control of size `w` × `h`: what `theme::edit` returns for it, without
/// painting (for mouse input).
pub fn text_area(w: i32, h: i32) -> Rect {
    Rect::new(0, 0, w, h).inflate(-2, -1)
}

/// Where the text goes inside the edit area.
pub(super) struct Frame {
    /// The clip rectangle of the text.
    pub(super) clip: Rect,
    /// Top left of the first line at scroll position 0, in the area's coordinates.
    pub(super) x0: i32,
    pub(super) y0: i32,
    /// Width the caret may move in without scrolling.
    pub(super) view_w: i32,
    /// Lines that fit completely.
    pub(super) rows: usize,
}

pub(super) fn frame(area: Rect, opts: &Options, lh: i32) -> Frame {
    if opts.multiline {
        // As form.rs paint_lines: one pixel off the area at top and bottom, text at x 1.
        let clip = area.inflate(0, -1);
        Frame {
            clip,
            x0: clip.x + 1,
            y0: clip.y,
            view_w: (clip.w - 2).max(1),
            rows: (clip.h / lh).max(1) as usize,
        }
    } else {
        // As theme::edit_text: vertically centred, text at x 1.
        Frame {
            clip: area,
            x0: area.x + 1,
            y0: area.y + (area.h - lh) / 2,
            view_w: (area.w - 2).max(1),
            rows: 1,
        }
    }
}

/// Where text and a vertical scroll bar go in a client rectangle without border (the input
/// line's RichEdit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// The text's clip rectangle.
    pub text: Rect,
    pub bar: Option<Rect>,
    /// The area for `Editor`: its memo frame is `text`, the text starting at x 1.
    pub area: Rect,
    /// Lines that fit completely.
    pub rows: usize,
}

impl Geometry {
    /// The geometry in `r` for lines `line_height` high. The scroll bar is shown if
    /// `always_bar`, or else if the text does not fit the geometry without it (`fits`).
    pub fn new(
        r: Rect,
        line_height: i32,
        always_bar: bool,
        fits: impl FnOnce(&Geometry) -> bool,
    ) -> Geometry {
        let rows = (r.h / line_height.max(1)).max(1) as usize;
        let at = |w: i32| Geometry {
            text: Rect::new(r.x, r.y, w, r.h),
            bar: None,
            area: Rect::new(r.x, r.y - 1, w, r.h + 2),
            rows,
        };
        let full = at(r.w);
        if !always_bar && fits(&full) {
            return full;
        }
        let w = (r.w - scrollbar::SIZE).max(0);
        Geometry { bar: Some(Rect::new(r.x + w, r.y, r.w - w, r.h)), ..at(w) }
    }

    /// The scroll bar's range for `lines` lines, the first visible being `top`.
    pub fn range(&self, lines: usize, top: usize) -> Range {
        Range::lines(lines, self.rows, top)
    }
}

pub(super) fn wrap_width(area: Rect, opts: &Options) -> Option<i32> {
    (opts.multiline && opts.word_wrap).then(|| (area.w - 2).max(1))
}
