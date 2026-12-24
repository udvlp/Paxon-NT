//! PaxNet, the node (digipeater) of the core, as it names itself to other stations: takes connects to its own calls and through them, on every
//! frame port. No I/O, no clock and no UI: the core hands it what happened on its links as
//! [`Input`]s with the time and does what it asks for in [`Action`]s.
//!
//! A connect through the node becomes two links, each acknowledged on its own: the near one to
//! the caller, under the call of the destination, and the far one to the destination, under the
//! call of the caller. The caller gets its answer only when the destination has given one, so an
//! incoming link waits for [`Action::Accept`] or [`Action::Refuse`] as long as that takes.
//!
//! So far the node is empty: it refuses every connect, and repeats what it is to repeat on the
//! port it came from, as the digipeater of the engine does.

use ax25::{Callsign, Digi, Frame, Reason};

/// A frame port, by the number the core gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Port(pub u32);

/// A link of the node on any port ([`Node::new_link`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(u64);

/// The settings of the node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The calls of the node, each with its SSID.
    pub calls: Vec<Callsign>,
}

/// What happened, from the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A station (`peer`) connects to the node or, with a call as `my` that is not the node's,
    /// to another station through it. `via`: the way back to `peer`, as
    /// [`EventKind::NodeIncoming`](ax25::EventKind::NodeIncoming) has it. Answer with
    /// [`Action::Accept`] or [`Action::Refuse`].
    Incoming { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// A link of [`Action::Connect`] is up.
    Up { link: LinkId },
    /// The link has ended, or could not be set up: its number means nothing any more.
    Down { link: LinkId, reason: Reason },
    /// The link has been set up again (SABM on the link): data may have been lost.
    Reset { link: LinkId },
    /// An I frame.
    Data { link: LinkId, pid: u8, data: Vec<u8> },
    /// The link takes this many I frames now; told when it changes, first when the link is up.
    Room { link: LinkId, frames: usize },
    /// A frame received on the port, whatever it is.
    Heard { port: Port, frame: Frame },
    /// A frame that names the node as the next digipeater and belongs to none of its links:
    /// as received (without FCS), marked as repeated by the node.
    Digipeat { port: Port, frame: Vec<u8> },
}

/// What the core is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sets up a link (`link`: a new one, [`Node::new_link`]) under the call `my`, which may be
    /// another station's; the digipeaters of `via` up to the node are marked as repeated.
    /// [`Input::Up`] or [`Input::Down`] follows.
    Connect { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// Takes an incoming link: the caller gets its UA.
    Accept { link: LinkId },
    /// Turns an incoming link away (DM); its number means nothing any more.
    Refuse { link: LinkId },
    /// One I frame; 256 bytes at most. Text (PID 0xF0) may arrive in shorter frames.
    Send { link: LinkId, pid: u8, data: Vec<u8> },
    /// The I frames the node takes from the link at a time; 0: the station gets an RNR once it
    /// has sent more. Until told the core gives a link the room of a channel.
    SetRoom { link: LinkId, frames: usize },
    /// Ends the link, `after_data`: when everything has been sent. [`Input::Down`] follows; an
    /// incoming link not accepted yet is refused.
    Disconnect { link: LinkId, after_data: bool },
    /// Sends a frame without a link (without FCS): UI, or one to repeat.
    SendFrame { port: Port, frame: Vec<u8> },
}

/// The node.
#[derive(Debug, Default)]
pub struct Node {
    config: Config,
    links: u64,
    actions: Vec<Action>,
}

impl Node {
    pub fn new(config: Config) -> Node {
        Node { config, ..Node::default() }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    /// The number for a new link: of the core for an incoming one, of the node for its own.
    pub fn new_link(&mut self) -> LinkId {
        self.links += 1;
        LinkId(self.links)
    }

    /// Takes what happened at `now_ms` (a clock that only goes forward).
    pub fn input(&mut self, _now_ms: u64, input: Input) {
        match input {
            Input::Incoming { link, .. } => self.actions.push(Action::Refuse { link }),
            Input::Digipeat { port, frame } => self.actions.push(Action::SendFrame { port, frame }),
            Input::Up { .. }
            | Input::Down { .. }
            | Input::Reset { .. }
            | Input::Data { .. }
            | Input::Room { .. }
            | Input::Heard { .. } => {}
        }
    }

    /// Does what is due at `now_ms`. Returns when it wants to be called again at the latest.
    pub fn poll(&mut self, _now_ms: u64) -> Option<u64> {
        None
    }

    /// What the core is to do, in order.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(s: &str) -> Callsign {
        Callsign::parse(s).unwrap()
    }

    #[test]
    fn the_empty_node_refuses_and_repeats() {
        let calls = vec![call("DB0NOD")];
        let mut n = Node::new(Config { calls: calls.clone() });
        assert_eq!(n.config().calls, calls);
        let (a, b) = (n.new_link(), n.new_link());
        assert_ne!(a, b);
        let port = Port(3);
        let (my, peer) = (calls[0], call("DG1FAZ"));
        n.input(0, Input::Incoming { link: a, port, my, peer, via: Vec::new() });
        n.input(0, Input::Digipeat { port, frame: vec![1, 2] });
        n.input(0, Input::Down { link: a, reason: Reason::Normal });
        let refuse = Action::Refuse { link: a };
        assert_eq!(n.take_actions(), [refuse, Action::SendFrame { port, frame: vec![1, 2] }]);
        assert!(n.take_actions().is_empty());
        assert_eq!(n.poll(1), None);
    }
}
