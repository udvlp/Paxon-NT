//! The connections of the programs at the AGWPE server ([`super::programs`]): links under the
//! calls the programs name, on frame ports in the engine of the core (as those of the node:
//! every PID, no own call needed), on link ports in the device. They are none of the
//! connections of Paxon: they take no channel and show nowhere but in the monitor. Their events
//! branch off ([`Core::program_link_event`]) before the node and the connections see them.
//!
//! A program gets the connects to the calls it has registered, as far as they are neither
//! Paxon's own nor PaxNet's; the first program with a call has it.

use std::collections::VecDeque;

use ax25::{Callsign, Digi, PID_TEXT};
use devices::agwpe::server::{self as agwpe, End, LinkName};

use super::programs::Radio;
use super::{Core, Layer, RX_LIMIT};
use crate::api::{DisconnectReason, LinkHandle};
use crate::ids::PortId;
use crate::link::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkRef, NodeSide, Refusal, own_calls,
};

/// Frames waiting for a connection from which on nothing more is read from its program.
const MAX_WAITING: usize = if cfg!(test) { 20 } else { 1000 };
/// Calls a program can register.
const MAX_CALLS: usize = 32;

/// A connection of a program.
pub(super) struct ProgramLink {
    pub(super) program: u64,
    /// As the program names it.
    name: LinkName,
    port: PortId,
    link: LinkRef,
    /// The PID of data the program names none for.
    pid: u8,
    /// The other station has called.
    incoming: bool,
    up: bool,
    ending: Ending,
    /// What the program has sent and layer 2 has not taken yet.
    queue: VecDeque<(u8, Vec<u8>)>,
    /// The frames in the device not yet acknowledged; a frame port has them in its engine.
    unack: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    No,
    /// Once everything has gone.
    AfterData,
    /// Layer 2 has been told.
    Told,
}

impl ProgramLink {
    /// "DL1ABC-7 > DB0ABC", the station that has called first.
    pub(super) fn text(&self) -> String {
        let (my, peer) = (self.name.my, self.name.peer);
        if self.incoming { format!("{peer} > {my}") } else { format!("{my} > {peer}") }
    }

    fn is(&self, program: u64, name: &LinkName) -> bool {
        self.program == program && self.name == *name
    }
}

fn end(reason: DisconnectReason) -> End {
    match reason {
        DisconnectReason::LinkFailure => End::NoAnswer,
        _ => End::Normal,
    }
}

impl Core {
    // -----------------------------------------------------------------------------------------
    // What the programs ask for

    /// The program `number` wants the connects to `call`; false: another one has it.
    pub(super) fn register_call(&mut self, number: u64, call: Callsign) -> bool {
        if self.program_with(&call).is_some_and(|p| p != number) {
            return false;
        }
        let programs = &mut self.programs.agwpe.programs;
        let Some(p) = programs.iter_mut().find(|p| p.number == number) else { return false };
        if !p.calls.contains(&call) {
            if p.calls.len() == MAX_CALLS || !call.is_valid() {
                return false;
            }
            p.calls.push(call);
        }
        true
    }

    /// The program that has registered `call`.
    fn program_with(&self, call: &Callsign) -> Option<u64> {
        let programs = &self.programs.agwpe.programs;
        programs.iter().find(|p| p.calls.contains(call)).map(|p| p.number)
    }

    pub(super) fn program_connect(
        &mut self,
        program: u64,
        radio: Option<Radio>,
        name: LinkName,
        via: Vec<Digi>,
        pid: u8,
    ) {
        let started = radio.ok_or(End::NoAnswer).and_then(|r| {
            let port = self.ports[r.at].no;
            self.start_program_link(&r, &name, via, pid).map(|link| (port, link))
        });
        match started {
            Ok((port, link)) => {
                let pid = if pid == 0 { PID_TEXT } else { pid };
                self.add_program_link(program, name, port, link, pid, false);
            }
            Err(e) => self.tell_program(program, agwpe::disconnected(&name, e)),
        }
    }

