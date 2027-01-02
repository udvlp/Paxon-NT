//! Remote commands: lines "//command parameters" from the connected station that Paxon answers
//! (help, info, dir, read, ...). Each command can be allowed or denied globally and per station.
//! `//del` needs the sysop login with `//sys` first: Paxon sends "MYCALL> \[challenge\]" with ten
//! random digits, the remote station answers with the MD5 sum (hex) of challenge and the sysop
//! password stored for it in the station database. The callsign of the remote station can be
//! faked, so it alone never allows deleting. The login counts only for the callsign that asked
//! for the challenge, and after [`MAX_FAILED_LOGINS`] wrong answers a connection gets no further
//! challenge. The scheme itself is weak against a listener: with challenge and answer on the air
//! the password can be searched offline, so it should be long and used for nothing else.
//!
//! Sans-I/O: `RemoteCommands::handle_line` takes one received line and returns what to do; the
//! connection, station database and remote folder come in through `RemoteContext`. The texts of
//! the answers are [`Say`]s, worded by the program ([`Wording`]) in the language it sends in.

pub mod fs;

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

use jiff::civil::DateTime;
use md5::{Digest, Md5};
use paxtypes::{BinaryProtocol, TextKind};

use fs::{DELIM, RemoteFs, display, find_remote_files, resolve, wildcard_match};
use locale::Locale;
use paxtypes::strip_ssid;
use pxtext::to_ansi;

/// Prefix of Paxon's own answers.
pub use pxtext::REMOTE_PROMPT;
/// Received lines after the `//sys` challenge in which the answer counts.
pub const LOGIN_ANSWER_LINES: u32 = 5;
/// Remote commands are ignored while more blocks than this wait for sending: a short command
/// can produce a long answer (help, dir), and the queues have no limit.
pub const MAX_QUEUED_FOR_REMOTE: usize = 100;
pub const LOGIN_CHALLENGE_DIGITS: usize = 10;
/// Wrong answers to `//sys` challenges after which a connection gets no further challenge.
pub const MAX_FAILED_LOGINS: u8 = 3;
/// Files of one connection that may wait in the send queue (each stays open until it is sent).
pub const MAX_QUEUED_FILES: usize = 50;
/// Commands of one connection answered within [`COMMAND_PERIOD`]: a station whose help text or
/// message holds lines like commands is not answered line by line.
pub const MAX_COMMANDS: usize = 20;
/// Of these, `//ring` sounds this often at most.
pub const MAX_RINGS: usize = 3;
/// In milliseconds.
pub const COMMAND_PERIOD: u32 = 60_000;
const MAX_NAME_LENGTH: usize = 30;
/// The stations `//mheard` lists.
const MAX_HEARD_LINES: usize = 10;

/// The built-in commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    Activity,
    Binmode,
    Cd,
    /// Compression: the connection switches it itself, here only its help.
    Comp,
    CStatus,
    Delete,
    Dir,
    Disconnect,
    Echo,
    Help,
    Info,
    Mheard,
    Name,
    News,
    Quit,
    Read,
    Ring,
    Rtt,
    Sid,
    Sys,
    Time,
    Uptime,
    Version,
}

/// A registered command: its name, how many characters must be typed at least, and whether it
/// is allowed when the settings have no value for it yet.
#[derive(Clone, Copy, Debug)]
pub struct CommandDef {
    pub command: Command,
    pub name: &'static str,
    pub min_chars: usize,
    pub default_enabled: bool,
}

const fn def(
    command: Command,
    name: &'static str,
    min_chars: usize,
    default_enabled: bool,
) -> CommandDef {
    CommandDef { command, name, min_chars, default_enabled }
}

/// In the order of registration, which decides abbreviations.
pub const COMMANDS: [CommandDef; 23] = [
    // whether the operator is there is for them to tell
    def(Command::Activity, "activity", 2, false),
    def(Command::Binmode, "binmode", 3, true),
    def(Command::Cd, "cd", 2, false),
    def(Command::Comp, "comp", 4, true),
    def(Command::CStatus, "cstatus", 2, false),
    def(Command::Delete, "delete", 3, false),
    def(Command::Dir, "dir", 3, false),
    def(Command::Disconnect, "disconnect", 3, true),
    def(Command::Echo, "echo", 1, true),
    def(Command::Help, "help", 1, true),
    def(Command::Info, "info", 1, true),
    def(Command::Mheard, "mheard", 2, true),
    def(Command::Name, "name", 1, true),
    def(Command::News, "news", 2, true),
    def(Command::Quit, "quit", 1, true),
    def(Command::Read, "read", 1, false),
    def(Command::Ring, "ring", 2, true),
    def(Command::Rtt, "rtt", 2, true),
    def(Command::Sid, "sid", 3, true),
    def(Command::Sys, "sys", 3, true),
    def(Command::Time, "time", 2, true),
    def(Command::Uptime, "uptime", 2, true),
    def(Command::Version, "version", 1, true),
];

