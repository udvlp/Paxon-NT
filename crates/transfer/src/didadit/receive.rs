//! The receiver: `#OK#` and START after INFO, the DATA into the partial file, REQ for the gaps
//! or FINACK after FIN once the MD5 of the file matches.

use portable::time::{Duration, Instant, SystemTime};

use super::blocklist::BlockList;
use super::take_leftover;
use super::wire::*;
use crate::common::*;
use crate::drain::{Drain, Drained};
use crate::session::{Core, Finish, Machine, Session};
use crate::storage::{DiskStorage, Md5Check, PartialFile, PartialKey, Storage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecvState {
    Info,
    Data,
    End,
}

/// REQ blocks in a row that brought nothing new, after which the reception gives up: a sender
/// whose data does not fit would else be asked for it for ever.
const MAX_IDLE_REQS: u32 = 5;

/// Receiving a file with Didadit.
pub struct DidaditReceive<S: Storage = DiskStorage> {
    state: RecvState,
    md5: Md5Digest,
    md5_error: bool,
    buffer: Vec<u8>,
    /// `#OK#` has been sent: the first block has come. The header line alone may stand in a
    /// text, so it is not answered.
    answered: bool,
    /// Waiting for the INFO block: since when, and all that was received meanwhile. The header
    /// line alone starts the reception, so a line `#DIDADIT#` in a text would otherwise
    /// swallow whatever follows it ([`Limits::info_wait`], [`Limits::info_bytes`]).
    info_since: Option<Instant>,
    info_seen: Vec<u8>,
    block_size: usize,
    blocks: BlockList,
    storage: S,
    file: Option<S::Partial>,
    target_name: Vec<u8>,
    /// The date of the file (TIME of INFO).
    mtime: Option<SystemTime>,
    /// The bytes received at the last REQ, and how many in a row found no more.
    last_req: Option<i64>,
    idle_reqs: u32,
    start_text: Vec<u8>,
    chat: bool,
    /// The MD5 of the complete file is being checked by the caller ([`Work::Md5`]).
    checking: bool,
    /// This side ends the reception (cancelled, a fatal error of its own): the sender may
    /// still send.
    own_end: bool,
}

impl DidaditReceive {
    /// Starts reception after the header line `#DIDADIT#` (Init); the INFO block that follows
    /// it is answered with `#OK#` and START.
    pub fn start(header: &[u8], ctx: Context) -> (Session<Self>, Output) {
        let storage = DiskStorage::new(&ctx);
        Self::start_in(header, ctx, storage)
    }
}

impl<S: Storage> DidaditReceive<S> {
    /// [`DidaditReceive::start`], the file in `storage`.
    pub fn start_in(header: &[u8], ctx: Context, storage: S) -> (Session<Self>, Output) {
        let _ = header;
        let me = Self {
            state: RecvState::Info,
            md5: [0; 16],
            md5_error: false,
            buffer: Vec::new(),
            answered: false,
            info_since: None,
            info_seen: Vec::new(),
            block_size: DEFAULT_BLOCKSIZE,
            blocks: BlockList::default(),
            storage,
            file: None,
            target_name: Vec::new(),
            mtime: None,
            last_req: None,
            idle_reqs: 0,
            start_text: Vec::new(),
            chat: false,
            checking: false,
            own_end: false,
        };
        (Session::new(ctx, me), Output::default())
    }

    /// The other station does send a file: `#OK#`, for which it waits.
    fn answer(&mut self, out: &mut Output) {
        if std::mem::replace(&mut self.answered, true) {
            return;
        }
        let ok = b"#OK#\r".to_vec();
        out.send(ok.clone());
        out.push(Action::ShowSent(ok));
        out.push(Action::Sound(Sound::Start));
    }

    /// The time of the start, from which the wait for the INFO block counts. Without it the
    /// wait counts from the first packet or timer call.
    pub fn started(&mut self, now: Instant) {
        self.info_since = Some(now);
    }

    /// No INFO block came: what was received since the header was no Didadit and goes back to the
    /// text stream.
    fn give_up_waiting(&mut self, core: &mut Core) {
        self.buffer = std::mem::take(&mut self.info_seen);
        self.abort(core);
    }

    fn abort(&mut self, core: &mut Core) {
        self.state = RecvState::End;
        core.end(EndReason::Aborted);
    }

    fn send_error(&mut self, core: &mut Core, out: &mut Output, no: u32, arg: &str) {
        send_block(out, BLOCK_ERR, &self.md5, error_string(no, arg).as_bytes());
        if error_is_fatal(no) {
            self.own_end = true;
            self.abort(core);
        }
    }

    fn info_block(&mut self, core: &mut Core, data: &[u8], out: &mut Output) {
        let l = string_list(data);
        if self.state == RecvState::Data {
            // A sender repeats INFO when START is late: answer it again.
            let same = list_value(&l, "MD5").eq_ignore_ascii_case(&md5_to_string(&self.md5))
                && i64::from(str_to_int_def(&list_value(&l, "SIZE"), -1)) == self.blocks.size;
            if same {
                send_block(out, BLOCK_START, &self.md5, &self.start_text);
            } else {
                self.send_error(core, out, 100, "INFO");
            }
            return;
        }
        if self.state != RecvState::Info {
            self.send_error(core, out, 100, "INFO");
            return;
        }
        let file_name = list_value_raw(&l, "FILENAME").to_vec();
        let file_len = i64::from(str_to_int_def(&list_value(&l, "SIZE"), -1));
        self.blocks.size = file_len;
        let Some(md5) = string_to_md5(&list_value(&l, "MD5")) else {
            self.send_error(core, out, 202, "");
            return;
        };
        self.md5 = md5;
        if file_len < 0 {
            self.send_error(core, out, 203, "");
            return;
        }
        if ansi(&file_name).trim().is_empty() {
            self.send_error(core, out, 205, "");
            return;
        }
        self.mtime = file_time(&list_value(&l, "TIME"), core.ctx.remote_paxon, SystemTime::now());
        let n = str_to_int_def(&list_value(&l, "BLOCKSIZE"), 0);
        self.chat = delphi::comma_text::parse(&list_value(&l, "FEATURES"))
            .iter()
            .any(|s| s.eq_ignore_ascii_case(FEATURE_CHAT));
        let other_block_size = !(MIN_BLOCKSIZE as i32..=MAX_BLOCKSIZE as i32).contains(&n);
        self.block_size = if other_block_size { DEFAULT_BLOCKSIZE } else { n as usize };

        // The partial file of this file from this station, resumed where its resume data
        // fits; not one another transfer writes.
        self.blocks.call = core.ctx.call.to_uppercase();
        let key = PartialKey { md5: self.md5, call: core.ctx.call.clone() };
        // no room for it, or written by another transfer: error 300 (fatal, it aborts)
        let (f, offset) = match self.storage.open_partial(&key, &mut self.blocks) {
            Ok(opened) => opened,
            Err(e) => {
                out.prompt(e.notice(&core.ctx));
                self.send_error(core, out, 300, "");
                return;
            }
        };
        self.file = Some(f);
        let offset = offset.unwrap_or(0);
        self.target_name = file_name;
        core.progress.set_total(file_len as u64);
        core.progress.set(0, out);
        let mut s = format!("OFFSET={offset}\r");
        if other_block_size {
            s.push_str(&format!("BLOCKSIZE={}\r", self.block_size));
        }
        s.push_str(&format!("VERSION={VERSION}\r"));
        if self.chat {
            s.push_str(&format!("FEATURES={FEATURE_CHAT}\r"));
        }
        self.start_text = s.into_bytes();
        send_block(out, BLOCK_START, &self.md5, &self.start_text);
        self.state = RecvState::Data;
    }

    /// A DATA block: false if the file is not writable. Faulty blocks are discarded. The MD5
    /// it names is not looked at (some senders name that of the part they send): the block
    /// has a CRC of its own, and the MD5 of the whole file decides at the end.
    fn data_block(&mut self, core: &mut Core, data: &[u8], out: &mut Output, now: Instant) -> bool {
        if data.len() < 6 {
            return true;
        }
        // The file is complete and its MD5 is being checked: nothing is written into it now.
        if self.checking {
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
        // Only up to RECEIVE_WINDOW blocks beyond the highest byte received (TR-2 (b)): a
        // forged SIZE with a block near its end would otherwise make the file that large at
        // once. Senders send in order and resume at the OFFSET of START, which is that byte;
        // the gaps a REQ asks for lie below it.
        let high = self.blocks.ranges().last().map_or(0, |r| r.1 + 1);
        let window = (RECEIVE_WINDOW * self.block_size) as i64;
        if off < 0 || off > self.blocks.size - len as i64 || off + len as i64 > high + window {
            self.send_error(core, out, 104, "");
            return true;
        }
        let Some(f) = self.file.as_mut() else {
            return false;
        };
        if let Err(e) = f.write_at(off as u64, &data[6..6 + len]) {
            out.prompt(Notice::WriteError(e.to_string()));
            return false;
        }
        core.rate.transfer(len, now);
        let total = self.blocks.add(off, len as i64);
        core.progress.set(total as u64, out);
        true
    }

    fn fin_block(&mut self, core: &mut Core, out: &mut Output) {
        if self.state != RecvState::Data {
            self.send_error(core, out, 100, "FIN");
            return;
        }
        let max = (self.block_size / 8).saturating_sub(1);
        let reqs = self.blocks.requests(max);
        if !reqs.is_empty() {
            let received = self.blocks.received();
            if self.last_req.replace(received) == Some(received) {
                self.idle_reqs += 1;
                if self.idle_reqs >= MAX_IDLE_REQS {
                    send_block(out, BLOCK_ABORT, &self.md5, b"");
                    self.own_end = true;
                    self.abort(core);
                    return;
                }
            } else {
                self.idle_reqs = 0;
            }
            let mut s = Vec::with_capacity(8 * reqs.len());
            for (o, l) in reqs {
                s.extend_from_slice(&o.to_le_bytes());
                s.extend_from_slice(&l.to_le_bytes());
            }
            send_block(out, BLOCK_REQ, &self.md5, &s);
        } else if !self.checking {
            // The MD5 of a large file takes a while: the caller checks it, the answer comes
            // with the result (a FIN repeated meanwhile is not checked twice). A resumed
            // partial file may be longer than this transfer says.
            let size = self.blocks.size as u64;
            let reader = self.file.as_mut().and_then(|f| {
                f.truncate(size).ok()?;
                f.reader().ok()
            });
            self.checking = true;
            out.work = Some(Work::Md5(Md5Check::new(reader, size, self.md5)));
        }
    }

    fn handle_block(&mut self, core: &mut Core, b: Block, out: &mut Output, now: Instant) {
        self.answer(out);
        match b.id {
            BLOCK_INFO => self.info_block(core, &b.data, out),
            BLOCK_START => self.send_error(core, out, 100, "START"),
            BLOCK_ERR => {
                out.prompt(Notice::DidaditError(ansi(&b.data)));
                let code = err_code(&b.data);
                if code < 0 || error_is_fatal(code as u32) {
                    self.abort(core);
                }
            }
            BLOCK_DATA => {
                if self.state != RecvState::Data {
                    self.send_error(core, out, 100, "DATA");
                } else if !self.data_block(core, &b.data, out, now) {
                    self.send_error(core, out, 300, "");
                    self.abort(core);
                }
            }
            BLOCK_FIN => self.fin_block(core, out),
            BLOCK_REQ => self.send_error(core, out, 100, "REQ"),
            BLOCK_FINACK => self.send_error(core, out, 100, "FINACK"),
            BLOCK_ECHOREQ => send_block(out, BLOCK_ECHOREP, &self.md5, &b.data),
            BLOCK_ECHOREP => {}
            BLOCK_ABORT => self.abort(core),
            BLOCK_CHAT => out.push(Action::ShowReceived(b.data)),
            id => self.send_error(core, out, 150, &id.to_string()),
        }
    }
}

/// The date of the file from TIME: seconds since 1970, which Paxon counts in its local time.
/// None for a date before 1980 or in the future.
fn file_time(time: &str, paxon: bool, now: SystemTime) -> Option<SystemTime> {
    let seconds: i64 = time.trim().parse().ok()?;
    let t = if paxon {
        crate::send::system_time_of_local(seconds)?
    } else {
        SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds.try_into().ok()?))?
    };
    // 1980-01-01, the first date the file systems of the time knew
    let first = SystemTime::UNIX_EPOCH + Duration::from_secs(315_532_800);
    (t >= first && t <= now + Duration::from_secs(24 * 3600)).then_some(t)
}

