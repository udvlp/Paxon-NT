//! The standard processing of text on a connection (Delphi's `ConnectionStandardU.pas`): the
//! received lines, the SID, the station type from the connect text, password prompts and
//! DieBox logins, "connected to" through digipeaters, and the lines that start a transfer.

use super::*;
use crate::channel::{Writer, writes_colon};
use paxtypes::strip_ssid;

const MAX_DIEBOX_LOGIN_LINES: u32 = 4;
/// Longest unfinished line kept: the other station decides when a CR comes.
const MAX_TEXT_LINE_LENGTH: usize = 8192;
const MAX_SID_LENGTH: usize = 78;
const MAX_CTEXT_LINES: u32 = 3;
/// Received lines after the connect in which a password prompt counts.
const MAX_PASSWORD_LINES_LOGIN: u32 = 20;
/// Received lines after an own password command (e.g. SYS).
const MAX_PASSWORD_LINES_COMMAND: u32 = 3;
/// Received lines after an own line in which "*** connected to" counts (a connect command or
/// a shortcut of a node such as "mail").
const MAX_CONNECT_LINES: u32 = 25;
/// Received lines after an own `//COMP` in which any station, not only a terminal, may answer
/// with one.
const MAX_COMPRESSION_LINES: u32 = 5;
/// Own commands after which the answer may hold a password prompt.
const PASSWORD_COMMANDS: [&str; 8] =
    ["SYS", "SYSOP", "PRIV", "PW", "PASSWORD", "PASSWD", "//SYS", "LOGIN"];

