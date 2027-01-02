//! The settings of the node changed by its sysop at the prompt ([`node::Change`]).
//!
//! What may shut the sysop out is on trial first: it applies, but is not written, and goes back
//! after [`TRIAL`], or once the sysop takes it back, unless the sysop connects anew and keeps it.
//! A core that starts again has the settings from before, too. Texts, and what the program's own
//! operator changes, are kept at once.

use std::collections::BTreeMap;

use ax25::Callsign;
use config::{DeviceKind, NODE_HORIZON, NODE_MAX_ALIAS, NODE_MAX_LINES, NODE_MAX_PORT};
use config::{NODE_MAX_TEXT, NodeSettings};
use node::mailbox::Board;
use node::{
    Access, Change, ConversLink, Input, Item, LinkConfig, LinkId, LinkKind, Mode, OwnCommand,
};
use node::{Rule, Text, Way};
use paxtypes::ChannelAccess;

use super::Core;
use super::node_attach::is_same_but_access;
use super::node_ports::{Numbered, place_of};
use super::transmitter::Shared;
use crate::api::{Command, TestSignal};
use crate::ext::PortsChanged;
use crate::ids::PortId;
use crate::port::{DeviceStatus, PortInfo};
use crate::text;

/// So long a change is on trial (ms).
const TRIAL: u64 = 10 * 60_000;
/// A device restarts so long after the answer if that has to go out over it (ms).
const REOPEN: u64 = 10_000;

/// A sysop has a port calibrate for so many minutes at most, as with (X)NET.
const MAX_CALIBRATION: u32 = 60;

/// What a sysop has changed and not kept yet.
#[derive(Default)]
pub(super) struct Trial {
    /// The settings of the node as they are kept, if others are on trial.
    pub(super) node: Option<NodeSettings>,
    /// The same of other devices; None: it was not there.
    pub(super) devices: BTreeMap<PortId, Option<DeviceKind>>,
    /// When the last change applies (ms): a link from before does not show that the sysop still
    /// gets in.
    changed: u64,
    until: u64,
    /// The sysop has taken it back: nothing is added to it or kept until then.
    back: bool,
    /// The changes, as PENDING shows them.
    changes: Vec<TrialChange>,
}

/// A change on trial.
struct TrialChange {
    /// The port whose device it changes; None: the settings of the node.
    port: Option<PortId>,
    by: String,
    /// The command that asks for it
    text: String,
}

/// Who changes something.
pub(super) struct Sysop {
    pub link: LinkId,
    /// The port the link is on.
    pub port: node::Port,
    /// The program's own operator.
    pub own: bool,
    pub peer: Callsign,
    /// Since when the link is there (ms).
    pub since: u64,
}

impl Sysop {
    /// Whether the answers go out over the device of `port`, as far as it is known: a circuit of
    /// NET/ROM can be over any.
    fn is_over(&self, port: PortId) -> bool {
        !self.own && (self.port == node::Port::NETROM || place_of(self.port).0 == port)
    }
}

/// What the answer says of a port that works and `does` so (restarts, goes) in `wait` ms.
pub(super) fn links_end(does: &str, wait: u64) -> String {
    match wait.div_ceil(1000) {
        0 => format!("the port {does}, its links end"),
        secs => format!("the port {does} in {secs} s, its links end"),
    }
}

impl Core {
    /// How long (ms) the device of `port` stays as it is after a change of `who`: until the answer
    /// is out, if it goes over it, and that to somebody else whose change waits already.
    pub(super) fn delay(&self, who: &Sysop, port: PortId) -> u64 {
        let own = if who.is_over(port) && self.runs(port) { REOPEN } else { 0 };
        let there = self.reopen.iter().find(|r| r.1 == port);
        own.max(there.map_or(0, |r| r.0.saturating_sub(self.time().ms)))
    }

    /// What the sysop asks for, and the answer.
    pub(super) fn node_change(&mut self, who: &Sysop, change: Change) {
        if change == Change::ShowSerial {
            return self.ask_serial_ports(who.link);
        }
        let text = match self.change(who, &change) {
            Ok(text) => text,
            Err(e) => format!("*** {e}"),
        };
        let now = self.clock();
        if let Some(h) = &mut self.node {
            h.input(now, Input::Answer { link: who.link, text: text::encode(&text) });
        }
    }

