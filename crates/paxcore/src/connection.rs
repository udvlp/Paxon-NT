//! A connection: the other station and its path, the
//! queues, the disconnect levels, and the standard processing of text: SID, station type from
//! the connect text, password prompts, "connected to" through digipeaters, convers, remote
//! commands and the lines that start a transfer.
//!
//! The core calls the connection directly: received data is processed when it arrives, sent
//! text passes the send queue into the device queue at once.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use crate::api::{ChannelInfo, ConnStatus, DisconnectReason, Event, OutputKind, StationType};
use crate::channel::Out;
use crate::clock::Now;
use crate::ext::{
    ConnectionInfo, Extensions, Flow, IoAction, LineWatcher, PasswordKind, PasswordPrompt,
    Protocol, ProtocolIo, RemoteCommands,
};
use crate::link::LinkRef;
use crate::text;

const MAX_DIEBOX_LOGIN_LINES: i32 = 4;
/// Longest unfinished line kept: the other station decides when a CR comes.
const MAX_TEXT_LINE_LENGTH: usize = 8192;
const MAX_SID_LENGTH: usize = 78;
const MAX_CTEXT_LINES: u32 = 3;
/// Received lines after the connect in which a password prompt counts.
const MAX_PASSWORD_LINES_LOGIN: i32 = 20;
/// Received lines after an own password command (e.g. SYS).
const MAX_PASSWORD_LINES_COMMAND: i32 = 3;
/// Received lines after an own line in which "*** connected to" counts (a connect command or
/// a shortcut of a node such as "mail").
const MAX_CONNECT_LINES: i32 = 25;
/// Gutter images of the status lines.
pub const GUTTER_CONNECTED: u8 = 5;
pub const GUTTER_DISCONNECTED: u8 = 6;

/// The time `now` at the end of a status line: short date and long time of the regional
/// settings in brackets (Paxon: `FormatDateTime('c', Now)`, there a line of its own).
fn timestamp_suffix(now: jiff::civil::DateTime) -> String {
    format!(" ({})", services::locale::current().format("c", now))
}

/// How often a busy line watcher is asked whether its work is done.
const WATCHER_POLL: std::time::Duration = std::time::Duration::from_millis(100);
/// Own commands after which the answer may hold a password prompt.
const PASSWORD_COMMANDS: [&str; 7] = ["SYS", "SYSOP", "PRIV", "PW", "PASSWORD", "PASSWD", "//SYS"];

/// Words of a connect text and the station type they mean.
const CTEXT_KEYS: [(&str, StationType); 39] = [
    ("DieBox", StationType::Box),
    ("BayBox", StationType::Box),
    ("OpenBCM", StationType::Box),
    ("BayCom-Mailbox", StationType::Box),
    ("TheBox", StationType::Box),
    ("BBS", StationType::Box),
    ("DVMS ", StationType::Box),
    ("[FBB", StationType::Box),
    ("[DP-", StationType::Box),
    ("3NET ", StationType::Digi),
    ("(3)NET ", StationType::Digi),
    ("XNet", StationType::Digi),
    ("(X)Net", StationType::Digi),
    ("X-Net", StationType::Digi),
    ("DAMA", StationType::Digi),
    ("DosNET", StationType::Digi),
    ("LinuxNet", StationType::Digi),
    ("PCNet", StationType::Digi),
    ("(PC)Net", StationType::Digi),
    ("Digi ", StationType::Digi),
    ("TNN ", StationType::Digi),
    ("RMNC/FlexNet", StationType::Digi),
    ("PC/FlexNet", StationType::Digi),
    ("TheNetNode", StationType::Digi),
    ("SNET", StationType::Digi),
    ("Digiware", StationType::Digi),
    ("NetCHL", StationType::Digi),
    ("BPQ", StationType::Digi),
    ("TheNet", StationType::Digi),
    ("SuperVozelj", StationType::Digi),
    ("ItaNet", StationType::Digi),
    ("[TNOS", StationType::Digi),
    ("Node", StationType::Digi),
    ("network", StationType::Digi),
    ("Interlink", StationType::Digi),
    ("FALCon/DigiWare", StationType::Digi),
    ("Logins:", StationType::Box),
    ("Convers", StationType::Convers),
    ("Mailbox", StationType::Box),
];

