//! The port of the node (PaxNet) for the program itself: its operator connects to the node and
//! through it as over a radio port, and what stations connect to over the node under the
//! program's own calls comes in here.
//!
//! A link runs inside the core, from the program to the node, and has a number at each end: the
//! program's is even, the node's the odd one after it. So the events of both ends go the same
//! way, and the core tells the node's as it does on a frame port.

use std::collections::VecDeque;
use std::time::Duration;

use ax25::{Callsign, Digi, PID_TEXT};

use super::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkRef, LinkState, NodeSide, Refusal, Stopped,
    TX_LIMIT, Time,
};
use crate::api::{
    ConnectError, DisconnectReason, LinkFlags, LinkHandle, LinkPhase, LinkStatus, Settings,
};
use crate::port::PortInfo;
use devices::hostmode::RadioId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum State {
    /// The other end has not answered the connect yet.
    Waiting,
    Up,
    /// To end once everything has been delivered.
    Ending,
}

/// One end of a link: what is on its way to it, and the blocks it takes now.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct End {
    queue: VecDeque<(u8, Vec<u8>)>,
    #[serde(with = "node::room")]
    room: usize,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Link {
    /// The number of the program's end; the node's is one more.
    number: u32,
    state: State,
    /// The program's end, the node's.
    ends: [End; 2],
    /// The program's call and the station or node it is connected to.
    me: Callsign,
    peer: Callsign,
    /// The program has saved its connection for the next start.
    #[serde(skip)]
    saved: bool,
}

/// The links across a restart of the program.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeptLinks {
    links: Vec<Link>,
    next: u32,
}

impl KeptLinks {
    pub fn has(&self, link: LinkHandle) -> bool {
        self.links.iter().any(|l| l.number == link.0 & !1)
    }
}

#[derive(Default)]
pub(crate) struct NodeLayer {
    /// The calls of the node, the main one first.
    calls: Vec<Callsign>,
    links: Vec<Link>,
    next: u32,
    events: Vec<LayerEvent>,
}

/// The index of the end in [`Link::ends`].
fn end_of(link: LinkHandle) -> usize {
    (link.0 & 1) as usize
}

fn other(link: LinkHandle) -> LinkHandle {
    LinkHandle(link.0 ^ 1)
}

impl NodeLayer {
    /// The calls of the node.
    pub fn set_calls(&mut self, calls: &[Callsign]) {
        self.calls = calls.to_vec();
    }

    /// The links whose connections the program has saved.
    pub fn kept(&self) -> KeptLinks {
        let links = self.links.iter().filter(|l| l.saved).cloned().collect();
        KeptLinks { links, next: self.next }
    }

    /// Goes on with those; the program's end of each.
    pub fn resume(&mut self, kept: KeptLinks) -> Vec<LinkHandle> {
        (self.links, self.next) = (kept.links, kept.next);
        self.links.iter().map(|l| LinkHandle(l.number)).collect()
    }

    fn find(&mut self, link: LinkHandle) -> Option<&mut Link> {
        self.links.iter_mut().find(|l| l.number == link.0 & !1)
    }

    fn get(&self, link: LinkHandle) -> Option<&Link> {
        self.links.iter().find(|l| l.number == link.0 & !1)
    }

    /// A new link; the number of the program's end.
    fn add(&mut self, me: Callsign, peer: Callsign) -> LinkHandle {
        let number = self.next;
        self.next = self.next.wrapping_add(2);
        let end = || End { queue: VecDeque::new(), room: TX_LIMIT };
        let ends = [end(), end()];
        self.links.push(Link { number, state: State::Waiting, ends, me, peer, saved: false });
        LinkHandle(number)
    }

    /// Whether the program is connected with this call to this station already.
    fn exists(&self, me: Callsign, peer: Callsign) -> bool {
        self.links.iter().any(|l| l.me == me && l.peer == peer)
    }

