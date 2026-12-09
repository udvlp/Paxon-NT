//! Didadit 0.9.1.
//!
//! Wire format: the sender sends `#DIDADIT#` CR and an INFO block; the receiver answers `#OK#`
//! CR and a START block (with the resume offset). Then blocks only, each framed by FEND (0xC0)
//! with KISS escaping: block id (u16 LE), for ERR/DATA/FIN/REQ/FINACK the file MD5 (16 bytes),
//! the data, then the CRC-16 of all that (u16 LE). DATA carries offset (i32 LE), length (u16 LE)
//! and the bytes; REQ a list of (offset i32 LE, length i32 LE). The sender ends with FIN; the
//! receiver answers REQ for gaps or FINACK when the MD5 of the file matches. The only timeout
//! is the receiver's wait for the INFO block: what follows `#OK#` without being one ends the
//! reception and goes back to the text stream. A partial file stays in the folder for incomplete files, named after MD5 and
//! callsign, with an index file (`.pxi`) of the received ranges for a later resume; one without
//! any data is removed. An empty file (SIZE=0) is a valid transfer, as in Paxon, although the
//! text of error 203 (missing SIZE) also speaks of an empty file.

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use i18n::tr;
use md5::{Digest, Md5};

use crate::common::*;
use crate::postprocess;
use crate::send::{ReadSeek, SendJob, TempFile};

pub const FEND: u8 = 0xC0;
pub const FESC: u8 = 0xDB;
pub const TFEND: u8 = 0xDC;
pub const TFESC: u8 = 0xDD;

pub const BLOCK_INFO: u16 = 1;
pub const BLOCK_START: u16 = 2;
pub const BLOCK_ERR: u16 = 3;
pub const BLOCK_DATA: u16 = 4;
pub const BLOCK_FIN: u16 = 5;
pub const BLOCK_REQ: u16 = 6;
pub const BLOCK_FINACK: u16 = 7;
pub const BLOCK_ECHOREQ: u16 = 9;
pub const BLOCK_ECHOREP: u16 = 10;
pub const BLOCK_ABORT: u16 = 11;
pub const BLOCK_CHAT: u16 = 12;

pub const VERSION: &str = "0.9.1";
pub const FEATURE_CHAT: &str = "CHAT";
pub const DEFAULT_BLOCKSIZE: usize = 1750;
/// The block sizes a station may ask for.
const MIN_BLOCKSIZE: usize = 256;
const MAX_BLOCKSIZE: usize = 16384;

/// Header line that starts a Didadit transfer.
pub const HEADER: &[u8] = b"#DIDADIT#";

/// A frame is at most twice the maximum block size (16384) plus header; data without FEND
/// beyond this limit is discarded.
const MAX_RECEIVE_BUFFER: usize = 4 * 16384;

pub type Md5Digest = [u8; 16];

fn has_md5(id: u16) -> bool {
    matches!(id, BLOCK_ERR | BLOCK_DATA | BLOCK_FIN | BLOCK_REQ | BLOCK_FINACK)
}

/// A block: id, MD5 (for the block types that carry it), data and CRC, escaped and framed
/// by FEND.
pub fn encode_block(id: u16, md5: &Md5Digest, data: &[u8]) -> Vec<u8> {
    let mut block = id.to_le_bytes().to_vec();
    if has_md5(id) {
        block.extend_from_slice(md5);
    }
    block.extend_from_slice(data);
    let crc = crate::crc::crc16(&block, 0);
    block.extend_from_slice(&crc.to_le_bytes());
    let mut out = Vec::with_capacity(block.len() + 8);
    out.push(FEND);
    for b in block {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            b => out.push(b),
        }
    }
    out.push(FEND);
    out
}

/// A decoded block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub id: u16,
    /// Zero for block types without MD5.
    pub md5: Md5Digest,
    pub data: Vec<u8>,
}

/// Decodes the bytes between two FENDs. `None` for a bad escape, a wrong CRC or a block
/// too short.
pub fn decode_block(frame: &[u8]) -> Option<Block> {
    if frame.len() < 4 {
        return None;
    }
    let mut s = Vec::with_capacity(frame.len());
    let mut i = 0;
    while i < frame.len() {
        let c = frame[i];
        if c == FESC {
            i += 1;
            match *frame.get(i)? {
                TFEND => s.push(FEND),
                TFESC => s.push(FESC),
                _ => return None,
            }
        } else {
            s.push(c);
        }
        i += 1;
    }
    if s.len() < 4 {
        return None;
    }
    let crc = u16::from_le_bytes([s[s.len() - 2], s[s.len() - 1]]);
    s.truncate(s.len() - 2);
    if crate::crc::crc16(&s, 0) != crc {
        return None;
    }
    let id = u16::from_le_bytes([s[0], s[1]]);
    let mut md5 = [0u8; 16];
    let data = if has_md5(id) {
        if s.len() < 2 + 16 {
            return None;
        }
        md5.copy_from_slice(&s[2..18]);
        s[18..].to_vec()
    } else {
        s[2..].to_vec()
    };
    Some(Block { id, md5, data })
}

/// An error message: `nnn text`.
pub fn error_string(no: u32, arg: &str) -> String {
    let text = match no {
        100 => format!("Unexpected block type ({arg})"),
        101 => format!("REQ block with data out of range ({arg})"),
        102 => "MD5 validation error".into(),
        103 => "PARTMD5 format error".into(),
        104 => "Invalid offset/blocksize".into(),
        150 => format!("Block type not implemented ({arg})"),
        200 => "Illegal line in INFO block".into(),
        201 => "Illegal line in START block".into(),
        202 => "INFO block without MD5 info".into(),
        203 => "Empty file or missing size info in INFO block".into(),
        204 => "INFO block without BLOCKSIZE info".into(),
        205 => "INFO block without FILENAME info".into(),
        206 => "Block corrupt".into(),
        208 => "Compression type not supported".into(),
        300 => "Could not create file".into(),
        _ => "Unknown Error".into(),
    };
    format!("{no:03} {text}")
}

