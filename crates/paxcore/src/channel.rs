//! Consoles: the monitor and the connection channels 1..n, which take
//! one connection each. A channel keeps its display options; the console itself belongs to
//! the UI, which gets the text as [`Event::Output`].

use crate::api::{Console, Event, LineMark, OutputKind};
use crate::text;

/// Connection channel without the console.
#[derive(Debug)]
pub(crate) struct Channel {
    pub no: Console,
    /// The last text written ended a line (the console cursor is in column 0).
    pub at_line_start: bool,
    /// Taken by a connection (in the core: an index into the connection list is not kept,
    /// the connection names its channel).
    pub used: bool,
    /// Kept for a connect being entered while the connect dialog is open: incoming
    /// connects and connects without a channel do not take it.
    pub reserved: bool,
    /// The start of a UTF-8 character at the end of the received data: its rest comes with the
    /// next packet.
    pub rx_carry: Vec<u8>,
    /// The kind of the received line begun; none at the start of a received line.
    rx_line: Option<OutputKind>,
    /// The last received line was a status line of a convers ([`Out::received`]).
    rx_status: bool,
    /// The last received line was what somebody wrote in a convers.
    rx_message: bool,
    /// The last words of that line that found no room in it, for the line after it.
    rx_over: String,
}

impl Channel {
    pub fn new(no: Console) -> Channel {
        Channel {
            no,
            at_line_start: true,
            used: false,
            reserved: false,
            rx_carry: Vec::new(),
            rx_line: None,
            rx_status: false,
            rx_message: false,
            rx_over: String::new(),
        }
    }
}

/// How a convers server begins its status lines (joined, left, away, topic, ...).
const CONVERS_STATUS: &str = "*** ";
/// The width of a convers' lines, and the column the text of a message begins in, in its first
/// line and in those after it.
pub(crate) const CONVERS_WIDTH: usize = 79;
pub(crate) const CONVERS_INDENT: &str = "          ";
/// Longest unfinished line of a message in a convers that waits for its end.
const MAX_CONVERS_WAIT: usize = 1024;
/// What the status lines of BPQChatServer hold: they begin with the call as the others' text
/// does ("DL1ABC : *** Left", "DL1ABC : Name *** Joined Chat, Topic General").
const BPQ_STATUS: [&str; 2] = [" : *** ", " *** Joined Chat, Topic "];
/// Longest unfinished line of BPQChatServer that waits for its end.
const MAX_BPQ_WAIT: usize = 256;

/// Who writes the received lines: the status lines of a chat come in a colour of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Writer {
    /// Any other station.
    Station,
    /// A convers server.
    Convers,
    /// BPQChatServer, the chat of BPQ32 and LinBPQ.
    BpqChat,
}

impl Writer {
    /// Whether `line` is a status line of the server; `after_status`: the line before was one.
    fn is_status(self, line: &str, after_status: bool) -> bool {
        match self {
            Writer::Station => false,
            Writer::Convers => {
                line.starts_with(CONVERS_STATUS) || after_status && line.starts_with(' ')
            }
            Writer::BpqChat => {
                line.starts_with(CONVERS_STATUS) || BPQ_STATUS.iter().any(|s| line.contains(s))
            }
        }
    }

    /// Whether `line` is part of a message in a convers; `after_message`: the line before was.
    fn is_message(self, line: &str, after_message: bool) -> bool {
        let goes_on = after_message && line.starts_with(' ') && !line.trim().is_empty();
        self == Writer::Convers && (goes_on || message_head(line).is_some())
    }

    /// Whether the unfinished `line` waits for its end: it may still become a status line, or
    /// it is part of a message in a convers, which is laid out by lines.
    fn undecided(self, line: &str, after_message: bool) -> bool {
        match self {
            Writer::Station => false,
            Writer::Convers => {
                CONVERS_STATUS.starts_with(line)
                    || line.len() < MAX_CONVERS_WAIT
                        && (line.starts_with('<') || after_message && line.starts_with(' '))
            }
            Writer::BpqChat => line.len() < MAX_BPQ_WAIT,
        }
    }
}