impl<S: Storage> Machine for DidaditReceive<S> {
    fn file_name(&self) -> Vec<u8> {
        self.target_name.clone()
    }

    fn receive(&mut self, core: &mut Core, packet: &[u8], now: Instant, out: &mut Output) {
        if self.state == RecvState::Info {
            self.info_since.get_or_insert(now);
            self.info_seen.extend_from_slice(packet);
            // a sender starts its INFO block right after the header line
            if self.info_seen.first().is_some_and(|&b| b != FEND) {
                self.give_up_waiting(core);
                return;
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
                self.handle_block(core, b, out, now);
            }
        }
        match self.state {
            // (checked after the blocks of the packet: an INFO block ending in it counts)
            RecvState::Info if self.info_seen.len() > core.limits.info_bytes => {
                self.give_up_waiting(core)
            }
            RecvState::Info => {}
            _ => self.info_seen = Vec::new(),
        }
        if self.buffer.len() > MAX_RECEIVE_BUFFER {
            self.buffer.clear();
        }
    }

    fn user_text(&mut self, _core: &mut Core, text: &[u8]) -> Option<Output> {
        if !self.chat {
            return None;
        }
        let mut out = Output::default();
        send_block(&mut out, BLOCK_CHAT, &self.md5, text);
        Some(out)
    }

