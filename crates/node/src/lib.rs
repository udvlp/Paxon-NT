//! PaxNet, the node (digipeater) of the core, as it names itself to other stations: takes
//! connects to its own calls and through them, on every frame port. No I/O, no clock and no UI:
//! the core hands it what happened on its links as [`Input`]s with the time and does what it
//! asks for in [`Action`]s.
//!
//! A connect through the node becomes two links, each acknowledged on its own: the near one to
//! the caller, under the call of the destination, and the far one to the destination, under the
//! call of the caller. The caller gets its answer only when the destination has given one, so an
//! incoming link waits for [`Action::Accept`] or [`Action::Refuse`] as long as that takes. Both
//! links are coupled then: what comes on one goes out on the other, with its PID, and a link
//! whose partner does not keep up is held (RNR).
//!
//! A connect to a call of the node itself leads to its prompt (`session`), from where a
//! visitor connects onwards; this makes the same pair of links.
//!
//! The program the node runs in is a port as well ([`Port::PROGRAM`]): its operator connects to
//! and through the node over it, and connects through the node to an own call of the program end
//! there.
//!
//! A frame that belongs to no link (UI above all) is repeated on the port where the next
//! station of its path is.
//!
//! With other nodes it exchanges what they reach, over one link per neighbour (`neighbours`):
//! `flexnet` is the protocol of FlexNet and (X)NET, `netrom` NET/ROM with INP3. Connections
//! over NET/ROM are no links of a port but circuits: to the rest of the node they are links on
//! [`Port::NETROM`].

mod attach;
mod beacon;
mod commands;
mod config;
mod convers;
mod find;
mod flexnet;
mod heard;
mod help;
mod login;
mod mail;
mod monitor;
mod neighbours;
mod netrom;
mod ping;
mod remote;
mod resume;
pub mod room;
mod route;
mod screen;
mod session;
mod state;
mod station;
mod sysop;
mod talk;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ax25::{Callsign, Counts, Digi, Frame, PID_TEXT, Reason};
use jiff::civil::DateTime;

pub use ::convers::Profile as ConversProfile;
pub use ::mailbox;
pub use attach::{Attach, AttachKind, Checksum};
pub use beacon::Beacon;
pub use commands::duration;
pub use config::{
    Config, ConversLink, Link as LinkConfig, LinkKind, OwnCommand, PortConfig, Rule, Way,
    port_columns,
};
use flexnet::FlexNet;
pub use flexnet::LinkOption;
use heard::HeardList;
pub use login::User;
use neighbours::Trunk;
use netrom::NetRom;
pub use remote::{Access, Change, Item, Mode, Text};
pub use resume::renumbered;
use session::Session;
pub use state::{CIRCUIT, Net, NodeDestination, NodeNeighbour, NodeVisitor, TrunkState};
pub use sysop::MIN_PASSWORD;

/// A port, by the number the core gives it, or the program itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
pub struct Port(pub u32);

impl Port {
    /// The program the node runs in: its operator, and connects to its own calls.
    pub const PROGRAM: Port = Port(u32::MAX);
    /// Connections over NET/ROM, wherever they come from.
    pub const NETROM: Port = Port(u32::MAX - 1);
    /// Links over TCP ([`Action::Dial`]).
    pub const INTERNET: Port = Port(u32::MAX - 2);
}

/// A node next to this one: the port and its call.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct Neighbour {
    pub port: Port,
    pub call: Callsign,
}

/// A link of the node on any port ([`Node::new_link`]).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct LinkId(u64);

/// The time of a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Clock {
    /// A clock that only goes forward.
    pub ms: u64,
    /// Date and time of day, for users.
    pub wall: DateTime,
    /// Seconds since 1970 (UTC).
    pub unix: i64,
}

/// What happened, from the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A station (`peer`) connects to the node or, with a call as `my` that is not the node's,
    /// to another station through it. `via`: the way back to `peer`, as
    /// [`EventKind::NodeIncoming`](ax25::EventKind::NodeIncoming) has it. Answer with
    /// [`Action::Accept`] or [`Action::Refuse`].
    Incoming { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// The stations logged in on a port where they log in ([`PortConfig::login`]), all of them.
    Logins { port: Port, calls: BTreeSet<Callsign> },
    /// A link of [`Action::Connect`] is up.
    Up { link: LinkId },
    /// The link has ended, or could not be set up: its number means nothing any more.
    Down { link: LinkId, reason: Reason },
    /// The link has been set up again (SABM on the link): data may have been lost.
    Reset { link: LinkId },
    /// An I frame.
    Data { link: LinkId, pid: u8, data: Vec<u8> },
    /// The link takes this many I frames now, and `most` while none of them waits; told when it
    /// changes, first when the link is up, and after every [`Action::Send`].
    Room { link: LinkId, frames: usize, most: usize },
    /// A frame received on the port, whatever it is.
    Heard { port: Port, frame: Frame },
    /// A frame sent on the port, whoever sent it.
    Sent { port: Port, frame: Frame },
    /// A frame that names the node as the next digipeater and belongs to none of its links:
    /// as received (without FCS), marked as repeated by the node.
    Digipeat { port: Port, frame: Vec<u8> },
    /// The answer to [`Action::Change`], for the sysop at the prompt.
    Answer { link: LinkId, text: Vec<u8> },
    /// The frame of an [`Action::Trace`] in words, its lines ending with CR.
    Traced { link: LinkId, text: Vec<u8> },
    /// The answer to an [`Action::Mail`].
    Mail(::mailbox::Done),
}

