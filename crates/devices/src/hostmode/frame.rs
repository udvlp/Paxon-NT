//! The hostmode framing, without I/O.
//!
//! Host to TNC: channel, 1 for a command or 0 for data, length - 1, then 1..256 bytes.
//! TNC to host: channel, code, then for codes 1..5 a text ending in 0, for codes 6 and 7
//! length - 1 and the bytes, for code 0 nothing. Every command gets exactly one answer, on
//! the channel of the command.

/// Most bytes of one command or data frame, and of one answer text.
pub const MAX_DATA: usize = 256;

/// Answer codes.
pub const OK: u8 = 0;
/// Success, text follows.
pub const MESSAGE: u8 = 1;
/// Error, text follows.
pub const ERROR: u8 = 2;
/// Link status ("(1) CONNECTED to DB0ABC").
pub const LINK_STATUS: u8 = 3;
/// Monitor header, no data.
pub const MONITOR_HEADER: u8 = 4;
/// Monitor header, data follows (code 6 at the next poll).
pub const MONITOR_HEADER_DATA: u8 = 5;
/// Monitored data (counted).
pub const MONITOR_DATA: u8 = 6;
/// Data of a link (counted).
pub const DATA: u8 = 7;

/// The poll channel of extended hostmode: "G" there lists the channels with something to
/// fetch (channel + 1 each).
pub const POLL_CHANNEL: u8 = 255;

/// One command (`command`) or data frame for `channel`; None for no data or more than
/// [`MAX_DATA`] bytes.
pub fn encode(channel: u8, command: bool, data: &[u8]) -> Option<Vec<u8>> {
    if data.is_empty() || data.len() > MAX_DATA {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() + 3);
    out.extend_from_slice(&[channel, command as u8, (data.len() - 1) as u8]);
    out.extend_from_slice(data);
    Some(out)
}

/// An answer of the TNC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub channel: u8,
    pub code: u8,
    /// The text (codes 1..5, without the 0) or the data (codes 6, 7).
    pub data: Vec<u8>,
}

impl Response {
    pub fn ok(channel: u8) -> Self {
        Response { channel, code: OK, data: Vec::new() }
    }

    /// The text as Latin-1.
    pub fn text(&self) -> String {
        super::latin1(&self.data)
    }

    /// The answer as the TNC sends it (tests).
    #[cfg(any(test, feature = "testing"))]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![self.channel, self.code];
        match self.code {
            MESSAGE..=MONITOR_HEADER_DATA => {
                out.extend_from_slice(&self.data[..self.data.len().min(MAX_DATA)]);
                out.push(0);
            }
            MONITOR_DATA | DATA if !self.data.is_empty() => {
                let n = self.data.len().min(MAX_DATA);
                out.push((n - 1) as u8);
                out.extend_from_slice(&self.data[..n]);
            }
            _ => {}
        }
        out
    }
}

/// What [`ResponseReader::push`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    More,
    Done(Response),
    /// Not an answer to the command: the caller resyncs.
    Bad(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Channel,
    Code,
    Text,
    Length,
    Bytes(usize),
}

/// Reads the answer to a command on `channel`, byte by byte.
#[derive(Debug, Clone)]
pub struct ResponseReader {
    channel: u8,
    part: Part,
    code: u8,
    data: Vec<u8>,
}

impl ResponseReader {
    pub fn new(channel: u8) -> Self {
        ResponseReader { channel, part: Part::Channel, code: 0, data: Vec::new() }
    }

    pub fn push(&mut self, b: u8) -> Read {
        match self.part {
            Part::Channel => {
                if b != self.channel {
                    // a late answer to an earlier command: every further command would read the
                    // answer of the one before (data of one channel on another link)
                    return Read::Bad(format!("Antwort von Kanal {b} statt {}", self.channel));
                }
                self.part = Part::Code;
            }
            Part::Code => {
                self.code = b;
                match b {
                    OK => return self.done(),
                    MESSAGE..=MONITOR_HEADER_DATA => self.part = Part::Text,
                    MONITOR_DATA | DATA => self.part = Part::Length,
                    _ => return Read::Bad("Falsches Byte empfangen".to_string()),
                }
            }
            Part::Text => {
                if b == 0 {
                    return self.done();
                }
                if self.data.len() >= MAX_DATA {
                    return Read::Bad(format!("Mehr als {MAX_DATA} Bytes gelesen"));
                }
                self.data.push(b);
            }
            Part::Length => self.part = Part::Bytes(b as usize + 1),
            Part::Bytes(n) => {
                self.data.push(b);
                if self.data.len() == n {
                    return self.done();
                }
            }
        }
        Read::More
    }

