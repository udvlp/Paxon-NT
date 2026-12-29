//! The link layer of a link port: layer 2 runs in the device (hostmode TNC, FlexNet, an extension);
//! the layer gives it commands and turns what it reports into [`LayerEvent`]s.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use ax25::Callsign;
use devices::hostmode::{
    self as hm, LinkCommand, LinkDevice, LinkEvent, RadioId, RadioPort, Refusal as HmRefusal,
};

use super::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkRef, LinkState, Monitored, NodeSide, Refusal,
    Stopped, TX_LIMIT, Time, link_calls,
};
use crate::api::{
    ConnectError, DisconnectReason, LinkFlags, LinkHandle, LinkParams, LinkStatus, Settings,
};
use crate::port::PortInfo;

/// A connect on a link port that the device has not begun by then fails with a timeout.
const LINK_CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
/// Longest wait for the answer of a link device after the deadline: the device took the
/// request but does not answer.
const LINK_ANSWER_GRACE: Duration = Duration::from_secs(30);

/// A connect waiting for the device's answer.
struct PendingConnect {
    request: u32,
    deadline: Instant,
}

/// What the layer counts of a link: the frames not yet sent or acknowledged as the last link
/// status said, and the pieces handed to the device since then.
#[derive(Clone, Copy, Default)]
struct Counts {
    unack: usize,
    sent: usize,
    /// The most of both, if the device wants another limit than [`TX_LIMIT`].
    window: Option<usize>,
    /// It is up: taken, or answered by the station.
    up: bool,
    /// The device keeps what it receives ([`LinkCommand::Hold`]).
    held: bool,
    /// To be ended once everything has been sent ([`NodeSide::finish`]).
    finishing: bool,
}

impl Counts {
    fn window(&self) -> usize {
        self.window.map_or(TX_LIMIT, |w| w.max(TX_LIMIT))
    }
}

pub(crate) struct DeviceLayer {
    device: Option<Box<dyn LinkDevice>>,
    /// The worker starts the device.
    opening: bool,
    /// Commands for the device given while it starts.
    queued: Vec<LinkCommand>,
    /// The port was stopped while its device started: how to close the device when it comes.
    keep_links: bool,
    params: LinkParams,
    radio: Vec<RadioPort>,
    pending: Vec<PendingConnect>,
    next_request: u32,
    counts: BTreeMap<u16, Counts>,
    /// The channel of the Pactor port of a PTC (LinkEvent::Info).
    pactor: Option<u16>,
    /// The calls of other programs, which the device takes connects for as well.
    guests: Vec<Callsign>,
    /// Other programs want all frames, whatever the monitor shows.
    watched: bool,
    /// The calls of the node, if it works on one of the radio ports: it takes the connects to
    /// them, and wants all frames.
    node_calls: Vec<Callsign>,
}

pub(crate) fn connect_error(e: hm::ConnectError) -> ConnectError {
    match e {
        hm::ConnectError::NoSsid => ConnectError::NoSsid,
        hm::ConnectError::NotSimultaneous => ConnectError::NotSimultaneous,
        hm::ConnectError::ChannelAlreadyConnected => ConnectError::ChannelAlreadyConnected,
        hm::ConnectError::NoFreeChannel => ConnectError::NoFreeChannel,
        hm::ConnectError::DeviceError => ConnectError::DeviceError,
        hm::ConnectError::Timeout => ConnectError::DeviceTimeout,
    }
}

/// A link number of the core as the handle of the device.
fn handle(link: LinkHandle) -> Option<u16> {
    u16::try_from(link.0).ok()
}

impl DeviceLayer {
    /// The layer of a device the worker starts.
    pub fn new(params: LinkParams) -> DeviceLayer {
        DeviceLayer {
            device: None,
            opening: true,
            queued: Vec::new(),
            keep_links: false,
            params,
            radio: Vec::new(),
            pending: Vec::new(),
            next_request: 1,
            counts: BTreeMap::new(),
            pactor: None,
            guests: Vec::new(),
            watched: false,
            node_calls: Vec::new(),
        }
    }

    /// Whether the worker has yet to start the device.
    pub fn is_opening(&self) -> bool {
        self.opening
    }

    /// Hands a command to the device, or keeps it for the device that starts; false when the
    /// device has ended.
    pub fn command(&mut self, c: LinkCommand) -> bool {
        if self.opening {
            self.queued.push(c);
            return true;
        }
        self.device.as_ref().is_some_and(|d| d.command(c))
    }

