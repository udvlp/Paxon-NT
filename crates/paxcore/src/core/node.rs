//! The node on the frame ports: hands it what happens on its links and does what it asks for.
//!
//! The links of the node are none of the connections: they take no channel and show nowhere but
//! in the monitor. The engine tells them from the program's own ([`ax25::Engine::set_node_calls`]);
//! their events branch off here ([`Core::node_event`]) before the connections see them.

use std::time::Duration;

use node::{Action, Config, Input, LinkId, Node};

use super::{Core, RX_LIMIT};
use crate::api::{DisconnectReason, LinkHandle};
use crate::ids::PortId;
use crate::link::{DiscLevel, FrameLayer, LayerEvent, LinkLayer, Monitored, TX_LIMIT, Time};

/// The node and its links.
pub(super) struct NodeHost {
    node: Node,
    links: Vec<NodeLink>,
    /// When the node wants to be polled again (ms of [`Time`]).
    next: Option<u64>,
    /// The tests play the node: its inputs go here instead.
    #[cfg(test)]
    played: Option<Vec<Input>>,
}

/// A link of the node: its number there, and where it is.
struct NodeLink {
    id: LinkId,
    port: PortId,
    link: LinkHandle,
    /// An incoming link the node has not answered yet.
    waiting: bool,
    /// The I frames the node takes at a time.
    room: usize,
    /// The room for I frames of the node it has been told last.
    told: Option<usize>,
}

impl NodeHost {
    fn input(&mut self, now: Time, input: Input) {
        #[cfg(test)]
        if let Some(p) = &mut self.played {
            p.push(input);
            return;
        }
        self.node.input(now.ms, input);
    }

    fn by_id(&self, id: LinkId) -> Option<usize> {
        self.links.iter().position(|l| l.id == id)
    }

    fn add(&mut self, id: LinkId, port: PortId, link: LinkHandle, waiting: bool) {
        self.links.push(NodeLink { id, port, link, waiting, room: RX_LIMIT, told: None });
    }
}

/// The reason as the engine had it.
fn reason(r: DisconnectReason) -> ax25::Reason {
    match r {
        DisconnectReason::Busy => ax25::Reason::Busy,
        DisconnectReason::LinkFailure => ax25::Reason::LinkFailure,
        _ => ax25::Reason::Normal,
    }
}

impl Core {
    /// Gives the core a node, changes its settings or takes it away; its links end then.
    pub fn set_node(&mut self, config: Option<Config>) {
        match (config, &mut self.node) {
            (Some(c), Some(h)) => h.node.set_config(c),
            (Some(c), None) => {
                self.node = Some(NodeHost {
                    node: Node::new(c),
                    links: Vec::new(),
                    next: None,
                    #[cfg(test)]
                    played: None,
                });
            }
            (None, _) => {
                for l in self.node.take().map_or(Vec::new(), |h| h.links) {
                    if let Some(f) = self.node_port(l.port) {
                        if l.waiting {
                            f.engine.refuse(l.link.0, true);
                        } else {
                            f.engine.kill(l.link.0);
                        }
                    }
                }
            }
        }
        self.node_calls();
    }

    /// The engines of the frame ports learn the calls of the node.
    pub(super) fn node_calls(&mut self) {
        let calls = self.node.as_ref().map_or(&[][..], |h| &h.node.config().calls);
        for p in &mut self.ports {
            if let Some(f) = p.frame() {
                f.engine.set_node_calls(calls);
            }
        }
    }

    /// The running frame port `no`.
    fn node_port(&mut self, no: PortId) -> Option<&mut FrameLayer> {
        self.ports.iter_mut().find(|p| p.no == no && p.running).and_then(|p| p.frame())
    }

