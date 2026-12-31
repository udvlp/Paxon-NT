//! The link layer of a port, behind one interface: the core sets up, feeds and ends links the
//! same way whether layer 2 is the AX.25 engine of the core ([`FrameLayer`], frame ports:
//! AXUDP, KISS, 6PACK) or runs in the device ([`DeviceLayer`], link ports: hostmode TNCs,
//! FlexNet).
//!
//! A layer takes the requests of the core ([`LinkLayer`]) and reports what happened on its
//! links as [`LayerEvent`]s. A link is named by a number the layer gives it: the handle of the
//! engine, the TNC channel or the FlexNet QSO.
//!
//! The node works on frame ports, for visitors also on the radio ports of devices, and on a
//! port of its own ([`NodeLayer`]) for the program itself: what it needs of them besides is
//! [`NodeSide`].

mod device;
mod frame;
mod node;

pub(crate) use device::{DeviceLayer, connect_error};
pub(crate) use frame::FrameLayer;
pub(crate) use node::{KeptLinks, NodeLayer};

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::api::{ConnectError, DisconnectReason, LinkHandle, LinkStatus, MyCall, Settings};
use crate::port::PortInfo;
use crate::say::{Say, Words};
use crate::text;
use crate::worker::Job;
use devices::hostmode::RadioId;

/// I frames handed to layer 2 at most (sent, not yet acknowledged, or waiting); more on a link
/// with a longer window.
pub(crate) const TX_LIMIT: usize = 8;

/// The time of a call of the core.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Time {
    pub at: Instant,
    /// Ms since the core began: the clock of the engines.
    pub ms: u64,
}

/// What a connection knows of its link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkRef {
    /// A connect the device has not answered yet: its request number.
    Pending(u32),
    /// The link with this number.
    Link(LinkHandle),
}

impl LinkRef {
    /// The number of the link, if there is one yet.
    pub fn link(self) -> Option<LinkHandle> {
        match self {
            LinkRef::Link(l) => Some(l),
            LinkRef::Pending(_) => None,
        }
    }
}

/// The answer of a layer to a connect.
pub(crate) enum Connecting {
    /// The link is being set up.
    Link { link: LinkHandle, my_call: String },
    /// The device has the request; [`LayerEvent::ConnectResult`] follows.
    Pending { request: u32 },
}

/// How an incoming link is turned away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Without a word.
    Ignore,
    /// Busy: the station is not taken.
    Busy,
    /// No free channel: the station is told so ([`all_busy_text`]).
    NoChannel,
}

/// How a link is ended (the devices' levels, for frame ports too).
pub(crate) use devices::link::DiscLevel;

/// The state of a link for the status bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LinkState {
    /// `unack`: the frames of layer 2 not yet sent or acknowledged (the send queue of the
    /// connection not counted).
    pub status: LinkStatus,
    /// The link is being torn down.
    pub disconnecting: bool,
}

/// A frame for the monitor channel, as the layer has it.
pub(crate) enum Monitored {
    Frame { frame: ax25::Frame, sent: bool },
    Device(devices::hostmode::MonitorFrame),
}