impl Command {
    pub fn def(self) -> &'static CommandDef {
        COMMANDS.iter().find(|d| d.command == self).expect("registered")
    }

    pub fn name(self) -> &'static str {
        self.def().name
    }

    /// The command takes parameters. For one that takes none, a line with more text after it
    /// ("//Quit - ends the connection" in the help of another program) is no command.
    pub fn takes_parameters(self) -> bool {
        match self {
            Command::Binmode
            | Command::Cd
            | Command::Comp
            | Command::Delete
            | Command::Dir
            | Command::Echo
            | Command::Name
            | Command::Read
            | Command::Rtt => true,
            Command::Activity
            | Command::CStatus
            | Command::Disconnect
            | Command::Help
            | Command::Info
            | Command::Mheard
            | Command::News
            | Command::Quit
            | Command::Ring
            | Command::Sid
            | Command::Sys
            | Command::Time
            | Command::Uptime
            | Command::Version => false,
        }
    }
}

/// A text of the answers; the program words it ([`Wording`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// The short help of a command (`//help`).
    Help(Command),
    /// Above the allowed commands.
    HelpEnabled,
    /// In front of the denied commands.
    HelpDisabled,
    InvalidCommand,
    Denied,
    /// More than [`MAX_COMMANDS`]: the next ones get no answer for a while.
    TooMany,
    /// The program's version.
    Version(String),
    /// `//ring`: whether a sound rang.
    Rang(bool),
    NoInfo,
    NoNews,
    SysOk,
    SysFailed,
    /// No sysop password stored for the station.
    SysNoPassword(String),
    /// The command could not be carried out.
    Error,
    LoginRequired,
    /// `//dir`: the folder as the station sees it, the wildcard.
    DirHeader {
        folder: String,
        wildcard: String,
    },
    /// `//dir`: the number of files, their bytes.
    DirSummary {
        files: usize,
        bytes: u64,
    },
    /// `//dir`: no access to the folder (as requested).
    DirDenied(String),
    /// `//cd`: the working folder now.
    CdCurrent(String),
    CdInvalid,
    /// `//read`: no access to the folder or file.
    ReadDenied(String),
    DeleteNoParam,
    DeleteNotFound,
    Deleted(String),
    DeleteDenied(String),
    NameHello(String),
    NameUnknown,
    NameError,
    CStatusTitle,
    MheardTitle,
    /// `//mheard`: no station yet.
    MheardNone,
    /// `//rtt`: the round trip in seconds.
    Rtt(f64),
    RttError,
    /// `//uptime`: how long the program has run.
    Uptime(String),
    /// `//activity`: how long ago the operator last sent something; `None`: not yet.
    Activity(Option<String>),
}

/// Words a [`Say`] in the language the program sends in.
pub type Wording = fn(&Say) -> String;

/// The command that `typed` abbreviates (case-insensitive, at least its minimum length).
pub fn find(typed: &str) -> Option<Command> {
    let t = typed.to_lowercase();
    COMMANDS
        .iter()
        .find(|d| t.chars().count() >= d.min_chars && d.name.starts_with(&t))
        .map(|d| d.command)
}

/// Whether the first `n` characters are equal (a shorter string compares its end).
fn prefix_eq(a: &str, b: &str, n: usize) -> bool {
    a.chars().take(n).eq(b.chars().take(n))
}

/// The command names with the shortest unambiguous abbreviation in capitals ("BINmode", "CD",
/// "CStatus", ...), sorted.
pub fn command_list() -> Vec<String> {
    let mut out: Vec<String> = COMMANDS
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let s = d.name;
            let len = s.chars().count();
            let mut n = d.min_chars;
            for k in &COMMANDS[..i] {
                if k.min_chars <= n {
                    while prefix_eq(s, k.name, n) {
                        n += 1;
                        if n > len {
                            break;
                        }
                    }
                    if n > len {
                        break;
                    }
                }
            }
            let head: String = s.chars().take(n).collect();
            let tail: String = s.chars().skip(n).collect();
            head.to_uppercase() + &tail.to_lowercase()
        })
        .collect();
    out.sort_by_key(|s| s.to_lowercase());
    out
}

////////////////////////////////////////////////////////////////////////////////////////////////////

/// Global permissions of the remote commands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCommandSettings {
    /// Upper-case command name -> allowed.
    pub enabled: BTreeMap<String, bool>,
}

impl Default for RemoteCommandSettings {
    fn default() -> Self {
        Self {
            enabled: COMMANDS.iter().map(|d| (d.name.to_uppercase(), d.default_enabled)).collect(),
        }
    }
}

impl RemoteCommandSettings {
    /// Unknown commands are denied.
    pub fn is_enabled(&self, command: &str) -> bool {
        self.enabled.get(&command.to_uppercase()).copied().unwrap_or(false)
    }

