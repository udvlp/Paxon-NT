//! YAPP, the protocol of Jeff Jacobsen, WA7MBL (revision 1.1), with the extensions of FBB: the
//! checksum in every data packet ("YappC"), resuming a file, and its date in the header.
//!
//! Every packet begins with a control character; a second byte is the kind of an
//! acknowledgement or the length of what follows. The sender starts with Send_Init and gets
//! Rcv_Rdy, sends the header (name, size, date) and gets Rcv_File, then the data without
//! acknowledgements and the end of the file, which the receiver confirms; so does the end of
//! the transfer. Further files may follow the first one. Instead of Rcv_File the receiver may
//! ask for checksums or for the file from an offset. Only a sender that puts a date into the
//! header is asked for checksums: the extensions came together, and a sender without them
//! would give up.
//!
//! There is no header line: a transfer starts with a packet of the link that ends in
//! Send_Init ([`START`]).

use portable::time::{Duration, Instant, SystemTime};
use std::io::SeekFrom;
use std::sync::atomic::AtomicBool;

use md5::{Digest, Md5};

use crate::common::*;
use crate::didadit::BlockList;
use crate::drain::{Drain, Drained};
use crate::send::{ReadSeek, SendJob, TempFile};
use crate::session::{Core, Finish, Machine, Session};
use crate::storage::{Commit, DiskStorage, OpenError, PartialFile, PartialKey, Storage};

const SOH: u8 = 0x01;
const STX: u8 = 0x02;
const ETX: u8 = 0x03;
const EOT: u8 = 0x04;
const ENQ: u8 = 0x05;
const ACK: u8 = 0x06;
const DLE: u8 = 0x10;
const NAK: u8 = 0x15;
const CAN: u8 = 0x18;

/// Send_Init: how a sender starts.
pub const START: [u8; 2] = [ENQ, 1];
const RCV_RDY: u8 = 1;
const RCV_FILE: u8 = 2;
const ACK_EOF: u8 = 3;
const ACK_EOT: u8 = 4;
const CAN_ACK: u8 = 5;
/// Rcv_File with the wish for checksums.
const RCV_CHECKSUM: u8 = 6;

/// Characters of the file in a data packet: with its frame it fits a packet of the link, for
/// receivers that take one for the other.
const DATA_LEN: usize = 250;
/// Send_Init is repeated so often while the other station does not answer (a mailbox may still
/// be busy with the command before it).
const INIT_WAIT: Duration = Duration::from_secs(30);
const INIT_TRIES: u32 = 5;

/// Files a transfer may bring: each stays open until its end, and the system lets a program
/// have only so many open at once.
const MAX_FILES: usize = 100;

/// A packet, or what stands between packets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Packet {
    Ack(u8),
    Init,
    Header(Vec<u8>),
    Data(Vec<u8>),
    /// A data packet with a wrong checksum.
    Damaged,
    Eof,
    Eot,
    /// Not_Rdy with a reason, or the request to resume.
    Nak(Vec<u8>),
    Cancel(Vec<u8>),
    /// Text for the user.
    Text(Vec<u8>),
    /// No packet.
    Other(Vec<u8>),
}

/// Takes the next packet out of `buf`; None: it has not arrived completely. `checksum`: data
/// packets have one.
pub(crate) fn next_packet(buf: &mut Vec<u8>, checksum: bool) -> Option<Packet> {
    let first = *buf.first()?;
    if !matches!(first, SOH..=ACK | DLE | NAK | CAN) {
        let n =
            buf.iter().position(|&b| matches!(b, SOH..=ACK | DLE | NAK | CAN)).unwrap_or(buf.len());
        return Some(Packet::Other(buf.drain(..n).collect()));
    }
    let second = *buf.get(1)?;
    match (first, second) {
        (ACK, n) => {
            buf.drain(..2);
            return Some(Packet::Ack(n));
        }
        (ENQ | ETX | EOT, 1) => {
            buf.drain(..2);
            return Some(match first {
                ENQ => Packet::Init,
                ETX => Packet::Eof,
                _ => Packet::Eot,
            });
        }
        (ENQ | ETX | EOT, _) => return Some(Packet::Other(std::mem::take(buf))),
        _ => {}
    }
    let len = if first == STX && second == 0 { 256 } else { usize::from(second) };
    let sum = usize::from(first == STX && checksum);
    if buf.len() < 2 + len + sum {
        return None;
    }
    let mut data: Vec<u8> = buf.drain(..2 + len + sum).skip(2).collect();
    Some(match first {
        SOH => Packet::Header(data),
        STX => {
            if sum == 1 && data.pop() != Some(checksum_of(&data)) {
                Packet::Damaged
            } else {
                Packet::Data(data)
            }
        }
        DLE => Packet::Text(data),
        NAK => Packet::Nak(data),
        _ => Packet::Cancel(data),
    })
}