    pub(super) fn change(&mut self, who: &Sysop, change: &Change) -> Result<String, String> {
        let now = self.time().ms;
        self.trial.tidy();
        let ports = self.numbered();
        let Some(h) = &self.node else { return Err("no node".into()) };
        let s = h.settings();
        match change {
            Change::ShowModes(port) => return self.modes_text(&ports, *port),
            Change::Read(Text::Beacons) => return Ok(shown(self.read_beacons())),
            Change::Read(text) => return Ok(read(s, *text)),
            Change::ShowItems => return Ok(items_text(s)),
            Change::ShowAttached => return Ok(self.attached_text(&ports)),
            Change::ShowTrial => return Ok(self.trial.text(who, now)),
            _ if self.trial.is_on() && self.trial.back && change.may_shut_out() => {
                let secs = self.trial.until.saturating_sub(now).div_ceil(1000);
                return Err(format!("the settings from before apply again in {secs} s"));
            }
            Change::Attach { port, device } => return self.attach(who, *port, device),
            Change::Detach(port) => return self.detach(who, *port),
            Change::Keep => return self.keep(who),
            Change::Back => return self.take_back(who),
            Change::Access { port, item, value } => {
                let p = by_number(&ports, *port)?.port;
                return self.set_access(who, p, *item, *value);
            }
            Change::Restart(port) => {
                let p = by_number(&ports, *port)?.port;
                return self.restart_port(who, p, change);
            }
            Change::Calibrate { port, minutes } => {
                return self.calibrate(who, by_number(&ports, *port)?, *minutes);
            }
            // (they are none of the settings of the node)
            Change::Write { text: Text::Beacons, lines } => {
                let lines = lines_of(&written(lines));
                self.write_beacons(&who.peer.to_string(), &lines)?;
                self.log_change(who, change, false);
                return Ok(answer(false));
            }
            _ => {}
        }
        let mut new = s.clone();
        apply(change, &mut new, &ports)?;
        if matches!(change, Change::Calls { .. }) && self.node_config(&new).calls.is_empty() {
            return Err("this call belongs to the program".into());
        }
        if new == *s {
            return Ok("*** ok, as it was".into());
        }
        let trial = change.may_shut_out() && !who.own;
        let before = s.clone();
        self.log_change(who, change, trial);
        if trial {
            self.trial.node.get_or_insert(before);
            self.trial.start(now);
            self.trial.add(None, who, change.typed());
        } else if let Some(kept) = &mut self.trial.node {
            // it is none of what is on trial (which may name the ports by other numbers: then
            // it goes with the trial)
            let _ = apply(change, kept, &ports);
        }
        self.set_node_settings(new);
        if !trial {
            self.save_node(who);
        }
        Ok(answer(trial))
    }

    /// The node goes on with other settings.
    fn set_node_settings(&mut self, new: NodeSettings) {
        if let Some(h) = &mut self.node {
            h.set_settings(new);
        }
        self.refresh_node();
        self.node_status();
    }

    /// Has the settings of the node that are kept written.
    pub(super) fn save_node(&self, who: &Sysop) {
        let Some(h) = &self.node else { return };
        let kept = self.trial.node.as_ref().unwrap_or(h.settings()).clone();
        let devices = vec![(h.port(), DeviceKind::Node(kept))];
        self.ext.devices_changed(&who.peer.to_string(), devices);
    }

    fn set_access(
        &mut self,
        who: &Sysop,
        port: PortId,
        item: Access,
        value: u32,
    ) -> Result<String, String> {
        // (the change before may not have applied yet)
        let Some(old) = self.next_kind(port).cloned() else {
            return Err("no such port".into());
        };
        if who.own && self.is_moved(port) {
            return Err("this port is on trial: COMMIT or ROLLBACK first".into());
        }
        let mut new = old.clone();
        let Some(place) = new.access_mut().map(|a| of_access(a, item)) else {
            return Err("this port has no such parameter".into());
        };
        *place = value;
        // (the TNC7multi takes a shorter TX delay than others)
        new.normalize();
        let most = new.access_mut().map_or(0, |a| *of_access(a, item));
        if most != value {
            return Err(format!("0 to {most}"));
        }
        if new == old {
            return Ok("*** ok, as it was".into());
        }
        let number = self.device_number(port);
        self.log_change(who, &Change::Access { port: number, item, value }, !who.own);
        let typed = Change::Access { port: number, item, value }.typed();
        let waits = self.reopen.iter().any(|r| r.1 == port);
        if let Some(access) = new.channel_access().filter(|_| !waits && self.runs(port)) {
            if who.own {
                self.trial.devices.remove(&port);
                self.ext.devices_changed(&who.peer.to_string(), vec![(port, new)]);
            } else {
                self.trial.devices.entry(port).or_insert(Some(old));
                self.trial.start(self.time().ms);
                self.trial.add(Some(port), who, typed);
            }
            self.set_channel_access(port, &access);
            return Ok(answer(!who.own));
        }
        let wait = self.delay(who, port);
        let due = self.time().ms + wait;
        if who.own {
            self.trial.devices.remove(&port);
            self.ext.devices_changed(&who.peer.to_string(), vec![(port, new.clone())]);
        } else {
            let running = self.kinds.get(&port).cloned().unwrap_or(old);
            self.trial.devices.entry(port).or_insert(Some(running));
            self.trial.start(due);
            self.trial.add(Some(port), who, typed);
        }
        self.reopen.retain(|r| r.1 != port);
        self.reopen.push((due, port, Some(new)));
        Ok(match self.runs(port) {
            true => format!("{}\r*** {}", answer(!who.own), links_end("restarts", wait)),
            false => format!("{}\r*** the port restarts", answer(!who.own)),
        })
    }

