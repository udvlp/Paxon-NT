//! The TNC7multi of IfD Güttner in its FlexNet mode (position 1 of its switch), as the driver
//! `TncLink.dll` (version 0.9) of its maker drives it. Paxon runs layer 2 and the channel access;
//! the TNC keys the transmitter and does HDLC, and takes the settings of its modem ([`Modem`])
//! from the program. In its other positions the TNC speaks KISS or hostmode.
//!
//! Frames stand between FEND with the escapes of KISS. Each starts with a head whose last byte
//! is a check: the exclusive or of the bytes before it and of the length of the head.
//! - Data to the TNC: a number that counts from 1 (7 bits), 0x02 with the bit 8 of the TXDELAY,
//!   the TXDELAY in ms, the check; then AX.25 with its FCS, over which the check does not go.
//! - Commands ([`cmd`]): the code, 0x02, the value (1, 2 or 4 bytes, the lowest first), the
//!   check.
//! - State ([`state`]): 0x80, a byte without a meaning for the driver, the bits, the check.
//! - Data from the TNC: as those to it; the first byte is any but 0x80.
//!
//! The driver asks for nothing: the TNC reports its state by itself. As long as that lacks
//! [`state::SET_UP`], also when the TNC has been switched off in between, it gets its settings;
//! Paxon sends them when the port is opened and every [`SETUP_AGAIN`] until then.
//!
//! The driver works out the check of what it receives but passes over a wrong one, so nothing
//! says that the TNC fills it in as expected: it counts only once one has been right.
//!
//! Not tried with a real TNC so far.

use std::time::{Duration, Instant};

use crate::fcs::{append_fcs, check_fcs};
use crate::kiss::{Deframer, FEND, escape};
use crate::queue::{Queue, expired_note};
use crate::sixpack::Rng;
use crate::tnc::{Output, Protocol, TncParams};
use crate::{Detail, DeviceStatus};

/// The speed of the serial port of a new device: that of the TNC on the USB from its firmware
/// 1.22 on (before 115200; on RS232 38400).
pub const BAUDRATE: u32 = 460_800;
/// The speeds of the modem on the air that the driver offers.
pub const RATES: [u32; 14] = [
    1200, 2400, 3600, 4800, 7200, 9600, 14400, 19200, 28800, 38400, 57600, 76800, 102_400, 115_200,
];
/// The highest TXDELAY, ms.
pub const MAX_TX_DELAY: u16 = 511;

/// The commands to the TNC.
pub mod cmd {
    /// The LEDs ([`super::LED_CON`], [`super::LED_STA`]).
    pub const LED: u8 = 0x80;
    /// TXDELAY, ms (two bytes).
    pub const TX_DELAY: u8 = 0x81;
    /// The receiver is mute for so many ms after sending.
    pub const MUTE: u8 = 0x84;
    pub const FULL_DUPLEX: u8 = 0x85;
    /// The speed of the modem, bit/s (four bytes); the driver sends it with both codes,
    /// presumably one for each direction.
    pub const RATE: u8 = 0x86;
    pub const RATE_TOO: u8 = 0x87;
    /// The voltage of the modulation, 10 mV peak to peak.
    pub const MODULATION: u8 = 0x89;
    /// The number of the filter of the modulation.
    pub const TX_FILTER: u8 = 0x8A;
}

/// The bits of a state. The driver hands them on to FlexNet, which knows them from its own
/// driver for 6PACK.
pub mod state {
    /// The first byte of the frame.
    pub const HEAD: u8 = 0x80;
    /// A frame is being received or on its way to the computer.
    pub const RECEIVING: u8 = 0x02;
    /// The channel is busy.
    pub const DCD: u8 = 0x04;
    /// The TNC has frames to send or sends.
    pub const SENDING: u8 = 0x08;
    /// The TNC has its settings.
    pub const SET_UP: u8 = 0x80;
}

pub const LED_CON: u8 = 0x20;
pub const LED_STA: u8 = 0x10;

/// The second byte of all the driver sends.
const TO_TNC: u8 = 0x02;
/// The bytes in front of a frame.
const HEAD: usize = 4;
/// The settings go out again after this long while the TNC does not report that it has them.
pub const SETUP_AGAIN: Duration = Duration::from_secs(1);
/// After opening, the device thread waits this long for the TNC before it reports ready.
const START_WAIT: Duration = Duration::from_millis(1500);
/// A transmission of which the TNC reports nothing is over after this.
const SENDING_AT_MOST: Duration = Duration::from_secs(20);
/// Coded bytes waiting for the channel at most.
const MAX_QUEUE: usize = 8192;

