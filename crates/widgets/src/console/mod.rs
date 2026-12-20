//! Paxon's terminal console: a ring of text lines with a colour per character, painted with a
//! gutter on the left and a vertical scroll bar.
//!
//! The buffer keeps `rows` lines (the history); the window shows the last of
//! them unless scrolled back. Text can be selected with the mouse in character cells across
//! lines and copied as a string.

use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::Instant;

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::edit::Clipboard;
use crate::font::Face;
use crate::input::{Event, Key, Mods, MouseButton, Source};
use crate::scrollbar::{self, Range, Scroll, ScrollBar};
use crate::vector::VectorImages;

#[cfg(test)]
pub(crate) mod tests;

/// The text colours 0–15.
pub const PALETTE: [Rgb; 16] = [
    Rgb::hex(0x7F0000),
    Rgb::hex(0x9F0000),
    Rgb::hex(0xBF0000),
    Rgb::hex(0xDF0000),
    Rgb::hex(0xFF0000),
    Rgb::hex(0x007F00),
    Rgb::hex(0x009F00),
    Rgb::hex(0x00BF00),
    Rgb::hex(0x006F6F),
    Rgb::hex(0x5F5F5F),
    Rgb::hex(0x00007F),
    Rgb::hex(0x00009F),
    Rgb::hex(0x0000BF),
    Rgb::hex(0x0000DF),
    Rgb::hex(0x0000FF),
    Rgb::hex(0x000000),
];

/// Width of the gutter.
pub const GUTTER: i32 = 14;

/// Width of an image of the gutter.
const GUTTER_IMAGE_WIDTH: i32 = 8;

/// The images of the gutter (`resources/images/Console`, by the number their name begins
/// with): 1 a line marked for erasing, 3 for reading, 4 a line of a mailbox list, 5 and 6 the
/// status lines of a connection made and ended. Drawn for the display scale.
fn gutter_images() -> &'static Option<VectorImages> {
    static IMAGES: OnceLock<Option<VectorImages>> = OnceLock::new();
    IMAGES.get_or_init(|| {
        let sources: [&[u8]; 7] = [
            b"",
            include_bytes!("../../../../resources/images/Console/01-erase.svg"),
            b"",
            include_bytes!("../../../../resources/images/Console/03-read.svg"),
            include_bytes!("../../../../resources/images/Console/04-list.svg"),
            include_bytes!("../../../../resources/images/Console/05-connected.svg"),
            include_bytes!("../../../../resources/images/Console/06-disconnected.svg"),
        ];
        VectorImages::new(GUTTER_IMAGE_WIDTH, GUTTER_IMAGE_HEIGHT, &sources)
    })
}

/// Height of an image of the gutter.
const GUTTER_IMAGE_HEIGHT: i32 = 9;

/// What a line carries besides its text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineHeader {
    /// The number of the line, counting all lines written; 0 for the lines of a new buffer.
    pub abs_no: u32,
    /// 1: a line of a mailbox's message list; 0 for other lines.
    pub line_type: u8,
    /// The image shown in the gutter; 0 for none.
    pub image: u8,
    /// The line goes on from the line before it: the text was wrapped at its end.
    pub wrapped: bool,
    /// When text was last written to the line, in seconds since 1970 (UTC); 0 for
    /// none.
    pub time: i64,
}

/// The current time in seconds since 1970 (UTC), as the lines are stamped.
pub fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Width of the vertical scroll bar of Windows 11 at 96 dpi (measured).
pub const SCROLLBAR: i32 = scrollbar::SIZE;

/// Lines the view moves when the mouse selects above or below it.
const SELECT_SCROLL: i32 = 3;
/// Wrapped lines before and after a line in which its web addresses are looked for.
const LINK_LINES: usize = 8;
/// How far the mouse pressed on the selection moves (in x or y) before the text is dragged.
const DRAG_DISTANCE: i32 = 8;

/// A selection in buffer cells: from (`left`, `top`) to (`right`, `bottom`), both ends
/// included; lines count from the oldest kept line. `bottom` may be `rows` (with `right` 0):
/// selected to the end of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// What a console looks for (Edit › Find): its matches get a background; matches go on over
/// lines wrapped at the line end.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub text: String,
    pub match_case: bool,
}

impl Search {
    /// The text as it is compared: one character for each (lower case unless the case
    /// matters).
    fn needle(&self) -> Vec<char> {
        self.text.chars().map(|c| fold(c, self.match_case)).collect()
    }
}

/// A character as a search compares it.
fn fold(c: char, match_case: bool) -> char {
    if match_case { c } else { c.to_lowercase().next().unwrap_or(c) }
}

/// Where `needle` occurs in `hay`, without overlapping: the start of each.
fn occurrences(hay: &[char], needle: &[char]) -> Vec<usize> {
    let mut out = Vec::new();
    if needle.is_empty() || needle.len() > hay.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        if hay[i..i + needle.len()] == *needle {
            out.push(i);
            i += needle.len();
        } else {
            i += 1;
        }
    }
    out
}

/// The background and text colour of the matches of a search (drawn as they are, also in
/// the dark look).
const MATCH_BACKGROUND: Rgb = Rgb::hex(0xFFE45C);
const MATCH_TEXT: Rgb = Rgb::hex(0x000000);

impl Selection {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (y > self.top || (y == self.top && x >= self.left))
            && (y < self.bottom || (y == self.bottom && x <= self.right))
    }
}

/// The text of a console: `rows` lines, the cursor always on the last one; writing a line
/// break scrolls everything up by one line.
#[derive(Debug, Clone)]
pub struct Buffer {
    pub cols: usize,
    pub rows: usize,
    lines: VecDeque<Vec<(char, u8)>>,
    cursor_x: usize,
    /// Colour index for text written next.
    pub text_color: u8,
    /// The text colours (`PALETTE` until the program sets its own).
    pub palette: [Rgb; 16],
    /// Lines the view is scrolled back from the end; 0 follows new text.
    back: usize,
    selection: Option<Selection>,
    /// Where the mouse started selecting, as (column, line).
    anchor: Option<(i32, i32)>,
    /// The left button went down in the text, not on the selection: moving selects.
    selecting: bool,
    /// The left button went down on the selection, at this point (`DragStartingPoint`).
    on_selection: Option<(i32, i32)>,
    /// The vertical scroll bar.
    pub bar: ScrollBar,
    /// Wheel movement not yet scrolled.
    wheel_rest: i32,
    /// The text caret as (column, line), moved by the keyboard and the mouse; `None` until then
    /// (it then starts on the last visible line).
    caret: Option<(i32, i32)>,
    /// The header of each line, in the order of `lines`.
    heads: VecDeque<LineHeader>,
    /// The number of the last line begun.
    last_abs_no: u32,
    /// The web address the left button went down on (a single click).
    link_press: Option<String>,
    /// What the console looks for; its matches get a background.
    search: Option<Search>,
    /// Changes with every change of the text or the line headers (see [`Buffer::stamp`]).
    stamp: u64,
    /// Line feeds since the buffer was made or loaded ([`Buffer::scrolled`]).
    scrolled: u64,
    /// The lines changed since `take_changes`, as `scrolled` + index at the time; or all.
    changed: std::collections::BTreeSet<u64>,
    changed_all: bool,
}

