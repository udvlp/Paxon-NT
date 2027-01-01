//! 6PACK as the FlexNet channel driver `6pack.dll` (version 0.9j) does it. Up to eight TNCs hang
//! in a ring on one serial port; every command carries the number of its TNC in the low three
//! bits. A device serves one of them, [`TncParams::kiss_port`] (0..6); the devices of the other
//! TNCs share the serial port with it ([`crate::line`]). The host does the
//! channel access (p-persistence with the DCD the TNC reports), as the FlexNet kernel does for
//! the driver.
//!
//! Bytes from the TNCs (`n` the number of the TNC):
//! - 0x00..0x3F: six-bit data character of the frame being received.
//! - 0x40 + n: frame mark; ends the frame before it and starts the next one of TNC n.
//! - 0x48 + n, 0x50 + n, 0x58 + n: TX underrun, RX overrun, RX buffer full.
//! - 0x80 + n + bits: priority byte; 0x08 DCD, 0x10 a received frame follows, 0x20 a frame has
//!   been sent.
//! - 0xE0 + n: the calibration has ended.
//! - 0xE8 + count: answer to 0xE8, the number of TNCs in the ring.
//!
//! Bytes to the TNCs: 0xE8 and an LED byte 0x60 + n (+ 0x08 CON, + 0x10 STA) per TNC every
//! second, which also keep the watchdogs of the TNCs content (the LED bytes of a TNC another
//! device serves come from that device); 0xA0 + n before a frame, which
//! is sent between 0x40 + n and 0x40 in six-bit characters with TXDELAY in front and a checksum
//! behind; 0xE0 + n calibrates.
//!
//! The ring is in step while it answers 0xE8 within `SYNC_SECONDS`; a TNC can send while it
//! has sent a priority byte within `ALIVE_SECONDS`. A received frame needs a priority byte
//! that announced it; one with a wrong checksum puts the ring out of step until the next
//! answer.

use std::time::{Duration, Instant};

use crate::line::Peers;
use crate::queue::{Queue, expired_note};
use crate::tnc::{Output, Protocol, TncParams};
use crate::{ChannelAccess, Detail, DeviceStatus};

/// To the TNCs: count yourselves. The answer is `RESYNC + number of TNCs`.
pub const RESYNC: u8 = 0xE8;
/// The answer of a ring with one TNC.
pub const FOUND_TNC: u8 = 0xE9;
pub const LED_IDLE: u8 = 0x60;
/// LED bits: CON while a frame is being received, STA while own frames are not yet sent.
pub const LED_CON: u8 = 0x08;
pub const LED_STA: u8 = 0x10;
pub const PRIO_TX: u8 = 0xA0;
pub const FRAME_MARK: u8 = 0x40;
pub const CALIBRATE: u8 = 0xE0;
/// TNCs in a ring at most (the answer to [`RESYNC`] counts up to seven); they are numbered
/// from 0.
pub const MAX_TNCS: u8 = 7;
/// TXDELAY at most: received frames with a leading byte from 0xFC up are the TNC's own.
pub const MAX_TX_DELAY: u8 = 0xFB;
/// Calibrations (one each, about 15 s) per minute asked for.
pub const CALIBRATIONS_PER_MINUTE: u32 = 4;

/// LED bytes and the count request go out this often.
const TICK: Duration = Duration::from_secs(1);
/// Seconds the ring is in step after its last answer to [`RESYNC`].
const SYNC_SECONDS: u8 = 4;
/// Seconds a TNC can send after its last priority byte.
const ALIVE_SECONDS: u8 = 4;
/// Seconds after which announced frames that did not come, and sent frames the TNC did not
/// report, are forgotten; also the longest calibration.
const PENDING_SECONDS: u8 = 20;
/// After opening, the device thread waits this long for the TNC before it reports ready.
const START_WAIT: Duration = Duration::from_millis(1500);
/// Coded bytes waiting for the channel at most (half duplex).
const MAX_QUEUE: usize = 8192;
/// Bytes of a received frame (with the leading byte, without the checksum) at most; one more
/// puts the ring out of step.
const MAX_RX: usize = 400;

/// Codes one frame (AX.25 without FCS) for TNC `tnc` of the ring: the TX priority byte, then
/// between the frame marks TXDELAY (at most [`MAX_TX_DELAY`]), the frame and the checksum
/// (255 minus the sum of the TNC's number and the bytes) in six-bit characters.
pub fn encode(tnc: u8, tx_delay: u8, frame: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(frame.len() + 2);
    buf.push(tx_delay.min(MAX_TX_DELAY));
    buf.extend_from_slice(frame);
    code(tnc, buf)
}

