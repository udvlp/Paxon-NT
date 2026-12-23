//! The link layer of a frame port: the AX.25 engine of the core and the transport that carries
//! its frames.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ax25::{Engine, EventKind, Reason, State, format_frmr};

use super::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkState, Monitored, Refusal, Stopped, TX_LIMIT,
    Time, own_calls,
};
use crate::api::{
    ConnectError, DisconnectReason, LinkFlags, LinkHandle, LinkPhase, LinkStatus, Settings, monitor,
};
use crate::port::{Port, PortInfo};
use devices::hostmode::RadioId;

pub(crate) struct FrameLayer {
    /// None while the worker opens it, and after it has been given to the worker to close.
    pub transport: Option<Box<dyn Port>>,
    pub engine: Engine,
    service_at: Option<Instant>,
    /// The transport has been told that a DAMA master controls the channel.
    dama: bool,
    /// The longest information field the transport carries ([`Self::set_max_info`]).
    max_info: usize,
}

/// The link state as bits of [`LinkStatus::state`].
fn map_state(s: State) -> LinkFlags {
    use State::*;
    let phase = match s {
        FrameReject => LinkPhase::FrameReject,
        RejSent | RejSentDeviceBusy | RejSentRemoteBusy | RejSentBothBusy => LinkPhase::Reject,
        WaitAck | WaitAckDeviceBusy | WaitAckRemoteBusy | WaitAckBothBusy => LinkPhase::Polling,
        _ => LinkPhase::Normal,
    };
    let busy = matches!(
        s,
        DeviceBusy
            | BothBusy
            | WaitAckDeviceBusy
            | WaitAckBothBusy
            | RejSentDeviceBusy
            | RejSentBothBusy
    );
    let remote_busy = matches!(
        s,
        RemoteBusy
            | BothBusy
            | WaitAckRemoteBusy
            | WaitAckBothBusy
            | RejSentRemoteBusy
            | RejSentBothBusy
    );
    LinkFlags { phase, busy, remote_busy }
}

/// T1 for the status bar ([`LinkStatus::frack`]) in whole seconds: 0 ("dama") only for a DAMA
/// slave link, otherwise at least 1, since a T1 below half a second (AXUDP) would round to 0.
fn frack(info: &ax25::LinkInfo) -> u32 {
    if info.dama { 0 } else { ((info.t1 + 500) / 1000).max(1) }
}

fn reason(r: Reason) -> DisconnectReason {
    match r {
        Reason::Normal => DisconnectReason::Normal,
        Reason::Busy => DisconnectReason::Busy,
        Reason::LinkFailure => DisconnectReason::LinkFailure,
    }
}

impl FrameLayer {
    /// An engine for the port, its transport still to be opened.
    pub fn new(params: ax25::Params, settings: &Settings) -> FrameLayer {
        let mut engine = Engine::new();
        engine.set_params(params);
        engine.set_own_calls(&own_calls(&settings.my_calls));
        engine.set_monitoring(settings.monitor & monitor::ENABLED != 0);
        FrameLayer {
            transport: None,
            engine,
            service_at: None,
            dama: false,
            max_info: ax25::MAX_INFO,
        }
    }

    /// The transport has been opened.
    pub fn opened(&mut self, transport: Box<dyn Port>, now: Time) {
        self.transport = Some(transport);
        // the first tick only sets the start
        self.engine.tick(now.ms);
    }

    /// The transport has gone (it opens itself again): the links are dropped without a frame
    /// or an event, the engine starts afresh with the same parameters.
    pub fn lost(&mut self, settings: &Settings) {
        let params = *self.engine.params();
        let transport = self.transport.take();
        let (dama, max_info) = (self.dama, self.max_info);
        *self = FrameLayer::new(params, settings);
        self.set_max_info(max_info);
        self.transport = transport;
        if dama && let Some(t) = &mut self.transport {
            t.set_dama(false);
        }
    }

    /// The longest information field the transport carries, also after the engine starts
    /// afresh ([`Self::lost`]).
    pub fn set_max_info(&mut self, n: usize) {
        self.max_info = n;
        self.engine.set_max_info(n);
    }

    /// The transport waits for the channel with frames of the engine, or no longer.
    pub fn set_waiting(&mut self, on: bool, now: Time) {
        self.engine.tick(now.ms);
        self.engine.set_waiting(on);
    }