    /// The worker has started the device. Returns the job that closes it again when the port
    /// has been stopped in the meantime.
    pub fn opened(&mut self, device: Box<dyn LinkDevice>) -> Option<crate::worker::Job> {
        let mut queued = std::mem::take(&mut self.queued);
        if !self.opening {
            // stopped meanwhile: its connects have failed already (`stop`), the rest (the data
            // of links kept in the TNC) still goes before the device closes
            queued.retain(|c| !matches!(c, LinkCommand::Connect { .. }));
        }
        for c in queued {
            device.command(c);
        }
        if self.opening {
            self.opening = false;
            self.device = Some(device);
            None
        } else {
            Some(Self::close_job(device, self.keep_links))
        }
    }

    /// The device has ended by itself (after an error).
    pub fn closed(&mut self) {
        self.device = None;
        // one that ends while the worker still hands it over
        self.opening = false;
    }

    pub fn pings(&self) -> bool {
        self.params.pings
    }

    pub fn views(&self) -> bool {
        self.params.views
    }

    /// The radio ports of the device and its Pactor channel.
    pub fn set_info(&mut self, radio: Vec<RadioPort>, pactor: Option<u16>) {
        self.radio = radio;
        self.pactor = pactor;
    }

    pub fn radio_ports(&self) -> &[RadioPort] {
        &self.radio
    }

    /// What other programs want of the device ([`crate::CoreLink::programs_written`]): the
    /// connects to their calls, and all frames.
    pub fn serve_programs(&mut self, guests: &[Callsign], watched: bool, settings: &Settings) {
        if self.guests != guests {
            self.guests = guests.to_vec();
            self.command(LinkCommand::OwnCalls(self.calls(settings)));
        }
        let before = self.monitor(settings);
        self.watched = watched;
        let now = self.monitor(settings);
        if now != before {
            self.command(LinkCommand::Monitor(now));
        }
    }

    /// The calls of the node ([`Self::node_calls`]); none: it does not work here.
    pub fn serve_node(&mut self, calls: &[Callsign], settings: &Settings) {
        if self.node_calls == calls {
            return;
        }
        let before = self.monitor(settings);
        self.node_calls = calls.to_vec();
        self.command(LinkCommand::OwnCalls(self.calls(settings)));
        let now = self.monitor(settings);
        if now != before {
            self.command(LinkCommand::Monitor(now));
        }
    }

    /// (The SSIDs of the node are one list, as those of a call of the program are: the channels
    /// of a TNC get them in turn with the others.)
    fn calls(&self, settings: &Settings) -> Vec<Vec<String>> {
        let node: Vec<String> = self.node_calls.iter().map(|c| c.to_string()).collect();
        let node = Some(node).filter(|n| !n.is_empty());
        let guests = self.guests.iter().map(|c| vec![c.to_string()]);
        link_calls(&settings.my_calls).into_iter().chain(node).chain(guests).collect()
    }

    /// The bits of the monitor the device is asked for (the core shows what the settings say).
    fn monitor(&self, settings: &Settings) -> u32 {
        let all = hm::monitor::ENABLED | hm::monitor::INFORMATION_CONTENT;
        let watched = self.watched || !self.node_calls.is_empty();
        settings.monitor | if watched { all } else { 0 }
    }

    /// Closes a device in a job.
    pub fn close_job(device: Box<dyn LinkDevice>, keep_links: bool) -> crate::worker::Job {
        Box::new(move || {
            let mut device = device;
            device.close(keep_links);
        })
    }

    /// The radio port for connects and UI frames without a choice: the first one.
    fn default_radio(&self) -> RadioId {
        self.radio.first().map_or(RadioId::Only, |r| r.handle)
    }