/// Codes the leading byte and the frame in `buf` as [`encode`] does.
pub(crate) fn code(tnc: u8, mut buf: Vec<u8>) -> Vec<u8> {
    let tnc = tnc & 7;
    let sum = buf.iter().fold(tnc, |s, &b| s.wrapping_add(b));
    buf.push(!sum);

    let mut out = Vec::with_capacity(4 + (buf.len() / 3 + 1) * 4);
    out.push(PRIO_TX | tnc);
    out.push(FRAME_MARK | tnc);
    for g in buf.chunks(3) {
        let b0 = g[0];
        let b1 = g.get(1).copied().unwrap_or(0);
        let b2 = g.get(2).copied().unwrap_or(0);
        out.push(b0 & 0x3F);
        out.push(((b0 >> 6) << 4) | (b1 & 0x0F));
        if g.len() >= 2 {
            out.push(((b1 >> 4) << 2) | (b2 & 0x03));
        }
        if g.len() >= 3 {
            out.push(b2 >> 2);
        }
    }
    out.push(FRAME_MARK);
    out
}

/// A small generator for the p-persistence (xorshift32); no cryptography needed.
#[derive(Debug, Clone)]
pub(crate) struct Rng(pub(crate) u32);

impl Rng {
    pub(crate) fn from_time() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
            .unwrap_or(1);
        Rng(t | 1)
    }

    /// 0..=255
    pub(crate) fn byte(&mut self) -> u8 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 24) as u8
    }
}

/// The frame being received: its TNC, the bytes decoded so far and their running checksum.
#[derive(Debug, Clone, Default)]
struct Rx {
    active: bool,
    tnc: u8,
    /// Characters of the group so far (0..3) and the bits they left for the next byte.
    phase: u8,
    rest: u8,
    sum: u8,
    bytes: Vec<u8>,
}

/// 6PACK for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Sixpack {
    params: TncParams,
    ready_text: String,
    /// The TNC this device serves.
    tnc: u8,
    /// TNCs in the ring, from the last answer to [`RESYNC`].
    tncs: u8,
    /// Seconds the ring is still in step (0: out of step).
    sync_left: u8,
    /// Seconds the TNC can still send after its last priority byte.
    alive_left: u8,
    dcd: bool,
    /// Frames the TNC has announced and not yet sent, and the seconds they are waited for.
    rx_announced: u32,
    rx_left: u8,
    /// Frames sent to the TNC that it has not reported as sent, and the seconds they are
    /// waited for.
    tx_pending: u32,
    tx_left: u8,
    /// Calibrations still to start; seconds the running one may still take (0: none runs).
    calibrations: u32,
    calibrating_left: u8,
    rx: Rx,
    /// The LED bits last sent.
    led: u8,
    next_tick: Instant,
    /// Coded frames waiting for the channel.
    queue: Queue,
    next_try: Instant,
    rng: Rng,
    /// Under DAMA: send at once, without looking at the DCD (as FlexNet).
    dama: bool,
    shown_ready: bool,
    /// The devices of the other TNCs on the serial port.
    peers: Option<Peers>,
}

impl Sixpack {
    pub fn new(params: &TncParams) -> Self {
        let now = Instant::now();
        Sixpack {
            params: params.clone(),
            ready_text: params.ready_text(),
            tnc: params.kiss_port.min(MAX_TNCS - 1),
            tncs: 0,
            sync_left: 0,
            alive_left: 0,
            dcd: false,
            rx_announced: 0,
            rx_left: 0,
            tx_pending: 0,
            tx_left: 0,
            calibrations: 0,
            calibrating_left: 0,
            rx: Rx::default(),
            led: 0,
            next_tick: now,
            queue: Queue::default(),
            next_try: now,
            rng: Rng::from_time(),
            dama: false,
            shown_ready: true,
            peers: None,
        }
    }

