//! Paxon's terminal console: a ring of text lines with a colour per character, painted with a
//! gutter on the left and a vertical scroll bar.
//!
//! The buffer keeps `rows` lines (the history); the window shows the last of
//! them unless scrolled back. Text can be selected with the mouse in character cells across
//! lines and copied as a string.

use portable::time::Instant;
use std::collections::VecDeque;
use std::sync::OnceLock;

use crate::bitmap::{Bitmap, Rect};
use crate::color::{self, Rgb};
use crate::edit::Clipboard;
use crate::font::Face;
use crate::input::{Event, Key, Mods, MouseButton, Source};
use crate::scrollbar::{self, Range, Scroll, ScrollBar};
use crate::vector::VectorImages;

mod draw;
mod input;
mod links;
mod persist;
mod search;
#[cfg(test)]
pub(crate) mod tests;

pub use draw::{paint, paint_caret, paint_focused};
pub use input::Motion;
pub use links::{Link, links};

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
    portable::time::SystemTime::now()
        .duration_since(portable::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Width of the vertical scroll bar.
pub const SCROLLBAR: i32 = scrollbar::SIZE;
// that of the gutter as it is painted, with its line (the last pixel of `GUTTER` is the text's
// distance), so that the text has the same frame on both sides
const _: () = assert!(SCROLLBAR == GUTTER - 1);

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
    /// What the user sees of the text and does with it.
    sight: Sight,
    /// The header of each line, in the order of `lines`.
    heads: VecDeque<LineHeader>,
    /// The number of the last line begun.
    last_abs_no: u32,
    /// Changes with every change of the text or the line headers (see [`Buffer::stamp`]).
    stamp: u64,
    /// Line feeds since the buffer was made or loaded ([`Buffer::scrolled`]).
    scrolled: u64,
    /// Lines put above the text ([`Buffer::put_above`]).
    above: usize,
    /// The lines changed since `take_changes`, as `scrolled` + index at the time; or all.
    changed: std::collections::BTreeSet<u64>,
    changed_all: bool,
}

/// The view of a console's text: how far it is scrolled back, the selection, the caret, the
/// scroll bar and what the mouse is doing, and what is looked for. Kept apart from the text, so
/// that a second view of the same text would need only a second `Sight`.
#[derive(Debug, Clone, Default)]
struct Sight {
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
    bar: ScrollBar,
    /// Wheel movement not yet scrolled.
    wheel_rest: i32,
    /// The text caret as (column, line), moved by the keyboard and the mouse; `None` until then
    /// (it then starts on the last visible line).
    caret: Option<(i32, i32)>,
    /// The web address the left button went down on (a single click).
    link_press: Option<String>,
    /// What the console looks for; its matches get a background.
    search: Option<Search>,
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
            sight: Sight::default(),
            heads: vec![LineHeader::default(); rows.max(1)].into(),
            last_abs_no: 0,
            stamp: next_stamp(),
            scrolled: 0,
            above: 0,
            changed: Default::default(),
            changed_all: true,
        }
    }

    /// The lines are numbered from `no` on: room for the numbers of those put above them
    /// ([`Buffer::put_above`]). For a new buffer.
    pub fn count_from(&mut self, no: u32) {
        self.last_abs_no = no;
        if let Some(h) = self.heads.back_mut() {
            h.abs_no = no;
        }
    }

    /// The lines free above the text written since the buffer was made.
    pub fn room(&self) -> usize {
        self.rows.saturating_sub((self.scrolled as usize).saturating_add(self.above + 1))
    }

    /// Puts the text of `older`, which ends with a line feed, above that written here so far, in
    /// the free lines there ([`Buffer::room`]); if it is longer, the end of it. The text here
    /// stays where it is, and with it the view and the selection.
    pub fn put_above(&mut self, mut older: Buffer) {
        let room = self.room();
        // (its last line is the empty one the cursor is on)
        let n = (older.scrolled as usize).min(older.rows - 1).min(room);
        for i in 1..=n {
            let (to, from) = (room - i, older.rows - 1 - i);
            self.lines[to] = std::mem::take(&mut older.lines[from]);
            let below = (self.rows - 1 - to) as u32;
            self.heads[to] =
                LineHeader { abs_no: self.last_abs_no.wrapping_sub(below), ..older.heads[from] };
        }
        self.above += n;
        self.stamp = next_stamp();
        self.changed.clear();
        self.changed_all = true;
    }

    /// Changes whenever the text or the line headers change: whether to save the buffer again.
    pub fn stamp(&self) -> u64 {
        self.stamp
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
        if let Some(s) = &mut self.sight.selection {
            s.top -= 1;
            if s.top < 0 {
                s.top = 0;
                s.left = 0;
            }
            if s.bottom < self.rows as i32 {
                s.bottom -= 1;
                if s.bottom < 0 {
                    self.sight.selection = None;
                }
            }
        }
        if let Some((x, y)) = &mut self.sight.anchor {
            *y -= 1;
            if *y < 0 {
                *y = 0;
                *x = 0;
            }
        }
        if let Some((_, y)) = &mut self.sight.caret {
            *y = (*y - 1).max(0);
        }
        // scrolled back, the view stays on its text until that leaves the buffer
        if self.sight.back > 0 {
            self.sight.back = (self.sight.back + 1).min(self.rows - 1);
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
        self.rows.saturating_sub(view.client_rows() + self.sight.back)
    }

    /// Whether the view follows new text.
    pub fn at_bottom(&self) -> bool {
        self.sight.back == 0
    }

    fn range(&self, view: &View) -> Range {
        Range::lines(self.rows, view.client_rows(), self.origin(view))
    }

    /// Makes `origin` the first visible line. Returns whether it changed.
    pub fn scroll_to(&mut self, view: &View, origin: i32) -> bool {
        let max = self.rows.saturating_sub(view.client_rows());
        let origin = origin.clamp(0, max as i32) as usize;
        let back = max - origin;
        let changed = back != self.sight.back.min(max);
        self.sight.back = back;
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
        if (self.sight.wheel_rest < 0 && delta > 0) || (self.sight.wheel_rest > 0 && delta < 0) {
            self.sight.wheel_rest = 0;
        }
        self.sight.wheel_rest += delta;
        let n = self.sight.wheel_rest / view.ch;
        self.sight.wheel_rest -= n * view.ch;
        n != 0 && self.wheel(view, n)
    }

    fn apply(&mut self, view: &View, s: Scroll) -> bool {
        let range = self.range(view);
        let pos = s.apply(&range, view.client_rows() as i32 - 1);
        self.scroll_to(view, pos)
    }
}