    /// An event of the device about its links as an event of the layer.
    pub fn event(&mut self, e: LinkEvent, out: &mut Vec<LayerEvent>) {
        let ev = match e {
            LinkEvent::ConnectResult { request, result } => {
                let wanted = self.pending.iter().position(|p| p.request == request);
                let Some(k) = wanted else {
                    // given up meanwhile: a link set up late is ended again
                    if let Ok((handle, _)) = result {
                        self.command(LinkCommand::Disconnect { handle, level: DiscLevel::Cancel });
                    }
                    return;
                };
                self.pending.remove(k);
                if let Ok((h, _)) = &result {
                    self.counts.remove(h);
                }
                let result = result.map(|(h, me)| (LinkHandle::from(h), me)).map_err(connect_error);
                LayerEvent::ConnectResult { request, result }
            }
            LinkEvent::Connected { handle, path: _ } => {
                self.counts.entry(handle).or_default().up = true;
                LayerEvent::Connected { link: LinkHandle::from(handle) }
            }
            LinkEvent::Incoming { handle, path, my_call, connect_text, radio } => {
                self.counts.remove(&handle);
                LayerEvent::Incoming {
                    link: LinkHandle::from(handle),
                    my_call,
                    path,
                    connect_text,
                    reset: false,
                    radio,
                }
            }
            LinkEvent::Disconnected { handle, reason, path } => {
                self.counts.remove(&handle);
                LayerEvent::Disconnected { link: LinkHandle::from(handle), reason, path }
            }
            LinkEvent::FrameReject { handle, text } => LayerEvent::FrameReject {
                link: LinkHandle::from(handle),
                text: text.trim().to_string(),
            },
            LinkEvent::Data { handle, data } => {
                LayerEvent::Data { link: LinkHandle::from(handle), pid: ax25::PID_TEXT, data }
            }
            LinkEvent::ReceiveIdle { handle } => {
                LayerEvent::ReceiveIdle { link: LinkHandle::from(handle) }
            }
            LinkEvent::LinkStatus { handle, status } => {
                let c = self.counts.entry(handle).or_default();
                (c.unack, c.sent, c.window) = (status.unack, 0, status.window);
                if c.finishing && c.unack == 0 {
                    c.finishing = false;
                    self.command(LinkCommand::Disconnect { handle, level: DiscLevel::End });
                }
                LayerEvent::Status {
                    link: LinkHandle::from(handle),
                    state: LinkState {
                        status: LinkStatus {
                            flags: LinkFlags::from_bits(status.ax25_state),
                            unack: status.unack,
                            tries: status.tries,
                            frack: status.frack,
                            max_frame: status.max_frame,
                        },
                        disconnecting: status.disconnecting,
                    },
                }
            }
            LinkEvent::Monitor(m) => LayerEvent::Monitor(Monitored::Device(m)),
            LinkEvent::LocalMonitor { title, text } => LayerEvent::Local { title, text },
            // the device itself: the core
            LinkEvent::Device(_)
            | LinkEvent::Info { .. }
            | LinkEvent::Pinged { .. }
            | LinkEvent::View { .. } => return,
        };
        out.push(ev);
    }

    /// Fails the connects still waiting for the device.
    fn fail_pending(&mut self, e: ConnectError, out: &mut Vec<LayerEvent>) {
        for p in std::mem::take(&mut self.pending) {
            out.push(LayerEvent::ConnectResult { request: p.request, result: Err(e) });
        }
    }
}

impl LinkLayer for DeviceLayer {
    fn apply_settings(&mut self, old: &Settings, new: &Settings) {
        if old.my_calls != new.my_calls {
            self.command(LinkCommand::OwnCalls(self.calls(new)));
        }
        if self.monitor(old) != self.monitor(new) {
            self.command(LinkCommand::Monitor(self.monitor(new)));
        }
    }

    fn connect(
        &mut self,
        radio: Option<RadioId>,
        my_calls: Vec<String>,
        path: &str,
        now: Time,
    ) -> Result<Connecting, ConnectError> {
        let request = self.next_request;
        self.next_request = self.next_request.wrapping_add(1).max(1);
        let deadline = now.at + LINK_CONNECT_TIMEOUT;
        let sent = self.command(LinkCommand::Connect {
            request,
            port: radio.unwrap_or_else(|| self.default_radio()),
            path: path.to_string(),
            my_calls,
            deadline,
        });
        if !sent {
            return Err(ConnectError::DeviceError);
        }
        self.pending.push(PendingConnect { request, deadline });
        Ok(Connecting::Pending { request })
    }

    fn cancel_connect(&mut self, request: u32) {
        self.pending.retain(|p| p.request != request);
    }

    fn remote_at_once(&self) -> bool {
        !self.params.remote_after_idle
    }

    fn is_stream(&self) -> bool {
        self.params.stream
    }

    fn is_pactor(&self, link: LinkHandle) -> bool {
        self.pactor.is_some_and(|p| LinkHandle::from(p) == link)
    }

    fn accept(&mut self, link: LinkHandle, _reset: bool) {
        if let Some(handle) = handle(link) {
            self.counts.entry(handle).or_default().up = true;
            self.command(LinkCommand::Accept { handle });
        }
    }

    fn refuse(&mut self, link: LinkHandle, how: Refusal, _reset: bool, busy: &[u8]) {
        let how = match how {
            Refusal::Ignore => HmRefusal::Ignore,
            Refusal::Busy | Refusal::NoChannel => HmRefusal::Busy { text: busy.to_vec() },
        };
        if let Some(handle) = handle(link) {
            self.command(LinkCommand::Refuse { handle, how });
        }
    }

    fn disconnect(&mut self, link: LinkHandle, level: DiscLevel) -> bool {
        let sent = handle(link)
            .is_some_and(|handle| self.command(LinkCommand::Disconnect { handle, level }));
        // killed: the connection ends at once, whatever the device reports later
        level != DiscLevel::Kill && sent
    }

    fn send_ui(&mut self, radio: Option<RadioId>, my_call: &str, dest: &str, data: &[u8]) {
        let port = radio.unwrap_or_else(|| self.default_radio());
        self.command(LinkCommand::SendUi {
            port,
            dest: dest.to_string(),
            my_call: my_call.to_string(),
            text: data.to_vec(),
        });
    }

