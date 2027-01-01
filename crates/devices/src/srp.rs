//! SRP, the Serial Ring Protocol of DL1GJI, whose master (X)NET calls SRPM: several TNCs hang
//! in a ring on one serial port, as with 6PACK, but do the channel access themselves, as with
//! KISS. A device serves one radio port of the ring, [`TncParams::kiss_port`] (0..15); the
//! devices of the other ports share the serial port with it ([`crate::line`]).
//!
//! Frames stand between FEND with the escapes of KISS. The first byte names the port, the
//! second is the code:
//! - Data: port + 0x80, 0, AX.25 without FCS, a CRC (low byte first). The CRC is that of SMACK
//!   over the AX.25 bytes alone, from a start value of its own for each port. Without the 0x80
//!   there is no CRC.
//! - Commands and reports: port, code, parameters; never with a CRC.
//! - State: 0xFF, 0x10, 0 from the host, every second. Each TNC takes the last byte as the
//!   number of its first port and adds the number of its ports: what comes back is the number
//!   of ports in the ring, and the order in the ring numbers them.
//!
//! One of the devices on the serial port asks for the state, all read the answer. Each sends its
//! parameters after the first answer, and with the next one after a TNC has reported a reset or
//! the number of ports has changed. To a port the ring does not have nothing is sent, and
//! nothing is taken from it: such frames run round the ring and come back.
//!
//! A TNC that has to be switched into the protocol first gets the lines of
//! [`TncParams::mode`] when the ring does not answer, at the start and later: the modems of SCS
//! are in KISS after them and find SRP with the first question. A ring that answers is left
//! alone. When the last device closes, the ring leaves KISS if the settings say so.
//!
//! TNCs with this protocol can also ask the host for files (codes 0x30 to 0x36); that is left
//! out on purpose.

use std::time::{Duration, Instant};

use crate::kiss::checksum::crc16;
use crate::kiss::mode::{self, Answer, Steps};
use crate::kiss::{Deframer, SWITCH_AGAIN, escape};
use crate::line::Peers;
use crate::tnc::{Output, Pending, Protocol, TncParams};
use crate::{ChannelAccess, Detail, DeviceStatus};

/// Ports in a ring at most, numbered from 0.
pub const MAX_PORTS: u8 = 16;

/// The first byte of the state frame.
pub const RING: u8 = 0xFF;
/// The mark of a CRC in the first byte of a data frame.
pub const WITH_CRC: u8 = 0x80;

/// Codes (the second byte).
pub const DATA: u8 = 0x00;
pub const TX_DELAY: u8 = 0x01;
pub const PERSISTENCE: u8 = 0x02;
pub const SLOT_TIME: u8 = 0x03;
pub const TX_TAIL: u8 = 0x04;
pub const FULL_DUPLEX: u8 = 0x05;
/// To the TNC: the channel access of a DAMA master (Paxon has it off, see
/// [`Protocol::set_dama`]).
pub const DAMA: u8 = 0x06;
/// From the TNC: a text for the log.
pub const LOG: u8 = 0x06;
/// From the TNC: the baud rate of the modem, four bytes, the highest first.
pub const BAUD_RATE: u8 = 0x07;
/// To the TNC: calibrate for so many minutes.
pub const CALIBRATE: u8 = 0x08;
/// From the TNC: it has been reset, and the version of its program (117: 1.17).
pub const WAS_RESET: u8 = 0x0C;
/// The state of the ring, with [`RING`].
pub const STATE: u8 = 0x10;

/// The state is asked for this often.
const TICK: Duration = Duration::from_secs(1);
/// The ring is taken for dead after this long without an answer. At 9600 baud a full window of
/// long frames before the question takes some seconds.
const SILENCE: Duration = Duration::from_secs(10);
/// After opening, the device thread waits this long for the ring before it reports ready, and
/// the ring has this long to answer before it gets the lines that switch it on.
const START_WAIT: Duration = Duration::from_millis(1500);
/// Characters of a text of the TNC kept for the log.
const MAX_LOG: usize = 80;