    pub(super) fn runs(&self, port: PortId) -> bool {
        self.ports.iter().any(|p| p.no == port && p.running)
    }

    /// The TNC of `port` has another channel access from now on; its links stay.
    pub(super) fn set_channel_access(&mut self, port: PortId, access: &ChannelAccess) {
        if !self.kinds.get_mut(&port).is_some_and(|k| k.set_channel_access(access)) {
            return;
        }
        if let Some(f) = self.port_index(port).and_then(|i| self.ports[i].frame())
            && let Some(t) = &mut f.transport
        {
            t.set_access(*access);
        }
    }

    /// The device of `port` has the settings `kind` again, without starting anew if only its
    /// channel access differs.
    pub(super) fn put_back(&mut self, port: PortId, kind: DeviceKind) {
        let Some(mut now) = self.kinds.get(&port).cloned() else {
            return self.open_device(port, kind, Vec::new());
        };
        if now == kind {
            return;
        }
        match kind.channel_access() {
            Some(a) if self.runs(port) && now.set_channel_access(&a) && now == kind => {
                self.set_channel_access(port, &a);
            }
            _ => self.open_device(port, kind, Vec::new()),
        }
    }

    /// RESET port: the device is closed and opened anew, with what has been set meanwhile.
    fn restart_port(
        &mut self,
        who: &Sysop,
        port: PortId,
        change: &Change,
    ) -> Result<String, String> {
        match self.reopen.iter().find(|r| r.1 == port) {
            Some((_, _, None)) => return Err("this port is about to go".into()),
            Some(_) => return Ok("*** ok, it is about to restart".into()),
            None => {}
        }
        let Some(kind) = self.kinds.get(&port).cloned() else {
            return Err("no such port".into());
        };
        self.log_change(who, change, false);
        let wait = self.delay(who, port);
        self.reopen.push((self.time().ms + wait, port, Some(kind)));
        Ok(match self.runs(port) {
            true => format!("*** ok, {}", links_end("restarts", wait)),
            false => "*** ok, the port restarts".into(),
        })
    }

    /// CAL: the TNC calibrates, or the soundmodem sends the test signal all its modes have.
    fn calibrate(&mut self, who: &Sysop, p: &Numbered, minutes: u32) -> Result<String, String> {
        if minutes > MAX_CALIBRATION {
            return Err(format!("0 to {MAX_CALIBRATION} minutes"));
        }
        let port = p.port;
        if !self.ports.iter().any(|e| e.no == port && e.running) {
            return Err("the port does not work now".into());
        }
        // (the port of another Paxon tells how the device there is calibrated)
        let how = match self.kinds.get(&port) {
            Some(kind) if p.info.calibration.is_none() => self.devices.calibration(kind),
            _ => p.info.calibration.clone(),
        };
        let command = if how.tnc {
            Command::Calibrate { port, minutes }
        } else if how.signals.contains(&TestSignal::Alternating) {
            let seconds = 60 * minutes;
            Command::TestSignal { port, signal: TestSignal::Alternating, seconds }
        } else {
            return Err("this port cannot calibrate".into());
        };
        self.log_change(who, &Change::Calibrate { port: p.number, minutes }, false);
        self.command(command);
        Ok(match minutes {
            0 => "*** ok, no more calibration".into(),
            m => format!("*** ok, calibrating for {m} min, CAL {} 0 ends it", p.number),
        })
    }

