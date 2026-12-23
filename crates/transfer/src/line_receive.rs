//! Text files received line by line: 7Plus and GoText. The received lines are stored with the
//! line end of the system ([`LINE_END`]).
//!
//! Neither format announces a size that could be relied on, so the receiver has limits of its
//! own: a line without end is not collected beyond [`Limits::line`], a 7Plus part ends as
//! aborted once it has clearly more lines than its header said, and no file grows beyond
//! [`Limits::text_file`].

use std::path::PathBuf;
use std::time::Instant;

use crate::common::*;
use crate::session::{Core, Finish, Machine, Session};
use crate::storage::{DiskStorage, PartialFile, Storage};

/// Header line that starts a 7Plus file.
pub const HEADER_7PLUS: &[u8] = b" go_7+. ";
/// Header lines that start a GoText file.
pub const HEADER_GOTEXT: &[u8] = b" go_text. ";
pub const HEADER_GOINFO: &[u8] = b" go_info. ";

/// Receiving a 7Plus file or a GoText file into the reception folder.
pub struct LineReceive<S: Storage = DiskStorage> {
    kind: LineKind,
    line: Vec<u8>,
    storage: S,
    file: Option<S::Partial>,
    path: Option<PathBuf>,
    echo: bool,
    lines: u64,
    /// 7Plus: more lines than this end the reception as aborted.
    max_lines: u64,
    /// Bytes written to the file.
    written: u64,
    /// GoText: the start of the line being received is written already (it was longer than
    /// [`Limits::line`]).
    partial: bool,
    /// What came after the last line, for the text stream.
    leftover: Vec<u8>,
    /// 7Plus: the last lines received, each no line of a part. They are stored once such a
    /// line follows; [`FOREIGN_LINES`] of them end the reception and are text.
    foreign: Vec<Vec<u8>>,
    /// 7Plus: ended by lines that are none of the part; the part stays as far as it came.
    cut: bool,
}

/// Lines in a row that are none of a 7Plus part, after which the part is over: the sender has
/// broken it off (the box shows its prompt and what is asked of it).
const FOREIGN_LINES: usize = 3;

/// Whether `line` looks like one of a 7Plus part, damaged or not: 69 characters without a
/// blank, or the line with the full name.
fn is_part_line(line: &[u8]) -> bool {
    (60..=80).contains(&line.len()) && (line[0] == b'/' || !line.iter().any(|&b| b <= b' '))
}

/// Lines a 7Plus part may have beyond those its header announces (the lines around the code
/// lines, and some tolerance).
const SEVEN_PLUS_EXTRA_LINES: u64 = 16;

/// The lines a 7Plus part may have: those of the header and [`SEVEN_PLUS_EXTRA_LINES`]. A
/// header without a readable count allows the largest count the header field can hold.
fn seven_plus_max_lines(header_lines: i32) -> u64 {
    let lines = if header_lines > 0 { header_lines as u64 } else { 0xFFFF / 64 };
    lines + SEVEN_PLUS_EXTRA_LINES
}

/// A parsed 7Plus header line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SevenPlusHeader {
    pub part: i32,
    pub parts: i32,
    pub file_name: Vec<u8>,
    /// Expected lines (character count / 64).
    pub lines: i32,
}

/// Fixed columns of ` go_7+. ppp of qqq name________ ...cccc`.
pub fn parse_7plus_header(line: &[u8]) -> SevenPlusHeader {
    let h = line.strip_suffix(b"\r").unwrap_or(line);
    let copy = |from: usize, n: usize| -> &[u8] {
        let a = (from - 1).min(h.len());
        &h[a..(a + n).min(h.len())]
    };
    let part = str_to_int_def(&ansi(copy(9, 3)), -1);
    let parts = str_to_int_def(&ansi(copy(16, 3)), -1);
    let name = ansi(copy(20, 12));
    let chars = str_to_int_def(&format!("${}", ansi(copy(41, 4))), 0);
    SevenPlusHeader {
        part,
        parts,
        file_name: to_ansi(name.trim_matches(|c: char| c <= ' ')),
        lines: chars / 64,
    }
}

