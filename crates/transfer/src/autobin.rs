//! AutoBIN.
//!
//! The sender sends the header `#BIN#<length>#|<crc>#$<dos date hex8>#<file name>` CR as one
//! packet and waits for `#OK#` (or `#NO#` / `#ABORT#`). Then the file goes out raw in packets
//! of `PACK_LEN`, exactly the announced length. The CRC is Paxon's CRC-16 over the file, decimal.
//! `#ABORT#` CR as a whole packet aborts in both directions; text of the sender during the
//! transfer comes in packets starting with `SP\-` and ending with CR. What came with the
//! header in one packet is no such packet, nor is the end of the file by its CRC. A receiver
//! that gets nothing for [`Limits::idle`] aborts. What the sender still sends after an abort
//! of the receiver is taken by a [`Drain`].

use portable::time::Instant;
use std::sync::atomic::AtomicBool;

use crate::common::*;
use crate::drain::Drain;
use crate::send::{ReadSeek, SendJob, TempFile};
use crate::session::{Core, Finish, Machine, Session};
use crate::storage::{DiskStorage, PartialFile, Storage};

/// Header line that starts an AutoBIN transfer.
pub const HEADER: &[u8] = b"#BIN#";

pub(crate) const SP_ID: &[u8] = b"SP\\-";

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
    let file_name = extract_file_name(rest).to_vec();
    Header { length, crc, date, file_name }
}

/// The longest header a mailbox reads, CR included: OpenBCM keeps the line in 80 bytes.
const BOX_HEADER: usize = 78;

