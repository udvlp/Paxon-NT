//! The node across a restart of the program: at the end its state goes out together with that of
//! its links ([`Extensions::keep_node`](crate::Extensions::keep_node)), and at the next start it
//! goes on from there: visitors stay at the prompt or connected through, neighbours and circuits
//! stay up. Stations notice a pause.
//!
//! The ports open one after the other, some only once their device is there: until then the node
//! has them as they were ([`Awaited`]), and their links rest. Their numbers are the places of the
//! devices in the settings, which change when one is removed: a port is known by its
//! [`PortInfo::node_id`] ([`Core::kept_numbers`]).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher, Hasher};
use std::time::Instant;

use ax25::NodeLinkSnapshot;
use node::{Action, Input, LinkId, Node};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

use super::node::NodeHost;
use super::{Core, Layer};
use crate::api::{LinkHandle, SavedLink};
use crate::ids::PortId;
use crate::link::{DiscLevel, KeptLinks, LinkLayer, LinkRef};
use crate::port::PortInfo;

/// What is kept has this version; another one is not read. A new field needs none if it is
/// `#[serde(default)]`.
const VERSION: u32 = 1;
/// The node starts afresh after a longer pause (s): the other stations have given up by then.
const LONGEST: i64 = 15 * 60;

/// `N`: the node, or a reference to it.
#[derive(Serialize, Deserialize)]
struct Kept<N> {
    version: u32,
    /// When it was written (s since 1970), and the ms of the node then.
    at: i64,
    ms: u64,
    ports: Vec<(PortId, PortInfo)>,
    links: Vec<KeptLink>,
    /// The links between the node and the program.
    own: KeptLinks,
    node: N,
}

/// A link of the node ([`super::node::NodeLink`]).
#[derive(Serialize, Deserialize)]
struct KeptLink {
    id: LinkId,
    port: PortId,
    link: LinkHandle,
    #[serde(with = "node::room")]
    room: usize,
    /// None: it is one of [`Kept::own`].
    engine: Option<NodeLinkSnapshot>,
}

/// What waits for the ports the node had.
#[derive(Default)]
pub(super) struct Awaited {
    pub ports: Vec<(PortId, PortInfo)>,
    /// Until then.
    until: Option<Instant>,
    /// Connects of the node over them.
    connects: Vec<Action>,
    /// Links it has ended meanwhile.
    leaving: Vec<(PortId, LinkHandle, NodeLinkSnapshot)>,
}

impl Awaited {
    pub fn has(&self, port: PortId) -> bool {
        self.ports.iter().any(|p| p.0 == port)
    }

    /// A connect over a port that is not there yet.
    pub fn connect(&mut self, a: Action) {
        self.connects.push(a);
    }

    /// Whether `link` was only going to be set up; it is not any more.
    pub fn cancel(&mut self, link: LinkId) -> bool {
        let before = self.connects.len();
        self.connects.retain(|a| !matches!(a, Action::Connect { link: l, .. } if *l == link));
        self.connects.len() != before
    }

    /// The node has ended a link that rests.
    pub fn leave(&mut self, port: PortId, link: LinkHandle, kept: NodeLinkSnapshot) {
        self.leaving.push((port, link, kept));
    }
}

/// A new node's random numbers begin here (std takes the keys of its hashes from the system's).
pub(super) fn seed() -> u64 {
    std::hash::RandomState::new().build_hasher().finish()
}

