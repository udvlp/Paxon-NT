//! The PR430: a 70 cm packet radio transceiver with its modem (9600 baud FSK, 1200 baud
//! AFSK) that speaks 6PACK at 57600 baud, as the FlexNet driver `pr430.dll` (version 0.6) drives
//! it. Paxon runs layer 2 and the channel access as for 6PACK ([`crate::sixpack`]).
//!
//! The driver extends 6PACK by frames that never go on air; they are coded as data frames
//! (channel 0) whose first byte, where a frame to send has its TXDELAY, is 0xFC or above
//! (the TXDELAY of a frame to send is at most [`MAX_TX_DELAY`]):
//! - 0xFE: a command to the transceiver, or its answer ([`cmd`]): the frequency (raster
//!   12.5 kHz from 400 MHz, two bytes) with the repeater shift (100 kHz steps, signed), the
//!   mode, the transmit power, and the state of the receiver (S meter, centre, deviation).
//! - 0xFF from the transceiver: four bytes about itself.
//!
//! Without the TXDELAY byte in front, a frame from the transceiver is AX.25 as from a 6PACK
//! TNC. Frames on channel 7 carry the received audio in FM mode (unused here).
//!
//! As the driver: the host sends the resync byte 0xE8 every 100 ms and the LED byte every
//! second and when it changes (CON while a frame is received, STA while own frames are not yet
//! sent); the transceiver counts as there while it sends priority bytes with its state (at
//! least one in [`ALIVE`]). A priority byte with the RX bit announces a frame: a frame that no
//! priority byte has announced is dropped, announced frames that do not come are forgotten
//! after [`PENDING_SECONDS`]. One with the TX bit reports a frame sent; frames not reported
//! are forgotten after as long. A calibration (0xE0, answered with 0xE0, at most
//! [`PENDING_SECONDS`]) starts when the transceiver is free: nothing to send or unreported,
//! no DCD, no frame announced; meanwhile nothing is sent. Every second the host asks
//! alternately for the frequency and for the mode; a frequency, mode or power of the settings
//! that the transceiver does not have is sent to it, the frequency and mode again until the
//! transceiver reports them: [`TRIES`] times, then every [`RETRY_SECONDS`]. They can be changed
//! while the port is open ([`Protocol::set_radio`]); what the transceiver has is asked for at once
//! then.
//!
//! The 6PACK firmware of the Quansheng UV-K5 V3 speaks the same and works on 2 m too, which the
//! channel numbers of the PR430 cannot name. It has a command of its own for that
//! ([`cmd::FREQUENCY_HZ`]) and leaves the PR430's question for the frequency unanswered on 2 m.
//! The PR430 never sees that command in normal use: it is asked for only when the settings want
//! a frequency on 2 m or [`UNANSWERED`] questions got no answer, in turn with the PR430's own,
//! and a frequency is set by it only once the transceiver has answered it.

use std::time::{Duration, Instant};

use crate::queue::{Queue, expired_note};
use crate::sixpack::{
    self, CALIBRATE, CALIBRATIONS_PER_MINUTE, FRAME_MARK, LED_CON, LED_IDLE, LED_STA, RESYNC, Rng,
    code, encode,
};
use crate::tnc::{Output, Protocol, TncParams};
use crate::{ChannelAccess, Detail, DeviceStatus, RadioSetting, RadioState};

/// The speed of the serial port (8N1, no handshake).
pub const BAUDRATE: u32 = 57600;
/// The highest TXDELAY of a frame to send; the values above mark the frames of the driver.
pub const MAX_TX_DELAY: u8 = sixpack::MAX_TX_DELAY;
/// First byte of a command or answer.
pub const CONTROL: u8 = 0xFE;
/// First byte of what the transceiver says about itself.
pub const INFO: u8 = 0xFF;

/// The commands (second byte after [`CONTROL`]).
pub mod cmd {
    /// To the transceiver: channel high, channel low, shift; without bytes the question. The
    /// answer has the same bytes.
    pub const FREQUENCY: u8 = 0x01;
    /// To the transceiver: the mode byte ([`super::MODE_FSK`] …); without bytes the question.
    pub const MODE: u8 = 0x02;
    /// To the transceiver: the power byte ([`super::POWER_LEVELS`]).
    pub const POWER: u8 = 0x03;
    /// From the transceiver: S meter (bits 0..5) and two more bits, centre, deviation.
    pub const STATE: u8 = 0x10;
    /// UV-K5 V3 only. To the transceiver: frequency (32 bits) and shift (32 bits, signed) in Hz,
    /// high byte first; without bytes the question. The answer has the same bytes.
    pub const FREQUENCY_HZ: u8 = 0x20;
}

/// The mode bytes: 9600 baud FSK, 1200 baud AFSK, FM (speech, received audio on channel 7).
pub const MODE_FSK: u8 = 0x80;
pub const MODE_AFSK: u8 = 0x81;
pub const MODE_FM: u8 = 0x10;

/// The power bytes of the levels 0 to 3 (the settings offer 1 low, 2 medium, 3 high).
pub const POWER_LEVELS: [u8; 4] = [0x00, 0x10, 0x40, 0xFF];

/// The frequencies the driver sets lie between these (both excluded), also with the shift.
pub const FREQUENCY_MIN: u32 = 430_000_000;
pub const FREQUENCY_MAX: u32 = 440_000_000;
/// The same on 2 m, for a transceiver that knows [`cmd::FREQUENCY_HZ`].
pub const FREQUENCY_MIN_2M: u32 = 144_000_000;
pub const FREQUENCY_MAX_2M: u32 = 146_000_000;

/// The shifts the control program of the driver offers, and the one of the repeaters on 2 m,
/// in Hz.
pub const SHIFTS: [i32; 9] =
    [-9_400_000, -7_600_000, -1_600_000, -600_000, 0, 600_000, 1_600_000, 7_600_000, 9_400_000];

/// The driver's timer.
const TICK: Duration = Duration::from_millis(100);
/// Without a priority byte for this long the transceiver counts as gone.
pub const ALIVE: Duration = Duration::from_secs(4);
/// Seconds after which announced frames that did not come, and sent frames the transceiver
/// did not report, are forgotten; also the longest calibration.
pub const PENDING_SECONDS: u8 = 20;
/// Questions for the frequency without an answer, after which [`cmd::FREQUENCY_HZ`] is tried.
pub const UNANSWERED: u8 = 2;
/// A frequency or mode the transceiver does not take over is refused after so many times, ...
pub const TRIES: u8 = 3;
/// ... and sent again only every so many seconds.
pub const RETRY_SECONDS: u8 = 30;
/// Ticks after a change until the transceiver has been asked for the mode; for the frequency at
/// [`CHECK_FREQUENCY`]. It takes a change over within a tick.
const CHECK: u8 = 5;
const CHECK_FREQUENCY: u8 = 3;
/// After opening, the device thread waits this long for the transceiver before it reports
/// ready.
const START_WAIT: Duration = Duration::from_millis(1500);
/// A received frame longer than this is dropped (as the driver).
const MAX_FRAME: usize = 400;
/// Coded bytes waiting for the channel at most.
const MAX_QUEUE: usize = 8192;

/// A mode of the transceiver, as the settings and the driver number it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// 9600 baud FSK (1)
    Fsk = 1,
    /// 1200 baud AFSK (2)
    Afsk = 2,
    /// FM speech (3); no packet radio
    Fm = 3,
}

