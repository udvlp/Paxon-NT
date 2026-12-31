//! A connection: the other station and its path, the
//! queues, the disconnect levels, and the standard processing of text: SID, station type from
//! the connect text, password prompts, "connected to" through digipeaters, convers, remote
//! commands and the lines that start a transfer.
//!
//! The core calls the connection directly: received data is processed when it arrives, sent
//! text passes the send queue into the device queue at once.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::api::{
    ChannelInfo, ChannelNo, ConnStatus, DisconnectReason, Event, OutputKind, StationType,
};
use crate::channel::{CONVERS_INDENT, CONVERS_WIDTH, Out};
use crate::clock::Now;
use crate::ext::{
    ConnectionInfo, Extensions, Flow, IoAction, LineWatcher, PasswordKind, PasswordPrompt,
    Protocol, ProtocolIo, RemoteCommands,
};
use crate::ids::PortId;
use crate::link::{DiscLevel, LinkRef};
use crate::say::Say;
use crate::text;

mod comp;
mod standard;

pub(crate) use comp::Compression;
use standard::*;
pub use standard::{own_sid, parse_password_prompt};

/// The time `now` at the end of a status line: short date and long time of the regional
/// settings in brackets (Paxon: `FormatDateTime('c', Now)`, there a line of its own).
fn timestamp_suffix(now: jiff::civil::DateTime) -> String {
    format!(" ({})", locale::current().format("c", now))
}

/// How often a busy line watcher is asked whether its work is done.
const WATCHER_POLL: Duration = Duration::from_millis(100);
/// How far the disconnect of a connection has gone: the level asked for (none: not asked)
/// and whether the link has been told. `End` is told once everything has been sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Disc {
    pub level: Option<DiscLevel>,
    pub sent: bool,
}

impl Disc {
    /// Asked to end after the data, not yet told to the link.
    pub fn ending(&self) -> bool {
        self.level == Some(DiscLevel::End) && !self.sent
    }
}

/// Splits a path: upper case, "VIA" and "V" dropped; the call and the digipeaters.
pub(crate) fn split_path(path: &str) -> (String, String) {
    let words: Vec<String> = path
        .split_whitespace()
        .map(str::to_ascii_uppercase)
        .enumerate()
        .filter(|(i, w)| *i == 0 || (w != "VIA" && w != "V"))
        .map(|(_, w)| w)
        .collect();
    match words.split_first() {
        Some((c, rest)) => (c.clone(), rest.join(" ")),
        None => (String::new(), String::new()),
    }
}

/// Calls a hook of the program (protocol, remote command, line watcher). None: it failed with
/// a program error (reported by the panic hook), which must not end the core thread and with
/// it all connections.
fn guarded<R>(f: impl FnOnce() -> R) -> Option<R> {
    catch_unwind(AssertUnwindSafe(f)).ok()
}

/// A protocol that ends without being shown (waiting in the send queue, failed): its files are
/// released, what it would still show is dropped.
fn release(p: &mut dyn Protocol) {
    let info = ConnectionInfo::default();
    let mut queue = VecDeque::new();
    let _ = guarded(|| p.disconnected(&mut ProtocolIo::detached(&info, &mut queue)));
}

/// Time without an own line in a convers until an empty one is sent.
const CONVERS_IDLE: Duration = Duration::from_secs(25 * 60);

/// How text goes to the other station ([`Connection::send_text_data`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SendOpts {
    /// Shown on the console as sent (with local echo on).
    pub echo: bool,
    /// Control characters written as "^A" etc. are sent as such.
    pub control: bool,
    /// Lines are wrapped at 78 characters.
    pub wrap: bool,
    /// The user's own text, not text the program sends by itself: what the other station
    /// answers to it may be a password prompt or "*** connected to" ([`TextSession`]).
    pub user: bool,
}

/// A piece of the send queue.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Queued {
    data: Vec<u8>,
    /// As [`SendOpts::user`].
    user: bool,
}

impl SendOpts {
    /// Text the user has typed: shown, control characters expanded, not wrapped.
    pub const TEXT: SendOpts = SendOpts { echo: true, control: true, wrap: false, user: true };
    /// Text the program answers with as it is: shown, nothing expanded or wrapped.
    pub const PLAIN: SendOpts = SendOpts { echo: true, control: false, wrap: false, user: false };
    /// A command of the user, sent as it is: as [`SendOpts::PLAIN`], but an own line.
    pub const COMMAND: SendOpts = SendOpts { user: true, ..SendOpts::PLAIN };
    /// As [`SendOpts::PLAIN`], not shown.
    pub const HIDDEN: SendOpts = SendOpts { echo: false, ..SendOpts::PLAIN };
}

/// Everything the processing of a connection needs from the core.
pub(crate) struct Ctx<'a, 'b> {
    pub out: Out<'b>,
    pub ext: &'a dyn Extensions,
    pub settings: &'a crate::api::Settings,
    /// The time of the call of the core that is being handled.
    pub now: Now,
}

pub(crate) struct Connection {
    /// Counts the connections of the core (0 until it is taken in): what the worker answers
    /// for a connection finds it, and not one that came after it on its channel.
    pub serial: u64,
    pub port: PortId,
    pub handle: LinkRef,
    pub channel: ChannelNo,
    pub my_call: String,
    pub call: String,
    pub digis: String,
    pub real_path: String,
    /// Stations connected through on the way.
    pub history: Vec<String>,
    pub outgoing: bool,
    pub status: ConnStatus,
    pub station_type: StationType,
    last_station_type: StationType,
    /// The type the station database named when last asked (None: automatic).
    db_type: Option<StationType>,
    /// The type before one was set in the station database during the connection.
    recognized_type: Option<StationType>,
    pub disc: Disc,
    pub local_echo: bool,
    /// The character set chosen in the menu (Auto: as the other station writes, [`Self::utf8`]).
    pub charset: crate::api::Charset,
    /// The link runs on the Pactor port of a PTC.
    pub pactor: bool,
    /// Incoming: send SID and greeting once connected.
    pub send_connect_text: bool,
    pub bin_mode: Option<crate::api::BinaryProtocol>,
    /// The other station has named itself as Paxon in its SID.
    paxon: bool,
    pub send_queue: VecDeque<Queued>,
    pub device_queue: VecDeque<Vec<u8>>,
    /// Frames the link has not yet sent or acknowledged.
    pub unack: usize,
    pub link: Option<crate::api::LinkStatus>,
    /// Bytes of data received from the link and handed to it (the link inspector).
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub protocol: Option<Box<dyn Protocol>>,
    /// Protocols waiting for the data stream (the send queue, SendFileQueue): files to send,
    /// started one after the other when no protocol runs.
    waiting: VecDeque<Box<dyn Protocol>>,
    /// The send queue as last reported ([`Event::SendQueue`]): the names and how many wait.
    shown_queue: (Vec<String>, usize),
    pub remote: Option<Box<dyn RemoteCommands>>,
    /// Sees the received lines (PGPCheck).
    pub watcher: Option<Box<dyn LineWatcher>>,
    /// Poll the watcher at this time.
    pub watcher_wake: Option<Instant>,
    /// When the next empty line is due in a convers ([`Self::keep_in_convers`]).
    pub convers_wake: Option<Instant>,
    /// Data a protocol has given back ([`ProtocolIo::pass_back`]).
    passed_back: Vec<u8>,
    /// Received lines may be remote commands: false on a hostmode
    /// link until the TNC has delivered what it had received before.
    pub remote_possible: bool,
    /// Compression (`//COMP`).
    pub compression: Compression,
    /// The longest I field the link sends, set by the port.
    pub max_info: usize,
    /// The frames the link takes before the first of them is acknowledged.
    pub window: usize,
    /// The links of the port carry a stream of bytes ([`crate::LinkParams::stream`]).
    pub stream: bool,
    /// The connect command that set up this connection (its answer carries it).
    pub request: crate::api::RequestId,
    /// Poll the protocol at this time.
    pub wake: Option<Instant>,
    /// The standard text processing.
    text: TextSession,
    /// The other station has written UTF-8: text to it goes in UTF-8 (until the path goes on
    /// to another station).
    pub(crate) utf8: bool,
    shown: Option<ChannelInfo>,
}

impl Connection {
    pub fn new(
        port: PortId,
        handle: LinkRef,
        channel: ChannelNo,
        my_call: &str,
        path: &str,
        outgoing: bool,
    ) -> Connection {
        let (call, digis) = split_path(path);
        let real_path = if digis.is_empty() { call.clone() } else { format!("{call} {digis}") };
        Connection {
            serial: 0,
            port,
            handle,
            channel,
            my_call: my_call.trim().to_ascii_uppercase(),
            call,
            digis,
            real_path,
            history: Vec::new(),
            outgoing,
            status: ConnStatus::Connecting,
            station_type: StationType::Unknown,
            last_station_type: StationType::Unknown,
            db_type: None,
            recognized_type: None,
            disc: Disc::default(),
            local_echo: true,
            charset: crate::api::Charset::Latin1,
            pactor: false,
            send_connect_text: !outgoing,
            bin_mode: None,
            paxon: false,
            send_queue: VecDeque::new(),
            device_queue: VecDeque::new(),
            unack: 0,
            link: None,
            rx_bytes: 0,
            tx_bytes: 0,
            protocol: None,
            waiting: VecDeque::new(),
            shown_queue: (Vec::new(), 0),
            remote: None,
            watcher: None,
            watcher_wake: None,
            convers_wake: None,
            passed_back: Vec::new(),
            remote_possible: true,
            compression: Compression::default(),
            max_info: ax25::MAX_INFO,
            window: crate::link::TX_LIMIT,
            stream: false,
            request: crate::api::RequestId::default(),
            wake: None,
            text: TextSession::new(),
            utf8: false,
            shown: None,
        }
    }

    pub fn path(&self) -> String {
        if self.digis.is_empty() {
            self.call.clone()
        } else {
            format!("{} {}", self.call, self.digis)
        }
    }

    /// A new path named by the device (as in "DISCONNECTED fm").
    pub fn set_path(&mut self, path: &str) {
        let (call, digis) = split_path(path);
        if call.is_empty() {
            return;
        }
        self.call = call;
        self.digis = digis;
        self.real_path = self.path();
    }

    pub fn info(&self) -> ConnectionInfo {
        ConnectionInfo {
            channel: self.channel,
            port: self.port,
            my_call: self.my_call.clone(),
            call: self.call.clone(),
            digis: self.digis.clone(),
            outgoing: self.outgoing,
            station_type: self.station_type,
            bin_mode: self.bin_mode,
            paxon: self.paxon,
            stream: self.pactor || self.stream,
        }
    }

    pub fn channel_info(&self) -> ChannelInfo {
        ChannelInfo {
            channel: self.channel,
            status: self.status,
            port: self.port,
            my_call: self.my_call.clone(),
            call: self.call.clone(),
            digis: self.digis.clone(),
            station_type: self.station_type,
            outgoing: self.outgoing,
            local_echo: self.local_echo,
            pactor: self.pactor,
            bin_mode: self.bin_mode,
            charset: self.charset,
        }
    }

    /// Reports the channel if what it shows has changed.
    pub fn report(&mut self, out: &mut Out) {
        let ci = self.channel_info();
        if self.shown.as_ref() != Some(&ci) {
            self.shown = Some(ci.clone());
            out.event(Event::Channel { info: ci });
        }
    }

    pub fn set_status(&mut self, s: ConnStatus, out: &mut Out) {
        self.status = s;
        self.report(out);
    }

    /// Nothing waits to be sent and the link has everything acknowledged.
    pub fn idle(&self) -> bool {
        self.send_queue.is_empty() && self.device_queue.is_empty() && self.unack == 0
    }

    // ---------------------------------------------------------------------------------------
    // Connect and disconnect

