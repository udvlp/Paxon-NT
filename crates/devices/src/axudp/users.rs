//! The user access: AXUDP without a set other station. Stations reach it from any address, and
//! nobody has to enter them: [`Users`] remembers for each callsign where its last frame came
//! from, and frames for it go there, through the router of the user as well.
//!
//! On a UDP port with other AXUDP devices those have their stations first, the user access gets
//! what is left ([`super::shared`]). Nothing proves a callsign here, less than on the air even:
//! whoever sends under one gets its frames. Only a call with a connection keeps its address
//! while that shows a sign of life ([`HELD`]).
//!
//! With [`AxudpUsersParams::login`] the stations log in at the node, which then has the device open
//! the callsign at the address it is at ([`Device::set_login`]). The device knows the addresses, so it
//! is the one that tells who is open ([`DeviceEvent::Login`]): a call that turns up elsewhere is not.

use std::fs;
use std::io;
use std::net::SocketAddrV4;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ax25::{Callsign, Frame, FrameKind};

use super::shared::{PartnerError, Share};
use super::{Carrier, Command, DEFAULT_AX25_PARAMS, DEFAULT_PORT, REOPEN_INTERVAL};
use super::{RESOLVE_INTERVAL, decode, encode, v2};
use crate::shutdown::{CloseLimits, Handle};
use crate::{Detail, Device, DeviceEvent, DeviceStatus, EventSink, HeardFrame, sender};

/// Stations remembered at most: the one without a sign of life for longest goes first.
const MAX_USERS: usize = 1000;
/// Of them from one IP address, so that nobody pushes the others out with made-up calls.
const MAX_PER_ADDRESS: usize = 32;
/// s without a sign of life after which a station is forgotten. (Its router has long closed
/// the way, but a station with an open port of its own needs no keepalive.)
const FORGOTTEN: i64 = 24 * 3600;
/// s without a sign of life until a station gets no more beacons.
const BEACONS: i64 = 15 * 60;
/// s for which the address of a call with a connection counts after its last sign of life: more
/// than two keepalives of [`super::DEFAULT_KEEPALIVE`]. Until then frames under the call from
/// elsewhere are dropped.
const HELD: i64 = 60;
/// s without I and S frames after which a call has no connection any more, whatever its end was:
/// longer than any T3.
const LINK_IDLE: i64 = 600;

/// s without a sign of life after which a station has to log in again: its address may be
/// somebody else's by then.
const LOGIN_KEPT: i64 = 3600;
/// What stands behind a station that has logged in, in the table as text.
const LOGGED_IN: &str = "login";

/// The table is written so long after a change, and after this time anyway (its times).
const SAVE_AFTER: i64 = 60;
const SAVE_ANYWAY: i64 = 3600;
/// s between two statuses with a new number of stations.
const TELL_AFTER: i64 = 5;
/// The device thread looks this often at what is due.
const TICK: Duration = Duration::from_secs(5);

/// Settings of a user access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxudpUsersParams {
    /// The name shown after the status; empty for none.
    pub name: String,
    pub local_port: u16,
    /// Frames of a user for another one go there directly, too.
    pub direct: bool,
    /// The stations have to log in at the node.
    pub login: bool,
    /// Where the stations are kept between two runs; None: nowhere.
    pub file: Option<PathBuf>,
    /// Layer 2 parameters (see [`DEFAULT_AX25_PARAMS`]).
    pub ax25: String,
}

impl Default for AxudpUsersParams {
    fn default() -> Self {
        AxudpUsersParams {
            name: String::new(),
            local_port: DEFAULT_PORT,
            direct: false,
            login: false,
            file: None,
            ax25: DEFAULT_AX25_PARAMS.to_string(),
        }
    }
}

impl AxudpUsersParams {
    /// Shown as the radio channel's name: "AXUDP" and the device's name, "users" without one.
    /// (As those of the other AXUDP devices: the settings of PaxNet tell the devices on a UDP
    /// port apart by it.)
    pub fn radio_name(&self) -> String {
        match self.name.trim() {
            "" => "AXUDP users".to_string(),
            name => format!("AXUDP {name}"),
        }
    }

    /// As [`super::AxudpParams::radio_id`].
    pub fn radio_id(&self) -> String {
        format!("AXUDP{}", self.local_port)
    }

    /// Status text when ready: the device's name.
    pub fn ready_text(&self) -> String {
        self.name.trim().to_string()
    }

    /// The device has to be opened again for `new` (otherwise only the layer 2 parameters change).
    pub fn needs_restart(&self, new: &AxudpUsersParams) -> bool {
        let own = |p: &AxudpUsersParams| (p.local_port, p.direct, p.login);
        own(self) != own(new)
    }
}