/// Words of a connect text and the station type they mean.
const CTEXT_KEYS: [(&str, StationType); 42] = [
    ("DieBox", StationType::Box),
    ("BayBox", StationType::Box),
    ("OpenBCM", StationType::Box),
    ("BayCom-Mailbox", StationType::Box),
    ("TheBox", StationType::Box),
    ("BBS", StationType::Box),
    ("DVMS ", StationType::Box),
    ("[FBB", StationType::Box),
    ("[BPQ-", StationType::Box),
    ("[DP-", StationType::Box),
    ("[WL2K-", StationType::Box),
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
    ("PaxNet", StationType::Digi),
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

/// The line of a node that enters its convers (XNet: "*** starting convers ...").
const STARTING_CONVERS: &[u8] = b"*** starting convers";

/// How the SID of BPQChatServer begins, the chat of BPQ32 and LinBPQ.
const BPQ_CHAT: &[u8] = b"[BPQChatServer-";
/// How a BPQ node greets who comes back from its mailbox or chat.
const RETURNED: &[u8] = b"Returned to Node ";

/// The first line of the mailbox of PaxNet: "DB0XYZ Mailbox  Logins: 12", mostly right behind the
/// prompt of the node, which has no CR.
fn is_paxnet_mailbox(line: &[u8]) -> bool {
    let line = text::decode(line);
    let line = line.strip_prefix("=>").unwrap_or(&line);
    let Some((call, logins)) = line.split_once(" Mailbox  Logins: ") else { return false };
    let number = !logins.is_empty() && logins.bytes().all(|b| b.is_ascii_digit());
    let station =
        !call.bytes().any(|b| b.is_ascii_lowercase()) && paxtypes::Callsign::parse(call).is_some();
    number && station
}

/// Lines that start a transfer, for stations that are not convers.
const PROTOCOL_TRIGGERS: [&[u8]; 5] =
    [b"#BIN#", b"#DIDADIT#", b" go_7+. ", b" go_text. ", b" go_info. "];

/// Send_Init, how YAPP starts: a packet of the link of its own, not a line (at most the end of
/// one stands before it).
const YAPP_START: &[u8] = b"\x05\x01";

pub(super) fn starts_with(s: &[u8], p: &[u8]) -> bool {
    s.len() >= p.len() && &s[..p.len()] == p
}

/// Whether `line` begins with the prompt of a node: "ALIAS:CALL} ".
fn is_node_prompt(line: &[u8]) -> bool {
    let Some(end) = line.iter().position(|&b| b == b'}') else { return false };
    let Ok(prompt) = std::str::from_utf8(&line[..end]) else { return false };
    prompt.split_once(':').is_some_and(|(alias, call)| {
        (1..=6).contains(&alias.len())
            && alias.bytes().all(|b| b.is_ascii_graphic())
            && ax25::Callsign::parse(call).is_some()
    })
}

pub(super) fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Whether a line of `text` starts with a password command. Nodes take SYSOP shortened to its
/// first two letters (XNet: "sy").
pub(super) fn is_password_command(text: &[u8]) -> bool {
    text.split(|&b| b == b'\r' || b == b'\n').any(|line| {
        let w = String::from_utf8_lossy(line).trim().to_ascii_uppercase();
        let w = w.split(' ').next().unwrap_or("");
        PASSWORD_COMMANDS.contains(&w) || (w.len() >= 2 && "SYSOP".starts_with(w))
    })
}

/// Whether a received SID is valid: "{NAME-VERSION-FEATURES}", 6..78 characters, two dashes
/// not next to each other, none at the start or end.
pub(super) fn valid_sid(sid: &[u8]) -> bool {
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

/// The login of Winlink at an RMS gateway ("Login \[718\]:"): the positions, each a digit from 1.
fn parse_winlink_login(line: &[u8]) -> Option<PasswordPrompt> {
    let digits = line.trim_ascii().strip_prefix(b"Login [")?.strip_suffix(b"]:")?;
    let digits: &[u8; 3] = digits.try_into().ok()?;
    digits
        .iter()
        .all(|d| (b'1'..=b'9').contains(d))
        .then(|| PasswordPrompt::Winlink(digits.map(|d| usize::from(d - b'0'))))
}

/// A password prompt of `call` ("CALL> 3 7 1 12 5", "ALIAS:CALL> [...]"), or the login of
/// Winlink, which does not name its call.
pub fn parse_password_prompt(line: &[u8], call: &str) -> Option<PasswordPrompt> {
    if let Some(login) = parse_winlink_login(line) {
        return Some(login);
    }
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

/// The state of the standard text processing: the line being received, the SID, and the
/// counts of received lines in which a connect text, a password prompt, a DieBox login or a
/// "*** connected to" counts. Sans-I/O: the connection hands it what it receives and sends
/// and acts on its answers.
#[derive(Debug)]
pub(super) struct TextSession {
    /// The unfinished line received so far.
    pub(super) line: Vec<u8>,
    /// Lines of the connect text still to come, from which the station type is read.
    ctext: u32,
    sid_received: bool,
    in_sid: bool,
    sid: Vec<u8>,
    diebox_login_lines: u32,
    password_lines: u32,
    connect_lines: u32,
    compression_lines: u32,
    /// The last byte of text received was a CR.
    after_cr: bool,
    /// The station ends its lines with CR LF.
    crlf: bool,
    /// The LF of the line that has started a protocol is still to come.
    lf_due: bool,
    /// The convers is a BPQChatServer (counts only while the station is a convers).
    bpq_chat: bool,
    /// The server of the convers writes a colon behind the callsigns, as its last line with one
    /// shows; until then most do.
    pub(super) convers_colon: bool,
}

/// What the SID of the other station tells ([`TextSession::scan_sid`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sid {
    /// It offers DIDADIT ("D" in the features).
    pub didadit: bool,
    /// The station runs Paxon.
    pub paxon: bool,
}

/// A piece of received data added to the line ([`TextSession::push`]).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Piece {
    /// The line holds UTF-8 (only looked for while it is not known).
    pub utf8: bool,
    /// The line the piece completed, ending in CR.
    pub line: Option<Vec<u8>>,
}

impl TextSession {
    pub(super) fn new() -> TextSession {
        TextSession {
            line: Vec::new(),
            ctext: MAX_CTEXT_LINES,
            sid_received: false,
            in_sid: false,
            sid: Vec::new(),
            diebox_login_lines: 0,
            password_lines: MAX_PASSWORD_LINES_LOGIN,
            connect_lines: 0,
            compression_lines: 0,
            after_cr: false,
            crlf: false,
            lf_due: false,
            bpq_chat: false,
            convers_colon: true,
        }
    }

    /// Starts again, as after a connect.
    pub(super) fn reset(&mut self) {
        self.line.clear();
        self.sid.clear();
        self.ctext = MAX_CTEXT_LINES;
        self.sid_received = false;
        self.diebox_login_lines = 0;
        self.password_lines = MAX_PASSWORD_LINES_LOGIN;
        self.connect_lines = 0;
        self.compression_lines = 0;
        self.after_cr = false;
        self.crlf = false;
        self.lf_due = false;
        self.bpq_chat = false;
        self.convers_colon = true;
    }

    /// The path has gone on to another station: its connect text, SID, login and password
    /// prompt count again.
    pub(super) fn path_went_on(&mut self) {
        self.connect_lines = 0;
        self.compression_lines = 0;
        self.sid_received = false;
        self.crlf = false;
        self.bpq_chat = false;
        self.convers_colon = true;
        self.ctext = MAX_CTEXT_LINES;
        self.diebox_login_lines = 0;
        self.password_lines = MAX_PASSWORD_LINES_LOGIN;
    }

    /// The path is said to be back at a station on the way. The station it had gone on to can
    /// say so too: no login or password prompt counts until the next own command, else it would
    /// get the answers meant for the other.
    pub(super) fn path_went_back(&mut self) {
        self.diebox_done();
        self.password_lines = 0;
    }

    /// Whether the piece `t` (not empty) starts with the LF of a line end CR LF: only the
    /// console takes it, what counts at the start of a line stands behind it.
    pub(super) fn line_feed(&mut self, t: &[u8]) -> bool {
        let lf = self.after_cr && t[0] == b'\n';
        self.crlf |= lf;
        self.after_cr = t.last() == Some(&b'\r');
        lf
    }

    /// A line has started a protocol; `rest` is what came behind it. Without the LF of the
    /// line's end, where the station sends CR LF: from any other station it belongs to the
    /// data (a file may start with it).
    pub(super) fn protocol_data<'a>(&mut self, rest: &'a [u8]) -> &'a [u8] {
        self.after_cr = false;
        self.lf_due = self.crlf && rest.is_empty();
        if self.crlf { rest.strip_prefix(b"\n").unwrap_or(rest) } else { rest }
    }

    /// Data for the running protocol, without the LF still due ([`Self::protocol_data`]).
    pub(super) fn without_due_line_feed<'a>(&mut self, data: &'a [u8]) -> &'a [u8] {
        if data.is_empty() || !std::mem::take(&mut self.lf_due) {
            return data;
        }
        data.strip_prefix(b"\n").unwrap_or(data)
    }

    /// Looks for the other station's SID at the start of the received text, also over several
    /// pieces. `t` (not empty) is the piece; with `hide` the SID is taken out of it, and an
    /// invalid one put back. Returns a valid SID once it is complete.
    pub(super) fn scan_sid(&mut self, t: &mut Vec<u8>, hide: bool) -> Option<Sid> {
        if self.sid_received {
            return None;
        }
        if self.line.is_empty() && t[0] == b'{' {
            self.in_sid = true;
        }
        if !self.in_sid {
            return None;
        }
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
            self.sid.extend_from_slice(t);
            if hide {
                t.clear();
            }
            // too long for a SID: the text is shown below
            if self.sid.len() > MAX_SID_LENGTH {
                self.in_sid = false;
            }
        }
        if self.in_sid || self.sid.is_empty() {
            return None;
        }
        let sid = std::mem::take(&mut self.sid);
        if valid_sid(&sid) {
            self.sid_received = true;
            // "{NAME-VERSION-FEATURES}"
            let inner = &sid[1..sid.len() - 1];
            let p = inner.iter().rposition(|&b| b == b'-');
            return Some(Sid {
                didadit: p.is_some_and(|p| inner[p + 1..].contains(&b'D')),
                paxon: inner.starts_with(b"Paxon-"),
            });
        }
        if hide {
            let mut s = sid;
            s.extend_from_slice(t);
            *t = s;
        }
        None
    }

    /// Adds received text to the line; `utf8_known`: the station is known to write UTF-8.
    pub(super) fn push(&mut self, t: &[u8], utf8_known: bool) -> Piece {
        self.line.extend_from_slice(t);
        let utf8 = !utf8_known && text::has_utf8(&self.line);
        let n = self.line.len();
        if n > MAX_TEXT_LINE_LENGTH && self.line[n - 1] != b'\r' {
            self.line.drain(..n - MAX_TEXT_LINE_LENGTH);
        }
        let line = (self.line.last() == Some(&b'\r')).then(|| std::mem::take(&mut self.line));
        Piece { utf8, line }
    }

    /// A complete line has been handled.
    pub(super) fn line_done(&mut self) {
        self.ctext = self.ctext.saturating_sub(1);
    }

    /// A line in which a DieBox login may come (counted).
    pub(super) fn diebox_line(&mut self) -> bool {
        let b = self.diebox_login_lines < MAX_DIEBOX_LOGIN_LINES;
        if b {
            self.diebox_login_lines += 1;
        }
        b
    }

    /// The DieBox login is done.
    pub(super) fn diebox_done(&mut self) {
        self.diebox_login_lines = MAX_DIEBOX_LOGIN_LINES;
    }

    /// The password a prompt asks for: the user's in the connect text, else the sysop's.
    pub(super) fn password_kind(&self) -> PasswordKind {
        if self.ctext == 0 { PasswordKind::Sysop } else { PasswordKind::User }
    }

    /// Counts a received line for the password prompt and "*** connected to"; whether a
    /// password prompt counts in it.
    pub(super) fn count_line(&mut self) -> bool {
        let prompt = self.password_lines > 0;
        self.password_lines = self.password_lines.saturating_sub(1);
        self.connect_lines = self.connect_lines.saturating_sub(1);
        self.compression_lines = self.compression_lines.saturating_sub(1);
        prompt
    }

    /// A password prompt counts in the line being received, which has no CR yet.
    fn prompt_counts(&self) -> bool {
        self.password_lines > 0
    }

    /// A password prompt has been answered: none counts until the next own command.
    pub(super) fn prompt_answered(&mut self) {
        self.password_lines = 0;
    }

    /// The connect text is still coming.
    pub(super) fn in_ctext(&self) -> bool {
        self.ctext != 0
    }

    /// The connect text is over.
    pub(super) fn ctext_done(&mut self) {
        self.ctext = 0;
    }

    /// A "*** connected to" counts: shortly after an own line.
    pub(super) fn connect_counts(&self) -> bool {
        self.connect_lines > 0
    }

    /// The other station may answer an own `//COMP`.
    pub(super) fn compression_counts(&self) -> bool {
        self.compression_lines > 0
    }

    /// A line with CR leaves the send queue. After an own password command (`user`) a prompt is
    /// looked for in the answer; after any own line, "*** connected to". A line the program
    /// sends by itself (password answers, answers to remote commands, the SID) does neither.
    pub(super) fn sent_line(&mut self, s: &[u8], user: bool) {
        // What the other station sent before without CR (a node's prompt "=>") ends here, as
        // on the console: the answer starts a line of its own. Else a password prompt right
        // behind it ("=>OE9XFR>  6 69 71 52 65", RMNC/FlexNet sends no CR first) is not seen.
        self.line.clear();
        if !user {
            return;
        }
        if is_password_command(s) && self.password_lines < MAX_PASSWORD_LINES_COMMAND {
            self.password_lines = MAX_PASSWORD_LINES_COMMAND;
        }
        self.connect_lines = MAX_CONNECT_LINES;
        if s.split_inclusive(|&b| b == b'\r').any(|l| comp::Switch::read(l).is_some()) {
            self.compression_lines = MAX_COMPRESSION_LINES;
        }
    }
}