/// What the core is to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Sets up a link (`link`: a new one, [`Node::new_link`]) under the call `my`, which may be
    /// another station's; the digipeaters of `via` up to the node are marked as repeated.
    /// [`Input::Up`] or [`Input::Down`] follows.
    Connect { link: LinkId, port: Port, my: Callsign, peer: Callsign, via: Vec<Digi> },
    /// Sets up a TCP connection (`link`: a new one) to `host:port`: a link like others, whose
    /// data are bytes. [`Input::Up`] or [`Input::Down`] follows.
    Dial { link: LinkId, address: String },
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
    /// The neighbours on the port with which header compression is agreed, all of them.
    Compression { port: Port, calls: Vec<Callsign> },
    /// A station has answered the question for the password of the sysop: for the log.
    Login { port: Port, peer: Callsign, right: bool },
    /// A station has answered the question of LOGIN: for the log.
    UserLogin { port: Port, peer: Callsign, right: bool },
    /// The station is logged in on the port from now on at the address it is at, or its
    /// callsign is no more: for the device, which tells how it goes on ([`Input::Logins`]).
    SetLogin { port: Port, call: Callsign, on: bool },
    /// The sysop `peer` at the prompt wants the settings changed, over a link that is there
    /// since `since` (ms). [`Input::Answer`] is to follow.
    Change { link: LinkId, port: Port, peer: Callsign, since: u64, change: Change },
    /// The sysop at the prompt reads this frame of the port with the number `number`.
    /// [`Input::Traced`] is to follow at once.
    Trace { link: LinkId, number: u32, frame: Frame, sent: bool },
    /// Something of the mailbox is to be read or written, one after the other.
    /// [`Input::Mail`] follows, if there is an answer.
    Mail(::mailbox::Task),
}

/// I frames of one link that wait for the other at most: then its station is held.
const QUEUE: usize = 8;
/// With so many (1 MB) the link ends: its device cannot be held.
const FLOOD: usize = 4096;
/// A link that is to end once its data has gone out ends without it when the station has taken
/// nothing for so long: one that is not ready to receive could keep it for ever.
const LINGER: u64 = 600_000;
/// Times the protocols are asked for what is due in one call.
const MAX_POLLS: usize = 5;
/// Connects the node takes at a time.
const MAX_CONNECTS: usize = 100;

/// What a link is to the node.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
enum Role {
    /// From a caller to another station.
    Near,
    /// To the station somebody connects to through the node.
    Far,
    /// A visitor at the prompt, also while connected onwards from there.
    Session(Session),
    /// Between this node and a neighbour.
    Trunk(Neighbour),
    /// To the convers server of another node.
    Relay(convers::Relay),
    /// The test of the link to a station (FlexNet's `@`).
    Test(Neighbour),
    /// Was one of these; the neighbour has set up another.
    Gone,
}