/// What happened on the links of a layer.
pub(crate) enum LayerEvent {
    /// A link the core does not know: a station connected to us (`reset`: again, on a link
    /// that existed; a link found in the device). Answer with [`LinkLayer::accept`] or
    /// [`LinkLayer::refuse`]. `connect_text`: SID and greeting go out once accepted. `radio`:
    /// the radio port of the device, if it tells.
    Incoming {
        link: LinkHandle,
        my_call: String,
        path: String,
        connect_text: bool,
        reset: bool,
        radio: Option<RadioId>,
    },
    /// The answer to [`Connecting::Pending`]: the link and the own call used.
    ConnectResult {
        request: u32,
        result: Result<(LinkHandle, String), ConnectError>,
    },
    /// An outgoing link is up.
    Connected {
        link: LinkHandle,
    },
    /// A link has ended; `path`: the station as the device names it.
    Disconnected {
        link: LinkHandle,
        reason: DisconnectReason,
        path: Option<String>,
    },
    /// Received data; `pid` is that of text ([`ax25::PID_TEXT`]) but on a link of the node.
    Data {
        link: LinkHandle,
        pid: u8,
        data: Vec<u8>,
    },
    /// A station connects to the node or through it ([`ax25::EventKind::NodeIncoming`]).
    NodeIncoming {
        link: LinkHandle,
        my: ax25::Callsign,
        peer: ax25::Callsign,
        via: Vec<ax25::Digi>,
    },
    /// A frame for the node to repeat ([`ax25::EventKind::NodeDigipeat`]).
    NodeDigipeat(Vec<u8>),
    /// All data received so far has been delivered: remote commands may run.
    ReceiveIdle {
        link: LinkHandle,
    },
    Status {
        link: LinkHandle,
        state: LinkState,
    },
    /// A frame reject, as text.
    FrameReject {
        link: LinkHandle,
        text: String,
    },
    /// Whether the station takes a SABME, as a connect has shown (frame ports).
    TakesSabme {
        path: String,
        takes: bool,
    },
    Monitor(Monitored),
    /// Local text of the device for the monitor.
    Local {
        title: String,
        text: String,
    },
}

/// How a stopped layer leaves.
pub(crate) struct Stopped {
    /// Why the links that are still there have ended.
    pub reason: DisconnectReason,
    /// Closes what the layer had open; the core hands it to its worker.
    pub close: Option<Job>,
}

/// The link layer of a port.
pub(crate) trait LinkLayer {
    /// The own calls or the monitor setting may have changed.
    fn apply_settings(&mut self, old: &Settings, new: &Settings);

    /// Starts a connect to `path` with the first of `my_calls` that is free. `radio`: the
    /// radio port of a device, None for its first.
    fn connect(
        &mut self,
        radio: Option<RadioId>,
        my_calls: Vec<String>,
        path: &str,
        now: Time,
    ) -> Result<Connecting, ConnectError>;

    /// Gives up a [`Connecting::Pending`] connect; a link the device sets up for it later is
    /// ended again.
    fn cancel_connect(&mut self, _request: u32) {}

    /// Received lines may be remote commands from the start (else after
    /// [`LayerEvent::ReceiveIdle`]).
    fn remote_at_once(&self) -> bool {
        true
    }

    /// The link runs on the Pactor port of a PTC.
    fn is_pactor(&self, _link: LinkHandle) -> bool {
        false
    }

    /// Its links carry a stream of bytes ([`crate::LinkParams::stream`]).
    fn is_stream(&self) -> bool {
        false
    }

    /// Takes an incoming link ([`LayerEvent::Incoming`]).
    fn accept(&mut self, link: LinkHandle, reset: bool);

    /// Turns an incoming link away.
    /// `busy`: what a station refused for lack of a channel gets ([`all_busy_text`]).
    fn refuse(&mut self, link: LinkHandle, how: Refusal, reset: bool, busy: &[u8]);

    /// Ends a link. Returns whether the layer reports the end ([`LayerEvent::Disconnected`]);
    /// false: the connection ends at once.
    fn disconnect(&mut self, link: LinkHandle, level: DiscLevel) -> bool;

    /// A UI frame from `my_call` to `dest`.
    fn send_ui(&mut self, radio: Option<RadioId>, my_call: &str, dest: &str, data: &[u8]);

    /// Whether the radio channel with the stored ID `id` is on this port (`info`: what the
    /// port told when it opened); Some(radio port) if so.
    fn ui_radio(&self, info: Option<&PortInfo>, id: &str) -> Option<Option<RadioId>>;

    // The rounds: begin, then for every link set_room and send, process, then link_state.

    /// The start of a round.
    fn begin_round(&mut self, _now: Time, _out: &mut Vec<LayerEvent>) {}

    /// The blocks of received data the connection takes now: without room the link goes into
    /// own busy (RNR) until there is room again.
    fn set_room(&mut self, _link: LinkHandle, _room: usize) {}

    /// The longest I field the link sends.
    fn max_info(&self, _link: LinkHandle) -> usize {
        ax25::MAX_INFO
    }