    /// Takes the link away and tells both ends.
    fn end(&mut self, link: LinkHandle, reason: DisconnectReason) {
        let number = link.0 & !1;
        if let Some(i) = self.links.iter().position(|l| l.number == number) {
            self.links.remove(i);
            for n in [number, number + 1] {
                let link = LinkHandle(n);
                self.events.push(LayerEvent::Disconnected { link, reason, path: None });
            }
        }
    }

    /// Puts data on its way to the other end; false if there is no link that takes any.
    fn put(&mut self, from: LinkHandle, pid: u8, data: Vec<u8>) -> bool {
        match self.find(from).filter(|l| l.state == State::Up) {
            Some(l) => {
                l.ends[end_of(other(from))].queue.push_back((pid, data));
                true
            }
            None => false,
        }
    }

    /// The end `link` takes the connect.
    fn up(&mut self, link: LinkHandle) {
        if let Some(l) = self.find(link).filter(|l| l.state == State::Waiting) {
            l.state = State::Up;
            self.events.push(LayerEvent::Connected { link: other(link) });
        }
    }

    /// Delivers what the ends take now.
    fn deliver(&mut self) {
        let mut ended = Vec::new();
        for l in &mut self.links {
            for (n, e) in l.ends.iter_mut().enumerate() {
                let link = LinkHandle(l.number + n as u32);
                while e.room > 0
                    && let Some((pid, data)) = e.queue.pop_front()
                {
                    e.room -= 1;
                    // the consoles take text only, as on a frame port
                    if n == 1 || pid == PID_TEXT {
                        self.events.push(LayerEvent::Data { link, pid, data });
                    }
                }
            }
            if l.state == State::Ending && l.ends.iter().all(|e| e.queue.is_empty()) {
                ended.push(LinkHandle(l.number));
            }
        }
        for link in ended {
            self.end(link, DisconnectReason::Normal);
        }
    }

    /// The way back to the program as the node wants it: for a connect to `via` digipeaters
    /// behind the node these backwards, then the node.
    fn way_back(&self, via: Vec<Digi>) -> Vec<Digi> {
        let node = self.calls.first().copied();
        // the node itself in front, as over a radio port
        let skip = via.first().is_some_and(|d| self.calls.contains(&d.call));
        let rest = via.into_iter().skip(usize::from(skip)).map(|d| d.call);
        let mut back: Vec<Callsign> = rest.collect();
        back.reverse();
        back.extend(node);
        back.into_iter().map(|call| Digi { call, repeated: true }).collect()
    }
}

impl LinkLayer for NodeLayer {
    fn apply_settings(&mut self, _old: &Settings, _new: &Settings) {}

    fn connect(
        &mut self,
        _radio: Option<RadioId>,
        my_calls: Vec<String>,
        path: &str,
        _now: Time,
    ) -> Result<Connecting, ConnectError> {
        let (to, via) = ax25::parse_path(path).ok_or(ConnectError::Unknown)?;
        for my_call in my_calls {
            let me = Callsign::parse(&my_call).ok_or(ConnectError::Unknown)?;
            if self.exists(me, to) {
                continue;
            }
            let to_node = self.calls.contains(&to);
            let via = if to_node { Vec::new() } else { self.way_back(via) };
            let link = self.add(me, to);
            self.events.push(LayerEvent::NodeIncoming { link: other(link), my: to, peer: me, via });
            return Ok(Connecting::Link { link, my_call });
        }
        Err(ConnectError::NoSsid)
    }

    fn accept(&mut self, link: LinkHandle, _reset: bool) {
        self.up(link);
    }

    fn refuse(&mut self, link: LinkHandle, how: Refusal, _reset: bool, busy: &[u8]) {
        match how {
            Refusal::NoChannel => {
                self.up(link);
                self.put(link, PID_TEXT, busy.to_vec());
                self.disconnect(link, DiscLevel::End);
            }
            Refusal::Busy => self.end(link, DisconnectReason::Busy),
            Refusal::Ignore => self.end(link, DisconnectReason::LinkFailure),
        }
    }

