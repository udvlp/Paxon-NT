//! The speeds of the connections: what each station heard has asked for, and what it is told.

use super::packet::{is_unnumbered, stations};
use super::{Speed, Speeds};

/// So many connections are remembered.
const KEPT: usize = 64;

/// A connection, or another way of frames between two stations.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Link {
    /// The stations as in their frames to us: from, to.
    from: [u8; 7],
    to: [u8; 7],
    speeds: Speeds,
    /// We have sent since the station was heard last.
    unanswered: bool,
}

/// The connections heard, the last one heard at the end.
#[derive(Debug, Clone, Default)]
pub(crate) struct Links {
    links: Vec<Link>,
}

impl Links {
    /// A frame came in a packet with these speeds.
    pub(crate) fn heard(&mut self, frame: &[u8], speeds: Speeds) {
        let Some((to, from)) = stations(frame) else { return };
        self.links.retain(|l| (l.from, l.to) != (from, to));
        if self.links.len() == KEPT {
            self.links.remove(0);
        }
        self.links.push(Link { from, to, speeds, unanswered: false });
    }

    /// The link on which `frame` goes out.
    fn of(&self, frame: &[u8]) -> Option<&Link> {
        let (to, from) = stations(frame)?;
        self.links.iter().find(|l| (l.from, l.to) == (to, from))
    }

    /// The speed for a frame, and the one its receiver is told to send with. Where nothing is
    /// known, and after a transmission without an answer, the slow one.
    pub(super) fn speeds(&self, frame: &[u8]) -> (Speed, Speed) {
        match self.of(frame) {
            Some(l) if l.unanswered => (Speed::R300, l.speeds.advised),
            Some(l) => (l.speeds.wanted, l.speeds.advised),
            None => (Speed::R300, Speed::R300),
        }
    }

    /// The frames of a transmission have gone out.
    pub(crate) fn sent(&mut self, frames: &[Vec<u8>]) {
        for f in frames.iter().filter(|f| !is_unnumbered(f)) {
            let Some((to, from)) = stations(f) else { continue };
            for l in self.links.iter_mut().filter(|l| (l.from, l.to) == (to, from)) {
                l.unanswered = true;
            }
        }
    }
}
