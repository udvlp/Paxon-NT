//! The spectrum of a recording over time.

use serde::{Deserialize, Serialize};

/// Lines of the spectrum of a recording, about ten a second.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waterfall {
    /// The number of the line after the last one here: they are counted from the start of the
    /// device.
    pub next: u64,
    /// The end of a line in Hz; it begins at 0.
    pub top: u16,
    /// The values of a line.
    pub width: u16,
    /// Where the signal of the modem lies, in Hz: its two tones, or the outer ones of several.
    pub marks: Vec<u16>,
    /// The lines one after the other, the oldest first, in steps of half a dB: 255 is the end of
    /// the sound card's range.
    #[serde(with = "serde_bytes")]
    pub lines: Vec<u8>,
}

impl Waterfall {
    /// How many lines are here.
    pub fn len(&self) -> usize {
        self.lines.len() / usize::from(self.width.max(1))
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Takes the lines that follow; of all of them the last `keep` stay. Those of a device
    /// started anew, or of another width, take the place of the ones here.
    pub fn add(&mut self, new: Waterfall, keep: usize) {
        let same = (self.top, self.width) == (new.top, new.width) && self.marks == new.marks;
        if same && self.next + new.len() as u64 == new.next {
            self.lines.extend_from_slice(&new.lines);
            self.next = new.next;
        } else {
            *self = new;
        }
        let extra = self.len().saturating_sub(keep);
        self.lines.drain(..extra * usize::from(self.width));
    }

    /// The lines from number `from` on; all of them if they are counted anew since.
    pub fn since(&self, from: u64) -> Waterfall {
        let new = match self.next.checked_sub(from) {
            Some(n) => usize::try_from(n).unwrap_or(usize::MAX).min(self.len()),
            None => self.len(),
        };
        let lines = self.lines[(self.len() - new) * usize::from(self.width)..].to_vec();
        Waterfall { lines, marks: self.marks.clone(), ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(next: u64, lines: &[u8]) -> Waterfall {
        let lines = lines.iter().flat_map(|&v| [v, v]).collect();
        Waterfall { next, top: 3000, width: 2, marks: vec![1290, 1710], lines }
    }

    #[test]
    fn lines_are_added_and_asked_for() {
        let mut w = Waterfall::default();
        assert!(w.is_empty());
        assert_eq!(w.since(7), w);
        w.add(lines(2, &[1, 2]), 4);
        w.add(lines(5, &[3, 4, 5]), 4);
        assert_eq!(w, lines(5, &[2, 3, 4, 5]));
        assert_eq!(w.since(3), lines(5, &[4, 5]));
        assert_eq!(w.since(0), w, "no more than there are");
        assert_eq!(w.since(5), lines(5, &[]));
        assert_eq!(w.since(6), w, "counted anew");
        // nothing new, a gap, a device started anew, another width
        w.add(lines(5, &[]), 4);
        assert_eq!(w.len(), 4);
        w.add(lines(9, &[9]), 4);
        assert_eq!(w, lines(9, &[9]));
        w.add(lines(1, &[1]), 4);
        assert_eq!(w, lines(1, &[1]));
        w.add(Waterfall { width: 4, ..lines(3, &[1, 2]) }, 4);
        assert_eq!(w.len(), 1);
    }
}