    pub fn set_enabled(&mut self, command: &str, state: bool) {
        self.enabled.insert(command.to_uppercase(), state);
    }
}

/// The parts of the station database the remote commands use. Entries are named by the
/// callsign in capitals, with or without SSID ("DL1ABC", "DL1ABC-0", "DL1ABC-7").
pub trait Stations {
    fn exists(&self, call: &str) -> bool;
    /// The setting of a remote command in the entry; `None` without entry or setting.
    fn remote_command(&self, call: &str, command: &str) -> Option<bool>;
    fn name(&self, call: &str) -> String;
    fn set_name(&mut self, call: &str, name: &str);
    /// Creates an entry; false if it exists already.
    fn add(&mut self, call: &str) -> bool;
    /// The sysop password (method MD5) the entry stores for the own callsign `my_call` (without SSID).
    fn sysop_password(&self, call: &str, my_call: &str) -> String;
}

/// `StationDatabase.Open(Call)`: the entry with exactly this name.
fn open(st: &dyn Stations, call: &str) -> Option<String> {
    let key = call.to_uppercase();
    st.exists(&key).then_some(key)
}

/// The entry of `call`: "CALL" means "CALL-0" first, then "CALL"; with
/// `try_without_ssid` also "CALL-7" falls back to "CALL".
fn open_try(st: &dyn Stations, call: &str, try_without_ssid: bool) -> Option<String> {
    let has_ssid = call.contains('-');
    let s = if has_ssid { call.to_string() } else { format!("{call}-0") };
    open(st, &s)
        .or_else(|| if try_without_ssid || !has_ssid { open(st, strip_ssid(&s)) } else { None })
}

/// Whether `call` may use `command`. Permissions apply to the exact callsign with SSID. For SSID 0
/// the connection carries the call without "-0"; the entries "CALL-0" and "CALL" both stand for
/// it, "CALL-0" first. The grants of an entry without SSID apply only to SSID 0, its denials to all
/// SSIDs without an entry of their own. Otherwise the global setting applies.
pub fn remote_command_allowed(
    call: &str,
    command: &str,
    settings: &RemoteCommandSettings,
    st: &dyn Stations,
) -> bool {
    let load = |c: &str| open(st, c).and_then(|k| st.remote_command(&k, command));
    let base = strip_ssid(call);
    let state = if call == base || call == format!("{base}-0") {
        load(&format!("{base}-0")).or_else(|| load(base))
    } else {
        load(call).or_else(|| load(base).filter(|&s| !s))
    };
    state.unwrap_or_else(|| settings.is_enabled(command))
}

////////////////////////////////////////////////////////////////////////////////////////////////////

/// One line of `//cstatus`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionLine {
    pub my_call: String,
    pub call: String,
    pub outgoing: bool,
}

/// One line of `//mheard`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeardLine {
    pub call: String,
    pub at: DateTime,
    /// The digipeaters it came through; empty: heard directly.
    pub via: Vec<String>,
}

/// The connection and the rest of Paxon as the remote commands see them.
pub trait RemoteContext {
    /// The remote station, with SSID ("CALL" for SSID 0).
    fn call(&self) -> String;
    fn my_call(&self) -> String;
    /// The connection is one we have set up.
    fn outgoing(&self) -> bool;
    /// Blocks waiting in the send and device queues.
    fn queued_blocks(&self) -> usize;
    /// Files waiting in the send file queue, `None` if there is no queue.
    fn queued_files(&self) -> Option<usize>;
    /// The binary protocol of the connection; `None`: not known yet.
    fn bin_mode(&self) -> Option<BinaryProtocol>;
    /// Milliseconds since some fixed point (`GetTickCount`), for `//rtt`.
    fn tick_ms(&self) -> u32;
    fn version(&self) -> String;
    /// How long the program has run.
    fn uptime(&self) -> Duration;
    /// How long ago the operator last sent something, connected or disconnected; `None`: not
    /// since the start.
    fn idle(&self) -> Option<Duration>;
    /// The local time and UTC.
    fn now(&self) -> (DateTime, DateTime);
    /// The station text of a kind (the commands send info and news) with its ^ sequences
    /// replaced, "" if there is none.
    fn text(&mut self, kind: TextKind) -> String;
    fn connections(&self) -> Vec<ConnectionLine>;
    /// The `count` stations heard last, the last one first.
    fn heard(&self, count: usize) -> Vec<HeardLine>;
    /// Plays the ring sound; false if no sound is set up for it.
    fn ring(&mut self) -> bool;
    fn settings(&self) -> &RemoteCommandSettings;
    fn stations(&self) -> &dyn Stations;
    fn stations_mut(&mut self) -> &mut dyn Stations;
    fn remote_fs(&self) -> &dyn RemoteFs;
    fn remote_fs_mut(&mut self) -> &mut dyn RemoteFs;
    /// The regional settings dates are written with (`//dir`); fixed German ones unless the
    /// context gives the user's ([`locale::current`]).
    fn locale(&self) -> Locale {
        Locale::fixed()
    }
}