impl Connection {
    /// Resets the standard text processing.
    pub(super) fn init_standard(&mut self, cx: &mut Ctx) {
        self.text.reset();
        self.set_station_type_from_db(cx);
    }

    pub(super) fn set_station_type_from_db(&mut self, cx: &mut Ctx) {
        self.look_up_station_type(cx);
        if let Some(t) = self.db_type {
            self.last_station_type = self.station_type;
            self.station_type = t;
            self.report(&mut cx.out);
        }
    }

    /// Remembers the type the station database names for the station (None: automatic), for
    /// [`Self::stations_changed`] to see a change of it.
    pub(super) fn look_up_station_type(&mut self, cx: &Ctx) {
        self.db_type = cx.ext.station_type(&self.call).filter(|t| *t != StationType::Unknown);
        self.recognized_type = None;
    }

    /// The station database has changed: another type set for the station counts at once, also
    /// in place of one recognized. Back on automatic, the type is the one recognized before,
    /// if it was set during this connection, else it stays until the next connect.
    pub fn stations_changed(&mut self, cx: &mut Ctx) {
        let (before, recognized) = (self.db_type, self.recognized_type);
        self.look_up_station_type(cx);
        self.recognized_type = recognized;
        if self.db_type == before {
            return;
        }
        let to = match self.db_type {
            Some(t) => {
                if before.is_none() {
                    self.recognized_type = Some(self.station_type);
                }
                t
            }
            // (else the station itself has changed it since, into a convers for example)
            None => match self.recognized_type.take() {
                Some(t) if before == Some(self.station_type) => t,
                _ => return,
            },
        };
        if to != self.station_type {
            self.last_station_type = self.station_type;
            self.station_type = to;
            self.text.bpq_chat = false;
            self.report(&mut cx.out);
        }
    }

