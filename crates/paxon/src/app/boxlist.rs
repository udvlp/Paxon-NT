//! Reading and erasing messages from a mailbox's lists.
//!
//! A line a mailbox sends that matches `BOX_LIST_EXPRESSION` is a line of a message list: the
//! core reports it ([`paxcore::Event::BoxListLine`]), the console gives it type 1 and a dot in
//! the gutter. In the console the user marks such lines for reading (R, Space, a click in the
//! gutter: a tick) or erasing (E: a cross); Enter sends the commands for the marked lines in
//! one line ("R BOARD 12;E BOARD 13"; for BPQMail and FBB, which number all their messages, one
//! line for each: "K 13", "R 12 14") and the marks go back to dots. Ctrl+↑/↓ jump between the
//! lists, F11 from the input line to the last one.
//!
//! A line of a list wider than the console goes on in the lines below
//! ([`widgets::console::LineHeader::wrapped`]): its first line has the type and the dot, the
//! others count as it.

use paxcore::Command;
use paxcore::boxlist::Numbering;
use widgets::console::{Buffer, View};
use widgets::input::{Key, Mods};
use widgets::window::{Context, Flow};

use super::{App, input_name};
use crate::forms::main::id as main_win;

/// The line type of a line of a list.
const LIST_LINE: u8 = 1;
/// The images of the gutter: marked for erasing, for reading, not marked.
const IMAGE_ERASE: u8 = 1;
const IMAGE_READ: u8 = 3;
const IMAGE_LIST: u8 = 4;

/// What a marked line asks of the mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BoxCommand {
    Read,
    Erase,
}

/// What a line of the console is to the box list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineType {
    Other,
    Unchecked,
    Read,
    Erase,
}

/// The marked lines of a channel's console, by their number (`abs_no`), sorted.
#[derive(Debug, Default)]
pub(super) struct BoxList {
    commands: Vec<(u32, BoxCommand)>,
}

/// The first console line of the text line `y` is part of.
pub(super) fn line_start(buf: &Buffer, mut y: i32) -> i32 {
    while y > 0 && buf.header(y).is_some_and(|h| h.wrapped) {
        y -= 1;
    }
    y
}

/// The text line that begins in line `y`, over the lines it was wrapped into.
pub(super) fn whole_line(buf: &Buffer, y: i32) -> String {
    let mut s = String::new();
    let mut n = y;
    while n == y || buf.header(n).is_some_and(|h| h.wrapped) {
        s.push_str(&buf.line(n as usize));
        n += 1;
    }
    s
}

/// The text line that ends in line `y` of `buf` is a line of a message list: type 1 and a dot
/// in the gutter.
pub(super) fn mark_list_line(buf: &mut Buffer, y: i32) {
    if y >= 0 {
        let y = line_start(buf, y);
        buf.set_gutter_image(y, IMAGE_LIST);
        buf.set_line_type(y, LIST_LINE);
    }
}

/// How line `y` is marked.
pub(super) fn checked(buf: &Buffer, y: i32) -> LineType {
    match buf.header(y) {
        Some(h) if h.line_type == LIST_LINE => match h.image {
            IMAGE_ERASE => LineType::Erase,
            IMAGE_READ => LineType::Read,
            _ => LineType::Unchecked,
        },
        _ => LineType::Other,
    }
}

/// The range within the lines of the console (a selection to the end has
/// `bottom` = rows).
fn clip_lines(buf: &Buffer, y1: i32, y2: i32) -> (i32, i32) {
    (y1.max(0), y2.min(buf.rows as i32 - 1))
}

/// Whether line `y` belongs to a line of a list.
fn in_list(buf: &Buffer, y: i32) -> bool {
    buf.header(line_start(buf, y)).is_some_and(|h| h.line_type == LIST_LINE)
}

/// Without a selection of several lines the caret goes to the next text line.
fn console_line_down(buf: &mut Buffer, view: &View) {
    if buf.selection().is_none_or(|s| s.top == s.bottom) {
        while buf.caret_line_down(view) && buf.header(buf.caret(view).1).is_some_and(|h| h.wrapped)
        {
        }
    }
}