/// `n` with the thousands separator of `locale`.
fn thousands(locale: &Locale, n: u64) -> String {
    let digits = n.to_string();
    let Some(sep) = locale.number_separators().0 else { return digits };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// What the connection has to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sends text (CR line ends). `control_chars`: ^ sequences are interpreted; only in the
    /// station's own texts, never in text that contains data from outside.
    Send {
        text: String,
        control_chars: bool,
    },
    /// Sends the farewell text (station text "end").
    SendEndText,
    Disconnect,
    /// Sends the terminal station ID.
    SendSid,
    SetBinMode(BinaryProtocol),
    /// Sends a file of the remote folder with the protocol; `folder` (as the station sees it)
    /// names where it is if it cannot be opened after all.
    SendFile {
        path: PathBuf,
        name: String,
        folder: String,
        protocol: BinaryProtocol,
    },
    /// The line was a remote command, but the send queue is full: nothing done.
    Ignored,
}

fn send(text: impl Into<String>) -> Action {
    Action::Send { text: text.into(), control_chars: false }
}

/// The answer to `//echo`. Where we have connected there may be a mailbox not known as one, and
/// the line may stand in a message read there: text for a person goes back behind a ">", or it
/// would be a command given under our login ("K 123"). A remote command goes back as it is, for
/// the answer to `//echo //rtt`.
fn echo(text: &str, outgoing: bool) -> String {
    let mark = if outgoing && !text.starts_with("//") { "> " } else { "" };
    format!("{mark}{text}\r")
}

fn prompt(text: impl AsRef<str>) -> Action {
    send(format!("{REMOTE_PROMPT}{}\r", text.as_ref()))
}

/// Source of random bytes for the `//sys` challenge; false if none are available.
pub type RandomSource = Box<dyn FnMut(&mut [u8]) -> bool + Send>;

fn os_random(buf: &mut [u8]) -> bool {
    getrandom::fill(buf).is_ok()
}

/// The remote command state of one connection.
pub struct RemoteCommands {
    /// Working folder below the remote folder.
    working_dir: Vec<String>,
    /// Expected answer to the `//sys` challenge, `None` if none is pending.
    login_digest: Option<String>,
    login_lines: u32,
    sysop_logged_in: bool,
    /// The remote station that asked for the challenge; the login is its alone.
    login_call: String,
    /// Wrong answers on this connection.
    failed_logins: u8,
    /// When the last commands came ([`RemoteContext::tick_ms`]), and those that rang.
    commands: VecDeque<u32>,
    rings: VecDeque<u32>,
    /// The station has been told that it sends too many commands.
    told_too_many: bool,
    random: RandomSource,
    say: Wording,
}

impl std::fmt::Debug for RemoteCommands {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteCommands")
            .field("working_dir", &self.working_dir)
            .field("login_pending", &self.login_digest.is_some())
            .field("sysop_logged_in", &self.sysop_logged_in)
            .finish()
    }
}

/// True for lines Paxon takes as remote command: "//" and then neither '/' nor a blank.
pub fn is_remote_command(line: &str) -> bool {
    let b = line.as_bytes();
    b.len() >= 3 && b[0] == b'/' && b[1] == b'/' && b[2] != b'/' && b[2] != b' '
}

/// MD5 (lower-case hex) of the bytes Paxon hashes: the text in Windows-1252.
pub fn md5_hex(s: &str) -> String {
    Md5::digest(to_ansi(s)).iter().map(|b| format!("{b:02x}")).collect()
}

