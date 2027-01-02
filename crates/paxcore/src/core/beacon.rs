//! The beacons: texts sent as UI frames again and again, those of the program and those of
//! PaxNet in one list ([`Command::PutBeacon`](crate::Command::PutBeacon)). The program keeps
//! the list ([`Extensions::beacons_changed`](crate::Extensions::beacons_changed)); after a new
//! start only those go on that are to ([`BeaconSettings::restart`]).
//!
//! A beacon that is due soon goes along with whatever is sent on its port before
//! ([`Core::beacon_rides`]): it needs no transmission of its own then.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use config::{BeaconSettings, MAX_BEACONS};

use super::node_lines::beacon_of_line;
use super::node_ports::{Numbered, place_of};
use super::{Core, Layer};
use crate::RadioId;
use crate::api::{BEACON_MAX_TEXT, Beacon, BeaconInfo, BeaconState, Event};
use crate::beacon_text::{self, Values, literal, plain};
use crate::ids::PortId;
use crate::say::Say;
use crate::text;

/// After the start of the core the first ones go out so late, each then in its own time.
const FIRST: Duration = Duration::from_secs(60);
/// A beacon goes along with other frames so long before its time at most, and at most this
/// part of its interval.
const MAX_EARLY: Duration = Duration::from_secs(30);
const EARLY_PART: u32 = 10;

/// A beacon of the list.
struct Entry {
    id: u32,
    beacon: BeaconSettings,
    /// When it goes out next; None: it is switched off.
    next: Option<Instant>,
    /// It is due, but none of its channels is ready: it goes out once one is.
    waiting: bool,
    /// The file it names that was not there when it was to go out last.
    missing: Option<String>,
    last: Option<Instant>,
    sent: u32,
    /// The ports it has gone out on before its time.
    early: BTreeSet<PortId>,
}

/// The beacons with their numbers.
#[derive(Default)]
pub(super) struct Beacons {
    all: Vec<Entry>,
    /// The number given last.
    number: u32,
    /// A client that knows only one has been told of it ([`Event::Beacon`]).
    told: bool,
}

/// Where a beacon goes out: the places of the ports, and which of their radio ports.
type Targets = Vec<(usize, Option<RadioId>)>;

impl Beacons {
    /// The list as it was kept at the time `now`: the start of the core.
    pub(super) fn new(kept: Vec<BeaconSettings>, now: Instant) -> Beacons {
        let mut b = Beacons::default();
        for mut beacon in kept {
            beacon.active &= beacon.restart;
            b.add(beacon, now + FIRST);
        }
        b
    }

    fn add(&mut self, beacon: BeaconSettings, first: Instant) {
        self.number += 1;
        self.all.push(Entry {
            id: self.number,
            next: beacon.active.then_some(first),
            beacon,
            waiting: false,
            missing: None,
            last: None,
            sent: 0,
            early: BTreeSet::new(),
        });
    }

    /// The one that a client that knows only one is shown: the first of the program that
    /// repeats.
    fn first(&self) -> Option<&Entry> {
        self.all.iter().find(|e| e.next.is_some() && !e.beacon.call.is_empty())
    }
}

/// The beacon as a line ([`node::Beacon`]); None: its port is not there.
fn line_of(b: &BeaconSettings, ports: &[Numbered]) -> Option<String> {
    let port = if b.channel == BeaconSettings::ALL {
        b.channel.clone()
    } else {
        let on = ports.iter().find(|p| p.info.is_in(std::slice::from_ref(&b.channel)));
        on?.number.to_string()
    };
    let text = b.text.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(format!("{} {port} {} :{text}", b.minutes, b.destination))
}

impl Entry {
    fn interval(&self) -> Duration {
        Duration::from_secs(60 * u64::from(self.beacon.minutes))
    }

    /// How long before its time it may go along with other frames.
    fn early_by(&self) -> Duration {
        (self.interval() / EARLY_PART).min(MAX_EARLY)
    }

    /// Other settings; one that goes on keeps its time.
    fn change(&mut self, beacon: BeaconSettings, now: Instant) {
        if self.beacon == beacon && self.next.is_some() == beacon.active {
            return;
        }
        self.beacon = beacon;
        self.missing = None;
        self.early.clear();
        self.next = match self.next {
            _ if !self.beacon.active => None,
            Some(next) => Some(next.min(now + self.interval())),
            None => Some(now),
        };
        self.waiting &= self.next.is_some();
    }
}

