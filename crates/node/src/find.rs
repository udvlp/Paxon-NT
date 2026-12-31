//! FIND: looks for a station, in the order of FlexNet: among those at the node, among the
//! destinations, and last by radio. The node sends it a UI frame that asks for an answer (P) on
//! the ways of the settings, or over the digipeaters it is given; whatever is heard of the station then, normally its DM, tells where
//! it is.

use ax25::{Callsign, Digi, Frame, FrameKind, PID_TEXT, Unnumbered};

use crate::route::Route;
use crate::{Action, Clock, LinkId, Node, Port, Role};

/// The frame is repeated after so long, and given up after so long.
const AGAIN: u64 = 10_000;
const GIVE_UP: u64 = 35_000;
/// Stations looked for at a time.
const MAX_FINDS: usize = 20;
/// The text of the frame. With that of FlexNet a node of FlexNet takes the port of the SSID it is
/// named with, so that the answer tells where the station is; with another it takes the port it
/// has heard the station on, whatever the SSID.
const EXACT: &[u8] = b"FlexNet-Search";
const ANYWHERE: &[u8] = b"PaxNet-Search";
/// So many frames go out with the first text before the others get the second.
const EXACT_TRIES: u32 = 2;
/// The same search of another node is passed on once in this time, whatever ways it comes.
const PASS_ON: u64 = 5_000;

/// A station somebody looks for.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Find {
    link: LinkId,
    call: Callsign,
    /// The digipeaters it is looked for behind; none: on the ways of the settings.
    #[serde(default)]
    via: Vec<Callsign>,
    next: u64,
    until: u64,
    /// Frames sent.
    #[serde(default)]
    tries: u32,
}

impl Node {
    /// `FIND call [digipeaters]`
    pub(crate) fn find(&mut self, now: Clock, link: LinkId, args: &[&str]) {
        let Some((call, via)) = ax25::parse_path(&args.join(" ")) else {
            return self.say(link, &airtext::usage("FIND call [digipeaters]"));
        };
        let via: Vec<Callsign> = via.iter().map(|d| d.call).collect();
        if via.iter().any(|c| self.config.calls.contains(c)) {
            return self.say(link, "*** loop detected\r");
        }
        // (with digipeaters the question is whether it is there)
        if let Some(place) = via.is_empty().then(|| self.place_of(link, call)).flatten() {
            return self.say(link, &format!("*** {place}\r"));
        }
        let busy = self.finds.len() >= MAX_FINDS || self.finds.iter().any(|f| f.link == link);
        if busy {
            return self.say(link, "*** busy\r");
        }
        let find = Find { link, call, via, next: now.ms, until: now.ms + GIVE_UP, tries: 0 };
        let ways = self.ways(&find);
        if ways.is_empty() && !find.via.is_empty() {
            return self.say(link, "*** can't route\r");
        }
        let mut ports: Vec<u32> =
            ways.iter().filter_map(|w| Some(self.config.port(w.port)?.number)).collect();
        ports.sort_unstable();
        ports.dedup();
        let numbers: Vec<String> = ports.iter().map(u32::to_string).collect();
        match &numbers[..] {
            [] => return self.say(link, &format!("*** {}\r", self.not_found(call))),
            [one] => self.say(link, &format!("searching on port {one}...\r")),
            _ => self.say(link, &format!("searching on ports {}...\r", numbers.join(" "))),
        }
        self.finds.push(find);
        self.run_finds(now.ms);
    }

    /// An empty line: whoever looks for a station gives up, as during a connect.
    pub(crate) fn end_find(&mut self, link: LinkId) {
        if let Some(i) = self.finds.iter().position(|f| f.link == link) {
            let call = self.finds.remove(i).call;
            self.say(link, &format!("*** search for {call} ended\r"));
        }
    }