impl Role {
    /// Of a station that has connected to the node, or through it.
    fn is_incoming(&self) -> bool {
        matches!(self, Role::Near | Role::Session(_))
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Link {
    role: Role,
    port: Port,
    /// The station.
    peer: Callsign,
    /// The digipeaters between the station and the node, from there on.
    way: Vec<Callsign>,
    /// The next station on the way to `peer`: `peer` itself or a digipeater.
    hop: Callsign,
    /// Accepted, or answered by the station.
    up: bool,
    /// The SABMs sent for it so far, if it is one to a station.
    #[serde(default)]
    tries: u32,
    /// The FlexNet neighbour a link to a station leads over, if the node has chosen it, and the
    /// digipeaters behind the station it was chosen for.
    #[serde(default)]
    over: Option<Neighbour>,
    #[serde(default)]
    rest: Vec<Callsign>,
    /// The first way has failed the caller: there is no third one.
    #[serde(default)]
    second: bool,
    /// Another way is to be tried once this link has ended.
    #[serde(default)]
    renew: bool,
    /// What it receives goes to this link, and the other way round.
    partner: Option<LinkId>,
    /// I frames the core takes for it now, and at most.
    #[serde(with = "crate::room")]
    room: usize,
    #[serde(with = "crate::room")]
    most: usize,
    /// What waits for room.
    out: VecDeque<(u8, Vec<u8>)>,
    /// The I frames the node takes from it, as told last.
    #[serde(with = "crate::room")]
    takes: usize,
    /// Something has been put into `out`, or it is to end.
    touched: bool,
    /// To be ended once `out` is empty.
    ending: bool,
    /// The end has been asked for.
    ended: bool,
    /// When a link that is to end after its data ends without it, unless the station takes some.
    #[serde(default)]
    lingers: Option<u64>,
    since: u64,
    /// The ends of line at the end of what has been said to it, two at most: a prompt has one
    /// empty line before it, never two.
    #[serde(default)]
    tail: u8,
}

impl Link {
    fn session(&mut self) -> Option<&mut Session> {
        match &mut self.role {
            Role::Session(s) => Some(s),
            _ => None,
        }
    }
}

/// What a port has carried.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Traffic {
    received: (u64, u64),
    sent: (u64, u64),
    /// Of its links.
    #[serde(default)]
    links: Counts,
}

/// The node. It is kept across a restart ([`Node::resume`]).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Node {
    #[serde(skip)]
    config: Config,
    /// The protocols do not know the settings yet.
    #[serde(skip)]
    changed: bool,
    numbers: u64,
    links: BTreeMap<LinkId, Link>,
    /// Those of `links` that are circuits of NET/ROM.
    circuits: BTreeSet<LinkId>,
    /// What the links are to do, and what of it is for the core.
    #[serde(skip)]
    actions: Vec<Action>,
    #[serde(skip)]
    out: Vec<Action>,
    flexnet: FlexNet,
    netrom: NetRom,
    trunks: BTreeMap<Neighbour, Trunk>,
    /// Those of them that are to be set up again at once when they have ended.
    renewed: BTreeSet<Neighbour>,
    /// The neighbours header compression is agreed with, as the core knows it.
    compressed: BTreeMap<Port, BTreeSet<Callsign>>,
    /// The visitors that wait for the answer to a question for a route, by its number.
    questions: BTreeMap<u32, LinkId>,
    question: u32,
    /// The answer to the line of a visitor that is being carried out: it goes out as a whole, so
    /// that one of several lines stands free.
    #[serde(skip)]
    answer: Option<(LinkId, Vec<u8>)>,
    /// The visitor who got a text of the sysop that ends with empty lines: they are the text's,
    /// and the one before the prompt follows them.
    #[serde(skip)]
    own_end: Option<LinkId>,
    /// The visitor who leaves the convers for the mailbox.
    #[serde(skip)]
    to_mail: Option<LinkId>,
    finds: Vec<find::Find>,
    #[serde(default)]
    pings: Vec<ping::Ping>,
    /// Counts the frames of PING.
    #[serde(default)]
    ping_number: u32,
    /// The searches of other nodes passed on last: who looks for whom, and when.
    #[serde(skip)]
    searches: Vec<(Callsign, Callsign, u64)>,
    chat: convers::Chat,
    #[serde(default)]
    mailbox: ::mailbox::Mailbox,
    /// The state of the random numbers.
    random: u64,
    /// The places in the password asked for, until they are answered rightly.
    challenge: Option<sysop::Places>,
    /// Stations that have given a wrong password.
    wrong: BTreeMap<(Port, String), sysop::Wrong>,
    /// The stations logged in where that is asked for.
    #[serde(skip)]
    logins: BTreeSet<(Port, Callsign)>,
    /// The places asked for in the password of a callsign, until they are answered rightly, and
    /// those that have given a wrong one.
    #[serde(skip)]
    login_asked: BTreeMap<String, sysop::Places>,
    #[serde(default)]
    login_wrong: BTreeMap<String, sysop::Wrong>,
    /// Stations behind the node's own calls ([`Config::station`]) that have not answered, by
    /// the call of the settings: until when they are not tried.
    away: BTreeMap<Callsign, u64>,
    /// The stations whose links are tested.
    #[serde(default)]
    tests: BTreeMap<Neighbour, station::Test>,
    heard: HeardList,
    traffic: BTreeMap<Port, Traffic>,
    /// The ports that do not work now.
    #[serde(skip)]
    down: Vec<Port>,
    /// The time of the first call.
    start: Option<u64>,
    /// Connects taken and turned away since then, or since the sysop has begun to count anew.
    taken: u64,
    refused: u64,
    /// When that was.
    #[serde(default)]
    counted: Option<DateTime>,
}