impl Mode {
    /// 1, 2, 3; None otherwise.
    pub fn from_number(n: u32) -> Option<Mode> {
        match n {
            1 => Some(Mode::Fsk),
            2 => Some(Mode::Afsk),
            3 => Some(Mode::Fm),
            _ => None,
        }
    }

    /// The byte of the command.
    pub fn byte(self) -> u8 {
        match self {
            Mode::Fsk => MODE_FSK,
            Mode::Afsk => MODE_AFSK,
            Mode::Fm => MODE_FM,
        }
    }

    /// The mode of an answer byte.
    pub fn of_byte(b: u8) -> Mode {
        if b & 0x10 != 0 {
            Mode::Fm
        } else if b & 0x7F == 1 {
            Mode::Afsk
        } else {
            Mode::Fsk
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Fsk => "FSK 9600",
            Mode::Afsk => "AFSK 1200",
            Mode::Fm => "FM",
        }
    }
}

/// What the settings set on the transceiver; what is 0 (None) stays as the transceiver has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Radio {
    /// Hz; set only between [`FREQUENCY_MIN`] and [`FREQUENCY_MAX`], or on 2 m between
    /// [`FREQUENCY_MIN_2M`] and [`FREQUENCY_MAX_2M`], also with the shift.
    pub frequency: u32,
    /// Hz, signed, set with the frequency.
    pub shift: i32,
    pub mode: Option<Mode>,
    /// 1 low, 2 medium, 3 high (index into [`POWER_LEVELS`]); 0 unchanged.
    pub power: u8,
}

impl From<RadioSetting> for Radio {
    fn from(s: RadioSetting) -> Radio {
        Radio {
            frequency: s.frequency,
            shift: s.shift,
            mode: Mode::from_number(s.mode).filter(|m| *m != Mode::Fm),
            power: if s.power < POWER_LEVELS.len() as u32 { s.power as u8 } else { 0 },
        }
    }
}

impl From<Radio> for RadioSetting {
    fn from(r: Radio) -> RadioSetting {
        RadioSetting {
            frequency: r.frequency,
            shift: r.shift,
            mode: r.mode.map_or(0, |m| m as u32),
            power: r.power.into(),
        }
    }
}

impl Radio {
    /// The frequency lies between the two, also with the shift.
    fn inside(&self, min: u32, max: u32) -> bool {
        let inside = |f: i64| f > min as i64 && f < max as i64;
        inside(self.frequency as i64) && inside(self.frequency as i64 + self.shift as i64)
    }

    /// The frequency is one of the PR430's band.
    fn on_70cm(&self) -> bool {
        self.inside(FREQUENCY_MIN, FREQUENCY_MAX)
    }

    /// The frequency is one that needs [`cmd::FREQUENCY_HZ`].
    fn on_2m(&self) -> bool {
        self.inside(FREQUENCY_MIN_2M, FREQUENCY_MAX_2M)
    }
}

/// The channel number of a frequency, as the driver computes it: the 12.5 kHz steps above
/// 400 MHz (rounded down).
pub fn channel(frequency: u32) -> u32 {
    frequency.wrapping_mul(2).wrapping_sub(799_999_999) / 25_000
}

/// The frequency of the channel bytes of an answer.
pub fn frequency_of(hi: u8, lo: u8) -> u32 {
    ((hi as u32 + 125) * 256 + lo as u32) * 12_500
}

/// A frequency for the status: "438.300 MHz", with a shift "438.300 MHz -7.6".
pub fn frequency_text(frequency: u32, shift: i32) -> String {
    let khz = frequency / 1000;
    let mut s = format!("{}.{:03} MHz", khz / 1000, khz % 1000);
    if shift != 0 {
        let steps = shift.unsigned_abs() / 100_000;
        let sign = if shift < 0 { '-' } else { '+' };
        s.push_str(&format!(" {sign}{}.{}", steps / 10, steps % 10));
    }
    s
}

/// Codes a command for the transceiver: [`CONTROL`] in the place of TXDELAY, between the frame
/// marks, without the TX priority byte.
pub fn command(bytes: &[u8]) -> Vec<u8> {
    let mut buf = vec![CONTROL];
    buf.extend_from_slice(bytes);
    let mut coded = code(0, buf);
    coded.remove(0);
    coded
}

/// The command that sets frequency and shift.
pub fn set_frequency(frequency: u32, shift: i32) -> Vec<u8> {
    let ch = channel(frequency);
    command(&[cmd::FREQUENCY, (ch >> 8) as u8, ch as u8, (shift / 100_000) as i8 as u8])
}

/// The command that sets frequency and shift in Hz ([`cmd::FREQUENCY_HZ`]).
pub fn set_frequency_hz(frequency: u32, shift: i32) -> Vec<u8> {
    let mut c = vec![cmd::FREQUENCY_HZ];
    c.extend_from_slice(&frequency.to_be_bytes());
    c.extend_from_slice(&shift.to_be_bytes());
    command(&c)
}

/// The state of the receiver ([`cmd::STATE`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReceiverState {
    /// 0..252
    pub s_meter: u8,
    pub centre: i8,
    pub deviation: u8,
}

/// The PR430 for the TNC device thread.
#[derive(Debug, Clone)]
pub struct Pr430 {
    params: TncParams,
    /// What the settings want.
    want: Radio,
    // receiving
    /// Between frame marks of channel 0.
    in_frame: bool,
    /// Position in the group of four characters (three bytes).
    group: u8,
    /// The bits of the group not yet in a byte.
    held: u8,
    cooked: Vec<u8>,
    overflow: bool,
    // state of the transceiver
    /// The last priority byte with a state (0x80..0xBF).
    last_alive: Option<Instant>,
    shown_alive: bool,
    dcd: bool,
    /// Frames the transceiver has announced and not yet sent, and the seconds they are waited
    /// for.
    rx_announced: u32,
    rx_left: u8,
    /// Frames sent and not yet reported sent, and the seconds they are waited for.
    tx_pending: u32,
    tx_left: u8,
    /// Calibrations still to start, and the seconds the running one has left.
    calibrations: u32,
    calibrating_left: u8,
    /// The LED bits last sent.
    led: u8,
    /// What the transceiver has reported or has been told last (the driver's "Ist").
    frequency: u32,
    shift: i32,
    mode: Option<Mode>,
    power: u8,
    /// The same as it was reported last.
    reported: Radio,
    /// It was told the frequency, the mode and has not reported it since.
    told_frequency: bool,
    told_mode: bool,
    /// How often it was told the frequency, the mode wanted without reporting it.
    tries_frequency: u8,
    tries_mode: u8,
    /// Seconds until it is told again after [`TRIES`].
    retry_left: u8,
    /// The settings were changed while the port is open: what it is told it is asked for soon.
    changed: bool,
    /// Ticks until then ([`CHECK`]).
    check: u8,
    /// The state told last.
    shown_state: Option<RadioState>,
    /// The transceiver has answered [`cmd::FREQUENCY_HZ`]: from then on only that is used.
    knows_hz: bool,
    /// Questions for the frequency since the last answer.
    unanswered: u8,
    /// Those with [`cmd::FREQUENCY_HZ`] that it has never answered.
    hz_unanswered: u8,
    /// The next question for the frequency is [`cmd::FREQUENCY_HZ`], if it is tried.
    try_hz: bool,
    /// The frequency and mode the status shows.
    shown_radio: Option<(u32, i32, Option<Mode>)>,
    info: Option<[u8; 4]>,
    receiver: ReceiverState,
    // timer
    next_tick: Instant,
    ticks: u8,
    ask_mode: bool,
    // sending
    queue: Queue,
    next_try: Instant,
    rng: Rng,
    /// Under DAMA: send at once, without looking at the DCD (as FlexNet).
    dama: bool,
}