    /// ROLLBACK: what is on trial is taken back, after the answer if the port it goes over
    /// restarts for it.
    fn take_back(&mut self, who: &Sysop) -> Result<String, String> {
        if !self.trial.is_on() {
            return Err("nothing is on trial".into());
        }
        self.ext.sysop_change(&who.peer.to_string(), "ROLLBACK");
        // (what has not applied yet does not any more)
        self.reopen.retain(|r| !self.trial.devices.contains_key(&r.1));
        let stays =
            |(port, before): (&PortId, &Option<DeviceKind>)| match (before, self.kinds.get(port)) {
                (Some(before), Some(now)) => {
                    let access = before.channel_access().is_some() && self.runs(*port);
                    before == now || access && is_same_but_access(before, now)
                }
                (before, now) => before.is_none() && now.is_none(),
            };
        let waits = |d: &(&PortId, &Option<DeviceKind>)| who.is_over(*d.0) && self.runs(*d.0);
        if self.trial.devices.iter().filter(waits).all(stays) {
            self.end_trial();
            return Ok("*** taken back".into());
        }
        (self.trial.back, self.trial.until) = (true, self.time().ms + REOPEN);
        let secs = REOPEN / 1000;
        Ok(format!("*** taken back in {secs} s: ports restart or go, their links end"))
    }

    /// What is on trial is over: the settings from before apply again.
    fn end_trial(&mut self) {
        let trial = std::mem::take(&mut self.trial);
        if let Some(s) = trial.node {
            self.set_node_settings(s);
        }
        self.devices_back(trial.devices);
    }

    /// COMMIT: what is on trial is kept.
    fn keep(&mut self, who: &Sysop) -> Result<String, String> {
        if !self.trial.is_on() {
            return Err("nothing is on trial".into());
        }
        if !who.own && who.since <= self.trial.changed {
            return Err("reconnect first, to show that you can still get in".into());
        }
        // (only the program's own operator comes before they have applied)
        self.take_moved();
        let (mut devices, mut ports) = (Vec::new(), PortsChanged::default());
        for (&port, before) in &self.trial.devices {
            // (the change may not have applied yet)
            let now = self.next_kind(port).cloned();
            let name = |k: &DeviceKind| self.devices.info(k).map(|i| i.node_id());
            match (before, now) {
                (Some(before), Some(now)) if self.is_moved(port) => {
                    let names = name(before).zip(name(&now));
                    ports.renamed.extend(names.filter(|(old, new)| old != new));
                    ports.changed.push((port, now));
                }
                (Some(_), Some(now)) => devices.push((port, now)),
                (None, Some(now)) => ports.added.push((port, now)),
                (Some(_), None) => ports.removed.push(port),
                (None, None) => {}
            }
        }
        let trial = std::mem::take(&mut self.trial);
        if ports != PortsChanged::default() {
            self.ports_kept(&who.peer.to_string(), ports);
        }
        if trial.node.is_some() {
            self.save_node(who);
        }
        if !devices.is_empty() {
            self.ext.devices_changed(&who.peer.to_string(), devices);
        }
        self.ext.sysop_change(&who.peer.to_string(), "COMMIT");
        Ok("*** kept".into())
    }

    pub(super) fn log_change(&self, who: &Sysop, change: &Change, trial: bool) {
        let what = match change {
            // (not the text itself)
            Change::Write { text, .. } => format!("Write {text:?}"),
            c => format!("{c:?}"),
        };
        let mark = if trial { " (on trial)" } else { "" };
        self.ext.sysop_change(&who.peer.to_string(), &format!("{what}{mark}"));
    }

    /// What is due of the changes: devices with other settings, the end of a trial.
    pub(super) fn run_node_changes(&mut self) {
        let now = self.time().ms;
        while let Some(i) = self.reopen.iter().position(|r| r.0 <= now) {
            let port = self.reopen[i].1;
            let moved = self.is_moved(port);
            match self.reopen.remove(i).2 {
                Some(kind) if !moved => self.open_device(port, kind, Vec::new()),
                kind => drop(self.take_device(port, kind, None)),
            }
        }
        if !self.trial.is_on() || now < self.trial.until {
            return;
        }
        if !self.trial.back {
            self.ext.sysop_change("PaxNet", "not kept: the settings from before apply again");
        }
        self.end_trial();
    }

    /// The time (ms) of what [`Core::run_node_changes`] has to do next.
    pub(super) fn node_changes_due(&self) -> Option<u64> {
        let trial = self.trial.is_on().then_some(self.trial.until);
        self.reopen.iter().map(|r| r.0).chain(trial).min()
    }

