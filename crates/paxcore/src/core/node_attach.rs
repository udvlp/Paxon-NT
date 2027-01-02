//! ATTACH and DETACH: the sysop of the node adds ports over IP, gives them another partner and
//! takes them away. Like his other changes ([`super::node_remote`]) they are on trial first.

use std::collections::BTreeMap;

use config::{DeviceKind, NODE_MAX_PORT, NodeSettings};
use node::{Attach, IpKind};

use super::Core;
use super::node_lines::rename_port;
use super::node_ports::Numbered;
use super::node_remote::{REOPEN, Sysop, answer, by_number};
use crate::api::Event;
use crate::ext::PortsChanged;
use crate::ids::PortId;
use crate::port::DeviceStatus;

/// A port added here has a number so far above the others: a window numbers its next device right
/// behind those it knows, and it does not know this one before it is kept.
const GAP: u32 = 1000;

/// The port has a device that is switched off in the settings, which only a window does.
const OFF: &str = "this port is switched off at the computer";

impl Core {
    /// The device of `port` with what is due of its changes; None: there is none, or it goes.
    pub(super) fn next_kind(&self, port: PortId) -> Option<&DeviceKind> {
        match self.reopen.iter().find(|r| r.1 == port) {
            Some((_, _, next)) => next.as_ref(),
            None => self.kinds.get(&port),
        }
    }

    /// Whether on trial is that the device of `port` has come, goes or has another partner, not
    /// its channel access alone.
    pub(super) fn is_moved(&self, port: PortId) -> bool {
        let Some(before) = self.trial.devices.get(&port) else { return false };
        match (before, self.next_kind(port)) {
            (Some(before), Some(now)) => !is_same_but_access(before, now),
            (None, None) => false,
            _ => true,
        }
    }

    /// The device of the port `p` if it is one that comes and goes here.
    fn attached(&self, p: &Numbered) -> Result<DeviceKind, String> {
        if self.reopen.iter().any(|r| r.1 == p.port && r.2.is_none()) {
            return Err("this port is about to go".into());
        }
        let kind = self.next_kind(p.port).filter(|k| p.radio.is_none() && kind_of(k).is_some());
        kind.cloned().ok_or_else(|| format!("port {} is no AXUDP, AXIP or IPKISS port", p.number))
    }

    /// Whether a device that is switched off has the number: its own, else that of its place.
    fn is_off(&self, number: u32) -> bool {
        let settings = self.node.as_ref().map(|h| h.settings());
        self.disabled.iter().any(|(place, kind)| {
            let info = self.devices.info(kind);
            let own = info.and_then(|i| settings?.port_number(&i.node_id()));
            own.unwrap_or(*place) == number
        })
    }

    /// The program's own operator keeps at once: not what somebody else has on trial.
    fn is_free(&self, who: &Sysop, port: PortId) -> Result<(), String> {
        match who.own && self.is_moved(port) {
            true => Err("this port is on trial: OK keeps it".into()),
            false => Ok(()),
        }
    }

    /// ATTACH port kind host ...
    pub(super) fn attach(
        &mut self,
        who: &Sysop,
        number: u32,
        new: &Attach,
    ) -> Result<String, String> {
        if number > NODE_MAX_PORT {
            return Err(format!("0 to {NODE_MAX_PORT}"));
        }
        let lent = |p: &super::PortEntry| self.is_lent(p.no) && self.device_number(p.no) == number;
        if self.ports.iter().any(lent) {
            return Err("another port has this number".into());
        }
        let ports = self.numbered();
        let there = by_number(&ports, number).ok();
        let old = there.map(|p| self.attached(p)).transpose()?;
        let there = there.map(|p| p.port);
        match there {
            Some(port) => self.is_free(who, port)?,
            None if self.is_off(number) => return Err(OFF.into()),
            None => {}
        }
        let kind = device(new, old.as_ref())?;
        let shown = format!("{}\r{}", answer(!who.own), typed(number, &kind));
        if old.as_ref() == Some(&kind) {
            return Ok("*** ok, as it was".into());
        }
        let info = self.devices.info(&kind).ok_or("no such device here")?;
        let others = self.kinds.keys().filter(|no| Some(**no) != there);
        let others = others.filter_map(|no| self.next_kind(*no));
        for k in others.chain(self.disabled.iter().map(|(_, k)| k)) {
            if kind_of(k) == kind_of(&kind) && k.device_id() == kind.device_id() {
                return Err("another port has this address".into());
            }
            if self.devices.info(k).is_some_and(|i| i.node_id() == info.node_id()) {
                return Err("another port has this name".into());
            }
        }
        self.log_change(who, &node::Change::Attach { port: number, device: new.clone() }, !who.own);
        // (nobody comes over one that does not work)
        let waits = !who.own && there.is_some_and(|p| self.runs(p));
        let port = there.unwrap_or_else(|| self.new_port());
        self.change_device(who, port, Some(kind), number, waits);
        Ok(match waits {
            true => {
                format!("{shown}\r*** the port starts anew in {} s, its links end", REOPEN / 1000)
            }
            false => shown,
        })
    }

