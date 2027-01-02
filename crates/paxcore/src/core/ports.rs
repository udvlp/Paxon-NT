//! Ports: adding, opening and ending them, and their rounds.

use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use devices::DeviceEvent;
use devices::hostmode::{LinkDevice, LinkEvent, LinkSink, RestoredLink, Startup};

use super::{Core, Input, Layer, Opening, PortEntry, RX_LIMIT};
use crate::api::{
    ConnStatus, DisconnectReason, Event, LinkOpener, LinkParams, LinkStatus, LoanEnd, LoanEvent,
    SavedLink,
};
use crate::ids::PortId;
use crate::link::{self, DeviceLayer, DiscLevel, FrameLayer};
use crate::port::{DeviceStatus, Port, PortError, PortInfo, PortSink};

/// Rounds of a port in one go at most, while layer 2 has more to do.
const MAX_ROUNDS: usize = 8;
/// What a port reports while it is opened is kept for afterwards, up to this many inputs.
pub(super) const EARLY_LIMIT: usize = 256;

/// The status of the devices crate as the core reports it.
fn device_status(s: devices::DeviceStatus) -> DeviceStatus {
    match s {
        devices::DeviceStatus::Ready => DeviceStatus::Ready,
        devices::DeviceStatus::Init => DeviceStatus::Init,
        devices::DeviceStatus::Error => DeviceStatus::Error,
        devices::DeviceStatus::Inactive => DeviceStatus::Inactive,
    }
}

impl Core {
    /// A port status event with the info of the port.
    pub(super) fn port_status(
        &mut self,
        no: PortId,
        status: DeviceStatus,
        detail: String,
        info: Option<PortInfo>,
    ) {
        let lent = (status == DeviceStatus::Ready).then(|| self.lent_text(no)).flatten();
        let detail = lent.unwrap_or(detail);
        let now = self.time().ms;
        if let Some(p) = self.ports.iter_mut().find(|p| p.no == no && p.status.0 != status) {
            p.status = (status, now);
        }
        self.events.push(Event::PortStatus { port: no, status, detail, info });
    }

    /// A new generation for a port added as `no`; an old port of that number goes.
    pub(super) fn new_generation(&mut self, no: PortId) -> u64 {
        if let Some(i) = self.port_index(no) {
            self.remove_port(i);
        }
        self.same_channel.forget(no);
        self.generation += 1;
        self.port_status(no, DeviceStatus::Init, String::new(), None);
        self.generation
    }