/// The start value of the CRC for `port`: the CRC of the lower half of the CRC of the first two
/// bytes.
fn crc_start(port: u8) -> u16 {
    let head = crc16(0, &[port | WITH_CRC, DATA]);
    crc16(0, &[head as u8])
}

/// A data frame (AX.25 without FCS) for `port`, or from it.
pub fn encode_data(port: u8, frame: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(frame.len() + 3);
    data.push(DATA);
    data.extend_from_slice(frame);
    data.extend_from_slice(&crc16(crc_start(port), frame).to_le_bytes());
    escape(port | WITH_CRC, &data)
}

/// The command or report `code` for `port`, or from it.
pub fn encode(port: u8, code: u8, parameters: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(parameters.len() + 1);
    data.push(code);
    data.extend_from_slice(parameters);
    escape(port, &data)
}

/// The state frame: 0 ports from the host, those of the ring in the answer.
pub fn encode_state(ports: u8) -> Vec<u8> {
    encode(RING, STATE, &[ports])
}

/// The parameters of `p` for its port of the ring, with the channel access for DAMA or as set.
fn parameters(p: &TncParams, dama: bool) -> Vec<u8> {
    let mut out = encode(p.kiss_port, TX_DELAY, &[p.tx_delay]);
    out.extend(channel_access(p, dama));
    out.extend(encode(p.kiss_port, TX_TAIL, &[p.tx_tail]));
    out.extend(encode(p.kiss_port, FULL_DUPLEX, &[p.full_duplex as u8]));
    // (another master may have left it on)
    out.extend(encode(p.kiss_port, DAMA, &[0]));
    out
}

/// Persistence 255 and slot time 0 under a DAMA master (`dama`), otherwise as set.
fn channel_access(p: &TncParams, dama: bool) -> Vec<u8> {
    let (persistence, slot_time) = if dama { (255, 0) } else { (p.persistence, p.slot_time) };
    let mut out = encode(p.kiss_port, PERSISTENCE, &[persistence]);
    out.extend(encode(p.kiss_port, SLOT_TIME, &[slot_time]));
    out
}

/// SRP for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Srp {
    params: TncParams,
    /// The port of the ring this device serves.
    port: u8,
    deframer: Deframer,
    /// Ports in the ring by its last answer.
    ports: u8,
    /// The last answer; None: the ring does not answer.
    answered: Option<Instant>,
    /// The parameters go out with the next answer.
    parameters_due: bool,
    /// What the TNC of our port has reported.
    version: Option<u8>,
    baud_rate: Option<u32>,
    /// A frame of our port with a wrong CRC has been noted in the log.
    damage_noted: bool,
    dama: bool,
    next_tick: Instant,
    phase: Phase,
    /// The device has started.
    opened: Instant,
    /// The ring was switched on last.
    switched: Option<Instant>,
    /// That is in the log; again once the ring has answered.
    switch_noted: bool,
    /// What the TNC has answered to the lines.
    answer: Answer,
    /// When what was sent is off the air (estimated).
    busy_until: Option<Instant>,
    /// The state last reported.
    shown: (DeviceStatus, Detail),
    /// The devices of the other ports on the serial port.
    peers: Option<Peers>,
}

/// What the ring is doing.
#[derive(Debug, Clone)]
enum Phase {
    Running,
    /// This device switches it on with the lines of the settings.
    Entering(Steps),
    /// The device closes: the ring leaves KISS.
    Leaving(Steps),
}

impl Srp {
    pub fn new(params: &TncParams) -> Self {
        Srp {
            params: params.clone(),
            port: params.kiss_port.min(MAX_PORTS - 1),
            deframer: Deframer::default(),
            ports: 0,
            answered: None,
            parameters_due: true,
            version: None,
            baud_rate: None,
            damage_noted: false,
            dama: false,
            next_tick: Instant::now(),
            phase: Phase::Running,
            opened: Instant::now(),
            switched: None,
            switch_noted: false,
            answer: Answer::default(),
            busy_until: None,
            // what the device thread shows once the ring has answered
            shown: (DeviceStatus::Ready, Detail::Text(params.ready_text())),
            peers: None,
        }
    }