impl Pr430 {
    pub fn new(params: &TncParams, want: Radio) -> Self {
        let now = Instant::now();
        Pr430 {
            params: params.clone(),
            want,
            in_frame: false,
            group: 0,
            held: 0,
            cooked: Vec::new(),
            overflow: false,
            last_alive: None,
            shown_alive: true,
            dcd: false,
            rx_announced: 0,
            rx_left: 0,
            tx_pending: 0,
            tx_left: 0,
            calibrations: 0,
            calibrating_left: 0,
            led: 0,
            frequency: 0,
            shift: 0,
            mode: None,
            power: 0,
            reported: Radio::default(),
            told_frequency: false,
            told_mode: false,
            tries_frequency: 0,
            tries_mode: 0,
            retry_left: 0,
            changed: false,
            check: 0,
            shown_state: None,
            knows_hz: false,
            unanswered: 0,
            hz_unanswered: 0,
            try_hz: true,
            shown_radio: None,
            info: None,
            receiver: ReceiverState::default(),
            next_tick: now,
            ticks: 0,
            ask_mode: false,
            queue: Queue::default(),
            next_try: now,
            rng: Rng::from_time(),
            dama: false,
        }
    }

    /// Fixes the random numbers of the channel access (tests).
    pub fn with_seed(mut self, seed: u32) -> Self {
        self.rng = Rng(seed | 1);
        self
    }

    /// The transceiver has sent a priority byte within [`ALIVE`] before `now`.
    pub fn alive(&self, now: Instant) -> bool {
        self.last_alive.is_some_and(|t| now.duration_since(t) < ALIVE)
    }

    /// Frequency, shift and mode as the transceiver reported them or was told last.
    pub fn radio(&self) -> (u32, i32, Option<Mode>) {
        (self.frequency, self.shift, self.mode)
    }

    /// What the transceiver said about itself.
    pub fn info(&self) -> Option<[u8; 4]> {
        self.info
    }

    pub fn receiver(&self) -> ReceiverState {
        self.receiver
    }

    /// Coded bytes waiting for the channel.
    pub fn queued(&self) -> usize {
        self.queue.bytes()
    }

    /// Calibrations still to start, and whether one is running.
    #[cfg(test)]
    fn calibrating(&self) -> (u32, bool) {
        (self.calibrations, self.calibrating_left > 0)
    }

    /// Frames announced and not yet received, frames sent and not yet reported.
    pub fn pending(&self) -> (u32, u32) {
        (self.rx_announced, self.tx_pending)
    }

    /// The LED bits as they should be.
    fn led_bits(&self) -> u8 {
        let mut led = 0;
        if self.in_frame && !self.cooked.is_empty() {
            led |= LED_CON;
        }
        if self.tx_pending > 0 || !self.queue.is_empty() {
            led |= LED_STA;
        }
        led
    }

    /// Sends the LED byte when its bits have changed.
    fn update_led(&mut self, out: &mut Output) {
        let led = self.led_bits();
        if led != self.led {
            self.led = led;
            out.write.push(LED_IDLE | led);
        }
    }

    /// Every second: the timers of announced and sent frames and of the calibration.
    fn second(&mut self, out: &mut Output) {
        if self.tx_pending > 0 {
            self.tx_left = self.tx_left.saturating_sub(1);
            if self.tx_left == 0 {
                out.debug("PR430: Transceiver hat Frames nicht als gesendet gemeldet");
                self.tx_pending = 0;
            }
        }
        if self.rx_announced > 0 {
            self.rx_left = self.rx_left.saturating_sub(1);
            if self.rx_left == 0 {
                out.debug("PR430: angekündigte Frames nicht gekommen");
                self.rx_announced = 0;
            }
        }
        self.calibrating_left = self.calibrating_left.saturating_sub(1);
        self.retry_left = self.retry_left.saturating_sub(1);
        self.update_led(out);
        out.write.push(LED_IDLE | self.led);
    }

    /// Starts the next calibration when the transceiver is free.
    fn start_calibration(&mut self, now: Instant, out: &mut Output) {
        let free = self.tx_pending == 0
            && self.queue.is_empty()
            && !self.dcd
            && self.rx_announced == 0
            && self.alive(now);
        if self.calibrations > 0 && self.calibrating_left == 0 && free {
            self.calibrations -= 1;
            self.calibrating_left = PENDING_SECONDS;
            out.write.push(CALIBRATE);
            out.debug("PR430: Kalibrierung");
        }
    }

    /// The status text when ready: the port, frequency and mode once known.
    fn ready_text(&self) -> String {
        let mut s = self.params.port.clone();
        if self.frequency != 0 {
            s.push_str(", ");
            s.push_str(&frequency_text(self.frequency, self.shift));
        }
        if let Some(m) = self.mode {
            s.push_str(", ");
            s.push_str(m.name());
        }
        s
    }

    fn priority(&mut self, b: u8, now: Instant) {
        match b {
            0x80..=0xBF => {
                self.last_alive = Some(now);
                self.dcd = b & 0x08 != 0;
                if b & 0x10 != 0 {
                    if self.rx_announced == 0 {
                        self.rx_left = PENDING_SECONDS;
                    }
                    self.rx_announced += 1;
                }
                if b & 0x20 != 0 && self.tx_pending > 0 {
                    self.tx_pending -= 1;
                }
            }
            // the calibration has ended
            0xE0..=0xE7 => self.calibrating_left = 0,
            // 0xE8.. (answer to the resync byte) and the others: nothing
            _ => {}
        }
    }

    fn standard(&mut self, b: u8, out: &mut Output) {
        match b & 0xF8 {
            FRAME_MARK => {
                if self.in_frame && self.cooked.len() > 1 && self.group != 1 {
                    self.end_of_frame(out);
                }
                self.in_frame = b & 0x07 == 0;
                self.cooked.clear();
                self.group = 0;
                self.overflow = false;
            }
            0x48 => out.debug("PR430: TX-Unterlauf"),
            0x50 => out.debug("PR430: RX-Überlauf"),
            0x58 => out.debug("PR430: RX-Puffer voll"),
            _ => {}
        }
    }

    fn data_char(&mut self, c: u8) {
        if !self.in_frame {
            return;
        }
        if self.cooked.len() >= MAX_FRAME {
            self.overflow = true;
            return;
        }
        let state = self.group;
        self.group = (self.group + 1) & 3;
        let byte = match state {
            0 => {
                self.held = c;
                return;
            }
            1 => {
                let b = self.held | ((c & 0x30) << 2);
                self.held = c & 0x0F;
                b
            }
            2 => {
                let b = self.held | ((c & 0x3C) << 2);
                self.held = c & 0x03;
                b
            }
            _ => self.held | (c << 2),
        };
        self.cooked.push(byte);
    }

