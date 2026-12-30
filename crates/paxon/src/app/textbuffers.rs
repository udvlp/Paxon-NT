//! The text of the consoles and the input lines across restarts and crashes.
//!
//! The core keeps the text of the consoles, a journal of each in `Text Buffers\JournalNN.pxj`
//! ([`paxcore::journal`]); at the start (and when the number of lines changes) the window
//! asks for it ([`App::request_journals`]) and fills its consoles with the lines that come
//! back ([`fill_console`]), wrapped as they were written.
//!
//! The text written ahead in a channel's input line, not sent yet, is kept as well, in
//! `InputNN.txt` (`ahead`, `encode_input`), written whenever the input line has changed;
//! an input line without such text has no file. The monitor's keeps the lines sent as well.

use std::path::{Path, PathBuf};
use std::time::Duration;

use paxcore::JournalLine;
use portable::time::Instant;
use widgets::console::Buffer;
use widgets::inputline::InputLine;
use widgets::window::Context;
use widgets::{Control, Fonts, Rect};

use super::{App, input_name};
use crate::forms::main::id as main_win;

/// The folder of the journals and the input lines in the program's data folder.
fn folder(data: &Path) -> PathBuf {
    paxon_base::paths::text_buffers(data)
}

/// The lines a console gets first, more than any window shows: through a relay, which passes on
/// a few 10 kB a second, they are there at once, a whole journal takes several seconds.
const FIRST: usize = 100;

/// How many journals the window asks the core for at a time as long as consoles have no text
/// yet; older lines come one page after the other, so that what the core tells meanwhile does
/// not wait behind them.
const AT_ONCE: usize = 2;

/// The older lines asked for at a time: at first, at most.
const OLDER: usize = 200;
const MOST: usize = 5000;
/// A page of older lines that comes faster than this makes the next one longer, one that takes
/// longer than that a shorter one.
const FAST: Duration = Duration::from_millis(250);
const SLOW: Duration = Duration::from_secs(1);

/// The journals to be fetched from the core: first the last lines of each, then the older ones.
#[derive(Debug)]
pub(super) struct Fetch {
    waiting: Vec<Want>,
    asked: Vec<Asked>,
    /// How many older lines are asked for next.
    older: usize,
}

impl Default for Fetch {
    fn default() -> Fetch {
        Fetch { waiting: Vec::new(), asked: Vec::new(), older: OLDER }
    }
}

/// Lines of a journal still to come: those before line `before`, None: the last ones.
#[derive(Clone, Copy, Debug)]
struct Want {
    console: paxcore::Console,
    before: Option<u64>,
}

#[derive(Debug)]
struct Asked {
    request: paxcore::RequestId,
    want: Want,
    count: usize,
    at: Instant,
}

/// Writes `lines` of a journal (oldest first) into `buf`, wrapped to its width as they were when
/// they were written: each piece with the colour of its kind and its time, the marks in the
/// gutter.
fn write_lines(buf: &mut Buffer, lines: &[JournalLine]) {
    let last = buf.rows as i32 - 1;
    for l in lines {
        let begun = buf.scrolled();
        for r in &l.runs {
            buf.text_color = super::channels::palette_index(r.kind);
            buf.write_at(&r.text, r.time);
        }
        // the cursor is on the last line, the line's first one above it by its wraps
        if let Some(m) = l.mark {
            let first = last - (buf.scrolled() - begun) as i32;
            buf.set_gutter_image(first.max(0), crate::resources::gutter_image(m));
        }
        if l.list {
            super::boxlist::mark_list_line(buf, last);
        }
        if let Some(t) = l.end {
            buf.write_at("\r\n", t);
        }
    }
}

/// The console `buf` with `lines` of a journal in place of its text; `more`: older ones follow
/// ([`put_older`]).
pub(super) fn fill_console(buf: &mut Buffer, lines: &[JournalLine], more: bool) {
    let mut fresh = buf.emptied();
    if more {
        fresh.count_from(fresh.rows as u32);
    }
    write_lines(&mut fresh, lines);
    *buf = fresh;
}