    fn done(&mut self) -> Read {
        Read::Done(Response {
            channel: self.channel,
            code: self.code,
            data: std::mem::take(&mut self.data),
        })
    }
}

/// A frame from the host, as the TNC reads it (tests).
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFrame {
    pub channel: u8,
    pub command: bool,
    pub data: Vec<u8>,
}

/// Takes the host's frames apart (the TNC side; tests).
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, Default)]
pub struct HostReader {
    head: Vec<u8>,
    data: Vec<u8>,
}

#[cfg(any(test, feature = "testing"))]
impl HostReader {
    pub fn push(&mut self, b: u8) -> Option<HostFrame> {
        if self.head.len() < 3 {
            self.head.push(b);
            return None;
        }
        self.data.push(b);
        if self.data.len() == self.head[2] as usize + 1 {
            let f = HostFrame {
                channel: self.head[0],
                command: self.head[1] != 0,
                data: std::mem::take(&mut self.data),
            };
            self.head.clear();
            return Some(f);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_all(r: &mut ResponseReader, bytes: &[u8]) -> Read {
        for &b in bytes {
            match r.push(b) {
                Read::More => {}
                other => return other,
            }
        }
        Read::More
    }

    #[test]
    fn command_frames() {
        assert_eq!(encode(3, true, b"G"), Some(vec![3, 1, 0, b'G']));
        assert_eq!(encode(0, false, b"hi"), Some(vec![0, 0, 1, b'h', b'i']));
        assert_eq!(encode(1, true, b""), None);
        assert_eq!(encode(1, false, &[0; 256]).unwrap().len(), 259);
        assert_eq!(encode(1, false, &[0; 257]), None);
        // host frames are read back
        let mut h = HostReader::default();
        let mut got = Vec::new();
        for b in encode(5, true, b"I DL1XYZ")
            .unwrap()
            .into_iter()
            .chain(encode(5, false, &[0x00]).unwrap())
        {
            got.extend(h.push(b));
        }
        assert_eq!(
            got,
            [
                HostFrame { channel: 5, command: true, data: b"I DL1XYZ".to_vec() },
                HostFrame { channel: 5, command: false, data: vec![0] }
            ]
        );
    }

    #[test]
    fn answers() {
        let mut r = ResponseReader::new(2);
        assert_eq!(read_all(&mut r, &[2, 0]), Read::Done(Response::ok(2)));
        let mut r = ResponseReader::new(1);
        assert_eq!(
            read_all(&mut r, b"\x01\x01CHANNEL NOT CONNECTED\x00"),
            Read::Done(Response {
                channel: 1,
                code: MESSAGE,
                data: b"CHANNEL NOT CONNECTED".to_vec()
            })
        );
        let mut r = ResponseReader::new(4);
        assert_eq!(
            read_all(&mut r, &[4, 7, 2, 0, b'a', 13]),
            Read::Done(Response { channel: 4, code: DATA, data: vec![0, b'a', 13] })
        );
        // round trip
        for resp in [
            Response { channel: 9, code: LINK_STATUS, data: b"(9) BUSY fm DB0ABC".to_vec() },
            Response { channel: 0, code: MONITOR_DATA, data: vec![1; 256] },
            Response::ok(255),
        ] {
            let mut r = ResponseReader::new(resp.channel);
            assert_eq!(read_all(&mut r, &resp.encode()), Read::Done(resp));
        }
    }

    #[test]
    fn bad_answers() {
        let mut r = ResponseReader::new(2);
        assert!(matches!(r.push(3), Read::Bad(_)));
        let mut r = ResponseReader::new(2);
        assert!(matches!(read_all(&mut r, &[2, 9]), Read::Bad(_)));
        let mut r = ResponseReader::new(2);
        let mut long = vec![2, 1];
        long.extend([b'x'; 257]);
        assert!(matches!(read_all(&mut r, &long), Read::Bad(_)));
    }
}