impl Node {
    /// `seed`: what nobody can guess, for the questions for the password.
    pub fn new(config: Config, seed: u64) -> Node {
        Node { config, changed: true, random: seed, ..Node::default() }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Other settings; the links stay.
    pub fn set_config(&mut self, config: Config) {
        if config.sysop_password != self.config.sysop_password {
            self.challenge = None;
        }
        let before = std::mem::replace(&mut self.config, config);
        self.changed = true;
        self.check_logins(&before);
        let Node { config, heard, away, .. } = self;
        away.retain(|c, _| config.station(*c).is_some());
        heard.retain(|p| config.port(p).is_some());
    }

    /// The number for a new link: of the core for an incoming one, of the node for its own.
    pub fn new_link(&mut self) -> LinkId {
        self.numbers += 1;
        LinkId(self.numbers)
    }

    /// Takes what happened at `now`.
    pub fn input(&mut self, now: Clock, input: Input) {
        self.begin(now);
        self.happened(now, input);
        self.settle(now);
    }

    /// Before anything else in a call.
    fn begin(&mut self, now: Clock) {
        self.start.get_or_insert(now.ms);
        if std::mem::take(&mut self.changed) {
            self.configure_tests(now.ms);
            self.configure_protocols(now.ms);
            self.configure_convers(now);
            self.configure_mailbox();
        }
    }

    fn happened(&mut self, now: Clock, input: Input) {
        match input {
            Input::Incoming { link, port, my, peer, via } => {
                self.incoming(now, link, port, my, peer, &via)
            }
            Input::Logins { port, calls } => self.set_logins(port, &calls),
            Input::Up { link } => self.link_up(now, link),
            Input::Down { link, reason } => self.link_down(now, link, reason),
            Input::Reset { link } => self.link_reset(now, link),
            Input::Data { link, pid, data } => self.data(now, link, pid, data),
            Input::Room { link, frames, most } => {
                if let Some(l) = self.links.get_mut(&link) {
                    l.room = frames;
                    l.most = most;
                    l.touched = true;
                }
                self.trunk_room(now, link);
            }
            Input::Heard { port, frame } => {
                self.trace(port, &frame, false);
                let station = self.is_station_of(frame.src, port);
                self.station_heard(now, frame.src, port);
                let echo = self.config.calls.contains(&frame.src) && !station;
                if self.config.port(port).is_some() {
                    let t = &mut self.traffic.entry(port).or_default().received;
                    *t = (t.0 + 1, t.1 + heard::length(&frame) as u64);
                    if !echo {
                        self.heard.take(port, &frame, now);
                        self.overheard(now, port, &frame);
                        self.found(&frame, port);
                        self.ping_heard(now, port, &frame);
                    }
                }
            }
            Input::Sent { port, frame } => {
                self.trace(port, &frame, true);
                self.tried(port, &frame);
                let t = &mut self.traffic.entry(port).or_default().sent;
                *t = (t.0 + 1, t.1 + heard::length(&frame) as u64);
            }
            Input::Digipeat { port, frame } => self.repeat(now, port, frame),
            Input::Answer { link, text } => self.answered(link, &text),
            Input::Traced { link, text } => self.traced(link, text),
            Input::Mail(done) => self.mail_done(done),
        }
    }

    /// Does what is due at `now`. Returns when it wants to be called again at the latest (in
    /// the ms of the clock).
    pub fn poll(&mut self, now: Clock) -> Option<u64> {
        self.begin(now);
        let idle = self.end_idle(now.ms);
        let find = self.run_finds(now.ms);
        let ping = self.run_pings(now);
        let stations = self.run_stations(now);
        let convers = self.poll_convers(now);
        let mail = self.tidy_mailbox(now);
        let silent = self.greet_silent(now);
        self.end_lingering(now.ms);
        self.settle(now);
        // (what one has for the other may change its time)
        let mut protocols = [None; 2];
        for _ in 0..MAX_POLLS {
            protocols = [self.flexnet.poll(now.ms), self.netrom.poll(now.ms)];
            if !self.settle(now) {
                break;
            }
            protocols = [Some(now.ms + 1); 2];
        }
        let lingers = self.links.values().filter_map(|l| l.lingers).min();
        let own = [idle, find, ping, stations, convers, mail, silent, lingers];
        own.into_iter().chain(protocols).flatten().min()
    }

    /// Ends the links whose stations take nothing of what is left for them.
    fn end_lingering(&mut self, now: u64) {
        let due = |l: &Link| l.lingers.is_some_and(|t| t <= now);
        let due = self.links.iter().filter(|(_, l)| due(l)).map(|(id, _)| *id);
        for link in due.collect::<Vec<_>>() {
            self.end(link, false);
        }
    }

    /// What the links of `port` have carried since the last call.
    pub fn count(&mut self, port: Port, counts: Counts) {
        if self.config.port(port).is_some() {
            self.traffic.entry(port).or_default().links.add(counts);
        }
    }

    /// The I frames `link` has sent since it was made, and how many of them were repetitions.
    pub fn carried(&mut self, link: LinkId, sent: u32, again: u32) {
        if let Some(Role::Trunk(n)) = self.links.get(&link).map(|l| &l.role) {
            self.flexnet.carried(*n, sent, again);
        }
    }

    /// The ports that do not work now, as PARMS shows them.
    pub fn set_down(&mut self, down: Vec<Port>) {
        self.down = down;
    }

    /// What the core is to do, in order.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.out)
    }

    // -----------------------------------------------------------------------------------------
    // Links