/// MD5ToString: 32 upper case hex digits.
pub fn md5_to_string(md5: &Md5Digest) -> String {
    md5.iter().map(|b| format!("{b:02X}")).collect()
}

fn string_to_md5(s: &str) -> Option<Md5Digest> {
    if s.len() != 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut d = [0u8; 16];
    for (i, b) in d.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(d)
}

/// Splits a block into packets of [`PACK_LEN`].
fn send_block(out: &mut Output, id: u16, md5: &Md5Digest, data: &[u8]) {
    for chunk in encode_block(id, md5, data).chunks(PACK_LEN) {
        out.send(chunk.to_vec());
    }
}

/// An ERR block with a code below x50 is fatal (SendError).
fn error_is_fatal(no: u32) -> bool {
    no % 100 < 50
}

/// Error code at the start of an ERR block; -1 if none.
fn err_code(data: &[u8]) -> i32 {
    let end = data.iter().position(|&b| b == b' ').unwrap_or(data.len());
    str_to_int_def(&ansi(&data[..end]), -1)
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Block list of the receiver

/// Received ranges of the file, sorted and merged, inclusive ends.
#[derive(Clone, Debug, Default)]
pub struct BlockList {
    ranges: Vec<(i64, i64)>,
    pub size: i64,
    pub call: String,
}

impl BlockList {
    /// Adds a received range; returns the number of bytes received in total. An invalid range
    /// (from the remote station) is ignored.
    pub fn add(&mut self, offset: i64, length: i64) -> i64 {
        if offset >= 0 && length > 0 && offset <= i64::from(i32::MAX) - length {
            let (mut from, mut to) = (offset, offset + length - 1);
            let mut merged = Vec::with_capacity(self.ranges.len() + 1);
            let mut placed = false;
            for &(f, t) in &self.ranges {
                if t + 1 < from {
                    merged.push((f, t));
                } else if to + 1 < f {
                    if !placed {
                        merged.push((from, to));
                        placed = true;
                    }
                    merged.push((f, t));
                } else {
                    from = from.min(f);
                    to = to.max(t);
                }
            }
            if !placed {
                merged.push((from, to));
            }
            self.ranges = merged;
        }
        self.received()
    }

    pub fn received(&self) -> i64 {
        self.ranges.iter().map(|(f, t)| t - f + 1).sum()
    }

    pub fn ranges(&self) -> &[(i64, i64)] {
        &self.ranges
    }

    /// The gaps up to `size`, at most `max`.
    pub fn requests(&self, max: usize) -> Vec<(i32, i32)> {
        let mut r = Vec::new();
        let mut from = 0i64;
        for &(f, t) in &self.ranges {
            let len = f - from;
            if len > 0 {
                r.push((from as i32, len as i32));
                if r.len() >= max {
                    return r;
                }
            }
            from = t + 1;
        }
        let len = self.size - from;
        if len > 0 && r.len() < max {
            r.push((from as i32, len as i32));
        }
        r
    }

    fn complete(&self) -> bool {
        matches!(self.ranges.first(), Some(&(0, t)) if t == self.size - 1)
    }

    /// Writes the ranges of an incomplete file, or removes the index file when the file
    /// is complete (or nothing was received).
    pub fn write_index(&self, path: &Path) -> std::io::Result<()> {
        if !self.ranges.is_empty() && !self.complete() {
            let e = LINE_END;
            let mut s = format!("[File]{e}CALL={}{e}SIZE={}{e}[Blocks]{e}", self.call, self.size);
            for (n, (f, t)) in self.ranges.iter().enumerate() {
                s.push_str(&format!("{n:04}={f},{t}{e}"));
            }
            std::fs::write(path, s)
        } else {
            match std::fs::remove_file(path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        }
    }

    /// The resume offset from the index file (end of the last received range), or `None` if there
    /// is no index file or it belongs to another callsign or size. Clears the list first.
    pub fn read_index(&mut self, path: &Path) -> Option<i64> {
        self.ranges.clear();
        let text = std::fs::read(path).ok()?;
        let ini = Ini::parse(&text);
        let call = ini.get("File", "CALL");
        if call.is_empty() || call != self.call {
            return None;
        }
        if i64::from(str_to_int_def(&ini.get("File", "SIZE"), -1)) != self.size {
            return None;
        }
        // The entries 0000, 0001, ... up to the first one missing; looked up in a map and merged
        // in one pass, so a long index costs no more than its length.
        let blocks = ini.section("Blocks");
        let mut ranges = Vec::new();
        let mut result = 0;
        for n in 0.. {
            let Some(s) = blocks.get(format!("{n:04}").as_str()) else { break };
            let Some(i) = s.find(',') else { break };
            if i == 0 {
                break;
            }
            let from = i64::from(str_to_int_def(&s[..i], -1));
            let to = i64::from(str_to_int_def(&s[i + 1..], -1));
            if from >= 0 && to >= from && to < self.size {
                ranges.push((from, to));
                result = result.max(to + 1);
            }
        }
        ranges.sort_unstable();
        for (from, to) in ranges {
            match self.ranges.last_mut() {
                Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
                _ => self.ranges.push((from, to)),
            }
        }
        Some(result)
    }
}

/// Minimal reader for the INI-style index files (CR LF or LF, names without case).
struct Ini {
    entries: Vec<(String, String, String)>,
}

impl Ini {
    fn parse(text: &[u8]) -> Self {
        let mut entries = Vec::new();
        let mut section = String::new();
        for line in string_list(text) {
            let l = ansi(&line);
            let l = l.trim();
            if let Some(s) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                section = s.trim().to_string();
            } else if let Some((k, v)) = l.split_once('=') {
                entries.push((section.clone(), k.trim().to_string(), v.trim().to_string()));
            }
        }
        Self { entries }
    }

    fn get(&self, section: &str, key: &str) -> String {
        self.entries
            .iter()
            .find(|(s, k, _)| s.eq_ignore_ascii_case(section) && k.eq_ignore_ascii_case(key))
            .map(|(_, _, v)| v.clone())
            .unwrap_or_default()
    }

    /// The entries of a section by name (as written; the first of a name counts).
    fn section(&self, section: &str) -> std::collections::HashMap<&str, &str> {
        let mut map = std::collections::HashMap::new();
        for (s, k, v) in &self.entries {
            if s.eq_ignore_ascii_case(section) {
                map.entry(k.as_str()).or_insert(v.as_str());
            }
        }
        map
    }
}

/// Callsign as part of a file name: only letters, digits and '-'.
fn call_to_file_name(call: &str) -> String {
    call.to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' { c } else { '_' })
        .collect()
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Sender

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SendState {
    Ok,
    Start,
    Data,
    End,
}

/// Sending a file with Didadit.
pub struct DidaditSend {
    ctx: Context,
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
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
}

impl DidaditSend {
    /// Starts the transfer (Init): text before, header, INFO.
    pub fn start(job: SendJob, ctx: Context) -> std::io::Result<(Self, Output)> {
        Self::start_until(job, ctx, &AtomicBool::new(false))
    }

    /// [`DidaditSend::start`]; the MD5 of the file stops once `stop` is set.
    pub fn start_until(
        mut job: SendJob,
        ctx: Context,
        stop: &AtomicBool,
    ) -> std::io::Result<(Self, Output)> {
        let mut out = Output::default();
        let (mut stream, size, mtime) = job.open_source()?;
        let mut me = Self {
            ctx,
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
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
        };
        // The length is an i32 on the wire; larger files must be split.
        if size > i32::MAX as u64 {
            me.state = SendState::End;
            me.fin.set(EndReason::Aborted);
            me.stream = stream;
            me.terminate(&mut out);
            return Ok((me, out));
        }
        out.text(&expand_control_chars(&job.text_before), true);
        me.progress.set(0, &mut out);
        let mut h = Md5::new();
        crate::send::checksum(stream.as_mut(), 65536, stop, |b| h.update(b))?;
        me.md5 = h.finalize().into();
        me.stream = stream;

        let hdr = b"#DIDADIT#\r".to_vec();
        out.send(hdr.clone());
        out.push(Action::ShowSent(hdr));

        me.progress.set_total(size);
        me.progress.set(0, &mut out);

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
        Ok((me, out))
    }

    fn abort(&mut self) {
        self.state = SendState::End;
        self.fin.set(EndReason::Aborted);
    }

    fn send_error(&mut self, out: &mut Output, no: u32, arg: &str) {
        let md5 = self.md5;
        send_block(out, BLOCK_ERR, &md5, error_string(no, arg).as_bytes());
        if error_is_fatal(no) {
            self.abort();
        }
    }

    fn handle_block(&mut self, b: Block, out: &mut Output) {
        match b.id {
            BLOCK_INFO => self.send_error(out, 100, "INFO"),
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
                        self.chat = comma_text(&f.to_uppercase()).iter().any(|s| s == FEATURE_CHAT);
                    }
                    self.chat_now = self.chat;
                    self.state = SendState::Data;
                    self.sending = true;
                }
                // The receiver repeats START when it gets INFO twice: already running.
                SendState::Data => {}
                _ => self.send_error(out, 100, "START"),
            },
            BLOCK_ERR => {
                out.prompt(tr!(i18n::didadit_receive::RECEIVED_ERR, ansi(&b.data)));
                let code = err_code(&b.data);
                if code < 0 || error_is_fatal(code as u32) {
                    self.abort();
                }
            }
            BLOCK_DATA => self.send_error(out, 100, "DATA"),
            BLOCK_FIN => self.send_error(out, 100, "FIN"),
            // Data is requested only once START has set offset and block size.
            BLOCK_REQ if self.state != SendState::Data => self.send_error(out, 100, "REQ"),
            BLOCK_REQ => {
                self.chat_now = self.chat;
                self.req_block(&b.data, out);
            }
            BLOCK_FINACK => {
                self.state = SendState::End;
                self.fin.set(EndReason::Finished);
            }
            BLOCK_ECHOREQ => send_block(out, BLOCK_ECHOREP, &self.md5, &b.data),
            BLOCK_ECHOREP => {}
            BLOCK_ABORT => self.abort(),
            BLOCK_CHAT => out.push(Action::ShowReceived(b.data)),
            id => self.send_error(out, 150, &id.to_string()),
        }
    }

    fn req_block(&mut self, data: &[u8], out: &mut Output) {
        if !data.len().is_multiple_of(8) {
            self.send_error(out, 101, "offset 0, length 0");
            return;
        }
        self.requests.clear();
        for c in data.chunks(8) {
            let off = i64::from(i32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            let len = i64::from(i32::from_le_bytes([c[4], c[5], c[6], c[7]]));
            if off < 0 || len < 1 || off + len > self.size as i64 {
                self.send_error(out, 101, &format!("offset {off}, length {len}"));
                self.requests.clear();
                return;
            }
            self.requests.push_back((off, len));
        }
        self.sending = true;
    }

    fn terminate(&mut self, out: &mut Output) {
        let Some(why) = self.fin.take() else { return };
        let ok = tr!(i18n::didadit_send::DIDADIT_SEND_OK);
        let aborted = tr!(i18n::didadit_send::DIDADIT_SEND_ABORT);
        match why {
            EndReason::Cancelled => send_block(out, BLOCK_ABORT, &self.md5, b""),
            EndReason::Finished => {
                out.text(&expand_control_chars(&self.text_after), true);
                if self.ctx.remote_terminal {
                    out.text(format!("{REMOTE_PROMPT}{ok}\r").as_bytes(), true);
                } else {
                    out.prompt(format!("{ok}\r"));
                }
            }
            _ => {}
        }
        if matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            if self.ctx.remote_terminal {
                out.text(format!("\r{REMOTE_PROMPT}{aborted}\r").as_bytes(), true);
            } else {
                out.prompt(format!("{aborted}\r"));
            }
        }
        let leftover = take_leftover(&mut self.buffer, why, out);
        out.push(Action::Baudrate(0));
        // a temporary part file is deleted with its guard
        drop(self.temp_file.take());
        push_sound(why, out);
        out.end = Some(End { reason: why, leftover });
    }
}

