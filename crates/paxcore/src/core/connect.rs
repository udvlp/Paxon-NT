//! Connections: set up, ended, and what the links report.

use ax25::Callsign;

use super::Core;
use crate::api::{
    ChannelInfo, ChannelNo, ConnStatus, ConnectError, Console, DisconnectReason, Event,
    IncomingConnect, LinkHandle, MAX_CHANNELS, MIN_CHANNELS, OutputKind, RequestId,
};
use crate::channel::{Channel, Out};
use crate::connection::{Connection, split_path};
use crate::ids::PortId;
use crate::link::{Connecting, DiscLevel, LayerEvent, LinkRef, LinkState, Monitored, Refusal};
use crate::link::{all_busy_text, own_calls};
use crate::monitor as mon;
use crate::say::Say;
use crate::text;
use devices::hostmode::RadioId;

impl Core {
    // -----------------------------------------------------------------------------------------
    // Channels

    /// Sets the number of channels: channels in use at the end stay.
    pub(super) fn set_channels(&mut self, n: usize) {
        let n = n.clamp(MIN_CHANNELS, MAX_CHANNELS);
        let mut count = self.channels.len() - 1;
        if n < count {
            while count > n && !self.channels[count].used {
                self.channels.pop();
                if let Some(j) = self.journals.pop() {
                    j.remove();
                }
                count -= 1;
            }
        } else {
            for no in ChannelNo::up_to(n).skip(count) {
                self.channels.push(Channel::new(no.into()));
                let j = self.new_journal(no.into());
                self.journals.push(j);
                count = no.get();
            }
        }
        self.events.push(Event::Channels { count });
        self.journal_errors();
    }

    // -----------------------------------------------------------------------------------------
    // Connections

    /// A new connection with the defaults of the settings and its remote commands.
    pub(super) fn new_connection(
        &self,
        port: PortId,
        handle: LinkRef,
        channel: ChannelNo,
        my_call: &str,
        path: &str,
        outgoing: bool,
    ) -> Connection {
        let mut c = Connection::new(port, handle, channel, my_call, path, outgoing);
        c.local_echo = self.settings.local_echo;
        self.equip(&mut c);
        c
    }

    /// What every connection gets from its port and the extensions, once its own settings are
    /// in place: what kind of link it is, the remote commands and the line watcher.
    pub(super) fn equip(&self, c: &mut Connection) {
        c.stream =
            self.port_index(c.port).is_some_and(|i| self.ports[i].layer.get_ref().is_stream());
        c.pactor = self.is_pactor(c.port, c.handle);
        c.remote = self.ext.remote_commands(&c.info());
        c.watcher = self.ext.line_watcher(&c.info());
    }

    /// Whether `handle` is the Pactor channel of the link port `port`.
    pub(super) fn is_pactor(&self, port: PortId, handle: LinkRef) -> bool {
        let (Some(i), Some(link)) = (self.port_index(port), handle.link()) else {
            return false;
        };
        self.ports[i].layer.get_ref().is_pactor(link)
    }

    /// The own calls to try for a connect: with SSID only this one, else the
    /// SSIDs set for the call, else all.
    pub(super) fn ssid_candidates(&self, my_call: &str) -> Vec<String> {
        let m = my_call.trim().to_ascii_uppercase();
        if m.contains('-') {
            return vec![Callsign::parse(&m).map(|c| c.to_string()).unwrap_or(m)];
        }
        match self.settings.my_calls.iter().find(|c| c.call == m) {
            Some(c) => c.ssids.iter().map(|&s| c.with_ssid(s)).collect(),
            None => (0..16).map(|s| if s == 0 { m.clone() } else { format!("{m}-{s}") }).collect(),
        }
    }

    /// Command::Connect: the answer now, or (link port) once the
    /// device has answered.
    pub(super) fn connect_command(
        &mut self,
        request: RequestId,
        channel: Option<ChannelNo>,
        port: PortId,
        radio: Option<RadioId>,
        my_call: &str,
        path: &str,
    ) {
        let (channel, result) = match self.connect(request, channel, port, radio, my_call, path) {
            Ok(Some(ch)) => (Some(ch), Ok(())),
            Ok(None) => return,
            Err((ch, e)) => (ch, Err(e)),
        };
        self.events.push(Event::ConnectResult { request, channel, result });
    }