/// A station and where it is. Times are seconds of a clock that never goes back.
#[derive(Debug, Clone, PartialEq, Eq)]
struct User {
    call: Callsign,
    address: SocketAddrV4,
    /// The last datagram, a keepalive too.
    alive: i64,
    /// The last I or S frame, until its connection ends.
    numbered: Option<i64>,
    /// It has logged in from this address.
    login: bool,
}

impl User {
    /// The call has a connection or has logged in, and its address shows signs of life: it does
    /// not move.
    fn is_held(&self, now: i64) -> bool {
        let linked = self.numbered.is_some_and(|n| now - n < LINK_IDLE);
        now - self.alive < HELD && (linked || self.login)
    }
}

/// Which station is where.
#[derive(Debug, Clone, Default)]
pub struct Users {
    list: Vec<User>,
    /// Entered, moved or forgotten since [`Self::take_change`].
    changed: bool,
    /// Only those that have logged in are more than visitors of the node.
    login: bool,
    /// The calls told as logged in, and whether that may have changed.
    told: Vec<Callsign>,
    untold: bool,
}

/// The station that has sent the frame: the last digipeater that has repeated it, else its
/// source.
fn sent_by(f: &Frame) -> Callsign {
    f.via.iter().rev().find(|d| d.repeated).map_or(f.src, |d| d.call)
}

/// The station it goes to next: the first digipeater that has not repeated it, else its
/// destination.
fn goes_to(f: &Frame) -> Callsign {
    f.via.iter().find(|d| !d.repeated).map_or(f.dest, |d| d.call)
}

/// The kinds that end a connection.
fn ends_link(kind: FrameKind) -> bool {
    matches!(kind, FrameKind::DISC | FrameKind::DM)
}