/// What was received after the last block of a transfer: it belongs to the text stream again
/// (`End::leftover`). Without a connection there is no text stream; then it is only shown.
fn take_leftover(buffer: &mut Vec<u8>, why: EndReason, out: &mut Output) -> Vec<u8> {
    let rest = std::mem::take(buffer);
    if why == EndReason::Disconnected {
        if !rest.is_empty() {
            out.push(Action::ShowReceived(rest));
        }
        return Vec::new();
    }
    rest
}

fn push_sound(why: EndReason, out: &mut Output) {
    match why {
        EndReason::Finished => out.push(Action::Sound(Sound::Success)),
        EndReason::Cancelled => out.push(Action::Sound(Sound::Cancel)),
        EndReason::Aborted => out.push(Action::Sound(Sound::Error)),
        EndReason::Disconnected => {}
    }
}

/// Position of `pat` in `s`.
pub(crate) fn find(s: &[u8], pat: &[u8]) -> Option<usize> {
    s.windows(pat.len()).position(|w| w == pat)
}

impl Transfer for DidaditSend {
    fn receive(&mut self, packet: &[u8], now: Instant) -> Output {
        let _ = now;
        let mut out = Output::default();
        if self.state == SendState::End {
            return out;
        }
        self.buffer.extend_from_slice(packet);
        while self.state != SendState::End {
            if self.state == SendState::Ok {
                if let Some(i) = find(&self.buffer, b"#ABORT#\r") {
                    let shown: Vec<u8> = self.buffer.drain(..i + 8).collect();
                    out.push(Action::ShowReceived(shown));
                    self.abort();
                    break;
                } else if let Some(i) = find(&self.buffer, b"#OK#\r") {
                    let shown: Vec<u8> = self.buffer.drain(..i + 5).collect();
                    out.push(Action::ShowReceived(shown));
                    self.state = SendState::Start;
                } else {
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
                    self.handle_block(b, &mut out);
                }
            }
        }
        if self.buffer.len() > MAX_RECEIVE_BUFFER {
            self.buffer.clear();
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
                send_block(&mut out, BLOCK_ABORT, &self.md5, b"");
                self.abort();
                self.terminate(&mut out);
                return out;
            }
            if !is_req {
                self.offset = o as u64 + n as u64;
            }
            data.truncate(n);
        }
        if !data.is_empty() {
            let n = data.len();
            if !is_req {
                self.progress.set(o as u64 + n as u64, &mut out);
            }
            self.rate.transfer(n, now);
            let mut d = Vec::with_capacity(6 + n);
            d.extend_from_slice(&(o as i32).to_le_bytes());
            d.extend_from_slice(&(n as u16).to_le_bytes());
            d.extend_from_slice(&data);
            send_block(&mut out, BLOCK_DATA, &self.md5, &d);
        } else {
            // If FINACK does not arrive, the transfer waits until it is cancelled.
            send_block(&mut out, BLOCK_FIN, &self.md5, b"");
            self.sending = false;
            // typed text waits from now on, until a REQ asks for more data
            self.chat_now = false;
        }
        out
    }

    fn wants_send_ready(&self) -> bool {
        self.sending && self.state != SendState::End
    }

    fn user_text(&mut self, text: &[u8]) -> Option<Output> {
        if !self.chat_now || self.fin.done() {
            return None;
        }
        let mut out = Output::default();
        send_block(&mut out, BLOCK_CHAT, &self.md5, text);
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
        self.state = SendState::End;
        self.terminate(&mut out);
        out
    }

    fn disconnected(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Disconnected);
        self.state = SendState::End;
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

