//! Text based transfers: sending a file as text, receiving 7Plus and GoText. The received
//! lines are stored with LF line ends.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use i18n::tr;

use crate::common::*;
use crate::send::{ReadSeek, SendJob, TempFile};

/// Header line that starts a 7Plus file.
pub const HEADER_7PLUS: &[u8] = b" go_7+. ";
/// Header lines that start a GoText file.
pub const HEADER_GOTEXT: &[u8] = b" go_text. ";
pub const HEADER_GOINFO: &[u8] = b" go_info. ";

fn push_sound(why: EndReason, out: &mut Output) {
    match why {
        EndReason::Finished => out.push(Action::Sound(Sound::Success)),
        EndReason::Cancelled => out.push(Action::Sound(Sound::Cancel)),
        EndReason::Aborted => out.push(Action::Sound(Sound::Error)),
        EndReason::Disconnected => {}
    }
}

/// Splits received data: up to and including a CR, or the rest.
fn next_line(rest: &mut &[u8]) -> Vec<u8> {
    let n = rest.iter().position(|&b| b == b'\r').map_or(rest.len(), |p| p + 1);
    let s = rest[..n].to_vec();
    *rest = &rest[n..];
    s
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Sending a file as text

/// Sending a file as text: line ends CR LF and LF become CR.
pub struct TextSend {
    ctx: Context,
    stream: Box<dyn ReadSeek>,
    last_cr: bool,
    read: u64,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
}

impl TextSend {
    pub fn start(mut job: SendJob, ctx: Context) -> std::io::Result<(Self, Output)> {
        let mut out = Output::default();
        let (stream, size, _) = job.open_source()?;
        let mut me = Self {
            ctx,
            stream,
            last_cr: false,
            read: 0,
            text_after: job.text_after.clone(),
            temp_file: job.take_temp(),
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        };
        out.text(&expand_control_chars(&job.text_before), true);
        out.push(Action::Sound(Sound::Start));
        me.progress.set_total(size);
        me.progress.set(0, &mut out);
        Ok((me, out))
    }

    fn terminate(&mut self, out: &mut Output) {
        let Some(why) = self.fin.take() else { return };
        push_sound(why, out);
        // The closing text (e.g. /EX for a box) only after a complete file.
        if why == EndReason::Finished {
            out.text(&expand_control_chars(&self.text_after), true);
        }
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        out.end = Some(End { reason: why, leftover: Vec::new() });
    }
}

impl Transfer for TextSend {
    fn receive(&mut self, packet: &[u8], _now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.done() {
            return out;
        }
        let mut rest = packet;
        while !rest.is_empty() {
            let mut s = next_line(&mut rest);
            if matches!(s.first(), Some(b'#') | Some(b'/')) {
                if s.last() == Some(&b'\r') {
                    s.pop();
                }
                let t = s.to_ascii_uppercase();
                if t == b"#ABORT#" || t == b"//ABORT" || t == b"//CUT" {
                    if self.ctx.remote_terminal {
                        out.text(
                            format!(
                                "{REMOTE_PROMPT}{}\r",
                                tr!(i18n::text_send::TEXT_FILE_SEND_CANCELED)
                            )
                            .as_bytes(),
                            true,
                        );
                    }
                    self.fin.set(EndReason::Aborted);
                    break;
                }
            }
            out.push(Action::ShowReceived(s));
        }
        self.terminate(&mut out);
        out
    }

    fn send_ready(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.is_set() {
            self.terminate(&mut out);
            return out;
        }
        let mut s = vec![0u8; PACK_LEN];
        let n = crate::didadit::read_full(&mut self.stream, &mut s).unwrap_or(0);
        if n == 0 {
            self.fin.set(EndReason::Finished);
            self.terminate(&mut out);
            return out;
        }
        // CR LF -> CR, LF alone -> CR; a CR LF may be split across two packets.
        let mut t = Vec::with_capacity(n);
        for &c in &s[..n] {
            if c == b'\n' {
                if !self.last_cr {
                    t.push(b'\r');
                }
            } else {
                t.push(c);
            }
            self.last_cr = c == b'\r';
        }
        self.read += n as u64;
        self.progress.set(self.read, &mut out);
        if !t.is_empty() {
            self.rate.transfer(t.len(), now);
            out.send(t.clone());
            out.push(Action::ShowSent(t));
        }
        out
    }

    fn wants_send_ready(&self) -> bool {
        !self.fin.done()
    }

    fn user_text(&mut self, _text: &[u8]) -> Option<Output> {
        None
    }

    fn set_frack(&mut self, frack: u32) {
        self.ctx.frack = frack;
    }

    fn poll(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        self.rate.poll(now, self.ctx.frack, &mut out);
        out
    }

    fn cancel(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Cancelled);
        self.terminate(&mut out);
        out
    }

    fn disconnected(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Disconnected);
        self.terminate(&mut out);
        out
    }

    fn is_done(&self) -> bool {
        self.fin.done()
    }

    fn progress(&self) -> (u64, u64) {
        (self.progress.done, self.progress.total)
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Text files received line by line

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    SevenPlus,
    GoText,
}