/// The hints the program shows over its consoles (`widget::Console::hints`).
pub trait Hints {
    /// The hint over the gutter for a line written at `time` (see `LineHeader::time`).
    fn gutter(&self, time: i64) -> String;
    /// The hint over the text for the word under the mouse (letters, digits and `-`, as a
    /// callsign); `None`: no hint.
    fn word(&self, word: &str) -> Option<String>;
}

/// The program's [`Hints`], as the interaction of a form keeps them.
#[derive(Clone)]
pub struct HintSource(pub std::rc::Rc<dyn Hints>);

impl std::fmt::Debug for HintSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HintSource")
    }
}

/// What a mouse action in the console asks of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A click in the gutter, on this line.
    GutterClick(i32),
    /// A click on a web address: it is to be opened.
    OpenLink(String),
    /// The selected text is dragged out of the console (an OLE drag).
    DragText(String),
}

/// The answer of the console to a mouse move or release.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Response {
    pub repaint: bool,
    pub action: Option<Action>,
}

impl Response {
    /// The event of the program this answer of the console `source` makes; `None` if it
    /// neither asks for one nor repaints.
    pub fn events(self, source: Source) -> Option<Vec<Event>> {
        match self.action {
            Some(Action::GutterClick(line)) => Some(vec![Event::GutterClick(source, line)]),
            Some(Action::OpenLink(url)) => Some(vec![Event::OpenLink(source, url)]),
            Some(Action::DragText(text)) => Some(vec![Event::DragText(source, text)]),
            None => self.repaint.then(Vec::new),
        }
    }
}

/// What [`Buffer::take_changes`] returns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Every line (and the position in the ring) has changed.
    pub all: bool,
    /// The lines changed otherwise, by their index.
    pub lines: Vec<usize>,
}

/// The stamps of all buffers: a new buffer never has the stamp of an old one.
static STAMPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_stamp() -> u64 {
    STAMPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The start of a saved buffer ([`Buffer::save`]).
const SAVE_MAGIC: &[u8; 5] = b"PXCB1";

/// Reads the numbers of a saved buffer.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*a)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|a| a[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn i64(&mut self) -> Option<i64> {
        self.take().map(i64::from_le_bytes)
    }
}

/// Geometry of a console on screen: its rectangle (client area, scroll bar included) and the
/// character cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub r: Rect,
    /// Cell width and height (line height including the font's leading).
    pub cw: i32,
    pub ch: i32,
}

impl View {
    /// `r` as for `paint`; the line as high as the font's line (`Face::leading`).
    pub fn new(r: Rect, face: &Face) -> Self {
        let (above, below) = face.leading();
        View { r, cw: face.text_width("M").max(1), ch: face.height().max(1) + above + below }
    }

    /// Whole lines that fit, at least 1.
    pub fn client_rows(&self) -> usize {
        (self.r.h / self.ch).max(1) as usize
    }

    fn scrolls(&self, buf: &Buffer) -> bool {
        buf.rows > self.client_rows()
    }

    fn text_width(&self, buf: &Buffer) -> i32 {
        if self.scrolls(buf) { self.r.w - SCROLLBAR } else { self.r.w }
    }

    fn bar_rect(&self) -> Rect {
        Rect::new(self.r.right() - SCROLLBAR, self.r.y, SCROLLBAR, self.r.h)
    }
}

impl Buffer {
    /// An empty buffer of the same size and colours (palette, colour of the text written
    /// next), to be filled anew.
    pub fn emptied(&self) -> Self {
        let mut b = Buffer::new(self.cols, self.rows);
        b.palette = self.palette;
        b.text_color = self.text_color;
        b
    }

    pub fn new(cols: usize, rows: usize) -> Self {
        Buffer {
            cols,
            rows: rows.max(1),
            lines: vec![Vec::new(); rows.max(1)].into(),
            cursor_x: 0,
            text_color: 15,
            palette: PALETTE,
            back: 0,
            selection: None,
            anchor: None,
            selecting: false,
            on_selection: None,
            bar: ScrollBar::default(),
            wheel_rest: 0,
            caret: None,
            heads: vec![LineHeader::default(); rows.max(1)].into(),
            last_abs_no: 0,
            link_press: None,
            search: None,
            stamp: next_stamp(),
            scrolled: 0,
            changed: Default::default(),
            changed_all: true,
        }
    }

