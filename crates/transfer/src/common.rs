//! What all transfer modules share: the output of a step, the context of the connection, the
//! end of a transfer, progress and the effective baud rate, and small helpers for numbers,
//! lines and `name=value` lists on the wire.

use std::path::{Path, PathBuf};
use std::time::Instant;

/// Longest packet Paxon hands to the link.
pub const PACK_LEN: usize = 256;

/// Prefix of the status lines Paxon sends to a terminal.
pub const REMOTE_PROMPT: &str = "<Paxon>: ";

/// The connection a transfer runs on.
#[derive(Clone, Debug)]
pub struct Context {
    /// Callsign of the remote station (names Didadit partial files).
    pub call: String,
    /// The remote station is a terminal or unknown: status texts
    /// go to it, and AutoBin text during sending is marked with `SP\-`.
    pub remote_terminal: bool,
    /// Folder for incomplete files (`Incomplete Files\`).
    pub incomplete_dir: PathBuf,
    /// Folder for received files (`Folders.Reception`).
    pub reception_dir: PathBuf,
    /// FRACK of the link in seconds, sets the averaging window of the effective baud rate.
    pub frack: u32,
}

/// Sound events of a transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Start,
    Success,
    Cancel,
    Error,
}

/// One thing the connection has to do, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// One packet straight to the link, at most [`PACK_LEN`] bytes.
    Send(Vec<u8>),
    /// Text: split into packets of [`PACK_LEN`], echoed in the console
    /// if `echo` and local echo is on. Control characters (`^X`) are already expanded.
    SendText {
        text: Vec<u8>,
        echo: bool,
    },
    /// Echo of sent text in the console.
    ShowSent(Vec<u8>),
    /// Received text for the console.
    ShowReceived(Vec<u8>),
    /// Status line in the console. Lines are separated by CR.
    Prompt(String),
    /// Transfer progress, in bytes or lines.
    Progress {
        done: u64,
        total: u64,
    },
    /// Effective baud rate for the status bar; 0 at the end.
    Baudrate(u32),
    Sound(Sound),
    /// A received file was stored here.
    Saved(PathBuf),
}

/// Why a transfer ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// Complete (e_finish).
    Finished,
    /// Cancelled by the user (e_cancel).
    Cancelled,
    /// Aborted by the remote station or an error (e_abort).
    Aborted,
    /// The connection went away (e_threadterminated).
    Disconnected,
}

/// The end of a transfer. Afterwards the connection is back in normal text mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub reason: EndReason,
    /// Received bytes after the end of the transfer that belong to the normal text stream
    /// (the rest of the packet that ended it).
    pub leftover: Vec<u8>,
}

/// Result of one step of a transfer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub actions: Vec<Action>,
    /// Set once, by the step that ended the transfer.
    pub end: Option<End>,
}

impl Output {
    pub(crate) fn push(&mut self, a: Action) {
        self.actions.push(a);
    }

    pub(crate) fn send(&mut self, packet: Vec<u8>) {
        self.actions.push(Action::Send(packet));
    }

    pub(crate) fn text(&mut self, text: &[u8], echo: bool) {
        if !text.is_empty() {
            self.actions.push(Action::SendText { text: text.to_vec(), echo });
        }
    }

    pub(crate) fn prompt(&mut self, s: impl Into<String>) {
        self.actions.push(Action::Prompt(s.into()));
    }