/// The console `buf` with `lines` of its journal, those before the ones it has, above its text.
fn put_older(buf: &mut Buffer, lines: &[JournalLine]) {
    // (no longer than what they take at most: a console may have 30 000 lines)
    let chars = |l: &JournalLine| l.runs.iter().map(|r| r.text.chars().count()).sum::<usize>();
    let rows = 1 + lines.iter().map(|l| 1 + chars(l) / buf.cols.max(1)).sum::<usize>();
    let mut older = Buffer::new(buf.cols, rows.min(buf.rows));
    write_lines(&mut older, lines);
    buf.put_above(older);
}

/// The folder of the input lines of the core the window runs on, in the program's data folder
/// `data`: those of this computer's core next to its journals, those of a core on another
/// computer (`remote`: its [`crate::link::CoreChoice::place`]) in a folder of their own, so
/// that what is written ahead stays with the core it was written for.
pub fn input_folder(data: &Path, remote: Option<&str>) -> PathBuf {
    let dir = folder(data);
    let Some(place) = remote else { return dir };
    let name: String = place
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    dir.join("Remote").join(name)
}

/// The file of the input line of channel `no`.
fn input_file(dir: &Path, no: usize) -> PathBuf {
    dir.join(format!("Input{no:02X}.txt"))
}

const INPUT_MAGIC: &str = "PXIN 1";

/// The file of an input line: a line `PXIN 1`, a line of the lengths (in chars) of the runs of
/// new and sent text, alternating, starting with new text, then the text itself (UTF-8, lines
/// broken with LF).
fn encode_input(text: &str, sent: &[bool]) -> String {
    let mut runs = Vec::new();
    let (mut kind, mut n) = (false, 0usize);
    for &s in sent {
        if s != kind {
            runs.push(n);
            (kind, n) = (s, 0);
        }
        n += 1;
    }
    runs.push(n);
    let runs: Vec<String> = runs.iter().map(usize::to_string).collect();
    format!("{INPUT_MAGIC}\n{}\n{text}", runs.join(" "))
}

/// The text and which of its chars were sent, from a file [`encode_input`] made; None if it
/// is none.
fn decode_input(file: &str) -> Option<(&str, Vec<bool>)> {
    let rest = file.strip_prefix(INPUT_MAGIC)?.strip_prefix('\n')?;
    let (runs, text) = rest.split_once('\n')?;
    let mut sent = Vec::new();
    for (i, n) in runs.split(' ').enumerate() {
        let n: usize = n.parse().ok()?;
        // never more marks than the text has bytes (a damaged file)
        if n > text.len().saturating_sub(sent.len()) {
            return None;
        }
        sent.extend(std::iter::repeat_n(i % 2 == 1, n));
    }
    Some((text, sent))
}

/// The input lines of the main window `form` get the text written ahead in them before, in
/// the folder `dir` of the core ([`input_folder`]; none: nothing is kept), in place of what
/// they have; the files of channels no longer there are removed.
pub fn load_input_lines(form: &mut Control, dir: Option<&Path>, channels: usize) {
    let Some(dir) = dir else { return };
    for no in 0..=channels {
        load_input(form, dir, no);
    }
    for no in channels + 1..=255 {
        let _ = portable::fs::remove_file(input_file(dir, no));
    }
}

/// The input line of channel `no` of the main window `form` gets the text written ahead in it
/// in the folder `dir`, in place of what it has.
pub(super) fn load_input(form: &mut Control, dir: &Path, no: usize) {
    let Some(il) = form.find_mut(&input_name(no)).and_then(|c| c.input_line_mut()) else {
        return;
    };
    let file = portable::fs::read_to_string(input_file(dir, no)).unwrap_or_default();
    match decode_input(&file) {
        Some((text, sent)) => il.restore(text, &sent),
        None => il.restore("", &[]),
    }
}

/// The input lines of the main window `form`, laid out, scrolled to their caret: at the end of
/// the text kept from before the restart, so that its last line is in view with the caret.
/// The hidden ones (the channels not active) are not laid out; they are scrolled for the area
/// of the one shown, which they take when their channel becomes the active one.
pub fn input_lines_to_caret(form: &mut Control, fonts: &Fonts, channels: usize) {
    let shown = (0..=channels)
        .filter_map(|no| form.find(&input_name(no)))
        .find(|c| c.visible)
        .map(|c| Rect::new(0, 0, c.rect.w, c.rect.h));
    for no in 0..=channels {
        let Some(c) = form.find_mut(&input_name(no)) else { continue };
        let own = Rect::new(0, 0, c.rect.w, c.rect.h);
        let r = if c.visible { own } else { shown.unwrap_or(own) };
        let face = c.face(fonts);
        if let Some(il) = c.input_line_mut() {
            il.scroll_to_caret(&face, r);
        }
    }
}