impl Core {
    /// Hands out the node with its links, at the end of the program; the links leave layer 2
    /// without a frame. The connections of the program are saved by now.
    pub(super) fn keep_node(&mut self) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        if h.node().config().calls.is_empty() {
            return;
        }
        h.node_mut().prepare_to_be_kept(now);
        for a in h.node_mut().take_actions() {
            self.node_action(a);
        }
        let Core { ports, node: Some(h), .. } = self else { return };
        let mut own = KeptLinks::default();
        let mut links = Vec::new();
        for l in h.links.iter_mut().filter(|l| !l.waiting) {
            let Some(link) = l.link.link() else { continue };
            let layer = ports.iter_mut().find(|p| p.no == l.port).map(|p| &mut p.layer);
            let engine = match (l.kept.take(), layer) {
                (Some(kept), _) => Some(*kept),
                (None, Some(Layer::Frame(f))) => {
                    let Some(kept) = f.engine.node_link_snapshot(link.0) else { continue };
                    f.engine.forget(link.0);
                    Some(kept)
                }
                (None, Some(Layer::Node(n))) => {
                    own = n.kept();
                    if !own.has(link) {
                        continue;
                    }
                    None
                }
                _ => continue,
            };
            links.push(KeptLink { id: l.id, port: l.port, link, room: l.room, engine });
        }
        let known = |no: PortId| ports.iter().find(|p| p.no == no).and_then(|p| p.info.clone());
        let config = h.node().config();
        let kept_ports = config.ports.iter().filter_map(|p| {
            let no = PortId(p.port.0);
            let was = || h.awaited.ports.iter().find(|a| a.0 == no).map(|a| a.1.clone());
            Some((no, known(no).or_else(was)?))
        });
        let kept = Kept {
            version: VERSION,
            at: now.unix,
            ms: now.ms,
            ports: kept_ports.collect(),
            links,
            own,
            node: h.node(),
        };
        let mut state = Vec::new();
        if ciborium::into_writer(&kept, &mut state).is_ok() {
            self.ext.keep_node(&state);
        }
    }

    /// The new node goes on as the last one ended, if that was not long ago. `saved`: the
    /// connections of the program over its port.
    pub(super) fn resume_node(&mut self, saved: Vec<SavedLink>) {
        let kept = self.ext.kept_node().and_then(|s| self.read_kept(&s));
        let has_call = self.node.as_ref().is_some_and(|h| {
            // (one that does not work now, or only as another node, does not go on)
            let calls = self.node_config(h.settings()).calls;
            kept.as_ref().is_some_and(|(k, _)| calls.first().copied() == k.node.call())
        });
        let Some((kept, gone)) = kept.filter(|_| has_call) else {
            return saved.iter().for_each(|s| self.drop_saved(s));
        };
        let ms = self.time().ms;
        let until = self.now.at + devices::RESTORE_WAIT;
        let Some(h) = &mut self.node else { return };
        h.offset = kept.ms.saturating_sub(ms);
        h.awaited = Awaited { ports: kept.ports, until: Some(until), ..Awaited::default() };
        for l in kept.links {
            h.add(l.id, l.port, LinkRef::Link(l.link), false);
            if let Some(new) = h.links.last_mut() {
                (new.room, new.kept) = (l.room, l.engine.map(Box::new));
            }
        }
        // (its own port has the number it has now)
        let port = h.port();
        h.links.iter_mut().filter(|l| l.kept.is_none()).for_each(|l| l.port = port);
        let links: Vec<LinkId> = h.links.iter().map(|l| l.id).collect();

        let Some(h) = &self.node else { return };
        let config = self.node_config(h.settings());
        let now = self.clock();
        if let Some(h) = &mut self.node {
            h.resume(kept.node.resume(now, config, seed(), &links));
        }
        self.node_calls();
        self.resume_own_links(port, kept.own, saved);
        // those that are open already
        for no in self.ports.iter().filter(|p| p.running).map(|p| p.no).collect::<Vec<_>>() {
            self.node_port_there(no);
        }
        // those whose device the settings no longer have
        for no in gone {
            self.node_port_missing(no);
        }
    }

    /// The state of the node in `state`, if it is still good for something, its ports with the
    /// numbers they have now; and those of them that are gone.
    fn read_kept(&self, state: &[u8]) -> Option<(Kept<Node>, Vec<PortId>)> {
        let head: Kept<IgnoredAny> = ciborium::from_reader(state).ok()?;
        let pause = self.now.utc.as_second().saturating_sub(head.at);
        if head.version != VERSION || pause > LONGEST {
            return None;
        }
        let (numbers, gone) = self.kept_numbers(&head.ports);
        let ports = numbers.iter().map(|(a, b)| (node::Port(a.0), node::Port(b.0))).collect();
        let read = || ciborium::from_reader::<Kept<Node>, _>(state).ok();
        let mut kept = node::renumbered(ports, read)?;
        let now = |no: PortId| numbers.get(&no).copied().unwrap_or(no);
        kept.ports.iter_mut().for_each(|p| p.0 = now(p.0));
        kept.links.iter_mut().filter(|l| l.engine.is_some()).for_each(|l| l.port = now(l.port));
        Some((kept, gone))
    }

    /// The numbers the ports `kept` have now, by the number each had, and (by the number it has
    /// now) those whose device is gone and has left its number to another. A port that is not
    /// added yet, or does not tell yet who it is, keeps the number.
    fn kept_numbers(&self, kept: &[(PortId, PortInfo)]) -> (BTreeMap<PortId, PortId>, Vec<PortId>) {
        let id = |p| self.info_of(p).map(|i| i.node_id());
        let there: BTreeMap<PortId, Option<String>> =
            self.ports.iter().map(|p| (p.no, id(p))).collect();
        let is = |no: PortId, info: &PortInfo| {
            there.get(&no).is_some_and(|id| id.as_deref() == Some(&info.node_id()))
        };
        // (first those that have not moved: two devices may have the same ID)
        let mut taken: BTreeSet<PortId> =
            kept.iter().filter(|(no, info)| is(*no, info)).map(|p| p.0).collect();
        let mut numbers: BTreeMap<PortId, PortId> = taken.iter().map(|&no| (no, no)).collect();
        for (old, info) in kept {
            if !numbers.contains_key(old)
                && let Some(&no) = there.keys().find(|no| !taken.contains(no) && is(**no, info))
            {
                taken.insert(no);
                numbers.insert(*old, no);
            }
        }
        let highest = kept.iter().map(|p| p.0.0).chain(there.keys().map(|p| p.0)).max();
        let mut free = highest.unwrap_or(0);
        let mut gone = Vec::new();
        for (old, _) in kept {
            let theirs = !taken.contains(old) && there.get(old).is_none_or(|id| id.is_none());
            if !numbers.contains_key(old) && !theirs {
                free += 1;
                gone.push(PortId(free));
                numbers.insert(*old, PortId(free));
            }
        }
        (numbers, gone)
    }

    /// The links between the program and the node with the connections of the program.
    fn resume_own_links(&mut self, port: PortId, own: KeptLinks, saved: Vec<SavedLink>) {
        let Some(pi) = self.port_index(port) else { return };
        let Layer::Node(layer) = &mut self.ports[pi].layer else { return };
        let mut alone = layer.resume(own);
        for s in saved {
            let there = alone.iter().position(|l| *l == s.handle);
            let ch = self.restore_channel(s.channel);
            match (there, ch) {
                (Some(i), Some(ch)) => {
                    alone.remove(i);
                    self.restore_connection(port, ch, &s);
                }
                _ => self.drop_saved(&s),
            }
        }
        for link in alone {
            self.ports[pi].layer().disconnect(link, DiscLevel::Cancel);
        }
    }

    /// Port `no` works: if the node has waited for it, its links go on.
    pub(super) fn node_port_there(&mut self, no: PortId) {
        let Core { ports, node: Some(h), lending, .. } = self else { return };
        let Some(i) = h.awaited.ports.iter().position(|p| p.0 == no) else { return };
        let Some(p) = ports.iter_mut().find(|p| p.no == no) else { return };
        // another device in its place
        let same = p.info.as_ref().is_some_and(|i2| i2.node_id() == h.awaited.ports[i].1.node_id());
        let same = same && !lending.has(no);
        let Some(f) = p.frame().filter(|_| same) else { return self.node_port_missing(no) };
        h.awaited.ports.remove(i);
        if let Some(calls) = h.node().compression(node::Port(no.0)) {
            f.engine.set_compression(&calls);
        }
        let mut lost = Vec::new();
        for l in h.links.iter_mut().filter(|l| l.port == no) {
            let Some(kept) = l.kept.take() else { continue };
            if !l.link.link().is_some_and(|l| f.engine.restore_node_link(l.0, &kept)) {
                lost.push(l.id);
            }
        }
        let leaving = std::mem::take(&mut h.awaited.leaving);
        for (port, link, kept) in leaving {
            if port != no {
                h.awaited.leaving.push((port, link, kept));
            } else if f.engine.restore_node_link(link.0, &kept) {
                f.disconnect(link, DiscLevel::End);
            }
        }
        self.node_links_lost(&lost);
        self.refresh_node();
        self.node_calls();
        self.node_connects_now(no);
    }

    /// Port `no` does not come (as it was): what the node had there is over.
    pub(super) fn node_port_missing(&mut self, no: PortId) {
        let Some(h) = self.node.as_mut().filter(|h| h.awaited.has(no)) else { return };
        h.awaited.ports.retain(|p| p.0 != no);
        h.awaited.leaving.retain(|l| l.0 != no);
        let rests = h.links.iter().filter(|l| l.port == no && l.kept.is_some());
        let lost: Vec<LinkId> = rests.map(|l| l.id).collect();
        self.node_links_lost(&lost);
        self.refresh_node();
        self.node_connects_now(no);
    }

    /// Gives up the ports that have not come in time.
    pub(super) fn run_node_awaited(&mut self) {
        let Some(h) = &mut self.node else { return };
        if h.awaited.until.is_none_or(|t| t > self.now.at) {
            return;
        }
        h.awaited.until = None;
        for (no, _) in h.awaited.ports.clone() {
            self.node_port_missing(no);
        }
    }

    fn node_links_lost(&mut self, lost: &[LinkId]) {
        let now = self.clock();
        let Some(h) = &mut self.node else { return };
        h.links.retain(|l| !lost.contains(&l.id));
        for &link in lost {
            h.input(now, Input::Down { link, reason: ax25::Reason::LinkFailure });
        }
    }

    /// The connects that have waited for port `no`.
    fn node_connects_now(&mut self, no: PortId) {
        let Some(h) = &mut self.node else { return };
        let here = |a: &Action| matches!(a, Action::Connect { port, .. } if port.0 == no.0);
        let all = std::mem::take(&mut h.awaited.connects);
        let (now, later) = all.into_iter().partition(here);
        h.awaited.connects = later;
        let now: Vec<Action> = now;
        for a in now {
            self.node_action(a);
        }
    }
}

