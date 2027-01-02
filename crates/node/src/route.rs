//! Where a station is reached: what FlexNet knows goes first, then the port of a digipeater that
//! is a number, NET/ROM (its nodes only, by call or alias) and at last the stations heard.

use ax25::{Callsign, Digi, Frame};

use crate::flexnet::PeerKind;
use crate::{Action, Clock, Neighbour, Node, Port};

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
    /// The way FlexNet knows to `next`: the port, and the stations between here and there.
    fn flexnet_way(&self, next: Callsign) -> Option<(Port, Vec<Callsign>)> {
        let (n, _) = self.flexnet.route(next)?;
        let mut way = self.way_to(n).to_vec();
        // a station the neighbour stands for is its business; its other SSIDs are the neighbour
        // itself ((X)NET sends a connect back whose path has it twice), and so is a Local
        let itself = |(kind, high): (PeerKind, u8)| {
            let range = n.call.ssid()..=high;
            matches!(kind, PeerKind::Local { .. })
                || next.call() == n.call.call() && range.contains(&next.ssid())
        };
        if n.call != next && !self.flexnet.peer(n).is_some_and(itself) {
            way.push(n.call);
        }
        Some((n.port, way))
    }

    /// The way to a neighbour of the settings (not Local, which FlexNet knows).
    fn neighbour_way(&self, next: Callsign) -> Option<(Port, Vec<Callsign>)> {
        let l = self.config.links.iter().find(|l| l.call == next)?;
        Some((self.config.by_number(l.port)?.port, l.via.clone()))
    }

    /// The way FlexNet knows to `next`, else that of the neighbours of the settings: the port,
    /// and the stations between here and there.
    pub(crate) fn way_known(&self, next: Callsign) -> Option<(Port, Vec<Callsign>)> {
        self.flexnet_way(next).or_else(|| self.neighbour_way(next))
    }

    /// The way to a station behind one of the node's own calls.
    pub(crate) fn station_way(&self, to: Callsign) -> Option<Route> {
        let l = self.config.station(to)?;
        Some(Route { port: self.config.by_number(l.port)?.port, via: l.via.clone() })
    }

    /// The way to `to` over the digipeaters `via`.
    pub(crate) fn route(&self, to: Callsign, via: &[Callsign]) -> Option<Route> {
        // the node again under another of its calls (PaxNet 4.0.4051 put its main one in front)
        let own = via.iter().take_while(|c| self.config.calls.contains(c)).count();
        let via = &via[own..];
        if let Some((n, rest)) = via.split_first().and_then(|(d, r)| Some((port_number(d)?, r))) {
            return Some(Route { port: self.config.by_number(n)?.port, via: rest.to_vec() });
        }
        if via.is_empty() && self.config.own.contains(&to) {
            return Some(Route { port: Port::PROGRAM, via: Vec::new() });
        }
        if via.is_empty() && self.config.station(to).is_some() {
            return self.station_way(to);
        }
        let next = via.first().copied().unwrap_or(to);
        // (a NET/ROM neighbour over NET/ROM, too: LinBPQ takes nothing over AXUDP from
        // stations that are not in its list)
        let netrom = || via.is_empty() && self.netrom.route(to).is_some();
        let way = match self.flexnet_way(next) {
            None if netrom() => {
                return Some(Route { port: Port::NETROM, via: Vec::new() });
            }
            way => way.or_else(|| self.neighbour_way(next)),
        };
        if let Some((port, mut way)) = way {
            way.extend(via);
            return Some(Route { port, via: way });
        }
        Some(Route { port: self.port_to(next)?, via: via.to_vec() })
    }

    /// The node an alias stands for, if it is one and not also the call of a station there is
    /// a way to: everybody chooses the own alias.
    pub(crate) fn alias(&self, word: &str) -> Option<Callsign> {
        let node = self.netrom.by_alias(&word.to_ascii_uppercase())?;
        let known = |c: Callsign| {
            self.config.own.contains(&c)
                || self.flexnet_way(c).is_some()
                || self.neighbour_way(c).is_some()
                || self.netrom.route(c).is_some()
                || self.heard.port_of(c).is_some()
        };
        (!Callsign::parse(word).is_some_and(known)).then_some(node)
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
    /// came from; a number as the next digipeater names the port and leaves the path, as in a
    /// connect. A search for a station nobody knows goes out on every port with users.
    pub(crate) fn repeat(&mut self, now: Clock, port: Port, mut frame: Vec<u8>) {
        let Some(mut f) = Frame::decode(&frame) else { return };
        // it has been here before
        let ours = |d: &&Digi| d.repeated && self.config.calls.contains(&d.call);
        let mut way: Vec<Callsign> =
            f.via.iter().take_while(|d| d.repeated).map(|d| d.call).collect();
        // (the last one is this node)
        way.pop();
        let open = self.config.port(port).is_some_and(|p| p.users);
        let sender = way.last().copied().unwrap_or(f.src);
        if f.via.iter().filter(ours).count() > 1
            || self.is_locked(port, sender)
            || self.is_blocked(port, f.src)
            || !open && !self.is_brought(port, f.src, &way)
        {
            return;
        }
        let ahead = f.via.iter().position(|d| !d.repeated);
        let next = ahead.map_or(f.dest, |i| f.via[i].call);
        let number = ahead.and_then(|i| Some((i, port_number(&next)?)));
        let station = || self.station_way(next).map(|r| (r.port, r.via));
        let way = if number.is_some() { None } else { station().or_else(|| self.way_known(next)) };
        let to = match (number, way) {
            (Some((i, n)), _) => {
                let Some(p) = self.config.by_number(n) else { return };
                f.via.remove(i);
                frame = f.encode();
                p.port
            }
            (None, Some((to, way))) => {
                let from = f.via.iter().rev().filter(|d| d.repeated).nth(1);
                let from = Neighbour { port, call: from.map_or(f.src, |d| d.call) };
                let hop = way.first().copied().unwrap_or(next);
                if (Neighbour { port: to, call: hop }) == from {
                    return;
                }
                if !way.is_empty() {
                    if f.via.len() + way.len() > ax25::MAX_DIGIS {
                        return;
                    }
                    // the stations in between go in front of the next digipeater
                    let at = f.via.iter().rposition(|d| d.repeated).map_or(0, |i| i + 1);
                    let digi = |call| Digi { call, repeated: false };
                    f.via.splice(at..at, way.into_iter().map(digi));
                    frame = f.encode();
                }
                to
            }
            (None, None) => match self.heard.port_of(next) {
                None if Node::is_search(&f) => return self.search_on(now, port, &f, &frame),
                to => to.unwrap_or(port),
            },
        };
        let hop = Frame::decode(&frame)
            .map(|f| f.via.iter().find(|d| !d.repeated).map_or(f.dest, |d| d.call));
        if self.config.is_access(to) || hop.is_none_or(|h| self.is_locked(to, h)) {
            return;
        }
        if to != port {
            // the mark of a DAMA master counts on its own port only
            frame[13] |= 0x20;
        }
        self.actions.push(Action::SendFrame { port: to, frame });
    }
}
