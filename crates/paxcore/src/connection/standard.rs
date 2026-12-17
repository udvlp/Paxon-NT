//! The standard processing of text on a connection (Delphi's `ConnectionStandardU.pas`): the
//! received lines, the SID, the station type from the connect text, password prompts and
//! DieBox logins, "connected to" through digipeaters, and the lines that start a transfer.

use super::*;

pub(super) const MAX_DIEBOX_LOGIN_LINES: i32 = 4;
/// Longest unfinished line kept: the other station decides when a CR comes.
pub(super) const MAX_TEXT_LINE_LENGTH: usize = 8192;
pub(super) const MAX_SID_LENGTH: usize = 78;
pub(super) const MAX_CTEXT_LINES: u32 = 3;
/// Received lines after the connect in which a password prompt counts.
pub(super) const MAX_PASSWORD_LINES_LOGIN: i32 = 20;
/// Received lines after an own password command (e.g. SYS).
pub(super) const MAX_PASSWORD_LINES_COMMAND: i32 = 3;
/// Received lines after an own line in which "*** connected to" counts (a connect command or
/// a shortcut of a node such as "mail").
pub(super) const MAX_CONNECT_LINES: i32 = 25;
/// Own commands after which the answer may hold a password prompt.
pub(super) const PASSWORD_COMMANDS: [&str; 7] =
    ["SYS", "SYSOP", "PRIV", "PW", "PASSWORD", "PASSWD", "//SYS"];

/// Words of a connect text and the station type they mean.
pub(super) const CTEXT_KEYS: [(&str, StationType); 39] = [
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
pub(super) const PROTOCOL_TRIGGERS: [&[u8]; 5] =
    [b"#BIN#", b"#DIDADIT#", b" go_7+. ", b" go_text. ", b" go_info. "];

/// The call without SSID.
pub(super) fn strip_ssid(call: &str) -> &str {
    call.split('-').next().unwrap_or(call)
}

pub(super) fn starts_with(s: &[u8], p: &[u8]) -> bool {
    s.len() >= p.len() && &s[..p.len()] == p
}

pub(super) fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Whether a line of `text` starts with a password command.
pub(super) fn is_password_command(text: &[u8]) -> bool {
    text.split(|&b| b == b'\r' || b == b'\n').any(|line| {
        let w = String::from_utf8_lossy(line).trim().to_ascii_uppercase();
        PASSWORD_COMMANDS.contains(&w.split(' ').next().unwrap_or(""))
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

impl Connection {
    /// Resets the standard text processing.
    pub(super) fn init_standard(&mut self, cx: &mut Ctx) {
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

    pub(super) fn set_station_type_from_db(&mut self, cx: &mut Ctx) {
        if let Some(t) = cx.ext.station_type(&self.call)
            && t != StationType::Unknown
        {
            self.last_station_type = self.station_type;
            self.station_type = t;
            self.report(&mut cx.out);
        }
    }

    pub(super) fn send_own_response(&mut self, text: &[u8], cx: &mut Ctx) {
        self.own_responses.push(text.to_vec());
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
        if self.protocol.is_some() {
            let f = self.with_protocol(cx, |p, io| p.receive(data, io));
            self.protocol_done(f, cx);
            return;
        }
        self.receive_text(data, cx);
    }

    /// Received data in text mode.
    pub(super) fn receive_text(&mut self, data: &[u8], cx: &mut Ctx) {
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
    pub(super) fn receive_piece(&mut self, mut t: Vec<u8>, cx: &mut Ctx) -> Option<Vec<u8>> {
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
    pub(super) fn line_complete(&mut self, line: &[u8], cx: &mut Ctx) -> bool {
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
    pub(super) fn connected_to(&mut self, line: &[u8], cx: &mut Ctx) {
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
        // the next station writes as it does
        self.utf8 = false;
        true
    }

    pub(super) fn infobox_reconnect(&mut self, call: &str) -> bool {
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
