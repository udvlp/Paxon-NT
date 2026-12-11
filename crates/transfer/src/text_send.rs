//! Sending a file as text: line ends CR LF and LF become CR, a UTF-8 file goes as Windows-1252
//! (TR-18). The remote station ends it with `#ABORT#`, `//ABORT` or `//CUT` on a line of its own.

use std::io::Read;
use std::time::Instant;

use crate::common::*;
use crate::send::{ReadSeek, SendJob, Source, TempFile};
use crate::session::{Core, Finish, Machine, Session};

/// Sending a file as text.
pub struct TextSend {
    stream: Box<dyn ReadSeek>,
    last_cr: bool,
    read: u64,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
}

impl TextSend {
    pub fn start(mut job: SendJob, ctx: Context) -> std::io::Result<(Session<Self>, Output)> {
        let mut out = Output::default();
        let (mut stream, mut size, _) = job.open_source()?;
        // A UTF-8 file goes as Windows-1252 (TR-18); text in memory (typed, signed) is that
        // already. A file larger than a received text file may be (16 MiB) goes as it is.
        if matches!(job.source, Source::File(_)) && size <= Limits::default().text_file {
            let mut data = Vec::with_capacity(size as usize);
            stream.read_to_end(&mut data)?;
            let data = text_file_to_ansi(&data).unwrap_or(data);
            size = data.len() as u64;
            stream = Box::new(std::io::Cursor::new(data));
        }
        let me = Self {
            stream,
            last_cr: false,
            read: 0,
            text_after: job.text_after.clone(),
            temp_file: job.take_temp(),
        };
        let mut s = Session::new(ctx, me);
        out.text(&expand_control_chars(&job.text_before), true);
        out.push(Action::Sound(Sound::Start));
        s.step(&mut out, |_, c, o| {
            c.progress.set_total(size);
            c.progress.set(0, o);
        });
        Ok((s, out))
    }
}

impl Machine for TextSend {
    fn receive(&mut self, core: &mut Core, packet: &[u8], _now: Instant, out: &mut Output) {
        let mut rest = packet;
        while !rest.is_empty() {
            let mut s = next_line(&mut rest);
            if matches!(s.first(), Some(b'#') | Some(b'/')) {
                if s.last() == Some(&b'\r') {
                    s.pop();
                }
                let t = s.to_ascii_uppercase();
                if t == b"#ABORT#" || t == b"//ABORT" || t == b"//CUT" {
                    if core.ctx.remote_terminal {
                        out.tell(Notice::TextSendCancelled, false);
                    }
                    core.end(EndReason::Aborted);
                    break;
                }
            }
            out.push(Action::ShowReceived(s));
        }
    }

    fn send_ready(&mut self, core: &mut Core, now: Instant, out: &mut Output) {
        let mut s = vec![0u8; PACK_LEN];
        let n = match read_full(&mut self.stream, &mut s) {
            Ok(0) => {
                core.end(EndReason::Finished);
                return;
            }
            Ok(n) => n,
            // a read error is not the end of the file: no "ok", no text after it
            Err(_) => {
                core.end(EndReason::Aborted);
                return;
            }
        };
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
        core.progress.set(self.read, out);
        if !t.is_empty() {
            core.rate.transfer(t.len(), now);
            out.send(t.clone());
            out.push(Action::ShowSent(t));
        }
    }

    fn wants_send_ready(&self) -> bool {
        true
    }

    fn finish(&mut self, _core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        push_sound(why, out);
        // The closing text (e.g. /EX for a box) only after a complete file.
        if why == EndReason::Finished {
            out.text(&expand_control_chars(&self.text_after), true);
        }
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        Finish::Ended(Vec::new())
    }
}