    fn incoming(
        &mut self,
        now: Clock,
        link: LinkId,
        port: Port,
        my: Callsign,
        peer: Callsign,
        via: &[Digi],
    ) {
        // backwards, behind the node: what is left of the way to `my`; before it: how the
        // caller has come here
        let node = via.iter().rposition(|d| d.repeated);
        let (rest, way) = via.split_at(node.map_or(0, |i| i + 1));
        let calls = |d: &[Digi]| d.iter().rev().map(|d| d.call).collect::<Vec<_>>();
        let rest = calls(&rest[..rest.len().saturating_sub(1)]);
        let way = calls(way);
        // a frame that has been here before goes round in circles
        let ours = |c: &Callsign| self.config.calls.contains(c);
        let itself = ours(&peer) && !self.is_station_of(peer, port);
        let looped = way.iter().any(ours) || itself || my == peer;
        if looped {
            return self.refuse(link);
        }
        // before its login a station has the prompt alone
        let entry = way.last().copied().unwrap_or(peer);
        if self.is_locked(port, entry) {
            let prompt =
                ours(&my) && !self.config.is_mailbox(my) && self.config.station(my).is_none();
            if !prompt || !way.is_empty() || !rest.is_empty() || !self.admits(port, peer, &way) {
                return self.refuse(link);
            }
            self.links.insert(link, self.link(now, port, peer, Role::Near));
            return self.take_visitor(now, link, my);
        }
        let mut l = self.link(now, port, peer, Role::Near);
        l.hop = way.last().copied().unwrap_or(peer);
        l.way = way;
        let from = Neighbour { port, call: peer };
        // (who has only said that it is a node may want the mailbox)
        let mailbox = self.config.is_mailbox(my) && self.is_unconfirmed(from);
        if ours(&my) && self.is_neighbour(from) && !mailbox {
            // (one that has found itself is a station like others)
            if self.is_blocked(port, peer) && !self.in_settings(from) {
                return self.refuse(link);
            }
            return self.take_trunk(now, link, from, l);
        }
        if let Some(far) = self.came_back(peer, my, Neighbour { port, call: l.hop }) {
            self.leads_back(now, far);
            return self.refuse(link);
        }
        if !self.admits(port, peer, &l.way) {
            return self.refuse(link);
        }
        if ours(&my) {
            // a station behind this call, if it is there (NET/ROM means the node by its call)
            let there = rest.is_empty() && port != Port::NETROM && !self.is_away(my);
            let to = self.station_way(my).filter(|_| there);
            self.links.insert(link, l);
            return match to.filter(|r| r.port != port || r.hop(my) != self.links[&link].hop) {
                Some(to) => self.connect_far(now, link, my, to),
                None => self.take_visitor(now, link, my),
            };
        }
        let fits = |r: &route::Route| r.via.len() + 2 <= ax25::MAX_DIGIS;
        let Some(to) = self.route(my, &rest).filter(fits) else { return self.refuse(link) };
        // back to the station it comes from, or to one that is known not to be there
        let out = self.is_absent(my, &to) || self.is_locked(to.port, to.hop(my));
        if to.port == port && to.hop(my) == l.hop || out {
            return self.refuse(link);
        }
        self.links.insert(link, l);
        self.connect_far(now, link, my, to);
    }

    /// The caller of `my` on `link` gets the prompt of the node, or of its mailbox.
    fn take_visitor(&mut self, now: Clock, link: LinkId, my: Callsign) {
        let mailbox = self.config.is_mailbox(my);
        let Some(l) = self.links.get_mut(&link) else { return };
        l.role = Role::Session(Session::new(now.ms));
        l.up = true;
        self.taken += 1;
        self.actions.push(Action::Accept { link });
        if mailbox {
            self.enter_mailbox(link, true);
        } else {
            self.greet(link);
        }
    }

    fn link(&self, now: Clock, port: Port, peer: Callsign, role: Role) -> Link {
        Link {
            role,
            port,
            peer,
            way: Vec::new(),
            hop: peer,
            up: false,
            tries: 0,
            over: None,
            rest: Vec::new(),
            second: false,
            renew: false,
            partner: None,
            room: 0,
            most: 0,
            out: VecDeque::new(),
            takes: usize::MAX,
            touched: false,
            ending: false,
            ended: false,
            lingers: None,
            since: now.ms,
            tail: 0,
        }
    }

    fn refuse(&mut self, link: LinkId) {
        self.refused += 1;
        self.links.remove(&link);
        self.actions.push(Action::Refuse { link });
    }

    /// The line of the list of blocked stations that is for the station.
    fn rule(&self, port: Port, peer: Callsign) -> Option<&config::Rule> {
        let number = self.config.port(port).map(|p| p.number);
        self.config.blocked.iter().find(|r| {
            r.port.is_none_or(|n| Some(n) == number) && config::matches(&r.pattern, peer.call())
        })
    }

    /// Whether the station may not connect at all.
    pub(crate) fn is_blocked(&self, port: Port, peer: Callsign) -> bool {
        self.rule(port, peer).is_some_and(|r| r.connects.unwrap_or(0) == 0)
    }

    /// Whether the node takes a connect of `peer` on `port` that has come over the stations
    /// `way`. The program's operator may always.
    fn admits(&self, port: Port, peer: Callsign, way: &[Callsign]) -> bool {
        if port == Port::PROGRAM || self.config.call().is_none() {
            return self.config.call().is_some();
        }
        // the convers of a partner; no visitor
        if self.is_partner(peer) && !self.is_blocked(port, peer) {
            return true;
        }
        // a port without users: only what neighbours bring
        let open = match self.config.port(port) {
            Some(p) => p.users || self.is_brought(port, peer, way),
            None => port == Port::NETROM,
        };
        if !open {
            return false;
        }
        let incoming = || self.links.values().filter(|l| l.role.is_incoming());
        let of_peer = incoming().filter(|l| l.peer.call() == peer.call()).count();
        let limit = match self.rule(port, peer) {
            Some(r) => r.connects.unwrap_or(0) as usize,
            None if self.config.connects == 0 => usize::MAX,
            None => self.config.connects as usize,
        };
        of_peer < limit && incoming().count() < MAX_CONNECTS
    }

    /// The link to `my` that is being set up for the caller `peer`, who has come another way than
    /// now over `from`: other nodes have sent its connect back here.
    fn came_back(&self, peer: Callsign, my: Callsign, from: Neighbour) -> Option<LinkId> {
        self.links.values().filter(|n| n.role.is_incoming() && n.peer == peer).find_map(|n| {
            let far = self.links.get(&n.partner?)?;
            let before = Neighbour { port: n.port, call: n.hop };
            let under_way = matches!(far.role, Role::Far) && !far.up && far.over.is_some();
            (under_way && far.peer == my && before != from).then_some(n.partner?)
        })
    }