    fn start_program_link(
        &mut self,
        radio: &Radio,
        name: &LinkName,
        via: Vec<Digi>,
        pid: u8,
    ) -> Result<LinkRef, End> {
        let now = self.time();
        let p = &mut self.ports[radio.at];
        if !p.running {
            return Err(End::NoAnswer);
        }
        match &mut p.layer {
            Layer::Frame(f) => {
                let link = f.connect_as(name.my, name.peer, via);
                link.map(LinkRef::Link).map_err(end)
            }
            // (a device knows text only)
            Layer::Device(_) if !matches!(pid, 0 | PID_TEXT) => Err(End::NoAnswer),
            Layer::Device(_) => {
                let calls = std::iter::once(name.peer).chain(via.iter().map(|d| d.call));
                let path: Vec<String> = calls.map(|c| c.to_string()).collect();
                let my = vec![name.my.to_string()];
                match p.layer().connect(radio.radio, my, &path.join(" "), now) {
                    Ok(Connecting::Link { link, .. }) => Ok(LinkRef::Link(link)),
                    Ok(Connecting::Pending { request }) => Ok(LinkRef::Pending(request)),
                    Err(_) => Err(End::NoAnswer),
                }
            }
            Layer::Node(_) => Err(End::NoAnswer),
        }
    }

    fn add_program_link(
        &mut self,
        program: u64,
        name: LinkName,
        port: PortId,
        link: LinkRef,
        pid: u8,
        incoming: bool,
    ) {
        self.programs.links.push(ProgramLink {
            program,
            name,
            port,
            link,
            pid,
            incoming,
            up: incoming,
            ending: Ending::No,
            queue: VecDeque::new(),
            unack: 0,
        });
    }

    /// Data for a connection; without one it is dropped.
    pub(super) fn program_link_data(
        &mut self,
        program: u64,
        name: &LinkName,
        pid: u8,
        data: Vec<u8>,
    ) {
        let Some(l) = self.programs.links.iter_mut().find(|l| l.is(program, name)) else { return };
        if l.ending == Ending::No {
            let pid = if pid == 0 { l.pid } else { pid };
            l.queue.extend(data.chunks(ax25::MAX_INFO).map(|d| (pid, d.to_vec())));
        }
    }

    /// The program ends a connection: once its data has gone, at once if asked again.
    pub(super) fn program_disconnect(&mut self, program: u64, name: LinkName) {
        let Some(i) = self.programs.links.iter().position(|l| l.is(program, &name)) else {
            // (it may wait for the end of one that has gone meanwhile)
            return self.tell_program(program, agwpe::disconnected(&name, End::Normal));
        };
        let l = &mut self.programs.links[i];
        if l.up && l.ending == Ending::No {
            l.ending = Ending::AfterData;
        } else if !self.end_link(i) {
            self.programs.links.remove(i);
            self.tell_program(program, agwpe::disconnected(&name, End::Normal));
        }
    }

    /// Ends link `i` at once. Returns whether its end is reported; false: it is gone.
    fn end_link(&mut self, i: usize) -> bool {
        let Core { ports, programs, .. } = self;
        let l = &mut programs.links[i];
        l.ending = Ending::Told;
        l.queue.clear();
        let Some(p) = ports.iter_mut().find(|p| p.no == l.port && p.running) else { return false };
        match l.link {
            LinkRef::Link(link) => p.layer().disconnect(link, DiscLevel::Cancel),
            LinkRef::Pending(request) => {
                p.layer().cancel_connect(request);
                false
            }
        }
    }

    /// The frames of link `l` not yet sent or not yet acknowledged.
    fn waiting_of(&self, l: &ProgramLink) -> usize {
        let layer = self.port_index(l.port).map(|i| self.ports[i].layer.get_ref());
        let state = layer.zip(l.link.link()).and_then(|(p, link)| p.link_state(link));
        l.queue.len() + state.map_or(l.unack, |s| s.status.unack)
    }

    /// The frames waiting for a connection of the program; `name` may name the calls in either
    /// order.
    pub(super) fn waiting_for(&self, program: u64, name: &LinkName) -> u32 {
        let turned = LinkName { port: name.port, my: name.peer, peer: name.my };
        let mut links = self.programs.links.iter();
        let l = links.find(|l| l.is(program, name) || l.is(program, &turned));
        l.map_or(0, |l| self.waiting_of(l) as u32)
    }

    /// The frames waiting on a radio port, those of Paxon's connections included.
    pub(super) fn waiting_on(&self, radio: &Radio) -> u32 {
        let port = self.ports[radio.at].no;
        let own = self.conns.iter().filter(|c| c.port == port).map(|c| c.unack);
        let links = self.programs.links.iter().filter(|l| l.port == port);
        (own.sum::<usize>() + links.map(|l| self.waiting_of(l)).sum::<usize>()) as u32
    }

    /// The connections on a radio port.
    pub(super) fn links_on(&self, radio: &Radio) -> u8 {
        let port = self.ports[radio.at].no;
        let own = self.conns.iter().filter(|c| c.port == port).count();
        let links = self.programs.links.iter().filter(|l| l.port == port).count();
        (own + links).try_into().unwrap_or(u8::MAX)
    }