/// Comparison that takes the same time wherever the strings differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl RemoteCommands {
    pub fn new(say: Wording) -> Self {
        Self::with_random(Box::new(os_random), say)
    }

    /// With another random source (tests).
    pub fn with_random(random: RandomSource, say: Wording) -> Self {
        Self {
            say,
            working_dir: Vec::new(),
            login_digest: None,
            login_lines: 0,
            sysop_logged_in: false,
            login_call: String::new(),
            failed_logins: 0,
            commands: VecDeque::new(),
            rings: VecDeque::new(),
            told_too_many: false,
            random,
        }
    }

    pub fn sysop_logged_in(&self) -> bool {
        self.sysop_logged_in
    }

    /// The working folder as shown to the remote station.
    pub fn working_dir(&self) -> String {
        display(&self.working_dir)
    }

    /// Handles a received line (CR at the end or not). Empty result: the line is neither a remote
    /// command nor the answer to a `//sys` challenge, and goes on to the other receivers.
    pub fn handle_line(&mut self, line: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        if let Some(actions) = self.check_login(line) {
            return actions;
        }
        if !is_remote_command(line) {
            return Vec::new();
        }
        self.call(line, ctx)
    }

    /// Checks a line against a pending `//sys` challenge. `Some` if the line was the answer (right
    /// or wrong); it is then not a remote command. One answer per challenge.
    pub fn check_login(&mut self, line: &str) -> Option<Vec<Action>> {
        let digest = self.login_digest.as_ref()?;
        let s = line.trim().to_lowercase();
        if s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
            self.sysop_logged_in = same(&s, digest);
            self.login_digest = None;
            self.login_lines = 0;
            let text = if self.sysop_logged_in {
                self.failed_logins = 0;
                Say::SysOk
            } else {
                self.failed_logins = self.failed_logins.saturating_add(1);
                Say::SysFailed
            };
            return Some(vec![self.prompt(text)]);
        }
        self.login_lines = self.login_lines.saturating_sub(1);
        if self.login_lines == 0 {
            self.login_digest = None;
        }
        None
    }

    /// Executes a remote command line ("//" in front or not).
    pub fn call(&mut self, line: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        let line = line.strip_prefix("//").unwrap_or(line);
        if ctx.queued_blocks() > MAX_QUEUED_FOR_REMOTE {
            return vec![Action::Ignored];
        }
        if line.is_empty() || line.starts_with(['/', ' ']) {
            return Vec::new();
        }
        let line = line.strip_suffix('\r').unwrap_or(line);
        let (word, params) = match line.find(' ') {
            Some(i) => (&line[..i], line[i + 1..].trim()),
            None => (line, ""),
        };
        if !params.is_empty() && find(word).is_some_and(|c| !c.takes_parameters()) {
            return Vec::new();
        }
        if !within(&mut self.commands, ctx.tick_ms(), MAX_COMMANDS) {
            if std::mem::replace(&mut self.told_too_many, true) {
                return vec![Action::Ignored];
            }
            return vec![self.prompt(Say::TooMany)];
        }
        self.told_too_many = false;
        let mut allowed = true;
        let command = find(word).filter(|c| {
            allowed = remote_command_allowed(&ctx.call(), c.name(), ctx.settings(), ctx.stations());
            allowed
        });
        let Some(command) = command else {
            let text = (self.say)(&if allowed { Say::InvalidCommand } else { Say::Denied });
            return vec![Action::Send {
                text: format!("{REMOTE_PROMPT}{text}\r"),
                control_chars: true,
            }];
        };
        self.execute(command, params, ctx)
    }

    fn execute(
        &mut self,
        command: Command,
        params: &str,
        ctx: &mut dyn RemoteContext,
    ) -> Vec<Action> {
        match command {
            Command::Echo => vec![send(echo(params, ctx.outgoing()))],
            Command::Help => vec![help(ctx, self.say)],
            Command::Comp => vec![self.prompt(Say::Help(command))],
            Command::Quit => vec![Action::SendEndText, Action::Disconnect],
            Command::Version => vec![self.prompt(Say::Version(ctx.version()))],
            Command::Disconnect => vec![Action::Disconnect],
            Command::Sid => vec![Action::SendSid],
            Command::Ring => {
                let rings = within(&mut self.rings, ctx.tick_ms(), MAX_RINGS);
                vec![self.prompt(Say::Rang(rings && ctx.ring()))]
            }
            Command::Info => vec![station_text(ctx, TextKind::Info, &(self.say)(&Say::NoInfo))],
            Command::News => vec![station_text(ctx, TextKind::News, &(self.say)(&Say::NoNews))],
            Command::Name => vec![self.prompt(name(params, ctx))],
            Command::CStatus => cstatus(ctx, &(self.say)(&Say::CStatusTitle)),
            Command::Mheard => vec![mheard(ctx, self.say)],
            Command::Time => vec![time(ctx)],
            Command::Uptime => vec![self.prompt(Say::Uptime(span(ctx.uptime())))],
            Command::Activity => vec![self.prompt(Say::Activity(ctx.idle().map(span)))],
            Command::Rtt => vec![rtt(params, ctx.tick_ms(), self.say)],
            // file names in the answers with the separator of the remote folder
            Command::Dir => self.dir(&params.replace('/', "\\"), ctx),
            Command::Cd => self.cd(&params.replace('/', "\\"), ctx),
            Command::Read => self.read(&params.replace('/', "\\"), ctx),
            Command::Delete => self.delete(&params.replace('/', "\\"), ctx),
            Command::Binmode => binmode(params, ctx),
            Command::Sys => self.sys(ctx),
        }
    }

    /// Random decimal digits, so that a remote station cannot predict a challenge and replay an
    /// observed answer. `None` without a random source (no weak fallback).
    fn random_digits(&mut self, count: usize) -> Option<String> {
        let mut out = String::with_capacity(count);
        let mut buf = [0u8; 32];
        while out.len() < count {
            if !(self.random)(&mut buf) {
                return None;
            }
            // 250 = 25 * 10: bytes above are dropped, so every digit is equally likely
            out.extend(
                buf.iter()
                    .filter(|&&b| b < 250)
                    .map(|&b| char::from(b'0' + b % 10))
                    .take(count - out.len()),
            );
        }
        Some(out)
    }

    /// `//sys`: sends "MYCALL> \[challenge\]" like a mailbox. The answer is checked in `check_login`.
    fn sys(&mut self, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        self.sysop_logged_in = false;
        self.login_digest = None;
        // No endless guessing: the answers of one connection are limited.
        if self.failed_logins >= MAX_FAILED_LOGINS {
            return vec![self.prompt(Say::Denied)];
        }
        let call = ctx.call();
        let my_call = ctx.my_call();
        let st = ctx.stations();
        let pwd: String = open_try(st, &call, true)
            .map(|k| st.sysop_password(&k, strip_ssid(&my_call)))
            .unwrap_or_default()
            .chars()
            .filter(|&c| c != '\r' && c != '\n')
            .collect();
        if pwd.is_empty() {
            return vec![self.prompt(Say::SysNoPassword(call))];
        }
        let Some(challenge) = self.random_digits(LOGIN_CHALLENGE_DIGITS) else {
            return vec![self.prompt(Say::Error)];
        };
        self.login_digest = Some(md5_hex(&(challenge.clone() + &pwd)));
        self.login_lines = LOGIN_ANSWER_LINES;
        self.login_call = call.to_uppercase();
        vec![send(format!("{}> [{challenge}]\r", strip_ssid(&my_call)))]
    }

    fn dir(&mut self, params: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        match find_remote_files(ctx.remote_fs(), &self.working_dir, params) {
            Ok(found) => {
                let header = (self.say)(&Say::DirHeader {
                    folder: display(&found.folder),
                    wildcard: found.wildcard.clone(),
                });
                let mut out = vec![prompt(format!("{header}\r"))];
                let locale = ctx.locale();
                for f in &found.files {
                    // short date and short time of the regional settings, as in Paxon
                    let time = f.modified.map(|t| locale.format("ddddd t", t)).unwrap_or_default();
                    let (size, name) = if f.is_dir {
                        (format!("{:<11}", "<DIR>"), format!("{}{DELIM}", f.name))
                    } else {
                        (format!("{:>11}", thousands(&locale, f.size)), f.name.clone())
                    };
                    out.push(send(format!("{time} {size} {name}\r")));
                }
                let files: Vec<_> = found.files.iter().filter(|f| !f.is_dir).collect();
                let total: u64 = files.iter().map(|f| f.size).sum();
                if !found.files.is_empty() {
                    out.push(send("\r"));
                }
                let summary = (self.say)(&Say::DirSummary { files: files.len(), bytes: total });
                out.push(send(format!("         {summary}\r")));
                out
            }
            Err(denied) => vec![self.prompt(Say::DirDenied(denied.path))],
        }
    }

    fn cd(&mut self, params: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        if !params.is_empty() {
            let mut s = if params.starts_with(DELIM) {
                params.trim_end_matches(DELIM).to_string()
            } else {
                format!("{}{DELIM}{}", display(&self.working_dir), params.trim_end_matches(DELIM))
            };
            if s.starts_with(DELIM) {
                s.remove(0);
            }
            let fs = ctx.remote_fs();
            let found = match resolve(&[], &s) {
                None => None,
                Some(t) if fs.is_dir(&t) => (!fs::contains_link(fs, &t)).then_some(t),
                Some(_) => {
                    // a wildcard for the last part: the first matching folder
                    let (dir, pattern) = s.rsplit_once(DELIM).unwrap_or(("", s.as_str()));
                    resolve(&[], dir).and_then(|parent| {
                        let entries = fs.list(&parent)?;
                        entries.into_iter().find_map(|e| {
                            if !e.is_dir || e.is_link || !wildcard_match(pattern, &e.name) {
                                return None;
                            }
                            let t = resolve(&parent, &e.name)?;
                            (!fs::contains_link(fs, &t)).then_some(t)
                        })
                    })
                }
            };
            match found {
                Some(t) => self.working_dir = t,
                None => return vec![self.prompt(Say::CdInvalid)],
            }
        }
        vec![self.prompt(Say::CdCurrent(format!("{}{DELIM}", display(&self.working_dir))))]
    }

    fn read(&mut self, params: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        let say = self.say;
        let denied = |folder: &str| prompt(say(&Say::ReadDenied(folder.to_string())));
        let fs = ctx.remote_fs();
        // A folder name does not mean "all files in it": only files or wildcards named explicitly
        if resolve(&self.working_dir, params).is_some_and(|t| fs.is_dir(&t)) {
            return vec![denied(params)];
        }
        let found = match find_remote_files(fs, &self.working_dir, params) {
            Ok(f) => f,
            Err(_) => return vec![denied(params)],
        };
        let folder = display(&found.folder);
        if found.files.is_empty() {
            return vec![denied(&folder)];
        }
        let protocol = if ctx.bin_mode() == Some(BinaryProtocol::Didadit) {
            BinaryProtocol::Didadit
        } else {
            BinaryProtocol::AutoBin
        };
        let mut queued = ctx.queued_files();
        let mut out = Vec::new();
        for f in found.files.iter().filter(|f| !f.is_dir) {
            match queued {
                Some(n) if n < MAX_QUEUED_FILES => queued = Some(n + 1),
                _ => {
                    out.push(denied(params));
                    break;
                }
            }
            let mut rel = found.folder.clone();
            rel.push(f.name.clone());
            match fs.readable(&rel) {
                Some(path) => out.push(Action::SendFile {
                    path,
                    name: f.name.clone(),
                    folder: folder.clone(),
                    protocol,
                }),
                None => out.push(denied(&folder)),
            }
        }
        out
    }

    fn delete(&mut self, params: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
        // The callsign of the remote station can be faked (over AXUDP by anyone): deleting needs
        // the //sys login with the sysop password stored for the station. The login is that of
        // the station which asked for the challenge: once the connection leads to another one
        // ("*** reconnected to"), it is gone.
        if self.sysop_logged_in && ctx.call().to_uppercase() != self.login_call {
            self.sysop_logged_in = false;
        }
        if !self.sysop_logged_in {
            return vec![self.prompt(Say::LoginRequired)];
        }
        if params.is_empty() {
            return vec![self.prompt(Say::DeleteNoParam)];
        }
        let say = self.say;
        let not_found = || vec![prompt(say(&Say::DeleteNotFound))];
        // A folder name does not mean "all files in it"
        if resolve(&self.working_dir, params).is_some_and(|t| ctx.remote_fs().is_dir(&t)) {
            return not_found();
        }
        let Ok(found) = find_remote_files(ctx.remote_fs(), &self.working_dir, params) else {
            return not_found();
        };
        let mut out = Vec::new();
        for f in found.files.iter().filter(|f| !f.is_dir) {
            let mut rel = found.folder.clone();
            rel.push(f.name.clone());
            if ctx.remote_fs_mut().delete(&rel) {
                out.push(self.prompt(Say::Deleted(f.name.clone())));
            } else {
                out.push(self.prompt(Say::DeleteDenied(f.name.clone())));
            }
        }
        if out.is_empty() { not_found() } else { out }
    }

    /// The answer `text` with Paxon's prompt in front.
    fn prompt(&self, text: Say) -> Action {
        prompt((self.say)(&text))
    }
}