impl Core {
    /// Changes the beacon `id`, or adds one (0). One switched on goes out at once.
    pub(super) fn put_beacon(&mut self, id: u32, mut beacon: BeaconSettings) {
        beacon.normalize();
        if !self.beacon_is_right(&beacon) {
            return;
        }
        let now = self.now.at;
        let full = self.beacons.all.len() >= MAX_BEACONS;
        match self.beacons.all.iter_mut().find(|e| e.id == id) {
            Some(e) => e.change(beacon, now),
            // (one that another client has deleted meanwhile is not there again)
            None if id != 0 || full => {}
            None => self.beacons.add(beacon, now),
        }
        self.beacons_changed("");
    }

    pub(super) fn delete_beacon(&mut self, id: u32) {
        self.beacons.all.retain(|e| e.id != id);
        self.beacons_changed("");
    }

    /// Sends a beacon once.
    pub(super) fn send_beacon(&mut self, mut beacon: BeaconSettings) {
        beacon.normalize();
        if !self.beacon_is_right(&beacon) {
            return;
        }
        let to = self.beacon_targets(&beacon);
        let text = if to.is_empty() {
            let named = Some(&beacon.channel).filter(|c| *c != BeaconSettings::ALL);
            self.no_ui_port(named.map_or("", |c| c))
        } else {
            match self.beacon_data(&beacon) {
                Ok(data) => return self.beacon_out(&beacon, to, &data),
                Err(file) => self.ext.say(&Say::NoBeaconFile(file)),
            }
        };
        self.events.push(Event::Message { text });
    }

    /// Whether it has a sender and a destination; what it lacks is told.
    fn beacon_is_right(&mut self, b: &BeaconSettings) -> bool {
        let wrong = if ax25::parse_path(&b.destination).is_none() {
            Say::NoUiDestination
        } else if !b.call.is_empty() && ax25::Callsign::parse(&b.call).is_none() {
            Say::NoUiMyCall
        } else {
            return true;
        };
        self.events.push(Event::Message { text: self.ext.say(&wrong) });
        false
    }

    /// The list has changed: to be kept, and told to all. `by`: the sysop of PaxNet.
    fn beacons_changed(&mut self, by: &str) {
        self.save_beacons(by);
        self.refresh_node();
        self.send_beacons();
        self.tell_beacons();
    }

    #[cfg(test)]
    pub(super) fn beacons_kept(&self) -> Vec<BeaconSettings> {
        self.beacons.all.iter().map(|e| e.beacon.clone()).collect()
    }

    /// Has the list written.
    pub(super) fn save_beacons(&self, by: &str) {
        let all = self.beacons.all.iter().map(|e| e.beacon.clone()).collect();
        self.ext.beacons_changed(by, all);
    }

    /// The port `old` ([`crate::PortInfo::node_id`]) is called `new` now: its beacons go on there.
    /// They are not written.
    pub(super) fn rename_beacons(&mut self, old: &str, new: &str) {
        let mut any = false;
        for e in self.beacons.all.iter_mut().filter(|e| e.beacon.channel == old) {
            e.beacon.channel = new.to_string();
            any = true;
        }
        if any {
            self.refresh_node();
            self.tell_beacons();
        }
    }

    fn tell_beacons(&mut self) {
        let beacons = self.beacon_list();
        self.events.push(Event::Beacons { beacons });
        let state = self.beacon_state();
        if std::mem::replace(&mut self.beacons.told, state.is_some()) || state.is_some() {
            self.events.push(Event::Beacon { state });
        }
    }

    /// The beacons as they are now, for the clients.
    pub(super) fn beacon_list(&self) -> Vec<BeaconInfo> {
        let secs = |d: Duration| d.as_secs_f64().ceil() as u32;
        let info = |e: &Entry| BeaconInfo {
            id: e.id,
            beacon: BeaconSettings { active: e.next.is_some(), ..e.beacon.clone() },
            next: e.next.map(|t| secs(t.saturating_duration_since(self.now.at))),
            last: e.last.map(|t| secs(self.now.at.saturating_duration_since(t))),
            waiting: e.waiting,
            missing: e.missing.clone(),
            sent: e.sent,
        };
        self.beacons.all.iter().map(info).collect()
    }

    // -----------------------------------------------------------------------------------------
    // Clients that know only one beacon

