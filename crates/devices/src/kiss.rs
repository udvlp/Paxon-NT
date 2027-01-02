//! KISS: frames between FEND bytes, FEND and FESC in the data escaped. The first byte of a frame
//! names the port of the TNC (high nibble) and the command (low nibble): 0 data, 1..5
//! parameters, 6 SetHardware, 0xFF leaves KISS mode.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::line::Peers;
use crate::tnc::{Output, Pending, Protocol, TncParams};
use crate::{ChannelAccess, Detail, DeviceStatus, FramesOut, KissChecksum};

pub mod checksum;
pub mod mode;

use mode::{Answer, PromptWatch, Steps};

pub const FEND: u8 = 0xC0;
pub const FESC: u8 = 0xDB;
pub const TFEND: u8 = 0xDC;
pub const TFESC: u8 = 0xDD;

/// Commands (low nibble of the type byte).
pub const CMD_DATA: u8 = 0;
pub const CMD_TXDELAY: u8 = 1;
pub const CMD_PERSISTENCE: u8 = 2;
pub const CMD_SLOTTIME: u8 = 3;
pub const CMD_TXTAIL: u8 = 4;
pub const CMD_FULLDUPLEX: u8 = 5;
pub const CMD_SETHARDWARE: u8 = 6;
/// A data frame with two bytes in front that the TNC sends back once it has gone out (ACKMODE).
pub const CMD_ACK_DATA: u8 = 0x0C;
/// Leaves KISS mode (the whole type byte, for every port), see [`mode`].
pub const CMD_RETURN: u8 = 0xFF;

/// A received frame longer than this is discarded (AX.25 with 256 bytes of data and eight
/// digipeaters is 330 bytes).
pub const MAX_FRAME: usize = 400;

/// SetHardware query for the name and version of the TNC. Direwolf (1.7 and later) answers
/// with a SetHardware frame "DIREWOLF 1.7"; other TNCs ignore it.
pub const TNC_QUERY: &[u8] = b"TNC:";

/// One KISS frame for `port` (0..15). The type byte is escaped as well: port 12 gives FEND.
pub fn encode(port: u8, command: u8, data: &[u8]) -> Vec<u8> {
    debug_assert!(port < 16 && command < 16, "KISS port {port}, command {command}");
    escape(((port as u32) << 4 | command as u32) as u8, data)
}

/// One data frame for `port` with `checksum` (a port above its [`KissChecksum::max_port`] has
/// none).
pub fn encode_data(port: u8, checksum: KissChecksum, frame: &[u8]) -> Vec<u8> {
    let checksum = checksum.for_port(port.into());
    if checksum.is_none() {
        return encode(port, CMD_DATA, frame);
    }
    let mut data = Vec::with_capacity(frame.len() + 3);
    data.push(port << 4 | checksum::mark(checksum));
    data.extend_from_slice(frame);
    checksum::append(checksum, &mut data);
    escape(data[0], &data[1..])
}

/// A data frame for `port` whose end the TNC is to tell with `id`; the same without a frame is
/// what it answers.
pub fn encode_ack(port: u8, id: [u8; 2], frame: &[u8]) -> Vec<u8> {
    encode(port, CMD_ACK_DATA, &[&id, frame].concat())
}

/// The type byte `kind` and `data`, escaped, between two FEND.
pub(crate) fn escape(kind: u8, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 * data.len() + 4);
    out.push(FEND);
    for &b in std::iter::once(&kind).chain(data) {
        match b {
            FEND => out.extend_from_slice(&[FESC, TFEND]),
            FESC => out.extend_from_slice(&[FESC, TFESC]),
            _ => out.push(b),
        }
    }
    out.push(FEND);
    out
}

/// The parameters Paxon sends to the TNC after opening the port (when `send_params` is set):
/// TXDELAY, persistence, slot time, TXTAIL, full duplex.
pub fn init_sequence(p: &TncParams) -> Vec<u8> {
    let port = p.kiss_port;
    let mut out = encode(port, CMD_TXDELAY, &[p.tx_delay]);
    out.extend(encode(port, CMD_PERSISTENCE, &[p.persistence]));
    out.extend(encode(port, CMD_SLOTTIME, &[p.slot_time]));
    out.extend(encode(port, CMD_TXTAIL, &[p.tx_tail]));
    out.extend(encode(port, CMD_FULLDUPLEX, &[p.full_duplex as u8]));
    out
}

/// Takes the bytes from the TNC apart at the FEND and resolves the escapes.
#[derive(Debug, Clone, Default)]
pub(crate) struct Deframer {
    frame: Vec<u8>,
    escape: bool,
    overflow: bool,
}

impl Deframer {
    /// Feeds a byte. A FEND gives what stands before it, unless that is nothing or longer than
    /// [`MAX_FRAME`].
    pub(crate) fn input(&mut self, b: u8) -> Option<Vec<u8>> {
        if b == FEND {
            let whole = std::mem::take(self);
            return (!whole.overflow && !whole.frame.is_empty()).then_some(whole.frame);
        }
        if b == FESC {
            self.escape = true;
            return None;
        }
        let c = match b {
            TFEND if self.escape => FEND,
            TFESC if self.escape => FESC,
            _ => b,
        };
        self.escape = false;
        if self.frame.len() <= MAX_FRAME {
            self.frame.push(c);
        } else {
            self.overflow = true;
        }
        None
    }
}

/// Takes the bytes from the TNC apart: data frames of one port.
#[derive(Debug, Clone, Default)]
pub struct Decoder {
    port: u8,
    checksum: KissChecksum,
    /// Frames of our port whose checksum did not fit.
    damaged: u64,
    deframer: Deframer,
}

impl Decoder {
    pub fn new(port: u8) -> Self {
        Decoder { port, ..Default::default() }
    }

    /// For a TNC that sends its data frames with `checksum`: it is checked and taken off, a
    /// frame it does not fit is dropped. A frame without its mark still passes (a SMACK TNC
    /// starts with plain KISS).
    pub fn with_checksum(port: u8, checksum: KissChecksum) -> Self {
        Decoder { checksum: checksum.for_port(port.into()), ..Decoder::new(port) }
    }