    /// Fixes the random numbers of the channel access (tests).
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.rng = Rng(seed | 1);
        self
    }

    /// The ring answers and has the TNC of this device.
    pub fn in_sync(&self) -> bool {
        self.sync_left > 0 && self.tnc < self.tncs
    }

    /// Coded bytes waiting for the channel.
    pub fn queued(&self) -> usize {
        self.queue.bytes()
    }

    /// Calibrations still to start, and whether one runs.
    #[cfg(test)]
    fn calibrating(&self) -> (u32, bool) {
        (self.calibrations, self.calibrating_left > 0)
    }

    /// The LED bits as they should be.
    fn led_bits(&self) -> u8 {
        let mut led = 0;
        if self.rx.active && self.rx.tnc == self.tnc && !self.rx.bytes.is_empty() {
            led |= LED_CON;
        }
        if self.tx_pending > 0 || !self.queue.is_empty() {
            led |= LED_STA;
        }
        led
    }

    /// Sends the LED byte of the TNC when its bits have changed.
    fn update_led(&mut self, out: &mut Output) {
        let led = self.led_bits();
        if led != self.led {
            self.led = led;
            if self.tnc < self.tncs {
                out.write.push(LED_IDLE | self.tnc | led);
            }
        }
    }

    fn out_of_step(&mut self, out: &mut Output) {
        self.sync_left = 0;
        self.queue.clear();
        self.update_led(out);
    }

    fn data_char(&mut self, c: u8, out: &mut Output) {
        if self.rx.bytes.len() > MAX_RX {
            if self.rx.active {
                out.debug("6PACK: Frame zu lang");
                self.rx.active = false;
                self.out_of_step(out);
            }
            return;
        }
        if !self.rx.active {
            return;
        }
        let rx = &mut self.rx;
        let byte = match rx.phase {
            0 => {
                rx.rest = c;
                None
            }
            1 => {
                let b = rx.rest | ((c << 2) & 0xC0);
                rx.rest = c & 0x0F;
                Some(b)
            }
            2 => {
                let b = rx.rest | ((c << 2) & 0xF0);
                rx.rest = c & 0x03;
                Some(b)
            }
            _ => Some(rx.rest | (c << 2)),
        };
        rx.phase = (rx.phase + 1) & 3;
        if let Some(b) = byte {
            rx.bytes.push(b);
            rx.sum = rx.sum.wrapping_add(b);
            if rx.bytes.len() == 1 {
                self.update_led(out);
            }
        }
    }

    /// A frame mark: ends the frame being received and starts one of TNC `tnc`.
    fn frame_mark(&mut self, tnc: u8, out: &mut Output) {
        if self.rx.active && self.rx.bytes.len() > 4 {
            self.end_of_frame(out);
        }
        self.rx = Rx { active: true, tnc, sum: tnc, ..Rx::default() };
        self.update_led(out);
    }

    fn end_of_frame(&mut self, out: &mut Output) {
        // a bad frame of any TNC puts the ring out of step
        let rx = std::mem::take(&mut self.rx);
        if rx.phase == 1 {
            out.debug("6PACK: Frame unvollständig");
            self.out_of_step(out);
            return;
        }
        if rx.sum != 0xFF {
            out.debug(format!("6PACK: Prüfsumme falsch ({:02x})", rx.sum));
            self.out_of_step(out);
            return;
        }
        if rx.tnc != self.tnc || self.tnc >= self.tncs {
            return;
        }
        // the leading byte (TXDELAY when sending) and the frame, without the checksum
        let body = &rx.bytes[..rx.bytes.len() - 1];
        let lead = body[0];
        if lead < 0xFC {
            if self.rx_announced == 0 {
                out.debug("6PACK: Frame ohne Ankündigung");
            } else {
                self.rx_announced -= 1;
                out.received(body[1..].to_vec());
            }
        } else if lead == 0xFF && body.len() > 4 {
            out.debug(format!(
                "6PACK: TNC-Info {:02x} {:02x} {:02x} {:02x}",
                body[1], body[2], body[3], body[4]
            ));
        }
    }

    fn priority(&mut self, b: u8, out: &mut Output) {
        if b & 7 != self.tnc {
            return;
        }
        self.dcd = b & 0x08 != 0;
        if b & 0x10 != 0 {
            if self.rx_announced == 0 {
                self.rx_left = PENDING_SECONDS;
            }
            self.rx_announced += 1;
        }
        if b & 0x20 != 0 && self.tx_pending > 0 {
            self.tx_pending -= 1;
            self.update_led(out);
        }
        self.alive_left = ALIVE_SECONDS;
    }

    fn error(&mut self, b: u8, out: &mut Output) {
        if b & 7 == self.tnc {
            out.debug(match b & 0xF8 {
                0x48 => "6PACK: TX-Unterlauf",
                0x50 => "6PACK: RX-Überlauf",
                _ => "6PACK: RX-Puffer voll",
            });
        }
    }

    /// Every second: the timers, the LED bytes of the ring and the count request.
    fn tick(&mut self, out: &mut Output) {
        if self.sync_left > 0 {
            self.sync_left -= 1;
            if self.sync_left == 0 {
                out.debug("6PACK: TNC antwortet nicht");
                self.out_of_step(out);
            }
        }
        if self.tx_pending > 0 {
            self.tx_left = self.tx_left.saturating_sub(1);
            if self.tx_left == 0 {
                out.debug("6PACK: TNC hat Frames nicht als gesendet gemeldet");
                self.tx_pending = 0;
                self.update_led(out);
            }
        }
        if self.rx_announced > 0 {
            self.rx_left = self.rx_left.saturating_sub(1);
            if self.rx_left == 0 {
                out.debug("6PACK: angekündigte Frames nicht gekommen");
                self.rx_announced = 0;
            }
        }
        if self.alive_left > 0 {
            self.alive_left -= 1;
            if self.alive_left == 0 {
                self.rx_announced = 0;
                self.dcd = false;
            }
        }
        if self.calibrating_left > 0 {
            self.calibrating_left -= 1;
        }
        let others = self.peers.as_ref().map_or(0, Peers::others);
        for n in 0..self.tncs {
            if n == self.tnc {
                out.write.push(LED_IDLE | n | self.led);
            } else if others & 1 << n == 0 {
                out.write.push(LED_IDLE | n);
            }
        }
        out.write.push(RESYNC);
    }

    /// Starts the next calibration when the TNC is free.
    fn start_calibration(&mut self, out: &mut Output) {
        let free = self.tx_pending == 0
            && self.queue.is_empty()
            && (self.params.full_duplex || (!self.dcd && self.rx_announced == 0));
        if self.calibrations > 0 && self.calibrating_left == 0 && self.in_sync() && free {
            self.calibrations -= 1;
            self.calibrating_left = PENDING_SECONDS;
            out.write.push(CALIBRATE | self.tnc);
            out.debug("6PACK: Kalibrierung");
        }
    }

    /// Sends what waits for the channel when the TNC may send.
    fn transmit(&mut self, now: Instant, out: &mut Output) {
        if !self.in_sync() {
            self.queue.clear();
            return;
        }
        let expired = self.queue.drop_expired(now);
        if expired > 0 {
            out.debug(expired_note("6PACK", expired));
        }
        if self.queue.is_empty() || self.alive_left == 0 || self.calibrating_left > 0 {
            return;
        }
        if !self.params.full_duplex {
            if now < self.next_try {
                return;
            }
            // p = (P + 1) / 256 as in KISS; P = 0 must still send. Under DAMA at once and
            // without looking at the DCD, as FlexNet: the master's poll has given us the channel
            if !self.dama && (self.dcd || self.rng.byte() > self.params.persistence) {
                self.next_try =
                    now + Duration::from_millis((self.params.slot_time as u64 + 1) * 10);
                return;
            }
        }
        let frames = self.queue.len() as u32;
        if self.tx_pending == 0 {
            self.tx_left = PENDING_SECONDS;
        }
        self.tx_pending += frames;
        out.write.extend(self.queue.drain().flatten());
    }
}