    /// Takes the events of port `port` that are the node's; the others come back.
    pub(super) fn node_event(&mut self, port: PortId, e: LayerEvent) -> Option<LayerEvent> {
        let now = self.time();
        let Some(h) = &mut self.node else {
            // the node has gone since
            if let LayerEvent::NodeIncoming { link, .. } = e {
                if let Some(f) = self.node_port(port) {
                    f.engine.refuse(link.0, true);
                }
                return None;
            }
            return Some(e);
        };
        let on = node::Port(port.0);
        let known =
            |link: &LinkHandle| h.links.iter().position(|l| l.port == port && l.link == *link);
        let (i, link) = match &e {
            LayerEvent::NodeIncoming { .. } | LayerEvent::NodeDigipeat(_) => (0, None),
            LayerEvent::Monitor(Monitored::Frame { frame, sent: false }) => {
                h.input(now, Input::Heard { port: on, frame: frame.clone() });
                return Some(e);
            }
            LayerEvent::Data { link, .. }
            | LayerEvent::Connected { link }
            | LayerEvent::Disconnected { link, .. }
            | LayerEvent::Incoming { link, .. }
            | LayerEvent::FrameReject { link, .. } => match known(link) {
                Some(i) => (i, Some(h.links[i].id)),
                None => return Some(e),
            },
            _ => return Some(e),
        };
        let input = match (e, link) {
            (LayerEvent::NodeIncoming { link: handle, my, peer, via }, _) => {
                let link = h.node.new_link();
                h.add(link, port, handle, true);
                Input::Incoming { link, port: on, my, peer, via }
            }
            (LayerEvent::NodeDigipeat(frame), _) => Input::Digipeat { port: on, frame },
            (LayerEvent::Data { pid, data, .. }, Some(link)) => Input::Data { link, pid, data },
            (LayerEvent::Connected { .. }, Some(link)) => Input::Up { link },
            (LayerEvent::Disconnected { reason: r, .. }, Some(link)) => {
                h.links.remove(i);
                Input::Down { link, reason: reason(r) }
            }
            // the engine reports a link set up again as a connect with `reset`
            (LayerEvent::Incoming { .. }, Some(link)) => Input::Reset { link },
            // the frame reject itself; what comes of it follows
            _ => return None,
        };
        h.input(now, input);
        None
    }

    /// The links of the node on port `port` have gone without an event.
    pub(super) fn node_port_gone(&mut self, port: PortId) {
        let now = self.time();
        let Some(h) = &mut self.node else { return };
        while let Some(i) = h.links.iter().position(|l| l.port == port) {
            let link = h.links.remove(i).id;
            h.input(now, Input::Down { link, reason: ax25::Reason::LinkFailure });
        }
    }

    /// In a round of port `pi`: the I frames the node takes from its links.
    pub(super) fn node_rooms(&mut self, pi: usize) {
        let Core { ports, node: Some(h), .. } = self else { return };
        let p = &mut ports[pi];
        let no = p.no;
        if let Some(f) = p.frame() {
            for l in h.links.iter().filter(|l| l.port == no) {
                f.set_room(l.link, l.room);
            }
        }
    }

    /// Lets the node work. Returns whether it had something for the ports.
    pub(super) fn run_node(&mut self) -> bool {
        let now = self.time();
        let Core { ports, node: Some(h), .. } = self else { return false };
        // the room of its links for I frames, where it has changed
        let mut rooms = Vec::new();
        for l in &mut h.links {
            let f = ports.iter_mut().find(|p| p.no == l.port).and_then(|p| p.frame());
            let info = f.and_then(|f| f.engine.link_info(l.link.0));
            let up = info.filter(|i| !l.waiting && i.state >= ax25::State::InfoTransfer);
            let Some(info) = up else { continue };
            let frames = TX_LIMIT.saturating_sub(info.unack);
            if l.told.replace(frames) != Some(frames) {
                rooms.push(Input::Room { link: l.id, frames });
            }
        }
        for r in rooms {
            h.input(now, r);
        }
        h.next = h.node.poll(now.ms);
        let actions = h.node.take_actions();
        let any = !actions.is_empty();
        for a in actions {
            self.node_action(a);
        }
        any
    }

    /// The node had something for the ports in every round: it goes on at once, after what has
    /// come in meanwhile.
    pub(super) fn node_again(&mut self) {
        let now = self.time();
        if let Some(h) = &mut self.node {
            h.next = Some(now.ms);
        }
    }