pub(crate) fn read_full(r: &mut dyn Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

////////////////////////////////////////////////////////////////////////////////////////////////
// Receiver

/// Whether the first `size` bytes of the file have the MD5 `md5`.
fn file_md5_ok(f: &mut File, size: u64, md5: &Md5Digest) -> bool {
    let mut check = || -> std::io::Result<bool> {
        f.seek(SeekFrom::Start(0))?;
        let mut h = Md5::new();
        let mut buf = vec![0u8; 65536];
        let mut remaining = size;
        while remaining > 0 {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            let n = n.min(remaining as usize);
            h.update(&buf[..n]);
            remaining -= n as u64;
        }
        let d: Md5Digest = h.finalize().into();
        Ok(remaining == 0 && &d == md5)
    };
    check().unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecvState {
    Info,
    Data,
    End,
}

/// Receiving a file with Didadit.
pub struct DidaditReceive {
    ctx: Context,
    limits: Limits,
    state: RecvState,
    md5: Md5Digest,
    md5_error: bool,
    buffer: Vec<u8>,
    /// Waiting for the INFO block: since when, and all that was received meanwhile. The header
    /// line alone starts the reception, so a line `#DIDADIT#` in a text would otherwise
    /// swallow whatever follows it ([`Limits::info_wait`], [`Limits::info_bytes`]).
    info_since: Option<Instant>,
    info_seen: Vec<u8>,
    block_size: usize,
    blocks: BlockList,
    index_name: String,
    file: Option<File>,
    file_path: PathBuf,
    target_name: Vec<u8>,
    start_text: Vec<u8>,
    chat: bool,
    progress: Progress,
    rate: RateMeter,
    fin: Finishing,
    /// The MD5 check of the complete file, running in a thread of its own.
    check: Option<std::sync::mpsc::Receiver<bool>>,
}

impl DidaditReceive {
    /// Starts reception after the header line `#DIDADIT#` (Init): answers `#OK#`.
    pub fn start(header: &[u8], ctx: Context) -> (Self, Output) {
        let _ = header;
        let mut out = Output::default();
        let me = Self {
            ctx,
            limits: Limits::default(),
            state: RecvState::Info,
            md5: [0; 16],
            md5_error: false,
            buffer: Vec::new(),
            info_since: None,
            info_seen: Vec::new(),
            block_size: DEFAULT_BLOCKSIZE,
            blocks: BlockList::default(),
            index_name: String::new(),
            file: None,
            file_path: PathBuf::new(),
            target_name: Vec::new(),
            start_text: Vec::new(),
            chat: false,
            progress: Progress::default(),
            rate: RateMeter::default(),
            fin: Finishing::default(),
            check: None,
        };
        let ok = b"#OK#\r".to_vec();
        out.send(ok.clone());
        out.push(Action::ShowSent(ok));
        out.push(Action::Sound(Sound::Start));
        (me, out)
    }

    /// The time of the start, from which the wait for the INFO block counts. Without it the
    /// wait counts from the first packet or timer call.
    pub fn started(&mut self, now: Instant) {
        self.info_since = Some(now);
    }

    /// No INFO block came: what was received since `#OK#` was no Didadit and goes back to the
    /// text stream.
    fn give_up_waiting(&mut self) {
        self.buffer = std::mem::take(&mut self.info_seen);
        self.abort();
    }

    /// Path of the partial file while the transfer runs.
    pub fn partial_file(&self) -> &Path {
        &self.file_path
    }

    fn abort(&mut self) {
        self.state = RecvState::End;
        self.fin.set(EndReason::Aborted);
    }

    fn send_error(&mut self, out: &mut Output, no: u32, arg: &str) {
        let md5 = self.md5;
        send_block(out, BLOCK_ERR, &md5, error_string(no, arg).as_bytes());
        if error_is_fatal(no) {
            self.abort();
        }
    }

    fn info_block(&mut self, data: &[u8], out: &mut Output) {
        let l = string_list(data);
        if self.state == RecvState::Data {
            // A sender repeats INFO when START is late: answer it again.
            let same = list_value(&l, "MD5").eq_ignore_ascii_case(&md5_to_string(&self.md5))
                && i64::from(str_to_int_def(&list_value(&l, "SIZE"), -1)) == self.blocks.size;
            if same {
                let st = self.start_text.clone();
                send_block(out, BLOCK_START, &self.md5, &st);
            } else {
                self.send_error(out, 100, "INFO");
            }
            return;
        }
        if self.state != RecvState::Info {
            self.send_error(out, 100, "INFO");
            return;
        }
        let file_name = list_value_raw(&l, "FILENAME");
        let file_len = i64::from(str_to_int_def(&list_value(&l, "SIZE"), -1));
        self.blocks.size = file_len;
        let Some(md5) = string_to_md5(&list_value(&l, "MD5")) else {
            self.send_error(out, 202, "");
            return;
        };
        self.md5 = md5;
        if file_len < 0 {
            self.send_error(out, 203, "");
            return;
        }
        if ansi(&file_name).trim().is_empty() {
            self.send_error(out, 205, "");
            return;
        }
        let n = str_to_int_def(&list_value(&l, "BLOCKSIZE"), 0);
        self.chat = comma_text(&list_value(&l, "FEATURES"))
            .iter()
            .any(|s| s.eq_ignore_ascii_case(FEATURE_CHAT));
        let other_block_size = !(MIN_BLOCKSIZE as i32..=MAX_BLOCKSIZE as i32).contains(&n);
        self.block_size = if other_block_size { DEFAULT_BLOCKSIZE } else { n as usize };

        // The partial file is named after MD5 and callsign; it is resumed only if its index
        // file names the same callsign and size. Otherwise it is emptied, but only once it is
        // open and locked (`open_partial`): a file without index can also be the one a running
        // transfer of the same file is writing, and that one must stay as it is.
        self.blocks.call = self.ctx.call.to_uppercase();
        let base = format!("{}_{}", md5_to_string(&self.md5), call_to_file_name(&self.ctx.call));
        let _ = std::fs::create_dir_all(&self.ctx.incomplete_dir);
        let path = self.ctx.incomplete_dir.join(format!("{base}.pxf"));
        let index = self.ctx.incomplete_dir.join(format!("{base}.pxi"));
        let mut offset = None;
        if path.exists() {
            offset = self.blocks.read_index(&index);
        }
        // Data is written at the offsets the sender gives, up to SIZE: refuse a file that does
        // not fit on the drive (a forged SIZE would fill it with zeros). If the free space
        // cannot be determined, the check is skipped.
        let have = if offset.is_some() {
            std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        let need = (file_len as u64).saturating_sub(have);
        if fs4::available_space(&self.ctx.incomplete_dir).is_ok_and(|free| need > free) {
            self.send_error(out, 300, "");
            self.abort();
            return;
        }
        let opened = open_partial(&path, offset.is_none());
        let offset = offset.unwrap_or(0);
        self.index_name = base;
        self.file_path = path;
        self.target_name = file_name;
        self.progress.set_total(file_len as u64);
        self.progress.set(0, out);
        match opened {
            Ok(f) => self.file = Some(f),
            Err(_) => {
                self.send_error(out, 300, "");
                self.abort();
                return;
            }
        }
        let mut s = format!("OFFSET={offset}\r");
        if other_block_size {
            s.push_str(&format!("BLOCKSIZE={}\r", self.block_size));
        }
        s.push_str(&format!("VERSION={VERSION}\r"));
        if self.chat {
            s.push_str(&format!("FEATURES={FEATURE_CHAT}\r"));
        }
        self.start_text = s.into_bytes();
        let st = self.start_text.clone();
        send_block(out, BLOCK_START, &self.md5, &st);
        self.state = RecvState::Data;
    }

    /// A DATA block: false if the file is not writable. Faulty blocks are discarded.
    fn data_block(&mut self, data: &[u8], md5: &Md5Digest, out: &mut Output, now: Instant) -> bool {
        if data.len() < 6 || md5 != &self.md5 {
            return true;
        }
        // The file is complete and its MD5 is being checked: nothing is written into it now.
        if self.check.is_some() {
            return true;
        }
        let off = i64::from(i32::from_le_bytes([data[0], data[1], data[2], data[3]]));
        let len = usize::from(u16::from_le_bytes([data[4], data[5]]));
        if len == 0 {
            return true;
        }
        if data.len() < len + 6 {
            return true;
        }
        if off < 0 || off > self.blocks.size - len as i64 {
            self.send_error(out, 104, "");
            return true;
        }
        let Some(f) = self.file.as_mut() else {
            return false;
        };
        let ok = f
            .seek(SeekFrom::Start(off as u64))
            .and_then(|_| f.write_all(&data[6..6 + len]))
            .is_ok();
        if ok {
            self.rate.transfer(len, now);
            let total = self.blocks.add(off, len as i64);
            self.progress.set(total as u64, out);
        }
        ok
    }

    fn fin_block(&mut self, out: &mut Output) {
        if self.state != RecvState::Data {
            self.send_error(out, 100, "FIN");
            return;
        }
        let max = (self.block_size / 8).saturating_sub(1);
        let reqs = self.blocks.requests(max);
        if !reqs.is_empty() {
            let mut s = Vec::with_capacity(8 * reqs.len());
            for (o, l) in reqs {
                s.extend_from_slice(&o.to_le_bytes());
                s.extend_from_slice(&l.to_le_bytes());
            }
            send_block(out, BLOCK_REQ, &self.md5, &s);
        } else if self.check.is_none() {
            // the MD5 of a large file takes a while: in a thread, the answer comes with
            // send_ready (a FIN repeated meanwhile is not checked twice). The thread reads
            // through a handle of its own: a cloned one would share its position with the
            // one that writes.
            let (tx, rx) = std::sync::mpsc::channel();
            let (size, md5) = (self.blocks.size as u64, self.md5);
            // a resumed partial file may be longer than this transfer says
            let ready = self.file.as_mut().is_some_and(|f| {
                let cut = match f.metadata() {
                    Ok(m) if m.len() > size => f.set_len(size),
                    Ok(_) => Ok(()),
                    Err(e) => Err(e),
                };
                cut.and_then(|_| f.flush()).is_ok()
            });
            let reader = if ready { File::open(&self.file_path).ok() } else { None };
            match reader {
                Some(mut f) => {
                    std::thread::spawn(move || {
                        let _ = tx.send(file_md5_ok(&mut f, size, &md5));
                    });
                }
                None => {
                    let _ = tx.send(false);
                }
            }
            self.check = Some(rx);
        }
    }

    /// The result of the MD5 check: FINACK, or error 102 (the file is deleted).
    fn checked(&mut self, ok: bool, out: &mut Output) {
        if self.state != RecvState::Data {
            return;
        }
        if ok {
            send_block(out, BLOCK_FINACK, &self.md5, b"");
            self.state = RecvState::End;
            self.fin.set(EndReason::Finished);
        } else {
            self.md5_error = true;
            self.send_error(out, 102, "");
        }
    }

    fn handle_block(&mut self, b: Block, out: &mut Output, now: Instant) {
        match b.id {
            BLOCK_INFO => self.info_block(&b.data, out),
            BLOCK_START => self.send_error(out, 100, "START"),
            BLOCK_ERR => {
                out.prompt(tr!(i18n::didadit_receive::RECEIVED_ERR, ansi(&b.data)));
                let code = err_code(&b.data);
                if code < 0 || error_is_fatal(code as u32) {
                    self.abort();
                }
            }
            BLOCK_DATA => {
                if self.state != RecvState::Data {
                    self.send_error(out, 100, "DATA");
                } else if !self.data_block(&b.data, &b.md5, out, now) {
                    self.send_error(out, 300, "");
                    self.abort();
                }
            }
            BLOCK_FIN => self.fin_block(out),
            BLOCK_REQ => self.send_error(out, 100, "REQ"),
            BLOCK_FINACK => self.send_error(out, 100, "FINACK"),
            BLOCK_ECHOREQ => send_block(out, BLOCK_ECHOREP, &self.md5, &b.data),
            BLOCK_ECHOREP => {}
            BLOCK_ABORT => self.abort(),
            BLOCK_CHAT => out.push(Action::ShowReceived(b.data)),
            id => self.send_error(out, 150, &id.to_string()),
        }
    }

    fn terminate(&mut self, out: &mut Output) {
        let Some(why) = self.fin.take() else { return };
        let aborted = tr!(i18n::didadit_receive::DIDADIT_RECEIVE_ABORT);
        match why {
            EndReason::Cancelled => send_block(out, BLOCK_ABORT, &self.md5, b""),
            EndReason::Finished if self.ctx.remote_terminal => {
                out.text(
                    format!("{REMOTE_PROMPT}{}\r", tr!(i18n::didadit_receive::DIDADIT_RECEIVE_OK))
                        .as_bytes(),
                    true,
                );
            }
            _ => {}
        }
        if matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            if self.ctx.remote_terminal {
                out.text(format!("\r{REMOTE_PROMPT}{aborted}\r").as_bytes(), true);
            } else {
                out.prompt(format!("{aborted}\r"));
            }
        }
        let leftover = take_leftover(&mut self.buffer, why, out);
        let opened = self.file.is_some();
        if let Some(f) = self.file.take() {
            let _ = f.sync_all();
        }
        if why == EndReason::Finished && opened {
            postprocess::execute(&self.file_path, &self.target_name, &self.ctx, out);
        }
        if opened {
            let index = self.ctx.incomplete_dir.join(format!("{}.pxi", self.index_name));
            let _ = self.blocks.write_index(&index);
            // Nothing received: there is nothing to resume, and no empty file stays behind
            // for every INFO block a station sends. (Only a file this transfer had open; one
            // it could not open belongs to another transfer.)
            if why != EndReason::Finished && self.blocks.ranges().is_empty() {
                let _ = std::fs::remove_file(&self.file_path);
            }
        }
        out.push(Action::Baudrate(0));
        if self.md5_error {
            let _ = std::fs::remove_file(&self.file_path);
        }
        push_sound(why, out);
        out.end = Some(End { reason: why, leftover });
    }
}

/// The partial file, kept open for the transfer: others may read it but not write it,
/// so a second transfer of the same file from the same station fails
/// (error 300) instead of writing into it as well. `fresh`: not resumed; what the file holds is
/// dropped, once it is certain that no other transfer has it.
fn open_partial(path: &Path, fresh: bool) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        o.share_mode(FILE_SHARE_READ);
    }
    let f = o.open(path)?;
    // elsewhere an advisory lock, which only Paxon heeds
    #[cfg(not(windows))]
    if f.try_lock().is_err() {
        return Err(std::io::Error::from(std::io::ErrorKind::WouldBlock));
    }
    if fresh {
        f.set_len(0)?;
    }
    Ok(f)
}