    fn end_of_frame(&mut self, out: &mut Output) {
        if self.overflow {
            out.debug("PR430: Frame zu lang");
            return;
        }
        let sum = self.cooked.iter().fold(0u8, |s, &b| s.wrapping_add(b));
        if sum != 0xFF {
            out.debug(format!("PR430: Prüfsumme falsch ({sum:02x})"));
            // as the driver: the frame counts as the one announced
            self.rx_announced = self.rx_announced.saturating_sub(1);
            return;
        }
        let n = self.cooked.len();
        let lead = self.cooked[0];
        let body = self.cooked[1..n - 1].to_vec();
        match lead {
            INFO => {
                if let Some(i) = body.get(..4) {
                    self.info = Some([i[0], i[1], i[2], i[3]]);
                }
            }
            CONTROL => self.answer(&body),
            0xFC | 0xFD => {}
            _ => {
                if self.rx_announced == 0 {
                    out.debug("PR430: Frame ohne Ankündigung");
                } else {
                    self.rx_announced -= 1;
                    out.received(body);
                }
            }
        }
    }

    /// An answer of the transceiver.
    fn answer(&mut self, body: &[u8]) {
        match body {
            &[cmd::FREQUENCY, hi, lo, shift] => {
                self.frequency = frequency_of(hi, lo);
                self.shift = shift as i8 as i32 * 100_000;
                self.frequency_reported();
            }
            &[cmd::FREQUENCY_HZ, f3, f2, f1, f0, s3, s2, s1, s0] => {
                self.frequency = u32::from_be_bytes([f3, f2, f1, f0]);
                self.shift = i32::from_be_bytes([s3, s2, s1, s0]);
                self.knows_hz = true;
                self.hz_unanswered = 0;
                self.frequency_reported();
            }
            &[cmd::MODE, m] => {
                self.mode = Some(Mode::of_byte(m));
                self.reported.mode = self.mode;
                self.told_mode = false;
                if self.want.mode == self.mode {
                    self.tries_mode = 0;
                }
            }
            [cmd::STATE, rest @ ..] if !rest.is_empty() => {
                self.receiver.s_meter = rest[0] << 2;
                if let Some(&c) = rest.get(1) {
                    self.receiver.centre = (c ^ 0x80) as i8;
                }
                if let Some(&d) = rest.get(2) {
                    self.receiver.deviation = d;
                }
            }
            _ => {}
        }
    }

    fn frequency_reported(&mut self) {
        (self.reported.frequency, self.reported.shift) = (self.frequency, self.shift);
        self.unanswered = 0;
        self.told_frequency = false;
        if !self.other_frequency() {
            self.tries_frequency = 0;
        }
    }

    /// The question for the frequency.
    fn frequency_question(&mut self) -> u8 {
        let mut hz = self.knows_hz;
        if !hz && (self.want.on_2m() || self.unanswered >= UNANSWERED) {
            // in turn: a PR430 goes on reporting its frequency
            hz = self.try_hz;
            self.try_hz = !self.try_hz;
        }
        self.unanswered = self.unanswered.saturating_add(1);
        if hz && !self.knows_hz {
            self.hz_unanswered = self.hz_unanswered.saturating_add(1);
        }
        if hz { cmd::FREQUENCY_HZ } else { cmd::FREQUENCY }
    }

    /// The frequency of the settings is one the transceiver can be told now.
    fn can_have_frequency(&self) -> bool {
        self.want.on_70cm() || (self.knows_hz && self.want.on_2m())
    }

    /// The settings want a frequency that the transceiver can be told and does not have.
    fn other_frequency(&self) -> bool {
        let w = self.want;
        if self.knows_hz {
            (w.on_70cm() || w.on_2m()) && (w.frequency, w.shift) != (self.frequency, self.shift)
        } else {
            w.on_70cm()
                // the shift in the transceiver's steps: a finer one would be set again and again
                && (channel(w.frequency) != channel(self.frequency)
                    || w.shift / 100_000 != self.shift / 100_000)
        }
    }

    /// Whether to tell the transceiver again what it was told `tries` times.
    fn tries_again(&self, tries: u8) -> bool {
        match tries {
            0 => true,
            // (it takes a change over only after what it is sending)
            _ if self.tx_pending > 0 => false,
            1..TRIES => true,
            _ => self.retry_left == 0,
        }
    }

    /// The transceiver has been told something for the `tries`-th time.
    fn told(&mut self, tries: u8) {
        if tries >= TRIES {
            self.retry_left = RETRY_SECONDS;
        }
        if self.changed {
            self.check = CHECK;
        }
    }

    /// Sends the frequency of the settings when the transceiver does not have it.
    fn set_radio_frequency(&mut self, out: &mut Output) -> bool {
        let w = self.want;
        let set = self.other_frequency() && self.tries_again(self.tries_frequency);
        if set {
            out.write.extend(if self.knows_hz {
                set_frequency_hz(w.frequency, w.shift)
            } else {
                set_frequency(w.frequency, w.shift)
            });
            self.frequency = w.frequency;
            self.shift = w.shift;
            self.told_frequency = true;
            self.tries_frequency = self.tries_frequency.saturating_add(1);
            self.told(self.tries_frequency);
        }
        set
    }

    /// One command per tick at most: the question every second, otherwise what the settings
    /// want and the transceiver does not have.
    fn control(&mut self, second: bool, out: &mut Output) {
        if second {
            self.ask_mode = !self.ask_mode;
            let what = if self.ask_mode { self.frequency_question() } else { cmd::MODE };
            out.write.extend(command(&[what]));
            return;
        }
        let w = self.want;
        if self.set_radio_frequency(out) {
            return;
        }
        if let Some(m) = w.mode
            && self.mode != Some(m)
            && self.tries_again(self.tries_mode)
        {
            out.write.extend(command(&[cmd::MODE, m.byte()]));
            self.mode = Some(m);
            self.told_mode = true;
            self.tries_mode = self.tries_mode.saturating_add(1);
            self.told(self.tries_mode);
            return;
        }
        // (0: as it is)
        if w.power != 0 && w.power != self.power && (w.power as usize) < POWER_LEVELS.len() {
            out.write.extend(command(&[cmd::POWER, POWER_LEVELS[w.power as usize]]));
            self.power = w.power;
            return;
        }
        if self.check > 0 {
            self.check -= 1;
            match self.check {
                CHECK_FREQUENCY => {
                    let question = self.frequency_question();
                    out.write.extend(command(&[question]));
                }
                0 => out.write.extend(command(&[cmd::MODE])),
                _ => {}
            }
        }
    }

    /// How the transceiver stands.
    fn state(&self, now: Instant) -> RadioState {
        let w = self.want;
        let here = self.alive(now);
        let frequency = w.frequency == 0
            || (self.can_have_frequency() && !self.told_frequency && !self.other_frequency());
        let mode = w.mode.is_none() || (!self.told_mode && self.mode == w.mode);
        let power = w.power == 0 || w.power == self.power;
        let settled = here && frequency && mode && power;
        // (one on 2 m can be told only once the transceiver has answered in Hz)
        let never = w.frequency != 0
            && !self.can_have_frequency()
            && (!w.on_2m() || self.hz_unanswered >= UNANSWERED);
        let tried = self.tries_frequency.max(self.tries_mode) >= TRIES;
        RadioState {
            wanted: w.into(),
            here,
            reported: Radio { power: self.power, ..self.reported }.into(),
            settled,
            refused: here && !settled && (never || tried),
            s_meter: self.receiver.s_meter >> 2,
            dcd: self.dcd,
            sending: self.tx_pending > 0 || !self.queue.is_empty(),
        }
    }

    fn status(&mut self, now: Instant, out: &mut Output) {
        let alive = self.alive(now);
        let radio = (self.frequency, self.shift, self.mode);
        if alive != self.shown_alive || (alive && self.shown_radio != Some(radio)) {
            self.shown_alive = alive;
            if alive {
                self.shown_radio = Some(radio);
                out.status = Some((DeviceStatus::Ready, Detail::Text(self.ready_text())));
            } else {
                self.shown_radio = None;
                let port = self.params.port.clone();
                out.status = Some((DeviceStatus::Init, Detail::TncNoAnswer { port }));
            }
        }
    }
}

