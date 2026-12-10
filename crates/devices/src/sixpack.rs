//! 6PACK: the host also does the channel access (p-persistence with the DCD the TNC reports)
//! and keeps the TNC in step: the TNC sends a priority byte with its state every so often, the
//! host answers each with the state of the LEDs (the watchdog of the TNC). Frames are coded in
//! six-bit characters, with TXDELAY in front and a checksum behind. As in the 6PACK driver of
//! Linux, one TNC (channel 0).
//!
//! Bytes from the TNC:
//! - bit 7 set: priority byte; bits 3..5 the state (0x08 DCD, 0x10 RX, 0x20 TX). 0xE9 answers
//!   the resync byte 0xE8 of the host.
//! - bit 6 set: standard command; 0x40 start/end of frame, 0x48 TX underrun, 0x50 RX overrun,
//!   0x58 RX buffer full.
//! - otherwise: six-bit data character (only while RX and DCD are set).
//!
//! Bytes to the TNC: 0xA0 (TX) before a coded frame, 0x40 around it; LED bytes 0x60 (idle),
//! 0x68 (connected), 0x70 (TX).

use std::time::{Duration, Instant};

use crate::tnc::{Output, Protocol, TncParams};
use crate::{Detail, DeviceStatus};

pub const FOUND_TNC: u8 = 0xE9;
pub const RESYNC: u8 = 0xE8;
pub const LED_IDLE: u8 = 0x60;
pub const LED_CONNECTED: u8 = 0x68;
pub const LED_TX: u8 = 0x70;
pub const PRIO_TX: u8 = 0xA0;
pub const FRAME_MARK: u8 = 0x40;

/// Without TNC: send the resync byte again after this.
const RESYNC_TIMEOUT: Duration = Duration::from_millis(5000);
/// In step: resync when no priority byte came for this long.
const SYNC_TIMEOUT: Duration = Duration::from_millis(1500);
/// After opening, the device thread waits this long for the TNC before it reports ready.
const START_WAIT: Duration = Duration::from_millis(1500);
/// Coded bytes waiting for the channel at most (half duplex).
const MAX_QUEUE: usize = 8192;

/// A received frame longer than this is discarded (as KISS).
const MAX_FRAME: usize = crate::kiss::MAX_FRAME;

/// The address field of an AX.25 frame: 2 to 10 addresses of 7 bytes, the last one with the
/// extension bit, the call signs in upper case letters, digits and blanks; a control byte after
/// it.
pub fn valid_ax25_address(s: &[u8]) -> bool {
    let Some(last) = s.iter().position(|b| b & 1 != 0).map(|i| i + 1) else {
        return false;
    };
    if !(14..=70).contains(&last) || last % 7 != 0 || s.len() <= last {
        return false;
    }
    s[..last].iter().enumerate().filter(|(i, _)| i % 7 < 6).all(|(_, b)| {
        let c = b >> 1;
        c.is_ascii_uppercase() || c.is_ascii_digit() || c == b' '
    })
}

/// Codes one frame (AX.25 without FCS) for the TNC: TXDELAY in front, checksum behind, in
/// six-bit characters, between the TX priority byte and the frame marks.
pub fn encode(tx_delay: u8, frame: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(frame.len() + 2);
    buf.push(tx_delay);
    buf.extend_from_slice(frame);
    let sum = buf.iter().fold(0u8, |s, &b| s.wrapping_add(b));
    buf.push(255u8.wrapping_sub(sum));

    let mut out = Vec::with_capacity(4 + (buf.len() / 3 + 1) * 4);
    out.push(PRIO_TX);
    out.push(FRAME_MARK);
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
struct Rng(u32);

impl Rng {
    fn from_time() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
            .unwrap_or(1);
        Rng(t | 1)
    }

    /// 0..=255
    fn byte(&mut self) -> u8 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 24) as u8
    }
}

/// 6PACK for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Sixpack {
    params: TncParams,
    ready_text: String,
    /// State of the TNC (TX, RX, DCD) from the last priority byte that had one.
    status: u8,
    /// The same from the last priority byte (channel access).
    status1: u8,
    /// LED state, sent back for every priority byte.
    led: u8,
    /// Six-bit characters of the group being received.
    raw: [u8; 3],
    raw_count: usize,
    /// The bytes of the frame being received.
    cooked: Vec<u8>,
    overflow: bool,
    in_sync: bool,
    shown_sync: bool,
    last_sync: Instant,
    /// Coded frames waiting for the channel (half duplex).
    queue: Vec<u8>,
    next_try: Instant,
    rng: Rng,
}