    fn ui_radio(&self, _info: Option<&PortInfo>, id: &str) -> Option<Option<RadioId>> {
        self.radio.iter().find(|r| r.id == id).map(|r| Some(r.handle))
    }

    fn begin_round(&mut self, now: Time, out: &mut Vec<LayerEvent>) {
        let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| now.at > p.deadline + LINK_ANSWER_GRACE);
        self.pending = keep;
        for p in gone {
            out.push(LayerEvent::ConnectResult {
                request: p.request,
                result: Err(ConnectError::DeviceTimeout),
            });
        }
    }

    fn set_room(&mut self, link: LinkHandle, room: usize) {
        let Some(handle) = handle(link) else { return };
        let on = room == 0;
        // (one that is not known by its state yet takes all)
        if !on && !self.counts.contains_key(&handle) {
            return;
        }
        let c = self.counts.entry(handle).or_default();
        if std::mem::replace(&mut c.held, on) != on {
            self.command(LinkCommand::Hold { handle, on });
        }
    }

    fn send(
        &mut self,
        link: LinkHandle,
        connected: bool,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<usize> {
        let h = handle(link)?;
        let mut c = self.counts.get(&h).copied().unwrap_or_default();
        let mut sent = false;
        while connected && c.unack + c.sent < c.window() {
            let Some(data) = queue.pop_front() else {
                break;
            };
            if !self.command(LinkCommand::Send { handle: h, data }) {
                break;
            }
            c.sent += 1;
            sent = true;
        }
        if !sent {
            return None;
        }
        self.counts.insert(h, c);
        Some(c.unack + c.sent)
    }

    fn window(&self, link: LinkHandle) -> usize {
        handle(link).and_then(|h| self.counts.get(&h)).map_or(TX_LIMIT, Counts::window)
    }

    fn next_timer(&self, now: Time) -> Option<Duration> {
        self.pending
            .iter()
            .map(|p| (p.deadline + LINK_ANSWER_GRACE).saturating_duration_since(now.at))
            .min()
    }

    fn save(
        &mut self,
        link: LinkHandle,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<Option<ax25::LinkSnapshot>> {
        let handle = handle(link)?;
        while let Some(data) = queue.pop_front() {
            self.command(LinkCommand::Send { handle, data });
        }
        self.counts.remove(&handle);
        Some(None)
    }

    fn stop(&mut self, _send: bool, keep_links: bool, out: &mut Vec<LayerEvent>) -> Stopped {
        let mut reason = DisconnectReason::Normal;
        let mut close = None;
        if self.opening {
            // closed when the worker hands it over
            self.opening = false;
            self.keep_links = keep_links;
        } else if let Some(d) = self.device.take() {
            close = Some(Self::close_job(d, keep_links));
        } else {
            // the device has ended by itself
            reason = DisconnectReason::LinkFailure;
        }
        self.fail_pending(ConnectError::DeviceError, out);
        self.counts.clear();
        Stopped { reason, close }
    }
}

impl NodeSide for DeviceLayer {
    fn connect_as(
        &mut self,
        radio: Option<RadioId>,
        my: Callsign,
        peer: Callsign,
        via: Vec<ax25::Digi>,
        now: Time,
    ) -> Result<LinkRef, DisconnectReason> {
        let digis = via.iter().filter(|d| !d.repeated).map(|d| d.call);
        let path: Vec<String> = std::iter::once(peer).chain(digis).map(|c| c.to_string()).collect();
        match self.connect(radio, vec![my.to_string()], &path.join(" "), now) {
            Ok(Connecting::Link { link, .. }) => Ok(LinkRef::Link(link)),
            Ok(Connecting::Pending { request }) => Ok(LinkRef::Pending(request)),
            Err(_) => Err(DisconnectReason::LinkFailure),
        }
    }

    fn free(&self, link: LinkHandle) -> Option<(usize, usize)> {
        let c = self.counts.get(&handle(link)?).filter(|c| c.up)?;
        Some((TX_LIMIT.saturating_sub(c.unack + c.sent), TX_LIMIT))
    }

    /// (A device sends text only.)
    fn send_info(&mut self, link: LinkHandle, pid: u8, data: Vec<u8>) {
        let Some(handle) = handle(link).filter(|_| pid == ax25::PID_TEXT) else { return };
        if self.command(LinkCommand::Send { handle, data }) {
            self.counts.entry(handle).or_default().sent += 1;
        }
    }

    fn finish(&mut self, link: LinkHandle) {
        match handle(link).and_then(|h| self.counts.get_mut(&h)) {
            Some(c) if c.unack + c.sent > 0 => c.finishing = true,
            _ => drop(self.disconnect(link, DiscLevel::End)),
        }
    }
}
