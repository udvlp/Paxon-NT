//! The ports of the devices as the program knows them: their state, the radio ports of link
//! devices, and which device of the settings each one is.

use portable::time::Instant;
use std::collections::{BTreeMap, BTreeSet};

use crate::device_page::{DeviceClass, DeviceContext, PortView};
use paxcore::{CoreLink, DeviceStatus, PortId, PortInfo, RadioId, RadioPort, SignalStats};

use super::RadioChannel;

/// What the program knows about a port.
#[derive(Clone, Debug)]
pub(super) struct PortState {
    pub(super) status: DeviceStatus,
    /// What the device says beyond its status, in the core's language.
    pub(super) detail: String,
    pub(super) info: Option<PortInfo>,
}

impl PortState {
    /// The state as the window shows it, in its language.
    pub(super) fn text(&self) -> String {
        crate::status_text::port_text(self.status, &self.detail)
    }
}

#[derive(Debug)]
pub(super) struct Ports {
    /// The state of each port the core has reported.
    pub(super) states: BTreeMap<PortId, PortState>,
    /// Ports of link devices (hostmode, FlexNet).
    pub(super) link: BTreeSet<PortId>,
    /// The radio ports of the link devices that have started (Event::RadioPorts).
    pub(super) radio: BTreeMap<PortId, Vec<RadioPort>>,
    /// Those that ask stations whether they hear them, and those that tell how their modem
    /// stands (Event::RadioPorts).
    pub(super) pings: BTreeSet<PortId>,
    pub(super) views: BTreeSet<PortId>,
    /// What those devices say about themselves (Event::RadioPorts).
    pub(super) versions: BTreeMap<PortId, String>,
    /// How the soundmodems receive, as told last ([`super::signal`]).
    pub(super) signals: BTreeMap<PortId, SignalStats>,
    /// Until when the TNCs calibrate, as started here ([`super::calibration`]).
    pub(super) calibrations: BTreeMap<PortId, Instant>,
    /// The core's port of each device of the settings, in their order.
    pub(super) devices: Vec<PortId>,
    /// The next port number not used yet (a removed device's number is not used again).
    pub(super) next: PortId,
    /// The devices of the computer of the core, as last told (Event::Hardware).
    pub(super) hardware: paxcore::Hardware,
}

impl Ports {
    /// The ports of `count` devices numbered by their place; `link` the link devices.
    pub(super) fn new(link: BTreeSet<PortId>, count: u32) -> Ports {
        Ports {
            states: BTreeMap::new(),
            link,
            radio: BTreeMap::new(),
            pings: BTreeSet::new(),
            views: BTreeSet::new(),
            versions: BTreeMap::new(),
            signals: BTreeMap::new(),
            calibrations: BTreeMap::new(),
            devices: (0..count).map(PortId).collect(),
            next: PortId(count),
            hardware: paxcore::Hardware::default(),
        }
    }

    /// The place in the settings of the device with `port`.
    pub(super) fn device_index(&self, port: PortId) -> Option<usize> {
        self.devices.iter().position(|&p| p == port)
    }

    /// The ports of the devices for the settings of `core`.
    pub(super) fn device_context(&self, core: &dyn CoreLink) -> DeviceContext {
        DeviceContext {
            ports: self.devices.clone(),
            next_port: self.next,
            views: self.devices.iter().map(|&p| (p, self.view(p))).collect(),
            hardware: self.hardware.clone(),
            unknown: DeviceClass::unknown_to(core),
            numbers_ports: core.numbers_ports(),
            access_channels: if core.has_node_link_ports() {
                self.access_channels()
            } else {
                Vec::new()
            },
            names_devices: core.names_devices(),
            lends_ports: core.lends_ports(),
            test_signals: core.sends_test_signals(),
            checks_ports: core.checks_ports(),
            tunes_radios: core.tunes_radios(),
            sets_access: core.sets_channel_access(),
            calibrations: self.calibrations.clone(),
        }
    }

    /// The radio channels of the devices with layer 2 of their own, but that for Pactor.
    fn access_channels(&self) -> Vec<(PortId, PortInfo)> {
        let all = self.radio.iter().flat_map(|(no, radios)| radios.iter().map(move |r| (*no, r)));
        let all = all.filter(|(_, r)| r.handle != RadioId::PACTOR);
        let info = |r: &RadioPort| PortInfo {
            name: r.name.clone(),
            id: r.id.clone(),
            ..PortInfo::default()
        };
        all.map(|(no, r)| (no, info(r))).collect()
    }

    /// What the device pages show of `port`.
    pub(super) fn view(&self, port: PortId) -> PortView {
        let s = self.states.get(&port);
        PortView {
            status: s.map(|s| s.status),
            text: s.map(PortState::text).unwrap_or_default(),
            detail: s.map(|s| s.detail.clone()).unwrap_or_default(),
            radio: self
                .radio
                .get(&port)
                .map(|v| v.iter().map(|r| (r.handle, r.name.clone())).collect())
                .unwrap_or_default(),
            signal: self.signals.get(&port).cloned(),
            calibration: s
                .and_then(|s| Some(s.info.as_ref()?.calibration.clone()))
                .unwrap_or_default(),
            version: self.versions.get(&port).cloned().unwrap_or_default(),
        }
    }

    /// The ports to connect on: each radio port of a link device, each other port that has
    /// reported itself; `name` makes the name shown of that a port reported.
    pub(super) fn radio_channels(
        &self,
        name: impl Fn(PortId, &str) -> String,
    ) -> Vec<RadioChannel> {
        let mut out = Vec::new();
        let numbers: BTreeSet<PortId> =
            self.states.keys().chain(self.radio.keys()).copied().collect();
        for no in numbers {
            if self.link.contains(&no) {
                for r in self.radio.get(&no).into_iter().flatten() {
                    out.push(RadioChannel {
                        port: no,
                        radio: Some(r.handle),
                        name: name(no, &r.name),
                        id: r.id.clone(),
                    });
                }
            } else if let Some(i) = self.states.get(&no).and_then(|s| s.info.as_ref()) {
                out.push(RadioChannel {
                    port: no,
                    radio: None,
                    name: name(no, &i.name),
                    id: i.id.clone(),
                });
            }
        }
        out
    }

    /// What a link device told of itself (Event::RadioPorts).
    pub(super) fn radio_told(&mut self, port: PortId, told: paxcore::RadioPorts) {
        self.radio.insert(port, told.ports);
        self.versions.insert(port, told.version);
        for (all, on) in [(&mut self.pings, told.pings), (&mut self.views, told.views)] {
            if on {
                all.insert(port);
            } else {
                all.remove(&port);
            }
        }
    }

    /// Forgets a removed device's port.
    pub(super) fn remove(&mut self, port: PortId) {
        self.link.remove(&port);
        self.radio.remove(&port);
        self.pings.remove(&port);
        self.views.remove(&port);
        self.versions.remove(&port);
        self.signals.remove(&port);
        self.calibrations.remove(&port);
        self.states.remove(&port);
    }
}