    /// The time until the node wants to be polled.
    pub(super) fn node_timer(&self, now: Time) -> Option<Duration> {
        let next = self.node.as_ref()?.next?;
        Some(Duration::from_millis(next.saturating_sub(now.ms)))
    }

    fn node_action(&mut self, a: Action) {
        let now = self.time();
        match a {
            Action::Connect { link, port, my, peer, via } => {
                let port = PortId(port.0);
                let result = match self.node_port(port) {
                    Some(f) => f.engine.connect_as(my, peer, via).map_err(|_| ax25::Reason::Busy),
                    None => Err(ax25::Reason::LinkFailure),
                };
                let Some(h) = &mut self.node else { return };
                match result {
                    Ok(handle) => h.add(link, port, LinkHandle(handle), false),
                    Err(reason) => h.input(now, Input::Down { link, reason }),
                }
            }
            Action::Accept { link } => self.node_link(link, |f, l| {
                f.accept(l.link, false);
                l.waiting = false;
            }),
            Action::Refuse { link } => self.node_refuse(link),
            Action::Send { link, pid, data } => self.node_link(link, |f, l| {
                if pid == ax25::PID_TEXT {
                    f.engine.send_data(l.link.0, &data);
                } else {
                    f.engine.send_info(l.link.0, pid, data);
                }
            }),
            Action::SetRoom { link, frames } => self.node_link(link, |_, l| l.room = frames),
            Action::Disconnect { link, after_data } => {
                let h = self.node.as_ref();
                if h.is_some_and(|h| h.by_id(link).is_some_and(|i| h.links[i].waiting)) {
                    self.node_refuse(link);
                    if let Some(h) = &mut self.node {
                        h.input(now, Input::Down { link, reason: ax25::Reason::Normal });
                    }
                    return;
                }
                let level = if after_data { DiscLevel::End } else { DiscLevel::Cancel };
                self.node_link(link, |f, l| {
                    f.disconnect(l.link, level);
                });
            }
            Action::SendFrame { port, frame } => {
                if let Some(f) = self.node_port(PortId(port.0)) {
                    f.engine.send_frame(frame);
                }
            }
        }
    }

    /// Calls `f` with a link of the node and its port, if it is still there.
    fn node_link(&mut self, id: LinkId, f: impl FnOnce(&mut FrameLayer, &mut NodeLink)) {
        let Core { ports, node: Some(h), .. } = self else { return };
        let Some(i) = h.by_id(id) else { return };
        let l = &mut h.links[i];
        let port = ports.iter_mut().find(|p| p.no == l.port).and_then(|p| p.frame());
        if let Some(port) = port {
            f(port, l);
        }
    }