/// The settings of the modem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Modem {
    /// The speed on the air, bit/s ([`RATES`]).
    pub rate: u32,
    /// The voltage of the modulation, mV peak to peak, 100..2200 in steps of 10.
    pub modulation: u16,
    /// The receiver is mute for so many ms after sending.
    pub mute: u8,
    /// The number of the filter of the modulation, 0..15.
    pub tx_filter: u8,
}

impl Default for Modem {
    fn default() -> Self {
        Modem { rate: 9600, modulation: 1000, mute: 0, tx_filter: 0 }
    }
}

/// The last byte of a head: `head` is what stands before it.
fn check(head: &[u8]) -> u8 {
    head.iter().fold(head.len() as u8 + 1, |c, b| c ^ b)
}

/// The command `code` with `value`, the lowest byte first.
pub fn command(code: u8, value: &[u8]) -> Vec<u8> {
    let mut head = vec![code, TO_TNC];
    head.extend_from_slice(value);
    head.push(check(&head));
    escape(head[0], &head[1..])
}

/// `frame` (AX.25 without FCS) for the TNC: the `number`th, with a TXDELAY of `tx_delay` ms.
pub fn encode(number: u8, tx_delay: u16, frame: &[u8]) -> Vec<u8> {
    let [low, high] = tx_delay.min(MAX_TX_DELAY).to_le_bytes();
    let head = [number & 0x7F, TO_TNC | high, low];
    let mut coded = Vec::with_capacity(HEAD + frame.len() + 2);
    coded.extend_from_slice(frame);
    append_fcs(&mut coded);
    coded.splice(0..0, [head[1], head[2], check(&head)]);
    escape(head[0], &coded)
}

/// All settings of the TNC, in the order of the driver (which sends the TXDELAY twice).
pub fn setup(params: &TncParams, modem: &Modem) -> Vec<u8> {
    let tx_delay = tx_delay(params).to_le_bytes();
    let rate = modem.rate.to_le_bytes();
    let mut out = command(cmd::TX_DELAY, &tx_delay);
    out.extend(command(cmd::TX_DELAY, &tx_delay));
    out.extend(command(cmd::MUTE, &[modem.mute]));
    out.extend(command(cmd::FULL_DUPLEX, &[params.full_duplex as u8]));
    out.extend(command(cmd::RATE, &rate));
    out.extend(command(cmd::RATE_TOO, &rate));
    out.extend(command(cmd::MODULATION, &[(modem.modulation / 10).min(255) as u8]));
    out.extend(command(cmd::TX_FILTER, &[modem.tx_filter]));
    out.extend([FEND, FEND]);
    out
}

/// The TXDELAY of the settings (10 ms) in ms.
fn tx_delay(params: &TncParams) -> u16 {
    (u16::from(params.tx_delay) * 10).min(MAX_TX_DELAY)
}

/// The protocol, without I/O.
#[derive(Debug)]
pub struct Tnc7multi {
    params: TncParams,
    modem: Modem,
    deframer: Deframer,
    /// The TNC has sent something that is a frame.
    answered: bool,
    /// The TNC has reported that it has its settings.
    set_up: bool,
    /// When they go out (again) while it has not.
    next_setup: Instant,
    /// A check has been right, so a wrong one is an error of the line.
    checks: bool,
    dcd: bool,
    receiving: bool,
    /// Until when frames count as being sent, unless the TNC reports otherwise.
    sending_until: Option<Instant>,
    /// The number of the last frame sent.
    number: u8,
    /// The LEDs as last sent.
    led: u8,
    queue: Queue,
    next_try: Instant,
    rng: Rng,
    dama: bool,
    /// Shown as ready.
    shown_ready: bool,
}

impl Tnc7multi {
    pub fn new(params: &TncParams, modem: Modem) -> Self {
        let now = Instant::now();
        Tnc7multi {
            params: params.clone(),
            modem,
            deframer: Deframer::default(),
            answered: false,
            set_up: false,
            next_setup: now,
            checks: false,
            dcd: false,
            receiving: false,
            sending_until: None,
            number: 0,
            led: 0,
            queue: Queue::default(),
            next_try: now,
            rng: Rng::from_time(),
            dama: false,
            shown_ready: true,
        }
    }