fn checksum_of(data: &[u8]) -> u8 {
    data.iter().fold(0, |s, &b| s.wrapping_add(b))
}

/// A packet of control character, length and content (at most 255 bytes of it).
fn packet(control: u8, content: &[u8]) -> Vec<u8> {
    let content = &content[..content.len().min(255)];
    let mut p = vec![control, content.len() as u8];
    p.extend_from_slice(content);
    p
}

/// The header of a file: its name, size, and date as eight hex digits, each with a NUL; a
/// long name is shortened, so that it fits a packet of the link.
fn header(name: &[u8], size: u64, date: u32) -> Vec<u8> {
    let rest = if date == 0 { format!("\0{size}\0") } else { format!("\0{size}\0{date:08X}\0") };
    let mut h = shorten(name, PACK_LEN - 2 - rest.len());
    h.extend_from_slice(rest.as_bytes());
    packet(SOH, &h)
}

/// `name` with at most `max` bytes, its extension kept.
fn shorten(name: &[u8], max: usize) -> Vec<u8> {
    if name.len() <= max {
        return name.to_vec();
    }
    let ext = name.iter().rposition(|&b| b == b'.').filter(|p| name.len() - p < max);
    let ext = ext.map_or(&[][..], |p| &name[p..]);
    [&name[..max - ext.len()], ext].concat()
}

#[derive(Debug, PartialEq, Eq)]
struct Header {
    /// Windows-1252, as sent.
    name: Vec<u8>,
    size: i64,
    /// DOS date and time.
    date: Option<u32>,
}

/// None: without a name or a size this program can handle.
fn parse_header(data: &[u8]) -> Option<Header> {
    let mut fields = data.split(|&b| b == 0);
    let name = extract_file_name(fields.next()?).to_vec();
    let size = str_to_int_def(ansi(fields.next()?).trim(), -1);
    let date = fields.next().and_then(|d| d.get(..8)).and_then(|d| {
        let hex = d.iter().all(u8::is_ascii_hexdigit);
        u32::from_str_radix(std::str::from_utf8(d).ok()?, 16).ok().filter(|_| hex)
    });
    (!name.is_empty() && size >= 0).then(|| Header { name, size: size.into(), date })
}

/// The offset of a request to resume, and whether it asks for checksums.
fn parse_resume(data: &[u8]) -> Option<(u64, bool)> {
    let mut fields = data.strip_prefix(b"R\0")?.split(|&b| b == 0);
    let offset = str_to_int_def(ansi(fields.next()?).trim(), -1);
    Some((u64::try_from(offset).ok()?, fields.next() == Some(b"C")))
}

/// Tells the reason of the other station, if it gives one.
fn tell_reason(reason: &[u8], out: &mut Output) {
    let reason = ansi(reason);
    let reason = reason.trim();
    if !reason.is_empty() {
        out.prompt(Notice::YappReason(reason.to_string()));
    }
}

