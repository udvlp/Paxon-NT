//! Keying an Icom transceiver over its CI-V interface (the serial port of the USB cable, or a
//! level converter at the remote jack), from Icom's CI-V reference guide of the IC-705:
//!
//! ```text
//! FE FE <transceiver> <controller> 1C 00 <01 transmit | 00 receive> FD
//! FE FE <controller> <transceiver> FB FD     done
//! FE FE <controller> <transceiver> FA FD     refused
//! ```
//!
//! The bus is one line for both directions: what is sent may come back (an echo), and the
//! transceiver tells of itself what is turned on its front (to address 00). Both are passed
//! over. Letting the transmitter go is sent again until the transceiver confirms it.

use std::io::{self, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

/// The CI-V interface: the addresses and the speed, as set in the transceiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivParams {
    /// The address of the transceiver (IC-705: A4h).
    pub address: u8,
    /// Paxon's own.
    pub own: u8,
    pub baudrate: u32,
}

impl Default for CivParams {
    fn default() -> Self {
        CivParams { address: 0xA4, own: 0xE0, baudrate: 19200 }
    }
}

const PREAMBLE: u8 = 0xFE;
const END: u8 = 0xFD;
const DONE: u8 = 0xFB;
const REFUSED: u8 = 0xFA;

/// How long the transceiver may take to answer: some 20 ms, more on a slow bus.
const ANSWER: Duration = Duration::from_millis(250);
/// How often keying is tried, and letting go.
const TRIES_ON: u32 = 2;
const TRIES_OFF: u32 = 4;
/// The longest message kept; a longer one is none.
const MAX_MESSAGE: usize = 64;

/// The message that keys the transmitter or lets it go.
pub fn ptt_message(p: &CivParams, on: bool) -> [u8; 8] {
    [PREAMBLE, PREAMBLE, p.address, p.own, 0x1C, 0x00, u8::from(on), END]
}

/// Finds the transceiver's answer in what comes from the bus.
#[derive(Default)]
struct Answers {
    /// The message being received, without its preamble; None: between two.
    message: Option<Vec<u8>>,
}

impl Answers {
    /// Takes a byte; done (true) or refused (false) once an answer to `p.own` is complete.
    fn byte(&mut self, p: &CivParams, b: u8) -> Option<bool> {
        match (b, &mut self.message) {
            (PREAMBLE, m) => *m = Some(Vec::new()),
            (END, m) => {
                let m = m.take()?;
                return match m[..] {
                    [to, from, code] if (to, from) == (p.own, p.address) => match code {
                        DONE => Some(true),
                        REFUSED => Some(false),
                        _ => None,
                    },
                    _ => None,
                };
            }
            (_, Some(m)) if m.len() < MAX_MESSAGE => m.push(b),
            (_, m) => *m = None,
        }
        None
    }
}

/// The serial port of the interface.
pub(crate) trait Bus: Read + Write + Send {
    /// Forgets what has come so far.
    fn discard(&mut self) -> io::Result<()>;
}

impl Bus for Box<dyn serialport::SerialPort> {
    fn discard(&mut self) -> io::Result<()> {
        self.clear(serialport::ClearBuffer::Input).map_err(io::Error::from)
    }
}

/// An open interface.
pub(crate) struct Civ {
    pub(crate) bus: Box<dyn Bus>,
    pub(crate) params: CivParams,
}

impl Civ {
    /// Keys the transmitter or lets it go; an error if the transceiver does not confirm it.
    /// After one keying is taken back: the transceiver may have done it all the same.
    pub(crate) fn set(&mut self, on: bool) -> io::Result<()> {
        let done = self.command(on, if on { TRIES_ON } else { TRIES_OFF });
        if on && done.is_err() {
            let _ = self.command(false, TRIES_OFF);
        }
        done
    }

    fn command(&mut self, on: bool, tries: u32) -> io::Result<()> {
        let address = self.params.address;
        let mut result = Ok(());
        for _ in 0..tries {
            result = match self.attempt(on) {
                Ok(Some(true)) => return Ok(()),
                Ok(Some(false)) => {
                    let text = format!("the transceiver {address:02X}h refuses the PTT (CI-V)");
                    Err(io::Error::other(text))
                }
                Ok(None) => {
                    let text = format!("the transceiver {address:02X}h does not answer (CI-V)");
                    Err(io::Error::new(ErrorKind::NotConnected, text))
                }
                // (an error of the port may pass: the transmitter must go off)
                Err(e) => Err(e),
            };
        }
        result
    }

    /// Sends the message once; its answer.
    fn attempt(&mut self, on: bool) -> io::Result<Option<bool>> {
        self.bus.discard()?;
        self.bus.write_all(&ptt_message(&self.params, on))?;
        self.bus.flush()?;
        self.answer()
    }

