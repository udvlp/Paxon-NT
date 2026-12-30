//! The sender: header and INFO, then DATA after START and REQ, FIN until FINACK.

use portable::time::Instant;
use std::collections::VecDeque;
use std::io::{Seek, SeekFrom};
use std::sync::atomic::AtomicBool;

use md5::{Digest, Md5};

use super::take_leftover;
use super::wire::*;
use crate::common::*;
use crate::send::{ReadSeek, SendJob, TempFile};
use crate::session::{Core, Finish, Machine, Session};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SendState {
    Ok,
    Start,
    Data,
    End,
}

/// Sending a file with Didadit.
pub struct DidaditSend {
    state: SendState,
    stream: Box<dyn ReadSeek>,
    size: u64,
    md5: Md5Digest,
    buffer: Vec<u8>,
    block_size: usize,
    offset: u64,
    requests: VecDeque<(i64, i64)>,
    /// The receiver takes CHAT blocks (FEATURES of START).
    chat: bool,
    /// Typed text goes out as CHAT now: not after FIN, again after a REQ.
    chat_now: bool,
    sending: bool,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
}

impl DidaditSend {
    /// Starts the transfer (Init): text before, header, INFO.
    pub fn start(job: SendJob, ctx: Context) -> std::io::Result<(Session<Self>, Output)> {
        Self::start_until(job, ctx, &AtomicBool::new(false))
    }

    /// [`DidaditSend::start`]; the MD5 of the file stops once `stop` is set.
    pub fn start_until(
        mut job: SendJob,
        ctx: Context,
        stop: &AtomicBool,
    ) -> std::io::Result<(Session<Self>, Output)> {
        let mut out = Output::default();
        let (mut stream, size, mtime) = job.open_source()?;
        let mut s = Session::new(
            ctx,
            Self {
                state: SendState::Ok,
                stream: Box::new(std::io::Cursor::new(Vec::new())),
                size,
                md5: [0; 16],
                buffer: Vec::new(),
                block_size: DEFAULT_BLOCKSIZE,
                offset: 0,
                requests: VecDeque::new(),
                chat: false,
                chat_now: false,
                sending: false,
                text_after: job.text_after.clone(),
                temp_file: job.take_temp(),
            },
        );
        // The length is an i32 on the wire; larger files must be split.
        if size > i32::MAX as u64 {
            s.machine_mut().stream = stream;
            s.step(&mut out, |me, c, _| me.abort(c));
            return Ok((s, out));
        }
        out.text(&expand_control_chars(&job.text_before), true);
        s.step(&mut out, |_, c, o| c.progress.set(0, o));
        let mut h = Md5::new();
        crate::send::checksum(stream.as_mut(), 65536, stop, |b| h.update(b))?;
        let me = s.machine_mut();
        me.md5 = h.finalize().into();
        me.stream = stream;

        let hdr = b"#DIDADIT#\r".to_vec();
        out.send(hdr.clone());
        out.push(Action::ShowSent(hdr));

        s.step(&mut out, |_, c, o| {
            c.progress.set_total(size);
            c.progress.set(0, o);
        });

        let me = s.machine_mut();
        let mut info = Vec::new();
        info.extend_from_slice(b"FILENAME=");
        info.extend_from_slice(&target_file_name(&job.target_name()));
        info.extend_from_slice(
            format!("\rSIZE={size}\rMD5={}\r", md5_to_string(&me.md5)).as_bytes(),
        );
        if let Some(t) = mtime {
            info.extend_from_slice(
                format!("TIME={}\r", crate::send::local_unix_time(t)).as_bytes(),
            );
        }
        info.extend_from_slice(
            format!("BLOCKSIZE={}\rVERSION={VERSION}\rFEATURES={FEATURE_CHAT}\r", me.block_size)
                .as_bytes(),
        );
        send_block(&mut out, BLOCK_INFO, &me.md5, &info);
        out.push(Action::Sound(Sound::Start));
        Ok((s, out))
    }

    fn abort(&mut self, core: &mut Core) {
        self.state = SendState::End;
        core.end(EndReason::Aborted);
    }