impl Sixpack {
    pub fn new(params: &TncParams) -> Self {
        let now = Instant::now();
        Sixpack {
            params: params.clone(),
            ready_text: params.ready_text(),
            status: 1,
            status1: 1,
            led: LED_IDLE,
            raw: [0; 3],
            raw_count: 0,
            cooked: Vec::new(),
            overflow: false,
            in_sync: false,
            shown_sync: true,
            last_sync: now,
            queue: Vec::new(),
            next_try: now,
            rng: Rng::from_time(),
        }
    }

    /// Fixes the random numbers of the channel access (tests).
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.rng = Rng(seed | 1);
        self
    }

    /// The TNC answers.
    pub fn in_sync(&self) -> bool {
        self.in_sync
    }

    /// Coded bytes waiting for the channel.
    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    fn resync(&mut self, out: &mut Output) {
        self.raw_count = 0;
        self.cooked.clear();
        self.overflow = false;
        self.status = 1;
        self.status1 = 1;
        // as in Linux: what waits for the channel is dropped; layer 2 sends it again
        self.queue.clear();
        self.led = LED_IDLE;
        self.in_sync = false;
        out.write.extend_from_slice(&[LED_IDLE, RESYNC]);
    }

    fn priority(&mut self, mut b: u8, now: Instant, out: &mut Output) {
        if b & 0x38 != 0 {
            // RX and DCD can only be set together when DCD has come before without RX;
            // otherwise something went wrong in the transmission, and the data that follows
            // is not read
            if self.status & 0x08 == 0 && b & 0x18 == 0x18 {
                if self.status != 1 {
                    out.debug("6PACK: Protokollfehler");
                }
                b &= !0x18;
            }
            self.status = b & 0x38;
        }
        // the watchdog of the TNC
        out.write.push(self.led);
        if self.in_sync {
            self.last_sync = now;
        }
        self.status1 = b & 0x38;
    }

    fn data_char(&mut self, b: u8) {
        if self.raw_count != 3 {
            self.raw[self.raw_count] = b;
            self.raw_count += 1;
            return;
        }
        self.raw_count = 0;
        if self.cooked.len() + 3 > MAX_FRAME {
            self.overflow = true;
            return;
        }
        let r = self.raw;
        self.cooked.push(r[0] | ((r[1] << 2) & 0xC0));
        self.cooked.push((r[1] & 0x0F) | ((r[2] << 2) & 0xF0));
        self.cooked.push((r[2] & 0x03) | (b << 2));
    }

    fn end_of_frame(&mut self, out: &mut Output) {
        if self.raw_count == 0 && self.cooked.is_empty() {
            // start of a frame
            if self.status & 0x18 == 0x18 {
                self.led = LED_CONNECTED;
                out.write.push(self.led);
            }
            return;
        }

        self.led = LED_IDLE;
        out.write.push(self.led);

        // fill the last group with zeros; 2 characters carry one byte, 3 carry two
        let rest = self.raw_count;
        if rest != 0 {
            for _ in rest..=3 {
                self.data_char(0);
            }
            let cut = match rest {
                2 => 2,
                3 => 1,
                _ => 0,
            };
            let len = self.cooked.len().saturating_sub(cut);
            self.cooked.truncate(len);
        }

        let sum = self.cooked.iter().fold(0u8, |s, &b| s.wrapping_add(b));
        if self.overflow {
            out.debug("6PACK: Frame zu lang");
        } else if sum != 0xFF {
            out.debug(format!("6PACK: Prüfsumme falsch ({sum:02x})"));
        } else if self.cooked.len() > 2 {
            // As sent: one byte in front (TXDELAY when sending), the checksum behind. Linux
            // skips the first byte, but keeps the checksum; a TNC that sends nothing in front
            // would lose the first byte of the address. Take the frame whose address field is
            // valid.
            let n = self.cooked.len();
            let a = &self.cooked[1..n - 1];
            let b = &self.cooked[..n - 1];
            if valid_ax25_address(a) {
                out.received(a.to_vec());
            } else if valid_ax25_address(b) {
                out.received(b.to_vec());
            } else {
                out.debug("6PACK: Frame ohne gültige Adresse");
            }
        }
        self.cooked.clear();
        self.overflow = false;
        self.raw_count = 0;
    }

    fn standard(&mut self, b: u8, out: &mut Output) {
        match b & 0xF8 {
            0x40 => self.end_of_frame(out),
            c @ (0x48 | 0x50 | 0x58) => {
                out.debug(match c {
                    0x48 => "6PACK: TX-Unterlauf",
                    0x50 => "6PACK: RX-Überlauf",
                    _ => "6PACK: RX-Puffer voll",
                });
                self.raw_count = 0;
                self.cooked.clear();
                self.overflow = false;
            }
            _ => {}
        }
    }
}

