//! The state a client builds from the events, kept by the core as well: from it the core
//! answers [`crate::Command::Snapshot`], so that a client that comes later (or comes back)
//! starts where the others are. It follows the events as they go out, by the rules a client
//! applies to them (a disconnected channel has no link, no transfer and no send queue).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use devices::hostmode::RadioPort;

use crate::api::{
    ChannelInfo, ChannelNo, ConnStatus, Event, LinkStatus, Settings, TransferProgress,
};
use crate::ids::PortId;
use crate::port::{DeviceStatus, PortInfo};

/// What [`crate::Event::Snapshot`] tells: the state of the core without the journals of the
/// consoles (those come page by page, [`crate::Command::JournalPage`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub settings: Settings,
    /// Counts the changes of the settings ([`crate::Command::Settings`]).
    pub revision: u64,
    /// The ports, by number.
    pub ports: Vec<PortSnapshot>,
    /// The connection channels, channel 1 first (the monitor has none).
    pub channels: Vec<ChannelSnapshot>,
    /// All stations of the station database, as [`crate::Event::Stations`] tells them at the
    /// start: for a client that comes later (None: a core before 4.0.4036).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stations: Option<Vec<crate::Station>>,
    /// The beacons ([`crate::Event::Beacons`]); None: a core that knows only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacons: Option<Vec<crate::BeaconInfo>>,
    /// The first beacon that repeats, for clients that know only one
    /// ([`crate::Event::Beacon`]); None: none, or an older core.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beacon: Option<crate::BeaconState>,
}

/// A port as its events last told it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortSnapshot {
    pub port: PortId,
    pub status: DeviceStatus,
    /// What the device says beyond its status ([`crate::Event::PortStatus`]).
    pub detail: String,
    pub info: Option<PortInfo>,
    /// The radio ports of a link port ([`crate::Event::RadioPorts`]).
    pub radio: Option<RadioPorts>,
}

/// What [`crate::Event::RadioPorts`] told of a link port.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioPorts {
    pub device_name: String,
    pub version: String,
    pub ports: Vec<RadioPort>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pings: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub views: bool,
}

/// A channel as its events last told it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelSnapshot {
    pub info: ChannelInfo,
    pub link: Option<LinkStatus>,
    pub transfer: Option<TransferProgress>,
    /// A transfer can be cancelled ([`crate::Event::CanCancel`]).
    pub can_cancel: bool,
    /// The files of the send queue and how many of them wait ([`crate::Event::SendQueue`]).
    pub send_queue: Vec<String>,
    pub waiting: usize,
    /// Kept for a connect being entered ([`crate::Command::Reserve`]).
    pub reserved: bool,
}

/// The state of the ports and channels as the events have told it.
#[derive(Default)]
pub(crate) struct State {
    pub ports: BTreeMap<PortId, PortSnapshot>,
    pub channels: Vec<ChannelSnapshot>,
}

impl State {
    pub fn new(channels: usize) -> State {
        let mut s = State::default();
        s.set_channels(channels);
        s
    }

    fn set_channels(&mut self, n: usize) {
        self.channels.truncate(n);
        for channel in ChannelNo::up_to(n).skip(self.channels.len()) {
            let info = ChannelInfo { channel, ..ChannelInfo::default() };
            self.channels.push(ChannelSnapshot { info, ..ChannelSnapshot::default() });
        }
    }

    /// The state of channel `no`.
    fn channel(&mut self, no: ChannelNo) -> Option<&mut ChannelSnapshot> {
        self.channels.get_mut(no.get() - 1)
    }