/// Builds the header for a file; a long name is shortened so the header has at most `max`
/// bytes, keeping the extension.
pub fn build_header(length: u32, crc: u16, date: u32, name: &[u8], max: usize) -> Vec<u8> {
    let mut s = format!("#BIN#{length}#|{crc}#${date:08X}#").into_bytes();
    let n = max as isize - s.len() as isize - 1;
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

////////////////////////////////////////////////////////////////////////////////////////////////
// Sender

/// Sending a file with AutoBIN.
pub struct AutoBinSend {
    wait_for_ok: bool,
    /// Header sent, the receiver has not refused or aborted.
    receiver_active: bool,
    file_len: u64,
    bytes_sent: u64,
    stream: Box<dyn ReadSeek>,
    /// The unfinished received line, at most [`Limits::line`] bytes.
    buffer: Vec<u8>,
    /// The line being received was longer than that: its end is no control line.
    overlong: bool,
    /// What came behind the line that ended the transfer, for the text stream.
    leftover: Vec<u8>,
    sending: bool,
    /// Text typed during the transfer goes to the remote station, marked: a terminal with
    /// Paxon. Any other program would take it for a part of the file.
    typed_text: bool,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
}

impl AutoBinSend {
    pub fn start(job: SendJob, ctx: Context) -> std::io::Result<(Session<Self>, Output)> {
        Self::start_until(job, ctx, &AtomicBool::new(false))
    }

    /// [`AutoBinSend::start`]; the CRC of the file stops once `stop` is set.
    pub fn start_until(
        mut job: SendJob,
        ctx: Context,
        stop: &AtomicBool,
    ) -> std::io::Result<(Session<Self>, Output)> {
        let mut out = Output::default();
        let (mut stream, size, mtime) = job.open_source()?;
        // (it is told from the file by its packet)
        let typed_text = ctx.remote_terminal && ctx.remote_paxon && !ctx.stream;
        let (to_box, to_paxon) = (ctx.remote_box, ctx.remote_paxon);
        let mut s = Session::new(
            ctx,
            Self {
                wait_for_ok: true,
                receiver_active: false,
                file_len: size,
                bytes_sent: 0,
                stream: Box::new(std::io::Cursor::new(Vec::new())),
                buffer: Vec::new(),
                overlong: false,
                leftover: Vec::new(),
                sending: false,
                typed_text,
                text_after: job.text_after.clone(),
                temp_file: job.take_temp(),
            },
        );
        if size > i32::MAX as u64 {
            s.step(&mut out, |_, c, _| c.end(EndReason::Aborted));
            return Ok((s, out));
        }
        out.text(&expand_control_chars(&job.text_before), true);
        let mut crc = 0u16;
        s.step(&mut out, |_, c, o| {
            c.progress.set_total(size);
            c.progress.set(0, o);
        });
        crate::send::checksum(stream.as_mut(), 4096, stop, |b| crc = crate::crc::crc16(b, crc))?;
        let me = s.machine_mut();
        me.stream = stream;
        let date = mtime.map(crate::send::dos_date_time).unwrap_or(0);
        let mut name = target_file_name(&job.target_name());
        if !to_paxon {
            // others take what follows the last '#' for the name
            name.iter_mut().filter(|b| **b == b'#').for_each(|b| *b = b'_');
        }
        let max = if to_box { BOX_HEADER } else { PACK_LEN };
        let hdr = build_header(size as u32, crc, date, &name, max);
        out.send(hdr.clone());
        out.push(Action::ShowSent(hdr));
        me.receiver_active = true;
        out.push(Action::Sound(Sound::Start));
        Ok((s, out))
    }
}

impl Machine for AutoBinSend {
    fn receive(&mut self, core: &mut Core, packet: &[u8], _now: Instant, out: &mut Output) {
        // line by line; all of it is shown.
        let mut rest = packet;
        while !rest.is_empty() && !core.ending() {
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
                        core.end(EndReason::Aborted);
                        break;
                    } else if s.starts_with(b"#OK#") {
                        self.wait_for_ok = false;
                        self.sending = true;
                    }
                } else if s.starts_with(b"#ABORT#") {
                    self.receiver_active = false;
                    core.end(EndReason::Aborted);
                    break;
                }
            }
            // Text without line end is shown but not collected: no control line is that long.
            if self.buffer.len() > core.limits.line {
                self.buffer.clear();
                self.overlong = true;
            }
        }
        self.leftover = rest.to_vec();
    }

    fn send_ready(&mut self, core: &mut Core, now: Instant, out: &mut Output) {
        if core.ending() || !self.sending {
            return;
        }
        if self.bytes_sent >= self.file_len {
            // Only now, with the last packets acknowledged (`waits_for_link`): until then an
            // #ABORT# still counts.
            core.end(EndReason::Finished);
            return;
        }
        let mut n = 0;
        for _ in 0..5 {
            // Not more than announced: further bytes would reach the receiver as text.
            let want = (self.file_len - self.bytes_sent).min(PACK_LEN as u64) as usize;
            if want == 0 {
                break;
            }
            let mut s = vec![0u8; want];
            n = read_full(&mut self.stream, &mut s).unwrap_or(0);
            if n == 0 {
                break;
            }
            s.truncate(n);
            self.bytes_sent += n as u64;
            core.rate.transfer(n, now);
            core.progress.set(self.bytes_sent, out);
            out.send(s);
        }
        if self.bytes_sent < self.file_len && n == 0 {
            // Read error or file shortened: not "ok", and the receiver must not wait.
            core.end(EndReason::Aborted);
        }
    }

    fn wants_send_ready(&self) -> bool {
        self.sending
    }

    fn waits_for_link(&self) -> bool {
        self.sending && self.bytes_sent >= self.file_len
    }

    fn user_text(&mut self, _core: &mut Core, text: &[u8]) -> Option<Output> {
        // (nor once the file is out: the receiver is back in text)
        if !self.typed_text || self.waits_for_link() {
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

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        push_sound(why, out);
        match why {
            EndReason::Cancelled | EndReason::Aborted => {
                // Also on an own abort: the receiver would otherwise wait for the rest.
                if self.receiver_active {
                    out.send(b"#ABORT#\r".to_vec());
                }
                out.tell_or_prompt(core.ctx.remote_terminal, Notice::AutoBinSendCancelled, true);
            }
            EndReason::Finished => {
                out.text(&expand_control_chars(&self.text_after), true);
                if core.ctx.remote_terminal {
                    out.tell(Notice::AutoBinSendOk, false);
                }
            }
            EndReason::Disconnected => {}
        }
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        Finish::Ended(std::mem::take(&mut self.leftover))
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Receiver

/// Receiving a file with AutoBIN.
pub struct AutoBinReceive<S: Storage = DiskStorage> {
    header: Header,
    abort: bool,
    /// The sender got #OK# and has not aborted itself.
    sender_active: bool,
    my_crc: u16,
    remaining: i64,
    /// The next bytes came with the header in one packet ([`Self::data_behind_header`]).
    behind_header: bool,
    /// When the last packet arrived (or the transfer started): after [`Limits::idle`] without
    /// one the reception gives up. The header alone starts it, and a line `#BIN#...` in a
    /// text would otherwise hold the connection until the announced length has arrived.
    last_data: Option<Instant>,
    storage: S,
    file: Option<S::Partial>,
    target_name: Vec<u8>,
    /// What came after the last byte of the file, for the text stream.
    leftover: Vec<u8>,
    /// The largest packet of the file so far, and whether one was no text ([`Drain`]).
    largest: usize,
    binary: bool,
    /// Given up after [`Limits::idle`]: the sender has long stopped.
    idle: bool,
}

impl AutoBinReceive {
    /// Starts reception after a `#BIN#` header line: answers `#OK#`, or `#NO#` if the header
    /// is invalid or the file cannot be created.
    pub fn start(header_line: &[u8], ctx: Context) -> (Session<Self>, Output) {
        let storage = DiskStorage::new(&ctx);
        Self::start_in(header_line, ctx, storage)
    }
}

impl<S: Storage> AutoBinReceive<S> {
    /// [`AutoBinReceive::start`], the file in `storage`.
    pub fn start_in(header_line: &[u8], ctx: Context, storage: S) -> (Session<Self>, Output) {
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
            abort: false,
            sender_active: false,
            behind_header: false,
            my_crc: 0,
            last_data: None,
            storage,
            file: None,
            target_name,
            leftover: Vec::new(),
            largest: 0,
            binary: false,
            idle: false,
        };
        if me.header.length >= 0 {
            match me.storage.create() {
                Ok(p) => me.file = Some(p),
                Err(e) => {
                    out.prompt(Notice::WriteError(e.to_string()));
                    me.abort = true;
                }
            }
        } else {
            me.abort = true;
        }
        let mut s = Session::new(ctx, me);
        s.step(&mut out, |me, c, o| {
            if me.abort {
                // the error sound comes with the end (finish)
                o.text(b"#NO#\r", true);
                c.end(EndReason::Aborted);
            } else {
                o.push(Action::Sound(Sound::Start));
                o.text(b"#OK#\r", true);
                me.sender_active = true;
                c.progress.set_total(me.header.length as u64);
                c.progress.set(0, o);
                // #BIN#0: no data packet follows.
                if me.header.length == 0 {
                    c.end(EndReason::Finished);
                }
            }
        });
        (s, out)
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    /// The time of the start, from which the time without data counts. Without it that time
    /// counts from the first packet or timer call.
    pub fn started(&mut self, now: Instant) {
        self.last_data = Some(now);
    }

    /// What [`Machine::receive`] gets next stood behind the header in its packet: it is of the
    /// file, whatever it reads.
    pub(crate) fn data_behind_header(&mut self) {
        self.behind_header = true;
    }

    /// Whether `packet` ends the file by the CRC of the header.
    fn completes(&self, packet: &[u8]) -> bool {
        let left = usize::try_from(self.remaining).unwrap_or(0);
        packet.len() >= left
            && self.header.crc == Some(crate::crc::crc16(&packet[..left], self.my_crc))
    }
}

impl<S: Storage> Machine for AutoBinReceive<S> {
    fn file_name(&self) -> Vec<u8> {
        self.target_name.clone()
    }

    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output) {
        self.last_data = Some(now);
        self.leftover.clear();
        // Control packets are recognised as whole packets, before cutting to the rest length.
        let whole = !std::mem::take(&mut self.behind_header);
        // on a stream the end of the packets counts instead: nothing follows an #ABORT#
        let abort = match core.ctx.stream {
            true => packet.ends_with(b"#ABORT#\r"),
            false => whole && packet == b"#ABORT#\r",
        };
        let text =
            whole && !core.ctx.stream && packet.last() == Some(&b'\r') && packet.starts_with(SP_ID);
        if (abort || text) && !self.completes(packet) {
            if abort {
                self.abort = true;
                self.sender_active = false;
            } else {
                out.push(Action::ShowReceived(packet[4..].to_vec()));
            }
        } else if !packet.is_empty() {
            let n = (self.remaining.max(0) as usize).min(packet.len());
            let data = &packet[..n];
            self.leftover = packet[n..].to_vec();
            if n >= 1 {
                self.largest = self.largest.max(n);
                self.binary |= !crate::drain::is_text(data);
                self.remaining -= n as i64;
                self.my_crc = crate::crc::crc16(data, self.my_crc);
                // A write error aborts: the CRC runs over the received bytes.
                match self.file.as_mut().map(|f| f.append(data)) {
                    Some(Ok(())) => {
                        core.rate.transfer(n, now);
                        let done = (i64::from(self.header.length) - self.remaining) as u64;
                        core.progress.set(done, out);
                    }
                    failed => {
                        if let Some(Err(e)) = failed {
                            out.prompt(Notice::WriteError(e.to_string()));
                        }
                        self.abort = true;
                    }
                }
            }
        }
        if self.abort {
            core.end(EndReason::Aborted);
        } else if self.remaining <= 0 {
            core.end(EndReason::Finished);
        }
    }

    fn user_text(&mut self, _core: &mut Core, text: &[u8]) -> Option<Output> {
        let mut out = Output::default();
        out.send(text.to_vec());
        Some(out)
    }

    fn poll(&mut self, core: &mut Core, now: Instant, _out: &mut Output) {
        let last = *self.last_data.get_or_insert(now);
        if now.saturating_duration_since(last) >= core.limits.idle {
            self.idle = true;
            core.end(EndReason::Aborted);
        }
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        let leftover = std::mem::take(&mut self.leftover);
        let mut drain = None;
        // a file with a CRC error sounds the error (TR-14; Paxon played the success sound)
        let crc_error =
            why == EndReason::Finished && self.header.crc.is_some_and(|c| c != self.my_crc);
        if crc_error {
            out.push(Action::Sound(Sound::Error));
        } else {
            push_sound(why, out);
        }
        match why {
            EndReason::Cancelled | EndReason::Aborted => {
                // What the sender sends until it takes notice goes to the drain.
                if self.sender_active {
                    out.send(b"#ABORT#\r".to_vec());
                    if self.remaining > 0 && !self.idle {
                        let left = self.remaining as u64;
                        drain = Some(Drain::autobin(left, self.largest, self.binary, &core.limits));
                    }
                }
                out.tell_or_prompt(core.ctx.remote_terminal, Notice::AutoBinReceiveCancelled, true);
            }
            EndReason::Finished => {
                let n = match self.header.crc {
                    Some(c) if c == self.my_crc => Notice::AutoBinReceiveOk,
                    Some(_) => {
                        self.abort = true;
                        Notice::AutoBinCrcError
                    }
                    None => Notice::AutoBinReceiveOkWithoutCrc,
                };
                if core.ctx.remote_terminal {
                    out.tell(n, false);
                } else if self.abort {
                    out.prompt(n);
                }
                if !self.abort
                    && let Some(p) = self.file.take()
                {
                    // the date of the header, set after the last write, which would change it
                    let mtime = self.header.date.and_then(crate::send::dos_to_system_time);
                    let work = self.storage.commit(p, &self.target_name, mtime);
                    return Finish::Storing(work, leftover, None);
                }
            }
            EndReason::Disconnected => {}
        }
        out.push(Action::Baudrate(0));
        if let Some(p) = self.file.take() {
            self.storage.discard(p);
        }
        drain.map_or(Finish::Ended(leftover), Finish::Draining)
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
            build_header(1234, 56789, 0x5A3B1C2D, b"file.zip", PACK_LEN),
            b"#BIN#1234#|56789#$5A3B1C2D#file.zip\r"
        );
        let long = [b"x".repeat(300), b".zip".to_vec()].concat();
        let h = build_header(1, 2, 3, &long, PACK_LEN);
        assert_eq!(h.len(), PACK_LEN);
        assert!(h.ends_with(b"x.zip\r"));
        let h = build_header(1, 2, 3, &long, BOX_HEADER);
        assert_eq!(h.len(), BOX_HEADER);
        assert!(h.ends_with(b"x.zip\r"));
    }

    /// The header fits the program that gets it: '#' in the name only for Paxon, a short line
    /// for a mailbox.
    #[test]
    fn the_header_fits_the_receiver() {
        let dir = crate::tests::TempDir::new("abhdr");
        let src = dir.path().join(format!("C# {}.pdf", "x".repeat(60)));
        portable::fs::write(&src, b"abc").unwrap();
        let header = |remote_box, remote_paxon| {
            let ctx = Context { remote_box, remote_paxon, ..crate::tests::ctx(dir.path(), "X") };
            let job = SendJob::new(&src, crate::send::Protocol::AutoBin);
            let (_, out) = AutoBinSend::start(job, ctx).unwrap();
            out.actions
                .into_iter()
                .find_map(|a| if let Action::Send(h) = a { Some(h) } else { None })
                .unwrap()
        };
        let name = |h: &[u8]| ansi(&parse_header(h).file_name);
        assert_eq!(name(&header(false, true)), format!("C# {}.pdf", "x".repeat(60)));
        assert_eq!(name(&header(false, false)), format!("C_ {}.pdf", "x".repeat(60)));
        let h = header(true, false);
        assert_eq!(h.len(), BOX_HEADER);
        assert!(name(&h).starts_with("C_ xxx") && name(&h).ends_with("x.pdf"));
    }

    /// TR-14: a file with a CRC error ends with the error sound, not the success sound (Paxon
    /// played the success sound); a good one with the success sound.
    #[test]
    fn crc_error_sounds_the_error() {
        let dir = crate::tests::TempDir::new("abcrc");
        let ctx = Context {
            call: "X".into(),
            remote_terminal: false,
            remote_box: false,
            remote_paxon: false,
            stream: false,
            incomplete_dir: dir.path().join("incomplete"),
            reception_dir: dir.path().join("reception"),
            frack: 4,
        };
        let sounds = |header: &[u8]| {
            let storage = crate::storage::MemStorage::new(&ctx);
            let (mut t, _) = AutoBinReceive::start_in(header, ctx.clone(), storage);
            let mut out = t.receive(b"hello", Instant::now());
            if let Some(w) = out.work.take() {
                let done = t.work_done(w.run(), Instant::now());
                out.actions.extend(done.actions);
            }
            out.actions
                .into_iter()
                .filter_map(|a| if let Action::Sound(s) = a { Some(s) } else { None })
                .collect::<Vec<_>>()
        };
        let good = crate::crc::crc16(b"hello", 0);
        assert_eq!(sounds(format!("#BIN#5#|{good}#x.txt\r").as_bytes()), [Sound::Success]);
        assert_eq!(sounds(format!("#BIN#5#|{}#x.txt\r", good ^ 1).as_bytes()), [Sound::Error]);
    }

    /// A refused header (`#NO#`) sounds the error once, as Paxon 3.10 does.
    #[test]
    fn refused_header_sounds_one_error() {
        let dir = crate::tests::TempDir::new("abno");
        let ctx = Context {
            call: "X".into(),
            remote_terminal: false,
            remote_box: false,
            remote_paxon: false,
            stream: false,
            incomplete_dir: dir.path().join("incomplete"),
            reception_dir: dir.path().join("reception"),
            frack: 4,
        };
        let storage = crate::storage::MemStorage::new(&ctx);
        let (_t, out) = AutoBinReceive::start_in(b"#BIN#-1#x.txt\r", ctx.clone(), storage);
        assert!(
            out.actions
                .iter()
                .any(|a| matches!(a, Action::SendText { text, .. } if text.starts_with(b"#NO#")))
        );
        let sounds: Vec<_> = out
            .actions
            .iter()
            .filter_map(|a| if let Action::Sound(s) = a { Some(*s) } else { None })
            .collect();
        assert_eq!(sounds, [Sound::Error]);
    }

    /// TR-4: text without a line end from the receiver is not collected without limit.
    #[test]
    fn sender_limits_the_received_line() {
        let dir = crate::tests::TempDir::new("abline");
        let src = dir.path().join("f.bin");
        portable::fs::write(&src, b"abc").unwrap();
        let ctx = Context {
            call: "X".into(),
            remote_terminal: false,
            remote_box: false,
            remote_paxon: false,
            stream: false,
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
            let n = t.machine().buffer.len();
            assert!(n <= Limits::default().line, "{n}");
        }
        // the end of the long line is no control line, the next line is one
        assert!(t.receive(b"#ABORT#\r", now).end.is_none());
        let out = t.receive(b"#ABORT#\r", now);
        assert_eq!(out.end.unwrap().reason, EndReason::Aborted);
    }
}