    /// The way of a link being set up leads back here: the destination has it no more for a
    /// while, and the caller gets another one or its answer.
    fn leads_back(&mut self, now: Clock, far: LinkId) {
        let Some(l) = self.links.get_mut(&far).filter(|l| !l.renew) else { return };
        l.renew = true;
        let (over, next) = (l.over, l.rest.first().copied().unwrap_or(l.peer));
        if let Some(n) = over {
            self.flexnet.leads_back(now.ms, next, n);
        }
        self.end(far, false);
    }

    /// The FlexNet neighbour the way to `to` leads over if the node has chosen it, and the
    /// digipeaters behind the station that is reached by it.
    fn chosen(&self, to: Callsign, r: &route::Route) -> Option<(Neighbour, Vec<Callsign>)> {
        let is_node = |&call: &Callsign| self.flexnet.knows(Neighbour { port: r.port, call });
        let i = r.via.iter().position(is_node)?;
        let rest = r.via[i + 1..].to_vec();
        let same = self.route(to, &rest).as_ref() == Some(r);
        same.then_some((Neighbour { port: r.port, call: r.via[i] }, rest))
    }

    /// Another way for the caller of `far`, which is being set up or has been.
    fn other_way(&self, far: &Link) -> Option<route::Route> {
        let near = self.links.get(&far.partner?).filter(|n| !n.ended)?;
        let r = self.route(far.peer, &far.rest)?;
        let (over, _) = self.chosen(far.peer, &r)?;
        let back = r.port == near.port && r.hop(far.peer) == near.hop;
        let absent = self.is_absent(far.peer, &r) || self.is_locked(r.port, r.hop(far.peer));
        let fits = r.via.len() + 2 <= ax25::MAX_DIGIS && !back && !absent;
        (fits && far.over.is_some_and(|n| n != over)).then_some(r)
    }

    /// Links being set up over a neighbour that has nothing to do with the destination any more,
    /// as its link has failed or it has taken it back: another way is tried, once. Silence and a
    /// refusal are no reason, they may be those of the station.
    fn reroute(&mut self) {
        let lost = |l: &&Link| {
            let next = l.rest.first().copied().unwrap_or(l.peer);
            let gone = |n| self.flexnet.costs(next).iter().all(|(m, _)| *m != n);
            !l.up
                && !l.ended
                && !l.second
                && l.over.is_some_and(gone)
                && self.other_way(l).is_some()
        };
        let lost = self.links.iter().filter(|(_, l)| lost(l)).map(|(id, _)| *id);
        for far in lost.collect::<Vec<_>>() {
            if let Some(l) = self.links.get_mut(&far) {
                l.renew = true;
            }
            self.end(far, false);
        }
    }

    /// Sets up the far link for the caller on `near`.
    fn connect_far(&mut self, now: Clock, near: LinkId, to: Callsign, route: route::Route) {
        let Some(caller) = self.links.get(&near).map(|n| n.peer) else { return };
        let Some(node) = self.config.call_between(caller, to) else { return };
        let far = self.new_link();
        let Some(n) = self.links.get_mut(&near) else { return };
        n.partner = Some(far);
        let (caller, entry) = (n.peer, n.way.first().copied());
        // the station sees where the caller has come into the net, and this node (which a device
        // with layer 2 of its own cannot say)
        let digi = |call, repeated| Digi { call, repeated };
        let mut via: Vec<Digi> = Vec::new();
        if !self.config.is_access(route.port) {
            via.extend(entry.map(|c| digi(c, true)));
            via.push(digi(node, true));
        }
        via.extend(route.via.iter().map(|&c| digi(c, false)));
        let my = self.config.call_on(route.port, caller, to);
        let mut l = self.link(now, route.port, to, Role::Far);
        if let Some((over, rest)) = self.chosen(to, &route) {
            (l.over, l.rest) = (Some(over), rest);
        }
        l.hop = route.hop(to);
        l.partner = Some(near);
        self.links.insert(far, l);
        let port = route.port;
        self.actions.push(Action::Connect { link: far, port, my, peer: to, via });
        self.update_room(near);
    }

    fn link_up(&mut self, now: Clock, link: LinkId) {
        // (a neighbour behind a port with a login)
        if self.is_beyond_prompt(link) {
            return self.end(link, false);
        }
        let Some(l) = self.links.get_mut(&link) else { return };
        if matches!(l.role, Role::Test(_)) {
            return self.tested(now, link, true);
        }
        // (it is about to end)
        if l.renew {
            return;
        }
        l.up = true;
        l.since = now.ms;
        if let Role::Trunk(n) = l.role {
            return self.trunk_up(now, n);
        }
        if matches!(l.role, Role::Relay(_)) {
            return self.relay_up(now, link);
        }
        let (peer, partner) = (l.peer, l.partner);
        // the caller has gone meanwhile
        let Some((id, near)) = partner.and_then(|p| Some((p, self.links.get_mut(&p)?))) else {
            return self.end(link, false);
        };
        match near.role {
            Role::Session(_) => self.connected(id, peer),
            _ => {
                near.up = true;
                self.taken += 1;
                self.actions.push(Action::Accept { link: id });
            }
        }
    }

