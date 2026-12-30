//! Files in messages, with AutoBIN: `#BIN#size#|crc#$date#name` CR, the answer `#OK#`, then the
//! bytes. In a message such a file stands as it has come, behind its header, and goes out the
//! same way. The header is read and the checksum made by the crate `transfer`; its machines are
//! for programs with files, here everything has to outlast a restart.

use transfer::{crc16, parse_autobin_header as parse_header};

use crate::session::{Draft, Session, Step};
use crate::{Clock, Mailbox, PIECE};

const HEADER: &[u8] = b"#BIN#";
const ABORT: &[u8] = b"#ABORT#";

/// A file that comes.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Binary {
    draft: Draft,
    /// Where in the text its bytes begin.
    start: usize,
    /// The bytes still to come.
    pub left: usize,
    crc: Option<u16>,
}

/// A file that goes out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Offer {
    #[default]
    None,
    /// The header is out, the visitor is to answer it.
    Made,
    Taken,
}

/// Where in the text of a message the header of its file begins and ends: a line of its own,
/// with exactly the bytes behind it that it says.
pub(crate) fn file_in(text: &[u8]) -> Option<(usize, usize)> {
    let mut at = 0;
    while let Some(len) = text[at..].iter().position(|&b| b == b'\r') {
        let end = at + len + 1;
        let line = &text[at..end];
        if line.starts_with(HEADER)
            && line.len() <= PIECE
            && usize::try_from(parse_header(line).length) == Ok(text.len() - end)
        {
            return Some((at, end));
        }
        at = end;
    }
    None
}

impl Mailbox {
    /// The last line of the text being written is the header of a file.
    pub(crate) fn begin_file(&mut self, s: &mut Session) {
        let Step::Text(draft) = std::mem::take(&mut s.step) else { return };
        let line = &draft.text[draft.line..];
        let header = parse_header(line);
        let size = usize::try_from(header.length).unwrap_or(0);
        let refused = if draft.too_long || draft.text.len() + size > self.config.max_size {
            format!("*** more than {} bytes, not stored\r", self.config.max_size)
        } else if size == 0 || line.len() > PIECE {
            "*** no file, nothing stored\r".into()
        } else {
            s.say("#OK#\r");
            let start = draft.text.len();
            s.step = Step::Binary(Binary { draft, start, left: size, crc: header.crc });
            return;
        };
        s.say("#NO#\r");
        s.say(&refused);
        s.due = true;
    }

    /// Bytes of the file, no more than are still to come.
    pub(crate) fn takes_file(&mut self, now: Clock, s: &mut Session, data: &[u8]) {
        let Step::Binary(b) = &mut s.step else { return };
        // (all that has come at once: else it could be a part of the file)
        if data.trim_ascii_end() == ABORT {
            s.step = Step::Command;
            s.say("*** nothing stored\r");
            s.due = true;
            return;
        }
        b.draft.text.extend(data);
        b.left = b.left.saturating_sub(data.len());
        if b.left > 0 {
            return;
        }
        let Step::Binary(b) = std::mem::take(&mut s.step) else { return };
        s.skip = true;
        if b.crc.is_some_and(|c| c != crc16(&b.draft.text[b.start..], 0)) {
            s.say("*** wrong checksum, nothing stored\r");
            s.due = true;
            return;
        }
        self.finish(now, s, b.draft);
    }
}

impl Session {
    /// The line after the header of a file: only one who takes it gets it.
    pub(crate) fn offer_answered(&mut self, line: &str) {
        let is = |word: &str| line.trim().to_ascii_uppercase().starts_with(word);
        if is("#OK#") {
            if let Some(crate::session::Item::Mail(r)) = self.items.front_mut() {
                r.offer = Offer::Taken;
            }
        } else if is("#NO#") {
            self.items.pop_front();
        } else {
            self.items.clear();
            self.commands.clear();
        }
    }
}