    pub(super) fn send_own_response(&mut self, text: &[u8], cx: &mut Ctx) {
        self.send_text_data(text, SendOpts::PLAIN, cx);
    }

    /// Sends the program's SID.
    pub(super) fn send_sid(&mut self, cx: &mut Ctx) {
        let caps = cx.ext.sid_capabilities();
        let sid = own_sid(&cx.settings.version, &caps, cx.ext.known_station(&self.call));
        let mut b = sid.into_bytes();
        b.push(b'\r');
        let opts = if cx.settings.hide_sent_sid { SendOpts::HIDDEN } else { SendOpts::PLAIN };
        self.send_text_data(&b, opts, cx);
    }

    // ---------------------------------------------------------------------------------------
    // Receiving

    /// Data from the link.
    pub fn receive(&mut self, data: &[u8], cx: &mut Ctx) {
        let data = self.compression.received(data);
        self.receive_unpacked(&data, cx);
    }

    /// The data of a frame, or its rest, for the protocol that runs or as text.
    fn receive_unpacked(&mut self, data: &[u8], cx: &mut Ctx) {
        if self.protocol.is_some() {
            let data = self.text.without_due_line_feed(data);
            if data.is_empty() {
                return;
            }
            let f = self.with_protocol(cx, |p, io| p.receive(data, io));
            self.protocol_done(f, cx);
            return;
        }
        self.receive_text(data, cx);
    }

