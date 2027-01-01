//! The commands of the UI.

use devices::hostmode::LinkCommand;

use super::{Core, Layer, PortEntry};
use crate::api::{ChannelNo, Command, ConnStatus, Console, Event, SavedLink, Subscription};
use crate::core::Input;
use crate::device::BuiltDevice;
use crate::ids::PortId;
use crate::port::DeviceStatus;
use crate::state::Snapshot;

/// Whether the operator gives this command by hand; what a window asks for on its own does not
/// count.
fn from_operator(c: &Command) -> bool {
    matches!(
        c,
        Command::Connect { .. }
            | Command::Disconnect { .. }
            | Command::SendText { .. }
            | Command::SendTextBlock { .. }
            | Command::SendTextKey { .. }
            | Command::SendCommand { .. }
            | Command::SendFile { .. }
            | Command::Ping { .. }
    )
}

impl Core {
    /// A command needs a frame port that is still opened.
    fn needs_opening(&self, c: &Command) -> bool {
        let opening = |p: &PortEntry| p.opening.is_some();
        match c {
            Command::Connect { port, .. }
            | Command::SetKeepalive { port, .. }
            | Command::Calibrate { port, .. }
            | Command::SetRadio { port, .. }
            | Command::SetChannelAccess { port, .. }
            | Command::Ping { port, .. }
            | Command::TestSignal { port, .. } => {
                self.ports.iter().any(|p| p.no == *port && opening(p))
            }
            // a UI frame goes out on one of the ports
            Command::SendText { channel: Console::Monitor, .. }
            | Command::Beacon { beacon: Some(_) }
            | Command::PutBeacon { .. }
            | Command::SendBeacon { .. } => self.ports.iter().any(opening),
            _ => false,
        }
    }

    /// Runs a command, or holds it until the port it needs is open. Commands behind a held
    /// one wait too: they may build on it (text for the connection a held connect sets up).
    /// The end of the program does not wait, nor do the journals, the snapshot, the
    /// subscriptions and the ports lent.
    pub(super) fn command(&mut self, c: Command) {
        if from_operator(&c) {
            self.ext.operator_input();
        }
        if matches!(c, Command::Shutdown { .. }) {
            self.held.clear();
        } else if matches!(
            c,
            Command::JournalPage { .. }
                | Command::ClearJournal { .. }
                | Command::Snapshot { .. }
                | Command::CheckPort { .. }
                | Command::ModemView { .. }
                | Command::Waterfall { .. }
                | Command::Subscribe { .. }
                | Command::LentPorts { .. }
                | Command::BorrowPort { .. }
                | Command::Loan { .. }
        ) {
        } else if !self.held.is_empty() || self.needs_opening(&c) {
            self.held.push_back(c);
            return;
        }
        self.execute(c);
    }

    /// A port has been opened (or not): the commands that waited for it.
    pub(super) fn release_held(&mut self) {
        while !self.quit && self.held.front().is_some_and(|c| !self.needs_opening(c)) {
            if let Some(c) = self.held.pop_front() {
                self.execute(c);
            }
        }
    }

    /// Starts a device as port `port`, instead of one that is there.
    pub(super) fn open_device(
        &mut self,
        port: PortId,
        device: config::DeviceKind,
        saved: Vec<SavedLink>,
    ) {
        match self.devices.build(port, &device) {
            Some(BuiltDevice::Frame { transport, params }) => {
                self.add_port(port, transport, params, saved)
            }
            Some(BuiltDevice::Link { open, params }) => {
                self.add_link_port(port, open, params, saved)
            }
            None => {
                // no such device here: a port that is gone takes its saved links along
                if let Some(i) = self.port_index(port) {
                    self.remove_port(i);
                }
                for s in &saved {
                    self.drop_saved(s);
                }
                self.port_status(port, DeviceStatus::Error, String::new(), None);
            }
        }
        self.kinds.insert(port, device);
    }