    /// Starts a connect. Ok(Some): the channel used; Ok(None): a device has the request, the
    /// answer follows.
    fn connect(
        &mut self,
        request: RequestId,
        channel: Option<ChannelNo>,
        port: PortId,
        radio: Option<RadioId>,
        my_call: &str,
        path: &str,
    ) -> Result<Option<ChannelNo>, (Option<ChannelNo>, ConnectError)> {
        let pi = self.port_index(port).ok_or((None, ConnectError::NoDevice))?;
        let ch = match channel {
            Some(c) if self.channels.get(c.get()).is_some_and(|c| !c.used) => c,
            _ => self.next_free_channel().ok_or((None, ConnectError::NoFreeChannel))?,
        };
        if !self.ports[pi].running || self.is_lent(port) {
            return Err((Some(ch), ConnectError::DeviceError));
        }
        let (call, digis) = split_path(path);
        if call.is_empty() {
            return Err((Some(ch), ConnectError::Unknown));
        }
        let path = if digis.is_empty() { call.clone() } else { format!("{call} {digis}") };
        // own calls already connected to the station are left out; layer 2 skips further ones
        // it finds connected
        let mut candidates: Vec<String> = self
            .ssid_candidates(my_call)
            .into_iter()
            .filter(|me| {
                !self.conns.iter().any(|c| {
                    c.port == port && c.my_call == *me && split_path(&c.real_path).0 == call
                })
            })
            .collect();
        // Own calls no other connection uses come first (Paxon 3.11 takes the first): links
        // over other ports or to other stations may reach the same station further on, through
        // nodes ("c" from node to node), and there a second link of the same call would reset
        // the first. With none free, the others as before.
        candidates.sort_by_key(|me| self.conns.iter().any(|c| c.my_call == *me));
        let Some(first) = candidates.first().cloned() else {
            return Err((Some(ch), ConnectError::NoSsid));
        };
        let now = self.time();
        let started = self.ports[pi].layer().connect(radio, candidates, &path, now);
        let (handle, me, done) = match started.map_err(|e| (Some(ch), e))? {
            Connecting::Link { link, my_call } => (LinkRef::Link(link), my_call, Some(ch)),
            Connecting::Pending { request } => (LinkRef::Pending(request), first, None),
        };
        let remote_possible = self.ports[pi].layer.get_ref().remote_at_once();
        let mut c = self.new_connection(port, handle, ch, &me, &path, true);
        c.remote_possible = remote_possible;
        c.request = request;
        let ci = self.add_connection(c);
        self.with_conn(ci, |c, cx| c.report(&mut cx.out));
        Ok(done)
    }

    /// The answer of a device to a connect.
    fn connect_result(
        &mut self,
        pi: usize,
        request: u32,
        result: Result<(LinkHandle, String), ConnectError>,
    ) {
        let no = self.ports[pi].no;
        let ci =
            self.conns.iter().position(|c| c.port == no && c.handle == LinkRef::Pending(request));
        let Some(ci) = ci else {
            // given up meanwhile: a link set up late is ended again
            if let Ok((link, _)) = result {
                self.ports[pi].layer().disconnect(link, DiscLevel::Cancel);
            }
            return;
        };
        match result {
            Ok((link, my_call)) => {
                let pactor = self.is_pactor(no, LinkRef::Link(link));
                let (request, channel) = self.with_conn(ci, |c, cx| {
                    c.handle = LinkRef::Link(link);
                    c.pactor = pactor;
                    c.my_call = my_call.trim().to_ascii_uppercase();
                    c.report(&mut cx.out);
                    (c.request, Some(c.channel))
                });
                self.events.push(Event::ConnectResult { request, channel, result: Ok(()) });
            }
            Err(e) => self.drop_pending_connection(ci, e),
        }
    }

    /// A connect that failed before a link existed: the channel is free again without a
    /// disconnect text.
    fn drop_pending_connection(&mut self, ci: usize, e: ConnectError) {
        let c = self.conns.remove(ci);
        let channel = c.channel;
        self.channels[channel.get()].used = false;
        self.events
            .push(Event::Channel { info: ChannelInfo { channel, ..ChannelInfo::default() } });
        let channel = Some(channel);
        self.events.push(Event::ConnectResult { request: c.request, channel, result: Err(e) });
    }