/// The part of an input line kept across a restart, the text written ahead: the paragraphs
/// with text not yet sent, each whole (a paragraph sent in part keeps its sent part, marked),
/// with which chars of them were sent; None if all was sent. What was sent is the session's
/// past, which the input line keeps all session long, but not across a restart. With
/// `sent_too` the paragraphs sent are kept as well: the monitor's, UI frames (a beacon, a
/// position), are sent again and again. Of more than `KEPT_LINES` paragraphs, the last ones.
fn ahead(text: &str, sent: &[bool], sent_too: bool) -> Option<(String, Vec<bool>)> {
    let chars: Vec<char> = text.chars().collect();
    let is_sent = |i: usize| sent.get(i).copied().unwrap_or(false);
    let mut paragraphs = Vec::new();
    let mut start = 0;
    for end in (0..=chars.len()).filter(|&i| i == chars.len() || chars[i] == '\n') {
        if (start..end).any(|i| sent_too || !is_sent(i)) {
            paragraphs.push(start..end);
        }
        start = end + 1;
    }
    let skip = paragraphs.len().saturating_sub(KEPT_LINES);
    let (mut kept, mut marks) = (String::new(), Vec::new());
    for p in paragraphs.into_iter().skip(skip) {
        if !marks.is_empty() {
            kept.push('\n');
            marks.push(false);
        }
        kept.extend(&chars[p.clone()]);
        marks.extend(p.map(is_sent));
    }
    (!marks.is_empty()).then_some((kept, marks))
}

/// The most lines of an input line kept across a restart.
const KEPT_LINES: usize = 20;

/// Writes the text of input line `il` to keep ([`ahead`]) to `path` (none: no file); a failure
/// is logged.
fn write_input(path: &Path, il: &InputLine, sent_too: bool) {
    let result = match ahead(il.text(), &il.sent(), sent_too) {
        None => match portable::fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        },
        Some((text, sent)) => path
            .parent()
            .map_or(Ok(()), portable::fs::create_dir_all)
            .and_then(|()| portable::fs::write(path, encode_input(&text, &sent))),
    };
    if let Err(e) = result {
        crate::log::error(format_args!("{}: {e}", path.display()));
    }
}

impl App {
    /// The highest channel that has a journal in the data folder `data` (the monitor, 0,
    /// does not count): for a start that does not know the number of channels, see
    /// `crate::setup::Loaded::keep_buffered_channels`.
    #[cfg(test)]
    pub fn highest_text_buffer(data: &Path) -> Option<usize> {
        paxcore::journal::highest_channel(&folder(data))
    }

    /// The file of the input line of a channel removed (the core removes its journal).
    pub(super) fn remove_text_buffer(&mut self, no: usize) {
        if let Some(c) = self.model.channels.get_mut(no) {
            c.input_written = None;
        }
        if let Some(dir) = &self.inputs {
            let _ = portable::fs::remove_file(input_file(dir, no));
        }
    }

    /// Asks the core for its state (`Event::Snapshot`), the output of all consoles and their
    /// journals, and a core of its own for its settings: what a client asks for when it
    /// starts.
    pub(super) fn request_state(&mut self) {
        let request = self.new_request();
        self.core.send(paxcore::Command::Snapshot { request });
        self.core.send(paxcore::Command::Subscribe { channels: None, monitor: true });
        self.request_core_settings();
        self.request_journals();
    }

    /// Fetches the journals of all consoles from the core, as many lines as they keep, in pages,
    /// those of the active channel first; they come back as `Event::JournalPage`
    /// ([`App::journal_came`]).
    pub(super) fn request_journals(&mut self) {
        self.journals = Fetch::default();
        self.add_journals(0, self.model.channel_count());
        self.next_journals();
    }

    /// Empties the consoles: their text is that of a core the window has left, and that of the
    /// new one comes one channel after the other.
    pub(super) fn clear_consoles(&mut self, cx: &mut Context) {
        let Some(root) = cx.find(main_win::FORM).and_then(|id| cx.get(id)) else { return };
        for no in 0..=self.model.channel_count() {
            if let Some(buf) = root.find_mut(&self.console_of(no)).and_then(|c| c.console_mut()) {
                *buf = buf.emptied();
            }
        }
    }

