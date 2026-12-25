//! FIND: looks for a station nobody knows a way to. The node sends it a UI frame that asks for
//! an answer (P) on the ways of the settings; whatever is heard of the station then, normally
//! its DM, tells where it is.

use ax25::{Callsign, Digi, Frame, PID_TEXT, Unnumbered};

use crate::{Action, Clock, LinkId, Node, Port, Way};

/// The frame is repeated after so long, and given up after so long.
const AGAIN: u64 = 10_000;
const GIVE_UP: u64 = 35_000;
/// Stations looked for at a time.
const MAX_FINDS: usize = 20;
const TEXT: &[u8] = b"PaxNet-Search";

/// A station somebody looks for.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Find {
    link: LinkId,
    call: Callsign,
    next: u64,
    until: u64,
}

impl Node {
    /// `FIND call`
    pub(crate) fn find(&mut self, now: Clock, link: LinkId, args: &[&str]) {
        let Some(call) = args.first().and_then(|a| Callsign::parse(a)) else {
            return self.say(link, "*** FIND call\r");
        };
        let busy = self.finds.len() >= MAX_FINDS || self.finds.iter().any(|f| f.link == link);
        if busy {
            return self.say(link, "*** busy\r");
        }
        self.say(link, "searching...\r");
        self.finds.push(Find { link, call, next: now.ms, until: now.ms + GIVE_UP });
        self.run_finds(now.ms);
    }

    /// The ways of the settings; without any every port with users.
    fn ways(&self) -> Vec<(Port, Vec<Callsign>)> {
        let port = |w: &Way| Some((self.config.by_number(w.port)?.port, w.via.clone()));
        if self.config.search.is_empty() {
            let open = self.config.ports.iter().filter(|p| p.users);
            return open.map(|p| (p.port, Vec::new())).collect();
        }
        self.config.search.iter().filter_map(port).collect()
    }

    /// Sends what is due, and gives up what has taken too long; the time of the next.
    pub(crate) fn run_finds(&mut self, now: u64) -> Option<u64> {
        let gone = |f: &Find| !self.links.contains_key(&f.link);
        let (over, mut open): (Vec<Find>, Vec<Find>) =
            self.finds.iter().filter(|f| !gone(f)).partition(|f| f.until <= now);
        let ways = if open.is_empty() { Vec::new() } else { self.ways() };
        for f in open.iter_mut().filter(|f| f.next <= now) {
            f.next = now + AGAIN;
            let Some(src) = self.config.call() else { continue };
            for (port, via) in &ways {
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
                    info: TEXT.to_vec(),
                    ..Frame::default()
                };
                self.actions.push(Action::SendFrame { port: *port, frame: frame.encode() });
            }
        }
        self.finds = open;
        for f in over {
            self.later(f.link, &format!("*** {} not found", f.call));
        }
        self.finds.iter().map(|f| f.next.min(f.until)).min()
    }

    /// A frame has been heard: from a station somebody looks for?
    pub(crate) fn found(&mut self, f: &Frame, port: Port) {
        let hit = |s: &Find| s.call.call() == f.src.call();
        if !self.finds.iter().any(hit) {
            return;
        }
        let via = f.via.iter().rfind(|d| d.repeated).map(|d| format!(" via {}", d.call));
        let number = self.port_label(port);
        let text = format!("*** {} found on port {number}{}", f.src, via.unwrap_or_default());
        let (hits, open): (Vec<Find>, Vec<Find>) = self.finds.iter().partition(|s| hit(s));
        self.finds = open;
        for s in hits {
            self.later(s.link, &text);
        }
    }
}
