//! AutoBIN.
//!
//! The sender sends the header `#BIN#<length>#|<crc>#$<dos date hex8>#<file name>` CR as one
//! packet and waits for `#OK#` (or `#NO#` / `#ABORT#`). Then the file goes out raw in packets
//! of `PACK_LEN`, exactly the announced length. The CRC is Paxon's CRC-16 over the file, decimal.
//! `#ABORT#` CR as a whole packet aborts in both directions; text of the sender during the
//! transfer comes in packets starting with `SP\-` and ending with CR. A receiver that gets
//! nothing for [`Limits::idle`] aborts.

use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use i18n::tr;

use crate::common::*;
use crate::postprocess;
use crate::send::{ReadSeek, SendJob, TempFile};

/// Header line that starts an AutoBIN transfer.
pub const HEADER: &[u8] = b"#BIN#";

const SP_ID: &[u8] = b"SP\\-";

/// A parsed `#BIN#` header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// -1 if missing or invalid.
    pub length: i32,
    pub crc: Option<u16>,
    /// DOS date and time, if given.
    pub date: Option<u32>,
    /// Plain file name without path (Windows-1252); empty if none.
    pub file_name: Vec<u8>,
}

/// Parses the header line (with or without CR).
pub fn parse_header(line: &[u8]) -> Header {
    let mut h = line.strip_suffix(b"\r").unwrap_or(line);
    h = h.get(5..).unwrap_or(b"");
    let (len_s, mut rest): (&[u8], &[u8]) = match h.iter().position(|&b| b == b'#') {
        Some(i) => (&h[..i], &h[i..]),
        None => (h, b""),
    };
    let length = str_to_int_def(&ansi(len_s), -1);
    let mut crc = None;
    if let Some(r) = rest.strip_prefix(b"#|") {
        let (s, r2): (&[u8], &[u8]) = match r.iter().position(|&b| b == b'#') {
            Some(i) => (&r[..i], &r[i..]),
            None => (r, b""),
        };
        rest = r2;
        // any 32-bit number, the CRC is the low word.
        let v = str_to_int_def(&ansi(s), i32::MIN);
        if v != i32::MIN || ansi(s).trim() == "-2147483648" {
            crc = Some(v as u16);
        }
    }
    let mut date = None;
    if let Some(r) = rest.strip_prefix(b"#$") {
        let (s, r2): (&[u8], &[u8]) = match r.iter().position(|&b| b == b'#') {
            Some(i) => (&r[..i], &r[i + 1..]),
            None => (r, b""),
        };
        rest = r2;
        let v = str_to_int_def(&format!("${}", ansi(s)), -1);
        if v != -1 {
            date = Some(v as u32);
        }
    } else if let Some(r) = rest.strip_prefix(b"#") {
        rest = r;
    }
    let file_name = match rest.iter().rposition(|&b| b == b'/' || b == b'\\' || b == b':') {
        Some(p) => rest[p + 1..].to_vec(),
        None => rest.to_vec(),
    };
    Header { length, crc, date, file_name }
}

/// Builds the header for a file; a long name is shortened so the header fits into one packet,
/// keeping the extension.
pub fn build_header(length: u32, crc: u16, date: u32, name: &[u8]) -> Vec<u8> {
    let mut s = format!("#BIN#{length}#|{crc}#${date:08X}#").into_bytes();
    let n = PACK_LEN as isize - s.len() as isize - 1;
    let mut t = name.to_vec();
    if n >= 0 && t.len() as isize > n {
        let n = n as usize;
        let ext_pos = t.iter().rposition(|&b| b == b'.');
        let ext = ext_pos.map(|p| t[p..].to_vec()).unwrap_or_default();
        if ext.len() >= n {
            t.truncate(n);
        } else {
            let stem = &t[..ext_pos.unwrap_or(t.len())];
            let mut u = stem[..stem.len().min(n - ext.len())].to_vec();
            u.extend_from_slice(&ext);
            t = u;
        }
    }
    s.extend_from_slice(&t);
    s.push(b'\r');
    s
}