/// Lines that start a transfer, for stations that are not convers.
const PROTOCOL_TRIGGERS: [&[u8]; 5] =
    [b"#BIN#", b"#DIDADIT#", b" go_7+. ", b" go_text. ", b" go_info. "];

/// Disconnect levels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DiscLevel {
    #[default]
    None,
    /// Disconnect when everything has been sent.
    End,
    Ended,
    /// Disconnect at once.
    Cancel,
    Canceled,
    /// Without waiting for the other station.
    Kill,
    Killed,
}

/// What the core does with the link after a disconnect request.
pub(crate) enum DiscAction {
    Nothing,
    Now,
    Kill,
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

/// The call without SSID.
fn strip_ssid(call: &str) -> &str {
    call.split('-').next().unwrap_or(call)
}

fn starts_with(s: &[u8], p: &[u8]) -> bool {
    s.len() >= p.len() && &s[..p.len()] == p
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Whether a line of `text` starts with a password command.
fn is_password_command(text: &[u8]) -> bool {
    text.split(|&b| b == b'\r' || b == b'\n').any(|line| {
        let w = String::from_utf8_lossy(line).trim().to_ascii_uppercase();
        PASSWORD_COMMANDS.contains(&w.split(' ').next().unwrap_or(""))
    })
}

/// Whether a received SID is valid: "{NAME-VERSION-FEATURES}", 6..78 characters, two dashes
/// not next to each other, none at the start or end.
fn valid_sid(sid: &[u8]) -> bool {
    let i = sid.len();
    if !(6..=78).contains(&i)
        || sid[0] != b'{'
        || sid[1] == b'-'
        || sid[i - 2] == b'-'
        || sid[i - 1] != b'}'
    {
        return false;
    }
    let (mut k, mut l) = (0usize, 0);
    // 1-based positions 3 .. i-2
    for m in 3..=i - 2 {
        if sid[m - 1] == b'-' {
            l += 1;
            if m >= k + 2 {
                k = m;
            } else {
                return false;
            }
        }
    }
    l == 2
}

/// A password prompt of `call` ("CALL> 3 7 1 12 5", "ALIAS:CALL> [...]").
pub fn parse_password_prompt(line: &[u8], call: &str) -> Option<PasswordPrompt> {
    let mut l = line.len();
    if l < 14 {
        return None;
    }
    if line[l - 1] == b'\r' {
        l -= 1;
    }
    if !(line[l - 1] == b']' || line[l - 1].is_ascii_digit()) {
        return None;
    }
    let t = line.to_ascii_uppercase();
    let mut s = format!("{}> ", strip_ssid(call)).into_bytes();
    let i = match find(&t, &s) {
        Some(i) => i,
        None => {
            s = format!("{call}> ").into_bytes();
            find(&t, &s)?
        }
    };
    // at the start of the line, at most behind an alias ("FFM:DB0FFM> 3 7 1 12 5")
    let mut k = 0;
    while k < i && t[k] == b'\n' {
        k += 1;
    }
    if k < i {
        if t[i - 1] != b':' {
            return None;
        }
        while k < i - 1 {
            if !(t[k].is_ascii_uppercase() || t[k].is_ascii_digit() || t[k] == b'-') {
                return None;
            }
            k += 1;
        }
    }
    let mut rest = &line[i + s.len()..];
    if rest.len() <= 4 {
        return None;
    }
    if rest.last() == Some(&b'\r') {
        rest = &rest[..rest.len() - 1];
    }
    if rest.first() == Some(&b' ') {
        rest = &rest[1..];
    }
    match rest.first()? {
        b'0'..=b'9' => {
            if !rest.iter().all(|&b| b.is_ascii_digit() || b == b' ') {
                return None;
            }
            let pos = rest
                .split(|&b| b == b' ')
                .filter(|w| !w.is_empty())
                .filter_map(|w| std::str::from_utf8(w).ok()?.parse().ok())
                .collect();
            Some(PasswordPrompt::Baycom(pos))
        }
        b'[' => {
            let mut r = &rest[1..];
            if r.is_empty() {
                return None;
            }
            if r.last() == Some(&b']') {
                r = &r[..r.len() - 1];
            }
            if r.len() != 10 {
                return None;
            }
            Some(PasswordPrompt::Md5(String::from_utf8_lossy(r).into_owned()))
        }
        _ => None,
    }
}

/// The program's SID: "{Paxon-3.7.0-D?}"; `version` up to the first
/// blank or '-', "?" for a station without an entry in the station database.
pub fn own_sid(version: &str, capabilities: &str, known: bool) -> String {
    let end = version.find([' ', '-']).unwrap_or(version.len());
    let q = if known { "" } else { "?" };
    format!("{{Paxon-{}-{capabilities}{q}}}", &version[..end])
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
    pub port: u32,
    pub handle: LinkRef,
    pub channel: usize,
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
    pub disc_level: DiscLevel,
    pub local_echo: bool,
    /// The character set chosen in the menu (Auto: as the other station writes, [`Self::utf8`]).
    pub charset: crate::api::Charset,
    /// The link runs on the Pactor port of a PTC.
    pub pactor: bool,
    /// Incoming: send SID and greeting once connected.
    pub send_connect_text: bool,
    pub bin_mode: crate::api::BinMode,
    pub send_queue: VecDeque<Vec<u8>>,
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
    /// Data a protocol has given back ([`ProtocolIo::pass_back`]).
    passed_back: Vec<u8>,
    /// Received lines may be remote commands: false on a hostmode
    /// link until the TNC has delivered what it had received before.
    pub remote_possible: bool,
    /// Poll the protocol at this time.
    pub wake: Option<Instant>,
    // Standard text processing
    text_line: Vec<u8>,
    ctext: u32,
    sid_received: bool,
    in_sid: bool,
    sid: Vec<u8>,
    diebox_login_lines: i32,
    password_lines: i32,
    connect_lines: i32,
    /// The other station has written UTF-8: text to it goes in UTF-8 (until the path goes on
    /// to another station).
    pub(crate) utf8: bool,
    own_responses: Vec<Vec<u8>>,
    shown: Option<ChannelInfo>,
}

impl Connection {
    pub fn new(
        port: u32,
        handle: LinkRef,
        channel: usize,
        my_call: &str,
        path: &str,
        outgoing: bool,
    ) -> Connection {
        let (call, digis) = split_path(path);
        let real_path = if digis.is_empty() { call.clone() } else { format!("{call} {digis}") };
        Connection {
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
            disc_level: DiscLevel::None,
            local_echo: true,
            charset: crate::api::Charset::Latin1,
            pactor: false,
            send_connect_text: !outgoing,
            bin_mode: crate::api::BinMode::Unknown,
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
            passed_back: Vec::new(),
            remote_possible: true,
            wake: None,
            text_line: Vec::new(),
            ctext: MAX_CTEXT_LINES,
            sid_received: false,
            in_sid: false,
            sid: Vec::new(),
            diebox_login_lines: 0,
            password_lines: MAX_PASSWORD_LINES_LOGIN,
            connect_lines: 0,
            utf8: false,
            own_responses: Vec::new(),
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
            out.event(Event::Channel(ci));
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
            let mut s = i18n::tr!(i18n::channel::CONNECTED_TO, &self.my_call, &self.call);
            if !self.digis.is_empty() {
                s.push_str(&i18n::tr!(i18n::channel::CONNECTED_VIA, &self.digis));
            }
            if cx.settings.timestamp {
                s += &timestamp_suffix(cx.now.wall);
            }
            s.push('\n');
            cx.out.status_image(&s, GUTTER_CONNECTED);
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
                self.send_text_data(&b, true, true, false, cx);
            }
        }
        if !restored {
            self.init_standard(cx);
        }
    }

    /// Resets the standard text processing.
    fn init_standard(&mut self, cx: &mut Ctx) {
        self.text_line.clear();
        self.sid.clear();
        self.ctext = MAX_CTEXT_LINES;
        self.own_responses.clear();
        self.sid_received = false;
        self.diebox_login_lines = 0;
        self.password_lines = MAX_PASSWORD_LINES_LOGIN;
        self.connect_lines = 0;
        self.set_station_type_from_db(cx);
    }

    fn set_station_type_from_db(&mut self, cx: &mut Ctx) {
        if let Some(t) = cx.ext.station_type(&self.call)
            && t != StationType::Unknown
        {
            self.last_station_type = self.station_type;
            self.station_type = t;
            self.report(&mut cx.out);
        }
    }

    /// The link has ended. `timestamp`: the time for date and time at the end of the line, if
    /// the settings ask for them.
    pub fn disconnected(
        &mut self,
        reason: DisconnectReason,
        timestamp: Option<jiff::civil::DateTime>,
        out: &mut Out,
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
        let mut s = self.call.clone();
        if !self.digis.is_empty() {
            s.push_str(&i18n::tr!(i18n::channel::DISCONNECTED_VIA, &self.digis));
        }
        let t = i18n::tr!(
            match reason {
                DisconnectReason::Normal => i18n::channel::DISCONNECTED_FROM,
                DisconnectReason::LinkFailure => i18n::channel::DISCONNECTED_FROM_FAILURE,
                DisconnectReason::Busy => i18n::channel::DISCONNECTED_FROM_BUSY,
            },
            &self.my_call,
            s
        );
        let stamp = timestamp.map(timestamp_suffix).unwrap_or_default();
        out.status_image(&format!("{t}{stamp}\n\n"), GUTTER_DISCONNECTED);
        out.event(Event::Disconnected { channel: self.channel, reason });
        out.event(Event::Channel(ChannelInfo { channel: self.channel, ..ChannelInfo::default() }));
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
                IoAction::CanCancel(_)
                | IoAction::Disconnect
                | IoAction::StartProtocol(_)
                | IoAction::SetBinMode(_) => {}
            }
        }
    }

    /// Disconnect: the next level.
    pub fn disconnect_step(&mut self) -> DiscAction {
        self.disc_level = match self.disc_level {
            DiscLevel::None => DiscLevel::End,
            DiscLevel::End | DiscLevel::Ended => DiscLevel::Cancel,
            DiscLevel::Cancel | DiscLevel::Canceled => DiscLevel::Kill,
            l => l,
        };
        match self.disc_level {
            DiscLevel::Cancel => DiscAction::Now,
            DiscLevel::Kill => DiscAction::Kill,
            _ => DiscAction::Nothing,
        }
    }

    /// The disconnect request has gone to the link.
    pub fn disc_level_done(&mut self, out: &mut Out) {
        self.disc_level = match self.disc_level {
            DiscLevel::End => DiscLevel::Ended,
            DiscLevel::Cancel => DiscLevel::Canceled,
            DiscLevel::Kill => DiscLevel::Killed,
            l => l,
        };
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
        self.send_text_data(&b, true, true, wrap, cx);
    }

    /// Text for the other station: in UTF-8 when the menu says so or (Auto) once the other
    /// station has written UTF-8, otherwise in code page 1252.
    pub fn encode(&self, s: &str) -> Vec<u8> {
        use crate::api::Charset;
        let utf8 = match self.charset {
            Charset::Auto => self.utf8,
            Charset::Latin1 => false,
            Charset::Utf8 => true,
        };
        if utf8 { text::encode_utf8(s) } else { text::encode(s) }
    }

    /// Control characters, wrapping, pieces of 256 into the send queue, local echo. Each line
    /// of the text is wrapped on its own.
    pub fn send_text_data(
        &mut self,
        data: &[u8],
        echo: bool,
        control: bool,
        wrap: bool,
        cx: &mut Ctx,
    ) {
        let mut d = if control { text::expand_control_chars(data) } else { data.to_vec() };
        if wrap {
            d = d.split_inclusive(|&b| b == b'\r').flat_map(|l| text::wrap(l, 78)).collect();
        }
        if echo && self.local_echo {
            cx.out.flush_received();
        }
        for c in text::chunks(&d, ax25::MAX_INFO) {
            self.send_queue.push_back(c.to_vec());
            if echo && self.local_echo {
                cx.out.write_bytes(OutputKind::Sent, c);
            }
        }
        if d.is_empty() {
            return;
        }
        self.pump_send_queue(cx);
    }

    /// Bytes as they are, past the protocol.
    pub fn send_raw(&mut self, data: &[u8]) {
        for c in data.chunks(ax25::MAX_INFO) {
            self.device_queue.push_back(c.to_vec());
        }
    }

    /// The send queue into the device queue, or to the protocol.
    pub fn pump_send_queue(&mut self, cx: &mut Ctx) {
        if self.protocol.is_some() {
            while let Some(s) = self.send_queue.front().cloned() {
                let taken = self.with_protocol(cx, |p, io| p.user_text(&s, io));
                if taken != Some(true) {
                    break;
                }
                self.send_queue.pop_front();
            }
            return;
        }
        while let Some(s) = self.send_queue.pop_front() {
            // After an own password command, look for a prompt in the answer; after any own
            // line, for "*** connected to". The automatic password answer does neither.
            if s.contains(&b'\r') {
                if let Some(i) = self.own_responses.iter().position(|r| *r == s) {
                    self.own_responses.remove(i);
                } else {
                    if is_password_command(&s) && self.password_lines < MAX_PASSWORD_LINES_COMMAND {
                        self.password_lines = MAX_PASSWORD_LINES_COMMAND;
                    }
                    self.connect_lines = MAX_CONNECT_LINES;
                }
            }
            if !self.own_responses.is_empty() && self.send_queue.is_empty() {
                self.own_responses.clear();
            }
            self.device_queue.push_back(s);
        }
    }

    fn send_own_response(&mut self, text: &[u8], cx: &mut Ctx) {
        self.own_responses.push(text.to_vec());
        self.send_text_data(text, true, false, false, cx);
    }

    /// Sends the program's SID.
    fn send_sid(&mut self, cx: &mut Ctx) {
        let caps = cx.ext.sid_capabilities();
        let sid = own_sid(&cx.settings.version, &caps, cx.ext.known_station(&self.call));
        let mut b = sid.into_bytes();
        b.push(b'\r');
        self.send_text_data(&b, !cx.settings.hide_sent_sid, false, false, cx);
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
        let mut io = ProtocolIo::new(&info, &mut self.device_queue, self.unack, frack, files);
        let r = match guarded(|| f(p.as_mut(), &mut io)) {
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
        let (actions, wake) = (io.actions, io.wake);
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
                    self.bin_mode = m;
                    self.report(&mut cx.out);
                }
                IoAction::Progress(p) => {
                    cx.out.event(Event::Transfer { channel: self.channel, progress: p })
                }
                IoAction::CanCancel(c) => {
                    cx.out.event(Event::CanCancel { channel: self.channel, can: c })
                }
                IoAction::Disconnect => {
                    if self.disc_level == DiscLevel::None {
                        self.disc_level = DiscLevel::End;
                    }
                }
                // into the send queue; it starts once the text is handled (e_sendfile)
                IoAction::StartProtocol(p) => {
                    self.waiting.push_back(p);
                    queued = true;
                }
                IoAction::PassBack(d) => self.passed_back.extend_from_slice(&d),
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
        let waiting = self.send_queue.len();
        // the answers go into the send queue, behind text already typed; the limit of a
        // remote command counts the send and the device queue (TRemoteCommands.Call)
        let behind = self.device_queue.len();
        let mut io = ProtocolIo::new(&info, &mut self.send_queue, behind, frack, files);
        // a program error in a remote command ends only that command; what it had asked for
        // and what it had sent so far is dropped
        let v = guarded(|| f(r.as_mut(), &mut io));
        self.remote = Some(r);
        let v = match v {
            Some(v) => {
                let actions = io.actions;
                self.apply(actions, cx);
                Some(v)
            }
            None => {
                self.send_queue.truncate(waiting);
                None
            }
        };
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

    // ---------------------------------------------------------------------------------------
    // Receiving

    /// Data from the link.
    pub fn receive(&mut self, data: &[u8], cx: &mut Ctx) {
        if self.protocol.is_some() {
            let f = self.with_protocol(cx, |p, io| p.receive(data, io));
            self.protocol_done(f, cx);
            return;
        }
        self.receive_text(data, cx);
    }

    /// Received data in text mode.
    fn receive_text(&mut self, data: &[u8], cx: &mut Ctx) {
        // pieces up to and including a CR
        let mut pos = 0;
        while pos < data.len() {
            let end =
                data[pos..].iter().position(|&b| b == b'\r').map_or(data.len(), |i| pos + i + 1);
            let piece = &data[pos..end];
            pos = end;
            if let Some(line) = self.receive_piece(piece.to_vec(), cx) {
                // a transfer starts: the line and the rest go to it
                let mut rest = line;
                rest.extend_from_slice(&data[pos..]);
                let f = self.with_protocol(cx, |p, io| p.receive(&rest, io));
                self.protocol_done(f, cx);
                break;
            }
        }
        self.report(&mut cx.out);
        // files a remote command has queued (//read) once the text is handled
        self.start_waiting(cx);
    }

    /// One piece of received data; returns the line if it started a protocol.
    fn receive_piece(&mut self, mut t: Vec<u8>, cx: &mut Ctx) -> Option<Vec<u8>> {
        if t.is_empty() {
            return None;
        }
        let hide = cx.settings.hide_received_sid;
        if !self.sid_received {
            if self.text_line.is_empty() && t[0] == b'{' {
                self.in_sid = true;
            }
            if self.in_sid {
                let close = t.iter().position(|&b| b == b'}');
                let cr = t.iter().position(|&b| b == b'\r');
                let i = match (close, cr) {
                    (None, c) => c,
                    (Some(a), Some(c)) if c < a => Some(c),
                    (a, _) => a,
                };
                if let Some(i) = i {
                    self.sid.extend_from_slice(&t[..=i]);
                    if hide {
                        t.drain(..=i);
                    }
                    self.in_sid = false;
                } else {
                    self.sid.extend_from_slice(&t);
                    if hide {
                        t.clear();
                    }
                    // too long for a SID: the text is shown below
                    if self.sid.len() > MAX_SID_LENGTH {
                        self.in_sid = false;
                    }
                }
                if !self.in_sid && !self.sid.is_empty() {
                    if valid_sid(&self.sid) {
                        if !hide {
                            cx.out.received(&t);
                        }
                        // "{NAME-VERSION-FEATURES}": Didadit with D
                        let inner = &self.sid[1..self.sid.len() - 1];
                        if let Some(p) = inner.iter().rposition(|&b| b == b'-')
                            && inner[p + 1..].contains(&b'D')
                        {
                            self.bin_mode = crate::api::BinMode::Didadit;
                        }
                        t.clear();
                        if cx.settings.send_sid && self.outgoing {
                            self.send_sid(cx);
                        }
                        self.sid_received = true;
                        self.sid.clear();
                    }
                    if !self.sid.is_empty() {
                        if hide {
                            let mut s = std::mem::take(&mut self.sid);
                            s.extend_from_slice(&t);
                            t = s;
                        }
                        self.sid.clear();
                    }
                }
            }
        }

        self.text_line.extend_from_slice(&t);
        // a station that writes UTF-8 gets UTF-8
        if !self.utf8 && text::has_utf8(&self.text_line) {
            self.utf8 = true;
        }
        let mut n = self.text_line.len();
        if n > MAX_TEXT_LINE_LENGTH && self.text_line[n - 1] != b'\r' {
            self.text_line.drain(..n - MAX_TEXT_LINE_LENGTH);
            n = self.text_line.len();
        }
        cx.out.received(&t);
        if n == 0 || self.text_line[n - 1] != b'\r' {
            return None;
        }
        let line = std::mem::take(&mut self.text_line);
        let started = self.line_complete(&line, cx);
        self.ctext = self.ctext.saturating_sub(1);
        if started { Some(line) } else { None }
    }

    /// A complete line (ending in CR) from the other station; true if it started a protocol.
    fn line_complete(&mut self, line: &[u8], cx: &mut Ctx) -> bool {
        self.with_watcher(cx, |w, io| w.line(line, io));
        // DieBox login, only on own connections
        if self.outgoing && self.diebox_login_lines < MAX_DIEBOX_LOGIN_LINES {
            self.diebox_login_lines += 1;
            let r = cx.ext.diebox_login(line, &self.info());
            for m in &r.messages {
                cx.out.prompt(m);
            }
            for a in &r.responses {
                let mut t = text::encode(a);
                t.push(b'\r');
                self.send_own_response(&t, cx);
            }
            if r.done {
                self.diebox_login_lines = MAX_DIEBOX_LOGIN_LINES;
            }
        }
        let kind = if self.ctext == 0 { PasswordKind::Sysop } else { PasswordKind::User };
        // Password prompts only on own connections, shortly after the connect or an own line,
        // never in convers.
        let b =
            self.outgoing && self.password_lines > 0 && self.station_type != StationType::Convers;
        if self.password_lines > 0 {
            self.password_lines -= 1;
        }
        if self.connect_lines > 0 {
            self.connect_lines -= 1;
        }
        let prompt = if b { parse_password_prompt(line, &self.call) } else { None };
        if let Some(prompt) = prompt {
            self.password_lines = 0;
            match cx.ext.password(&prompt, kind, &self.info()) {
                Ok(Some(r)) => {
                    let mut r = text::encode(&r);
                    r.push(b'\r');
                    self.send_own_response(&r, cx);
                }
                Ok(None) => {}
                // a status line of the program
                Err(e) => cx.out.prompt(&e.to_string()),
            }
            if self.ctext != 0 {
                if self.station_type == StationType::Unknown {
                    self.last_station_type = StationType::Unknown;
                    self.station_type = StationType::Box;
                }
                self.ctext = 0;
            }
        } else if self.ctext != 0 {
            let u = text::decode(line.strip_suffix(b"\r").unwrap_or(line)).trim().to_lowercase();
            if !u.is_empty() {
                if self.station_type == StationType::Unknown {
                    let hit = CTEXT_KEYS
                        .iter()
                        .filter_map(|(k, t)| u.find(&k.to_lowercase()).map(|p| (p, *t)))
                        .min_by_key(|(p, _)| *p);
                    if let Some((_, t)) = hit {
                        self.last_station_type = self.station_type;
                        self.station_type = t;
                        self.ctext = 0;
                    }
                } else {
                    self.ctext = 0;
                }
            }
        } else if self.station_type == StationType::Unknown {
            self.last_station_type = self.station_type;
            self.station_type = StationType::Terminal;
        }

        let partner = self.station_type;
        let terminal = matches!(partner, StationType::Unknown | StationType::Terminal);
        let not_convers = matches!(
            partner,
            StationType::Unknown | StationType::Digi | StationType::Box | StationType::Terminal
        );
        if terminal
            && self.remote_possible
            && self.with_remote(cx, |r, io| r.check_login(line, io)) == Some(true)
        {
            // the answer to a //sys challenge
        } else if terminal
            && line.len() >= 3
            && starts_with(line, b"//")
            && line[2] != b'/'
            && line[2] != b' '
        {
            if self.remote_possible {
                self.with_remote(cx, |r, io| r.command(line, io));
            } else {
                cx.out.prompt(i18n::tr!(i18n::connection::NO_REMOTE));
            }
        } else if not_convers && PROTOCOL_TRIGGERS.iter().any(|p| starts_with(line, p)) {
            // a protocol that runs (or prepares its file) is never replaced by a header line
            if self.protocol.is_none()
                && let Some(p) = cx.ext.start_protocol(line, &self.info())
            {
                self.protocol = Some(p);
                cx.out.event(Event::CanCancel { channel: self.channel, can: true });
                return true;
            }
        } else if matches!(
            partner,
            StationType::Unknown | StationType::Digi | StationType::Terminal
        ) && (starts_with(line, b"conversd @ ") || starts_with(line, b"kaconversd @ "))
        {
            self.last_station_type = self.station_type;
            self.station_type = StationType::Convers;
        } else if partner == StationType::Convers
            && line.len() >= 27
            && line[..27].eq_ignore_ascii_case(b"Convers session terminated.")
        {
            self.station_type = self.last_station_type;
            self.last_station_type = StationType::Convers;
        } else {
            // a line of a message list: the channel marks it in the console
            if partner == StationType::Box
                && crate::boxlist::box_list_line(&text::decode(line)).is_some()
            {
                cx.out.event(Event::BoxListLine { channel: self.channel });
            }
            self.connected_to(line, cx);
        }
        false
    }

    /// "*** connected to CALL" from a digipeater: the path goes on;
    /// "*** reconnected to CALL": back to a station on the way.
    fn connected_to(&mut self, line: &[u8], cx: &mut Ctx) {
        let mut t = line.to_ascii_uppercase();
        if t.last() == Some(&b'\r') {
            t.pop();
        }
        if t.len() <= 1 || t[0] == b' ' {
            return;
        }
        let (rest, reconnect) = if let Some(i) = find(&t, b" CONNECTED TO ") {
            (t[i + 14..].to_vec(), false)
        } else if let Some(i) = find(&t, b" RECONNECTED TO ") {
            (t[i + 16..].to_vec(), true)
        } else {
            return;
        };
        let mut rest = rest;
        // "FFM:DB0FFM"
        if let Some(k) = rest.iter().position(|&b| b == b':')
            && k < 9
            && rest.get(k + 1).is_some_and(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            rest.drain(..=k);
        }
        let s = String::from_utf8_lossy(&rest).trim().to_string();
        // Only a call: the text of the other station goes into the channel info, the path and
        // the password lookup.
        // Nodes may end the call with punctuation ("DB0XYZ." or "DB0XYZ,").
        let word = s.split(' ').next().unwrap_or("");
        let word = word.trim_end_matches(|c: char| c.is_ascii_punctuation());
        let Some(call) = ax25::Callsign::parse(word) else {
            return;
        };
        let call = call.to_string();
        if reconnect {
            let partner = self.station_type;
            if self.infobox_reconnect(&call) {
                self.last_station_type = partner;
            } else {
                return;
            }
        } else if self.connect_lines > 0 && self.infobox_connect(&call) {
            // Only shortly after an own line: else the other station could send
            // "*** connected to <call>" unasked and get the password answers meant for <call>.
            // Any own line, not only a connect command (Paxon 3.11): nodes connect with
            // shortcuts too ("mail", "box").
            self.connect_lines = 0;
            self.ctext = MAX_CTEXT_LINES;
            self.diebox_login_lines = 0;
            self.password_lines = MAX_PASSWORD_LINES_LOGIN;
            self.set_station_type_from_db(cx);
        } else {
            return;
        }
        // the new call, then the sound of the new station
        self.report(&mut cx.out);
        cx.out.event(Event::PathChanged { channel: self.channel, reconnect });
    }

    fn infobox_connect(&mut self, call: &str) -> bool {
        if self.station_type != StationType::Digi {
            return false;
        }
        self.history.push(self.call.clone());
        if !self.digis.is_empty() {
            self.digis.push(' ');
        }
        self.digis.push_str(&self.call);
        self.call = call.trim().to_ascii_uppercase();
        self.station_type = StationType::Unknown;
        // the next station writes as it does
        self.utf8 = false;
        true
    }

    fn infobox_reconnect(&mut self, call: &str) -> bool {
        let Some(n) = self.history.iter().rposition(|h| h == call) else {
            return false;
        };
        self.call = self.history[n].clone();
        let mut u = self.digis.clone();
        for q in (n..self.history.len()).rev() {
            let s = &self.history[q];
            let cut = u
                .len()
                .checked_sub(s.len())
                .filter(|&i| u.get(i..).is_some_and(|end| end.eq_ignore_ascii_case(s)));
            if let Some(cut) = cut {
                u.truncate(cut);
                if u.ends_with(' ') {
                    u.pop();
                }
            }
        }
        self.history.truncate(n);
        self.digis = u;
        self.station_type = StationType::Digi;
        self.utf8 = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Settings;
    use crate::channel::Channel;
    use crate::ext::NoExtensions;

    struct T {
        c: Connection,
        events: Vec<Event>,
        chan: Channel,
        settings: Settings,
    }

    impl T {
        fn new(outgoing: bool) -> T {
            let mut c = Connection::new(0, LinkRef::Link(1), 1, "DG1FAZ", "DB0ABC", outgoing);
            c.status = ConnStatus::Connected;
            T {
                c,
                events: Vec::new(),
                chan: Channel::new(1),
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
    }

    #[test]
    fn sid_and_station_type() {
        // outgoing: the SID of a box is hidden and answered, the connect text sets the type
        let mut t = T::new(true);
        t.rx(b"{FBB-7.0-ABDFHM$}\rOpenBCM Mailbox\r");
        assert_eq!(t.shown(), "OpenBCM Mailbox\n");
        assert_eq!(t.c.bin_mode, crate::api::BinMode::Didadit);
        let s = String::from_utf8(t.sent()).unwrap();
        assert!(s.starts_with("{Paxon-3.7-?}\r"), "{s}");
        assert_eq!(t.c.station_type, StationType::Box);

        // nothing known in the connect text: a terminal
        let mut t = T::new(true);
        t.rx(b"Hallo\rwie\rgeht\rs\r");
        assert_eq!(t.c.station_type, StationType::Terminal);
        assert_eq!(t.shown(), "Hallo\nwie\ngeht\ns\n");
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
        t.c.disconnected(DisconnectReason::Normal, None, &mut out);
        assert_eq!(t.c.status, ConnStatus::Disconnected);
        assert!(t.c.protocol.is_none() && t.c.waiting.is_empty());
        assert!(t.events.iter().any(|e| matches!(e, Event::Disconnected { .. })));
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
        t.c.disconnected(DisconnectReason::Normal, None, &mut out);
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

    #[test]
    fn long_lines_and_pieces() {
        let mut t = T::new(false);
        t.rx(b"ab");
        t.rx(b"c\rde");
        assert_eq!(t.shown(), "abc\nde");
        assert_eq!(t.c.text_line, b"de");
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
}