/// Counts one more at `now` unless `max` came within [`COMMAND_PERIOD`]; false then.
fn within(times: &mut VecDeque<u32>, now: u32, max: usize) -> bool {
    while times.front().is_some_and(|&t| now.wrapping_sub(t) >= COMMAND_PERIOD) {
        times.pop_front();
    }
    let room = times.len() < max;
    if room {
        times.push_back(now);
    }
    room
}

fn station_text(ctx: &mut dyn RemoteContext, item: TextKind, none: &str) -> Action {
    let mut text = ctx.text(item);
    if text.is_empty() {
        text = format!("{REMOTE_PROMPT}{none}\r");
    }
    Action::Send { text, control_chars: true }
}

fn help(ctx: &mut dyn RemoteContext, say: Wording) -> Action {
    let call = ctx.call();
    let list = command_list();
    let width = list.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    let (enabled, disabled): (Vec<_>, Vec<_>) =
        list.iter().partition(|s| remote_command_allowed(&call, s, ctx.settings(), ctx.stations()));
    let mut u = REMOTE_PROMPT.to_string();
    if !enabled.is_empty() {
        u.push_str(&format!("{}\r\r", say(&Say::HelpEnabled)));
        for s in &enabled {
            let h = find(s).map(|c| format!(" - {}", say(&Say::Help(c)))).unwrap_or_default();
            u.push_str(&format!("  //{s:<width$}{h}\r"));
        }
        u.push('\r');
    }
    if !disabled.is_empty() {
        let names: Vec<&str> = disabled.iter().map(|s| s.as_str()).collect();
        u.push_str(&format!("{} {}.\r\r", say(&Say::HelpDisabled), names.join(", ")));
    }
    send(u)
}