    /// The ring answers and has the port of this device.
    pub fn in_ring(&self) -> bool {
        self.answered.is_some() && self.port < self.ports
    }

    /// Whether this device asks the ring for its state and switches it on; on a shared serial
    /// port one device does.
    fn asks(&self) -> bool {
        let lines = !self.params.mode.init.is_empty();
        self.peers.as_ref().is_none_or(|p| p.asks(lines))
    }

    /// Switches the ring on with the lines of the settings, if it is due: it does not answer,
    /// and has not got them just now.
    fn enter_if_due(&mut self, now: Instant, out: &mut Output) {
        let mode = &self.params.mode;
        let from = self.switched.map_or(self.opened + START_WAIT, |t| t + SWITCH_AGAIN);
        if mode.init.is_empty() || self.answered.is_some() || now < from || !self.asks() {
            return;
        }
        if !self.switch_noted {
            out.debug(format!("SRP einschalten: {}", mode.init.join(" | ")));
        }
        self.phase = Phase::Entering(Steps::enter(mode, now));
        self.switched = Some(now);
        self.answer = Answer::default();
    }

    /// The timers: the steps that switch the ring on and off, and the question for its state.
    /// How long until the next one.
    fn timers(&mut self, now: Instant, out: &mut Output) -> Duration {
        if let Phase::Running = self.phase {
            self.enter_if_due(now, out);
        }
        match &mut self.phase {
            Phase::Running => {}
            Phase::Entering(steps) => {
                if let Some(wait) = steps.step(now, &mut out.write) {
                    return wait;
                }
                self.phase = Phase::Running;
                let answer = self.answer.take();
                if !std::mem::replace(&mut self.switch_noted, true) {
                    answer.iter().for_each(|line| out.debug(format!("TNC: {line}")));
                }
                self.deframer = Deframer::default();
                self.next_tick = now;
            }
            Phase::Leaving(steps) => {
                if let Some(wait) = steps.step(now, &mut out.write) {
                    return wait;
                }
                // (the device thread ends)
                self.phase = Phase::Running;
                return TICK;
            }
        }
        if now >= self.next_tick {
            if self.asks() {
                out.write.extend(encode_state(0));
            }
            self.next_tick += TICK;
            if self.next_tick <= now {
                // the thread was held up: no catching up
                self.next_tick = now + TICK;
            }
        }
        self.next_tick.saturating_duration_since(now)
    }

    /// The answer of a ring with `ports` ports. None is no answer but the question itself, from
    /// a TNC in its command mode, which echoes, or a ring without a TNC.
    fn state(&mut self, ports: u8, now: Instant, out: &mut Output) {
        if ports == 0 {
            return;
        }
        self.switch_noted = false;
        if self.answered.is_none() {
            self.parameters_due = true;
        } else if ports != self.ports {
            // the numbers may have moved on to other TNCs
            self.parameters_due = true;
            self.version = None;
            self.baud_rate = None;
        }
        self.ports = ports;
        self.answered = Some(now);
        if self.parameters_due && self.in_ring() {
            self.parameters_due = false;
            out.write.extend(parameters(&self.params, self.dama));
        }
    }

    /// The bytes between two FEND.
    fn frame(&mut self, bytes: &[u8], now: Instant, out: &mut Output) {
        let &[first, code, ref rest @ ..] = bytes else { return };
        if first == RING {
            if let (STATE, &[ports]) = (code, rest) {
                self.state(ports, now, out);
            }
            return;
        }
        // a TNC may not know its number yet as it reports a reset, and has several ports: each
        // device sends its parameters again, once the ring is numbered
        if code == WAS_RESET {
            self.parameters_due = true;
        }
        if first & !WITH_CRC != self.port || !self.in_ring() {
            return;
        }
        match (first & WITH_CRC != 0, code) {
            (true, DATA) => {
                if rest.len() > 2 && crc16(crc_start(self.port), rest) == 0 {
                    out.received(rest[..rest.len() - 2].to_vec());
                } else if !self.damage_noted {
                    self.damage_noted = true;
                    out.debug("SRP: Rahmen mit falscher Prüfsumme vom TNC verworfen");
                }
            }
            (false, DATA) => out.received(rest.to_vec()),
            (false, LOG) => {
                let text = String::from_utf8_lossy(rest);
                let text: String = text.chars().filter(|c| !c.is_control()).take(MAX_LOG).collect();
                out.debug(format!("TNC: {}", text.trim()));
            }
            (false, BAUD_RATE) => {
                if let Ok(rate) = rest.try_into() {
                    self.baud_rate = Some(u32::from_be_bytes(rate)).filter(|&r| r > 0);
                }
            }
            (false, WAS_RESET) => self.version = rest.first().copied(),
            _ => {}
        }
    }