    /// Whether more can be read from the program: not while too much waits for a connection.
    pub(super) fn takes_more(&self, program: u64) -> bool {
        let mut links = self.programs.links.iter().filter(|l| l.program == program);
        links.all(|l| self.waiting_of(l) < MAX_WAITING)
    }

    // -----------------------------------------------------------------------------------------
    // The ports

    /// Ends the links whose program has gone.
    pub(super) fn end_orphans(&mut self) {
        let mut i = 0;
        while let Some(l) = self.programs.links.get(i) {
            let number = l.program;
            if self.programs.agwpe.programs.iter().any(|p| p.number == number) {
                i += 1;
            } else {
                // (what the layer still reports of it is nobody's)
                self.end_link(i);
                self.programs.links.remove(i);
            }
        }
    }

    /// Ends all links: Paxon ends.
    pub(super) fn end_program_links(&mut self) {
        for i in 0..self.programs.links.len() {
            self.end_link(i);
        }
        self.programs.links.clear();
    }

    /// The links on port `port` have gone without an event.
    pub(super) fn program_port_gone(&mut self, port: PortId) {
        while let Some(i) = self.programs.links.iter().position(|l| l.port == port) {
            self.program_link_gone(i, End::NoAnswer);
        }
    }

    fn program_link_gone(&mut self, i: usize, end: End) {
        let l = self.programs.links.remove(i);
        self.tell_program(l.program, agwpe::disconnected(&l.name, end));
    }

    /// The ports learn what the programs want of them: the connects to their calls, and of a
    /// device the frames for its monitor, whatever the window's shows.
    pub(super) fn sync_program_sides(&mut self) {
        let none =
            self.programs.kiss.programs.is_empty() && self.programs.agwpe.programs.is_empty();
        if none && !self.programs.sided {
            return;
        }
        self.programs.sided = !none;
        let kiss = self.program_radios(&self.programs.kiss.settings.radio);
        let agwpe = self.program_radios(&self.programs.agwpe.settings.radio);
        let has = |radios: &[Radio], i| radios.iter().any(|r| r.at == i);
        let programs = &self.programs.agwpe.programs;
        let calls: Vec<Callsign> = programs.iter().flat_map(|p| p.calls.clone()).collect();
        let (some, frames) =
            (!self.programs.kiss.programs.is_empty(), programs.iter().any(|p| p.wants_frames()));
        let own = own_calls(&self.settings.my_calls);
        let node = self.node.as_ref().map(|h| h.node().config().calls.clone()).unwrap_or_default();
        let Core { ports, settings, .. } = self;
        for (i, p) in ports.iter_mut().enumerate().filter(|(_, p)| p.running) {
            let offered = has(&agwpe, i);
            let mut calls = if offered { calls.clone() } else { Vec::new() };
            calls.retain(|c| !node.contains(c) && !own.contains(&c.to_string()));
            match &mut p.layer {
                Layer::Frame(f) => {
                    if f.is_node_only() {
                        calls.clear();
                    }
                    if f.engine.guest_calls() != calls {
                        f.engine.set_guest_calls(&calls);
                    }
                }
                Layer::Device(d) => {
                    let watched = some && has(&kiss, i) || frames && offered;
                    d.serve_programs(&calls, watched, settings);
                }
                Layer::Node(_) => {}
            }
        }
    }

    /// In a round of port `pi`: the data of the links on it goes to layer 2, and they get as
    /// much room as their programs have.
    pub(super) fn program_links_round(&mut self, pi: usize) {
        let mut gone = Vec::new();
        let Core { ports, programs, .. } = self;
        let p = &mut ports[pi];
        let no = p.no;
        for l in programs.links.iter_mut().filter(|l| l.port == no) {
            let LinkRef::Link(link) = l.link else { continue };
            let program = programs.agwpe.programs.iter().find(|p| p.number == l.program);
            let waiting = program.map_or(0, |p| p.waiting(RX_LIMIT));
            p.layer().set_room(link, RX_LIMIT.saturating_sub(waiting));
            if !l.up {
                continue;
            }
            let done = match &mut p.layer {
                Layer::Frame(f) => {
                    let max = f.max_info(link).max(1);
                    for (pid, data) in l.queue.drain(..) {
                        data.chunks(max).for_each(|d| f.send_info(link, pid, d.to_vec()));
                    }
                    // (the engine ends the link after the data itself)
                    true
                }
                layer => {
                    while let Some((pid, data)) = l.queue.pop_front() {
                        // (a device sends text only)
                        if pid != PID_TEXT {
                            continue;
                        }
                        let mut one = VecDeque::from([data]);
                        match layer.get().send(link, true, &mut one) {
                            Some(unack) => l.unack = unack,
                            None => {
                                one.pop_front()
                                    .into_iter()
                                    .for_each(|d| l.queue.push_front((pid, d)));
                                break;
                            }
                        }
                    }
                    l.queue.is_empty() && l.unack == 0
                }
            };
            if done && l.ending == Ending::AfterData {
                l.ending = Ending::Told;
                if !p.layer().disconnect(link, DiscLevel::End) {
                    gone.push(LinkRef::Link(link));
                }
            }
        }
        for link in gone {
            // (a program that is put out meanwhile has taken its links along)
            let mut links = self.programs.links.iter();
            if let Some(i) = links.position(|l| l.port == no && l.link == link) {
                self.program_link_gone(i, End::Normal);
            }
        }
    }