impl NodeHost {
    /// The ports the node had before a restart that are not there again yet.
    pub(super) fn awaited(&self) -> impl Iterator<Item = &(PortId, PortInfo)> {
        self.awaited.ports.iter()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use config::NodeSettings;

    use super::*;
    use crate::testing::{TestCore, TestNet, ch};
    use crate::{
        ChannelNo, Command, ConnStatus, Event, LoopbackPort, MyCall, NoExtensions, OutputKind,
        RequestId, Settings,
    };

    const NODE: PortId = PortId(9);
    const SEC: Duration = Duration::from_secs(1);

    /// Keeps the state of the node as the program does in its file.
    #[derive(Default)]
    struct Keeps(Mutex<Option<Vec<u8>>>, Mutex<Vec<crate::ConversProfile>>, Mails);

    /// The messages of the mailbox, as if in files.
    #[derive(Clone, Default)]
    struct Mails(Arc<Mutex<node::mailbox::Memory>>);

    impl node::mailbox::Store for Mails {
        fn perform(&mut self, task: node::mailbox::Task) -> Option<node::mailbox::Done> {
            self.0.lock().unwrap().perform(task)
        }
    }

    impl crate::Extensions for Keeps {
        fn keep_node(&self, state: &[u8]) {
            *self.0.lock().unwrap() = Some(state.to_vec());
        }

        fn kept_node(&self) -> Option<Vec<u8>> {
            self.0.lock().unwrap().take()
        }

        fn keep_convers(&self, profiles: Vec<crate::ConversProfile>, _end: bool) {
            *self.1.lock().unwrap() = profiles;
        }

        fn kept_convers(&self) -> Vec<crate::ConversProfile> {
            self.1.lock().unwrap().clone()
        }

        fn mail_store(&self) -> Option<Box<dyn node::mailbox::Store>> {
            Some(Box::new(self.2.clone()))
        }
    }

    /// A port with this name, whose other end may go on with another core.
    struct Named(LoopbackPort, &'static str);

    impl crate::Port for Named {
        fn open(&mut self, sink: crate::PortSink) -> Result<PortInfo, crate::PortError> {
            let info = self.0.open(sink)?;
            Ok(PortInfo { name: self.1.into(), id: self.1.into(), ..info })
        }

        fn send(&mut self, frame: &[u8]) {
            self.0.send(frame);
        }

        fn close(&mut self) {
            self.0.close();
        }
    }

    fn core(net: &TestNet, call: &str, ext: Arc<dyn crate::Extensions>) -> TestCore {
        let my_calls = vec![MyCall::new(call, &[0, 1, 2, 3])];
        net.core(Settings { my_calls, ..Settings::default() }, ext)
    }

    fn add(core: &TestCore, no: u32, port: Box<dyn crate::Port>) {
        let params = ax25::Params::default();
        core.send(core.devices().add_port(PortId(no), port, params, Vec::new()));
    }

    /// DG1FAZ on port 1 of the node DB0NOD (operator DL1OWN), DB0TST on port 2.
    struct Site {
        net: TestNet,
        caller: TestCore,
        node: TestCore,
        dest: TestCore,
        ports: [LoopbackPort; 2],
        ext: Arc<Keeps>,
        settings: NodeSettings,
        /// The connections of the operator at the last end.
        saved: Vec<SavedLink>,
    }

    impl Site {
        fn new() -> Site {
            let net = TestNet::new();
            let ext = Arc::new(Keeps::default());
            let caller = core(&net, "DG1FAZ", Arc::new(NoExtensions));
            let dest = core(&net, "DB0TST", Arc::new(NoExtensions));
            let node = core(&net, "DL1OWN", ext.clone());
            let (a, near, _) = LoopbackPort::pair("a", "near");
            let (far, b, _) = LoopbackPort::pair("far", "b");
            add(&caller, 1, Box::new(a));
            add(&dest, 1, Box::new(b));
            let mailbox = config::MailboxSettings { on: true, ..Default::default() };
            let settings = NodeSettings { call: "DB0NOD".into(), mailbox, ..Default::default() };
            let ports = [near, far];
            let mut s = Site { net, caller, node, dest, ports, ext, settings, saved: Vec::new() };
            s.start_ports(["near", "far"]);
            s.start_node();
            s.net.settle();
            // the node has heard where the destination is
            s.connect(&s.dest, 8, PortId(1), "DB0TST", "DB0NOD");
            s.dest.send(Command::Disconnect { channel: ch(8) });
            s.net.advance(SEC * 5);
            s.dest.take_events();
            s
        }

        fn start_ports(&self, names: [&'static str; 2]) {
            for (no, (p, name)) in (1..).zip(self.ports.iter().zip(names)) {
                add(&self.node, no, Box::new(Named(p.clone(), name)));
            }
        }

        fn start_node(&mut self) {
            let device = config::DeviceKind::Node(self.settings.clone());
            let saved = std::mem::take(&mut self.saved);
            self.node.send(Command::AddPort { port: NODE, device, saved });
        }

        /// The program of the node ends, and has not started again for `pause`.
        fn stop(&mut self, pause: Duration) {
            for e in self.node.shutdown(true) {
                match e {
                    Event::LinksSaved { links } => self.saved = links,
                    Event::Disconnected { .. } => panic!("{e:?}"),
                    _ => {}
                }
            }
            self.net.advance(pause);
            self.node = core(&self.net, "DL1OWN", self.ext.clone());
        }

        fn connect(
            &self,
            core: &TestCore,
            channel: usize,
            port: PortId,
            my_call: &str,
            path: &str,
        ) {
            core.send(Command::Connect {
                request: RequestId(1),
                port,
                radio: None,
                my_call: my_call.into(),
                path: path.into(),
                channel: Some(ch(channel as u8)),
            });
            self.net.advance(SEC * 5);
        }

        /// What comes on the channel in the next 30 s, after `line`.
        fn line(&self, core: &TestCore, channel: usize, line: &str) -> String {
            core.take_events();
            core.send(Command::SendText { channel: ch(channel as u8), text: format!("{line}\n") });
            self.net.advance(SEC * 30);
            received(&core.take_events(), channel)
        }
    }

    fn received(events: &[Event], channel: usize) -> String {
        let of = |e: &Event| match e {
            Event::Output { channel: crate::Console::Channel(c), kind, text, .. }
                // (the lines of a convers server are its status)
                if matches!(kind, OutputKind::Received | OutputKind::Info)
                    && *c == ch::<ChannelNo>(channel as u8) =>
            {
                Some(text.clone())
            }
            _ => None,
        };
        events.iter().filter_map(of).collect()
    }

    fn ended(events: &[Event]) -> usize {
        events.iter().filter(|e| matches!(e, Event::Disconnected { .. })).count()
    }

    /// A visitor at the prompt, one connected through, one in the convers and the operator's two
    /// connections go on after a restart; whichever comes first, the ports or the node.
    #[test]
    fn the_connections_go_on() {
        for ports_first in [true, false] {
            let mut s = Site::new();
            s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
            s.connect(&s.caller, 2, PortId(1), "DG1FAZ-1", "DB0TST DB0NOD");
            s.connect(&s.caller, 3, PortId(1), "DG1FAZ-2", "DB0NOD");
            s.connect(&s.node, 1, NODE, "DL1OWN", "DB0NOD");
            s.connect(&s.node, 2, NODE, "DL1OWN-1", "DB0NOD");
            assert!(s.line(&s.caller, 1, "v").contains("PaxNet"));
            assert_eq!(s.line(&s.caller, 2, "hello"), "");
            assert_eq!(received(&s.dest.take_events(), 1), "hello\n");
            s.line(&s.caller, 3, "convers 7");
            assert!(s.line(&s.node, 1, "c db0tst 2").contains("connected to DB0TST"));
            s.line(&s.node, 2, "convers 7");
            s.caller.take_events();
            s.dest.take_events();

            // sent while the program does not run
            s.caller.send(Command::SendText { channel: ch(2), text: "one\n".into() });
            s.stop(SEC * 30);
            assert_eq!(s.saved.len(), 2, "the operator's");
            if ports_first {
                s.start_ports(["near", "far"]);
                s.net.advance(SEC);
                s.start_node();
            } else {
                s.start_node();
                s.net.advance(SEC * 20);
                s.start_ports(["near", "far"]);
            }
            s.net.advance(SEC * 60);
            let events = s.dest.take_events();
            assert_eq!((received(&events, 1).as_str(), ended(&events)), ("one\n", 0));
            assert!(s.line(&s.caller, 1, "v").contains("PaxNet"));
            s.line(&s.caller, 2, "two");
            assert_eq!(received(&s.dest.take_events(), 1), "two\n");
            assert!(s.line(&s.dest, 1, "back").is_empty());
            assert_eq!(received(&s.caller.take_events(), 2), "back\n");
            s.line(&s.node, 1, "from here");
            assert_eq!(received(&s.dest.take_events(), 2), "from here\n");
            s.line(&s.caller, 3, "to the operator");
            let text = received(&s.node.take_events(), 2);
            assert!(text.contains("<dg1faz>: to the operator"), "{text}");
            assert_eq!(ended(&s.caller.take_events()) + ended(&s.dest.take_events()), 0);

            // and end as they should
            s.dest.send(Command::Disconnect { channel: ch(1) });
            s.net.advance(SEC * 10);
            assert_eq!(ended(&s.caller.take_events()), 1);
        }
    }

    /// Two stations write to each other in the mailbox of the node, whose program ends in the
    /// middle of a message and starts again. (The store works in a thread, in real time.)
    #[test]
    fn a_message_across_a_restart() {
        let line = |s: &Site, core: &TestCore, line: &str, end: &str| {
            core.take_events();
            core.send(Command::SendText { channel: ch(1), text: format!("{line}\n") });
            let mut text = String::new();
            for _ in 0..2000 {
                s.net.advance(Duration::from_millis(500));
                text += &received(&core.take_events(), 1);
                if text.ends_with(end) {
                    return text;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("{line}: {text}");
        };
        let mut s = Site::new();
        s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
        let hello = line(&s, &s.caller, "mail", "de DB0NOD>");
        assert!(hello.contains("DB0NOD Mailbox  Logins: 1\n"), "{hello}");
        line(&s, &s.caller, "s db0tst-2 Hello", "***END:\n");
        s.line(&s.caller, 1, "one");
        s.stop(SEC * 30);
        s.start_ports(["near", "far"]);
        s.start_node();
        s.net.advance(SEC * 30);
        s.line(&s.caller, 1, "two");
        let stored = line(&s, &s.caller, "***end", "de DB0NOD>");
        assert!(stored.contains("Message stored: DB0TST 1, 8 bytes."), "{stored}");
        line(&s, &s.caller, "q", "=>");

        // it is there after an end without a state, too
        s.stop(SEC);
        s.ext.0.lock().unwrap().take();
        s.start_ports(["near", "far"]);
        s.start_node();
        s.net.advance(SEC * 200);
        s.connect(&s.dest, 1, PortId(1), "DB0TST", "DB0NOD");
        let hello = line(&s, &s.dest, "bbs", "de DB0NOD>");
        assert!(hello.contains("\n1 new message for you\n"), "{hello}");
        assert!(line(&s, &s.dest, "r", "de DB0NOD>").contains("\none\ntwo\n"));
        // switched off by the settings, all the messages stay
        s.dest.take_events();
        s.settings.mailbox.on = false;
        s.start_node();
        s.net.advance(SEC * 5);
        let text = received(&s.dest.take_events(), 1);
        assert_eq!(text, "\n\n*** the mailbox has been closed\n\n=>");
        assert!(s.line(&s.dest, 1, "mail").contains("*** unknown command"));
        assert_eq!(s.ext.2.0.lock().unwrap().mails.len(), 1);
    }

    /// What a visitor has set in the convers is there after a long pause as well, and is written
    /// soon after it has changed: the program may not end as it should.
    #[test]
    fn what_a_visitor_has_set_in_the_convers() {
        const HINT: &str = "tell the others your name";
        let mut s = Site::new();
        s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
        let text = s.line(&s.caller, 1, "convers");
        assert!(text.contains(HINT), "{text}");
        assert!(s.ext.1.lock().unwrap().is_empty());
        s.line(&s.caller, 1, "/personal Tom, Ulm");
        assert_eq!(s.ext.1.lock().unwrap()[0].personal, "Tom, Ulm");
        s.stop(SEC * 3600);
        s.start_ports(["near", "far"]);
        s.start_node();
        s.net.advance(SEC * 600);
        s.connect(&s.caller, 2, PortId(1), "DG1FAZ-1", "DB0NOD");
        let text = s.line(&s.caller, 2, "convers");
        assert!(text.contains("starting convers") && !text.contains(HINT), "{text}");
        // the node switched off and on, at once after a change
        s.caller.send(Command::SendText { channel: ch(2), text: "/personal Tom, Bonn\n".into() });
        s.net.advance(SEC);
        s.node.send(Command::RemovePort { port: NODE });
        s.net.settle();
        assert_eq!(s.ext.1.lock().unwrap()[0].personal, "Tom, Bonn");
    }

    /// The program starts again before a port is there: the links still wait for it. If it
    /// does not come, the visitor on it is gone and the caller on the other one hears of it.
    #[test]
    fn a_port_that_does_not_come() {
        let mut s = Site::new();
        s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
        assert!(s.line(&s.caller, 1, "c db0tst 2").contains("connected to DB0TST"));
        s.stop(SEC);
        s.start_node();
        s.net.advance(SEC);
        s.stop(SEC);
        s.start_node();
        add(&s.node, 1, Box::new(Named(s.ports[0].clone(), "near")));
        s.net.advance(SEC * 100);
        let events = s.caller.take_events();
        assert_eq!((received(&events, 1).as_str(), ended(&events)), ("", 0));
        s.net.advance(SEC * 100);
        let events = s.caller.take_events();
        assert!(received(&events, 1).contains("reconnected to DB0NOD"), "{events:?}");
        assert!(s.line(&s.caller, 1, "v").contains("PaxNet"));
        let links = s.node.with_core(|c| c.node.as_ref().unwrap().links.len());
        assert_eq!(links, 1);
    }

    /// The link to a neighbour stays the same, and what the nodes have measured and told each
    /// other; the neighbour hears nothing of the restart.
    #[test]
    fn a_neighbour_stays() {
        let mut s = Site::new();
        s.settings.links = vec!["2 DB0NEU".into()];
        s.start_node();
        let other = NodeSettings {
            call: "DB0NEU".into(),
            links: vec!["1 DB0NOD".into()],
            ..NodeSettings::default()
        };
        let device = config::DeviceKind::Node(other);
        s.dest.send(Command::AddPort { port: NODE, device, saved: Vec::new() });
        let seen = |core: &TestCore| {
            core.with_core(|c| {
                let h = c.node.as_ref().unwrap();
                let links: Vec<_> = h.links.iter().map(|l| (l.id, l.link)).collect();
                (links, h.node().neighbours(), h.node().destinations())
            })
        };
        s.net.advance(SEC * 1800);
        let (there, here) = (seen(&s.dest), seen(&s.node));
        assert_eq!((here.0.len(), here.1.len(), here.2.len()), (1, 1, 1), "{here:?}");
        assert_eq!(here.1[0].state, node::TrunkState::Up);
        s.stop(SEC * 20);
        s.start_ports(["near", "far"]);
        s.start_node();
        s.net.advance(SEC * 30);
        assert_eq!((seen(&s.dest), seen(&s.node)), (there.clone(), here));
        s.net.advance(SEC * 1800);
        assert_eq!(seen(&s.dest).0, there.0);
    }

    /// A device before them has been removed from the settings, or one added: the ports have
    /// other numbers, one that of another before, and go on by their names. The port whose
    /// device is gone takes its links along, and no other.
    #[test]
    fn the_ports_have_other_numbers() {
        for (near, far) in [(PortId(0), PortId(1)), (PortId(2), PortId(1)), (PortId(5), PortId(6))]
        {
            let mut s = Site::new();
            s.settings.port_numbers = vec!["1 near".into(), "2 far".into()];
            s.settings.links = vec!["2 DB0NEU".into()];
            s.start_node();
            let other = NodeSettings {
                call: "DB0NEU".into(),
                links: vec!["1 DB0NOD".into()],
                ..NodeSettings::default()
            };
            let device = config::DeviceKind::Node(other);
            s.dest.send(Command::AddPort { port: NODE, device, saved: Vec::new() });
            // (the third: its device is removed)
            let (gone, end, _) = LoopbackPort::pair("gone", "end");
            let fourth = core(&s.net, "DL4DDD", Arc::new(NoExtensions));
            add(&fourth, 1, Box::new(end));
            add(&s.node, 0, Box::new(Named(gone, "gone")));
            s.net.advance(SEC * 1800);
            s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
            assert!(s.line(&s.caller, 1, "c db0tst 2").contains("connected to DB0TST"));
            s.connect(&fourth, 1, PortId(1), "DL4DDD", "DB0NOD");
            let seen = |core: &TestCore| {
                core.with_core(|c| {
                    let h = c.node.as_ref().unwrap();
                    let ids: Vec<LinkId> = h.links.iter().map(|l| l.id).collect();
                    (ids, h.node().destinations().len())
                })
            };
            let (here, there) = (seen(&s.node), seen(&s.dest));
            assert_eq!((here.0.len(), here.1), (4, 1), "the neighbour, two visitors, the way on");
            let visitor = *here.0.last().unwrap();
            s.caller.take_events();
            s.dest.take_events();

            s.stop(SEC * 5);
            for (no, i, name) in [(near, 0, "near"), (far, 1, "far")] {
                add(&s.node, no.0, Box::new(Named(s.ports[i].clone(), name)));
            }
            s.net.advance(SEC);
            s.start_node();
            s.net.advance(SEC * 5);
            let stay: Vec<LinkId> = here.0.iter().copied().filter(|l| *l != visitor).collect();
            let mut now = seen(&s.node);
            if near != PortId(0) {
                // (nobody has the number of the removed one: its link waits for it at first)
                now.0.retain(|l| *l != visitor);
            }
            assert_eq!(now, (stay.clone(), 1), "{near:?} {far:?}");
            assert_eq!(s.line(&s.caller, 1, "hello"), "");
            assert_eq!(received(&s.dest.take_events(), 1), "hello\n");
            assert_eq!(ended(&s.caller.take_events()), 0);
            s.net.advance(SEC * 1800);
            assert_eq!((seen(&s.node).0, seen(&s.dest).0), (stay, there.0));
        }
    }

    /// Another device has the port's number: its links are not taken there.
    #[test]
    fn another_port_in_its_place() {
        let mut s = Site::new();
        s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
        s.stop(SEC);
        s.start_ports(["other", "far"]);
        s.start_node();
        s.net.advance(SEC);
        assert!(s.node.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
    }

    /// After a long pause, with a damaged state or without one the node begins afresh, and the
    /// operator's connections have ended.
    #[test]
    fn a_state_that_is_no_good() {
        for how in 0..3 {
            let mut s = Site::new();
            s.connect(&s.caller, 1, PortId(1), "DG1FAZ", "DB0NOD");
            s.connect(&s.node, 1, NODE, "DL1OWN", "DB0NOD");
            s.stop(if how == 0 { Duration::from_secs(16 * 60) } else { SEC });
            let mut state = s.ext.0.lock().unwrap();
            match how {
                1 => state.as_mut().unwrap().truncate(100),
                2 => *state = None,
                _ => {}
            }
            drop(state);
            s.start_ports(["near", "far"]);
            s.start_node();
            s.net.advance(SEC);
            assert!(s.node.with_core(|c| c.node.as_ref().unwrap().links.is_empty()));
            let events = s.node.take_events();
            let up = |e: &Event| matches!(e, Event::Channel { info } if info.status == ConnStatus::Connected);
            assert!(!events.iter().any(up) && ended(&events) == 1, "{events:?}");
            s.connect(&s.caller, 2, PortId(1), "DG1FAZ-1", "DB0NOD");
            assert!(s.line(&s.caller, 2, "v").contains("PaxNet"));
        }
    }
}