    /// The state as the device list shows it: ready with what the TNC has reported.
    fn status(&self) -> (DeviceStatus, Detail) {
        let port = self.params.port.clone();
        if self.answered.is_none() {
            return (DeviceStatus::Init, Detail::TncNoAnswer { port });
        }
        if !self.in_ring() {
            let missing = Detail::NotInRing { port, ring_port: self.port, ports: self.ports };
            return (DeviceStatus::Init, missing);
        }
        let version = self.version.map(|v| format!("TNC {}.{:02}", v / 100, v % 100));
        let rate = self.baud_rate.map(|r| format!("{r} Bd"));
        let told: Vec<String> = version.into_iter().chain(rate).collect();
        let mut text = self.params.ready_text();
        if !told.is_empty() {
            text += &format!(" ({})", told.join(", "));
        }
        (DeviceStatus::Ready, Detail::Text(text))
    }
}

impl Protocol for Srp {
    fn start(&mut self, now: Instant, out: &mut Output) {
        self.opened = now;
        if self.asks() {
            out.write.extend(encode_state(0));
        }
        self.next_tick = now + TICK;
    }

    fn start_wait(&self) -> Duration {
        START_WAIT
    }

    fn started(&self) -> bool {
        self.in_ring()
    }

    fn close(&mut self, now: Instant, _out: &mut Output) {
        // the last device on the port, unless the ring is just being switched on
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
            Phase::Running => {}
            Phase::Entering(_) => return self.answer.input(data),
            Phase::Leaving(_) => return,
        }
        for &b in data {
            if let Some(frame) = self.deframer.input(b) {
                self.frame(&frame, now, out);
            }
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        // what the ring cannot take now is dropped; layer 2 sends it again
        if self.in_ring() {
            let bytes = frames.iter().map(Vec::len).sum();
            let time = mode::air_time(bytes, self.params.tx_delay, self.params.tx_tail);
            self.busy_until = Some(self.busy_until.map_or(now, |t| t.max(now)) + time);
            for f in frames {
                out.write.extend(encode_data(self.port, f));
            }
        }
    }

    fn calibrate(&mut self, minutes: u32, _now: Instant, out: &mut Output) {
        if self.in_ring() {
            out.write.extend(encode(self.port, CALIBRATE, &[minutes.min(255) as u8]));
        }
    }

    /// As with KISS: persistence 255 and slot time 0 while a DAMA master controls the channel.
    /// The code [`DAMA`] of the protocol is for a master, which wants to know when the channel
    /// is free.
    fn set_dama(&mut self, on: bool, out: &mut Output) {
        self.dama = on;
        if self.in_ring() && !self.parameters_due {
            out.write.extend(channel_access(&self.params, on));
        }
    }

    fn set_access(&mut self, access: ChannelAccess, out: &mut Output) {
        self.params.set_access(access);
        if self.in_ring() && !self.parameters_due {
            out.write.extend(parameters(&self.params, self.dama));
        }
    }