    /// Frames of our port dropped for a wrong checksum.
    pub fn damaged(&self) -> u64 {
        self.damaged
    }

    /// The frame `frame` that has come, if it is one of our port: its command and what follows
    /// the type byte.
    fn whole<'a>(&mut self, frame: &'a [u8]) -> Option<(u8, &'a [u8])> {
        if frame.len() < 2 {
            return None;
        }
        let kind = frame[0];
        let mark = checksum::mark(self.checksum);
        // only data frames carry a checksum
        if mark != 0 && kind == self.port << 4 | mark {
            if !checksum::fits(self.checksum, frame) {
                self.damaged += 1;
                return None;
            }
            return Some((CMD_DATA, &frame[1..frame.len() - 2]));
        }
        (kind >> 4 == self.port).then(|| (kind & 0x0F, &frame[1..]))
    }

    /// Feeds bytes; the data frames of our port (without the type byte) go to `frames`.
    /// Parameters and the like are not for the host.
    pub fn input(&mut self, data: &[u8], mut frames: impl FnMut(Vec<u8>)) {
        self.input_all(data, |command, f| {
            if command == CMD_DATA {
                frames(f);
            }
        });
    }

    /// Feeds bytes; every frame of our port goes to `frames` with its command (the low nibble
    /// of the type byte) and without the type byte.
    pub fn input_all(&mut self, data: &[u8], mut frames: impl FnMut(u8, Vec<u8>)) {
        for &b in data {
            if let Some(frame) = self.deframer.input(b)
                && let Some((command, f)) = self.whole(&frame)
            {
                frames(command, f.to_vec());
            }
        }
    }
}

/// Takes the bytes of a program apart that uses Paxon as its TNC (the server's side): the data
/// frames of all ports, also those whose end it wants to be told (ACKMODE). Parameters and the
/// like are passed over, the devices have their own.
#[derive(Debug, Clone, Default)]
pub struct ServerDecoder {
    deframer: Deframer,
}

impl ServerDecoder {
    /// Feeds bytes; every data frame goes to `frames` with its port (0..15) and the ID to be
    /// answered with ([`encode_ack`]) once it has gone out, without the type byte.
    pub fn input(&mut self, data: &[u8], mut frames: impl FnMut(u8, Option<[u8; 2]>, Vec<u8>)) {
        for &b in data {
            let Some(frame) = self.deframer.input(b) else { continue };
            let Some((kind, f)) = frame.split_first() else { continue };
            let (id, f) = match kind & 0x0F {
                CMD_DATA => (None, f),
                CMD_ACK_DATA => match f.split_first_chunk() {
                    Some((id, f)) => (Some(*id), f),
                    None => continue,
                },
                _ => continue,
            };
            if !f.is_empty() {
                frames(kind >> 4, id, f.to_vec());
            }
        }
    }
}

/// The name and version of the TNC in an answer to [`TNC_QUERY`] ("DIREWOLF 1.7", also with
/// "TNC:" in front); None for an empty answer.
pub fn tnc_answer(data: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(data);
    let text = text.strip_prefix("TNC:").unwrap_or(&text).trim();
    let name: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
    (!name.is_empty()).then_some(name)
}

/// KISS for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Kiss {
    params: TncParams,
    decoder: Decoder,
    /// Over TCP to Direwolf: asks for its version and shows it in the status.
    direwolf: bool,
    /// The other devices on the serial port.
    peers: Option<Peers>,
    phase: Phase,
    /// The TNC was switched into KISS last.
    switched: Option<Instant>,
    prompt: PromptWatch,
    /// What the TNC has answered to the lines, for the log.
    answer: Answer,
    /// Frames that wait until the TNC is in KISS again.
    held: Vec<Vec<u8>>,
    /// When what was sent is off the air (estimated).
    busy_until: Option<Instant>,
    dama: bool,
    /// The TNC is asked to tell when a frame has gone out ([`TncParams::ack`]); None: it is
    /// not, or has never answered.
    acks: Option<Acks>,
    /// The TNC has been in KISS since the device was opened.
    running: bool,
}

/// The frames whose end the TNC has yet to tell (ACKMODE).
#[derive(Debug, Clone, Default)]
struct Acks {
    /// The number of the last frame.
    last: u16,
    /// Their numbers and how long they are on the air, in order.
    open: VecDeque<(u16, Duration)>,
    /// Since when the first of them can be on its way.
    since: Option<Instant>,
    /// The TNC has answered before.
    known: bool,
    /// How often in a row it has not.
    missed: u32,
}

/// The TNC has this long beyond the time a frame takes on the air to tell of it: the channel
/// may be busy.
const ACK_WAIT: Duration = Duration::from_secs(30);
/// A TNC that has answered before may fail to so often in a row.
const ACK_MISSED: u32 = 3;

impl Acks {
    /// The number for the next frame.
    fn next(&mut self, air: Duration, now: Instant) -> [u8; 2] {
        self.last = self.last.wrapping_add(1);
        if self.open.is_empty() {
            self.since = Some(now);
        }
        self.open.push_back((self.last, air));
        self.last.to_be_bytes()
    }

    /// The TNC tells of the frame `id`: how many have gone out with it. The answers to those
    /// before it have been lost.
    fn told(&mut self, id: u16, now: Instant) -> Option<usize> {
        let at = self.open.iter().position(|(n, _)| *n == id)?;
        self.open.drain(..=at);
        self.since = Some(now);
        (self.known, self.missed) = (true, 0);
        Some(at + 1)
    }

    /// The time until the answer for the first frame is overdue.
    fn left(&self, now: Instant) -> Option<Duration> {
        let (_, air) = self.open.front()?;
        Some((self.since? + *air + ACK_WAIT).saturating_duration_since(now))
    }

    /// The answer is overdue: whether the TNC gets another chance.
    fn overdue(&mut self) -> bool {
        self.missed += 1;
        self.known && self.missed < ACK_MISSED
    }
}

