//! Several ports on one transmitter: only one of them sends at a time, in turn. A device tells
//! at best when it waits for the channel, so the time its frames take on the air is reckoned
//! from their length.

use super::{Core, Layer, Time};
use crate::ids::PortId;

/// The speed on the air if the line names none.
const BAUD: u64 = 1200;
/// Before and after the frames of a transmission (ms).
const KEYING: u64 = 400;
/// A device that waits for the channel keeps the transmitter so long at most, and so far the
/// air time is reckoned ahead (ms).
const MAX_WAIT: u64 = 20_000;

/// Ports on one transmitter: `port port ... [baud]`, by the numbers of their devices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Shared {
    pub(super) ports: Vec<u32>,
    baud: u64,
}

impl Shared {
    /// None: the line is none.
    pub fn parse(line: &str) -> Option<Shared> {
        let mut numbers: Vec<u32> =
            line.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
        // (the numbers of the devices do not go so far)
        let speed = |n: &u32| *n >= 300;
        let baud = numbers.pop_if(|n| speed(n)).map_or(BAUD, u64::from);
        let twice = numbers.iter().enumerate().any(|(i, n)| numbers[..i].contains(n));
        (numbers.len() > 1 && !twice && !numbers.iter().any(speed))
            .then_some(Shared { ports: numbers, baud })
    }
}

/// A transmitter several ports use.
pub(super) struct Transmitter {
    shared: Shared,
    ports: Vec<PortId>,
    /// The port that sends, and until when (ms of [`Time`]).
    owner: Option<(PortId, u64)>,
}

impl Core {
    /// The transmitters of the settings.
    pub(super) fn set_transmitters(&mut self, lines: &[String]) {
        let mut new = Vec::new();
        for shared in lines.iter().filter_map(|l| Shared::parse(l)) {
            let ports: Vec<PortId> = shared
                .ports
                .iter()
                .filter_map(|&n| {
                    let p = self.ports.iter().find(|p| self.device_number(p.no) == n)?;
                    matches!(p.layer, Layer::Frame(_)).then_some(p.no)
                })
                .collect();
            let old = self.transmitters.iter().find(|t| t.shared == shared && t.ports == ports);
            let owner = old.and_then(|t| t.owner);
            new.push(Transmitter { shared, ports, owner });
        }
        self.transmitters = new;
        for p in &mut self.ports {
            let shared = self.transmitters.iter().any(|t| t.ports.contains(&p.no));
            if let (Layer::Frame(f), false) = (&mut p.layer, shared) {
                f.hold(false);
            }
        }
    }

    /// Before the round of port `pi`: whether its transmitter is another's now.
    pub(super) fn before_sending(&mut self, pi: usize) {
        let now = self.time().ms;
        let no = self.ports[pi].no;
        let Core { ports, transmitters, .. } = self;
        let Some(t) = transmitters.iter_mut().find(|t| t.ports.contains(&no)) else { return };
        let layer = |no: PortId| {
            let p = ports.iter().find(|p| p.no == no && p.running);
            p.and_then(|p| match &p.layer {
                Layer::Frame(f) => Some(f),
                _ => None,
            })
        };
        if let Some((owner, until)) = t.owner {
            let waits = layer(owner).is_some_and(|f| f.waits());
            if now >= until + if waits { MAX_WAIT } else { 0 } {
                t.owner = None;
                // the next one that has something, from the last on
                let at = t.ports.iter().position(|p| *p == owner).map_or(0, |i| i + 1);
                let turn = t.ports[at..].iter().chain(&t.ports[..at]);
                let next = turn.copied().find(|&p| layer(p).is_some_and(|f| f.holds()));
                t.owner = next.map(|p| (p, now + 1));
            }
        }
        // with others waiting nobody goes on sending behind what is on its way
        let others = t.ports.iter().any(|&p| p != no && layer(p).is_some_and(|f| f.holds()));
        let held = t.owner.is_some_and(|(owner, until)| owner != no || others && until > now + 1);
        if let Some(f) = ports[pi].frame() {
            f.hold(held);
        }
    }

    /// After the round of port `pi`: what it has sent keeps the transmitter.
    pub(super) fn after_sending(&mut self, pi: usize) {
        let now = self.time().ms;
        let Some(p) = self.ports.get_mut(pi) else { return };
        let no = p.no;
        let sent = p.frame().map_or(0, |f| std::mem::take(&mut f.sent)) as u64;
        let Some(t) = self.transmitters.iter_mut().find(|t| t.ports.contains(&no)) else { return };
        if sent > 0 {
            // (with stuffed bits)
            let air = sent * 8 * 1000 * 17 / 16 / t.shared.baud;
            let from = t.owner.filter(|(o, _)| *o == no).map_or(now + KEYING, |(_, until)| {
                if until > now + 1 { until } else { now + KEYING }
            });
            t.owner = Some((no, (from + air).min(now + MAX_WAIT)));
        }
    }

    /// The time until a port that waits for its transmitter may have it.
    pub(super) fn transmitter_timer(&self, now: Time) -> Option<std::time::Duration> {
        let waits = |t: &Transmitter| {
            self.ports.iter().any(|p| {
                t.ports.contains(&p.no) && matches!(&p.layer, Layer::Frame(f) if f.holds())
            })
        };
        let due = |t: &Transmitter| {
            let (_, until) = t.owner?;
            // (a device that waits for the channel tells when it has sent)
            let ms = until.checked_sub(now.ms).filter(|ms| *ms > 0).unwrap_or(1000);
            Some(std::time::Duration::from_millis(ms))
        };
        self.transmitters.iter().filter(|t| waits(t)).filter_map(due).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        let s = |l| Shared::parse(l);
        assert_eq!(s("1 2"), Some(Shared { ports: vec![1, 2], baud: 1200 }));
        assert_eq!(s(" 3 1 2 9600 "), Some(Shared { ports: vec![3, 1, 2], baud: 9600 }));
        for none in ["", "1", "1 9600", "1 1", "1 x", "9600 1 2"] {
            assert_eq!(s(none), None, "{none}");
        }
    }
}