fn list_value_raw(lines: &[Vec<u8>], name: &str) -> Vec<u8> {
    for l in lines {
        if let Some(p) = l.iter().position(|&b| b == b'=')
            && l[..p].eq_ignore_ascii_case(name.as_bytes())
        {
            return l[p + 1..].to_vec();
        }
    }
    Vec::new()
}

impl Transfer for DidaditReceive {
    fn file_name(&self) -> Vec<u8> {
        self.target_name.clone()
    }

    fn receive(&mut self, packet: &[u8], now: Instant) -> Output {
        let mut out = Output::default();
        if self.state == RecvState::End {
            return out;
        }
        if self.state == RecvState::Info {
            self.info_since.get_or_insert(now);
            self.info_seen.extend_from_slice(packet);
            // a sender starts its INFO block right after the header line
            if self.info_seen.first().is_some_and(|&b| b != FEND) {
                self.give_up_waiting();
                self.terminate(&mut out);
                return out;
            }
        }
        self.buffer.extend_from_slice(packet);
        while self.state != RecvState::End {
            let Some(i) = self.buffer.iter().position(|&b| b == FEND) else {
                break;
            };
            let frame: Vec<u8> = self.buffer.drain(..=i).take(i).collect();
            if !frame.is_empty()
                && let Some(b) = decode_block(&frame)
            {
                self.handle_block(b, &mut out, now);
            }
        }
        match self.state {
            // (checked after the blocks of the packet: an INFO block ending in it counts)
            RecvState::Info if self.info_seen.len() > self.limits.info_bytes => {
                self.give_up_waiting()
            }
            RecvState::Info => {}
            _ => self.info_seen = Vec::new(),
        }
        if self.buffer.len() > MAX_RECEIVE_BUFFER {
            self.buffer.clear();
        }
        self.terminate(&mut out);
        out
    }

