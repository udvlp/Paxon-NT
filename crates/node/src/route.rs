//! Where a station is reached. So far the node knows only the stations it has heard; the links
//! to other nodes and what these reach come with their protocols.

use ax25::{Callsign, Digi, Frame};

use crate::{Action, Node, Port};

/// The way to a station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Route {
    pub port: Port,
    /// The digipeaters behind the node.
    pub via: Vec<Callsign>,
}

impl Route {
    /// The station next to the node on the way to `to`.
    pub fn hop(&self, to: Callsign) -> Callsign {
        self.via.first().copied().unwrap_or(to)
    }
}

/// A digipeater that is a number names a port, as with FlexNet.
fn port_number(c: &Callsign) -> Option<u32> {
    c.call().parse().ok().filter(|_| c.ssid() == 0)
}

impl Node {
    /// The way to `to` over the digipeaters `via`.
    pub(crate) fn route(&self, to: Callsign, via: &[Callsign]) -> Option<Route> {
        if let Some((n, rest)) = via.split_first().and_then(|(d, r)| Some((port_number(d)?, r))) {
            return Some(Route { port: self.config.by_number(n)?.port, via: rest.to_vec() });
        }
        if via.is_empty() && self.config.own.contains(&to) {
            return Some(Route { port: Port::PROGRAM, via: Vec::new() });
        }
        let next = via.first().copied().unwrap_or(to);
        Some(Route { port: self.port_to(next)?, via: via.to_vec() })
    }

    /// The port of a station next to the node: where it has been heard, else the only one
    /// there is.
    fn port_to(&self, next: Callsign) -> Option<Port> {
        let only = || match &self.config.ports[..] {
            [p] => Some(p.port),
            _ => None,
        };
        self.heard.port_of(next).or_else(only)
    }

    /// Repeats a frame that belongs to no link on the port of the next station, or where it
    /// came from.
    pub(crate) fn repeat(&mut self, port: Port, mut frame: Vec<u8>) {
        let Some(f) = Frame::decode(&frame) else { return };
        // it has been here before
        let ours = |d: &&Digi| d.repeated && self.config.calls.contains(&d.call);
        let blocked = self.config.blocked.iter().any(|r| {
            let here = self.config.port(port).map(|p| p.number);
            r.connects.is_none()
                && r.port.is_none_or(|n| Some(n) == here)
                && crate::config::matches(&r.pattern, f.src.call())
        });
        if f.via.iter().filter(ours).count() > 1 || blocked {
            return;
        }
        let next = f.via.iter().find(|d| !d.repeated).map_or(f.dest, |d| d.call);
        let to = self.heard.port_of(next).unwrap_or(port);
        if to != port {
            // the mark of a DAMA master counts on its own port only
            frame[13] |= 0x20;
        }
        self.actions.push(Action::SendFrame { port: to, frame });
    }
}
