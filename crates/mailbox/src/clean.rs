//! Tidying up: once a day what has been erased, and what has lived for long enough, goes for good.
//! Only then the messages get other numbers, so it waits until nobody is in the mailbox.

use crate::{Clock, DAY, Mailbox, State, Task};

/// Somebody is here: it is looked again so many seconds later.
const AGAIN: i64 = 60;

impl Mailbox {
    /// Tidies up if it is time to; when to look again (seconds since 1970).
    pub fn tidy(&mut self, now: Clock) -> Option<i64> {
        if self.state != State::Loaded || !self.config.on {
            return None;
        }
        let ahead = now.offset - i64::from(self.config.hour) * 3600;
        let day = now.unix.saturating_add(ahead).div_euclid(DAY);
        // (after a start at once: the program may have rested at that hour)
        if self.cleaned != Some(day) {
            if !self.sessions.is_empty() || !self.storing.is_empty() {
                return Some(now.unix.saturating_add(AGAIN));
            }
            self.cleaned = Some(day);
            self.clean(now);
        }
        Some((day + 1) * DAY - ahead)
    }

    fn clean(&mut self, now: Clock) {
        let gone = self.heads.values().filter(|h| {
            // (what has been read lives on from then on)
            let personal = self.config.board(&h.to).is_none();
            let end = h.end(self.days(h), h.read.filter(|_| personal));
            h.erased.is_some() || end.is_some_and(|e| e <= now.unix)
        });
        let gone: Vec<(u32, String)> = gone.map(|h| (h.id, h.to.clone())).collect();
        for (id, to) in &gone {
            self.heads.remove(id);
            if let Some(place) = self.places.get_mut(to) {
                place.remove(id);
            }
        }
        self.places.retain(|_, ids| !ids.is_empty());
        if !gone.is_empty() {
            // (first: the numbers of messages that are gone are not given again)
            self.keep_users();
            self.tasks.push(Task::Remove(gone));
        }
    }
}