fn name(params: &str, ctx: &mut dyn RemoteContext) -> Say {
    // The name comes from the remote station: no control characters, limited length. No '^'
    // either: the name is inserted (%N) into the station's own texts, which interpret ^ sequences.
    let n: String = params.chars().filter(|&c| c >= ' ' && c != '^').collect();
    let n: String = n.trim().chars().take(MAX_NAME_LENGTH).collect();
    let n = n.trim();
    let call = ctx.call();
    let base = strip_ssid(&call).to_string();
    let is_base = call == base || call == format!("{base}-0");
    if n.is_empty() {
        let st = ctx.stations();
        return match open_try(st, &call, true).map(|k| st.name(&k)).filter(|s| !s.is_empty()) {
            Some(name) => Say::NameHello(name),
            None => Say::NameUnknown,
        };
    }
    // Only the station's own entry is changed. An SSID other than 0 never gets an entry of its own
    // (that would drop the denials of the entry without SSID) and may only fill in a missing name
    // of the entry without SSID, not overwrite it.
    let st = ctx.stations_mut();
    let mut key = open_try(st, &call, is_base);
    if key.is_none() {
        key = open(st, &base);
        if key.is_none() {
            key = if st.add(&base.to_uppercase()) {
                Some(base.to_uppercase())
            } else {
                open(st, &base)
            };
        }
        if let Some(k) = &key {
            let old = st.name(k);
            if !is_base && !old.is_empty() && old != n {
                key = None;
            }
        }
    }
    match key {
        Some(k) => {
            st.set_name(&k, n);
            Say::NameHello(n.to_string())
        }
        None => Say::NameError,
    }
}