impl Protocol for Sixpack {
    fn start(&mut self, now: Instant, out: &mut Output) {
        // the device thread shows "ready" when the ring has answered by the first call of
        // service; otherwise service reports that it does not
        self.shown_ready = true;
        out.write.push(RESYNC);
        self.next_tick = now + TICK;
    }

    fn start_wait(&self) -> Duration {
        START_WAIT
    }

    fn waiting(&self, _now: Instant) -> bool {
        !self.queue.is_empty()
    }

    fn started(&self) -> bool {
        self.in_sync()
    }

    fn input(&mut self, data: &[u8], _now: Instant, out: &mut Output) {
        for &b in data {
            match b {
                0x00..=0x3F => self.data_char(b, out),
                0x40..=0x47 => self.frame_mark(b & 7, out),
                0x48..=0x5F => self.error(b, out),
                0x80..=0xBF => self.priority(b, out),
                0xE0..=0xE7 => {
                    if b & 7 == self.tnc && self.calibrating_left > 0 {
                        self.calibrating_left = 0;
                    }
                }
                0xE8..=0xEF => {
                    self.tncs = b & 7;
                    self.sync_left = SYNC_SECONDS;
                }
                _ => {}
            }
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        // as the driver: what the ring cannot take now is dropped; layer 2 sends it again
        if !self.in_sync() {
            return;
        }
        if self.queue.is_empty() {
            self.next_try = now;
        }
        for f in frames {
            self.queue.push_coded(f, encode(self.tnc, self.params.tx_delay, f), now);
        }
        // while the channel is busy, T1 adds repetitions of frames already waiting
        self.queue.limit(MAX_QUEUE);
        self.transmit(now, out);
        self.update_led(out);
    }

    /// `minutes` of calibration (four of about 15 s each per minute); 0 starts no more (the
    /// running one ends by itself).
    fn calibrate(&mut self, minutes: u32, _now: Instant, out: &mut Output) {
        self.calibrations = minutes.saturating_mul(CALIBRATIONS_PER_MINUTE);
        self.start_calibration(out);
    }

    fn set_dama(&mut self, on: bool, _out: &mut Output) {
        self.dama = on;
    }

    fn set_access(&mut self, access: ChannelAccess, _out: &mut Output) {
        self.params.set_access(access);
    }

    fn set_peers(&mut self, peers: Peers) {
        self.peers = Some(peers);
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        while now >= self.next_tick {
            self.tick(out);
            self.next_tick += TICK;
            if now >= self.next_tick + TICK {
                // the thread was held up: no catching up
                self.next_tick = now + TICK;
            }
        }
        self.start_calibration(out);
        self.transmit(now, out);
        self.update_led(out);

        let mut result = self.next_tick.saturating_duration_since(now);
        if !self.queue.is_empty() && self.alive_left > 0 && self.calibrating_left == 0 {
            result = result.min(self.next_try.saturating_duration_since(now));
        }

        // status
        let ready = self.in_sync();
        if ready != self.shown_ready {
            self.shown_ready = ready;
            if ready {
                out.status = Some((DeviceStatus::Ready, Detail::Text(self.ready_text.clone())));
            } else {
                let port = self.params.port.clone();
                out.status = Some((DeviceStatus::Init, Detail::TncNoAnswer { port }));
            }
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Vec<u8> {
        let mut f = Vec::new();
        for (call, ssid) in [("DB0ABC", 0xE0u8), ("DL1XYZ", 0x61)] {
            f.extend(call.bytes().map(|b| b << 1));
            f.push(ssid);
        }
        f.extend_from_slice(&[0x3F, 0xF0, 1, 2, 3]);
        f
    }

    fn params() -> TncParams {
        TncParams { port: "COM3".into(), ..TncParams::default() }
    }

    fn on_tnc(tnc: u8) -> TncParams {
        TncParams { kiss_port: tnc, ..params() }
    }

    /// What TNC `tnc` sends for a received frame: the announcing priority byte, then the frame
    /// as the host codes it (without its TX priority byte).
    fn as_received(tnc: u8, lead: u8, f: &[u8]) -> Vec<u8> {
        let mut wire = vec![0x98 | tnc];
        wire.extend_from_slice(&encode(tnc, lead, f)[1..]);
        wire
    }

    /// A device whose ring of `tncs` TNCs has answered and whose TNC has sent a priority byte.
    fn ready_in(p: &TncParams, tncs: u8, now: Instant) -> (Sixpack, Output) {
        let mut s = Sixpack::new(p).with_seed(7);
        let mut out = Output::default();
        s.start(now, &mut out);
        assert_eq!(out.write, [RESYNC]);
        s.input(&[RESYNC + tncs, 0x80 | s.tnc], now, &mut out);
        assert!(s.in_sync());
        assert!(s.started());
        (s, Output::default())
    }

    fn ready(p: &TncParams, now: Instant) -> (Sixpack, Output) {
        ready_in(p, 1, now)
    }

    #[test]
    fn encode_bytes() {
        // TXDELAY 25, frame [1, 2], checksum 255 - 28 = 227 (0xE3)
        // one byte left in the last group: two characters
        assert_eq!(encode(0, 25, &[1, 2]), [0xA0, 0x40, 0x19, 0x01, 0x02, 0x00, 0x23, 0x30, 0x40]);
        // TXDELAY 0, frame [0xFF], checksum 0: one full group
        assert_eq!(encode(0, 0, &[0xFF]), [0xA0, 0x40, 0x00, 0x0F, 0x3C, 0x00, 0x40]);
        // TNC 2: its number in the commands and in the checksum (255 - 30 = 0xE1)
        assert_eq!(encode(2, 25, &[1, 2]), [0xA2, 0x42, 0x19, 0x01, 0x02, 0x00, 0x21, 0x30, 0x40]);
        // TXDELAY at most 0xFB: checksum 255 - 251 = 4
        assert_eq!(encode(0, 255, &[]), [0xA0, 0x40, 0x3B, 0x34, 0x00, 0x40]);
    }

    #[test]
    fn receive_frame() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        s.input(&as_received(0, 25, &frame()), now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        // LED CON while the frame comes, off at its end
        assert_eq!(out.write, [LED_IDLE | LED_CON, LED_IDLE]);
        assert!(out.debug.is_empty());
    }

    #[test]
    fn receive_all_lengths() {
        // groups of 1, 2 and 3 bytes at the end
        let now = Instant::now();
        for extra in 0..6 {
            let mut f = frame();
            f.extend((0..extra).map(|i| 0xA5 ^ i as u8));
            let (mut s, mut out) = ready(&params(), now);
            s.input(&as_received(0, 0, &f), now, &mut out);
            assert_eq!(out.frames, vec![f], "extra {extra}");
        }
    }

    #[test]
    fn frame_needs_announcement() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let wire = as_received(0, 25, &frame());
        // without the priority byte that announces it
        s.input(&wire[1..], now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["6PACK: Frame ohne Ankündigung"]);
        // two announced, one comes; the other is forgotten after 20 s
        let mut out = Output::default();
        s.input(&[0x98], now, &mut out);
        s.input(&wire, now, &mut out);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(s.rx_announced, 1);
        for i in 1..=21 {
            s.input(&[RESYNC + 1, 0x80], now, &mut out);
            s.service(now + Duration::from_secs(i), &mut out);
        }
        assert_eq!(s.rx_announced, 0);
        assert!(out.debug.contains(&"6PACK: angekündigte Frames nicht gekommen".to_string()));
    }

    #[test]
    fn bad_checksum_puts_the_ring_out_of_step() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let mut wire = as_received(0, 25, &frame());
        wire[5] ^= 0x01;
        s.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug.len(), 1);
        assert!(out.debug[0].starts_with("6PACK: Prüfsumme falsch"));
        assert!(!s.in_sync());
        // the next answer brings it back
        s.input(&[FOUND_TNC], now, &mut out);
        assert!(s.in_sync());
    }

