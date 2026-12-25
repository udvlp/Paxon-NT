//! The beacon ([`Command::Beacon`](crate::Command::Beacon)): a text as UI frame, once or again
//! and again. It is not kept anywhere: a core that starts anew never sends by itself.

use std::time::{Duration, Instant};

use super::Core;
use crate::api::{
    BEACON_MAX_MINUTES, BEACON_MAX_TEXT, BEACON_MIN_MINUTES, Beacon, BeaconState, Event,
};
use crate::say::Say;
use crate::text;

/// A beacon that repeats.
pub(super) struct Running {
    beacon: Beacon,
    /// When it goes out next.
    next: Instant,
    /// It is due, but its radio channel is not ready: it goes out once that is.
    waiting: bool,
    sent: u32,
}

impl Core {
    /// Starts a beacon or sends one once, in place of the one running; None ends that one.
    pub(super) fn set_beacon(&mut self, beacon: Option<Beacon>) {
        let Some(mut b) = beacon else { return self.end_beacon() };
        let wrong = if ax25::parse_path(&b.destination).is_none() {
            Some(Say::NoUiDestination)
        } else if ax25::Callsign::parse(&b.my_call).is_none() {
            Some(Say::NoUiMyCall)
        } else {
            None
        };
        if let Some(m) = wrong {
            self.events.push(Event::Message { text: self.ext.say(&m) });
            return;
        }
        if b.minutes == 0 {
            if self.send_beacon(&b) {
                self.end_beacon();
            } else {
                let text = self.no_ui_port(&b.radio);
                self.events.push(Event::Message { text });
            }
            return;
        }
        b.minutes = b.minutes.clamp(BEACON_MIN_MINUTES, BEACON_MAX_MINUTES);
        self.beacon = Some(Running { beacon: b, next: self.now.at, waiting: false, sent: 0 });
        self.run_beacon();
    }

    fn end_beacon(&mut self) {
        if self.beacon.take().is_some() {
            self.events.push(Event::Beacon { state: None });
        }
    }

    /// Sends the beacon if it is due.
    pub(super) fn run_beacon(&mut self) {
        let Some(mut r) = self.beacon.take_if(|r| r.next <= self.now.at) else { return };
        if self.send_beacon(&r.beacon) {
            r.sent += 1;
            r.waiting = false;
            r.next = self.now.at + Duration::from_secs(60 * u64::from(r.beacon.minutes));
        } else if std::mem::replace(&mut r.waiting, true) {
            // told already
            self.beacon = Some(r);
            return;
        }
        self.beacon = Some(r);
        self.events.push(Event::Beacon { state: self.beacon_state() });
    }

    /// The beacon that repeats, for the clients.
    pub(super) fn beacon_state(&self) -> Option<BeaconState> {
        let r = self.beacon.as_ref()?;
        let next = r.next.saturating_duration_since(self.now.at).as_secs_f64().ceil() as u32;
        Some(BeaconState { beacon: r.beacon.clone(), next, waiting: r.waiting, sent: r.sent })
    }

    /// When the beacon needs a round; one that waits for its channel is looked at in every
    /// round.
    pub(super) fn beacon_timer(&self) -> Option<Instant> {
        self.beacon.as_ref().filter(|r| !r.waiting).map(|r| r.next)
    }

    /// Sends it now; false if its radio channel is not ready.
    fn send_beacon(&mut self, b: &Beacon) -> bool {
        let Some((pi, radio)) = self.radio_target(&b.radio) else { return false };
        let mut data = text::encode(&b.text);
        data.truncate(BEACON_MAX_TEXT);
        self.ports[pi].layer().send_ui(radio, &b.my_call, &b.destination, &data);
        true
    }
}
