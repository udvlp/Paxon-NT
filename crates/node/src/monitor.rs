//! MONITOR (or TRACE, as FlexNet calls it): the sysop at the prompt reads the frames of the
//! ports. The node chooses them, the core words them ([`Action::Trace`], [`Input::Traced`]).
//!
//! What it shows goes out in frames itself. Those that carry it, to this sysop or to another one
//! who reads, are never shown, or each line would bring about the next: see
//! [`Monitor::carries`], and [`Monitor::shown_elsewhere`] for what another node shows.
//!
//! [`Input::Traced`]: crate::Input::Traced

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ax25::{Callsign, Frame, FrameKind};

use crate::neighbours::PID_NETROM;
use crate::session::Session;
use crate::{Action, Link, LinkId, Node, Port, Role, config};

/// Frames that wait for the link of the sysop at most; more are lost.
const MOST_WAITING: usize = 20;
/// I frames of the link the monitor fills in advance.
const AHEAD: usize = 2;
/// Links noted at most ([`Monitor::circuits`], [`Monitor::elsewhere`]).
const MOST_CIRCUITS: usize = 200;
/// I frames without the head of a frame shown after which a link carries none any more.
const NONE_SHOWN: u8 = 8;

/// What a sysop reads. Not kept across a restart.
#[derive(Debug)]
pub(crate) struct Monitor {
    /// Empty: all.
    ports: Vec<Port>,
    /// Of the call at either end.
    pattern: String,
    waiting: VecDeque<Vec<u8>>,
    lost: usize,
    /// Links NET/ROM has been heard on, by the calls at their ends.
    circuits: BTreeSet<(Callsign, Callsign)>,
    /// Links with the frames another node shows, by the calls at their ends, and the I frames
    /// left until they count as others again ([`NONE_SHOWN`]).
    elsewhere: BTreeMap<(Callsign, Callsign), u8>,
}

/// Whether the text of an I frame has the head of a frame shown: "[14: DG1FAZ > DB0ABC I21^]"
/// of PaxNet, "fm DG1FAZ to DB0ABC ctl I21^" of other nodes.
fn shows_frames(text: &[u8]) -> bool {
    let has = |l: &[u8], what: &[u8]| l.windows(what.len()).any(|w| w == what);
    text.split(|&b| b == b'\r').any(|l| {
        let l = l.trim_ascii_start();
        let number = l.strip_prefix(b"[").and_then(|l| l.split(|&b| b == b':').next());
        number.is_some_and(|n| !n.is_empty() && n.iter().all(u8::is_ascii_digit)) && has(l, b" > ")
            || has(l, b"fm ") && has(l, b" to ") && has(l, b" ctl ")
    })
}

/// The two ends of the link a frame belongs to, whatever its direction.
fn ends(a: Callsign, b: Callsign) -> (Callsign, Callsign) {
    (a.min(b), a.max(b))
}

impl Monitor {
    fn wants(&self, port: Port, frame: &Frame) -> bool {
        (self.ports.is_empty() || self.ports.contains(&port))
            && [frame.src, frame.dest].iter().any(|c| config::call_matches(&self.pattern, c))
    }

    /// Whether the frame may belong to the connection of the sysop `peer`, who is on `port`.
    ///
    /// Over AX.25 and FlexNet every link on the way to him has his call at one end, with any
    /// SSID; over NET/ROM it is a link between nodes, which has those of the nodes: all such
    /// links stay out, as the way there and back may differ and other nodes' may be heard too.
    /// UI frames never carry it, nor does any frame what the operator reads in the program.
    fn carries(&mut self, port: Port, peer: Callsign, frame: &Frame) -> bool {
        if port == Port::PROGRAM || frame.kind() == FrameKind::UI {
            return false;
        }
        if [frame.src, frame.dest].iter().any(|c| c.call() == peer.call()) {
            return true;
        }
        if port != Port::NETROM {
            return false;
        }
        let link = ends(frame.src, frame.dest);
        if frame.kind() == FrameKind::I && frame.pid == PID_NETROM {
            if self.circuits.len() < MOST_CIRCUITS {
                self.circuits.insert(link);
            }
            return true;
        }
        self.circuits.contains(&link)
    }