    /// Changes whenever the text or the line headers change: whether to save the buffer again.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    /// The text with its colours and line headers and the cursor, to be read back with
    /// [`Buffer::load`].
    pub fn save(&self) -> Vec<u8> {
        let mut out = SAVE_MAGIC.to_vec();
        for n in [self.cols, self.rows, self.cursor_x] {
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
        out.push(self.text_color);
        out.extend_from_slice(&self.last_abs_no.to_le_bytes());
        out.extend_from_slice(&(self.lines.len() as u32).to_le_bytes());
        for (line, h) in self.lines.iter().zip(&self.heads) {
            out.extend_from_slice(&h.abs_no.to_le_bytes());
            // bit 7 of the line type: wrapped
            out.extend_from_slice(&[h.line_type | u8::from(h.wrapped) << 7, h.image]);
            out.extend_from_slice(&h.time.to_le_bytes());
            out.extend_from_slice(&(line.len() as u32).to_le_bytes());
            for &(c, color) in line {
                out.extend_from_slice(&u32::from(c).to_le_bytes());
                out.push(color);
            }
        }
        out
    }

    /// Takes back what [`Buffer::save`] wrote: the last lines that fit, each cut to the width;
    /// false (and nothing changed) if `data` is not a saved buffer.
    pub fn load(&mut self, data: &[u8]) -> bool {
        let Some(rest) = data.strip_prefix(SAVE_MAGIC) else { return false };
        let mut r = Reader(rest);
        let read = |r: &mut Reader| -> Option<_> {
            let (_cols, _rows, cursor_x) = (r.u32()?, r.u32()?, r.u32()?);
            let (text_color, last_abs_no, n) = (r.u8()?, r.u32()?, r.u32()?);
            let mut lines = Vec::new();
            for _ in 0..n {
                let (abs_no, line_type, image) = (r.u32()?, r.u8()?, r.u8()?);
                let h = LineHeader {
                    abs_no,
                    line_type: line_type & 0x7F,
                    image,
                    wrapped: line_type & 0x80 != 0,
                    time: r.i64()?,
                };
                let len = r.u32()? as usize;
                if len > r.0.len() / 5 {
                    return None;
                }
                let mut line = Vec::with_capacity(len);
                for _ in 0..len {
                    let c = char::from_u32(r.u32()?).unwrap_or('?');
                    line.push((c, r.u8()? & 15));
                }
                lines.push((line, h));
            }
            Some((cursor_x as usize, text_color & 15, last_abs_no, lines))
        };
        let Some((cursor_x, text_color, last_abs_no, lines)) = read(&mut r) else {
            return false;
        };
        self.restore(cursor_x, text_color, last_abs_no, lines);
        true
    }

    /// Sets the text: `lines` oldest first, of which the last that fit are kept, each cut to
    /// the width; the cursor in column `cursor_x` of the last line.
    pub fn restore(
        &mut self,
        cursor_x: usize,
        text_color: u8,
        last_abs_no: u32,
        mut lines: Vec<(Vec<(char, u8)>, LineHeader)>,
    ) {
        let keep = lines.len().min(self.rows);
        let lines = lines.split_off(lines.len() - keep);
        let blank = self.rows - keep;
        self.lines = std::iter::repeat_n(Vec::new(), blank)
            .chain(lines.iter().map(|(l, _)| l.iter().copied().take(self.cols).collect()))
            .collect();
        self.heads = std::iter::repeat_n(LineHeader::default(), blank)
            .chain(lines.iter().map(|(_, h)| *h))
            .collect();
        self.cursor_x = cursor_x.min(self.cols);
        self.text_color = text_color & 15;
        self.last_abs_no = last_abs_no;
        self.back = 0;
        self.selection = None;
        self.anchor = None;
        self.caret = None;
        self.stamp = next_stamp();
        self.scrolled = 0;
        self.changed.clear();
        self.changed_all = true;
    }

    fn line_feed(&mut self) {
        self.scrolled += 1;
        // the line scrolled out becomes the new one, keeping its memory
        let mut line = self.lines.pop_front().unwrap_or_default();
        line.clear();
        self.lines.push_back(line);
        // the new line gets a cleared header with the next number
        self.heads.pop_front();
        self.last_abs_no = self.last_abs_no.wrapping_add(1);
        self.heads.push_back(LineHeader { abs_no: self.last_abs_no, ..LineHeader::default() });
        // the selection moves up with the text
        if let Some(s) = &mut self.selection {
            s.top -= 1;
            if s.top < 0 {
                s.top = 0;
                s.left = 0;
            }
            if s.bottom < self.rows as i32 {
                s.bottom -= 1;
                if s.bottom < 0 {
                    self.selection = None;
                }
            }
        }
        if let Some((x, y)) = &mut self.anchor {
            *y -= 1;
            if *y < 0 {
                *y = 0;
                *x = 0;
            }
        }
        if let Some((_, y)) = &mut self.caret {
            *y = (*y - 1).max(0);
        }
        // scrolled back, the view stays on its text until that leaves the buffer
        if self.back > 0 {
            self.back = (self.back + 1).min(self.rows - 1);
        }
    }

    /// Writes `text`: CR returns to the line start, LF scrolls up.
    pub fn write(&mut self, text: &str) {
        self.write_at(text, now_secs());
    }

    /// `write` at `time` (seconds since 1970): the lines written to, from the cursor's line on,
    /// get it as their time.
    pub fn write_at(&mut self, text: &str, time: i64) {
        let mut feeds = 0usize;
        for c in text.chars() {
            match c {
                '\r' => self.cursor_x = 0,
                '\n' => {
                    self.line_feed();
                    feeds += 1;
                }
                c => {
                    if self.cursor_x >= self.cols {
                        self.line_feed();
                        feeds += 1;
                        self.cursor_x = 0;
                        self.heads.back_mut().expect("rows >= 1").wrapped = true;
                    }
                    let line = self.lines.back_mut().expect("rows >= 1");
                    while line.len() < self.cursor_x {
                        line.push((' ', self.text_color));
                    }
                    let cell = (c, self.text_color);
                    if self.cursor_x < line.len() {
                        line[self.cursor_x] = cell;
                    } else {
                        line.push(cell);
                    }
                    self.cursor_x += 1;
                }
            }
        }
        if !text.is_empty() {
            for h in self.heads.iter_mut().rev().take(feeds + 1) {
                h.time = time;
            }
            self.stamp = next_stamp();
            if feeds + 1 >= self.rows {
                self.changed_all = true;
                self.changed.clear();
            } else {
                for k in 0..=feeds {
                    self.mark(self.rows - 1 - k);
                }
            }
        }
    }

    /// The hint over the gutter at (`x`, `y`) (coordinates of `view.r`): the line there and its
    /// text from `hints`; `None` outside the gutter, below the text or for a line never
    /// written to.
    pub fn gutter_hint_at(
        &self,
        hints: &dyn Hints,
        view: &View,
        x: i32,
        y: i32,
    ) -> Option<(i32, String)> {
        let (x, y) = (x - view.r.x, y - view.r.y);
        // the part right of the text or below it: no hint
        let below = (self.rows - self.origin(view)) as i32 * view.ch;
        if x < 0 || y < 0 || x >= GUTTER - 1 || y >= below {
            return None;
        }
        let yt = (y + self.origin(view) as i32 * view.ch) / view.ch;
        let time = self.header(yt)?.time;
        (time > 0).then(|| (yt, hints.gutter(time)))
    }

    /// The hint over the text at (`x`, `y`) (coordinates of `view.r`): the word under the
    /// mouse, at most 11 characters of letters, digits and `-` around the column there, given
    /// to `hints`. Returns the line, the columns of the word (`x1..x2`) and the text.
    pub fn text_hint_at(
        &self,
        hints: &dyn Hints,
        view: &View,
        x: i32,
        y: i32,
    ) -> Option<(i32, usize, usize, String)> {
        let (x, y) = (x - view.r.x, y - view.r.y);
        let below = (self.rows - self.origin(view)) as i32 * view.ch;
        if x < GUTTER - 1 || y < 0 || x > self.cols as i32 * view.cw + GUTTER || y >= below {
            return None;
        }
        let xt = ((x - GUTTER + view.cw / 2 - 1) / view.cw).max(0) as usize;
        let yt = (y + self.origin(view) as i32 * view.ch) / view.ch;
        let line: Vec<char> =
            self.lines.get(usize::try_from(yt).ok()?)?.iter().map(|&(c, _)| c).collect();
        let word = |i: usize| line.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == '-');
        // from the column to the left, then to the right, 11 characters at most
        let mut x1 = xt as isize;
        let mut n = 0;
        while x1 >= 0 && n <= 10 && word(x1 as usize) {
            x1 -= 1;
            n += 1;
        }
        let x1 = (x1 + 1) as usize;
        let mut x2 = xt;
        while x2 < self.cols && n <= 10 && word(x2) {
            x2 += 1;
            n += 1;
        }
        if x2 <= x1 {
            return None;
        }
        let s: String = line[x1..x2].iter().collect();
        hints.word(&s).filter(|t| !t.is_empty()).map(|t| (yt, x1, x2, t))
    }

    /// The web address under (`x`, `y`) (coordinates of `view.r`), as it is opened (see
    /// [`links`]); `None` off one.
    pub fn link_at(&self, view: &View, x: i32, y: i32) -> Option<String> {
        let (x, y) = (x - view.r.x, y - view.r.y);
        if x <= GUTTER || y < 0 || x >= view.text_width(self) {
            return None;
        }
        let col = usize::try_from((x - GUTTER) / view.cw).ok()?;
        let yt = (y + self.origin(view) as i32 * view.ch) / view.ch;
        let links = self.links_in_line(usize::try_from(yt).ok()?);
        links.into_iter().find(|l| (l.start..l.end).contains(&col)).map(|l| l.url)
    }