impl Protocol for Pr430 {
    fn start(&mut self, now: Instant, out: &mut Output) {
        // the device thread shows "ready" when the transceiver has answered by the first call
        // of service; otherwise service reports that it does not
        self.shown_alive = true;
        self.next_tick = now;
        out.write.push(LED_IDLE);
    }

    fn start_wait(&self) -> Duration {
        START_WAIT
    }

    fn waiting(&self, _now: Instant) -> bool {
        !self.queue.is_empty()
    }

    fn started(&self) -> bool {
        self.last_alive.is_some()
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        for &b in data {
            if b & 0x80 != 0 {
                self.priority(b, now);
            } else if b & 0x40 != 0 {
                self.standard(b, out);
            } else {
                self.data_char(b);
            }
        }
        self.update_led(out);
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, out: &mut Output) {
        // as the driver: nothing goes out while the transceiver is gone or in FM mode
        if !self.alive(now) || self.mode == Some(Mode::Fm) {
            return;
        }
        if self.queue.is_empty() {
            self.next_try = now;
        }
        for f in frames {
            self.queue.push_coded(f, encode(0, self.params.tx_delay, f), now);
        }
        // while the channel is busy, T1 adds repetitions
        self.queue.limit(MAX_QUEUE);
        self.update_led(out);
    }

    /// `minutes` of calibration (four of about 15 s each per minute); 0 starts no more (the
    /// running one ends by itself).
    fn calibrate(&mut self, minutes: u32, _now: Instant, _out: &mut Output) {
        self.calibrations = minutes.saturating_mul(CALIBRATIONS_PER_MINUTE);
    }

    fn set_dama(&mut self, on: bool, _out: &mut Output) {
        self.dama = on;
    }

    fn set_access(&mut self, access: ChannelAccess, _out: &mut Output) {
        self.params.set_access(access);
    }

    fn set_radio(&mut self, radio: RadioSetting) {
        let radio = Radio::from(radio);
        if radio == self.want {
            return;
        }
        self.want = radio;
        self.tries_frequency = 0;
        self.tries_mode = 0;
        self.retry_left = 0;
        self.hz_unanswered = 0;
        self.changed = true;
        self.check = CHECK;
    }

    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        // the driver's timer: resync byte every tick, LED and question every second
        let mut ticked = false;
        while now >= self.next_tick {
            ticked = true;
            self.next_tick += TICK;
            if now >= self.next_tick + TICK {
                // late (the thread was held up): no catching up
                self.next_tick = now + TICK;
            }
            self.start_calibration(now, out);
            out.write.push(RESYNC);
            self.ticks += 1;
            let second = self.ticks >= 10;
            if second {
                self.ticks = 0;
                self.second(out);
            }
            if self.alive(now) {
                self.control(second, out);
            }
        }
        if !self.alive(now) {
            // as the driver: what waits is dropped; layer 2 sends it again
            self.queue.clear();
            self.rx_announced = 0;
            self.dcd = false;
            self.mode = None;
            self.frequency = 0;
            self.shift = 0;
            self.power = 0;
            self.reported = Radio::default();
            (self.told_frequency, self.told_mode) = (false, false);
            (self.tries_frequency, self.tries_mode, self.retry_left) = (0, 0, 0);
            self.receiver = ReceiverState::default();
            self.knows_hz = false;
            self.unanswered = 0;
            self.hz_unanswered = 0;
            self.try_hz = true;
        }

        // channel access: p-persistence while the transceiver reports no DCD; under DAMA at
        // once and without looking at the DCD, as FlexNet (the master's poll has given us the
        // channel)
        let expired = self.queue.drop_expired(now);
        if expired > 0 {
            out.debug(expired_note("PR430", expired));
        }
        if !self.queue.is_empty() && self.calibrating_left == 0 && now >= self.next_try {
            if self.dama || (!self.dcd && self.rng.byte() <= self.params.persistence) {
                let frames = self.queue.len() as u32;
                if self.tx_pending == 0 {
                    self.tx_left = PENDING_SECONDS;
                }
                self.tx_pending += frames;
                out.write.extend(self.queue.drain().flatten());
            } else {
                self.next_try =
                    now + Duration::from_millis((self.params.slot_time as u64 + 1) * 10);
            }
        }

        self.update_led(out);
        self.status(now, out);
        if ticked {
            let state = self.state(now);
            if self.shown_state != Some(state) {
                self.shown_state = Some(state);
                out.radio = Some(state);
            }
        }

        let mut wait = self.next_tick.saturating_duration_since(now);
        if !self.queue.is_empty() && self.calibrating_left == 0 {
            wait = wait.min(self.next_try.saturating_duration_since(now));
        }
        Some(wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sixpack::PRIO_TX;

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
        TncParams {
            port: "COM3".into(),
            baudrate: BAUDRATE,
            persistence: 255,
            ..TncParams::default()
        }
    }

    /// The characters the transceiver sends for a frame with `lead` in front.
    fn from_radio(lead: u8, body: &[u8]) -> Vec<u8> {
        let mut buf = vec![lead];
        buf.extend_from_slice(body);
        code(0, buf)[1..].to_vec()
    }

    /// A frame as the transceiver sends it after announcing it with a priority byte.
    fn announced(lead: u8, body: &[u8]) -> Vec<u8> {
        let mut v = vec![0x90];
        v.extend(from_radio(lead, body));
        v
    }

    /// A PR430 that has reported its state, the second tick done.
    fn running(want: Radio) -> (Pr430, Instant) {
        let t = Instant::now();
        let mut p = Pr430::new(&params(), want).with_seed(7);
        let mut out = Output::default();
        p.start(t, &mut out);
        p.input(&[0x80], t, &mut out);
        assert!(p.started());
        (p, t)
    }

    /// The commands in what was written (the coded frames between frame marks, decoded).
    fn commands(write: &[u8]) -> Vec<Vec<u8>> {
        let mut p = Pr430::new(&params(), Radio::default());
        let mut found = Vec::new();
        let mut i = 0;
        while let Some(s) = write[i..].iter().position(|&b| b == FRAME_MARK) {
            let start = i + s;
            let Some(e) = write[start + 1..].iter().position(|&b| b == FRAME_MARK) else {
                break;
            };
            let end = start + 1 + e;
            p.in_frame = true;
            p.cooked.clear();
            p.group = 0;
            for &c in &write[start + 1..end] {
                p.data_char(c);
            }
            let n = p.cooked.len();
            if n >= 2 {
                found.push(p.cooked[..n - 1].to_vec());
            }
            i = end + 1;
        }
        found
    }

    #[test]
    fn channel_numbers() {
        assert_eq!(channel(430_000_000), 2400);
        assert_eq!(channel(438_300_000), 3064);
        assert_eq!(frequency_of(0x09, 0x60), 430_000_000);
        for f in [430_012_500u32, 433_500_000, 438_300_000, 439_987_500] {
            let c = channel(f);
            assert_eq!(frequency_of((c >> 8) as u8, c as u8), f);
        }
        // between two channels: the lower one
        assert_eq!(channel(438_306_000), channel(438_300_000));
    }