    /// Where the station is, if the node knows without asking for it. As everywhere at the
    /// prompt a call without SSID stands for all of them. The convers knows no SSIDs: whoever
    /// asks for one is not answered by it ([`Node::not_found`] names it).
    fn place_of(&self, link: LinkId, call: Callsign) -> Option<String> {
        let all = self.is_sysop(link);
        if self.config.calls.contains(&call) {
            return Some(format!("{call} is this node"));
        }
        if self.config.own.contains(&call) {
            return Some(format!("{call} is the station of this node"));
        }
        let same = |c: Callsign| c.call() == call.call() && (call.ssid() == 0 || c == call);
        let here = |l: &&crate::Link| {
            let station = l.role.is_incoming() || matches!(l.role, Role::Far);
            station && l.up && same(l.peer)
        };
        if let Some(l) = self.links.values().find(here) {
            return Some(match l.port {
                Port::NETROM => format!("{} is connected over NET/ROM", l.peer),
                p => format!("{} is connected on port {}", l.peer, self.port_label(p)),
            });
        }
        if let Some(place) = self.convers_place(call).filter(|_| call.ssid() == 0) {
            return Some(place);
        }
        let shown = |d: &crate::flexnet::Destination| {
            let range = (d.call.ssid()..=d.high).contains(&call.ssid());
            d.call.call() == call.call() && (range || call.ssid() == 0) && (all || !d.hidden)
        };
        if let Some(d) = self.flexnet.destinations().find(shown) {
            let range = (d.call.ssid()..=d.high).contains(&call.ssid());
            let is = if range { call } else { d.call };
            return Some(format!("{is} is a destination, T={}", d.cost));
        }
        if let Some(n) =
            self.netrom.nodes().find(|n| same(n.call) && (all || !n.alias.starts_with('#')))
        {
            return Some(format!("{} is a node of NET/ROM", crate::commands::node_name(&n)));
        }
        let neighbour = |l: &&crate::LinkConfig| same(l.call) && (all || !l.option.is_hidden());
        let l = self.config.links.iter().find(neighbour)?;
        Some(format!("{} is a neighbour on port {}, not connected", l.call, l.port))
    }

    fn convers_place(&self, call: Callsign) -> Option<String> {
        let host = self.convers_host_of(call.call())?;
        Some(format!("{} is in the convers at {host}", call.call()))
    }

    fn not_found(&self, call: Callsign) -> String {
        let same = |c: Callsign| c.call() == call.call() && (call.ssid() == 0 || c == call);
        let last = self.heard.iter().find(|h| same(h.call)).map(|h| {
            let time = h.last.wall.strftime("%d.%m.%y %H:%M");
            format!(", last heard on port {}, {time}", self.port_label(h.port))
        });
        let convers = self.convers_place(call).map(|p| format!(", {p}"));
        format!("{call} not found{}{}", last.unwrap_or_default(), convers.unwrap_or_default())
    }

    /// The ways the station is called on: over the digipeaters given, as a connect goes, else
    /// those of the settings; without any every port with users.
    fn ways(&self, f: &Find) -> Vec<Route> {
        let fits = |r: &Route| r.via.len() <= ax25::MAX_DIGIS;
        let on_air = |r: &Route| !self.config.is_access(r.port);
        if !f.via.is_empty() {
            let way = self.route(f.call, &f.via).filter(fits).filter(on_air);
            return way.into_iter().collect();
        }
        if self.config.search.is_empty() {
            let open = self.config.open();
            return open.map(|p| Route { port: p.port, via: Vec::new() }).collect();
        }
        let ways = self.config.search.iter();
        ways.filter_map(|w| Some(self.search_way(self.config.by_number(w.port)?.port, &w.via)))
            .filter(on_air)
            .collect()
    }

    /// A way of the settings, with the nodes between here and its first digipeater if there is a
    /// way to that. One heard on the port itself is called there, whatever else leads to it.
    fn search_way(&self, port: Port, via: &[Callsign]) -> Route {
        let far = via.first().filter(|&&d| !self.heard.is_on(d, port));
        let way = far.and_then(|&d| self.way_known(d));
        let way = way.map(|(port, between)| Route { port, via: [&between, via].concat() });
        let fits = |r: &Route| r.via.len() <= ax25::MAX_DIGIS;
        way.filter(fits).unwrap_or_else(|| Route { port, via: via.to_vec() })
    }