/// The length of what stands before the text of a message in a convers: `<call>:`, `<7:call>:`,
/// `<*call*>:`, `<*call*> (14:05):`; some servers write no colon, `<call>`.
fn message_head(line: &str) -> Option<usize> {
    let end = line.strip_prefix('<')?.find('>')? + 1;
    if end == 1 || line[1..end].contains(char::is_whitespace) {
        return None;
    }
    let behind = &line[end + 1..];
    let time = behind.strip_prefix(" (").and_then(|t| t.find(')')).map_or(0, |i| i + 3);
    let ends = |s: &str| s.is_empty() || s.starts_with([' ', '\n']);
    match behind[time..].strip_prefix(':') {
        Some(text) => ends(text).then_some(end + 1 + time + 1),
        None => (ends(behind) && is_user(&line[1..end])).then_some(end + 1),
    }
}

/// Whether `name` between the brackets of a line in a convers is a callsign (letters and
/// digits), with the channel before it or the stars of a private message.
fn is_user(name: &str) -> bool {
    let name = match name.split_once(':') {
        Some((channel, name)) if channel.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => name,
    };
    let call = name.strip_prefix('*').and_then(|n| n.strip_suffix('*')).unwrap_or(name);
    paxtypes::Callsign::parse(call).is_some()
        && call.contains(|c: char| c.is_ascii_digit())
        && call.contains(|c: char| c.is_ascii_alphabetic())
}

/// Whether the server of a convers writes a colon behind the callsign, as `line` shows it;
/// None if it shows nothing of that.
pub(crate) fn writes_colon(line: &str) -> Option<bool> {
    let head = &line[..message_head(line)?];
    // (not `<call> (14:05):`: without a colon the text may begin like that)
    if head.ends_with(">:") { Some(true) } else { head.ends_with('>').then_some(false) }
}

/// `line` cut at a blank so that its first part has at most [`CONVERS_WIDTH`] characters; the
/// first `keep` bytes stay together.
fn cut_message(line: &str, keep: usize) -> (&str, &str) {
    let Some((end, _)) = line.char_indices().nth(CONVERS_WIDTH) else { return (line, "") };
    let at_end = line[end..].starts_with(' ').then_some(end);
    match at_end.or_else(|| line[..end].rfind(' ')).filter(|&i| i > keep) {
        Some(i) => (&line[..i], line[i..].trim()),
        None => (line, ""),
    }
}

/// The length of the unfinished line at the end of `b` (lines end with CR).
fn unfinished(b: &[u8]) -> usize {
    b.iter().rev().take_while(|&&c| c != b'\r').count()
}

/// Output of a channel: turns text into events and keeps track of the console cursor.
pub(crate) struct Out<'a> {
    pub events: &'a mut Vec<Event>,
    pub chan: &'a mut Channel,
}