    /// Fixes the random numbers of the channel access (tests).
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.rng = Rng(seed | 1);
        self
    }

    /// Coded bytes waiting for the channel.
    pub fn queued(&self) -> usize {
        self.queue.bytes()
    }

    /// The channel is free as far as the TNC has reported.
    fn free(&self) -> bool {
        !self.dcd && !self.receiving
    }

    /// A frame of the TNC.
    fn frame(&mut self, frame: &[u8], now: Instant, out: &mut Output) {
        let Some((head, body)) = frame.split_at_checked(HEAD) else { return };
        let right = check(&head[..HEAD - 1]) == head[HEAD - 1];
        self.checks |= right;
        if self.checks && !right {
            out.debug("TNC7multi: Prüfbyte falsch");
            return;
        }
        if head[0] == state::HEAD {
            self.answered = true;
            self.state(head[2], now);
        } else if check_fcs(body) {
            self.answered = true;
            out.received(body[..body.len() - 2].to_vec());
        } else {
            out.debug("TNC7multi: FCS falsch");
        }
    }

    fn state(&mut self, bits: u8, now: Instant) {
        self.dcd = bits & state::DCD != 0;
        self.receiving = bits & state::RECEIVING != 0;
        self.sending_until = (bits & state::SENDING != 0).then(|| now + SENDING_AT_MOST);
        self.set_up = bits & state::SET_UP != 0;
    }

    /// Sends the LEDs when they have changed: CON while something is received, STA while own
    /// frames wait or are being sent.
    fn update_led(&mut self, out: &mut Output) {
        let mut led = 0;
        if self.receiving {
            led |= LED_CON;
        }
        if self.sending_until.is_some() || !self.queue.is_empty() {
            led |= LED_STA;
        }
        if led != self.led {
            self.led = led;
            out.write.extend(command(cmd::LED, &[led]));
        }
    }

    fn status(&mut self, out: &mut Output) {
        if self.answered != self.shown_ready {
            self.shown_ready = self.answered;
            out.status = Some(if self.answered {
                (DeviceStatus::Ready, Detail::Text(self.params.ready_text()))
            } else {
                (DeviceStatus::Init, Detail::TncNoAnswer { port: self.params.port.clone() })
            });
        }
    }

    /// The settings go out while the TNC does not have them.
    fn set_up_again(&mut self, now: Instant, out: &mut Output) {
        if !self.set_up && now >= self.next_setup {
            self.next_setup = now + SETUP_AGAIN;
            out.write.extend(setup(&self.params, &self.modem));
            if self.led != 0 {
                out.write.extend(command(cmd::LED, &[self.led]));
            }
        }
    }

    /// Channel access: p-persistence while the TNC reports the channel free; at once in full
    /// duplex and under DAMA (the master's poll has given us the channel).
    fn send_waiting(&mut self, now: Instant, out: &mut Output) {
        if self.queue.is_empty() || now < self.next_try {
            return;
        }
        let at_once = self.dama || self.params.full_duplex;
        if at_once || (self.free() && self.rng.byte() <= self.params.persistence) {
            out.write.extend(self.queue.drain().flatten());
            self.sending_until = Some(now + SENDING_AT_MOST);
        } else {
            self.next_try = now + Duration::from_millis((self.params.slot_time as u64 + 1) * 10);
        }
    }
}

impl Protocol for Tnc7multi {
    fn start(&mut self, now: Instant, out: &mut Output) {
        // the device thread shows "ready" when the TNC has answered by the first call of
        // service; otherwise service reports that it does not
        self.shown_ready = true;
        self.next_setup = now;
        self.set_up_again(now, out);
    }

    fn start_wait(&self) -> Duration {
        START_WAIT
    }

    fn started(&self) -> bool {
        self.answered
    }

    fn waiting(&self, _now: Instant) -> bool {
        !self.queue.is_empty()
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        for &b in data {
            if let Some(frame) = self.deframer.input(b) {
                self.frame(&frame, now, out);
            }
        }
        self.update_led(out);
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        if self.queue.is_empty() {
            self.next_try = now;
        }
        for f in frames {
            self.number = (self.number + 1) & 0x7F;
            self.queue.push_coded(f, encode(self.number, tx_delay(&self.params), f), now);
        }
        // while the channel is busy, T1 adds repetitions
        self.queue.limit(MAX_QUEUE);
        self.update_led(out);
    }