    /// SETSEARCH: the ways, for everybody. The sysop changes them with WRITE S.
    pub(crate) fn search_text(&self) -> String {
        if !self.config.search.is_empty() {
            return self.config.search.iter().map(|w| format!("{w}\r")).collect();
        }
        let open: Vec<String> = self.config.open().map(|p| p.number.to_string()).collect();
        format!("*** ports with users: {}\r", open.join(" "))
    }

    /// Sends what is due, and gives up what has taken too long; the time of the next.
    pub(crate) fn run_finds(&mut self, now: u64) -> Option<u64> {
        let mut finds = std::mem::take(&mut self.finds);
        finds.retain(|f| self.links.contains_key(&f.link));
        let (over, mut open): (Vec<Find>, Vec<Find>) =
            finds.into_iter().partition(|f| f.until <= now);
        for f in open.iter_mut().filter(|f| f.next <= now) {
            f.next = now + AGAIN;
            f.tries += 1;
            let text = if f.tries > EXACT_TRIES { ANYWHERE } else { EXACT };
            let Some(src) = self.config.call() else { continue };
            for Route { port, via } in self.ways(f) {
                let digi = |&call: &Callsign| Digi { call, repeated: false };
                let frame = Frame {
                    src,
                    dest: f.call,
                    via: via.iter().map(digi).collect(),
                    control: Unnumbered::Ui.into(),
                    v2: true,
                    cmd: true,
                    pf: true,
                    pid: PID_TEXT,
                    info: text.to_vec(),
                    ..Frame::default()
                };
                self.actions.push(Action::SendFrame { port, frame: frame.encode() });
            }
        }
        self.finds = open;
        for f in over {
            self.later(f.link, &format!("*** {}", self.not_found(f.call)));
        }
        self.finds.iter().map(|f| f.next.min(f.until)).min()
    }

    /// Whether `f` is the search of another node (FlexNet, (X)NET and PaxNet all name themselves
    /// in front of this) with its station next.
    pub(crate) fn is_search(f: &Frame) -> bool {
        f.kind() == FrameKind::UI
            && f.pf
            && f.via.iter().all(|d| d.repeated)
            && f.info.trim_ascii_end().ends_with(b"-Search")
    }

    /// Passes on the search of another node for a station nobody has heard: on the ports with
    /// users, but not where it came from.
    pub(crate) fn search_on(&mut self, now: Clock, from: Port, f: &Frame, frame: &[u8]) {
        self.searches.retain(|s| now.ms.saturating_sub(s.2) < PASS_ON);
        let known = self.searches.iter().any(|s| (s.0, s.1) == (f.src, f.dest));
        if known || self.searches.len() >= MAX_FINDS {
            return;
        }
        self.searches.push((f.src, f.dest, now.ms));
        let mut frame = frame.to_vec();
        // the mark of a DAMA master counts on its own port only
        frame[13] |= 0x20;
        for p in self.config.open().filter(|p| p.port != from) {
            self.actions.push(Action::SendFrame { port: p.port, frame: frame.clone() });
        }
    }

    /// A frame has been heard: from a station somebody looks for?
    pub(crate) fn found(&mut self, f: &Frame, port: Port) {
        let hit = |s: &Find| s.call.call() == f.src.call();
        if !self.finds.iter().any(hit) {
            return;
        }
        // (the first digipeater is the one the station is at, as with FlexNet and (X)NET)
        let via = f.via.first().filter(|d| d.repeated).map(|d| format!(" via {}", d.call));
        let number = self.port_label(port);
        let text = format!("*** {} found on port {number}{}", f.src, via.unwrap_or_default());
        let finds = std::mem::take(&mut self.finds);
        let (hits, open): (Vec<Find>, Vec<Find>) = finds.into_iter().partition(hit);
        self.finds = open;
        for s in hits {
            self.later(s.link, &text);
        }
    }
}