/// The rest of a transfer this side has cancelled: what is still to come goes to a [`Drain`],
/// which begins with what has arrived.
fn rest(buffer: Vec<u8>, left: u64, checksum: bool, limits: &Limits) -> (Vec<u8>, Option<Drain>) {
    let mut d = Drain::yapp(left, checksum, limits);
    match d.take(&buffer) {
        Drained::Over(text) => (text, None),
        _ => (Vec::new(), Some(d)),
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Sender

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SendState {
    /// Send_Init is out, so many times.
    Init(u32),
    /// The header is out.
    Header,
    Data,
    /// The end of the file is out.
    Eof,
    /// The end of the transfer is out.
    Eot,
}

/// Sending a file with YAPP.
pub struct YappSend {
    state: SendState,
    stream: Box<dyn ReadSeek>,
    name: Vec<u8>,
    date: u32,
    size: u64,
    sent: u64,
    checksum: bool,
    buffer: Vec<u8>,
    /// Since when this side waits for the other one.
    since: Option<Instant>,
    /// This side ends the transfer, with the reason for the other one.
    cancel: Option<&'static str>,
    text_after: Vec<u8>,
    temp_file: Option<TempFile>,
}

impl YappSend {
    pub fn start(job: SendJob, ctx: Context) -> std::io::Result<(Session<Self>, Output)> {
        Self::start_until(job, ctx, &AtomicBool::new(false))
    }

    /// [`YappSend::start`], as the other protocols do it; nothing here takes long.
    pub fn start_until(
        mut job: SendJob,
        ctx: Context,
        _stop: &AtomicBool,
    ) -> std::io::Result<(Session<Self>, Output)> {
        let mut out = Output::default();
        let (stream, size, mtime) = job.open_source()?;
        let me = YappSend {
            state: SendState::Init(1),
            stream,
            name: target_file_name(&job.target_name()),
            date: mtime.map_or(0, crate::send::dos_date_time),
            size,
            sent: 0,
            checksum: false,
            buffer: Vec::new(),
            since: None,
            cancel: None,
            text_after: job.text_after.clone(),
            temp_file: job.take_temp(),
        };
        let mut s = Session::new(ctx, me);
        s.step(&mut out, |_, c, o| {
            if size > i32::MAX as u64 {
                c.end(EndReason::Aborted);
                return;
            }
            o.text(&expand_control_chars(&job.text_before), true);
            c.progress.set_total(size);
            c.progress.set(0, o);
            o.send(START.to_vec());
            o.push(Action::Sound(Sound::Start));
        });
        Ok((s, out))
    }

    fn fail(&mut self, core: &mut Core, reason: &'static str) {
        self.cancel = Some(reason);
        core.end(EndReason::Aborted);
    }

    fn enter(&mut self, state: SendState, now: Instant) {
        self.state = state;
        self.since = Some(now);
    }

    fn take_packet(&mut self, core: &mut Core, p: Packet, now: Instant, out: &mut Output) {
        use SendState as S;
        match (p, self.state) {
            (Packet::Ack(RCV_RDY), S::Init(_)) => {
                out.send(header(&self.name, self.size, self.date));
                self.enter(S::Header, now);
            }
            // (without a header: the receiver has a name for the file)
            (Packet::Ack(RCV_FILE), S::Init(_) | S::Header) => self.enter(S::Data, now),
            (Packet::Ack(RCV_CHECKSUM), S::Header) => {
                self.checksum = true;
                self.enter(S::Data, now);
            }
            // the answer to a repeated Send_Init
            (Packet::Ack(RCV_RDY), S::Header) => {}
            (Packet::Ack(ACK_EOF), S::Eof) => {
                out.send(vec![EOT, 1]);
                self.enter(S::Eot, now);
            }
            (Packet::Ack(ACK_EOT), S::Eot) => core.end(EndReason::Finished),
            (Packet::Nak(data), state) => match parse_resume(&data) {
                Some((offset, checksum)) if state == S::Header => {
                    if offset > self.size || self.stream.seek(SeekFrom::Start(offset)).is_err() {
                        self.fail(core, "Invalid offset");
                        return;
                    }
                    self.sent = offset;
                    self.checksum = checksum;
                    core.progress.set(offset, out);
                    self.enter(S::Data, now);
                }
                _ => {
                    tell_reason(&data, out);
                    core.end(EndReason::Aborted);
                }
            },
            (Packet::Cancel(reason), _) => {
                out.send(vec![ACK, CAN_ACK]);
                tell_reason(&reason, out);
                core.end(EndReason::Aborted);
            }
            (Packet::Text(text), _) => out.push(Action::ShowReceived(text)),
            // a mailbox writes a line before it is ready; after the end it goes on
            (Packet::Other(mut text), S::Eot) => {
                text.append(&mut self.buffer);
                self.buffer = text;
                core.end(EndReason::Finished);
            }
            (Packet::Other(text), _) => out.push(Action::ShowReceived(text)),
            (Packet::Init, S::Init(_)) => {}
            _ => self.fail(core, "Protocol error"),
        }
    }
}

impl Machine for YappSend {
    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output) {
        self.buffer.extend_from_slice(packet);
        while !core.ending()
            && let Some(p) = next_packet(&mut self.buffer, false)
        {
            self.take_packet(core, p, now, out);
        }
    }

    fn send_ready(&mut self, core: &mut Core, now: Instant, out: &mut Output) {
        if core.ending() || self.state != SendState::Data {
            return;
        }
        for _ in 0..5 {
            let want = (self.size - self.sent).min(DATA_LEN as u64) as usize;
            if want == 0 {
                out.send(vec![ETX, 1]);
                self.enter(SendState::Eof, now);
                return;
            }
            let mut data = vec![0; want];
            // (a read error, or the file has got shorter)
            if !read_full(&mut self.stream, &mut data).is_ok_and(|n| n == want) {
                self.fail(core, "Read error");
                return;
            }
            let mut p = packet(STX, &data);
            if self.checksum {
                p.push(checksum_of(&data));
            }
            out.send(p);
            self.sent += want as u64;
            core.rate.transfer(want, now);
            core.progress.set(self.sent, out);
        }
    }

    fn wants_send_ready(&self) -> bool {
        self.state == SendState::Data
    }

    fn poll(&mut self, core: &mut Core, now: Instant, out: &mut Output) {
        let waited = now.saturating_duration_since(*self.since.get_or_insert(now));
        match self.state {
            SendState::Init(n) if waited >= INIT_WAIT => {
                if n < INIT_TRIES {
                    out.send(START.to_vec());
                    self.enter(SendState::Init(n + 1), now);
                } else {
                    self.fail(core, "Timeout");
                }
            }
            SendState::Header | SendState::Eof if waited >= core.limits.idle => {
                self.fail(core, "Timeout");
            }
            // the file is over there
            SendState::Eot if waited >= core.limits.info_wait => core.end(EndReason::Finished),
            _ => {}
        }
    }

    fn stop(&mut self) {
        self.cancel = Some("Cancelled");
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        let mut leftover = std::mem::take(&mut self.buffer);
        let mut drain = None;
        match (why, self.cancel) {
            (EndReason::Disconnected, _) => leftover.clear(),
            (EndReason::Cancelled | EndReason::Aborted, reason) => {
                if let Some(reason) = reason {
                    out.send(packet(CAN, reason.as_bytes()));
                    (leftover, drain) = rest(leftover, 0, false, &core.limits);
                }
                out.prompt(Notice::YappSendAborted);
            }
            (EndReason::Finished, _) => {
                out.text(&expand_control_chars(&self.text_after), true);
                if core.ctx.remote_terminal {
                    out.tell(Notice::YappSendOk, false);
                }
            }
        }
        push_sound(why, out);
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        drain.map_or(Finish::Ended(leftover), Finish::Draining)
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Receiver

/// Receiving files with YAPP.
pub struct YappReceive<S: Storage = DiskStorage> {
    storage: S,
    /// The file being received; None: waiting for a header.
    file: Option<S::Partial>,
    name: Vec<u8>,
    mtime: Option<SystemTime>,
    /// What there is of the file: one range from its start.
    blocks: BlockList,
    checksum: bool,
    /// The sender was asked for the rest of the file and has not sent any of it.
    asked_rest: bool,
    /// A header has come: this is a transfer, not text that looks like the start of one.
    begun: bool,
    /// Complete files, stored at the end.
    complete: Vec<Work>,
    /// Their names.
    names: Vec<Vec<u8>>,
    buffer: Vec<u8>,
    since: Option<Instant>,
    /// This side ends the transfer, with the reason for the other one.
    cancel: Option<&'static str>,
    /// Nothing has come for long: nothing will.
    idle: bool,
}

impl YappReceive {
    /// Starts reception after Send_Init: answers with Rcv_Rdy.
    pub fn start(ctx: Context) -> (Session<Self>, Output) {
        let storage = DiskStorage::new(&ctx);
        Self::start_in(ctx, storage)
    }
}

impl<S: Storage> YappReceive<S> {
    /// [`YappReceive::start`], the files in `storage`.
    pub fn start_in(ctx: Context, storage: S) -> (Session<Self>, Output) {
        let mut out = Output::default();
        out.send(vec![ACK, RCV_RDY]);
        let me = YappReceive {
            storage,
            file: None,
            name: Vec::new(),
            mtime: None,
            blocks: BlockList::default(),
            checksum: false,
            asked_rest: false,
            begun: false,
            complete: Vec::new(),
            names: Vec::new(),
            buffer: Vec::new(),
            since: None,
            cancel: None,
            idle: false,
        };
        (Session::new(ctx, me), out)
    }

    fn fail(&mut self, core: &mut Core, reason: &'static str) {
        self.cancel = Some(reason);
        core.end(EndReason::Aborted);
    }

    fn fail_to_write(&mut self, core: &mut Core, e: std::io::Error, out: &mut Output) {
        out.prompt(Notice::WriteError(e.to_string()));
        self.fail(core, "Cannot write the file");
    }

    /// The file is not taken (Not_Rdy), which ends the transfer.
    fn refuse(&mut self, core: &mut Core, reason: &str, out: &mut Output) {
        out.send(packet(NAK, reason.as_bytes()));
        core.end(EndReason::Aborted);
    }

    /// The header of a file: it is asked for, from where an earlier reception of it ended.
    fn header(&mut self, core: &mut Core, data: &[u8], out: &mut Output) {
        if !std::mem::replace(&mut self.begun, true) {
            out.push(Action::Sound(Sound::Start));
        }
        let Some(h) = parse_header(data) else {
            self.refuse(core, "Invalid header", out);
            return;
        };
        if self.complete.len() >= MAX_FILES {
            return self.refuse(core, "Too many files", out);
        }
        self.mtime = h.date.and_then(crate::send::dos_to_system_time);
        self.checksum = h.date.is_some();
        self.blocks = BlockList::new(h.size, &core.ctx.call);
        // YAPP has no checksum of the file: name, size and date stand for it
        let id =
            [&b"YAPP\0"[..], &h.name, format!("\0{}\0{:?}", h.size, h.date).as_bytes()].concat();
        let key = PartialKey { md5: Md5::digest(&id).into(), call: core.ctx.call.clone() };
        self.name = h.name;
        let offset = match self.storage.open_partial(&key, &mut self.blocks) {
            Ok((mut f, resumed)) => {
                let have = match (resumed, self.blocks.ranges().first()) {
                    (Some(_), Some(&(0, to))) => to + 1,
                    _ => 0,
                };
                let cut = f.truncate(have as u64);
                self.file = Some(f);
                if let Err(e) = cut {
                    return self.fail_to_write(core, e, out);
                }
                have
            }
            Err(e) => {
                out.prompt(e.notice(&core.ctx));
                let reason = match e {
                    OpenError::NoSpace => "No space left",
                    OpenError::Unavailable(_) => "Cannot create the file",
                };
                return self.refuse(core, reason, out);
            }
        };
        self.blocks = BlockList::new(h.size, &core.ctx.call);
        self.blocks.add(0, offset);
        core.progress.set_total(h.size as u64);
        core.progress.set(offset as u64, out);
        self.asked_rest = offset > 0;
        out.send(match (offset, self.checksum) {
            (0, false) => vec![ACK, RCV_FILE],
            (0, true) => vec![ACK, RCV_CHECKSUM],
            (n, c) => packet(NAK, format!("R\0{n}\0{}", if c { "C\0" } else { "" }).as_bytes()),
        });
    }

    fn data(&mut self, core: &mut Core, data: &[u8], now: Instant, out: &mut Output) {
        let at = self.blocks.received();
        let len = data.len() as i64;
        let Some(f) = self.file.as_mut() else {
            return self.fail(core, "Protocol error");
        };
        if at + len > self.blocks.size {
            return self.fail(core, "File longer than announced");
        }
        if let Err(e) = f.write_at(at as u64, data) {
            return self.fail_to_write(core, e, out);
        }
        self.asked_rest = false;
        core.rate.transfer(data.len(), now);
        core.progress.set(self.blocks.add(at, len) as u64, out);
    }

    fn end_of_file(&mut self, core: &mut Core, out: &mut Output) {
        if self.file.is_none() {
            return self.fail(core, "Protocol error");
        }
        self.asked_rest = false;
        if self.blocks.received() != self.blocks.size {
            return self.fail(core, "File shorter than announced");
        }
        out.send(vec![ACK, ACK_EOF]);
        if let Some(f) = self.file.take() {
            self.complete.push(self.storage.commit(f, &self.name, self.mtime));
            self.names.push(self.name.clone());
        }
    }

    fn take_packet(&mut self, core: &mut Core, p: Packet, now: Instant, out: &mut Output) {
        match p {
            Packet::Header(data) if self.file.is_none() => self.header(core, &data, out),
            Packet::Data(data) => self.data(core, &data, now, out),
            Packet::Damaged => self.fail(core, "Checksum error"),
            Packet::Eof => self.end_of_file(core, out),
            Packet::Eot if self.file.is_none() => {
                out.send(vec![ACK, ACK_EOT]);
                core.end(EndReason::Finished);
            }
            // Send_Init repeated
            Packet::Init if !self.begun => {}
            Packet::Nak(reason) => {
                tell_reason(&reason, out);
                core.end(EndReason::Aborted);
            }
            Packet::Cancel(reason) => {
                out.send(vec![ACK, CAN_ACK]);
                tell_reason(&reason, out);
                core.end(EndReason::Aborted);
            }
            Packet::Text(text) => out.push(Action::ShowReceived(text)),
            // text again: the sender has gone, after its files or before the first one
            Packet::Other(mut text) if self.file.is_none() => {
                text.append(&mut self.buffer);
                self.buffer = text;
                let all = !self.complete.is_empty();
                core.end(if all { EndReason::Finished } else { EndReason::Aborted });
            }
            // the sender has given up in the middle of the file; its text is shown
            Packet::Other(mut text) => {
                text.append(&mut self.buffer);
                self.buffer = text;
                self.fail(core, "Protocol error");
            }
            _ => self.fail(core, "Protocol error"),
        }
    }
}

impl<S: Storage> Machine for YappReceive<S> {
    fn file_name(&self) -> Vec<u8> {
        self.name.clone()
    }

    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output) {
        self.since = Some(now);
        self.buffer.extend_from_slice(packet);
        while !core.ending()
            && let Some(p) = next_packet(&mut self.buffer, self.checksum)
        {
            self.take_packet(core, p, now, out);
        }
    }

    fn poll(&mut self, core: &mut Core, now: Instant, _out: &mut Output) {
        let waited = now.saturating_duration_since(*self.since.get_or_insert(now));
        if self.file.is_none() && !self.complete.is_empty() {
            // the end of the transfer has not come after that of the file
            if waited >= core.limits.info_wait {
                core.end(EndReason::Finished);
            }
        } else if waited >= core.limits.idle {
            self.idle = true;
            self.fail(core, "Timeout");
        }
    }

    fn stop(&mut self) {
        self.cancel = Some("Cancelled");
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        let mut leftover = std::mem::take(&mut self.buffer);
        let mut drain = None;
        let ended = matches!(why, EndReason::Cancelled | EndReason::Aborted);
        if why == EndReason::Disconnected {
            leftover.clear();
        }
        if ended && let Some(reason) = self.cancel {
            out.send(packet(CAN, reason.as_bytes()));
            if !self.idle {
                let left = (self.blocks.size - self.blocks.received()).max(0) as u64;
                (leftover, drain) = rest(leftover, left, self.checksum, &core.limits);
            }
        }
        if let Some(f) = self.file.take() {
            // a sender that cannot resume has given up: next time it sends the whole file
            if self.asked_rest && ended && self.cancel.is_none() {
                self.storage.discard(f);
            } else {
                self.storage.keep(f, &self.blocks);
            }
        }
        if ended && (self.begun || self.cancel.is_some()) {
            out.prompt(Notice::YappReceiveAborted);
        }
        if why == EndReason::Finished && !self.complete.is_empty() && core.ctx.remote_terminal {
            // the notice names all files, not only the last one
            self.name = listed(&self.names);
            out.tell(Notice::YappReceiveOk, false);
        }
        if self.complete.is_empty() {
            if self.begun || self.cancel.is_some() {
                push_sound(why, out);
            }
            out.push(Action::Baudrate(0));
            return drain.map_or(Finish::Ended(leftover), Finish::Draining);
        }
        let works = std::mem::take(&mut self.complete);
        let all = Commit::new(move || {
            let run = |w: Work| match w.run() {
                WorkDone::Combined(actions) => actions,
                WorkDone::Md5(_) => Vec::new(),
            };
            works.into_iter().flat_map(run).collect()
        });
        Finish::Storing(Work::Combine(all), leftover, drain)
    }

    fn stored(&mut self, _core: &mut Core, why: EndReason, out: &mut Output) {
        out.push(Action::Baudrate(0));
        push_sound(why, out);
    }
}

/// The names of the files of a transfer in one line, the first few of many.
fn listed(names: &[Vec<u8>]) -> Vec<u8> {
    const LISTED: usize = 5;
    let mut line = names[..names.len().min(LISTED)].join(&b", "[..]);
    if names.len() > LISTED {
        line.extend_from_slice(b", ...");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_few_names_are_listed() {
        let names = |n: usize| (1..=n).map(|i| format!("{i}.txt").into_bytes()).collect::<Vec<_>>();
        assert_eq!(listed(&names(1)), b"1.txt");
        assert_eq!(listed(&names(2)), b"1.txt, 2.txt");
        assert_eq!(listed(&names(6)), b"1.txt, 2.txt, 3.txt, 4.txt, 5.txt, ...");
    }

    #[test]
    fn packets() {
        let mut b =
            b"\x06\x01text\r\x05\x01\x02\x03abc\x02\x03abc\x26\x02\x01a\x00\x10\x02hi".to_vec();
        let mut next = |sum| next_packet(&mut b, sum);
        assert_eq!(next(false), Some(Packet::Ack(1)));
        assert_eq!(next(false), Some(Packet::Other(b"text\r".to_vec())));
        assert_eq!(next(false), Some(Packet::Init));
        assert_eq!(next(false), Some(Packet::Data(b"abc".to_vec())));
        // the sum of the characters, without control character and length
        assert_eq!(next(true), Some(Packet::Data(b"abc".to_vec())));
        assert_eq!(next(true), Some(Packet::Damaged));
        assert_eq!(next(true), Some(Packet::Text(b"hi".to_vec())));
        assert_eq!(next(true), None);
        // length 0 are 256 characters, of data only
        let full = [&[STX, 0][..], &[7; 256]].concat();
        assert_eq!(next_packet(&mut full[..257].to_vec(), false), None);
        assert_eq!(next_packet(&mut full.clone(), false), Some(Packet::Data(vec![7; 256])));
        assert_eq!(next_packet(&mut vec![CAN, 0, 1], false), Some(Packet::Cancel(Vec::new())));
    }

    #[test]
    fn headers() {
        assert_eq!(header(b"a.txt", 1234, 0), b"\x01\x0Ba.txt\x001234\0");
        let h = header(b"a.txt", 1234, 0x5A3B_1C2D);
        assert_eq!(h, b"\x01\x14a.txt\x001234\x005A3B1C2D\0");
        let want = Header { name: b"a.txt".to_vec(), size: 1234, date: Some(0x5A3B_1C2D) };
        assert_eq!(parse_header(&h[2..]), Some(want));
        // a path is no name, blanks around the size, no NUL at the end, another field
        let h = parse_header(b"C:\\x\\b.zip\0 77 \0hello").unwrap();
        assert_eq!((&h.name[..], h.size, h.date), (&b"b.zip"[..], 77, None));
        for bad in [&b""[..], b"a", b"a\0", b"a\0x\0", b"\x0012\0", b"a\0-1\0", b"a\09999999999\0"]
        {
            assert_eq!(parse_header(bad), None, "{bad:?}");
        }
        let long = [&[b'x'; 300][..], b".zip"].concat();
        let h = header(&long, 1, 2);
        assert_eq!(h.len(), PACK_LEN);
        assert!(parse_header(&h[2..]).unwrap().name.ends_with(b"x.zip"));
        assert_eq!(parse_resume(b"R\x00500\0"), Some((500, false)));
        assert_eq!(parse_resume(b"R\x00500\0C\0"), Some((500, true)));
        assert_eq!(parse_resume(b"Read only"), None);
    }
}