    /// Disconnects a channel: the next disconnect level on its port.
    pub(super) fn disconnect(&mut self, channel: ChannelNo) {
        let Some(ci) = self.channel_conn(channel) else {
            return;
        };
        let port = self.conns[ci].port;
        let Some(pi) = self.port_index(port) else {
            return;
        };
        let link = match self.conns[ci].handle {
            LinkRef::Link(link) => link,
            LinkRef::Pending(request) => {
                // the device has not answered the connect yet: give it up; a link set up
                // later is ended again
                self.ports[pi].layer().cancel_connect(request);
                // (whoever asked for it still waits for the answer)
                let request = self.conns[ci].request;
                let (channel, result) = (Some(channel), Err(ConnectError::DeviceTimeout));
                self.events.push(Event::ConnectResult { request, channel, result });
                self.end_connection(ci, DisconnectReason::Normal);
                return;
            }
        };
        let Some(level) = self.conns[ci].disconnect_step() else { return };
        // the disconnect sound also on the second level, not on the kill
        if level == DiscLevel::Cancel {
            self.events.push(Event::DisconnectAgain { channel });
        }
        let reported = self.ports[pi].layer().disconnect(link, level);
        self.with_conn(ci, |c, cx| c.disc_level_done(&mut cx.out));
        if !reported {
            // the connection ends at once, whatever the device reports later
            self.end_connection(ci, DisconnectReason::Normal);
        }
    }

    /// Removes a connection and frees its channel.
    pub(super) fn end_connection(&mut self, ci: usize, reason: DisconnectReason) {
        let mut c = self.conns.remove(ci);
        let ch = c.channel.get();
        self.channels[ch].used = false;
        let stamp = self.settings.timestamp.then_some(self.now.wall);
        let mut out = Out { events: &mut self.events, chan: &mut self.channels[ch] };
        c.disconnected(reason, stamp, &mut out, self.ext.as_ref());
    }

    /// Text in the monitor channel: UI frames.
    pub(super) fn send_ui(&mut self, text: &str) {
        let s = &self.settings;
        let msg = if s.ui_destination.is_empty() {
            Some(Say::NoUiDestination)
        } else if s.ui_my_call.is_empty() {
            Some(Say::NoUiMyCall)
        } else {
            None
        };
        if let Some(m) = msg {
            self.events.push(Event::Message { text: self.ext.say(&m) });
            return;
        }
        // the radio channel whose ID is the UI port
        let target = self.radio_target(&s.ui_radio).or_else(|| {
            s.ui_port
                .and_then(|p| self.port_index(p))
                .filter(|&i| self.ports[i].running && !self.is_lent(self.ports[i].no))
                .map(|i| (i, None))
        });
        let Some((pi, radio)) = target else {
            let text = self.no_ui_port(&s.ui_radio);
            self.events.push(Event::Message { text });
            return;
        };
        let data = text::encode(text);
        let (me, dest) = (self.settings.ui_my_call.clone(), self.settings.ui_destination.clone());
        self.ports[pi].layer().send_ui(radio, &me, &dest, &data);
    }

    /// Why no UI frame goes out on the radio channel `id`: none chosen, or not there now (its
    /// device is unplugged, switched off or no longer set up).
    pub(super) fn no_ui_port(&self, id: &str) -> String {
        match id {
            "" => self.ext.say(&Say::NoUiPort),
            _ => self.ext.say(&Say::UiPortGone(id.into())),
        }
    }

    /// The running port with the radio channel `id` ("AXUDP10093", "HM31"), and which of its
    /// radio ports that is.
    pub(super) fn radio_target(&self, id: &str) -> Option<(usize, Option<RadioId>)> {
        if id.is_empty() {
            return None;
        }
        self.ports.iter().enumerate().find_map(|(i, p)| {
            let radio = p.layer.get_ref().ui_radio(p.info.as_ref(), id);
            radio.filter(|_| p.running && !self.is_lent(p.no)).map(|r| (i, r))
        })
    }