    /// A window gives the device `port` its settings: those of a sysop that are not kept yet
    /// are over.
    pub(super) fn device_given(&mut self, port: PortId) {
        self.reopen.retain(|r| r.1 != port);
        self.radios.forget(port);
        self.trial.devices.remove(&port);
        if self.node.as_ref().is_none_or(|h| h.port() == port) {
            self.trial.node = None;
            // (its settings know nothing of ports that are not kept)
            let moved = self.trial.devices.keys().copied().filter(|p| self.is_moved(*p));
            let moved: Vec<PortId> = moved.collect();
            let back = moved.into_iter().filter_map(|p| self.trial.devices.remove_entry(&p));
            let back = back.collect();
            self.devices_back(back);
        }
    }

    /// The settings file has these devices now. Those that go on running take what does not
    /// start them anew: above all the name, by which the settings of the node name an AXUDP port.
    pub(super) fn devices_written(&mut self, devices: Vec<(PortId, DeviceKind)>) {
        let kind_of = std::mem::discriminant::<DeviceKind>;
        // (what a sysop has set of the channel access since `before`, not in the file yet)
        let with_access_of = |new: &DeviceKind, set: &DeviceKind, before: &DeviceKind| {
            let (mut new, mut set, mut before) = (new.clone(), set.clone(), before.clone());
            let all = (new.access_mut(), set.access_mut(), before.access_mut());
            if let (Some(to), Some(set), Some(before)) = all {
                for (to, set, before) in [
                    (to.tx_delay, set.tx_delay, before.tx_delay),
                    (to.persistence, set.persistence, before.persistence),
                    (to.slot_time, set.slot_time, before.slot_time),
                ] {
                    if set != before {
                        *to = *set;
                    }
                }
            }
            new
        };
        let login = |k: &DeviceKind| match k {
            DeviceKind::AxudpUsers(a) => Some((a.login, a.users.clone())),
            _ => None,
        };
        let (mut changed, mut logins) = (false, false);
        for (port, written) in devices {
            let radio = self.kinds.get(&port).and_then(DeviceKind::radio);
            let mut written = written;
            if let (Some(radio), Some(theirs)) = (radio, written.radio()) {
                self.radio_written(port, &theirs);
                written.set_radio(&radio);
            }
            if self.moved_written(port, &written) {
                continue;
            }
            let Some(running) = self.kinds.get_mut(&port) else { continue };
            if kind_of(running) != kind_of(&written) {
                continue;
            }
            logins |= login(running) != login(&written);
            let info = self.devices.info(&written);
            let next = self.reopen.iter_mut().find(|r| r.1 == port);
            if let Some(next) = next.and_then(|r| r.2.as_mut()) {
                let before = self.trial.devices.get(&port).and_then(Option::as_ref);
                let before = before.unwrap_or(running);
                *next = with_access_of(&written, next, before);
            }
            *running = match self.trial.devices.get_mut(&port).and_then(Option::as_mut) {
                Some(before) => {
                    let now = with_access_of(&written, running, before);
                    *before = written;
                    now
                }
                None => written,
            };
            let entry = self.ports.iter_mut().find(|p| p.no == port);
            if let Some((old, new)) = entry.and_then(|p| p.info.as_mut()).zip(info)
                && old.id == new.id
                && *old != new
            {
                *old = new;
                changed = true;
            }
        }
        if changed || logins {
            self.refresh_node();
        }
        if logins {
            self.node_status();
        }
    }

    /// The state of a port in a word, and for how long it has not worked.
    fn state_text(&self, port: PortId) -> String {
        let now = self.time().ms;
        if let Some(r) = self.reopen.iter().find(|r| r.1 == port) {
            let what = if r.2.is_some() { "restart" } else { "gone" };
            return format!("{what} in {} s", r.0.saturating_sub(now).div_ceil(1000));
        }
        let state = self.ports.iter().find(|p| p.no == port).map(|p| p.status);
        match state {
            Some((DeviceStatus::Ready, _)) => "ok".into(),
            Some((DeviceStatus::Init, _)) => "starting".into(),
            Some((_, since)) => format!("down {}", node::duration(now.saturating_sub(since))),
            None => "-".into(),
        }
    }