/// Receiving a 7Plus file or a GoText file into the reception folder.
pub struct LineReceive {
    ctx: Context,
    kind: Kind,
    line: Vec<u8>,
    file: Option<BufWriter<File>>,
    path: Option<PathBuf>,
    echo: bool,
    lines: u64,
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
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
    pub fn start_7plus(header_line: &[u8], ctx: Context) -> (Self, Output) {
        let mut out = Output::default();
        out.push(Action::Sound(Sound::Start));
        let header = header_line.strip_suffix(b"\r").unwrap_or(header_line);
        let h = parse_7plus_header(header);
        let ext =
            if h.parts == 1 { ".7pl".to_string() } else { format!(".p{:02X}", h.part as u32) };
        let name = change_ext(&ansi(&h.file_name), &ext);
        let name = receive_file_name(&to_ansi(&name), &format!("7plus{ext}"), &ctx.reception_dir);
        let path = unique_path(&ctx.reception_dir.join(name));
        let mut me = Self::new(ctx, Kind::SevenPlus);
        let _ = std::fs::create_dir_all(&me.ctx.reception_dir);
        if let Ok(f) = File::create(&path) {
            let mut w = BufWriter::new(f);
            if w.write_all(header).and_then(|_| w.write_all(LINE_END.as_bytes())).is_ok() {
                me.file = Some(w);
            }
        }
        me.path = Some(path);
        if me.file.is_none() {
            me.fin.set(EndReason::Finished);
        }
        me.progress.set_total(h.lines.max(0) as u64);
        me.progress.set(0, &mut out);
        me.terminate(&mut out, Vec::new());
        (me, out)
    }