    /// The first one that repeats, as a client of before knows it.
    pub(super) fn beacon_state(&self) -> Option<BeaconState> {
        let e = self.beacons.first()?;
        let next = e.next?.saturating_duration_since(self.now.at).as_secs_f64().ceil() as u32;
        let b = &e.beacon;
        let beacon = Beacon {
            radio: b.channel.clone(),
            my_call: b.call.clone(),
            destination: b.destination.clone(),
            text: plain(&b.text),
            minutes: b.minutes,
        };
        Some(BeaconState { beacon, next, waiting: e.waiting, sent: e.sent })
    }

    /// Such a client sends a beacon once, starts one in place of the one it knows, or ends
    /// that one.
    pub(super) fn set_beacon(&mut self, beacon: Option<Beacon>) {
        let shown = self.beacons.first().map(|e| (e.id, e.beacon.clone()));
        let Some(b) = beacon else {
            if let Some((id, b)) = shown {
                self.put_beacon(id, BeaconSettings { active: false, ..b });
            }
            return;
        };
        let new = BeaconSettings {
            channel: b.radio,
            call: b.my_call,
            destination: b.destination,
            text: literal(&b.text),
            minutes: b.minutes,
            active: true,
            restart: shown.as_ref().is_some_and(|(_, b)| b.restart),
        };
        if new.call.trim().is_empty() {
            let text = self.ext.say(&Say::NoUiMyCall);
            return self.events.push(Event::Message { text });
        }
        if b.minutes == 0 {
            return self.send_beacon(new);
        }
        if !self.beacon_is_right(&new) {
            return;
        }
        // (the same one started again and again is one)
        let same = |e: &&Entry| {
            let (a, b) = (&e.beacon, &new);
            (&a.channel, &a.call, &a.destination, &a.text)
                == (&b.channel, &b.call, &b.destination, &b.text)
        };
        let id = shown.map(|s| s.0).or_else(|| self.beacons.all.iter().find(same).map(|e| e.id));
        if let Some(e) = self.beacons.all.iter_mut().find(|e| Some(e.id) == id) {
            // (it goes out now)
            e.next = None;
        }
        self.put_beacon(id.unwrap_or(0), new);
    }

    // -----------------------------------------------------------------------------------------
    // Sending

    /// Where it goes out now; none: its channel is not ready, or PaxNet does not run.
    fn beacon_targets(&self, b: &BeaconSettings) -> Targets {
        let node = self.node.as_ref().map(|h| h.node().config());
        let frame_ports = self.ports.iter().enumerate().filter_map(|(i, p)| match &p.layer {
            Layer::Frame(f) if p.running && !self.is_lent(p.no) => Some((i, p, f)),
            _ => None,
        });
        if b.call.is_empty() {
            let Some(node) = node.filter(|c| c.call().is_some()) else { return Vec::new() };
            let named = |info: &crate::PortInfo| {
                b.channel == BeaconSettings::ALL || info.is_in(std::slice::from_ref(&b.channel))
            };
            let on = frame_ports
                .filter(|(_, p, _)| node.port(node::Port(p.no.0)).is_some())
                .filter(|(_, p, _)| p.info.as_ref().is_some_and(named));
            let radios = self.numbered_radios();
            let of_devices = node.ports.iter().map(|p| place_of(p.port)).filter_map(|at| {
                let r = radios.iter().find(|r| (r.port, r.radio) == at && named(&r.info))?;
                Some((self.port_index(r.port)?, r.radio))
            });
            return on.map(|(i, ..)| (i, None)).chain(of_devices).collect();
        }
        if b.channel == BeaconSettings::ALL {
            return frame_ports
                .filter(|(.., f)| !f.is_node_only())
                .map(|(i, ..)| (i, None))
                .collect();
        }
        Vec::from_iter(self.radio_target(&b.channel))
    }

    /// The callsign it is sent under.
    fn beacon_call(&self, b: &BeaconSettings) -> String {
        if !b.call.is_empty() {
            return b.call.clone();
        }
        let node = self.node.as_ref().and_then(|h| h.node().config().call());
        node.map(|c| c.to_string()).unwrap_or_default()
    }