impl Out<'_> {
    /// Text with "\n" line ends.
    pub fn write(&mut self, kind: OutputKind, text: &str) {
        if text.is_empty() {
            return;
        }
        self.chan.at_line_start = text.ends_with('\n');
        self.events.push(Event::Output { channel: self.chan.no, kind, text: text.to_string() });
    }

    /// Bytes from the air (CR line ends): UTF-8 where they form a UTF-8 character, else code
    /// page 1252, whatever the connection sends in.
    pub fn write_bytes(&mut self, kind: OutputKind, bytes: &[u8]) {
        self.write(kind, &text::decode_for_console(bytes));
    }

    /// Received bytes; the start of a UTF-8 character at their end waits for its rest. In a
    /// convers the server's status lines ("*** ", and the lines it indents below one; for
    /// BPQChatServer see [`BPQ_STATUS`]) come in the colour of the status messages
    /// ([`OutputKind::Info`]); a line that may still become one waits for its next bytes.
    /// The text of what somebody writes there begins in the column of [`CONVERS_INDENT`],
    /// whatever the server does; its lines wait for their end.
    pub fn received(&mut self, bytes: &[u8], writer: Writer) {
        let mut b = std::mem::take(&mut self.chan.rx_carry);
        b.extend_from_slice(bytes);
        let keep = text::utf8_tail(&b);
        self.chan.rx_carry = b.split_off(b.len() - keep);
        let text = text::decode_for_console(&b);
        let mut pieces = text.split_inclusive('\n').peekable();
        while let Some(piece) = pieces.next() {
            let kind = match self.chan.rx_line {
                Some(kind) => kind,
                None if writer.is_status(piece, self.chan.rx_status) => OutputKind::Info,
                // "**" at the end: the rest of the line decides
                None if pieces.peek().is_none()
                    && !piece.ends_with('\n')
                    && writer.undecided(piece, self.chan.rx_message) =>
                {
                    // (its bytes as they came, not the text made of them)
                    let mut carry = b[b.len() - unfinished(&b)..].to_vec();
                    carry.append(&mut self.chan.rx_carry);
                    self.chan.rx_carry = carry;
                    break;
                }
                None if writer.is_message(piece, self.chan.rx_message) => {
                    self.message(piece);
                    continue;
                }
                None => OutputKind::Received,
            };
            self.received_piece(kind, piece);
        }
    }

    /// A line of what somebody writes in a convers, its text moved to its column. A server
    /// breaks its lines for another indentation: words without room go to the next line.
    fn message(&mut self, line: &str) {
        let head = message_head(line);
        if head.is_some() {
            self.message_end();
        }
        let whole = line.ends_with('\n');
        // (one that breaks no lines, or later ones, leaves that to the console)
        let broken = whole && line.trim_end().chars().count() <= CONVERS_WIDTH;
        let line = line.trim_end_matches('\n');
        let (text, keep) = match head {
            Some(n) => {
                let (head, body) = line.split_at(n);
                let words = body.trim_start_matches(' ');
                let column = head.chars().count() + body.len() - words.len();
                let pad = CONVERS_INDENT.len().saturating_sub(column);
                let pad = if words.is_empty() { 0 } else { pad };
                (format!("{head}{:pad$}{body}", ""), n + pad + body.len() - words.len())
            }
            None => {
                let mut over = std::mem::take(&mut self.chan.rx_over);
                if !over.is_empty() {
                    over.push(' ');
                }
                let words = line.trim_start_matches(' ');
                (format!("{CONVERS_INDENT}{over}{words}"), CONVERS_INDENT.len())
            }
        };
        let (shown, over) = if broken { cut_message(&text, keep) } else { (text.as_str(), "") };
        let end = if whole { "\n" } else { "" };
        self.received_piece(OutputKind::Received, &format!("{shown}{end}"));
        self.chan.rx_over = over.to_string();
        self.chan.rx_message = true;
    }

    /// No more lines of the message: its last words get a line of their own.
    fn message_end(&mut self) {
        let over = std::mem::take(&mut self.chan.rx_over);
        if !over.is_empty() {
            self.write(OutputKind::Received, &format!("{CONVERS_INDENT}{over}\n"));
        }
    }

    /// Nothing more is there for now: words left over by a message do not wait, unless the
    /// next line of it has begun.
    pub fn received_all(&mut self) {
        if !self.chan.rx_carry.starts_with(b" ") {
            self.message_end();
        }
    }

    /// A piece of a received line, of the kind of its line.
    fn received_piece(&mut self, kind: OutputKind, piece: &str) {
        if self.chan.rx_line.is_none() {
            self.message_end();
            self.chan.rx_message = false;
        }
        if piece.ends_with('\n') {
            self.chan.rx_line = None;
            self.chan.rx_status = kind == OutputKind::Info;
        } else if !piece.is_empty() {
            self.chan.rx_line = Some(kind);
        }
        self.write(kind, piece);
    }

    /// The received bytes still waiting for the rest of a character, as they are.
    pub fn flush_received(&mut self) {
        let b = std::mem::take(&mut self.chan.rx_carry);
        if b.is_empty() {
            return self.message_end();
        }
        let text = text::decode_for_console(&b);
        let kind = self.chan.rx_line.unwrap_or(OutputKind::Received);
        self.received_piece(kind, &text);
    }

    /// A status line: starts in column 0, its first line marked.
    pub fn status_line(&mut self, text: &str, mark: LineMark) {
        if !self.chan.at_line_start {
            self.write(OutputKind::Status, "\n");
        }
        self.events.push(Event::LineMark { channel: self.chan.no, mark });
        self.write(OutputKind::Status, text);
    }

    /// A message of the program ([`text::format_prompt`]).
    pub fn prompt(&mut self, text: &str) {
        self.write(OutputKind::Info, &text::format_prompt(text));
    }

    /// Pushes another event.
    pub fn event(&mut self, e: Event) {
        self.events.push(e);
    }
}