    /// DETACH port
    pub(super) fn detach(&mut self, who: &Sysop, number: u32) -> Result<String, String> {
        let ports = self.numbered();
        let p = match by_number(&ports, number) {
            Err(_) if self.is_off(number) => return Err(OFF.into()),
            p => p?,
        };
        self.attached(p)?;
        self.is_free(who, p.port)?;
        self.log_change(who, &node::Change::Detach(number), !who.own);
        let waits = !who.own && self.runs(p.port);
        self.change_device(who, p.port, None, number, waits);
        let answer = answer(!who.own);
        Ok(match waits {
            true => format!("{answer}\r*** the port goes in {} s, its links end", REOPEN / 1000),
            false => answer,
        })
    }

    /// ATTACH alone: the ports over IP, as they are typed.
    pub(super) fn attached_text(&self, ports: &[Numbered]) -> String {
        let kinds = ports.iter().filter(|p| p.radio.is_none()).filter_map(|p| {
            let kind = self.next_kind(p.port).filter(|k| kind_of(k).is_some())?;
            Some(typed(p.number, kind))
        });
        let lines: Vec<String> = kinds.collect();
        match lines.is_empty() {
            true => "*** no AXUDP, AXIP or IPKISS ports".into(),
            false => lines.join("\r"),
        }
    }

    /// The port of the next device that comes.
    pub(super) fn new_port(&self) -> PortId {
        let there = self.ports.iter().map(|p| p.no);
        let known = self.kinds.keys().chain(self.device_numbers.keys());
        let known = known.chain(self.trial.devices.keys()).copied();
        PortId(there.chain(known).map(|p| p.0).max().unwrap_or(0) + GAP)
    }

    /// The device of `port`, which has the number `number`, is to be `kind`, None: to go.
    fn change_device(
        &mut self,
        who: &Sysop,
        port: PortId,
        kind: Option<DeviceKind>,
        number: u32,
        waits: bool,
    ) {
        let due = self.time().ms + if waits { REOPEN } else { 0 };
        let before = self.kinds.get(&port).cloned();
        self.reopen.retain(|r| r.1 != port);
        if !who.own {
            self.trial.devices.entry(port).or_insert(before);
            self.trial.start(due);
            match waits {
                true => self.reopen.push((due, port, kind)),
                false => drop(self.take_device(port, kind, Some(number))),
            }
            return;
        }
        self.trial.devices.remove(&port);
        let renamed = self.take_device(port, kind.clone(), Some(number));
        let mut changed = PortsChanged::default();
        match (before, kind) {
            (Some(_), Some(kind)) => changed.changed.push((port, kind)),
            (None, Some(kind)) => changed.added.push((port, kind)),
            (_, None) => changed.removed.push(port),
        }
        changed.renamed.extend(renamed);
        self.ports_kept(&who.peer.to_string(), changed);
        self.save_node(who);
    }