    fn set_peers(&mut self, peers: Peers) {
        self.peers = Some(peers);
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        if self.answered.is_some_and(|t| now.duration_since(t) >= SILENCE) {
            self.answered = None;
            // whatever it is when it answers again reports itself anew
            self.version = None;
            self.baud_rate = None;
            out.debug("SRP: TNC antwortet nicht");
        }
        let wait = self.timers(now, out);
        let status = self.status();
        if status != self.shown {
            self.shown = status.clone();
            out.status = Some(status);
        }
        Some(wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SABM+ from TERM to DL9ZZZ over DB0TST* as (X)NET 1.39 sent it to port 1 of a ring, with
    /// the CRC (between the FEND, no byte needs an escape).
    const FROM_XNET: [u8; 27] = [
        0x81, 0x00, 0x88, 0x98, 0x72, 0xb4, 0xb4, 0xb4, 0xe0, 0xa8, 0x8a, 0xa4, 0x9a, 0x40, 0x40,
        0x60, 0x88, 0x84, 0x60, 0xa8, 0xa6, 0xa8, 0xe1, 0x3f, 0x90, 0xbf, 0xc0,
    ];

    fn xnet_frame() -> &'static [u8] {
        &FROM_XNET[2..24]
    }

    fn on_port(port: u8) -> TncParams {
        TncParams { port: "COM3".into(), baudrate: 19200, kiss_port: port, ..TncParams::default() }
    }

    /// Port `port` of a ring that has answered with `ports` ports.
    fn in_ring_of(port: u8, ports: u8, now: Instant) -> Srp {
        let mut s = Srp::new(&on_port(port));
        let mut out = Output::default();
        s.start(now, &mut out);
        assert_eq!(out.write, [0xC0, 0xFF, 0x10, 0, 0xC0]);
        s.input(&encode_state(ports), now, &mut out);
        s
    }

    fn input(s: &mut Srp, data: &[u8], now: Instant) -> Output {
        let mut out = Output::default();
        s.input(data, now, &mut out);
        out
    }

    fn service(s: &mut Srp, now: Instant) -> Output {
        let mut out = Output::default();
        s.service(now, &mut out);
        out
    }

    /// The start values of the author's description.
    #[test]
    fn the_crc_starts_with_the_value_of_the_port() {
        let table = [
            0xE8C1, 0x2800, 0x2800, 0xE8C1, 0x2940, 0xE981, 0xE981, 0x2940, 0x2A80, 0xEA41, 0xEA41,
            0x2A80, 0xEB01, 0x2BC0, 0x2BC0, 0xEB01,
        ];
        let ours: Vec<u16> = (0..MAX_PORTS).map(crc_start).collect();
        assert_eq!(ours, table);
    }

    #[test]
    fn a_data_frame_is_that_of_xnet() {
        let wire = encode_data(1, xnet_frame());
        assert_eq!(wire[0], 0xC0);
        assert_eq!(wire[1..], FROM_XNET);
        let now = Instant::now();
        let mut s = in_ring_of(1, 2, now);
        let out = input(&mut s, &wire, now);
        assert_eq!(out.frames, [xnet_frame()]);
        // of another port, and one the line has damaged
        assert!(input(&mut in_ring_of(0, 2, now), &wire, now).frames.is_empty());
        let mut bad = wire.clone();
        bad[10] ^= 1;
        let out = input(&mut s, &bad, now);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug.len(), 1);
        assert!(input(&mut s, &bad, now).debug.is_empty(), "noted once");
        // without a CRC
        let out = input(&mut s, &encode(1, DATA, xnet_frame()), now);
        assert_eq!(out.frames, [xnet_frame()]);
    }

    /// Another channel access goes out at once, or with the first answer of the ring.
    #[test]
    fn another_channel_access_while_it_runs() {
        let now = Instant::now();
        let mut s = Srp::new(&on_port(1));
        let mut out = Output::default();
        s.start(now, &mut out);
        out.write.clear();
        let access = |tx_delay| ChannelAccess { tx_delay, tx_tail: 1, ..Default::default() };
        let all = |delay| -> Vec<u8> {
            let codes = [[1, delay], [2, 0], [3, 0], [4, 1], [5, 0], [6, 0]];
            codes.iter().flat_map(|c| encode(1, c[0], &c[1..])).collect()
        };
        s.set_access(access(30), &mut out);
        assert!(out.write.is_empty());
        assert_eq!(input(&mut s, &encode_state(2), now).write, all(30));
        s.set_access(access(40), &mut out);
        assert_eq!(out.write, all(40));
    }