fn cstatus(ctx: &mut dyn RemoteContext, title: &str) -> Vec<Action> {
    let mut s = String::new();
    for c in ctx.connections() {
        let dir = if c.outgoing { '>' } else { '<' };
        s.push_str(&format!("  {:<9} {dir} {:<9}\r", c.my_call, c.call));
    }
    s.push('\r');
    vec![prompt(format!("{title}\r")), send(s)]
}

/// The stations heard last with the time and the digipeaters. Not the radio channel: the name
/// of a device may tell the address of another station's computer.
fn mheard(ctx: &mut dyn RemoteContext, say: Wording) -> Action {
    let heard = ctx.heard(MAX_HEARD_LINES);
    if heard.is_empty() {
        return prompt(say(&Say::MheardNone));
    }
    let locale = ctx.locale();
    let mut s = format!("{REMOTE_PROMPT}{}\r\r", say(&Say::MheardTitle));
    for h in heard {
        let time = locale.format("ddddd t", h.at);
        let via =
            if h.via.is_empty() { String::new() } else { format!("  via {}", h.via.join(" ")) };
        s.push_str(&format!("  {:<9}  {time}{via}\r", h.call));
    }
    s.push('\r');
    send(s)
}

/// A span of time with the units every language knows: "2 d 3 h 5 min", "3 h 5 min", "5 min", "42 s".
fn span(t: Duration) -> String {
    let s = t.as_secs();
    let (d, h, min) = (s / 86_400, s / 3_600 % 24, s / 60 % 60);
    match s {
        0..60 => format!("{s} s"),
        60..3_600 => format!("{min} min"),
        3_600..86_400 => format!("{h} h {min} min"),
        _ => format!("{d} d {h} h {min} min"),
    }
}

/// `//time`: the local date and time and UTC.
fn time(ctx: &mut dyn RemoteContext) -> Action {
    let locale = ctx.locale();
    let (local, utc) = ctx.now();
    let text = |t| locale.format("ddddd tt", t);
    prompt(format!("{} (UTC: {})", text(local), text(utc)))
}

fn rtt(params: &str, tick: u32, say: Wording) -> Action {
    if params.is_empty() {
        return send(format!("//e //rtt {tick}\r"));
    }
    // the tick as it was sent; the Delphi version sends one from 2^31 on as a negative number
    let n = params.parse::<u32>().or_else(|_| params.parse::<i32>().map(|n| n as u32)).unwrap_or(0);
    if n > 0 {
        let ms = tick.wrapping_sub(n);
        prompt(say(&Say::Rtt(f64::from(ms) / 1000.0)))
    } else {
        prompt(say(&Say::RttError))
    }
}

fn binmode(params: &str, ctx: &mut dyn RemoteContext) -> Vec<Action> {
    let mut out = Vec::new();
    let mut mode = ctx.bin_mode();
    if !params.is_empty() {
        let p = params.to_lowercase();
        let chosen = if "didadit".starts_with(&p) {
            Some(BinaryProtocol::Didadit)
        } else if "autobin".starts_with(&p) {
            Some(BinaryProtocol::AutoBin)
        } else {
            None
        };
        if let Some(chosen) = chosen {
            mode = Some(chosen);
            out.push(Action::SetBinMode(chosen));
        }
    }
    // German in every language, as Paxon sends it: these two texts are literals in its source,
    // not resource strings, and a station may read the answer by program.
    let s = match mode {
        Some(BinaryProtocol::Didadit) => "DIDADIT",
        Some(BinaryProtocol::AutoBin) => "AUTOBIN",
        Some(BinaryProtocol::Text) | None => "unbekannt",
    };
    out.push(prompt(format!("Übertragungsprotokoll: {s}")));
    out
}

#[cfg(test)]
mod tests;