    /// The answer; None: there is none in time.
    fn answer(&mut self) -> io::Result<Option<bool>> {
        let until = Instant::now() + ANSWER;
        let mut answers = Answers::default();
        let mut buf = [0; 32];
        while Instant::now() < until {
            let n = match self.bus.read(&mut buf) {
                Ok(n) => n,
                Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => 0,
                Err(e) => return Err(e),
            };
            for &b in &buf[..n] {
                if let Some(done) = answers.byte(&self.params, b) {
                    return Ok(Some(done));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// A transceiver on a bus that echoes.
    #[derive(Default)]
    struct Radio {
        transmitting: bool,
        /// How many of the next messages get lost.
        lost: u32,
        /// How many answers get lost.
        silent: u32,
        refuses: bool,
        /// How many of the next writes fail.
        broken: u32,
        to_read: VecDeque<u8>,
        messages: Vec<Vec<u8>>,
    }

    struct Line(Arc<Mutex<Radio>>);

    impl Read for Line {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut r = self.0.lock().unwrap();
            // (in pieces, as from a serial port)
            match r.to_read.pop_front() {
                Some(b) => {
                    buf[0] = b;
                    Ok(1)
                }
                None => {
                    std::thread::sleep(Duration::from_millis(1));
                    Err(ErrorKind::TimedOut.into())
                }
            }
        }
    }

    impl Write for Line {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut r = self.0.lock().unwrap();
            if r.broken > 0 {
                r.broken -= 1;
                return Err(ErrorKind::TimedOut.into());
            }
            r.messages.push(buf.to_vec());
            r.to_read.extend(buf);
            if r.lost > 0 {
                r.lost -= 1;
                return Ok(buf.len());
            }
            // the frequency, told to everyone
            r.to_read.extend([0xFE, 0xFE, 0x00, 0xA4, 0x00, 0x00, 0x50, 0x43, 0x01, 0x00, 0xFD]);
            let code = if r.refuses {
                REFUSED
            } else {
                r.transmitting = buf[6] == 1;
                DONE
            };
            if r.silent > 0 {
                r.silent -= 1;
            } else {
                r.to_read.extend([0xFE, 0xFE, 0xE0, 0xA4, code, 0xFD]);
            }
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Bus for Line {
        fn discard(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().to_read.clear();
            Ok(())
        }
    }

    fn radio(r: Radio) -> (Civ, Arc<Mutex<Radio>>) {
        let r = Arc::new(Mutex::new(r));
        (Civ { bus: Box::new(Line(r.clone())), params: CivParams::default() }, r)
    }

    #[test]
    fn the_messages_of_the_reference_guide() {
        let p = CivParams::default();
        assert_eq!(ptt_message(&p, true), [0xFE, 0xFE, 0xA4, 0xE0, 0x1C, 0x00, 0x01, 0xFD]);
        assert_eq!(ptt_message(&p, false), [0xFE, 0xFE, 0xA4, 0xE0, 0x1C, 0x00, 0x00, 0xFD]);
    }

    #[test]
    fn echo_and_other_messages_are_no_answers() {
        let p = CivParams::default();
        let run = |bytes: &[u8]| {
            let mut a = Answers::default();
            bytes.iter().find_map(|&b| a.byte(&p, b))
        };
        assert_eq!(run(&ptt_message(&p, true)), None);
        assert_eq!(run(&[0xFE, 0xFE, 0xE0, 0xA4, 0xFB, 0xFD]), Some(true));
        assert_eq!(run(&[0xFE, 0xFE, 0xE0, 0xA4, 0xFA, 0xFD]), Some(false));
        // of another transceiver, to another program
        assert_eq!(run(&[0xFE, 0xFE, 0xE0, 0x94, 0xFB, 0xFD]), None);
        assert_eq!(run(&[0xFE, 0xFE, 0xE1, 0xA4, 0xFB, 0xFD]), None);
        // the end of something, noise, a message broken off
        assert_eq!(run(&[0xA4, 0xFB, 0xFD, 0xFE, 0xE0, 0xFE, 0xE0, 0xA4, 0xFB, 0xFD]), Some(true));
        let mut long = vec![0xFE, 0xFE];
        long.extend([1; 1000]);
        long.push(0xFD);
        assert_eq!(run(&long), None);
    }

    #[test]
    fn keyed_and_let_go() {
        let (mut civ, r) = radio(Radio::default());
        civ.set(true).unwrap();
        assert!(r.lock().unwrap().transmitting);
        civ.set(false).unwrap();
        assert!(!r.lock().unwrap().transmitting);
        assert_eq!(r.lock().unwrap().messages.len(), 2);
    }

    /// Whatever is lost or refused, the transmitter goes off.
    #[test]
    fn the_transmitter_goes_off_after_errors() {
        let (mut civ, r) = radio(Radio::default());
        civ.set(true).unwrap();
        r.lock().unwrap().lost = 3;
        civ.set(false).unwrap();
        assert!(!r.lock().unwrap().transmitting);
        // the port fails for a moment
        civ.set(true).unwrap();
        r.lock().unwrap().broken = 2;
        civ.set(false).unwrap();
        assert!(!r.lock().unwrap().transmitting);
        // keyed, but not confirmed: an error, and taken back
        r.lock().unwrap().silent = TRIES_ON;
        let e = civ.set(true).unwrap_err();
        assert!(e.to_string().contains("A4h does not answer"), "{e}");
        assert!(!r.lock().unwrap().transmitting);
        r.lock().unwrap().refuses = true;
        let e = civ.set(true).unwrap_err();
        assert!(e.to_string().contains("refuses"), "{e}");
        assert_eq!(r.lock().unwrap().messages.last().unwrap()[6], 0);
    }

    /// A wrong address or no transceiver: told when the device opens (it lets go first).
    #[test]
    fn no_transceiver_is_an_error() {
        let (mut civ, _r) = radio(Radio { lost: 99, ..Default::default() });
        assert_eq!(civ.set(false).unwrap_err().kind(), ErrorKind::NotConnected);
    }
}