    fn execute(&mut self, c: Command) {
        match c {
            Command::Settings { settings: s } => {
                let n = s.channels;
                if s.console_rows != self.settings.console_rows {
                    for j in &mut self.journals {
                        j.resize(s.console_rows);
                    }
                    self.journal_errors();
                }
                let old = std::mem::replace(&mut self.settings, s);
                self.revision += 1;
                for p in &mut self.ports {
                    p.layer().apply_settings(&old, &self.settings);
                }
                self.refresh_node();
                if n != self.channels.len() - 1 {
                    self.set_channels(n);
                }
            }
            Command::AddPort { port, device, saved } => {
                self.device_given(port);
                match device {
                    config::DeviceKind::Node(settings) => self.add_node(port, settings, saved),
                    device => self.open_device(port, device, saved),
                }
            }
            Command::RemovePort { port } => {
                self.device_given(port);
                self.kinds.remove(&port);
                if let Some(i) = self.port_index(port) {
                    self.remove_port(i);
                    self.port_status(port, DeviceStatus::Inactive, String::new(), None);
                }
            }
            Command::SetParams { port, params } => {
                if let Some(f) = self.port_index(port).and_then(|i| self.ports[i].frame()) {
                    f.engine.set_params(params);
                }
            }
            Command::SetChannels { channels: n } => self.set_channels(n),
            Command::Connect { request, channel, port, radio, my_call, path } => {
                self.connect_command(request, channel, port, radio, &my_call, &path)
            }
            Command::Disconnect { channel } => self.disconnect(channel),
            Command::SendText { channel: Console::Monitor, text } => self.send_ui(&text),
            Command::SendText { channel: Console::Channel(channel), text }
            | Command::SendTextBlock { channel, text } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| c.send_text(&text, cx));
                }
            }
            Command::SendCommand { channel, text } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| {
                        c.send_text_data(&c.encode(&text), crate::connection::SendOpts::COMMAND, cx)
                    });
                }
            }
            Command::SendBytes { channel, data } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.conns[ci].send_raw(&data);
                }
            }
            Command::Reserve { channel, reserved } => {
                if let Some(c) = self.channels.get_mut(channel.get()) {
                    c.reserved = reserved;
                }
            }
            Command::DeviceNumbers { numbers: ports } => {
                self.device_numbers = ports
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, p)| Some((p?, i as u32)))
                    .collect();
                self.refresh_node();
            }
            Command::SetLocalEcho { channel, on } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| {
                        c.local_echo = on;
                        c.report(&mut cx.out);
                    });
                }
            }
            Command::SetCharset { channel, charset } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| {
                        c.charset = charset;
                        c.report(&mut cx.out);
                    });
                }
            }
            Command::LinkStats { request, channel } => {
                let stats = self.channel_conn(channel).map(|ci| {
                    let c = &self.conns[ci];
                    let l2 = c.handle.link().and_then(|link| {
                        let pi = self.port_index(c.port)?;
                        self.ports[pi].layer.get_ref().link_stats(link)
                    });
                    crate::api::LinkStats {
                        status: c.link,
                        rx_bytes: c.rx_bytes,
                        tx_bytes: c.tx_bytes,
                        l2,
                    }
                });
                self.events.push(Event::LinkStats { request, channel, stats });
            }
            Command::SignalStats { request, port } => {
                let stats = self
                    .port_index(port)
                    .map(|pi| &self.ports[pi])
                    .filter(|p| p.running)
                    .and_then(|p| p.signal.clone());
                self.events.push(Event::SignalStats { request, port, stats });
            }
            Command::SetRadio { port, radio, disconnect } => {
                self.set_radio(port, radio, disconnect)
            }
            Command::RadioState { request, port } => self.radio_state(request, port),
            Command::SetChannelAccess { port, access } => {
                // (what a sysop has on trial for the device is over)
                self.reopen.retain(|r| r.1 != port);
                self.trial.devices.remove(&port);
                self.set_channel_access(port, &access);
            }
            Command::Ping { request, port, my_call, path } => {
                self.ping(request, port, &my_call, &path)
            }
            Command::CheckPort { request, port } => {
                let points = self.check_port(port);
                self.events.push(Event::PortCheck { request, port, points });
            }
            Command::Waterfall { request, port, from } => {
                let lines = self
                    .port_index(port)
                    .map(|pi| &self.ports[pi])
                    .filter(|p| p.running)
                    .and_then(|p| p.waterfall.as_ref())
                    .map(|w| w.since(from));
                self.events.push(Event::Waterfall { request, port, lines });
            }
            Command::ModemView { request, port } => {
                let d = self.port_index(port).filter(|&pi| self.ports[pi].running);
                let d = d.and_then(|pi| self.ports[pi].device()).filter(|d| d.views());
                // (the device answers: `LinkEvent::View`)
                if !d.is_some_and(|d| d.command(LinkCommand::View { request: request.0 })) {
                    self.events.push(Event::ModemView { request, port, view: None });
                }
            }
            Command::Heard { request, revision: known } => {
                let revision = self.heard.revision();
                let stations = (known != revision).then(|| self.heard.stations(self.now.at));
                self.events.push(Event::Heard { request, revision, stations });
            }
            Command::Frames { request, after } => {
                let (last, frames) = self.recent.since(after);
                self.events.push(Event::Frames { request, last, frames });
            }
            Command::Beacon { beacon } => self.set_beacon(beacon),
            Command::PutBeacon { id, beacon } => self.put_beacon(id, beacon),
            Command::SendBeacon { beacon } => self.send_beacon(beacon),
            Command::DeleteBeacon { id } => self.delete_beacon(id),
            Command::NodeState { request } => {
                let state = Box::new(self.node_state());
                self.events.push(Event::NodeState { request, state });
            }
            Command::ProgramServers { request } => {
                // (a device given just now may need the port of a server)
                self.run_programs();
                let (kiss, agwpe) = self.program_states();
                self.events.push(Event::ProgramServers { request, kiss, agwpe });
            }
            Command::LentPorts { request } => self.lent_ports(request),
            Command::BorrowPort { request, port, by } => self.borrow_port(request, &port, by),
            Command::Loan { loan, what } => self.loan_command(loan, what),
            Command::NodeDisconnect { link } => self.node_disconnect(link),
            Command::NodeReconnect { port, call } => self.node_reconnect(port, &call),
            Command::SendTextKey { channel, key } => {
                if let Some(mut text) = self.key_text(channel, key).filter(|t| !t.is_empty()) {
                    if !text.ends_with('\r') {
                        text.push('\r');
                    }
                    if let Some(ci) = self.channel_conn(channel) {
                        self.with_conn(ci, |c, cx| c.send_text(&text, cx));
                    }
                }
            }
            Command::TextKeys { request, channel } => {
                let keys = [1, 2, 3, 4, 5, 6, 7, 8, 9, 0]
                    .into_iter()
                    .filter(|&k| self.key_text(channel, k).is_some_and(|t| !t.is_empty()))
                    .collect();
                self.events.push(Event::TextKeys { request, channel, keys });
            }
            Command::SendFile { channel, file } => {
                if let Some(ci) = self.channel_conn(channel)
                    && self.conns[ci].status == ConnStatus::Connected
                {
                    // splitting a large file into parts takes a while: on the worker, in
                    // order with the files before it
                    let work = self.ext.send_file(file, &self.conns[ci].info());
                    let (tx, serial) = (self.input_tx.clone(), self.conns[ci].serial);
                    self.worker.run(Box::new(move || {
                        let _ = tx.send(Input::FilesReady { serial, result: work() });
                    }));
                }
            }
            // looking for sound cards and USB devices can take a while: on the worker
            Command::ListHardware { request } => {
                let devices = self.devices.clone();
                let tx = self.input_tx.clone();
                self.worker.run(Box::new(move || {
                    let _ = tx.send(Input::Hardware(request, devices.hardware()));
                }));
            }
            Command::SerialPorts { request } => {
                let devices = self.devices.clone();
                let tx = self.input_tx.clone();
                self.worker.run(Box::new(move || {
                    let _ = tx.send(Input::SerialPorts(request, devices.serial_ports()));
                }));
            }
            Command::ExtensionSettings { settings: s } => self.ext.set_settings(*s),
            Command::PutStation { station } => self.ext.put_station(station),
            Command::DeleteStation { call } => self.ext.delete_station(&call),
            Command::ChangeStation { request, call, station, base } => {
                match self.ext.change_station(&call, station, base) {
                    Ok(()) => self.events.push(Event::StationChanged { request }),
                    Err(station) => {
                        self.events.push(Event::StationRefused { request, call, station: *station })
                    }
                }
            }
            Command::CancelTransfer { channel } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| c.cancel_protocol(cx));
                }
            }
            Command::RemoveWaitingFiles { channel } => {
                if let Some(ci) = self.channel_conn(channel) {
                    self.with_conn(ci, |c, cx| {
                        c.remove_waiting(&mut cx.out);
                    });
                }
            }
            Command::SetInitCommands { port, lines } => {
                if let Some(d) = self.port_index(port).and_then(|i| self.ports[i].device()) {
                    d.command(LinkCommand::InitCommands(lines));
                }
            }
            Command::SetDeinitCommands { port, lines } => {
                if let Some(d) = self.port_index(port).and_then(|i| self.ports[i].device()) {
                    d.command(LinkCommand::DeinitCommands(lines));
                }
            }
            Command::SetKeepalive { port, seconds } => {
                if let Some(i) = self.port_index(port)
                    && let Layer::Frame(f) = &mut self.ports[i].layer
                    && let Some(t) = &mut f.transport
                {
                    t.set_keepalive(seconds);
                }
            }
            Command::Calibrate { port, minutes } => {
                if let Some(i) = self.port_index(port)
                    && let Layer::Frame(f) = &mut self.ports[i].layer
                    && let Some(t) = &mut f.transport
                {
                    t.calibrate(minutes);
                }
            }
            Command::TestSignal { port, signal, seconds } => {
                let Some(i) = self.port_index(port) else { return };
                if let Layer::Frame(f) = &mut self.ports[i].layer {
                    if let Some(t) = &mut f.transport {
                        t.test_signal(signal, seconds);
                    }
                } else if let Some(d) = self.ports[i].device() {
                    d.command(LinkCommand::TestSignal(seconds));
                }
            }
            Command::PactorBreakIn { channel } => {
                self.device_command(channel, |handle| LinkCommand::PactorBreakIn { handle })
            }
            Command::PactorChangeOver { channel } => {
                self.device_command(channel, |handle| LinkCommand::PactorChangeOver { handle })
            }
            Command::Shutdown { keep_links } => self.shutdown(keep_links),
            Command::JournalPage { request, channel, before, count } => {
                // what the events so far wrote included
                self.feed();
                let lines = self
                    .journals
                    .get(channel.index())
                    .map_or_else(Vec::new, |j| j.page(before, count));
                self.events.push(Event::JournalPage { request, channel, lines });
            }
            Command::Snapshot { request } => {
                // what the events so far told included
                self.feed();
                let mut channels = self.state.channels.clone();
                for (c, ch) in channels.iter_mut().zip(&self.channels[1..]) {
                    c.reserved = ch.reserved;
                }
                let ports = (self.state.ports.values())
                    .filter(|p| self.port_index(p.port).is_some())
                    .cloned()
                    .collect();
                let settings = self.settings.clone();
                let stations = Some(self.ext.stations());
                let revision = self.revision;
                let (beacon, beacons) = (self.beacon_state(), Some(self.beacon_list()));
                let snapshot = Box::new(Snapshot {
                    settings,
                    revision,
                    ports,
                    channels,
                    stations,
                    beacon,
                    beacons,
                });
                self.events.push(Event::Snapshot { request, snapshot });
            }
            // a command of a newer client; the settings file and the files on the core's
            // computer are the core process's
            Command::Unknown
            | Command::CoreSettings { .. }
            | Command::PutCoreSettings { .. }
            | Command::Resume { .. }
            | Command::ListClients { .. }
            | Command::AddClient { .. }
            | Command::RemoveClient { .. }
            | Command::Upload { .. }
            | Command::ListFolder { .. }
            | Command::Download { .. }
            | Command::KeepRunning { .. }
            | Command::SetPush { .. }
            | Command::OtherPorts { .. }
            | Command::ReturnPort { .. } => {}
            Command::Subscribe { channels, monitor } => {
                self.subscription = Subscription { channels, monitor };
            }
            Command::ClearJournal { channel } => {
                self.feed();
                if let Some(j) = self.journals.get_mut(channel.index()) {
                    j.clear();
                }
            }
        }
    }

    /// A command for the link of a channel on a link port.
    fn device_command(&mut self, channel: ChannelNo, f: impl FnOnce(u16) -> LinkCommand) {
        let Some(ci) = self.channel_conn(channel) else {
            return;
        };
        let port = self.conns[ci].port;
        let Some(h) = self.conns[ci].handle.link().and_then(|l| u16::try_from(l.0).ok()) else {
            return;
        };
        if let Some(d) = self.port_index(port).and_then(|i| self.ports[i].device()) {
            d.command(f(h));
        }
    }
}

impl Core {
    /// The text block of `key` (1 to 9, 0) for the connection of `channel`, as the window
    /// makes it for Ctrl+1..9; None without a connection or for another key.
    fn key_text(&self, channel: ChannelNo, key: u8) -> Option<String> {
        let c = &self.conns[self.channel_conn(channel)?];
        if c.status == ConnStatus::Disconnected {
            return None;
        }
        let kind = crate::api::TextKind::ALL.into_iter().find(|k| k.key() == Some(key))?;
        Some(self.ext.text_block(kind, &c.call))
    }
}