/// Scrolls line `y` into the middle of the window.
fn scroll_to_middle(buf: &mut Buffer, view: &View, y: i32) {
    buf.scroll_to(view, y - (view.client_rows() as i32 / 2 + 1));
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// The digits of the expression as a number; -1 if they do not fit an `i32`.
fn number(s: &str) -> i64 {
    s.parse::<i32>().map_or(-1, i64::from)
}

impl BoxList {
    /// Adds a command; it replaces a command of the same line.
    fn add(&mut self, line_no: u32, command: BoxCommand) {
        self.delete(line_no);
        let i = self.commands.iter().position(|&(n, _)| line_no < n).unwrap_or(self.commands.len());
        self.commands.insert(i, (line_no, command));
    }

    fn delete(&mut self, line_no: u32) {
        self.commands.retain(|&(n, _)| n != line_no);
    }

    /// The console line of a command, `None` if it has left the buffer
    /// or is no longer the marked one (after clearing the console the numbers start again).
    fn command_line(buf: &Buffer, (line_no, command): (u32, BoxCommand)) -> Option<i32> {
        let y = buf.cursor_y() - buf.last_abs_no().wrapping_sub(line_no) as i32;
        if y < 0 || y >= buf.rows as i32 || buf.header(y)?.abs_no != line_no {
            return None;
        }
        let t = checked(buf, y);
        let marked = match command {
            BoxCommand::Read => t == LineType::Read,
            BoxCommand::Erase => t == LineType::Erase,
        };
        marked.then_some(y)
    }

    /// Drops the commands whose lines are gone.
    fn drop_stale_commands(&mut self, buf: &Buffer) {
        self.commands.retain(|&c| Self::command_line(buf, c).is_some());
    }

    /// The marked lines get their dot back.
    fn clear_dots(&self, buf: &mut Buffer) {
        for &c in self.commands.iter().rev() {
            if let Some(y) = Self::command_line(buf, c) {
                buf.set_gutter_image(y, IMAGE_LIST);
            }
        }
    }

    /// Unmarks the list lines `y1..=y2`.
    pub(super) fn uncheck(&mut self, buf: &mut Buffer, view: &View, y1: i32, y2: i32, down: bool) {
        let (y1, y2) = clip_lines(buf, y1, y2);
        for y in y1..=y2 {
            if let Some(h) = buf.header(y).filter(|h| h.line_type == LIST_LINE) {
                self.delete(h.abs_no);
                buf.set_gutter_image(y, IMAGE_LIST);
            }
        }
        if down {
            console_line_down(buf, view);
        }
    }

    /// Marks the list lines for reading; `toggle`: unmarks them if all are
    /// marked so already.
    pub(super) fn read(
        &mut self,
        buf: &mut Buffer,
        view: &View,
        y1: i32,
        y2: i32,
        toggle: bool,
        down: bool,
    ) {
        self.mark(buf, view, y1, y2, toggle, down, BoxCommand::Read);
    }

    /// Marks for erasing, as `read`.
    pub(super) fn erase(
        &mut self,
        buf: &mut Buffer,
        view: &View,
        y1: i32,
        y2: i32,
        toggle: bool,
        down: bool,
    ) {
        self.mark(buf, view, y1, y2, toggle, down, BoxCommand::Erase);
    }

    #[allow(clippy::too_many_arguments)]
    fn mark(
        &mut self,
        buf: &mut Buffer,
        view: &View,
        y1: i32,
        y2: i32,
        toggle: bool,
        down: bool,
        command: BoxCommand,
    ) {
        let (y1, y2) = clip_lines(buf, y1, y2);
        let (same, image) = match command {
            BoxCommand::Read => (LineType::Read, IMAGE_READ),
            BoxCommand::Erase => (LineType::Erase, IMAGE_ERASE),
        };
        let set = !toggle
            || (y1..=y2)
                .any(|y| !matches!(checked(buf, y), LineType::Other) && checked(buf, y) != same);
        if set {
            for y in y1..=y2 {
                if let Some(h) = buf.header(y).filter(|h| h.line_type == LIST_LINE) {
                    self.add(h.abs_no, command);
                    buf.set_gutter_image(y, image);
                }
            }
        } else {
            self.uncheck(buf, view, y1, y2, false);
        }
        if down {
            console_line_down(buf, view);
        }
    }

    /// The marks go back to dots; the commands for the marked lines, without the CR of the
    /// last one ("" for none).
    pub(super) fn execute(&mut self, buf: &mut Buffer) -> String {
        self.drop_stale_commands(buf);
        self.clear_dots(buf);
        let mut text = String::new();
        let (mut read, mut kill) = (Vec::new(), Vec::new());
        for &(line_no, command) in &self.commands {
            let y = buf.cursor_y() - buf.last_abs_no().wrapping_sub(line_no) as i32;
            if y < 0 || y >= buf.rows as i32 {
                continue; // the line has meanwhile scrolled out of the buffer
            }
            let s = whole_line(buf, y);
            let Some(m) = paxcore::boxlist::box_list_line(s.trim_end_matches(|c: char| c <= ' '))
            else {
                continue;
            };
            if m.numbering == Numbering::Mailbox {
                let numbers = match command {
                    BoxCommand::Read => &mut read,
                    BoxCommand::Erase => &mut kill,
                };
                // a message may be in several lists
                let n = number(&m.number);
                if n > 0 && !numbers.contains(&n) {
                    numbers.push(n);
                }
                continue;
            }
            let (board, value) = if !m.board.is_empty() {
                // CHECK or DIR NEWS
                let t = if m.board_number.is_empty() { &m.number } else { &m.board_number };
                (m.board, number(t))
            } else {
                // LIST: the board is the last word of the heading above the list
                (list_board(buf, y), number(&m.number))
            };
            if !board.is_empty() && value > 0 {
                if !text.is_empty() {
                    text.push(';');
                }
                let c = match command {
                    BoxCommand::Read => 'R',
                    BoxCommand::Erase => 'E',
                };
                text.push_str(&format!("{c} {board} {value}"));
            }
        }
        // Killed first: a mailbox that pauses its output takes the next line as the answer to
        // the pause. A message marked for both in two lists is only read.
        kill.retain(|n| !read.contains(n));
        for (c, numbers) in [('K', kill), ('R', read)] {
            if !numbers.is_empty() {
                if !text.is_empty() {
                    text.push('\r');
                }
                text.push(c);
                for n in numbers {
                    text.push_str(&format!(" {n}"));
                }
            }
        }
        text
    }

    /// F11 in the input line: a list line at the caret comes into
    /// the middle of the window, else the caret goes to the last list line.
    pub(super) fn find_last_list(buf: &mut Buffer, view: &View) {
        let (_, y) = buf.caret(view);
        if buf.header(y).is_none() {
            return;
        }
        if in_list(buf, y) {
            scroll_to_middle(buf, view, y);
        } else if let Some(y) = (0..buf.rows as i32).rev().find(|&y| in_list(buf, y)) {
            let y = line_start(buf, y);
            scroll_to_middle(buf, view, y);
            buf.move_caret(view, 0, y);
        }
    }

    /// Ctrl+↑: the last line of the list before the caret's.
    pub(super) fn find_prev_list(buf: &mut Buffer, view: &View) {
        let mut y = buf.caret(view).1;
        while y >= 0 && in_list(buf, y) {
            y -= 1;
        }
        while y >= 0 && !in_list(buf, y) {
            y -= 1;
        }
        if y >= 0 {
            let y = line_start(buf, y);
            scroll_to_middle(buf, view, y);
            buf.move_caret(view, 0, y);
        }
    }

    /// Ctrl+↓: the first line of the next list after the caret's.
    pub(super) fn find_next_list(buf: &mut Buffer, view: &View) {
        let rows = buf.rows as i32;
        let mut y = buf.caret(view).1.max(0);
        while y < rows && in_list(buf, y) {
            y += 1;
        }
        while y < rows && !in_list(buf, y) {
            y += 1;
        }
        if y < rows {
            scroll_to_middle(buf, view, y);
            buf.move_caret(view, 0, y);
        }
    }
}

/// The board of a list without boards in its lines (LIST): above line `y` the first line that
/// does not start with a digit or blank – or the line before it, unless that ends in ">" (the
/// prompt with the command) – and of it the last word before an "@".
fn list_board(buf: &Buffer, y: i32) -> String {
    let first = |n: i32| buf.line(n as usize).chars().next().unwrap_or(' ');
    let Some(mut n) = (0..=y).rev().find(|&n| !(first(n).is_ascii_digit() || first(n) == ' '))
    else {
        return String::new();
    };
    if n >= 1 {
        let len = buf.line_length(n - 1);
        if len > 0 && buf.line((n - 1) as usize).chars().nth(len as usize - 1) != Some('>') {
            n -= 1;
        }
    }
    let line = buf.line(n as usize);
    let s = line.trim_end_matches(|c: char| c <= ' ');
    let s: Vec<char> = s.split('@').next().unwrap_or_default().chars().collect();
    let Some(r) = s.iter().rposition(|&c| is_word_char(c)) else { return String::new() };
    let l = s[..r].iter().rposition(|&c| !is_word_char(c)).map_or(0, |i| i + 1);
    s[l..=r].iter().collect()
}

impl App {
    /// The box list of the active channel with its console, made when first needed.
    fn with_box_list<R>(
        &mut self,
        cx: &mut Context,
        f: impl FnOnce(&mut BoxList, &mut Buffer, &View) -> R,
    ) -> Option<R> {
        let no = self.model.active;
        let name = self.console_of(no);
        let fonts = cx.fonts();
        let main = cx.find(main_win::FORM)?;
        let c = cx.get(main)?.find_mut(&name)?;
        let view = c.console_view(fonts);
        let buf = c.console_mut()?;
        let list = self.model.channel_ui_mut(no)?.box_list.get_or_insert_with(BoxList::default);
        Some(f(list, buf, &view))
    }

    /// The lines the box commands work on: the selected ones, else the caret's, from the start
    /// of the first text line.
    fn box_lines(buf: &Buffer, view: &View) -> (i32, i32) {
        let y = buf.caret(view).1;
        let (top, bottom) = buf.selection().map_or((y, y), |s| (s.top, s.bottom));
        (line_start(buf, top), bottom)
    }

    /// Marks for reading (from the menu: no toggle, the caret stays).
    pub(super) fn box_read(&mut self, cx: &mut Context, toggle: bool, down: bool) {
        self.with_box_list(cx, |l, buf, view| {
            let (y1, y2) = Self::box_lines(buf, view);
            l.read(buf, view, y1, y2, toggle, down);
        });
    }

    /// Marks for erasing.
    pub(super) fn box_erase(&mut self, cx: &mut Context, toggle: bool, down: bool) {
        self.with_box_list(cx, |l, buf, view| {
            let (y1, y2) = Self::box_lines(buf, view);
            l.erase(buf, view, y1, y2, toggle, down);
        });
    }

    /// Unmarks.
    pub(super) fn box_uncheck(&mut self, cx: &mut Context, down: bool) {
        self.with_box_list(cx, |l, buf, view| {
            let (y1, y2) = Self::box_lines(buf, view);
            l.uncheck(buf, view, y1, y2, down);
        });
    }

    /// The commands go to the mailbox, the list is done; the input line gets
    /// the focus.
    pub(super) fn box_run(&mut self, cx: &mut Context) {
        let no = self.model.active;
        let Some(mut list) = self.model.channel_ui_mut(no).and_then(|c| c.box_list.take()) else {
            return;
        };
        let name = self.console_of(no);
        let Some(main) = cx.find(main_win::FORM) else { return };
        let Some(buf) = cx.get(main).and_then(|r| r.find_mut(&name)).and_then(|c| c.console_mut())
        else {
            return;
        };
        let text = list.execute(buf);
        // the last line with CR too, only on a connection
        let connected = paxcore::ChannelNo::new(no).filter(|_| {
            self.model.info(no).is_some_and(|i| i.status != paxcore::ConnStatus::Disconnected)
        });
        if let Some(channel) = connected.filter(|_| !text.is_empty()) {
            self.core.send(Command::SendCommand { channel, text: format!("{text}\r") });
        }
        cx.set_focus(main, &input_name(no));
        // the console to its end
        if cx.form() == main {
            self.scroll(cx, &name, super::actions::Scroll::Bottom);
        }
    }

    /// A click in the gutter: the selected lines, else the one clicked, toggled for
    /// reading.
    pub(super) fn box_gutter_click(&mut self, cx: &mut Context, console: &str, line: i32) {
        if console != self.console_of(self.model.active) {
            return;
        }
        self.with_box_list(cx, |l, buf, view| {
            let (y1, y2) = buf.selection().map_or((line, line), |s| (s.top, s.bottom));
            let y1 = line_start(buf, y1);
            l.read(buf, view, y1, y2, true, false);
        });
    }

    /// The line above the cursor of the channel's console
    /// is a line of a list (see [`mark_list_line`]).
    pub(super) fn box_list_line(&self, cx: &mut Context, channel: usize) {
        let name = self.console_of(channel);
        let Some(main) = cx.find(main_win::FORM) else { return };
        let Some(buf) = cx.get(main).and_then(|r| r.find_mut(&name)).and_then(|c| c.console_mut())
        else {
            return;
        };
        mark_list_line(buf, buf.cursor_y() - 1);
    }

    /// Whether the console's menu offers the box commands (the caret is
    /// on a line of a list of a channel, not the monitor).
    pub(super) fn box_popup(&self, cx: &mut Context, console: &str) -> bool {
        let no = self.model.active;
        if no == 0 || console != self.console_of(no) {
            return false;
        }
        let fonts = cx.fonts();
        let Some(c) = cx.root().find(console) else { return false };
        let view = c.console_view(fonts);
        c.console().is_some_and(|buf| in_list(buf, buf.caret(&view).1))
    }

    /// Whether the box commands' lines (the selected ones, else the caret's) hold a list line.
    fn on_box_list(&mut self, cx: &mut Context) -> bool {
        self.with_box_list(cx, |_, buf, view| {
            let (y1, y2) = Self::box_lines(buf, view);
            (y1..=y2).any(|y| buf.header(y).is_some_and(|h| h.line_type == LIST_LINE))
        })
        .unwrap_or(false)
    }

    /// Keys of the focused console, after F11 and Tab: Ctrl+↑/↓ go to the lists, Enter sends;
    /// on a list line R and Space mark for reading, E for erasing (toggling, then the next
    /// line), other letters and digits beep. Off the lists the typing goes to the input line
    /// (`Console::typing_to_input`).
    pub(super) fn box_console_key(
        &mut self,
        cx: &mut Context,
        key: Key,
        mods: Mods,
    ) -> Option<Flow> {
        let ctrl = Mods { ctrl: true, ..Mods::default() };
        if matches!(key, Key::Char(_) | Key::Space) && !self.on_box_list(cx) {
            return None;
        }
        match key {
            Key::Up | Key::Down if mods == ctrl => {
                let up = key == Key::Up;
                self.with_box_list(cx, |_, buf, view| {
                    if up {
                        BoxList::find_prev_list(buf, view)
                    } else {
                        BoxList::find_next_list(buf, view)
                    }
                });
                Some(Flow::UsedUp)
            }
            Key::Char('r') | Key::Space => {
                self.box_read(cx, true, true);
                // the key goes on: Alt+R still reaches the menu
                Some(if mods.alt { Flow::Continue } else { Flow::UsedUp })
            }
            Key::Char('e') => {
                self.box_erase(cx, true, true);
                Some(if mods.alt { Flow::Continue } else { Flow::UsedUp })
            }
            Key::Enter => {
                self.box_run(cx);
                // the Enter must not reach the input line that now has the focus
                Some(Flow::UsedUp)
            }
            Key::Char(c) if !mods.alt && (c.is_ascii_alphabetic() || c.is_ascii_digit()) => {
                self.ui.host.beep();
                // not on to the input line
                (!mods.ctrl).then_some(Flow::UsedUp)
            }
            _ => None,
        }
    }

    /// F11 in the input line: the console to the last list, and the focus to it.
    pub(super) fn box_find_last(&mut self, cx: &mut Context) {
        self.with_box_list(cx, |_, buf, view| BoxList::find_last_list(buf, view));
        let console = self.console_of(self.model.active);
        let id = cx.form();
        cx.set_focus(id, &console);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use widgets::Rect;

    fn view() -> View {
        View { r: Rect::new(0, 0, 400, 140), cw: 8, ch: 14 }
    }

    /// A console with `lines` written as a mailbox sends them; list lines marked as the core
    /// reports them.
    fn console(lines: &[&str]) -> Buffer {
        let mut buf = Buffer::new(80, 30);
        for l in lines {
            buf.write(l);
            buf.write("\r\n");
            if paxcore::boxlist::box_list_line(l).is_some() {
                let y = buf.cursor_y() - 1;
                mark_list_line(&mut buf, y);
            }
        }
        buf
    }

    fn row(buf: &Buffer, text: &str) -> i32 {
        (0..buf.rows).find(|&y| buf.line(y).starts_with(text)).unwrap() as i32
    }

    const LIST: &[&str] = &[
        "DB0FFM>",
        "Board ALL:",
        "12 DL1ABC 14.03.24 12:00 1234 Erste",
        "13 DL2XYZ 14.03.24 12:30 999 Zweite",
        "DB0FFM> check",
        "  1 DL3QQ > TEST....7 15.03.24 08:00 DB0FFM 100 Dritte",
        "DB0FFM> ",
    ];

    #[test]
    fn marking_toggles_and_moves_down() {
        let v = view();
        let mut buf = console(LIST);
        let mut l = BoxList::default();
        let y = row(&buf, "12 ");
        buf.move_caret(&v, 5, y);
        l.read(&mut buf, &v, y, y, true, true);
        assert_eq!(checked(&buf, y), LineType::Read);
        assert_eq!(buf.caret(&v), (0, y + 1));
        // again on the same line: unmarked
        l.read(&mut buf, &v, y, y, true, false);
        assert_eq!(checked(&buf, y), LineType::Unchecked);
        assert!(l.commands.is_empty());
        // erasing replaces reading
        l.read(&mut buf, &v, y, y, false, false);
        l.erase(&mut buf, &v, y, y, true, false);
        assert_eq!(checked(&buf, y), LineType::Erase);
        assert_eq!(l.commands.len(), 1);
        // other lines are left alone
        let p = row(&buf, "Board");
        l.read(&mut buf, &v, p, p, true, false);
        assert_eq!(checked(&buf, p), LineType::Other);
    }

    #[test]
    fn commands_for_list_and_check_lines() {
        let v = view();
        let mut buf = console(LIST);
        let mut l = BoxList::default();
        let (a, b, c) = (row(&buf, "12 "), row(&buf, "13 "), row(&buf, "  1 "));
        l.erase(&mut buf, &v, b, b, false, false);
        l.read(&mut buf, &v, a, a, false, false);
        l.read(&mut buf, &v, c, c, false, false);
        assert_eq!(l.execute(&mut buf), "R ALL 12;E ALL 13;R TEST 7");
        // the marks are dots again
        for y in [a, b, c] {
            assert_eq!(checked(&buf, y), LineType::Unchecked);
        }
    }

    #[test]
    fn commands_for_the_lists_of_bpqmail_and_fbb() {
        let v = view();
        let mut buf = console(&[
            "de DB0ABC>",
            "105    09-Dec PN     512 DL2XYZ @DB0ABC DL1ABC Eins",
            "104    09-Dec B$     512 ALL    @WW     DL1ABC Zwei",
            "103    09-Dec PY     512 DL2XYZ         DL1ABC Drei",
            "105    PNL    512 DL2XYZ        DL1ABC 1209/1234 Eins",
            "102    PN     512 DL2XYZ        DL1ABC 1209/1234 Vier",
            "de DB0ABC>",
        ]);
        let mut l = BoxList::default();
        let y = row(&buf, "105 ");
        l.erase(&mut buf, &v, y, y, false, false);
        assert_eq!(l.execute(&mut buf), "K 105");
        let mut l = BoxList::default();
        l.read(&mut buf, &v, y, y + 4, false, false);
        l.erase(&mut buf, &v, y + 1, y + 1, false, false);
        l.erase(&mut buf, &v, y + 3, y + 4, false, false);
        // 105 is marked for both: read, not killed
        assert_eq!(l.execute(&mut buf), "K 104 102\rR 105 103");
    }

    /// A line wider than the console: its first line has the mark, all its lines count as it.
    #[test]
    fn a_wrapped_line_is_one_line_of_the_list() {
        let v = view();
        let long = "105    09-Dec PN     512 DL2XYZ @DB0ABC DL1ABC ".to_string() + &"x".repeat(60);
        let mut buf = console(&["de DB0ABC>", &long, "104 09-Dec PN 5 DL2XYZ DL1ABC B", "de>"]);
        let y = row(&buf, "105 ");
        assert!(buf.header(y + 1).unwrap().wrapped);
        assert_eq!(checked(&buf, y), LineType::Unchecked);
        assert_eq!(checked(&buf, y + 1), LineType::Other);
        assert!(in_list(&buf, y + 1) && in_list(&buf, y + 2) && !in_list(&buf, y + 3));
        // the caret goes on to the next message, not into the rest of this one
        buf.move_caret(&v, 5, y);
        let mut l = BoxList::default();
        l.read(&mut buf, &v, y, y, true, true);
        assert_eq!(buf.caret(&v), (0, y + 2));
        buf.move_caret(&v, 5, y + 1);
        assert_eq!(App::box_lines(&buf, &v), (y, y + 1));
        assert_eq!(l.execute(&mut buf), "R 105");
        // one list, its last line from its start
        buf.move_caret(&v, 0, y + 3);
        BoxList::find_prev_list(&mut buf, &v);
        assert_eq!(buf.caret(&v).1, y + 2);
    }

    #[test]
    fn stale_marks_send_nothing() {
        let v = view();
        let mut buf = console(LIST);
        let mut l = BoxList::default();
        let a = row(&buf, "12 ");
        l.read(&mut buf, &v, a, a, false, false);
        // cleared console: the numbers start again, the line is another one
        let mut fresh = Buffer::new(80, 30);
        for t in LIST {
            fresh.write(t);
            fresh.write("\r\n");
        }
        assert_eq!(l.execute(&mut fresh), "");
        // a line that scrolled out of the buffer
        let mut l = BoxList::default();
        l.read(&mut buf, &v, a, a, false, false);
        for _ in 0..30 {
            buf.write("x\r\n");
        }
        assert_eq!(l.execute(&mut buf), "");
    }

    #[test]
    fn board_of_a_list_from_its_heading() {
        // the heading after the prompt, with "@" and punctuation
        let buf = console(&["DB0FFM>", "Rubrik HAMRADIO@DL: ", "5 DL1ABC 01.01.25 Text"]);
        assert_eq!(list_board(&buf, row(&buf, "5 ")), "HAMRADIO");
        // the prompt line with the command as heading
        let buf = console(&["DB0FFM> l FUNK", "5 DL1ABC 01.01.25 Text"]);
        assert_eq!(list_board(&buf, row(&buf, "5 ")), "FUNK");
        // the line before the heading counts unless it is the prompt
        let buf = console(&["Liste fuer FUNK", "Nr Call Datum", "5 DL1ABC 01.01.25 Text"]);
        assert_eq!(list_board(&buf, row(&buf, "5 ")), "FUNK");
    }

    /// What the mailbox of PaxNet really sends: its lines are marked and their commands are
    /// understood there.
    #[test]
    fn the_lists_of_paxnet() {
        use paxcore::mailbox::{Board, Clock, Config, Mailbox, Memory, Store, text};
        let mut m = Mailbox::default();
        let boards = vec![Board::parse(b"ALL 90 Everything").unwrap()];
        m.set_config(Config {
            on: true,
            call: "DB0XYZ".into(),
            boards,
            max_size: 9999,
            ..Config::default()
        });
        m.enter(1, "DL1ABC", false);
        let (mut store, now) = (Memory::default(), Clock { unix: 1_798_614_120, offset: 3600 });
        let mut say = |line: &str| {
            let (mut ahead, mut said) = (line.as_bytes().to_vec(), String::new());
            loop {
                while let Some(t) = m.next(now, 1) {
                    said += &text::from_bytes(&t);
                }
                let tasks = m.take_tasks();
                if tasks.is_empty() && ahead.is_empty() {
                    return said;
                }
                for d in tasks.into_iter().filter_map(|t| store.perform(t)) {
                    m.done(d);
                }
                if m.takes(1) && !ahead.is_empty() {
                    let part: Vec<u8> = ahead.drain(..m.portion(1, &ahead)).collect();
                    m.input(now, 1, &part);
                }
            }
        };
        for (to, title) in [("all", "First"), ("dl2xyz", "Second"), ("all", "Third")] {
            say(&format!("s {to} {title}\rtext\r***end\r"));
        }
        // (what the user types stands behind the prompt)
        let shown = say("").to_string() + &say("c 1-\r") + &say("l all 1-\r");
        let lines: Vec<&str> = shown.split('\r').collect();
        let v = view();
        let mut buf = console(&lines);
        let rows = |of: &str| {
            (0..buf.rows as i32).filter(|&y| buf.line(y as usize).contains(of)).collect::<Vec<_>>()
        };
        let (check, list) = (rows(" > "), rows("DL1ABC 30.12.26 08:02"));
        assert_eq!((check.len(), list.len()), (3, 2), "{shown}");
        let marked = check.iter().chain(&list).all(|&y| checked(&buf, y) == LineType::Unchecked);
        assert!(marked, "{shown}");
        let mut l = BoxList::default();
        l.read(&mut buf, &v, check[1], check[1], false, false);
        l.read(&mut buf, &v, list[0], list[0], false, false);
        l.erase(&mut buf, &v, list[1], list[1], false, false);
        let commands = l.execute(&mut buf);
        assert_eq!(commands, "R DL2XYZ 1;R ALL 1;E ALL 2");
        let said = say(&(commands + "\r"));
        assert!(said.contains("Title: Second") && said.contains("Title: First"), "{said}");
        assert!(said.contains("1 message erased"), "{said}");
    }

    #[test]
    fn jumping_between_lists() {
        let v = view();
        let mut buf = console(&[
            "DB0FFM> l",
            "Board A:",
            "1 DL1ABC 01.01.25 Eins",
            "2 DL1ABC 01.01.25 Zwei",
            "DB0FFM> l",
            "Board B:",
            "3 DL1ABC 01.01.25 Drei",
            "DB0FFM> ",
        ]);
        let (one, three) = (row(&buf, "1 "), row(&buf, "3 "));
        // F11: the last list line
        BoxList::find_last_list(&mut buf, &v);
        assert_eq!(buf.caret(&v), (0, three));
        BoxList::find_prev_list(&mut buf, &v);
        assert_eq!(buf.caret(&v).1, one + 1);
        BoxList::find_prev_list(&mut buf, &v);
        assert_eq!(buf.caret(&v).1, one + 1, "no list before the first");
        BoxList::find_next_list(&mut buf, &v);
        assert_eq!(buf.caret(&v).1, three);
    }
}
