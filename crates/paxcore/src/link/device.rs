//! The link layer of a link port: layer 2 runs in the device (hostmode TNC, FlexNet); the layer
//! gives it commands and turns what it reports into [`LayerEvent`]s.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use devices::hostmode::{
    self as hm, LinkCommand, LinkDevice, LinkEvent, RadioPort, Refusal as HmRefusal,
};

use super::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkState, Monitored, Refusal, Stopped, TX_LIMIT,
    Time, all_busy_text, link_calls,
};
use crate::api::{ConnectError, DisconnectReason, LinkParams, LinkStatus, Settings};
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
}

fn connect_error(e: hm::ConnectError) -> ConnectError {
    match e {
        hm::ConnectError::NoSsid => ConnectError::NoSsid,
        hm::ConnectError::NotSimultaneous => ConnectError::NotSimultaneous,
        hm::ConnectError::ChannelAlreadyConnected => ConnectError::ChannelAlreadyConnected,
        hm::ConnectError::NoFreeChannel => ConnectError::NoFreeChannel,
        hm::ConnectError::DeviceError => ConnectError::DeviceError,
        hm::ConnectError::Timeout => ConnectError::DeviceTimeout,
    }
}

fn disconnect_reason(r: hm::Reason) -> DisconnectReason {
    match r {
        hm::Reason::Normal => DisconnectReason::Normal,
        hm::Reason::Busy => DisconnectReason::Busy,
        hm::Reason::LinkFailure => DisconnectReason::LinkFailure,
    }
}

/// A link number of the core as the handle of the device.
fn handle(link: u32) -> Option<u16> {
    u16::try_from(link).ok()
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
        }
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

    /// The radio ports of the device and its Pactor channel.
    pub fn set_info(&mut self, radio: Vec<RadioPort>, pactor: Option<u16>) {
        self.radio = radio;
        self.pactor = pactor;
    }

    /// Closes a device in a job.
    pub fn close_job(device: Box<dyn LinkDevice>, keep_links: bool) -> crate::worker::Job {
        Box::new(move || {
            let mut device = device;
            device.close(keep_links);
        })
    }

    /// The radio port for connects and UI frames without a choice: the first one.
    fn default_radio(&self) -> i32 {
        self.radio.first().map_or(-1, |r| r.handle)
    }

    /// An event of the device about its links as an event of the layer.
    pub fn event(&mut self, e: LinkEvent, out: &mut Vec<LayerEvent>) {
        let ev = match e {
            LinkEvent::ConnectResult { request, result } => {
                let wanted = self.pending.iter().position(|p| p.request == request);
                let Some(k) = wanted else {
                    // given up meanwhile: a link set up late is ended again
                    if let Ok((handle, _)) = result {
                        self.command(LinkCommand::Disconnect {
                            handle,
                            level: hm::DiscLevel::Cancel,
                        });
                    }
                    return;
                };
                self.pending.remove(k);
                if let Ok((h, _)) = &result {
                    self.counts.remove(h);
                }
                let result = result.map(|(h, me)| (u32::from(h), me)).map_err(connect_error);
                LayerEvent::ConnectResult { request, result }
            }
            LinkEvent::Connected { handle, path: _ } => {
                LayerEvent::Connected { link: u32::from(handle) }
            }
            LinkEvent::Incoming { handle, path, my_call, connect_text } => {
                self.counts.remove(&handle);
                LayerEvent::Incoming {
                    link: u32::from(handle),
                    my_call,
                    path,
                    connect_text,
                    reset: false,
                }
            }
            LinkEvent::Disconnected { handle, reason, path } => {
                self.counts.remove(&handle);
                LayerEvent::Disconnected {
                    link: u32::from(handle),
                    reason: disconnect_reason(reason),
                    path,
                }
            }
            LinkEvent::FrameReject { handle, text } => {
                LayerEvent::FrameReject { link: u32::from(handle), text: text.trim().to_string() }
            }
            LinkEvent::Data { handle, data } => LayerEvent::Data { link: u32::from(handle), data },
            LinkEvent::ReceiveIdle { handle } => {
                LayerEvent::ReceiveIdle { link: u32::from(handle) }
            }
            LinkEvent::LinkStatus { handle, status } => {
                self.counts.insert(handle, Counts { unack: status.unack, sent: 0 });
                LayerEvent::Status {
                    link: u32::from(handle),
                    state: LinkState {
                        status: LinkStatus {
                            state: status.ax25_state,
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
            LinkEvent::Device(_) | LinkEvent::Info { .. } => return,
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
            self.command(LinkCommand::OwnCalls(link_calls(&new.my_calls)));
        }
        if old.monitor != new.monitor {
            self.command(LinkCommand::Monitor(new.monitor));
        }
    }

    fn connect(
        &mut self,
        radio: Option<i32>,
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

    fn is_pactor(&self, link: u32) -> bool {
        self.pactor.is_some_and(|p| u32::from(p) == link)
    }

    fn accept(&mut self, link: u32, _reset: bool) {
        if let Some(handle) = handle(link) {
            self.command(LinkCommand::Accept { handle });
        }
    }

    fn refuse(&mut self, link: u32, how: Refusal, _reset: bool) {
        let how = match how {
            Refusal::Ignore => HmRefusal::Ignore,
            Refusal::Busy | Refusal::NoChannel => HmRefusal::Busy { text: all_busy_text() },
        };
        if let Some(handle) = handle(link) {
            self.command(LinkCommand::Refuse { handle, how });
        }
    }

    fn disconnect(&mut self, link: u32, level: DiscLevel) -> bool {
        let level = match level {
            DiscLevel::End => hm::DiscLevel::End,
            DiscLevel::Cancel => hm::DiscLevel::Cancel,
            DiscLevel::Kill => hm::DiscLevel::Kill,
        };
        let sent = handle(link)
            .is_some_and(|handle| self.command(LinkCommand::Disconnect { handle, level }));
        // killed: the connection ends at once, whatever the device reports later
        level != hm::DiscLevel::Kill && sent
    }

    fn send_ui(&mut self, radio: Option<i32>, my_call: &str, dest: &str, data: &[u8]) {
        let port = radio.unwrap_or_else(|| self.default_radio());
        self.command(LinkCommand::SendUi {
            port,
            dest: dest.to_string(),
            my_call: my_call.to_string(),
            text: data.to_vec(),
        });
    }

    fn ui_radio(&self, _info: Option<&PortInfo>, id: &str) -> Option<Option<i32>> {
        self.radio.iter().find(|r| r.id == id).map(|r| Some(r.handle))
    }

    fn begin_round(&mut self, now: Time, _monitoring: bool, out: &mut Vec<LayerEvent>) {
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

    fn send(&mut self, link: u32, connected: bool, queue: &mut VecDeque<Vec<u8>>) -> Option<usize> {
        let h = handle(link)?;
        let mut c = self.counts.get(&h).copied().unwrap_or_default();
        let mut sent = false;
        while connected && c.unack + c.sent < TX_LIMIT {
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

    fn next_timer(&self, now: Time) -> Option<Duration> {
        self.pending
            .iter()
            .map(|p| (p.deadline + LINK_ANSWER_GRACE).saturating_duration_since(now.at))
            .min()
    }

    fn save(&mut self, link: u32, queue: &mut VecDeque<Vec<u8>>) -> Option<Vec<String>> {
        let handle = handle(link)?;
        while let Some(data) = queue.pop_front() {
            self.command(LinkCommand::Send { handle, data });
        }
        self.counts.remove(&handle);
        Some(Vec::new())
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