    /// Tells the transport when DAMA begins or ends, before the frames of the round.
    fn sync_dama(&mut self) {
        let on = self.engine.dama();
        if on != self.dama {
            self.dama = on;
            if let Some(t) = &mut self.transport {
                t.set_dama(on);
            }
        }
    }

    /// A frame from the transport.
    pub fn input(&mut self, frame: &[u8], now: Time) {
        if !frame.is_empty() {
            self.engine.tick(now.ms);
            self.engine.input(frame);
        }
    }

    /// The events of the engine as events of the layer.
    fn take_events(&mut self, out: &mut Vec<LayerEvent>) {
        for e in self.engine.take_events() {
            let link = LinkHandle(e.handle);
            out.push(match e.kind {
                EventKind::Monitor { frame, sent } => {
                    LayerEvent::Monitor(Monitored::Frame { frame, sent })
                }
                EventKind::Data(data) => LayerEvent::Data { link, data },
                EventKind::Incoming => LayerEvent::Incoming {
                    link,
                    my_call: e.my_call,
                    path: e.path,
                    connect_text: true,
                    reset: false,
                },
                EventKind::Connected => LayerEvent::Connected { link },
                EventKind::Disconnected(r) => {
                    LayerEvent::Disconnected { link, reason: reason(r), path: None }
                }
                EventKind::LinkReset { .. } => LayerEvent::Incoming {
                    link,
                    my_call: e.my_call,
                    path: e.path,
                    connect_text: true,
                    reset: true,
                },
                EventKind::FrameReject { frmr, .. } => {
                    LayerEvent::FrameReject { link, text: format_frmr(&frmr) }
                }
                // a refused SABM: Paxon 3.11 only wrote it to its debug output, and the
                // hostmode TNCs' "CONNECT REQUEST fm" is not shown either
                EventKind::ConnectRequest => continue,
            });
        }
    }

    /// The frames of the engine out to the transport (dropped with `send` false).
    fn send_outbox(&mut self, send: bool) {
        let out = self.engine.take_outbox();
        if send
            && !out.is_empty()
            && let Some(t) = &mut self.transport
        {
            t.send_all(out);
        }
    }

    /// Closes the transport in a job (a device may take seconds to end).
    pub fn close_job(transport: Box<dyn Port>) -> crate::worker::Job {
        Box::new(move || {
            let mut transport = transport;
            transport.close();
        })
    }
}

impl LinkLayer for FrameLayer {
    fn apply_settings(&mut self, _old: &Settings, new: &Settings) {
        self.engine.set_own_calls(&own_calls(&new.my_calls));
        self.engine.set_monitoring(new.monitor & monitor::ENABLED != 0);
    }

    fn connect(
        &mut self,
        _radio: Option<RadioId>,
        my_calls: Vec<String>,
        path: &str,
        _now: Time,
    ) -> Result<Connecting, ConnectError> {
        for me in my_calls {
            match self.engine.connect(&me, path) {
                Ok(link) => return Ok(Connecting::Link { link: LinkHandle(link), my_call: me }),
                Err(ax25::ConnectError::Exists) => continue,
                Err(ax25::ConnectError::BadCall) => return Err(ConnectError::Unknown),
            }
        }
        Err(ConnectError::NoSsid)
    }

    fn accept(&mut self, link: LinkHandle, reset: bool) {
        if !reset {
            self.engine.accept(link.0);
        }
    }

    fn refuse(&mut self, link: LinkHandle, how: Refusal, reset: bool, busy: &[u8]) {
        let e = &mut self.engine;
        match how {
            Refusal::NoChannel => {
                if !reset {
                    e.accept(link.0);
                }
                e.send_data(link.0, busy);
                e.disconnect(link.0, false);
            }
            Refusal::Ignore | Refusal::Busy if reset => e.disconnect(link.0, true),
            Refusal::Ignore => e.refuse(link.0, false),
            Refusal::Busy => e.refuse(link.0, true),
        }
    }

    fn disconnect(&mut self, link: LinkHandle, level: DiscLevel) -> bool {
        match level {
            DiscLevel::End => self.engine.disconnect(link.0, false),
            DiscLevel::Cancel => self.engine.disconnect(link.0, true),
            DiscLevel::Kill => self.engine.kill(link.0),
        }
        true
    }