impl Protocol for Sixpack {
    fn start(&mut self, now: Instant, out: &mut Output) {
        self.status = 1;
        self.status1 = 1;
        self.led = LED_IDLE;
        self.raw_count = 0;
        self.cooked.clear();
        self.overflow = false;
        self.queue.clear();
        self.in_sync = false;
        // the device thread shows "ready" when the TNC has answered by the first call of
        // service; otherwise service reports that it does not
        self.shown_sync = true;
        out.write.push(RESYNC);
        self.last_sync = now;
    }

    fn start_wait(&self) -> Duration {
        START_WAIT
    }

    fn started(&self) -> bool {
        self.in_sync
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        for &b in data {
            if b == FOUND_TNC {
                self.in_sync = true;
                self.last_sync = now;
            }
            if b & 0x80 != 0 {
                self.priority(b, now, out);
            } else if b & 0x40 != 0 {
                self.standard(b, out);
            } else if self.status & 0x18 == 0x18 {
                self.data_char(b);
            }
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        let mut s = Vec::new();
        for f in frames {
            s.extend(encode(self.params.tx_delay, f));
        }
        if self.params.full_duplex {
            out.write.push(LED_TX);
            out.write.extend(s);
            out.write.push(LED_IDLE);
            return;
        }
        if self.queue.is_empty() {
            self.next_try = now;
        }
        self.queue.extend(s);
        // While the channel is busy, T1 adds repetitions of frames already waiting: drop the
        // oldest frames (each starts with the TX priority byte, which the coded data never has).
        while self.queue.len() > MAX_QUEUE {
            let Some(n) = self.queue[1..].iter().position(|&b| b == PRIO_TX) else {
                break;
            };
            self.queue.drain(..n + 1);
        }
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        // keep in step with the TNC
        let mut limit = if self.in_sync { SYNC_TIMEOUT } else { RESYNC_TIMEOUT };
        if now.duration_since(self.last_sync) >= limit {
            if self.in_sync {
                out.debug("6PACK: TNC antwortet nicht, Resync");
            }
            self.resync(out);
            self.last_sync = now;
            limit = RESYNC_TIMEOUT;
        }
        let mut result = limit.saturating_sub(now.duration_since(self.last_sync));

        // channel access: p-persistence while the TNC reports no DCD
        if !self.queue.is_empty() {
            if now >= self.next_try {
                // p = (P + 1) / 256 as in KISS; P = 0 must still send
                if self.status1 & 0x08 == 0 && self.rng.byte() <= self.params.persistence {
                    out.write.push(LED_TX);
                    out.write.append(&mut self.queue);
                    out.write.push(LED_IDLE);
                } else {
                    self.next_try =
                        now + Duration::from_millis((self.params.slot_time as u64 + 1) * 10);
                }
            }
            if !self.queue.is_empty() {
                result = result.min(self.next_try.saturating_duration_since(now));
            }
        }

        // status
        if self.in_sync != self.shown_sync {
            self.shown_sync = self.in_sync;
            if self.in_sync {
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

    /// The characters a TNC sends for a received frame: as the host codes it, without the
    /// TX priority byte.
    fn as_received(tx_delay: u8, f: &[u8]) -> Vec<u8> {
        encode(tx_delay, f)[1..].to_vec()
    }

    /// A 6PACK device that the TNC has answered; RX and DCD set.
    fn receiving(now: Instant) -> (Sixpack, Output) {
        let mut s = Sixpack::new(&params()).with_seed(7);
        let mut out = Output::default();
        s.start(now, &mut out);
        assert_eq!(out.write, [RESYNC]);
        // FOUND_TNC, then DCD, then DCD + RX
        s.input(&[FOUND_TNC, 0x88, 0x98], now, &mut out);
        assert!(s.in_sync());
        assert!(s.started());
        (s, Output::default())
    }

    #[test]
    fn encode_bytes() {
        // TXDELAY 25, frame [1, 2], checksum 255 - 28 = 227 (0xE3)
        // one byte left in the last group: two characters
        assert_eq!(encode(25, &[1, 2]), [0xA0, 0x40, 0x19, 0x01, 0x02, 0x00, 0x23, 0x30, 0x40]);
        // TXDELAY 0, frame [0xFF], checksum 0: one full group
        assert_eq!(encode(0, &[0xFF]), [0xA0, 0x40, 0x00, 0x0F, 0x3C, 0x00, 0x40]);
    }

    #[test]
    fn address_check() {
        let f = frame();
        assert!(valid_ax25_address(&f));
        assert!(!valid_ax25_address(&f[1..]));
        assert!(!valid_ax25_address(&f[..14])); // no control byte
        let mut lower = f.clone();
        lower[0] = b'a' << 1;
        assert!(!valid_ax25_address(&lower));
        let mut odd = f.clone();
        odd[6] = 0x61; // extension bit after one address
        assert!(!valid_ax25_address(&odd));
    }

    #[test]
    fn receive_frame() {
        let now = Instant::now();
        let (mut s, mut out) = receiving(now);
        let wire = as_received(25, &frame());
        s.input(&wire, now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        // LED: connected at the start of the frame, idle at its end
        assert_eq!(out.write, [LED_CONNECTED, LED_IDLE]);
        assert!(out.debug.is_empty());
    }

    #[test]
    fn receive_all_lengths() {
        // groups of 1, 2 and 3 bytes at the end
        let now = Instant::now();
        for extra in 0..6 {
            let mut f = frame();
            f.extend((0..extra).map(|i| 0xA5 ^ i as u8));
            let (mut s, mut out) = receiving(now);
            s.input(&as_received(0, &f), now, &mut out);
            assert_eq!(out.frames, vec![f], "extra {extra}");
        }
    }

    #[test]
    fn receive_without_leading_byte() {
        // a TNC that sends nothing in front: the checksum covers the frame alone
        let now = Instant::now();
        let f = frame();
        let sum = f.iter().fold(0u8, |s, &b| s.wrapping_add(b));
        let mut body = f.clone();
        body.push(255u8.wrapping_sub(sum));
        let mut wire = vec![FRAME_MARK];
        for g in body.chunks(3) {
            let (b0, b1, b2) = (g[0], *g.get(1).unwrap_or(&0), *g.get(2).unwrap_or(&0));
            wire.push(b0 & 0x3F);
            wire.push(((b0 >> 6) << 4) | (b1 & 0x0F));
            if g.len() >= 2 {
                wire.push(((b1 >> 4) << 2) | (b2 & 0x03));
            }
            if g.len() >= 3 {
                wire.push(b2 >> 2);
            }
        }
        wire.push(FRAME_MARK);
        let (mut s, mut out) = receiving(now);
        s.input(&wire, now, &mut out);
        assert_eq!(out.frames, vec![f]);
    }

    #[test]
    fn receive_bad_checksum() {
        let now = Instant::now();
        let (mut s, mut out) = receiving(now);
        let mut wire = as_received(25, &frame());
        wire[5] ^= 0x01;
        s.input(&wire, now, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug.len(), 1);
        assert!(out.debug[0].starts_with("6PACK: Prüfsumme falsch"));
    }

    #[test]
    fn data_needs_rx_and_dcd() {
        let now = Instant::now();
        let mut s = Sixpack::new(&params());
        let mut out = Output::default();
        s.start(now, &mut out);
        // RX and DCD at once without DCD before: protocol error, data ignored
        s.input(&[0x98], now, &mut out);
        s.input(&as_received(25, &frame()), now, &mut out);
        assert!(out.frames.is_empty());
    }

    #[test]
    fn priority_answers_led() {
        let now = Instant::now();
        let mut s = Sixpack::new(&params());
        let mut out = Output::default();
        s.start(now, &mut out);
        out.write.clear();
        s.input(&[0x80, 0x80], now, &mut out);
        assert_eq!(out.write, [LED_IDLE, LED_IDLE]);
        assert!(!s.in_sync());
    }

    #[test]
    fn underrun_drops_frame() {
        let now = Instant::now();
        let (mut s, mut out) = receiving(now);
        let wire = as_received(25, &frame());
        s.input(&wire[..6], now, &mut out);
        s.input(&[0x48], now, &mut out);
        s.input(&wire, now, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        assert_eq!(out.debug, ["6PACK: TX-Unterlauf"]);
    }

    #[test]
    fn full_duplex_sends_at_once() {
        let now = Instant::now();
        let p = TncParams { full_duplex: true, ..params() };
        let mut s = Sixpack::new(&p);
        let mut out = Output::default();
        s.send(&[frame()], now, &mut out);
        let mut expect = vec![LED_TX];
        expect.extend(encode(p.tx_delay, &frame()));
        expect.push(LED_IDLE);
        assert_eq!(out.write, expect);
    }

    #[test]
    fn half_duplex_waits_for_channel() {
        let now = Instant::now();
        let p = TncParams { persistence: 255, ..params() };
        let mut s = Sixpack::new(&p);
        let mut out = Output::default();
        s.start(now, &mut out);
        s.input(&[FOUND_TNC, 0x88], now, &mut out); // DCD: channel busy
        out = Output::default();
        s.send(&[frame()], now, &mut out);
        assert!(out.write.is_empty());
        let coded = s.queued();
        assert!(coded > 0);

        // busy: try again after a slot (slot time 10 = 110 ms)
        let wait = s.service(now, &mut out).unwrap();
        assert_eq!(wait, Duration::from_millis(110));
        assert!(out.write.is_empty());
        // channel free
        s.input(&[0x80], now, &mut out);
        out = Output::default();
        let t = now + Duration::from_millis(110);
        s.service(t, &mut out);
        assert_eq!(out.write.len(), coded + 2);
        assert_eq!(out.write[0], LED_TX);
        assert_eq!(*out.write.last().unwrap(), LED_IDLE);
        assert_eq!(s.queued(), 0);
    }

    #[test]
    fn persistence_zero_still_sends() {
        let now = Instant::now();
        let p = TncParams { persistence: 0, ..params() };
        let mut s = Sixpack::new(&p).with_seed(12345);
        let mut out = Output::default();
        s.start(now, &mut out);
        s.input(&[FOUND_TNC, 0x80], now, &mut out);
        s.send(&[frame()], now, &mut out);
        let mut t = now;
        for _ in 0..10_000 {
            if s.queued() == 0 {
                return;
            }
            // the TNC keeps reporting a free channel
            s.input(&[0x80], t, &mut out);
            s.service(t, &mut out);
            t += Duration::from_millis(110);
        }
        panic!("never sent");
    }

    #[test]
    fn queue_drops_oldest() {
        let now = Instant::now();
        let mut s = Sixpack::new(&params());
        let mut out = Output::default();
        let big = vec![0x55u8; 300];
        for _ in 0..40 {
            s.send(std::slice::from_ref(&big), now, &mut out);
        }
        assert!(s.queued() <= MAX_QUEUE);
        assert_eq!(s.queue[0], PRIO_TX);
        let one = encode(25, &big).len();
        assert_eq!(s.queued() % one, 0);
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
        // resync after 5 s
        out = Output::default();
        let wait = s.service(t0 + Duration::from_secs(5), &mut out).unwrap();
        assert_eq!(out.write, [LED_IDLE, RESYNC]);
        assert_eq!(wait, RESYNC_TIMEOUT);
        // the TNC answers
        let t1 = t0 + Duration::from_secs(6);
        out = Output::default();
        s.input(&[FOUND_TNC], t1, &mut out);
        s.service(t1, &mut out);
        assert_eq!(out.status, Some((DeviceStatus::Ready, Detail::Text("COM3, 9600".into()))));
        // in step: priority bytes keep it so; without them a resync follows after 1.5 s
        out = Output::default();
        s.input(&[0x80], t1 + Duration::from_millis(1000), &mut out);
        assert!(s.service(t1 + Duration::from_millis(2000), &mut out).is_some());
        assert!(s.in_sync());
        s.service(t1 + Duration::from_millis(2500), &mut out);
        assert!(!s.in_sync());
        assert_eq!(out.debug, ["6PACK: TNC antwortet nicht, Resync"]);
    }
}