    /// Its text as it goes out now. Err: the file that is not there.
    fn beacon_data(&self, b: &BeaconSettings) -> Result<Vec<u8>, String> {
        let values = Values {
            wall: self.now.wall,
            utc: self.now.utc,
            version: &self.settings.version,
            uptime: self.clock().ms,
            call: &self.beacon_call(b),
            mail: &self.node.as_ref().map(|h| h.node().mail_waits_for()).unwrap_or_default(),
        };
        let text = beacon_text::expand(&b.text, &values, |file| self.ext.beacon_line(file))?;
        let mut data = text::encode(&text);
        data.truncate(BEACON_MAX_TEXT);
        Ok(data)
    }

    fn beacon_out(&mut self, b: &BeaconSettings, to: Targets, data: &[u8]) {
        let call = self.beacon_call(b);
        for (pi, radio) in to {
            self.ports[pi].layer().send_ui(radio, &call, &b.destination, data);
        }
    }

    /// Sends the beacons that are due.
    pub(super) fn run_beacons(&mut self) {
        if self.send_beacons() {
            self.tell_beacons();
        }
    }

    /// The same; whether there is something to tell.
    fn send_beacons(&mut self) -> bool {
        let now = self.now.at;
        let mut any = false;
        for i in 0..self.beacons.all.len() {
            let e = &self.beacons.all[i];
            if e.next.is_none_or(|t| t > now) {
                continue;
            }
            let b = e.beacon.clone();
            let mut to = self.beacon_targets(&b);
            if to.is_empty() {
                // (told once)
                any |= !std::mem::replace(&mut self.beacons.all[i].waiting, true);
                continue;
            }
            any = true;
            to.retain(|(pi, _)| !self.beacons.all[i].early.contains(&self.ports[*pi].no));
            let data = if to.is_empty() { Ok(Vec::new()) } else { self.beacon_data(&b) };
            let e = &mut self.beacons.all[i];
            e.waiting = false;
            e.next = Some(now + e.interval());
            e.early.clear();
            e.missing = data.as_ref().err().cloned();
            if let Ok(data) = data {
                e.sent += 1;
                if !to.is_empty() {
                    e.last = Some(now);
                }
                self.beacon_out(&b, to, &data);
            }
        }
        any
    }

    /// When a beacon needs a round; those that wait for their channel are looked at in every
    /// round.
    pub(super) fn beacon_timer(&self) -> Option<Instant> {
        self.beacons.all.iter().filter(|e| !e.waiting).filter_map(|e| e.next).min()
    }