    fn link_down(&mut self, now: Clock, link: LinkId, reason: Reason) {
        let Some(l) = self.links.remove(&link) else { return };
        if let Role::Trunk(n) = l.role {
            return self.trunk_down(now, n);
        }
        match &l.role {
            Role::Relay(_) => return self.relay_down(now, link, &l),
            Role::Test(_) => return self.test_down(now, link, &l, reason),
            Role::Session(s) if s.convers => return self.convers_gone(now, link),
            Role::Session(s) if s.mail => return self.mail_gone(link),
            _ => {}
        }
        let Some(id) = l.partner else { return };
        let other = self.other_way(&l).filter(|_| l.renew && !l.second);
        let Some(p) = self.links.get_mut(&id) else { return };
        p.partner = None;
        if let Some(route) = other {
            self.connect_far(now, id, l.peer, route);
            let far = self.links.get(&id).and_then(|n| n.partner);
            if let Some(f) = far.and_then(|f| self.links.get_mut(&f)) {
                f.second = true;
            }
            return;
        }
        // the caller has gone: the other station gets what has come for it so far
        if !matches!(l.role, Role::Far) {
            let up = p.up;
            self.caller_gone(now, id);
            return self.end(id, up);
        }
        let failed = (reason == Reason::LinkFailure).then_some(l.hop);
        match &p.role {
            Role::Session(_) => {
                if failed.is_some() && !l.up {
                    self.station_away(now, l.peer);
                }
                self.back(id, &l, reason);
            }
            _ if !p.up && self.config.station(l.peer).is_some() => {
                self.take_place(now, id, l.peer);
            }
            _ if !p.up => self.refuse(id),
            _ => {
                if let (Some(hop), Some(node)) = (failed, self.config.call()) {
                    self.say(id, &format!("\r*** {node}: Link failure with {hop}\r"));
                }
                self.end(id, true);
            }
        }
    }

    /// The station has set the link up again and what was under way may be lost: a pair ends, a
    /// visitor starts at the prompt again.
    fn link_reset(&mut self, now: Clock, link: LinkId) {
        let Some(mut l) = self.links.remove(&link) else { return };
        l.out.clear();
        l.since = now.ms;
        let partner = l.partner.take();
        let convers = match &l.role {
            Role::Relay(_) => true,
            Role::Session(s) => s.convers,
            _ => false,
        };
        if convers {
            self.convers_gone(now, link);
        }
        self.mail_gone(link);
        let straight = l.session().is_some_and(|s| s.straight);
        let session = l.session().map(|s| *s = Session::new(now.ms)).is_some();
        if let Some(id) = partner {
            let visitor = self.links.get_mut(&id).is_some_and(|p| {
                p.partner = None;
                matches!(p.role, Role::Session(_))
            });
            if visitor {
                self.back(id, &l, Reason::Normal);
            } else {
                self.end(id, false);
            }
        }
        let role = &l.role;
        let trunk = if let Role::Trunk(n) = role { Some(*n) } else { None };
        self.links.insert(link, l);
        if let Some(n) = trunk {
            if let Some(t) = self.trunks.get_mut(&n) {
                t.ours = false;
            }
            self.flexnet.restarted(now.ms, n);
            return self.netrom.restarted(now.ms, n);
        }
        if straight && self.has_mailbox() {
            self.enter_mailbox(link, true);
        } else if session {
            self.greet(link);
        } else {
            self.end(link, false);
        }
    }

    /// Ends a link, `after_data`: with what waits for it. It takes nothing more. One that is
    /// ending after its data can still be ended at once.
    fn end(&mut self, link: LinkId, after_data: bool) {
        let Some(l) = self.links.get_mut(&link) else { return };
        if l.ended && (after_data || !l.ending) {
            return;
        }
        self.give_answer(link);
        let Some(l) = self.links.get_mut(&link) else { return };
        if after_data {
            l.ending = true;
            l.touched = true;
            self.update_room(link);
        } else {
            (l.ending, l.ended, l.lingers) = (false, true, None);
            l.out.clear();
            self.actions.push(Action::Disconnect { link, after_data: false });
        }
    }