    /// The parameters go out with the first answer, and again when a TNC was reset, the ring
    /// has other ports or was away.
    #[test]
    fn parameters_follow_the_state_of_the_ring() {
        let now = Instant::now();
        let mut s = Srp::new(&TncParams { full_duplex: true, ..on_port(1) });
        let mut out = Output::default();
        s.start(now, &mut out);
        assert!(!s.started());
        let answer = encode_state(2);
        let all: Vec<u8> = [[1, 1, 25], [1, 2, 63], [1, 3, 10], [1, 4, 3], [1, 5, 1], [1, 6, 0]]
            .iter()
            .flat_map(|c| encode(c[0], c[1], &c[2..]))
            .collect();
        assert_eq!(input(&mut s, &answer, now).write, all);
        assert!(s.started());
        assert!(input(&mut s, &answer, now).write.is_empty());
        // whichever TNC was reset, with the next answer
        assert!(input(&mut s, &encode(0, WAS_RESET, &[117]), now).write.is_empty());
        assert_eq!(input(&mut s, &answer, now).write, all);
        assert_eq!(input(&mut s, &encode_state(4), now).write, all);
        // away
        let later = now + SILENCE;
        service(&mut s, later);
        assert!(!s.started());
        assert_eq!(input(&mut s, &encode_state(4), later).write, all);
    }

    #[test]
    fn status_names_version_and_baud_rate() {
        let now = Instant::now();
        let mut s = in_ring_of(1, 2, now);
        assert_eq!(service(&mut s, now).status, None, "ready is the device thread's to report");
        input(&mut s, &encode(1, WAS_RESET, &[117]), now);
        input(&mut s, &encode(1, BAUD_RATE, &9600u32.to_be_bytes()), now);
        input(&mut s, &encode(0, BAUD_RATE, &1200u32.to_be_bytes()), now);
        let text = Detail::Text("COM3, 19200 (TNC 1.17, 9600 Bd)".into());
        assert_eq!(service(&mut s, now).status, Some((DeviceStatus::Ready, text)));
        assert_eq!(service(&mut s, now).status, None);
    }

    #[test]
    fn a_silent_ring_and_a_missing_port_are_not_ready() {
        let now = Instant::now();
        let port = || "COM3".to_string();
        let mut s = in_ring_of(2, 2, now);
        assert!(!s.started());
        let missing = Detail::NotInRing { port: port(), ring_port: 2, ports: 2 };
        assert_eq!(service(&mut s, now).status, Some((DeviceStatus::Init, missing)));
        // nothing to it, nothing from it
        let mut out = Output::default();
        s.send(&[xnet_frame().to_vec()], now, &mut out);
        s.calibrate(1, now, &mut out);
        s.set_dama(true, &mut out);
        assert!(out.write.is_empty());
        assert!(input(&mut s, &encode_data(2, xnet_frame()), now).frames.is_empty());

        let mut s = in_ring_of(0, 2, now);
        assert_eq!(service(&mut s, now + SILENCE - TICK).status, None);
        let out = service(&mut s, now + SILENCE);
        let silent = Detail::TncNoAnswer { port: port() };
        assert_eq!(out.status, Some((DeviceStatus::Init, silent)));
        assert_eq!(out.write, encode_state(0), "goes on asking");
    }

    #[test]
    fn asks_every_second() {
        let now = Instant::now();
        let mut s = in_ring_of(0, 1, now);
        let mut out = Output::default();
        assert_eq!(s.service(now, &mut out), Some(TICK));
        assert!(out.write.is_empty());
        assert_eq!(service(&mut s, now + TICK).write, encode_state(0));
        assert!(service(&mut s, now + TICK).write.is_empty());
        // held up: once
        assert_eq!(service(&mut s, now + 5 * TICK).write, encode_state(0));
        assert!(service(&mut s, now + 5 * TICK).write.is_empty());
    }