    /// Before port `pi` sends: the beacons that are due there soon go along with the frames of
    /// the round, in the same transmission. They do not go out there again when their time
    /// comes.
    pub(super) fn beacon_rides(&mut self, pi: usize) {
        let now = self.now.at;
        let no = self.ports[pi].no;
        let soon = |e: &Entry| {
            e.next.is_some_and(|t| t > now && t <= now + e.early_by()) && !e.early.contains(&no)
        };
        let riders: Vec<usize> = (0..self.beacons.all.len())
            .filter(|&i| soon(&self.beacons.all[i]))
            .filter(|&i| {
                let to = self.beacon_targets(&self.beacons.all[i].beacon);
                to.iter().any(|(p, _)| *p == pi)
            })
            .collect();
        if riders.is_empty() || !self.ports[pi].frame().is_some_and(|f| f.is_sending()) {
            return;
        }
        for i in riders {
            let b = self.beacons.all[i].beacon.clone();
            if let Ok(data) = self.beacon_data(&b) {
                self.beacon_out(&b, vec![(pi, None)], &data);
                let e = &mut self.beacons.all[i];
                e.early.insert(no);
                e.last = Some(now);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // The prompt of PaxNet

    /// The beacons PaxNet sends as lines ([`node::Beacon`]), with their numbers here. Those that
    /// are switched off and those on a port that is not there have none.
    fn beacon_lines(&self) -> Vec<(u32, String)> {
        let ports = self.numbered();
        let on = self.beacons.all.iter().filter(|e| e.next.is_some());
        let of_node = on.filter(|e| e.beacon.call.is_empty());
        of_node.filter_map(|e| Some((e.id, line_of(&e.beacon, &ports)?))).collect()
    }

    /// The same as PaxNet takes them.
    pub(super) fn node_beacons(&self) -> Vec<node::Beacon> {
        let lines = self.beacon_lines();
        lines.iter().filter_map(|(_, l)| node::Beacon::parse(&text::encode(l))).collect()
    }

    /// The lines of the beacons for the sysop.
    pub(super) fn read_beacons(&self) -> String {
        let lines: Vec<String> = self.beacon_lines().into_iter().map(|l| l.1).collect();
        lines.join("\n")
    }

    /// The sysop `by` writes the lines anew. A beacon whose line has not changed goes on as it is.
    pub(super) fn write_beacons(&mut self, by: &str, lines: &[String]) -> Result<(), String> {
        let ports = self.numbered();
        let mut there = self.beacon_lines();
        let mut new = Vec::new();
        for l in lines {
            let port = |n| ports.iter().find(|p| p.number == n).map(|p| p.info.node_id());
            let b =
                beacon_of_line(l, port).ok_or(format!("nothing changed, not understood: {l}"))?;
            match there.iter().position(|t| Some(&t.1) == line_of(&b, &ports).as_ref()) {
                Some(i) => drop(there.remove(i)),
                None => new.push(b),
            }
        }
        if there.is_empty() && new.is_empty() {
            return Ok(());
        }
        let left = self.beacons.all.len() - there.len();
        if left + new.len() > MAX_BEACONS {
            return Err("too many lines, nothing changed".into());
        }
        self.beacons.all.retain(|e| there.iter().all(|t| t.0 != e.id));
        for b in new {
            self.beacons.add(b, self.now.at + FIRST);
        }
        self.beacons_changed(by);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::testing::{TestCore, TestNet};
    use crate::{Command, LoopbackPort, MyCall, OutputKind, Settings};

    const MIN: Duration = Duration::from_secs(60);

    /// The beacons kept, and those written since the last look with who has changed them.
    #[derive(Default)]
    struct Kept(Vec<BeaconSettings>, Mutex<Vec<(String, Vec<BeaconSettings>)>>);

    impl crate::Extensions for Kept {
        fn kept_beacons(&self) -> Vec<BeaconSettings> {
            self.0.clone()
        }

        fn beacons_changed(&self, call: &str, beacons: Vec<BeaconSettings>) {
            self.1.lock().unwrap().push((call.into(), beacons));
        }

        fn beacon_line(&self, file: &str) -> Option<String> {
            (file == "wx.txt").then(|| "7 °C".into())
        }
    }

    /// The core with ports 1 and 2 ("near0", "near1") and what is heard behind them.
    struct Bed {
        net: TestNet,
        core: TestCore,
        ext: Arc<Kept>,
        far: Vec<TestCore>,
    }

    impl Bed {
        fn new(kept: Vec<BeaconSettings>) -> Bed {
            let net = TestNet::new();
            let ext = Arc::new(Kept(kept, Mutex::default()));
            let my_calls = vec![MyCall::new("DL1OWN", &[0])];
            let settings = Settings { my_calls, version: "4.0.1".into(), ..Settings::default() };
            let core = net.core(settings, ext.clone());
            let mut far = Vec::new();
            for (no, near) in [(1, "near0"), (2, "near1")] {
                let other = net.core(Settings::default(), Arc::new(crate::NoExtensions));
                let (a, b, _) = LoopbackPort::pair(near, "far");
                for (c, no, port) in [(&core, no, a), (&other, 1, b)] {
                    let (port, params) = (Box::new(port), ax25::Params::default());
                    c.send(c.devices().add_port(PortId(no), port, params, Vec::new()));
                }
                far.push(other);
            }
            net.settle();
            Bed { net, core, ext, far }
        }

        /// PaxNet on the ports.
        fn node(&self, settings: config::NodeSettings) {
            let device = config::DeviceKind::Node(config::NodeSettings {
                call: "DB0NOD".into(),
                ..settings
            });
            self.core.send(Command::AddPort { port: PortId(9), device, saved: Vec::new() });
            self.net.settle();
        }

        fn put(&self, id: u32, beacon: BeaconSettings) {
            self.core.send(Command::PutBeacon { id, beacon });
            self.net.settle();
        }

        /// After `time`: the texts heard behind each port since.
        fn heard(&self, time: Duration) -> [String; 2] {
            self.net.advance(time);
            [0, 1].map(|i| {
                let texts = self.far[i].take_events().into_iter().filter_map(|e| match e {
                    Event::Output { kind: OutputKind::MonitorText, text, .. } => {
                        Some(text.trim_end().to_string())
                    }
                    _ => None,
                });
                texts.filter(|t| !t.is_empty()).collect::<Vec<_>>().join("|")
            })
        }

        fn list(&self) -> Vec<BeaconInfo> {
            self.core.with_core(|c| c.beacon_list())
        }

        fn written(&self) -> Vec<(String, Vec<BeaconSettings>)> {
            std::mem::take(&mut *self.ext.1.lock().unwrap())
        }
    }

    fn channel(bed: &Bed, i: usize) -> String {
        bed.core.with_core(|c| c.ports[i].info.as_ref().unwrap().node_id())
    }

    fn own(channel: &str, text: &str, minutes: u32) -> BeaconSettings {
        let (channel, call, text) = (channel.into(), "DL1OWN".into(), text.into());
        BeaconSettings { channel, call, text, minutes, ..BeaconSettings::default() }
    }

    fn of_node(channel: &str, text: &str, minutes: u32) -> BeaconSettings {
        BeaconSettings { call: String::new(), ..own(channel, text, minutes) }
    }

    /// After a start those go on that are to, after a minute; the others are switched off.
    #[test]
    fn a_new_start() {
        let stays = own("*", "stays %V %(wx.txt)", 10);
        let ends = BeaconSettings { restart: false, ..own("*", "ends", 10) };
        let off = BeaconSettings { active: false, ..own("*", "off", 10) };
        let bed = Bed::new(vec![stays, ends.clone(), off]);
        assert_eq!(bed.heard(MIN - Duration::from_secs(5)), ["", ""]);
        let all = "stays 4.0.1 7 °C";
        assert_eq!(bed.heard(Duration::from_secs(10)), [all, all]);
        assert_eq!(bed.heard(10 * MIN), [all, all]);
        let active: Vec<bool> = bed.list().iter().map(|b| b.beacon.active).collect();
        assert_eq!(active, [true, false, false]);
        assert!(bed.written().is_empty());
        // switched on it goes out at once
        bed.put(2, ends);
        assert_eq!(bed.heard(Duration::from_secs(2)), ["ends", "ends"]);
        assert_eq!(bed.written().len(), 1);
    }

    /// Several at a time, each in its own time; one that is changed keeps it.
    #[test]
    fn the_list() {
        let bed = Bed::new(Vec::new());
        let (one, two) = (channel(&bed, 0), channel(&bed, 1));
        bed.put(0, own(&one, "a", 10));
        bed.put(0, own(&two, "b", 4));
        assert_eq!(bed.heard(Duration::from_secs(2)), ["a", "b"]);
        assert_eq!(bed.heard(4 * MIN), ["", "b"]);
        bed.put(1, own(&two, "%C", 10));
        assert_eq!(bed.heard(5 * MIN), ["", "b"]);
        assert_eq!(bed.heard(MIN), ["", "DL1OWN"]);
        let list = bed.list();
        assert_eq!(list.iter().map(|b| (b.id, b.sent)).collect::<Vec<_>>(), [(1, 2), (2, 3)]);
        assert!(list[0].last.is_some_and(|s| s < 60) && list[0].next.is_some_and(|s| s > 500));
        bed.core.send(Command::DeleteBeacon { id: 1 });
        // no file: it does not go out, and says so
        bed.put(2, own(&two, "%(none) x", 1));
        assert_eq!(bed.heard(3 * MIN), ["", ""]);
        assert_eq!(bed.list()[0].missing.as_deref(), Some("none"));
        // a wrong one is none, one that is gone does not come back
        bed.put(0, BeaconSettings { destination: "1".repeat(9), ..own("*", "x", 1) });
        bed.put(1, own("*", "x", 1));
        assert_eq!(bed.list().len(), 1);
        // once
        bed.core.send(Command::SendBeacon { beacon: own(&one, "once", 1) });
        assert_eq!(bed.heard(3 * MIN), ["once", ""]);
    }

    /// Those of PaxNet go out under its call on its ports, and rest while it does not run.
    #[test]
    fn beacons_of_the_node() {
        let bed = Bed::new(vec![of_node("*", "all %C", 10)]);
        assert_eq!(bed.heard(2 * MIN), ["", ""]);
        assert!(bed.list()[0].waiting);
        bed.node(config::NodeSettings { ports_off: vec![channel(&bed, 0)], ..Default::default() });
        assert_eq!(bed.heard(Duration::from_secs(5)), ["", "all DB0NOD"]);
        bed.node(config::NodeSettings::default());
        assert_eq!(bed.heard(10 * MIN), ["all DB0NOD", "all DB0NOD"]);
        // a port of the node alone is none for the program
        let only_ports = vec![channel(&bed, 0)];
        bed.node(config::NodeSettings { only_ports, ..Default::default() });
        bed.core.send(Command::SendBeacon { beacon: own("*", "own", 1) });
        assert_eq!(bed.heard(Duration::from_secs(5)), ["", "own"]);
    }

    /// One that is due soon goes along with another frame, there alone, and not again when its
    /// time comes.
    #[test]
    fn one_goes_along() {
        let bed = Bed::new(Vec::new());
        let one = channel(&bed, 0);
        bed.put(0, own("*", "a", 10));
        bed.heard(Duration::from_secs(2));
        let once = || bed.core.send(Command::SendBeacon { beacon: own(&one, "x", 1) });
        bed.net.advance(9 * MIN);
        once();
        assert_eq!(bed.heard(Duration::from_secs(20)), ["x", ""], "too early");
        bed.net.advance(Duration::from_secs(15));
        once();
        assert_eq!(bed.heard(Duration::from_secs(2)), ["x|a", ""]);
        assert_eq!(bed.heard(MIN), ["", "a"]);
        assert_eq!(bed.heard(10 * MIN), ["a", "a"]);
    }

    /// The lines of the sysop are those of PaxNet that go out; the others stay as they are.
    #[test]
    fn lines_of_the_sysop() {
        let off = BeaconSettings { active: false, ..of_node("*", "off", 5) };
        let gone = of_node("KISSCOM9", "gone", 5);
        let keeps = BeaconSettings { restart: false, ..of_node("*", "two\nlines", 7) };
        let bed = Bed::new(vec![own("*", "own", 5), off.clone(), gone.clone()]);
        bed.node(config::NodeSettings::default());
        bed.put(0, keeps.clone());
        bed.put(0, of_node(&channel(&bed, 1), "port", 8));
        bed.written();
        let read = || bed.core.with_core(|c| c.read_beacons());
        assert_eq!(read(), "7 * BEACON :two lines\n8 2 BEACON :port");
        let write = |lines: &[&str]| {
            let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
            bed.core.with_core(|c| c.write_beacons("DG1FAZ", &lines))
        };
        for wrong in ["10 QST", "10 7 QST :x", "10 1 QST :%(../x)"] {
            assert!(write(&[wrong]).is_err(), "{wrong}");
        }
        write(&["7  * beacon : two lines", "8 2 BEACON :port"]).unwrap();
        assert!(bed.written().is_empty(), "nothing has changed");
        write(&["7 * BEACON :two lines", "9 1 qst db0abc :new: %T"]).unwrap();
        let new = BeaconSettings {
            destination: "QST DB0ABC".into(),
            ..of_node(&channel(&bed, 0), "new: %T", 9)
        };
        let own = own("*", "own", 5);
        assert_eq!(bed.written(), [("DG1FAZ".to_string(), vec![own, off, gone, keeps, new])]);
    }

    /// A client that knows only one beacon sees the first of the program, and changes that one.
    #[test]
    fn a_client_that_knows_one() {
        let bed = Bed::new(vec![of_node("*", "node", 5), own("near", "100%% %T", 5)]);
        let state = || bed.core.with_core(|c| c.beacon_state());
        assert_eq!(state().unwrap().beacon.text, "100% %T");
        let beacon = Beacon {
            radio: channel(&bed, 0),
            my_call: "DL1OWN".into(),
            destination: "BEACON".into(),
            text: "%T %%".into(),
            minutes: 5,
        };
        bed.core.send(Command::Beacon { beacon: Some(beacon.clone()) });
        assert_eq!(bed.heard(Duration::from_secs(2)), ["%T %%", ""]);
        assert_eq!(state().unwrap().beacon, beacon);
        for _ in 0..3 {
            bed.core.send(Command::Beacon { beacon: None });
            bed.net.settle();
            assert_eq!(state(), None);
            bed.core.send(Command::Beacon { beacon: Some(beacon.clone()) });
            bed.net.settle();
        }
        assert_eq!(bed.list().len(), 2, "it is one");
        // a wrong one leaves it running
        let wrong = Beacon { my_call: "1".repeat(9), ..beacon.clone() };
        bed.core.send(Command::Beacon { beacon: Some(wrong) });
        bed.net.settle();
        assert_eq!(state().unwrap().beacon, beacon);
    }
}
