//! A serial line over Telnet (RFC 854), as the network port of the SCS modems (DR-9400: TCP port
//! 3000, `ser2net`) carries it: a byte 0xFF of the data goes over the line twice, and the other
//! end may negotiate options at any time. Binary transmission and no "go ahead" are agreed to,
//! everything else is refused; nothing is asked for from here.

use std::io::{self, ErrorKind, Read, Write};
use std::sync::{Arc, Mutex, PoisonError};

use crate::tnc::{Link, write_all};

const IAC: u8 = 255;
const DONT: u8 = 254;
const DO: u8 = 253;
const WONT: u8 = 252;
const WILL: u8 = 251;
/// The parameters of an option follow, up to `IAC SE`.
const SB: u8 = 250;
const SE: u8 = 240;

/// The options agreed to: binary transmission (RFC 856), no "go ahead" (RFC 858).
const OPTIONS: [u8; 2] = [0, 3];

/// Where the decoder is in what it receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Data,
    /// After `IAC`.
    Command,
    /// After `IAC WILL`, `WONT`, `DO` or `DONT` (this byte).
    Option(u8),
    /// The parameters of an option, passed over.
    Parameters,
    /// After an `IAC` in there.
    ParametersCommand,
}

/// Takes the commands out of what is received (sans-I/O).
#[derive(Debug, Default)]
pub struct Decoder {
    state: State,
    /// The requests answered: each gets one answer, so that two ends never go on confirming.
    answered: Vec<(u8, u8)>,
}

impl Decoder {
    /// The data in `bytes` goes to `data`, the answers to the other end to `answers`.
    pub fn push(&mut self, bytes: &[u8], data: &mut Vec<u8>, answers: &mut Vec<u8>) {
        for &b in bytes {
            self.state = match (self.state, b) {
                (State::Data, IAC) => State::Command,
                (State::Data, _) => {
                    data.push(b);
                    State::Data
                }
                (State::Command, IAC) => {
                    data.push(IAC);
                    State::Data
                }
                (State::Command, WILL | WONT | DO | DONT) => State::Option(b),
                (State::Command, SB) => State::Parameters,
                (State::Command, _) => State::Data,
                (State::Option(request), option) => {
                    self.answer(request, option, answers);
                    State::Data
                }
                (State::Parameters, IAC) => State::ParametersCommand,
                (State::ParametersCommand, SE) => State::Data,
                (State::Parameters | State::ParametersCommand, _) => State::Parameters,
            };
        }
    }

    fn answer(&mut self, request: u8, option: u8, answers: &mut Vec<u8>) {
        let agreed = OPTIONS.contains(&option);
        let answer = match request {
            WILL if agreed => DO,
            WILL => DONT,
            DO if agreed => WILL,
            DO => WONT,
            // (an option switched off, or one never on: nothing to say)
            _ => return,
        };
        if !self.answered.contains(&(request, option)) {
            self.answered.push((request, option));
            answers.extend([IAC, answer, option]);
        }
    }
}

type Shared = Arc<Mutex<Box<dyn Write + Send>>>;

struct Reader {
    from: Box<dyn Read + Send>,
    to: Shared,
    decoder: Decoder,
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut data = Vec::with_capacity(buf.len());
        // (only commands: no end of the stream, the next bytes are waited for)
        while data.is_empty() && !buf.is_empty() {
            let n = self.from.read(buf)?;
            if n == 0 {
                return Ok(0);
            }
            let mut answers = Vec::new();
            self.decoder.push(&buf[..n], &mut data, &mut answers);
            if !answers.is_empty() {
                let mut to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
                write_all(to.as_mut(), &answers)
                    .map_err(|e| io::Error::new(ErrorKind::BrokenPipe, e.to_string()))?;
            }
        }
        buf[..data.len()].copy_from_slice(&data);
        Ok(data.len())
    }
}

struct Writer {
    to: Shared,
    /// The first of the two bytes for a 0xFF has gone, the second not yet.
    half: bool,
}

impl Write for Writer {
    /// Takes the bytes up to the next 0xFF, or that one; 0 when only the first of its two bytes
    /// has gone (`write_all` tries again).
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut to = self.to.lock().unwrap_or_else(PoisonError::into_inner);
        match buf.iter().position(|&b| b == IAC) {
            Some(0) => {
                let left: &[u8] = if self.half { &[IAC] } else { &[IAC, IAC] };
                let n = to.write(left)?;
                self.half = n > 0 && n < left.len();
                Ok(usize::from(n == left.len()))
            }
            next => to.write(&buf[..next.unwrap_or(buf.len())]),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.lock().unwrap_or_else(PoisonError::into_inner).flush()
    }
}

/// The data of a serial line that `link` carries over Telnet.
pub fn over(link: Link) -> Link {
    let to: Shared = Arc::new(Mutex::new(link.writer));
    let reader = Reader { from: link.reader, to: Arc::clone(&to), decoder: Decoder::default() };
    Link::new(Box::new(reader), Box::new(Writer { to, half: false }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(d: &mut Decoder, bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let (mut data, mut answers) = (Vec::new(), Vec::new());
        d.push(bytes, &mut data, &mut answers);
        (data, answers)
    }

    #[test]
    fn commands_are_taken_out_and_answered_once() {
        let mut d = Decoder::default();
        // binary agreed to, echo and the COM port option refused
        let (data, answers) = decoded(
            &mut d,
            &[b'a', IAC, WILL, 0, IAC, DO, 0, IAC, WILL, 1, b'b', IAC, DO, 44, IAC, WONT, 1],
        );
        assert_eq!(data, b"ab");
        assert_eq!(
            answers,
            [[IAC, DO, 0], [IAC, WILL, 0], [IAC, DONT, 1], [IAC, WONT, 44]].concat()
        );
        assert_eq!(decoded(&mut d, &[IAC, WILL, 0, IAC, DO, 0]), (Vec::new(), Vec::new()));
        // parameters of an option, with a doubled byte in them; every command in two pieces
        assert_eq!(decoded(&mut d, &[1, IAC]).0, [1]);
        assert_eq!(decoded(&mut d, &[SB, 44, IAC]).0, []);
        assert_eq!(decoded(&mut d, &[IAC, 7, IAC, SE, 2, IAC]).0, [2]);
        assert_eq!(decoded(&mut d, &[IAC, 3]).0, [IAC, 3]);
    }

    /// Takes one byte with each write.
    struct Slow(Arc<Mutex<Vec<u8>>>);

    impl Write for Slow {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend(&buf[..1]);
            Ok(1)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_link_doubles_the_byte_ff() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let received: &[u8] = &[IAC, DO, 0, IAC, IAC, b'x'];
        let mut link = over(Link::new(Box::new(received), Box::new(Slow(Arc::clone(&sent)))));
        write_all(link.writer.as_mut(), &[IAC, 1, 0, b'G', IAC, IAC]).unwrap();
        assert_eq!(*sent.lock().unwrap(), [IAC, IAC, 1, 0, b'G', IAC, IAC, IAC, IAC]);
        sent.lock().unwrap().clear();
        // (a buffer that holds the request alone: read on, no end of the stream)
        let mut buf = [0; 3];
        let n = link.reader.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], [IAC, b'x']);
        assert_eq!(*sent.lock().unwrap(), [IAC, WILL, 0]);
        assert_eq!(link.reader.read(&mut buf).unwrap(), 0);
    }
}