    /// The link is up. `restored`: a link kept across the end of the program; no texts then.
    pub fn established(&mut self, restored: bool, cx: &mut Ctx) {
        self.status = ConnStatus::Connected;
        if !restored {
            let (my_call, call) = (self.my_call.clone(), self.call.clone());
            let mut s = cx.ext.say(&Say::Connected { my_call, call });
            if !self.digis.is_empty() {
                s.push_str(&cx.ext.say(&Say::ConnectedVia(self.digis.clone())));
            }
            if cx.settings.timestamp {
                s += &timestamp_suffix(cx.now.wall);
            }
            s.push('\n');
            cx.out.status_line(&s, crate::api::LineMark::Connected);
            cx.out.event(Event::Connected { channel: self.channel, outgoing: self.outgoing });
        }
        self.report(&mut cx.out);
        if self.send_connect_text && !restored {
            if cx.settings.send_sid {
                self.send_sid(cx);
            }
            let info = self.info();
            let g = cx.ext.greeting(&info).unwrap_or_else(|| cx.settings.greeting.clone());
            if !g.is_empty() {
                // as it is, no CR added (TTexts.SendTextItem)
                let b = text::encode(&g);
                self.send_text_data(&b, SendOpts { user: false, ..SendOpts::TEXT }, cx);
            }
        }
        if restored {
            self.look_up_station_type(cx);
        } else {
            self.init_standard(cx);
        }
    }

    /// The link has ended. `timestamp`: the time for date and time at the end of the line, if
    /// the settings ask for them; `ext` words the line.
    pub fn disconnected(
        &mut self,
        reason: DisconnectReason,
        timestamp: Option<jiff::civil::DateTime>,
        out: &mut Out,
        ext: &dyn Extensions,
    ) {
        if let Some(mut p) = self.protocol.take() {
            let info = self.info();
            let mut queue = VecDeque::new();
            let mut io = ProtocolIo::detached(&info, &mut queue);
            if guarded(|| p.disconnected(&mut io)).is_some() {
                self.show_last(io.actions, out);
            }
            out.event(Event::Transfer { channel: self.channel, progress: None });
        }
        // the send queue is released (SendFileQueue.Release)
        for mut p in self.waiting.drain(..) {
            release(p.as_mut());
        }
        self.report_queue(out);
        self.status = ConnStatus::Disconnected;
        out.flush_received();
        let mut call = self.call.clone();
        if !self.digis.is_empty() {
            call.push_str(&ext.say(&Say::DisconnectedVia(self.digis.clone())));
        }
        let t = ext.say(&Say::Disconnected { my_call: self.my_call.clone(), call, reason });
        let stamp = timestamp.map(timestamp_suffix).unwrap_or_default();
        out.status_line(&format!("{t}{stamp}\n\n"), crate::api::LineMark::Disconnected);
        out.event(Event::Disconnected { channel: self.channel, reason });
        out.event(Event::Channel {
            info: ChannelInfo { channel: self.channel, ..ChannelInfo::default() },
        });
    }

    /// The sound of `event` with the other station.
    fn sound(&self, event: crate::api::SoundEvent) -> Event {
        let call = Some(self.call.clone()).filter(|c| !c.is_empty());
        Event::Sound { event, call }
    }

    /// What the running protocol shows at the disconnect: its text and progress. The link is
    /// gone: nothing goes out, what it hands back to the text stream is only shown.
    fn show_last(&self, actions: Vec<IoAction>, out: &mut Out) {
        for a in actions {
            match a {
                IoAction::Output(k, t) => out.write(k, &t),
                IoAction::Echo(t) => {
                    if self.local_echo {
                        out.write(OutputKind::Sent, &t);
                    }
                }
                IoAction::Progress(p) => {
                    out.event(Event::Transfer { channel: self.channel, progress: p })
                }
                IoAction::PassBack(d) => {
                    out.write(OutputKind::Received, &text::decode_for_console(&d))
                }
                IoAction::Sound(event) => out.event(self.sound(event)),
                IoAction::CanCancel(_)
                | IoAction::Disconnect
                | IoAction::StartProtocol(_)
                | IoAction::Correction(..)
                | IoAction::SetBinMode(_) => {}
            }
        }
    }

    /// Disconnect: the next level; the level to tell the link now, if any (`End` waits until
    /// everything has been sent).
    pub fn disconnect_step(&mut self) -> Option<DiscLevel> {
        let next = match self.disc.level {
            None => DiscLevel::End,
            Some(DiscLevel::End) => DiscLevel::Cancel,
            Some(DiscLevel::Cancel | DiscLevel::Kill) => DiscLevel::Kill,
        };
        if self.disc.level != Some(next) {
            self.disc = Disc { level: Some(next), sent: false };
        }
        (next != DiscLevel::End && !self.disc.sent).then_some(next)
    }

    /// The disconnect request has gone to the link.
    pub fn disc_level_done(&mut self, out: &mut Out) {
        if self.disc.level.is_some() {
            self.disc.sent = true;
        }
        self.set_status(ConnStatus::Disconnecting, out);
    }

    // ---------------------------------------------------------------------------------------
    // Sending

    /// Text typed by the user.
    pub fn send_text(&mut self, s: &str, cx: &mut Ctx) {
        if s.is_empty() {
            return;
        }
        let b = self.encode(s);
        let wrap = matches!(
            self.station_type,
            StationType::Unknown | StationType::Terminal | StationType::Box
        );
        self.send_text_data(&b, SendOpts { wrap, ..SendOpts::TEXT }, cx);
    }

    /// Text for the other station: in UTF-8 when the menu says so or (Auto) once the other
    /// station has written UTF-8, otherwise in code page 1252.
    pub fn encode(&self, s: &str) -> Vec<u8> {
        if self.sends_utf8() { text::encode_utf8(s) } else { text::encode(s) }
    }

    fn sends_utf8(&self) -> bool {
        use crate::api::Charset;
        match self.charset {
            Charset::Auto => self.utf8,
            Charset::Latin1 => false,
            Charset::Utf8 => true,
        }
    }

    /// Control characters, wrapping, pieces of 256 into the send queue, local echo. Each line
    /// of the text is wrapped on its own.
    pub fn send_text_data(&mut self, data: &[u8], opts: SendOpts, cx: &mut Ctx) {
        let SendOpts { echo, control, wrap, user } = opts;
        let mut d = if control { text::expand_control_chars(data) } else { data.to_vec() };
        if wrap {
            let utf8 = self.sends_utf8();
            let lines = d.split_inclusive(|&b| b == b'\r');
            d = lines.flat_map(|l| text::wrap(l, 78, utf8)).collect();
        }
        // in a convers the own text shows as the others see it
        let convers = self.station_type == StationType::Convers;
        if echo && self.local_echo {
            cx.out.flush_received();
            if self.in_bpq_chat() {
                cx.out.write(OutputKind::Sent, &bpq_chat_echo(&self.my_call, &d));
            } else if convers {
                let echo = convers_echo(&self.my_call, self.text.convers_colon, &d);
                cx.out.write(OutputKind::Sent, &echo);
            }
        }
        for c in text::chunks(&d, ax25::MAX_INFO) {
            self.send_queue.push_back(Queued { data: c.to_vec(), user });
            if echo && self.local_echo && !convers {
                cx.out.write_bytes(OutputKind::Sent, c);
            }
        }
        if d.is_empty() {
            return;
        }
        // the time without an own line begins again
        self.convers_wake = None;
        self.pump_send_queue(cx);
    }

    /// In a convers an empty line goes out after [`CONVERS_IDLE`] without an own one: nodes and
    /// servers disconnect who is idle for long. The servers pass none on, and it is not shown.
    /// Not in the chat of BPQ, which is another program.
    pub fn keep_in_convers(&mut self, cx: &mut Ctx) {
        let there = self.outgoing
            && self.status == ConnStatus::Connected
            && self.disc.level.is_none()
            && self.protocol.is_none()
            && self.station_type == StationType::Convers
            && !self.in_bpq_chat();
        if !there {
            self.convers_wake = None;
            return;
        }
        if self.convers_wake.is_some_and(|t| cx.now.at >= t) {
            self.send_text_data(b"\r", SendOpts::HIDDEN, cx);
        }
        self.convers_wake.get_or_insert(cx.now.at + CONVERS_IDLE);
    }

    /// Bytes as they are, past the protocol.
    pub fn send_raw(&mut self, data: &[u8]) {
        let from = self.device_queue.len();
        for c in data.chunks(ax25::MAX_INFO) {
            self.device_queue.push_back(c.to_vec());
        }
        self.pack(from);
    }

    /// Compression can be used: the link keeps the bounds of the frames.
    fn can_compress(&self) -> bool {
        !self.pactor && !self.stream && self.max_info > 1
    }

    /// Switches the compression; what has gone into the device queue before stays as it is.
    fn set_compression(&mut self, on: bool, cx: &mut Ctx) {
        if self.compression.on != on {
            self.compression = Compression { on, ending: false };
            let t = cx.ext.say(&Say::Compression(on));
            cx.out.prompt(&t);
        }
    }

    /// Packs what the device queue has got from `from` on, if compression is on: each piece in
    /// frames of its own, but the pieces of a long text or file as one.
    fn pack(&mut self, from: usize) {
        if !self.compression.on {
            return;
        }
        let new = self.device_queue.split_off(from.min(self.device_queue.len()));
        let max = self.max_info.saturating_sub(1).clamp(1, comp::MAX_CHARS);
        let mut run = Vec::new();
        let last = new.len().saturating_sub(1);
        for (i, piece) in new.into_iter().enumerate() {
            let full = piece.len() == ax25::MAX_INFO;
            run.extend(piece);
            if !full || i == last {
                self.device_queue.extend(run.chunks(max).map(comp::pack));
                run.clear();
            }
        }
    }

    /// The send queue into the device queue, or to the protocol.
    pub fn pump_send_queue(&mut self, cx: &mut Ctx) {
        if self.protocol.is_some() {
            while let Some((s, user)) = self.send_queue.front().map(|q| (q.data.clone(), q.user)) {
                // a switch of the compression waits for the end of the protocol
                if comp::Switch::done_in(&s).is_some() {
                    break;
                }
                let taken = self.with_protocol(cx, |p, io| p.user_text(&s, io));
                if taken != Some(true) {
                    break;
                }
                self.send_queue.pop_front();
                // the answer may come once the protocol has ended
                if s.contains(&b'\r') {
                    self.text.sent_line(&s, user);
                }
            }
            return;
        }
        let mut from = self.device_queue.len();
        while let Some(Queued { mut data, user }) = self.send_queue.pop_front() {
            if data.contains(&b'\r') {
                self.text.sent_line(&data, user);
            }
            // the other station switches behind a line "//COMP 1", so what follows it does too
            while self.can_compress()
                && let Some((end, on)) = comp::Switch::done_in(&data)
            {
                let rest = data.split_off(end);
                self.device_queue.push_back(std::mem::replace(&mut data, rest));
                self.pack(from);
                from = self.device_queue.len();
                let was_on = self.compression.on;
                self.set_compression(on, cx);
                self.compression.ending |= was_on && !on;
            }
            if !data.is_empty() {
                self.device_queue.push_back(data);
            }
        }
        self.pack(from);
    }

    // ---------------------------------------------------------------------------------------
    // Protocols

    /// FRACK of the link in seconds; 0 if not known.
    fn frack(&self) -> u32 {
        self.link.and_then(|l| l.frack).unwrap_or(0)
    }

    /// Calls the protocol with an I/O view of the connection and carries out what it asked
    /// for; None without protocol.
    fn with_protocol<R>(
        &mut self,
        cx: &mut Ctx,
        f: impl FnOnce(&mut dyn Protocol, &mut ProtocolIo) -> R,
    ) -> Option<R> {
        let (frack, files) = (self.frack(), self.queue_names().len());
        let mut p = self.protocol.take()?;
        let info = self.info();
        let sent = self.device_queue.len();
        let mut io = ProtocolIo::new(&info, &mut self.device_queue, self.unack, frack, files);
        io.window = self.window;
        let r = guarded(|| f(p.as_mut(), &mut io));
        let (actions, wake) = (io.actions, io.wake);
        self.pack(sent);
        let r = match r {
            Some(r) => r,
            None => {
                // a program error in the protocol ends only this transfer: its files are
                // closed, the connection goes on
                release(p.as_mut());
                drop(p);
                self.protocol_done(Some(Flow::Done), cx);
                return None;
            }
        };
        self.protocol = Some(p);
        self.wake = wake.map(|d| cx.now.at + d);
        self.apply(actions, cx);
        Some(r)
    }

