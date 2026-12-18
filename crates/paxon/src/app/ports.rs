//! The ports of the devices as the program knows them: their state, the radio ports of link
//! devices, and which device of the settings each one is.

use std::collections::{BTreeMap, BTreeSet};

use paxcore::{DeviceStatus, PortInfo, RadioPort};

/// What the program knows about a port.
#[derive(Clone, Debug)]
pub(super) struct PortState {
    pub(super) status: DeviceStatus,
    pub(super) text: String,
    pub(super) info: Option<PortInfo>,
}

#[derive(Debug)]
pub(super) struct Ports {
    /// The state of each port the core has reported.
    pub(super) states: BTreeMap<u32, PortState>,
    /// Ports of link devices (hostmode, FlexNet).
    pub(super) link: BTreeSet<u32>,
    /// The radio ports of the link devices that have started (Event::RadioPorts).
    pub(super) radio: BTreeMap<u32, Vec<RadioPort>>,
    /// What those devices say about themselves (Event::RadioPorts).
    pub(super) versions: BTreeMap<u32, String>,
    /// The core's port of each device of the settings, in their order.
    pub(super) devices: Vec<u32>,
    /// The next port number not used yet (a removed device's number is not used again).
    pub(super) next: u32,
}

impl Ports {
    /// The ports of `count` devices numbered by their place; `link` the link devices.
    pub(super) fn new(link: BTreeSet<u32>, count: u32) -> Ports {
        Ports {
            states: BTreeMap::new(),
            link,
            radio: BTreeMap::new(),
            versions: BTreeMap::new(),
            devices: (0..count).collect(),
            next: count,
        }
    }

    /// The place in the settings of the device with `port`.
    pub(super) fn device_index(&self, port: u32) -> Option<usize> {
        self.devices.iter().position(|&p| p == port)
    }

    /// Forgets a removed device's port.
    pub(super) fn remove(&mut self, port: u32) {
        self.link.remove(&port);
        self.radio.remove(&port);
        self.versions.remove(&port);
        self.states.remove(&port);
    }
}