    /// Takes the events of port `pi` that are about links of programs; the others come back.
    pub(super) fn program_link_event(&mut self, pi: usize, e: LayerEvent) -> Option<LayerEvent> {
        let port = self.ports[pi].no;
        let at = |link: &LinkHandle| {
            let links = &self.programs.links;
            links.iter().position(|l| l.port == port && l.link.link() == Some(*link))
        };
        match e {
            LayerEvent::NodeIncoming { link, my, peer, ref via } => {
                // (through the node: not to a call here)
                let through = via.iter().any(|d| d.repeated);
                let of_node = |p: &mut super::PortEntry| {
                    p.frame().is_none_or(|f| f.engine.node_calls().contains(&my))
                };
                if through || of_node(&mut self.ports[pi]) {
                    return Some(e);
                }
                self.program_called(pi, link, my, Some(peer));
            }
            LayerEvent::Incoming { link, ref my_call, ref path, reset, .. } => {
                if let Some(i) = at(&link) {
                    if reset {
                        self.program_link_reset(pi, i);
                        return None;
                    }
                    // the link that had this number is gone
                    self.program_link_gone(i, End::Normal);
                }
                let my = Callsign::parse(my_call).filter(|c| self.program_with(c).is_some());
                let own = || own_calls(&self.settings.my_calls);
                let Some(my) = my.filter(|c| !own().contains(&c.to_string())) else {
                    return Some(e);
                };
                let peer = path.split_whitespace().next().and_then(Callsign::parse);
                self.program_called(pi, link, my, peer);
            }
            LayerEvent::ConnectResult { request, ref result } => {
                let pending = LinkRef::Pending(request);
                let mut links = self.programs.links.iter();
                let Some(i) = links.position(|l| l.port == port && l.link == pending) else {
                    return Some(e);
                };
                match result {
                    Ok((link, _)) => self.programs.links[i].link = LinkRef::Link(*link),
                    Err(_) => self.program_link_gone(i, End::NoAnswer),
                }
            }
            LayerEvent::Connected { ref link } => {
                let Some(i) = at(link) else { return Some(e) };
                let l = &mut self.programs.links[i];
                if !std::mem::replace(&mut l.up, true) {
                    let (program, text) = (l.program, agwpe::connected(&l.name, false));
                    self.tell_program(program, text);
                }
            }
            LayerEvent::Disconnected { ref link, reason, .. } => {
                let Some(i) = at(link) else { return Some(e) };
                self.program_link_gone(i, end(reason));
            }
            LayerEvent::Data { ref link, pid, ref data } => {
                let Some(i) = at(link) else { return Some(e) };
                let l = &self.programs.links[i];
                let (program, data) = (l.program, agwpe::data(&l.name, pid, data));
                self.tell_program(program, data);
            }
            LayerEvent::Status { ref link, state } => {
                let Some(i) = at(link) else { return Some(e) };
                self.programs.links[i].unack = state.status.unack;
            }
            // (what comes of a frame reject follows)
            LayerEvent::FrameReject { ref link, .. } | LayerEvent::ReceiveIdle { ref link } => {
                if at(link).is_none() {
                    return Some(e);
                }
            }
            e => return Some(e),
        }
        None
    }