    fn apply(&mut self, actions: Vec<IoAction>, cx: &mut Ctx) {
        let mut queued = false;
        for a in actions {
            match a {
                // shown always (the header of a transfer, a file as text)
                IoAction::Output(k, t) => cx.out.write(k, &t),
                // echo of sent text: only with local echo
                IoAction::Echo(t) => {
                    if self.local_echo {
                        cx.out.write(OutputKind::Sent, &t);
                    }
                }
                IoAction::SetBinMode(m) => {
                    self.bin_mode = Some(m);
                    self.report(&mut cx.out);
                }
                IoAction::Progress(p) => {
                    cx.out.event(Event::Transfer { channel: self.channel, progress: p })
                }
                IoAction::CanCancel(c) => {
                    cx.out.event(Event::CanCancel { channel: self.channel, can: c })
                }
                IoAction::Disconnect => {
                    if self.disc.level.is_none() {
                        self.disc = Disc { level: Some(DiscLevel::End), sent: false };
                    }
                }
                // into the send queue; it starts once the text is handled (e_sendfile)
                IoAction::StartProtocol(p) => {
                    self.waiting.push_back(p);
                    queued = true;
                }
                IoAction::PassBack(d) => self.passed_back.extend_from_slice(&d),
                IoAction::Sound(event) => cx.out.event(self.sound(event)),
                IoAction::Correction(name, lines, file) => {
                    cx.out.event(Event::CorrectionFile { channel: self.channel, name, lines, file })
                }
            }
        }
        if queued {
            self.report_queue(&mut cx.out);
        }
    }

    fn protocol_done(&mut self, flow: Option<Flow>, cx: &mut Ctx) {
        let done = flow == Some(Flow::Done);
        if done {
            self.protocol = None;
            self.wake = None;
            cx.out.event(Event::Transfer { channel: self.channel, progress: None });
            cx.out.event(Event::CanCancel { channel: self.channel, can: false });
            self.report_queue(&mut cx.out);
            // text typed meanwhile
            self.pump_send_queue(cx);
        }
        // what came after the end of a transfer is received text again
        let rest = std::mem::take(&mut self.passed_back);
        if !rest.is_empty() {
            self.receive_text(&rest, cx);
        }
        if done {
            self.start_waiting(cx);
        }
    }

    /// Puts a protocol (a file to send) into the send queue; it starts at once if no protocol
    /// runs.
    pub fn start_protocol(&mut self, p: Box<dyn Protocol>, cx: &mut Ctx) {
        self.waiting.push_back(p);
        self.report_queue(&mut cx.out);
        self.start_waiting(cx);
    }

    /// The next protocol of the send queue gets the data stream if none runs (SendFile of the
    /// standard module).
    fn start_waiting(&mut self, cx: &mut Ctx) {
        if self.protocol.is_some() {
            return;
        }
        let Some(p) = self.waiting.pop_front() else { return };
        self.protocol = Some(p);
        cx.out.event(Event::CanCancel { channel: self.channel, can: true });
        self.report_queue(&mut cx.out);
        let f = self.with_protocol(cx, |p, io| p.poll(io));
        self.protocol_done(f, cx);
    }

    /// The names of the files in the send queue: the one being sent, then those waiting.
    fn queue_names(&self) -> Vec<String> {
        self.protocol.iter().chain(self.waiting.iter()).filter_map(|p| p.send_name()).collect()
    }

    /// The number of files of the send queue that are not being sent (WaitingCount).
    pub fn waiting_files(&self) -> usize {
        self.waiting.iter().filter(|p| p.send_name().is_some()).count()
    }

    /// Reports the send queue if it changed.
    fn report_queue(&mut self, out: &mut Out) {
        let shown = (self.queue_names(), self.waiting_files());
        if shown != self.shown_queue {
            self.shown_queue = shown.clone();
            let (files, waiting) = shown;
            out.event(Event::SendQueue { channel: self.channel, files, waiting });
        }
    }

    /// Removes and releases every file of the send queue except the one being sent
    /// (RemoveWaiting of the SendFileQueue); returns how many.
    pub fn remove_waiting(&mut self, out: &mut Out) -> usize {
        let (removed, kept): (Vec<_>, Vec<_>) =
            self.waiting.drain(..).partition(|p| p.send_name().is_some());
        self.waiting = kept.into();
        let n = removed.len();
        for mut p in removed {
            // released as at the end of the connection: its temporary files go with it
            release(p.as_mut());
        }
        self.report_queue(out);
        n
    }

    pub fn poll_protocol(&mut self, cx: &mut Ctx) {
        let f = self.with_protocol(cx, |p, io| p.poll(io));
        self.protocol_done(f, cx);
    }

    pub fn cancel_protocol(&mut self, cx: &mut Ctx) {
        let f = self.with_protocol(cx, |p, io| p.cancel(io));
        self.protocol_done(f, cx);
    }

    fn with_remote<R>(
        &mut self,
        cx: &mut Ctx,
        f: impl FnOnce(&mut dyn RemoteCommands, &mut ProtocolIo) -> R,
    ) -> Option<R> {
        let (frack, files) = (self.frack(), self.queue_names().len());
        let mut r = self.remote.take()?;
        let info = self.info();
        // the answers go into the send queue, behind text already typed; the limit of a
        // remote command counts the send and the device queue (TRemoteCommands.Call)
        let behind = self.send_queue.len() + self.device_queue.len();
        let mut answers = VecDeque::new();
        let mut io = ProtocolIo::new(&info, &mut answers, behind, frack, files);
        // a program error in a remote command ends only that command; what it had asked for
        // and what it had sent so far is dropped
        let v = guarded(|| f(r.as_mut(), &mut io));
        self.remote = Some(r);
        if v.is_some() {
            let actions = io.actions;
            // the other station has asked for them, not the user: they are no own lines
            // (else it could open the way for a forged password prompt with "//echo sys")
            self.send_queue.extend(answers.into_iter().map(|data| Queued { data, user: false }));
            self.apply(actions, cx);
        }
        // what it has sent
        self.pump_send_queue(cx);
        v
    }

    /// Calls the line watcher with an I/O view of the connection; nothing without one.
    fn with_watcher(
        &mut self,
        cx: &mut Ctx,
        f: impl FnOnce(&mut dyn LineWatcher, &mut ProtocolIo),
    ) {
        let (frack, files) = (self.frack(), self.queue_names().len());
        let Some(mut w) = self.watcher.take() else {
            return;
        };
        let info = self.info();
        let mut io = ProtocolIo::new(&info, &mut self.device_queue, self.unack, frack, files);
        // a program error in the watcher ends only the watching of this connection; what it
        // had asked for is dropped
        let sent = io.queue.len();
        let busy = guarded(|| {
            f(w.as_mut(), &mut io);
            w.busy()
        });
        let Some(busy) = busy else {
            self.device_queue.truncate(sent);
            self.watcher_wake = None;
            return;
        };
        let (actions, wake) = (io.actions, io.wake);
        self.pack(sent);
        self.watcher_wake =
            if busy { Some(cx.now.at + wake.unwrap_or(WATCHER_POLL)) } else { None };
        self.watcher = Some(w);
        self.apply(actions, cx);
    }

    /// Whether the line watcher waits for work done elsewhere.
    pub fn watcher_busy(&self) -> bool {
        self.watcher.as_ref().is_some_and(|w| guarded(|| w.busy()) == Some(true))
    }

    /// Lets the line watcher report work done elsewhere.
    pub fn poll_watcher(&mut self, cx: &mut Ctx) {
        if self.watcher_busy() {
            self.with_watcher(cx, |w, io| w.poll(io));
            self.start_waiting(cx);
        } else {
            // no longer busy without having been asked: nothing to wake up for (a time in
            // the past would keep the core from waiting)
            self.watcher_wake = None;
        }
    }
}

/// Text sent into a convers as the others' is shown ([`Out::received`]): `<call>: text` with
/// the own call in lower case without SSID, wrapped at words, the text of every line in the
/// same column; `colon`: the server writes one. A command of the server (`/who`) and an empty line stay as they are.
fn convers_echo(my_call: &str, colon: bool, data: &[u8]) -> String {
    let colon = if colon { ":" } else { "" };
    let nick = format!("<{}>{colon}", paxtypes::strip_ssid(my_call).to_ascii_lowercase());
    let mut out = String::new();
    for line in text::decode_for_console(data).split_inclusive('\n') {
        let (body, end) = match line.strip_suffix('\n') {
            Some(b) => (b, "\n"),
            None => (line, ""),
        };
        if body.is_empty() || body.starts_with('/') {
            out.push_str(line);
        } else {
            let line = format!("{nick:<0$} {body}", CONVERS_INDENT.len() - 1);
            out.push_str(&wrap_words(&line, CONVERS_WIDTH, CONVERS_INDENT));
            out.push_str(end);
        }
    }
    out
}

/// Text sent into the chat of a BPQ node as the server shows it to the others: `CALL   : text`
/// with the own call without SSID, six characters wide, not wrapped. A command of the server
/// (`/u`) and an empty line stay as they are.
fn bpq_chat_echo(my_call: &str, data: &[u8]) -> String {
    let call = paxtypes::strip_ssid(my_call).to_ascii_uppercase();
    text::decode_for_console(data)
        .split_inclusive('\n')
        .map(|line| {
            if line == "\n" || line.starts_with('/') {
                line.to_string()
            } else {
                format!("{call:<6.6} : {line}")
            }
        })
        .collect()
}

