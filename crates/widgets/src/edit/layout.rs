//! Laying out a text: lines (wrapped or not), the width of every char, where the caret and
//! a point are; kept between inputs by `LayoutCache`.

use crate::font::Face;

use super::Options;
use super::text::is_blank;

/// The letters whose mean width is the average char width of a font (GDI's
/// `GdiGetCharDimensions`, which dialog units are counted in).
const AVERAGE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Character widths and line height: a `Face`, or fixed widths in tests.
pub trait Measure {
    fn char_width(&self, c: char) -> i32;
    fn line_height(&self) -> i32;

    /// The distance of the tab stops in a multiline text: 8 average char widths, as the
    /// default stops of a Windows edit control (32 dialog units).
    fn tab_stop(&self) -> i32 {
        let w: i32 = AVERAGE.chars().map(|c| self.char_width(c)).sum();
        (8 * ((w / 26 + 1) / 2)).max(1)
    }

    /// Space above and below the glyphs in a line beyond `line_height`.
    fn leading(&self) -> (i32, i32) {
        (0, 0)
    }

    /// What tells this measure from every other one that measures differently, for a
    /// [`LayoutCache`]; `None`: its layouts are not kept.
    fn cache_key(&self) -> Option<(usize, u32)> {
        None
    }
}

impl Measure for Face {
    fn char_width(&self, c: char) -> i32 {
        self.text_width(c.encode_utf8(&mut [0; 4]))
    }

    fn line_height(&self) -> i32 {
        self.height()
    }

    fn leading(&self) -> (i32, i32) {
        Face::leading(self)
    }

    /// The font itself: `Fonts` keeps every font it made, so no other one comes to its place.
    fn cache_key(&self) -> Option<(usize, u32)> {
        Some(match self {
            Face::Outline(f, _) => (std::rc::Rc::as_ptr(f) as usize, 0),
            Face::Bitmap(f, s, _) => (std::rc::Rc::as_ptr(f) as usize, *s),
        })
    }
}

/// One line of the layout: chars `start..end` (without the line break).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    /// Ends at a line break or the end of the text (not wrapped).
    pub hard: bool,
}

/// The layouts of one text, kept between the inputs and the painting: laying out is work for
/// the whole text, and one input asks for the layout several times (the control's geometry,
/// the edit itself, scrolling the caret into view, painting).
///
/// It belongs to one text and one set of options. Whoever changes either calls `clear`;
/// `Editor` does at every change it makes. Measure and wrap width are compared, so two layouts
/// (with and without a scroll bar) stay side by side.
#[derive(Debug, Clone, Default)]
pub struct LayoutCache {
    slots: std::cell::RefCell<Vec<(LayoutKey, std::rc::Rc<Layout>)>>,
}

/// Measure (`Measure::cache_key`), its line height, the wrap width.
type LayoutKey = ((usize, u32), i32, Option<i32>);

impl LayoutCache {
    /// The text or the options changed.
    pub fn clear(&self) {
        self.slots.borrow_mut().clear();
    }

    /// The layout of `text` (see [`Layout::new`]), kept if the measure can be told apart.
    pub fn layout(
        &self,
        text: &str,
        opts: &Options,
        m: &dyn Measure,
        wrap: Option<i32>,
    ) -> std::rc::Rc<Layout> {
        let Some(measure) = m.cache_key() else {
            return std::rc::Rc::new(Layout::new(text, opts, m, wrap));
        };
        let key = (measure, m.line_height(), wrap);
        let mut slots = self.slots.borrow_mut();
        if let Some((_, lay)) = slots.iter().find(|(k, _)| *k == key) {
            return lay.clone();
        }
        let lay = std::rc::Rc::new(Layout::new(text, opts, m, wrap));
        if slots.len() >= 2 {
            slots.remove(0);
        }
        slots.push((key, lay.clone()));
        lay
    }
}

