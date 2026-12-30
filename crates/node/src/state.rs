//! What the node tells the program's window about itself.

use ax25::Callsign;

use crate::flexnet::{self, PeerKind, PeerState};
use crate::netrom::LinkState;
use crate::{Clock, LinkId, Neighbour, Node, Port, Role};

/// What a neighbour or a destination belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    FlexNet,
    NetRom,
    Inp3,
    Local,
}

/// The state of a link between nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrunkState {
    Down,
    Connecting,
    /// Up, but the other side has not said what it is to.
    Waiting,
    Up,
}

/// A neighbour; times in 100 ms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeNeighbour {
    pub port: Port,
    pub call: Callsign,
    pub net: Net,
    pub state: TrunkState,
    /// The time to it as measured here and there.
    pub own: Option<u32>,
    pub other: Option<u32>,
    pub cost: Option<u32>,
    pub destinations: u32,
}

/// What can be reached over the neighbours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeDestination {
    pub call: Callsign,
    /// The highest SSID.
    pub high: u8,
    /// NET/ROM only.
    pub alias: String,
    pub net: Net,
    /// In 100 ms; NET/ROM: the quality.
    pub cost: u32,
    pub via: Callsign,
}

/// Somebody at the prompt or passing through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeVisitor {
    pub link: u64,
    /// None: over NET/ROM, or the program's operator.
    pub port: Option<Port>,
    pub call: Callsign,
    /// Seconds.
    pub since: u64,
    /// The station of a connect onwards, with the port.
    pub to: Option<String>,
    /// Whether that has answered.
    pub up: bool,
}

impl Node {
    /// The seconds the node runs.
    pub fn uptime(&self, now: Clock) -> u64 {
        now.ms.saturating_sub(self.start.unwrap_or(now.ms)) / 1000
    }

    pub fn neighbours(&self) -> Vec<NodeNeighbour> {
        let mut all: Vec<NodeNeighbour> = Vec::new();
        let seen = self.flexnet.peers().map(|p| (self.seen(&p), p));
        all.extend(seen.map(|((state, own), p)| NodeNeighbour {
            port: p.neighbour.port,
            call: p.neighbour.call,
            net: match p.kind {
                PeerKind::FlexNet => Net::FlexNet,
                PeerKind::Local { .. } => Net::Local,
            },
            state: match state {
                PeerState::Down => TrunkState::Down,
                PeerState::Connecting => TrunkState::Connecting,
                PeerState::Waiting => TrunkState::Waiting,
                PeerState::Up => TrunkState::Up,
            },
            own,
            other: p.other,
            cost: p.cost,
            destinations: p.destinations as u32,
        }));
        all.extend(self.netrom.neighbours().map(|p| NodeNeighbour {
            port: p.neighbour.port,
            call: p.neighbour.call,
            net: if p.inp3 { Net::Inp3 } else { Net::NetRom },
            state: match p.state {
                LinkState::Down => TrunkState::Down,
                LinkState::Connecting => TrunkState::Connecting,
                LinkState::Waiting => TrunkState::Waiting,
                LinkState::Up => TrunkState::Up,
            },
            own: p.own,
            other: p.other,
            cost: Some(p.time.unwrap_or(u32::from(p.quality))),
            destinations: p.nodes as u32,
        }));
        all.sort_by_key(|n| self.config.place(Neighbour { port: n.port, call: n.call }));
        all
    }

    pub fn destinations(&self) -> Vec<NodeDestination> {
        let flexnet = self.flexnet.destinations().map(|d: flexnet::Destination| NodeDestination {
            call: d.call,
            high: d.high,
            alias: String::new(),
            net: Net::FlexNet,
            cost: d.cost,
            via: d.via.call,
        });
        let netrom = self.netrom.nodes().map(|n| NodeDestination {
            call: n.call,
            high: n.call.ssid(),
            alias: n.alias.clone(),
            net: if n.time.is_some() { Net::Inp3 } else { Net::NetRom },
            cost: n.time.unwrap_or(u32::from(n.quality)),
            via: n.via.call,
        });
        flexnet.chain(netrom).collect()
    }

    pub fn visitors(&self, now: Clock) -> Vec<NodeVisitor> {
        let shown = self.links.iter().filter(|(_, l)| l.role.is_incoming());
        shown
            .map(|(&id, l)| {
                let to = l.partner.and_then(|p| self.links.get(&p));
                NodeVisitor {
                    link: id.0,
                    port: self.config.port(l.port).map(|p| p.port),
                    call: l.peer,
                    since: now.ms.saturating_sub(l.since) / 1000,
                    to: match self.convers_channel(id) {
                        Some(c) => Some(format!("CONVERS {c}")),
                        None if self.is_in_mailbox(l) => Some("MAIL".into()),
                        None => to.map(|p| format!("{}:{}", self.port_label(p.port), p.peer)),
                    },
                    up: to.is_none_or(|p| p.up),
                }
            })
            .collect()
    }

    /// Ends the connection of a visitor or one passing through ([`NodeVisitor::link`]). False:
    /// there is none.
    pub fn disconnect(&mut self, now: Clock, link: u64) -> bool {
        self.begin(now);
        let id = LinkId(link);
        let there = self.links.get(&id).is_some_and(|l| l.role.is_incoming());
        if there {
            self.end(id, false);
        }
        self.settle(now);
        there
    }

    /// Sets up the link to a neighbour anew. False: there is none.
    pub fn reconnect(&mut self, now: Clock, n: Neighbour) -> bool {
        self.begin(now);
        let done = self.renew(now, n);
        self.settle(now);
        done
    }

    pub(crate) fn renew(&mut self, now: Clock, n: Neighbour) -> bool {
        if !self.is_neighbour(n) {
            return false;
        }
        if self.close_trunk(n, false) {
            self.renewed.insert(n);
        } else {
            self.open_trunk(now, n);
        }
        true
    }

    /// The number a link has for the sysop: circuits of NET/ROM begin with an N.
    pub(crate) fn label(link: LinkId) -> String {
        match link.0 & CIRCUIT {
            0 => link.0.to_string(),
            _ => format!("N{}", link.0 & !CIRCUIT),
        }
    }

    pub(crate) fn by_label(&self, label: &str) -> Option<LinkId> {
        let id = match label.strip_prefix(['N', 'n']) {
            Some(n) => n.parse::<u64>().ok()? | CIRCUIT,
            None => label.parse().ok()?,
        };
        let link = self.links.get(&LinkId(id)).filter(|l| !matches!(l.role, Role::Gone));
        link.map(|_| LinkId(id))
    }

    pub(crate) fn is_in_mailbox(&self, l: &crate::Link) -> bool {
        matches!(&l.role, Role::Session(s) if s.mail)
    }

    /// Whether a visitor sees everything: the program's operator, and who knows the password.
    pub(crate) fn is_sysop(&self, link: LinkId) -> bool {
        self.links.get(&link).is_some_and(|l| {
            l.port == Port::PROGRAM || matches!(&l.role, Role::Session(s) if s.sysop)
        })
    }
}

/// The bit of the numbers of circuits, which NET/ROM gives.
pub const CIRCUIT: u64 = 1 << 63;