    #[test]
    fn command_coding() {
        // FE 01 0B F8 B4: 438.3 MHz, -7.6 MHz; checksum over FE and the bytes
        let c = set_frequency(438_300_000, -7_600_000);
        assert_eq!(c[0], FRAME_MARK);
        assert_eq!(*c.last().unwrap(), FRAME_MARK);
        assert_eq!(commands(&c), [vec![CONTROL, 1, 0x0B, 0xF8, 0xB4]]);
        assert_eq!(command(&[cmd::MODE]), from_radio(CONTROL, &[2]));
    }

    #[test]
    fn text_of_frequency() {
        assert_eq!(frequency_text(438_300_000, -7_600_000), "438.300 MHz -7.6");
        assert_eq!(frequency_text(430_012_500, 0), "430.012 MHz");
        assert_eq!(frequency_text(439_975_000, 1_600_000), "439.975 MHz +1.6");
    }

    #[test]
    fn receives_ax25_frames() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        let wire = announced(0x19, &frame());
        p.input(&wire, t, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        assert!(out.debug.is_empty());
        // all lengths of the last group
        for extra in 0..6u8 {
            let mut f = frame();
            f.extend((0..extra).map(|i| 0xA5 ^ i));
            let mut out = Output::default();
            p.input(&announced(0, &f), t, &mut out);
            assert_eq!(out.frames, vec![f], "extra {extra}");
        }
        // a bad checksum
        let mut bad = wire.clone();
        bad[5] ^= 1;
        let mut out = Output::default();
        p.input(&bad, t, &mut out);
        assert!(out.frames.is_empty());
        assert!(out.debug[0].starts_with("PR430: Prüfsumme falsch"));
        // channel 7 (audio) is not decoded
        let mut audio = from_radio(0x19, &frame());
        audio[0] = FRAME_MARK | 7;
        audio.push(FRAME_MARK);
        let mut out = Output::default();
        p.input(&audio, t, &mut out);
        assert!(out.frames.is_empty() && out.debug.is_empty());
        assert_eq!(p.pending(), (0, 0));
    }

    #[test]
    fn frame_needs_announcement() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        // without the priority byte that announces it
        p.input(&from_radio(0x19, &frame()), t, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(out.debug, ["PR430: Frame ohne Ankündigung"]);
        // two announced, one comes; the other is forgotten after PENDING_SECONDS
        let mut out = Output::default();
        p.input(&[0x90, 0x90], t, &mut out);
        p.input(&from_radio(0x19, &frame()), t, &mut out);
        assert_eq!(out.frames, vec![frame()]);
        assert_eq!(p.pending().0, 1);
        let mut out = Output::default();
        for i in 1..=PENDING_SECONDS as u32 * 10 {
            let now = t + TICK * i;
            p.input(&[0x80], now, &mut out);
            p.service(now, &mut out);
        }
        assert_eq!(p.pending().0, 0);
        assert!(out.debug.iter().any(|d| d == "PR430: angekündigte Frames nicht gekommen"));
    }

