//! The link layer of a frame port: the AX.25 engine of the core and the transport that carries
//! its frames.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use ax25::{Engine, EventKind, Reason, State, format_frmr};

use super::{
    Connecting, DiscLevel, LayerEvent, LinkLayer, LinkRef, LinkState, Monitored, NodeSide, Refusal,
    Stopped, TX_LIMIT, Time, own_calls,
};
use crate::api::{
    ConnectError, DisconnectReason, LinkFlags, LinkHandle, LinkPhase, LinkStatus, Settings,
};
use crate::port::{Port, PortInfo};
use devices::FramesOut;
use devices::hostmode::RadioId;

pub(crate) struct FrameLayer {
    /// None while the worker opens it, and after it has been given to the worker to close.
    pub transport: Option<Box<dyn Port>>,
    pub engine: Engine,
    service_at: Option<Instant>,
    /// The transport has been told that a DAMA master controls the channel.
    dama: bool,
    /// The transport waits for the channel.
    waiting: bool,
    /// Another port has the transmitter: frames wait in `kept`.
    held: bool,
    /// The port is for the node alone: no connects to the program's calls.
    node_only: bool,
    /// The port is lent to another Paxon: no call is ours here, but for those to which connects
    /// are turned down.
    lent: Option<Vec<String>>,
    /// The borrower of the port has said that a DAMA master controls the channel.
    loan_dama: bool,
    kept: Vec<Vec<u8>>,
    /// The bytes handed to the transport, for who shares the transmitter.
    pub sent: usize,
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

/// The I frames the engine gets at most: a whole window and one more, for the next burst (a
/// modulo 128 link has a window of more than [`TX_LIMIT`]).
fn tx_limit(info: &ax25::LinkInfo) -> usize {
    TX_LIMIT.max(info.max_frame as usize + 1)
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
        // the list of the stations heard takes all frames, whatever the monitor shows
        engine.set_monitoring(true);
        FrameLayer {
            transport: None,
            engine,
            service_at: None,
            dama: false,
            waiting: false,
            held: false,
            node_only: false,
            lent: None,
            loan_dama: false,
            kept: Vec::new(),
            sent: 0,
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
        let dama = self.dama;
        let node = self.engine.node_calls().to_vec();
        let master = self.engine.is_dama_master();
        let compression = self.engine.compression().map(<[_]>::to_vec);
        let old_stations = self.engine.old_stations().to_vec();
        let (node_only, lent, loan_dama) = (self.node_only, self.lent.take(), self.loan_dama);
        *self = FrameLayer::new(params, settings);
        self.set_node_only(node_only, settings);
        self.lend(lent, settings);
        self.loan_dama = loan_dama;
        self.engine.set_node_calls(&node);
        self.engine.set_dama_master(master);
        if let Some(c) = compression {
            self.engine.set_compression(&c);
        }
        self.engine.set_old_stations(old_stations);
        self.transport = transport;
        if dama && let Some(t) = &mut self.transport {
            t.set_dama(false);
        }
    }

    /// The port is for the node alone, or no longer: whether the program's calls take connects
    /// here. Links that are up stay.
    pub fn set_node_only(&mut self, on: bool, settings: &Settings) {
        if self.node_only != on {
            self.node_only = on;
            self.set_own_calls(settings);
        }
    }

    pub fn is_node_only(&self) -> bool {
        self.node_only
    }

    /// The port is lent to another Paxon, or no longer (None): with the calls to which connects
    /// are turned down ([`LayerEvent::Incoming`] tells of them).
    pub fn lend(&mut self, lent: Option<Vec<String>>, settings: &Settings) {
        if self.lent != lent {
            self.lent = lent;
            self.set_own_calls(settings);
        }
    }

    /// The borrower of the port says whether a DAMA master controls the channel.
    pub fn set_loan_dama(&mut self, on: bool) {
        self.loan_dama = on;
    }

    fn set_own_calls(&mut self, settings: &Settings) {
        let calls = match &self.lent {
            Some(calls) => calls.clone(),
            None if self.node_only => Vec::new(),
            None => own_calls(&settings.my_calls),
        };
        self.engine.set_own_calls(&calls);
    }

    /// The transport waits for the channel with frames of the engine, or no longer.
    pub fn set_waiting(&mut self, on: bool, now: Time) {
        self.engine.tick(now.ms);
        self.waiting = on;
        self.engine.set_waiting(on || self.holds());
    }

    /// The transport tells which frames have gone out.
    pub fn frames_out(&mut self, what: FramesOut, now: Time) {
        self.engine.tick(now.ms);
        match what {
            FramesOut::Begin => self.engine.set_tells_out(true),
            FramesOut::Sent(n) => self.engine.frames_out(n),
            FramesOut::End => self.engine.set_tells_out(false),
        }
    }

    /// The transport waits for the channel, as it says or as its TNC has not told yet of all
    /// frames that they have gone out.
    pub fn waits(&self) -> bool {
        self.waiting || self.engine.holds_frames()
    }

    /// Whether the frames up to the mark have gone out, as far as can be told
    /// ([`Engine::is_out`]).
    pub fn is_out(&self, mark: ax25::Mark) -> bool {
        !self.waiting && !self.holds() && self.engine.is_out(mark)
    }

    /// Another port sends over the transmitter of this one, or no longer.
    pub fn hold(&mut self, on: bool) {
        self.held = on;
    }

    /// Frames wait for the transmitter.
    pub fn holds(&self) -> bool {
        !self.kept.is_empty()
    }

    /// Whether the round is about to send something: what is handed over now goes along.
    pub fn is_sending(&mut self) -> bool {
        self.engine.process();
        !self.held && (self.engine.has_frames() || self.holds())
    }

    /// Tells the transport when DAMA begins or ends, before the frames of the round.
    fn sync_dama(&mut self) {
        let on = self.engine.dama() || self.loan_dama;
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

    /// A frame another port on the channel deals with.
    pub fn overhear(&mut self, frame: &[u8], now: Time) {
        self.engine.tick(now.ms);
        self.engine.overhear(frame);
    }

    /// The port is lent: layer 2 is the borrower's.
    pub fn is_lent(&self) -> bool {
        self.lent.is_some()
    }

    /// The events of the engine as events of the layer.
    fn take_events(&mut self, out: &mut Vec<LayerEvent>) {
        for e in self.engine.take_events() {
            let link = LinkHandle(e.handle);
            out.push(match e.kind {
                EventKind::Monitor { frame, sent } => {
                    LayerEvent::Monitor(Monitored::Frame { frame, sent })
                }
                EventKind::Data(data) => LayerEvent::Data { link, pid: ax25::PID_TEXT, data },
                EventKind::NodeData { pid, data } => LayerEvent::Data { link, pid, data },
                EventKind::NodeIncoming { my, peer, via } => {
                    LayerEvent::NodeIncoming { link, my, peer, via }
                }
                EventKind::NodeDigipeat(frame) => LayerEvent::NodeDigipeat(frame),
                EventKind::TakesSabme(takes) => LayerEvent::TakesSabme { path: e.path, takes },
                EventKind::Incoming => LayerEvent::Incoming {
                    link,
                    my_call: e.my_call,
                    path: e.path,
                    connect_text: true,
                    reset: false,
                    radio: None,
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
                    radio: None,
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
        let mut out = self.engine.take_outbox();
        if self.held && send {
            self.kept.append(&mut out);
        } else if !self.kept.is_empty() {
            out.splice(0..0, std::mem::take(&mut self.kept));
        }
        self.engine.set_waiting(self.waiting || self.holds());
        if out.is_empty() {
            return;
        }
        match &mut self.transport {
            Some(t) if send => {
                self.sent += out.iter().map(Vec::len).sum::<usize>();
                t.send_all(out);
            }
            // nobody will tell of them
            _ => self.engine.frames_out(out.len()),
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
        self.set_own_calls(new);
    }

    fn connect(
        &mut self,
        _radio: Option<RadioId>,
        my_calls: Vec<String>,
        path: &str,
        now: Time,
    ) -> Result<Connecting, ConnectError> {
        // the time since the last round is none of this link's
        self.engine.tick(now.ms);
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
        info.is_some_and(|info| info.id == id || info.node_id() == id).then_some(None)
    }

    fn begin_round(&mut self, now: Time, _out: &mut Vec<LayerEvent>) {
        self.engine.tick(now.ms);
        self.sync_dama();
    }

    fn set_room(&mut self, link: LinkHandle, room: usize) {
        self.engine.set_host_room(link.0, room as i64);
    }

    fn max_info(&self, link: LinkHandle) -> usize {
        self.engine.link_info(link.0).map_or(ax25::MAX_INFO, |i| i.max_info)
    }

    fn window(&self, link: LinkHandle) -> usize {
        self.engine.link_info(link.0).map_or(TX_LIMIT, |i| tx_limit(&i))
    }

    fn send(
        &mut self,
        link: LinkHandle,
        _connected: bool,
        queue: &mut VecDeque<Vec<u8>>,
    ) -> Option<usize> {
        let info = self.engine.link_info(link.0)?;
        let mut unack = info.unack;
        while unack < tx_limit(&info) {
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
        // (there is no turn to wait for any more)
        self.held = false;
        self.send_outbox(send);
        self.take_events(out);
        self.service_at = None;
        Stopped { reason: DisconnectReason::Normal, close: None }
    }
}

impl NodeSide for FrameLayer {
    fn connect_as(
        &mut self,
        _radio: Option<RadioId>,
        my: ax25::Callsign,
        peer: ax25::Callsign,
        via: Vec<ax25::Digi>,
        _now: Time,
    ) -> Result<LinkRef, DisconnectReason> {
        let link = self.engine.connect_as(my, peer, via);
        link.map(|l| LinkRef::Link(LinkHandle(l))).map_err(|_| DisconnectReason::Busy)
    }

    fn free(&self, link: LinkHandle) -> Option<(usize, usize)> {
        let info = self.engine.link_info(link.0)?;
        // (an incoming link not answered yet is disconnected to the engine)
        let most = tx_limit(&info);
        (info.state >= State::InfoTransfer).then(|| (most.saturating_sub(info.unack), most))
    }

    fn sent(&self, link: LinkHandle) -> Option<(u32, u32)> {
        self.engine.link_info(link.0).map(|i| (i.i_sent, i.i_resent))
    }

    fn send_info(&mut self, link: LinkHandle, pid: u8, data: Vec<u8>) {
        if pid == ax25::PID_TEXT {
            self.engine.send_data(link.0, &data);
        } else {
            self.engine.send_info(link.0, pid, data);
        }
    }

    fn send_frame(&mut self, raw: Vec<u8>) {
        self.engine.send_frame(raw);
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
            max_info: 256,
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

    /// The core has slept until the connect: that time does not count for its T1.
    #[test]
    fn a_connect_begins_its_time_at_the_connect() {
        let params = ax25::Params { irtt: 200, ..ax25::Params::default() };
        let mut l = FrameLayer::new(params, &Settings::default());
        let start = Instant::now();
        let time = |ms| Time { at: start + Duration::from_millis(ms), ms };
        l.begin_round(time(0), &mut Vec::new());
        l.connect(None, vec!["DG1FAZ".into()], "DB0TST", time(900)).unwrap();
        l.begin_round(time(900), &mut Vec::new());
        l.engine.process();
        assert_eq!(l.engine.take_outbox().len(), 1, "one SABM");
    }
}