    /// What happens to an incoming connect of `path`.
    fn incoming_policy(&self, path: &str) -> IncomingConnect {
        let (call, _) = split_path(path);
        if self.quit {
            IncomingConnect::Busy
        } else {
            self.ext.incoming(&call).unwrap_or(self.settings.incoming)
        }
    }

    /// A link the core does not know: a station connected to us, a link set up again by a
    /// SABM (`reset`), a link found on a TNC: a new connection on the next free channel.
    fn incoming(
        &mut self,
        pi: usize,
        link: LinkHandle,
        my_call: &str,
        path: &str,
        connect_text: bool,
        reset: bool,
    ) {
        let port = self.ports[pi].no;
        if let Some(ci) = self.conn_index(port, link) {
            // the old link on this number is gone
            self.end_connection(ci, DisconnectReason::Normal);
        }
        let lent = self.is_lent(port);
        let policy = if lent { IncomingConnect::Busy } else { self.incoming_policy(path) };
        let free = self.next_free_channel();
        let how = match (policy, free) {
            (IncomingConnect::Accept, Some(ch)) => {
                let layer = self.ports[pi].layer();
                layer.accept(link, reset);
                let remote_possible = layer.remote_at_once();
                let mut c =
                    self.new_connection(port, LinkRef::Link(link), ch, my_call, path, false);
                c.send_connect_text = connect_text;
                c.remote_possible = remote_possible;
                let ci = self.add_connection(c);
                self.with_conn(ci, |c, cx| c.established(false, cx));
                return;
            }
            (IncomingConnect::Accept, None) => Refusal::NoChannel,
            (IncomingConnect::Ignore, _) => Refusal::Ignore,
            (IncomingConnect::Busy, _) => Refusal::Busy,
        };
        let busy = all_busy_text(&|s| self.ext.say(s));
        self.ports[pi].layer().refuse(link, how, reset, &busy);
    }

    // -----------------------------------------------------------------------------------------
    // What the links report

    /// The events of the link layer of port `pi`.
    pub(super) fn link_events(&mut self, pi: usize, evs: Vec<LayerEvent>) {
        for e in evs {
            self.link_event(pi, e);
        }
    }

    fn link_event(&mut self, pi: usize, e: LayerEvent) {
        let port = self.ports[pi].no;
        let Some(e) = self.program_link_event(pi, e) else { return };
        let Some(e) = self.node_event(port, e) else { return };
        match e {
            LayerEvent::Monitor(m) => {
                self.station_heard(port, &m);
                self.ping_heard(port, &m);
                self.recent.take(port, &m, self.now);
                self.frame_to_programs(port, &m);
                if !self.monitor_shows(pi, &m) {
                    return;
                }
                let device = self.device_number(port);
                let flags = self.settings.monitor;
                let ext = self.ext.as_ref();
                let say = |s: &Say| ext.say(s);
                let line = match m {
                    Monitored::Frame { frame, sent } => {
                        mon::format(&frame, sent, device, flags, &say)
                    }
                    Monitored::Device(m) => mon::format_link(&m, device, flags, &say),
                };
                if let Some(mut m) = line {
                    if self.settings.timestamp {
                        mon::stamp(&mut m, self.now.wall);
                    }
                    self.monitor_line(m);
                }
            }
            LayerEvent::Data { link, data, .. } => {
                if let Some(ci) = self.conn_index(port, link) {
                    self.conns[ci].rx_bytes += data.len() as u64;
                    self.with_conn(ci, |c, cx| c.receive(&data, cx));
                }
            }
            LayerEvent::TakesSabme { path, takes } => self.takes_sabme(port, &path, takes),
            // the node's ([`Core::node_event`])
            LayerEvent::NodeIncoming { .. } | LayerEvent::NodeDigipeat(_) => {}
            LayerEvent::Incoming { link, my_call, path, connect_text, reset, .. } => {
                self.incoming(pi, link, &my_call, &path, connect_text, reset)
            }
            LayerEvent::ConnectResult { request, result } => {
                self.connect_result(pi, request, result)
            }
            LayerEvent::Connected { link } => {
                if let Some(ci) = self.conn_index(port, link)
                    && self.conns[ci].status == ConnStatus::Connecting
                {
                    self.with_conn(ci, |c, cx| c.established(false, cx));
                }
            }
            LayerEvent::Disconnected { link, reason, path } => {
                if let Some(ci) = self.conn_index(port, link) {
                    if let Some(p) = path {
                        self.conns[ci].set_path(&p);
                    }
                    self.end_connection(ci, reason);
                }
            }
            LayerEvent::FrameReject { link, text } => {
                if let Some(ci) = self.conn_index(port, link) {
                    let t = self.ext.say(&Say::FrameReject(text));
                    self.with_conn(ci, |_, cx| cx.out.prompt(&t));
                }
            }
            LayerEvent::ReceiveIdle { link } => {
                if let Some(ci) = self.conn_index(port, link) {
                    self.conns[ci].remote_possible = true;
                }
            }
            LayerEvent::Status { link, state } => {
                if let Some(ci) = self.conn_index(port, link) {
                    self.apply_link_state(ci, state);
                }
            }
            LayerEvent::Local { title, text } => {
                let t = format!("\n{title}\n{}\n", text.replace("\r\n", "\n").replace('\r', "\n"));
                self.out(Console::Monitor).write(OutputKind::MonitorLocal, &t);
            }
        }
    }