    fn poll(&mut self, core: &mut Core, now: Instant, _out: &mut Output) {
        if self.state == RecvState::Info {
            let since = *self.info_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= core.limits.info_wait {
                self.give_up_waiting(core);
            }
        }
    }

    /// The result of the MD5 check: FINACK, or error 102 (the file is deleted).
    fn checked(&mut self, core: &mut Core, ok: bool, out: &mut Output) {
        if !std::mem::take(&mut self.checking) || self.state != RecvState::Data {
            return;
        }
        if ok {
            send_block(out, BLOCK_FINACK, &self.md5, b"");
            self.state = RecvState::End;
            core.end(EndReason::Finished);
        } else {
            self.md5_error = true;
            self.send_error(core, out, 102, "");
        }
    }

    fn stop(&mut self) {
        self.state = RecvState::End;
        self.own_end = true;
    }

    fn finish(&mut self, core: &mut Core, why: EndReason, out: &mut Output) -> Finish {
        if !self.answered {
            // nothing has been sent, and nothing told to the other station
            if why == EndReason::Cancelled {
                out.text(b"#ABORT#\r", true);
            }
            let mut leftover = take_leftover(&mut self.buffer, why, out);
            // the INFO block may be under way
            let mut drain = None;
            if why == EndReason::Cancelled {
                let mut d = Drain::didadit(0, &core.limits);
                match d.take(&leftover) {
                    Drained::Over(text) => leftover = text,
                    _ => drain = Some(d),
                }
            }
            // text after the header: it only named the protocol
            if leftover.first().is_none_or(|&b| b == FEND) && why != EndReason::Disconnected {
                out.prompt(Notice::DidaditReceiveAborted);
                push_sound(why, out);
            }
            out.push(Action::Baudrate(0));
            return drain.map_or(Finish::Ended(leftover), Finish::Draining);
        }
        match why {
            EndReason::Cancelled => send_block(out, BLOCK_ABORT, &self.md5, b""),
            EndReason::Finished if core.ctx.remote_terminal => {
                out.tell(Notice::DidaditReceiveOk, false)
            }
            _ => {}
        }
        if matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            out.tell_or_prompt(core.ctx.remote_terminal, Notice::DidaditReceiveAborted, true);
        }
        let mut leftover = take_leftover(&mut self.buffer, why, out);
        let mut drain = None;
        if self.own_end && matches!(why, EndReason::Cancelled | EndReason::Aborted) {
            let left = self.blocks.size.saturating_sub(self.blocks.received()).max(0) as u64;
            let mut d = Drain::didadit(left, &core.limits);
            // the block begun is part of the file
            match d.take(&leftover) {
                Drained::Over(text) => leftover = text,
                _ => drain = Some(d),
            }
        }
        if let Some(f) = self.file.take() {
            if why == EndReason::Finished {
                let work = self.storage.commit(f, &self.target_name, self.mtime);
                return Finish::Storing(work, leftover, None);
            }
            if self.md5_error {
                self.storage.discard(f);
            } else {
                self.storage.keep(f, &self.blocks);
            }
        }
        out.push(Action::Baudrate(0));
        push_sound(why, out);
        drain.map_or(Finish::Ended(leftover), Finish::Draining)
    }

    fn stored(&mut self, _core: &mut Core, why: EndReason, out: &mut Output) {
        out.push(Action::Baudrate(0));
        push_sound(why, out);
    }
}