impl LineReceive {
    /// Starts 7Plus reception after a ` go_7+. ` header line.
    pub fn start_7plus(header_line: &[u8], ctx: Context) -> (Session<Self>, Output) {
        let storage = DiskStorage::new(&ctx);
        Self::start_7plus_in(header_line, ctx, storage)
    }

    /// Starts GoText reception after a ` go_text. ` or ` go_info. ` header line. Files with
    /// the extension COR or ERR are not shown while received.
    pub fn start_gotext(header_line: &[u8], ctx: Context) -> (Session<Self>, Output) {
        let storage = DiskStorage::new(&ctx);
        Self::start_gotext_in(header_line, ctx, storage)
    }
}

impl<S: Storage> LineReceive<S> {
    /// [`LineReceive::start_7plus`], the file in `storage`.
    pub fn start_7plus_in(header_line: &[u8], ctx: Context, storage: S) -> (Session<Self>, Output) {
        let mut out = Output::default();
        out.push(Action::Sound(Sound::Start));
        let header = header_line.strip_suffix(b"\r").unwrap_or(header_line);
        let h = parse_7plus_header(header);
        // Part numbers are three decimal digits, the extension has two hex digits; a header
        // with anything else in these columns is stored like a single part.
        let ext = if h.parts == 1 || !(0..=0xFF).contains(&h.part) {
            ".7pl".to_string()
        } else {
            format!(".p{:02X}", h.part)
        };
        let name = change_ext(&ansi(&h.file_name), &ext);
        let name = receive_file_name(&to_ansi(&name), &format!("7plus{ext}"), &ctx.reception_dir);
        let mut me = Self::new(LineKind::SevenPlus, storage);
        me.max_lines = seven_plus_max_lines(h.lines);
        if let Ok(mut f) = me.storage.create_text(&name) {
            me.path = Some(f.path().to_path_buf());
            if f.append(header).and_then(|_| f.append(LINE_END.as_bytes())).is_ok() {
                me.file = Some(f);
                me.written = (header.len() + LINE_END.len()) as u64;
            } else {
                me.storage.discard(f);
            }
        }
        let mut s = Session::new(ctx, me);
        s.step(&mut out, |me, c, o| {
            if me.file.is_none() {
                c.end(EndReason::Finished);
            }
            c.progress.set_total(h.lines.max(0) as u64);
            c.progress.set(0, o);
        });
        (s, out)
    }

    /// [`LineReceive::start_gotext`], the file in `storage`.
    pub fn start_gotext_in(
        header_line: &[u8],
        ctx: Context,
        storage: S,
    ) -> (Session<Self>, Output) {
        let mut out = Output::default();
        let mut me = Self::new(LineKind::GoText, storage);
        let mut h = header_line.strip_suffix(b"\r").unwrap_or(header_line);
        if !h.is_empty() {
            if h[0] == b' ' {
                h = &h[1..];
            }
            if let Some(p) = h.iter().position(|&b| b == b' ') {
                let name = receive_file_name(&h[p + 1..], "gotext.txt", &ctx.reception_dir);
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_default();
                me.echo = !(ext == "COR" || ext == "ERR");
                if let Ok(f) = me.storage.create_text(&name) {
                    me.path = Some(f.path().to_path_buf());
                    me.file = Some(f);
                }
            }
        }
        out.push(Action::Sound(Sound::Start));
        let mut s = Session::new(ctx, me);
        s.step(&mut out, |me, c, _| {
            if me.file.is_none() {
                c.end(EndReason::Finished);
            }
        });
        (s, out)
    }

    fn new(kind: LineKind, storage: S) -> Self {
        Self {
            kind,
            storage,
            line: Vec::new(),
            file: None,
            path: None,
            echo: true,
            lines: 0,
            max_lines: seven_plus_max_lines(0),
            written: 0,
            partial: false,
            leftover: Vec::new(),
            foreign: Vec::new(),
            cut: false,
        }
    }