    fn send_ui(&mut self, _radio: Option<RadioId>, my_call: &str, dest: &str, data: &[u8]) {
        self.engine.send_ui(my_call, dest, data);
    }

    fn ui_radio(&self, info: Option<&PortInfo>, id: &str) -> Option<Option<RadioId>> {
        info.is_some_and(|info| info.id == id).then_some(None)
    }

    fn begin_round(&mut self, now: Time, monitoring: bool, _out: &mut Vec<LayerEvent>) {
        self.engine.set_monitoring(monitoring);
        self.engine.tick(now.ms);
        self.sync_dama();
    }

    fn set_room(&mut self, link: LinkHandle, room: usize) {
        self.engine.set_host_room(link.0, room as i64);
    }

    fn send(
        &mut self,
        link: LinkHandle,
        _connected: bool,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<usize> {
        let info = self.engine.link_info(link.0)?;
        let mut unack = info.unack;
        while unack < TX_LIMIT {
            let Some(d) = queue.front() else {
                break;
            };
            if !self.engine.send_data(link.0, d) {
                break;
            }
            queue.pop_front();
            unack += 1;
        }
        // the status follows from the engine after the round
        None
    }

    fn process(&mut self, out: &mut Vec<LayerEvent>) {
        self.engine.process();
        self.sync_dama();
        self.send_outbox(true);
        self.take_events(out);
    }

    fn has_output(&self) -> bool {
        self.engine.has_output()
    }

    fn link_state(&self, link: LinkHandle) -> Option<LinkState> {
        let info = self.engine.link_info(link.0)?;
        Some(LinkState {
            status: LinkStatus {
                flags: map_state(info.state),
                unack: info.unack,
                tries: info.tries,
                frack: Some(frack(&info)),
                max_frame: Some(info.max_frame),
            },
            disconnecting: info.state == State::DisconnectRequest,
        })
    }

    fn link_stats(&self, link: LinkHandle) -> Option<crate::api::L2Stats> {
        let info = self.engine.link_info(link.0)?;
        Some(crate::api::L2Stats {
            srtt: info.srtt,
            t1: info.t1,
            i_sent: info.i_sent,
            i_resent: info.i_resent,
            i_received: info.i_received,
            rejects: info.rejects,
            dama: info.dama,
        })
    }

    fn service(&mut self, now: Time) -> Result<(), String> {
        if self.service_at.is_some_and(|t| t > now.at) {
            return Ok(());
        }
        let Some(t) = &mut self.transport else {
            return Ok(());
        };
        match t.service(now.at) {
            Ok(d) => {
                self.service_at = d.map(|d| now.at + d);
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    fn next_timer(&self, now: Time) -> Option<Duration> {
        let engine = self.engine.next_timeout().map(|t| Duration::from_millis(t as u64));
        let service = self.service_at.map(|t| t.saturating_duration_since(now.at));
        match (engine, service) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn save(
        &mut self,
        link: LinkHandle,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<Option<ax25::LinkSnapshot>> {
        let e = &mut self.engine;
        while let Some(d) = queue.front() {
            if !e.send_data(link.0, d) {
                break;
            }
            queue.pop_front();
        }
        let l2 = e.link_snapshot(link.0)?;
        e.forget(link.0);
        Some(Some(l2))
    }

    fn stop(&mut self, send: bool, _keep_links: bool, out: &mut Vec<LayerEvent>) -> Stopped {
        self.engine.kill_all();
        self.send_outbox(send);
        self.take_events(out);
        self.service_at = None;
        Stopped { reason: DisconnectReason::Normal, close: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frack_is_dama_only_under_a_dama_master() {
        let info = |t1, dama| ax25::LinkInfo {
            state: State::InfoTransfer,
            tries: 0,
            unack: 0,
            t1,
            max_frame: 7,
            dama,
            srtt: 0,
            i_sent: 0,
            i_resent: 0,
            i_received: 0,
            rejects: 0,
        };
        // a short T1 (AXUDP) shows as one second, not as "dama"
        assert_eq!(frack(&info(200, false)), 1);
        assert_eq!(frack(&info(0, false)), 1);
        assert_eq!(frack(&info(4400, false)), 4);
        assert_eq!(frack(&info(4500, false)), 5);
        assert_eq!(frack(&info(4500, true)), 0);
    }
}