    /// The web addresses in line `y` (see [`links`]), as the columns of this line they cover:
    /// also those that begin in the lines before or go on in the lines after, where the text
    /// was wrapped at the line end ([`LineHeader::wrapped`]), up to `LINK_LINES` lines away.
    pub fn links_in_line(&self, y: usize) -> Vec<Link> {
        let Some((text, offset)) = self.joined(y) else { return Vec::new() };
        let end = offset + self.lines[y].len();
        links(&text)
            .into_iter()
            .filter(|l| l.start < end && l.end > offset)
            .map(|l| Link {
                start: l.start.max(offset) - offset,
                end: l.end.min(end) - offset,
                url: l.url,
            })
            .collect()
    }

    /// Line `y` with the lines it goes on from and that go on from it where the text was
    /// wrapped at the line end ([`LineHeader::wrapped`]), up to `LINK_LINES` lines away, one
    /// after the other (each but the last filled to the width), and where line `y` starts in
    /// them; None outside the buffer.
    fn joined(&self, y: usize) -> Option<(Vec<(char, u8)>, usize)> {
        let line = self.lines.get(y)?;
        let wrapped = |k: usize| self.heads.get(k).is_some_and(|h| h.wrapped);
        let mut first = y;
        while first > 0 && y - first < LINK_LINES && wrapped(first) {
            first -= 1;
        }
        let mut last = y;
        while last + 1 < self.lines.len() && last - y < LINK_LINES && wrapped(last + 1) {
            last += 1;
        }
        if first == last {
            return Some((line.clone(), 0));
        }
        let mut text = Vec::new();
        let mut offset = 0;
        for k in first..=last {
            if k == y {
                offset = text.len();
            }
            let start = text.len();
            text.extend_from_slice(&self.lines[k]);
            if k < last {
                text.resize(start + self.cols.max(self.lines[k].len()), (' ', 0));
            }
        }
        Some((text, offset))
    }

    // --- search ---

    /// What the console looks for: its matches get a background; None: nothing. Returns
    /// whether it changed.
    pub fn set_search(&mut self, search: Option<Search>) -> bool {
        let search = search.filter(|s| !s.text.is_empty());
        let changed = self.search != search;
        self.search = search;
        changed
    }

    pub fn search(&self) -> Option<&Search> {
        self.search.as_ref()
    }

    /// The matches of the search in line `y`, as the columns `start..end` of this line they
    /// cover (also those going on over lines wrapped at the line end).
    pub fn matches_in_line(&self, y: usize) -> Vec<(usize, usize)> {
        let Some(search) = &self.search else { return Vec::new() };
        let Some((text, offset)) = self.joined(y) else { return Vec::new() };
        let hay: Vec<char> = text.iter().map(|&(c, _)| fold(c, search.match_case)).collect();
        let needle = search.needle();
        let end = offset + self.lines[y].len();
        occurrences(&hay, &needle)
            .into_iter()
            .map(|i| (i, i + needle.len()))
            .filter(|&(a, b)| a < end && b > offset)
            .map(|(a, b)| (a.max(offset) - offset, b.min(end) - offset))
            .collect()
    }

    /// The whole text for a search: the lines one after the other, a line wrapped at the end
    /// filled to the width and going on without a line break, others ending in `'\n'`; and
    /// where each line starts in it.
    fn flat_text(&self, match_case: bool) -> (Vec<char>, Vec<usize>) {
        let mut text = Vec::new();
        let mut starts = Vec::with_capacity(self.lines.len());
        for (y, line) in self.lines.iter().enumerate() {
            starts.push(text.len());
            text.extend(line.iter().map(|&(c, _)| fold(c, match_case)));
            if self.heads.get(y + 1).is_some_and(|h| h.wrapped) {
                text.resize(starts[y] + self.cols.max(line.len()), ' ');
            } else {
                text.push('\n');
            }
        }
        (text, starts)
    }

    /// How many matches the search has in the whole text.
    pub fn match_count(&self) -> usize {
        let Some(search) = &self.search else { return 0 };
        let (text, _) = self.flat_text(search.match_case);
        occurrences(&text, &search.needle()).len()
    }

    /// Selects the next match of the search upwards (`up`) or downwards: from the selection,
    /// else from the first visible line (downwards) or the last one (upwards); past the end of
    /// the text it goes on at the other end. Scrolls the match into view and puts the caret at
    /// its start. False if there is none.
    pub fn find_next(&mut self, view: &View, up: bool) -> bool {
        let Some(search) = &self.search else { return false };
        let (text, starts) = self.flat_text(search.match_case);
        let needle = search.needle();
        let found = occurrences(&text, &needle);
        if found.is_empty() {
            return false;
        }
        let at = |x: i32, y: i32| -> usize {
            let y = y.clamp(0, self.rows as i32 - 1) as usize;
            starts.get(y).map_or(text.len(), |&s| s + x.max(0) as usize)
        };
        let pos = |p: usize| -> (i32, i32) {
            let y = starts.partition_point(|&s| s <= p).saturating_sub(1);
            ((p - starts[y]) as i32, y as i32)
        };
        let origin = self.origin(view);
        let i = match (self.selection, up) {
            (Some(s), false) => {
                let from = at(s.left, s.top) + 1;
                found.iter().find(|&&i| i >= from).or(found.first())
            }
            (Some(s), true) => {
                let before = at(s.left, s.top);
                found.iter().rev().find(|&&i| i < before).or(found.last())
            }
            (None, false) => {
                let from = at(0, origin as i32);
                found.iter().find(|&&i| i >= from).or(found.first())
            }
            (None, true) => {
                let last = (origin + view.client_rows()).min(self.rows);
                let before = starts.get(last).copied().unwrap_or(text.len());
                found.iter().rev().find(|&&i| i < before).or(found.last())
            }
        };
        let Some(&i) = i else { return false };
        let (x0, y0) = pos(i);
        let (x1, y1) = pos(i + needle.len() - 1);
        self.selection = Some(Selection { left: x0, top: y0, right: x1, bottom: y1 });
        self.anchor = Some((x0, y0));
        self.caret = Some((x0, y0));
        let rows = view.client_rows() as i32;
        let origin = origin as i32;
        if y0 < origin || y1 >= origin + rows {
            self.scroll_to(view, y0 - rows / 2);
        }
        true
    }

    /// The text of line `y` (0 is the oldest kept line).
    pub fn line(&self, y: usize) -> String {
        self.lines.get(y).map(|l| l.iter().map(|&(c, _)| c).collect()).unwrap_or_default()
    }

    /// The header of line `y`; `None` outside the buffer.
    pub fn header(&self, y: i32) -> Option<LineHeader> {
        usize::try_from(y).ok().and_then(|y| self.heads.get(y)).copied()
    }

    fn header_mut(&mut self, y: i32) -> Option<&mut LineHeader> {
        usize::try_from(y).ok().and_then(|y| self.heads.get_mut(y))
    }

    /// Sets the image in the gutter of line `y`; lines outside the buffer do not exist.
    pub fn set_gutter_image(&mut self, y: i32, image: u8) {
        if let Some(h) = self.header_mut(y) {
            h.image = image;
            self.stamp = next_stamp();
            self.mark(y as usize);
        }
    }