    fn modes_text(&self, ports: &[Numbered], only: Option<u32>) -> Result<String, String> {
        let Some(h) = &self.node else { return Err("no node".into()) };
        if let Some(n) = only {
            by_number(ports, n)?;
        }
        let mut out =
            format!("Port {} Mode    TXD    P Slot  State", node::port_columns("Name", "Type"));
        for p in ports.iter().filter(|p| only.is_none_or(|n| n == p.number)) {
            let (kind, name) = p.kind_and_name();
            let name = node::port_columns(name, kind);
            let mode = mode_of(h.settings(), p).to_string();
            let mut kind = self.kinds.get(&p.port).cloned();
            let access = kind.as_mut().and_then(DeviceKind::access_mut);
            let access = access.map(|a| [*a.tx_delay, *a.persistence, *a.slot_time]);
            let shown = |i: usize| access.map_or("-".into(), |a| a[i].to_string());
            let (delay, persistence, slot) = (shown(0), shown(1), shown(2));
            out.push_str(&format!(
                "\r{:>4} {name} {mode:<7} {delay:>3} {persistence:>4} {slot:>4}  {}",
                p.number,
                self.state_text(p.port)
            ));
        }
        Ok(out)
    }
}

/// The value of the channel access that is meant.
fn of_access(a: config::Access<'_>, item: Access) -> &mut u32 {
    match item {
        Access::TxDelay => a.tx_delay,
        Access::Persistence => a.persistence,
        Access::SlotTime => a.slot_time,
    }
}

impl Trial {
    fn is_on(&self) -> bool {
        self.node.is_some() || !self.devices.is_empty()
    }

    pub(super) fn start(&mut self, changed: u64) {
        self.changed = self.changed.max(changed);
        self.until = self.changed + TRIAL;
        self.back = false;
    }

    /// Another change for PENDING, of who is not the program's own operator.
    pub(super) fn add(&mut self, port: Option<PortId>, who: &Sysop, text: String) {
        if !who.own {
            self.changes.push(TrialChange { port, by: who.peer.to_string(), text });
        }
    }

    /// Forgets the changes of what is not on trial any more: a window, or the program's own
    /// operator, has set it since.
    fn tidy(&mut self) {
        let (node, devices) = (self.node.is_some(), &self.devices);
        self.changes.retain(|c| c.port.map_or(node, |p| devices.contains_key(&p)));
    }

    /// PENDING: the changes, the time left and what the sysop `who` has to do.
    fn text(&self, who: &Sysop, now: u64) -> String {
        if !self.is_on() {
            return "*** nothing is on trial".into();
        }
        let left = node::duration(self.until.saturating_sub(now).div_ceil(1000) * 1000);
        let mut out = match self.back {
            true => format!("*** taken back in {left}:"),
            false => format!("*** on trial, {left} left:"),
        };
        for c in &self.changes {
            out.push_str(&format!("\r{:<9} {}", c.by, c.text));
        }
        out.push_str(match (self.back, who.own || who.since > self.changed) {
            (true, _) => "",
            (_, true) => "\r*** COMMIT keeps it, ROLLBACK takes it back",
            (_, false) => {
                "\r*** reconnect and enter SYSOP and COMMIT to keep it, or ROLLBACK at once"
            }
        });
        out
    }
}

pub(super) fn answer(trial: bool) -> String {
    let min = TRIAL / 60_000;
    match trial {
        true => format!(
            "*** ok, on trial for {min} min: reconnect and enter SYSOP and COMMIT to keep it"
        ),
        false => "*** ok".into(),
    }
}

pub(super) fn by_number(ports: &[Numbered], number: u32) -> Result<&Numbered, String> {
    ports.iter().find(|p| p.number == number).ok_or_else(|| "no such port".into())
}