    /// Whether the filter of the monitor (callsigns, radio channel) lets a frame of port `pi`
    /// through.
    fn monitor_shows(&self, pi: usize, m: &Monitored) -> bool {
        let id = self.settings.monitor_radio.as_str();
        let radio_of = |p: &super::PortEntry| p.layer.get_ref().ui_radio(p.info.as_ref(), id);
        let channel = id.is_empty()
            || match (radio_of(&self.ports[pi]), m) {
                (Some(Some(radio @ RadioId::Port(_))), Monitored::Device(m)) => {
                    radio == RadioId::Port(m.port)
                }
                (Some(_), _) => true,
                // another port's, unless the channel is gone
                (None, _) => !self.ports.iter().any(|p| radio_of(p).is_some()),
            };
        channel && mon::filter::shows(&self.settings.monitor_calls, m)
    }

    /// The list of the stations heard takes a monitored frame, unless it is an own one.
    fn station_heard(&self, port: PortId, m: &Monitored) {
        let own = || own_calls(&self.settings.my_calls);
        match m {
            Monitored::Frame { frame, sent: false } => {
                let count = frame.via.iter().rposition(|d| d.repeated).map_or(0, |i| i + 1);
                let repeated: Vec<_> = frame.via[..count].iter().map(|d| d.call).collect();
                self.heard.frame(port, 0, frame.src, &repeated, &own(), self.now);
            }
            Monitored::Device(m) if !m.sent => {
                self.heard.device_frame(port, m, &own(), self.now);
            }
            _ => {}
        }
    }

    /// The state of the link of a connection: the status bar; a link that is being torn down
    /// shows in the channel.
    pub(super) fn apply_link_state(&mut self, ci: usize, st: LinkState) {
        let c = &mut self.conns[ci];
        c.unack = st.status.unack;
        let ls =
            crate::api::LinkStatus { unack: st.status.unack + c.device_queue.len(), ..st.status };
        self.show_link_status(ci, ls);
        if st.disconnecting
            && matches!(self.conns[ci].status, ConnStatus::Connecting | ConnStatus::Connected)
        {
            self.with_conn(ci, |c, cx| c.set_status(ConnStatus::Disconnecting, &mut cx.out));
        }
    }

    /// Reports the link status of a connection if it has changed.
    pub(super) fn show_link_status(&mut self, ci: usize, ls: crate::api::LinkStatus) {
        let c = &mut self.conns[ci];
        if c.link != Some(ls) {
            c.link = Some(ls);
            let channel = c.channel;
            self.events.push(Event::LinkStatus { channel, status: ls });
        }
    }

    /// A monitored frame into the monitor.
    fn monitor_line(&mut self, m: mon::MonitorLine) {
        let mut out = self.out(Console::Monitor);
        let kind = if m.sent { OutputKind::MonitorTx } else { OutputKind::MonitorRx };
        out.write(kind, &format!("{}\n", m.header));
        if !m.text.is_empty() {
            let mut t = m.text;
            t.push(b'\r');
            out.write_bytes(OutputKind::MonitorText, &t);
        }
    }
}