    fn data(&mut self, now: Clock, link: LinkId, pid: u8, data: Vec<u8>) {
        if self.is_beyond_prompt(link) {
            return self.end(link, false);
        }
        let locked = self.is_locked_link(link);
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ended) else { return };
        if let Role::Trunk(n) = l.role {
            return self.trunk_data(now, n, pid, &data);
        }
        // (a greeting, as the station has been connected)
        if matches!(l.role, Role::Test(_)) {
            return;
        }
        if matches!(l.role, Role::Relay(_)) {
            if pid == PID_TEXT {
                self.relayed(now, link, &data);
            }
            return;
        }
        if let Some(s) = l.session() {
            s.active = now.ms;
        }
        let partner = l.partner;
        let nodes = [neighbours::PID_NETROM, neighbours::PID_FLEXNET];
        if nodes.contains(&pid) && partner.is_none() && l.session().is_some() {
            if locked {
                return;
            }
            return self.visitor_is_node(now, link, pid, &data);
        }
        match partner {
            Some(p) if self.links.get(&p).is_some_and(|p| p.up) => {
                if self.links[&p].out.len() >= FLOOD {
                    return self.end(link, false);
                }
                self.touch(now, p);
                self.push(p, pid, data);
            }
            // nothing has been promised to the caller of a pair before it is up; a visitor
            // gives the connect up
            _ => self.typed(link, pid, data),
        }
    }

    /// What goes to a visitor keeps the link from being idle, too.
    fn touch(&mut self, now: Clock, link: LinkId) {
        if let Some(s) = self.links.get_mut(&link).and_then(Link::session) {
            s.active = now.ms;
        }
    }

    /// Text for a link.
    fn say(&mut self, link: LinkId, text: &str) {
        self.send_text(link, text.as_bytes());
    }

    /// The answer to the line being carried out is complete: an answer of several lines has an
    /// empty line before it.
    fn give_answer(&mut self, link: LinkId) {
        let Some((_, text)) = self.answer.take_if(|(l, _)| *l == link) else { return };
        let lines = text.split(|b| *b == b'\r').filter(|l| !l.is_empty()).count();
        if lines > 1 && text.first() != Some(&b'\r') {
            self.empty_line(link);
        }
        let text = self.fitted(link, text);
        self.send_text(link, &text);
    }

    fn send_text(&mut self, link: LinkId, text: &[u8]) {
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ending && !l.ended) else { return };
        if let Some((_, answer)) = self.answer.as_mut().filter(|(a, _)| *a == link) {
            return answer.extend_from_slice(text);
        }
        let ends = text.iter().rev().take_while(|b| **b == b'\r').count();
        let before = if ends == text.len() { usize::from(l.tail) } else { 0 };
        l.tail = (ends + before).min(2) as u8;
        let mut text = text;
        // the lines of an answer go out together
        if let Some((PID_TEXT, last)) = l.out.back_mut() {
            let (first, rest) =
                text.split_at(text.len().min(ax25::MAX_INFO.saturating_sub(last.len())));
            last.extend_from_slice(first);
            text = rest;
        }
        l.out.extend(text.chunks(ax25::MAX_INFO).map(|t| (PID_TEXT, t.to_vec())));
        l.touched = true;
    }

    fn push(&mut self, link: LinkId, pid: u8, data: Vec<u8>) {
        let Some(l) = self.links.get_mut(&link).filter(|l| !l.ending && !l.ended) else { return };
        l.out.push_back((pid, data));
        l.touched = true;
    }

    /// Hands the core what has been put into the queues of the links.
    fn flush(&mut self, now: Clock) {
        loop {
            let touched = self
                .links
                .iter_mut()
                .filter_map(|(&id, l)| std::mem::take(&mut l.touched).then_some(id));
            let touched: Vec<_> = touched.collect();
            if touched.is_empty() {
                return;
            }
            for link in touched {
                self.flush_link(now, link);
                // lines that have waited until their answers have room
                while self.next_lines(now, link) {
                    self.flush_link(now, link);
                }
            }
        }
    }

    /// Hands the core what it takes for the link, and ends the link once nothing is left.
    fn flush_link(&mut self, now: Clock, link: LinkId) {
        self.fill_from_monitor(link);
        self.fill_from_mailbox(now, link);
        // it is to end now, or the station has taken something
        if let Some(l) = self.links.get_mut(&link).filter(|l| l.ending) {
            l.lingers = Some(now.ms + LINGER);
        }
        let Some(l) = self.links.get_mut(&link).filter(|l| l.up && !l.ended) else { return };
        while l.room > 0
            && let Some((pid, data)) = l.out.pop_front()
        {
            l.room -= 1;
            self.actions.push(Action::Send { link, pid, data });
        }
        if l.ending && l.out.is_empty() {
            l.ended = true;
            self.actions.push(Action::Disconnect { link, after_data: true });
        }
        if let Some(p) = l.partner {
            self.update_room(p);
        }
        self.update_room(link);
    }

    /// Tells the core how much the node takes from a link: as much as the link has room that
    /// its data goes to; a visitor at the prompt is held while answers wait for it. From a link
    /// that is to end after its data nothing more: nobody is left to get it, and the station is
    /// not to go on sending meanwhile.
    fn update_room(&mut self, link: LinkId) {
        let Some(l) = self.links.get(&link).filter(|l| l.up && (l.ending || !l.ended)) else {
            return;
        };
        // (between nodes both would hold each other)
        if matches!(l.role, Role::Trunk(_) | Role::Relay(_) | Role::Gone) {
            return;
        }
        let to = l.partner.and_then(|p| self.links.get(&p)).unwrap_or(l);
        // (and what a visitor has typed ahead)
        let ahead = if let Role::Session(s) = &l.role { s.ahead.len() } else { 0 };
        let waiting = to.out.len() + ahead.div_ceil(ax25::MAX_INFO);
        let takes = if l.ending { 0 } else { QUEUE.saturating_sub(waiting) };
        if l.takes != takes
            && let Some(l) = self.links.get_mut(&link)
        {
            l.takes = takes;
            self.actions.push(Action::SetRoom { link, frames: takes });
        }
    }
}

/// 24 December 2026, 14:05 in Germany.
#[cfg(test)]
const UNIX: i64 = 1_798_117_500;

#[cfg(test)]
mod net_tests;
#[cfg(test)]
mod tests;
