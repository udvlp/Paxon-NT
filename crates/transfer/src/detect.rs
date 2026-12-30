//! Recognising the start of a transfer in received text: a
//! complete line beginning with `#BIN#`, `#DIDADIT#`, ` go_7+. `, ` go_text. ` or ` go_info. `.
//! Paxon checks this only when the remote station is unknown, a digipeater, a box or a terminal
//! (not in Convers); that is up to the caller.

use portable::time::Instant;

use crate::common::{Context, Limits, Output, Transfer};
use crate::storage::{DiskStorage, Storage};

/// Kind of an incoming transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    AutoBin,
    Didadit,
    SevenPlus,
    GoText,
    Yapp,
}

/// The transfer a complete received line starts, if any. `#BIN#` without a length is text (a
/// help that names the protocol), not a header to be refused. YAPP has no line: its start
/// ([`crate::YAPP_START`]) counts where a packet of the link ends with it.
pub fn detect_line(line: &[u8]) -> Option<Kind> {
    if line == crate::yapp::START {
        Some(Kind::Yapp)
    } else if line.starts_with(crate::autobin::HEADER)
        && crate::autobin::parse_header(line).length >= 0
    {
        Some(Kind::AutoBin)
    } else if line.starts_with(crate::didadit::HEADER) {
        Some(Kind::Didadit)
    } else if line.starts_with(crate::line_receive::HEADER_7PLUS) {
        Some(Kind::SevenPlus)
    } else if line.starts_with(crate::line_receive::HEADER_GOTEXT)
        || line.starts_with(crate::line_receive::HEADER_GOINFO)
    {
        Some(Kind::GoText)
    } else {
        None
    }
}

/// A recognised transfer start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detected {
    pub kind: Kind,
    /// The whole header line with CR (possibly from several packets).
    pub header: Vec<u8>,
    /// Received bytes after the header line; they belong to the transfer.
    pub rest: Vec<u8>,
}

/// Line collector for the received text stream of a connection in normal mode.
#[derive(Debug, Default)]
pub struct Detector {
    line: Vec<u8>,
    /// The line being received was longer than [`Limits::line`]: its end is no header.
    overlong: bool,
    /// [`Limits::line`]: the longest unfinished line kept.
    limits: Limits,
}

impl Detector {
    pub fn new() -> Self {
        Self::default()
    }

    /// A detector with other limits than [`Limits::default`].
    pub fn with_limits(limits: Limits) -> Self {
        Self { line: Vec::new(), overlong: false, limits }
    }

    /// Feeds received text. Returns the text for normal processing (all of it, or up to and
    /// including a header line) and the transfer start, if a line started one.
    pub fn feed(&mut self, data: &[u8]) -> (Vec<u8>, Option<Detected>) {
        if let Some(before) = data.strip_suffix(&crate::yapp::START)
            && before.iter().all(|b| matches!(b, b'\r' | b'\n'))
        {
            let header = crate::yapp::START.to_vec();
            return (
                before.to_vec(),
                Some(Detected { kind: Kind::Yapp, header, rest: Vec::new() }),
            );
        }
        let mut rest = data;
        while !rest.is_empty() {
            let n = rest.iter().position(|&b| b == b'\r').map_or(rest.len(), |p| p + 1);
            self.line.extend_from_slice(&rest[..n]);
            rest = &rest[n..];
            let l = self.line.len();
            let max = self.limits.line;
            if l > max && self.line[l - 1] != b'\r' {
                // only the end is kept; it is not the start of the line
                self.line.drain(..l - max);
                self.overlong = true;
            }
            if self.line.last() == Some(&b'\r') {
                let line = std::mem::take(&mut self.line);
                if !std::mem::take(&mut self.overlong)
                    && let Some(kind) = detect_line(&line)
                {
                    let text = data[..data.len() - rest.len()].to_vec();
                    return (text, Some(Detected { kind, header: line, rest: rest.to_vec() }));
                }
            }
        }
        (data.to_vec(), None)
    }

    /// Forgets an unfinished line (after a transfer or a reconnect).
    pub fn reset(&mut self) {
        self.line.clear();
        self.overlong = false;
    }
}

/// Starts the receiving module for a recognised header and feeds it the rest of the packet.
/// If the transfer ends at once (e.g. `#BIN#0`), the rest is in `end.leftover`.
pub fn start_receive(d: Detected, ctx: Context, now: Instant) -> (Box<dyn Transfer>, Output) {
    start_receive_with(d, ctx, Limits::default(), now)
}