    /// One device on the serial port asks; another does once that one has gone.
    #[test]
    fn one_device_asks() {
        use crate::line::{self, LineSettings};
        use crate::tnc::{Link, Rts, pipe::pipe};
        let (host_w, _from_host) = pipe();
        let (_to_host, host_r) = pipe();
        let mut link = Some(Link::new(Box::new(host_r), Box::new(host_w)));
        let settings = LineSettings { baudrate: 19200, rts: Rts::On };
        let mut open = |port| {
            line::open("srp-one-asks", settings, port, || {
                link.take().ok_or(crate::OpenError::NoPort)
            })
            .expect("open")
        };
        let (mut first, mut second) = (open(0), open(1));
        let now = Instant::now();
        let ask = |p: Peers| {
            let mut s = Srp::new(&on_port(0));
            s.set_peers(p);
            let mut out = Output::default();
            s.start(now, &mut out);
            (s, out.write == encode_state(0))
        };
        let (mut a, asked) = ask(first.peers.take().unwrap());
        assert!(asked);
        let (mut b, asked) = ask(second.peers.take().unwrap());
        assert!(!asked);
        assert_eq!(service(&mut a, now + TICK).write, encode_state(0));
        assert!(service(&mut b, now + TICK).write.is_empty());
        // a device with lines for the ring comes before one without
        let mut third = open(2);
        let mut c = Srp::new(&with_lines(&["@K"], false));
        c.set_peers(third.peers.take().unwrap());
        let mut out = Output::default();
        c.start(now, &mut out);
        assert_eq!(out.write, encode_state(0));
        assert!(service(&mut a, now + 2 * TICK).write.is_empty());
        assert_eq!(service(&mut c, now + 2 * TICK).write, LEAVE);
        drop(third);
        assert_eq!(service(&mut a, now + 3 * TICK).write, encode_state(0));
        assert!(service(&mut b, now + 3 * TICK).write.is_empty());
        drop(first);
        assert_eq!(service(&mut b, now + 4 * TICK).write, encode_state(0));
    }

    /// A device with lines, not answered yet, `lines` one after the other.
    fn with_lines(lines: &[&str], leave: bool) -> TncParams {
        let init = lines.iter().map(|l| l.to_string()).collect();
        let mode = mode::KissMode { init, leave, exit: vec!["RESTART".into()] };
        TncParams { mode, ..on_port(0) }
    }

    /// Runs the timers from `from` for `time`: each write with the milliseconds since `from`.
    fn steps(s: &mut Srp, from: Instant, time: Duration) -> Vec<(u64, Vec<u8>)> {
        let (mut at, mut seen) = (Duration::ZERO, Vec::new());
        while at < time {
            let mut out = Output::default();
            let wait = s.service(from + at, &mut out).expect("timer");
            if !out.write.is_empty() {
                seen.push((at.as_millis() as u64, out.write));
            }
            at += wait.max(Duration::from_millis(1));
        }
        seen
    }

    const LEAVE: [u8; 3] = mode::LEAVE;

    /// A ring that answers gets no lines; one that does not gets them, at the start and when it
    /// has fallen silent, no more often than every 30 s. No question comes between them.
    #[test]
    fn lines_switch_a_silent_ring_on() {
        let now = Instant::now();
        let params = with_lines(&["@K"], false);
        let mut s = Srp::new(&params);
        s.start(now, &mut Output::default());
        input(&mut s, &encode_state(2), now);
        assert!(steps(&mut s, now + START_WAIT, 3 * TICK).iter().all(|w| w.1 == encode_state(0)));

        let mut s = Srp::new(&params);
        s.start(now, &mut Output::default());
        // its command mode echoes the question: no answer
        input(&mut s, &encode_state(0), now);
        assert!(!s.in_ring());
        let from = now + START_WAIT;
        let mut out = Output::default();
        s.service(from, &mut out);
        assert_eq!(out.write, LEAVE);
        assert_eq!(out.debug, ["SRP einschalten: @K"]);
        assert_eq!(out.status.map(|s| s.0), Some(DeviceStatus::Init));
        input(&mut s, b"\r\ncmd: @K\r\n", from);
        let ask = || encode_state(0);
        let all = steps(&mut s, from, Duration::from_millis(4600));
        let expected =
            [(500, b"\r".to_vec()), (1000, b"@K\r".to_vec()), (3000, ask()), (4000, ask())];
        assert_eq!(all, expected);
        // it does not help: the lines again 30 s after the first time
        let all = steps(&mut s, from + Duration::from_secs(5), Duration::from_secs(27));
        let first = all.iter().find(|w| w.1 != ask()).map(|w| w.0);
        assert_eq!(first, Some(25_000));
        // on now, and off and on again much later
        let later = from + Duration::from_secs(60);
        steps(&mut s, later, TICK);
        input(&mut s, &encode_state(2), later);
        assert!(s.in_ring());
        let silent = service(&mut s, later + SILENCE);
        assert_eq!(silent.write, LEAVE);
        assert!(silent.debug.contains(&"SRP einschalten: @K".to_string()), "{:?}", silent.debug);

        // without lines: questions only
        let mut s = Srp::new(&on_port(0));
        s.start(now, &mut Output::default());
        assert!(steps(&mut s, from, 60 * TICK).iter().all(|w| w.1 == ask()));
    }