    /// Has written what the sysop `by` has changed of the ports.
    pub(super) fn ports_kept(&mut self, by: &str, changed: PortsChanged) {
        let renamed = !changed.renamed.is_empty();
        // (a window has forgotten the state of a port that was in no settings)
        for (port, _) in &changed.added {
            if let Some(s) = self.state.ports.get(port) {
                let (status, detail) = (s.status, s.detail.clone());
                let info = s.info.clone();
                self.events.push(Event::PortStatus { port: *port, status, detail, info });
            }
        }
        self.ext.ports_changed(by, changed);
        if renamed {
            self.save_beacons(by);
        }
    }

    /// The device of `port` is `kind` from now on, None: there is none. What the settings of the
    /// node and the beacons say of the port goes on for it; `number`: that of a new one. The
    /// names it had and has, if it has another.
    pub(super) fn take_device(
        &mut self,
        port: PortId,
        kind: Option<DeviceKind>,
        number: Option<u32>,
    ) -> Option<(String, String)> {
        let old = self.port_index(port).and_then(|i| self.info_of(&self.ports[i]));
        let new = kind.as_ref().and_then(|k| self.devices.info(k));
        let all = self.numbered();
        let others = || all.iter().filter(|p| p.port != port);
        let off: Vec<(u32, String)> = self
            .disabled
            .iter()
            .filter_map(|(place, k)| Some((*place, self.devices.info(k)?.node_id())))
            .collect();
        let shared = old.as_ref().is_some_and(|o| {
            others().any(|p| p.info.id == o.id && p.info.node_id() == o.node_id())
        });
        let follow = |s: &mut NodeSettings| match (&old, &new) {
            (Some(old), Some(new)) => drop(rename_port(s, old, new, shared)),
            (None, Some(new)) => {
                if let Some(n) = number {
                    s.set_port_number(&new.node_id(), n);
                }
            }
            // (after the next start the devices behind it have another place, by which those
            // without a number are numbered)
            (_, None) => {
                let on = others().map(|p| (p.number, p.info.node_id()));
                let off = off.iter().cloned();
                for (n, id) in on.chain(off).filter(|(n, _)| *n <= NODE_MAX_PORT) {
                    let taken = s.numbered_ports().any(|(other, _)| other == n);
                    if kind.is_none() && s.port_number(&id).is_none() && !taken {
                        s.set_port_number(&id, n);
                    }
                }
            }
        };
        if let Some(h) = &mut self.node {
            let before = h.settings().clone();
            let mut s = before.clone();
            follow(&mut s);
            if s != before {
                h.set_settings(s);
                if self.trial.devices.contains_key(&port) {
                    self.trial.node.get_or_insert(before);
                } else if let Some(kept) = &mut self.trial.node {
                    follow(kept);
                }
            }
        }
        match kind {
            Some(kind) => self.open_device(port, kind, Vec::new()),
            None => self.drop_device(port),
        }
        self.refresh_node();
        self.node_status();
        let names = (old?.node_id(), new?.node_id());
        if names.0 == names.1 || shared {
            return None;
        }
        self.rename_beacons(&names.0, &names.1);
        Some(names)
    }

    /// The port `port` is gone.
    pub(super) fn drop_device(&mut self, port: PortId) {
        self.radios.forget(port);
        self.kinds.remove(&port);
        if let Some(i) = self.port_index(port) {
            self.remove_port(i);
            self.port_status(port, DeviceStatus::Inactive, String::new(), None);
        }
    }

    /// Ports that have come, gone or got another partner are due now.
    pub(super) fn take_moved(&mut self) {
        while let Some(i) = self.reopen.iter().position(|r| self.is_moved(r.1)) {
            let (_, port, kind) = self.reopen.remove(i);
            self.take_device(port, kind, None);
        }
    }

    /// These devices, which were on trial, are what they were before (None: not there).
    pub(super) fn devices_back(&mut self, devices: BTreeMap<PortId, Option<DeviceKind>>) {
        self.reopen.retain(|r| !devices.contains_key(&r.1));
        // (first the new ones: one of before may have the same address)
        let (new, old): (Vec<_>, Vec<_>) = devices.into_iter().partition(|(_, k)| k.is_none());
        for (port, _) in new {
            self.drop_device(port);
        }
        for (port, kind) in old {
            let Some(kind) = kind else { continue };
            let name = |k: &DeviceKind| self.devices.info(k).map(|i| i.node_id());
            if let Some((now, before)) = self.kinds.get(&port).and_then(name).zip(name(&kind))
                && now != before
            {
                // (a beacon changed meanwhile has had all of them written)
                self.rename_beacons(&now, &before);
                self.save_beacons("");
            }
            self.put_back(port, kind);
        }
    }

