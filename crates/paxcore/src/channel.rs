//! Channels: channel 0 is the monitor, 1..n take
//! one connection each. A channel keeps its display options; the console itself belongs to
//! the UI, which gets the text as [`Event::Output`].

use crate::api::{Event, OutputKind};
use crate::text;

/// Connection channel without the console.
#[derive(Debug)]
pub(crate) struct Channel {
    pub no: usize,
    /// Show DOS umlauts (code page 850) as ANSI.
    pub show_dos: bool,
    /// Send umlauts in code page 850.
    pub send_dos: bool,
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
    /// The connection is set to Latin-1: its text is read as code page 1252 only.
    pub latin1: bool,
}

impl Channel {
    pub fn new(no: usize) -> Channel {
        Channel {
            no,
            show_dos: false,
            send_dos: false,
            at_line_start: true,
            used: false,
            reserved: false,
            rx_carry: Vec::new(),
            latin1: false,
        }
    }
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

    /// Bytes from the air (CR line ends) in the code page of the channel.
    pub fn write_bytes(&mut self, kind: OutputKind, bytes: &[u8], dos: bool) {
        let t = text::decode_for_console_in(bytes, dos, !self.chan.latin1);
        self.write(kind, &t);
    }

    /// Received bytes; the start of a UTF-8 character at their end waits for its rest.
    pub fn received(&mut self, bytes: &[u8]) {
        let mut b = std::mem::take(&mut self.chan.rx_carry);
        b.extend_from_slice(bytes);
        let keep = if self.chan.latin1 { 0 } else { text::utf8_tail(&b) };
        self.chan.rx_carry = b.split_off(b.len() - keep);
        let dos = self.chan.show_dos;
        self.write_bytes(OutputKind::Received, &b, dos);
    }

    /// The received bytes still waiting for the rest of a character, as they are.
    pub fn flush_received(&mut self) {
        let b = std::mem::take(&mut self.chan.rx_carry);
        let dos = self.chan.show_dos;
        self.write_bytes(OutputKind::Received, &b, dos);
    }

    /// A status line: starts in column 0, with an image in the gutter of its
    /// first line.
    pub fn status_image(&mut self, text: &str, image: u8) {
        if !self.chan.at_line_start {
            self.write(OutputKind::Status, "\n");
        }
        self.events.push(Event::GutterImage { channel: self.chan.no, image });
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