impl Users {
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether the table has changed since the last call, apart from its times.
    pub fn take_change(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Takes a frame from `from`: its sender is there from now on. False: it is to be dropped,
    /// as it is no AX.25 (the short frames between nodes neither), has no callsign one could
    /// answer to, or comes under a call that is held elsewhere.
    pub fn receive(&mut self, from: SocketAddrV4, frame: &[u8], now: i64) -> bool {
        let Some(f) = Frame::decode(frame) else { return false };
        let call = sent_by(&f);
        if !call.is_valid() || !f.src.is_valid() {
            return false;
        }
        // (a station that repeats others does not speak for one that is logged in elsewhere)
        if call != f.src
            && self.list.iter().any(|u| u.login && u.call == f.src && u.address != from)
        {
            return false;
        }
        let i = match self.list.iter().position(|u| u.call == call) {
            Some(i) if self.list[i].address == from => i,
            Some(i) if self.list[i].is_held(now) => return false,
            Some(i) => {
                self.forget(i);
                self.enter(call, from, now)
            }
            None => self.enter(call, from, now),
        };
        let user = &mut self.list[i];
        user.alive = now;
        if matches!(
            f.kind(),
            FrameKind::I | FrameKind::RR | FrameKind::RNR | FrameKind::REJ | FrameKind::SREJ
        ) {
            user.numbered = Some(now);
        } else if ends_link(f.kind()) {
            user.numbered = None;
        }
        true
    }

    /// A new entry, for which others may have to go; its place.
    fn enter(&mut self, call: Callsign, address: SocketAddrV4, now: i64) -> usize {
        let there = |u: &User| u.address.ip() == address.ip();
        if self.list.iter().filter(|u| there(u)).count() >= MAX_PER_ADDRESS {
            self.push_out(there, now);
        }
        if self.list.len() >= MAX_USERS {
            self.push_out(|_| true, now);
        }
        // (another SSID of one that has logged in there)
        let login = self.is_open(call, address);
        self.list.push(User { call, address, alive: now, numbered: None, login });
        self.changed = true;
        self.untold |= login;
        self.list.len() - 1
    }

    fn forget(&mut self, i: usize) {
        self.untold |= self.list.remove(i).login;
    }

    /// Whether the callsign has logged in at the address, with whatever SSID.
    fn is_open(&self, call: Callsign, at: SocketAddrV4) -> bool {
        self.list.iter().any(|u| u.login && u.address == at && u.call.call() == call.call())
    }

    /// The station `call` has logged in, and so its callsign at the address it is at; or the
    /// callsign is logged in no more, wherever that was.
    pub fn set_login(&mut self, call: Callsign, on: bool) {
        let at = self.list.iter().find(|u| u.call == call).map(|u| u.address);
        for u in self.list.iter_mut().filter(|u| u.call.call() == call.call()) {
            if !on || Some(u.address) == at {
                u.login = on;
            }
        }
        // (one that is not there any more has been taken for logged in)
        if on && at.is_none() && !self.told.contains(&call) {
            self.told.push(call);
        }
        self.changed = true;
        self.untold = true;
    }

    /// The calls that have logged in since the last call (true), or are logged in no more.
    pub fn take_logins(&mut self) -> Vec<(Callsign, bool)> {
        if !std::mem::take(&mut self.untold) {
            return Vec::new();
        }
        let open: Vec<Callsign> = self.list.iter().filter(|u| u.login).map(|u| u.call).collect();
        let told = std::mem::replace(&mut self.told, open.clone());
        let gone = told.iter().filter(|c| !open.contains(c)).map(|c| (*c, false));
        let new = open.iter().filter(|c| !told.contains(c)).map(|c| (*c, true));
        gone.chain(new).collect()
    }

    /// Forgets the station without a sign of life for longest `among` them, one with a
    /// connection last, and behind it those that have logged in.
    fn push_out(&mut self, among: impl Fn(&User) -> bool, now: i64) {
        let of = self.list.iter().enumerate().filter(|(_, u)| among(u));
        if let Some((i, _)) = of.min_by_key(|(_, u)| (u.login, u.is_held(now), u.alive)) {
            self.forget(i);
        }
    }

    /// A datagram without a frame: a sign of life of the stations at `from`, if there are any.
    pub fn alive(&mut self, from: SocketAddrV4, now: i64) {
        for u in self.list.iter_mut().filter(|u| u.address == from) {
            u.alive = now;
        }
    }

    /// Forgets the stations without a sign of life for long.
    pub fn sweep(&mut self, now: i64) {
        let before = self.list.len();
        self.list.retain(|u| now - u.alive < FORGOTTEN);
        self.changed |= self.list.len() != before;
        for u in self.list.iter_mut().filter(|u| u.login && now - u.alive >= LOGIN_KEPT) {
            u.login = false;
            (self.changed, self.untold) = (true, true);
        }
    }

    /// Where the frame goes, each address once: to the next station on its way; if that is not
    /// known with its SSID, to the same call with any other. A UI frame to nobody known is a
    /// beacon and goes to all heard of late. Nowhere for other frames to unknown stations. Those
    /// that are to log in first get no UI frames.
    pub fn send(&mut self, frame: &[u8], now: i64) -> Vec<SocketAddrV4> {
        let Some(f) = Frame::decode(frame) else { return Vec::new() };
        let to = goes_to(&f);
        if ends_link(f.kind()) {
            for u in self.list.iter_mut().filter(|u| u.call == to) {
                u.numbered = None;
            }
        }
        let mut known = self.addresses_of(to);
        if f.kind() == FrameKind::UI {
            if known.is_empty() {
                let open = |u: &&User| !self.login || u.login;
                let late = self.list.iter().filter(|u| now - u.alive < BEACONS);
                return each_once(late.filter(open));
            }
            known.retain(|a| !self.login || self.is_open(to, *a));
        }
        known
    }

    /// Where a frame of a user at `from` goes directly: as [`Self::send`], but no beacons, and
    /// never back. If the stations log in, only from one that has to another one.
    pub fn direct(&self, from: SocketAddrV4, frame: &[u8]) -> Vec<SocketAddrV4> {
        let Some(f) = Frame::decode(frame) else { return Vec::new() };
        if self.login && !self.is_open(sent_by(&f), from) {
            return Vec::new();
        }
        let next = goes_to(&f);
        let mut to = self.addresses_of(next);
        to.retain(|a| *a != from && (!self.login || self.is_open(next, *a)));
        to
    }

    fn addresses_of(&self, call: Callsign) -> Vec<SocketAddrV4> {
        if let Some(u) = self.list.iter().find(|u| u.call == call) {
            return vec![u.address];
        }
        each_once(self.list.iter().filter(|u| u.call.call() == call.call()))
    }

    /// The table as text, a line for each station: callsign, address, the time of its last
    /// sign of life (s since 1970), and `LOGGED_IN` if it is. `unix` is `now` on that clock.
    pub fn to_text(&self, now: i64, unix: i64) -> String {
        let line = |u: &User| {
            let (call, ssid) = (u.call.call(), u.call.ssid());
            let login = if u.login { format!(" {LOGGED_IN}") } else { String::new() };
            format!("{call}-{ssid} {} {}{login}\n", u.address, unix - (now - u.alive))
        };
        self.list.iter().map(line).collect()
    }

    /// The table of [`Self::to_text`]; lines that make no sense are passed over. `login`: the
    /// stations log in.
    pub fn from_text(text: &str, now: i64, unix: i64, login: bool) -> Users {
        let mut users = Users { login, ..Users::default() };
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let mut next = || fields.next().unwrap_or_default();
            let (call, address, time) = (Callsign::parse(next()), next().parse(), next().parse());
            let (Some(call), Ok(address), Ok(time)) = (call, address, time) else { continue };
            // (a clock that has not been set yet is before any time)
            let age = i64::max(unix.saturating_sub(time), 0);
            let known = users.list.iter().any(|u| u.call == call);
            if age < FORGOTTEN && !known && users.list.len() < MAX_USERS {
                let login = login && age < LOGIN_KEPT && fields.next() == Some(LOGGED_IN);
                users.list.push(User { call, address, alive: now - age, numbered: None, login });
                users.untold |= login;
            }
        }
        users
    }
}