    /// Received data in text mode.
    pub(super) fn receive_text(&mut self, data: &[u8], cx: &mut Ctx) {
        if let Some(before) = data.strip_suffix(YAPP_START)
            && before.iter().all(|b| matches!(b, b'\r' | b'\n'))
        {
            if !before.is_empty() {
                // the end of the line before; what it starts goes on with the rest
                self.receive_text(before, cx);
                return self.receive_unpacked(YAPP_START, cx);
            }
            if self.takes_files()
                && let Some(p) = cx.ext.start_protocol(YAPP_START, &self.info())
            {
                self.protocol = Some(p);
                cx.out.event(Event::CanCancel { channel: self.channel, can: true });
                let f = self.with_protocol(cx, |p, io| p.receive(YAPP_START, io));
                self.protocol_done(f, cx);
                return;
            }
        }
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
                rest.extend_from_slice(self.text.protocol_data(&data[pos..]));
                let f = self.with_protocol(cx, |p, io| p.receive(&rest, io));
                self.protocol_done(f, cx);
                break;
            }
        }
        cx.out.received_all();
        self.report(&mut cx.out);
        // files a remote command has queued (//read) once the text is handled
        self.start_waiting(cx);
    }

    /// Whether the other station may start a transfer (in convers others write).
    fn takes_files(&self) -> bool {
        matches!(
            self.station_type,
            StationType::Unknown | StationType::Digi | StationType::Box | StationType::Terminal
        )
    }

    /// One piece of received data; returns the line if it started a protocol.
    pub(super) fn receive_piece(&mut self, mut t: Vec<u8>, cx: &mut Ctx) -> Option<Vec<u8>> {
        if t.is_empty() {
            return None;
        }
        if self.text.line_feed(&t) {
            cx.out.received(b"\n", self.writer());
            t.remove(0);
            if t.is_empty() {
                return None;
            }
        }
        let hide = cx.settings.hide_received_sid;
        let mut shown = false;
        if let Some(sid) = self.text.scan_sid(&mut t, hide) {
            if !hide {
                cx.out.received(&t, self.writer());
                // what stands behind it is not shown again
                self.text.line.clear();
                t.drain(..=t.iter().position(|&b| b == b'}').expect("the end of the SID"));
            }
            self.paxon = sid.paxon;
            if sid.didadit {
                self.bin_mode = Some(crate::api::BinaryProtocol::Didadit);
            }
            // the CR behind it ends its line, anything else is text
            if t.trim_ascii().is_empty() {
                t.clear();
            }
            shown = !hide;
            if cx.settings.send_sid && self.outgoing {
                self.send_sid(cx);
            }
        }
        let piece = self.text.push(&t, self.utf8);
        // a station that writes UTF-8 gets UTF-8
        if piece.utf8 {
            self.utf8 = true;
        }
        if !shown {
            cx.out.received(&t, self.writer());
        }
        let Some(line) = piece.line else {
            // a node's prompt comes without CR
            if self.text.line.trim_ascii() == b"=>" {
                let prompt = self.text.line.clone();
                if !self.back_from_convers(&prompt) {
                    self.back_from_mailbox();
                }
            }
            // and so may the login of Winlink; it is not answered again when the CR comes
            if self.outgoing
                && self.text.prompt_counts()
                && self.station_type != StationType::Convers
                && let Some(login) = parse_winlink_login(&self.text.line)
            {
                self.answer_prompt(&login, self.text.password_kind(), cx);
            }
            return None;
        };
        let started = self.line_complete(&line, cx);
        self.text.line_done();
        if started { Some(line) } else { None }
    }

    /// Answers a password prompt with the password stored for the station.
    fn answer_prompt(&mut self, prompt: &PasswordPrompt, kind: PasswordKind, cx: &mut Ctx) {
        self.text.prompt_answered();
        match cx.ext.password(prompt, kind, &self.info()) {
            Ok(Some(r)) => {
                let mut r = text::encode(&r);
                r.push(b'\r');
                self.send_own_response(&r, cx);
            }
            Ok(None) => {}
            // a status line of the program
            Err(e) => {
                let t = cx.ext.say(&Say::Password(e));
                cx.out.prompt(&t);
            }
        }
    }

    /// A complete line (ending in CR) from the other station; true if it started a protocol.
    pub(super) fn line_complete(&mut self, line: &[u8], cx: &mut Ctx) -> bool {
        self.with_watcher(cx, |w, io| w.line(line, io));
        // DieBox login, only on own connections
        if self.outgoing && self.text.diebox_line() {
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
                self.text.diebox_done();
            }
        }
        let kind = self.text.password_kind();
        // Password prompts only on own connections, shortly after the connect or an own line,
        // never in convers.
        let own_switch = self.text.compression_counts();
        let counts = self.text.count_line();
        let b = self.outgoing && counts && self.station_type != StationType::Convers;
        let prompt = if b { parse_password_prompt(line, &self.call) } else { None };
        if let Some(prompt) = prompt {
            self.answer_prompt(&prompt, kind, cx);
            if self.text.in_ctext() {
                if self.station_type == StationType::Unknown {
                    self.last_station_type = StationType::Unknown;
                    self.station_type = StationType::Box;
                }
                self.text.ctext_done();
            }
        } else if self.text.in_ctext() && !self.outgoing {
            // A caller writes sentences ("read in the mailbox?", "nice convers yesterday"),
            // no connect text: a terminal, unless the station database names its type.
            if !line.trim_ascii().is_empty() {
                if self.station_type == StationType::Unknown {
                    self.last_station_type = StationType::Unknown;
                    self.station_type = StationType::Terminal;
                }
                self.text.ctext_done();
            }
        } else if self.text.in_ctext() {
            let u = text::decode(line.strip_suffix(b"\r").unwrap_or(line)).trim().to_lowercase();
            if !u.is_empty() {
                if self.station_type == StationType::Unknown {
                    let hit = CTEXT_KEYS
                        .iter()
                        .filter_map(|(k, t)| u.find(&k.to_lowercase()).map(|p| (p, *t)))
                        .min_by_key(|(p, _)| *p)
                        .map(|(_, t)| t);
                    // a node lists its commands behind its prompt ("BBS CHAT ...")
                    let hit = if is_node_prompt(line) { Some(StationType::Digi) } else { hit };
                    if let Some(t) = hit {
                        self.last_station_type = self.station_type;
                        self.station_type = t;
                        self.text.ctext_done();
                    }
                } else {
                    self.text.ctext_done();
                }
            }
        } else if self.station_type == StationType::Unknown {
            self.last_station_type = self.station_type;
            self.station_type = StationType::Terminal;
        }

        let partner = self.station_type;
        if self.writer() == Writer::Convers
            && let Some(colon) = writes_colon(text::decode(line).trim_end())
        {
            self.text.convers_colon = colon;
        }
        let terminal = matches!(partner, StationType::Unknown | StationType::Terminal);
        let not_convers = self.takes_files();
        if terminal
            && self.remote_possible
            && self.with_remote(cx, |r, io| r.check_login(line, io)) == Some(true)
        {
            // the answer to a //sys challenge
        } else if let Some(switch) = comp::Switch::read(line)
            && (own_switch || terminal && self.remote_possible)
        {
            self.compression_line(switch, own_switch, cx);
        } else if terminal
            && line.len() >= 3
            && starts_with(line, b"//")
            && line[2] != b'/'
            && line[2] != b' '
        {
            if self.remote_possible {
                self.with_remote(cx, |r, io| r.command(line, io));
            } else {
                let t = cx.ext.say(&Say::NoRemote);
                cx.out.prompt(&t);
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
        ) && (starts_with(line, b"conversd @ ")
            || starts_with(line, b"kaconversd @ ")
            || (line.len() >= STARTING_CONVERS.len()
                && line[..STARTING_CONVERS.len()].eq_ignore_ascii_case(STARTING_CONVERS)))
        {
            self.last_station_type = self.station_type;
            self.station_type = StationType::Convers;
            self.text.bpq_chat = false;
            self.text.convers_colon = true;
        } else if self.back_from_convers(line) {
            // the node's prompt after its convers
        } else if self.mailbox_of_node(line) {
            // into the mailbox or the chat of a node or back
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
                cx.out.event(Event::BoxListLine { channel: self.channel.into() });
            }
            self.connected_to(line, cx);
        }
        false
    }

    /// The other station has switched the compression or asks for it. `answer`: to an own
    /// `//COMP`, which needs no permission; the line asked for may come back as an echo.
    fn compression_line(&mut self, switch: comp::Switch, answer: bool, cx: &mut Ctx) {
        let (on, asked) = match switch {
            comp::Switch::Done(on) => (on, false),
            comp::Switch::Ask(_) if answer => return,
            comp::Switch::Ask(on) => (on, true),
        };
        let allowed = !on
            || self.can_compress()
                && (answer || self.with_remote(cx, |r, io| r.compression(io)) == Some(true));
        if asked || !allowed {
            // the own line switches behind itself
            let line: &[u8] = if on && allowed { b"//COMP 1\r" } else { b"//COMP 0\r" };
            self.send_own_response(line, cx);
        } else {
            self.set_compression(on, cx);
        }
    }

    /// The prompt of a node ("=>", with or without CR) while in the convers it started: back to
    /// the node. Whether it was one.
    pub(super) fn back_from_convers(&mut self, text: &[u8]) -> bool {
        let back = self.station_type == StationType::Convers
            && self.last_station_type == StationType::Digi
            && !self.in_bpq_chat()
            && text.trim_ascii() == b"=>";
        if back {
            self.station_type = StationType::Digi;
            self.last_station_type = StationType::Convers;
        }
        back
    }

    /// The prompt of a node ("=>", without CR: none that stands in a message) while in the mailbox
    /// it has brought the user to ([`Self::mailbox_of_node`]).
    fn back_from_mailbox(&mut self) {
        if self.station_type == StationType::Box && self.last_station_type == StationType::Digi {
            self.station_type = StationType::Digi;
            self.last_station_type = StationType::Box;
        }
    }

    /// Who writes the received lines, for their colours.
    fn writer(&self) -> Writer {
        match self.station_type {
            StationType::Convers if self.text.bpq_chat => Writer::BpqChat,
            StationType::Convers => Writer::Convers,
            _ => Writer::Station,
        }
    }

    /// In the chat of BPQ32 or LinBPQ (BPQChatServer).
    pub(super) fn in_bpq_chat(&self) -> bool {
        self.writer() == Writer::BpqChat
    }

    /// The mailbox and the chat of a node that have no call of their own on the way
    /// ("Connected to BBS"): the SID of the mailbox ("[BPQ-6.0.24.1-IHJM$]") makes the node a
    /// mailbox, that of the chat ("[BPQChatServer-6.0.25.11]", also on a direct connect) a
    /// convers, "Returned to Node ..." a node again. That of PaxNet greets with "CALL Mailbox  Logins:
    /// 1". Whether the line did.
    fn mailbox_of_node(&mut self, line: &[u8]) -> bool {
        let line = line.trim_ascii_end();
        let chat = self.in_bpq_chat();
        let to = match self.station_type {
            _ if starts_with(line, BPQ_CHAT) && line.ends_with(b"]") => {
                self.text.bpq_chat = true;
                // (the station database may have named it a convers)
                if self.station_type == StationType::Convers {
                    return true;
                }
                StationType::Convers
            }
            StationType::Digi
                if (starts_with(line, b"[BPQ-") || starts_with(line, b"[FBB-"))
                    && line.ends_with(b"]") =>
            {
                StationType::Box
            }
            StationType::Digi if is_paxnet_mailbox(line) => StationType::Box,
            StationType::Box if starts_with(line, RETURNED) => StationType::Digi,
            StationType::Convers if chat && starts_with(line, RETURNED) => StationType::Digi,
            _ => return false,
        };
        self.last_station_type = self.station_type;
        self.station_type = to;
        true
    }

    /// "*** connected to CALL" from a digipeater: the path goes on;
    /// "*** reconnected to CALL": back to a station on the way.
    pub(super) fn connected_to(&mut self, line: &[u8], cx: &mut Ctx) {
        let mut t = line.to_ascii_uppercase();
        if t.last() == Some(&b'\r') {
            t.pop();
        }
        if t.len() <= 1 || t[0] == b' ' {
            return;
        }
        let (i, rest, reconnect) = if let Some(i) = find(&t, b" CONNECTED TO ") {
            (i, t[i + 14..].to_vec(), false)
        } else if let Some(i) = find(&t, b" RECONNECTED TO ") {
            (i, t[i + 16..].to_vec(), true)
        } else {
            return;
        };
        // Before it only "***" or the prompt of a node ("DB0XYZ:FFM}"), no words: a help text
        // has "users connected to this node".
        let before = t[..i].trim_ascii();
        if !(before.ends_with(b"***") || !before.contains(&b' ')) {
            return;
        }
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
                self.look_up_station_type(cx);
                self.text.path_went_back();
            } else {
                return;
            }
        } else if self.text.connect_counts() && self.infobox_connect(&call) {
            // Only shortly after an own line: else the other station could send
            // "*** connected to <call>" unasked and get the password answers meant for <call>.
            // Any own line, not only a connect command (Paxon 3.11): nodes connect with
            // shortcuts too ("mail", "box").
            self.text.path_went_on();
            self.set_station_type_from_db(cx);
        } else {
            return;
        }
        // the new call, then the sound of the new station
        self.report(&mut cx.out);
        cx.out.event(Event::PathChanged { channel: self.channel, reconnect });
    }

    pub(super) fn infobox_connect(&mut self, call: &str) -> bool {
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
        // the next station writes as it does, and takes the binary protocol it does
        self.utf8 = false;
        self.bin_mode = None;
        self.paxon = false;
        self.compression = Compression::default();
        true
    }

    /// Back to the station `call` of the path. Nodes name it with or without the SSID the
    /// path has ("reconnected to OE9XVF" for OE9XVF-8): the exact call first, else the last
    /// station with the same call without SSID. The path keeps the call it has.
    pub(super) fn infobox_reconnect(&mut self, call: &str) -> bool {
        let exact = self.history.iter().rposition(|h| h == call);
        let base = || self.history.iter().rposition(|h| strip_ssid(h) == strip_ssid(call));
        let Some(n) = exact.or_else(base) else {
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
        self.bin_mode = None;
        self.paxon = false;
        self.compression = Compression::default();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sid_over_two_pieces_is_taken_out() {
        let mut s = TextSession::new();
        let mut t = b"{Paxon-3.7-".to_vec();
        assert_eq!(s.scan_sid(&mut t, true), None);
        assert!(t.is_empty());
        let mut t = b"DH}\rHallo\r".to_vec();
        assert_eq!(s.scan_sid(&mut t, true), Some(Sid { didadit: true, paxon: true }));
        assert_eq!(t, b"\rHallo\r");
        // only one SID per connection
        let mut t = b"{FBB-7.0-ABFHM$}".to_vec();
        assert_eq!(s.scan_sid(&mut t, true), None);
    }

    #[test]
    fn the_line_feed_of_a_line_that_starts_a_protocol() {
        // a station that sends CR alone: a LF is the first byte of the file
        let mut s = TextSession::new();
        assert!(!s.line_feed(b"Hallo\r"));
        assert!(!s.line_feed(b"#BIN#3\r"));
        assert_eq!(s.protocol_data(b"\nab"), b"\nab");
        assert_eq!(s.without_due_line_feed(b"\nab"), b"\nab");
        // one that has sent CR LF before: the LF ends the line, also in the next packet
        assert!(!s.line_feed(b"Hallo\r"));
        assert!(s.line_feed(b"\n#BIN#3\r"));
        assert_eq!(s.protocol_data(b"\n\nab"), b"\nab");
        assert_eq!(s.without_due_line_feed(b"\nab"), b"\nab");
        assert_eq!(s.protocol_data(b""), b"");
        assert_eq!(s.without_due_line_feed(b"\n\nab"), b"\nab");
        assert_eq!(s.without_due_line_feed(b"\nab"), b"\nab");
    }

    #[test]
    fn an_invalid_sid_is_put_back() {
        let mut s = TextSession::new();
        let mut t = b"{kein SID}\r".to_vec();
        assert_eq!(s.scan_sid(&mut t, true), None);
        assert_eq!(t, b"{kein SID}\r");
        let mut t = b"{FBB-7.0-ABFHM$}".to_vec();
        assert_eq!(s.scan_sid(&mut t, false), Some(Sid { didadit: false, paxon: false }));
        assert_eq!(t, b"{FBB-7.0-ABFHM$}");
    }

    #[test]
    fn lines_are_put_together_and_cut() {
        let mut s = TextSession::new();
        assert_eq!(s.push(b"ab", false), Piece { utf8: false, line: None });
        assert_eq!(s.push(b"c\r", false), Piece { utf8: false, line: Some(b"abc\r".to_vec()) });
        assert!(s.push("ü".as_bytes(), false).utf8);
        assert!(!s.push(b"x", true).utf8);
        s.push(&[b'a'; MAX_TEXT_LINE_LENGTH + 10], true);
        assert_eq!(s.line.len(), MAX_TEXT_LINE_LENGTH);
    }

    #[test]
    fn own_lines_open_the_windows_for_prompts_and_connects() {
        let mut s = TextSession::new();
        // after the connect: prompts count, "connected to" does not
        assert!(!s.connect_counts());
        for _ in 0..MAX_PASSWORD_LINES_LOGIN {
            assert!(s.count_line());
        }
        assert!(!s.count_line());
        // a password answer of the program opens nothing
        s.sent_line(b"geheim\r", false);
        assert!(!s.connect_counts());
        assert!(!s.count_line());
        // an own SYS: prompts for three lines, "connected to" for 25
        s.sent_line(b"sys\r", true);
        assert!(s.connect_counts());
        assert_eq!((0..5).filter(|_| s.count_line()).count(), 3);
        s.prompt_answered();
        assert!(!s.count_line());
    }

    #[test]
    fn the_connect_text_decides_the_password_and_ends() {
        let mut s = TextSession::new();
        assert_eq!(s.password_kind(), PasswordKind::User);
        for _ in 0..MAX_CTEXT_LINES + 2 {
            s.line_done();
        }
        assert!(!s.in_ctext());
        assert_eq!(s.password_kind(), PasswordKind::Sysop);
        s.path_went_on();
        assert!(s.in_ctext());
        assert_eq!((0..6).filter(|_| s.diebox_line()).count(), 4);
        s.path_went_on();
        assert!(s.diebox_line());
        s.diebox_done();
        assert!(!s.diebox_line());
    }
}
