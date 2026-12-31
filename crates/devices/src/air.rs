//! The transceiver that several soundmodems share: 1200 and 9600 baud at the same time, each a
//! device with its own settings and layer 2. While one of them hears a station the channel is
//! busy for all, and only one sends at a time; the others hear nothing meanwhile, as if they
//! sent themselves (half duplex).
//!
//! Two modems are on one transceiver when they hear the same channel of the same sound card,
//! play on the same one, or key the same line ([`Place::shares`]). On the left and the right
//! channel, each with its own PTT, they are on two and do not mind each other.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use soundcard::Side;

use crate::ptt::{PttKind, PttParams};

/// Where a modem hears, plays and keys.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Place {
    pub input: (String, Side),
    /// On all channels without a side.
    pub output: (String, Option<Side>),
    pub ptt: PttParams,
}

impl Place {
    /// Whether the modems are on one transceiver.
    fn shares(&self, other: &Place) -> bool {
        let hears = self.input == other.input;
        let (a, b) = (&self.output, &other.output);
        let plays = a.0 == b.0 && (a.1.is_none() || b.1.is_none() || a.1 == b.1);
        let (p, q) = (&self.ptt, &other.ptt);
        let line = p.kind != PttKind::Cm108 || p.gpio == q.gpio;
        let same_port = p.port.eq_ignore_ascii_case(&q.port);
        hears || plays || (p.kind != PttKind::None && p.kind == q.kind && same_port && line)
    }
}

/// A modem as the others see it.
struct Station {
    id: u64,
    place: Place,
    /// It hears another station.
    dcd: bool,
    /// Until when its own transmission is on the air.
    until: Option<Instant>,
}

/// The modems that can share a transceiver, all of the program ([`Air::join`]).
#[derive(Default)]
pub(crate) struct Stations {
    list: Vec<Station>,
    next: u64,
}

pub(crate) type Shared = Arc<Mutex<Stations>>;

static ALL: std::sync::LazyLock<Shared> = std::sync::LazyLock::new(Shared::default);

/// The place of a modem among the others; dropped, it is not there any more.
pub(crate) struct Air {
    stations: Shared,
    id: u64,
}

impl Air {
    pub(crate) fn join(place: Place) -> Air {
        Air::join_in(&ALL, place)
    }

    /// Among the modems of `stations` (tests).
    pub(crate) fn join_in(stations: &Shared, mut place: Place) -> Air {
        place.ptt.port = crate::line::resolved(&place.ptt.port);
        let mut s = lock(stations);
        s.next += 1;
        let id = s.next;
        s.list.push(Station { id, place, dcd: false, until: None });
        Air { stations: Arc::clone(stations), id }
    }

    /// The names of the devices it has open: another modem may have the system's default device
    /// by its name.
    pub(crate) fn set_devices(&self, input: &str, output: &str) {
        if let Some(s) = lock(&self.stations).list.iter_mut().find(|s| s.id == self.id) {
            s.place.input.0 = input.to_string();
            s.place.output.0 = output.to_string();
        }
    }

    /// This modem hears another station, or no longer.
    pub(crate) fn set_dcd(&self, on: bool) {
        if let Some(s) = lock(&self.stations).list.iter_mut().find(|s| s.id == self.id) {
            s.dcd = on;
        }
    }

    /// Another modem on the transceiver hears a station.
    pub(crate) fn others_hear(&self) -> bool {
        lock(&self.stations).others(self.id).any(|s| s.dcd)
    }

    /// Until when another modem on the transceiver sends; None: none does.
    pub(crate) fn others_send(&self, now: Instant) -> Option<Instant> {
        lock(&self.stations).others_send(self.id, now)
    }

    /// This modem sends until `until`; false: another one on the transceiver sends, it was
    /// faster.
    pub(crate) fn send(&self, now: Instant, until: Instant) -> bool {
        let mut s = lock(&self.stations);
        if s.others_send(self.id, now).is_some() {
            return false;
        }
        if let Some(s) = s.list.iter_mut().find(|s| s.id == self.id) {
            s.until = Some(until);
        }
        true
    }
}

impl Drop for Air {
    fn drop(&mut self) {
        lock(&self.stations).list.retain(|s| s.id != self.id);
    }
}

impl Stations {
    /// The other modems on the transceiver of the modem `id`.
    fn others(&self, id: u64) -> impl Iterator<Item = &Station> {
        let own = self.list.iter().find(|s| s.id == id).map(|s| &s.place);
        self.list.iter().filter(move |s| s.id != id && own.is_some_and(|o| o.shares(&s.place)))
    }

    fn others_send(&self, id: u64, now: Instant) -> Option<Instant> {
        self.others(id).filter_map(|s| s.until).filter(|&t| now < t).max()
    }
}

fn lock(stations: &Shared) -> MutexGuard<'_, Stations> {
    stations.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two modems are on one transceiver by the channel they hear, the one they play on or the
    /// line they key.
    #[test]
    fn who_shares_a_transceiver() {
        let place = |input, output, kind, port: &str, gpio| Place {
            input: ("USB".to_string(), input),
            output: ("USB".to_string(), output),
            ptt: PttParams { kind, port: port.into(), gpio, ..PttParams::default() },
        };
        let (left, right) = (Side::Left, Side::Right);
        let vox = PttKind::None;
        let a = place(left, Some(left), PttKind::Rts, "COM3", 3);
        // two transceivers, on both lines of one port, or without a PTT
        assert!(!a.shares(&place(right, Some(right), PttKind::Dtr, "COM3", 3)));
        assert!(!a.shares(&place(right, Some(right), vox, "", 3)));
        let v = place(left, Some(left), vox, "", 3);
        assert!(!v.shares(&place(right, Some(right), vox, "", 3)));
        // the same
        assert!(a.shares(&place(left, Some(right), vox, "", 3)));
        assert!(a.shares(&place(right, None, vox, "", 3)));
        assert!(a.shares(&place(right, Some(right), PttKind::Rts, "com3", 4)));
        // two pins of one chip
        let c = place(left, Some(left), PttKind::Cm108, "", 3);
        assert!(!c.shares(&place(right, Some(right), PttKind::Cm108, "", 4)));
        assert!(c.shares(&place(right, Some(right), PttKind::Cm108, "", 3)));
        // the default device, once it is open, and the same one by its name
        let stations = Shared::default();
        let mut default = v.clone();
        (default.input.0, default.output.0) = (String::new(), String::new());
        let (one, two) = (Air::join_in(&stations, default), Air::join_in(&stations, v));
        two.set_dcd(true);
        assert!(!one.others_hear());
        one.set_devices("USB", "USB");
        assert!(one.others_hear());
        // two cards
        let mut other = a.clone();
        (other.input.0, other.output.0, other.ptt.port) = ("B".into(), "B".into(), "COM4".into());
        assert!(!a.shares(&other));
    }
}