    /// Sets the type of line `y` (`LineHeader::line_type`).
    pub fn set_line_type(&mut self, y: i32, line_type: u8) {
        if let Some(h) = self.header_mut(y) {
            h.line_type = line_type;
            self.stamp = next_stamp();
            self.mark(y as usize);
        }
    }

    /// Line `y` has changed (for `take_changes`).
    fn mark(&mut self, y: usize) {
        if !self.changed_all {
            self.changed.insert(self.scrolled + y as u64);
        }
    }

    /// The lines that have changed since the last call (all of them for a new or loaded
    /// buffer), by their index now, to keep a copy of the buffer up to date line by line (the
    /// buffer file mapped into memory). See [`Buffer::scrolled`] for where a line belongs in a
    /// ring of `rows` lines.
    pub fn take_changes(&mut self) -> Changes {
        let all = std::mem::take(&mut self.changed_all);
        let scrolled = self.scrolled;
        let lines = std::mem::take(&mut self.changed)
            .into_iter()
            .filter(|&g| g >= scrolled && g < scrolled + self.rows as u64)
            .map(|g| (g - scrolled) as usize)
            .collect();
        Changes { all, lines }
    }

    /// Lines the text has scrolled up since the buffer was made or loaded: line `y` is line
    /// `(scrolled + y) % rows` of a ring of `rows` lines.
    pub fn scrolled(&self) -> u64 {
        self.scrolled
    }

    /// The characters of line `y` with their colours.
    pub fn cells(&self, y: usize) -> &[(char, u8)] {
        self.lines.get(y).map_or(&[], Vec::as_slice)
    }

    /// The column of the output cursor.
    pub fn cursor_x(&self) -> usize {
        self.cursor_x
    }

    /// The number of the line the cursor is on.
    pub fn last_abs_no(&self) -> u32 {
        self.last_abs_no
    }

    /// The line of the output cursor: always the last one.
    pub fn cursor_y(&self) -> i32 {
        self.rows as i32 - 1
    }

    /// The characters written in line `y`.
    pub fn line_length(&self, y: i32) -> i32 {
        self.line_len(y)
    }

    // --- scrolling ---

    /// The first visible line.
    pub fn origin(&self, view: &View) -> usize {
        self.rows.saturating_sub(view.client_rows() + self.back)
    }

    /// Whether the view follows new text.
    pub fn at_bottom(&self) -> bool {
        self.back == 0
    }

    fn range(&self, view: &View) -> Range {
        Range::lines(self.rows, view.client_rows(), self.origin(view))
    }

    /// Makes `origin` the first visible line. Returns whether it changed.
    pub fn scroll_to(&mut self, view: &View, origin: i32) -> bool {
        let max = self.rows.saturating_sub(view.client_rows());
        let origin = origin.clamp(0, max as i32) as usize;
        let back = max - origin;
        let changed = back != self.back.min(max);
        self.back = back;
        changed
    }

    /// Scrolls by `lines` (negative: back towards older text).
    pub fn scroll_by(&mut self, view: &View, lines: i32) -> bool {
        self.scroll_to(view, self.origin(view) as i32 + lines)
    }

    /// Scrolls a page, one line less than the window.
    pub fn scroll_page(&mut self, view: &View, down: bool) -> bool {
        let page = (view.client_rows() as i32 - 1).max(1);
        self.scroll_by(view, if down { page } else { -page })
    }

    pub fn scroll_top(&mut self, view: &View) -> bool {
        self.scroll_to(view, 0)
    }

    pub fn scroll_bottom(&mut self, view: &View) -> bool {
        self.scroll_to(view, self.rows as i32)
    }

    /// Mouse wheel: `lines` > 0 scrolls back (up). Returns whether to repaint.
    pub fn wheel(&mut self, view: &View, lines: i32) -> bool {
        self.scroll_by(view, -lines)
    }

    /// `delta` in Windows units (120 a notch, > 0 up) scrolls a line
    /// per line height of movement; small steps (touchpads) add up.
    pub fn wheel_delta(&mut self, view: &View, delta: i32) -> bool {
        if (self.wheel_rest < 0 && delta > 0) || (self.wheel_rest > 0 && delta < 0) {
            self.wheel_rest = 0;
        }
        self.wheel_rest += delta;
        let n = self.wheel_rest / view.ch;
        self.wheel_rest -= n * view.ch;
        n != 0 && self.wheel(view, n)
    }

    fn apply(&mut self, view: &View, s: Scroll) -> bool {
        let range = self.range(view);
        let pos = s.apply(&range, view.client_rows() as i32 - 1);
        self.scroll_to(view, pos)
    }

    // --- selection ---

    pub fn selection(&self) -> Option<Selection> {
        self.selection
    }

    pub fn unselect(&mut self) -> bool {
        self.anchor = None;
        self.selection.take().is_some()
    }

    /// Selects from cell (`x0`, `y0`) up to cell (`x1`, `y1`), the end excluded, as a drag of
    /// the mouse would.
    pub fn select(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.anchor = Some((x0, y0));
        self.modify_selection(x1, y1);
    }

    /// The selection from the anchor to cell (`x`, `y`).
    fn modify_selection(&mut self, x: i32, y: i32) -> bool {
        let Some((ax, ay)) = self.anchor else { return false };
        let (cols, rows) = (self.cols as i32, self.rows as i32);
        let mut s = if ay > y || (ay == y && ax > x) {
            Selection { top: y, left: x, bottom: ay, right: ax - 1 }
        } else {
            Selection { top: ay, left: ax, bottom: y, right: x - 1 }
        };
        if s.left < 0 {
            s.left = 0;
        } else if s.left >= cols {
            s.left = 0;
            s.top += 1;
        }
        if s.top < 0 {
            s.top = 0;
        } else if s.top >= rows {
            s.top = rows - 1;
        }
        if s.right < 0 {
            s.right = cols - 1;
            s.bottom -= 1;
        } else if s.right >= cols {
            s.right = cols - 1;
        }
        if s.bottom > rows {
            s.bottom = rows;
            s.right = 0;
        }
        let new = (s.top <= s.bottom).then_some(s);
        let changed = new != self.selection;
        self.selection = new;
        changed
    }

    /// The selected text, lines without trailing blanks, joined with CR LF.
    pub fn selected_text(&self) -> String {
        let Some(s) = self.selection else { return String::new() };
        let mut out = String::new();
        let y2 = s.bottom.min(self.rows as i32 - 1);
        let mut x = s.left;
        for i in s.top..=y2 {
            let len = if i < s.bottom { self.cols as i32 - x } else { s.right + 1 - x };
            let line = self.lines.get(i as usize).map(Vec::as_slice).unwrap_or(&[]);
            let text: String =
                (x..x + len).map(|k| line.get(k as usize).map_or(' ', |&(c, _)| c)).collect();
            // a line the text goes on from at the line end (`LineHeader::wrapped`): no line
            // break, its blanks are text
            let goes_on = i < y2 && self.heads.get(i as usize + 1).is_some_and(|h| h.wrapped);
            if goes_on {
                out.push_str(&text);
            } else {
                out.push_str(text.trim_end_matches(|c: char| c <= ' '));
            }
            if i < y2 && !goes_on {
                out.push_str("\r\n");
            }
            x = 0;
        }
        out
    }