    /// The ring leaves KISS once the last frame is off the air; one that is being switched on
    /// does not, and none without the setting.
    #[test]
    fn the_ring_leaves_kiss_at_the_close() {
        let now = Instant::now();
        let closed = |leave| {
            let mut s = Srp::new(&with_lines(&["@K"], leave));
            s.start(now, &mut Output::default());
            input(&mut s, &encode_state(1), now);
            s.send(&[vec![1; 150]], now, &mut Output::default());
            s.close(now, &mut Output::default());
            s
        };
        let mut s = closed(true);
        assert_eq!(s.pending(now), Pending::Sending);
        // 1320 bits at 1200 bit/s, 280 ms around them
        let all = steps(&mut s, now, Duration::from_millis(2300));
        assert_eq!(all, [(1380, LEAVE.to_vec()), (1880, b"RESTART\r".to_vec())]);
        service(&mut s, now + Duration::from_millis(2380));
        assert_eq!(s.pending(now), Pending::Nothing);
        assert_eq!(closed(false).pending(now), Pending::Nothing);

        let mut s = Srp::new(&with_lines(&["@K"], true));
        s.start(now, &mut Output::default());
        service(&mut s, now + START_WAIT);
        s.close(now + START_WAIT, &mut Output::default());
        assert_eq!(s.pending(now), Pending::Nothing);
    }

    #[test]
    fn dama_and_calibration() {
        let now = Instant::now();
        let mut s = in_ring_of(1, 2, now);
        let mut out = Output::default();
        s.set_dama(true, &mut out);
        s.set_dama(false, &mut out);
        s.calibrate(3, now, &mut out);
        let commands: [&[u8]; 5] = [&[2, 255], &[3, 0], &[2, 63], &[3, 10], &[8, 3]];
        let wire: Vec<u8> = commands.iter().flat_map(|c| encode(1, c[0], &c[1..])).collect();
        assert_eq!(out.write, wire);
        // DAMA stays when the parameters go out again
        s.set_dama(true, &mut out);
        input(&mut s, &encode(1, WAS_RESET, &[117]), now);
        let again = input(&mut s, &encode_state(2), now).write;
        let access = encode(1, PERSISTENCE, &[255]);
        assert!(again.windows(access.len()).any(|w| w == access));
    }

    /// Requests of a TNC for files of the computer, and anything else unknown, get no answer.
    #[test]
    fn files_are_not_given_out() {
        let now = Instant::now();
        let mut s = in_ring_of(0, 1, now);
        for code in 0x30..=0x36 {
            assert_eq!(input(&mut s, &encode(0, code, b"/etc/passwd"), now), Output::default());
        }
        assert_eq!(input(&mut s, &[0xC0, 0xC0, 0, 0xC0, 0xFF, 0xC0], now), Output::default());
        let out = input(&mut s, &encode(0, LOG, b"hello\r\n"), now);
        assert_eq!(out.debug, ["TNC: hello"]);
    }
}