fn each_once<'a>(users: impl Iterator<Item = &'a User>) -> Vec<SocketAddrV4> {
    let mut to: Vec<SocketAddrV4> = users.map(|u| u.address).collect();
    to.sort_unstable();
    to.dedup();
    to
}

/// s since 1970; 0 for a clock before.
fn unix_time() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Writes the file anew: a half one never takes the place of the one before.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("tmp");
    fs::write(&new, text)?;
    fs::rename(&new, path)
}

/// A running user access.
pub struct AxudpUsersDevice(Handle<Command>);

impl AxudpUsersDevice {
    /// Starts the device thread. It reports `Init` and `Opened` (the socket is open), then
    /// `Ready`; or `Error` and `Closed` when the socket cannot be opened. A second user access on
    /// the UDP port is an `Error` ([`Detail::UsersTaken`]) until the first one goes.
    pub fn open(params: AxudpUsersParams, events: EventSink) -> Self {
        let (tx, rx) = mpsc::channel();
        let own_tx = tx.clone();
        let name = Carrier::Udp(params.local_port).thread_name();
        let thread = name.clone();
        AxudpUsersDevice(Handle::spawn_on(
            tx,
            rx,
            name,
            events,
            move |events, rx, _| {
                run(&params, &events, rx, own_tx);
                events.send(DeviceEvent::Closed);
            },
            |events, e| events.not_started(&thread, &e),
        ))
    }

    /// How long [`Device::close`] waits for the device thread.
    pub fn set_close_limits(&mut self, limits: CloseLimits) {
        self.0.set_close_limits(limits);
    }
}

impl Device for AxudpUsersDevice {
    fn send(&self, frames: Vec<Vec<u8>>) -> bool {
        self.0.send(Command::Send(frames))
    }

    fn set_login(&self, call: ax25::Callsign, on: bool) {
        self.0.send(Command::Login(call, on));
    }

    /// The frames handed over before still go out, and the stations are kept.
    fn close(&mut self) {
        self.0.close_waking(Command::Close);
    }
}

/// As that of [`super::AxudpDevice`].
impl Drop for AxudpUsersDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// The device thread, once its socket has been opened.
struct Running<'a> {
    params: &'a AxudpUsersParams,
    events: &'a EventSink,
    tx: Sender<Command>,
    /// The socket; None after it has failed, until it is opened again.
    share: Option<Share>,
    /// The datagrams of the port come to this device.
    ready: bool,
    /// Not ready: when to try again.
    retry_at: Option<Instant>,
    users: Users,
    start: Instant,
    /// The number of stations last told, and when.
    told: (usize, i64),
    /// The table is to be written, and when it was last.
    unsaved: bool,
    saved_at: i64,
}