/// Makes the change in the settings `s`.
fn apply(change: &Change, s: &mut NodeSettings, ports: &[Numbered]) -> Result<(), String> {
    match change {
        Change::Calls { call, low, high } => {
            (s.call, s.ssid_low, s.ssid_high) = (call.clone(), *low, *high);
        }
        Change::Link(line) => {
            let new = LinkConfig::parse(line).ok_or("no neighbour")?;
            if by_number(ports, new.port)?.radio.is_some() && new.kind != LinkKind::Local {
                return Err(format!("port {} has no neighbours, only LOCAL", new.port));
            }
            let key = |l: &LinkConfig| {
                // (NET/ROM with INP3 or without is one protocol)
                let kind = if l.kind == LinkKind::Inp3 { LinkKind::NetRom } else { l.kind };
                (l.port, l.call, kind)
            };
            let old = |l: &String| LinkConfig::parse(l).is_some_and(|l| key(&l) == key(&new));
            match s.links.iter().position(old) {
                Some(i) => s.links[i] = line.clone(),
                None if s.links.len() >= NODE_MAX_LINES => return Err("too many".into()),
                None => s.links.push(line.clone()),
            }
        }
        Change::Unlink { port, call } => {
            let count = s.links.len();
            s.links.retain(|l| {
                !LinkConfig::parse(l)
                    .is_some_and(|l| l.call == *call && port.is_none_or(|p| p == l.port))
            });
            if s.links.len() == count {
                return Err("no such neighbour".into());
            }
        }
        Change::Number { port, number } => {
            let p = by_number(ports, *port)?;
            if *number > NODE_MAX_PORT {
                return Err(format!("0 to {NODE_MAX_PORT}"));
            }
            let itself = |q: &Numbered| (q.port, q.radio) == (p.port, p.radio);
            if ports.iter().any(|q| q.number == *number && !itself(q)) {
                return Err("another port has this number".into());
            }
            s.set_port_number(&p.info.node_id(), *number);
            s.renumber(&[(*port, *number)]);
        }
        Change::Mode { port, mode } => {
            let p = by_number(ports, *port)?;
            if p.radio.is_some() {
                if *mode != (Mode { off: mode.off, ..Mode::default() }) {
                    return Err(format!("port {port} is for access only: + or -"));
                }
                mark(&mut s.link_ports, &p.info, ports, !mode.off);
                return Ok(());
            }
            let p = &p.info;
            for (list, on) in [
                (&mut s.ports_off, mode.off),
                (&mut s.find_ports, mode.find),
                (&mut s.dama_ports, mode.dama),
                (&mut s.netrom_ports, mode.netrom),
                (&mut s.closed_ports, mode.closed),
                (&mut s.only_ports, mode.only),
            ] {
                mark(list, p, ports, on);
            }
        }
        Change::Partner(new) => {
            if let ConversLink::Station { port, call, .. } = new {
                port.map(|p| by_number(ports, p)).transpose()?;
                if call.call().eq_ignore_ascii_case(&s.call)
                    && (s.ssid_low..=s.ssid_high).contains(&call.ssid())
                {
                    return Err("this is the node itself".into());
                }
            }
            let old = |l: &String| ConversLink::parse(l).is_some_and(|l| l.is_same(new));
            match s.convers.iter().position(old) {
                Some(i) => s.convers[i] = new.to_string(),
                None if s.convers.len() >= NODE_MAX_LINES => return Err("too many".into()),
                None => s.convers.push(new.to_string()),
            }
        }
        Change::NoPartner(name) if name == "all" => s.convers.clear(),
        Change::NoPartner(name) => {
            let gone = ConversLink::parse(name).ok_or("no such link")?;
            let is = |l: &String| ConversLink::parse(l).is_some_and(|l| l.is_same(&gone));
            // (servers are mostly named without the SSID)
            let any_ssid = |l: &String| match (ConversLink::parse(l), &gone) {
                (
                    Some(ConversLink::Station { call: a, .. }),
                    ConversLink::Station { call: b, .. },
                ) => !name.contains('-') && a.call() == b.call(),
                _ => false,
            };
            let exact = s.convers.iter().any(is);
            let count = s.convers.len();
            s.convers.retain(|l| if exact { !is(l) } else { !any_ssid(l) });
            if s.convers.len() == count {
                return Err("no such link".into());
            }
        }
        Change::Set { item, value } => set(s, *item, value)?,
        Change::Write { text, lines } => write(s, *text, lines)?,
        Change::Access { .. }
        | Change::Restart(_)
        | Change::Attach { .. }
        | Change::Detach(_)
        | Change::ShowAttached
        | Change::ShowSerial
        | Change::ShowTrial
        | Change::Calibrate { .. }
        | Change::Keep
        | Change::Back
        | Change::ShowModes(_)
        | Change::Read(_)
        | Change::ShowItems => {}
    }
    Ok(())
}

/// Puts the port into the list, or takes it out. The radio ID alone means all ports with it:
/// it gives way to the names of the others.
fn mark(list: &mut Vec<String>, port: &PortInfo, all: &[Numbered], on: bool) {
    if port.is_in(list) == on {
        return;
    }
    let id = port.node_id();
    if on {
        return list.push(id);
    }
    if id != port.id && list.contains(&port.id) {
        list.retain(|p| *p != port.id);
        for other in all.iter().map(|p| &p.info).filter(|i| i.id == port.id) {
            if !other.is_in(list) {
                list.push(other.node_id());
            }
        }
    }
    list.retain(|p| *p != id);
}

fn mode_of(s: &NodeSettings, p: &Numbered) -> Mode {
    let port = &p.info;
    if p.radio.is_some() {
        return Mode { off: !p.is_on(s), ..Mode::default() };
    }
    Mode {
        off: port.is_in(&s.ports_off),
        find: port.is_in(&s.find_ports),
        dama: port.is_in(&s.dama_ports),
        netrom: port.is_in(&s.netrom_ports),
        closed: port.is_in(&s.closed_ports),
        only: port.is_in(&s.only_ports),
    }
}

