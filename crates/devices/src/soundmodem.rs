//! The soundmodem: a sound card as the modem of a TNC that only does HDLC, as the AATiS modems
//! are. The crate `soundmodem` modulates and demodulates, [`soundcard`] records and
//! plays, [`crate::ptt`] keys the transmitter; Paxon runs layer 2 as for KISS.
//!
//! [`open`] makes the sound card a [`Link`] for the TNC device thread: the reader returns the
//! recorded samples, the writer plays the samples it is given and keys the transmitter until
//! they are played. The samples go over the link as 16-bit little-endian numbers.
//! [`Soundmodem`] is the protocol on that link: it demodulates what comes in and does the
//! channel access (p-persistence with the DCD of the demodulator, as the AATiS driver does),
//! and in half duplex does not listen while it sends.
//!
//! Several soundmodems can use one sound card: on its left and right channel for two
//! transceivers, or on one, 1200 and 9600 baud at the same time. Those share the DCD and the
//! time on the air (`crate::air`).

use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

use soundcard::Capture;
pub use soundcard::Side;
pub use soundmodem::Fec;
use soundmodem::{Demodulator, Level, Mode, Modulator, Pattern, PatternSamples, Spectrum};

use crate::air::{Air, Place};
use crate::ptt::PttParams;
use crate::queue::{Queue, expired_note};
use crate::sixpack::Rng;
use crate::tnc::{Link, Output, Pending, Protocol, READ_TIMEOUT, SampleRates, TncParams};
use crate::transmitter::{Health, Keyer, Transmitter};
use crate::{ChannelAccess, HeardFrame, OpenError, SignalStats, TestSignal, Waterfall, sender};

pub use soundcard::{input_devices, output_devices};

/// The modes by baud rate, as the settings store them: 1200 and 9600 baud, Robust Packet R300
/// (200 bit/s) and R600.
pub const MODES: [u32; 4] = [1200, 9600, 200, 600];

/// The default transmit level in percent of full scale.
pub const DEFAULT_LEVEL: u8 = 50;

/// The settings of the soundmodem beyond those of a TNC (in [`TncParams`]: `baudrate` the
/// mode, TXDELAY, persistence, slot time, TXTAIL, full duplex).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundParams {
    /// The recording device (empty: the system's default).
    pub input: String,
    /// The channel of the recording device that is heard.
    pub input_side: Side,
    /// The playing device (empty: the system's default).
    pub output: String,
    /// The channel of the playing device that is used; None: all.
    pub output_side: Option<Side>,
    /// Tells the soundmodems on one recording device apart (0: the first).
    pub number: u32,
    pub ptt: PttParams,
    /// The transmit level in percent of full scale, 1..100.
    pub level: u8,
    /// dB by which 2200 Hz go out louder than 1200 Hz at 1200 baud, negative: quieter.
    pub emphasis: i8,
    /// Forward error correction of the frames sent.
    pub fec: Fec,
}

impl Default for SoundParams {
    fn default() -> Self {
        SoundParams {
            input: String::new(),
            input_side: Side::Left,
            output: String::new(),
            output_side: None,
            number: 0,
            ptt: PttParams::default(),
            level: DEFAULT_LEVEL,
            emphasis: 0,
            fec: Fec::None,
        }
    }
}

/// The name of a mode ("1200 Bd AFSK").
pub fn mode_name(baud: u32) -> &'static str {
    match Mode::of_baud(baud) {
        Mode::Afsk1200 => "1200 Bd AFSK",
        Mode::G3ruh9600 => "9600 Bd G3RUH",
        Mode::Rpr300 => "Robust Packet R300",
        Mode::Rpr600 => "Robust Packet R600",
    }
}

/// The mode of a name of [`mode_name`]; 1200 baud for another text.
pub fn mode_of_name(name: &str) -> u32 {
    MODES.into_iter().find(|&b| mode_name(b) == name).unwrap_or(1200)
}

/// The test signals of the mode of `baud`.
pub fn test_signals(baud: u32) -> &'static [TestSignal] {
    let mode = Mode::of_baud(baud);
    match mode.tones() {
        None if mode.robust().is_some() => &[TestSignal::Alternating],
        Some(_) => &[TestSignal::Mark, TestSignal::Space, TestSignal::Alternating],
        None => &[TestSignal::Alternating, TestSignal::BitErrors],
    }
}

fn sound(p: &TncParams) -> SoundParams {
    p.sound.clone().unwrap_or_default()
}

/// A device name for texts: "default" for the system's default.
fn device_name(name: &str) -> &str {
    if name.is_empty() { "default" } else { name }
}

/// The radio channel's name: "Soundmodem" with the recording device unless it is the default;
/// for the right channel with an R, for a further modem on the device with its baud rate or RPR.
pub fn radio_name(p: &TncParams) -> String {
    let s = sound(p);
    let mut name = "Soundmodem".to_string();
    if !s.input.is_empty() {
        name = format!("{name} {}", s.input);
    }
    if s.input_side == Side::Right {
        name += " R";
    }
    if s.number > 0 {
        let mode = Mode::of_baud(p.baudrate);
        name = match mode.robust() {
            Some(_) => format!("{name} RPR"),
            None => format!("{name} {} Bd", mode.baud()),
        };
    }
    name
}

/// Stored: the recording device, with the number of a further modem on it.
pub fn radio_id(p: &TncParams) -> String {
    let s = sound(p);
    if s.number == 0 {
        format!("SOUND:{}", s.input)
    } else {
        format!("SOUND:{}:{}", s.input, s.number)
    }
}

/// The status text when ready: the recording device, an R for its right channel, and the mode.
pub fn ready_text(p: &TncParams) -> String {
    let s = sound(p);
    let side = if s.input_side == Side::Right { " (R)" } else { "" };
    format!("{}{side}, {}", device_name(&s.input), mode_name(p.baudrate))
}