    /// The frames it takes before the first of them is acknowledged.
    fn window(&self, _link: LinkHandle) -> usize {
        TX_LIMIT
    }

    /// Hands data of `queue` to the link as far as it takes it. `connected`: the connection is
    /// up (a device takes data only then). Returns the frames now not yet acknowledged when
    /// the layer counts them itself and has taken something.
    fn send(
        &mut self,
        link: LinkHandle,
        connected: bool,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<usize>;

    /// Layer 2 works on what it has been given.
    fn process(&mut self, _out: &mut Vec<LayerEvent>) {}

    /// Layer 2 has more to do at once.
    fn has_output(&self) -> bool {
        false
    }

    /// The state of a link as layer 2 has it now; None if it reports it by itself
    /// ([`LayerEvent::Status`]).
    fn link_state(&self, _link: LinkHandle) -> Option<LinkState> {
        None
    }

    /// What the layer knows of a link for the link inspector; None if layer 2 is in the
    /// device.
    fn link_stats(&self, _link: LinkHandle) -> Option<crate::api::L2Stats> {
        None
    }

    /// Work besides the links (the transport of a frame port); Err ends the port.
    fn service(&mut self, _now: Time) -> Result<(), String> {
        Ok(())
    }

    /// The time until the layer wants a round at the latest.
    fn next_timer(&self, now: Time) -> Option<Duration>;

    /// Hands the rest of `queue` to the link and lets the layer forget it: the link continues
    /// at the next start of the program. Returns its layer 2 state (`Some(None)`: the device
    /// keeps it); None if it cannot be kept.
    fn save(
        &mut self,
        link: LinkHandle,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<Option<ax25::LinkSnapshot>>;

    /// Ends all links. `send`: the last frames still go out (frame port); `keep_links`: the
    /// device keeps its links (link port).
    fn stop(&mut self, send: bool, keep_links: bool, out: &mut Vec<LayerEvent>) -> Stopped;
}

/// What the node needs of the ports it works on, besides [`LinkLayer`].
pub(crate) trait NodeSide: LinkLayer {
    /// Sets up a link under `my`, the call of any station; `via`: the digipeaters, those up to
    /// the node marked as repeated (which a device cannot have in the way: it leaves them out).
    /// `radio`: as with [`LinkLayer::connect`].
    fn connect_as(
        &mut self,
        radio: Option<RadioId>,
        my: ax25::Callsign,
        peer: ax25::Callsign,
        via: Vec<ax25::Digi>,
        now: Time,
    ) -> Result<LinkRef, DisconnectReason>;

    /// Ends a link once everything has been sent.
    fn finish(&mut self, link: LinkHandle) {
        self.disconnect(link, DiscLevel::End);
    }

    /// The I frames the link takes now, and while none of them waits; None while it is not up.
    fn free(&self, link: LinkHandle) -> Option<(usize, usize)>;

    /// The I frames the link has sent since it was made, the repeated ones included, and those; None:
    /// the device does not tell.
    fn sent(&self, _link: LinkHandle) -> Option<(u32, u32)> {
        None
    }

    /// One I frame.
    fn send_info(&mut self, link: LinkHandle, pid: u8, data: Vec<u8>);

    /// A frame without a link.
    fn send_frame(&mut self, _raw: Vec<u8>) {}
}

/// What a station refused for lack of a free channel gets (remote prompt and "all busy").
pub(crate) fn all_busy_text(say: Words) -> Vec<u8> {
    text::encode(&format!("{}{}\r", text::REMOTE_PROMPT, say(&Say::AllPortsBusy)))
}

/// The own calls with all their SSIDs.
pub(crate) fn own_calls(my_calls: &[MyCall]) -> Vec<String> {
    my_calls.iter().flat_map(|m| m.ssids.iter().map(|&s| m.with_ssid(s))).collect()
}

/// The own calls for a link device: each call with its SSIDs.
pub(crate) fn link_calls(my_calls: &[MyCall]) -> Vec<Vec<String>> {
    my_calls.iter().map(|m| m.ssids.iter().map(|&s| m.with_ssid(s)).collect()).collect()
}