    fn node_refuse(&mut self, link: LinkId) {
        self.node_link(link, |f, l| f.engine.refuse(l.link.0, true));
        if let Some(h) = &mut self.node
            && let Some(i) = h.by_id(link)
        {
            h.links.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ax25::{Callsign, Control, Digi, Frame, PID_TEXT, Unnumbered};
    use node::Port;

    use super::*;
    use crate::testing::{CON1, TestCore, TestNet};
    use crate::{Command, Event, LoopbackPort, LoopbackSwitch, MyCall, OutputKind, Settings};

    const SEC: Duration = Duration::from_secs(1);

    fn call(s: &str) -> Callsign {
        Callsign::parse(s).unwrap()
    }

    fn core(net: &TestNet, call: &str) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[0])];
        net.core(Settings { my_calls, ..Settings::default() }, Arc::new(crate::NoExtensions))
    }

    fn config() -> Config {
        Config { calls: vec![call("DB0NOD")] }
    }

    /// The caller on port 1 of the core with the node, the destination on port 2.
    struct Line {
        net: TestNet,
        caller: TestCore,
        node: TestCore,
        dest: TestCore,
        to_dest: LoopbackSwitch,
    }

    impl Line {
        fn new() -> Line {
            let net = TestNet::new();
            let (caller, node, dest) =
                (core(&net, "DG1FAZ"), core(&net, "DL1OWN"), core(&net, "DB0TST"));
            node.set_node(Some(config()));
            let (a, near, _) = LoopbackPort::pair("a", "near");
            let (far, b, to_dest) = LoopbackPort::pair("far", "b");
            for (core, no, port) in
                [(&caller, 1, a), (&node, 1, near), (&node, 2, far), (&dest, 1, b)]
            {
                core.send(core.devices().add_port(
                    PortId(no),
                    Box::new(port),
                    ax25::Params::default(),
                    Vec::new(),
                ));
            }
            net.settle();
            Line { net, caller, node, dest, to_dest }
        }

        /// The test plays the node from now on.
        fn play(&self) {
            self.node.with_core(|c| c.node.as_mut().unwrap().played = Some(Vec::new()));
        }

        /// What the node has been told in the next second, but for frames heard and room.
        fn told(&self) -> Vec<Input> {
            self.net.advance(SEC);
            let all = self
                .node
                .with_core(|c| std::mem::take(c.node.as_mut().unwrap().played.as_mut().unwrap()));
            all.into_iter()
                .filter(|i| !matches!(i, Input::Heard { .. } | Input::Room { .. }))
                .collect()
        }

        fn act(&self, a: Action) {
            self.node.with_core(|c| c.node_action(a));
        }

        fn new_link(&self) -> LinkId {
            self.node.with_core(|c| c.node.as_mut().unwrap().node.new_link())
        }

        fn connect(&self, path: &str) {
            self.caller.send(Command::Connect {
                request: crate::RequestId(1),
                port: PortId(1),
                radio: None,
                my_call: "DG1FAZ".into(),
                path: path.into(),
                channel: None,
            });
        }
    }

    fn received(events: &[Event]) -> String {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Output { kind: OutputKind::Received, text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_empty_node_refuses_connects() {
        for path in ["DB0NOD", "DB0TST DB0NOD"] {
            let line = Line::new();
            line.connect(path);
            line.net.advance(SEC);
            let ev = line.caller.take_events();
            let busy =
                |e: &Event| matches!(e, Event::Disconnected { reason: DisconnectReason::Busy, .. });
            assert!(ev.iter().any(busy), "{path}: {ev:?}");
            assert!(line.node.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
        }
    }

    #[test]
    fn without_a_node_nothing_answers() {
        let line = Line::new();
        line.node.set_node(None);
        line.connect("DB0NOD");
        line.net.advance(SEC);
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(!line.caller.take_events().iter().any(ended));
    }

    #[test]
    fn a_connect_passes_the_node_to_another_port() {
        let line = Line::new();
        line.play();
        line.connect("DB0TST DB0NOD");
        let told = line.told();
        let [Input::Incoming { link: near, port: Port(1), my, peer, via }] = &told[..] else {
            panic!("{told:?}");
        };
        assert_eq!((*my, *peer), (call("DB0TST"), call("DG1FAZ")));
        assert_eq!(via[..], [Digi { call: call("DB0NOD"), repeated: true }]);

        let far = line.new_link();
        let (my, peer, via) = (*peer, *my, via.clone());
        line.act(Action::Connect { link: far, port: Port(2), my, peer, via });
        // (the greeting of the destination follows)
        assert_eq!(line.told()[0], Input::Up { link: far });
        let connected = |e: &Event| matches!(e, Event::Connected { .. });
        assert!(line.dest.take_events().iter().any(connected));
        assert!(!line.caller.take_events().iter().any(connected), "only after the node's answer");
        line.act(Action::Accept { link: *near });
        line.told();
        assert!(line.caller.take_events().iter().any(connected));

        // data both ways, none of it on a channel of the core in between
        line.caller.send(Command::SendText { channel: CON1, text: "hello\r".into() });
        let told = line.told();
        let mut got = Vec::new();
        for i in told {
            let Input::Data { link, pid: PID_TEXT, data } = i else { panic!("{i:?}") };
            assert_eq!(link, *near);
            got.extend_from_slice(&data);
        }
        assert!(got.ends_with(b"hello\r"));
        line.act(Action::Send { link: far, pid: PID_TEXT, data: got });
        line.told();
        assert!(received(&line.dest.take_events()).contains("hello"));
        let ev = line.node.take_events();
        assert!(!ev.iter().any(|e| matches!(e, Event::Connected { .. } | Event::Output { .. }
            if !matches!(e, Event::Output { channel: crate::Console::Monitor, .. }))));

        // the end of one half is told, the other ends when the node says so
        line.act(Action::Disconnect { link: far, after_data: true });
        let down = Input::Down { link: far, reason: ax25::Reason::Normal };
        assert_eq!(line.told(), [down]);
        line.act(Action::Disconnect { link: *near, after_data: true });
        line.told();
        let ended = |e: &Event| matches!(e, Event::Disconnected { .. });
        assert!(line.caller.take_events().iter().any(ended));
        assert!(line.node.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
    }

    #[test]
    fn a_link_that_cannot_be_set_up_goes_down() {
        let line = Line::new();
        line.play();
        let connect = |port| {
            let link = line.new_link();
            let (my, peer) = (call("DG1FAZ"), call("DB0TST"));
            line.act(Action::Connect { link, port: Port(port), my, peer, via: Vec::new() });
            link
        };
        let link = connect(7);
        let failed = |link| Input::Down { link, reason: ax25::Reason::LinkFailure };
        assert_eq!(line.told(), [failed(link)], "no such port");
        line.to_dest.set_down(true);
        let first = connect(2);
        let second = connect(2);
        let busy = Input::Down { link: second, reason: ax25::Reason::Busy };
        assert_eq!(line.told(), [busy], "the same calls twice");
        // the port goes with the link
        line.node.send(Command::RemovePort { port: PortId(2) });
        let told = line.told();
        assert!(matches!(told[..], [Input::Down { link, .. }] if link == first), "{told:?}");
    }

    #[test]
    fn the_room_of_a_link() {
        let line = Line::new();
        line.play();
        let link = line.new_link();
        let (my, peer) = (call("DG1FAZ"), call("DB0TST"));
        line.act(Action::Connect { link, port: Port(2), my, peer, via: Vec::new() });
        assert_eq!(line.told()[0], Input::Up { link });
        line.to_dest.set_down(true);
        for _ in 0..TX_LIMIT {
            line.act(Action::Send { link, pid: 0xCF, data: vec![1] });
        }
        line.net.settle();
        let rooms = |line: &Line| -> Vec<usize> {
            let all = line
                .node
                .with_core(|c| std::mem::take(c.node.as_mut().unwrap().played.as_mut().unwrap()));
            let room = |i| match i {
                Input::Room { frames, .. } => Some(frames),
                _ => None,
            };
            all.into_iter().filter_map(room).collect()
        };
        assert_eq!(rooms(&line), [0]);
        line.to_dest.set_down(false);
        line.net.advance(SEC * 60);
        assert_eq!(rooms(&line).last(), Some(&TX_LIMIT));
    }

    #[test]
    fn a_frame_to_repeat_on_another_port() {
        let line = Line::new();
        line.play();
        let mut ui = Frame {
            src: call("DG1FAZ"),
            dest: call("QST"),
            via: vec![Digi { call: call("DB0NOD"), repeated: false }],
            control: Control::U(Unnumbered::Ui),
            v2: true,
            cmd: true,
            pid: 0xCF,
            info: b"nodes".to_vec(),
            ..Frame::default()
        };
        line.caller.with_core(|c| c.node_port(PortId(1)).unwrap().engine.send_frame(ui.encode()));
        let told = line.told();
        let [Input::Digipeat { port: Port(1), frame }] = &told[..] else { panic!("{told:?}") };
        ui.via[0].repeated = true;
        assert_eq!(*frame, ui.encode());

        line.dest.set_node(Some(Config::default()));
        line.dest.with_core(|c| c.node.as_mut().unwrap().played = Some(Vec::new()));
        line.act(Action::SendFrame { port: Port(2), frame: frame.clone() });
        line.told();
        let heard = line.dest.with_core(|c| c.node.as_mut().unwrap().played.take().unwrap());
        assert_eq!(heard, [Input::Heard { port: Port(1), frame: ui }]);
    }
}