/// What the TNC is doing.
#[derive(Debug, Clone)]
enum Phase {
    Running,
    /// It is switched into KISS ([`TncParams::mode`]).
    Entering(Steps),
    /// The device closes: it is switched out of KISS.
    Leaving(Steps),
}

/// A TNC that falls back into its command mode is switched into KISS again after this long at
/// the earliest: one that does not know the lines is not written to for ever.
pub(crate) const SWITCH_AGAIN: Duration = Duration::from_secs(30);
/// Frames kept while the TNC is switched into KISS again.
const MAX_HELD: usize = 100;

impl Kiss {
    pub fn new(params: &TncParams) -> Self {
        let decoder = Decoder::with_checksum(params.kiss_port, params.checksum);
        let checksum = params.checksum.for_port(params.kiss_port.into());
        let acks = (params.ack && checksum.is_none()).then(Acks::default);
        Kiss {
            params: params.clone(),
            decoder,
            direwolf: false,
            peers: None,
            phase: Phase::Running,
            switched: None,
            prompt: PromptWatch::default(),
            answer: Answer::default(),
            held: Vec::new(),
            busy_until: None,
            dama: false,
            acks,
            running: false,
        }
    }

    /// KISS to Direwolf over TCP; `params.port` is the address "host:port".
    pub fn direwolf(params: &TncParams) -> Self {
        Kiss { direwolf: true, ..Kiss::new(params) }
    }

    /// Switches the TNC into KISS with the lines of the settings, at the start or `again`. On a
    /// shared port one device does it, the others wait for the time it takes.
    fn enter(&mut self, again: bool, now: Instant, out: &mut Output) {
        let mode = &self.params.mode;
        let mine = self.peers.as_ref().is_none_or(|p| p.switches(again));
        let steps = if mine {
            out.debug(format!("KISS einschalten: {}", mode.init.join(" | ")));
            Steps::enter(mode, now)
        } else {
            Steps::enter_elsewhere(mode, now)
        };
        self.phase = Phase::Entering(steps);
        self.switched = Some(now);
        self.prompt = PromptWatch::default();
        self.answer = Answer::default();
    }

    /// Tells the TNC its parameters, if the settings say so.
    fn send_params(&self, out: &mut Output) {
        if self.params.send_params {
            out.write.extend(init_sequence(&self.params));
            if self.dama {
                out.write.extend(dama_sequence(&self.params, true));
            }
        }
    }

    /// The TNC is in KISS: its parameters, and the frames that waited.
    fn begin(&mut self, now: Instant, out: &mut Output) {
        self.phase = Phase::Running;
        self.decoder = Decoder::with_checksum(self.params.kiss_port, self.params.checksum);
        self.send_params(out);
        if let Some(a) = &mut self.acks {
            // (what a TNC had that has started afresh is lost)
            out.frames_out.push(match self.running {
                false => FramesOut::Begin,
                true => FramesOut::Sent(a.open.len()),
            });
            a.open.clear();
        }
        self.running = true;
        let held = std::mem::take(&mut self.held);
        if !held.is_empty() {
            self.send(&held, now, out);
        }
    }

    /// The TNC does not tell when a frame has gone out: the frames count as gone, and if it has
    /// never told (or has stopped to) it gets plain KISS until the device is opened again. They
    /// are not sent again: they may well be on the air.
    fn acks_overdue(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        let a = self.acks.as_mut()?;
        let left = a.left(now)?;
        if !left.is_zero() {
            return Some(left);
        }
        if a.overdue() {
            out.frames_out.push(FramesOut::Sent(a.open.len()));
            a.open.clear();
        } else {
            out.frames_out.push(FramesOut::End);
            out.debug("KISS: der TNC meldet das Sendeende nicht (ACKMODE), weiter ohne");
            self.acks = None;
        }
        None
    }

    /// The timers: the steps into KISS and out of it, and the prompt of a TNC that has fallen
    /// back into its command mode.
    fn timers(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        match &mut self.phase {
            Phase::Entering(steps) => {
                if let Some(wait) = steps.step(now, &mut out.write) {
                    return Some(wait);
                }
                for line in self.answer.take() {
                    out.debug(format!("TNC: {line}"));
                }
                self.begin(now, out);
                None
            }
            Phase::Leaving(steps) => {
                let wait = steps.step(now, &mut out.write);
                if wait.is_none() {
                    self.phase = Phase::Running;
                }
                wait
            }
            Phase::Running => {
                let acks = self.acks_overdue(now, out);
                let prompt = self.prompt_due(now, out);
                acks.into_iter().chain(prompt).min()
            }
        }
    }

    /// Switches a TNC into KISS that is back in its command mode.
    fn prompt_due(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        if self.params.mode.init.is_empty() {
            return None;
        }
        let since = self.switched.map_or(SWITCH_AGAIN, |t| now.duration_since(t));
        let wait = self.prompt.due(now)?.max(SWITCH_AGAIN.saturating_sub(since));
        if !wait.is_zero() {
            return Some(wait);
        }
        out.debug("KISS: der TNC ist im Befehlsmodus");
        self.enter(true, now, out);
        self.timers(now, out)
    }
}

impl Protocol for Kiss {
    fn start(&mut self, now: Instant, out: &mut Output) {
        if !self.params.mode.init.is_empty() {
            self.enter(false, now, out);
            return;
        }
        self.begin(now, out);
        if self.direwolf {
            out.write.extend(encode(self.params.kiss_port, CMD_SETHARDWARE, TNC_QUERY));
        }
    }

    /// With lines to send first the device opens once the TNC is in KISS.
    fn start_wait(&self) -> Duration {
        if self.params.mode.init.is_empty() { Duration::ZERO } else { Duration::MAX }
    }

    fn started(&self) -> bool {
        !matches!(self.phase, Phase::Entering(_))
    }

    fn prepare(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        self.timers(now, out)
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        self.timers(now, out)
    }

    fn set_peers(&mut self, peers: Peers) {
        self.peers = Some(peers);
    }