    /// The journals of the consoles `from` to `to` are to be fetched too.
    fn add_journals(&mut self, from: usize, to: usize) {
        let new = paxcore::Console::up_to(to).filter(|c| c.index() >= from);
        self.journals.waiting.extend(new.map(|console| Want { console, before: None }));
    }

    /// The number of channels has changed from `old` to `new`: the text of new ones is fetched
    /// (a core with more channels than the one before has some), that of gone ones is not.
    pub(super) fn journals_of_channels(&mut self, old: usize, new: usize) {
        self.journals.waiting.retain(|w| w.console.index() <= new);
        self.add_journals(old + 1, new);
        self.next_journals();
    }

    /// Asks for the next pages of the journals: the last lines of each before the older ones, the
    /// active channel's before the others. Without a connection they wait: for it to come back,
    /// or for the state asked anew ([`App::request_state`]).
    pub(super) fn next_journals(&mut self) {
        let active = self.model.active;
        loop {
            let waiting = self.journals.waiting.iter().enumerate();
            let Some((i, &want)) = waiting.min_by_key(|(_, w)| {
                let no = w.console.index();
                (w.before.is_some(), no != active, no)
            }) else {
                return;
            };
            let (count, at_once) = match want.before {
                None => (FIRST, AT_ONCE),
                Some(_) => (self.journals.older, 1),
            };
            if self.journals.asked.len() >= at_once {
                return;
            }
            let request = self.new_request();
            let Want { console: channel, before } = want;
            if !self.core.send(paxcore::Command::JournalPage { request, channel, before, count }) {
                return;
            }
            self.journals.waiting.remove(i);
            self.journals.asked.push(Asked { request, want, count, at: Instant::now() });
        }
    }

    /// The page of a journal asked for with `request` has come: into its console in the main
    /// window `root`, and the next is asked for. One nobody waits for any more is left.
    pub(super) fn journal_came(
        &mut self,
        root: Option<&mut Control>,
        request: paxcore::RequestId,
        lines: &[JournalLine],
    ) {
        let Some(i) = self.journals.asked.iter().position(|a| a.request == request) else { return };
        let Asked { want, count, at, .. } = self.journals.asked.remove(i);
        let name = self.console_of(want.console.index());
        if let Some(buf) = root.and_then(|r| r.find_mut(&name)).and_then(|c| c.console_mut()) {
            // (a page not full: the journal begins with it)
            let begins = lines.len() < count;
            if want.before.is_none() {
                fill_console(buf, lines, !begins);
            } else {
                put_older(buf, lines);
                let older = &mut self.journals.older;
                match at.elapsed() {
                    t if t < FAST => *older = (*older * 2).min(MOST),
                    t if t > SLOW => *older = (*older / 2).max(FIRST),
                    _ => {}
                }
            }
            if let Some(first) = lines.first().filter(|_| !begins && buf.room() > 0) {
                self.journals.waiting.push(Want { before: Some(first.no), ..want });
            }
        }
        self.next_journals();
    }

    /// The text of the console of channel `no` is cleared: nothing of its journal is to come any
    /// more.
    pub(super) fn journal_cleared(&mut self, no: usize) {
        self.journals.waiting.retain(|w| w.console.index() != no);
        self.journals.asked.retain(|a| a.want.console.index() != no);
        self.next_journals();
    }

    /// Writes the input lines of the main window `root` whose text or colours have changed
    /// since they were last written (the first time: all of them).
    fn save_inputs(&mut self, root: &Control) {
        let Some(dir) = self.inputs.clone() else { return };
        for (no, channel) in self.model.channels.iter_mut().enumerate() {
            let Some(il) = root.find(&input_name(no)).and_then(|c| c.input_line()) else {
                continue;
            };
            let written = &mut channel.input_written;
            if written.as_ref().is_some_and(|(t, c)| t == il.text() && c == il.colors()) {
                continue;
            }
            // a file that could not be written is tried again with the next change only
            write_input(&input_file(&dir, no), il, no == 0);
            *written = Some((il.text().to_string(), il.colors().to_vec()));
        }
    }