    /// The part is over without its end line: the lines held back and `rest` are text.
    fn cut_off(&mut self, core: &mut Core, rest: &[u8]) {
        self.cut = true;
        self.leftover = self.foreign_text();
        self.leftover.extend_from_slice(rest);
        core.end(EndReason::Finished);
    }

    /// The lines of [`Self::foreign`] as they came.
    fn foreign_text(&mut self) -> Vec<u8> {
        self.foreign.drain(..).flat_map(|l| l.into_iter().chain(*b"\r")).collect()
    }

    /// The file being written.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    /// Writes a received line; false after a write error: it is reported and the reception
    /// ends as aborted (the file is not saved). The same when the file gets larger than
    /// [`Limits::text_file`].
    fn write_line(&mut self, core: &mut Core, line: &[u8], out: &mut Output) -> bool {
        self.write(core, line, LINE_END.as_bytes(), out)
    }

    /// Writes `text` and `end` (a line end, or nothing after a part of a line).
    fn write(&mut self, core: &mut Core, text: &[u8], end: &[u8], out: &mut Output) -> bool {
        let Some(f) = self.file.as_mut() else { return true };
        if let Err(e) = f.append(text).and_then(|_| f.append(end)) {
            out.prompt(Notice::WriteError(e.to_string()));
            core.end(EndReason::Aborted);
            return false;
        }
        self.written += (text.len() + end.len()) as u64;
        if self.written > core.limits.text_file {
            core.end(EndReason::Aborted);
            return false;
        }
        true
    }

    /// The LF of a line end CR LF: it does not belong to the next line.
    fn skip_line_feed(&self, rest: &mut &[u8]) {
        if self.line.is_empty()
            && !self.partial
            && let Some(r) = rest.strip_prefix(b"\n")
        {
            *rest = r;
        }
    }

    fn receive_7plus(&mut self, core: &mut Core, mut rest: &[u8], out: &mut Output, now: Instant) {
        while !rest.is_empty() {
            self.skip_line_feed(&mut rest);
            let chunk = next_line(&mut rest);
            self.line.extend_from_slice(&chunk);
            let l = self.line.len();
            if l >= 1 && self.line[l - 1] == b'\r' {
                core.rate.transfer(l, now);
                self.line.pop();
                let line = std::mem::take(&mut self.line);
                let end = line.starts_with(b" stop_7+.") || line.starts_with(b"*** ");
                // the next part begins: this one will not go on
                let next = line.starts_with(HEADER_7PLUS);
                if next || !(l <= 1 || end || is_part_line(&line)) {
                    self.foreign.push(line);
                    if next || self.foreign.len() >= FOREIGN_LINES {
                        self.cut_off(core, rest);
                        return;
                    }
                    continue;
                }
                let held = std::mem::take(&mut self.foreign);
                self.lines += held.len() as u64;
                if !held.iter().chain([&line]).all(|l| self.write_line(core, l, out)) {
                    break;
                }
                if l <= 1 {
                    core.end(EndReason::Finished);
                    break;
                }
                if end {
                    let mut shown = line;
                    shown.push(b'\r');
                    out.push(Action::ShowReceived(shown));
                    core.end(EndReason::Finished);
                    break;
                }
                self.lines += 1;
                core.progress.set(self.lines, out);
                if self.lines > self.max_lines {
                    // not the part the header announced
                    core.end(EndReason::Aborted);
                    break;
                }
            } else if l > core.limits.line {
                // no line of a 7Plus file is that long
                self.line.clear();
                core.end(EndReason::Aborted);
                break;
            }
        }
        self.leftover = rest.to_vec();
    }