    fn set_dama(&mut self, on: bool, _out: &mut Output) {
        self.dama = on;
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        self.set_up_again(now, out);
        if self.sending_until.is_some_and(|t| now >= t) {
            self.sending_until = None;
        }
        let expired = self.queue.drop_expired(now);
        if expired > 0 {
            out.debug(expired_note("TNC7multi", expired));
        }
        self.send_waiting(now, out);
        self.update_led(out);
        self.status(out);

        let setup = (!self.set_up).then_some(self.next_setup);
        let try_again = (!self.queue.is_empty()).then_some(self.next_try);
        [setup, try_again, self.sending_until]
            .into_iter()
            .flatten()
            .min()
            .map(|t| t.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::tests::frame;

    fn params() -> TncParams {
        TncParams {
            port: "COM5".into(),
            baudrate: BAUDRATE,
            tx_delay: 15,
            persistence: 255,
            ..TncParams::default()
        }
    }

    /// A state as the TNC sends it.
    fn report(bits: u8) -> Vec<u8> {
        let head = [state::HEAD, 0, bits];
        escape(head[0], &[head[1], head[2], check(&head)])
    }

    /// A frame as the TNC sends it.
    fn received(frame: &[u8]) -> Vec<u8> {
        encode(1, 150, frame)
    }

    /// A TNC that has its settings, and what the start has written.
    fn running(params: &TncParams) -> (Tnc7multi, Instant) {
        let t = Instant::now();
        let mut p = Tnc7multi::new(params, Modem::default()).with_seed(7);
        let mut out = Output::default();
        p.start(t, &mut out);
        assert_eq!(out.write, setup(params, &Modem::default()));
        p.input(&report(state::SET_UP), t, &mut out);
        assert!(p.started());
        out = Output::default();
        assert_eq!(p.service(t, &mut out), None, "nothing to do");
        assert_eq!(out, Output::default());
        (p, t)
    }

    /// The bytes of the driver, worked out from its code.
    #[test]
    fn commands_as_the_driver_sends_them() {
        assert_eq!(command(cmd::TX_DELAY, &[0x96, 0]), [0xC0, 0x81, 2, 0x96, 0, 0x10, 0xC0]);
        assert_eq!(command(cmd::FULL_DUPLEX, &[1]), [0xC0, 0x85, 2, 1, 0x82, 0xC0]);
        assert_eq!(command(cmd::LED, &[LED_CON]), [0xC0, 0x80, 2, 0x20, 0xA6, 0xC0]);
        let all = setup(&params(), &Modem { mute: 0xC0, ..Modem::default() });
        #[rustfmt::skip]
        let want = [
            0xC0, 0x81, 2, 0x96, 0, 0x10, 0xC0,
            0xC0, 0x81, 2, 0x96, 0, 0x10, 0xC0,
            0xC0, 0x84, 2, 0xDB, 0xDC, 0x42, 0xC0,
            0xC0, 0x85, 2, 0, 0x83, 0xC0,
            0xC0, 0x86, 2, 0x80, 0x25, 0, 0, 0x26, 0xC0,
            0xC0, 0x87, 2, 0x80, 0x25, 0, 0, 0x27, 0xC0,
            0xC0, 0x89, 2, 100, 0xEB, 0xC0,
            0xC0, 0x8A, 2, 0, 0x8C, 0xC0,
            0xC0, 0xC0,
        ];
        assert_eq!(all, want);
    }

    #[test]
    fn frames_as_the_driver_sends_them() {
        // the check value of the FCS
        let coded = encode(1, 150, b"123456789");
        assert_eq!(coded[..5], [0xC0, 1, 2, 0x96, 0x91]);
        assert_eq!(coded[5..], *b"123456789\x6E\x90\xC0");
        // the bit 8 of the TXDELAY; more than 511 ms do not fit
        assert_eq!(encode(0x80, 300, b"")[..5], [0xC0, 0, 3, 44, 0x2B]);
        assert_eq!(encode(0, 9999, b"")[2..4], [3, 0xFF]);
    }

    #[test]
    fn the_settings_go_out_until_the_tnc_has_them() {
        let all = setup(&params(), &Modem::default());
        let t = Instant::now();
        let mut p = Tnc7multi::new(&params(), Modem::default());
        let mut out = Output::default();
        p.start(t, &mut out);
        assert_eq!(out.write, all);
        out = Output::default();
        assert_eq!(p.service(t, &mut out), Some(SETUP_AGAIN));
        assert!(out.write.is_empty());
        let no_answer = Detail::TncNoAnswer { port: "COM5".into() };
        assert_eq!(out.status, Some((DeviceStatus::Init, no_answer)));
        out = Output::default();
        p.service(t + SETUP_AGAIN, &mut out);
        assert_eq!(out.write, all);

        // it answers: ready
        let t = t + SETUP_AGAIN;
        out = Output::default();
        p.input(&report(state::SET_UP), t, &mut out);
        p.service(t, &mut out);
        assert!(out.write.is_empty());
        let ready = Detail::Text("COM5, 460800".into());
        assert_eq!(out.status, Some((DeviceStatus::Ready, ready)));

        // switched off and on again: it has lost them
        let t = t + Duration::from_secs(60);
        out = Output::default();
        p.input(&report(0), t, &mut out);
        p.service(t, &mut out);
        assert_eq!((out.write, out.status), (all, None));
    }

    #[test]
    fn receives_frames_with_a_right_fcs() {
        let (mut p, t) = running(&params());
        let f = frame(0x03, "\u{3}text");
        let mut out = Output::default();
        let mut data = received(&f);
        // (the escapes, and one FEND between two frames)
        data.extend(&received(&frame(0x13, "zwei"))[1..]);
        p.input(&data, t, &mut out);
        assert_eq!(out.frames, [f.clone(), frame(0x13, "zwei")]);

        out = Output::default();
        let mut bad = received(&f);
        bad[20] ^= 1;
        p.input(&bad, t, &mut out);
        assert!(out.frames.is_empty() && out.debug.len() == 1, "{out:?}");
        // too short for a head
        out = Output::default();
        p.input(&[FEND, 1, 2, FEND], t, &mut out);
        assert_eq!(out, Output::default());
    }

    /// The driver does not look at the check: a TNC that fills it in otherwise works, and one
    /// that does it right is believed.
    #[test]
    fn a_wrong_check_counts_only_after_a_right_one() {
        let t = Instant::now();
        let mut p = Tnc7multi::new(&params(), Modem::default());
        let mut out = Output::default();
        let odd = [FEND, state::HEAD, 0, state::SET_UP | state::DCD, 0x55, FEND];
        p.input(&odd, t, &mut out);
        assert!(p.set_up && p.dcd);
        p.input(&report(state::SET_UP), t, &mut out);
        assert!(!p.dcd);
        p.input(&odd, t, &mut out);
        assert!(!p.dcd);
    }

    #[test]
    fn waits_for_a_free_channel() {
        for busy in [state::DCD, state::RECEIVING] {
            let (mut p, t) = running(&params());
            let f = frame(0x13, "x");
            let mut out = Output::default();
            p.input(&report(state::SET_UP | busy), t, &mut out);
            p.send(std::slice::from_ref(&f), t, &mut out);
            assert!(p.waiting(t));
            out = Output::default();
            let wait = p.service(t, &mut out).unwrap();
            assert_eq!(wait, Duration::from_millis(110));
            assert!(out.write.is_empty());
            p.input(&report(state::SET_UP), t, &mut out);
            out = Output::default();
            p.service(t + wait, &mut out);
            assert_eq!(out.write, encode(1, 150, &f));
            assert!(!p.waiting(t));
        }
    }

    #[test]
    fn dama_and_full_duplex_send_at_once() {
        for full_duplex in [false, true] {
            let params = TncParams { full_duplex, persistence: 0, ..params() };
            let (mut p, t) = running(&params);
            let mut out = Output::default();
            p.set_dama(!full_duplex, &mut out);
            p.input(&report(state::SET_UP | state::DCD), t, &mut out);
            p.send(&[frame(0x13, "x"), frame(0x13, "y")], t, &mut out);
            out = Output::default();
            p.service(t, &mut out);
            let want = [encode(1, 150, &frame(0x13, "x")), encode(2, 150, &frame(0x13, "y"))];
            assert_eq!(out.write, want.concat());
        }
    }

    #[test]
    fn the_leds_show_receiving_and_sending() {
        let (mut p, t) = running(&params());
        let mut out = Output::default();
        p.input(&report(state::SET_UP | state::RECEIVING), t, &mut out);
        assert_eq!(out.write, command(cmd::LED, &[LED_CON]));
        out = Output::default();
        p.input(&report(state::SET_UP), t, &mut out);
        assert_eq!(out.write, command(cmd::LED, &[0]));
        out = Output::default();
        p.send(&[frame(0x13, "x")], t, &mut out);
        assert_eq!(out.write, command(cmd::LED, &[LED_STA]));
        p.service(t, &mut out);
        // sent, as the TNC reports or after a while
        out = Output::default();
        p.input(&report(state::SET_UP | state::SENDING), t, &mut out);
        assert!(out.write.is_empty());
        assert_eq!(p.service(t, &mut out), Some(SENDING_AT_MOST));
        p.service(t + SENDING_AT_MOST, &mut out);
        assert_eq!(out.write, command(cmd::LED, &[0]));
    }

    #[test]
    fn the_queue_stays_within_its_limit() {
        let (mut p, t) = running(&params());
        let mut out = Output::default();
        p.input(&report(state::SET_UP | state::DCD), t, &mut out);
        for _ in 0..100 {
            p.send(&[frame(0x13, &"x".repeat(256))], t, &mut out);
        }
        assert!(p.queued() <= MAX_QUEUE);
    }
}