    #[test]
    fn leds_follow_receiving_and_sending() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        // CON while a frame comes in, off at its end
        let wire = announced(0x19, &frame());
        let half = wire.len() / 2;
        p.input(&wire[..half], t, &mut out);
        assert_eq!(out.write, [LED_IDLE | LED_CON]);
        p.input(&wire[half..], t, &mut out);
        assert_eq!(out.write, [LED_IDLE | LED_CON, LED_IDLE]);
        // STA from handing over until the transceiver reports the frame sent
        let mut out = Output::default();
        p.send(&[frame()], t, &mut out);
        assert_eq!(out.write, [LED_IDLE | LED_STA]);
        let mut out = Output::default();
        p.service(t, &mut out);
        assert_eq!(p.pending().1, 1);
        assert!(!out.write.contains(&LED_IDLE));
        let mut out = Output::default();
        p.input(&[0xA0], t, &mut out);
        assert_eq!(p.pending().1, 0);
        assert_eq!(out.write, [LED_IDLE]);
    }

    #[test]
    fn unreported_frames_are_forgotten() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.send(&[frame(), frame()], t, &mut out);
        p.service(t, &mut out);
        assert_eq!(p.pending().1, 2);
        let mut out = Output::default();
        for i in 1..=PENDING_SECONDS as u32 * 10 {
            let now = t + TICK * i;
            p.input(&[0x80], now, &mut out);
            p.service(now, &mut out);
        }
        assert_eq!(p.pending().1, 0);
        assert!(out.debug.iter().any(|d| d.contains("nicht als gesendet")));
    }

    /// Under DAMA the frames go out while the DCD is still on (the master's carrier), as
    /// FlexNet sends them; without DAMA they wait.
    #[test]
    fn dama_sends_also_with_dcd() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.input(&[0x88], t, &mut out);
        p.send(&[frame()], t, &mut out);
        p.service(t, &mut out);
        assert!(!out.write.contains(&PRIO_TX), "waits for the channel");
        p.set_dama(true, &mut out);
        let later = t + TICK * 3;
        let mut out = Output::default();
        p.input(&[0x88], later, &mut out);
        p.service(later, &mut out);
        assert!(out.write.contains(&PRIO_TX), "sent under DAMA");
    }

    #[test]
    fn calibration_waits_for_a_free_transceiver() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        // busy: DCD and a frame announced
        p.input(&[0x98], t, &mut out);
        p.calibrate(1, t, &mut out);
        p.service(t, &mut out);
        assert!(!out.write.contains(&CALIBRATE));
        assert_eq!(p.calibrating(), (CALIBRATIONS_PER_MINUTE, false));
        // free: it starts, frames wait meanwhile
        p.input(&from_radio(0x19, &frame()), t, &mut out);
        p.input(&[0x80], t, &mut out);
        let mut out = Output::default();
        let t1 = t + TICK;
        p.service(t1, &mut out);
        assert_eq!(out.write.iter().filter(|&&b| b == CALIBRATE).count(), 1);
        assert_eq!(p.calibrating(), (CALIBRATIONS_PER_MINUTE - 1, true));
        let mut out = Output::default();
        p.send(&[frame()], t1, &mut out);
        p.service(t1, &mut out);
        assert!(!out.write.contains(&PRIO_TX));
        // the answer ends it, the frame goes out before the next one starts
        let mut out = Output::default();
        p.input(&[CALIBRATE], t1, &mut out);
        p.service(t1, &mut out);
        assert!(out.write.contains(&PRIO_TX));
        assert!(!out.write.contains(&CALIBRATE));
        // without an answer it ends after PENDING_SECONDS; 0 minutes start no more
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.calibrate(1, t, &mut out);
        p.service(t, &mut out);
        assert!(p.calibrating().1);
        p.calibrate(0, t, &mut out);
        for i in 1..=PENDING_SECONDS as u32 * 10 + 10 {
            let now = t + TICK * i;
            p.input(&[0x80], now, &mut out);
            p.service(now, &mut out);
        }
        assert_eq!(p.calibrating(), (0, false));
        assert_eq!(out.write.iter().filter(|&&b| b == CALIBRATE).count(), 1);
    }

    #[test]
    fn answers_set_the_radio() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.input(&from_radio(CONTROL, &[1, 0x0B, 0xF8, 0xB4]), t, &mut out);
        p.input(&from_radio(CONTROL, &[2, MODE_AFSK]), t, &mut out);
        p.input(&from_radio(CONTROL, &[0x10, 0x4A, 0x85, 0x30]), t, &mut out);
        p.input(&from_radio(INFO, &[4, 7, 1, 2]), t, &mut out);
        assert!(out.frames.is_empty() && out.debug.is_empty());
        assert_eq!(p.radio(), (438_300_000, -7_600_000, Some(Mode::Afsk)));
        assert_eq!(p.receiver(), ReceiverState { s_meter: 0x28, centre: 5, deviation: 0x30 });
        assert_eq!(p.info(), Some([4, 7, 1, 2]));
        assert_eq!(Mode::of_byte(MODE_FSK), Mode::Fsk);
        assert_eq!(Mode::of_byte(MODE_FM), Mode::Fm);
        // the status shows them
        let mut out = Output::default();
        p.service(t, &mut out);
        assert_eq!(
            out.status,
            Some((DeviceStatus::Ready, Detail::Text("COM3, 438.300 MHz -7.6, AFSK 1200".into())))
        );
    }

    #[test]
    fn timer_polls_and_asks() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        let mut written = Vec::new();
        for i in 0..20 {
            p.input(&[0x80], t + TICK * i, &mut out);
            let wait = p.service(t + TICK * i, &mut out).unwrap();
            assert!(wait <= TICK);
            written.append(&mut out.write);
        }
        assert_eq!(written.iter().filter(|&&b| b == RESYNC).count(), 20);
        assert_eq!(written.iter().filter(|&&b| b == LED_IDLE).count(), 2);
        // the questions alternate; nothing set when the settings want nothing
        assert_eq!(commands(&written), [vec![CONTROL, 1], vec![CONTROL, 2]]);
    }

    #[test]
    fn a_shift_finer_than_its_steps_is_set_once() {
        let want = Radio { frequency: 438_300_000, shift: -7_650_000, mode: None, power: 0 };
        let (mut p, t) = running(want);
        let mut out = Output::default();
        p.service(t, &mut out);
        assert_eq!(commands(&out.write), [vec![CONTROL, 1, 0x0B, 0xF8, 0xB4]]);
        out.write.clear();
        // the transceiver reports -7.6 MHz: that is what can be set
        p.input(&from_radio(CONTROL, &[1, 0x0B, 0xF8, 0xB4]), t, &mut out);
        let mut written = Vec::new();
        for i in 1..8 {
            p.input(&[0x80], t + TICK * i, &mut out);
            p.service(t + TICK * i, &mut out);
            written.append(&mut out.write);
        }
        assert!(!commands(&written).iter().any(|c| c.len() == 5), "{:?}", commands(&written));
    }

    #[test]
    fn settings_are_sent_until_reported() {
        let want =
            Radio { frequency: 438_300_000, shift: -7_600_000, mode: Some(Mode::Fsk), power: 3 };
        let (mut p, t) = running(want);
        let mut out = Output::default();
        let mut written = Vec::new();
        for i in 0..4 {
            p.service(t + TICK * i, &mut out);
            written.append(&mut out.write);
        }
        assert_eq!(
            commands(&written),
            [
                vec![CONTROL, 1, 0x0B, 0xF8, 0xB4],
                vec![CONTROL, 2, MODE_FSK],
                vec![CONTROL, 3, 0xFF],
            ]
        );
        // the transceiver reports another frequency: set again, the power is not
        p.input(&from_radio(CONTROL, &[1, 0x09, 0x60, 0]), t, &mut out);
        let mut written = Vec::new();
        for i in 4..8 {
            p.input(&[0x80], t + TICK * i, &mut out);
            p.service(t + TICK * i, &mut out);
            written.append(&mut out.write);
        }
        assert_eq!(commands(&written), [vec![CONTROL, 1, 0x0B, 0xF8, 0xB4]]);
    }

    /// What the settings want is told to the open port, and what the transceiver has is asked for
    /// at once.
    #[test]
    fn the_radio_is_set_while_the_port_is_open() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        ticks(&mut p, t, 0..2);
        let want = RadioSetting { frequency: 438_300_000, shift: -7_600_000, mode: 2, power: 0 };
        p.set_radio(want);
        let set = vec![CONTROL, 1, 0x0B, 0xF8, 0xB4];
        assert_eq!(ticks(&mut p, t, 2..4), [set.clone(), vec![CONTROL, 2, MODE_AFSK]]);
        assert!(!p.state(t).settled);
        assert_eq!(ticks(&mut p, t, 4..9), [[CONTROL, 1], [CONTROL, 2]]);
        p.input(&from_radio(CONTROL, &set[1..]), t, &mut out);
        assert!(!p.state(t).settled, "the mode is not known yet");
        p.input(&from_radio(CONTROL, &[2, MODE_AFSK]), t, &mut out);
        let state = p.state(t);
        assert_eq!((state.wanted, state.reported), (want, want));
        assert!(state.here && state.settled && !state.refused);
        // the power alone; 0 leaves it as it is
        p.set_radio(RadioSetting { power: 3, ..want });
        assert!(ticks(&mut p, t, 10..12).contains(&vec![CONTROL, 3, 0xFF]));
        p.set_radio(want);
        assert!(!ticks(&mut p, t, 12..18).iter().any(|c| c.get(1) == Some(&3)));
        assert_eq!(p.state(t).reported.power, 3);
    }

    /// A UV-K5 that does not take a mode over is told a few times, then seldom.
    #[test]
    fn what_is_not_taken_over_is_refused() {
        let (mut p, t) = running(Radio { mode: Some(Mode::Fsk), ..Radio::default() });
        let mut told = Vec::new();
        for s in 0..70u32 {
            let c = ticks(&mut p, t, s * 10..s * 10 + 10);
            if c.contains(&vec![CONTROL, 2, MODE_FSK]) {
                told.push(s);
            }
            let mut out = Output::default();
            p.input(&from_radio(CONTROL, &[2, MODE_AFSK]), t, &mut out);
            assert_eq!(p.state(t + TICK * s * 10).refused, s >= 2, "{s} s");
        }
        assert_eq!(told, [0, 1, 2, 32, 62]);
        assert_eq!(p.state(t + TICK * 699).reported.mode, 2);
        // another one that it has: no longer refused
        p.set_radio(RadioSetting { mode: 2, ..RadioSetting::default() });
        assert!(p.state(t + TICK * 699).settled);
    }

    /// A PR430 cannot be told a frequency on 2 m.
    #[test]
    fn two_metres_are_refused_by_a_pr430() {
        let (mut p, t) = running(Radio { frequency: 144_800_000, ..Radio::default() });
        let mut out = Output::default();
        for s in 0..8u32 {
            if ticks(&mut p, t, s * 10..s * 10 + 10).contains(&vec![CONTROL, 1]) {
                p.input(&from_radio(CONTROL, &[1, 0x0B, 0xF8, 0]), t, &mut out);
            }
        }
        let state = p.state(t + TICK * 79);
        assert!(state.refused && !state.settled);
        assert_eq!(state.reported.frequency, 438_300_000);
    }

    /// The state goes out when it changes.
    #[test]
    fn the_state_is_told_when_it_changes() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.service(t, &mut out);
        assert!(out.radio.take().is_some_and(|s| s.here && s.settled));
        p.input(&[0x80], t + TICK, &mut out);
        p.service(t + TICK, &mut out);
        assert_eq!(out.radio, None);
        p.input(&from_radio(CONTROL, &[0x10, 0x2A, 0x85, 0x30]), t, &mut out);
        p.input(&[0x88], t + TICK, &mut out);
        p.service(t + TICK * 2, &mut out);
        assert!(out.radio.is_some_and(|s| s.dcd && s.s_meter == 42 && !s.sending));
    }

    #[test]
    fn frequency_outside_the_band_is_not_set() {
        let outside = [
            (439_000_000, 1_600_000),
            (430_000_000, 0),
            (145_500_000, 600_000),
            (144_000_000, 0),
            (144_100_000, -600_000),
            (150_000_000, 0),
        ];
        for (frequency, shift) in outside {
            for knows_hz in [false, true] {
                let (mut p, t) = running(Radio { frequency, shift, ..Radio::default() });
                p.knows_hz = knows_hz;
                let mut out = Output::default();
                p.service(t, &mut out);
                assert!(commands(&out.write).is_empty(), "{frequency} {shift}");
            }
        }
    }

    /// Runs `ticks` from the first on; what the settings and the questions made it write.
    fn ticks(p: &mut Pr430, t: Instant, ticks: std::ops::Range<u32>) -> Vec<Vec<u8>> {
        let mut out = Output::default();
        for i in ticks {
            p.input(&[0x80], t + TICK * i, &mut out);
            p.service(t + TICK * i, &mut out);
        }
        commands(&out.write)
    }

    const HZ_144_8: [u8; 9] = [0x20, 0x08, 0xA1, 0x79, 0x00, 0, 0, 0, 0];

    #[test]
    fn two_metres_are_set_in_hz() {
        assert_eq!(
            commands(&set_frequency_hz(144_800_000, 0)),
            [[&[CONTROL], &HZ_144_8[..]].concat()]
        );
        let want = Radio { frequency: 144_800_000, ..Radio::default() };
        let (mut p, t) = running(want);
        // only the question, until it is answered
        assert_eq!(ticks(&mut p, t, 0..19), [[CONTROL, 0x20]]);
        let mut out = Output::default();
        // 145.5 MHz, -0.6 MHz
        let other = [0x20, 0x08, 0xAC, 0x27, 0x60, 0xFF, 0xF6, 0xD8, 0x40];
        p.input(&from_radio(CONTROL, &other), t, &mut out);
        assert_eq!(p.radio(), (145_500_000, -600_000, None));
        let set = [&[CONTROL], &HZ_144_8[..]].concat();
        assert_eq!(ticks(&mut p, t, 19..29), [vec![CONTROL, 2], set]);
        p.input(&from_radio(CONTROL, &HZ_144_8), t, &mut out);
        assert_eq!(ticks(&mut p, t, 29..49), [vec![CONTROL, 0x20], vec![CONTROL, 2]]);
        assert_eq!(p.radio(), (144_800_000, 0, None));
        // back to a frequency of the PR430: in Hz as well
        p.want = Radio { frequency: 438_300_000, shift: -7_600_000, ..Radio::default() };
        let c = ticks(&mut p, t, 49..52);
        assert!(
            c.contains(
                &[
                    &[CONTROL, 0x20],
                    &438_300_000u32.to_be_bytes()[..],
                    &(-7_600_000i32).to_be_bytes()
                ]
                .concat()
            ),
            "{c:?}"
        );
    }

    #[test]
    fn a_pr430_told_to_go_to_two_metres_keeps_its_frequency() {
        let (mut p, t) = running(Radio { frequency: 144_800_000, ..Radio::default() });
        let mut out = Output::default();
        let mut asked = Vec::new();
        for s in 0..8 {
            let c = ticks(&mut p, t, s * 10..s * 10 + 10);
            if c.contains(&vec![CONTROL, 1]) {
                p.input(&from_radio(CONTROL, &[1, 0x0B, 0xF8, 0]), t, &mut out);
            }
            asked.extend(c);
        }
        let q = |b: u8| vec![CONTROL, b];
        assert_eq!(asked, [q(0x20), q(2), q(1), q(2), q(0x20), q(2), q(1), q(2)]);
        assert_eq!(p.radio().0, 438_300_000);
    }

    #[test]
    fn a_frequency_not_reported_is_asked_for_in_hz() {
        let (mut p, t) = running(Radio::default());
        let q = |b: u8| vec![CONTROL, b];
        // no answer to the first two questions
        let c = ticks(&mut p, t, 0..50);
        assert_eq!(c, [q(1), q(2), q(1), q(2), q(0x20)]);
        let mut out = Output::default();
        p.input(&from_radio(CONTROL, &HZ_144_8), t, &mut out);
        assert_eq!(p.radio(), (144_800_000, 0, None));
        assert_eq!(ticks(&mut p, t, 50..70), [q(2), q(0x20)]);
        // gone: asked as a PR430 again
        let later = t + ALIVE + TICK * 70;
        p.service(later, &mut out);
        assert_eq!(p.radio().0, 0);
        assert!(!p.knows_hz);
    }

    #[test]
    fn sends_frames_with_channel_access() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        // busy channel
        p.input(&[0x88], t, &mut out);
        p.send(&[frame()], t, &mut out);
        assert!(p.queued() > 0);
        p.service(t, &mut out);
        assert!(!out.write.windows(2).any(|w| w == [PRIO_TX, FRAME_MARK]));
        // free again
        let t1 = t + Duration::from_millis(110);
        p.input(&[0x80], t1, &mut out);
        out = Output::default();
        p.service(t1, &mut out);
        assert_eq!(p.queued(), 0);
        let coded = encode(0, 25, &frame());
        assert!(out.write.windows(coded.len()).any(|w| w == coded));
    }

    #[test]
    fn another_channel_access_while_it_runs() {
        let (mut p, t) = running(Radio::default());
        let mut out = Output::default();
        p.set_access(ChannelAccess { tx_delay: 33, persistence: 255, ..access() }, &mut out);
        assert!(out.write.is_empty());
        p.input(&[0x80], t, &mut out);
        p.send(&[frame()], t, &mut out);
        p.service(t, &mut out);
        let coded = encode(0, 33, &frame());
        assert!(out.write.windows(coded.len()).any(|w| w == coded));
    }

    fn access() -> ChannelAccess {
        ChannelAccess { slot_time: 5, ..Default::default() }
    }

    #[test]
    fn tx_delay_stays_below_the_marks() {
        let p0 = TncParams { tx_delay: 255, ..params() };
        let t = Instant::now();
        let mut p = Pr430::new(&p0, Radio::default()).with_seed(3);
        let mut out = Output::default();
        p.start(t, &mut out);
        p.input(&[0x80], t, &mut out);
        p.send(&[frame()], t, &mut out);
        p.service(t, &mut out);
        let coded = encode(0, MAX_TX_DELAY, &frame());
        assert!(out.write.windows(coded.len()).any(|w| w == coded));
    }

    #[test]
    fn gone_transceiver_is_reported_and_sends_nothing() {
        let t0 = Instant::now();
        let mut p = Pr430::new(&params(), Radio::default());
        let mut out = Output::default();
        p.start(t0, &mut out);
        assert!(!p.started());
        p.service(t0, &mut out);
        assert_eq!(
            out.status,
            Some((DeviceStatus::Init, Detail::TncNoAnswer { port: "COM3".into() }))
        );
        out = Output::default();
        p.send(&[frame()], t0, &mut out);
        assert_eq!(p.queued(), 0);
        // answers
        p.input(&[0x90], t0, &mut out);
        out = Output::default();
        p.service(t0, &mut out);
        assert_eq!(out.status, Some((DeviceStatus::Ready, Detail::Text("COM3".into()))));
        // silent for ALIVE
        out = Output::default();
        p.service(t0 + ALIVE, &mut out);
        assert_eq!(
            out.status,
            Some((DeviceStatus::Init, Detail::TncNoAnswer { port: "COM3".into() }))
        );
    }
}