    fn close(&mut self, now: Instant, _out: &mut Output) {
        // the last device on the port, unless the TNC is just being switched
        if self.params.mode.leave
            && self.peers.as_ref().is_none_or(Peers::last_to_leave)
            && matches!(self.phase, Phase::Running)
        {
            self.phase = Phase::Leaving(Steps::leave(&self.params.mode, self.busy_until, now));
        }
    }

    fn pending(&self, _now: Instant) -> Pending {
        match self.phase {
            Phase::Leaving(_) => Pending::Sending,
            _ => Pending::Nothing,
        }
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        match self.phase {
            Phase::Running => self.prompt.input(data, now),
            Phase::Entering(_) => {
                self.answer.input(data);
                return;
            }
            Phase::Leaving(_) => return,
        }
        let direwolf = self.direwolf;
        let address = &self.params.port;
        let damaged = self.decoder.damaged();
        let acks = &mut self.acks;
        self.decoder.input_all(data, |command, f| match command {
            CMD_DATA => out.received(f),
            CMD_ACK_DATA => {
                if let (Some(a), Ok(id)) = (acks.as_mut(), f.try_into())
                    && let Some(n) = a.told(u16::from_be_bytes(id), now)
                {
                    out.frames_out.push(FramesOut::Sent(n));
                }
            }
            CMD_SETHARDWARE if direwolf => {
                if let Some(name) = tnc_answer(&f) {
                    out.debug(format!("TNC: {name}"));
                    let text = format!("{name}, {address}");
                    out.status = Some((DeviceStatus::Ready, Detail::Text(text)));
                }
            }
            _ => {}
        });
        if damaged == 0 && self.decoder.damaged() > 0 {
            out.debug("KISS: Rahmen mit falscher Prüfsumme vom TNC verworfen");
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        if matches!(self.phase, Phase::Entering(_)) {
            let room = MAX_HELD.saturating_sub(self.held.len());
            self.held.extend(frames.iter().take(room).cloned());
            if self.acks.is_some() && frames.len() > room {
                out.frames_out.push(FramesOut::Sent(frames.len() - room));
            }
            return;
        }
        let bytes = frames.iter().map(Vec::len).sum();
        let from = self.busy_until.map_or(now, |t| t.max(now));
        self.busy_until =
            Some(from + mode::air_time(bytes, self.params.tx_delay, self.params.tx_tail));
        let p = &self.params;
        for f in frames {
            out.write.extend(match &mut self.acks {
                Some(a) => {
                    let air = mode::air_time(f.len(), p.tx_delay, p.tx_tail);
                    encode_ack(p.kiss_port, a.next(air, now), f)
                }
                None => encode_data(p.kiss_port, p.checksum, f),
            });
        }
    }

    /// Persistence 255 and slot time 0 under DAMA, the parameters as set afterwards; only
    /// when Paxon sends the parameters (otherwise the TNC keeps its own).
    fn set_dama(&mut self, on: bool, out: &mut Output) {
        self.dama = on;
        if self.params.send_params && matches!(self.phase, Phase::Running) {
            out.write.extend(dama_sequence(&self.params, on));
        }
    }

    /// A TNC takes its parameters at any time; one not in KISS now gets them once it is
    /// (`begin`).
    fn set_access(&mut self, access: ChannelAccess, out: &mut Output) {
        let in_kiss = self.running && matches!(self.phase, Phase::Running);
        if in_kiss && self.dama && self.params.send_params && !access.send_params {
            // (nothing takes the values for DAMA back later)
            out.write.extend(dama_sequence(&self.params, false));
        }
        self.params.set_access(access);
        if in_kiss {
            self.send_params(out);
        }
    }
}

/// The channel access for DAMA (`on`: persistence 255, slot time 0) or as set.
pub fn dama_sequence(p: &TncParams, on: bool) -> Vec<u8> {
    let (persistence, slot_time) = if on { (255, 0) } else { (p.persistence, p.slot_time) };
    let mut out = encode(p.kiss_port, CMD_PERSISTENCE, &[persistence]);
    out.extend(encode(p.kiss_port, CMD_SLOTTIME, &[slot_time]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_sends_on_any_port() {
        let mut wire = encode(0, CMD_DATA, b"one");
        wire.extend(encode(0, CMD_TXDELAY, &[30]));
        wire.extend(encode(12, CMD_DATA, &[FEND, FESC, 1]));
        wire.extend(escape(CMD_RETURN, &[]));
        wire.extend(encode(1, CMD_DATA, &[]));
        wire.extend(encode_ack(3, [FEND, 9], b"two"));
        wire.extend(encode_ack(3, [1, 2], &[]));
        wire.extend(encode(3, CMD_ACK_DATA, &[1]));
        for size in [1, 2, wire.len()] {
            let (mut d, mut got) = (ServerDecoder::default(), Vec::new());
            for piece in wire.chunks(size) {
                d.input(piece, |port, id, f| got.push((port, id, f)));
            }
            let two = (3, Some([FEND, 9]), b"two".to_vec());
            let expected = [(0, None, b"one".to_vec()), (12, None, vec![FEND, FESC, 1]), two];
            assert_eq!(got, expected);
        }
    }

    fn decode_all(port: u8, data: &[u8]) -> Vec<Vec<u8>> {
        let mut v = Vec::new();
        Decoder::new(port).input(data, |f| v.push(f));
        v
    }

    #[test]
    fn encode_escapes() {
        assert_eq!(encode(0, 0, &[1, 2]), [0xC0, 0x00, 1, 2, 0xC0]);
        assert_eq!(
            encode(0, 0, &[0xC0, 0xDB, 0xDC]),
            [0xC0, 0x00, 0xDB, 0xDC, 0xDB, 0xDD, 0xDC, 0xC0]
        );
        // port 12, data: the type byte is FEND
        assert_eq!(encode(12, 0, &[7]), [0xC0, 0xDB, 0xDC, 7, 0xC0]);
        // port 13, data: the type byte is FESC
        assert_eq!(encode(13, 11, &[]), [0xC0, 0xDB, 0xDD, 0xC0]);
    }

    #[test]
    fn init_bytes() {
        // the defaults of Paxon: TXDELAY 25, persistence 63, slot time 10, TXTAIL 3, half duplex
        let p = TncParams::default();
        assert_eq!(
            init_sequence(&p),
            [
                0xC0, 0x01, 25, 0xC0, 0xC0, 0x02, 63, 0xC0, 0xC0, 0x03, 10, 0xC0, 0xC0, 0x04, 3,
                0xC0, 0xC0, 0x05, 0, 0xC0
            ]
        );
        let p =
            TncParams { kiss_port: 2, tx_delay: 0xC0, full_duplex: true, ..TncParams::default() };
        let s = init_sequence(&p);
        assert_eq!(&s[..5], &[0xC0, 0x21, 0xDB, 0xDC, 0xC0]);
        assert_eq!(&s[s.len() - 4..], &[0xC0, 0x25, 1, 0xC0]);
    }

    #[test]
    fn round_trip() {
        let frames: Vec<Vec<u8>> = vec![
            (0..=255).collect(),
            vec![0xC0; 20],
            vec![0xDB, 0xDC, 0xDD, 0xC0],
            b"abcdefghijklmnop".to_vec(),
        ];
        for port in [0u8, 1, 12, 13, 15] {
            let mut wire = Vec::new();
            for f in &frames {
                wire.extend(encode(port, CMD_DATA, f));
            }
            assert_eq!(decode_all(port, &wire), frames, "port {port}");
            // byte by byte
            let mut d = Decoder::new(port);
            let mut got = Vec::new();
            for b in &wire {
                d.input(std::slice::from_ref(b), |f| got.push(f));
            }
            assert_eq!(got, frames);
        }
    }

    #[test]
    fn decoder_filters() {
        let mut wire = vec![0xC0, 0xC0]; // empty frames
        wire.extend(encode(1, CMD_DATA, b"other port"));
        wire.extend(encode(0, CMD_TXDELAY, &[30])); // a parameter echoed back
        wire.extend([0xC0, 0x00, 0xC0]); // only the type byte
        wire.extend(b"noise before FEND");
        wire.extend(encode(0, CMD_DATA, b"mine"));
        assert_eq!(decode_all(0, &wire), vec![b"mine".to_vec()]);
    }

    #[test]
    fn decoder_overflow() {
        // the type byte and MAX_FRAME bytes still pass; one more is too long
        let ok = vec![0x55; MAX_FRAME];
        let long = vec![0x55; MAX_FRAME + 1];
        let mut wire = encode(0, CMD_DATA, &long);
        wire.extend(encode(0, CMD_DATA, &ok));
        assert_eq!(decode_all(0, &wire), vec![ok]);
    }

    #[test]
    fn decoder_passes_commands_of_its_port() {
        let mut wire = encode(0, CMD_SETHARDWARE, b"DIREWOLF 1.7");
        wire.extend(encode(1, CMD_SETHARDWARE, b"other port"));
        wire.extend(encode(0, CMD_DATA, b"data"));
        let mut got = Vec::new();
        Decoder::new(0).input_all(&wire, |c, f| got.push((c, f)));
        assert_eq!(
            got,
            [(CMD_SETHARDWARE, b"DIREWOLF 1.7".to_vec()), (CMD_DATA, b"data".to_vec())]
        );
    }

    /// Direwolf is asked for its version after the parameters; its answer goes into the
    /// status, a KISS TNC that is no Direwolf neither gets the question nor shows an answer.
    #[test]
    fn direwolf_shows_its_version() {
        let now = Instant::now();
        let p = TncParams { port: "localhost:8001".into(), kiss_port: 1, ..TncParams::default() };
        let mut k = Kiss::direwolf(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        let mut expect = init_sequence(&p);
        expect.extend([0xC0, 0x16, b'T', b'N', b'C', b':', 0xC0]);
        assert_eq!(out.write, expect);
        k.input(&encode(1, CMD_SETHARDWARE, b"DIREWOLF 1.7"), now, &mut out);
        let text = Detail::Text("DIREWOLF 1.7, localhost:8001".into());
        assert_eq!(out.status, Some((DeviceStatus::Ready, text)));

        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        assert_eq!(out.write, init_sequence(&p));
        k.input(&encode(1, CMD_SETHARDWARE, b"DIREWOLF 1.7"), now, &mut out);
        assert_eq!(out.status, None);
    }

    #[test]
    fn dama_sends_at_once() {
        let now = Instant::now();
        let p = TncParams::default();
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        out.write.clear();
        k.set_dama(true, &mut out);
        assert_eq!(out.write, [0xC0, 0x02, 0xFF, 0xC0, 0xC0, 0x03, 0x00, 0xC0]);
        out.write.clear();
        k.set_dama(false, &mut out);
        assert_eq!(out.write, [0xC0, 0x02, 63, 0xC0, 0xC0, 0x03, 10, 0xC0]);
        // the TNC keeps its own parameters: nothing sent
        let p = TncParams { send_params: false, ..TncParams::default() };
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        k.set_dama(true, &mut out);
        assert!(out.write.is_empty());
    }

    /// The TNC gets another channel access at once, under DAMA without losing that of DAMA; one
    /// that keeps its own is told nothing, and before the start nothing goes out.
    #[test]
    fn another_channel_access_while_it_runs() {
        let now = Instant::now();
        let access = |tx_tail, send_params| ChannelAccess {
            tx_delay: 30,
            persistence: 100,
            slot_time: 5,
            tx_tail,
            full_duplex: false,
            send_params,
            ..Default::default()
        };
        let sent = |k: &mut Kiss, a| {
            let mut out = Output::default();
            k.set_access(a, &mut out);
            out.write
        };
        let all = |tail: u8| {
            [[0xC0, 1, 30, 0xC0], [0xC0, 2, 100, 0xC0], [0xC0, 3, 5, 0xC0], [0xC0, 4, tail, 0xC0]]
                .into_iter()
                .chain([[0xC0, 5, 0, 0xC0]])
                .flatten()
                .collect::<Vec<u8>>()
        };
        let mut k = Kiss::new(&TncParams::default());
        assert!(sent(&mut k, access(2, true)).is_empty());
        let mut out = Output::default();
        k.start(now, &mut out);
        assert_eq!(out.write, all(2));
        assert_eq!(sent(&mut k, access(1, true)), all(1));
        k.set_dama(true, &mut out);
        let dama = [0xC0, 2, 0xFF, 0xC0, 0xC0, 3, 0, 0xC0];
        assert_eq!(sent(&mut k, access(2, true)), [&all(2)[..], &dama].concat());
        // the values for DAMA go back before the TNC is on its own
        let as_set = [0xC0, 2, 100, 0xC0, 0xC0, 3, 5, 0xC0];
        assert_eq!(sent(&mut k, access(9, false)), as_set);
        assert!(sent(&mut k, access(1, false)).is_empty());
    }

    /// A UI frame DJ0PN0 > DE0NT0 "Hi" with both checksums, computed with the table of
    /// TheFirmware's SMACK (TFKISS.MAC) and that of Linux's `mkiss`.
    #[test]
    fn data_frames_with_a_checksum() {
        let ui: Vec<u8> = vec![
            0x82, 0xA0, 0xB4, 0x84, 0x62, 0x60, 0xE0, 0x88, 0x8A, 0x40, 0x40, 0x40, 0x40, 0x61,
            0x03, 0xF0, 0x48, 0x69,
        ];
        for (checksum, kind, crc) in
            [(KissChecksum::Smack, 0x80, [0xDF, 0x48]), (KissChecksum::Rmnc, 0x20, [0xB1, 0xD5])]
        {
            let wire = encode_data(0, checksum, &ui);
            assert_eq!(wire, [&[FEND, kind], &ui[..], &crc, &[FEND]].concat());
        }
        // FEND and FESC in the data: the checksum goes over them as they are
        let special = encode_data(0, KissChecksum::Smack, &[0xC0, 0xDB, 0xDC, 0xDD]);
        assert_eq!(special, [0xC0, 0x80, 0xDB, 0xDC, 0xDB, 0xDD, 0xDC, 0xDD, 0xD5, 0x7C, 0xC0]);
    }

    #[test]
    fn a_wrong_checksum_drops_the_frame() {
        let now = Instant::now();
        for (checksum, port) in
            [(KissChecksum::Smack, 0), (KissChecksum::Smack, 7), (KissChecksum::Rmnc, 0)]
        {
            let p = TncParams { kiss_port: port, checksum, ..TncParams::default() };
            let mut k = Kiss::new(&p);
            let mut out = Output::default();
            k.start(now, &mut out);
            // the parameters go without one
            assert_eq!(out.write, init_sequence(&p));
            let f: Vec<u8> = (0..60u8).map(|i| i.wrapping_mul(7)).collect();
            out.write.clear();
            k.send(std::slice::from_ref(&f), now, &mut out);
            let wire = std::mem::take(&mut out.write);
            k.input(&wire, now, &mut out);
            assert_eq!(out.frames, std::slice::from_ref(&f), "{checksum:?}, port {port}");
            // each bit wrong, each byte lost
            let mut out = Output::default();
            for i in 2..wire.len() - 1 {
                for bit in 0..8 {
                    let mut bad = wire.clone();
                    bad[i] ^= 1 << bit;
                    k.input(&bad, now, &mut out);
                }
                let mut bad = wire.clone();
                bad.remove(i);
                k.input(&bad, now, &mut out);
            }
            assert!(out.frames.is_empty(), "{checksum:?}, port {port}");
            assert_eq!(out.debug.len(), 1, "told once");
            // the TNC does not use it (yet), or for another port
            k.input(&encode(port, CMD_DATA, &f), now, &mut out);
            k.input(&encode_data(port ^ 1, checksum, &f), now, &mut out);
            assert_eq!(out.frames, [f], "{checksum:?}, port {port}");
        }
    }

    /// Its mark leaves no room for the high ports: they go without a checksum.
    #[test]
    fn a_checksum_only_on_the_ports_it_leaves() {
        assert_eq!(encode_data(8, KissChecksum::Smack, b"x"), encode(8, CMD_DATA, b"x"));
        assert_eq!(encode_data(1, KissChecksum::Rmnc, b"x"), encode(1, CMD_DATA, b"x"));
        let mut got = Vec::new();
        Decoder::with_checksum(8, KissChecksum::Smack)
            .input(&encode(8, CMD_DATA, b"x"), |f| got.push(f));
        assert_eq!(got, [b"x"]);
    }

    #[test]
    fn tnc_answers() {
        assert_eq!(tnc_answer(b"DIREWOLF 1.8").as_deref(), Some("DIREWOLF 1.8"));
        assert_eq!(tnc_answer(b"TNC:DIREWOLF 1.7\r").as_deref(), Some("DIREWOLF 1.7"));
        assert_eq!(tnc_answer(b"TNC:"), None);
        assert_eq!(tnc_answer(b""), None);
    }

    #[test]
    fn protocol_filters_short_frames() {
        let now = Instant::now();
        let p = TncParams { send_params: false, ..TncParams::default() };
        let mut k = Kiss::new(&p);
        let mut out = Output::default();
        k.start(now, &mut out);
        assert!(out.write.is_empty());
        let long = vec![0x40; 15];
        let mut wire = encode(0, 0, &[0x40; 14]);
        wire.extend(encode(0, 0, &long));
        k.input(&wire, now, &mut out);
        assert_eq!(out.frames, vec![long.clone()]);
        k.send(&[long.clone(), vec![0xC0]], now, &mut out);
        let mut expect = encode(0, 0, &long);
        expect.extend([0xC0, 0x00, 0xDB, 0xDC, 0xC0]);
        assert_eq!(out.write, expect);
    }

    /// A KISS TNC with command lines, its clock and what it was sent.
    struct Run {
        kiss: Kiss,
        now: Instant,
        out: Output,
    }

    impl Run {
        fn new(init: &[&str], exit: &[&str], leave: bool) -> Run {
            let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
            let mode = mode::KissMode { init: lines(init), leave, exit: lines(exit) };
            let params = TncParams { mode, ..Default::default() };
            let mut r =
                Run { kiss: Kiss::new(&params), now: Instant::now(), out: Output::default() };
            r.kiss.start(r.now, &mut r.out);
            r
        }

        /// The steps until nothing is left to do or `limit` has passed: each write with the
        /// milliseconds since the call.
        fn steps(&mut self, limit: u64) -> Vec<(u64, Vec<u8>)> {
            let begun = self.now;
            let mut seen = Vec::new();
            loop {
                let wait = self.kiss.service(self.now, &mut self.out);
                let write = std::mem::take(&mut self.out.write);
                let at = (self.now - begun).as_millis() as u64;
                if !write.is_empty() {
                    seen.push((at, write));
                }
                match wait {
                    Some(w) if at + (w.as_millis() as u64) < limit => self.now += w,
                    _ => return seen,
                }
            }
        }
    }

    const LEAVE: &[u8] = &[0xC0, 0xFF, 0xC0];

    #[test]
    fn lines_before_the_operation() {
        let mut r = Run::new(&["HB 1200", "", "^$C0^$06^$26^$C0", "KISS ON"], &[], false);
        assert!(!r.kiss.started() && r.kiss.start_wait() == Duration::MAX);
        // what the TNC echoes is no frame
        r.kiss.input(b"\xC0\x00not a frame at all\xC0cmd:?EH\r\n", r.now, &mut r.out);
        let steps = r.steps(60_000);
        let init = init_sequence(&r.kiss.params);
        let expected: Vec<(u64, Vec<u8>)> = vec![
            (0, LEAVE.to_vec()),
            (500, b"\r".to_vec()),
            (1000, b"HB 1200\r".to_vec()),
            (1500, b"\r".to_vec()),
            (2000, b"\xC0\x06\x26\xC0\r".to_vec()),
            (2500, b"KISS ON\r".to_vec()),
            (4500, init),
        ];
        assert_eq!(steps, expected);
        assert!(r.kiss.started() && r.out.frames.is_empty());
        assert!(r.out.debug.iter().any(|d| d.ends_with("cmd:?EH")), "{:?}", r.out.debug);
        // without lines the TNC is in KISS
        let r = Run::new(&[], &["X"], true);
        assert!(r.kiss.started());
        assert_eq!(r.out.write, init_sequence(&r.kiss.params));
    }

    /// The TNC was switched off and on: its prompt comes, and nothing after it.
    #[test]
    fn a_tnc_back_in_command_mode_is_switched_again() {
        let mut r = Run::new(&["KISS ON"], &[], false);
        r.steps(60_000);
        r.kiss.input(b"\r\nTNC 1.0\r\ncmd:", r.now, &mut r.out);
        // (a frame ends: the text was in it)
        r.kiss.input(b"\xC0", r.now, &mut r.out);
        assert_eq!(r.steps(60_000), []);
        r.kiss.input(b"\r\ncmd:", r.now, &mut r.out);
        // not before 30 s after the last time (that took 3 s)
        let at = |steps: &[(u64, Vec<u8>)]| steps.first().map(|s| s.0);
        let begun = r.now;
        assert_eq!(at(&r.steps(27_500)), Some(27_000));
        // meanwhile frames wait; DAMA is known when it is through
        r.kiss.send(&[b"0123456789abcdef".to_vec()], r.now, &mut r.out);
        r.kiss.set_dama(true, &mut r.out);
        assert!(r.out.write.is_empty() && !r.kiss.started());
        let last = r.steps(60_000).pop().unwrap().1;
        let mut expected = init_sequence(&r.kiss.params);
        expected.extend(dama_sequence(&r.kiss.params, true));
        expected.extend(encode(0, CMD_DATA, b"0123456789abcdef"));
        assert_eq!(last, expected);
        assert!(r.now - begun < Duration::from_secs(31));
        // no lines: a prompt is nothing to it
        let mut r = Run::new(&[], &[], true);
        r.out.write.clear();
        r.kiss.input(b"cmd:", r.now, &mut r.out);
        assert_eq!(r.steps(60_000), []);
    }

    /// KISS is left once the last frame is off the air, at the latest after six seconds.
    #[test]
    fn leaving_kiss_waits_for_the_transmission() {
        let mut r = Run::new(&[], &["TN 0,0"], true);
        r.out.write.clear();
        r.kiss.send(&[vec![1; 150]], r.now, &mut r.out);
        r.out.write.clear();
        r.kiss.close(r.now, &mut r.out);
        assert_eq!(r.kiss.pending(r.now), Pending::Sending);
        assert!(!r.kiss.waiting(r.now));
        // 1320 bits at 1200 bit/s, 280 ms around them
        let steps = r.steps(60_000);
        assert_eq!(steps, [(1380, LEAVE.to_vec()), (1880, b"TN 0,0\r".to_vec())]);
        assert_eq!(r.kiss.pending(r.now), Pending::Nothing);

        let mut r = Run::new(&[], &[], true);
        r.out.write.clear();
        r.kiss.send(&vec![vec![1; 256]; 20], r.now, &mut r.out);
        r.out.write.clear();
        r.kiss.close(r.now, &mut r.out);
        assert_eq!(r.steps(60_000), [(6000, LEAVE.to_vec())]);

        // not asked for: nothing
        let mut r = Run::new(&[], &["TN 0,0"], false);
        r.kiss.close(r.now, &mut r.out);
        assert_eq!(r.kiss.pending(r.now), Pending::Nothing);
    }

    /// A TNC with ACKMODE and its clock.
    struct AckRun(Run);

    impl AckRun {
        fn new() -> AckRun {
            let params = TncParams { ack: true, kiss_port: 2, ..Default::default() };
            let mut r =
                Run { kiss: Kiss::new(&params), now: Instant::now(), out: Output::default() };
            r.kiss.start(r.now, &mut r.out);
            assert_eq!(r.out.frames_out, [FramesOut::Begin]);
            r.out = Output::default();
            AckRun(r)
        }

        /// Sends `frames` and returns what goes to the TNC.
        fn send(&mut self, frames: &[&[u8]]) -> Vec<u8> {
            let r = &mut self.0;
            let frames: Vec<Vec<u8>> = frames.iter().map(|f| f.to_vec()).collect();
            r.kiss.send(&frames, r.now, &mut r.out);
            std::mem::take(&mut r.out.write)
        }

        /// The TNC tells of the frame `id` on `port`.
        fn told(&mut self, port: u8, id: u16) -> Vec<FramesOut> {
            let r = &mut self.0;
            r.kiss.input(&encode_ack(port, id.to_be_bytes(), &[]), r.now, &mut r.out);
            std::mem::take(&mut r.out.frames_out)
        }

        /// What the device tells while the TNC is silent for `secs`.
        fn silent(&mut self, secs: u64) -> Vec<FramesOut> {
            let r = &mut self.0;
            let until = r.now + Duration::from_secs(secs);
            while let Some(w) = r.kiss.service(r.now, &mut r.out) {
                if r.now + w > until {
                    break;
                }
                r.now += w;
            }
            r.now = until;
            std::mem::take(&mut r.out.frames_out)
        }
    }

    #[test]
    fn a_tnc_tells_when_a_frame_has_gone_out() {
        let mut r = AckRun::new();
        let wire = r.send(&[b"one", &[FEND, 7]]);
        assert_eq!(
            wire,
            [&[FEND, 0x2C, 0, 1][..], b"one", &[FEND, FEND, 0x2C, 0, 2, FESC, TFEND, 7, FEND]]
                .concat()
        );
        assert_eq!(r.told(2, 1), [FramesOut::Sent(1)]);
        assert_eq!(r.told(2, 1), [], "told already");
        assert_eq!(r.told(2, 77), [], "none of ours");
        assert_eq!(r.told(1, 2), [], "another port");
        assert_eq!(r.told(2, 2), [FramesOut::Sent(1)]);
        // an answer gets lost: the next one tells of both
        r.send(&[b"three", b"four", b"five"]);
        assert_eq!(r.told(2, 4), [FramesOut::Sent(2)]);
        assert_eq!(r.told(2, 5), [FramesOut::Sent(1)]);
        // received frames pass
        let frame = vec![0x40; 20];
        r.0.kiss.input(&encode(2, CMD_DATA, &frame), r.0.now, &mut r.0.out);
        assert_eq!(r.0.out.frames, [frame]);
        // the numbers start again
        if let Some(a) = &mut r.0.kiss.acks {
            a.last = u16::MAX;
        }
        r.send(&[b"zero"]);
        assert_eq!(r.told(2, 0), [FramesOut::Sent(1)]);
    }

    /// A TNC that does not know ACKMODE: 30 s after the first frame it gets plain KISS, and the
    /// frames sent are not sent again.
    #[test]
    fn a_tnc_that_never_tells_gets_plain_kiss() {
        let mut r = AckRun::new();
        r.send(&[b"one", b"two"]);
        assert_eq!(r.silent(30), [], "the channel may be busy");
        assert_eq!(r.silent(1), [FramesOut::End]);
        assert!(r.0.out.write.is_empty() && r.0.out.debug.len() == 1, "{:?}", r.0.out);
        assert_eq!(r.send(&[b"three"]), encode(2, CMD_DATA, b"three"));
        assert_eq!(r.told(2, 1), []);
        assert_eq!(r.silent(600), []);
        // until it is opened again
        assert!(AckRun::new().send(&[b"x"]).starts_with(&[FEND, 0x2C]));
    }

    /// One that has told before may miss some; the frames count as gone.
    #[test]
    fn a_tnc_that_has_told_gets_another_chance() {
        let mut r = AckRun::new();
        r.send(&[b"one"]);
        assert_eq!(r.silent(20), []);
        assert_eq!(r.told(2, 1), [FramesOut::Sent(1)], "late");
        for n in [2, 3] {
            r.send(&[b"x", b"y"]);
            assert_eq!(r.silent(40), [FramesOut::Sent(2)], "{n}");
        }
        r.send(&[b"z"]);
        assert_eq!(r.told(2, 6), [FramesOut::Sent(1)]);
        for _ in [1, 2] {
            r.send(&[b"x"]);
            assert_eq!(r.silent(40), [FramesOut::Sent(1)]);
        }
        r.send(&[b"x"]);
        assert_eq!(r.silent(40), [FramesOut::End]);
    }

    /// The TNC is switched into KISS again: what it had is lost, and what waits meanwhile
    /// beyond the room there is.
    #[test]
    fn a_tnc_that_starts_afresh_tells_of_what_it_gets_then() {
        let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        let mode = mode::KissMode { init: lines(&["KISS ON"]), ..Default::default() };
        let params = TncParams { ack: true, mode, ..Default::default() };
        let mut r = Run { kiss: Kiss::new(&params), now: Instant::now(), out: Output::default() };
        r.kiss.start(r.now, &mut r.out);
        r.steps(60_000);
        assert_eq!(std::mem::take(&mut r.out.frames_out), [FramesOut::Begin]);
        r.now += SWITCH_AGAIN;
        r.kiss.send(&[b"one".to_vec(), b"two".to_vec()], r.now, &mut r.out);
        r.kiss.input(b"\r\ncmd:", r.now, &mut r.out);
        while r.kiss.started() {
            r.now += r.kiss.service(r.now, &mut r.out).unwrap_or_default();
        }
        r.kiss.send(&vec![b"held".to_vec(); MAX_HELD + 1], r.now, &mut r.out);
        r.steps(5000);
        assert_eq!(r.out.frames_out, [FramesOut::Sent(1), FramesOut::Sent(2)]);
        assert_eq!(r.kiss.acks.as_ref().unwrap().open.len(), MAX_HELD);
    }

    /// With a checksum there is no ACKMODE: the numbers would not be covered by it.
    #[test]
    fn no_ackmode_with_a_checksum() {
        let p = TncParams { ack: true, checksum: KissChecksum::Smack, ..Default::default() };
        assert!(Kiss::new(&p).acks.is_none());
        assert!(Kiss::new(&TncParams { kiss_port: 8, ..p }).acks.is_some(), "it has none there");
    }
}