    /// Takes what an event tells of the state.
    pub fn take(&mut self, e: &Event) {
        match e {
            Event::Channels { count: n } => self.set_channels(*n),
            Event::Channel { info } => {
                if let Some(c) = self.channel(info.channel) {
                    if info.status == ConnStatus::Disconnected {
                        c.link = None;
                        c.transfer = None;
                        c.can_cancel = false;
                        c.send_queue.clear();
                        c.waiting = 0;
                    }
                    c.info = info.clone();
                }
            }
            Event::LinkStatus { channel: no, status } => {
                if let Some(c) = self.channel(*no) {
                    c.link = Some(*status);
                }
            }
            Event::Transfer { channel: no, progress } => {
                if let Some(c) = self.channel(*no) {
                    c.transfer = progress.clone();
                }
            }
            Event::CanCancel { channel: no, can } => {
                if let Some(c) = self.channel(*no) {
                    c.can_cancel = *can;
                    if !can {
                        c.transfer = None;
                    }
                }
            }
            Event::SendQueue { channel: no, files, waiting } => {
                if let Some(c) = self.channel(*no) {
                    c.send_queue = files.clone();
                    c.waiting = *waiting;
                }
            }
            Event::PortStatus { port, status, detail, info } => {
                let old = self.ports.remove(port);
                let (old_info, radio) = old.map_or((None, None), |p| (p.info, p.radio));
                self.ports.insert(
                    *port,
                    PortSnapshot {
                        port: *port,
                        status: *status,
                        detail: detail.clone(),
                        info: info.clone().or(old_info),
                        radio,
                    },
                );
            }
            Event::RadioPorts { port, device_name, version, ports, pings, views } => {
                let p = self.ports.entry(*port).or_insert_with(|| PortSnapshot {
                    port: *port,
                    status: DeviceStatus::Init,
                    detail: String::new(),
                    info: None,
                    radio: None,
                });
                p.radio = Some(RadioPorts {
                    device_name: device_name.clone(),
                    version: version.clone(),
                    ports: ports.clone(),
                    pings: *pings,
                    views: *views,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::ch;

    #[test]
    fn the_state_follows_the_events() {
        let mut s = State::new(2);
        let info = |status| ChannelInfo {
            channel: ch(1),
            status,
            call: "DB0ABC".into(),
            ..ChannelInfo::default()
        };
        s.take(&Event::Channel { info: info(ConnStatus::Connected) });
        s.take(&Event::LinkStatus { channel: ch(1), status: LinkStatus::default() });
        s.take(&Event::SendQueue { channel: ch(1), files: vec!["a.txt".into()], waiting: 1 });
        s.take(&Event::Transfer { channel: ch(1), progress: Some(TransferProgress::default()) });
        s.take(&Event::CanCancel { channel: ch(1), can: true });
        let c = &s.channels[0];
        assert!(c.link.is_some() && c.transfer.is_some() && c.can_cancel);
        assert_eq!((c.send_queue.len(), c.waiting), (1, 1));
        // disconnected: all of it gone
        s.take(&Event::Channel { info: info(ConnStatus::Disconnected) });
        let c = &s.channels[0];
        assert!(c.link.is_none() && c.transfer.is_none() && !c.can_cancel);
        assert!(c.send_queue.is_empty());
        assert_eq!(c.info.call, "DB0ABC");
        s.take(&Event::Channels { count: 4 });
        assert_eq!(s.channels.len(), 4);
        assert_eq!(s.channels[3].info.channel, 4);
        // a port keeps its info and radio ports when its status changes
        let pi = PortInfo { name: "AXUDP".into(), ..PortInfo::default() };
        s.take(&Event::PortStatus {
            port: PortId(3),
            status: DeviceStatus::Init,
            detail: "".into(),
            info: Some(pi),
        });
        s.take(&Event::RadioPorts {
            port: PortId(3),
            device_name: "TNC2".into(),
            version: "2.7".into(),
            ports: vec![],
            pings: false,
            views: true,
        });
        s.take(&Event::PortStatus {
            port: PortId(3),
            status: DeviceStatus::Ready,
            detail: "ok".into(),
            info: None,
        });
        let p = &s.ports[&PortId(3)];
        assert_eq!(p.info.as_ref().unwrap().name, "AXUDP");
        assert_eq!(p.radio.as_ref().unwrap().device_name, "TNC2");
        assert_eq!(p.status, DeviceStatus::Ready);
    }
}