    fn send_ready(&mut self, _now: Instant) -> Output {
        let mut out = Output::default();
        let r = match self.check.as_ref().map(|rx| rx.try_recv()) {
            Some(Ok(ok)) => ok,
            Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => false,
            _ => return out,
        };
        self.check = None;
        self.checked(r, &mut out);
        self.terminate(&mut out);
        out
    }

    /// While the MD5 check runs: its answer is sent once it is there.
    fn wants_send_ready(&self) -> bool {
        self.check.is_some()
    }

    fn user_text(&mut self, text: &[u8]) -> Option<Output> {
        if !self.chat || self.fin.done() {
            return None;
        }
        let mut out = Output::default();
        send_block(&mut out, BLOCK_CHAT, &self.md5, text);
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
        if self.state == RecvState::Info {
            let since = *self.info_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= self.limits.info_wait {
                self.give_up_waiting();
                self.terminate(&mut out);
            }
        }
        out
    }

    fn cancel(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Cancelled);
        self.state = RecvState::End;
        self.terminate(&mut out);
        out
    }

    fn disconnected(&mut self) -> Output {
        let mut out = Output::default();
        self.fin.set(EndReason::Disconnected);
        self.state = RecvState::End;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_round_trip_with_escapes() {
        let md5 = [0xC0u8; 16];
        let data = [0xC0, 0xDB, 1, 2, 0xDC, 0xDD];
        let enc = encode_block(BLOCK_DATA, &md5, &data);
        assert_eq!(enc[0], FEND);
        assert_eq!(*enc.last().unwrap(), FEND);
        assert!(!enc[1..enc.len() - 1].contains(&FEND));
        let b = decode_block(&enc[1..enc.len() - 1]).unwrap();
        assert_eq!(b, Block { id: BLOCK_DATA, md5, data: data.to_vec() });
        // A flipped bit fails the CRC.
        let mut bad = enc[1..enc.len() - 1].to_vec();
        bad[3] ^= 1;
        assert!(decode_block(&bad).is_none());
    }

    #[test]
    fn block_known_answer() {
        // ABORT without data: id 11 LE, CRC-16 of [0x0B, 0x00] in shift register form.
        let enc = encode_block(BLOCK_ABORT, &[0; 16], b"");
        let crc = crate::crc::crc16(&[0x0B, 0x00], 0);
        assert_eq!(crc, 0x0B00);
        assert_eq!(enc, vec![FEND, 0x0B, 0x00, 0x00, 0x0B, FEND]);
        // INFO without MD5, START likewise.
        let b = decode_block(&encode_block(BLOCK_START, &[7; 16], b"OFFSET=0\r")[1..]).is_none();
        assert!(b, "trailing FEND is not part of the frame");
    }

    #[test]
    fn block_list_merges_and_requests() {
        let mut l = BlockList { size: 100, ..Default::default() };
        assert_eq!(l.add(10, 10), 10);
        assert_eq!(l.add(30, 10), 20);
        assert_eq!(l.add(20, 10), 30); // joins both
        assert_eq!(l.ranges(), &[(10, 39)]);
        assert_eq!(l.add(5, 10), 35); // overlaps the start
        assert_eq!(l.add(-1, 5), 35);
        assert_eq!(l.add(60, 5), 40);
        assert_eq!(l.requests(10), vec![(0, 5), (40, 20), (65, 35)]);
        assert_eq!(l.requests(2), vec![(0, 5), (40, 20)]);
        l.add(0, 100);
        assert!(l.requests(10).is_empty());
        assert!(l.complete());
    }

    #[test]
    fn index_file_round_trip() {
        let dir = crate::tests::TempDir::new("idx");
        let p = dir.path().join("x.pxi");
        let mut l = BlockList { size: 1000, call: "DL1ABC".into(), ..Default::default() };
        l.add(0, 100);
        l.add(200, 50);
        l.write_index(&p).unwrap();
        let mut r = BlockList { size: 1000, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(r.read_index(&p), Some(250));
        assert_eq!(r.ranges(), &[(0, 99), (200, 249)]);
        // Other callsign or size: not this transfer.
        let mut o = BlockList { size: 1000, call: "DL2XYZ".into(), ..Default::default() };
        assert_eq!(o.read_index(&p), None);
        let mut o = BlockList { size: 999, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(o.read_index(&p), None);
        // An index file with CR LF.
        std::fs::write(&p, "[File]\r\nCALL=DL1ABC\r\nSIZE=1000\r\n[Blocks]\r\n0000=5,9\r\n")
            .unwrap();
        assert_eq!(r.read_index(&p), Some(10));
        // Entries in any order, overlapping and adjoining; the list ends at the first gap in
        // the numbering.
        let text = "[File]\nCALL=DL1ABC\nSIZE=1000\n[Blocks]\n0000=200,249\n0001=0,99\n\
                    0002=100,150\n0003=120,130\n0005=500,600\n";
        std::fs::write(&p, text).unwrap();
        assert_eq!(r.read_index(&p), Some(250));
        assert_eq!(r.ranges(), &[(0, 150), (200, 249)]);
        // a long index
        let mut text = "[File]\nCALL=DL1ABC\nSIZE=1000000\n[Blocks]\n".to_string();
        for n in 0..5000 {
            text.push_str(&format!("{n:04}={},{}\n", n * 100, n * 100 + 49));
        }
        std::fs::write(&p, text).unwrap();
        let mut big = BlockList { size: 1_000_000, call: "DL1ABC".into(), ..Default::default() };
        assert_eq!(big.read_index(&p), Some(499_950));
        assert_eq!(big.ranges().len(), 5000);
        assert_eq!(big.received(), 250_000);
        // Complete: the index file goes.
        l.add(0, 1000);
        l.write_index(&p).unwrap();
        assert!(!p.exists());
    }

    /// A partial file being received cannot be written by a second transfer.
    #[test]
    fn partial_file_is_locked_while_received() {
        let dir = std::env::temp_dir().join(format!("paxon-pxf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("A_B.pxf");
        let first = open_partial(&p, true).unwrap();
        assert!(open_partial(&p, false).is_err());
        // reading stays possible
        assert!(File::open(&p).is_ok());
        drop(first);
        assert!(open_partial(&p, false).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn errors() {
        assert_eq!(
            error_string(101, "offset 5, length 0"),
            "101 REQ block with data out of range (offset 5, length 0)"
        );
        assert_eq!(error_string(300, ""), "300 Could not create file");
        // an unknown block names its type
        assert_eq!(error_string(150, "8"), "150 Block type not implemented (8)");
        assert!(error_is_fatal(202) && error_is_fatal(300) && !error_is_fatal(150));
        assert_eq!(err_code(b"102 MD5 validation error"), 102);
        assert_eq!(err_code(b"x"), -1);
    }
}
