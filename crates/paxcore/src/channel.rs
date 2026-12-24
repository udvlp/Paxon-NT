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
        }
    }
}

/// How a convers server begins its status lines (joined, left, away, topic, ...).
const CONVERS_STATUS: &str = "*** ";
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

    /// Whether the unfinished `line` may still become a status line.
    fn undecided(self, line: &str) -> bool {
        match self {
            Writer::Station => false,
            Writer::Convers => CONVERS_STATUS.starts_with(line),
            Writer::BpqChat => line.len() < MAX_BPQ_WAIT,
        }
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
                    && writer.undecided(piece) =>
                {
                    // (its bytes as they came, not the text made of them)
                    let mut carry = b[b.len() - unfinished(&b)..].to_vec();
                    carry.append(&mut self.chan.rx_carry);
                    self.chan.rx_carry = carry;
                    break;
                }
                None => OutputKind::Received,
            };
            self.received_piece(kind, piece);
        }
    }

    /// A piece of a received line, of the kind of its line.
    fn received_piece(&mut self, kind: OutputKind, piece: &str) {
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