    #[test]
    fn one_character_left_is_incomplete() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        // leading byte, frame and checksum fill whole groups; one character more carries no
        // whole byte
        assert_eq!((frame().len() + 2) % 3, 0);
        let mut wire = as_received(0, 25, &frame());
        wire.insert(wire.len() - 1, 0x01);
        s.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["6PACK: Frame unvollständig"]);
    }

    #[test]
    fn frame_of_the_tnc_itself() {
        // a leading byte 0xFF: information of the TNC, no frame
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let mut wire = vec![0x98];
        wire.extend_from_slice(&code(0, vec![0xFF, 1, 2, 3, 4])[1..]);
        s.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["6PACK: TNC-Info 01 02 03 04"]);
    }

    #[test]
    fn errors_leave_the_frame_being_received() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let wire = as_received(0, 25, &frame());
        s.input(&wire[..6], now, &mut out);
        s.input(&[0x48, 0x51], now, &mut out);
        s.input(&wire[6..], now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        // the error of another TNC is not this device's
        assert_eq!(out.debug, ["6PACK: TX-Unterlauf"]);
    }

    #[test]
    fn too_long_puts_the_ring_out_of_step() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let mut wire = vec![0x98, FRAME_MARK];
        wire.extend(std::iter::repeat_n(0x15, 600));
        wire.push(FRAME_MARK);
        s.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["6PACK: Frame zu lang"]);
        assert!(!s.in_sync());
    }

    /// The longest frame taken: [`MAX_RX`] bytes with the leading byte (the checksum behind
    /// them); one byte more puts the ring out of step.
    #[test]
    fn longest_frame_is_taken() {
        let now = Instant::now();
        let longest: Vec<u8> = (0..MAX_RX - 1).map(|i| i as u8).collect();
        let (mut s, mut out) = ready(&params(), now);
        s.input(&as_received(0, 25, &longest), now, &mut out);
        assert_eq!(out.frames, vec![longest.clone()]);
        assert!(out.debug.is_empty(), "{:?}", out.debug);
        assert!(s.in_sync());

        let mut too_long = longest;
        too_long.push(0xA5);
        let (mut s, mut out) = ready(&params(), now);
        s.input(&as_received(0, 25, &too_long), now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["6PACK: Frame zu lang"]);
        assert!(!s.in_sync());
        // the next answer brings the ring back, and frames come again
        let mut out = Output::default();
        s.input(&[RESYNC + 1], now, &mut out);
        assert!(s.in_sync());
        s.input(&as_received(0, 25, &frame()), now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
    }

    /// RX overrun (0x50 + n) and RX buffer full (0x58 + n) of the device's TNC are logged; they
    /// leave the frame being received and the ring in step. Those of other TNCs are not this
    /// device's.
    #[test]
    fn rx_overrun_and_buffer_full_are_logged() {
        let now = Instant::now();
        let (mut s, mut out) = ready_in(&on_tnc(2), 3, now);
        let wire = as_received(2, 25, &frame());
        s.input(&wire[..6], now, &mut out);
        s.input(&[0x50, 0x52, 0x59, 0x5A, 0x57, 0x5F], now, &mut out);
        s.input(&wire[6..], now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        assert_eq!(out.debug, ["6PACK: RX-Überlauf", "6PACK: RX-Puffer voll"]);
        assert!(s.in_sync());
    }

    #[test]
    fn ring_of_tncs() {
        // this device serves TNC 2 of three
        let now = Instant::now();
        let (mut s, mut out) = ready_in(&on_tnc(2), 3, now);
        // a frame of TNC 1 is not this device's
        s.input(&as_received(1, 25, &frame()), now, &mut out);
        assert!(out.frames.is_empty());
        s.input(&as_received(2, 25, &frame()), now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        // the LED bytes of all three every second, then the count request
        out = Output::default();
        s.service(now + TICK, &mut out);
        assert_eq!(out.write, [0x60, 0x61, 0x62, RESYNC]);
        // a ring of two has no TNC 2
        s.input(&[RESYNC + 2], now, &mut out);
        assert!(!s.in_sync());
    }

    /// The LED bytes of a TNC that another device on the port serves come from that device.
    #[test]
    fn ring_shared_with_other_devices() {
        use crate::line::{self, LineSettings};
        use crate::tnc::{Link, Rts, pipe::pipe};

        let (host_w, _from_host) = pipe();
        let (_to_host, host_r) = pipe();
        let mut link = Some(Link::new(Box::new(host_r), Box::new(host_w)));
        let settings = LineSettings { baudrate: 9600, rts: Rts::On };
        let port = "sixpack-ring-shared";
        let mut open =
            |tnc| line::open(port, settings, tnc, || link.take().ok_or(crate::OpenError::NoPort));
        let first = open(0).expect("TNC 0");
        let _third = open(2).expect("TNC 2");

        let now = Instant::now();
        let (mut s, mut out) = ready_in(&on_tnc(0), 3, now);
        s.set_peers(first.peers.expect("shared"));
        s.service(now + TICK, &mut out);
        assert_eq!(out.write, [0x60, 0x61, RESYNC]);
    }

    #[test]
    fn found_tnc_is_no_priority_byte() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        s.input(&[0x88], now, &mut out);
        assert!(s.dcd);
        s.input(&[FOUND_TNC, 0xE0], now, &mut out);
        assert!(s.dcd);
        assert!(out.write.is_empty());
    }

    #[test]
    fn full_duplex_sends_at_once() {
        let now = Instant::now();
        let p = TncParams { full_duplex: true, ..params() };
        let (mut s, mut out) = ready(&p, now);
        s.send(&[frame()], now, &mut out);
        let mut expect = encode(0, p.tx_delay, &frame());
        // STA while the TNC has not reported the frame as sent
        expect.push(LED_IDLE | LED_STA);
        assert_eq!(out.write, expect);
        out = Output::default();
        s.input(&[0xA0], now, &mut out);
        assert_eq!(out.write, [LED_IDLE]);
    }

    #[test]
    fn frames_not_reported_as_sent_are_forgotten() {
        let now = Instant::now();
        let p = TncParams { full_duplex: true, ..params() };
        let (mut s, mut out) = ready(&p, now);
        s.send(&[frame(), frame()], now, &mut out);
        assert_eq!(s.tx_pending, 2);
        for i in 1..=21 {
            s.input(&[FOUND_TNC, 0x80], now, &mut out);
            s.service(now + Duration::from_secs(i), &mut out);
        }
        assert_eq!(s.tx_pending, 0);
        assert!(out.debug.contains(&"6PACK: TNC hat Frames nicht als gesendet gemeldet".into()));
    }

    #[test]
    fn half_duplex_waits_for_channel() {
        let now = Instant::now();
        let p = TncParams { persistence: 255, ..params() };
        let (mut s, mut out) = ready(&p, now);
        s.input(&[0x88], now, &mut out); // DCD: channel busy
        s.send(&[frame()], now, &mut out);
        assert_eq!(out.write, [LED_IDLE | LED_STA]);
        let coded = s.queued();
        assert!(coded > 0);

        // busy: try again after a slot (slot time 10 = 110 ms)
        out = Output::default();
        let wait = s.service(now, &mut out).unwrap();
        assert_eq!(wait, Duration::from_millis(110));
        assert!(out.write.is_empty());
        // channel free
        s.input(&[0x80], now, &mut out);
        s.service(now + Duration::from_millis(110), &mut out);
        assert_eq!(out.write, encode(0, p.tx_delay, &frame()));
        assert_eq!(s.queued(), 0);
    }

    #[test]
    fn persistence_zero_still_sends() {
        let now = Instant::now();
        let p = TncParams { persistence: 0, ..params() };
        let (s, mut out) = ready(&p, now);
        let mut s = s.with_seed(12345);
        s.send(&[frame()], now, &mut out);
        let mut t = now;
        for _ in 0..10_000 {
            if s.queued() == 0 {
                return;
            }
            // the TNC keeps answering
            s.input(&[FOUND_TNC, 0x80], t, &mut out);
            s.service(t, &mut out);
            t += Duration::from_millis(110);
        }
        panic!("never sent");
    }

    #[test]
    fn another_channel_access_while_it_runs() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        let access = ChannelAccess { tx_delay: 33, full_duplex: true, ..Default::default() };
        s.set_access(access, &mut out);
        assert!(out.write.is_empty());
        s.input(&[0x88], now, &mut out); // DCD: full duplex does not wait for it
        out.write.clear();
        s.send(&[frame()], now, &mut out);
        let wire = encode(0, 33, &frame());
        assert!(out.write.windows(wire.len()).any(|w| w == wire), "{:x?}", out.write);
    }

    #[test]
    fn dama_sends_at_once_also_with_dcd() {
        let now = Instant::now();
        let p = TncParams { persistence: 0, ..params() };
        let (s, mut out) = ready(&p, now);
        let mut s = s.with_seed(12345);
        s.set_dama(true, &mut out);
        s.input(&[0x88], now, &mut out); // DCD: the master's carrier still there
        s.send(&[frame()], now, &mut out);
        s.service(now, &mut out);
        assert_eq!(s.queued(), 0, "sent at once, as FlexNet");
        // without DAMA the DCD is waited for
        s.set_dama(false, &mut out);
        s.send(&[frame()], now, &mut out);
        s.service(now + Duration::from_millis(500), &mut out);
        assert!(s.queued() > 0, "waits for the channel");
    }

    #[test]
    fn queue_drops_oldest() {
        let now = Instant::now();
        let (mut s, mut out) = ready(&params(), now);
        s.input(&[0x88], now, &mut out); // DCD: everything waits
        let big = vec![0x55u8; 300];
        for _ in 0..40 {
            s.send(std::slice::from_ref(&big), now, &mut out);
        }
        assert!(s.queued() <= MAX_QUEUE);
        assert!(s.queue.iter().all(|f| f[0] == PRIO_TX));
        let one = encode(0, 25, &big).len();
        assert_eq!(s.queued() % one, 0);
    }

    #[test]
    fn nothing_is_sent_out_of_step() {
        let now = Instant::now();
        let mut s = Sixpack::new(&TncParams { full_duplex: true, ..params() });
        let mut out = Output::default();
        s.start(now, &mut out);
        out = Output::default();
        s.send(&[frame()], now, &mut out);
        assert!(out.write.is_empty());
        assert_eq!(s.queued(), 0);
        // in step, but no priority byte yet: the frame waits
        s.input(&[FOUND_TNC], now, &mut out);
        s.send(&[frame()], now, &mut out);
        assert_eq!(out.write, [LED_IDLE | LED_STA]);
        assert!(s.queued() > 0);
        out = Output::default();
        s.input(&[0x80], now, &mut out);
        s.service(now, &mut out);
        assert_eq!(out.write, encode(0, 25, &frame()));
    }

    #[test]
    fn calibration() {
        let now = Instant::now();
        let p = TncParams { full_duplex: true, ..on_tnc(1) };
        let (mut s, mut out) = ready_in(&p, 2, now);
        s.calibrate(1, now, &mut out);
        assert_eq!(out.write, [CALIBRATE | 1]);
        assert_eq!(s.calibrating(), (3, true));
        // frames wait while it runs
        out = Output::default();
        s.send(&[frame()], now, &mut out);
        s.service(now, &mut out);
        assert_eq!(out.write, [LED_IDLE | 1 | LED_STA]);
        // it ends; the frame goes first, the next calibration once the TNC has sent it
        out = Output::default();
        s.input(&[CALIBRATE | 1], now, &mut out);
        s.service(now, &mut out);
        assert_eq!(out.write, encode(1, 25, &frame()));
        out = Output::default();
        s.input(&[0xA1], now, &mut out);
        s.service(now, &mut out);
        assert_eq!(out.write, [LED_IDLE | 1, CALIBRATE | 1]);
        // 0 starts no more
        s.calibrate(0, now, &mut out);
        assert_eq!(s.calibrating(), (0, true));
        // one that does not end is given up after 20 s
        for i in 1..=20 {
            s.input(&[RESYNC + 2, 0x81], now, &mut out);
            s.service(now + Duration::from_secs(i), &mut out);
        }
        assert_eq!(s.calibrating(), (0, false));
    }

    #[test]
    fn sync_and_status() {
        let t0 = Instant::now();
        let mut s = Sixpack::new(&params());
        let mut out = Output::default();
        s.start(t0, &mut out);
        // no TNC: "ready" is shown first, the first service corrects it
        s.service(t0, &mut out);
        assert_eq!(
            out.status,
            Some((DeviceStatus::Init, Detail::TncNoAnswer { port: "COM3".into() }))
        );
        // the count request every second; no LED byte while there is no TNC
        out = Output::default();
        let wait = s.service(t0 + TICK, &mut out).unwrap();
        assert_eq!(out.write, [RESYNC]);
        assert_eq!(wait, TICK);
        // the TNC answers
        let t1 = t0 + Duration::from_millis(1500);
        out = Output::default();
        s.input(&[FOUND_TNC], t1, &mut out);
        s.service(t1, &mut out);
        assert_eq!(out.status, Some((DeviceStatus::Ready, Detail::Text("COM3, 9600".into()))));
        // in step for four seconds after the answer
        out = Output::default();
        for i in 2..=5 {
            s.service(t0 + Duration::from_secs(i), &mut out);
            assert_eq!(s.in_sync(), i < 5, "{i} s");
        }
        assert_eq!(out.debug, ["6PACK: TNC antwortet nicht"]);
        assert_eq!(
            out.status,
            Some((DeviceStatus::Init, Detail::TncNoAnswer { port: "COM3".into() }))
        );
    }
}