    /// The packets of all `Send` actions (for tests and simple callers).
    pub fn packets(&self) -> Vec<Vec<u8>> {
        self.actions
            .iter()
            .filter_map(|a| match a {
                Action::Send(p) => Some(p.clone()),
                Action::SendText { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

/// A running transfer. The connection feeds received packets and calls the other methods on
/// its events; each returns what to do. After an [`Output`] with `end` the transfer is over and
/// the connection drops it.
pub trait Transfer: Send {
    /// One received packet (I frame info field) for the transfer (e_receivedata).
    fn receive(&mut self, packet: &[u8], now: Instant) -> Output;
    /// The link can take data: the device queue is empty (e_sendingpossible). Only called while
    /// [`Transfer::wants_send_ready`] is true.
    fn send_ready(&mut self, now: Instant) -> Output;
    fn wants_send_ready(&self) -> bool;
    /// One entry of the user's send queue during the transfer (e_senddata). `None`: the
    /// transfer does not take text now; it stays queued until the transfer has ended.
    fn user_text(&mut self, text: &[u8]) -> Option<Output>;
    /// Timer: reports the effective baud rate once a second.
    fn poll(&mut self, now: Instant) -> Output;
    /// FRACK of the link as it is now (Status.Frack), for the window of the effective baud
    /// rate; 0: not known.
    fn set_frack(&mut self, _frack: u32) {}
    /// Whether the transfer has a file the status bar shows with its progress;
    /// GoText has none.
    fn shows_progress(&self) -> bool {
        true
    }
    /// The user cancels the transfer (CancelTransfer).
    fn cancel(&mut self) -> Output;
    /// The connection is gone (e_threadterminated): close files, keep resume data.
    fn disconnected(&mut self) -> Output;
    fn is_done(&self) -> bool;
    /// (done, total) of the transfer, in bytes, or lines for 7Plus.
    fn progress(&self) -> (u64, u64);
    /// The name of the file received once known, in code page
    /// 1252; empty while not known and for sending.
    fn file_name(&self) -> Vec<u8> {
        Vec::new()
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////

/// End handling shared by the modules: the first reason counts, the module's end handling runs
/// once.
#[derive(Debug, Default)]
pub(crate) struct Finishing {
    why: Option<EndReason>,
    terminated: bool,
}

impl Finishing {
    pub fn set(&mut self, why: EndReason) {
        if self.why.is_none() {
            self.why = Some(why);
        }
    }

    pub fn is_set(&self) -> bool {
        self.why.is_some()
    }

    /// The reason to terminate with, once.
    pub fn take(&mut self) -> Option<EndReason> {
        if self.terminated {
            return None;
        }
        let why = self.why?;
        self.terminated = true;
        Some(why)
    }

    pub fn done(&self) -> bool {
        self.terminated
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////

/// Progress of a file; reports in steps of 0.1 % as the status
/// line shows them.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    pub done: u64,
    pub total: u64,
    permille: Option<u64>,
}

impl Progress {
    pub fn set_total(&mut self, total: u64) {
        self.total = total;
        self.permille = None;
    }

    pub fn set(&mut self, done: u64, out: &mut Output) {
        self.done = done;
        let p = if self.total == 0 {
            0
        } else if done >= self.total {
            1000
        } else {
            ((done as f64 / self.total as f64) * 1000.0).round() as u64
        };
        if self.permille != Some(p) {
            self.permille = Some(p);
            out.push(Action::Progress { done, total: self.total });
        }
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////

/// Effective baud rate over a sliding window.
#[derive(Debug)]
pub struct RateMeter {
    bytes_per_sec: [u32; 300],
    total: u64,
    start: Option<Instant>,
    last_time: u64,
    window: Option<u64>,
    last_report: Option<u64>,
}

impl Default for RateMeter {
    fn default() -> Self {
        Self {
            bytes_per_sec: [0; 300],
            total: 0,
            start: None,
            last_time: 0,
            window: None,
            last_report: None,
        }
    }
}

impl RateMeter {
    /// Counts transferred bytes. The measurement starts after the first 14 * 256 bytes.
    pub fn transfer(&mut self, bytes: usize, now: Instant) {
        self.total += bytes as u64;
        match self.start {
            None => {
                if self.total > 14 * 256 {
                    self.start = Some(now);
                    self.last_time = 0;
                }
            }
            Some(start) => {
                let t = now.saturating_duration_since(start).as_secs();
                let n = self.bytes_per_sec.len() as u64;
                // A long gap clears the whole ring, not more.
                let from = (self.last_time + 1).max(t.saturating_sub(n - 1));
                for k in from..=t {
                    self.bytes_per_sec[(k % n) as usize] = 0;
                }
                let slot = &mut self.bytes_per_sec[(t % n) as usize];
                *slot = slot.saturating_add(bytes as u32);
                self.last_time = t;
            }
        }
    }

    /// Bits per second averaged over about 2.1 FRACK (20..299 s, growing by one second per
    /// call), or `None` before the first full second.
    pub fn rate(&mut self, now: Instant, frack: u32) -> Option<u32> {
        let start = self.start?;
        let t = now.saturating_duration_since(start).as_secs();
        if t == 0 {
            return None;
        }
        let mut cn = if frack > 0 { u64::from(frack) * 21 / 10 } else { 40 };
        cn = cn.max(20).min(t).min(299);
        let w = match self.window {
            Some(w) if cn > w => w + 1,
            _ => cn,
        };
        self.window = Some(w);
        let n = self.bytes_per_sec.len() as u64;
        let mut idx = t % n;
        let mut sum: u64 = 0;
        for _ in 0..w {
            sum += u64::from(self.bytes_per_sec[idx as usize]);
            idx = if idx > 0 { idx - 1 } else { n - 1 };
        }
        Some(((sum / w) * 8) as u32)
    }

    /// Once per second: the rate to show, if a new second has begun.
    pub(crate) fn poll(&mut self, now: Instant, frack: u32, out: &mut Output) {
        let Some(start) = self.start else { return };
        let t = now.saturating_duration_since(start).as_secs();
        if self.last_report == Some(t) {
            return;
        }
        self.last_report = Some(t);
        if let Some(r) = self.rate(now, frack) {
            out.push(Action::Baudrate(r));
        }
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////

/// A number: optional leading blanks, sign, decimal or `$` hex; anything else or overflow of
/// an i32 gives `def`.
pub fn str_to_int_def(s: &str, def: i32) -> i32 {
    let t = s.trim_start_matches([' ', '\t']);
    let (neg, t) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let v = if let Some(h) =
        t.strip_prefix('$').or_else(|| t.strip_prefix("0x")).or_else(|| t.strip_prefix("0X"))
    {
        if h.is_empty() || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return def;
        }
        match i64::from_str_radix(h, 16) {
            // Hex literals wrap into the i32 range.
            Ok(v) if v <= 0xFFFF_FFFF => v as u32 as i32 as i64,
            _ => return def,
        }
    } else {
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return def;
        }
        match t.parse::<i64>() {
            Ok(v) => v,
            Err(_) => return def,
        }
    };
    let v = if neg { -v } else { v };
    i32::try_from(v).unwrap_or(def)
}

/// Lines of a text, split at CR, LF or CR LF.
pub(crate) fn string_list(text: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut cur = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            b'\r' => {
                lines.push(std::mem::take(&mut cur));
                if text.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            b'\n' => lines.push(std::mem::take(&mut cur)),
            b => cur.push(b),
        }
        i += 1;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The value of the first line `name=...`, name compared without case.
pub(crate) fn list_value(lines: &[Vec<u8>], name: &str) -> String {
    for l in lines {
        if let Some(p) = l.iter().position(|&b| b == b'=')
            && l[..p].eq_ignore_ascii_case(name.as_bytes())
        {
            return ansi(&l[p + 1..]);
        }
    }
    String::new()
}

/// Items separated by commas or blanks, `"` quotes an item.
pub(crate) fn comma_text(s: &str) -> Vec<String> {
    let mut items = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    loop {
        while i < b.len() && b[i] <= b' ' {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let mut item = Vec::new();
        if b[i] == b'"' {
            i += 1;
            while i < b.len() {
                if b[i] == b'"' {
                    if b.get(i + 1) == Some(&b'"') {
                        item.push(b'"');
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                item.push(b[i]);
                i += 1;
            }
        } else {
            while i < b.len() && b[i] > b' ' && b[i] != b',' {
                item.push(b[i]);
                i += 1;
            }
        }
        items.push(String::from_utf8_lossy(&item).into_owned());
        while i < b.len() && b[i] <= b' ' {
            i += 1;
        }
        if i < b.len() && b[i] == b',' {
            i += 1;
        }
    }
    items
}

/// Windows-1252 bytes to text.
pub fn ansi(b: &[u8]) -> String {
    encoding_rs::WINDOWS_1252.decode_without_bom_handling(b).0.into_owned()
}

/// Text to Windows-1252 bytes; characters outside the code page become `?`.
pub fn to_ansi(s: &str) -> Vec<u8> {
    let (b, _, bad) = encoding_rs::WINDOWS_1252.encode(s);
    if !bad {
        return b.into_owned();
    }
    s.chars()
        .flat_map(|c| {
            let mut buf = [0u8; 4];
            let (e, _, bad) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buf));
            if bad { vec![b'?'] } else { e.into_owned() }
        })
        .collect()
}

/// Control characters in sent text: `^A`..`^Z` (and `^@`, `^[` ...) become the control
/// code, `^^` a single `^`, `^$hh` the byte with hex code hh.
pub fn expand_control_chars(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut n = 0;
    while n < text.len() {
        let c = text[n];
        if c == b'^' {
            let next = text.get(n + 1).copied().unwrap_or(0);
            if next == b'^' {
                out.push(b'^');
                n += 1;
            } else if next == b'$' {
                if n + 2 < text.len() {
                    let end = (n + 4).min(text.len());
                    let digits = std::str::from_utf8(&text[n + 1..end]).unwrap_or("");
                    let q = str_to_int_def(digits, -1);
                    if q >= 0 {
                        out.push(q as u8);
                        n += 3;
                    } else {
                        out.push(c);
                    }
                } else {
                    out.push(c);
                }
            } else {
                let up = next.to_ascii_uppercase();
                if (b'@'..=b'Z').contains(&up) {
                    out.push(up - 64);
                    n += 1;
                } else {
                    out.push(c);
                }
            }
        } else {
            out.push(c);
        }
        n += 1;
    }
    out
}

/// Text before and after a file, prepared: blanks at the start
/// removed, CR appended after a final printable character.
pub fn text_before(s: &[u8]) -> Vec<u8> {
    let start = s.iter().position(|&b| b > b' ').unwrap_or(s.len());
    let mut v = s[start..].to_vec();
    if v.last().is_some_and(|&b| b >= b' ') {
        v.push(b'\r');
    }
    v
}

/// As [`text_before`], but blanks and control characters at the end are removed.
pub fn text_after(s: &[u8]) -> Vec<u8> {
    let end = s.iter().rposition(|&b| b > b' ').map_or(0, |p| p + 1);
    let mut v = s[..end].to_vec();
    if v.last().is_some_and(|&b| b >= b' ') {
        v.push(b'\r');
    }
    v
}

/// The file name part of a name given by the remote station or a path of either OS.
pub(crate) fn extract_file_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&b| b == b'\\' || b == b'/' || b == b':') {
        Some(p) => &name[p + 1..],
        None => name,
    }
}

/// The name to send: plain name, characters invalid in Windows file names as `_`.
pub fn target_file_name(name: &[u8]) -> Vec<u8> {
    extract_file_name(name).iter().map(|&b| if invalid_name_char(b) { b'_' } else { b }).collect()
}

pub(crate) fn invalid_name_char(b: u8) -> bool {
    matches!(b, 0x00..=0x1F | 0x7F | 0x81..=0xA0 | 0xFF | b'<' | b'>' | b':' | b'"' | b'/' | b'\\' | b'|' | b'?' | b'*')
}

/// A file name from the remote station as a plain name for the reception
/// folder. Invalid characters become `_`, trailing dots and blanks go, an empty name becomes
/// `replacement`, long names are shortened (extension kept), device names get a `_` prefix.
pub fn receive_file_name(name: &[u8], replacement: &str, reception_dir: &Path) -> String {
    const MAX_PATH: usize = 260;
    let mut r: Vec<u8> = target_file_name(name);
    while r.last().is_some_and(|&b| b == b'.' || b == b' ') {
        r.pop();
    }
    let mut r = if r.is_empty() { replacement.as_bytes().to_vec() } else { r };
    let dir_len = reception_dir.as_os_str().len() + 1;
    let max_len = MAX_PATH.saturating_sub(1 + dir_len + 12).clamp(16, 200);
    if r.len() > max_len {
        let ext = match r.iter().rposition(|&b| b == b'.') {
            Some(p) if r.len() - p <= 16 => r[p..].to_vec(),
            _ => Vec::new(),
        };
        r.truncate(max_len - ext.len());
        while r.last().is_some_and(|&b| b == b'.' || b == b' ') {
            r.pop();
        }
        r.extend_from_slice(&ext);
    }
    let stem_end = r.iter().position(|&b| b == b'.').unwrap_or(r.len());
    let stem: Vec<u8> = r[..stem_end].to_ascii_uppercase();
    let stem = String::from_utf8_lossy(&stem).trim_end().to_string();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    let digit_sup = r.len() >= 4 && stem_end == 4 && matches!(r[3], 0xB2 | 0xB3 | 0xB9) && {
        let p = r[..3].to_ascii_uppercase();
        p == b"COM" || p == b"LPT"
    };
    let mut s = ansi(&r);
    if device || digit_sup {
        s.insert(0, '_');
    }
    s
}

/// The line end of text files the program writes: CR LF on Windows, LF elsewhere.
pub const LINE_END: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Moves the file of a failed reception to the recycle bin (the trash of the desktop), deletes
/// it where there is none. Errors are ignored.
/// The tests delete it.
pub fn recycle(path: &Path) {
    if !path.exists() {
        return;
    }
    #[cfg(not(test))]
    if trash::delete(path).is_ok() {
        return;
    }
    let _ = std::fs::remove_file(path);
}

/// The path itself if free, else `name (n).ext` with the first free n.
pub fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dir = path.parent().unwrap_or(Path::new(""));
    (1..).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|p| !p.exists()).expect("free name")
}

/// Moves `from` to a free name based on `to`.
pub(crate) fn move_unique(from: &Path, to: &Path) -> std::io::Result<PathBuf> {
    let mut last = None;
    for _ in 0..10 {
        let target = unique_path(to);
        if target.exists() {
            continue;
        }
        match std::fs::rename(from, &target) {
            Ok(()) => return Ok(target),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
            Err(e) => {
                // Across drives rename fails: copy (with the file date) and delete.
                if std::fs::copy(from, &target).is_ok() {
                    if let Ok(t) = std::fs::metadata(from).and_then(|m| m.modified())
                        && let Ok(f) = std::fs::OpenOptions::new().write(true).open(&target)
                    {
                        let _ = f.set_modified(t);
                    }
                    let _ = std::fs::remove_file(from);
                    return Ok(target);
                }
                return Err(e);
            }
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("no free file name")))
}

/// `name` with its extension replaced by `ext`.
pub(crate) fn change_ext(name: &str, ext: &str) -> String {
    let base = match name.rfind('.') {
        Some(p) if !name[p..].contains(['\\', '/', ':']) => &name[..p],
        _ => name,
    };
    format!("{base}{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn str_to_int() {
        assert_eq!(str_to_int_def("1750", 0), 1750);
        assert_eq!(str_to_int_def("  -12", 0), -12);
        assert_eq!(str_to_int_def("$1F", 0), 31);
        assert_eq!(str_to_int_def("12 ", 7), 7);
        assert_eq!(str_to_int_def("", 7), 7);
        assert_eq!(str_to_int_def("3000000000", -1), -1);
        assert_eq!(str_to_int_def("$FFFFFFFF", 0), -1);
    }

    #[test]
    fn string_list_values() {
        let l = string_list(b"FILENAME=a.txt\rsize=12\r\nMD5=X\n");
        assert_eq!(l.len(), 3);
        assert_eq!(list_value(&l, "SIZE"), "12");
        assert_eq!(list_value(&l, "filename"), "a.txt");
        assert_eq!(list_value(&l, "TIME"), "");
        assert_eq!(comma_text("CHAT,\"A B\" X"), vec!["CHAT", "A B", "X"]);
    }

    #[test]
    fn control_chars() {
        // "^$" and the next two characters are read as hex ("$0D").
        assert_eq!(expand_control_chars(b"a^Zb^^c^$0Dd^z"), b"a\x1Ab^c\rd\x1A");
        assert_eq!(expand_control_chars(b"^1"), b"^1");
    }

    #[test]
    fn texts_before_after() {
        assert_eq!(text_before(b"  hello"), b"hello\r");
        assert_eq!(text_after(b"/EX  \r\n"), b"/EX\r");
        assert_eq!(text_after(b""), b"");
    }

    #[test]
    fn receive_names() {
        let d = Path::new("/x");
        assert_eq!(receive_file_name(b"..\\..\\evil.exe", "e.bin", d), "evil.exe");
        assert_eq!(receive_file_name(b"a<b>.txt", "e.bin", d), "a_b_.txt");
        assert_eq!(receive_file_name(b"..", "e.bin", d), "e.bin");
        assert_eq!(receive_file_name(b"com1.txt", "e.bin", d), "_com1.txt");
        assert_eq!(receive_file_name(b"NUL", "e.bin", d), "_NUL");
        let long = vec![b'a'; 300];
        assert_eq!(receive_file_name(&long, "e.bin", d).len(), 200);
        assert_eq!(change_ext("x.tar.gz", ".7pl"), "x.tar.7pl");
        assert_eq!(change_ext("x", ".p01"), "x.p01");
    }
}