fn set(s: &mut NodeSettings, item: Item, value: &str) -> Result<(), String> {
    let number = |low: u32, high: u32| {
        let n = value.parse().ok().filter(|n| (low..=high).contains(n));
        n.ok_or_else(|| format!("{low} to {high}"))
    };
    match item {
        Item::Alias => {
            if value.len() > NODE_MAX_ALIAS || !value.chars().all(|c| c.is_ascii_graphic()) {
                return Err(format!("{NODE_MAX_ALIAS} characters at most"));
            }
            s.alias = value.to_ascii_uppercase();
        }
        Item::Nodes => s.nodes_minutes = number(0, 24 * 60)?,
        Item::Horizon => s.horizon = number(NODE_HORIZON.0, NODE_HORIZON.1)?,
        Item::Connects => s.connects = number(0, 100)?,
        Item::Timeout => s.timeout = number(0, 24 * 60)?,
    }
    Ok(())
}

fn items_text(s: &NodeSettings) -> String {
    let value = |item| match item {
        Item::Alias => s.alias.clone(),
        Item::Nodes => s.nodes_minutes.to_string(),
        Item::Horizon => s.horizon.to_string(),
        Item::Connects => s.connects.to_string(),
        Item::Timeout => s.timeout.to_string(),
    };
    let lines = Item::ALL.iter().map(|&(name, item)| format!("{name:<9} {}", value(item)));
    lines.collect::<Vec<_>>().join("\r")
}

/// A list of the settings, a line for each entry, and whether a line is one.
type Lines<'a> = (&'a mut Vec<String>, fn(&str) -> bool);

/// The text, or the list, of the settings of the node (the beacons are the core's,
/// [`Core::write_beacons`]).
fn text_of(s: &mut NodeSettings, text: Text) -> Result<&mut String, Lines<'_>> {
    match text {
        Text::News => Ok(&mut s.news),
        Text::Greeting => Ok(&mut s.greeting),
        Text::Help => Ok(&mut s.help),
        Text::Info => Ok(&mut s.info),
        Text::Beacons => Err((&mut s.beacons, |_| false)),
        Text::Convers => Err((&mut s.convers, |l| ConversLink::parse(l).is_some())),
        Text::Commands => Err((&mut s.commands, |l| OwnCommand::parse(l).is_some())),
        Text::Search => Err((&mut s.search, |l| Way::parse(l).is_some())),
        Text::Shared => Err((&mut s.shared, |l| Shared::parse(l).is_some())),
        Text::Blocked => Err((&mut s.blocked, |l| Rule::parse(l).is_some())),
        Text::Boards => Err((&mut s.mailbox.boards, |l| Board::parse(&text::encode(l)).is_some())),
    }
}

fn read(s: &NodeSettings, text: Text) -> String {
    let mut s = s.clone();
    shown(match text_of(&mut s, text) {
        Ok(text) => text.clone(),
        Err((lines, _)) => lines.join("\n"),
    })
}

fn shown(text: String) -> String {
    if text.trim().is_empty() { "*** no text".into() } else { text }
}

/// A text the sysop has written; what is not for a terminal stays out.
fn written(new: &[u8]) -> String {
    let new = text::decode_for_console(new);
    new.chars().filter(|c| matches!(c, '\n' | '\t') || !c.is_control()).collect()
}

/// `text` without the end of its last line, which goes out in any case; blank lines at its end
/// stay. Nothing but blanks is no text.
fn without_last_break(text: &str) -> &str {
    match text.strip_suffix('\n') {
        _ if text.trim().is_empty() => "",
        Some(line) if !line.ends_with('\n') => line,
        _ => text,
    }
}

fn lines_of(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn write(s: &mut NodeSettings, text: Text, new: &[u8]) -> Result<(), String> {
    let new = written(new);
    match text_of(s, text) {
        Ok(text) => {
            let new = without_last_break(&new);
            if new.chars().count() > NODE_MAX_TEXT {
                return Err("too long, nothing changed".into());
            }
            *text = new.to_string();
        }
        Err((lines, fits)) => {
            let new = lines_of(&new);
            if let Some(bad) = new.iter().find(|l| !fits(l)) {
                return Err(format!("nothing changed, not understood: {bad}"));
            }
            if new.len() > NODE_MAX_LINES {
                return Err("too many lines, nothing changed".into());
            }
            *lines = new;
        }
    }
    Ok(())
}