impl Running<'_> {
    fn now(&self) -> i64 {
        self.start.elapsed().as_secs() as i64
    }

    fn carrier(&self) -> Carrier {
        Carrier::Udp(self.params.local_port)
    }

    /// Joins the devices of the port, with a new socket if the old one has failed.
    fn join(&mut self) {
        self.retry_at = None;
        if self.share.is_none() {
            match Share::open(self.carrier(), self.tx.clone()) {
                Ok(share) => self.share = Some(share),
                Err(e) => return self.failed(self.carrier().not_open(&e)),
            }
        }
        let Some(share) = &self.share else { return };
        match share.set_users() {
            Ok(()) => {
                self.ready = true;
                self.tell();
            }
            Err(e) => {
                self.retry_at = Some(Instant::now() + RESOLVE_INTERVAL);
                match e {
                    PartnerError::Taken => {
                        let detail = Detail::UsersTaken(self.params.local_port);
                        self.events.status(DeviceStatus::Error, detail);
                    }
                    PartnerError::Reader(e) => {
                        self.events.status(DeviceStatus::Init, Detail::Text(e.to_string()));
                    }
                }
            }
        }
    }

    /// The socket has failed, or cannot be opened again: later another one.
    fn failed(&mut self, detail: Detail) {
        self.share = None;
        self.ready = false;
        self.retry_at = Some(Instant::now() + REOPEN_INTERVAL);
        self.events.status(DeviceStatus::Error, Detail::Reopening(Box::new(detail)));
    }

    /// Ready, with the number of stations known.
    fn tell(&mut self) {
        let n = self.users.len();
        self.told = (n, self.now());
        let detail = if n == 0 { Detail::None } else { Detail::Users(n) };
        self.events.status(DeviceStatus::Ready, detail);
    }

    /// What is due now.
    fn service(&mut self) {
        let now = self.now();
        self.users.sweep(now);
        self.tell_logins();
        self.unsaved |= self.users.take_change();
        if self.retry_at.is_some_and(|t| t <= Instant::now()) {
            self.join();
        }
        if self.ready && self.told.0 != self.users.len() && now - self.told.1 >= TELL_AFTER {
            self.tell();
        }
        let since = now - self.saved_at;
        if (self.unsaved && since >= SAVE_AFTER) || (!self.users.is_empty() && since >= SAVE_ANYWAY)
        {
            self.save();
        }
    }

    /// Tells who has logged in, or is no more.
    fn tell_logins(&mut self) {
        for (call, on) in self.users.take_logins() {
            self.events.send(DeviceEvent::Login { call, on });
        }
    }

    fn save(&mut self) {
        self.saved_at = self.now();
        self.unsaved = false;
        let Some(file) = &self.params.file else { return };
        if let Err(e) = write(file, &self.users.to_text(self.now(), unix_time())) {
            self.events.send(DeviceEvent::Debug(format!("{}: {e}", file.display())));
        }
    }

    fn send(&mut self, frames: &[Vec<u8>]) {
        let now = self.now();
        let Some(share) = self.share.as_ref().filter(|_| self.ready) else { return };
        for frame in frames {
            let to = self.users.send(frame, now);
            if !to.is_empty() {
                let datagram = encode(frame);
                to.iter().for_each(|a| share.send(&datagram, *a));
            }
        }
    }

    fn receive(&mut self, from: SocketAddrV4, datagram: &[u8]) {
        let now = self.now();
        // (what is no frame says that the station is there)
        self.users.alive(from, now);
        let Ok(content) = decode(datagram) else { return };
        let v2::Content::Frame(frame, signal) = v2::split(content) else { return };
        let taken = self.users.receive(from, frame, now);
        // (before the frame: the call may have moved)
        self.tell_logins();
        if !taken {
            return;
        }
        if let Some(share) = self.share.as_ref().filter(|_| self.params.direct) {
            let to = self.users.direct(from, frame);
            if !to.is_empty() {
                let datagram = encode(frame);
                to.iter().for_each(|a| share.send(&datagram, *a));
            }
        }
        let heard = signal.map(|s| HeardFrame {
            from: sender(frame),
            level: s.level,
            quality: s.quality,
            ..HeardFrame::default()
        });
        self.events.send(DeviceEvent::Frame(frame.to_vec()));
        if let Some(heard) = heard {
            self.events.send(DeviceEvent::Heard(heard));
        }
    }
}