    /// The cell under (`x`, `y`) for a click; the line may be `rows`.
    fn cell(&self, view: &View, x: i32, y: i32) -> (i32, i32) {
        let (x, y) = (x - view.r.x, y - view.r.y);
        let xt = ((x - GUTTER + view.cw / 2 - 1) / view.cw).max(0);
        let yt = ((y + self.origin(view) as i32 * view.ch) / view.ch).clamp(0, self.rows as i32);
        (xt, yt)
    }

    // --- mouse ---

    /// A mouse button went down at (`x`, `y`) (coordinates of `view.r`), the `clicks`th click
    /// in a row; a double click on a word selects it. Returns whether to repaint.
    pub fn mouse_down(
        &mut self,
        view: &View,
        x: i32,
        y: i32,
        button: MouseButton,
        clicks: u32,
    ) -> bool {
        if view.scrolls(self) && x >= view.text_width(self) + view.r.x {
            if button != MouseButton::Left {
                return false;
            }
            let range = self.range(view);
            let out = self.bar.mouse_down(view.bar_rect(), true, &range, x, y);
            return out.scroll.is_some_and(|s| self.apply(view, s)) | out.repaint;
        }
        let (xt, yt) = self.cell(view, x, y);
        let yt_caret = yt.min(self.rows as i32 - 1);
        let in_text = x - view.r.x > GUTTER;
        let on_selection = self.selection.is_some_and(|s| s.contains(xt, yt_caret));
        let mut repaint = false;
        self.link_press = (button == MouseButton::Left && in_text && clicks == 1 && !on_selection)
            .then(|| self.link_at(view, x, y))
            .flatten();
        if button == MouseButton::Left
            && in_text
            && clicks == 2
            && let Some((wy, x1, x2)) = self.word_at(view, x, y)
        {
            self.on_selection = None;
            self.selecting = false;
            self.anchor = Some((x1, wy));
            return self.modify_selection(x2, wy) | self.set_caret(x2, wy);
        }
        match button {
            MouseButton::Left if in_text => {
                if on_selection {
                    self.on_selection = Some((x, y));
                } else {
                    self.anchor = Some((xt, yt_caret));
                    repaint |= self.selection.take().is_some();
                    repaint |= self.set_caret(xt, yt_caret);
                    self.selecting = true;
                }
            }
            MouseButton::Right if in_text => {
                if !on_selection {
                    repaint |= self.selection.take().is_some();
                    repaint |= self.set_caret(xt, yt_caret);
                }
            }
            MouseButton::Left | MouseButton::Right => {
                // the gutter: a click outside the selected lines unselects, the caret goes to
                // the line's start
                if !self.selection.is_some_and(|s| yt_caret >= s.top && yt_caret <= s.bottom) {
                    repaint |= self.selection.take().is_some();
                    if self.caret.is_none_or(|(_, y)| y != yt_caret) {
                        repaint |= self.set_caret(0, yt_caret);
                    }
                }
            }
            MouseButton::Middle => {}
        }
        repaint
    }

    /// The word under (`x`, `y`) for a double click: letters, digits, `-` and `_` around the
    /// character there, as (line, first column, column after it); `None` off a word.
    fn word_at(&self, view: &View, x: i32, y: i32) -> Option<(i32, i32, i32)> {
        let (_, yt) = self.cell(view, x, y);
        let col = usize::try_from((x - view.r.x - GUTTER).div_euclid(view.cw)).ok()?;
        let line = self.lines.get(usize::try_from(yt).ok()?)?;
        let word =
            |i: usize| line.get(i).is_some_and(|&(c, _)| c.is_alphanumeric() || "-_".contains(c));
        if !word(col) {
            return None;
        }
        let x1 = (0..col).rev().take_while(|&i| word(i)).last().unwrap_or(col);
        let x2 = (col..line.len()).take_while(|&i| word(i)).last().unwrap_or(col) + 1;
        Some((yt, x1 as i32, x2 as i32))
    }

    fn set_caret(&mut self, x: i32, y: i32) -> bool {
        self.caret.replace((x, y)) != Some((x, y))
    }

    /// The mouse moved to (`x`, `y`). While selecting, extends the selection and scrolls when
    /// the mouse is above or below the text (call again from a timer, about every 20 ms, while
    /// the mouse rests there). Returns whether to repaint.
    pub fn mouse_move(&mut self, view: &View, x: i32, y: i32) -> Response {
        let range = self.range(view);
        let bar = if view.scrolls(self) {
            self.bar.mouse_move(view.bar_rect(), true, &range, x, y)
        } else {
            Default::default()
        };
        if self.bar.captured() {
            let repaint = bar.scroll.is_some_and(|s| self.apply(view, s)) | bar.repaint;
            return Response { repaint, action: None };
        }
        let mut repaint = bar.repaint;
        let mut action = None;
        // pressed on the selection and moved 8 pixels: the selected text is dragged out (on
        // Windows, where the program can be a drag source); the selection stays
        if let Some((px, py)) = self.on_selection
            && cfg!(windows)
            && ((x - px).abs() >= DRAG_DISTANCE || (y - py).abs() >= DRAG_DISTANCE)
        {
            self.on_selection = None;
            let text = self.selected_text();
            action = (!text.is_empty()).then_some(Action::DragText(text));
        }
        if self.selecting {
            let (xt, yt) = self.cell(view, x, y);
            repaint |= self.set_caret(xt, yt.min(self.rows as i32 - 1));
            repaint |= self.modify_selection(xt, yt);
            let origin = self.origin(view) as i32;
            if yt < origin {
                repaint |= self.scroll_to(view, origin - SELECT_SCROLL);
            } else if yt >= origin + view.client_rows() as i32 {
                repaint |= self.scroll_to(view, origin + SELECT_SCROLL);
            }
        }
        Response { repaint, action }
    }

    /// Auto-repeat while a mouse button is held (call from a timer): the scroll bar's arrows
    /// and track, or selecting beyond the window.
    pub fn repeat(&mut self, now: Instant, view: &View, x: i32, y: i32) -> bool {
        if self.bar.captured() {
            let range = self.range(view);
            return self
                .bar
                .repeat(now, view.bar_rect(), true, &range, x, y)
                .is_some_and(|s| self.apply(view, s));
        }
        self.selecting && self.mouse_move(view, x, y).repaint
    }

    /// A mouse button went up: a click in the gutter or on a web address asks for its action.
    pub fn mouse_up(&mut self, view: &View, x: i32, y: i32, button: MouseButton) -> Response {
        if button != MouseButton::Left {
            return Response::default();
        }
        let mut action = None;
        // released on the web address it went down on, nothing selected: it is opened
        if let Some(url) = self.link_press.take()
            && !self.bar.captured()
            && self.selected_text().is_empty()
            && self.link_at(view, x, y).as_ref() == Some(&url)
        {
            action = Some(Action::OpenLink(url));
        }
        // released over the gutter, not from the scroll bar, reports the line there
        if !self.bar.captured() && x - view.r.x <= GUTTER {
            let yt = ((y - view.r.y + self.origin(view) as i32 * view.ch) / view.ch)
                .clamp(0, self.rows as i32 - 1);
            action = Some(Action::GutterClick(yt));
        }
        let mut repaint = self.bar.mouse_up();
        self.selecting = false;
        if self.on_selection.take().is_some() {
            // a click on the selection (no drag) unselects
            repaint |= self.selection.take().is_some();
        }
        Response { repaint, action }
    }