    /// Starts GoText reception after a ` go_text. ` or ` go_info. ` header line. Files with
    /// the extension COR or ERR are not shown while received.
    pub fn start_gotext(header_line: &[u8], ctx: Context) -> (Self, Output) {
        let mut out = Output::default();
        let mut me = Self::new(ctx, Kind::GoText);
        let mut h = header_line.strip_suffix(b"\r").unwrap_or(header_line);
        if !h.is_empty() {
            if h[0] == b' ' {
                h = &h[1..];
            }
            if let Some(p) = h.iter().position(|&b| b == b' ') {
                let name = receive_file_name(&h[p + 1..], "gotext.txt", &me.ctx.reception_dir);
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_uppercase()).unwrap_or_default();
                me.echo = !(ext == "COR" || ext == "ERR");
                let path = unique_path(&me.ctx.reception_dir.join(name));
                let _ = std::fs::create_dir_all(&me.ctx.reception_dir);
                if let Ok(f) = File::create(&path) {
                    me.file = Some(BufWriter::new(f));
                }
                me.path = Some(path);
            }
        }
        if me.file.is_none() {
            me.fin.set(EndReason::Finished);
        }
        out.push(Action::Sound(Sound::Start));
        me.terminate(&mut out, Vec::new());
        (me, out)
    }

    fn new(ctx: Context, kind: Kind) -> Self {
        Self {
            ctx,
            kind,
            line: Vec::new(),
            file: None,
            path: None,
            echo: true,
            lines: 0,
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        }
    }

    /// The file being written.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    /// Writes a received line; false after a write error: it is reported and the reception
    /// ends as aborted (the file is not saved).
    fn write_line(&mut self, line: &[u8], out: &mut Output) -> bool {
        let Some(f) = self.file.as_mut() else { return true };
        match f.write_all(line).and_then(|_| f.write_all(LINE_END.as_bytes())) {
            Ok(()) => true,
            Err(e) => {
                out.prompt(format!("{e}\r"));
                self.fin.set(EndReason::Aborted);
                false
            }
        }
    }

    fn terminate(&mut self, out: &mut Output, leftover: Vec<u8>) {
        let Some(why) = self.fin.take() else { return };
        // A failing close: the file counts as not saved.
        let opened = match self.file.take() {
            Some(mut f) => f.flush().is_ok() && f.get_ref().sync_all().is_ok(),
            None => false,
        };
        push_sound(why, out);
        let (ok, err, saved, not_saved) = match self.kind {
            Kind::SevenPlus => (
                i18n::seven_plus_receive::S7_PLUS_RECEIVE_OK,
                i18n::seven_plus_receive::S7_PLUS_RECEIVE_ERROR,
                i18n::seven_plus_receive::RECEIVED_FILE_SAVED,
                i18n::seven_plus_receive::RECEIVED_FILE_NOT_SAVED,
            ),
            Kind::GoText => (
                i18n::gotext_receive::GO_TEXT_RECEIVE_OK,
                i18n::gotext_receive::GO_TEXT_RECEIVE_ERROR,
                i18n::gotext_receive::RECEIVED_FILE_SAVED,
                i18n::gotext_receive::RECEIVED_FILE_NOT_SAVED,
            ),
        };
        match why {
            EndReason::Finished => {
                if self.ctx.remote_terminal {
                    out.text(b"\r", true);
                    let s = tr!(if opened { ok } else { err });
                    out.text(format!("{REMOTE_PROMPT}{s}\r").as_bytes(), true);
                }
                if opened && let Some(p) = &self.path {
                    out.prompt(format!("{}\r{}", tr!(saved), p.display()));
                    out.push(Action::Saved(p.clone()));
                }
            }
            EndReason::Cancelled | EndReason::Aborted => {
                out.prompt(format!("{}\r", tr!(not_saved)))
            }
            EndReason::Disconnected => {}
        }
        if (why != EndReason::Finished || !opened)
            && let Some(p) = &self.path
        {
            recycle(p);
        }
        out.push(Action::Baudrate(0));
        out.end = Some(End { reason: why, leftover });
    }

    fn receive_7plus(&mut self, mut rest: &[u8], out: &mut Output, now: Instant) {
        while !rest.is_empty() {
            let chunk = next_line(&mut rest);
            self.line.extend_from_slice(&chunk);
            let l = self.line.len();
            if l >= 1 && self.line[l - 1] == b'\r' {
                self.rate.transfer(l, now);
                self.line.pop();
                let line = std::mem::take(&mut self.line);
                if !self.write_line(&line, out) {
                    break;
                }
                if l <= 1 {
                    self.fin.set(EndReason::Finished);
                    break;
                }
                if line.starts_with(b" stop_7+.") || line.starts_with(b"*** ") {
                    let mut shown = line.clone();
                    shown.push(b'\r');
                    out.push(Action::ShowReceived(shown));
                    self.fin.set(EndReason::Finished);
                    break;
                }
                self.lines += 1;
                self.progress.set(self.lines, out);
            }
        }
        let leftover = rest.to_vec();
        self.terminate(out, leftover);
    }

    fn receive_gotext(&mut self, mut rest: &[u8], out: &mut Output, now: Instant) {
        while !rest.is_empty() {
            let s = next_line(&mut rest);
            if self.echo {
                out.push(Action::ShowReceived(s.clone()));
            }
            self.line.extend_from_slice(&s);
            let l = self.line.len();
            if l >= 1 && self.line[l - 1] == b'\r' {
                self.rate.transfer(l, now);
                self.line.pop();
                let line = std::mem::take(&mut self.line);
                if l >= 2
                    && (line.starts_with(b" stop_text.")
                        || line.starts_with(b" stop_info.")
                        || line.starts_with(b"*** "))
                {
                    if !self.echo {
                        out.push(Action::ShowReceived(s));
                    }
                    self.fin.set(EndReason::Finished);
                    break;
                }
                if !self.write_line(&line, out) {
                    break;
                }
            }
        }
        let leftover = rest.to_vec();
        self.terminate(out, leftover);
    }
}

impl Transfer for LineReceive {
    /// GoText has no file progress: the status bar stays as it is.
    fn shows_progress(&self) -> bool {
        self.kind != Kind::GoText
    }

    fn file_name(&self) -> Vec<u8> {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| to_ansi(&n.to_string_lossy()))
            .unwrap_or_default()
    }

    fn receive(&mut self, packet: &[u8], now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.done() {
            return out;
        }
        match self.kind {
            Kind::SevenPlus => self.receive_7plus(packet, &mut out, now),
            Kind::GoText => self.receive_gotext(packet, &mut out, now),
        }
        out
    }

    fn send_ready(&mut self, _now: Instant) -> Output {
        Output::default()
    }

    fn wants_send_ready(&self) -> bool {
        false
    }

    fn user_text(&mut self, text: &[u8]) -> Option<Output> {
        if self.fin.done() {
            return None;
        }
        let mut out = Output::default();
        out.send(text.to_vec());
        Some(out)
    }

    fn set_frack(&mut self, frack: u32) {
        self.ctx.frack = frack;
    }

    fn poll(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        self.rate.poll(now, self.ctx.frack, &mut out);
        out
    }

    fn cancel(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Cancelled);
        self.terminate(&mut out, Vec::new());
        out
    }

    fn disconnected(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Disconnected);
        self.terminate(&mut out, Vec::new());
        out
    }

    fn is_done(&self) -> bool {
        self.fin.done()
    }

    fn progress(&self) -> (u64, u64) {
        (self.progress.done, self.progress.total)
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