    /// What changes of the trial if the settings file has the device `written` on `port` now.
    /// True: its port does not follow it, a sysop has changed it otherwise or taken it away.
    pub(super) fn moved_written(&mut self, port: PortId, written: &DeviceKind) -> bool {
        let moved = self.is_moved(port);
        if moved && let Some(Some(before)) = self.trial.devices.get_mut(&port) {
            *before = written.clone();
        }
        moved
    }
}

/// Which of the devices that come and go here it is.
fn kind_of(kind: &DeviceKind) -> Option<IpKind> {
    match kind {
        DeviceKind::Axudp(_) => Some(IpKind::Axudp),
        DeviceKind::Axip(_) => Some(IpKind::Axip),
        DeviceKind::Ipkiss(_) => Some(IpKind::Ipkiss),
        _ => None,
    }
}

/// The device as it is typed; what is not comes from `old`, the one there.
fn device(new: &Attach, old: Option<&DeviceKind>) -> Result<DeviceKind, String> {
    let mut kind = match old {
        Some(old) => old.clone(),
        None => match new.kind {
            IpKind::Axudp => DeviceKind::Axudp(Default::default()),
            IpKind::Axip => DeviceKind::Axip(Default::default()),
            IpKind::Ipkiss => DeviceKind::Ipkiss(Default::default()),
        },
    };
    if let Some(there) = kind_of(&kind).filter(|k| *k != new.kind) {
        return Err(format!("the port is {} now, DETACH it first", there.name()));
    }
    let set = |place: &mut u32, value: Option<u32>| *place = value.unwrap_or(*place);
    let name = match &mut kind {
        DeviceKind::Axudp(a) => {
            a.host = new.host.clone();
            set(&mut a.local_port, new.local);
            set(&mut a.remote_port, new.remote);
            &mut a.name
        }
        DeviceKind::Axip(a) => {
            a.host = new.host.clone();
            &mut a.name
        }
        DeviceKind::Ipkiss(i) => {
            i.host = new.host.clone();
            set(&mut i.local_port, new.local);
            set(&mut i.remote_port, new.remote);
            i.axip = new.axip.unwrap_or(i.axip);
            i.crc = new.crc.unwrap_or(i.crc);
            &mut i.name
        }
        _ => return Err("no such device here".into()),
    };
    if let Some(n) = &new.name {
        *name = n.clone();
    }
    kind.normalize();
    Ok(kind)
}

/// The command that attaches the device.
fn typed(number: u32, kind: &DeviceKind) -> String {
    let udp = |local: u32, remote: u32| format!(" L{local} D{remote}");
    let (host, options) = match kind {
        DeviceKind::Axudp(a) => (&a.host, udp(a.local_port, a.remote_port)),
        DeviceKind::Axip(a) => (&a.host, String::new()),
        DeviceKind::Ipkiss(i) => {
            let way = if i.axip { " AXIP".into() } else { udp(i.local_port, i.remote_port) };
            (&i.host, way + if i.crc { "" } else { " NOCRC" })
        }
        _ => return String::new(),
    };
    let what = kind_of(kind).map_or("", IpKind::name);
    let line = format!("ATTACH {number} {what} {host}{options} {}", kind.name().unwrap_or(""));
    line.trim_end().to_string()
}

/// Whether the devices differ in nothing but the channel access.
fn is_same_but_access(a: &DeviceKind, b: &DeviceKind) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    if let Some(access) = b.channel_access() {
        a.set_channel_access(&access);
    }
    if let Some((a, b)) = a.access_mut().zip(b.access_mut()) {
        *a.tx_delay = *b.tx_delay;
        *a.persistence = *b.persistence;
        *a.slot_time = *b.slot_time;
    }
    a == b
}