    fn receive_gotext(&mut self, core: &mut Core, mut rest: &[u8], out: &mut Output, now: Instant) {
        while !rest.is_empty() {
            self.skip_line_feed(&mut rest);
            let s = next_line(&mut rest);
            if self.echo {
                out.push(Action::ShowReceived(s.clone()));
            }
            self.line.extend_from_slice(&s);
            let l = self.line.len();
            if l >= 1 && self.line[l - 1] == b'\r' {
                core.rate.transfer(l, now);
                self.line.pop();
                let line = std::mem::take(&mut self.line);
                // the end of a line whose start is written already is no line of its own
                let whole = !std::mem::take(&mut self.partial);
                if whole
                    && l >= 2
                    && (line.starts_with(b" stop_text.")
                        || line.starts_with(b" stop_info.")
                        || line.starts_with(b"*** "))
                {
                    if !self.echo {
                        out.push(Action::ShowReceived(s));
                    }
                    core.end(EndReason::Finished);
                    break;
                }
                if !self.write_line(core, &line, out) {
                    break;
                }
            } else if l > core.limits.line {
                // a line without end is written as it comes instead of being collected
                core.rate.transfer(l, now);
                let part = std::mem::take(&mut self.line);
                self.partial = true;
                if !self.write(core, &part, b"", out) {
                    break;
                }
            }
        }
        self.leftover = rest.to_vec();
    }
}

impl<S: Storage> Machine for LineReceive<S> {
    /// GoText has no file progress: the status bar stays as it is.
    fn shows_progress(&self) -> bool {
        self.kind != LineKind::GoText
    }

    fn file_name(&self) -> Vec<u8> {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| to_ansi(&n.to_string_lossy()))
            .unwrap_or_default()
    }

    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output) {
        match self.kind {
            LineKind::SevenPlus => self.receive_7plus(core, packet, out, now),
            LineKind::GoText => self.receive_gotext(core, packet, out, now),
        }
    }

    fn user_text(&mut self, _core: &mut Core, text: &[u8]) -> Option<Output> {
        let mut out = Output::default();
        out.send(text.to_vec());
        Some(out)
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        let mut leftover = std::mem::take(&mut self.leftover);
        if !self.foreign.is_empty() {
            // cancelled: what was held back is text
            let mut text = self.foreign_text();
            text.append(&mut self.line);
            text.append(&mut leftover);
            leftover = text;
        }
        // A failing close: the file counts as not saved.
        let mut file = self.file.take();
        let opened = file.as_mut().is_some_and(|f| f.sync().is_ok());
        push_sound(if self.cut { EndReason::Aborted } else { why }, out);
        let kind = self.kind;
        match why {
            EndReason::Finished => {
                if core.ctx.remote_terminal {
                    out.text(b"\r", true);
                    let n = if opened && !self.cut {
                        Notice::LineReceiveOk(kind)
                    } else {
                        Notice::LineReceiveError(kind)
                    };
                    out.tell(n, false);
                }
                if opened && let Some(p) = &self.path {
                    out.prompt(Notice::LineReceiveSaved(kind, p.clone()));
                    out.push(Action::Saved(p.clone()));
                }
            }
            EndReason::Cancelled | EndReason::Aborted => {
                out.prompt(Notice::LineReceiveNotSaved(kind))
            }
            EndReason::Disconnected => {}
        }
        if let Some(f) = file
            && (why != EndReason::Finished || !opened)
        {
            self.storage.discard(f);
        }
        out.push(Action::Baudrate(0));
        Finish::Ended(leftover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_plus_header() {
        let h = parse_7plus_header(b" go_7+. 001 of 003 TEST.ZIP     0012345 0A80 (7PLUS v2.2) \r");
        assert_eq!(h.part, 1);
        assert_eq!(h.parts, 3);
        assert_eq!(h.file_name, b"TEST.ZIP");
        assert_eq!(h.lines, 0x0A80 / 64);
        let h = parse_7plus_header(b" go_7+. ");
        assert_eq!((h.part, h.parts, h.lines), (-1, -1, 0));
    }
}