/// The samples of the link as bytes (16 bit, little endian).
fn to_bytes(samples: &[f32], out: &mut Vec<u8>) {
    out.reserve(2 * samples.len());
    for &x in samples {
        let v = (x.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Bytes of the link as samples; an odd byte waits in `odd` for the next.
fn to_samples(data: &[u8], odd: &mut Option<u8>) -> Vec<f32> {
    let mut bytes: Vec<u8> = odd.take().into_iter().chain(data.iter().copied()).collect();
    if bytes.len() % 2 == 1 {
        *odd = bytes.pop();
    }
    bytes.as_chunks::<2>().0.iter().map(|&b| f32::from(i16::from_le_bytes(b)) / 32768.0).collect()
}

/// How much longer than its samples a transmission is taken to be on the air (the sound
/// card's buffers); in half duplex nothing is received meanwhile.
const AIR_MARGIN: Duration = Duration::from_millis(150);

/// A test signal lasts so many seconds at most: nobody may be there to end it. A window asks for
/// a minute, the sysop of PaxNet names the time (CAL).
pub const MAX_TEST: u32 = 60 * 60;
/// It goes to the sound card in blocks of this length, so far ahead of what is played: it ends
/// that much later when it is ended.
const TEST_BLOCK: Duration = Duration::from_millis(200);
const TEST_AHEAD: Duration = Duration::from_millis(500);

/// A test signal that is sent.
struct Test {
    samples: PatternSamples,
    /// The samples still to come.
    left: usize,
    /// Until when those handed over are played; None: it has not begun.
    played: Option<Instant>,
}

/// The soundmodem as the protocol of the TNC device thread.
pub struct Soundmodem {
    params: TncParams,
    mode: Mode,
    level: f32,
    demodulator: Option<Demodulator>,
    modulator: Option<Modulator>,
    /// A byte of a sample that is not whole yet.
    odd: Option<u8>,
    /// Frames waiting for a free channel.
    queue: Queue,
    /// When the channel is looked at again; None while nothing waits.
    next_try: Option<Instant>,
    /// The random numbers of the persistence.
    random: Rng,
    dama: bool,
    /// Until when our own transmission is on the air.
    sending_until: Option<Instant>,
    /// A test signal; frames wait for its end.
    test: Option<Test>,
    /// The other modems on the transceiver.
    air: Air,
    /// Another one of them sends: it is not listened to in half duplex.
    other_sends: bool,
    /// How the modem receives: the counters, and the level since it was last told.
    signal: SignalStats,
    level_in: Level,
    /// The spectrum of the recording, and its lines since they were last told.
    spectrum: Option<Spectrum>,
    waterfall: Waterfall,
    /// Our own transmission in half duplex, which takes the place of the recording there.
    sent: Sent,
    /// When [`Output::signal`] or [`Output::waterfall`] was given last.
    told: Option<Instant>,
}

/// Our own transmission for the waterfall. It is shown like a strong station, whatever the
/// transmit level: the colours follow the noise of the receiver, and at its real level even its
/// weakest side lobes would shine.
#[derive(Default)]
struct Sent {
    /// The spectrum at the sample rate of the playing device; none in full duplex, where the
    /// recording goes on.
    spectrum: Option<Spectrum>,
    rate: u32,
    /// The samples handed to the sound card whose turn has not come yet.
    samples: VecDeque<f32>,
    /// The noise of the last line received: what lies below it is not seen.
    noise: u8,
    /// The loudest value of the transmission so far.
    loudest: u8,
}

/// So far above the noise our own transmission is shown, in half dB.
const SENT_ABOVE: i32 = 60;

impl Sent {
    /// Takes the samples handed to the sound card.
    fn add(&mut self, samples: &[f32]) {
        if self.spectrum.is_some() {
            self.samples.extend(samples);
        }
    }

    /// The lines of the next `time` seconds of the transmission.
    fn play(&mut self, time: f64, mut line: impl FnMut([u8; Spectrum::WIDTH])) {
        let Some(s) = &mut self.spectrum else { return };
        let n = (time * f64::from(self.rate)).round() as usize;
        let samples: Vec<f32> = self.samples.drain(..n.min(self.samples.len())).collect();
        let noise = i32::from(self.noise);
        s.push(&samples, |l| {
            self.loudest = l.iter().copied().fold(self.loudest, u8::max);
            let up = noise + SENT_ABOVE - i32::from(self.loudest);
            line(l.map(|v| (i32::from(v) + up).max(noise).clamp(0, 255) as u8));
        });
    }

    /// The transmission is over.
    fn end(&mut self) {
        self.samples.clear();
        self.loudest = 0;
        if let Some(s) = &mut self.spectrum {
            s.restart();
        }
    }
}

/// The value half of a line lies below.
fn median(line: &[u8; Spectrum::WIDTH]) -> u8 {
    let mut sorted = *line;
    sorted.sort_unstable();
    sorted[Spectrum::WIDTH / 2]
}

/// How often the modem says how it receives.
const SIGNAL_INTERVAL: Duration = Duration::from_millis(250);

impl Soundmodem {
    pub fn new(params: &TncParams) -> Self {
        let s = sound(params);
        let place =
            Place { input: (s.input, s.input_side), output: (s.output, s.output_side), ptt: s.ptt };
        Self::on_air(params, Rng::from_time().0, Air::join(place))
    }

    /// With the random numbers of the persistence starting at `seed`, among the modems of
    /// `air`.
    fn on_air(params: &TncParams, seed: u32, air: Air) -> Self {
        Soundmodem {
            params: params.clone(),
            mode: Mode::of_baud(params.baudrate),
            level: f32::from(sound(params).level.clamp(1, 100)) / 100.0,
            demodulator: None,
            modulator: None,
            odd: None,
            queue: Queue::default(),
            next_try: None,
            random: Rng(seed | 1),
            dama: false,
            sending_until: None,
            test: None,
            air,
            other_sends: false,
            signal: SignalStats::default(),
            level_in: Level::default(),
            spectrum: None,
            waterfall: Waterfall::default(),
            sent: Sent::default(),
            told: None,
        }
    }

    /// Takes the samples received; says now and then how they came in.
    fn receive(&mut self, samples: &[f32], now: Instant, out: &mut Output) {
        let Soundmodem { demodulator: Some(d), modulator, signal, level_in, .. } = self else {
            return;
        };
        samples.iter().for_each(|&x| level_in.push(x));
        if let Some(s) = &mut self.spectrum {
            s.push(samples, |line| {
                self.waterfall.next += 1;
                self.waterfall.lines.extend_from_slice(&line);
                self.sent.noise = median(&line);
            });
        }
        d.process_heard(samples, |h| {
            if let Some(m) = modulator {
                m.heard(&h);
            }
            signal.frames = signal.frames.saturating_add(1);
            signal.corrected = signal.corrected.saturating_add(u32::from(h.corrected > 0));
            signal.last = Some(HeardFrame {
                from: sender(&h.frame),
                level: h.level.db(),
                clipped: h.level.clipped(),
                quality: h.quality,
                corrected: h.corrected.try_into().unwrap_or(u16::MAX),
            });
            out.received(h.frame);
        });
        self.air.set_dcd(d.dcd());
        if self.told.is_none_or(|t| now >= t + SIGNAL_INTERVAL) {
            self.told = Some(now);
            let level = std::mem::take(level_in);
            (signal.level, signal.clipped) = (level.db(), level.clipped());
            (signal.dcd, signal.damaged) = (d.dcd(), d.damaged());
            signal.bit_errors = d.bit_errors().map(|e| paxtypes::BitErrors {
                bits: e.bits,
                errors: e.errors,
                last_bits: e.last_bits,
                last_errors: e.last_errors,
            });
            out.signal = Some(signal.clone());
            self.tell_waterfall(out);
        }
    }

    fn tell_waterfall(&mut self, out: &mut Output) {
        let empty = Waterfall { lines: Vec::new(), ..self.waterfall.clone() };
        out.waterfall = Some(std::mem::replace(&mut self.waterfall, empty));
    }

    /// In half duplex, while the transceiver sends: the waterfall goes on with our own
    /// transmission, as long as the recording that came in meanwhile (`samples`).
    fn show_sent(&mut self, samples: usize, now: Instant, out: &mut Output) {
        let Some(d) = &self.demodulator else { return };
        self.sent.play(samples as f64 / f64::from(d.sample_rate()), |line| {
            self.waterfall.next += 1;
            self.waterfall.lines.extend_from_slice(&line);
        });
        if !self.waterfall.is_empty() && self.told.is_none_or(|t| now >= t + SIGNAL_INTERVAL) {
            self.told = Some(now);
            self.tell_waterfall(out);
        }
    }

    fn slot(&self) -> Duration {
        Duration::from_millis(10 * u64::from(self.params.slot_time.max(1)))
    }

    /// Another station is sending, as this modem or another one on the transceiver hears.
    fn dcd(&self) -> bool {
        self.demodulator.as_ref().is_some_and(Demodulator::dcd) || self.air.others_hear()
    }

    /// The transceiver sends, our own transmission or that of another modem on it. Once that is
    /// over in half duplex the demodulator starts afresh (it has heard nothing, or ourselves).
    fn sending(&mut self, now: Instant) -> bool {
        let sent = self.sending_until.is_some() || self.other_sends;
        self.sending_until = self.sending_until.filter(|&t| now < t);
        self.other_sends = self.air.others_send(now).is_some();
        let sends = self.sending_until.is_some() || self.other_sends;
        if sent
            && !sends
            && !self.params.full_duplex
            && let Some(d) = &mut self.demodulator
        {
            d.reset();
            self.air.set_dcd(d.dcd());
            if let Some(s) = &mut self.spectrum {
                s.restart();
            }
            self.sent.end();
        }
        sends
    }

    /// Hands the sound card the next of the test signal; how long until it needs more. None:
    /// there is no test signal, or it is over. It begins once nothing is sent any more, whether
    /// or not the channel is free: who adjusts his transceiver has asked for it.
    fn run_test(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        let slot = self.slot();
        let test = self.test.as_mut()?;
        let rate = self.modulator.as_ref()?.sample_rate();
        if test.played.is_none()
            && let Some(t) = self.sending_until
        {
            return Some(t.saturating_duration_since(now));
        }
        while test.left > 0 {
            let from = test.played.unwrap_or(now).max(now);
            if from >= now + TEST_AHEAD {
                return Some(from - now - TEST_AHEAD + TEST_BLOCK);
            }
            let n = test.left.min((TEST_BLOCK.as_secs_f64() * f64::from(rate)) as usize);
            let until = from + Duration::from_secs_f64(n as f64 / f64::from(rate));
            if !self.air.send(now, until + AIR_MARGIN) {
                return Some(slot);
            }
            let samples = test.samples.take(n);
            test.left -= n;
            test.played = Some(until);
            to_bytes(&samples, &mut out.write);
            self.sent.add(&samples);
            self.sending_until = Some(until + AIR_MARGIN);
        }
        self.test = None;
        None
    }

    /// The waiting frames as one transmission; false: another modem on the transceiver was
    /// faster, they go on waiting.
    fn transmit(&mut self, now: Instant, out: &mut Output) -> bool {
        let Some(m) = &mut self.modulator else {
            self.queue.clear();
            return true;
        };
        let frames: Vec<Vec<u8>> = self.queue.iter().map(<[u8]>::to_vec).collect();
        let samples = m.transmission(
            &frames,
            Duration::from_millis(10 * u64::from(self.params.tx_delay)),
            Duration::from_millis(10 * u64::from(self.params.tx_tail)),
        );
        let length = Duration::from_secs_f64(samples.len() as f64 / f64::from(m.sample_rate()));
        let start = self.sending_until.filter(|&t| t > now).unwrap_or(now);
        let until = start + length + AIR_MARGIN;
        if !self.air.send(now, until) {
            return false;
        }
        m.sent(&frames);
        self.queue.clear();
        to_bytes(&samples, &mut out.write);
        self.sent.add(&samples);
        self.sending_until = Some(until);
        true
    }
}

impl Protocol for Soundmodem {
    fn start(&mut self, _now: Instant, out: &mut Output) {
        self.queue.clear();
        self.next_try = None;
        self.sending_until = None;
        self.test = None;
        self.odd = None;
        self.signal = SignalStats::default();
        self.level_in = Level::default();
        self.sent.end();
        self.told = None;
        if let (Some(d), Some(m)) = (&self.demodulator, &self.modulator) {
            out.debug(format!(
                "Soundmodem: {}, Aufnahme {} Hz, Wiedergabe {} Hz",
                mode_name(self.params.baudrate),
                d.sample_rate(),
                m.sample_rate()
            ));
        }
    }

    fn set_sound_devices(&mut self, input: &str, output: &str) {
        self.air.set_devices(input, output);
    }

    fn set_sample_rates(&mut self, rates: SampleRates) {
        let SoundParams { fec, emphasis, .. } = sound(&self.params);
        self.demodulator = Some(Demodulator::with_fec(self.mode, rates.input, fec));
        let spectrum = Spectrum::new(self.mode, rates.input);
        self.waterfall = Waterfall {
            top: spectrum.top(),
            width: Spectrum::WIDTH as u16,
            marks: Spectrum::marks(self.mode),
            ..Waterfall::default()
        };
        self.spectrum = Some(spectrum);
        self.sent = Sent {
            spectrum: (!self.params.full_duplex).then(|| Spectrum::new(self.mode, rates.output)),
            rate: rates.output,
            ..Sent::default()
        };
        let mut m = Modulator::new(self.mode, rates.output);
        m.set_level(self.level);
        m.set_emphasis(emphasis.into());
        m.set_fec(fec);
        self.modulator = Some(m);
    }

    fn input(&mut self, data: &[u8], now: Instant, out: &mut Output) {
        let samples = to_samples(data, &mut self.odd);
        // in half duplex the receiver hears only ourselves while we send
        if self.sending(now) && !self.params.full_duplex {
            self.show_sent(samples.len(), now, out);
            return;
        }
        self.receive(&samples, now, out);
    }

    fn test_signal(&mut self, signal: TestSignal, seconds: u32, _now: Instant) {
        // one that is on goes over into the next
        let played = self.test.take().and_then(|t| t.played);
        let pattern = match signal {
            TestSignal::Mark => Pattern::Mark,
            TestSignal::Space => Pattern::Space,
            TestSignal::Alternating => Pattern::Alternating,
            TestSignal::BitErrors => Pattern::Ones,
        };
        if seconds > 0
            && let Some(m) = &self.modulator
            && let Some(samples) = m.pattern(pattern)
        {
            let left = seconds.min(MAX_TEST) as usize * m.sample_rate() as usize;
            self.test = Some(Test { samples, left, played });
        }
    }

    /// The test signal ends; what the sound card has of it is still played.
    fn close(&mut self, _now: Instant, _out: &mut Output) {
        self.test = None;
    }

    /// The next transmission has the new values, a test signal its level at once.
    fn set_access(&mut self, access: ChannelAccess, _out: &mut Output) {
        let was_full = self.params.full_duplex;
        self.params.set_access(access);
        let SoundParams { level, emphasis, .. } = sound(&self.params);
        self.level = f32::from(level.clamp(1, 100)) / 100.0;
        let Some(m) = &mut self.modulator else { return };
        m.set_level(self.level);
        m.set_emphasis(emphasis.into());
        if let Some(t) = &mut self.test {
            t.samples.set_level(self.level);
        }
        if was_full != access.full_duplex {
            self.sent.end();
            self.sent.spectrum =
                (!access.full_duplex).then(|| Spectrum::new(self.mode, self.sent.rate));
        }
    }

    fn set_dama(&mut self, on: bool, _out: &mut Output) {
        self.dama = on;
    }

    fn pending(&self, now: Instant) -> Pending {
        if !self.queue.is_empty() {
            Pending::Waiting
        } else if self.sending_until.is_some_and(|t| now < t) {
            Pending::Sending
        } else {
            Pending::Nothing
        }
    }

    fn send(&mut self, frames: &[Vec<u8>], now: Instant, _out: &mut Output) {
        self.queue.extend(frames, now);
        if !self.queue.is_empty() && self.next_try.is_none() {
            self.next_try = Some(now);
        }
    }

    /// p-persistence: on a free channel the waiting frames go out with a chance of
    /// (persistence + 1) / 256, otherwise after a slot time the channel is looked at again.
    /// Half duplex waits for the end of our own transmission; full duplex and DAMA send at
    /// once, without looking at the DCD (the frames follow a transmission still on the air), but
    /// after one of another modem on the transceiver.
    fn service(&mut self, now: Instant, out: &mut Output) -> Option<Duration> {
        let sending = self.sending(now);
        if let Some(wait) = self.run_test(now, out) {
            return Some(wait);
        }
        let until_sent = self.sending_until.map(|t| t.saturating_duration_since(now));
        let Some(next) = self.next_try else { return until_sent };
        let expired = self.queue.drop_expired(now);
        if expired > 0 {
            out.debug(expired_note("Soundmodem", expired));
        }
        if self.queue.is_empty() {
            self.next_try = None;
            return until_sent;
        }
        if now < next {
            return Some(next - now);
        }
        let at_once = self.params.full_duplex || self.dama;
        if at_once && let Some(t) = self.air.others_send(now) {
            self.next_try = Some(t);
            return Some(t.saturating_duration_since(now));
        }
        let busy = !at_once && (sending || self.dcd());
        let go = !busy && (at_once || self.random.byte() <= self.params.persistence);
        if !go || !self.transmit(now, out) {
            let slot = self.slot();
            self.next_try = Some(now + slot);
            return Some(slot);
        }
        self.next_try = None;
        self.sending_until.map(|t| t.saturating_duration_since(now))
    }
}

/// Opens the sound card and the PTT of `params` as a [`Link`].
pub fn open(params: &TncParams) -> Result<Link, OpenError> {
    let s = sound(params);
    let (capture, playback) = soundcard::open(&s.input, s.input_side, &s.output, s.output_side)
        .map_err(OpenError::Sound)?;
    let mode = Mode::of_baud(params.baudrate);
    for (name, rate) in [(&s.input, capture.sample_rate()), (&s.output, playback.sample_rate())] {
        if rate < mode.min_sample_rate() {
            return Err(OpenError::Sound(soundcard::SoundError::Failed(
                device_name(name).to_string(),
                format!("{rate} Hz is too low for {}", mode_name(params.baudrate)),
            )));
        }
    }
    let names = (capture.name().to_string(), playback.name().to_string());
    let mut ptt = crate::ptt::Ptt::open(&s.ptt)?;
    let rates = SampleRates { input: capture.sample_rate(), output: playback.sample_rate() };
    let keyer = Keyer::new(Box::new(playback), Box::new(move |on| ptt.set(on)));
    let transmitter = Transmitter::new(keyer, rates.output)
        .map_err(|e| crate::transmitter::no_thread(device_name(&s.output), &e))?;
    let reader = Reader { capture, health: transmitter.health(), pending: VecDeque::new() };
    let mut link = Link::new(Box::new(reader), Box::new(Writer::new(transmitter)));
    link.sample_rates = Some(rates);
    link.sound_devices = Some(names);
    Ok(link)
}

struct Reader {
    capture: Capture,
    /// A failure to transmit is told here: the writer may not be asked again for long.
    health: Health,
    /// Bytes of samples recorded that did not fit the last read.
    pending: VecDeque<u8>,
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(e) = self.health.failure() {
            return Err(io::Error::new(ErrorKind::NotConnected, e));
        }
        if self.pending.is_empty() {
            match self.capture.read(READ_TIMEOUT) {
                Ok(Some(block)) => {
                    let mut bytes = Vec::new();
                    to_bytes(&block, &mut bytes);
                    self.pending.extend(bytes);
                }
                Ok(None) => return Err(ErrorKind::TimedOut.into()),
                // the device has gone: the device thread opens it again
                Err(e) => return Err(io::Error::new(ErrorKind::NotConnected, e)),
            }
        }
        let n = buf.len().min(self.pending.len());
        for (b, p) in buf.iter_mut().zip(self.pending.drain(..n)) {
            *b = p;
        }
        Ok(n)
    }
}

/// The transmitter as the writer of the link.
struct Writer {
    transmitter: Transmitter,
    odd: Option<u8>,
}

impl Writer {
    fn new(transmitter: Transmitter) -> Writer {
        Writer { transmitter, odd: None }
    }
}

impl Write for Writer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let samples = to_samples(buf, &mut self.odd);
        self.transmitter.send(&samples)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;
    use crate::transmitter::tests::Card;

    fn params(full_duplex: bool) -> TncParams {
        TncParams {
            baudrate: 1200,
            tx_delay: 10,
            persistence: 255,
            slot_time: 5,
            tx_tail: 2,
            full_duplex,
            sound: Some(SoundParams::default()),
            ..TncParams::default()
        }
    }

    fn frame(text: &str) -> Vec<u8> {
        let mut f = Vec::new();
        for (call, last) in [("TEST", false), ("DG1FAZ", true)] {
            let mut a = [b' ' << 1; 7];
            for (i, c) in call.bytes().enumerate() {
                a[i] = c << 1;
            }
            a[6] = 0x60 | u8::from(last);
            f.extend_from_slice(&a);
        }
        f.extend_from_slice(&[0x03, 0xF0]);
        f.extend_from_slice(text.as_bytes());
        f
    }

    /// A modem that shares its transceiver with no other of the tests.
    fn alone(p: &TncParams, seed: u32) -> Soundmodem {
        Soundmodem::on_air(p, seed, Air::join_in(&Default::default(), Place::default()))
    }

    fn modem(full_duplex: bool) -> Soundmodem {
        let mut m = alone(&params(full_duplex), 7);
        m.set_sample_rates(SampleRates { input: 48000, output: 48000 });
        m
    }

    #[test]
    fn bytes_and_samples() {
        let mut b = Vec::new();
        to_bytes(&[0.0, 0.5, -1.0, 2.0], &mut b);
        assert_eq!(b, [0, 0, 0, 0x40, 0x01, 0x80, 0xFF, 0x7F]);
        let mut odd = None;
        let first = to_samples(&b[..3], &mut odd);
        let rest = to_samples(&b[3..], &mut odd);
        assert_eq!(first, [0.0]);
        assert_eq!(rest.len(), 3);
        assert!((rest[0] - 0.5).abs() < 1e-3 && (rest[1] + 1.0).abs() < 1e-3);
        assert_eq!(odd, None);
    }

    #[test]
    fn mode_names() {
        for b in MODES {
            assert_eq!(mode_of_name(mode_name(b)), b);
        }
        assert_eq!(mode_of_name("?"), 1200);
    }

    /// What one modem sends, the other receives: through the link's bytes.
    #[test]
    fn frames_go_from_one_modem_to_another() {
        let now = Instant::now();
        let mut a = modem(false);
        let mut b = modem(false);
        let mut out = Output::default();
        a.start(now, &mut out);
        let frames = vec![frame("hello"), frame("world")];
        a.send(&frames, now, &mut out);
        let wait = a.service(now, &mut out);
        assert!(!out.write.is_empty());
        // TXDELAY 100 ms, two frames of 23 bytes, TXTAIL 20 ms at 1200 baud: about 0.45 s
        let air = Duration::from_secs_f64(out.write.len() as f64 / 2.0 / 48000.0);
        assert!(air > Duration::from_millis(400) && air < Duration::from_millis(500), "{air:?}");
        assert_eq!(wait, Some(air + AIR_MARGIN));
        let mut got = Output::default();
        b.start(now, &mut got);
        for chunk in out.write.chunks(963) {
            b.input(chunk, now, &mut got);
        }
        b.input(&[0; 9600], now, &mut got);
        assert_eq!(got.frames, frames);
    }

    /// Another level, TXDELAY and persistence while the modem runs: for the next transmission,
    /// and the level also for a test signal that is on.
    #[test]
    fn another_channel_access_while_it_runs() {
        let start = Instant::now();
        let mut now = start;
        let mut m = modem(false);
        let access = |tx_delay, level| ChannelAccess {
            tx_delay,
            persistence: 255,
            slot_time: 5,
            tx_tail: 2,
            send_params: true,
            level,
            ..Default::default()
        };
        let mut sent = |m: &mut Soundmodem, a: Option<ChannelAccess>| {
            let mut out = Output::default();
            if let Some(a) = a {
                m.set_access(a, &mut out);
            }
            m.service(now, &mut out);
            now += Duration::from_secs(1);
            let samples = to_samples(&out.write, &mut None);
            (samples.len(), samples.iter().fold(0.0f32, |p, x| p.max(x.abs())))
        };
        let close = |a: f32, b: f32| (a - b).abs() < 0.03;
        let send = |m: &mut Soundmodem| {
            m.send(&[frame("x")], start, &mut Output::default());
        };
        send(&mut m);
        let (short, peak) = sent(&mut m, None);
        assert!(close(peak, 0.5), "{peak}");
        send(&mut m);
        let (long, peak) = sent(&mut m, Some(access(60, 20)));
        assert!(close(peak, 0.2), "{peak}");
        // 500 ms more at 48000 Hz, in whole bytes
        assert!((long - short).abs_diff(24000) < 400, "{short} {long}");
        m.test_signal(TestSignal::Mark, 60, Instant::now());
        assert!(close(sent(&mut m, None).1, 0.2));
        assert!(close(sent(&mut m, Some(access(60, 80))).1, 0.8));
    }

    /// Robust Packet: a connection begins slow, and goes on with the speed that the other station
    /// asks for.
    #[test]
    fn robust_packet_gets_faster() {
        let mut now = Instant::now();
        let modem = |baudrate| {
            let mut m = alone(&TncParams { baudrate, ..params(false) }, 7);
            m.set_sample_rates(SampleRates { input: 8000, output: 8000 });
            m
        };
        let link = |to: &str, from: &str| {
            let (dest, via) = ax25::parse_path(to).unwrap();
            let mut f = ax25::Frame::decode(&crate::queue::tests::frame(0x00, "link")).unwrap();
            (f.dest, f.via, f.src) = (dest, via, ax25::parse_path(from).unwrap().0);
            f.encode()
        };
        let mut stations = [modem(200), modem(600)];
        let frames = [link("DL1ABC", "DG1FAZ"), link("DG1FAZ", "DL1ABC")];
        let mut lengths = Vec::new();
        for from in [0, 1, 0, 1] {
            let mut out = Output::default();
            stations[from].send(&frames[from..=from], now, &mut out);
            stations[from].service(now, &mut out);
            lengths.push(out.write.len());
            now += Duration::from_secs(20);
            let mut got = Output::default();
            out.write.extend(vec![0; 16000]);
            stations[1 - from].input(&out.write, now, &mut got);
            assert_eq!(got.frames, frames[from..=from]);
        }
        assert!(lengths[0] == lengths[1] && lengths[1] > lengths[2], "{lengths:?}");
        assert_eq!(lengths[2], lengths[3]);
    }

    /// The modem says how it receives at most every [`SIGNAL_INTERVAL`]: the level since the
    /// last time, the counters, the last frame with the station whose transmitter was heard.
    #[test]
    fn the_modem_says_how_it_receives() {
        let now = Instant::now();
        let mut other = modem(false);
        let mut out = Output::default();
        let (via, digis) = ax25::parse_path("DB0XYZ DB0ABC-1 DB0DEF").unwrap();
        let mut f = ax25::Frame::decode(&frame("heard")).unwrap();
        (f.dest, f.via) = (via, digis);
        f.via[0].repeated = true;
        other.send(&[f.encode()], now, &mut out);
        other.service(now, &mut out);
        let mut m = modem(false);
        let mut o = Output::default();
        m.input(&[0; 960], now, &mut o);
        let first = o.signal.take().expect("told at once");
        assert_eq!((first.level, first.dcd, first.frames), (-99, false, 0));
        m.input(&out.write, now + SIGNAL_INTERVAL / 2, &mut o);
        m.input(&[0; 9600], now + SIGNAL_INTERVAL / 2, &mut o);
        assert_eq!((o.frames.len(), &o.signal), (1, &None));
        m.input(&[0; 960], now + SIGNAL_INTERVAL, &mut o);
        let s = o.signal.take().expect("told again");
        assert_eq!((s.frames, s.corrected, s.damaged, s.clipped), (1, 0, 0, false));
        let last = s.last.expect("a frame");
        assert_eq!((last.from.as_str(), last.level, last.corrected), ("DB0ABC-1", s.level, 0));
        assert!(last.quality > 90 && s.level > -12, "{last:?}");
        m.input(&[0; 960], now + 2 * SIGNAL_INTERVAL, &mut o);
        assert_eq!(o.signal.take().map(|s| (s.level, s.frames)), Some((-99, 1)));
    }

    /// The spectrum of the recording is told line by line, ten a second, together with how the
    /// modem receives; while it sends its own transmission takes the place, as long as that is
    /// played, between its marks and like a strong station above the noise.
    #[test]
    fn the_spectrum_of_the_recording() {
        let mut now = Instant::now();
        let mut m = alone(&TncParams { baudrate: 200, ..params(false) }, 7);
        m.set_sample_rates(SampleRates { input: 48000, output: 48000 });
        let mut told = Waterfall::default();
        let mut run = |m: &mut Soundmodem, now: &mut Instant, blocks| {
            for _ in 0..blocks {
                *now += Duration::from_millis(20);
                let mut o = Output::default();
                m.input(&[0; 1920], *now, &mut o);
                if let Some(w) = o.waterfall {
                    told.add(w, 1000);
                }
            }
            told.clone()
        };
        let w = run(&mut m, &mut now, 100);
        assert!((17..=20).contains(&w.next), "{}", w.next);
        assert_eq!((w.len() as u64, w.top, &w.marks[..]), (w.next, 3000, &[1290, 1710][..]));
        assert!(w.lines.iter().all(|&v| v == 0), "silence");
        m.send(&[frame("wait")], now, &mut Output::default());
        m.service(now, &mut Output::default());
        assert!(m.sending(now));
        let length = m.sending_until.unwrap() - AIR_MARGIN - now;
        // (a line received may not have been told yet)
        let before = m.waterfall.next;
        let own = run(&mut m, &mut now, 50 * 20).since(before);
        let lines: Vec<&[u8]> = own.lines.chunks(own.width.into()).collect();
        let sent = lines.iter().take_while(|l| l.iter().any(|&v| v > 0)).count() as f64 / 10.0;
        assert!((length.as_secs_f64() - sent).abs() < 0.2, "{length:?}: {sent}");
        assert!(lines.len() > 150, "the recording goes on: {}", lines.len());
        let l = lines[5];
        let loudest = (0..l.len()).max_by_key(|&i| l[i]).unwrap() * 3000 / l.len();
        assert!((1270..=1730).contains(&loudest), "{loudest} Hz");
        assert_eq!(lines.concat().iter().max(), Some(&(SENT_ABOVE as u8)));
        assert!(m.sent.samples.is_empty());
    }

    /// The transmission is shown above the noise received before it, whose level stays the
    /// background; in full duplex the recording is shown alone.
    #[test]
    fn the_own_transmission_in_the_noise() {
        for full_duplex in [false, true] {
            let mut now = Instant::now();
            let mut m = alone(&TncParams { baudrate: 200, ..params(full_duplex) }, 7);
            // (the devices with sample rates of their own)
            m.set_sample_rates(SampleRates { input: 44100, output: 48000 });
            let mut random = Rng(1);
            let mut block = Vec::new();
            for _ in 0..882 {
                block.extend_from_slice(&(i16::from(random.byte()) - 128).to_le_bytes());
            }
            let mut told = Waterfall::default();
            let mut run = |m: &mut Soundmodem, blocks| {
                for _ in 0..blocks {
                    now += Duration::from_millis(20);
                    let mut o = Output::default();
                    m.input(&block, now, &mut o);
                    if let Some(w) = o.waterfall {
                        told.add(w, 1000);
                    }
                }
                (now, told.clone())
            };
            let (at, w) = run(&mut m, 100);
            m.send(&[frame("wait")], at, &mut Output::default());
            let noise = m.sent.noise;
            assert!(w.lines.contains(&noise));
            assert!((30..=120).contains(&noise), "{noise}");
            m.service(at, &mut Output::default());
            assert!(m.sending(at));
            let before = m.waterfall.next;
            let own = run(&mut m, 50).1.since(before);
            assert!((7..=10).contains(&own.len()), "{}", own.len());
            let (low, high) = (own.lines.iter().min(), own.lines.iter().max());
            assert_eq!(
                (low, high) == (Some(&noise), Some(&(noise + SENT_ABOVE as u8))),
                !full_duplex
            );
        }
    }

    /// A test signal goes out in one piece, for its time at most, and ends when it is ended;
    /// frames wait for that.
    #[test]
    fn a_test_signal() {
        let rate = 48000;
        let p = TncParams { baudrate: 9600, ..params(false) };
        let modem = || {
            let mut m = alone(&p, 7);
            m.set_sample_rates(SampleRates { input: rate, output: rate });
            m
        };
        let start = Instant::now();
        // the time it is on the air, the samples of it
        let run = |m: &mut Soundmodem, seconds, until: Duration| {
            let mut out = Output::default();
            m.test_signal(TestSignal::BitErrors, seconds, start);
            let mut now = start;
            while now < start + until {
                let wait = m.service(now, &mut out);
                let sent = out.write.len() as f64 / 2.0 / f64::from(rate);
                let ahead = Duration::from_secs_f64(sent).saturating_sub(now - start);
                let Some(wait) = wait else { break };
                if m.test.is_some() {
                    assert!((TEST_AHEAD..=TEST_AHEAD + TEST_BLOCK).contains(&ahead), "{ahead:?}");
                }
                now += wait;
            }
            out.write
        };
        let mut m = modem();
        let sent = run(&mut m, 3, Duration::from_secs(9));
        assert_eq!(sent.len(), 2 * 3 * rate as usize);
        assert_eq!(m.pending(start + Duration::from_secs(9)), Pending::Nothing);
        let mut too_long = modem();
        too_long.test_signal(TestSignal::BitErrors, u32::MAX, start);
        assert_eq!(too_long.test.map(|t| t.left), Some((MAX_TEST * rate) as usize));

        // the receiver counts its errors
        let mut other = modem();
        let mut got = Output::default();
        other.input(&sent, start, &mut got);
        other.input(&[0; 960], start + SIGNAL_INTERVAL, &mut got);
        let e = got.signal.and_then(|s| s.bit_errors).expect("a test signal");
        assert!(e.bits > 20_000 && e.errors == 0, "{e:?}");

        // ended, and a frame after it
        let mut m = modem();
        let mut out = Output::default();
        run(&mut m, 60, Duration::from_secs(5));
        let now = start + Duration::from_secs(5);
        m.send(&[frame("later")], now, &mut out);
        m.service(now, &mut out);
        assert_eq!(m.pending(now), Pending::Waiting);
        out.write.clear();
        m.test_signal(TestSignal::BitErrors, 0, now);
        m.service(now, &mut out);
        assert!(out.write.is_empty() && m.pending(now) == Pending::Waiting);
        m.service(now + Duration::from_secs(1), &mut out);
        assert!(!out.write.is_empty() && m.pending(now) == Pending::Sending);

        // no tone of another mode, and none once the device closes
        m.test_signal(TestSignal::Mark, 5, now);
        assert!(m.test.is_none());
        m.test_signal(TestSignal::Alternating, 5, now);
        assert!(m.test.is_some());
        m.close(now, &mut out);
        assert!(m.test.is_none());
    }

    /// The test signals of the menu are those the modem has.
    #[test]
    fn test_signals_of_the_modes() {
        use TestSignal::{Alternating, BitErrors, Mark, Space};
        for baud in MODES {
            let mut m = alone(&TncParams { baudrate: baud, ..params(false) }, 7);
            m.set_sample_rates(SampleRates { input: 48000, output: 48000 });
            for s in [Mark, Space, Alternating, BitErrors] {
                m.test_signal(s, 1, Instant::now());
                assert_eq!(m.test.is_some(), test_signals(baud).contains(&s), "{baud} {s:?}");
            }
        }
    }

    /// Half duplex: while the other station sends (DCD) and while we send, frames wait.
    #[test]
    fn half_duplex_waits_for_a_free_channel() {
        let now = Instant::now();
        // a second of TXDELAY
        let mut other = alone(&TncParams { tx_delay: 100, ..params(false) }, 3);
        other.set_sample_rates(SampleRates { input: 48000, output: 48000 });
        let mut out = Output::default();
        other.send(&[frame("busy")], now, &mut out);
        other.service(now, &mut out);
        let signal = out.write;

        let mut m = modem(false);
        let mut o = Output::default();
        // the start of the other station's transmission: flags only
        m.input(&signal[..48000], now, &mut o);
        assert!(m.dcd());
        m.send(&[frame("mine")], now, &mut o);
        assert_eq!(m.service(now, &mut o), Some(m.slot()));
        assert!(o.write.is_empty());
        // the channel is free again
        m.input(&signal[48000..], now, &mut o);
        m.input(&vec![0; 96000], now, &mut o);
        assert!(!m.dcd());
        let later = now + m.slot();
        let until = m.service(later, &mut o).expect("sent");
        assert!(!o.write.is_empty());
        // a frame of layer 2 now waits for the end of our transmission
        let sent = o.write.len();
        m.send(&[frame("next")], later, &mut o);
        assert_eq!(m.service(later, &mut o), Some(m.slot()));
        assert_eq!(o.write.len(), sent);
        let after = later + until;
        m.service(after, &mut o);
        assert!(o.write.len() > sent);
    }

    /// A beacon that has waited a minute for the channel does not go out any more; the frame of
    /// a link does.
    #[test]
    fn an_old_beacon_is_not_sent() {
        let now = Instant::now();
        let mut m = modem(false);
        let mut o = Output::default();
        let place = Place::default();
        let stations = crate::air::Shared::default();
        m.air = Air::join_in(&stations, place.clone());
        let other = Air::join_in(&stations, place);
        other.set_dcd(true);
        let link = crate::queue::tests::frame(0x00, "link");
        m.send(&[frame("old"), link.clone()], now, &mut o);
        assert_eq!(m.service(now, &mut o), Some(m.slot()));
        let later = now + crate::queue::MAX_UI_AGE;
        m.send(&[frame("new")], later, &mut o);
        other.set_dcd(false);
        m.service(later, &mut o);
        assert!(m.queue.is_empty() && o.debug.iter().any(|d| d.contains("1 UI-Frames")));
        let mut b = modem(false);
        let mut got = Output::default();
        b.input(&o.write, now, &mut got);
        b.input(&[0; 9600], now, &mut got);
        assert_eq!(got.frames, [link, frame("new")]);
        // alone in the queue: nothing is left to wait for
        other.set_dcd(true);
        let t = later + Duration::from_secs(10);
        m.send(&[frame("old")], t, &mut o);
        m.service(t, &mut o);
        assert_eq!(m.service(t + crate::queue::MAX_UI_AGE, &mut o), None);
        assert_eq!(m.pending(t + crate::queue::MAX_UI_AGE), Pending::Nothing);
    }

    /// Full duplex sends at once and keeps listening while it sends.
    #[test]
    fn full_duplex_sends_at_once() {
        let now = Instant::now();
        let mut m = modem(true);
        let mut o = Output::default();
        m.send(&[frame("a")], now, &mut o);
        m.service(now, &mut o);
        let first = o.write.len();
        assert!(first > 0);
        m.send(&[frame("b")], now, &mut o);
        m.service(now, &mut o);
        assert!(o.write.len() > first);
        let mut other = modem(true);
        let mut out = Output::default();
        other.send(&[frame("heard")], now, &mut out);
        other.service(now, &mut out);
        out.write.extend(vec![0; 9600]);
        m.input(&out.write, now, &mut o);
        assert_eq!(o.frames, vec![frame("heard")]);
    }

    /// 1200 and 9600 baud on one transceiver: while one of them hears a station both wait,
    /// while one sends the other neither sends nor listens, and what comes in between goes out
    /// afterwards. A modem on the other channel does not mind them.
    #[test]
    fn modems_on_one_transceiver_take_turns() {
        let now = Instant::now();
        let stations = crate::air::Shared::default();
        let on = |baudrate, side, full_duplex| {
            let place = Place {
                input: ("USB".into(), side),
                output: ("USB".into(), Some(side)),
                ptt: PttParams::default(),
            };
            let p = TncParams { baudrate, ..params(full_duplex) };
            let mut m = Soundmodem::on_air(&p, 7, Air::join_in(&stations, place));
            m.set_sample_rates(SampleRates { input: 48000, output: 48000 });
            m
        };
        let mut slow = on(1200, Side::Left, false);
        let mut fast = on(9600, Side::Left, false);
        let mut right = on(1200, Side::Right, false);
        let signal = {
            let mut other = alone(&TncParams { tx_delay: 100, ..params(false) }, 3);
            other.set_sample_rates(SampleRates { input: 48000, output: 48000 });
            let mut out = Output::default();
            other.send(&[frame("busy")], now, &mut out);
            other.service(now, &mut out);
            out.write
        };

        // a station at 1200 baud: only the slow modem hears it, the fast one waits as well
        let (mut s, mut f, mut r) = (Output::default(), Output::default(), Output::default());
        slow.input(&signal[..48000], now, &mut s);
        fast.input(&signal[..48000], now, &mut f);
        right.input(&[0; 48000], now, &mut r);
        fast.send(&[frame("fast")], now, &mut f);
        right.send(&[frame("right")], now, &mut r);
        assert_eq!(fast.service(now, &mut f), Some(fast.slot()));
        right.service(now, &mut r);
        assert!(f.write.is_empty() && !r.write.is_empty());
        for part in [&signal[48000..], &vec![0; 96000]] {
            slow.input(part, now, &mut s);
            fast.input(part, now, &mut f);
        }
        assert_eq!(s.frames, [frame("busy")]);

        // the channel is free: the fast one sends, the slow one waits and hears nothing
        let now = now + fast.slot();
        slow.send(&[frame("slow")], now, &mut s);
        let until = fast.service(now, &mut f).expect("sent");
        assert!(!f.write.is_empty());
        assert_eq!(slow.service(now, &mut s), Some(slow.slot()));
        slow.input(&signal, now, &mut s);
        assert!(s.write.is_empty() && s.frames.len() == 1 && !slow.dcd());
        // one that sends at once waits for the end, too
        let mut duplex = on(1200, Side::Left, true);
        let mut d = Output::default();
        duplex.send(&[frame("duplex")], now, &mut d);
        assert_eq!(duplex.service(now, &mut d), Some(until));
        assert!(d.write.is_empty());
        drop(duplex);

        let now = now + until;
        slow.service(now, &mut s);
        assert!(!s.write.is_empty(), "its turn");
        let written = f.write.len();
        fast.send(&[frame("next")], now, &mut f);
        fast.service(now, &mut f);
        assert_eq!(f.write.len(), written);
        // the slow one is closed amid its transmission: it holds nobody up any more
        drop(slow);
        fast.service(now + fast.slot(), &mut f);
        assert!(f.write.len() > written);
    }

    /// A device closed right after a frame was handed over (the DISC of a link) sends it as
    /// soon as the channel is free, whole, and lets the transmitter go then; on a channel that
    /// stays busy it gives up.
    #[test]
    fn frames_handed_over_go_out_before_the_close() {
        use crate::tnc::{TncDevice, TncKind, pipe::pipe};
        use crate::{Device, DeviceEvent, DeviceStatus, EventSink};
        // a second of flags: the channel is busy
        let busy = {
            let mut other = alone(&TncParams { tx_delay: 100, ..params(false) }, 3);
            other.set_sample_rates(SampleRates { input: 48000, output: 48000 });
            let mut out = Output::default();
            other.send(&[frame("busy")], Instant::now(), &mut out);
            other.service(Instant::now(), &mut out);
            out.write[..48000].to_vec()
        };
        for free in [true, false] {
            let card = Card::default();
            let (mut air, reader) = pipe();
            let writer = Writer::new(Transmitter::new(card.keyer(), 48000).unwrap());
            let mut link = Link::new(Box::new(reader), Box::new(writer));
            link.sample_rates = Some(SampleRates { input: 48000, output: 48000 });
            let mut link = Some(link);
            let (tx, events) = mpsc::channel();
            let mut device = TncDevice::open_with(
                TncKind::Soundmodem,
                params(false),
                EventSink::new(1, tx),
                Duration::from_secs(1),
                move || link.take().ok_or(OpenError::NoPort),
            );
            let ready = |e| matches!(e, DeviceEvent::Status { status: DeviceStatus::Ready, .. });
            while !ready(events.recv_timeout(Duration::from_secs(5)).expect("ready").event) {}
            air.write_all(&busy).unwrap();
            // (until the device thread has heard it)
            std::thread::sleep(Duration::from_millis(700));
            device.send(vec![frame("disc")]);
            let other = std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(500));
                if free {
                    air.write_all(&vec![0; 96000]).unwrap();
                }
                air
            });
            let begun = Instant::now();
            device.close();
            let took = begun.elapsed();
            if free {
                assert_eq!(card.steps(), ["on", "play", "off"]);
                assert!(card.at("on") - begun >= Duration::from_millis(400));
                let until = card.until.lock().unwrap().unwrap();
                assert!(card.at("off") >= until, "the transmission is whole");
                assert!(took < Duration::from_millis(3500), "{took:?}");
            } else {
                assert!(card.steps().is_empty());
                assert!(took >= Duration::from_secs(3) && took < Duration::from_secs(7));
            }
            let waits: Vec<bool> = events
                .try_iter()
                .filter_map(|m| match m.event {
                    DeviceEvent::Waiting(on) => Some(on),
                    _ => None,
                })
                .collect();
            assert_eq!(waits, if free { vec![true, false] } else { vec![true] });
            drop(other.join().unwrap());
        }
    }

    #[test]
    fn names() {
        let mut p = params(false);
        assert_eq!(radio_name(&p), "Soundmodem");
        assert_eq!(ready_text(&p), "default, 1200 Bd AFSK");
        p.sound.as_mut().expect("sound").input = "USB Audio".into();
        p.baudrate = 9600;
        assert_eq!(radio_name(&p), "Soundmodem USB Audio");
        assert_eq!(radio_id(&p), "SOUND:USB Audio");
        assert_eq!(ready_text(&p), "USB Audio, 9600 Bd G3RUH");
        // a second one on the device, and on its right channel
        p.sound.as_mut().expect("sound").number = 2;
        assert_eq!(radio_name(&p), "Soundmodem USB Audio 9600 Bd");
        assert_eq!(radio_id(&p), "SOUND:USB Audio:2");
        p.baudrate = 600;
        assert_eq!(radio_name(&p), "Soundmodem USB Audio RPR");
        assert_eq!(ready_text(&p), "USB Audio, Robust Packet R600");
        p.baudrate = 9600;
        p.sound.as_mut().expect("sound").input_side = Side::Right;
        assert_eq!(radio_name(&p), "Soundmodem USB Audio R 9600 Bd");
        assert_eq!(ready_text(&p), "USB Audio (R), 9600 Bd G3RUH");
    }
}
