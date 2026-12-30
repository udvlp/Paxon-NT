//! What the node (PaxNet) tells a window ([`Command::NodeState`](crate::Command::NodeState)),
//! and what a window may do with its links.

use node::{Net, TrunkState};

use super::Core;
use super::node_ports::place_of;
use crate::api::{
    NodeDestination, NodeLinkState, NodeMailbox, NodeNeighbour, NodeNet, NodeState, NodeVisitor,
};

/// Marks the numbers of NET/ROM's circuits, in place of the bit [`node::CIRCUIT`], which a
/// JavaScript number would not hold.
const CIRCUIT: u64 = 1 << 52;

fn number(link: u64) -> u64 {
    if link & node::CIRCUIT == 0 { link } else { link & !node::CIRCUIT | CIRCUIT }
}

/// The link with the [`number`].
fn link(number: u64) -> u64 {
    if number & CIRCUIT == 0 { number } else { number & !CIRCUIT | node::CIRCUIT }
}

pub(super) fn net(n: Net) -> NodeNet {
    match n {
        Net::FlexNet => NodeNet::FlexNet,
        Net::NetRom => NodeNet::NetRom,
        Net::Inp3 => NodeNet::Inp3,
        Net::Local => NodeNet::Local,
    }
}

impl Core {
    /// What the node knows and who uses it; empty: there is none, or it does not run.
    pub(super) fn node_state(&self) -> NodeState {
        let now = self.clock();
        let node = self.node.as_ref().map(|h| h.node());
        let Some((n, call)) = node.and_then(|n| Some((n, n.config().call()?))) else {
            return NodeState::default();
        };
        let neighbour = |p: node::NodeNeighbour| NodeNeighbour {
            port: place_of(p.port).0.0,
            radio: place_of(p.port).1,
            call: p.call.to_string(),
            net: net(p.net),
            state: match p.state {
                TrunkState::Down => NodeLinkState::Down,
                TrunkState::Connecting => NodeLinkState::Connecting,
                TrunkState::Waiting => NodeLinkState::Waiting,
                TrunkState::Up => NodeLinkState::Up,
            },
            own: p.own,
            other: p.other,
            cost: p.cost,
            destinations: p.destinations,
        };
        let destination = |d: node::NodeDestination| NodeDestination {
            call: d.call.to_string(),
            high: d.high,
            alias: d.alias,
            net: net(d.net),
            cost: d.cost,
            via: d.via.to_string(),
        };
        let visitor = |v: node::NodeVisitor| NodeVisitor {
            link: number(v.link),
            port: v.port.map(|p| place_of(p).0.0),
            radio: v.port.and_then(|p| place_of(p).1),
            call: v.call.to_string(),
            since: v.since,
            to: v.to.unwrap_or_default(),
            up: v.up,
        };
        NodeState {
            call: call.to_string(),
            uptime: n.uptime(now),
            neighbours: n.neighbours().into_iter().map(neighbour).collect(),
            destinations: n.destinations().into_iter().map(destination).collect(),
            visitors: n.visitors(now).into_iter().map(visitor).collect(),
            mailbox: n.mailbox_numbers().map(|m| NodeMailbox {
                messages: m.messages,
                unread: m.unread,
                bytes: m.bytes,
            }),
        }
    }

    /// Ends the visitor or connect through the node with this number ([`crate::NodeVisitor`]).
    pub(super) fn node_disconnect(&mut self, visitor: u64) {
        let now = self.clock();
        if let Some(h) = &mut self.node {
            h.node_mut().disconnect(now, link(visitor));
        }
    }

    /// Sets the link to the neighbour up anew.
    pub(super) fn node_reconnect(&mut self, port: u32, call: &str) {
        let now = self.clock();
        if let (Some(h), Some(call)) = (&mut self.node, ax25::Callsign::parse(call)) {
            h.node_mut().reconnect(now, node::Neighbour { port: node::Port(port), call });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::testing::TestNet;
    use crate::{Command, Event, NoExtensions, PortId, RequestId, Settings};

    /// The answer names the node; without one it has no call.
    #[test]
    fn the_node_tells_its_call() {
        let net = TestNet::new();
        let core = net.core(Settings::default(), Arc::new(NoExtensions));
        let call = || {
            core.send(Command::NodeState { request: RequestId(4) });
            net.settle();
            core.take_events().into_iter().find_map(|e| match e {
                Event::NodeState { request: RequestId(4), state } => Some(state.call),
                _ => None,
            })
        };
        assert_eq!(call().as_deref(), Some(""));
        let settings = config::NodeSettings { call: "DB0ABC".into(), ..Default::default() };
        let device = config::DeviceKind::Node(settings);
        core.send(Command::AddPort { port: PortId(3), device, saved: Vec::new() });
        assert_eq!(call().as_deref(), Some("DB0ABC"));
    }
}