    /// Whether the frame belongs to a link on which another node shows its sysop what it hears:
    /// he would read ours and ours his, without end.
    fn shown_elsewhere(&mut self, frame: &Frame) -> bool {
        let link = ends(frame.src, frame.dest);
        match frame.kind() {
            FrameKind::I if shows_frames(&frame.info) => {
                if self.elsewhere.len() < MOST_CIRCUITS {
                    self.elsewhere.insert(link, NONE_SHOWN);
                }
                true
            }
            FrameKind::I => {
                let Some(left) = self.elsewhere.get_mut(&link) else { return false };
                *left -= 1;
                if *left == 0 {
                    self.elsewhere.remove(&link);
                }
                true
            }
            FrameKind::SABM | FrameKind::SABME | FrameKind::DISC => {
                self.elsewhere.remove(&link);
                false
            }
            FrameKind::UI => false,
            _ => self.elsewhere.contains_key(&link),
        }
    }

    /// The next line for the link; what was lost is told once all before it is out.
    fn next(&mut self) -> Option<Vec<u8>> {
        let line = self.waiting.pop_front();
        line.or_else(|| match std::mem::take(&mut self.lost) {
            0 => None,
            n => Some(format!("*** {n} frames lost\r").into_bytes()),
        })
    }
}

impl Node {
    /// `MONITOR [ports] [call]`. True: it runs, without a prompt.
    pub(crate) fn begin_monitor(&mut self, link: LinkId, args: &[&str]) -> bool {
        let mut ports = Vec::new();
        let mut pattern = None;
        for a in args {
            match a.parse::<u32>() {
                Ok(n) => match self.config.by_number(n) {
                    Some(p) => ports.push(p.port),
                    None => {
                        self.say(link, "*** no such port\r");
                        return false;
                    }
                },
                Err(_) if pattern.is_none() => pattern = Some(a.to_ascii_uppercase()),
                Err(_) => {
                    self.say(link, &airtext::usage("MONITOR [ports] [call]"));
                    return false;
                }
            }
        }
        // (their links are known before NET/ROM is heard on them)
        let own = self.config.calls.iter();
        let partners = self.trunks.iter().filter(|(_, t)| t.netrom);
        let circuits = partners.flat_map(|(n, _)| own.clone().map(|c| ends(*c, n.call))).collect();
        self.say(link, "*** monitoring, an empty line ends it\r");
        let Some(s) = self.links.get_mut(&link).and_then(Link::session) else { return false };
        s.monitor = Some(Box::new(Monitor {
            ports,
            pattern: pattern.unwrap_or_else(|| "*".into()),
            waiting: VecDeque::new(),
            lost: 0,
            circuits,
            elsewhere: BTreeMap::new(),
        }));
        true
    }

    /// A frame received or sent on a port: for the sysops who read it.
    pub(crate) fn trace(&mut self, port: Port, frame: &Frame, sent: bool) {
        let Some(number) = self.config.port(port).map(|p| p.number) else { return };
        let reads = |l: &Link| matches!(&l.role, Role::Session(s) if s.monitor.is_some());
        let readers = self.links.values().filter(|l| reads(l)).map(|l| (l.port, l.peer));
        let readers: Vec<(Port, Callsign)> = readers.collect();
        for (&link, l) in &mut self.links {
            let own = l.port == Port::PROGRAM;
            let Role::Session(Session { monitor: Some(m), .. }) = &mut l.role else { continue };
            // (every frame: it learns the links between nodes from them)
            let mut carries = m.shown_elsewhere(frame);
            for &(on, peer) in &readers {
                carries |= m.carries(on, peer, frame);
            }
            // (what the operator reads in the program goes out in no frame)
            if carries && !own || !m.wants(port, frame) {
                continue;
            }
            // once some are lost the others wait until that has been told
            if m.lost > 0 || m.waiting.len() >= MOST_WAITING {
                m.lost += 1;
                l.touched = true;
                continue;
            }
            self.actions.push(Action::Trace { link, number, frame: frame.clone(), sent });
        }
    }

    /// The words of the core for a frame.
    pub(crate) fn traced(&mut self, link: LinkId, text: Vec<u8>) {
        let Some(l) = self.links.get_mut(&link) else { return };
        if let Some(m) = l.session().and_then(|s| s.monitor.as_mut()) {
            m.waiting.push_back(text);
            l.touched = true;
        }
    }

    /// Puts as much as the link takes soon into its queue: the rest can still be dropped, and
    /// the line that ends the monitor is read.
    pub(crate) fn fill_from_monitor(&mut self, link: LinkId) {
        loop {
            let Some(l) = self.links.get_mut(&link).filter(|l| l.out.len() < AHEAD) else { return };
            let Some(text) = l.session().and_then(|s| s.monitor.as_mut()?.next()) else { return };
            self.send_text(link, &text);
        }
    }
}
