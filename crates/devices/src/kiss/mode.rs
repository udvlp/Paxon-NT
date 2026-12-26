//! Switching a TNC into KISS and out of it: the lines its command mode takes before the
//! operation, the command that leaves KISS when the device closes, and the lines after it.
//! What to send and when, without I/O; [`super::Kiss`] and [`crate::srp::Srp`] drive it.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{CMD_RETURN, FEND};

/// The settings of a KISS TNC, or a ring with SRP, for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KissMode {
    /// Lines for the command mode of the TNC before the operation ("KISS ON", "RESTART"), with
    /// `^` for control characters ([`pxtext::expand_control_chars`]); an empty line is a pause.
    /// None: the TNC is in KISS already.
    pub init: Vec<String>,
    /// Leave KISS when the device closes.
    pub leave: bool,
    /// Lines for the command mode after that.
    pub exit: Vec<String>,
}

/// Leaves KISS mode, whatever the KISS port. In command mode it is a mistyped command.
pub const LEAVE: [u8; 3] = [FEND, CMD_RETURN, FEND];

/// The pause after a line: the TNC answers, or changes its mode.
const LINE_PAUSE: Duration = Duration::from_millis(500);
/// After the last line before the operation: the TNC starts anew ("RESTART").
const START_PAUSE: Duration = Duration::from_secs(2);

/// The bit rate the end of a transmission is estimated with: the TNC does not tell its own.
const AIR_RATE: u64 = 1200;
/// KISS is left this long after the close at the latest, transmission or not.
const MAX_AIR_WAIT: Duration = Duration::from_secs(6);

/// How long frames of `bytes` bytes together are on the air at most.
pub fn air_time(bytes: usize, tx_delay: u8, tx_tail: u8) -> Duration {
    // flags, FCS and stuffed bits: a tenth more
    let bits = bytes as u64 * 8 * 11 / 10;
    let around = u64::from(tx_delay) + u64::from(tx_tail);
    Duration::from_millis(bits * 1000 / AIR_RATE + 10 * around)
}

/// Bytes for the TNC one after the other, each with the pause behind it.
#[derive(Debug, Clone)]
pub struct Steps {
    left: VecDeque<(Vec<u8>, Duration)>,
    next: Instant,
}

impl Steps {
    fn new(steps: impl IntoIterator<Item = (Vec<u8>, Duration)>, now: Instant) -> Steps {
        Steps { left: steps.into_iter().collect(), next: now }
    }

    /// Into KISS. The TNC may still be in it from before: it leaves it first, and an empty line
    /// ends what its command mode made of that.
    pub fn enter(mode: &KissMode, now: Instant) -> Steps {
        let mut steps = vec![(LEAVE.to_vec(), LINE_PAUSE), (b"\r".to_vec(), LINE_PAUSE)];
        steps.extend(mode.init.iter().map(|l| (line(l), LINE_PAUSE)));
        if let Some((_, pause)) = steps.last_mut() {
            *pause = START_PAUSE;
        }
        Steps::new(steps, now)
    }

    /// The time [`Steps::enter`] takes, for a device whose neighbour on the line does it.
    pub fn enter_elsewhere(mode: &KissMode, now: Instant) -> Steps {
        let time = Steps::enter(mode, now).left.iter().map(|(_, pause)| *pause).sum();
        Steps::new([(Vec::new(), time)], now)
    }

    /// Out of KISS once the last transmission is over (`busy_until`): a TNC that leaves it
    /// while it sends cuts the frame off, and some start anew.
    pub fn leave(mode: &KissMode, busy_until: Option<Instant>, now: Instant) -> Steps {
        let busy = busy_until.map_or(Duration::ZERO, |t| t.saturating_duration_since(now));
        let mut steps = vec![(Vec::new(), busy.min(MAX_AIR_WAIT)), (LEAVE.to_vec(), LINE_PAUSE)];
        steps.extend(mode.exit.iter().map(|l| (line(l), LINE_PAUSE)));
        Steps::new(steps, now)
    }

    /// Appends what is due to `write`; how long until the next step, None after the pause of
    /// the last one.
    pub fn step(&mut self, now: Instant, write: &mut Vec<u8>) -> Option<Duration> {
        while now >= self.next {
            let (bytes, pause) = self.left.pop_front()?;
            write.extend(bytes);
            self.next = now + pause;
        }
        Some(self.next - now)
    }
}

/// A line of the settings as the TNC gets it.
fn line(text: &str) -> Vec<u8> {
    let mut out = pxtext::expand_control_chars(&pxtext::to_ansi(text));
    out.push(b'\r');
    out
}

/// What the TNC answers to the lines, for the log: what to look at when it does not work.
#[derive(Debug, Clone, Default)]
pub struct Answer(Vec<u8>);

impl Answer {
    /// Bytes kept.
    const MAX: usize = 2000;

    pub fn input(&mut self, data: &[u8]) {
        let room = Self::MAX.saturating_sub(self.0.len());
        self.0.extend(data.iter().take(room));
    }

    /// The lines with text in them; nothing is left after it.
    pub fn take(&mut self) -> Vec<String> {
        let answer = std::mem::take(&mut self.0);
        String::from_utf8_lossy(&answer)
            .split(['\r', '\n'])
            .map(|l| l.chars().filter(|c| !c.is_control() && *c != '\u{FFFD}').take(80).collect())
            .map(|l: String| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }
}

/// Notices that the TNC has fallen back into its command mode (switched off and on): its prompt
/// "cmd:", and nothing behind it. In KISS a frame would go on and end.
#[derive(Debug, Clone, Default)]
pub struct PromptWatch {
    last: [u8; 4],
    since: Option<Instant>,
}

impl PromptWatch {
    /// The prompt has to stand this long.
    const QUIET: Duration = Duration::from_secs(1);

    pub fn input(&mut self, data: &[u8], now: Instant) {
        for &b in data {
            self.last.rotate_left(1);
            self.last[3] = b;
        }
        if !data.is_empty() {
            self.since = (&self.last == b"cmd:").then_some(now);
        }
    }

    /// How long until the prompt has stood long enough (zero: it has); None without one.
    pub fn due(&self, now: Instant) -> Option<Duration> {
        self.since.map(|t| (t + Self::QUIET).saturating_duration_since(now))
    }
}