    fn send_error(&mut self, core: &mut Core, out: &mut Output, no: u32, arg: &str) {
        send_block(out, BLOCK_ERR, &self.md5, error_string(no, arg).as_bytes());
        if error_is_fatal(no) {
            self.abort(core);
        }
    }

    fn handle_block(&mut self, core: &mut Core, b: Block, out: &mut Output) {
        match b.id {
            BLOCK_INFO => self.send_error(core, out, 100, "INFO"),
            BLOCK_START => match self.state {
                SendState::Start => {
                    let l = string_list(&b.data);
                    let n = str_to_int_def(&list_value(&l, "BLOCKSIZE"), 0);
                    // A smaller block size is taken, but none below the smallest regular one:
                    // with tiny blocks the transfer would be little more than block headers.
                    if n > 0 && (n as usize) < self.block_size {
                        // never above the own size
                        self.block_size = (n as usize).max(MIN_BLOCKSIZE).min(self.block_size);
                    }
                    self.offset = str_to_int_def(&list_value(&l, "OFFSET"), 0).max(0) as u64;
                    let f = list_value(&l, "FEATURES");
                    if !f.is_empty() {
                        self.chat = delphi::comma_text::parse(&f.to_uppercase())
                            .iter()
                            .any(|s| s == FEATURE_CHAT);
                    }
                    self.chat_now = self.chat;
                    self.state = SendState::Data;
                    self.sending = true;
                }
                // The receiver repeats START when it gets INFO twice: already running.
                SendState::Data => {}
                _ => self.send_error(core, out, 100, "START"),
            },
            BLOCK_ERR => {
                out.prompt(Notice::DidaditError(ansi(&b.data)));
                let code = err_code(&b.data);
                if code < 0 || error_is_fatal(code as u32) {
                    self.abort(core);
                }
            }
            BLOCK_DATA => self.send_error(core, out, 100, "DATA"),
            BLOCK_FIN => self.send_error(core, out, 100, "FIN"),
            // Data is requested only once START has set offset and block size.
            BLOCK_REQ if self.state != SendState::Data => self.send_error(core, out, 100, "REQ"),
            BLOCK_REQ => {
                self.chat_now = self.chat;
                self.req_block(core, &b.data, out);
            }
            BLOCK_FINACK => {
                self.state = SendState::End;
                core.end(EndReason::Finished);
            }
            BLOCK_ECHOREQ => send_block(out, BLOCK_ECHOREP, &self.md5, &b.data),
            BLOCK_ECHOREP => {}
            BLOCK_ABORT => self.abort(core),
            BLOCK_CHAT => out.push(Action::ShowReceived(b.data)),
            id => self.send_error(core, out, 150, &id.to_string()),
        }
    }

    fn req_block(&mut self, core: &mut Core, data: &[u8], out: &mut Output) {
        if !data.len().is_multiple_of(8) {
            self.send_error(core, out, 101, "offset 0, length 0");
            return;
        }
        self.requests.clear();
        for c in data.chunks(8) {
            let off = i64::from(i32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            let len = i64::from(i32::from_le_bytes([c[4], c[5], c[6], c[7]]));
            if off < 0 || len < 1 || off + len > self.size as i64 {
                self.send_error(core, out, 101, &format!("offset {off}, length {len}"));
                self.requests.clear();
                return;
            }
            self.requests.push_back((off, len));
        }
        self.sending = true;
    }
}

impl Machine for DidaditSend {
    fn receive(&mut self, core: &mut Core, packet: &[u8], _now: Instant, out: &mut Output) {
        if self.state == SendState::End {
            return;
        }
        self.buffer.extend_from_slice(packet);
        while self.state != SendState::End {
            if self.state == SendState::Ok {
                if let Some(i) = find(&self.buffer, b"#ABORT#\r") {
                    let shown: Vec<u8> = self.buffer.drain(..i + 8).collect();
                    out.push(Action::ShowReceived(shown));
                    self.abort(core);
                    break;
                } else if let Some(i) = find(&self.buffer, b"#OK#\r") {
                    let shown: Vec<u8> = self.buffer.drain(..i + 5).collect();
                    out.push(Action::ShowReceived(shown));
                    self.state = SendState::Start;
                } else {
                    // lines that are no answer: the other station may not know Didadit
                    if let Some(i) = self.buffer.iter().rposition(|&b| b == b'\r') {
                        out.push(Action::ShowReceived(self.buffer.drain(..=i).collect()));
                    }
                    break;
                }
            } else {
                let Some(i) = self.buffer.iter().position(|&b| b == FEND) else {
                    break;
                };
                let frame: Vec<u8> = self.buffer.drain(..=i).take(i).collect();
                if !frame.is_empty()
                    && let Some(b) = decode_block(&frame)
                {
                    self.handle_block(core, b, out);
                }
            }
        }
        if self.buffer.len() > MAX_RECEIVE_BUFFER {
            self.buffer.clear();
        }
    }

