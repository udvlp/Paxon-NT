//! What waits for a free channel in the devices whose channel access Paxon does itself (the
//! soundmodem, AATiS, 6PACK, TNC7multi, PR430).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// A UI frame (a beacon, APRS, a list of nodes) that has waited so long for the channel is not
/// sent any more: what it tells is out of date, and after a long blockage the old ones would
/// only hold up the frames of the links, which layer 2 repeats and which stay.
pub(crate) const MAX_UI_AGE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
struct Waiting {
    /// What is given to the TNC or modem: the frame, or the frame coded for the line.
    data: Vec<u8>,
    /// When it is out of date; None: never.
    until: Option<Instant>,
}

impl AsRef<[u8]> for Waiting {
    fn as_ref(&self) -> &[u8] {
        &self.data
    }
}

/// The frames that wait, the oldest first.
#[derive(Debug, Clone, Default)]
pub(crate) struct Queue {
    list: VecDeque<Waiting>,
}

impl Queue {
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.list.clear();
    }

    /// The frames that wait.
    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    /// Their bytes.
    pub(crate) fn bytes(&self) -> usize {
        self.list.iter().map(|w| w.data.len()).sum()
    }

    /// `frame` waits from `now` on, `coded` for the line.
    pub(crate) fn push_coded(&mut self, frame: &[u8], coded: Vec<u8>, now: Instant) {
        let until = ax25::is_ui(frame).then(|| now + MAX_UI_AGE);
        self.list.push_back(Waiting { data: coded, until });
    }

    /// `frames` wait from `now` on; those out of date by them go ([`ax25::drop_outdated`]).
    pub(crate) fn extend(&mut self, frames: &[Vec<u8>], now: Instant) {
        for f in frames {
            self.push_coded(f, f.clone(), now);
        }
        ax25::drop_outdated(&mut self.list);
    }

    /// Drops the oldest frames until the others have `max` bytes at most; the last one stays.
    pub(crate) fn limit(&mut self, max: usize) {
        let mut bytes = self.bytes();
        while bytes > max && self.list.len() > 1 {
            bytes -= self.list.pop_front().map_or(0, |w| w.data.len());
        }
    }

    /// Drops the UI frames that have waited longer than [`MAX_UI_AGE`]; how many.
    pub(crate) fn drop_expired(&mut self, now: Instant) -> usize {
        let before = self.list.len();
        self.list.retain(|w| w.until.is_none_or(|t| now < t));
        before - self.list.len()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &[u8]> {
        self.list.iter().map(|w| w.data.as_slice())
    }

    pub(crate) fn drain(&mut self) -> impl Iterator<Item = Vec<u8>> + '_ {
        self.list.drain(..).map(|w| w.data)
    }
}

/// The note for the debug log about `count` frames dropped by [`Queue::drop_expired`].
pub(crate) fn expired_note(device: &str, count: usize) -> String {
    let age = MAX_UI_AGE.as_secs();
    format!("{device}: {count} UI-Frames verworfen, der Kanal war {age} s nicht frei")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// DG1FAZ to TEST with the control field `control`.
    pub(crate) fn frame(control: u8, text: &str) -> Vec<u8> {
        let mut f = Vec::new();
        for (call, last) in [("TEST", 0), ("DG1FAZ", 1)] {
            f.extend(format!("{call:<6}").bytes().map(|c| c << 1));
            f.push(0x60 | last);
        }
        f.extend([control, 0xF0]);
        f.extend(text.bytes());
        f
    }

    #[test]
    fn only_ui_frames_get_out_of_date() {
        let t0 = Instant::now();
        let at = |s| t0 + Duration::from_secs(s);
        let (ui, late, i) = (frame(0x03, "old"), frame(0x13, "new"), frame(0x00, "link"));
        let mut q = Queue::default();
        q.extend(&[ui.clone(), i.clone()], t0);
        q.extend(std::slice::from_ref(&late), at(30));
        assert_eq!(q.drop_expired(at(59)), 0);
        assert_eq!(q.drop_expired(at(60)), 1);
        assert_eq!(q.iter().collect::<Vec<_>>(), [&i[..], &late[..]]);
        assert_eq!(q.drop_expired(at(3600)), 1);
        assert_eq!(q.drain().collect::<Vec<_>>(), [i]);
    }

    #[test]
    fn the_oldest_make_room() {
        let mut q = Queue::default();
        for n in 1..=3u8 {
            q.push_coded(&[], vec![n; 10], Instant::now());
        }
        q.limit(25);
        assert_eq!((q.len(), q.bytes()), (2, 20));
        q.limit(1);
        assert_eq!(q.drain().collect::<Vec<_>>(), [vec![3; 10]]);
    }
}