    /// The mouse left the console.
    pub fn mouse_leave(&mut self) -> bool {
        self.bar.mouse_leave()
    }

    // --- keyboard ---

    /// The text caret as (column, line): where the keyboard or the mouse put it, else at the
    /// start of the last visible line.
    pub fn caret(&self, view: &View) -> (i32, i32) {
        self.caret.unwrap_or_else(|| {
            (0, (self.origin(view) + view.client_rows()).min(self.rows) as i32 - 1)
        })
    }

    /// The caret set by the program: a caret above the window scrolls it there.
    pub fn move_caret(&mut self, view: &View, x: i32, y: i32) -> bool {
        let mut changed = self.set_caret(x, y);
        if y < self.origin(view) as i32 {
            changed |= self.scroll_to(view, y);
        }
        changed
    }

    /// The caret to the start of the next line, as the Down key moves it.
    pub fn caret_line_down(&mut self, view: &View) -> bool {
        let (_, y) = self.caret(view);
        let moved = self.set_caret(0, y);
        self.caret_key(view, Key::Down, Mods::default()).unwrap_or(false) | moved
    }

    /// Length of line `y`.
    fn line_len(&self, y: i32) -> i32 {
        self.lines.get(y.max(0) as usize).map_or(0, |l| l.len() as i32)
    }

    /// The arrows, Page Up/Down (with Ctrl: scroll a line, the caret kept
    /// in the window), Home and End (with Ctrl: the text's start, the output cursor) move the
    /// caret, scrolling it into view; with Shift they select from the anchor, else they drop the
    /// selection. Ctrl+C and Ctrl+Insert copy the selection. `Some(repaint)` if the key was
    /// used; other keys (Tab: the next control) are not.
    pub fn key(
        &mut self,
        view: &View,
        key: Key,
        mods: Mods,
        clip: &mut dyn Clipboard,
    ) -> Option<bool> {
        if mods.alt {
            return None;
        }
        if mods.ctrl && !mods.shift && matches!(key, Key::Char('c' | 'C') | Key::Insert) {
            self.copy(clip);
            return Some(false);
        }
        self.caret_key(view, key, mods)
    }

    /// The keys of [`Buffer::key`] that move the caret, scroll or select.
    fn caret_key(&mut self, view: &View, key: Key, mods: Mods) -> Option<bool> {
        let ctrl = mods.ctrl;
        let before = (self.caret, self.selection, self.back, self.anchor);
        let old = self.caret(view);
        let (mut cx, mut cy) = old;
        let (rows, client) = (self.rows as i32, view.client_rows() as i32);
        let origin = self.origin(view) as i32;
        match key {
            Key::Left => cx = (cx - 1).max(0),
            Key::Right if cx < self.cols as i32 => cx += 1,
            Key::Right => {}
            Key::Up | Key::Down => {
                if key == Key::Up && cy > 0 {
                    cy -= 1;
                } else if key == Key::Down && cy < rows - 1 {
                    cy += 1;
                }
                if cy < origin {
                    self.scroll_to(view, cy);
                } else if cy >= origin + client {
                    self.scroll_to(view, cy - client + 1);
                }
                cx = cx.min(self.line_len(cy));
            }
            Key::PageUp | Key::PageDown => {
                let down = key == Key::PageDown;
                if ctrl {
                    self.scroll_to(view, origin + if down { 1 } else { -1 });
                    let o = self.origin(view) as i32;
                    cy = if down { cy.max(o) } else { cy.min(o + client - 1) };
                } else if down {
                    cy = (cy + client).min(rows - 1);
                    if cy >= origin + client {
                        self.scroll_to(view, origin + client);
                    }
                } else {
                    cy = (cy - client).max(0);
                    if cy < origin {
                        self.scroll_to(view, origin - client);
                    }
                }
                cx = cx.min(self.line_len(cy));
            }
            Key::Home if ctrl => {
                (cx, cy) = (0, 0);
                self.scroll_top(view);
            }
            Key::Home => cx = 0,
            Key::End if ctrl => {
                (cx, cy) = (self.cursor_x as i32, rows - 1);
                self.scroll_bottom(view);
            }
            Key::End => cx = self.line_len(cy),
            _ => return None,
        }
        self.caret = Some((cx, cy));
        if mods.shift {
            if self.anchor.is_none() {
                self.anchor = Some(old);
            }
            self.modify_selection(cx, cy);
        } else {
            self.anchor = Some((cx, cy));
            self.selection = None;
        }
        Some((self.caret, self.selection, self.back, self.anchor) != before)
    }

    /// Copies the selected text, if there is any.
    pub fn copy(&self, clip: &mut dyn Clipboard) {
        let text = self.selected_text();
        if !text.is_empty() {
            clip.set(&text.replace("\r\n", "\n"));
        }
    }
}

/// Mixes two colours: the weighted sum per channel, truncated.
fn weighted(a: Rgb, wa: f32, b: Rgb) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 * wa + y as f32 * (1.0 - wa)) as u8;
    Rgb::new(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// A web address in a console line: its columns `start..end` and the address it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub url: String,
}

/// The web addresses in `line`: from `http://`, `https://` or `www.` (not within a word) up to
/// a blank, `<`, `>` or `"`, without the punctuation that ends a sentence and without closing
/// brackets that have no opening one in the address. `www.` addresses open with `http://`.
pub fn links(line: &[(char, u8)]) -> Vec<Link> {
    const PREFIXES: [&str; 3] = ["https://", "http://", "www."];
    let chars: Vec<char> = line.iter().map(|&(c, _)| c).collect();
    let starts_with = |i: usize, p: &str| {
        p.chars()
            .enumerate()
            .all(|(k, pc)| chars.get(i + k).is_some_and(|c| c.eq_ignore_ascii_case(&pc)))
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let free = i == 0 || !chars[i - 1].is_alphanumeric();
        let Some(prefix) = PREFIXES.into_iter().find(|p| free && starts_with(i, p)) else {
            i += 1;
            continue;
        };
        let mut end = (i..chars.len())
            .find(|&k| {
                let c = chars[k];
                c.is_whitespace() || c.is_control() || "<>\"".contains(c)
            })
            .unwrap_or(chars.len());
        while end > i {
            let s = &chars[i..end];
            let c = s[s.len() - 1];
            let count = |b: char| s.iter().filter(|&&x| x == b).count();
            let unmatched = [('(', ')'), ('[', ']'), ('{', '}')]
                .into_iter()
                .any(|(open, close)| c == close && count(close) > count(open));
            if !(".,;:!?'".contains(c) || unmatched) {
                break;
            }
            end -= 1;
        }
        let n = prefix.len();
        if end > i + n && chars[i + n..end].iter().any(|c| c.is_alphanumeric()) {
            let rest: String = chars[i + n..end].iter().collect();
            let url = match prefix {
                "www." => format!("http://www.{rest}"),
                p => format!("{p}{rest}"),
            };
            out.push(Link { start: i, end, url });
            i = end;
        } else {
            i += n;
        }
    }
    out
}