// Counts the layouts made in this thread (tests of how often a control lays out its text).
#[cfg(test)]
thread_local! {
    pub(crate) static LAYOUTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The text laid out in lines, with the char widths (of the masked text for passwords).
#[derive(Debug, Clone)]
pub struct Layout {
    /// The chars as shown.
    pub chars: Vec<char>,
    pub widths: Vec<i32>,
    pub lines: Vec<Line>,
    pub line_height: i32,
    /// Width of the longest line; not more than the width wrapped at, over which only blanks
    /// hang.
    pub max_width: i32,
    /// The width wrapped at.
    wrap: Option<i32>,
}

impl Layout {
    /// Lays out `text`; `wrap` is the width to wrap at.
    pub fn new(text: &str, opts: &Options, m: &dyn Measure, wrap: Option<i32>) -> Layout {
        #[cfg(test)]
        LAYOUTS.with(|n| n.set(n.get() + 1));
        let chars: Vec<char> = match opts.password {
            Some(p) => text.chars().map(|_| p).collect(),
            None => text.chars().collect(),
        };
        let widths: Vec<i32> =
            chars.iter().map(|&c| if c == '\n' { 0 } else { m.char_width(c) }).collect();
        let mut lay = Layout {
            chars,
            widths,
            lines: Vec::new(),
            line_height: m.line_height().max(1),
            max_width: 0,
            wrap: wrap.filter(|_| opts.multiline),
        };
        if !opts.multiline {
            lay.lines.push(Line { start: 0, end: lay.chars.len(), hard: true });
        } else {
            let stop = m.tab_stop().max(1);
            let mut start = 0;
            loop {
                let end = lay.chars[start..]
                    .iter()
                    .position(|&c| c == '\n')
                    .map_or(lay.chars.len(), |i| start + i);
                match wrap {
                    Some(w) => lay.wrap(start, end, w, stop),
                    None => {
                        lay.place_tabs(start, end, stop);
                        lay.lines.push(Line { start, end, hard: true });
                    }
                }
                if end == lay.chars.len() {
                    break;
                }
                start = end + 1;
            }
        }
        let longest = lay.lines.iter().map(|l| lay.widths[l.start..l.end].iter().sum()).max();
        lay.max_width = lay.within(longest.unwrap_or(0));
        lay
    }

    /// `x`, at most the width wrapped at.
    fn within(&self, x: i32) -> i32 {
        self.wrap.map_or(x, |w| x.min(w))
    }

    /// Gives the tabs of the line `s..e` their widths: each reaches to the next tab stop.
    fn place_tabs(&mut self, s: usize, e: usize, stop: i32) {
        let mut x = 0;
        for k in s..e {
            if self.chars[k] == '\t' {
                self.widths[k] = stop - x % stop;
            }
            x += self.widths[k];
        }
    }

    /// Greedy word wrap of the paragraph `s..e`, as `form::wrap`: lines break after spaces and
    /// tabs, which may hang over the edge; a word longer than a line breaks between chars
    /// (Windows). A tab reaches to the next tab stop of its line.
    fn wrap(&mut self, s: usize, e: usize, width: i32, stop: i32) {
        let mut ls = s;
        loop {
            let (mut acc, mut k, mut brk) = (0, ls, None);
            while k < e {
                if self.chars[k] == '\t' {
                    self.widths[k] = stop - acc % stop;
                }
                if is_blank(self.chars[k]) {
                    acc += self.widths[k];
                    k += 1;
                    brk = Some(k);
                    continue;
                }
                if acc + self.widths[k] > width {
                    break;
                }
                acc += self.widths[k];
                k += 1;
            }
            if k == e {
                self.lines.push(Line { start: ls, end: e, hard: true });
                return;
            }
            let next = brk.unwrap_or(k.max(ls + 1));
            self.lines.push(Line { start: ls, end: next, hard: false });
            ls = next;
        }
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }

    /// The line the caret at `i` is shown in.
    pub fn line_of(&self, i: usize) -> usize {
        self.lines.partition_point(|l| l.start <= i).saturating_sub(1)
    }

    /// The x of position `i` relative to the start of its line.
    #[cfg(test)]
    pub fn x_of(&self, i: usize) -> i32 {
        let l = self.lines[self.line_of(i)];
        self.widths[l.start..i.min(l.end)].iter().sum()
    }

    /// The last caret position in a line: before the trailing blank of a wrapped line, whose
    /// end is the start of the next line; behind the last char of a line wrapped inside a
    /// word (see [`Layout::wraps_at`]).
    pub fn line_end(&self, line: usize) -> usize {
        let l = self.lines[line];
        if l.hard || l.end == l.start || !is_blank(self.chars[l.end - 1]) {
            l.end
        } else {
            l.end - 1
        }
    }

    /// Whether `pos` is the end of `line` where it is wrapped inside a word: the same position
    /// is the start of the next line, and the caret needs to know which of the two it is at.
    pub fn wraps_at(&self, line: usize, pos: usize) -> bool {
        let l = self.lines[line];
        !l.hard && pos == l.end && l.end > l.start && !is_blank(self.chars[l.end - 1])
    }

    /// The line the caret at `i` is shown in; `after_wrap`: at the end of the line before, if
    /// that is wrapped inside a word ([`crate::edit::EditState::caret_after_wrap`]).
    pub fn caret_line(&self, i: usize, after_wrap: bool) -> usize {
        let line = self.line_of(i);
        if after_wrap && line > 0 && self.wraps_at(line - 1, i) { line - 1 } else { line }
    }

    /// The x of the caret at `i` relative to the start of its line ([`Layout::caret_line`]).
    /// Behind blanks that hang over the edge of a wrapped line it stays at the edge, as in
    /// Windows: a wrapped text does not scroll sideways.
    pub fn caret_x(&self, i: usize, after_wrap: bool) -> i32 {
        let l = self.lines[self.caret_line(i, after_wrap)];
        self.within(self.widths[l.start..i.min(l.end)].iter().sum())
    }

    /// The char boundary in `line` nearest to `x` (relative to the line start).
    pub fn hit(&self, line: usize, x: i32) -> usize {
        let l = self.lines[line];
        let end = self.line_end(line);
        let mut acc = 0;
        for (i, &w) in self.widths[l.start..end].iter().enumerate() {
            if x < acc + (w + 1) / 2 {
                return l.start + i;
            }
            acc += w;
        }
        end
    }

    /// The chars of a line as shown.
    #[cfg(test)]
    pub fn line_text(&self, line: usize) -> String {
        let l = self.lines[line];
        self.chars[l.start..l.end].iter().collect()
    }
}