    /// A station connects to `my`, the call of a program.
    fn program_called(
        &mut self,
        pi: usize,
        link: LinkHandle,
        my: Callsign,
        peer: Option<Callsign>,
    ) {
        let radios = self.program_radios(&self.programs.agwpe.settings.radio);
        // (a device does not say on which of its radio ports)
        let number = radios.iter().position(|r| r.at == pi).and_then(|n| u8::try_from(n).ok());
        let program = self.program_with(&my).filter(|_| !self.quit);
        let port = self.ports[pi].no;
        let layer = self.ports[pi].layer();
        let (Some(program), Some(number), Some(peer)) = (program, number, peer) else {
            return layer.refuse(link, Refusal::Busy, false, &[]);
        };
        layer.accept(link, false);
        let name = LinkName { port: number, my, peer };
        self.tell_program(program, agwpe::connected(&name, true));
        self.add_program_link(program, name, port, LinkRef::Link(link), PID_TEXT, true);
    }

    /// The other station has set up link `i` again. For a program that was called that is a
    /// new connection; one that has called itself gets the end of it: the other station knows
    /// nothing any more of what they were at.
    fn program_link_reset(&mut self, pi: usize, i: usize) {
        let l = &mut self.programs.links[i];
        if l.incoming && l.ending == Ending::No {
            l.queue.clear();
            let program = l.program;
            let mut told = agwpe::disconnected(&l.name, End::Normal);
            told.extend(agwpe::connected(&l.name, true));
            return self.tell_program(program, told);
        }
        if let LinkRef::Link(link) = l.link {
            self.ports[pi].layer().disconnect(link, DiscLevel::Cancel);
        }
        self.program_link_gone(i, End::Normal);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::net::TcpStream;
    use std::sync::mpsc::{Receiver, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use devices::agwpe::HEADER_LEN;
    use devices::hostmode::{
        LinkCommand, LinkDevice, LinkEvent, LinkSink, MonitorFrame, RadioId, RadioPort,
    };

    use super::super::programs::tests::{
        Two, frames, free_port, position, read_from, send, server, states, two, wait,
    };
    use crate::api::{Command, LinkParams, MyCall, Settings};
    use crate::ids::PortId;
    use crate::testing::{TestCore, TestNet};

    /// A message of a program, or to one: port, kind, PID, calls, data.
    type Message = (u8, u8, u8, String, String, Vec<u8>);

    fn message(port: u8, kind: u8, pid: u8, from: &str, to: &str, data: &[u8]) -> Vec<u8> {
        let mut m = devices::agwpe::encode(port, kind, data);
        m[6] = pid;
        m[8..8 + from.len()].copy_from_slice(from.as_bytes());
        m[18..18 + to.len()].copy_from_slice(to.as_bytes());
        m
    }

    fn write(mut s: &TcpStream, port: u8, kind: u8, from: &str, to: &str, data: &[u8]) {
        s.write_all(&message(port, kind, 0, from, to, data)).unwrap();
    }

    fn read(net: &TestNet, s: &TcpStream) -> Message {
        let h = read_from(net, s, HEADER_LEN);
        let len = u32::from_le_bytes(h[28..32].try_into().unwrap()) as usize;
        let call = |at: usize| {
            let c: Vec<u8> = h[at..at + 10].iter().copied().take_while(|b| *b != 0).collect();
            String::from_utf8(c).unwrap()
        };
        (h[0], h[4], h[6], call(8), call(18), read_from(net, s, len))
    }

    fn text(m: &Message) -> (char, String) {
        let end = |s: String| s.trim_end_matches(['\r', '\0']).to_string();
        (m.1.into(), end(String::from_utf8_lossy(&m.5).into_owned()))
    }

    /// A program at the AGWPE server of `core`.
    fn program(t: &Two, core: &TestCore) -> (TcpStream, u32) {
        let port = free_port();
        let agwpe = server(port);
        core.with_core(|c| c.set_programs(config::Programs { agwpe, ..Default::default() }));
        (attach(&t.net, core, port), port)
    }

    /// Connects one more program.
    fn attach(net: &TestNet, core: &TestCore, port: u32) -> TcpStream {
        let before = states(core).1.programs.len();
        let s = TcpStream::connect(("127.0.0.1", port as u16)).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
        wait(net, || states(core).1.programs.len() > before);
        s
    }

    fn register(net: &TestNet, s: &TcpStream, call: &str) -> bool {
        write(s, 0, b'X', call, "", &[]);
        let m = read(net, s);
        assert_eq!((m.1, m.3.as_str()), (b'X', call));
        m.5 == [1]
    }

    /// Two programs on two cores: one calls the other, both send, one ends it after its data.
    #[test]
    fn programs_connect_with_each_other() {
        let t = two();
        let ((a, _), (b, _)) = (program(&t, &t.here), program(&t, &t.there));
        assert!(register(&t.net, &a, "DL1ONE") && register(&t.net, &b, "DL1TWO-5"));
        write(&a, 1, b'C', "DL1ONE", "DL1TWO-5", &[]);
        let m = read(&t.net, &b);
        assert_eq!((m.0, m.3.as_str(), m.4.as_str()), (1, "DL1ONE", "DL1TWO-5"));
        assert_eq!(text(&m), ('C', "*** CONNECTED To Station DL1ONE".into()));
        let m = read(&t.net, &a);
        assert_eq!((m.0, m.3.as_str(), m.4.as_str()), (1, "DL1TWO-5", "DL1ONE"));
        assert_eq!(text(&m), ('C', "*** CONNECTED With DL1TWO-5".into()));
        // the core has no connection of its own by that, and tells whose it is
        let s = states(&t.here).1;
        assert_eq!(s.programs[0].links, ["DL1ONE > DL1TWO-5"]);
        assert_eq!(states(&t.there).1.programs[0].links, ["DL1ONE > DL1TWO-5"]);
        assert!(t.here.with_core(|c| c.conns.is_empty()));
        // data of any length and PID, in order
        let long: Vec<u8> = (0..5000u32).map(|n| n as u8).collect();
        write(&b, 1, b'D', "DL1TWO-5", "DL1ONE", &long);
        let mut got = Vec::new();
        while got.len() < long.len() {
            let m = read(&t.net, &a);
            assert_eq!((m.1, m.2), (b'D', 0xF0));
            got.extend(m.5);
        }
        assert_eq!(got, long);
        (&a).write_all(&message(1, b'D', 0xCF, "DL1ONE", "DL1TWO-5", b"net")).unwrap();
        let m = read(&t.net, &b);
        assert_eq!((m.1, m.2, &m.5[..]), (b'D', 0xCF, &b"net"[..]));
        // nothing waits any more
        t.net.advance(Duration::from_secs(20));
        write(&a, 1, b'Y', "DL1ONE", "DL1TWO-5", &[]);
        assert_eq!(read(&t.net, &a).5, [0; 4]);
        // the end after the data
        write(&a, 1, b'D', "DL1ONE", "DL1TWO-5", b"bye");
        write(&a, 1, b'd', "DL1ONE", "DL1TWO-5", &[]);
        assert_eq!(text(&read(&t.net, &b)), ('D', "bye".into()));
        assert_eq!(text(&read(&t.net, &b)), ('d', "*** DISCONNECTED From Station DL1ONE".into()));
        let m = read(&t.net, &a);
        assert_eq!(text(&m), ('d', "*** DISCONNECTED From Station DL1TWO-5".into()));
        assert!(states(&t.here).1.programs[0].links.is_empty());
    }

    /// A call belongs to the first program that has registered it; those of Paxon stay Paxon's.
    #[test]
    fn calls_of_programs() {
        let t = two();
        let settings =
            Settings { my_calls: vec![MyCall::new("DL1OWN", &[0])], ..Settings::default() };
        t.there.send(Command::Settings { settings });
        let (a, _) = program(&t, &t.here);
        let (b, port) = program(&t, &t.there);
        let c = attach(&t.net, &t.there, port);
        assert!(register(&t.net, &b, "DL1TWO") && !register(&t.net, &c, "DL1TWO"));
        assert!(register(&t.net, &b, "DL1TWO"), "its own once more");
        assert!(register(&t.net, &b, "DL1OWN"));
        write(&a, 0, b'C', "DL1ONE", "DL1OWN", &[]);
        assert_eq!(read(&t.net, &a).1, b'C');
        assert_eq!(t.there.with_core(|c| c.conns.len()), 1, "Paxon's own connection");
        // nobody has this call any more: no answer
        write(&b, 0, b'x', "DL1TWO", "", &[]);
        // (over two sockets: which of the messages comes first is open)
        while !register(&t.net, &c, "DL1TWO") {}
        write(&a, 0, b'C', "DL1ONE", "DL1TWO", &[]);
        assert_eq!(text(&read(&t.net, &c)).0, 'C');
        // (after what Paxon has greeted with)
        while read(&t.net, &a).1 != b'C' {}
        // the program with the connection goes: the other station is told
        drop(c);
        let end = "*** DISCONNECTED From Station DL1TWO".to_string();
        assert_eq!(text(&read(&t.net, &a)), ('d', end));
    }

    /// A connect nobody answers, one on a port that is not there, one given up, and a port that
    /// goes with a connection on it.
    #[test]
    fn connects_that_fail() {
        let t = two();
        let (a, _) = program(&t, &t.here);
        write(&a, 7, b'C', "DL1ONE", "DL1TWO", &[]);
        let no = |call: &str| ('d', format!("*** DISCONNECTED RETRYOUT With {call}"));
        assert_eq!(text(&read(&t.net, &a)), no("DL1TWO"));
        write(&a, 0, b'C', "DL1ONE", "DL1TWO", &[]);
        t.net.advance(Duration::from_secs(600));
        assert_eq!(text(&read(&t.net, &a)), no("DL1TWO"));
        write(&a, 0, b'C', "DL1ONE", "DL1TWO", &[]);
        write(&a, 0, b'd', "DL1ONE", "DL1TWO", &[]);
        assert_eq!(read(&t.net, &a).1, b'd');
        write(&a, 0, b'C', "DL1ONE", "DL1TWO", &[]);
        wait(&t.net, || !states(&t.here).1.programs[0].links.is_empty());
        t.here.send(Command::RemovePort { port: PortId(1) });
        assert_eq!(read(&t.net, &a).1, b'd');
    }

    /// The stations heard, and the connections of a radio port.
    #[test]
    fn what_a_program_can_ask() {
        let t = two();
        send(&t.there, 2, &position("DL1ABC"));
        t.net.settle();
        let (a, _) = program(&t, &t.here);
        write(&a, 1, b'H', "", "", &[]);
        let all: Vec<Message> = (0..20).map(|_| read(&t.net, &a)).collect();
        assert!(all[0].5.starts_with(b"DL1ABC ") && all[1].5.starts_with(b" 00:00:00"));
        write(&a, 1, b'g', "", "", &[]);
        assert_eq!(read(&t.net, &a).5[7], 0);
        write(&a, 1, b'y', "", "", &[]);
        assert_eq!(read(&t.net, &a).5, [0; 4]);
    }

    /// A TNC with a layer 2 of its own.
    struct Tnc {
        commands: Receiver<LinkCommand>,
        sink: Arc<Mutex<Option<LinkSink>>>,
        net: TestNet,
    }

    struct Fake(Mutex<std::sync::mpsc::Sender<LinkCommand>>);

    impl LinkDevice for Fake {
        fn command(&self, c: LinkCommand) -> bool {
            self.0.lock().unwrap().send(c).is_ok()
        }
        fn close(&mut self, _keep_links: bool) {}
    }

    impl Tnc {
        fn event(&self, e: LinkEvent) {
            assert!(self.sink.lock().unwrap().as_ref().unwrap().send(e));
            self.net.settle();
        }

        fn next(&self, what: impl Fn(&LinkCommand) -> bool) -> LinkCommand {
            let mut found = None;
            wait(&self.net, || {
                found = found.take().or_else(|| self.commands.try_iter().find(|c| what(c)));
                found.is_some()
            });
            found.unwrap()
        }
    }

    fn with_tnc(t: &Two) -> Tnc {
        let (tx, commands) = channel();
        let sink = Arc::new(Mutex::new(None));
        let s = sink.clone();
        let open: crate::LinkOpener = Box::new(move |sink, _| {
            *s.lock().unwrap() = Some(sink);
            Box::new(Fake(Mutex::new(tx)))
        });
        let c = &t.here;
        c.send(c.devices().add_link_port(PortId(3), open, LinkParams::default(), vec![]));
        t.net.settle();
        let tnc = Tnc { commands, sink, net: t.net.clone() };
        let port = |n: u8| RadioPort {
            name: format!("TNC3 Port {n}"),
            handle: RadioId::Port(n),
            id: format!("HM3{n}"),
        };
        tnc.event(LinkEvent::Info {
            device_name: "TNC3".into(),
            version: String::new(),
            ports: vec![port(1), port(2)],
            pactor_channel: None,
        });
        tnc
    }

    /// Over a TNC in host mode: its radio ports come after the others; UI frames both ways,
    /// whatever the monitor shows, and connections in both directions.
    #[test]
    fn programs_over_a_link_port() {
        let t = two();
        t.here.send(Command::Settings { settings: Settings { monitor: 0, ..Settings::default() } });
        let tnc = with_tnc(&t);
        let (a, _) = program(&t, &t.here);
        assert_eq!(
            states(&t.here).1.radios,
            ["Loopback A1", "Loopback A2", "TNC3 Port 1", "TNC3 Port 2"]
        );
        write(&a, 0, b'k', "", "", &[]);
        let all = |c: &LinkCommand| matches!(c, LinkCommand::Monitor(m) if m & 0x1E == 0x1E);
        tnc.next(all);
        tnc.event(LinkEvent::Monitor(MonitorFrame {
            port: 2,
            src: "DL1ABC".into(),
            dest: "APRS".into(),
            pid: 0xF0,
            command: true,
            text: b"!5045.00N/00838.00E>".to_vec(),
            ..MonitorFrame::default()
        }));
        let m = read(&t.net, &a);
        assert_eq!((m.0, m.1, &m.5[1..]), (3, b'K', &position("DL1ABC")[..]));
        // UI of text goes out, nothing else does
        write(&a, 2, b'K', "", "", &[&[0], &position("DL1ONE")[..]].concat());
        let ui = tnc.next(|c| matches!(c, LinkCommand::SendUi { .. }));
        let LinkCommand::SendUi { port, dest, my_call, text: t1 } = ui else { panic!() };
        assert_eq!((port, dest.as_str(), my_call.as_str()), (RadioId::Port(1), "APRS", "DL1ONE"));
        assert_eq!(t1, b"!5045.00N/00838.00E>");
        assert!(frames(&t.there).is_empty());
        // called: the TNC learns the call
        assert!(register(&t.net, &a, "DL1ONE-7"));
        let calls = |c: &LinkCommand| matches!(c, LinkCommand::OwnCalls(c) if c.contains(&vec!["DL1ONE-7".to_string()]));
        tnc.next(calls);
        tnc.event(LinkEvent::Incoming {
            handle: 4,
            path: "DL1ABC DB0XYZ".into(),
            my_call: "DL1ONE-7".into(),
            connect_text: true,
        });
        tnc.next(|c| *c == LinkCommand::Accept { handle: 4 });
        assert_eq!(text(&read(&t.net, &a)).1, "*** CONNECTED To Station DL1ABC");
        tnc.event(LinkEvent::Data { handle: 4, data: b"hi\r".to_vec() });
        assert_eq!(read(&t.net, &a).5, b"hi\r");
        write(&a, 2, b'D', "DL1ONE-7", "DL1ABC", b"hello\r");
        tnc.next(|c| *c == LinkCommand::Send { handle: 4, data: b"hello\r".to_vec() });
        // calling
        write(&a, 3, b'C', "DL1ONE", "DB0ABC", &[]);
        let c = tnc.next(|c| matches!(c, LinkCommand::Connect { .. }));
        let LinkCommand::Connect { request, port, path, my_calls, .. } = c else { panic!() };
        assert_eq!((port, path.as_str()), (RadioId::Port(2), "DB0ABC"));
        assert_eq!(my_calls, ["DL1ONE"]);
        tnc.event(LinkEvent::ConnectResult { request, result: Ok((5, "DL1ONE".into())) });
        tnc.event(LinkEvent::Connected { handle: 5, path: "DB0ABC".into() });
        assert_eq!(text(&read(&t.net, &a)).1, "*** CONNECTED With DB0ABC");
        // the program goes: its links are ended, the TNC has the calls and the monitor of before
        drop(a);
        let ended = |h| move |c: &LinkCommand| matches!(c, LinkCommand::Disconnect { handle, .. } if *handle == h);
        tnc.next(ended(4));
        tnc.next(ended(5));
        tnc.next(|c| *c == LinkCommand::OwnCalls(vec![]));
        tnc.next(|c| *c == LinkCommand::Monitor(0));
        assert!(t.here.with_core(|c| c.conns.is_empty()));
    }

    /// A program that asks for more than its connection can take is not read any further, and
    /// loses nothing.
    #[test]
    fn a_program_faster_than_its_connection() {
        let t = two();
        let ((a, _), (b, _)) = (program(&t, &t.here), program(&t, &t.there));
        assert!(register(&t.net, &b, "DL1TWO"));
        write(&a, 0, b'C', "DL1ONE", "DL1TWO", &[]);
        assert_eq!((read(&t.net, &a).1, read(&t.net, &b).1), (b'C', b'C'));
        let one = message(0, b'D', 0xF0, "DL1ONE", "DL1TWO", b"0123456789");
        let mut w = a.try_clone().unwrap();
        let writer = std::thread::spawn(move || w.write_all(&one.repeat(120)).unwrap());
        let mut got = 0;
        while got < 1200 {
            let m = read(&t.net, &b);
            assert_eq!(&m.5[..], b"0123456789");
            got += m.5.len();
        }
        writer.join().unwrap();
    }
}