/// The device thread.
fn run(params: &AxudpUsersParams, events: &EventSink, rx: Receiver<Command>, tx: Sender<Command>) {
    let carrier = Carrier::Udp(params.local_port);
    events.status(DeviceStatus::Init, carrier.starting());
    let share = match Share::open(carrier, tx.clone()) {
        Ok(s) => s,
        Err(e) => {
            events.status(DeviceStatus::Error, carrier.not_open(&e));
            return;
        }
    };
    let (radio_name, radio_id) = (params.radio_name(), params.radio_id());
    events.send(DeviceEvent::Opened { radio_name, radio_id });

    let kept = params.file.as_ref().and_then(|f| fs::read_to_string(f).ok()).unwrap_or_default();
    let mut dev = Running {
        params,
        events,
        tx,
        share: Some(share),
        ready: false,
        retry_at: None,
        users: Users::from_text(&kept, 0, unix_time(), params.login),
        start: Instant::now(),
        told: (0, 0),
        unsaved: false,
        saved_at: 0,
    };
    dev.tell_logins();
    dev.join();
    loop {
        match rx.recv_timeout(TICK) {
            Ok(Command::Send(frames)) => dev.send(&frames),
            Ok(Command::Datagram(from, datagram)) => dev.receive(from, &datagram),
            Ok(Command::Login(call, on)) => dev.users.set_login(call, on),
            Ok(Command::Failed(error)) => dev.failed(carrier.failed(error)),
            Ok(Command::Free) if !dev.ready => dev.join(),
            Ok(Command::Close) | Err(RecvTimeoutError::Disconnected) => break,
            // (the others are for a device with one other station)
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
        }
        dev.service();
    }
    // (an empty table replaces one with stations)
    if dev.unsaved || !dev.users.is_empty() {
        dev.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ax25::{Control, Digi};
    use std::net::Ipv4Addr;

    fn at(s: &str) -> SocketAddrV4 {
        s.parse().unwrap()
    }

    fn call(s: &str) -> Callsign {
        Callsign::parse(s).unwrap()
    }

    /// A frame "SRC>DEST" or "SRC>DEST,DIGI*,DIGI".
    fn frame(path: &str, control: Control) -> Vec<u8> {
        let (src, rest) = path.split_once('>').unwrap();
        let mut rest = rest.split(',');
        let dest = call(rest.next().unwrap());
        let digi =
            |d: &str| Digi { call: call(d.trim_end_matches('*')), repeated: d.ends_with('*') };
        let via = rest.map(digi).collect();
        Frame { dest, src: call(src), via, control, v2: true, ..Frame::default() }.encode()
    }

    fn unnumbered(path: &str, kind: FrameKind) -> Vec<u8> {
        let ctl = match kind {
            FrameKind::SABM => 0x2F,
            FrameKind::DISC => 0x43,
            FrameKind::UI => 0x03,
            _ => panic!("{kind:?}"),
        };
        frame(path, Control::from_byte(ctl))
    }

    fn sabm(path: &str) -> Vec<u8> {
        unnumbered(path, FrameKind::SABM)
    }

    fn ui(path: &str) -> Vec<u8> {
        unnumbered(path, FrameKind::UI)
    }

    fn rr(path: &str) -> Vec<u8> {
        frame(path, Control::from_byte(0x01))
    }

    const A: &str = "10.0.0.1:1000";
    const B: &str = "10.0.0.2:2000";
    const C: &str = "10.0.0.3:3000";

    #[test]
    fn frames_go_to_where_the_call_was_last_heard() {
        let mut u = Users::default();
        assert!(u.send(&sabm("DB0NOD>DL1ABC"), 0).is_empty(), "unknown");
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert!(u.receive(at(B), &sabm("DL2XYZ>DB0NOD"), 0));
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC"), 1), [at(A)]);
        // the router has given it another port
        let moved = at("10.0.0.1:1001");
        assert!(u.receive(moved, &sabm("DL1ABC>DB0NOD"), 2));
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC"), 3), [moved]);
        assert_eq!(u.len(), 2);
    }

    /// The exact SSID first, else all of the call, each address once.
    #[test]
    fn another_ssid_reaches_the_station_too() {
        let mut u = Users::default();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC-5"), 0), [at(A)]);
        assert!(u.receive(at(A), &sabm("DL1ABC-1>DB0NOD"), 0));
        assert!(u.receive(at(B), &sabm("DL1ABC-2>DB0NOD"), 0));
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC-5"), 0), [at(A), at(B)]);
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC-2"), 0), [at(B)]);
    }

    /// Who has sent it is the last digipeater that repeated it, and it goes to the next one.
    #[test]
    fn digipeaters_on_the_way() {
        let mut u = Users::default();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD,DB0DIG*,DB0XYZ"), 0));
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC,DB0DIG"), 0), [at(A)]);
        assert!(u.send(&sabm("DB0NOD>DL1ABC"), 0).is_empty(), "heard over the digipeater only");
        assert!(u.send(&sabm("DB0NOD>DB0DIG,DB0XYZ"), 0).is_empty());
        // (it has repeated it)
        assert_eq!(u.send(&sabm("DB0NOD>DB0DIG,DB0XYZ*"), 0), [at(A)]);
    }

    #[test]
    fn beacons_go_to_all_heard_of_late() {
        let mut u = Users::default();
        for (from, path) in
            [(A, "DL1ABC>CQ"), (A, "DL1ABC-1>CQ"), (B, "DL2XYZ>CQ"), (C, "DL3AAA>CQ")]
        {
            assert!(u.receive(at(from), &ui(path), 0));
        }
        assert_eq!(u.send(&ui("DB0NOD>QST"), 10), [at(A), at(B), at(C)]);
        assert_eq!(u.send(&ui("DB0NOD>DL2XYZ"), 10), [at(B)], "to one of them");
        // a keepalive is a sign of life, one from another port none
        u.alive(at(B), BEACONS);
        u.alive(at("10.0.0.3:1"), BEACONS);
        assert_eq!(u.send(&ui("DB0NOD>QST"), BEACONS + 1), [at(B)]);
        assert_eq!(u.send(&sabm("DB0NOD>DL1ABC"), BEACONS + 1), [at(A)], "still known");
        u.sweep(FORGOTTEN);
        assert_eq!(u.len(), 1);
    }

    #[test]
    fn a_call_with_a_connection_keeps_its_address() {
        let mut u = Users::default();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert!(u.receive(at(A), &rr("DL1ABC>DB0NOD"), 1));
        assert!(!u.receive(at(B), &sabm("DL1ABC>DB0NOD"), 30), "held");
        assert_eq!(u.send(&rr("DB0NOD>DL1ABC"), 30), [at(A)]);
        // its keepalives hold it, but only while the connection does something
        u.alive(at(A), 80);
        assert!(!u.receive(at(B), &rr("DL1ABC>DB0NOD"), 130));
        assert!(u.receive(at(B), &rr("DL1ABC>DB0NOD"), 80 + HELD), "no sign of life any more");
        assert_eq!(u.send(&rr("DB0NOD>DL1ABC"), 141), [at(B)]);
        u.alive(at(B), 140 + LINK_IDLE);
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 141 + LINK_IDLE), "link long gone");
        // the end of the connection from either side frees it at once
        for ends in [true, false] {
            let now = 2000;
            let mut u = Users::default();
            assert!(u.receive(at(A), &rr("DL1ABC>DB0NOD"), now));
            if ends {
                assert!(u.receive(at(A), &unnumbered("DL1ABC>DB0NOD", FrameKind::DISC), now));
            } else {
                u.send(&unnumbered("DB0NOD>DL1ABC", FrameKind::DISC), now);
            }
            assert!(u.receive(at(B), &sabm("DL1ABC>DB0NOD"), now));
        }
    }

    #[test]
    fn users_reach_each_other_directly() {
        let mut u = Users::default();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert!(u.receive(at(B), &sabm("DL2XYZ>DB0NOD"), 0));
        assert_eq!(u.direct(at(A), &sabm("DL1ABC>DL2XYZ")), [at(B)]);
        assert!(u.direct(at(A), &sabm("DL1ABC>DB0NOD")).is_empty());
        assert!(u.direct(at(A), &sabm("DL1ABC>DL2XYZ,DB0NOD")).is_empty(), "over the node");
        assert!(u.direct(at(A), &ui("DL1ABC>CQ")).is_empty(), "no beacons");
        assert!(u.direct(at(A), &sabm("DL1ABC>DL1ABC-3")).is_empty(), "never back");
    }

    fn logging_in() -> Users {
        Users { login: true, ..Users::default() }
    }

    /// Who has logged in is open at the address it is at, with every SSID, and nowhere else.
    #[test]
    fn a_login_holds_for_the_address() {
        let (alone, other) = (call("DL1ABC"), call("DL1ABC-7"));
        let mut u = logging_in();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert_eq!(u.take_logins(), []);
        u.set_login(alone, true);
        assert_eq!(u.take_logins(), [(alone, true)]);
        assert!(u.receive(at(A), &sabm("DL1ABC-7>DB0NOD"), 1));
        assert_eq!(u.take_logins(), [(other, true)]);
        // somebody else under its call, and under another SSID of it
        assert!(!u.receive(at(B), &sabm("DL1ABC>DB0NOD"), 30), "held without a connection");
        assert!(u.receive(at(B), &sabm("DL1ABC-9>DB0NOD"), 30));
        assert_eq!(u.take_logins(), []);
        // ... or as a digipeater for it
        assert!(!u.receive(at(B), &sabm("DL1ABC>DB0NOD,DL2XYZ*"), 30));
        // it has gone: the call moves, and is open no more
        assert!(u.receive(at(B), &sabm("DL1ABC>DB0NOD"), 1 + HELD));
        assert_eq!(u.take_logins(), [(alone, false)]);
        // the owner is back where another SSID is still logged in
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 2 + HELD));
        assert_eq!(u.take_logins(), [(alone, true)]);
        // the password is another one now
        u.set_login(alone, false);
        let mut told = u.take_logins();
        told.sort();
        assert_eq!(told, [(alone, false), (other, false)]);
        // one that is not there is not logged in
        u.set_login(call("DL3AAA"), true);
        assert_eq!(u.take_logins(), [(call("DL3AAA"), false)]);
    }

    #[test]
    fn a_login_ends_and_is_kept() {
        let mut u = logging_in();
        assert!(u.receive(at(A), &sabm("DL1ABC>DB0NOD"), 0));
        assert!(u.receive(at(B), &sabm("DL2XYZ>DB0NOD"), 0));
        u.set_login(call("DL1ABC"), true);
        u.take_logins();
        let text = u.to_text(10, 1_000_000);
        assert!(text.starts_with("DL1ABC-0 10.0.0.1:1000 999990 login\nDL2XYZ-0 "), "{text}");
        let open = |unix, login| Users::from_text(&text, 0, unix, login).take_logins();
        assert_eq!(open(1_000_100, true), [(call("DL1ABC"), true)]);
        assert_eq!(open(1_000_100, false), [], "nobody has to log in");
        assert_eq!(open(1_000_000 + LOGIN_KEPT, true), []);
        u.alive(at(A), 100);
        u.sweep(99 + LOGIN_KEPT);
        assert_eq!(u.take_logins(), []);
        u.sweep(100 + LOGIN_KEPT);
        assert_eq!(u.take_logins(), [(call("DL1ABC"), false)]);
        assert_eq!(u.len(), 2, "still known");
    }

    /// Without a login a station gets what is for its connection, and nothing else.
    #[test]
    fn what_goes_to_stations_not_logged_in() {
        let mut u = logging_in();
        for (from, path) in [(A, "DL1ABC>DB0NOD"), (B, "DL2XYZ>DB0NOD"), (C, "DL3AAA>DB0NOD")] {
            assert!(u.receive(at(from), &sabm(path), 0));
        }
        assert_eq!(u.send(&rr("DB0NOD>DL1ABC"), 1), [at(A)]);
        assert!(u.send(&ui("DB0NOD>QST"), 1).is_empty());
        assert!(u.send(&ui("DL9ZZZ>DL1ABC"), 1).is_empty());
        assert!(u.direct(at(A), &sabm("DL1ABC>DL2XYZ")).is_empty());
        u.set_login(call("DL1ABC"), true);
        assert_eq!(u.send(&ui("DB0NOD>QST"), 1), [at(A)]);
        assert_eq!(u.send(&ui("DL9ZZZ>DL1ABC"), 1), [at(A)]);
        assert!(u.direct(at(A), &sabm("DL1ABC>DL2XYZ")).is_empty());
        assert!(u.direct(at(B), &sabm("DL2XYZ>DL1ABC")).is_empty());
        u.set_login(call("DL2XYZ"), true);
        assert_eq!(u.direct(at(A), &sabm("DL1ABC>DL2XYZ")), [at(B)]);
    }

    #[test]
    fn what_is_dropped() {
        let mut u = Users::default();
        assert!(!u.receive(at(A), &[], 0));
        assert!(!u.receive(at(A), &[0x00, 0x07, 0x92, 0x24, 0x21, 0x86, 0x13, 0x01], 0), "short");
        let mut bad = sabm("DL1ABC>DB0NOD");
        bad[8] = b'_' << 1;
        assert!(!u.receive(at(A), &bad, 0));
        assert!(u.is_empty());
        assert!(u.send(&[1, 2, 3], 0).is_empty());
    }

    /// Made-up calls from one address push out only each other, and a full table the oldest.
    #[test]
    fn the_table_has_its_limits() {
        let mut u = Users::default();
        assert!(u.receive(at(A), &rr("DL1ABC>DB0NOD"), 0));
        for n in 0..200 {
            assert!(u.receive(at(B), &sabm(&format!("X{n}>DB0NOD")), 1 + n));
        }
        assert_eq!(u.len(), 1 + MAX_PER_ADDRESS);
        assert_eq!(u.send(&rr("DB0NOD>DL1ABC"), 200), [at(A)]);
        assert_eq!(u.send(&sabm("DB0NOD>X199"), 200), [at(B)]);
        assert!(u.send(&sabm("DB0NOD>X0"), 200).is_empty());
        for n in 0..2 * MAX_USERS as u32 {
            let from = SocketAddrV4::new(Ipv4Addr::from(0x0B00_0000 + n), 1);
            assert!(u.receive(from, &sabm(&format!("Y{n}>DB0NOD")), 300));
        }
        assert_eq!(u.len(), MAX_USERS);
        assert!(u.send(&sabm("DB0NOD>DL1ABC"), 300).is_empty());
    }

    #[test]
    fn kept_between_two_runs() {
        let mut u = Users::default();
        assert!(!u.take_change());
        assert!(u.receive(at(A), &rr("DL1ABC-7>DB0NOD"), 100));
        assert!(u.receive(at(B), &sabm("DL2XYZ>DB0NOD"), 50));
        assert!(u.take_change() && !u.take_change());
        u.receive(at(A), &rr("DL1ABC-7>DB0NOD"), 110);
        assert!(!u.take_change(), "its time alone");
        let text = u.to_text(150, 1_000_000);
        assert_eq!(text, "DL1ABC-7 10.0.0.1:1000 999960\nDL2XYZ-0 10.0.0.2:2000 999900\n");
        // an hour later
        let mut later = Users::from_text(&text, 0, 1_003_600, false);
        assert_eq!(later.send(&sabm("DB0NOD>DL1ABC-7"), 0), [at(A)]);
        assert_eq!(later.list[1].alive, -3700);
        assert!(later.receive(at(C), &sabm("DL1ABC-7>DB0NOD"), 0), "its connection is gone");
        // long after, and before the clock is set
        assert_eq!(Users::from_text(&text, 0, 1_000_000 + FORGOTTEN, false).len(), 0);
        assert_eq!(Users::from_text(&text, 0, 0, false).list[0].alive, 0);
        let junk = "\nDL1ABC\nDL1ABC 1.2.3.4 5\n_ 1.2.3.4:5 6\nDL1ABC-1 1.2.3.4:5 6 more\n";
        assert_eq!(Users::from_text(junk, 0, 6, false).len(), 1);
    }

    #[test]
    fn names_of_the_port() {
        let p = AxudpUsersParams::default();
        assert_eq!((p.radio_name().as_str(), p.radio_id().as_str()), ("AXUDP users", "AXUDP10093"));
        let named = AxudpUsersParams { name: " Zugang ".into(), ..p.clone() };
        assert_eq!(
            (named.radio_name().as_str(), named.ready_text().as_str()),
            ("AXUDP Zugang", "Zugang")
        );
        assert!(!p.needs_restart(&named));
        assert!(p.needs_restart(&AxudpUsersParams { direct: true, ..p.clone() }));
        assert!(p.needs_restart(&AxudpUsersParams { login: true, ..p.clone() }));
        assert!(p.needs_restart(&AxudpUsersParams { local_port: 1, ..p.clone() }));
    }
}