    /// Writes the input lines whose text has changed, after an event.
    pub fn save_input_lines(&mut self, cx: &mut Context) {
        if self.inputs.is_none() {
            return;
        }
        let Some(id) = cx.find(main_win::FORM) else { return };
        if let Some(root) = cx.get(id) {
            let root: &Control = root;
            self.save_inputs(root);
        }
    }

    /// At the end of the program: the input lines of the main window as it closed.
    #[cfg(not(target_family = "wasm"))]
    pub(super) fn save_input_lines_of(&mut self, root: &Control) {
        if self.inputs.is_some() {
            self.save_inputs(root);
        }
    }

    /// The input lines of the main window get the text written ahead for the core the window
    /// runs on, with the caret at its end in view: at the start (`start`: the files of
    /// channels the core does not have go), and after another core.
    pub(super) fn load_inputs(&mut self, cx: &mut Context, start: bool) {
        let Some(main) = cx.find(main_win::FORM) else { return };
        let fonts = cx.fonts();
        let channels = self.model.channel_count();
        if let Some(root) = cx.get(main) {
            match self.inputs.as_deref() {
                Some(dir) if !start => (0..=channels).for_each(|no| load_input(root, dir, no)),
                dir => load_input_lines(root, dir, channels),
            }
            input_lines_to_caret(root, fonts, channels);
            let root: &Control = root;
            // what they show now is what the files have
            for (no, channel) in self.model.channels.iter_mut().enumerate() {
                channel.input_written = root
                    .find(&input_name(no))
                    .and_then(|c| c.input_line())
                    .map(|il| (il.text().to_string(), il.colors().to_vec()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paxcore::testing::ch;

    fn text(b: &Buffer) -> Vec<String> {
        (0..b.rows).map(|y| b.line(y)).collect()
    }

    #[test]
    fn input_files_written_and_read_back() {
        let sent = [false, false, true, true, true, false, false];
        let file = encode_input("ab\ncd\te", &sent);
        assert_eq!(file, "PXIN 1\n2 3 2\nab\ncd\te");
        assert_eq!(decode_input(&file), Some(("ab\ncd\te", sent.to_vec())));
        assert_eq!(decode_input(&encode_input("", &[])), Some(("", vec![])));
        assert_eq!(decode_input(&encode_input("ab", &[true, true])), Some(("ab", vec![true; 2])));
        // not a file of ours, or damaged: nothing
        assert_eq!(decode_input("Hallo"), None);
        assert_eq!(decode_input("PXIN 1\nx\nab"), None);
        assert_eq!(decode_input("PXIN 1\n99999999999\nab"), None);
    }

    #[test]
    fn the_paragraphs_not_sent_are_kept() {
        let marks = |s: &str| s.chars().map(|c| c == 's').collect::<Vec<_>>();
        // sent before and after: dropped
        let got = ahead("alt\nneu\nauch", &marks("sss.nnn.ssss"), false);
        assert_eq!(got, Some(("neu".into(), marks("nnn"))));
        let got = ahead("a\nalt\nb\n", &marks("n.sss.n."), false);
        assert_eq!(got, Some(("a\nb".into(), marks("n.n"))));
        // a paragraph sent only in part is kept whole
        let got = ahead("alt\nhalb", &marks("sss.ssnn"), false);
        assert_eq!(got, Some(("halb".into(), marks("ssnn"))));
        // all sent, the empty new paragraph after it included: nothing
        assert_eq!(ahead("alt\n", &marks("sssn"), false), None);
        assert_eq!(ahead("", &[], false), None);
        assert_eq!(ahead("neu", &marks("nnn"), false), Some(("neu".into(), marks("nnn"))));
        // the monitor's: what was sent too, marked; empty paragraphs not
        let got = ahead("alt\n\nneu\n", &marks("sss..nnn."), true);
        assert_eq!(got, Some(("alt\nneu".into(), marks("sss.nnn"))));
        assert_eq!(ahead("\n", &marks("."), true), None);
        // of more lines, the last 20
        let lines: Vec<String> = (1..=25).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        let (kept, sent) = ahead(&text, &vec![false; text.chars().count()], false).unwrap();
        assert_eq!(kept, lines[5..].join("\n"));
        assert_eq!(sent.len(), kept.chars().count());
    }

    /// A console of `rows` lines that took `events` as they came, as the window does.
    fn live_of(events: &[(paxcore::Event, i64)], rows: usize) -> Buffer {
        use paxcore::Event;
        let mut live = Buffer::new(80, rows);
        for (e, time) in events {
            match e {
                Event::Output { kind, text, .. } => {
                    live.text_color = super::super::channels::palette_index(*kind);
                    live.write_at(&text.replace('\n', "\r\n"), *time);
                }
                Event::LineMark { mark, .. } => {
                    live.set_gutter_image(live.cursor_y(), crate::resources::gutter_image(*mark))
                }
                Event::BoxListLine { .. } => {
                    let y = live.cursor_y() - 1;
                    super::super::boxlist::mark_list_line(&mut live, y)
                }
                _ => {}
            }
        }
        live
    }

    /// A console filled from the journal of what the core wrote is the console that took it
    /// as it came: the same wrapped lines, colours, times and marks.
    #[test]
    fn a_console_filled_from_its_journal_is_as_written() {
        use paxcore::{Event, LineMark, OutputKind as K};
        let out = |kind, text: &str| Event::Output { channel: ch(1), kind, text: text.into() };
        let long: String = (0..200).map(|i| char::from(b'a' + (i % 26) as u8)).collect();
        let events = [
            (Event::LineMark { channel: ch(1), mark: LineMark::Connected }, 100),
            (out(K::Status, "*** Verbunden mit DB0ABC\n"), 100),
            (out(K::Received, &format!("{long}\n")), 101),
            (out(K::Received, "abc"), 102),
            (out(K::Sent, "def\n\n"), 103),
            (out(K::Received, "12 DL1ABC 14.03.24 Erste\n"), 104),
            (Event::BoxListLine { channel: ch(1) }, 104),
            (out(K::Info, "offen"), 105),
        ];
        let live = live_of(&events, 12);
        let mut journal = paxcore::journal::Journal::new(12);
        for (e, time) in &events {
            journal.take(e, *time);
        }
        let mut filled = Buffer::new(80, 12);
        fill_console(&mut filled, &journal.page(None, 12), false);
        assert_eq!(text(&filled), text(&live));
        for y in 0..12 {
            assert_eq!(filled.cells(y), live.cells(y), "line {y}");
            assert_eq!(filled.header(y as i32), live.header(y as i32), "line {y}");
        }
        assert_eq!(filled.cursor_x(), live.cursor_x());
        assert_eq!(filled.header(4).unwrap().image, 5, "{:?}", text(&live));

        // in pages, text written meanwhile: the same, but for the numbers of the lines
        for rows in [9, 12, 40] {
            let mut live = live_of(&events, rows);
            let mut filled = Buffer::new(80, rows);
            let page = journal.page(None, 2);
            fill_console(&mut filled, &page, true);
            for b in [&mut live, &mut filled] {
                b.write_at("gestoert\r\nund weiter", 106);
            }
            let mut before = page[0].no;
            while filled.room() > 0 {
                let page = journal.page(Some(before), 2);
                let Some(first) = page.first() else { break };
                before = first.no;
                put_older(&mut filled, &page);
            }
            assert_eq!(text(&filled), text(&live), "{rows} lines");
            let last = rows as i32 - 1;
            for y in (0..=last).filter(|&y| filled.line_length(y) > 0) {
                let (f, l) = (filled.header(y).unwrap(), live.header(y).unwrap());
                assert_eq!(f, widgets::console::LineHeader { abs_no: f.abs_no, ..l }, "line {y}");
                assert_eq!(filled.last_abs_no() - f.abs_no, (last - y) as u32, "line {y}");
                assert_eq!(filled.cells(y as usize), live.cells(y as usize), "line {y}");
            }
        }
    }

    #[test]
    fn a_kept_input_shows_its_end_with_the_caret() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let config = config::Config::default();
        let data = tempfile::tempdir().unwrap();
        let lines: Vec<String> = (1..=60).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        portable::fs::create_dir_all(folder(data.path())).unwrap();
        let file = encode_input(&text, &vec![false; text.chars().count()]);
        portable::fs::write(input_file(&folder(data.path()), 1), file).unwrap();
        let caret_in_view = |scrolled: bool| {
            let mut form = forms.load(main_win::FORM, &fonts).unwrap();
            super::super::build_main_window(&mut form, &fonts, &config);
            load_input_lines(&mut form, Some(&folder(data.path())), 2);
            if scrolled {
                input_lines_to_caret(&mut form, &fonts, 2);
            }
            let c = form.find(&input_name(1)).unwrap();
            let il = c.input_line().unwrap();
            // the caret in the empty line after the text
            assert_eq!(il.text(), format!("{text}\n"));
            let r = Rect::new(0, 0, c.rect.w, c.rect.h);
            let caret = il.caret_rect(&c.face(&fonts), r);
            caret.y >= 0 && caret.y + caret.h <= r.h
        };
        // the caret at the end, below the lines shown until scrolled to
        assert!(!caret_in_view(false));
        assert!(caret_in_view(true));
    }

    /// The input line of a channel not active at the start shows the end of its kept text when
    /// the channel is switched to, the view full of it (not scrolled for its hidden size, with
    /// only the empty last line in view).
    #[test]
    fn a_kept_input_of_another_channel_shows_its_end_too() {
        let fonts = crate::resources::fonts();
        let forms = crate::Forms::default();
        let config = config::Config::default();
        let data = tempfile::tempdir().unwrap();
        let lines: Vec<String> = (1..=60).map(|i| format!("Zeile {i}")).collect();
        let text = lines.join("\n");
        portable::fs::create_dir_all(folder(data.path())).unwrap();
        let file = encode_input(&text, &vec![false; text.chars().count()]);
        let mut form = forms.load(main_win::FORM, &fonts).unwrap();
        super::super::build_main_window(&mut form, &fonts, &config);
        // an input panel of several lines
        form.rect.h += 200;
        form.find_mut(main_win::INPUT).unwrap().rect.h = 120;
        form.layout(&fonts);
        // the channel not active at the start
        let other = (1..=2).find(|&no| !form.find(&input_name(no)).unwrap().visible).unwrap();
        let active = 3 - other;
        portable::fs::write(input_file(&folder(data.path()), other), file).unwrap();
        load_input_lines(&mut form, Some(&folder(data.path())), 2);
        input_lines_to_caret(&mut form, &fonts, 2);
        // switched to it
        form.find_mut(&input_name(active)).unwrap().visible = false;
        form.find_mut(&input_name(other)).unwrap().visible = true;
        form.layout(&fonts);
        let c = form.find(&input_name(other)).unwrap();
        let face = c.face(&fonts);
        let r = Rect::new(0, 0, c.rect.w, c.rect.h);
        let caret = c.input_line().unwrap().caret_rect(&face, r);
        assert!(r.h >= 4 * face.height(), "{r:?}");
        // the caret in the last line of the view, the lines above it shown
        assert!(caret.y + caret.h <= r.h && caret.y + 2 * caret.h > r.h, "{caret:?} in {r:?}");
    }

    /// A settings file that cannot be read gives the default number of channels; the
    /// channels with a journal are kept (the core would remove the journals of the channels
    /// above), also at the next start, which reads the settings saved by this one.
    #[test]
    fn buffers_survive_a_start_with_settings_that_could_not_be_read() {
        let file = |dir: &Path, no: usize| dir.join(format!("Journal{no:02X}.pxj"));
        let data = tempfile::tempdir().unwrap();
        let dir = folder(data.path());
        assert_eq!(App::highest_text_buffer(data.path()), None);
        portable::fs::create_dir_all(&dir).unwrap();
        portable::fs::write(file(&dir, 0), b"monitor").unwrap();
        assert_eq!(App::highest_text_buffer(data.path()), None, "the monitor is no channel");
        for no in 1..=12 {
            portable::fs::write(file(&dir, no), b"text").unwrap();
        }
        // a buffer of an earlier version, not yet taken over
        portable::fs::write(dir.join("Buffer0E.pxm"), b"text").unwrap();
        assert_eq!(App::highest_text_buffer(data.path()), Some(14));
        let settings = data.path().join(config::FILE_NAME);
        portable::fs::write(&settings, b"= 1\n").unwrap();
        // two starts: the first with the damaged file, the second with what the first saved
        for start in 0..2 {
            let mut loaded = crate::setup::load_config(Some(settings.clone()), None);
            assert_eq!(loaded.channels_unknown(), start == 0);
            loaded.keep_buffered_channels();
            let channels = loaded.config.general.channels;
            assert_eq!(channels, 14, "start {start}");
            loaded.config.save(loaded.path.as_deref().unwrap()).unwrap();
        }
    }
}