    fn disconnect(&mut self, link: LinkHandle, level: DiscLevel) -> bool {
        match self.find(link) {
            Some(l) if level == DiscLevel::End && l.state != State::Waiting => {
                // what is on its way to the end that asks is not wanted any more
                l.ends[end_of(link)].queue.clear();
                l.state = State::Ending;
            }
            _ => self.end(link, DisconnectReason::Normal),
        }
        true
    }

    fn send_ui(&mut self, _radio: Option<RadioId>, _my_call: &str, _dest: &str, _data: &[u8]) {}

    /// No radio channel: UI frames do not go out here.
    fn ui_radio(&self, _info: Option<&PortInfo>, _id: &str) -> Option<Option<RadioId>> {
        None
    }

    fn set_room(&mut self, link: LinkHandle, room: usize) {
        if let Some(l) = self.find(link) {
            l.ends[end_of(link)].room = room;
        }
    }

    fn send(
        &mut self,
        link: LinkHandle,
        _connected: bool,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<usize> {
        while self.free(link).is_some_and(|(n, _)| n > 0)
            && let Some(d) = queue.pop_front()
        {
            self.put(link, PID_TEXT, d);
        }
        // the status follows after the round
        None
    }

    fn process(&mut self, out: &mut Vec<LayerEvent>) {
        self.deliver();
        out.append(&mut self.events);
    }

    fn has_output(&self) -> bool {
        // the end of the program gets its room anew in every round
        !self.events.is_empty()
            || self.links.iter().any(|l| l.ends.iter().any(|e| e.room > 0 && !e.queue.is_empty()))
    }

    fn link_state(&self, link: LinkHandle) -> Option<LinkState> {
        let l = self.get(link)?;
        Some(LinkState {
            status: LinkStatus {
                flags: LinkFlags { phase: LinkPhase::Normal, busy: false, remote_busy: false },
                unack: l.ends[end_of(other(link))].queue.len(),
                tries: 0,
                frack: None,
                max_frame: None,
            },
            disconnecting: l.state == State::Ending,
        })
    }

    fn next_timer(&self, _now: Time) -> Option<Duration> {
        None
    }

    /// The link stays here until the node is kept ([`NodeLayer::kept`]).
    fn save(
        &mut self,
        link: LinkHandle,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<Option<ax25::LinkSnapshot>> {
        self.find(link).filter(|l| l.state == State::Up)?.saved = true;
        for d in queue.drain(..) {
            self.put(link, PID_TEXT, d);
        }
        Some(None)
    }

    fn stop(&mut self, _send: bool, _keep_links: bool, out: &mut Vec<LayerEvent>) -> Stopped {
        for number in self.links.iter().map(|l| l.number).collect::<Vec<_>>() {
            self.end(LinkHandle(number), DisconnectReason::Normal);
        }
        out.append(&mut self.events);
        Stopped { reason: DisconnectReason::Normal, close: None }
    }
}

impl NodeSide for NodeLayer {
    fn connect_as(
        &mut self,
        _radio: Option<RadioId>,
        my: Callsign,
        peer: Callsign,
        via: Vec<Digi>,
        _now: Time,
    ) -> Result<LinkRef, DisconnectReason> {
        // from here the program is the station connected to
        if self.exists(peer, my) {
            return Err(DisconnectReason::Busy);
        }
        let link = self.add(peer, my);
        // the station first, then its way here, backwards as on a frame port
        let digis: Vec<String> = via.iter().rev().map(|d| d.call.to_string()).collect();
        let path = format!("{my} {}", digis.join(" "));
        self.events.push(LayerEvent::Incoming {
            link,
            my_call: peer.to_string(),
            path: path.trim_end().to_string(),
            connect_text: true,
            reset: false,
            radio: None,
        });
        Ok(LinkRef::Link(other(link)))
    }

    fn free(&self, link: LinkHandle) -> Option<(usize, usize)> {
        let l = self.get(link).filter(|l| l.state == State::Up)?;
        Some((TX_LIMIT.saturating_sub(l.ends[end_of(other(link))].queue.len()), TX_LIMIT))
    }

    fn send_info(&mut self, link: LinkHandle, pid: u8, data: Vec<u8>) {
        self.put(link, pid, data);
    }
}