/// [`start_receive`] with other limits than [`Limits::default`].
pub fn start_receive_with(
    d: Detected,
    ctx: Context,
    limits: Limits,
    now: Instant,
) -> (Box<dyn Transfer>, Output) {
    let storage = DiskStorage::new(&ctx);
    start_receive_in(d, ctx, limits, storage, now)
}

/// [`start_receive_with`], the files in `storage`.
pub fn start_receive_in<S: Storage>(
    d: Detected,
    ctx: Context,
    limits: Limits,
    storage: S,
    now: Instant,
) -> (Box<dyn Transfer>, Output) {
    let (mut t, mut out): (Box<dyn Transfer>, Output) = match d.kind {
        Kind::AutoBin => {
            let (mut t, o) = crate::autobin::AutoBinReceive::start_in(&d.header, ctx, storage);
            t.machine_mut().started(now);
            if !d.rest.is_empty() {
                t.machine_mut().data_behind_header();
            }
            (Box::new(t), o)
        }
        Kind::Didadit => {
            let (mut t, o) = crate::didadit::DidaditReceive::start_in(&d.header, ctx, storage);
            t.machine_mut().started(now);
            (Box::new(t), o)
        }
        Kind::SevenPlus => {
            let (t, o) = crate::line_receive::LineReceive::start_7plus_in(&d.header, ctx, storage);
            (Box::new(t), o)
        }
        Kind::GoText => {
            let (t, o) = crate::line_receive::LineReceive::start_gotext_in(&d.header, ctx, storage);
            (Box::new(t), o)
        }
        Kind::Yapp => {
            let (t, o) = crate::yapp::YappReceive::start_in(ctx, storage);
            (Box::new(t), o)
        }
    };
    t.set_limits(limits);
    if !d.rest.is_empty() {
        if let Some(end) = out.end.as_mut() {
            end.leftover.extend_from_slice(&d.rest);
        } else {
            let o = t.receive(&d.rest, now);
            out.actions.extend(o.actions);
            if o.end.is_some() {
                out.end = o.end;
            }
            if o.work.is_some() {
                out.work = o.work;
            }
        }
    }
    (t, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(detect_line(b"#BIN#12#|3#a\r"), Some(Kind::AutoBin));
        assert_eq!(detect_line(b"#DIDADIT#\r"), Some(Kind::Didadit));
        assert_eq!(detect_line(b" go_7+. 001 of 001 x\r"), Some(Kind::SevenPlus));
        assert_eq!(detect_line(b" go_info. x.inf\r"), Some(Kind::GoText));
        assert_eq!(detect_line(b"\x05\x01"), Some(Kind::Yapp));
        assert_eq!(detect_line(b"go_text. x\r"), None);
        assert_eq!(detect_line(b"hello #BIN#\r"), None);
    }

    #[test]
    fn header_across_packets() {
        let mut d = Detector::new();
        let (t, s) = d.feed(b"hello\r#DID");
        assert_eq!(t, b"hello\r#DID");
        assert!(s.is_none());
        let (t, s) = d.feed(b"ADIT#\r\xC0\x01");
        assert_eq!(t, b"ADIT#\r");
        let s = s.unwrap();
        assert_eq!(s.kind, Kind::Didadit);
        assert_eq!(s.header, b"#DIDADIT#\r");
        assert_eq!(s.rest, b"\xC0\x01");
    }

    #[test]
    fn yapp_starts_with_a_packet_of_its_own() {
        let start = |packet: &[u8]| Detector::new().feed(packet).1.map(|d| d.kind);
        assert_eq!(start(b"\x05\x01"), Some(Kind::Yapp));
        assert_eq!(start(b"\r\n\x05\x01"), Some(Kind::Yapp));
        assert_eq!(start(b"text\x05\x01"), None);
        assert_eq!(start(b"\x05\x01text"), None);
    }

    #[test]
    fn the_end_of_an_overlong_line_is_no_header() {
        let mut d = Detector::with_limits(Limits { line: 16, ..Limits::default() });
        let (_, s) = d.feed(b"0123456789abcdefghij");
        assert!(s.is_none());
        let (_, s) = d.feed(b"#BIN#12#|3#a\r");
        assert!(s.is_none());
        // the next line is looked at again
        let (_, s) = d.feed(b"#BIN#12#|3#a\r");
        assert_eq!(s.unwrap().kind, Kind::AutoBin);
    }
}