    fn send_ready(&mut self, core: &mut Core, now: Instant, out: &mut Output) {
        let bs = self.block_size as i64;
        let (o, l, is_req) = if let Some(r) = self.requests.front_mut() {
            if r.1 <= bs {
                let (o, l) = *r;
                self.requests.pop_front();
                (o, l, true)
            } else {
                let o = r.0;
                r.0 += bs;
                r.1 -= bs;
                (o, bs, true)
            }
        } else if self.state == SendState::Data {
            (self.offset as i64, bs, false)
        } else {
            (-1, -1, false)
        };
        let mut data = Vec::new();
        if o >= 0 && o as u64 <= self.size && l >= 1 {
            data = vec![0u8; l as usize];
            let n = self
                .stream
                .seek(SeekFrom::Start(o as u64))
                .and_then(|_| read_full(&mut self.stream, &mut data))
                .unwrap_or(0);
            // Short only at the end of the file; otherwise a read error: a FIN would make the
            // receiver request the gap again and again.
            if n < l as usize && (o as u64 + n as u64) < self.size {
                send_block(out, BLOCK_ABORT, &self.md5, b"");
                self.abort(core);
                return;
            }
            if !is_req {
                self.offset = o as u64 + n as u64;
            }
            data.truncate(n);
        }
        if !data.is_empty() {
            let n = data.len();
            if !is_req {
                core.progress.set(o as u64 + n as u64, out);
            }
            core.rate.transfer(n, now);
            let mut d = Vec::with_capacity(6 + n);
            d.extend_from_slice(&(o as i32).to_le_bytes());
            d.extend_from_slice(&(n as u16).to_le_bytes());
            d.extend_from_slice(&data);
            send_block(out, BLOCK_DATA, &self.md5, &d);
        } else {
            // If FINACK does not arrive, the transfer waits until it is cancelled.
            send_block(out, BLOCK_FIN, &self.md5, b"");
            self.sending = false;
            // typed text waits from now on, until a REQ asks for more data
            self.chat_now = false;
        }
    }

    fn wants_send_ready(&self) -> bool {
        self.sending && self.state != SendState::End
    }

    fn user_text(&mut self, _core: &mut Core, text: &[u8]) -> Option<Output> {
        if !self.chat_now {
            return None;
        }
        let mut out = Output::default();
        send_block(&mut out, BLOCK_CHAT, &self.md5, text);
        Some(out)
    }

    fn stop(&mut self) {
        self.state = SendState::End;
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        let terminal = core.ctx.remote_terminal;
        match why {
            EndReason::Cancelled => send_block(out, BLOCK_ABORT, &self.md5, b""),
            EndReason::Finished => {
                out.text(&expand_control_chars(&self.text_after), true);
                out.tell_or_prompt(terminal, Notice::DidaditSendOk, false);
            }
            _ => {}
        }
        if matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            out.tell_or_prompt(terminal, Notice::DidaditSendAborted, true);
        }
        let leftover = take_leftover(&mut self.buffer, why, out);
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        push_sound(why, out);
        Finish::Ended(leftover)
    }
}