    /// Adds a frame port. The worker opens it; [`Self::port_opened`] goes on.
    pub(super) fn add_port(
        &mut self,
        no: PortId,
        transport: Box<dyn Port>,
        params: ax25::Params,
        saved: Vec<SavedLink>,
    ) {
        let generation = self.new_generation(no);
        let now = self.time().ms;
        let mut layer = FrameLayer::new(params, &self.settings);
        let mut saved = saved;
        if self.is_lent(no) {
            // its links are the borrower's
            layer.lend(Some(Vec::new()), &self.settings);
            std::mem::take(&mut saved).iter().for_each(|s| self.drop_saved(s));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let opening = Opening { cancel: Arc::clone(&cancel), saved, early: Vec::new() };
        let layer = Layer::Frame(Box::new(layer));
        let opening = Some(opening);
        self.ports.push(PortEntry { opening, ..PortEntry::new(no, generation, now, layer) });
        let sink = PortSink { tx: self.input_tx.clone(), port: no, generation };
        let tx = self.input_tx.clone();
        self.worker.run(Box::new(move || {
            let mut transport = transport;
            if cancel.load(Ordering::SeqCst) {
                return;
            }
            let result = catch_unwind(AssertUnwindSafe(|| transport.open(sink)))
                .unwrap_or(Err(PortError::Lost));
            let _ = tx.send(Input::PortOpened { port: no, generation, transport, result });
        }));
    }

    /// The worker has opened the transport of a frame port, or failed to.
    pub(super) fn port_opened(
        &mut self,
        no: PortId,
        generation: u64,
        transport: Box<dyn Port>,
        result: Result<PortInfo, PortError>,
    ) {
        let now = self.time();
        let entry = self.port_of(no, generation);
        let Some((pi, o)) = entry.and_then(|pi| Some((pi, self.ports[pi].opening.take()?))) else {
            // removed or replaced in the meantime
            self.worker.run(FrameLayer::close_job(transport));
            return;
        };
        match result {
            Ok(info) => {
                let text = info.ready_text.clone();
                let p = &mut self.ports[pi];
                p.running = true;
                p.info = Some(info.clone());
                if let Some(f) = p.frame() {
                    f.opened(transport, now);
                }
                self.tell_old_stations(pi);
                // not there yet and tried again (a USB adapter the system has not found): it is
                // not ready, and the links wait for it
                let lost = o.early.iter().any(|i| matches!(i, Input::PortLost { .. }));
                if !lost {
                    self.port_status(no, DeviceStatus::Ready, text, Some(info));
                    self.tell_borrower(no, || LoanEvent::Ready);
                }
                self.refresh_node();
                if lost {
                    self.ports[pi].waiting = Some((o.saved, now.at + devices::RESTORE_WAIT));
                } else {
                    self.resume_links(pi, o.saved);
                    self.node_port_there(no);
                }
            }
            Err(e) => {
                self.port_status(no, DeviceStatus::Error, e.detail().to_string(), None);
                self.node_port_missing(no);
                self.worker.run(FrameLayer::close_job(transport));
                // the saved links are lost
                for s in o.saved {
                    self.drop_saved(&s);
                }
            }
        }
        for i in o.early {
            self.input(i);
        }
        self.release_held();
    }

    /// Adds a link port: the worker starts the device ([`Self::link_opened`]), which runs in
    /// its own thread and reports through the input channel of the core. The saved links come
    /// back as connections at once; the device checks them and reports those the TNC no longer
    /// has as disconnected.
    pub(super) fn add_link_port(
        &mut self,
        no: PortId,
        open: LinkOpener,
        params: LinkParams,
        saved: Vec<SavedLink>,
    ) {
        let generation = self.new_generation(no);
        let now = self.time().ms;

        // the connections of the saved links (Restore)
        let mut restored = Vec::new();
        for s in saved {
            let ch = self.restore_channel(s.channel);
            let (Some(ch), Ok(handle)) = (ch, u16::try_from(s.handle.0)) else {
                self.drop_saved(&s);
                continue;
            };
            restored.push(RestoredLink {
                handle,
                path: s.real_path.clone(),
                my_call: s.my_call.clone(),
            });
            self.restore_connection(no, ch, &s);
        }

        let tx = self.input_tx.clone();
        let sink = LinkSink::new(move |event| {
            tx.send(Input::Link { port: no, generation, event }).is_ok()
        });
        let startup = Startup {
            monitor: self.settings.monitor,
            own_calls: link::link_calls(&self.settings.my_calls),
            restored,
        };
        let layer = Layer::Device(DeviceLayer::new(params));
        self.ports.push(PortEntry { running: true, ..PortEntry::new(no, generation, now, layer) });
        let tx = self.input_tx.clone();
        self.worker.run(Box::new(move || {
            match catch_unwind(AssertUnwindSafe(|| open(sink, startup))) {
                Ok(device) => {
                    let _ = tx.send(Input::LinkOpened { port: no, generation, device });
                }
                // as a device that has failed at once: the port shows the error and ends
                // instead of waiting for its device for ever
                Err(_) => {
                    let status = DeviceEvent::Status {
                        status: devices::DeviceStatus::Error,
                        detail: devices::Detail::None,
                    };
                    for event in [status, DeviceEvent::Closed] {
                        let event = LinkEvent::Device(event);
                        let _ = tx.send(Input::Link { port: no, generation, event });
                    }
                }
            }
        }));
    }

    /// The worker has started the device of a link port.
    pub(super) fn link_opened(&mut self, no: PortId, generation: u64, device: Box<dyn LinkDevice>) {
        let now = self.time().ms;
        let port = self.port_of(no, generation).map(|pi| &mut self.ports[pi]);
        // it starts now, however long the worker had others to open
        let layer = port.and_then(|p| {
            if p.status.0 == DeviceStatus::Init {
                p.status.1 = now;
            }
            p.device()
        });
        let close = match layer {
            Some(d) => d.opened(device),
            // removed or replaced in the meantime
            None => Some(DeviceLayer::close_job(device, false)),
        };
        if let Some(job) = close {
            self.worker.run(job);
        }
    }

    /// Ends the links and connections of a port. Frame port: `send`: the last frames (DISC)
    /// still go out; `failure` closes the transport with this error status. Link port: the
    /// device is closed; `keep_links` leaves its links in the TNC or kernel.
    pub(super) fn stop_port(
        &mut self,
        i: usize,
        send: bool,
        failure: Option<String>,
        keep_links: bool,
    ) {
        let no = self.ports[i].no;
        let mut evs = Vec::new();
        let stopped = self.ports[i].layer().stop(send, keep_links, &mut evs);
        if let Some(job) = stopped.close {
            self.worker.run(job);
        }
        self.link_events(i, evs);
        self.node_port_gone(no);
        self.program_port_gone(no);
        // connections whose link did not exist (any more)
        while let Some(ci) = self.conns.iter().position(|c| c.port == no) {
            self.end_connection(ci, stopped.reason);
        }
        self.drop_waiting(i);
        let p = &mut self.ports[i];
        p.running = false;
        p.lost = false;
        if let Some(t) = failure {
            if let Some(transport) = p.frame().and_then(|f| f.transport.take()) {
                self.worker.run(FrameLayer::close_job(transport));
            }
            self.tell_borrower(no, || LoanEvent::Lost { text: t.clone() });
            self.port_status(no, DeviceStatus::Error, t, None);
        }
    }

    /// The transport of a frame port has gone and opens itself again (a serial port pulled):
    /// the links on it are lost (no frame goes out any more), layer 2 starts afresh with the
    /// same parameters, and the port takes no connects until the transport reports ready again
    /// ([`Self::port_back`]). The port shows the error meanwhile.
    pub(super) fn port_lost(&mut self, i: usize, text: String) {
        let p = &self.ports[i];
        if !(p.running || p.lost) || !matches!(p.layer, Layer::Frame(_)) {
            return;
        }
        let no = p.no;
        if p.running {
            let Core { ports, settings, .. } = self;
            if let Some(f) = ports[i].frame() {
                f.lost(settings);
            }
            self.node_port_gone(no);
            self.program_port_gone(no);
            while let Some(ci) = self.conns.iter().position(|c| c.port == no) {
                self.end_connection(ci, DisconnectReason::LinkFailure);
            }
            let p = &mut self.ports[i];
            p.running = false;
            p.lost = true;
            p.signal = None;
            p.waterfall = None;
            p.watch = Default::default();
            p.radio = None;
        }
        self.tell_borrower(no, || LoanEvent::Lost { text: text.clone() });
        let info = self.ports[i].info.clone();
        self.port_status(no, DeviceStatus::Error, text, info);
    }

    /// The transport of a lost port is ready again: the port runs again.
    pub(super) fn port_back(&mut self, i: usize) {
        let now = self.time();
        let p = &mut self.ports[i];
        p.lost = false;
        p.running = true;
        if let Some(f) = p.frame() {
            f.engine.tick(now.ms);
        }
        if let Some((saved, _)) = self.ports[i].waiting.take() {
            self.resume_links(i, saved);
        }
        let no = self.ports[i].no;
        self.tell_borrower(no, || LoanEvent::Ready);
        self.node_port_there(no);
    }

    /// The saved links that wait for the transport of port `i` are lost.
    fn drop_waiting(&mut self, i: usize) {
        for s in self.ports[i].waiting.take().map_or(Vec::new(), |(saved, _)| saved) {
            self.drop_saved(&s);
        }
    }

    /// The saved links that wait for port `no` to be there, opened or not, are lost.
    pub(super) fn drop_kept(&mut self, no: PortId) {
        let Some(i) = self.port_index(no) else { return };
        self.drop_waiting(i);
        let opening = self.ports[i].opening.as_mut();
        for s in opening.map_or(Vec::new(), |o| std::mem::take(&mut o.saved)) {
            self.drop_saved(&s);
        }
    }

    /// Ends the links of a port, closes it and takes it out of the list.
    pub(super) fn remove_port(&mut self, i: usize) {
        if self.ports[i].running {
            self.stop_port(i, true, None, false);
        }
        self.drop_waiting(i);
        let mut p = self.ports.remove(i);
        self.end_loan(p.no, LoanEnd::Gone);
        self.heard.remove_port(p.no);
        if let Some(o) = p.opening.take() {
            // the worker leaves it unopened, or it is closed when it comes back
            o.cancel.store(true, Ordering::SeqCst);
            for s in o.saved {
                self.drop_saved(&s);
            }
        }
        if let Some(t) = p.frame().and_then(|f| f.transport.take()) {
            self.worker.run(FrameLayer::close_job(t));
        }
        self.node_gone(p.no);
        self.node_port_missing(p.no);
        self.refresh_node();
    }

    // -----------------------------------------------------------------------------------------
    // The rounds

    /// Runs the ports, and with a node the ports again as long as it has something for them:
    /// what it passes on from one port to another does not wait for the next timer.
    pub(super) fn run_ports(&mut self) {
        self.run_all_ports();
        for _ in 0..MAX_ROUNDS {
            if !self.run_node() {
                return;
            }
            self.run_all_ports();
        }
        self.node_again();
    }

    fn run_all_ports(&mut self) {
        for i in 0..self.ports.len() {
            if self.ports[i].waiting.as_ref().is_some_and(|(_, until)| self.now.at >= *until) {
                self.drop_waiting(i);
            }
            if !self.ports[i].running {
                continue;
            }
            for _ in 0..MAX_ROUNDS {
                self.round(i);
                let more = self
                    .ports
                    .get_mut(i)
                    .is_some_and(|p| p.running && p.layer.get_ref().has_output());
                if !more {
                    break;
                }
            }
            self.service(i);
        }
    }

    fn service(&mut self, i: usize) {
        if !self.ports.get(i).is_some_and(|p| p.running) {
            return;
        }
        let now = self.time();
        if let Err(e) = self.ports[i].layer().service(now) {
            self.stop_port(i, false, Some(e), false);
        }
    }

    /// One round of a port: its timers, the protocols of its connections, their data to
    /// layer 2 as far as it takes it, the work of layer 2 and its events, the state of the
    /// links and the disconnect after the data.
    fn round(&mut self, i: usize) {
        let now = self.time();
        let no = self.ports[i].no;
        let mut evs = Vec::new();
        self.ports[i].layer().begin_round(now, &mut evs);
        self.link_events(i, evs);
        if !self.ports.get(i).is_some_and(|p| p.running && p.no == no) {
            return;
        }

        for ci in 0..self.conns.len() {
            let c = &self.conns[ci];
            let Some(link) = c.handle.link().filter(|_| c.port == no) else {
                continue;
            };
            self.conns[ci].max_info = self.ports[i].layer.get_ref().max_info(link);
            self.conns[ci].window = self.ports[i].layer.get_ref().window(link);
            let c = &self.conns[ci];
            // a running protocol may send more now or has a timer due
            if c.protocol.is_some() {
                self.with_conn(ci, |c, cx| c.poll_protocol(cx));
            }
            if self.conns[ci].watcher_busy() || self.conns[ci].watcher_wake.is_some() {
                self.with_conn(ci, |c, cx| c.poll_watcher(cx));
            }
            let Core { ports, conns, backlog, .. } = self;
            let c = &mut conns[ci];
            let layer = ports[i].layer();
            layer.set_room(link, RX_LIMIT.saturating_sub(backlog.waiting(c.channel)));
            let up = matches!(c.status, ConnStatus::Connected | ConnStatus::Disconnecting);
            // a layer that counts the frames itself: the status bar at once
            let queued: usize = c.device_queue.iter().map(Vec::len).sum();
            let unack = layer.send(link, up, &mut c.device_queue);
            let left: usize = c.device_queue.iter().map(Vec::len).sum();
            c.tx_bytes += queued.saturating_sub(left) as u64;
            if let Some(unack) = unack {
                c.unack = unack;
                if let Some(ls) = c.link {
                    let ls = LinkStatus { unack: unack + c.device_queue.len(), ..ls };
                    self.show_link_status(ci, ls);
                }
            }
        }

        self.node_rooms(i);
        self.program_links_round(i);
        self.before_sending(i);
        self.beacon_rides(i);
        let mut evs = Vec::new();
        self.ports[i].layer().process(&mut evs);
        self.after_sending(i);
        self.link_events(i, evs);
        self.link_states(i);
    }

    /// The state of the links of a port for the status bar, and the disconnect after the
    /// data.
    fn link_states(&mut self, i: usize) {
        let Some(no) = self.ports.get(i).filter(|p| p.running).map(|p| p.no) else {
            return;
        };
        let mut ci = 0;
        while ci < self.conns.len() {
            let c = &self.conns[ci];
            let Some(link) = c.handle.link().filter(|_| c.port == no) else {
                ci += 1;
                continue;
            };
            if let Some(st) = self.ports[i].layer.get_ref().link_state(link) {
                self.apply_link_state(ci, st);
            }
            // first disconnect level: when everything has gone
            if self.conns[ci].disc.ending() && self.conns[ci].idle() {
                self.ports[i].layer().disconnect(link, DiscLevel::End);
                self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
            }
            ci += 1;
        }
    }

    // -----------------------------------------------------------------------------------------
    // Link devices

    /// An event of a link device: about the device itself here, about its links to the layer.
    pub(super) fn device_event(&mut self, pi: usize, e: LinkEvent) {
        let port = self.ports[pi].no;
        let running = self.ports[pi].running;
        match e {
            LinkEvent::Device(DeviceEvent::Status { status, detail }) => {
                let status = device_status(status);
                let text = self.ext.device_detail(&detail);
                let info = self.ports[pi].info.clone();
                self.port_status(port, status, text, info);
            }
            LinkEvent::Device(DeviceEvent::Opened { radio_name, radio_id }) => {
                self.ports[pi].info = Some(PortInfo {
                    name: radio_name,
                    id: radio_id,
                    ready_text: String::new(),
                    ..Default::default()
                });
            }
            LinkEvent::Device(DeviceEvent::Closed) => {
                // the device has ended by itself (after an error): what is left of its links
                if running {
                    if let Some(d) = self.ports[pi].device() {
                        d.closed();
                    }
                    self.stop_port(pi, false, None, false);
                }
            }
            // diagnostics (e.g. why a port could not be opened) go to stderr, if it is still
            // there (`eprintln!` panics without)
            LinkEvent::Device(DeviceEvent::Debug(t)) => {
                let _ = writeln!(std::io::stderr(), "port {port}: {t}");
            }
            LinkEvent::Device(DeviceEvent::Signal(stats)) => {
                if running {
                    self.signal_told(pi, stats);
                }
            }
            LinkEvent::Device(DeviceEvent::Frame(_) | DeviceEvent::Waterfall(_)) => {}
            _ if !running => {}
            LinkEvent::Pinged { request, result } => self.ping_told(port, request, result),
            LinkEvent::View { request, view } => {
                let request = crate::api::RequestId(request);
                self.events.push(Event::ModemView { request, port, view: Some(view) });
            }
            LinkEvent::Info { device_name, version, ports, pactor_channel } => {
                let (mut pings, mut views) = (false, false);
                if let Some(d) = self.ports[pi].device() {
                    d.set_info(ports.clone(), pactor_channel);
                    (pings, views) = (d.pings(), d.views());
                }
                // the links restored before the device knew its Pactor channel
                for ci in 0..self.conns.len() {
                    let c = &self.conns[ci];
                    if c.port != port || c.handle.link().is_none() {
                        continue;
                    }
                    let pactor = self.is_pactor(port, c.handle);
                    if pactor != c.pactor {
                        self.with_conn(ci, |c, cx| {
                            c.pactor = pactor;
                            c.report(&mut cx.out);
                        });
                    }
                }
                self.events.push(Event::RadioPorts {
                    port,
                    device_name,
                    version,
                    ports,
                    pings,
                    views,
                });
                self.refresh_node();
            }
            e => {
                let mut evs = Vec::new();
                if let Some(d) = self.ports[pi].device() {
                    d.event(e, &mut evs);
                }
                self.link_events(pi, evs);
            }
        }
    }
}
