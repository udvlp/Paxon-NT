//! INP3 on the link to one neighbour: the round trip is measured with a text the neighbour
//! sends back (L3RTT), and each side tells the other the time to every node it reaches, once
//! and again when it changes (RIF).
//!
//! The first text goes out as soon as the link is up: (X)NET does not begin and does not take a
//! RIF before it. The link counts from the moment both are known: the round trip, and that the
//! neighbour has INP3 too.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ax25::Callsign;

use super::wire::{RoundTrip, UNREACHABLE};

/// Between two measurements.
const INTERVAL: u64 = 300_000;
/// A text not back by then is lost.
const LOST: u64 = 180_000;
/// The measurements kept to be shown, as many as those of FlexNet.
const TIMES: usize = 16;
/// Time stamps stay below this: ten digits, and they fit into 32 bits.
const STAMPS: u64 = 2_000_000_000;

/// What has been told of a node.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Told {
    pub time: u16,
    /// With its options.
    pub options: bool,
}

/// How a node's time compares to what has been told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    None,
    /// Not reached any more: told at once.
    Lost,
    Worse,
    /// Worth telling.
    Better,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Inp3 {
    /// The stamp of the text under way and when it left.
    probe: Option<(u64, u64)>,
    /// When the next one leaves.
    next: u64,
    /// ms
    smoothed: Option<u64>,
    last: u64,
    /// The measurements, [`TIMES`] at most.
    #[serde(default)]
    pub times: VecDeque<u32>,
    /// The time of the link (10 ms) in use.
    cost: Option<u16>,
    /// The neighbour has INP3 as well.
    speaks: bool,
    /// The round trip as the neighbour has it (10 ms).
    pub other: Option<u32>,
    /// Longer times than this are of no use to the neighbour.
    horizon: Option<u16>,
    pub told: BTreeMap<Callsign, Told>,
    /// Nodes to look at for the next RIF, and when it is due.
    pub pending: BTreeSet<Callsign>,
    pub due: Option<u64>,
    /// The rest of a RIF waits for the link.
    pub blocked: bool,
}

/// What a round trip has shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Back {
    /// Not the text under way.
    Unknown,
    Measured,
}

impl Inp3 {
    /// The time of the link once it counts.
    pub fn time(&self) -> Option<u16> {
        self.cost.filter(|_| self.speaks)
    }

    /// The own round trip (10 ms).
    pub fn own(&self) -> Option<u32> {
        self.smoothed.map(|s| (s / 10) as u32)
    }

    pub fn horizon(&self) -> u16 {
        self.horizon.unwrap_or(UNREACHABLE)
    }

    /// The neighbour has sent routes, which only INP3 does.
    pub fn speaks(&mut self) {
        self.speaks = true;
    }

    /// When a text is to be sent or given up.
    pub fn next(&self) -> u64 {
        self.probe.map_or(self.next, |(_, sent)| sent + LOST)
    }

    /// A text of the neighbour has not come back in time. True: it did so before, so the link
    /// has failed.
    pub fn lost(&mut self, now: u64) -> bool {
        let lost = self.probe.is_some_and(|(_, sent)| sent + LOST <= now);
        if lost {
            self.probe = None;
        }
        lost && self.smoothed.is_some()
    }

    /// The text to send if it is time.
    pub fn probe(&mut self, now: u64, alias: &str, program: &str) -> Option<RoundTrip> {
        if self.probe.is_some() || self.next > now {
            return None;
        }
        self.next = now + INTERVAL;
        let stamp = now % STAMPS;
        self.probe = Some((stamp, now));
        Some(RoundTrip {
            numbers: [stamp, self.smoothed.unwrap_or(0) / 10, self.last / 10, 0],
            alias: alias.into(),
            program: program.into(),
            horizon: Some(UNREACHABLE.into()),
            inp3: true,
        })
    }

    /// The own text has come back.
    pub fn back(&mut self, now: u64, text: &RoundTrip) -> Back {
        let Some((_, sent)) = self.probe.filter(|p| p.0 == text.numbers[0]) else {
            return Back::Unknown;
        };
        self.probe = None;
        let time = now - sent;
        self.last = time;
        self.times.push_back(time as u32);
        if self.times.len() > TIMES {
            self.times.pop_front();
        }
        let mean = self.smoothed.map_or(time, |s| (7 * s + time + 4) / 8);
        self.smoothed = Some(mean);
        // half the round trip, in 10 ms; small changes would only be told all around
        let new = (mean / 20).clamp(1, u64::from(UNREACHABLE) - 1) as u16;
        self.cost = match self.cost {
            Some(old) if old.abs_diff(new) <= 1 + old / 4 => Some(old),
            _ => Some(new),
        };
        Back::Measured
    }

    /// A text of the neighbour. True: its horizon is another one.
    pub fn heard(&mut self, text: &RoundTrip) -> bool {
        self.speaks = text.inp3;
        self.other = u32::try_from(text.numbers[1]).ok().filter(|&n| n > 0);
        let horizon = match text.horizon {
            None | Some(0) => UNREACHABLE,
            Some(h) => h.min(UNREACHABLE.into()) as u16,
        };
        self.horizon.replace(horizon).unwrap_or(UNREACHABLE) != horizon
    }

    /// How `offer` (None: not reached) compares to what the neighbour has been told; `options`:
    /// there are some to send.
    pub fn compare(&self, call: Callsign, offer: Option<u16>, options: bool) -> Change {
        match (self.told.get(&call), offer) {
            (None, None) => Change::None,
            (Some(_), None) => Change::Lost,
            (None, Some(_)) => Change::Better,
            // every step up is told: in a loop the times grow until they are too long
            (Some(t), Some(new)) if new > t.time => Change::Worse,
            (Some(t), Some(new)) => {
                let much = u32::from(new) + u32::from(t.time / 5).max(5) <= u32::from(t.time);
                if much || (options && !t.options) { Change::Better } else { Change::None }
            }
        }
    }

    /// Another look at a node is due at `at` at the latest.
    pub fn look(&mut self, call: Callsign, at: u64) {
        self.pending.insert(call);
        self.due = Some(self.due.map_or(at, |d| d.min(at)));
    }
}
