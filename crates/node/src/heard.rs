//! The stations heard on the ports: for the command MHEARD, and to find the port on which a
//! station is reached.

use ax25::{Callsign, Frame, FrameKind};

use crate::{Clock, Port};

/// The stations kept at most.
const LIMIT: usize = 500;

/// A station on a port.
#[derive(Clone, Debug)]
pub(crate) struct Heard {
    pub call: Callsign,
    pub port: Port,
    /// The digipeater it came over last; None: heard itself.
    pub via: Option<Callsign>,
    pub last: Clock,
    pub frames: u32,
    pub bytes: u64,
}

/// The stations heard, the last one first.
#[derive(Debug, Default)]
pub(crate) struct HeardList(Vec<Heard>);

/// The length of a frame on the air without FCS.
pub(crate) fn length(f: &Frame) -> usize {
    let pid = matches!(f.kind(), FrameKind::I | FrameKind::UI);
    15 + 7 * f.via.len() + usize::from(pid) + f.info.len()
}

impl HeardList {
    /// Takes a received frame: its source, and the digipeater that has sent it.
    pub fn take(&mut self, port: Port, f: &Frame, now: Clock) {
        let digi = f.via.iter().rfind(|d| d.repeated).map(|d| d.call);
        if let Some(digi) = digi {
            self.put(port, digi, None, length(f), now);
        }
        self.put(port, f.src, digi, length(f), now);
    }

    fn put(&mut self, port: Port, call: Callsign, via: Option<Callsign>, len: usize, now: Clock) {
        if !call.is_valid() {
            return;
        }
        let old = self.0.iter().position(|h| h.call == call && h.port == port);
        let mut h = match old {
            Some(i) => self.0.remove(i),
            None => Heard { call, port, via, last: now, frames: 0, bytes: 0 },
        };
        h.via = via;
        h.last = now;
        h.frames = h.frames.saturating_add(1);
        h.bytes += len as u64;
        self.0.insert(0, h);
        self.0.truncate(LIMIT);
    }

    /// The port `call` has been heard on last, itself and not over a digipeater; with none of
    /// this SSID one of another.
    pub fn port_of(&self, call: Callsign) -> Option<Port> {
        let direct = || self.0.iter().filter(|h| h.via.is_none());
        let exact = direct().find(|h| h.call == call);
        exact.or_else(|| direct().find(|h| h.call.call() == call.call())).map(|h| h.port)
    }

    /// The last one first.
    pub fn iter(&self) -> impl Iterator<Item = &Heard> {
        self.0.iter()
    }

    /// Forgets the stations on ports for which `keep` is false.
    pub fn retain(&mut self, keep: impl Fn(Port) -> bool) {
        self.0.retain(|h| keep(h.port));
    }
}