/// Paints the console into `r` (its whole client area, scroll bar included). The glyphs are
/// `Face::leading` below the top of their line (Paxon.ttf has a pixel more above and below the
/// cell at 12 px: a 14 px line).
pub fn paint(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face, bg: Rgb) {
    paint_focused(bmp, r, buf, face, bg, false);
}

/// `paint` of a console that may have the focus: then the lines of a mailbox list
/// at the caret or in the selection have a grey background.
pub fn paint_focused(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face, bg: Rgb, focused: bool) {
    let view = View::new(r, face);
    let (cw, ch) = (view.cw, view.ch);
    let scrolls = view.scrolls(buf);
    let text_w = view.text_width(buf);
    let origin = buf.origin(&view);

    let gutter = weighted(color::BTN_HIGHLIGHT, 0.8, color::BTN_FACE);
    let gutter_line = weighted(color::BTN_SHADOW, 0.6, color::BTN_FACE);
    let list_bg = weighted(color::BTN_HIGHLIGHT, 0.4, color::BTN_FACE);
    let caret_y = buf.caret(&view).1;
    bmp.with_clip(Rect::new(r.x, r.y, text_w, r.h), |b| {
        b.fill_rect(Rect::new(0, 0, text_w, r.h), bg);
        b.fill_rect(Rect::new(0, 0, GUTTER - 2, r.h), gutter);
        b.vline(GUTTER - 2, 0, r.h, gutter_line);
        let visible = (r.h + ch - 1) / ch;
        for j in 0..visible {
            let y_line = origin + j as usize;
            let Some(line) = buf.lines.get(y_line) else { break };
            let head = buf.heads.get(y_line).copied().unwrap_or_default();
            // a mailbox list line at the caret or in the selection
            let yl = y_line as i32;
            let in_list = head.line_type == 1
                && focused
                && match buf.selection {
                    None => yl == caret_y,
                    Some(s) => yl >= s.top && yl <= s.bottom,
                };
            if in_list {
                b.fill_rect(Rect::new(GUTTER, j * ch, text_w - GUTTER, ch), list_bg);
            }
            if head.image > 0
                && let Some(v) = gutter_images()
            {
                v.draw(
                    b,
                    (GUTTER - GUTTER_IMAGE_WIDTH) / 2 - 1,
                    (ch - GUTTER_IMAGE_HEIGHT) / 2 + j * ch,
                    head.image as usize,
                    |c, _| c,
                );
            }
            paint_line(b, &view, j, buf, (y_line, line), face);
        }
        let row = (buf.rows - 1) as i32 - origin as i32;
        if row < visible {
            let cx = buf.cursor_x as i32;
            b.fill_rect(
                Rect::new(cx * cw + 1 + GUTTER, (row + 1) * ch - 4, cw - 1, 2),
                Rgb::hex(0x808080),
            );
        }
    });
    if scrolls {
        scrollbar::paint(bmp, view.bar_rect(), true, &buf.range(&view), &buf.bar, true);
    }
}

/// Paints `line`, line `y_line` of `buf`, in row `j` of the view, the selected cells over the
/// whole line height. When every character keeps to its cell (`Face::fits_cell`) the
/// selection is one rectangle and the text is drawn in runs of one colour; cells then share
/// no pixels, so this paints exactly what drawing cell by cell paints (the fallback).
fn paint_line(
    b: &mut Bitmap,
    view: &View,
    j: i32,
    buf: &Buffer,
    (y_line, line): (usize, &[(char, u8)]),
    face: &Face,
) {
    let (cw, ch) = (view.cw, view.ch);
    let (top, y) = (j * ch, j * ch + face.leading().0);
    let x = |k: usize| GUTTER + k as i32 * cw;
    let selected = |k: usize| buf.selection.is_some_and(|s| s.contains(k as i32, y_line as i32));
    // the matches of a search: a background and black text, drawn as they are
    let matches = buf.matches_in_line(y_line);
    let matched = |k: usize| !selected(k) && matches.iter().any(|&(a, e)| (a..e).contains(&k));
    for &(a, e) in &matches {
        b.with_dark(false, |b| {
            b.fill_rect(Rect::new(x(a), top, x(e) - x(a), ch), MATCH_BACKGROUND)
        });
    }
    let fg = |k: usize| match (selected(k), matched(k)) {
        (true, _) => color::HIGHLIGHT_TEXT,
        (false, true) => MATCH_TEXT,
        (false, false) => buf.palette[line[k].1 as usize & 15],
    };
    // text in `colour`, as it is in a match
    let draw = |b: &mut Bitmap, k: usize, text: &str, colour: Rgb| {
        b.with_dark(b.dark() && !matched(k), |b| face.draw(b, x(k), y, text, colour));
    };
    // web addresses are underlined in the colour of their characters
    let underline_links = |b: &mut Bitmap| {
        let uy = (y + face.ascent() + 1).min(top + ch - 1);
        for link in buf.links_in_line(y_line) {
            for k in link.start..link.end {
                b.hline(x(k), x(k + 1), uy, fg(k));
            }
        }
    };
    let scale = b.scale();
    if !line.iter().all(|&(c, _)| face.fits_cell(c, cw, scale)) {
        for (k, &(c, _)) in line.iter().enumerate() {
            if selected(k) {
                b.fill_rect(Rect::new(x(k), top, cw, ch), color::HIGHLIGHT);
            }
            draw(b, k, c.encode_utf8(&mut [0u8; 4]), fg(k));
        }
        underline_links(b);
        return;
    }
    // the cells from `k` on for which `key` is the same as for `k`
    let run_end = |k: usize, key: &dyn Fn(usize) -> bool| {
        (k..line.len()).find(|&e| !key(e)).unwrap_or(line.len())
    };
    let mut k = 0;
    while k < line.len() {
        let sel = selected(k);
        let end = run_end(k, &|e| selected(e) == sel);
        if sel {
            b.fill_rect(Rect::new(x(k), top, x(end) - x(k), ch), color::HIGHLIGHT);
        }
        k = end;
    }
    let mut text = String::new();
    let mut k = 0;
    while k < line.len() {
        let (colour, m) = (fg(k), matched(k));
        let end = run_end(k, &|e| fg(e) == colour && matched(e) == m);
        text.clear();
        text.extend(line[k..end].iter().map(|&(c, _)| c));
        draw(b, k, &text, colour);
        k = end;
    }
    underline_links(b);
}

/// Paints the text caret over a console painted by `paint` (same arguments): a line one pixel
/// wide and a line high that inverts what is under it (`CreateCaret` with `SM_CXBORDER`). Paint
/// it only while the console has the focus and the caret is in its visible blink phase.
pub fn paint_caret(bmp: &mut Bitmap, r: Rect, buf: &Buffer, face: &Face) {
    let view = View::new(r, face);
    let (cx, cy) = buf.caret(&view);
    let row = cy - buf.origin(&view) as i32;
    let x = GUTTER + cx * view.cw;
    bmp.with_clip(Rect::new(r.x, r.y, view.text_width(buf), r.h), |b| {
        b.invert_rect(Rect::new(x, row * view.ch, 1, view.ch));
    });
}