fn push_sound(why: EndReason, out: &mut Output) {
    match why {
        EndReason::Finished => out.push(Action::Sound(Sound::Success)),
        EndReason::Cancelled => out.push(Action::Sound(Sound::Cancel)),
        EndReason::Aborted => out.push(Action::Sound(Sound::Error)),
        EndReason::Disconnected => {}
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Sender

/// Sending a file with AutoBIN.
pub struct AutoBinSend {
    ctx: Context,
    wait_for_ok: bool,
    /// Header sent, the receiver has not refused or aborted.
    receiver_active: bool,
    file_len: u64,
    bytes_sent: u64,
    stream: Box<dyn ReadSeek>,
    limits: Limits,
    /// The unfinished received line, at most [`Limits::line`] bytes.
    buffer: Vec<u8>,
    /// The line being received was longer than that: its end is no control line.
    overlong: bool,
    sending: bool,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
}

impl AutoBinSend {
    pub fn start(job: SendJob, ctx: Context) -> std::io::Result<(Self, Output)> {
        Self::start_until(job, ctx, &AtomicBool::new(false))
    }

    /// [`AutoBinSend::start`]; the CRC of the file stops once `stop` is set.
    pub fn start_until(
        mut job: SendJob,
        ctx: Context,
        stop: &AtomicBool,
    ) -> std::io::Result<(Self, Output)> {
        let mut out = Output::default();
        let (mut stream, size, mtime) = job.open_source()?;
        let mut me = Self {
            ctx,
            limits: Limits::default(),
            wait_for_ok: true,
            receiver_active: false,
            file_len: size,
            bytes_sent: 0,
            stream: Box::new(std::io::Cursor::new(Vec::new())),
            buffer: Vec::new(),
            overlong: false,
            sending: false,
            text_after: job.text_after.clone(),
            temp_file: job.take_temp(),
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        };
        if size > i32::MAX as u64 {
            me.fin.set(EndReason::Aborted);
            me.terminate(&mut out);
            return Ok((me, out));
        }
        out.text(&expand_control_chars(&job.text_before), true);
        me.progress.set_total(size);
        me.progress.set(0, &mut out);
        let mut crc = 0u16;
        crate::send::checksum(stream.as_mut(), 4096, stop, |b| crc = crate::crc::crc16(b, crc))?;
        me.stream = stream;
        let date = mtime.map(crate::send::dos_date_time).unwrap_or(0);
        let hdr = build_header(size as u32, crc, date, &target_file_name(&job.target_name()));
        out.send(hdr.clone());
        out.push(Action::ShowSent(hdr));
        me.receiver_active = true;
        out.push(Action::Sound(Sound::Start));
        Ok((me, out))
    }

    fn terminate(&mut self, out: &mut Output) {
        let Some(why) = self.fin.take() else { return };
        push_sound(why, out);
        match why {
            EndReason::Cancelled | EndReason::Aborted => {
                // Also on an own abort: the receiver would otherwise wait for the rest.
                if self.receiver_active {
                    out.send(b"#ABORT#\r".to_vec());
                }
                if self.ctx.remote_terminal {
                    out.text(
                        format!(
                            "\r{REMOTE_PROMPT}{}\r",
                            tr!(i18n::autobin_send::AUTOBIN_SEND_CANCELED)
                        )
                        .as_bytes(),
                        true,
                    );
                } else {
                    out.prompt(format!("{}\r", tr!(i18n::autobin_send::AUTOBIN_SEND_CANCELED)));
                }
            }
            EndReason::Finished => {
                out.text(&expand_control_chars(&self.text_after), true);
                if self.ctx.remote_terminal {
                    out.text(
                        format!("{REMOTE_PROMPT}{}\r", tr!(i18n::autobin_send::AUTOBIN_SEND_OK))
                            .as_bytes(),
                        true,
                    );
                }
            }
            EndReason::Disconnected => {}
        }
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        out.end = Some(End { reason: why, leftover: Vec::new() });
    }
}

impl Transfer for AutoBinSend {
    fn receive(&mut self, packet: &[u8], _now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.done() {
            return out;
        }
        // line by line; all of it is shown.
        let mut rest = packet;
        while !rest.is_empty() && !self.fin.is_set() {
            let n = rest.iter().position(|&b| b == b'\r').map_or(rest.len(), |p| p + 1);
            let chunk = &rest[..n];
            rest = &rest[n..];
            self.buffer.extend_from_slice(chunk);
            out.push(Action::ShowReceived(chunk.to_vec()));
            while let Some(i) = self.buffer.iter().position(|&b| b == b'\r') {
                let s: Vec<u8> = self.buffer.drain(..=i).take(i).collect();
                if std::mem::take(&mut self.overlong) {
                    continue;
                }
                if self.wait_for_ok {
                    if s.starts_with(b"#NO#") || s.starts_with(b"#ABORT#") {
                        self.receiver_active = false;
                        self.fin.set(EndReason::Aborted);
                        break;
                    } else if s.starts_with(b"#OK#") {
                        self.wait_for_ok = false;
                        self.sending = true;
                    }
                } else if s.starts_with(b"#ABORT#") {
                    self.receiver_active = false;
                    self.fin.set(EndReason::Aborted);
                    break;
                }
            }
            // Text without line end is shown but not collected: no control line is that long.
            if self.buffer.len() > self.limits.line {
                self.buffer.clear();
                self.overlong = true;
            }
        }
        self.terminate(&mut out);
        out
    }

    fn send_ready(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.is_set() || !self.sending {
            self.terminate(&mut out);
            return out;
        }
        if self.bytes_sent >= self.file_len {
            // Only now, with the last packets gone: until then an #ABORT# still counts.
            self.fin.set(EndReason::Finished);
            self.terminate(&mut out);
            return out;
        }
        let mut n = 0;
        for _ in 0..5 {
            // Not more than announced: further bytes would reach the receiver as text.
            let want = (self.file_len - self.bytes_sent).min(PACK_LEN as u64) as usize;
            if want == 0 {
                break;
            }
            let mut s = vec![0u8; want];
            n = crate::didadit::read_full(&mut self.stream, &mut s).unwrap_or(0);
            if n == 0 {
                break;
            }
            s.truncate(n);
            self.bytes_sent += n as u64;
            self.rate.transfer(n, now);
            self.progress.set(self.bytes_sent, &mut out);
            out.send(s);
        }
        if self.bytes_sent < self.file_len && n == 0 {
            // Read error or file shortened: not "ok", and the receiver must not wait.
            self.fin.set(EndReason::Aborted);
            self.terminate(&mut out);
        }
        out
    }

    fn wants_send_ready(&self) -> bool {
        self.sending && !self.fin.done()
    }

    fn user_text(&mut self, text: &[u8]) -> Option<Output> {
        if !self.ctx.remote_terminal || self.fin.done() {
            return None;
        }
        // Each packet starts with 'SP\-' and ends with CR, at most PACK_LEN bytes together.
        // Line by line; longer lines are split.
        let mut out = Output::default();
        let text = text.strip_suffix(b"\r").unwrap_or(text);
        let max = PACK_LEN - SP_ID.len() - 1;
        for line in text.split(|&b| b == b'\r') {
            let mut rest = line;
            loop {
                let t = &rest[..rest.len().min(max)];
                rest = &rest[t.len()..];
                let mut p = SP_ID.to_vec();
                p.extend_from_slice(t);
                p.push(b'\r');
                out.send(p);
                if rest.is_empty() {
                    break;
                }
            }
        }
        Some(out)
    }

    fn set_frack(&mut self, frack: u32) {
        self.ctx.frack = frack;
    }

    fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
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
// Receiver

/// Receiving a file with AutoBIN.
pub struct AutoBinReceive {
    ctx: Context,
    limits: Limits,
    header: Header,
    abort: bool,
    /// The sender got #OK# and has not aborted itself.
    sender_active: bool,
    my_crc: u16,
    remaining: i64,
    /// When the last packet arrived (or the transfer started): after [`Limits::idle`] without
    /// one the reception gives up. The header alone starts it, and a line `#BIN#...` in a
    /// text would otherwise hold the connection until the announced length has arrived.
    last_data: Option<Instant>,
    file: Option<File>,
    file_path: PathBuf,
    target_name: Vec<u8>,
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
}

impl AutoBinReceive {
    /// Starts reception after a `#BIN#` header line: answers `#OK#`, or `#NO#` if the header
    /// is invalid or the file cannot be created.
    pub fn start(header_line: &[u8], ctx: Context) -> (Self, Output) {
        let mut out = Output::default();
        let header = parse_header(header_line);
        let target_name = if header.file_name.is_empty() {
            to_ansi(&format!("{}.dat", ctx.call))
        } else {
            header.file_name.clone()
        };
        let mut me = Self {
            remaining: i64::from(header.length),
            header,
            ctx,
            limits: Limits::default(),
            abort: false,
            sender_active: false,
            my_crc: 0,
            last_data: None,
            file: None,
            file_path: PathBuf::new(),
            target_name,
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        };
        if me.header.length >= 0 {
            match crate::postprocess::create_incomplete_file(&me.ctx.incomplete_dir) {
                Ok((p, f)) => {
                    me.file_path = p;
                    me.file = Some(f);
                }
                Err(_) => me.abort = true,
            }
        } else {
            me.abort = true;
        }
        if me.abort {
            out.push(Action::Sound(Sound::Error));
            out.text(b"#NO#\r", true);
            me.fin.set(EndReason::Aborted);
        } else {
            out.push(Action::Sound(Sound::Start));
            out.text(b"#OK#\r", true);
            me.sender_active = true;
            me.progress.set_total(me.header.length as u64);
            me.progress.set(0, &mut out);
            // #BIN#0: no data packet follows.
            if me.header.length == 0 {
                me.fin.set(EndReason::Finished);
            }
        }
        me.terminate(&mut out, Vec::new());
        (me, out)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The time of the start, from which the time without data counts. Without it that time
    /// counts from the first packet or timer call.
    pub fn started(&mut self, now: Instant) {
        self.last_data = Some(now);
    }

    fn terminate(&mut self, out: &mut Output, leftover: Vec<u8>) {
        let Some(why) = self.fin.take() else { return };
        push_sound(why, out);
        match why {
            EndReason::Cancelled | EndReason::Aborted => {
                // Otherwise the sender sends the rest, which would arrive as text.
                if self.sender_active {
                    out.send(b"#ABORT#\r".to_vec());
                }
            }
            EndReason::Finished => {
                let s = match self.header.crc {
                    Some(c) if c == self.my_crc => tr!(i18n::autobin_receive::AUTOBIN_OK),
                    Some(_) => {
                        self.abort = true;
                        tr!(i18n::autobin_receive::AUTOBIN_CRC_ERR)
                    }
                    None => tr!(i18n::autobin_receive::AUTOBIN_OK_WITHOUT_CRC),
                };
                if self.ctx.remote_terminal {
                    out.text(format!("{REMOTE_PROMPT}{s}\r").as_bytes(), true);
                } else if self.abort {
                    out.prompt(format!("{s}\r"));
                }
                if !self.abort {
                    if let Some(f) = self.file.take() {
                        // the date of the header after the last write, which would change it
                        if let Some(t) = self.header.date.and_then(crate::send::dos_to_system_time)
                        {
                            let _ = f.set_modified(t);
                        }
                        let _ = f.sync_all();
                    }
                    postprocess::execute(&self.file_path, &self.target_name, &self.ctx, out);
                }
            }
            EndReason::Disconnected => {}
        }
        if matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            if self.ctx.remote_terminal {
                out.text(
                    format!("\r{REMOTE_PROMPT}{}\r", tr!(i18n::autobin_receive::AUTOBIN_CANCELED))
                        .as_bytes(),
                    true,
                );
            } else {
                out.prompt(format!("{}\r", tr!(i18n::autobin_receive::AUTOBIN_CANCELED)));
            }
        }
        out.push(Action::Baudrate(0));
        self.file = None;
        if (why != EndReason::Finished || self.abort) && !self.file_path.as_os_str().is_empty() {
            crate::common::recycle(&self.file_path);
        }
        out.end = Some(End { reason: why, leftover });
    }
}

impl Transfer for AutoBinReceive {
    fn file_name(&self) -> Vec<u8> {
        self.target_name.clone()
    }

    fn receive(&mut self, packet: &[u8], now: Instant) -> Output {
        let mut out = Output::default();
        if self.fin.done() {
            out.end = None;
            return out;
        }
        self.last_data = Some(now);
        // Control packets are recognised as whole packets, before cutting to the rest length.
        let control =
            packet.last() == Some(&b'\r') && (packet == b"#ABORT#\r" || packet.starts_with(SP_ID));
        let mut leftover = Vec::new();
        if control {
            if packet == b"#ABORT#\r" {
                self.abort = true;
                self.sender_active = false;
            } else {
                out.push(Action::ShowReceived(packet[4..].to_vec()));
            }
        } else if !packet.is_empty() {
            let n = (self.remaining.max(0) as usize).min(packet.len());
            let data = &packet[..n];
            leftover = packet[n..].to_vec();
            if n >= 1 {
                self.my_crc = crate::crc::crc16(data, self.my_crc);
                // A write error aborts: the CRC runs over the received bytes.
                let ok = self.file.as_mut().is_some_and(|f| f.write_all(data).is_ok());
                if !ok {
                    self.abort = true;
                } else {
                    self.rate.transfer(n, now);
                    self.remaining -= n as i64;
                    self.progress
                        .set((i64::from(self.header.length) - self.remaining) as u64, &mut out);
                }
            }
        }
        if self.abort {
            self.fin.set(EndReason::Aborted);
        } else if self.remaining <= 0 {
            self.fin.set(EndReason::Finished);
        }
        self.terminate(&mut out, leftover);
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

    fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    fn poll(&mut self, now: Instant) -> Output {
        let mut out = Output::default();
        self.rate.poll(now, self.ctx.frack, &mut out);
        if !self.fin.done() {
            let last = *self.last_data.get_or_insert(now);
            if now.saturating_duration_since(last) >= self.limits.idle {
                self.fin.set(EndReason::Aborted);
                self.terminate(&mut out, Vec::new());
            }
        }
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
    fn header_parse() {
        let h = parse_header(b"#BIN#1234#|56789#$5A3B1C2D#C:\\tmp\\file.zip\r");
        assert_eq!(h.length, 1234);
        assert_eq!(h.crc, Some(56789));
        assert_eq!(h.date, Some(0x5A3B_1C2D));
        assert_eq!(h.file_name, b"file.zip");
        let h = parse_header(b"#BIN#99\r");
        assert_eq!((h.length, h.crc, h.date, h.file_name.is_empty()), (99, None, None, true));
        let h = parse_header(b"#BIN#10#|5#name.txt");
        assert_eq!((h.length, h.crc, h.date), (10, Some(5), None));
        assert_eq!(h.file_name, b"name.txt");
        let h = parse_header(b"#BIN#x#|5#a");
        assert_eq!(h.length, -1);
        let h = parse_header(b"#BIN#10#|zz#$1#a");
        assert_eq!(h.crc, None);
        assert_eq!(h.date, Some(1));
    }

    #[test]
    fn header_build() {
        assert_eq!(
            build_header(1234, 56789, 0x5A3B1C2D, b"file.zip"),
            b"#BIN#1234#|56789#$5A3B1C2D#file.zip\r"
        );
        let long = [b"x".repeat(300), b".zip".to_vec()].concat();
        let h = build_header(1, 2, 3, &long);
        assert_eq!(h.len(), PACK_LEN);
        assert!(h.ends_with(b"x.zip\r"));
    }

    /// TR-4: text without a line end from the receiver is not collected without limit.
    #[test]
    fn sender_limits_the_received_line() {
        let dir = crate::tests::TempDir::new("abline");
        let src = dir.path().join("f.bin");
        std::fs::write(&src, b"abc").unwrap();
        let ctx = Context {
            call: "X".into(),
            remote_terminal: false,
            incomplete_dir: dir.path().join("incomplete"),
            reception_dir: dir.path().join("reception"),
            frack: 4,
        };
        let job = SendJob::new(&src, crate::send::Protocol::AutoBin);
        let (mut t, _) = AutoBinSend::start(job, ctx).unwrap();
        let now = Instant::now();
        for _ in 0..1000 {
            let out = t.receive(&[b'x'; 200], now);
            assert!(out.end.is_none());
            assert!(t.buffer.len() <= Limits::default().line, "{}", t.buffer.len());
        }
        // the end of the long line is no control line, the next line is one
        assert!(t.receive(b"#ABORT#\r", now).end.is_none());
        let out = t.receive(b"#ABORT#\r", now);
        assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    }
}