/// `text` wrapped at its blanks into lines of at most `width` characters, the lines after the
/// first starting with `indent`; a word longer than a line is cut. The blank at a break goes,
/// others stay.
fn wrap_words(text: &str, width: usize, indent: &str) -> String {
    let room = width.saturating_sub(indent.chars().count()).max(1);
    let mut out = String::new();
    let mut col = 0;
    for (i, word) in text.split(' ').enumerate() {
        let len = word.chars().count();
        if i > 0 && col + 1 + len <= width {
            out.push(' ');
            out.push_str(word);
            col += 1 + len;
            continue;
        }
        if i > 0 {
            if word.is_empty() {
                // a blank at the end of a line, where it breaks
                continue;
            }
            out.push('\n');
            out.push_str(indent);
            col = indent.chars().count();
        }
        // a word that does not fit a line of its own goes in pieces
        let chars: Vec<char> = word.chars().collect();
        let mut rest = &chars[..];
        while col + rest.len() > width && !rest.is_empty() {
            let n = width.saturating_sub(col).max(1).min(room);
            out.extend(&rest[..n]);
            rest = &rest[n..];
            out.push('\n');
            out.push_str(indent);
            col = indent.chars().count();
        }
        out.extend(rest);
        col += rest.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Settings;
    use crate::channel::Channel;
    use crate::ext::NoExtensions;
    use crate::ids::LinkHandle;
    use crate::testing::{CH1, CON1};

    struct T {
        c: Connection,
        events: Vec<Event>,
        chan: Channel,
        settings: Settings,
    }

    impl T {
        fn new(outgoing: bool) -> T {
            let mut c = Connection::new(
                PortId(0),
                LinkRef::Link(LinkHandle(1)),
                CH1,
                "DG1FAZ",
                "DB0ABC",
                outgoing,
            );
            c.status = ConnStatus::Connected;
            T {
                c,
                events: Vec::new(),
                chan: Channel::new(CON1),
                settings: Settings { version: "3.7".into(), ..Settings::default() },
            }
        }

        fn rx(&mut self, s: &[u8]) {
            let mut cx = Ctx {
                out: Out { events: &mut self.events, chan: &mut self.chan },
                ext: &NoExtensions,
                settings: &self.settings,
                now: Now::system(),
            };
            self.c.receive(s, &mut cx);
        }

        fn sent(&mut self) -> Vec<u8> {
            self.c.device_queue.drain(..).flatten().collect()
        }

        fn shown(&self) -> String {
            self.events
                .iter()
                .filter_map(|e| match e {
                    Event::Output { kind: OutputKind::Received, text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect()
        }
    }

    #[test]
    fn paths() {
        assert_eq!(split_path("db0abc via db0xy db0z"), ("DB0ABC".into(), "DB0XY DB0Z".into()));
        assert_eq!(split_path(" DB0ABC "), ("DB0ABC".into(), String::new()));
        assert_eq!(own_sid("3.7 beta", "D", false), "{Paxon-3.7-D?}");
        assert_eq!(own_sid("4.0.4030", "D", true), "{Paxon-4.0.4030-D}");
        assert!(valid_sid(b"{FBB-7.0-ABFHM$}"));
        assert!(!valid_sid(b"{FBB--7.0}"));
        assert!(!valid_sid(b"{FBB-7.0}"));
    }

    #[test]
    fn find_commands() {
        assert!(is_password_command(b"sys\r"));
        assert!(is_password_command(b"hello\rpriv 12\r"));
        assert!(!is_password_command(b"c db0abc\r"));
        assert!(!is_password_command(b"sysop2\r"));
        // SYSOP shortened, as XNet takes it
        assert!(is_password_command(b"sy\r"));
        assert!(is_password_command(b"SYSO\r"));
        assert!(!is_password_command(b"s\r"));
        assert!(!is_password_command(b"syx\r"));
    }

    #[test]
    fn password_prompts() {
        assert_eq!(
            parse_password_prompt(b"DB0ABC> 3 7 1 12 5\r", "DB0ABC-2"),
            Some(PasswordPrompt::Baycom(vec![3, 7, 1, 12, 5]))
        );
        assert_eq!(
            parse_password_prompt(b"FFM:DB0ABC> 3 7 1 12 5\r", "DB0ABC"),
            Some(PasswordPrompt::Baycom(vec![3, 7, 1, 12, 5]))
        );
        assert_eq!(parse_password_prompt(b"<DL1X>: DB0ABC> 3 7 1 12 5\r", "DB0ABC"), None);
        assert_eq!(
            parse_password_prompt(b"DB0ABC> [0123456789]\r", "DB0ABC"),
            Some(PasswordPrompt::Md5("0123456789".into()))
        );
        assert_eq!(parse_password_prompt(b"DB0ABC> hello 12345\r", "DB0ABC"), None);
        for login in [&b"Login [718]:\r"[..], b"Login [718]:", b"Login [718]: \r"] {
            let prompt = Some(PasswordPrompt::Winlink([7, 1, 8]));
            assert_eq!(parse_password_prompt(login, "DB0ABC"), prompt);
        }
        for other in [&b"Login [708]:\r"[..], b"Login [71]:\r", b"Login [7182]:\r", b"Login: \r"] {
            assert_eq!(parse_password_prompt(other, "DB0ABC"), None);
        }
        assert_eq!(parse_password_prompt(b"<DL1X>: Login [718]:\r", "DB0ABC"), None);
    }

    /// The login at an RMS gateway of Winlink, with a CR behind the prompt, without one, and
    /// with one that comes later: answered once, and only after an own command.
    #[test]
    fn the_login_of_winlink_is_answered_once() {
        struct Answers;
        impl Extensions for Answers {
            fn password(
                &self,
                prompt: &PasswordPrompt,
                _kind: PasswordKind,
                _info: &ConnectionInfo,
            ) -> Result<Option<String>, crate::ext::PasswordError> {
                assert_eq!(*prompt, PasswordPrompt::Winlink([7, 1, 8]));
                Ok(Some("answer".into()))
            }
        }
        for prompt in [
            &["Login [718]:\r"][..],
            &["Login [718]:"],
            &["Login [718]:", "\r"],
            &["\rLogin [7", "18]:", "\rLogin [718]:\r"],
        ] {
            let mut t = T::new(true);
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &Answers,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.receive(b"Digipeater Schellenberg VARA FM Winlink RMS\r", &mut cx);
            t.c.receive(b"[WL2K-5.0-B2FWIHJM$]\r;PQ: 02676534\rCMS via DB0ABC >\r", &mut cx);
            assert_eq!(t.c.station_type, StationType::Box);
            for i in 0..30 {
                t.c.receive(format!("line {i}\r").as_bytes(), &mut cx);
            }
            t.c.receive(b"Login [718]:\r", &mut cx);
            t.c.send_text("login\n", &mut cx);
            for p in prompt {
                t.c.receive(p.as_bytes(), &mut cx);
            }
            let sent = String::from_utf8(t.sent()).unwrap();
            assert_eq!(sent, "login\ranswer\r", "{prompt:?}");
        }
    }

    #[test]
    fn sid_and_station_type() {
        // outgoing: the SID of a box is hidden and answered, the connect text sets the type
        let mut t = T::new(true);
        t.rx(b"{FBB-7.0-ABDFHM$}\rOpenBCM Mailbox\r");
        assert_eq!(t.shown(), "OpenBCM Mailbox\n");
        assert_eq!(t.c.bin_mode, Some(crate::api::BinaryProtocol::Didadit));
        let s = String::from_utf8(t.sent()).unwrap();
        assert!(s.starts_with("{Paxon-3.7-?}\r"), "{s}");
        assert_eq!(t.c.station_type, StationType::Box);

        // nothing known in the connect text: a terminal
        let mut t = T::new(true);
        t.rx(b"Hallo\rwie\rgeht\rs\r");
        assert_eq!(t.c.station_type, StationType::Terminal);
        assert_eq!(t.shown(), "Hallo\nwie\ngeht\ns\n");
    }

    /// What comes on the line of the SID, behind it, is text like any other.
    #[test]
    fn text_behind_the_sid_is_kept() {
        for hide in [true, false] {
            for pieces in
                [&["{SP-9.0-D}OpenBCM Mailbox\r"][..], &["{SP-9.0-", "D}OpenBCM Mailbox\r"]]
            {
                let mut t = T::new(true);
                t.settings.hide_received_sid = hide;
                for p in pieces {
                    t.rx(p.as_bytes());
                }
                let sid = if hide { "" } else { "{SP-9.0-D}" };
                assert_eq!(t.shown(), format!("{sid}OpenBCM Mailbox\n"), "{pieces:?}");
                assert_eq!(t.c.station_type, StationType::Box, "{pieces:?}");
                assert_eq!(t.c.bin_mode, Some(crate::api::BinaryProtocol::Didadit));
            }
        }
        // a SID shown in two pieces leaves nothing in front of the next line
        let mut t = T::new(true);
        t.settings.hide_received_sid = false;
        t.rx(b"{SP-9.0-");
        t.rx(b"D}\r");
        assert!(t.c.text.line.is_empty());
        assert_eq!(t.shown(), "{SP-9.0-D}\n");
    }

    #[test]
    fn lines_of_a_box_list_are_reported() {
        let mut t = T::new(true);
        t.rx(b"OpenBCM Mailbox\r12 DL1ABC 14.03.24 12:00 1234 Betreff\rDB0FFM> \r");
        // the event follows the output of its line
        let seen: Vec<String> = t
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Output { text, .. } => Some(text.clone()),
                Event::BoxListLine { channel } => Some(format!("[{channel}]")),
                _ => None,
            })
            .collect();
        let joined = seen.concat();
        assert_eq!(joined.matches('[').count(), 1, "{seen:?}");
        assert!(joined.contains("Betreff\n[1]"), "{seen:?}");

        // not from a terminal
        let mut t = T::new(true);
        t.rx(b"Hallo\r12 DL1ABC 14.03.24 12:00 1234 Betreff\r");
        assert!(!t.events.iter().any(|e| matches!(e, Event::BoxListLine { .. })));
    }

    /// BPQMail names itself in its SID, connected directly or as the mailbox of a node.
    #[test]
    fn bpqmail_is_a_mailbox() {
        let list = |t: &T| t.events.iter().any(|e| matches!(e, Event::BoxListLine { .. }));
        const LINE: &[u8] = b"12345  09-Dec PN     512 DL2XYZ @DB0ABC DL1ABC Test\r";
        let mut t = T::new(true);
        t.rx(b"[BPQ-6.0.24.1-IHJM$]\rHello Ulf. Latest Message is 12345\rde DB0ABC>\r");
        assert_eq!(t.c.station_type, StationType::Box);
        t.rx(LINE);
        assert!(list(&t));

        let mut t = T::new(true);
        t.rx(b"ABC:DB0ABC-7} BPQ node\r");
        assert_eq!(t.c.station_type, StationType::Digi);
        t.rx(LINE);
        assert!(!list(&t));
        t.rx(b"ABC:DB0ABC-7} Connected to BBS\r[BPQ-6.0.24.1-IHJM$]\r");
        assert_eq!(t.c.station_type, StationType::Box);
        t.rx(LINE);
        assert!(list(&t));
        t.rx(b"Returned to Node ABC:DB0ABC-7\r");
        assert_eq!(t.c.station_type, StationType::Digi);
    }

    /// The node of the program itself, told by its name.
    #[test]
    fn paxnet_is_a_node() {
        let mut t = T::new(true);
        t.rx(b"PaxNet 4.0.4048 DB0ABC, JO40\r\r=>");
        assert_eq!(t.c.station_type, StationType::Digi);
    }

    /// Back from a station on the way ("*** reconnected to"), long after the connect: a "sys"
    /// there is answered with the password of the station gone back to, also when the node
    /// names it with another SSID or without one, or with its alias.
    #[test]
    fn sys_after_a_reconnect_is_answered() {
        struct Answers;
        impl Extensions for Answers {
            fn password(
                &self,
                _prompt: &PasswordPrompt,
                _kind: PasswordKind,
                info: &ConnectionInfo,
            ) -> Result<Option<String>, crate::ext::PasswordError> {
                Ok(Some(format!("pw-{}", info.call)))
            }
        }
        let mut failed = Vec::new();
        for (first, back) in [
            ("OE9XVF", "OE9XVF"),
            ("OE9XVF-8", "OE9XVF-8"),
            ("OE9XVF", "OE9XVF-0"),
            ("OE9XVF-8", "OE9XVF"),
            ("OE9XVF", "OE9XVF-8"),
            ("OE9XVF", "DOR:OE9XVF"),
        ] {
            let mut c = Connection::new(
                PortId(0),
                LinkRef::Link(LinkHandle(1)),
                CH1,
                "DG1FAZ",
                first,
                true,
            );
            c.status = ConnStatus::Connected;
            let mut t = T {
                c,
                events: Vec::new(),
                chan: Channel::new(CON1),
                settings: Settings { version: "3.7".into(), ..Settings::default() },
            };
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &Answers,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.receive(b"(XNET) OE9XVF Dornbirn\r=>", &mut cx);
            t.c.send_text("c oe9xfr\n", &mut cx);
            t.c.receive(b"*** connected to OE9XFR\r=>", &mut cx);
            t.c.send_text("sys\n", &mut cx);
            t.c.receive(b"OE9XFR> 1 2 3 4 5\r", &mut cx);
            t.c.send_text("links\n", &mut cx);
            for i in 0..30 {
                t.c.receive(format!("link {i}\r").as_bytes(), &mut cx);
            }
            t.c.send_text("quit\n", &mut cx);
            t.c.receive(format!("*** reconnected to {back}\r\r=>").as_bytes(), &mut cx);
            // XNet takes "sy" and puts two blanks behind the call
            t.c.send_text("sy\n", &mut cx);
            t.c.receive(format!("{first}>  19 9 18 24 10\r").as_bytes(), &mut cx);
            let sent = String::from_utf8(t.sent()).unwrap();
            let want = format!("c oe9xfr\rsys\rpw-OE9XFR\rlinks\rquit\rsy\rpw-{first}\r");
            if sent != want {
                failed.push(format!("{first} / {back}: {sent:?}"));
            }
        }
        assert!(failed.is_empty(), "{failed:#?}");
    }

    /// A station connected to through another one says unasked that the path is back at that one:
    /// what it asks for then is not answered with the password of the other.
    #[test]
    fn a_reconnect_unasked_gets_no_password() {
        struct Answers;
        impl Extensions for Answers {
            fn password(
                &self,
                _prompt: &PasswordPrompt,
                _kind: PasswordKind,
                info: &ConnectionInfo,
            ) -> Result<Option<String>, crate::ext::PasswordError> {
                Ok(Some(format!("pw-{}", info.call)))
            }

            fn diebox_login(&self, line: &[u8], info: &ConnectionInfo) -> crate::DieboxLogin {
                let asked = line.starts_with(b"Login: ");
                let responses = Vec::from_iter(asked.then(|| format!("PRIV {}", info.call)));
                crate::DieboxLogin { responses, ..Default::default() }
            }
        }
        for prompt in [&b"DB0ABC> 3 7 1 12 5\r"[..], b"DB0ABC> [0123456789]\r", b"Login: \r"] {
            let mut t = T::new(true);
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &Answers,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.receive(b"(XNET) DB0ABC\r=>", &mut cx);
            t.c.send_text("c dl0xyz\n", &mut cx);
            t.c.receive(b"*** connected to DL0XYZ\r", &mut cx);
            t.c.receive(b"*** reconnected to DB0ABC\r", &mut cx);
            assert_eq!(t.c.call, "DB0ABC");
            t.c.receive(prompt, &mut cx);
            let prompt = String::from_utf8_lossy(prompt);
            assert_eq!(String::from_utf8(t.sent()).unwrap(), "c dl0xyz\r", "{prompt}");
        }
    }

    /// RMNC/FlexNet answers "sys" right behind its prompt "=>", without a CR first (XNet sends
    /// one): the password prompt is still found.
    #[test]
    fn a_prompt_right_behind_the_node_prompt_is_answered() {
        struct Answers;
        impl Extensions for Answers {
            fn password(
                &self,
                _prompt: &PasswordPrompt,
                _kind: PasswordKind,
                _info: &ConnectionInfo,
            ) -> Result<Option<String>, crate::ext::PasswordError> {
                Ok(Some("geheim".into()))
            }
        }
        let mut t = T::new(true);
        t.rx(b"RMNC/FlexNet V3.3h - DB0ABC\r\r=>");
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &Answers,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("sys\n", &mut cx);
        t.c.receive(b"DB0ABC>  6 69 71 52 65\r", &mut cx);
        let sent = String::from_utf8(t.sent()).unwrap();
        assert_eq!(sent, "sys\rgeheim\r");
    }

    /// The other station cannot open the way for a password prompt itself: what the program
    /// sends at its request (`//echo sys`) is no own line, whether it goes out at once or waits
    /// behind a transfer. Only the user's "sys" is one; then one prompt is answered.
    #[test]
    fn answers_to_remote_commands_ask_for_no_password() {
        struct Answers;
        impl Extensions for Answers {
            fn password(
                &self,
                _prompt: &PasswordPrompt,
                _kind: PasswordKind,
                info: &ConnectionInfo,
            ) -> Result<Option<String>, crate::ext::PasswordError> {
                Ok(Some(format!("pw-{}", info.call)))
            }
        }
        /// `//e text`: the text comes back.
        struct Echo;
        impl RemoteCommands for Echo {
            fn command(&mut self, line: &[u8], io: &mut ProtocolIo) {
                io.send(&line[4..]);
            }
        }
        /// Takes no text while it runs; ends with the next data.
        struct Busy;
        impl Protocol for Busy {
            fn name(&self) -> &str {
                "busy"
            }
            fn receive(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> Flow {
                Flow::Done
            }
        }
        const PROMPT: &[u8] = b"DB0ABC> 1 2 3 4 5\r";

        let mut t = T::new(true);
        t.c.remote = Some(Box::new(Echo));
        t.c.remote_possible = true;
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &Answers,
            settings: &t.settings,
            now: Now::system(),
        };
        for i in 0..30 {
            t.c.receive(format!("line {i}\r").as_bytes(), &mut cx);
        }
        // the prompt alone, after "sys", and for another station it claims to have reached
        t.c.receive(PROMPT, &mut cx);
        t.c.receive(b"//e sys\r", &mut cx);
        t.c.receive(PROMPT, &mut cx);
        t.c.receive(b"//e x\r*** connected to DB0XYZ\r", &mut cx);
        assert_eq!(t.c.call, "DB0ABC");
        t.c.receive(b"DB0XYZ> 1 2 3 4 5\r", &mut cx);
        // the answer waits in the send queue while a transfer runs
        t.c.receive(b"//e sys\r", &mut cx);
        t.c.send_queue.push_back(Queued { data: b"sys\r".to_vec(), user: false });
        t.c.start_protocol(Box::new(Busy), &mut cx);
        t.c.receive(b"end", &mut cx);
        t.c.receive(PROMPT, &mut cx);
        let sent: Vec<u8> = t.c.device_queue.drain(..).flatten().collect();
        assert_eq!(String::from_utf8(sent).unwrap(), "sys\rx\rsys\rsys\r");

        // the user's own command: one answer, however many prompts come
        t.c.send_text("sys\n", &mut cx);
        for _ in 0..5 {
            t.c.receive(PROMPT, &mut cx);
        }
        assert_eq!(String::from_utf8(t.sent()).unwrap(), "sys\rpw-DB0ABC\r");
    }

    #[test]
    fn connect_through_digi() {
        let mut t = T::new(true);
        t.rx(b"TheNetNode DB0ABC\r");
        assert_eq!(t.c.station_type, StationType::Digi);
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("c db0xyz\n", &mut cx);
        t.rx(b"*** connected to DB0XYZ\r");
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0XYZ", "DB0ABC"));
        assert_eq!(t.c.station_type, StationType::Unknown);
        t.rx(b"DB0XYZ:FFM} Reconnected to DB0ABC\r");
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0ABC", ""));
        assert_eq!(t.c.station_type, StationType::Digi);
        // without an own line it does not count
        t.rx(b"*** connected to DB0XYZ\r");
        assert_eq!(t.c.call, "DB0ABC");
        // the sounds: connected on, back
        let paths: Vec<bool> = t
            .events
            .iter()
            .filter_map(|e| match e {
                Event::PathChanged { reconnect, .. } => Some(*reconnect),
                _ => None,
            })
            .collect();
        assert_eq!(paths, [false, true]);
    }

    /// `//e text`: the text comes back.
    struct EchoRemote;
    impl RemoteCommands for EchoRemote {
        fn command(&mut self, line: &[u8], io: &mut ProtocolIo) {
            if let Some(t) = line.strip_prefix(b"//e ") {
                io.send(t);
            }
        }
    }

    /// The words of a caller's first line do not make it a box, node or convers.
    #[test]
    fn a_caller_is_a_terminal() {
        for (line, outgoing) in [
            (&b"warst du heute im Convers?\r"[..], StationType::Convers),
            (b"mein Digi ist kaputt\r", StationType::Digi),
            (b"schon in der Mailbox gelesen?\r", StationType::Box),
        ] {
            let mut t = T::new(false);
            t.c.remote = Some(Box::new(EchoRemote));
            t.rx(b"\r");
            assert_eq!(t.c.station_type, StationType::Unknown);
            t.rx(line);
            assert_eq!(t.c.station_type, StationType::Terminal);
            t.rx(b"//e hallo\r");
            assert_eq!(t.sent(), b"hallo\r");
            // the connect text of a station called decides as ever
            let mut t = T::new(true);
            t.rx(line);
            assert_eq!(t.c.station_type, outgoing);
        }
    }

    /// The SID and the binary protocol are those of the station the path leads to.
    #[test]
    fn each_station_on_the_way_has_its_own_sid() {
        let mut t = T::new(true);
        t.rx(b"TheNetNode DB0ABC\r");
        let connect = |t: &mut T, call: &str| {
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &NoExtensions,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.send_text(&format!("c {call}\n"), &mut cx);
            t.rx(format!("*** connected to {call}\r").as_bytes());
            assert_eq!(t.c.call, call);
            t.sent();
        };
        connect(&mut t, "DL1AAA");
        t.rx(b"{Paxon-3.7-D}\rHallo\r");
        assert_eq!(t.c.bin_mode, Some(crate::api::BinaryProtocol::Didadit));
        assert!(t.c.info().paxon);
        assert_eq!(t.sent(), b"{Paxon-3.7-?}\r");
        t.rx(b"*** reconnected to DB0ABC\r");
        assert_eq!(t.c.bin_mode, None);
        assert!(!t.c.info().paxon);
        connect(&mut t, "DL2BBB");
        t.rx(b"{Paxon-3.7-A}\rServus\r");
        assert_eq!(t.c.bin_mode, None);
        assert_eq!(t.sent(), b"{Paxon-3.7-?}\r");
        assert!(!t.shown().contains('{'), "{}", t.shown());
        assert!(matches!(t.c.shown, Some(ChannelInfo { bin_mode: None, .. })));
    }

    /// A station that ends its lines with CR LF: what counts at the start of a line does so
    /// on every line, also when CR and LF come apart.
    #[test]
    fn lines_with_cr_lf() {
        for packets in [
            &[&b"Hallo\r\n//e hallo\r\n"[..]][..],
            &[b"Hallo\r", b"\n//e hallo\r", b"\n"],
            &[b"Hallo\r", b"\n", b"//e hallo", b"\r\n"],
        ] {
            let mut t = T::new(false);
            t.c.remote = Some(Box::new(EchoRemote));
            for p in packets {
                t.rx(p);
            }
            assert_eq!(t.sent(), b"hallo\r", "{packets:?}");
            assert_eq!(t.shown(), "Hallo\n//e hallo\n", "{packets:?}");
        }
        // the SID on the second line
        let mut t = T::new(true);
        t.rx(b"Willkommen\r\n{Paxon-3.7-D}\r\nHallo\r\n");
        assert_eq!(t.c.bin_mode, Some(crate::api::BinaryProtocol::Didadit));
        assert_eq!(t.shown(), "Willkommen\nHallo\n");
        let mut t = T::new(true);
        t.rx(b"TheNetNode DB0ABC\r\n*** starting convers\r\n");
        assert_eq!(t.c.station_type, StationType::Convers);
    }

    #[test]
    fn utf8_is_read_and_answered() {
        let mut t = T::new(true);
        t.rx(b"Hallo\r");
        assert!(!t.c.utf8);
        // Latin-1 umlauts change nothing
        t.rx(b"Gr\xFC\xDFe\r");
        assert!(!t.c.utf8);
        let send = |t: &mut T, s: &str| {
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &NoExtensions,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.send_text(s, &mut cx);
            t.sent()
        };
        assert_eq!(send(&mut t, "schön\n"), b"sch\xF6n\r");
        // an ä cut between two packets
        t.rx(b"M\xC3");
        t.rx(b"\xA4rz\r");
        assert!(t.shown().ends_with("Grüße\nMärz\n"), "{}", t.shown());
        assert!(t.c.utf8);
        // Latin-1, the default, writes 1252 all the same; received text is still recognised
        assert_eq!(t.c.charset, crate::api::Charset::Latin1);
        assert_eq!(send(&mut t, "schön\n"), b"sch\xF6n\r");
        t.rx(b"M\xC3");
        t.rx(b"\xA4rz und Gr\xFC\xDFe\r");
        assert!(t.shown().ends_with("März und Grüße\n"), "{}", t.shown());
        // set in the menu: Automatic answers in UTF-8 once the other station has written it
        t.c.charset = crate::api::Charset::Auto;
        assert_eq!(send(&mut t, "schön\n"), "schön\r".as_bytes());
        // UTF-8 writes UTF-8 before the other station has
        let mut t = T::new(true);
        t.c.charset = crate::api::Charset::Utf8;
        assert_eq!(send(&mut t, "schön\n"), "schön\r".as_bytes());
        t.rx(b"Gr\xFC\xDFe \xC3\xA4\r");
        assert!(t.shown().ends_with("Grüße ä\n"), "{}", t.shown());
    }

    /// A line in UTF-8 is wrapped at 78 characters, not bytes, as one in Latin-1 is.
    #[test]
    fn lines_in_utf8_are_wrapped_by_characters() {
        let line = "слово ".repeat(20);
        let wrapped = |charset, text: &str| {
            let mut t = T::new(true);
            t.c.charset = charset;
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &NoExtensions,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.send_text(text, &mut cx);
            t.sent()
        };
        let sent = String::from_utf8(wrapped(crate::api::Charset::Utf8, &line)).unwrap();
        let widths: Vec<usize> = sent.split('\r').map(|l| l.chars().count()).collect();
        assert_eq!(widths, [78, 42]);
        // the same letters in number, a byte each
        let latin1 = wrapped(crate::api::Charset::Latin1, &"wörte ".repeat(20));
        assert_eq!(latin1.split(|&b| b == b'\r').map(<[u8]>::len).collect::<Vec<_>>(), [78, 42]);
    }

    #[test]
    fn a_shortcut_of_the_node_connects_too() {
        // DB0FHN: "mail" connects its OpenBCM, which is then known as a box
        let mut t = T::new(true);
        t.rx(b"(X)NET/LINUX V1.39 Digipeater Nuremberg\r");
        assert_eq!(t.c.station_type, StationType::Digi);
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("mail\n", &mut cx);
        t.rx(b"link setup (8)...\r*** connected to DB0ABC-8\r\rOpenBCM V1.13 (Linux)\r");
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0ABC-8", "DB0ABC"));
        assert_eq!(t.c.station_type, StationType::Box);
        // once per own line
        t.rx(b"*** connected to DB0XYZ\r");
        assert_eq!(t.c.call, "DB0ABC-8");
    }

    #[test]
    fn the_help_of_a_node_connects_nowhere() {
        // LinBPQ with FlexNet: "C call S        stay: return to this node when the call ends"
        let mut t = T::new(true);
        t.rx(b"TheNetNode DB0ABC\r");
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("help\n", &mut cx);
        let help = include_str!("../../tests/bpq_help.txt").replace('\n', "\r");
        t.rx(help.as_bytes());
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0ABC", ""));
    }

    /// A digipeater after an own connect command.
    fn at_digi() -> T {
        let mut t = T::new(true);
        t.rx(b"TheNetNode DB0ABC\r");
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("c db0xyz\n", &mut cx);
        t
    }

    #[test]
    fn connected_to_takes_only_a_call() {
        for line in [
            &b"*** connected to \r"[..],
            b"*** connected to DB0!XYZ\r",
            b"*** connected to \xC4\xD6\xDC\r",
            b"*** connected to DB0XYZABCDEFGHIJKLMNOPQRSTUVWXYZ\r",
        ] {
            let mut t = at_digi();
            t.rx(line);
            assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0ABC", ""), "{line:?}");
            assert!(t.c.history.is_empty());
        }
        let mut t = at_digi();
        t.rx(b"*** connected to FFM:db0xyz-7 (JO40)\r");
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0XYZ-7", "DB0ABC"));
        let mut t = at_digi();
        t.rx(b"*** connected to DB0XYZ.\r");
        assert_eq!(t.c.call.as_str(), "DB0XYZ");
        // a path that does not end at a character boundary of the station gone back to
        t.c.digis = "\u{20AC}".into();
        t.c.history = vec!["DB0ABC".into(), "XY".into()];
        t.rx(b"*** reconnected to DB0ABC\r");
        assert_eq!((t.c.call.as_str(), t.c.digis.as_str()), ("DB0ABC", "\u{20AC}"));
    }

    struct FailingWatcher(std::sync::Arc<std::sync::atomic::AtomicBool>);

    impl LineWatcher for FailingWatcher {
        fn line(&mut self, line: &[u8], io: &mut ProtocolIo) {
            if line == b"work\r" {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            } else if line == b"fail\r" {
                io.send(b"half an answer");
                panic!("test: line watcher fails");
            }
        }

        fn busy(&self) -> bool {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    struct FailingEnd;

    impl Protocol for FailingEnd {
        fn name(&self) -> &str {
            "test-failing-end"
        }

        fn receive(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> Flow {
            Flow::Continue
        }

        fn disconnected(&mut self, _io: &mut ProtocolIo) {
            panic!("test: protocol fails at the disconnect");
        }
    }

    #[test]
    fn program_errors_in_hooks_do_not_reach_the_core() {
        use std::sync::Arc;
        use std::sync::atomic::AtomicBool;

        // the line watcher: it is gone, what it had sent is dropped, the text goes on
        let mut t = T::new(false);
        t.c.watcher = Some(Box::new(FailingWatcher(Arc::new(AtomicBool::new(false)))));
        t.rx(b"fail\rmore\r");
        assert!(t.c.watcher.is_none());
        assert!(t.c.watcher_wake.is_none());
        assert!(t.sent().is_empty());
        assert_eq!(t.shown(), "fail\nmore\n");

        // a remote command: what it had sent is dropped, typed text stays
        struct HalfAnswer;
        impl RemoteCommands for HalfAnswer {
            fn command(&mut self, _line: &[u8], io: &mut ProtocolIo) {
                io.send(b"half an answer");
                panic!("test: remote command fails");
            }
        }
        let mut t = T::new(false);
        t.c.remote = Some(Box::new(HalfAnswer));
        t.rx(b"//x\r");
        assert!(t.c.remote.is_some());
        assert!(t.sent().is_empty());

        // protocols at the disconnect: the running one and one still waiting
        let mut t = T::new(false);
        t.c.protocol = Some(Box::new(FailingEnd));
        t.c.waiting.push_back(Box::new(FailingEnd));
        let mut out = Out { events: &mut t.events, chan: &mut t.chan };
        t.c.disconnected(DisconnectReason::Normal, None, &mut out, &crate::NoExtensions);
        assert_eq!(t.c.status, ConnStatus::Disconnected);
        assert!(t.c.protocol.is_none() && t.c.waiting.is_empty());
        assert!(t.events.iter().any(|e| matches!(e, Event::Disconnected { .. })));
    }

    /// A sound a hook asks for goes to the program with the call of the other station, also
    /// from a protocol at the disconnect.
    #[test]
    fn sounds_of_hooks_are_told_with_the_call() {
        use crate::api::SoundEvent;
        struct Ring;
        impl RemoteCommands for Ring {
            fn command(&mut self, _line: &[u8], io: &mut ProtocolIo) {
                io.sound(SoundEvent::Ring);
            }
        }
        struct Failing;
        impl Protocol for Failing {
            fn name(&self) -> &str {
                "test-failing"
            }
            fn receive(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> Flow {
                Flow::Continue
            }
            fn disconnected(&mut self, io: &mut ProtocolIo) {
                io.sound(SoundEvent::TransferError);
            }
        }
        let sounds = |events: &[Event]| -> Vec<(SoundEvent, Option<String>)> {
            events
                .iter()
                .filter_map(|e| match e {
                    Event::Sound { event, call } => Some((*event, call.clone())),
                    _ => None,
                })
                .collect()
        };
        let mut t = T::new(false);
        let call = Some(t.c.call.clone());
        t.c.remote = Some(Box::new(Ring));
        t.rx(b"//ring\r");
        assert_eq!(sounds(&t.events), [(SoundEvent::Ring, call.clone())]);
        t.events.clear();
        t.c.protocol = Some(Box::new(Failing));
        let mut out = Out { events: &mut t.events, chan: &mut t.chan };
        t.c.disconnected(DisconnectReason::Normal, None, &mut out, &crate::NoExtensions);
        assert_eq!(sounds(&t.events), [(SoundEvent::TransferError, call)]);
    }

    /// What the running protocol shows at the disconnect (a file stored meanwhile) comes before
    /// the disconnect line; a waiting protocol's is dropped, nothing goes out.
    #[test]
    fn protocol_output_at_the_disconnect_is_shown() {
        struct Storing(&'static str);
        impl Protocol for Storing {
            fn name(&self) -> &str {
                "test-storing"
            }
            fn receive(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> Flow {
                Flow::Continue
            }
            fn disconnected(&mut self, io: &mut ProtocolIo) {
                io.display(self.0, OutputKind::Received);
                io.send(b"gone");
            }
        }
        let mut t = T::new(false);
        t.c.protocol = Some(Box::new(Storing("stored\n")));
        t.c.waiting.push_back(Box::new(Storing("waiting\n")));
        let mut out = Out { events: &mut t.events, chan: &mut t.chan };
        t.c.disconnected(DisconnectReason::Normal, None, &mut out, &crate::NoExtensions);
        assert_eq!(t.shown(), "stored\n");
        assert!(t.c.device_queue.is_empty());
        let shown_at = t.events.iter().position(
            |e| matches!(e, Event::Output { kind: OutputKind::Received, text, .. } if text == "stored\n"),
        );
        let disconnected_at = t.events.iter().position(|e| matches!(e, Event::Disconnected { .. }));
        assert!(shown_at < disconnected_at, "{:?}", t.events);
    }

    #[test]
    fn watcher_no_longer_busy_clears_its_wake_time() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let busy = Arc::new(AtomicBool::new(false));
        let mut t = T::new(false);
        t.c.watcher = Some(Box::new(FailingWatcher(busy.clone())));
        t.rx(b"work\r");
        assert!(t.c.watcher_busy() && t.c.watcher_wake.is_some());
        // the work ends without the watcher having been asked
        busy.store(false, Ordering::SeqCst);
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.poll_watcher(&mut cx);
        assert!(t.c.watcher_wake.is_none(), "no wake time in the past left behind");
    }

    /// Allows the compression.
    struct Compress;

    impl RemoteCommands for Compress {
        fn command(&mut self, _line: &[u8], io: &mut ProtocolIo) {
            io.send(b"?\r");
        }

        fn compression(&mut self, _io: &mut ProtocolIo) -> bool {
            true
        }
    }

    impl T {
        fn type_text(&mut self, s: &str) {
            let mut cx = Ctx {
                out: Out { events: &mut self.events, chan: &mut self.chan },
                ext: &NoExtensions,
                settings: &self.settings,
                now: Now::system(),
            };
            self.c.send_text(s, &mut cx);
        }

        fn frames(&mut self) -> Vec<Vec<u8>> {
            self.c.device_queue.drain(..).collect()
        }

        /// What the program has told about the compression.
        fn told(&mut self) -> String {
            self.events
                .drain(..)
                .filter_map(|e| match e {
                    Event::Output { kind: OutputKind::Info, text, .. } => Some(text),
                    _ => None,
                })
                .collect()
        }
    }

    /// The other station switches (`//COMP 1`) or asks for it (`//COMP ON`).
    #[test]
    fn the_other_station_switches_the_compression() {
        let mut t = T::new(false);
        t.c.remote = Some(Box::new(Compress));
        t.rx(b"Hallo\r");
        t.rx(b"\r//COMP 1\r");
        assert!(t.told().contains("Kompression eingeschaltet."));
        assert!(t.frames().is_empty());
        t.type_text("Hallo Ulf, wie geht es\n");
        assert_eq!(t.frames(), [comp::pack(b"Hallo Ulf, wie geht es\r")]);
        t.rx(&comp::pack(b"danke, gut\r"));
        // under way since before
        t.rx(b"noch ungepackt\r");
        assert_eq!(t.shown(), "danke, gut\nnoch ungepackt\n");
        t.rx(&comp::pack(b"//COMP 0\r"));
        assert!(t.told().contains("Kompression ausgeschaltet."));
        assert!(t.frames().is_empty());
        t.type_text("Hallo\n");
        assert_eq!(t.frames(), [b"Hallo\r"]);

        // asked: the answer says so, the rest is packed
        t.rx(b"//comp on\r");
        t.type_text("eine Antwort\n");
        assert_eq!(t.frames(), [b"//COMP 1\r".to_vec(), comp::pack(b"eine Antwort\r")]);
        t.rx(&comp::pack(b"//COMP OFF\r"));
        assert_eq!(t.frames(), [comp::pack(b"//COMP 0\r")]);
        // the other station packs until it has read this
        t.events.clear();
        t.rx(&comp::pack(b"noch gepackt\r"));
        t.rx(b"nicht mehr\r");
        assert_eq!(t.shown(), "noch gepackt\nnicht mehr\n");
        assert_eq!(t.c.compression, Compression::default());
    }

    #[test]
    fn compression_refused() {
        // not allowed; on a Pactor link or another stream, which keeps no bounds of frames
        for (pactor, stream) in [(false, false), (true, false), (false, true)] {
            for line in [&b"//COMP 1\r"[..], b"//COMP ON\r"] {
                let mut t = T::new(false);
                if pactor || stream {
                    t.c.remote = Some(Box::new(Compress));
                    (t.c.pactor, t.c.stream) = (pactor, stream);
                }
                t.rx(line);
                assert_eq!(t.frames(), [b"//COMP 0\r"]);
                assert_eq!(t.c.compression, Compression::default());
            }
        }
        // a line in a mail switches nothing, unless it answers an own one
        let mut t = T::new(true);
        t.c.remote = Some(Box::new(Compress));
        t.rx(b"OpenBCM Mailbox\r//COMP 1\r//COMP ON\r");
        assert_eq!(t.c.compression, Compression::default());
        assert!(t.frames().is_empty());
        t.type_text("//comp on\n");
        assert_eq!(t.frames(), [b"//comp on\r"]);
        assert!(!t.c.compression.on);
        // (its echo does not either)
        t.rx(b"//comp on\r");
        assert!(!t.c.compression.on);
        t.rx(b"//COMP 1\r");
        assert!(t.c.compression.on);
        // the next station on the way knows nothing of it
        t.c.station_type = StationType::Digi;
        t.type_text("c db0xyz\n");
        t.rx(b"*** connected to DB0XYZ\r");
        assert!(!t.c.compression.on);
    }

    /// An own `//COMP 1` switches behind itself, also in the middle of a text.
    #[test]
    fn an_own_line_switches_the_compression() {
        let mut t = T::new(true);
        t.type_text("eins\n//COMP 1\nzwei drei vier\n//COMP 0\nende\n");
        let packed = comp::pack(b"zwei drei vier\r//COMP 0\r");
        assert_eq!(t.frames(), [b"eins\r//COMP 1\r".to_vec(), packed, b"ende\r".to_vec()]);
        assert_eq!(t.c.compression, Compression { on: false, ending: true });
        // what the station still packs, then its first plain frame
        t.rx(&comp::pack(b"gepackt\r"));
        t.rx(b"ungepackt\r");
        assert_eq!(t.shown(), "gepackt\nungepackt\n");
        assert_eq!(t.c.compression, Compression::default());
    }

    /// The start of a file sent with YAPP behind the end of a line is unpacked only once: it is
    /// no plain frame, after which nothing would be unpacked any more.
    #[test]
    fn a_packed_start_of_yapp_does_not_end_the_unpacking() {
        let mut t = T::new(true);
        let ending = Compression { on: false, ending: true };
        t.c.compression = ending;
        t.rx(&comp::pack(b"\n\x05\x01"));
        assert_eq!(t.c.compression, ending);
        t.rx(&comp::pack(b"gepackt\r"));
        assert!(t.shown().ends_with("gepackt\n"));
    }

    /// A long text goes in full frames, none longer than the link takes; what the program
    /// sends by itself is packed too.
    #[test]
    fn packed_frames_fit_the_link() {
        let mut t = T::new(true);
        t.c.compression.on = true;
        let text = "Ein langer Text. ".repeat(60).into_bytes();
        for (max_info, frames) in [(256, 4), (128, 9)] {
            t.c.max_info = max_info;
            t.c.send_raw(&text);
            let sent = t.frames();
            assert_eq!(sent.len(), frames);
            assert!(sent.iter().all(|f| f.len() <= max_info));
            let back: Vec<u8> = sent.iter().flat_map(|f| comp::unpack(f).unwrap()).collect();
            assert_eq!(back, text);
        }
        // what cannot be packed is no longer either
        t.c.max_info = 256;
        t.c.send_raw(&[0; 600]);
        assert_eq!(t.frames().iter().map(Vec::len).collect::<Vec<_>>(), [256, 256, 91]);
    }

    #[test]
    fn long_lines_and_pieces() {
        let mut t = T::new(false);
        t.rx(b"ab");
        t.rx(b"c\rde");
        assert_eq!(t.shown(), "abc\nde");
        assert_eq!(t.c.text.line, b"de");
    }

    /// "Alle löschen" of the send queue: the files waiting are released and leave the queue,
    /// the one being sent stays (RemoveWaiting of the SendFileQueue).
    #[test]
    fn remove_waiting_keeps_the_file_being_sent() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct File(&'static str, Arc<AtomicUsize>);
        impl Protocol for File {
            fn name(&self) -> &str {
                self.0
            }
            fn receive(&mut self, _data: &[u8], _io: &mut ProtocolIo) -> Flow {
                Flow::Continue
            }
            fn disconnected(&mut self, _io: &mut ProtocolIo) {
                self.1.fetch_add(1, Ordering::SeqCst);
            }
            fn send_name(&self) -> Option<String> {
                Some(self.0.into())
            }
        }

        let mut t = T::new(false);
        let released = Arc::new(AtomicUsize::new(0));
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        // nothing queued: nothing to remove
        assert_eq!(t.c.remove_waiting(&mut cx.out), 0);
        for name in ["a", "b", "c"] {
            t.c.start_protocol(Box::new(File(name, released.clone())), &mut cx);
        }
        assert_eq!(t.c.waiting_files(), 2);
        assert_eq!(t.c.remove_waiting(&mut cx.out), 2);
        assert_eq!(released.load(Ordering::SeqCst), 2);
        assert_eq!(t.c.waiting_files(), 0);
        assert_eq!(t.c.protocol.as_ref().map(|p| p.name().to_string()).as_deref(), Some("a"));
        // only the file being sent: nothing more to remove, no further report
        assert_eq!(t.c.remove_waiting(&mut cx.out), 0);
        let queues: Vec<(Vec<String>, usize)> = t
            .events
            .iter()
            .filter_map(|e| match e {
                Event::SendQueue { files, waiting, .. } => Some((files.clone(), *waiting)),
                _ => None,
            })
            .collect();
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            queues,
            [
                // queued, then started: the same names, but none waits any more
                (names(&["a"]), 1),
                (names(&["a"]), 0),
                (names(&["a", "b"]), 1),
                (names(&["a", "b", "c"]), 2),
                (names(&["a"]), 0),
            ]
        );
    }

    /// Remote command answers go into the send queue behind typed text; their limit counts the
    /// send and the device queue, not what the link has not acknowledged.
    #[test]
    fn remote_answers_through_the_send_queue() {
        use std::sync::{Arc, Mutex};

        struct Recorder(Arc<Mutex<Vec<usize>>>);
        impl RemoteCommands for Recorder {
            fn command(&mut self, _line: &[u8], io: &mut ProtocolIo) {
                self.0.lock().unwrap().push(io.queued());
                io.send(b"answer\r");
            }
        }

        let mut t = T::new(false);
        let seen = Arc::new(Mutex::new(Vec::new()));
        t.c.remote = Some(Box::new(Recorder(seen.clone())));
        t.c.unack = 50;
        t.c.device_queue.push_back(b"typed\r".to_vec());
        t.c.device_queue.push_back(b"more\r".to_vec());
        t.rx(b"//x\r");
        assert_eq!(*seen.lock().unwrap(), [2]);
        assert!(t.c.send_queue.is_empty());
        assert_eq!(t.sent(), b"typed\rmore\ranswer\r");
    }

    /// In a convers the echo shows the own text as the server shows the others'.
    #[test]
    fn convers_echo() {
        let mut t = T::new(true);
        t.c.station_type = StationType::Convers;
        t.c.local_echo = true;
        t.c.my_call = "DL3SC-7".into();
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        let typed = "Aber selbst, wenn man bei dem Abo bleibt, dann kostet dich der Spaß trotzdem \
                     über 1000 Piepen im JAhr\n/who\n";
        t.c.send_text(typed, &mut cx);
        let echo: String = t
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Output { kind: OutputKind::Sent, text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            echo,
            "<dl3sc>:  Aber selbst, wenn man bei dem Abo bleibt, dann kostet dich der Spaß\n          \
             trotzdem über 1000 Piepen im JAhr\n/who\n"
        );
        // what goes out is the text as typed
        assert_eq!(text::decode_for_console(&t.sent()), typed);

        // a server that writes no colon: from its first line on
        let echo = |lines: &[&[u8]]| {
            let mut t = T::new(true);
            t.rx(b"conversd @ cq0psx PingPong-Release 3.12 (X)NET - Type /HELP for help.\r");
            t.c.local_echo = true;
            t.c.my_call = "DK5TX".into();
            lines.iter().for_each(|l| t.rx(l));
            t.events.clear();
            let mut cx = Ctx {
                out: Out { events: &mut t.events, chan: &mut t.chan },
                ext: &NoExtensions,
                settings: &t.settings,
                now: Now::system(),
            };
            t.c.send_text("hey\n", &mut cx);
            t.events
                .iter()
                .find_map(|e| match e {
                    Event::Output { kind: OutputKind::Sent, text, .. } => Some(text.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let (with, without) = ("<dk5tx>:  hey\n", "<dk5tx>   hey\n");
        assert_eq!(echo(&[]), with);
        assert_eq!(echo(&[b"<dg1faz>: a\r"]), with);
        assert_eq!(echo(&[b"<dg1faz> a\r"]), without);
        assert_eq!(echo(&[b"<*dg1faz*> a\r"]), without);
        // what tells nothing: a help text, a text in brackets
        assert_eq!(echo(&[b"<text> a\r", b"*** x\r"]), with);
        assert_eq!(echo(&[b"<dg1faz> a\r", b"<dg1faz> (haha): b\r"]), without);
        // the last line counts
        assert_eq!(echo(&[b"<dg1faz> a\r", b"<dg1faz>: a\r"]), with);

        // elsewhere the echo is the text itself
        let mut t = T::new(true);
        t.c.station_type = StationType::Terminal;
        t.c.local_echo = true;
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("hallo\n", &mut cx);
        assert!(t.events.iter().any(|e| matches!(
            e,
            Event::Output { kind: OutputKind::Sent, text, .. } if text == "hallo\n"
        )));
    }

    /// A convers server's status lines come in the colour of the status messages, the lines
    /// it indents below one as well, whatever packets they come in.
    #[test]
    fn convers_status_lines() {
        let mut t = T::new(true);
        t.rx(b"*** before\r");
        t.rx(b"conversd @ cq0psx PingPong-Release 3.12 (X)NET - Type /HELP for help.\r");
        assert_eq!(t.c.station_type, StationType::Convers);
        t.rx(b"*** (17:06) You are now talking to channel 0.\r<oe9mkv>: Na denn\r*");
        t.rx(b"*");
        t.rx(b"* (17:53) dg8mbh@oe9xfr left channel 99\r        (link failure).\r**x\r");
        t.rx(b"<db2vm>: a\r        b\r");
        let mut shown: Vec<(OutputKind, String)> = Vec::new();
        for e in &t.events {
            if let Event::Output { kind, text, .. } = e {
                match shown.last_mut() {
                    Some((k, s)) if k == kind => s.push_str(text),
                    _ => shown.push((*kind, text.clone())),
                }
            }
        }
        let expect = [
            (
                OutputKind::Received,
                "*** before\nconversd @ cq0psx PingPong-Release 3.12 (X)NET - Type /HELP for \
                 help.\n",
            ),
            (OutputKind::Info, "*** (17:06) You are now talking to channel 0.\n"),
            (OutputKind::Received, "<oe9mkv>: Na denn\n"),
            (
                OutputKind::Info,
                "*** (17:53) dg8mbh@oe9xfr left channel 99\n        (link failure).\n",
            ),
            (OutputKind::Received, "**x\n<db2vm>:  a\n          b\n"),
        ];
        let expect: Vec<_> = expect.iter().map(|(k, s)| (*k, s.to_string())).collect();
        assert_eq!(shown, expect);
    }

    /// In a convers the text of what somebody writes begins in the same column, whatever the
    /// server does: the lines after the first, and the first one after a short call.
    #[test]
    fn convers_indentation() {
        let shown = |frames: &[&str]| {
            let mut t = T::new(true);
            t.rx(b"*** starting convers\r");
            t.events.clear();
            for f in frames {
                t.rx(f.as_bytes());
            }
            let texts = t.events.iter().filter_map(|e| match e {
                Event::Output { text, .. } => Some(text.as_str()),
                _ => None,
            });
            texts.collect::<String>()
        };
        let ten = " ".repeat(10);
        for indent in ["    ", "        ", "         "] {
            let said = format!("<oe9mkv>: one\r{indent}two\r{indent}three\r");
            let expect = format!("<oe9mkv>: one\n{ten}two\n{ten}three\n");
            assert_eq!(shown(&[&said]), expect);
            // in any pieces
            for at in 1..said.len() {
                assert_eq!(shown(&[&said[..at], &said[at..]]), expect, "{at}");
            }
            // what stands there already stays as it is
            assert_eq!(shown(&[&expect.replace('\n', "\r")]), expect);
        }
        assert_eq!(shown(&["<dl3sc>: a\r"]), "<dl3sc>:  a\n");
        assert_eq!(shown(&["<g1a>: a\r<*g1a*>: b\r"]), "<g1a>:    a\n<*g1a*>:  b\n");
        assert_eq!(shown(&["<5:dl1aaa>: a\r    b\r"]), format!("<5:dl1aaa>: a\n{ten}b\n"));
        assert_eq!(shown(&["<*dl1aaa*> (14:05): a\r"]), "<*dl1aaa*> (14:05): a\n");
        // a server without colons
        assert_eq!(
            shown(&["<dg1faz> a\r    b\r<dk5tx> (c) d\r<5:g1a> e\r"]),
            format!("<dg1faz>  a\n{ten}b\n<dk5tx>   (c) d\n<5:g1a>   e\n")
        );
        // lists, status lines and what only looks like a call
        for other in ["Host  Users\r  db0abc  3\r", "*** x:\r    a\r", "<a b>: c\r", "<a> b\r"] {
            assert_eq!(
                shown(&["<dl1abc>: a\r", other]),
                format!("<dl1abc>: a\r{other}").replace('\r', "\n")
            );
        }

        // what no longer fits goes to the next line, or to one of its own at the end
        let (full, part) = ("x".repeat(65), "y".repeat(68));
        assert_eq!(
            shown(&[&format!("<dl3sc>: {full} abcd\r        {part} z\r")]),
            format!("<dl3sc>:  {full}\n{ten}abcd\n{ten}{part} z\n")
        );
        assert_eq!(
            shown(&[&format!("<dl3sc>: {full} abcd\r        efg\r")]),
            format!("<dl3sc>:  {full}\n{ten}abcd efg\n")
        );
        assert_eq!(
            shown(&[&format!("<dl3sc>: {full} abcd\r        e"), "fg\r"]),
            format!("<dl3sc>:  {full}\n{ten}abcd efg\n")
        );
        assert_eq!(
            shown(&[&format!("<dl3sc>: {full} abcd\r"), "<g1a>: a\r"]),
            format!("<dl3sc>:  {full}\n{ten}abcd\n<g1a>:    a\n")
        );
        // a server that breaks no lines
        let long = "word ".repeat(300);
        assert_eq!(shown(&[&format!("<dl3sc>: {long}\r")]), format!("<dl3sc>:  {long}\n"));
    }

    /// A node's convers makes the station a convers; the node's prompt afterwards, with or
    /// without CR, makes it the node again. Elsewhere "=>" changes nothing.
    #[test]
    fn a_nodes_convers_and_back() {
        for prompt in [&b"=>"[..], b"\r=>", b"=>\r", b"=> "] {
            let mut t = T::new(true);
            t.c.station_type = StationType::Digi;
            t.rx(b"*** Starting Convers (Channel 0)\r");
            assert_eq!(t.c.station_type, StationType::Convers);
            t.rx(b"<oe9mkv>: =>\r");
            assert_eq!(t.c.station_type, StationType::Convers);
            t.rx(prompt);
            assert_eq!(t.c.station_type, StationType::Digi, "{prompt:?}");
        }
        // a convers server reached otherwise stays one
        let mut t = T::new(true);
        t.rx(b"conversd @ cq0psx PingPong-Release 3.12 (X)NET - Type /HELP for help.\r");
        t.rx(b"=>");
        assert_eq!(t.c.station_type, StationType::Convers);
        // a mailbox does not become a convers
        let mut t = T::new(true);
        t.c.station_type = StationType::Box;
        t.rx(b"*** starting convers\r");
        assert_eq!(t.c.station_type, StationType::Box);
    }

    /// The mailbox of PaxNet is one, with the keys for its lists, until the prompt of the node.
    #[test]
    fn the_mailbox_of_paxnet_and_back() {
        let mut t = T::new(true);
        t.rx(b"PaxNet 4.0.1 DB0XYZ\r\r=>");
        assert_eq!(t.c.station_type, StationType::Digi);
        t.rx(b"DB0XYZ Mailbox  Logins: 12\rHello Tom, last login 28.12.26 21:14\r");
        assert_eq!(t.c.station_type, StationType::Box);
        t.rx(b"1 new message for you\r\r() DL1ABC de DB0XYZ>");
        // a message with the prompt in it
        t.rx(b"type C DB0ABC at\r=>\rand so on\r(DL1ABC) DL1ABC de DB0XYZ>");
        assert_eq!(t.c.station_type, StationType::Box);
        t.rx(b"73 de DB0XYZ\r\r=>");
        assert_eq!(t.c.station_type, StationType::Digi);
        // somebody writes of it
        t.rx(b"DB0XYZ Mailbox  Logins: many\rThe Mailbox  Logins: 1\r");
        assert_eq!(t.c.station_type, StationType::Digi);
    }

    /// The chat of a BPQ node (recorded at PI1ZTM): the node is one although its prompt names
    /// its mailbox first, the chat a convers until the node greets again.
    #[test]
    fn the_chat_of_a_bpq_node_and_back() {
        let mut t = T::new(true);
        t.rx(b"Welcome at PI1ZTM - ENTER 'INFO' FOR INFORMATION ABOUT PI1ZTM\r");
        t.rx(b"ZTMNOD:PI1ZTM} BBS CHAT RMS DXC CONNECT BYE INFO NODES ROUTES PORTS USERS MHEARD XNET\r");
        assert_eq!(t.c.station_type, StationType::Digi);
        let call = t.c.call.clone();
        t.rx(b"ZTMNOD:PI1ZTM} Connected to CHAT\r[BPQChatServer-6.0.25.11]\r");
        assert_eq!(t.c.station_type, StationType::Convers);
        assert_eq!(t.c.call, call);
        t.rx(b"PI1ZTM's Chat Server.\rType /h for command summary.\r7 Station(s) connected:\r");
        t.rx(b"DG1FAZ at ZTMCHT    Ulf, Frankfurt am Main [General] Idle for 0 seconds\r");
        // text of others that looks like the node's line
        t.rx(b"DL1ABC : Returned to Node ZTMNOD:PI1ZTM\r=>\r");
        t.rx(b"73 de PI1ZTM\r");
        assert_eq!(t.c.station_type, StationType::Convers);
        t.rx(b"Returned to Node ZTMNOD:PI1ZTM\r");
        assert_eq!(t.c.station_type, StationType::Digi);

        // connected directly; from a node the station database calls a mailbox
        let mut t = T::new(true);
        t.rx(b"[BPQChatServer-6.0.25.11]\r");
        assert_eq!(t.c.station_type, StationType::Convers);
        let mut t = T::new(true);
        t.c.station_type = StationType::Box;
        t.rx(b"[BPQChatServer-6.0.25.11]\r");
        assert_eq!(t.c.station_type, StationType::Convers);
        // another convers does not know the node's line
        let mut t = T::new(true);
        t.rx(b"conversd @ cq0psx PingPong-Release 3.12 (X)NET - Type /HELP for help.\r");
        t.rx(b"Returned to Node ZTMNOD:PI1ZTM\r");
        assert_eq!(t.c.station_type, StationType::Convers);
    }

    /// The status lines of BPQChatServer stand behind the call: they come in the colour of the
    /// status messages, whatever packets they come in; the echo is as the server writes.
    #[test]
    fn bpq_chat_lines() {
        let mut t = T::new(true);
        t.rx(b"[BPQChatServer-6.0.25.11]\r");
        t.events.clear();
        t.rx(b"DL1ABC : Hans *** Joi");
        assert!(!t.events.iter().any(|e| matches!(e, Event::Output { .. })));
        t.rx(b"ned Chat, Topic General\rDL1ABC : Gr\xc3");
        t.rx(b"\xbc\xc3\x9fe ***\r17:06 DL1ABC : *** Left Topic: General\r");
        t.rx(b" indented\rDL1ABC : *** Left\r");
        t.rx(b"*** Already connected at another node.\r");
        t.c.local_echo = true;
        t.c.my_call = "DB1X-7".into();
        let mut cx = Ctx {
            out: Out { events: &mut t.events, chan: &mut t.chan },
            ext: &NoExtensions,
            settings: &t.settings,
            now: Now::system(),
        };
        t.c.send_text("Hallo\n\n/u\n", &mut cx);
        let mut shown: Vec<(OutputKind, String)> = Vec::new();
        for e in &t.events {
            if let Event::Output { kind, text, .. } = e {
                match shown.last_mut() {
                    Some((k, s)) if k == kind => s.push_str(text),
                    _ => shown.push((*kind, text.clone())),
                }
            }
        }
        let expect = [
            (OutputKind::Info, "DL1ABC : Hans *** Joined Chat, Topic General\n"),
            (OutputKind::Received, "DL1ABC : Gr\u{fc}\u{df}e ***\n"),
            (OutputKind::Info, "17:06 DL1ABC : *** Left Topic: General\n"),
            (OutputKind::Received, " indented\n"),
            (OutputKind::Info, "DL1ABC : *** Left\n*** Already connected at another node.\n"),
            (OutputKind::Sent, "DB1X   : Hallo\n\n/u\n"),
        ];
        let expect: Vec<_> = expect.iter().map(|(k, s)| (*k, s.to_string())).collect();
        assert_eq!(shown, expect);
        // what goes out is the text as typed
        assert_eq!(text::decode_for_console(&t.sent()), "Hallo\n\n/u\n");
    }

    #[test]
    fn words_wrapped() {
        assert_eq!(wrap_words("ab cd ef", 5, "  "), "ab cd\n  ef");
        // the blank at the break goes, others stay
        assert_eq!(wrap_words("ab  cd   ef", 6, ""), "ab  cd\nef");
        // a word longer than a line is cut
        assert_eq!(wrap_words("<x>: abcdefghij", 6, "  "), "<x>:\n  abcd\n  efgh\n  ij");
        assert_eq!(wrap_words("abcdefgh", 4, ""), "abcd\nefgh");
    }
}
